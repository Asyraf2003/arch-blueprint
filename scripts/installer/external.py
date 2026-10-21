#!/usr/bin/env python3
"""Recover referenced external payloads whose source is not canonical. No guessing."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import sys

from private import atomic_json, safe

REPO = Path(__file__).resolve().parents[2]


def required(repo):
    for reference, name, destination, mode in json.loads((repo / 'scripts/installer/external.json').read_text()):
        # Obsolete references do not become permanent installer requirements.
        if name in (repo / reference).read_text():
            yield name, destination, int(mode, 8)


def run(mode, repo=REPO, home=None):
    home = home or Path.home()
    receipt_path = home / '.local/state/arch-blueprint-install/external-receipt.json'
    receipt = json.loads(receipt_path.read_text()) if receipt_path.exists() else {}
    for name, path, permissions in required(repo):
        destination = safe(home / path)
        if mode == 'apply' and not destination.is_file():
            print(f'Canonical configuration requires {name}; its source is not in Git.')
            source = input('Recovery file path (blank keeps this requirement pending): ')
            if not source:
                raise ValueError('External recovery source pending')
            original = safe(Path(source).expanduser())
            if not original.is_file() or not original.stat().st_size:
                raise ValueError('External source must be a nonempty regular file')
            if permissions == 0o755 and not original.read_bytes().startswith(b'#!'):
                raise ValueError('External CLI requires a reviewed script with a shebang')
            destination.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
            shutil.copyfile(original, destination)
            destination.chmod(permissions)
        metadata = destination.stat()
        if (not stat.S_ISREG(metadata.st_mode) or not metadata.st_size
                or stat.S_IMODE(metadata.st_mode) != permissions
                or (metadata.st_uid, metadata.st_gid) != (os.getuid(), os.getgid())):
            raise ValueError('External dependency permission/type mismatch')
        digest = hashlib.sha256(destination.read_bytes()).hexdigest()
        if mode == 'apply' and path not in receipt:
            receipt[path] = digest
            atomic_json(receipt_path, receipt)
        if receipt.get(path) != digest:
            raise ValueError('External dependency differs from explicit recovery receipt')
    print('EXTERNAL_DEPENDENCIES=PASS')


if __name__ == '__main__':
    if len(sys.argv) != 2 or sys.argv[1] not in ('apply', 'verify'):
        sys.exit('Usage: external.py apply|verify')
    try:
        run(sys.argv[1])
    except (OSError, ValueError, EOFError):
        sys.exit('EXTERNAL_DEPENDENCIES=PENDING (provide explicit recovery files, then resume)')
