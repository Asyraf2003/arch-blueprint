#!/usr/bin/env python3
"""Native keyring lifecycle; recovery input may live in the approved private repo."""
import fcntl
import hashlib
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import secrets
import stat
import subprocess
import sys

HERE = Path(__file__).resolve().parent
HOME = Path.home()
STATE = HOME / '.local/state/arch-blueprint/keyring'
RECOVERY = STATE / 'recovery.age'
HELPER = HOME / 'bin/.keyring/helper'
DROPIN = HOME / '.config/systemd/user/gnome-keyring-daemon.service.d/10-blueprint-tpm.conf'
KEYRINGS = HOME / '.local/share/keyrings'
CRED = '/etc/credstore.encrypted/zenbook-keyring.cred'
UNIT = 'gnome-keyring-daemon.service'
loader = importlib.machinery.SourceFileLoader('keyring_helper', str(HERE / 'helper'))
spec = importlib.util.spec_from_loader(loader.name, loader)
provider = importlib.util.module_from_spec(spec)
loader.exec_module(provider)


def command(args, data=None):
    result = subprocess.run(args, input=data, capture_output=True, timeout=45)
    if result.returncode:
        # Do not echo subprocess input, credentials or uncontrolled diagnostics.
        raise RuntimeError('native command failed: ' + ' '.join(args[:3]))
    return result.stdout


def systemctl(*args):
    return command(['/usr/bin/systemctl', '--user', *args])


def safe_parents(path):
    for parent in (path, *path.parents):
        if parent.is_symlink():
            raise RuntimeError('symlink refused: ' + str(parent))
        if parent == HOME:
            break


def private_dir(path):
    safe_parents(path)
    path.mkdir(parents=True, exist_ok=True, mode=0o700)
    info = path.stat()
    if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o700:
        raise RuntimeError('private directory must be owned mode0700: ' + str(path))


def exclusive(path, data, mode):
    safe_parents(path)
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, mode)
    with os.fdopen(fd, 'wb') as output:
        os.fchmod(output.fileno(), mode)
        output.write(data)
        output.flush()
        os.fsync(output.fileno())


def preflight():
    if os.getuid() == 0:
        raise RuntimeError('run as operator, not root')
    model = Path('/sys/class/dmi/id/product_name').read_text().strip()
    software_vm = False
    if model == 'ArchBlueprint-Recovery-SoftwareVM':
        virtual = subprocess.run(['systemd-detect-virt', '--vm'], capture_output=True,
                                 text=True, check=False)
        software_vm = virtual.returncode == 0 and virtual.stdout.strip() in {'qemu', 'kvm'}
    if not model.endswith('UM3406GA') and not software_vm:
        raise RuntimeError('requires the mapped UM3406GA host')
    # Baseline paths are intentional; do not create a second XDG vault.
    for key, expected in [('XDG_DATA_HOME', HOME / '.local/share'),
                          ('XDG_CONFIG_HOME', HOME / '.config'),
                          ('XDG_STATE_HOME', HOME / '.local/state')]:
        if os.environ.get(key) and Path(os.environ[key]) != expected:
            raise RuntimeError('non-baseline ' + key)
    command(['/usr/bin/systemd-analyze', 'has-tpm2'])
    command(['/usr/bin/sudo', '-n', 'true'])
    for target, source in [(HELPER, HERE / 'helper'), (DROPIN, HERE / DROPIN.name)]:
        safe_parents(target)
        if target.exists() and target.read_bytes() != source.read_bytes():
            raise RuntimeError('existing target drift; review before replacement: ' + str(target))
    # Foreign overrides can change ownership/startup semantics.
    dropins = systemctl('show', UNIT, '--property=DropInPaths', '--value').decode().split()
    if any(item != str(DROPIN) for item in dropins):
        raise RuntimeError('foreign keyring unit drop-in; review required')


def require_empty_vault():
    safe_parents(KEYRINGS)
    if KEYRINGS.exists() and any(KEYRINGS.iterdir()):
        raise RuntimeError('existing persistent keyring: never initialize over it')
    alias = provider.bus('call', provider.SERVICE, '/org/freedesktop/secrets',
                         'org.freedesktop.Secret.Service', 'ReadAlias', 's', 'default')
    if alias != 'o "/"':
        raise RuntimeError('default collection already exists or is unavailable')


