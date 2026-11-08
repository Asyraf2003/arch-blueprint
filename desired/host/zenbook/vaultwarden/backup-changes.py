#!/usr/bin/env python3
"""Batch changed native Vault data, then encrypt and publish via its audited owner."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time


def fingerprint(data):
    digest = hashlib.sha256()
    # SHM, downloaded icons and temporary uploads are not durable vault changes.
    for root, dirs, files in os.walk(data):
        dirs[:] = sorted(d for d in dirs if d not in ('icon_cache', 'tmp'))
        for name in sorted(files):
            path = Path(root) / name
            if name == 'db.sqlite3-shm':
                continue
            if path.is_symlink():
                raise RuntimeError('Symlink in vault data refused')
            try:
                st = path.stat()
            except FileNotFoundError:
                continue  # WAL rotation; the DB and next event remain watched.
            digest.update(str(path.relative_to(data)).encode())
            digest.update(f'\0{st.st_ino}:{st.st_size}:{st.st_mtime_ns}\n'.encode())
    return digest.hexdigest()


def atomic(path, value):
    temporary = path.with_suffix('.new')
    temporary.write_text(json.dumps(value) + '\n')
    temporary.chmod(0o600)
    temporary.replace(path)


def main():
    os.umask(0o077)
    data = Path(os.environ['VAULT_DATA_DIR'])
    repo = Path(os.environ['VAULT_REPO'])
    state = Path(os.environ['VAULT_BACKUP_STATE'])
    state.mkdir(parents=True, exist_ok=True, mode=0o700)
    if not (data / 'db.sqlite3').is_file():
        raise RuntimeError('Existing vault database required')
    receipt = state / 'published.json'
    pending = state / 'pending.json'
    last = json.loads(receipt.read_text())['fingerprint'] if receipt.exists() else None
    while True:
        if pending.exists():
            # Retry ciphertext already created during an outage before creating more.
            before = json.loads(pending.read_text())['fingerprint']
        else:
            if fingerprint(data) == last:
                print('VAULT_BACKUP=UNCHANGED', flush=True)
                return
            print('VAULT_BACKUP=CHANGES_PENDING; batching 120s', flush=True)
            time.sleep(120)
            before = fingerprint(data)
            subprocess.run(['/usr/bin/bash', str(repo / 'scripts/backup.sh')], check=True)
            atomic(pending, {'fingerprint': before})
        subprocess.run(['/usr/bin/runuser', '-u', 'asyraf', '--', '/usr/bin/bash',
                        str(repo / 'scripts/push-backup.sh')], check=True)
        atomic(receipt, {'fingerprint': before, 'published_at': time.time()})
        pending.unlink()
        last = before
        print('VAULT_BACKUP=ENCRYPTED_AND_PUSHED', flush=True)
        # Changes during snapshot/upload get another batch, not a lost event.


if __name__ == '__main__':
    main()
