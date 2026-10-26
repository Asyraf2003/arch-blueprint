#!/usr/bin/env python3
"""Explicit local Phone display of the already selected first-boot disk input."""
import hashlib
import os
from pathlib import Path
import sys
import tempfile

import recovery_kit as kit

LAUNCHER = b'''import hashlib,json,runpy,sys
from pathlib import Path
if not sys.stdin.isatty() or not sys.stdout.isatty():
    raise SystemExit('BOOT_KEY=LOCAL_TTY_REQUIRED; values withheld')
try:
    root=Path(__file__).absolute().parent
    selection=json.loads((root/'phone-kit-selection.json').read_text())
    version=selection['reader_sha256']
    if len(version)!=64 or any(c not in '0123456789abcdef' for c in version): raise ValueError()
    folder=root/'kit-reader'/version
    paths=[folder/'phone_boot_key.py',folder/'recovery_kit.py']
    for p in [root/'phone-kit-selection.json',*paths]:
        if any(x.is_symlink() for x in (p,*p.parents)): raise ValueError()
    if hashlib.sha256(paths[0].read_bytes()+b'\\0'+paths[1].read_bytes()).hexdigest()!=version: raise ValueError()
    sys.path.insert(0,str(folder))
    runpy.run_path(str(paths[0]))['show'](root,selection)
except (OSError,ValueError,KeyError,TypeError):
    raise SystemExit('BOOT_KEY=FAILED; selected packet required; values withheld')
'''


def publish(root, context, receipt):
    """Public reader code plus policy from the authenticated selected caller."""
    context = kit.context(context)
    if set(context['required_owners']) != kit.OWNERS:
        return False
    own = Path(__file__).read_bytes()
    core = Path(kit.__file__).read_bytes()
    version = hashlib.sha256(own + b'\0' + core).hexdigest()
    root = kit.safe(root)
    destination = kit.safe(root / 'kit-reader' / version)
    launcher = kit.safe(root / 'boot-key.py')
    if launcher.exists():
        kit.require(launcher.read_bytes() == LAUNCHER, 'PHONE_BOOT_READER_CONFLICT')
    kit.private_directories(destination)
    for name, content in (('phone_boot_key.py', own), ('recovery_kit.py', core)):
        path = kit.safe(destination / name)
        if path.exists():
            kit.require(path.read_bytes() == content, 'PHONE_BOOT_READER_CONFLICT')
        else:
            with path.open('xb') as stream:
                os.fchmod(stream.fileno(), 0o600); stream.write(content)
                stream.flush(); os.fsync(stream.fileno())
    if not launcher.exists():
        with launcher.open('xb') as stream:
            os.fchmod(stream.fileno(), 0o600); stream.write(LAUNCHER)
            stream.flush(); os.fsync(stream.fileno())
    selection = {**receipt, 'context': context, 'reader_sha256': version}
    fd, name = tempfile.mkstemp(prefix='.phone-kit-selection-', dir=root)
    try:
        with os.fdopen(fd, 'wb') as stream:
            os.fchmod(stream.fileno(), 0o600); stream.write(kit.encoded(selection))
            stream.flush(); os.fsync(stream.fileno())
        os.replace(name, kit.safe(root / 'phone-kit-selection.json'))
        kit.sync_directory(root)
    finally:
        Path(name).unlink(missing_ok=True)
    return True


def show(root, selection):
    kit.require(sys.stdin.isatty() and sys.stdout.isatty(), 'BOOT_KEY_LOCAL_TTY_REQUIRED')
    root = kit.safe(root)
    kit.require(root.stat().st_uid == os.geteuid() and root.stat().st_mode & 0o077 == 0,
                'PHONE_ROOT_NOT_PRIVATE')
    context = kit.context(selection['context'])
    kit.require(set(context['required_owners']) == kit.OWNERS, 'COMPLETE_RECOVERY_SELECTION_REQUIRED')
    kit.current(root / 'kit-v1')  # Preserve the independent latest pointer/drift guard.
    receipt = {k: selection[k] for k in ('schema', 'kit_id', 'archive', 'archive_sha256')}
    kit.require(receipt['schema'] == 1 and isinstance(receipt['kit_id'], str)
                and len(receipt['kit_id']) == 32 and all(c in '0123456789abcdef' for c in receipt['kit_id'])
                and receipt['archive'] == 'kit-' + receipt['kit_id'] + '.age', 'PHONE_BOOT_SELECTION_MISMATCH')
    with tempfile.TemporaryDirectory(prefix='.boot-input-', dir=root) as temporary:
        proof = kit.inspect(root / 'kit-v1' / receipt['archive'], root / 'device-v1/identity.txt',
                            context, _materialize=Path(temporary))
        kit.require(proof['archive_sha256'] == selection['archive_sha256'], 'PHONE_BOOT_SELECTION_MISMATCH')
        data = kit.decode((Path(temporary) / 'credentials/inputs/credentials.json').read_bytes())
        value = data['identity']['luks_passphrase']
        kit.require(isinstance(value, str) and value and not any(c in value for c in '\x00\r\n'),
                    'BOOT_INPUT_INVALID')
        # This is an explicit display to its owner, outside SSH/HTTP/stdout/logs.
        with open('/dev/tty', 'w') as terminal:
            terminal.write('\nKunci disk target untuk boot pertama/sebelum TPM siap:\n' + value + '\n')
            terminal.write('Ketik pada prompt disk target; jangan kirim ke chat atau Git.\n')
            terminal.flush()
