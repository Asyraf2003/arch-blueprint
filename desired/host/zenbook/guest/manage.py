#!/usr/bin/python3
"""Explicit Arch guest apply/verify/rollback; secret input is never repository data."""
import argparse
import base64
import fcntl
import getpass
import grp
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import pwd
import re
import shlex
import shutil
import stat
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parent))
import session

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
HOST = HERE.parent
STATE = Path('/var/lib/arch-blueprint/guest')
HELPER = Path('/usr/local/libexec/arch-guest-session')
SHARED_STARTUP = Path('/usr/local/libexec/arch-blueprint-openbox-shared')
NS = '{http://openbox.org/3.4/rc}'
ET.register_namespace('', NS[1:-1])
ACCOUNT_GATE = ('account [success=1 default=ignore] pam_succeed_if.so quiet user != guest\n'
                'account requisite pam_exec.so /usr/local/libexec/arch-guest-session\n')
SESSION_GATE = ('session [success=1 default=ignore] pam_succeed_if.so quiet user != guest\n'
                'session requisite pam_exec.so /usr/local/libexec/arch-guest-session\n')
PASSWORD_GATE = ('password [success=1 default=ignore] pam_succeed_if.so quiet user != guest\n'
                 'password requisite pam_exec.so /usr/local/libexec/arch-guest-session\n')


def features():
    policy = json.loads((HERE / 'features.json').read_text())
    scripts = {p.name for p in (HOST / 'bin').iterdir() if p.is_file()}
    shared, private = set(policy['shared_scripts']), set(policy['private_scripts'])
    missing = (shared | private) - scripts
    if shared & private or missing:
        raise ValueError(f'invalid guest script policy: overlap={sorted(shared & private)}, missing={sorted(missing)}')
    # Capturing operator files must not require guest-policy enrollment. Only
    # explicitly shared files enter the guest; every new companion stays private.
    for name in sorted(scripts - shared - private):
        policy['private_scripts'][name] = 'Operator file; not explicitly shared with guest'
    return policy


def allowed(command, policy):
    args = shlex.split(command)
    if not args:
        return False
    program = args[0]
    if program.startswith(('~/bin/', '~/.local/bin/')):
        name = Path(program).name
        if name not in policy['shared_scripts']:
            return False
        if name == 'zenbook-shortcut':
            return len(args) == 2 and args[1] in policy['shared_shortcut_domains']
        return True
    if program == 'systemctl':
        return args[1:] in (['reboot'], ['poweroff'], ['suspend'])
    return program in policy['shared_commands']


def render_openbox(text, policy):
    text = text.replace('/home/asyraf/', '~/')
    root = ET.fromstring(text)
    def filter_bindings(parent):
        for binding in list(parent):
            if binding.tag != NS + 'keybind':
                continue
            filter_bindings(binding)
            direct = binding.findall(NS + 'action')
            nodes = [node for action in direct for node in action.iter(NS + 'command')]
            # Classify the actual guest command, then omit the owner-only
            # logging dispatcher. It is never an arbitrary guest execute rule.
            for node in nodes:
                node.text = (node.text or '').removeprefix('~/bin/zenbook-shortcut _exec ')
            if any(not allowed(node.text, policy) for node in nodes) or (
                    not direct and not binding.findall(NS + 'keybind')):
                parent.remove(binding)
    filter_bindings(root.find(NS + 'keyboard'))
    keyboard = root.find(NS + 'keyboard')
    binding = ET.SubElement(keyboard, NS + 'keybind', key='W-S-x')
    ET.SubElement(binding, NS + 'action', name='Exit')
    return ET.tostring(root, encoding='unicode') + '\n'


def safe_relative(name):
    path = PurePosixPath(name)
    if path.is_absolute() or '..' in path.parts or not path.parts:
        raise ValueError('unsafe baseline path')
    return Path(name)


