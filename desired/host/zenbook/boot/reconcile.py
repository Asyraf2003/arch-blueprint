#!/usr/bin/env python3
"""Explicit native boot reconstruction; never reboots or removes password slots.

stage backs up native inputs/header and builds UKIs; enroll requests the SSD
passphrase in a local masked dialog; activate selects the verified direct UKI.
Generated keys, headers, machine identities and receipts stay outside Git.
"""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import resource
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
STATE = Path('/var/lib/arch-blueprint/boot')
PUBLIC = Path('/etc/kernel/pcr-public-key.pem')
PRIVATE = Path('/etc/kernel/pcr-private-key.pem')
IMAGES = ('arch-linux.efi', 'arch-linux-lts.efi')


def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def output(*args):
    return run(*args, capture_output=True, text=True).stdout.strip()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def atomic(path, data, mode=0o644):
    path = Path(path)
    if path.is_symlink():
        raise RuntimeError('refusing symlink: '+str(path))
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temporary = tempfile.mkstemp(prefix='.'+path.name+'.', dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as stream:
            os.fchmod(stream.fileno(), mode)
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        Path(temporary).replace(path)
    finally:
        Path(temporary).unlink(missing_ok=True)


def root_identity():
    root = output('findmnt', '-n', '-o', 'SOURCE', '/')
    if not root.startswith('/dev/mapper/'):
        raise RuntimeError('root must be the existing LUKS mapper, not a guessed disk')
    name = Path(root).name
    if not re.fullmatch(r'[a-zA-Z0-9_.+-]+', name):
        raise RuntimeError('invalid mapper name')
    status = output('cryptsetup', 'status', name)
    match = re.search(r'^\s*device:\s*(/dev/\S+)\s*$', status, re.M)
    if not match:
        raise RuntimeError('cannot identify existing encrypted root device')
    device = str(Path(match[1]).resolve())
    uuid = output('cryptsetup', 'luksUUID', device)
    if not re.fullmatch(r'[a-f0-9-]{36}', uuid):
        raise RuntimeError('root must have a valid LUKS UUID')
    return dict(mapper=name, device=device, uuid=uuid)


def metadata(device):
    return json.loads(output('cryptsetup', 'luksDump', '--dump-json-metadata', device))


def password_slots(data):
    token_slots = {str(s) for token in data['tokens'].values() for s in token.get('keyslots', [])}
    return set(data['keyslots'])-token_slots


def cmdline(identity):
    uuid = identity['uuid']
    return (f"rd.luks.name={uuid}={identity['mapper']} root=/dev/mapper/{identity['mapper']} rw "
            f"rd.luks.options={uuid}=tpm2-device=auto\n").encode()


def config_files(identity):
    files = {Path('/etc/mkinitcpio.conf'): (HERE/'mkinitcpio.conf').read_bytes(),
             Path('/etc/kernel/cmdline'): cmdline(identity),
             Path('/etc/kernel/uki.conf'): (HERE/'uki.conf').read_bytes()}
    for kernel in ('linux', 'linux-lts'):
        files[Path('/etc/mkinitcpio.d')/(kernel+'.preset')] = (HERE/(kernel+'.preset')).read_bytes()
    return files


def receipt():
    return json.loads((STATE/'current.json').read_text())


def save(data):
    atomic(STATE/'current.json', (json.dumps(data, indent=2)+'\n').encode(), 0o600)


def sections(path):
    import pefile
    image = pefile.PE(str(path), fast_load=True)
    try:
        if image.FILE_HEADER.Machine != 0x8664 or image.OPTIONAL_HEADER.Subsystem != 10:
            raise RuntimeError('not an x86_64 EFI application')
        return {s.Name.rstrip(b'\0').decode(): s.get_data()[:s.Misc_VirtualSize] for s in image.sections}
    finally:
        image.close()


def verify_images(identity):
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.asymmetric import padding
    public = serialization.load_pem_public_key(PUBLIC.read_bytes())
    for name in IMAGES:
        image = Path('/boot/EFI/Linux')/name
        parts = sections(image)
        for section in ('.linux', '.initrd', '.cmdline', '.pcrsig', '.pcrpkey'):
            if not parts.get(section):
                raise RuntimeError('missing UKI section '+section)
        if parts['.cmdline'].rstrip(b'\0').split() != cmdline(identity).split():
            raise RuntimeError('wrong root or TPM options in UKI')
        if parts['.pcrpkey'].rstrip(b'\0\n') != PUBLIC.read_bytes().rstrip(b'\n'):
            raise RuntimeError('wrong PCR policy public key')
        signatures = json.loads(parts['.pcrsig'].rstrip(b'\0'))
        if len(signatures.get('sha256', [])) != 4:
            raise RuntimeError('expected four signed boot phases')
        for signature in signatures['sha256']:
            import base64
            if signature['pcrs'] != [11]:
                raise RuntimeError('expected signed PCR11 policy')
            public.verify(base64.b64decode(signature['sig']), bytes.fromhex(signature['pol']),
                          padding.PKCS1v15(), hashes.SHA256())
        # A valid signature must describe these actual PE sections, not just
        # some other kernel previously signed by the same policy key.
        with tempfile.TemporaryDirectory(prefix='verify-uki-', dir=STATE) as temp:
            measure = ['/usr/lib/systemd/systemd-measure', 'policy-digest', '--bank=sha256',
                       '--public-key='+str(PUBLIC)]
            for section in ('.linux', '.initrd', '.osrel', '.cmdline', '.uname', '.sbat', '.pcrpkey'):
                path = Path(temp)/section
                path.write_bytes(parts[section])
                measure.append('--'+section[1:]+'='+str(path))
            expected = json.loads(output(*measure))
            if sorted(s['pol'] for s in expected['sha256']) != sorted(s['pol'] for s in signatures['sha256']):
                raise RuntimeError('signed PCR policy does not match UKI contents')
        kernel = 'linux-lts' if '-lts' in name else 'linux'
        if parts['.linux'] != Path('/boot/vmlinuz-'+kernel).read_bytes():
            raise RuntimeError('UKI does not contain the native kernel')
        if parts['.initrd'] != Path('/boot/initramfs-'+kernel+'.img').read_bytes():
            raise RuntimeError('UKI does not contain the native initramfs')
        initrd = output('lsinitcpio', '/boot/initramfs-'+kernel+'.img')
        if 'pcr-private-key.pem' in initrd:
            raise RuntimeError('private PCR signing key must never be embedded in initramfs')
        for required in ('systemd-cryptsetup', 'libcryptsetup-token-systemd-tpm2.so',
                         'systemd-pcrphase-initrd.service'):
            if required not in initrd:
                raise RuntimeError('missing initramfs dependency: '+required)
        version = parts['.uname'].rstrip(b'\0\n').decode()
        if 'tpm_crb' not in initrd and output('modinfo', '-k', version, '-F', 'filename', 'tpm_crb') != '(builtin)':
            raise RuntimeError('TPM CRB driver missing from kernel/initramfs')
        print('UKI_CONTENT_AND_PCR_SIGNATURES=PASS '+name)


def stage():
    identity = root_identity()
    if output('findmnt', '-n', '-o', 'FSTYPE', '/boot') != 'vfat':
        raise RuntimeError('/boot must be the mounted ESP')
    if not Path('/sys/firmware/efi').is_dir():
        raise RuntimeError('native UEFI required')
    run('systemd-analyze', 'has-tpm2', stdout=subprocess.DEVNULL)
    before = metadata(identity['device'])
    if not password_slots(before):
        raise RuntimeError('keep an existing password recovery slot')
    files = config_files(identity)
    if (STATE/'current.json').exists():
        current = receipt()
        previous_state = current['state']
        if current['identity'] != identity:
            raise RuntimeError('root identity changed; preserve existing recovery state')
        for path in files:
            if not path.is_file() or sha(path.read_bytes()) != current['configs'][str(path)]:
                raise RuntimeError('preserving modified native input: '+str(path))
        if not PRIVATE.is_file() or sha(PUBLIC.read_bytes()) != current['public_sha256']:
            raise RuntimeError('PCR key identity changed')
    else:
        previous_state = 'PREPARING'
        if PRIVATE.exists() or PUBLIC.exists():
            raise RuntimeError('existing PCR keys need explicit ownership review')
        backup = Path(tempfile.mkdtemp(prefix='before-', dir=STATE))
        backup.chmod(0o700)
        paths = [*files, PRIVATE, PUBLIC, Path('/boot/loader/loader.conf')]
        paths += [Path('/boot/EFI/Linux')/n for n in IMAGES]
        paths += [Path('/boot/loader/entries')/('arch-blueprint'+suffix+'.conf') for suffix in ('', '-lts')]
        old = {}
        for i, path in enumerate(paths):
            if path.is_symlink():
                raise RuntimeError('preserving symlink: '+str(path))
            old[str(path)] = dict(content=str(i), mode=path.stat().st_mode & 0o777) if path.exists() else None
            if path.exists():
                atomic(backup/str(i), path.read_bytes(), 0o600)
        atomic(backup/'before.json', json.dumps(old, indent=2).encode(), 0o600)
        atomic(backup/'efibootmgr.txt', output('efibootmgr', '-v').encode(), 0o600)
        run('cryptsetup', 'luksHeaderBackup', identity['device'], '--header-backup-file', str(backup/'luks.header'))
        (backup/'luks.header').chmod(0o600)
        Path('/etc/kernel').mkdir(exist_ok=True)
        run('openssl', 'genpkey', '-algorithm', 'RSA', '-pkeyopt', 'rsa_keygen_bits:3072',
            '-out', str(PRIVATE), stderr=subprocess.DEVNULL)
        PRIVATE.chmod(0o600)
        run('openssl', 'pkey', '-in', str(PRIVATE), '-pubout', '-out', str(PUBLIC))
        PUBLIC.chmod(0o644)
        current = dict(identity=identity, backup=str(backup), recovery_slots=sorted(password_slots(before)),
                       public_sha256=sha(PUBLIC.read_bytes()), state='PREPARING')
    for path, data in files.items():
        atomic(path, data)
    current['configs'] = {str(p): sha(data) for p, data in files.items()}
    save(current)
    run('mkinitcpio', '-p', 'linux', '-p', 'linux-lts')
    verify_images(identity)
    current['state'] = 'STAGED' if previous_state == 'PREPARING' else previous_state
    if current['state'] == 'ACTIVE':
        tracked = json.loads((Path(current['backup'])/'before.json').read_text())
        current['deployed'] = {p:sha(Path(p).read_bytes()) if Path(p).exists() else None for p in tracked}
    save(current)
    print('BOOT_STAGED=PASS; FALLBACK_ENTRIES_UNCHANGED; BACKUP='+current['backup'])


def enroll():
    data = receipt()
    if data['identity'] != root_identity() or data['state'] not in ('STAGED', 'ENROLLED', 'ACTIVE'):
        raise RuntimeError('stage native boot inputs first')
    verify_images(data['identity'])
    before = metadata(data['identity']['device'])
    matches = [v for v in before['tokens'].values() if v.get('type') == 'systemd-tpm2']
    if matches:
        if not data.get('token') or str(data['token']) not in before['tokens']:
            raise RuntimeError('preserve previously enrolled TPM token; review ownership first')
        print('TPM_TOKEN=REUSED')
        return
    uid = int(os.environ['SUDO_UID'])
    import pwd
    account = pwd.getpwuid(uid)
    args = ['runuser', '-u', account.pw_name, '--', 'env', 'DISPLAY='+os.environ.get('DISPLAY', ':0'),
            'XAUTHORITY='+account.pw_dir+'/.Xauthority', 'XDG_RUNTIME_DIR=/run/user/'+str(uid),
            'DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/'+str(uid)+'/bus',
            'zenity', '--password', '--title=Arch Blueprint — Auto-unlock SSD',
            '--text=Masukkan PASSPHRASE SSD yang Anda ketik saat BOOT sebelum login Linux. Bukan password akun Linux. Input sebelumnya belum cocok dengan LUKS. Slot recovery tetap dipertahankan; jangan kirim passphrase di chat.']
    prompt = subprocess.run(args, capture_output=True, timeout=600)
    if prompt.returncode:
        raise RuntimeError('local SSD passphrase entry canceled/unavailable; nothing enrolled')
    secret = prompt.stdout.removesuffix(b'\n')
    if not secret:
        raise RuntimeError('empty passphrase refused')
    fd = os.memfd_create('blueprint-luks-enrollment', os.MFD_ALLOW_SEALING)
    os.fchmod(fd, 0o600)
    try:
        os.write(fd, secret)
        del secret, prompt
        os.lseek(fd, 0, 0)
        fcntl.fcntl(fd, fcntl.F_ADD_SEALS, fcntl.F_SEAL_WRITE | fcntl.F_SEAL_GROW | fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_SEAL)
        key = '/proc/self/fd/'+str(fd)
        # Prove that the existing recovery password still works before adding.
        run('cryptsetup', 'open', '--test-passphrase', '--key-slot', data['recovery_slots'][0],
            '--key-file', key, data['identity']['device'], pass_fds=(fd,))
        # Direct UEFI UKI has no external command line/credential measurements:
        # PCR12 must be zero. Pin it explicitly, not to today's bootloader value.
        run('systemd-cryptenroll', data['identity']['device'], '--unlock-key-file='+key,
            '--tpm2-device=auto', '--tpm2-with-pin=no', '--tpm2-pcrs=7:sha256+12:sha256='+'0'*64,
            '--tpm2-public-key='+str(PUBLIC), '--tpm2-public-key-pcrs=11', pass_fds=(fd,))
    finally:
        os.close(fd)
    after = metadata(data['identity']['device'])
    if not set(data['recovery_slots']) <= password_slots(after):
        raise RuntimeError('recovery slot changed unexpectedly')
    new = set(after['tokens'])-set(before['tokens'])
    if len(new) != 1 or after['tokens'][next(iter(new))].get('type') != 'systemd-tpm2':
        raise RuntimeError('new TPM token not uniquely identified')
    data.update(token=next(iter(new)), state='ENROLLED')
    save(data)
    print('TPM_ENROLLMENT=PASS; RECOVERY_PASSWORD_RETAINED; NATIVE_REBOOT_PROOF=PENDING')


def activate():
    data = receipt()
    verify_images(data['identity'])
    if data['identity'] != root_identity() or data['state'] not in ('ENROLLED', 'ACTIVE'):
        raise RuntimeError('enroll TPM before boot promotion')
    meta = metadata(data['identity']['device'])
    if meta['tokens'].get(str(data['token']), {}).get('type') != 'systemd-tpm2':
        raise RuntimeError('owned TPM token missing')
    if not set(data['recovery_slots']) <= password_slots(meta):
        raise RuntimeError('recovery slot missing')
    for suffix in ('', '-lts'):
        title = 'Arch Blueprint'+(' LTS recovery' if suffix else '')
        body = f'title {title}\nefi /EFI/Linux/arch-linux{suffix}.efi\n'
        atomic(Path('/boot/loader/entries')/('arch-blueprint'+suffix+'.conf'), body.encode())
    atomic(Path('/boot/loader/loader.conf'), b'default arch-blueprint.conf\ntimeout 0\neditor no\n')
    esp = output('findmnt', '-n', '-o', 'SOURCE', '/boot')
    parent = '/dev/'+output('lsblk', '-n', '-o', 'PKNAME', esp)
    part = output('lsblk', '-n', '-o', 'PARTN', esp)
    entries = output('efibootmgr', '-v')
    existing = re.findall(r'^Boot([0-9A-F]{4})\*? Arch Blueprint\s+.*\\EFI\\Linux\\arch-linux\.efi', entries, re.M)
    if not existing:
        data['created_firmware_entry'] = True
        run('efibootmgr', '--create', '--disk', parent, '--part', part,
            '--label', 'Arch Blueprint', '--loader', '\\EFI\\Linux\\arch-linux.efi')
        entries = output('efibootmgr', '-v')
        existing = re.findall(r'^Boot([0-9A-F]{4})\*? Arch Blueprint\s+.*\\EFI\\Linux\\arch-linux\.efi', entries, re.M)
    if len(existing) != 1:
        raise RuntimeError('direct UKI firmware entry not unique')
    order = re.search(r'^BootOrder: (.+)$', entries, re.M)[1].split(',')
    run('efibootmgr', '--bootorder', ','.join([existing[0]]+[i for i in order if i != existing[0]]))
    run('efibootmgr', '--timeout', '0')
    if 'loader_variables' not in data:
        data['loader_variables'] = {}
        for name in ('LoaderEntryDefault', 'LoaderConfigTimeout'):
            path = Path('/sys/firmware/efi/efivars')/(name+'-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f')
            data['loader_variables'][name] = path.read_bytes()[4:].decode('utf-16-le').rstrip('\0') if path.exists() else ''
        save(data)
    run('bootctl', 'set-timeout', '0')
    run('bootctl', 'set-default', 'arch-blueprint.conf')
    data.update(state='ACTIVE', firmware_entry=existing[0])
    tracked = json.loads((Path(data['backup'])/'before.json').read_text())
    data['deployed'] = {p:sha(Path(p).read_bytes()) if Path(p).exists() else None for p in tracked}
    data['firmware_order'] = re.search(r'^BootOrder: (.+)$', output('efibootmgr'), re.M)[1]
    save(data)
    print('DIRECT_ARCH_BLUEPRINT_BOOT=CONFIGURED; BOOT_MENU=HIDDEN; REBOOT_PROOF=PENDING')


def rollback():
    data = receipt()
    if data['identity'] != root_identity() or data['state'] != 'ACTIVE':
        raise RuntimeError('rollback requires this active deployment and encrypted root')
    backup = Path(data['backup'])
    if backup.parent != STATE or not backup.name.startswith('before-'):
        raise RuntimeError('invalid native recovery directory')
    before = json.loads((backup/'before.json').read_text())
    for name, digest in data['deployed'].items():
        path = Path(name)
        actual = sha(path.read_bytes()) if path.exists() else None
        if path.is_symlink() or actual != digest:
            raise RuntimeError('preserving changed boot state: '+name)
    current = output('efibootmgr')
    if re.search(r'^BootOrder: (.+)$', current, re.M)[1] != data['firmware_order']:
        raise RuntimeError('preserving changed firmware order')
    original_efi = (backup/'efibootmgr.txt').read_text()
    order = re.search(r'^BootOrder: (.+)$', original_efi, re.M)[1]
    # Select the retained original boot path before restoring its files. Never
    # restore a LUKS header over a newer keyslot or remove a recovery password.
    run('efibootmgr', '--bootorder', order)
    for name, saved in before.items():
        path = Path(name)
        if saved is None:
            path.unlink(missing_ok=True)
        else:
            atomic(path, (backup/saved['content']).read_bytes(), saved['mode'])
    for name, command in (('LoaderEntryDefault', 'set-default'), ('LoaderConfigTimeout', 'set-timeout')):
        run('bootctl', command, data['loader_variables'][name])
    timeout = re.search(r'^Timeout: ([0-9]+) seconds$', original_efi, re.M)
    if timeout:
        run('efibootmgr', '--timeout', timeout[1])
    if data.get('created_firmware_entry'):
        run('efibootmgr', '--bootnum', data['firmware_entry'], '--delete-bootnum')
    data['state'] = 'ROLLED_BACK'
    save(data)
    print('BOOT_ROLLBACK=PASS; ORIGINAL_PASSWORD_AND_ADDED_TPM_SLOT_RETAINED; NO_REBOOT')


def verify():
    data = receipt()
    if root_identity() != data['identity']:
        raise RuntimeError('wrong active encrypted root')
    for path, wanted in config_files(data['identity']).items():
        if Path(path).read_bytes() != wanted:
            raise RuntimeError('canonical boot input differs: '+str(path))
    if PRIVATE.stat().st_mode & 0o777 != 0o600 or sha(PUBLIC.read_bytes()) != data['public_sha256']:
        raise RuntimeError('PCR signing key identity/permissions differ')
    verify_images(data['identity'])
    meta = metadata(data['identity']['device'])
    if not set(data['recovery_slots']) <= password_slots(meta):
        raise RuntimeError('recovery password missing')
    token = meta['tokens'].get(str(data.get('token')), {})
    if token.get('type') != 'systemd-tpm2' or token.get('tpm2-pcrs') != [7, 12] or token.get('tpm2_pubkey_pcrs') != [11]:
        raise RuntimeError('TPM policy does not match intended boot boundary')
    if data['state'] == 'ACTIVE':
        entries = output('efibootmgr', '-v')
        first = re.search(r'^BootOrder: ([0-9A-F]{4})', entries, re.M)[1]
        if first != data['firmware_entry']:
            raise RuntimeError('direct Blueprint UKI is not first in firmware order')
        line = re.search(r'^Boot'+re.escape(first)+r'\*? Arch Blueprint\s+(.+)$', entries, re.M)
        if not line or '\\EFI\\Linux\\arch-linux.efi' not in line[1]:
            raise RuntimeError('wrong primary EFI application')
        loader = Path('/boot/loader/loader.conf').read_text().splitlines()
        if 'timeout 0' not in loader or 'default arch-blueprint.conf' not in loader:
            raise RuntimeError('fallback loader does not select Blueprint without menu')
    print('BOOT_INPUTS_AND_TPM_POLICY=PASS; CURRENT_STATE='+data['state'])


def reconstruct():
    data = receipt()
    if data['state'] not in ('ENROLLED', 'ACTIVE'):
        raise RuntimeError('initial stage/enrollment/promotion is still incomplete')
    if any(not p.exists() or p.read_bytes() != body for p, body in config_files(data['identity']).items()):
        stage()
    verify()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('stage', 'enroll', 'activate', 'verify', 'reconstruct', 'rollback'))
    args = parser.parse_args()
    if os.geteuid() != 0:
        raise RuntimeError('requires native root access for explicit boot reconstruction')
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    os.umask(0o077)
    STATE.mkdir(parents=True, exist_ok=True, mode=0o700)
    with (STATE/'lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        globals()[args.action]()


if __name__ == '__main__':
    main()
