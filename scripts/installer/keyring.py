#!/usr/bin/env python3
"""Import native encrypted keyring data; never initialize or replace an old vault."""
import json
import os
from pathlib import Path, PurePosixPath
import subprocess
import sys

import identity
import payloads
import vault

REPO = Path(__file__).resolve().parents[2]
MAGIC = b'GnomeKeyring\n\r\x00\n'


def inputs(private):
    return staged(private / 'inputs/keyring')


def staged(folder):
    """Validate the native export at an explicit folder without applying it."""
    manifest = folder / 'manifest.json'
    vault.safe(manifest)
    data = json.loads(manifest.read_text())
    if data.get('schema') != 1 or data.get('envelope') != 'private-age-identity-v1':
        raise ValueError('Prepare the existing native keyring with ./start keyring-input')
    contents = {}
    for name, checksum in data['files'].items():
        relative = PurePosixPath(name)
        if relative.is_absolute() or '..' in relative.parts or str(relative) != name:
            raise ValueError('Invalid native keyring recovery path')
        path = folder / 'files' / name
        vault.safe(path)
        content = path.read_bytes()
        if payloads.sha(content) != checksum:
            raise ValueError('Private encrypted keyring file hash differs')
        contents[name] = content
    if (not contents.get('login.keyring', b'').startswith(MAGIC) or len(contents) > 100
            or sum(map(len, contents.values())) > 20 * 1024 * 1024):
        raise ValueError('Existing encrypted native keyring is required')
    recovery = folder / 'recovery.age'
    vault.safe(recovery)
    encrypted = recovery.read_bytes()
    if not encrypted.startswith(b'-----BEGIN AGE ENCRYPTED FILE-----') or payloads.sha(encrypted) != data['recovery_sha256']:
        raise ValueError('Private keyring recovery envelope differs')
    return contents, encrypted, payloads.sha(manifest.read_bytes())


def paths(home):
    state = home / '.local/state/arch-blueprint-install/keyring-import'
    return state, state / 'journal.json'


def restore(private, home, revision):
    contents, encrypted, source = inputs(private)
    state, journal = paths(home)
    vault.safe(journal)
    state.mkdir(parents=True, exist_ok=True, mode=0o700)
    state.chmod(0o700)
    context = {'revision': revision, 'home': str(home), 'uid': os.getuid(), 'gid': os.getgid(), 'source': source}
    transaction = json.loads(journal.read_text()) if journal.exists() else None
    if transaction and transaction['context'] != context:
        raise ValueError('Keyring restore context differs; existing data preserved')
    if transaction and transaction['status'] in ('APPLYING', 'RECOVERY_REQUIRED'):
        payloads.recover(journal, transaction)
    folder = home / '.local/share/keyrings'
    recovery = home / '.local/state/arch-blueprint/keyring/recovery.age'
    wanted = {folder / name: content for name, content in contents.items()}
    wanted[recovery] = encrypted
    if transaction and transaction.get('phase') in ('ACTIVATING', 'ACTIVATED'):
        # The native provider owns mutable encrypted files after handoff. Keep
        # application writes on retry; only the immutable recovery copy is exact.
        for target in wanted:
            observed = payloads.snapshot(target)
            if (not observed or (observed['uid'], observed['gid'], observed['mode'])
                    != (os.getuid(), os.getgid(), 0o600)):
                raise ValueError('Native keyring file is missing/unsafe; preserved')
        if recovery.read_bytes() != encrypted or not (folder / 'login.keyring').read_bytes().startswith(MAGIC):
            raise ValueError('Native keyring/recovery format differs; preserved')
        return
    # Preflight the whole set before writing any old-vault/recovery path.
    if folder.exists():
        vault.safe(folder)
        actual = {path for path in folder.rglob('*') if not path.is_dir()}
        if actual - set(wanted):
            raise ValueError('Unmapped native keyring files exist; preserved')
    items = []
    for target, content in wanted.items():
        observed = payloads.snapshot(target)
        expected = {'sha256': payloads.sha(content), 'mode': 0o600, 'uid': os.getuid(), 'gid': os.getgid()}
        if observed and not payloads.same(observed, expected):
            raise ValueError('Existing keyring/recovery differs; no files overwritten')
        items.append({'target': target, 'content': content, 'before': observed, 'expected': expected})
    if transaction and transaction['status'] == 'COMMITTED':
        return
    for directory in (folder, recovery.parent):
        vault.safe(directory)
        if not directory.exists():
            directory.mkdir(parents=True, mode=0o700)
        if directory == recovery.parent and directory.stat().st_mode & 0o077:
            raise ValueError('Native recovery directory must be private before import')
    transaction = {'schema': 1, 'context': context, 'status': 'APPLYING', 'phase': 'IMPORTING',
                   'resealed': False, 'changes': []}
    payloads.save(journal, transaction)
    operator = {'uid': os.getuid(), 'gid': os.getgid()}
    try:
        for item in items:
            if not payloads.same(item['before'], item['expected']):
                payloads.change(item, home, operator, journal, transaction)
    except Exception:
        payloads.recover(journal, transaction)
        raise
    transaction['status'], transaction['phase'] = 'COMMITTED', 'IMPORTED'
    payloads.save(journal, transaction)


def mark(home, phase):
    _, journal = paths(home)
    vault.safe(journal)
    data = json.loads(journal.read_text())
    if data['status'] != 'COMMITTED':
        raise ValueError('Finish owned keyring import first')
    if phase == 'resealed':
        data['resealed'] = True
    else:
        if not data.get('resealed'):
            raise ValueError('Finish native reseal before provider handoff')
        data['phase'] = phase
    payloads.save(journal, data)


def main(args):
    operator = identity.load()
    home = Path.home()
    if os.geteuid() != operator['uid'] or str(home) != operator['home']:
        raise ValueError('Run as the recorded target user')
    revision = subprocess.check_output(['git', '-C', str(REPO), 'rev-parse', 'HEAD'], text=True).strip()
    recorded = subprocess.check_output(['sudo', 'cat', '/var/lib/arch-blueprint-install/revision'], text=True).strip()
    if revision != recorded:
        raise ValueError('Source differs from recorded target; no keyring changes')
    if args == ['restore']:
        private = Path(os.environ.get('ARCH_BLUEPRINT_CREDENTIALS_DIR', str(home / 'projects/arch-credentials')))
        restore(private, home, revision)
        print('KEYRING_PRIVATE_FILES=PASS')
    elif len(args) == 2 and args[0] == 'mark' and args[1] in ('resealed', 'ACTIVATING', 'ACTIVATED'):
        data = json.loads(paths(home)[1].read_text())
        if data['context']['revision'] != revision or data['context']['home'] != str(home):
            raise ValueError('Keyring journal belongs to another source/target')
        mark(home, args[1])
    elif args == ['reseal-state']:
        data = json.loads(paths(home)[1].read_text())
        print('COMPLETE' if data.get('resealed') else 'PENDING')
    else:
        raise ValueError('Use the bounded keyring entrypoint')


if __name__ == '__main__':
    try:
        main(sys.argv[1:])
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        print('KEYRING_IMPORT=FAIL: prepare inputs/keyring; native data/recovery retained', file=sys.stderr)
        raise SystemExit(1)