def build_baseline(destination):
    policy = features()
    destination.mkdir(mode=0o755)
    def put(relative, data, mode=0o644):
        target = destination / safe_relative(relative)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        target.chmod(mode)
    for name in policy['shared_scripts']:
        target = '.local/bin/' if name == 'secure-launch' else 'bin/'
        put(target + name, (HOST / 'bin' / name).read_bytes(), 0o755)
    for source, target in policy['shared_files'].items():
        source_path = REPO / safe_relative(source)
        if source_path.is_symlink() or not source_path.is_file():
            raise ValueError('shared source must be a regular canonical file')
        put(target, source_path.read_bytes())
    for name, target, mode in [('bash_profile', '.bash_profile', 0o644),
                               ('bashrc', '.bashrc', 0o644), ('xinitrc', '.xinitrc', 0o755),
                               ('autostart', '.config/openbox/autostart', 0o755)]:
        put(target, (HERE / name).read_bytes(), mode)
    put('.config/openbox/rc.xml', render_openbox((HOST / 'openbox/rc.xml').read_text(), policy).encode())
    put('.config/openbox/menu.xml', b'''<?xml version="1.0"?>
<openbox_menu xmlns="http://openbox.org/3.4/menu">
<menu id="root-menu" label="Guest">
<item label="Terminal"><action name="Execute"><command>alacritty</command></action></item>
<item label="Browser"><action name="Execute"><command>~/.local/bin/secure-launch brave</command></action></item>
<item label="Files"><action name="Execute"><command>thunar</command></action></item>
<item label="Logout (reset next login)"><action name="Exit"/></item>
</menu></openbox_menu>
''')
    put('README-guest.txt', b'Guest: temporary local session. HOME is reset at every login.\nLogout: Super+Shift+X. All personal logins/files in HOME will be discarded.\n')
    for name in ('Downloads', 'Documents', 'Pictures', 'pictures', 'Desktop', '.cache/tmp', '.local/share', '.local/state'):
        (destination / name).mkdir(parents=True, exist_ok=True)
    # Modes must be deterministic even when sudo preserved a restrictive umask.
    for path in [destination, *destination.rglob('*')]:
        if path.is_dir():
            path.chmod(0o755)


def pam_candidate(text, kind):
    line = {'account': ACCOUNT_GATE, 'session': SESSION_GATE, 'password': PASSWORD_GATE}[kind]
    if text.count(line) == 1:
        # Remove and reinsert to verify placement against current native anchors.
        original = text
        if pam_candidate(text.replace(line, ''), kind) != original:
            raise ValueError('managed PAM gate moved')
        return text
    remaining = text.replace(ACCOUNT_GATE, '').replace(SESSION_GATE, '').replace(PASSWORD_GATE, '')
    if 'arch-guest-session' in remaining:
        raise ValueError('unrecognized guest PAM hook')
    lines = text.splitlines(keepends=True)
    if kind in ('account', 'password'):
        indices = [i for i, value in enumerate(lines) if re.match(r'^-?' + kind + r'\s', value)]
    else:
        indices = [i for i, value in enumerate(lines)
                   if re.fullmatch(r'session\s+include\s+system-local-login\s*\n?', value)]
        if len(indices) != 1:
            raise ValueError('login session include absent/ambiguous')
    if not indices:
        raise ValueError('native PAM account anchor absent')
    lines.insert(indices[0], line)
    return ''.join(lines)


def system_auth_candidate(text):
    return pam_candidate(pam_candidate(text, 'account'), 'password')


