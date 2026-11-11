"""Exercise outage recovery and edits arriving during encrypted backup publication."""
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

SOURCE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/vaultwarden/backup-changes.py'
spec = importlib.util.spec_from_file_location('backup_changes', SOURCE)
backup = importlib.util.module_from_spec(spec)
spec.loader.exec_module(backup)


class ChangeBackup(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.data = self.root / 'data'
        self.data.mkdir()
        self.db = self.data / 'db.sqlite3'
        self.db.write_bytes(b'fictional database fixture')
        self.state = self.root / 'state'
        self.calls = []
        self.env = {'VAULT_DATA_DIR': str(self.data), 'VAULT_REPO': str(self.root / 'repo'),
                    'VAULT_BACKUP_STATE': str(self.state)}

    def invoke(self, run):
        with patch.dict(os.environ, self.env), patch.object(backup.time, 'sleep'), \
                patch.object(backup.subprocess, 'run', side_effect=run):
            backup.main()

    def transport(self, args, **kwargs):
        self.calls.append('encrypt' if args[0] == '/usr/bin/bash' else 'push')

    def test_failed_push_retries_existing_ciphertext(self):
        def offline(args, **kwargs):
            self.transport(args, **kwargs)
            if self.calls[-1] == 'push':
                raise subprocess.CalledProcessError(1, args)
        with self.assertRaises(subprocess.CalledProcessError):
            self.invoke(offline)
        self.assertTrue((self.state / 'pending.json').exists())
        self.assertFalse((self.state / 'published.json').exists())
        self.invoke(self.transport)
        self.assertEqual(self.calls, ['encrypt', 'push', 'push'])
        self.assertFalse((self.state / 'pending.json').exists())

    def test_edit_during_upload_gets_a_second_snapshot(self):
        def editing(args, **kwargs):
            self.transport(args, **kwargs)
            if self.calls == ['encrypt', 'push']:
                self.db.write_bytes(b'fictional database fixture with another change')
        self.invoke(editing)
        self.assertEqual(self.calls, ['encrypt', 'push', 'encrypt', 'push'])
        receipt = json.loads((self.state / 'published.json').read_text())
        self.assertEqual(receipt['fingerprint'], backup.fingerprint(self.data))

    def test_unchanged_vault_and_cache_do_not_create_backups(self):
        self.invoke(self.transport)
        self.calls.clear()
        cache = self.data / 'icon_cache'
        cache.mkdir()
        (cache / 'fictional.png').write_bytes(b'fixture')
        (self.data / 'db.sqlite3-shm').write_bytes(b'fixture shared memory')
        self.invoke(self.transport)
        self.assertEqual(self.calls, [])

    def test_fallback_check_detects_nested_files_and_keys_without_a_database_write(self):
        paths = [self.data / name for name in
                 ('attachments/item/file', 'sends/item/file', 'rsa_key.pem')]
        for path in paths:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b'fictional original')
        self.invoke(self.transport)
        for path in paths:
            with self.subTest(component=path.relative_to(self.data).parts[0]):
                self.calls.clear()
                path.write_bytes(b'fictional modified durable file')
                self.invoke(self.transport)
                self.assertEqual(self.calls, ['encrypt', 'push'])
                self.calls.clear()
                self.invoke(self.transport)
                self.assertEqual(self.calls, [])


if __name__ == '__main__':
    unittest.main()
