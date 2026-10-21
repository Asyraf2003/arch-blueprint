"""Encrypted file handoff fixtures; no real Secret Service or TPM use."""
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from test_installer_contract import identity, module, payloads, post, shell

vault = module('vault')
with patch.dict('sys.modules', {'identity': identity, 'payloads': payloads, 'vault': vault}):
    keyring = module('keyring')


class NativeData(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix='installer-keyring-')
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.home, self.private = self.root / 'home', self.root / 'private'
        self.folder = self.private / 'inputs/keyring'
        (self.folder / 'files').mkdir(parents=True)
        self.cipher = keyring.MAGIC + b'DUMMY_ENCRYPTED_NATIVE_VAULT'
        self.envelope = b'-----BEGIN AGE ENCRYPTED FILE-----\nDUMMY_CIPHER\n'
        (self.folder / 'files/login.keyring').write_bytes(self.cipher)
        (self.folder / 'files/default').write_bytes(b'login\n')
        (self.folder / 'recovery.age').write_bytes(self.envelope)
        manifest = {'schema': 1, 'envelope': 'private-age-identity-v1',
                    'files': {'login.keyring': payloads.sha(self.cipher), 'default': payloads.sha(b'login\n')},
                    'recovery_sha256': payloads.sha(self.envelope)}
        (self.folder / 'manifest.json').write_text(json.dumps(manifest))

    def restore(self):
        keyring.restore(self.private, self.home, 'a' * 40)

    def test_native_encrypted_files_restore_with_modes_and_owned_exact_retry(self):
        self.restore()
        path = self.home / '.local/share/keyrings/login.keyring'
        before = path.stat().st_ino
        self.restore()
        self.assertEqual(path.stat().st_ino, before)
        self.assertEqual(path.read_bytes(), self.cipher)
        self.assertEqual(path.stat().st_mode & 0o777, 0o600)
        self.assertEqual((self.home / '.local/state/arch-blueprint/keyring').stat().st_mode & 0o777, 0o700)

    def test_foreign_old_vault_refuses_the_whole_import_before_recovery_write(self):
        path = self.home / '.local/share/keyrings/login.keyring'
        path.parent.mkdir(parents=True)
        path.write_bytes(keyring.MAGIC + b'OTHER_NATIVE_VAULT')
        with self.assertRaises(ValueError):
            self.restore()
        self.assertEqual(path.read_bytes(), keyring.MAGIC + b'OTHER_NATIVE_VAULT')
        self.assertFalse((self.home / '.local/state/arch-blueprint/keyring/recovery.age').exists())

    def test_interruption_resumes_the_owned_import_without_initializing_a_new_vault(self):
        native = payloads.save
        def interrupted(path, value):
            if value['status'] == 'COMMITTED':
                raise KeyboardInterrupt()
            native(path, value)
        with patch.object(payloads, 'save', side_effect=interrupted), self.assertRaises(KeyboardInterrupt):
            self.restore()
        self.restore()
        self.assertEqual((self.home / '.local/share/keyrings/login.keyring').read_bytes(), self.cipher)

    def test_provider_handoff_preserves_subsequent_application_credentials(self):
        self.restore()
        keyring.mark(self.home, 'resealed')
        keyring.mark(self.home, 'ACTIVATING')
        path = self.home / '.local/share/keyrings/login.keyring'
        path.write_bytes(keyring.MAGIC + b'DUMMY_NEW_NATIVE_ITEMS')
        self.restore()
        self.assertEqual(path.read_bytes(), keyring.MAGIC + b'DUMMY_NEW_NATIVE_ITEMS')
        keyring.mark(self.home, 'ACTIVATED')

    def test_corrupt_input_hash_never_creates_target_vault(self):
        (self.folder / 'files/login.keyring').write_bytes(b'CORRUPT')
        with self.assertRaises(ValueError):
            self.restore()
        self.assertFalse((self.home / '.local/share/keyrings').exists())


class Continuation(unittest.TestCase):
    def test_missing_old_data_blocks_reseal_and_provider_start_then_welcome(self):
        with tempfile.TemporaryDirectory() as temporary:
            result = shell(post(f'''STATE={temporary!r}
ARCH_BLUEPRINT_KEYRING=1
keyring_ready() {{ :; }}
keyring_files() {{ return 47; }}
keyring_reseal() {{ echo FALSE_RESEAL; }}
keyring_activate() {{ echo FALSE_PROVIDER; }}
keyring_complete() {{ echo FALSE_READY; }}
keyring_resume
'''))
            self.assertEqual(result.returncode, 47, result.stderr)
            self.assertNotIn('FALSE_', result.stdout)
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)


if __name__ == '__main__':
    unittest.main()
