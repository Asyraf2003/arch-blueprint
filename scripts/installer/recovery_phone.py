#!/usr/bin/env python3
"""Finite native USB/SFTP paired-opening job; routine operation asks no phrase.

Run from the local PC terminal when executor hardware access is unavailable.
Only a first unpinned phone needs independent public display attestation. The
job never accepts a keyscan as its own approval or exposes routine keys by HTTP.
"""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import uuid
import zipfile

import paired_opening as paired
import recovery_kit as kit
import recovery_opening as emergency

REPO = Path(__file__).resolve().parents[2]


def run(argv, *, timeout=20, **kwargs):
    return subprocess.run(argv, capture_output=True, timeout=timeout, **kwargs)


def good(argv, **kwargs):
    result = run(argv, **kwargs)
    kit.require(result.returncode == 0, Path(argv[0]).name.upper() + '_FAILED')
    return result.stdout


def free_port():
    with socket.socket() as stream:
        stream.bind(('127.0.0.1', 0))
        return stream.getsockname()[1]


def sftp_quote(path):
    return '"' + str(path).replace('\\', '\\\\').replace('"', '\\"') + '"'


def termux_processes(text, uid):
    """Toybox numeric UID and task name; never collect command arguments."""
    result = []
    for line in text.splitlines()[1:]:
        row = line.split()
        if len(row) == 4 and row[0] == str(uid) and row[1].isdigit() and row[2].isdigit():
            result.append({'pid': row[1], 'parent': row[2], 'name': row[3]})
    return result


def termux_foreground(text):
    # Android's focus belongs to DisplayContent, not the windows-only dump.
    focus = re.findall(r'^\s*mCurrentFocus=(.*)$', text, re.M)
    return len(focus) == 1 and re.fullmatch(
        r'Window\{[0-9a-f]+ u0 com\.termux/(?:com\.termux\.app\.TermuxActivity|\.app\.TermuxActivity)\}',
        focus[0].strip()) is not None


def public_code(destination):
    revision = good(['git', '-C', str(REPO), 'rev-parse', 'HEAD']).decode().strip()
    names = good(['git', '-C', str(REPO), 'ls-tree', '-r', '--name-only', revision,
                  '--', 'scripts/installer']).decode().splitlines()
    with zipfile.ZipFile(destination, 'x', compression=zipfile.ZIP_DEFLATED) as archive:
        for name in names:
            if name.endswith('.py'):
                content = good(['git', '-C', str(REPO), 'show', revision + ':' + name])
                archive.writestr(zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0)), content)
    return revision, kit.sha(destination)


def usb_readiness(output, serial):
    states = [line.split()[1] for line in output.decode().splitlines()
              if len(line.split()) >= 2 and line.split()[0] == serial]
    kit.require(len(states) <= 1, 'SELECTED_USB_DEVICE_AMBIGUOUS')
    state = states[0] if states else 'absent'
    kit.require(state != 'unauthorized', 'PHONE_USB_AUTHORIZATION_REQUIRED')
    kit.require(state == 'device', 'SELECTED_USB_DEVICE_UNAVAILABLE')


