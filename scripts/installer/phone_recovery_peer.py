#!/usr/bin/env python3
"""Foreground native paired-opening receiver in Termux private app storage."""
import argparse
import fcntl
import os
from pathlib import Path
import pwd
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

import paired_opening as paired
import recovery_kit as kit
import recovery_opening as emergency


def client_key(value):
    # OpenSSH -y can include the embedded comment (including user@host).
    # Only native key type/blob enter authorization or the public bootstrap.
    kit.require(isinstance(value, str) and not any(c in value for c in '\n\r\x00'),
                'PHONE_CLIENT_KEY_INVALID')
    fields = value.split()
    key = ' '.join(fields[:2])
    kit.require(re.fullmatch('ssh-ed25519 [A-Za-z0-9+/=]+', key), 'PHONE_CLIENT_KEY_INVALID')
    return key


def capsule_copy(source, destination, expected):
    emergency.inspect(source, expected)
    if destination.exists():
        emergency.inspect(destination, expected)
        return
    # This is encrypted data only; no phrase/decrypted identity is requested.
    destination.mkdir(mode=0o700)
    reserved = destination.stat()
    try:
        for name in ('identity.age', 'recipient.txt', 'manifest.json'):
            emergency.private_write(destination / name, kit.safe(source / name).read_bytes())
        emergency.inspect(destination, expected)
        kit.sync_directory(destination)
        kit.sync_directory(destination.parent)
    except BaseException:
        if destination.exists() and not destination.is_symlink():
            now = destination.stat()
            if (now.st_dev, now.st_ino) == (reserved.st_dev, reserved.st_ino):
                shutil.rmtree(destination)
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, required=True)
    parser.add_argument('--client-public-key', required=True)
    parser.add_argument('--paired-sha256', required=True)
    parser.add_argument('--emergency-sha256', required=True)
    parser.add_argument('--session', required=True)
    parser.add_argument('--mode', choices=('push', 'pull'), required=True)
    parser.add_argument('--kit-sha256', default='')
    parser.add_argument('--port', type=int, default=48222)
    parser.add_argument('--ttl', type=int, default=900)
    args = parser.parse_args()
    kit.require(not args.kit_sha256 or re.fullmatch('[0-9a-f]{64}', args.kit_sha256),
                'PHONE_KIT_SELECTOR_INVALID')
    def interrupted(_signum, _frame):
        raise InterruptedError('PHONE_SESSION_INTERRUPTED')
    signal.signal(signal.SIGINT, interrupted)
    signal.signal(signal.SIGTERM, interrupted)
    kit.require(1 <= args.ttl <= 1800 and 1024 <= args.port <= 65535, 'PHONE_SESSION_LIMIT_INVALID')
    kit.require(re.fullmatch('[0-9a-f]{32}', args.session), 'PHONE_SESSION_INVALID')
    args.client_public_key = client_key(args.client_public_key)
    root = paired.outside_git(args.root)
    root.mkdir(parents=True, exist_ok=True, mode=0o700)
    kit.require(root.stat().st_uid == os.geteuid() and root.stat().st_mode & 0o077 == 0, 'PHONE_ROOT_NOT_PRIVATE')
    transport = kit.safe(root / 'transport')
    transport.mkdir(mode=0o700, exist_ok=True)
    kit.require(transport.stat().st_uid == os.geteuid() and transport.stat().st_mode & 0o077 == 0,
                'PHONE_TRANSPORT_NOT_PRIVATE')
    lockpath = kit.safe(transport / 'phone-session.lock')
    with lockpath.open('a+b') as lock:
        os.fchmod(lock.fileno(), 0o600)
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        host = kit.safe(transport / 'host_ed25519')
        if not host.exists():
            emergency.native(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-C',
                              'arch-blueprint-phone', '-f', str(host)])
        kit.require(host.is_file() and host.stat().st_uid == os.geteuid()
                    and host.stat().st_mode & 0o077 == 0, 'PHONE_HOST_KEY_NOT_PRIVATE')
        public = emergency.native(['ssh-keygen', '-y', '-f', str(host)]).decode().strip()
        with tempfile.TemporaryDirectory(prefix='.phone-session-', dir=root) as temporary:
            work = Path(temporary)
            inbox = work / 'transfer'
            inbox.mkdir(mode=0o700)
            emergency.private_write(work / 'authorized_keys', (args.client_public_key + '\n').encode())
            config = ('Port '+str(args.port)+'\nAddressFamily inet\nListenAddress 127.0.0.1\n'
                      'HostKey '+str(host)+'\nPidFile '+str(work / 'sshd.pid')+'\n'
                      'AuthorizedKeysFile '+str(work / 'authorized_keys')+'\nAllowUsers '+
                      pwd.getpwuid(os.geteuid()).pw_name+'\n'
                      'PasswordAuthentication no\nKbdInteractiveAuthentication no\nStrictModes yes\n'
                      'DisableForwarding yes\nPermitTTY no\nPermitUserRC no\n'
                      'Subsystem sftp internal-sftp\nForceCommand internal-sftp -u 0077 -d '+str(inbox)+'\n')
            sshd = shutil.which('sshd')
            kit.require(sshd is not None, 'PHONE_SSHD_MISSING')
            if not sshd.startswith('/data/data/com.termux/'):
                config += 'UsePAM yes\n'  # Native Linux fixture, absent on Termux.
            emergency.private_write(work / 'sshd_config', config.encode())
            emergency.native([sshd, '-t', '-f', str(work / 'sshd_config')])
            base = {'schema': 1, 'session': args.session, 'mode': args.mode,
                    'paired_manifest_sha256': args.paired_sha256,
                    'emergency_manifest_sha256': args.emergency_sha256}
            if args.mode == 'pull':
                selected = paired.verify(root / 'device-v1', args.paired_sha256)
                fallback = emergency.inspect(root / 'opening-v1', args.emergency_sha256)
                kit.require(selected['emergency_manifest_sha256'] == args.emergency_sha256
                            and selected['emergency_recipient'] == fallback['recipient'], 'PHONE_EMERGENCY_BINDING_MISMATCH')
                shutil.copytree(root / 'device-v1', inbox / 'paired')
                shutil.copytree(root / 'opening-v1', inbox / 'emergency')
                selected_kit = kit.current(root / 'kit-v1')
                selected_archive = root / 'kit-v1' / selected_kit['archive'] if selected_kit is not None else None
                if args.kit_sha256:
                    retained = [p for p in (root / 'kit-v1').glob('kit-*.age')
                                if re.fullmatch('kit-[0-9a-f]{32}\\.age', p.name)
                                and p.is_file() and kit.sha(kit.safe(p)) == args.kit_sha256]
                    kit.require(len(retained) == 1, 'PHONE_SELECTED_KIT_MISSING')
                    selected_archive = retained[0]
                if selected_archive is not None:
                    shutil.copyfile(selected_archive, inbox / 'kit.age')
                    (inbox / 'kit.age').chmod(0o600)
            emergency.private_write(inbox / 'peer-ready.json', kit.encoded(base))
            with (work / 'sshd.log').open('wb') as logfile:
                child = subprocess.Popen(['timeout', '--kill-after=3', str(args.ttl), sshd,
                                          '-D', '-e', '-f', str(work / 'sshd_config')],
                                         stdin=subprocess.DEVNULL, stdout=logfile, stderr=logfile,
                                         start_new_session=True)
                try:
                    time.sleep(.4)
                    kit.require(child.poll() is None, 'PHONE_SSHD_START_FAILED')
                    fingerprint = emergency.native(['ssh-keygen', '-lf', '-', '-E', 'sha256'],
                                                   content=(public+'\n').encode()).decode().split()[1]
                    print('PHONE_FINGERPRINT='+fingerprint+'\nPHONE_SESSION='+args.session+'\nPHONE_PAIRING=READY', flush=True)
                    done = False
                    kit_done = False
                    deadline = time.monotonic() + args.ttl
                    while time.monotonic() < deadline and child.poll() is None:
                        if (inbox / 'STOP').exists():
                            kit.require((inbox / 'STOP').read_text().strip() == args.session,
                                        'PHONE_STOP_SESSION_MISMATCH')
                            break
                        if not done and (inbox / 'OPENING_CHECK').is_file():
                            kit.require((inbox / 'OPENING_CHECK').read_text().strip() == args.session,
                                        'PHONE_CHECK_SESSION_MISMATCH')
                            if args.mode == 'push':
                                paired.publish(inbox / 'paired', root / 'device-v1', args.paired_sha256)
                                capsule_copy(inbox / 'emergency', root / 'opening-v1', args.emergency_sha256)
                            value = paired.verify(root / 'device-v1', args.paired_sha256)
                            fallback = emergency.inspect(root / 'opening-v1', args.emergency_sha256)
                            kit.require(value['emergency_manifest_sha256'] == args.emergency_sha256
                                        and value['emergency_recipient'] == fallback['recipient'], 'PHONE_EMERGENCY_BINDING_MISMATCH')
                            encrypted = kit.safe(inbox / 'challenge.age')
                            restored = work / 'challenge'
                            emergency.native(['age', '--decrypt', '--identity', str(root / 'device-v1/identity.txt'),
                                              '--output', str(restored), str(encrypted)])
                            result = {**base, 'status': 'PAIRED_PHONE_READY', 'requires_input': False,
                                      'recipient': value['recipient'], 'challenge_sha256': kit.sha(restored)}
                            emergency.private_write(inbox / 'result.part', kit.encoded(result))
                            os.rename(inbox / 'result.part', inbox / 'result.json')
                            print('PAIRED_PHONE_OPENING=PASS (automatic; no phrase entry)', flush=True)
                            done = True
                        if done and not kit_done and (inbox / 'KIT_CHECK').is_file():
                            request = kit.decode(kit.safe(inbox / 'KIT_CHECK').read_bytes())
                            kit.require(isinstance(request, dict) and set(request) ==
                                        {'schema', 'session', 'sha256', 'context'} and
                                        request['schema'] == 1 and request['session'] == args.session,
                                        'PHONE_KIT_REQUEST_INVALID')
                            expected = kit.context(request['context'])
                            kit.require(isinstance(request['sha256'], str) and
                                        re.fullmatch('[0-9a-f]{64}', request['sha256']) and
                                        kit.sha(kit.safe(inbox / 'kit.age')) == request['sha256'],
                                        'PHONE_KIT_SELECTION_MISMATCH')
                            kit.require(not args.kit_sha256 or request['sha256'] == args.kit_sha256,
                                        'PHONE_KIT_SELECTION_MISMATCH')
                            # Selection comes from the authenticated caller's
                            # request, independently of the incoming archive.
                            if args.mode == 'push':
                                receipt = kit.promote(inbox / 'kit.age', root / 'device-v1/identity.txt',
                                                      root / 'kit-v1', expected)
                            else:
                                proof = kit.inspect(inbox / 'kit.age', root / 'device-v1/identity.txt', expected)
                                archive = 'kit-' + proof['manifest']['kit_id'] + '.age'
                                kit.require(kit.sha(kit.safe(root / 'kit-v1' / archive)) == request['sha256'],
                                            'PHONE_SELECTED_KIT_MISSING')
                                receipt = {'schema': 1, 'kit_id': proof['manifest']['kit_id'], 'archive': archive,
                                           'archive_sha256': proof['archive_sha256']}
                            from phone_boot_key import publish as publish_boot_reader
                            boot_reader = publish_boot_reader(root, expected, receipt)
                            result = {**base, 'status': 'PHONE_KIT_PROMOTED' if args.mode == 'push' else 'PHONE_KIT_VERIFIED', 'requires_input': False,
                                      'archive_sha256': request['sha256'], 'context': expected,
                                      'receipt': receipt, 'boot_key_reader_available': boot_reader}
                            emergency.private_write(inbox / 'kit-result.part', kit.encoded(result))
                            os.rename(inbox / 'kit-result.part', inbox / 'kit-result.json')
                            print('PHONE_RECOVERY_KIT=PASS (native opening and immutable promotion)', flush=True)
                            kit_done = True
                        time.sleep(.2)
                finally:
                    if child.poll() is None:
                        os.killpg(child.pid, signal.SIGTERM)
                        try:
                            child.wait(timeout=4)
                        except subprocess.TimeoutExpired:
                            os.killpg(child.pid, signal.SIGKILL)
                            child.wait(timeout=3)
                    else:
                        child.wait()
                    print('PHONE_SESSION=CLOSED', flush=True)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        tag = str(error) if isinstance(error, kit.KitError) else type(error).__name__
        print('PAIRED_PHONE=FAIL ('+tag+'); values withheld', file=sys.stderr)
        raise SystemExit(1)
