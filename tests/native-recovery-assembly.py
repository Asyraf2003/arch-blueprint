#!/usr/bin/env python3
"""New assembly seam: native age/tar and synthetic owner receipts, no live data."""
import copy
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts/installer'))
import keyring
import recovery_kit as kit
import recovery_staging as assembly


def native(args):
    result = subprocess.run(args, capture_output=True, timeout=30)
    if result.returncode:
        raise AssertionError('Fixture command failed: ' + str(args[0]))
    return result.stdout


class Assembly(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='recovery-assembly-')
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.stage = self.root / 'staging'
        self.stage.mkdir(mode=0o700)
        self.candidate = self.root / 'candidate.age'
        self.keys, self.recipients = [], []
        for name in ('pc', 'phone'):
            key = self.root / (name + '.agekey')
            native(['age-keygen', '-o', str(key)])
            self.keys.append(key)
            self.recipients.append(native(['age-keygen', '-y', str(key)]).decode().strip())
        # This disposable Git repo certifies only fixture code/hash selection.
        # It is never reported as a real Vault service/barrier proof.
        self.repo = self.root / 'dummy-owner-code'
        self.repo.mkdir()
        native(['git', 'init', '-q', str(self.repo)])
        code = {'scripts/backup.sh': 'DUMMY_BACKUP_CODE\n', 'scripts/snapshot.py': 'DUMMY_BARRIER_CODE\n',
                'docker-compose.yml': 'services:\n  vaultwarden:\n    image: vaultwarden/server@sha256:' + 'c' * 64 + '\n'}
        for name, text in code.items():
            path = self.repo / name
            path.parent.mkdir(exist_ok=True)
            path.write_text(text)
        native(['git', '-C', str(self.repo), 'add', '.'])
        native(['git', '-C', str(self.repo), '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid',
                '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Dummy owner code'])
        revision = native(['git', '-C', str(self.repo), 'rev-parse', 'HEAD']).decode().strip()
        self.ctx = {'revisions': {'blueprint': '1' * 40, 'credentials': '2' * 40, 'vault': revision},
                    'features': ['vault', 'keyring'], 'required_owners': ['vault', 'keyring']}
        self.vault = self.stage / 'vault'
        self.vault.mkdir(mode=0o700)
        self.inner = self.root / 'dummy-native/data'
        (self.inner / 'attachments').mkdir(parents=True)
        self.attachment = b'DUMMY_BINARY_ATTACHMENT\x00\xff'
        (self.inner / 'attachments/item').write_bytes(self.attachment)
        with closing(sqlite3.connect(self.inner / 'db.sqlite3')) as db:
            db.execute('CREATE TABLE fixture(sha256 TEXT)')
            db.execute('INSERT INTO fixture VALUES (?)', (hashlib.sha256(self.attachment).hexdigest(),))
            db.commit()
        archive = self.root / 'inner.tar.gz'
        with tarfile.open(archive, 'w:gz') as output:
            output.add(self.inner, arcname='data')
        self.archive = self.vault / 'vaultwarden-20261023T000000-000000001.tar.gz.age'
        native(['age', '-r', self.recipients[0], '-o', str(self.archive), str(archive)])
        self.snapshot = {'schema': 1, 'generation': 'd' * 32,
                         'context': {'container': 'e' * 64, 'data': '/dummy/data',
                                     'recipient_sha256': 'f' * 64, 'repo': '/dummy/repo'},
                         'image_id': 'sha256:' + 'a' * 64, 'image_ref': code['docker-compose.yml'].split('image: ')[1].strip(),
                         'stopped_at': '2026-10-23T00:00:00Z', 'archive': self.archive.name,
                         'archive_sha256': kit.sha(self.archive), 'resume': 'native-healthcheck-passed',
                         'source_sha256': {name: hashlib.sha256(text.encode()).hexdigest() for name, text in code.items()}}
        self.keyring = self.stage / 'keyring'
        (self.keyring / 'files').mkdir(parents=True, mode=0o700)
        self.cipher = keyring.MAGIC + b'DUMMY_NATIVE_ENCRYPTED_BYTES'
        (self.keyring / 'files/login.keyring').write_bytes(self.cipher)
        (self.keyring / 'files/default').write_bytes(b'login\n')
        value = self.root / 'dummy-unlock'
        value.write_bytes(b'b' * 64)
        native(['age', '--armor', '-r', self.recipients[0], '-o', str(self.keyring / 'recovery.age'), str(value)])
        self.manifest = {'schema': 1, 'envelope': 'private-age-identity-v1',
                         'files': {'login.keyring': hashlib.sha256(self.cipher).hexdigest(),
                                   'default': hashlib.sha256(b'login\n').hexdigest()},
                         'recovery_sha256': kit.sha(self.keyring / 'recovery.age')}
        self.select()

    def select(self):
        (self.vault / 'snapshot.json').write_bytes(kit.encoded(self.snapshot))
        (self.keyring / 'manifest.json').write_bytes(kit.encoded(self.manifest))
        self.expected = {'vault': kit.sha(self.vault / 'snapshot.json'),
                         'keyring': kit.sha(self.keyring / 'manifest.json')}

    def create(self):
        return assembly.create(self.stage, self.ctx, self.expected, self.recipients, self.candidate, self.repo)

    def scratch_removed(self):
        self.assertEqual(list(self.root.glob('.owner-assembly-*')), [])

    def test_two_device_roundtrip_owner_bytes_and_native_inner_archive(self):
        self.create()
        for key in self.keys:
            proof = kit.inspect(self.candidate, key, self.ctx)
            self.assertEqual(proof['manifest']['files']['vault/' + self.archive.name]['sha256'], kit.sha(self.archive))
        plain = self.root / 'outer.tar'
        native(['age', '-d', '-i', str(self.keys[1]), '-o', str(plain), str(self.candidate)])
        with tarfile.open(plain) as archive:
            self.assertEqual(archive.extractfile('payload/keyring/files/login.keyring').read(), self.cipher)
            self.assertEqual(archive.extractfile('payload/vault/' + self.archive.name).read(), self.archive.read_bytes())
        inner = self.root / 'inner-open.tar.gz'
        native(['age', '-d', '-i', str(self.keys[0]), '-o', str(inner), str(self.archive)])
        # Fixture-only bytes inspection; native restore ownership is unchanged.
        with tarfile.open(inner) as archive:
            self.assertEqual(archive.extractfile('data/attachments/item').read(), self.attachment)
        self.scratch_removed()

    def test_missing_receipt_and_changed_independent_selection_never_publish(self):
        (self.vault / 'snapshot.json').unlink()
        with self.assertRaisesRegex(kit.KitError, 'RECEIPT_MISSING'):
            self.create()
        self.select()
        self.snapshot['generation'] = 'a' * 32
        (self.vault / 'snapshot.json').write_bytes(kit.encoded(self.snapshot))
        with self.assertRaisesRegex(kit.KitError, 'OWNER_SELECTION_MISMATCH'):
            self.create()
        self.assertFalse(self.candidate.exists())
        self.scratch_removed()

    def test_vault_receipt_context_resume_and_archive_layout_refused(self):
        original = copy.deepcopy(self.snapshot)
        changes = [lambda: self.snapshot.update(schema=True), lambda: self.snapshot.update(resume='FAILED'),
                   lambda: self.snapshot['context'].update(container='short-name'),
                   lambda: self.snapshot.update(archive='../escape.age'),
                   lambda: self.snapshot.update(image_ref='vaultwarden/server:latest')]
        for change in changes:
            self.snapshot = copy.deepcopy(original)
            change()
            self.select()
            with self.subTest(change=changes.index(change)), self.assertRaises(kit.KitError):
                self.create()
        self.snapshot = original
        self.select()
        (self.vault / 'unlisted.age').write_bytes(b'DUMMY')
        with self.assertRaisesRegex(kit.KitError, 'VAULT_OUTPUT_LAYOUT_INVALID'):
            self.create()
        self.assertFalse(self.candidate.exists())

    def test_archive_hash_and_source_revision_are_bound(self):
        self.archive.write_bytes(b'DUMMY_REPLACEMENT_CIPHERTEXT')
        with self.assertRaisesRegex(kit.KitError, 'VAULT_ARCHIVE_HASH_MISMATCH'):
            self.create()
        self.snapshot['archive_sha256'] = kit.sha(self.archive)
        self.select()
        self.snapshot['source_sha256']['scripts/snapshot.py'] = '0' * 64
        self.select()
        with self.assertRaisesRegex(kit.KitError, 'VAULT_SOURCE_REVISION_MISMATCH'):
            self.create()
        self.ctx['revisions']['vault'] = '0' * 40
        with self.assertRaisesRegex(kit.KitError, 'VAULT_SOURCE_OBJECT_MISSING'):
            self.create()

    def test_keyring_native_manifest_hash_and_exact_file_set(self):
        path = self.keyring / 'files/login.keyring'
        path.write_bytes(keyring.MAGIC + b'CHANGED_DUMMY_BYTES')
        with self.assertRaises(ValueError):
            self.create()
        path.write_bytes(self.cipher)
        (self.keyring / 'files/unmapped').write_bytes(b'DUMMY_EXTRA')
        with self.assertRaisesRegex(kit.KitError, 'KEYRING_OUTPUT_LAYOUT_INVALID'):
            self.create()
        (self.keyring / 'files/unmapped').unlink()
        (self.keyring / 'recovery.age').unlink()
        with self.assertRaises(OSError):
            self.create()
        self.assertFalse(self.candidate.exists())

    def test_duplicate_json_and_manifest_path_refused(self):
        path = self.keyring / 'manifest.json'
        path.write_bytes(b'{"schema":1,"schema":1}')
        self.expected['keyring'] = kit.sha(path)
        with self.assertRaisesRegex(kit.KitError, 'DUPLICATE_JSON_KEY'):
            self.create()
        self.manifest['files']['../escape'] = 'a' * 64
        self.select()
        with self.assertRaisesRegex(kit.KitError, 'ARTIFACT_PATH_INVALID'):
            self.create()

    def test_unsupported_required_owner_and_missing_selection_refuse(self):
        self.ctx['required_owners'].append('credentials')
        with self.assertRaisesRegex(kit.KitError, 'OWNER_ADAPTER_NOT_INTEGRATED'):
            self.create()
        self.ctx['required_owners'].remove('credentials')
        del self.expected['keyring']
        with self.assertRaisesRegex(kit.KitError, 'OWNER_EXPECTATION_INVALID'):
            self.create()
        self.select()
        self.ctx['required_owners'].remove('keyring')
        del self.expected['keyring']
        with self.assertRaisesRegex(kit.KitError, 'OWNER_SET_MISMATCH'):
            self.create()

    def test_private_outside_git_path_type_and_existing_candidate_guards(self):
        self.stage.chmod(0o755)
        with self.assertRaisesRegex(kit.KitError, 'STAGING_NOT_PRIVATE'):
            self.create()
        self.stage.chmod(0o700)
        self.candidate = self.repo / 'never.age'
        with self.assertRaisesRegex(kit.KitError, 'OUTSIDE_GIT'):
            self.create()
        self.candidate = self.repo / '.git/never.age'
        with self.assertRaisesRegex(kit.KitError, 'OUTSIDE_GIT'):
            self.create()
        self.candidate = self.stage / 'inside.age'
        with self.assertRaisesRegex(kit.KitError, 'STAGING_OUTPUT_OVERLAP'):
            self.create()
        self.candidate = self.root / 'candidate.age'
        link = self.keyring / 'link'
        link.symlink_to(self.archive)
        with self.assertRaises(kit.KitError):
            self.create()
        link.unlink()
        os.mkfifo(link)
        with self.assertRaisesRegex(kit.KitError, 'ARTIFACT_TYPE_INVALID'):
            self.create()
        link.unlink()
        self.candidate.write_bytes(b'DUMMY_PRIOR')
        with self.assertRaisesRegex(kit.KitError, 'CANDIDATE_EXISTS'):
            self.create()
        self.assertEqual(self.candidate.read_bytes(), b'DUMMY_PRIOR')

    def test_concurrent_input_write_during_copy_refused(self):
        original = shutil.copyfile
        def changed(source, target, *args, **kwargs):
            result = original(source, target, *args, **kwargs)
            if Path(source) == self.archive:
                (self.vault / 'late').write_bytes(b'DUMMY_INFLIGHT')
            return result
        with patch.object(shutil, 'copyfile', side_effect=changed), self.assertRaisesRegex(kit.KitError, 'OWNER_STAGING_CHANGED'):
            self.create()
        self.assertFalse(self.candidate.exists())
        self.scratch_removed()

    def test_later_source_changes_cannot_replace_the_validated_private_copy(self):
        original = assembly.validate
        expected_bytes = self.archive.read_bytes()
        def changed(*args, **kwargs):
            result = original(*args, **kwargs)
            self.archive.write_bytes(b'DUMMY_CHANGED_AFTER_COPY')
            return result
        with patch.object(assembly, 'validate', side_effect=changed):
            self.create()
        proof = kit.inspect(self.candidate, self.keys[0], self.ctx)
        self.assertEqual(proof['manifest']['files']['vault/' + self.archive.name]['sha256'], hashlib.sha256(expected_bytes).hexdigest())

    def test_failed_assembly_preserves_previous_promoted_generation_then_retry(self):
        self.create()
        store = self.root / 'accepted'
        receipt = kit.promote(self.candidate, self.keys[0], store, self.ctx)
        before = (store / 'latest.json').read_bytes(), (store / receipt['archive']).read_bytes()
        self.candidate = self.root / 'second.age'
        with patch.object(kit, 'native', side_effect=kit.KitError('AGE_OPERATION_FAILED')):
            with self.assertRaisesRegex(kit.KitError, 'AGE_OPERATION_FAILED'):
                self.create()
        self.assertFalse(self.candidate.exists())
        self.assertEqual(((store / 'latest.json').read_bytes(), (store / receipt['archive']).read_bytes()), before)
        self.scratch_removed()
        self.create()
        kit.inspect(self.candidate, self.keys[1], self.ctx)

    def test_cli_reports_bounded_scope_and_no_owner_values(self):
        context, expected = self.root / 'context.json', self.root / 'expected.json'
        context.write_bytes(kit.encoded(self.ctx))
        expected.write_bytes(kit.encoded(self.expected))
        args = [sys.executable, '-B', str(ROOT / 'scripts/installer/recovery_staging.py'),
                '--staging', str(self.stage), '--context', str(context), '--expected-owners', str(expected),
                '--vault-source', str(self.repo), '--recipient', self.recipients[0], '--output', str(self.candidate)]
        output = native(args).decode()
        self.assertIn('selected Vault/keyring only', output)
        self.assertNotIn('DUMMY_', output)
        self.assertNotIn('/dummy/data', output)
        kit.inspect(self.candidate, self.keys[0], self.ctx)


if __name__ == '__main__':
    unittest.main(verbosity=2)