def source_owner_metadata(profile):
    """Read only the already selected Vault/input owners, never provider env."""
    result = {}
    for name in ('vault_source', 'credentials_source'):
        if profile.get(name):
            path = kit.safe(Path(profile[name]).expanduser())
            result[name] = {'path': str(path), 'present': path.is_dir()}
    credentials = profile.get('credentials_source')
    if credentials:
        source = kit.safe(Path(credentials).expanduser())
        result['legacy_input_presence'] = {name: (source / name).is_file() for name in
            ('inputs/credentials.json', 'inputs/vault/identity.txt', 'inputs/recovery.json')}
    keyring = Path.home() / '.local/share/keyrings'
    result['keyring_directory_present'] = keyring.is_dir()
    if profile.get('vault_source'):
        try:
            compose = kit.safe(Path(profile['vault_source']).expanduser() / 'docker-compose.yml')
            service = profile.get('vault_service', 'vaultwarden')
            ids = good(['docker', 'compose', '-f', str(compose), 'ps', '-q', service], timeout=5).decode().split()
            result['vault_container_candidates'] = len(ids)
            if len(ids) == 1 and re.fullmatch('[0-9a-f]{12,64}', ids[0]):
                selected = good(['docker', 'inspect', '--format',
                    '{{.Id}}\n{{.State.Running}}\n{{.State.Status}}\n{{.Image}}\n{{.Config.Image}}', ids[0]], timeout=5).decode().splitlines()
                mounts = kit.decode(good(['docker', 'inspect', '--format', '{{json .Mounts}}', ids[0]], timeout=5))
                result['vault_instance'] = {'selected_fields': selected, 'mounts': mounts}
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            result['vault_metadata_unavailable'] = type(error).__name__
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--profile', type=Path, default=Path.home() / '.local/state/arch-blueprint/recovery-production/phone-profile.json')
    args = parser.parse_args()
    profile = kit.decode(kit.safe(args.profile).read_bytes())
    kit.require(profile.get('schema') == 1, 'PHONE_PROFILE_INVALID')
    serial = profile['serial']
    kit.require(isinstance(serial, str) and re.fullmatch('[A-Za-z0-9._:-]+', serial), 'PHONE_SELECTION_INVALID')
    paired_path = paired.outside_git(Path(profile['paired']).expanduser())
    emergency_path = paired.outside_git(Path(profile['emergency']).expanduser())
    paired_hash, emergency_hash = profile['paired_manifest_sha256'], profile['emergency_manifest_sha256']
    kit.require(all(isinstance(v, str) and re.fullmatch('[0-9a-f]{64}', v)
                    for v in (paired_hash, emergency_hash)), 'PHONE_PROFILE_HASH_INVALID')
    kit_selection = profile.get('kit')
    if kit_selection is not None:
        kit.require(isinstance(kit_selection, dict) and set(kit_selection) == {'context', 'sha256', 'store'},
                    'PHONE_KIT_PROFILE_INVALID')
        kit_context = kit.profile_context(kit_selection['context'])
        kit.require(re.fullmatch('[0-9a-f]{64}', kit_selection['sha256']), 'PHONE_KIT_PROFILE_INVALID')
        kit_store = paired.outside_git(Path(kit_selection['store']).expanduser())
        current_kit = kit.current(kit_store)
        local_kit = (kit_store / current_kit['archive'] if current_kit is not None
                     and current_kit['archive_sha256'] == kit_selection['sha256'] else None)
        mode = 'push' if paired_path.exists() and emergency_path.exists() and local_kit is not None else 'pull'
    else:
        mode = 'push' if paired_path.exists() and emergency_path.exists() else 'pull'
    if mode == 'push':
        value = paired.verify(paired_path, paired_hash)
        fallback = emergency.inspect(emergency_path, emergency_hash)
        kit.require(value['emergency_manifest_sha256'] == emergency_hash
                    and value['emergency_recipient'] == fallback['recipient'], 'PHONE_EMERGENCY_BINDING_MISMATCH')
    else:
        value = None
    for comm in Path('/proc').glob('[0-9]*/comm'):
        try:
            kit.require(comm.read_text().strip() != 'adb', 'EXISTING_ADB_OWNER_PRESERVED')
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            pass
    for provider in ('adb', 'setpriv', 'ssh-keygen', 'ssh-keyscan', 'sftp', 'age', 'git'):
        kit.require(shutil.which(provider) is not None, 'PHONE_PROVIDER_MISSING')
    hp = runpy.run_path(str(REPO / 'desired/host/zenbook/bin/hp'))
    base = paired.outside_git(Path.home() / '.local/state/arch-blueprint/recovery-production')
    base.mkdir(parents=True, exist_ok=True, mode=0o700)
    root = Path(tempfile.mkdtemp(prefix='phone-pair.', dir=base))
    root.chmod(0o700)
    session = uuid.uuid4().hex
    public = root / 'public'
    public.mkdir(mode=0o700)
    state = {'schema': 1, 'session': session, 'result': 'RUNNING', 'stage': 'PREPARE',
             'mode': mode, 'root': str(root), 'paired_manifest_sha256': paired_hash,
             'emergency_manifest_sha256': emergency_hash, 'requires_phrase': False}

    def save():
        hp['save'](root / 'result.json', state)
        hp['save'](base / 'latest-phone-job.json', {'root': str(root), 'session': session})

    def expired(_signum, _frame):
        raise TimeoutError('PHONE_JOB_EXPIRED')

    signal.signal(signal.SIGALRM, expired)
    signal.signal(signal.SIGTERM, expired)
    signal.alarm(1800)
    env = {k: v for k, v in os.environ.items() if not k.startswith(('ADB_', 'ANDROID_'))}
    adb_port = free_port()
    env.update(ADB_SERVER_SOCKET=f'tcp:127.0.0.1:{adb_port}', ADB_MDNS_AUTO_CONNECT='0',
               ADB_LOCAL_TRANSPORT_MAX_PORT='0', ADB_LIBUSB='0')
    adb_server = http_server = None
    forward = None
    reverse = False
    sftp_options = None
    authenticated = False

    def adb(*commands, timeout=20):
        return good(['adb', '-s', serial, *commands], env=env, timeout=timeout)

    def transfer(batch, timeout=20):
        return run(['sftp', *sftp_options, '-b', '-', account + '@127.0.0.1'],
                   input=batch.encode(), timeout=timeout)

    def checked(batch):
        result = transfer(batch)
        kit.require(result.returncode == 0, 'PAIRED_SFTP_FAILED')

    def phone_shells():
        text = adb('shell', 'ps', '-A', '-o', 'UID,PID,PPID,CMD').decode()
        rows = termux_processes(text, termux_uid)
        state['terminal_processes'] = rows
        return {p['pid'] for p in rows if p['name'].lstrip('-') in ('bash', 'zsh', 'fish', 'sh')}

    def foreground_termux():
        text = adb('shell', 'dumpsys', 'window', 'displays').decode()
        state['terminal_focus'] = [line.strip() for line in text.splitlines() if 'mCurrentFocus=' in line]
        state['termux_foreground'] = termux_foreground(text)
        return state['termux_foreground']

    try:
        client = kit.safe(paired_path.parent / 'transport/client_ed25519')
        client.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        kit.require(client.parent.stat().st_uid == os.geteuid() and client.parent.stat().st_mode & 0o077 == 0,
                    'PC_TRANSPORT_NOT_PRIVATE')
        if not client.exists():
            good(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-C', 'arch-blueprint-paired-client', '-f', str(client)])
        kit.require(client.is_file() and client.stat().st_uid == os.geteuid()
                    and client.stat().st_mode & 0o077 == 0, 'PC_CLIENT_KEY_NOT_PRIVATE')
        from phone_recovery_peer import client_key
        client_public = client_key(good(['ssh-keygen', '-y', '-f', str(client)]).decode().strip())
        revision, code_hash = public_code(public / 'code.zip')
        script = good(['git', '-C', str(REPO), 'show',
                       revision + ':scripts/installer/phone-recovery-bootstrap.sh']).decode()
        for name, replacement in {'CODE_SHA256': code_hash, 'CLIENT_PUBLIC_KEY': client_public,
                                  'PAIRED_SHA256': paired_hash, 'EMERGENCY_SHA256': emergency_hash,
                                  'KIT_SHA256': kit_selection['sha256'] if kit_selection is not None else '',
                                  'SESSION': session, 'MODE': mode}.items():
            script = script.replace('@@' + name + '@@', replacement)
        kit.require('@@' not in script, 'PHONE_BOOTSTRAP_UNRESOLVED')
        emergency.private_write(public / 'start.sh', script.encode())
        good(['bash', '-n', str(public / 'start.sh')])
        adb_server = hp['child'](['adb', '--one-device', serial, '-L', f'tcp:localhost:{adb_port}',
                                  'server', 'nodaemon'], env)
        deadline = time.monotonic() + 6
        while not hp['owned_port'](adb_server.pid, adb_port):
            kit.require(adb_server.poll() is None and time.monotonic() < deadline, 'OWNED_ADB_UNAVAILABLE')
            time.sleep(.1)
        usb_deadline = time.monotonic() + 120
        announced = False
        while True:
            try:
                usb_readiness(good(['adb', 'devices'], env=env), serial)
                break
            except kit.KitError as error:
                if str(error) not in ('PHONE_USB_AUTHORIZATION_REQUIRED', 'SELECTED_USB_DEVICE_UNAVAILABLE'):
                    raise
                kit.require(time.monotonic() < usb_deadline, str(error))
                if not announced:
                    # A nested consumer captures provider output; this bounded
                    # native-device instruction must still reach its owner now.
                    try:
                        with open('/dev/tty', 'w') as terminal:
                            terminal.write('PHONE_ACTION: hubungkan HP ke target/VM, buka kunci dan izinkan USB debugging komputer ini; menunggu120detik.\n')
                    except OSError:
                        pass
                    announced = True
                time.sleep(.5)
        kit.require(adb('get-state').strip() == b'device', 'SELECTED_USB_DEVICE_UNAVAILABLE')
        kit.require(adb('shell', 'am', 'get-current-user').strip() == b'0', 'PHONE_ACTIVE_USER_MISMATCH')
        packages = adb('shell', 'cmd', 'package', 'list', 'packages', '-U', '--user', '0', 'com.termux')
        match = re.search(rb'^package:com\.termux uid:(\d+)\s*$', packages, re.M)
        kit.require(match is not None and 10000 <= int(match[1]) < 100000, 'TERMUX_USER0_UNAVAILABLE')
        termux_uid = int(match[1])
        account = 'u0_a' + str(termux_uid - 10000)
        http_port = free_port()
        http_server = hp['child']([sys.executable, '-m', 'http.server', str(http_port), '--bind',
                                   '127.0.0.1', '--directory', str(public)], env)
        deadline = time.monotonic() + 6
        while not hp['owned_port'](http_server.pid, http_port):
            kit.require(http_server.poll() is None and time.monotonic() < deadline, 'OWNED_HTTP_UNAVAILABLE')
            time.sleep(.1)
        adb('reverse', '--no-rebind', 'tcp:8023', 'tcp:' + str(http_port))
        reverse = True
        forward = int(adb('forward', '--no-rebind', 'tcp:0', 'tcp:48222').strip())
        state.update(stage='START_PHONE', source=revision, forward=forward,
                     owners={'runner': hp['identity'](os.getpid()), 'adb': hp['identity'](adb_server.pid),
                             'http': hp['identity'](http_server.pid)})
        state['source_owner_metadata'] = source_owner_metadata(profile)
        save()
        print('PHONE_JOB_DIRECTORY=' + str(root), flush=True)
        before = phone_shells()
        state['terminal_shells_before'] = sorted(before)
        adb('shell', 'am', 'start', '--user', '0', '-n', 'com.termux/.app.TermuxActivity')
        deadline = time.monotonic() + 8
        while not foreground_termux():
            kit.require(time.monotonic() < deadline, 'TERMUX_FOREGROUND_REQUIRED')
            time.sleep(.3)
        if not phone_shells() - before:
            # Verified Termux0.118.3 native Ctrl+Alt+C creates a new session.
            adb('shell', 'input', 'keycombination', 'KEYCODE_CTRL_LEFT', 'KEYCODE_ALT_LEFT', 'KEYCODE_C')
        deadline = time.monotonic() + 8
        while not (phone_shells() - before) or not foreground_termux():
            kit.require(time.monotonic() < deadline, 'NEW_TERMUX_TERMINAL_REQUIRED')
            time.sleep(.3)
        kit.require(len(phone_shells() - before) == 1, 'AMBIGUOUS_NEW_PHONE_TERMINAL')
        state['terminal_shells_new'] = sorted(phone_shells() - before)
        # Replace only this proven fresh shell. Termux removes successful
        # sessions natively; repeated recovery must not exhaust its eight tabs.
        command = 'exec bash -o pipefail -c ' + shlex.quote(
            'curl -fsS --max-time 20 http://127.0.0.1:8023/start.sh | bash')
        good(['bash', '-n', '-c', command])
        adb('shell', 'input', 'text', shlex.quote(command.replace(' ', '%s')))
        adb('shell', 'input', 'keyevent', 'KEYCODE_ENTER')
        state['stage'] = 'WAIT_PHONE_SSH'
        save()
        deadline = time.monotonic() + 600
        candidate = b''
        while time.monotonic() < deadline:
            scan = run(['ssh-keyscan', '-T', '2', '-t', 'ed25519', '-p', str(forward), '127.0.0.1'], timeout=4)
            lines = [line for line in scan.stdout.splitlines()
                     if re.fullmatch(rb'\[127\.0\.0\.1\]:\d+ ssh-ed25519 [A-Za-z0-9+/=]+', line)]
            if len(lines) == 1:
                candidate = lines[0] + b'\n'
                break
            kit.require(adb_server.poll() is None and http_server.poll() is None, 'OWNED_TRANSPORT_EXITED')
            time.sleep(1)
        kit.require(bool(candidate), 'PHONE_BOOTSTRAP_EXPIRED')
        emergency.private_write(root / 'candidate-host', candidate)
        fingerprint = good(['ssh-keygen', '-lf', str(root / 'candidate-host'), '-E', 'sha256']).decode().split()[1]
        host_public = ' '.join(candidate.decode().split()[1:])
        pinned = profile.get('phone_host_key')
        if pinned is None:
            kit.require(foreground_termux(), 'PHONE_DISPLAY_NOT_TERMUX')
            emergency.private_write(root / 'phone-display.png', adb('exec-out', 'screencap', '-p'))
            state.update(stage='WAIT_DISPLAY_ATTESTATION', candidate_fingerprint=fingerprint,
                         phone_display=str(root / 'phone-display.png'))
            save()
            print('PHONE_PAIRING=WAIT_DISPLAY_ATTESTATION (one-time public pin)', flush=True)
            deadline = time.monotonic() + 600
            attestation = root / 'host-attestation.json'
            while not attestation.exists() and time.monotonic() < deadline:
                time.sleep(.3)
            kit.require(attestation.is_file(), 'PHONE_ATTESTATION_EXPIRED')
            selected = kit.decode(kit.safe(attestation).read_bytes())
            kit.require(selected == {'source': 'authorized-phone-display', 'fingerprint': fingerprint},
                        'PHONE_DISPLAY_FINGERPRINT_MISMATCH')
        else:
            kit.require(pinned == host_public, 'PHONE_HOST_CHANGED')
        alias = 'arch-recovery-' + hashlib.sha256(serial.encode()).hexdigest()[:16]
        emergency.private_write(root / 'known_hosts', (alias + ' ' + host_public + '\n').encode())
        sftp_options = ['-F', '/dev/null', '-P', str(forward), '-i', str(client), '-o', 'HostKeyAlias=' + alias,
                        '-o', 'UserKnownHostsFile=' + str(root / 'known_hosts'), '-o', 'GlobalKnownHostsFile=/dev/null',
                        '-o', 'IdentityAgent=none', '-o', 'IdentitiesOnly=yes', '-o', 'StrictHostKeyChecking=yes',
                        '-o', 'UpdateHostKeys=no', '-o', 'PasswordAuthentication=no', '-o', 'KbdInteractiveAuthentication=no',
                        '-o', 'ConnectTimeout=4', '-o', 'ConnectionAttempts=1', '-o', 'BatchMode=yes']
        checked('get peer-ready.json ' + sftp_quote(root / 'peer-ready.json') + '\n')
        peer = kit.decode((root / 'peer-ready.json').read_bytes())
        kit.require(peer == {'schema': 1, 'session': session, 'mode': mode,
                            'paired_manifest_sha256': paired_hash, 'emergency_manifest_sha256': emergency_hash},
                    'PHONE_PEER_CONTEXT_MISMATCH')
        authenticated = True
        state.update(stage='TRANSFER', phone_host_key=host_public)
        save()
        if mode == 'push':
            batch = 'mkdir paired\nmkdir emergency\n'
            for source, target, names in ((paired_path, 'paired', paired.FILES),
                                           (emergency_path, 'emergency', emergency.FILES)):
                for name in sorted(names):
                    batch += 'put ' + sftp_quote(source / name) + ' ' + target + '/' + name + '\n'
            checked(batch)
        else:
            paired_stage, emergency_stage = root / 'received-paired', root / 'received-emergency'
            paired_stage.mkdir(mode=0o700)
            emergency_stage.mkdir(mode=0o700)
            batch = ''
            for source, target, names in (('paired', paired_stage, paired.FILES),
                                           ('emergency', emergency_stage, emergency.FILES)):
                for name in sorted(names):
                    batch += 'get ' + source + '/' + name + ' ' + sftp_quote(target / name) + '\n'
            checked(batch)
            for folder in (paired_stage, emergency_stage):
                for file in folder.iterdir():
                    file.chmod(0o600)
            paired.publish(paired_stage, paired_path, paired_hash)
            from phone_recovery_peer import capsule_copy
            capsule_copy(emergency_stage, emergency_path, emergency_hash)
            value = paired.verify(paired_path, paired_hash)
            fallback = emergency.inspect(emergency_path, emergency_hash)
            kit.require(value['emergency_manifest_sha256'] == emergency_hash
                        and value['emergency_recipient'] == fallback['recipient'], 'PHONE_EMERGENCY_BINDING_MISMATCH')
        challenge = os.urandom(64)
        emergency.private_write(root / 'challenge', challenge)
        good(['age', '--recipient', value['recipient'], '--output', str(root / 'challenge.age'), str(root / 'challenge')])
        emergency.private_write(root / 'OPENING_CHECK', (session + '\n').encode())
        checked('put ' + sftp_quote(root / 'challenge.age') + ' challenge.age.part\n'
                'rename challenge.age.part challenge.age\nput ' + sftp_quote(root / 'OPENING_CHECK') + ' OPENING_CHECK.part\n'
                'rename OPENING_CHECK.part OPENING_CHECK\n')
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            result = transfer('get result.json ' + sftp_quote(root / 'phone-result.json') + '\n')
            if result.returncode == 0:
                break
            time.sleep(.3)
        kit.require(result.returncode == 0 and (root / 'phone-result.json').is_file(),
                    'PHONE_NATIVE_OPENING_NOT_PROVEN')
        proof = kit.decode((root / 'phone-result.json').read_bytes())
        kit.require(proof == {**peer, 'status': 'PAIRED_PHONE_READY', 'requires_input': False,
                              'recipient': value['recipient'], 'challenge_sha256': hashlib.sha256(challenge).hexdigest()},
                    'PHONE_NATIVE_OPENING_NOT_PROVEN')
        if kit_selection is not None:
            state['stage'] = 'KIT_TRANSFER'
            save()
            if mode == 'push':
                kit.require(kit.sha(local_kit) == kit_selection['sha256'], 'PC_KIT_SELECTION_MISMATCH')
                checked('put ' + sftp_quote(local_kit) + ' kit.age.part\nrename kit.age.part kit.age\n')
            else:
                local_kit = root / 'received-kit.age'
                checked('get kit.age ' + sftp_quote(local_kit) + '\n')
                local_kit.chmod(0o600)
                kit.require(kit.sha(local_kit) == kit_selection['sha256'], 'PC_KIT_SELECTION_MISMATCH')
                kit.promote(local_kit, paired_path / 'identity.txt', kit_store, kit_context)
            request = {'schema': 1, 'session': session, 'sha256': kit_selection['sha256'], 'context': kit_context}
            emergency.private_write(root / 'KIT_CHECK', kit.encoded(request))
            checked('put ' + sftp_quote(root / 'KIT_CHECK') + ' KIT_CHECK.part\nrename KIT_CHECK.part KIT_CHECK\n')
            deadline = time.monotonic() + 90
            while time.monotonic() < deadline:
                result = transfer('get kit-result.json ' + sftp_quote(root / 'kit-result.json') + '\n')
                if result.returncode == 0:
                    break
                time.sleep(.3)
            kit.require(result.returncode == 0, 'PHONE_KIT_PROMOTION_NOT_PROVEN')
            report = kit.decode((root / 'kit-result.json').read_bytes())
            expected_status = 'PHONE_KIT_PROMOTED' if mode == 'push' else 'PHONE_KIT_VERIFIED'
            kit.require({k: report.get(k) for k in peer} == peer and report.get('status') == expected_status
                        and report.get('requires_input') is False and report.get('context') == kit_context
                        and report.get('archive_sha256') == kit_selection['sha256']
                        and report.get('receipt', {}).get('archive_sha256') == kit_selection['sha256'],
                        'PHONE_KIT_RESULT_MISMATCH')
            state.update(pc_kit='PASS', phone_kit='PASS', kit_result=report)
            print('PC_PHONE_RECOVERY_KIT=PASS (selected complete envelope; native no-input opening)', flush=True)
        state.update(result='PASS', stage='DONE', phone_opening='PASS', pc_opening='PASS',
                     phone_host_key=host_public, phone_result=proof)
        print('PAIRED_PC_PHONE_OPENING=PASS (automatic; no phrase input)', flush=True)
    except BaseException as error:
        state.update(result='FAIL', error=(str(error) if isinstance(error, kit.KitError)
                                          else type(error).__name__).replace(serial, '<selected-device>'))
        if state['stage'] in ('START_PHONE', 'WAIT_PHONE_SSH', 'TRANSFER', 'KIT_TRANSFER') and adb_server is not None and adb_server.poll() is None:
            try:
                phone_shells()
                foreground_termux()
                if state['termux_foreground']:
                    emergency.private_write(root / 'phone-failure.png', adb('exec-out', 'screencap', '-p'))
                    state['phone_failure_display'] = str(root / 'phone-failure.png')
            except (OSError, ValueError, subprocess.SubprocessError):
                state['phone_failure_diagnostic'] = 'UNAVAILABLE'
        raise
    finally:
        if authenticated:
            try:
                emergency.private_write(root / 'STOP', (session + '\n').encode())
                stopped = transfer('put ' + sftp_quote(root / 'STOP') + ' STOP.part\nrename STOP.part STOP\n', timeout=6)
                time.sleep(.8)
                scan = run(['ssh-keyscan', '-T', '1', '-t', 'ed25519', '-p', str(forward), '127.0.0.1'], timeout=3)
                state['phone_session_closed'] = stopped.returncode == 0 and not scan.stdout.strip() and adb('get-state').strip() == b'device'
                deadline = time.monotonic() + 3
                fresh = set(state.get('terminal_shells_new', []))
                while fresh & phone_shells() and time.monotonic() < deadline:
                    time.sleep(.1)
                state['owned_terminal_closed'] = bool(fresh) and not (fresh & phone_shells())
            except (OSError, ValueError, subprocess.SubprocessError):
                state['phone_session_closed'] = False
        if forward is not None:
            try:
                adb('forward', '--remove', 'tcp:' + str(forward));state['owned_forward_removed'] = True
            except (OSError, ValueError, subprocess.SubprocessError):
                state['owned_forward_removed'] = False
        if reverse:
            try:
                adb('reverse', '--remove', 'tcp:8023');state['owned_reverse_removed'] = True
            except (OSError, ValueError, subprocess.SubprocessError):
                state['owned_reverse_removed'] = False
        for child in (http_server, adb_server):
            if child is not None:
                if child.poll() is None:
                    child.terminate()
                    try:
                        child.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        child.kill();child.wait(timeout=2)
                else:
                    child.wait()
        state['owned_servers_stopped'] = True
        if state['result'] == 'PASS' and not all(state.get(n) for n in
                ('phone_session_closed', 'owned_forward_removed', 'owned_reverse_removed')):
            state.update(result='PARTIAL', error='OWNED_CLEANUP_NOT_PROVEN')
        if state['result'] == 'PASS' and not state.get('owned_terminal_closed'):
            state.update(result='PARTIAL', error='OWNED_TERMINAL_CLEANUP_NOT_PROVEN')
        # A recovered routine key belongs only in its final private sink.
        for name in ('received-paired', 'received-emergency'):
            folder = root / name
            if folder.is_dir():
                shutil.rmtree(folder)
        save()
        print('PHONE_JOB_RESULT=' + state['result'] + '\nPHONE_JOB_DIRECTORY=' + str(root), flush=True)
        signal.alarm(0)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError, KeyboardInterrupt) as error:
        tag = str(error) if isinstance(error, kit.KitError) else type(error).__name__
        print('RECOVERY_PHONE=FAIL (' + tag + '); values withheld', file=sys.stderr)
        raise SystemExit(1)