def require_empty_session():
    owner = provider.bus('call', 'org.freedesktop.DBus', '/org/freedesktop/DBus',
                         'org.freedesktop.DBus', 'NameHasOwner', 's', provider.SERVICE)
    if owner == 'b false':
        return  # Fresh target: native apply will start its package-owned daemon.
    if owner != 'b true':
        raise RuntimeError('user session bus ownership is unavailable; defer provider start')
    collections = provider.bus('get-property', provider.SERVICE, '/org/freedesktop/secrets',
                               'org.freedesktop.Secret.Service', 'Collections')
    if collections not in ('ao 1 "/org/freedesktop/secrets/collection/session"',
                            'ao 2 "/org/freedesktop/secrets/collection/session" '
                            '"/org/freedesktop/secrets/collection/login"',
                            'ao 2 "/org/freedesktop/secrets/collection/login" '
                            '"/org/freedesktop/secrets/collection/session"'):
        raise RuntimeError('unexpected collection inventory; review before provider restart')
    items = provider.bus('get-property', provider.SERVICE,
                         '/org/freedesktop/secrets/collection/session',
                         provider.INTERFACE, 'Items')
    if items != 'ao 0':
        raise RuntimeError('session collection holds transient items; defer restart until safe')


def seal(value, replace=False):
    # Root-only temporary ciphertext, same filesystem; link refuses overwriting.
    command(['/usr/bin/sudo', '-n', '/usr/bin/install', '-d', '-m0700',
             '-o', 'root', '-g', 'root', '/etc/credstore.encrypted'])
    temp = command(['/usr/bin/sudo', '-n', '/usr/bin/mktemp',
                    '/etc/credstore.encrypted/.zenbook-keyring.XXXXXX']).decode().strip()
    try:
        command(['/usr/bin/sudo', '-n', '/usr/bin/systemd-creds',
                 '--with-key=tpm2', '--name=zenbook-keyring', 'encrypt', '-', temp], value)
        command(['/usr/bin/sudo', '-n', '/usr/bin/chmod', '0600', temp])
        restored = command(['/usr/bin/sudo', '-n', '/usr/bin/systemd-creds',
                            '--name=zenbook-keyring', '--newline=no', '--no-ask-password',
                            'decrypt', temp, '-'])
        if not secrets.compare_digest(value, restored):
            raise RuntimeError('TPM roundtrip mismatch')
        if replace:
            # Preserve the previous encrypted credential for rollback/review.
            exists = subprocess.run(['/usr/bin/sudo', '-n', 'test', '-e', CRED]).returncode == 0
            if exists:
                backup = CRED + '.previous-' + secrets.token_hex(6)
                command(['/usr/bin/sudo', '-n', '/usr/bin/ln', CRED, backup])
            command(['/usr/bin/sudo', '-n', '/usr/bin/mv', '-T', temp, CRED])
        else:
            command(['/usr/bin/sudo', '-n', '/usr/bin/ln', temp, CRED])
    finally:
        command(['/usr/bin/sudo', '-n', '/usr/bin/rm', '-f', '--', temp])


def enroll():
    require_empty_vault()
    require_empty_session()
    if RECOVERY.exists() or subprocess.run(['/usr/bin/sudo', '-n', 'test', '-e', CRED]).returncode == 0:
        raise RuntimeError('enrollment already started; preserve artifacts and review, do not regenerate')
    public = HOME / '.ssh/id_ed25519.pub'
    safe_parents(public)
    recipient = public.read_text().strip()
    if not recipient.startswith('ssh-ed25519 '):
        raise RuntimeError('expected existing Ed25519 recovery public key')
    value = secrets.token_hex(32).encode()
    armored = command(['/usr/bin/age', '--armor', '--recipient', recipient], value)
    if not armored.startswith(b'-----BEGIN AGE ENCRYPTED FILE-----'):
        raise RuntimeError('encrypted recovery artifact invalid')
    exclusive(RECOVERY, armored, 0o600)
    seal(value)
    del value
    print('KEYRING_RECOVERY=ENCRYPTED_LOCAL_COPY; prepare inputs/keyring in the private credentials repository')


def materialize():
    for target, source, mode in [(HELPER, HERE / 'helper', 0o755),
                                  (DROPIN, HERE / DROPIN.name, 0o644)]:
        if not target.exists():
            exclusive(target, source.read_bytes(), mode)
        else:
            # preflight already requires exact canonical bytes/no symlink.
            target.chmod(mode)
    systemctl('daemon-reload')