def atomic_file(path, data, mode):
    path.parent.mkdir(parents=True, exist_ok=True)
    session.trusted(path.parent)
    if path.is_symlink():
        raise RuntimeError(f'refusing symlink: {path}')
    fd, temporary = tempfile.mkstemp(prefix='.guest-', dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as stream:
            stream.write(data)
            os.fchmod(stream.fileno(), mode)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
        directory = os.open(path.parent, os.O_DIRECTORY)
        try:
            os.fsync(directory)
        finally:
            os.close(directory)
    finally:
        Path(temporary).unlink(missing_ok=True)


class Deployment:
    def __init__(self):
        STATE.mkdir(parents=True, mode=0o700, exist_ok=True)
        session.trusted(STATE)
        self.record = STATE / 'deployment.json'
        self.data = json.loads(self.record.read_text()) if self.record.exists() else {'files': {}}

    def save(self):
        atomic_file(self.record, json.dumps(self.data).encode(), 0o600)

    def install(self, path, data, mode=0o644):
        path = Path(path)
        key = str(path)
        if path.is_symlink():
            raise RuntimeError(f'refusing symlink: {path}')
        if key not in self.data['files']:
            old = None
            if path.exists():
                session.trusted(path)
                info = path.stat()
                old = dict(content=base64.b64encode(path.read_bytes()).decode(),
                           mode=stat.S_IMODE(info.st_mode))
            self.data['files'][key] = {'old': old}
            self.save()  # Preserve original before replacing it, even on crash.
        item = self.data['files'][key]
        current = path.read_bytes() if path.exists() else b''
        digest = hashlib.sha256(current).hexdigest()
        if item.get('installed') and digest not in (item['installed'], item.get('pending'), hashlib.sha256(data).hexdigest()):
            raise RuntimeError(f'local edit conflicts with managed guest payload: {path}')
        # Journal the pending digest BEFORE rename for interrupted-apply recovery.
        item['pending'] = hashlib.sha256(data).hexdigest()
        self.save()
        atomic_file(path, data, mode)
        item['installed'] = item.pop('pending')
        self.save()


def account_matches(user):
    if user.pw_uid < 1000 or user.pw_uid == pwd.getpwnam('asyraf').pw_uid or (
            user.pw_dir, user.pw_shell) != ('/home/guest', '/bin/bash'):
        raise RuntimeError('existing guest identity conflict')
    if grp.getgrgid(user.pw_gid).gr_name != 'guest' or os.getgrouplist('guest', user.pw_gid) != [user.pw_gid]:
        raise RuntimeError('guest must have only its private primary group')


def ensure_account(deployment):
    try:
        user = pwd.getpwnam('guest')
    except KeyError:
        deployment.data['account_managed'] = True
        deployment.save()
        session.run('/usr/bin/useradd', '-M', '-U',
                    '-d', '/home/guest', '-s', '/bin/bash', 'guest')
        user = pwd.getpwnam('guest')
    if not deployment.data.get('account_managed'):
        raise RuntimeError('refusing to adopt an unmanaged existing guest account')
    if deployment.data.get('rolled_back'):
        if user.pw_dir != '/home/guest' or user.pw_shell != '/usr/bin/nologin':
            raise RuntimeError('rolled-back guest identity conflict')
        session.run('/usr/bin/usermod', '-s', '/bin/bash', 'guest')
        user = pwd.getpwnam('guest')
        deployment.data = {'account_managed': True, 'files': {}}
        deployment.save()
    account_matches(user)
    return user


def file_payloads(uid, pam):
    result = {
        HELPER: ((HERE / 'session.py').read_bytes(), 0o755),
        Path('/etc/arch-blueprint/guest-features.json'): ((HERE / 'features.json').read_bytes(), 0o644),
        Path('/etc/arch-blueprint/guest.nft'): (f'''add table inet arch_guest
flush table inet arch_guest
add chain inet arch_guest output {{ type filter hook output priority -10; policy accept; }}
add rule inet arch_guest output meta skuid {uid} fib daddr type local reject
'''.encode(), 0o600),
        Path('/etc/systemd/system/arch-guest-firewall.service'): ((HERE / 'arch-guest-firewall.service').read_bytes(), 0o644),
        Path('/etc/polkit-1/rules.d/00-arch-guest.rules'): ((HERE / '50-arch-guest.rules').read_bytes(), 0o644),
        Path('/etc/udev/rules.d/70-arch-guest-uaccess.rules'): ((HERE / '70-arch-guest-uaccess.rules').read_bytes(), 0o644),
        Path('/etc/ssh/sshd_config.d/40-arch-guest.conf'): (b'DenyUsers guest\n', 0o644),
        Path('/etc/dbus-1/system.d/80-arch-guest-bluetooth.conf'): ((HERE / '80-arch-guest-bluetooth.conf').read_bytes(), 0o644),
        Path('/usr/local/libexec/arch-guest-bluetooth-device'): ((HERE / 'bluetooth-device').read_bytes(), 0o755),
        Path('/usr/share/polkit-1/actions/org.archblueprint.guest.bluetooth.policy'): ((HERE / 'org.archblueprint.guest.bluetooth.policy').read_bytes(), 0o644),
        Path('/etc/security/limits.d/99-arch-guest.conf'): ((HERE / '99-arch-guest.conf').read_bytes(), 0o644),
        Path(f'/etc/systemd/system/user@{uid}.service.d/50-arch-guest.conf'): (b'[Service]\nLimitCORE=0\n', 0o644),
    }
    result.update({path: (text.encode(), 0o644) for path, text in pam.items()})
    for service, directory in features()['private_socket_directories'].items():
        if not re.fullmatch(r'[a-z0-9-]+\.service', service) or not re.fullmatch(r'/run/[a-z0-9-]+', directory):
            raise ValueError('unsafe private socket policy')
        result[Path('/etc/systemd/system') / (service + '.d') / '50-arch-guest.conf'] = (
            ('[Service]\nExecStartPre=+/usr/bin/setfacl -m u:guest:--- -- ' + directory + '\n').encode(), 0o644)
    return result


def operator_private():
    path = Path('/home/asyraf')
    if path.is_symlink() or path.stat().st_uid != pwd.getpwnam('asyraf').pw_uid or stat.S_IMODE(path.stat().st_mode) != 0o700:
        raise RuntimeError('operator HOME must remain operator-owned mode 0700')


def verify_no_sudo():
    session.run('/usr/bin/visudo', '-c')
    result = subprocess.run(['/usr/bin/sudo', '-n', '-l', '-U', 'guest'],
                            text=True, capture_output=True, check=False,
                            env={'PATH': '/usr/bin', 'LC_ALL': 'C'})
    # Native sudo can return 0 when root successfully lists an empty privilege
    # set. Require its explicit denial; exit status alone is not proof either way.
    denial = (result.stdout + result.stderr).strip()
    if result.returncode not in (0, 1) or not re.fullmatch(
            r'User guest is not allowed to run sudo on [^\n]+\.', denial):
        raise RuntimeError('guest sudo authority is allowed or could not be proven absent')


def apply(password_stdin=False):
    operator_private()
    policy = features()
    del policy
    # Validate all package-owned anchors and generated baseline before mutation.
    pam = {Path('/etc/pam.d/system-auth'): system_auth_candidate(Path('/etc/pam.d/system-auth').read_text()),
           Path('/etc/pam.d/login'): pam_candidate(Path('/etc/pam.d/login').read_text(), 'session')}
    with tempfile.TemporaryDirectory(prefix='arch-guest-build-') as temp:
        built = Path(temp) / 'home'
        build_baseline(built)
        deployment = Deployment()
        user = ensure_account(deployment)
        verify_no_sudo()
        lifecycle = session.Lifecycle(user.pw_uid, user.pw_gid)
        if lifecycle.busy() or session.guest_processes(user.pw_uid):
            raise RuntimeError('guest active; apply refused')
        if session.mounted():
            lifecycle.reset()
        session.HOME.mkdir(mode=0o000, exist_ok=True)
        session.trusted(session.HOME)
        if list(session.HOME.iterdir()):
            raise RuntimeError('nonempty disk HOME; refusing adoption')
        session.HOME.chmod(0o000)
        password_state = session.run('/usr/bin/passwd', '-S', 'guest').split()[1]
        if password_stdin:
            password = sys.stdin.readline().rstrip('\n')
        elif password_state != 'P':
            password = getpass.getpass('Set the owner-selected guest password: ')
            if password != getpass.getpass('Confirm guest password: '):
                raise ValueError('password confirmation differs')
        else:
            password = None
        if password is not None and (not password or any(c in password for c in ':\r\n\x00')):
            raise ValueError('invalid password input')
        # Shared desktop ownership is independent of the guest account. Keep
        # this common artifact on guest rollback so operator startup stays valid.
        atomic_file(SHARED_STARTUP, (HOST / 'openbox/autostart-shared').read_bytes(), 0o755)
        for path, (data, mode) in file_payloads(user.pw_uid, pam).items():
            deployment.install(path, data, mode)
        # Atomic baseline selection. No live guest HOME is modified by apply.
        parent = session.BASELINE.parent
        parent.mkdir(parents=True, exist_ok=True)
        session.trusted(parent)
        candidate, previous = parent / 'guest-home.new', parent / 'guest-home.previous'
        if candidate.exists():
            session.trusted(candidate)
            shutil.rmtree(candidate)
        shutil.copytree(built, candidate)
        if previous.exists():
            session.trusted(previous)
            shutil.rmtree(previous)
        if session.BASELINE.exists():
            session.trusted(session.BASELINE)
            session.BASELINE.rename(previous)
        candidate.rename(session.BASELINE)
        session.run('/usr/bin/loginctl', 'disable-linger', 'guest')
        session.run('/usr/bin/systemctl', 'daemon-reload')
        session.run('/usr/bin/busctl', '--system', 'call', 'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'ReloadConfig')
        session.run('/usr/bin/systemctl', 'enable', '--now', 'arch-guest-firewall.service')
        # enable --now does not rerun an active oneshot after a UID/config edit.
        session.run('/usr/bin/nft', '-f', '/etc/arch-blueprint/guest.nft')
        for directory in features()['private_socket_directories'].values():
            if Path(directory).exists():
                session.run('/usr/bin/setfacl', '-m', 'u:guest:---', '--', directory)
        session.run('/usr/bin/udevadm', 'control', '--reload')
        session.run('/usr/bin/udevadm', 'trigger', '--action=change', '--subsystem-match=misc', '--sysname-match=rfkill')
        session.firewall_ready(user.pw_uid)
        session.private_sockets(user.pw_uid)
        if password is not None:
            session.run('/usr/bin/chpasswd', input=f'guest:{password}\n')
            del password
        verify()
        print('GUEST_APPLY=PASS')


def verify():
    operator_private()
    session.trusted(SHARED_STARTUP)
    if SHARED_STARTUP.read_bytes() != (HOST / 'openbox/autostart-shared').read_bytes() or stat.S_IMODE(SHARED_STARTUP.stat().st_mode) != 0o755:
        raise RuntimeError('shared desktop startup differs')
    user = pwd.getpwnam('guest')
    account_matches(user)
    if session.run('/usr/bin/passwd', '-S', 'guest').split()[1] != 'P':
        raise RuntimeError('guest password not usable')
    if Path('/var/lib/systemd/linger/guest').exists():
        raise RuntimeError('guest lingering enabled')
    for name, kind in [('system-auth', 'account'), ('login', 'session')]:
        path = Path('/etc/pam.d') / name
        candidate = system_auth_candidate(path.read_text()) if kind == 'account' else pam_candidate(path.read_text(), kind)
        if candidate != path.read_text():
            raise RuntimeError('guest PAM gate missing')
    pam = {Path('/etc/pam.d') / name: (Path('/etc/pam.d') / name).read_text() for name in ('system-auth', 'login')}
    for path, (data, mode) in file_payloads(user.pw_uid, pam).items():
        session.trusted(path)
        if path.read_bytes() != data or stat.S_IMODE(path.stat().st_mode) != mode:
            raise RuntimeError(f'installed payload differs: {path}')
    session.firewall_ready(user.pw_uid)
    session.verify_runtime(user.pw_uid)
    # Reject every allowed sudo command, including narrow service/admin rules.
    # First validate policy so a parser/permission error is not mistaken for a
    # successful proof that this account has no sudo authority.
    verify_no_sudo()
    with tempfile.TemporaryDirectory(prefix='arch-guest-verify-') as temp:
        candidate = Path(temp) / 'home'
        build_baseline(candidate)
        expected = {p.relative_to(candidate) for p in candidate.rglob('*')}
        actual = {p.relative_to(session.BASELINE) for p in session.BASELINE.rglob('*')}
        if expected != actual:
            raise RuntimeError('baseline file set differs')
        for relative in expected:
            installed = session.BASELINE / relative
            session.trusted(installed)
            if installed.is_file() and installed.read_bytes() != (candidate / relative).read_bytes():
                raise RuntimeError(f'baseline differs: {relative}')
    print('GUEST_VERIFY=PASS')


def rollback():
    deployment = Deployment()
    if deployment.data.get('rolled_back'):
        print('GUEST_ROLLBACK=PASS already rolled back')
        return
    if not deployment.data.get('account_managed'):
        raise RuntimeError('no managed guest deployment')
    user = pwd.getpwnam('guest')
    account_matches(user)
    lifecycle = session.Lifecycle(user.pw_uid, user.pw_gid)
    lifecycle.reset()  # Never roll back an active guest or alter operator HOME.
    # Lock login BEFORE removing its required PAM gate or service firewall.
    session.run('/usr/bin/usermod', '-L', '-s', '/usr/bin/nologin', 'guest')
    for name, item in deployment.data['files'].items():
        path = Path(name)
        if path.exists():
            session.trusted(path)
            if hashlib.sha256(path.read_bytes()).hexdigest() not in (item.get('installed'), item.get('pending')):
                raise RuntimeError(f'rollback conflicts with later edits: {path}')
    if Path('/etc/systemd/system/arch-guest-firewall.service').exists():
        session.run('/usr/bin/systemctl', 'disable', '--now', 'arch-guest-firewall.service')
    tables = json.loads(session.run('/usr/bin/nft', '-j', 'list', 'tables'))
    if any(item.get('table', {}).get('name') == 'arch_guest' and item['table'].get('family') == 'inet' for item in tables['nftables']):
        session.run('/usr/bin/nft', 'delete', 'table', 'inet', 'arch_guest')
    for directory in features()['private_socket_directories'].values():
        if Path(directory).exists():
            session.run('/usr/bin/setfacl', '-x', 'u:guest', '--', directory)
    # Restore native PAM before removing its helper, preserving operator login.
    files = sorted(deployment.data['files'].items(), key=lambda pair: '/pam.d/' not in pair[0])
    for name, item in files:
        path = Path(name)
        if item['old'] is None:
            path.unlink(missing_ok=True)
        else:
            atomic_file(path, base64.b64decode(item['old']['content']), item['old']['mode'])
    for path in (session.BASELINE, session.BASELINE.with_name('guest-home.previous')):
        if path.exists():
            session.trusted(path)
            shutil.rmtree(path)
    session.run('/usr/bin/systemctl', 'daemon-reload')
    session.run('/usr/bin/busctl', '--system', 'call', 'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'ReloadConfig')
    deployment.data['rolled_back'] = True
    deployment.save()
    print('GUEST_ROLLBACK=PASS account retained locked to avoid UID reuse')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('apply', 'verify', 'rollback', 'build'))
    parser.add_argument('--password-stdin', action='store_true', help='read password from a private FD, never argv')
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.action == 'build':
        if args.output is None:
            parser.error('build requires --output (must not exist)')
        build_baseline(args.output)
        return
    if os.geteuid() != 0 or not Path('/etc/arch-release').exists():
        raise RuntimeError('root on Arch Linux required')
    session.RUNTIME.mkdir(mode=0o700, exist_ok=True)
    session.trusted(session.RUNTIME)
    with (session.RUNTIME / 'lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if args.action == 'apply':
            apply(args.password_stdin)
        elif args.action == 'verify':
            verify()
        else:
            rollback()


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print(f'GUEST_ERROR: {error}', file=sys.stderr)
        sys.exit(1)
