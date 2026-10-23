#!/usr/bin/python3 -I
"""Root-only PAM lifecycle. No shutdown cleanup dependency; no disk HOME fallback."""
import contextlib
import fcntl
import json
import os
from pathlib import Path
import pwd
import re
import shutil
import signal
import stat
import subprocess
import sys
import syslog
import time

HOME = Path('/home/guest')
BASELINE = Path('/usr/local/share/arch-blueprint/guest-home')
RUNTIME = Path('/run/arch-guest')


def run(*args, **kwargs):
    try:
        return subprocess.run(args, check=True, text=True, capture_output=True,
                              env={'PATH': '/usr/bin', 'LC_ALL': 'C'}, **kwargs).stdout
    except subprocess.CalledProcessError as error:
        # Provider diagnostics are needed for native rolling-release failures;
        # never include input (which can be a password) in the error message.
        raise RuntimeError(f'{Path(args[0]).name}: {(error.stderr or "provider failed").strip()}') from error


def trusted(path):
    """Reject writable/symlink ancestors before root reads configuration or state."""
    for part in (path, *path.parents):
        info = part.lstat()
        if stat.S_ISLNK(info.st_mode) or info.st_uid != 0 or info.st_mode & 0o022:
            raise RuntimeError(f'untrusted root path: {part}')


def identity():
    user = pwd.getpwnam('guest')
    if user.pw_uid < 1000 or user.pw_uid == pwd.getpwnam('asyraf').pw_uid:
        raise RuntimeError('unsafe guest UID')
    if user.pw_dir != str(HOME) or user.pw_shell != '/bin/bash':
        raise RuntimeError('guest identity conflict')
    return user


def active_sessions(uid):
    # A failure to query logind must prevent cleanup. "closing" is no longer a
    # usable session, but its remaining processes are reaped before unmount.
    for line in run('/usr/bin/loginctl', 'list-sessions', '--no-legend', '--no-pager').splitlines():
        fields = line.split()
        if len(fields) >= 3 and fields[1] == str(uid):
            state = run('/usr/bin/loginctl', 'show-session', fields[0], '-p', 'State', '--value').strip()
            if state != 'closing':
                kind = run('/usr/bin/loginctl', 'show-session', fields[0], '-p', 'Class', '--value').strip()
                # logind also lists user@.service itself. It is the manager we
                # must stop after the last borrower session, not an active login.
                if kind not in ('manager', 'manager-early'):
                    return True
    return False


def process_token(pid):
    try:
        fields = Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split()
        if fields[0] == 'Z':
            return None
        return f'{pid}:{fields[19]}'
    except FileNotFoundError:
        return None


def guest_processes(uid):
    result = []
    for path in Path('/proc').glob('[0-9]*/status'):
        try:
            ids = re.search(r'^Uid:\s+(.+)$', path.read_text(), re.M)
            if ids and str(uid) in ids[1].split():
                result.append(int(path.parent.name))
        except (FileNotFoundError, ProcessLookupError):
            pass
    return result


def signal_guest(pid, uid, sig):
    # Pin process identity before checking UID. PID reuse must never signal an
    # operator process between /proc enumeration and kill.
    with contextlib.suppress(ProcessLookupError, FileNotFoundError):
        descriptor = os.pidfd_open(pid)
        try:
            ids = re.search(r'^Uid:\s+(.+)$', Path(f'/proc/{pid}/status').read_text(), re.M)
            if ids and str(uid) in ids[1].split():
                signal.pidfd_send_signal(descriptor, sig)
        finally:
            os.close(descriptor)


def mounted():
    result = subprocess.run(['/usr/bin/findmnt', '--json', '--mountpoint', str(HOME),
                             '--output', 'TARGET,SOURCE,FSTYPE,OPTIONS'],
                            text=True, capture_output=True, check=False)
    if result.returncode == 1 and not result.stdout.strip():
        return False
    if result.returncode:
        raise RuntimeError('cannot establish HOME mount identity')
    mounts = json.loads(result.stdout)['filesystems']
    if len(mounts) != 1 or mounts[0]['source'] != 'arch-guest' or mounts[0]['fstype'] != 'tmpfs':
        raise RuntimeError('refusing foreign mount on guest HOME')
    return True