def verify():
    preflight()
    provider.password()  # Check TPM availability without printing its value.
    for target, source, mode in [(HELPER, HERE / 'helper', 0o755),
                                  (DROPIN, HERE / DROPIN.name, 0o644)]:
        if not target.exists() or target.read_bytes() != source.read_bytes():
            raise RuntimeError('canonical/live mismatch: ' + str(target))
        if stat.S_IMODE(target.stat().st_mode) != mode:
            raise RuntimeError('mode mismatch: ' + str(target))
    provider.verify()
    systemctl('is-active', UNIT)
    mainpid = systemctl('show', UNIT, '--property=MainPID', '--value').decode().strip()
    owner = provider.bus('call', 'org.freedesktop.DBus', '/org/freedesktop/DBus',
                         'org.freedesktop.DBus', 'GetConnectionUnixProcessID',
                         's', provider.SERVICE)
    if not mainpid.isdecimal() or mainpid == '0' or owner != 'u ' + mainpid:
        raise RuntimeError('Secret Service is not owned by the native unit MainPID')
    credential_stat = command(['/usr/bin/sudo', '-n', '/usr/bin/stat',
                               '--format=%u:%g:%a:%F', CRED]).decode().strip()
    if credential_stat != '0:0:600:regular file':
        raise RuntimeError('TPM credential ownership/mode/type mismatch')
    vault = KEYRINGS / 'login.keyring'
    safe_parents(vault)
    info = vault.stat()
    if info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise RuntimeError('unsafe native vault permissions')
    if not vault.read_bytes().startswith(b'GnomeKeyring\n\r\x00\n'):
        raise RuntimeError('native vault is not encrypted binary format')
    if (not RECOVERY.is_file() or RECOVERY.is_symlink()
            or RECOVERY.stat().st_uid != os.getuid() or RECOVERY.stat().st_mode & 0o077):
        raise RuntimeError('encrypted local recovery artifact missing/unsafe')
    print('KEYRING_TPM=PASS\nKEYRING_NATIVE_ENCRYPTION=PASS\nKEYRING_CANONICAL=PASS')


def apply():
    preflight()
    require_empty_session()
    provider.password()  # No file changes when credential cannot be opened.
    materialize()
    try:
        systemctl('restart', UNIT)
        verify()
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        # Restore stock startup, but keep vault/credential/recovery and helper.
        if DROPIN.exists() and DROPIN.read_bytes() == (HERE / DROPIN.name).read_bytes():
            DROPIN.unlink()
            systemctl('daemon-reload')
            systemctl('reset-failed', UNIT)
            systemctl('restart', UNIT)
        raise RuntimeError('apply failed (' + str(error) +
                           '); stock daemon restored; encrypted data retained for recovery')


def recover():
    preflight()
    safe_parents(RECOVERY)
    private = os.environ.get('ARCH_BLUEPRINT_CREDENTIALS_DIR')
    manifest = Path(private) / 'inputs/keyring/manifest.json' if private else None
    native_identity = HOME / '.ssh/id_ed25519'
    automatic = False
    if manifest and manifest.is_file():
        safe_parents(manifest)
        data = json.loads(manifest.read_text())
        if data.get('schema') != 1 or data.get('envelope') != 'private-age-identity-v1':
            raise RuntimeError('private keyring recovery envelope is not configured')
        if hashlib.sha256(RECOVERY.read_bytes()).hexdigest() != data['recovery_sha256']:
            raise RuntimeError('private/native recovery copy differs; preserve files')
        native_identity = Path(private) / 'inputs/vault/identity.txt'
        safe_parents(native_identity)
        automatic = True
    if not automatic and not sys.stdin.isatty():
        raise RuntimeError('recovery requires operator TTY for SSH private-key passphrase')
    # age can prompt on the controlling TTY; only plaintext stdout is captured.
    result = subprocess.run(['/usr/bin/age', '--decrypt', '--identity',
                             str(native_identity), str(RECOVERY)],
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE if automatic else None, check=False)
    if result.returncode or not provider.re.fullmatch(rb'[0-9a-f]{64}', result.stdout):
        raise RuntimeError('encrypted recovery unavailable/invalid')
    seal(result.stdout, replace=True)
    print('KEYRING_CREDENTIAL=RESEALED; run apply when provider restart is safe')


def disable():
    preflight()
    if DROPIN.exists():
        DROPIN.unlink()
    systemctl('daemon-reload')
    print('KEYRING_AUTO=DISABLED_AT_NEXT_DAEMON_START; vault/credential/recovery retained')


def main():
    actions = {'setup', 'apply', 'verify', 'recover', 'disable'}
    if len(sys.argv) != 2 or sys.argv[1] not in actions:
        raise RuntimeError('usage: reconcile.py setup|apply|verify|recover|disable')
    os.umask(0o077)
    if sys.argv[1] == 'verify':
        verify()
        return
    private_dir(STATE)
    lockpath = STATE / 'lifecycle.lock'
    safe_parents(lockpath)
    with open(lockpath, 'a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if sys.argv[1] == 'setup':
            preflight()
            enroll()
            apply()
        else:
            globals()[sys.argv[1]]()


if __name__ == '__main__':
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, subprocess.TimeoutExpired) as error:
        print('UNAVAILABLE: ' + str(error), file=sys.stderr)
        sys.exit(1)
