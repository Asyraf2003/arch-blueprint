#!/usr/bin/env python3
"""Real age/SQLite/restore and path-watch proof; disposable synthetic data only."""
import argparse
import importlib.util
import io
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import tarfile
import unittest


class NativeBackup(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='vault-change-fixture-')
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.data = self.root / 'data'
        self.data.mkdir(mode=0o700)
        self.db = sqlite3.connect(self.data / 'db.sqlite3')
        self.addCleanup(self.db.close)
        self.db.execute('PRAGMA journal_mode=WAL')
        self.db.execute('CREATE TABLE fixture(value TEXT)')
        self.db.execute("INSERT INTO fixture VALUES ('SYNTHETIC_COMMITTED_WAL')")
        self.db.commit()  # Keep this connection open, so backup must include WAL.
        self.files = ('attachments/item/file', 'sends/item/file', 'rsa_key.pem')
        for name in self.files:
            path = self.data / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b'SYNTHETIC_DURABLE_FILE')
        self.identity = self.root / 'fixture.agekey'
        subprocess.run(['age-keygen', '-o', str(self.identity)], check=True, capture_output=True)
        recipient = self.root / 'recipient'
        recipient.write_bytes(subprocess.check_output(['age-keygen', '-y', str(self.identity)]))
        self.repo = self.root / 'repo'
        self.backups = self.repo / 'backups'
        self.backups.mkdir(parents=True)
        self.runtime = self.root / 'runtime'
        self.runtime.mkdir(mode=0o700)
        self.env = dict(os.environ, VAULT_REPO=str(self.repo), VAULT_DATA_DIR=str(self.data),
                        VAULT_RECIPIENT=str(recipient), VAULT_BACKUPS_DIR=str(self.backups),
                        VAULT_BACKUP_RUNTIME=str(self.runtime), VAULT_BACKUP_LOCK=str(self.root / 'lock'))

    def capture(self, env=None, success=True):
        result = subprocess.run(['bash', str(OWNER / 'scripts/backup.sh')], env=env or self.env,
                                capture_output=True, timeout=30)
        self.assertEqual(result.returncode == 0, success, 'Native backup result differed; no private output emitted')
        self.assertFalse(list(self.runtime.iterdir()), 'Plaintext staging remained')
        self.assertFalse(list(self.backups.glob('.partial.*')))

    def test_online_wal_snapshot_decrypts_and_restores_all_durable_components(self):
        self.assertTrue((self.data / 'db.sqlite3-wal').is_file())
        self.capture()
        archives = list(self.backups.glob('vaultwarden-*.tar.gz.age'))
        self.assertEqual(len(archives), 1)
        self.assertTrue(archives[0].read_bytes().startswith(b'age-encryption.org/v1\n'))
        self.assertEqual(archives[0].stat().st_mode & 0o777, 0o600)
        plaintext = subprocess.check_output(['age', '--decrypt', '--identity', str(self.identity), str(archives[0])])
        with tarfile.open(fileobj=io.BytesIO(plaintext), mode='r:gz') as archive:
            names = {member.name for member in archive.getmembers()}
            self.assertNotIn('data/db.sqlite3-wal', names)
            self.assertNotIn('data/db.sqlite3-shm', names)
        restored = self.root / 'restored'
        RESTORE.restore(archives[0], self.identity, restored, self.root / 'restore.json')
        # Native restore's integrity check may create a fresh, empty WAL itself.
        with sqlite3.connect(restored / 'db.sqlite3') as db:
            self.assertEqual(db.execute('PRAGMA integrity_check').fetchone(), ('ok',))
            self.assertEqual(db.execute('SELECT value FROM fixture').fetchone(), ('SYNTHETIC_COMMITTED_WAL',))
        for name in self.files:
            self.assertEqual((restored / name).read_bytes(), (self.data / name).read_bytes())
        self.assertEqual(restored.stat().st_mode & 0o777, 0o700)

    def test_encryption_failure_preserves_last_ciphertext_and_cleans_only_fixture_staging(self):
        self.capture()
        before = {p.name: p.read_bytes() for p in self.backups.iterdir()}
        providers = self.root / 'bin'
        providers.mkdir()
        failing = providers / 'age'
        failing.write_text('#!/bin/sh\nexit 78\n')
        failing.chmod(0o700)
        self.capture(dict(self.env, PATH=str(providers) + os.pathsep + os.environ['PATH']), success=False)
        self.assertEqual({p.name: p.read_bytes() for p in self.backups.iterdir()}, before)

    def test_parent_directory_watch_misses_nested_write(self):
        # systemd.path watches its named inode; it does not recursively watch children.
        process = subprocess.Popen(['inotifywait', '--timeout', '1', '--event',
                                    'close_write,create,delete,move,attrib', str(self.data / 'attachments')],
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.addCleanup(lambda: process.kill() if process.poll() is None else None)
        self.assertIn(b'Watches established.', process.stderr.readline() + process.stderr.readline())
        (self.data / self.files[0]).write_bytes(b'SYNTHETIC_NESTED_EDIT')
        output, _ = process.communicate(timeout=5)
        self.assertEqual(process.returncode, 2)  # Native inotify timeout: no parent event.
        self.assertEqual(output, b'')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--vault-repo', type=Path, required=True,
                        help='Existing reviewed native owner source; personal data is never used')
    args = parser.parse_args()
    OWNER = args.vault_repo.resolve()
    for name in ('age', 'age-keygen', 'sqlite3', 'inotifywait'):
        if not shutil.which(name):
            parser.error('Required native provider missing: ' + name)
    spec = importlib.util.spec_from_file_location('fixture_vault_restore', OWNER / 'scripts/restore.py')
    RESTORE = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(RESTORE)
    os.umask(0o077)
    unittest.main(argv=[__file__, '-v'])