def firewall_ready(uid):
    data = json.loads(run('/usr/bin/nft', '-n', '-j', 'list', 'chain', 'inet', 'arch_guest', 'output'))
    chains = [item['chain'] for item in data['nftables'] if 'chain' in item]
    if len(chains) != 1 or chains[0].get('hook') != 'output' or chains[0].get('type') != 'filter':
        raise RuntimeError('guest firewall is not an output base chain')
    rules = [item['rule'] for item in data['nftables'] if 'rule' in item]
    for rule in rules:
        for expression in rule.get('expr', []):
            fib = expression.get('match', {}).get('left', {}).get('fib')
            if fib and isinstance(fib.get('flags'), str):
                fib['flags'] = [fib['flags']]
            # nft -n can serialize the Linux RTN_LOCAL enum numerically.
            if fib and expression['match'].get('right') == 2:
                expression['match']['right'] = 'local'
    expected = [
        {'match': {'op': '==', 'left': {'meta': {'key': 'skuid'}}, 'right': uid}},
        {'match': {'op': '==', 'left': {'fib': {'result': 'type', 'flags': ['daddr']}}, 'right': 'local'}}]
    if len(rules) != 1 or len(rules[0].get('expr', [])) != 3 or rules[0]['expr'][:2] != expected or (
            set(rules[0]['expr'][2]) != {'reject'}):
        raise RuntimeError('guest local-service firewall absent or changed')


def verify_runtime(uid):
    firewall_ready(uid)
    private_sockets(uid)
    if not mounted():
        trusted(HOME)
        if stat.S_IMODE(HOME.stat().st_mode) != 0 or list(HOME.iterdir()):
            raise RuntimeError('disk HOME fallback is not sealed/empty')


def private_sockets(uid):
    policy = json.loads(Path('/etc/arch-blueprint/guest-features.json').read_text())
    for name in policy['private_socket_directories'].values():
        path = Path(name)
        if path.exists():
            if path.is_symlink() or path.stat().st_uid == uid:
                raise RuntimeError('unsafe administrative socket directory')
            acl = run('/usr/bin/getfacl', '-cpn', '--', name)
            if f'user:{uid}:---' not in acl.splitlines():
                raise RuntimeError(f'guest socket denial missing: {name}')


def clear_guest_connections():
    # NetworkManager's own-only policy can save profiles outside HOME. Remove
    # only profiles exclusively owned by guest; never touch an operator profile.
    for uuid in run('/usr/bin/nmcli', '-g', 'UUID', 'connection', 'show').splitlines():
        permissions = run('/usr/bin/nmcli', '--escape', 'no', '-g', 'connection.permissions', 'connection', 'show', uuid).strip()
        if permissions == 'user:guest':
            run('/usr/bin/nmcli', 'connection', 'delete', 'uuid', uuid)


def temporary_roots():
    # Arch's native mail spool can be world-writable even when useradd does not
    # create a mailbox. Include common writable host spools without following an
    # administrator's unexpected symlink into an unrelated data tree.
    allowed = {'/tmp', '/var/tmp', '/dev/shm', '/run/lock', '/var/spool/mail', '/var/mail'}
    roots = set()
    for name in allowed:
        path = Path(name)
        if path.is_dir():
            resolved = path.resolve()
            if str(resolved) not in allowed or resolved.stat().st_uid != 0:
                raise RuntimeError(f'unexpected temporary/spool directory: {name}')
            roots.add(str(resolved))
    return sorted(roots)


