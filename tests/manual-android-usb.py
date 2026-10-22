#!/usr/bin/env python3
"""Manual C experiment with an authorized Android, native ADB/OpenSSH/age.

No installer or real inputs. USB reverse serves only public bootstrap material;
SFTP starts only after the operator supplies the fingerprint from the phone.
Run as a normal user in a terminal; --metadata selects the proven USB device.
"""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time


def run(argv, *, timeout=15, **kwargs):
    return subprocess.run(argv, capture_output=True, timeout=timeout, **kwargs)


def good(argv, **kwargs):
    result = run(argv, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{Path(argv[0]).name} failed (exit {result.returncode})')
    return result.stdout


def free_port():
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        return listener.getsockname()[1]


def quote(path):
    return '"' + str(path).replace('\\', '\\\\').replace('"', '\\"') + '"'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--metadata', type=Path, required=True)
    args = parser.parse_args()
    if os.geteuid() == 0 or not sys.stdin.isatty():
        raise RuntimeError('Normal-user terminal required')
    def expired(_signum, _frame):
        raise TimeoutError('Bounded experiment expired')
    signal.signal(signal.SIGALRM, expired)
    signal.signal(signal.SIGTERM, expired)
    signal.alarm(1800)
    for name in ('adb', 'setpriv', 'ssh-keygen', 'ssh-keyscan', 'sftp', 'age', 'age-keygen'):
        if not shutil.which(name):
            raise RuntimeError(f'Native provider missing: {name}')
    for comm in Path('/proc').glob('[0-9]*/comm'):
        try:
            if comm.read_text().strip() == 'adb':
                raise RuntimeError('Existing ADB owner: preserve it; check the already-running PC session in the README before starting another runner; no global reset')
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            pass
    serial = json.loads(args.metadata.read_text())['serial']
    if not isinstance(serial, str) or not re.fullmatch(r'[A-Za-z0-9._:-]+', serial):
        raise RuntimeError('Invalid proven device selection')
    hp = runpy.run_path(str(Path(__file__).resolve().parents[1] / 'desired/host/zenbook/bin/hp'))
    base = Path.home() / '.local/state/arch-blueprint/recovery-android'
    base.mkdir(parents=True, exist_ok=True, mode=0o700)
    root = Path(tempfile.mkdtemp(prefix='poco-usb-pair.', dir=base))
    root.chmod(0o700)
    public = root / 'public'
    public.mkdir(mode=0o700)
    state = {'scope': 'dummy manual Android C experiment', 'result': 'RUNNING',
             'cases': {}, 'owned_servers_stopped': False, 'root': str(root)}

    def save():
        path = root / 'result.json'
        path.write_text(json.dumps(state, indent=2) + '\n')
        path.chmod(0o600)

    env = {k: v for k, v in os.environ.items() if not k.startswith(('ADB_', 'ANDROID_'))}
    adb_port = free_port()
    env.update(ADB_SERVER_SOCKET=f'tcp:127.0.0.1:{adb_port}', ADB_MDNS_AUTO_CONNECT='0',
               ADB_LOCAL_TRANSPORT_MAX_PORT='0', ADB_LIBUSB='0')
    adb_server = http_server = None
    forward = None
    reverse = False
    sftp_options = None

    def adb(*commands):
        return good(['/usr/bin/adb', '-s', serial, *commands], env=env)

    def sftp_command(*, known=None, identity=None):
        options = list(sftp_options)
        options += ['-o', 'UserKnownHostsFile=' + str(known or root / 'known_hosts'),
                    '-i', str(identity or root / 'client')]
        return ['sftp', *options, '-b', '-', account + '@127.0.0.1']

    def transfer(batch, *, known=None, identity=None, timeout=15):
        return run(sftp_command(known=known, identity=identity),
                   input=batch.encode(), timeout=timeout)

    def checked_transfer(batch):
        result = transfer(batch)
        if result.returncode:
            (root / 'sftp-error.log').write_bytes(result.stderr)
            raise RuntimeError('SFTP failed; private error retained')

    try:
        for key in ('client', 'other-client', 'wrong-host'):
            good(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '',
                  '-C', 'arch-blueprint-usb-experiment', '-f', str(root / key)])
        good(['age-keygen', '-o', str(root / 'age.key')])
        recipient = good(['age-keygen', '-y', str(root / 'age.key')]).decode().strip()
        script = (Path(__file__).with_name('android-usb-peer.sh')).read_text()
        script = script.replace('@@CLIENT_PUBLIC_KEY@@', (root / 'client.pub').read_text().strip())
        script = script.replace('@@PC_AGE_RECIPIENT@@', recipient)
        (public / 'start.sh').write_text(script)
        good(['bash', '-n', str(public / 'start.sh')])
        adb_server = hp['child'](['/usr/bin/adb', '--one-device', serial, '-L',
                                 f'tcp:localhost:{adb_port}', 'server', 'nodaemon'], env)
        state['adb_pid'] = adb_server.pid
        deadline = time.monotonic() + 5
        while not hp['owned_port'](adb_server.pid, adb_port):
            if adb_server.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError('Owned ADB server not available')
            time.sleep(.1)
        if adb('get-state').strip() != b'device':
            raise RuntimeError('Authorized selected USB device unavailable')
        packages = adb('shell', 'cmd', 'package', 'list', 'packages', '-U', '--user', '0', 'com.termux')
        match = re.search(rb'^package:com\.termux uid:(\d+)\s*$', packages, re.M)
        if not match or not 10000 <= int(match[1]) < 100000:
            raise RuntimeError('Active user0 Termux UID unavailable')
        account = f'u0_a{int(match[1]) - 10000}'
        http_port = free_port()
        http_server = hp['child']([sys.executable, '-m', 'http.server', str(http_port),
                                   '--bind', '127.0.0.1', '--directory', str(public)], env)
        state['http_pid'] = http_server.pid
        deadline = time.monotonic() + 5
        while not hp['owned_port'](http_server.pid, http_port):
            if http_server.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError('Owned public-bootstrap server unavailable')
            time.sleep(.1)
        adb('reverse', '--no-rebind', 'tcp:8023', f'tcp:{http_port}')
        reverse = True
        forward = int(adb('forward', '--no-rebind', 'tcp:0', 'tcp:48222').strip())
        sftp_options = ['-F', '/dev/null', '-P', str(forward),
                        '-o', 'BatchMode=yes', '-o', 'IdentitiesOnly=yes',
                        '-o', 'IdentityAgent=none', '-o', 'StrictHostKeyChecking=yes',
                        '-o', 'GlobalKnownHostsFile=/dev/null', '-o', 'UpdateHostKeys=no',
                        '-o', 'PasswordAuthentication=no', '-o', 'KbdInteractiveAuthentication=no',
                        '-o', 'ConnectTimeout=3', '-o', 'ConnectionAttempts=1']
        state.update(stage='WAIT_PHONE', forward=forward, reverse=8023)
        state['owners'] = {'runner': hp['identity'](os.getpid()),
                           'adb': hp['identity'](adb_server.pid),
                           'http': hp['identity'](http_server.pid)}
        expires_at = time.time() + 900
        state['bootstrap_expires_at'] = datetime.fromtimestamp(expires_at, timezone.utc).isoformat()
        save()
        print(f'PROOF_DIRECTORY={root}', flush=True)
        print('USB_BOOTSTRAP=READY; jalankan blok HP sekarang dan biarkan terminal PC ini terbuka.', flush=True)
        print('USB_BOOTSTRAP_EXPIRES=' + datetime.fromtimestamp(expires_at).astimezone().isoformat(), flush=True)
        print('Jika sesi berakhir, mulai lagi dari perintah PC di README; URL HP lama sudah tidak aktif.', flush=True)
        deadline = time.monotonic() + 900
        candidate = b''
        while time.monotonic() < deadline:
            scan = run(['ssh-keyscan', '-T', '2', '-t', 'ed25519', '-p', str(forward),
                        '127.0.0.1'], timeout=4)
            lines = [line for line in scan.stdout.splitlines()
                     if re.fullmatch(rb'\[127\.0\.0\.1\]:\d+ ssh-ed25519 [A-Za-z0-9+/=]+', line)]
            if len(lines) == 1:
                candidate = lines[0] + b'\n'
                break
            if adb_server.poll() is not None or http_server.poll() is not None:
                raise RuntimeError('Owned transport server exited')
            time.sleep(2)
        if not candidate:
            state.update(stage='BOOTSTRAP_EXPIRED', failure_phase='PHONE_BOOTSTRAP')
            raise RuntimeError('USB_BOOTSTRAP=EXPIRED: start a fresh PC session from the README before the phone block')
        (root / 'candidate_host').write_bytes(candidate)
        fingerprint = good(['ssh-keygen', '-lf', str(root / 'candidate_host'), '-E', 'sha256']).decode().split()[1]
        state.update(stage='WAIT_FINGERPRINT', candidate_fingerprint=fingerprint)
        save()
        print('CANDIDATE_PHONE_FINGERPRINT=' + fingerprint, flush=True)
        answer = input('Masukkan PHONE_FINGERPRINT yang dibaca dari HP (bukan dari candidate PC): ').strip()
        answer = answer.removeprefix('PHONE_FINGERPRINT=')
        if answer != fingerprint:
            raise RuntimeError('Fingerprint differs: no peer enrolled or SFTP attempted')
        (root / 'known_hosts').write_bytes(candidate)
        (root / 'known_hosts').chmod(0o600)
        state['stage'] = 'PHONE_TESTS'
        state['cases']['operator_host_confirmation'] = 'PASS'
        save()
        checked_transfer('get phone-origin.age ' + quote(root / 'phone-origin.age') + '\n'
                         'get phone-recipient.txt ' + quote(root / 'phone-recipient.txt') + '\n')
        good(['age', '-d', '-i', str(root / 'age.key'), '-o', str(root / 'phone-origin.txt'),
              str(root / 'phone-origin.age')])
        if (root / 'phone-origin.txt').read_bytes() != b'arch-blueprint-phone-origin-v1\n':
            raise RuntimeError('Phone-origin plaintext differs')
        state['cases']['phone_encrypt_pc_decrypt'] = 'PASS'
        data = b'Arch Frankenstein dummy PC to Android\x00\xff\n' * 8192
        (root / 'pc-origin.txt').write_bytes(data)
        phone_recipient = (root / 'phone-recipient.txt').read_text().strip()
        if not re.fullmatch(r'age1[023456789acdefghjklmnpqrstuvwxyz]{58}', phone_recipient):
            raise RuntimeError('Phone age recipient invalid')
        good(['age', '-r', phone_recipient, '-o', str(root / 'pc-origin.age'), str(root / 'pc-origin.txt')])
        checked_transfer('put ' + quote(root / 'pc-origin.age') + ' pc-origin.age.part\n'
                         'rename pc-origin.age.part pc-origin.age\n')
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline:
            result = transfer('get pc-origin.sha256 ' + quote(root / 'phone-decrypted.sha256') + '\n')
            if result.returncode == 0:
                break
            time.sleep(1)
        if (root / 'phone-decrypted.sha256').read_text().strip() != hashlib.sha256(data).hexdigest():
            raise RuntimeError('Phone decryption not proven')
        state['cases']['pc_encrypt_phone_decrypt'] = 'PASS'
        (root / 'unknown_hosts').write_text('')
        (root / 'wrong_hosts').write_text(f'[127.0.0.1]:{forward} ' + (root / 'wrong-host.pub').read_text())
        for name, known, identity, required in (
                ('unknown_host_refused', root / 'unknown_hosts', None, b'Host key verification failed'),
                ('changed_host_refused', root / 'wrong_hosts', None, b'HOST IDENTIFICATION HAS CHANGED'),
                ('unenrolled_client_refused', None, root / 'other-client', b'Permission denied')):
            result = transfer('pwd\n', known=known, identity=identity)
            if result.returncode == 0 or required not in result.stderr:
                raise RuntimeError(name + ' not proven')
            state['cases'][name] = 'PASS'
        truncated = (root / 'pc-origin.age').read_bytes()[:-32]
        (root / 'corrupt.age').write_bytes(truncated)
        checked_transfer('put ' + quote(root / 'corrupt.age') + ' corrupt.age.part\n'
                         'rename corrupt.age.part corrupt.age\n')
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline:
            result = transfer('get corrupt-result ' + quote(root / 'corrupt-result') + '\n')
            if result.returncode == 0:
                break
            time.sleep(1)
        if (root / 'corrupt-result').read_text().strip() != 'REFUSED':
            raise RuntimeError('Phone corruption refusal not proven')
        state['cases']['phone_truncated_cipher_refused'] = 'PASS'
        checked_transfer('put ' + quote(root / 'phone-origin.age') + ' last-success.age\n')
        (root / 'large-dummy.txt').write_bytes(os.urandom(8 * 1024 * 1024))
        good(['age', '-r', phone_recipient, '-o', str(root / 'large-dummy.age'),
              str(root / 'large-dummy.txt')])
        command = sftp_command()
        command[1:1] = ['-l', '512']
        interrupted = subprocess.Popen(['setpriv', '--pdeathsig', 'KILL', '--', *command],
                                       stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                                       stderr=subprocess.DEVNULL, start_new_session=True)
        try:
            interrupted.stdin.write(('put ' + quote(root / 'large-dummy.age') +
                                      ' interrupted.age.part\n').encode())
            interrupted.stdin.close()
            time.sleep(2)
            if interrupted.poll() is not None:
                raise RuntimeError('Limited upload exited before interruption')
        finally:
            if interrupted.poll() is None:
                os.killpg(interrupted.pid, signal.SIGTERM)
                try: interrupted.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    os.killpg(interrupted.pid, signal.SIGKILL)
                    interrupted.wait(timeout=2)
            else: interrupted.wait()
        checked_transfer('get interrupted.age.part ' + quote(root / 'partial.age') + '\n'
                         'get last-success.age ' + quote(root / 'previous.age') + '\n')
        partial_size = (root / 'partial.age').stat().st_size
        if not 0 < partial_size < (root / 'large-dummy.age').stat().st_size:
            raise RuntimeError('Interrupted partial upload not proven')
        if (root / 'previous.age').read_bytes() != (root / 'phone-origin.age').read_bytes():
            raise RuntimeError('Previous complete version changed during interruption')
        checked_transfer('put ' + quote(root / 'large-dummy.age') + ' interrupted.age.part\n'
                         'rename interrupted.age.part last-success.age\n'
                         'get last-success.age ' + quote(root / 'retried.age') + '\n')
        if (root / 'retried.age').read_bytes() != (root / 'large-dummy.age').read_bytes():
            raise RuntimeError('Retry differs')
        state['interrupted_partial_bytes'] = partial_size
        state['cases']['interrupted_upload_preserves_previous_and_retry'] = 'PASS'
        state.update(result='PASS', stage='DONE')
        print('ANDROID_USB_CASES=PASS ' + json.dumps(state['cases']), flush=True)
    except BaseException as error:
        state.update(result='FAIL', error=str(error).replace(serial, '<selected-device>'))
        raise
    finally:
        if sftp_options is not None and (root / 'known_hosts').exists():
            try:
                (root / 'STOP').write_text('close dummy session\n')
                stopped = transfer('put ' + quote(root / 'STOP') + ' STOP\n', timeout=6)
                time.sleep(2)
                # The peer script exits and stops only its own child.
                scan = run(['ssh-keyscan', '-T', '1', '-t', 'ed25519', '-p', str(forward),
                            '127.0.0.1'], timeout=3)
                state['phone_session_closed'] = (stopped.returncode == 0 and
                    adb('get-state').strip() == b'device' and not scan.stdout.strip())
            except (OSError, RuntimeError, subprocess.TimeoutExpired):
                state['phone_session_closed'] = False
        if forward is not None:
            try:
                adb('forward', '--remove', f'tcp:{forward}')
                state['owned_forward_removed'] = True
            except (OSError, RuntimeError, subprocess.TimeoutExpired):
                state['owned_forward_removed'] = False
        if reverse:
            try:
                adb('reverse', '--remove', 'tcp:8023')
                state['owned_reverse_removed'] = True
            except (OSError, RuntimeError, subprocess.TimeoutExpired):
                state['owned_reverse_removed'] = False
        for process in (http_server, adb_server):
            if process is not None:
                if process.poll() is None:
                    process.terminate()
                    try: process.wait(timeout=3)
                    except subprocess.TimeoutExpired: process.kill(); process.wait(timeout=2)
                else: process.wait()
        state['owned_servers_stopped'] = True
        if state['result'] == 'PASS' and not all(state.get(name) for name in
                ('phone_session_closed', 'owned_forward_removed', 'owned_reverse_removed')):
            state.update(result='PARTIAL', error='Native cases passed; owned resource cleanup not proven')
        save()
        print('CLEANUP=' + json.dumps({k: state.get(k) for k in
              ('owned_servers_stopped', 'phone_session_closed',
               'owned_forward_removed', 'owned_reverse_removed')}), flush=True)
        print('ANDROID_USB_INTEROPERABILITY=' + state['result'], flush=True)
        print('PROOF_DIRECTORY=' + str(root), flush=True)
        signal.alarm(0)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired, KeyboardInterrupt) as exc:
        print('ANDROID_USB_INTEROPERABILITY=FAIL: ' + str(exc), file=sys.stderr)
        sys.exit(1)