class Lifecycle:
    def __init__(self, uid, gid):
        self.uid, self.gid = uid, gid
        self.marker = RUNTIME / 'session.json'

    def state(self):
        return json.loads(self.marker.read_text()) if self.marker.exists() else {}

    def save(self, value):
        tmp = RUNTIME / 'session.new'
        with tmp.open('w') as stream:
            os.fchmod(stream.fileno(), 0o600)
            json.dump(value, stream)
            stream.flush()
            os.fsync(stream.fileno())
        tmp.replace(self.marker)

    def busy(self):
        state = self.state()
        if state.get('phase') == 'open' and state.get('owner') == process_token(state['pid']):
            return True
        return active_sessions(self.uid)

    def reset(self):
        if self.busy():
            raise RuntimeError('guest session active/opening; reset refused')
        # Stop only the guest manager, including D-Bus-activated services; never
        # use killall, a global logind restart, or lazy/forced unmount.
        run('/usr/bin/systemctl', 'stop', f'user@{self.uid}.service')
        for sig in (signal.SIGTERM, signal.SIGKILL):
            for pid in guest_processes(self.uid):
                signal_guest(pid, self.uid, sig)
            for _ in range(20):
                if not guest_processes(self.uid):
                    break
                time.sleep(0.05)
        if guest_processes(self.uid) or active_sessions(self.uid):
            raise RuntimeError('guest still busy; HOME retained')
        if mounted():
            run('/usr/bin/umount', '--', str(HOME))
        trusted(HOME)
        if list(HOME.iterdir()):
            raise RuntimeError('unexpected files in disk HOME; refusing to delete')
        HOME.chmod(0o000)
        # Include guest-owned files outside HOME, including persistent /var/tmp.
        # -P/-xdev/-delete never follows guest symlinks into another user's tree.
        run('/usr/bin/find', '-P', *temporary_roots(), '-xdev',
            '-depth', '-uid', str(self.uid), '-delete')
        clear_guest_connections()
        self.marker.unlink(missing_ok=True)

    def open(self, pid):
        # An active operator desktop is never terminated or reconfigured here.
        firewall_ready(self.uid)
        private_sockets(self.uid)
        self.reset()
        trusted(BASELINE)
        for path in BASELINE.rglob('*'):
            trusted(path)
            if not (path.is_file() or path.is_dir()):
                raise RuntimeError('invalid baseline entry')
        token = process_token(pid)
        if token is None:
            raise RuntimeError('login process disappeared')
        self.save(dict(phase='initializing', pid=pid, owner=token))
        try:
            # Keep root inaccessible until seed completion. A partial seed must
            # never become a usable persistent or half-initialized HOME.
            run('/usr/bin/mount', '-t', 'tmpfs', '-o',
                'nosuid,nodev,noswap,mode=0700,size=50%,nr_inodes=256k', 'arch-guest', str(HOME))
            if not mounted():
                raise RuntimeError('tmpfs did not mount')
            shutil.copytree(BASELINE, HOME, dirs_exist_ok=True)
            for path in HOME.rglob('*'):
                os.chown(path, self.uid, self.gid, follow_symlinks=False)
            HOME.chmod(0o700)
            os.chown(HOME, self.uid, self.gid)
            self.save(dict(phase='open', pid=pid, owner=token))
        except BaseException:
            # Never chmod/chown a guest-controlled tree during recovery. If
            # normal unmount fails, keep the reservation and refuse later login.
            if mounted():
                run('/usr/bin/umount', '--', str(HOME))
            HOME.chmod(0o000)
            self.marker.unlink(missing_ok=True)
            raise

    def close(self, pid):
        state = self.state()
        if state.get('owner') != process_token(pid) or state.get('pid') != pid:
            return  # An unrelated failed/parallel login cannot reset this HOME.
        self.save(dict(phase='closed', pid=pid, owner=state['owner']))
        try:
            if not active_sessions(self.uid):
                self.reset()
        except Exception as error:
            # login/PAM can still hold a cwd or file descriptor in HOME until
            # pam_close_session returns. Finish native PAM teardown; the closed
            # lease forces synchronous cleanup before any subsequent admission.
            syslog.syslog(syslog.LOG_INFO, f'arch-guest: close cleanup deferred: {error}')
        # pam_systemd/logind may still be closing the session. The next open
        # retries cleanup synchronously before allowing any guest process.


def main():
    pam = len(sys.argv) == 1
    if pam and os.environ.get('PAM_USER') != 'guest':
        return
    if os.geteuid() != 0:
        raise RuntimeError('root required')
    kind = os.environ.get('PAM_TYPE', '') if pam else sys.argv[1]
    if kind == 'password':
        # Keep the owner-selected account password across temporary sessions.
        # Root provisioning/rotation remains available through native tools.
        if os.getuid() != 0:
            raise RuntimeError('only root may rotate the guest account password')
        return
    if kind == 'account':
        if os.environ.get('PAM_SERVICE') not in ('login', 'systemd-user') or os.environ.get('PAM_RHOST'):
            raise RuntimeError('guest supports local TTY login only')
        return
    if kind not in ('open_session', 'close_session', 'reset', 'verify'):
        raise RuntimeError('usage: arch-guest-session [reset|verify]')
    if pam and (os.environ.get('PAM_SERVICE') != 'login' or os.environ.get('PAM_RHOST')):
        raise RuntimeError('unsupported guest session provider')
    user = identity()
    trusted(HOME.parent)
    if HOME.is_symlink() or not HOME.is_dir():
        raise RuntimeError('unsafe HOME mountpoint')
    RUNTIME.mkdir(mode=0o700, exist_ok=True)
    trusted(RUNTIME)
    lock_path = RUNTIME / 'lock'
    with lock_path.open('a') as lock:
        os.fchmod(lock.fileno(), 0o600)
        fcntl.flock(lock, fcntl.LOCK_EX)
        lifecycle = Lifecycle(user.pw_uid, user.pw_gid)
        if kind == 'open_session':
            lifecycle.open(os.getppid())
        elif kind == 'close_session':
            lifecycle.close(os.getppid())
        elif kind == 'reset':
            lifecycle.reset()
            print('GUEST_RESET=PASS')
        else:
            verify_runtime(user.pw_uid)
            print('GUEST_RUNTIME=PASS')


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print(f'GUEST_ERROR: {error}', file=sys.stderr)
        syslog.syslog(syslog.LOG_ERR, f'arch-guest: {error}')
        sys.exit(1)
