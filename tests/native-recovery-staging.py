#!/usr/bin/env python3
"""D2 dummy integration with revision-pinned native owners; never live capture.

Owner code is read from Git objects, not working-tree inputs. /run paths in the
Vault backup shell are redirected to the disposable fixture only. This runner
is evidence for a barrier contract, not a production service-stop adapter.
"""
import argparse
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import select
import shutil
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import types
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
VAULT_REV = 'ee0085d4fc906989e11876f6f092c3c8ed2e1e07'
INPUTS_COMMIT = '4a644abed4e968f0a3f7faba4812fee82b82e461'


def native(args, **kwargs):
    result = subprocess.run(args, capture_output=True, timeout=30, **kwargs)
    if result.returncode:
        raise AssertionError('Fixture provider failed: ' + str(args[0]))
    return result.stdout


def source(repo, revision, name):
    return native(['git', '-C', str(repo), 'show', revision + ':' + name]).decode()


def module(name, text):
    value = types.ModuleType(name)
    value.__file__ = str(ROOT / 'scripts/installer/recovery_kit.py')
    exec(compile(text, name, 'exec'), value.__dict__)
    return value


class Staging(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.backup_source = source(OPTIONS.vault_source, VAULT_REV, 'scripts/backup.sh')
        cls.restore = module('fixture_vault_restore', source(OPTIONS.vault_source, VAULT_REV, 'scripts/restore.py'))
        cls.keyring = module('fixture_keyring_export', source(OPTIONS.credentials_source, INPUTS_COMMIT, 'keyring_inputs.py'))
        # Reuse the private owner's atomic sink without importing its CLI or inputs.
        start = source(OPTIONS.credentials_source, INPUTS_COMMIT, 'start')
        import ast
        tree = ast.parse(start)
        sink = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == 'private_write')
        cls.sink = module('fixture_private_sink', 'import os, tempfile\nfrom pathlib import Path\n'
                          'class InputError(Exception): pass\n' + ast.get_source_segment(start, sink))
        cls.kit = module('fixture_envelope', (ROOT / 'scripts/installer/recovery_kit.py').read_text())
        cls.source_hashes = {
            'vault_backup': hashlib.sha256(cls.backup_source.encode()).hexdigest(),
            'vault_restore': hashlib.sha256(source(OPTIONS.vault_source, VAULT_REV, 'scripts/restore.py').encode()).hexdigest(),
            'keyring_export': hashlib.sha256(source(OPTIONS.credentials_source, INPUTS_COMMIT, 'keyring_inputs.py').encode()).hexdigest(),
        }

    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='native-owner-staging-')
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.runtime = self.root / 'runtime'
        self.runtime.mkdir(mode=0o700)
        self.repo = self.root / 'vault-owner'
        (self.repo / 'backups').mkdir(parents=True)
        self.data = self.root / 'dummy-data'
        (self.data / 'attachments').mkdir(parents=True)
        (self.data / 'attachments/item').write_bytes(b'DUMMY_GENERATION_1')
        with contextlib.closing(sqlite3.connect(self.data / 'db.sqlite3')) as db:
            db.execute('CREATE TABLE fixture(attachment TEXT, sha256 TEXT)')
            db.execute('INSERT INTO fixture VALUES (?, ?)', ('item', hashlib.sha256(b'DUMMY_GENERATION_1').hexdigest()))
            db.commit()
        self.identity = self.root / 'dummy.agekey'
        native(['age-keygen', '-o', str(self.identity)])
        self.recipient = native(['age-keygen', '-y', str(self.identity)]).decode().strip()
        self.recipients = self.root / 'recipients.txt'
        self.recipients.write_text(self.recipient + '\n')
        # Only the hardcoded lock and temporary-stage locations change. Native
        # tar/sqlite3/age, EXIT cleanup, verification and publication are retained.
        shell = self.backup_source
        for old, new in (('/run/lock/vaultwarden-backup.lock', str(self.runtime / 'backup.lock')),
                         ('/run/vaultwarden-backup.', str(self.runtime / 'backup.'))):
            self.assertEqual(shell.count(old), 1, 'Owner changed; review fixture redirection')
            shell = shell.replace(old, new)
        self.backup_script = self.root / 'backup.sh'
        self.backup_script.write_text(shell)
        self.bin = self.root / 'bin'
        self.bin.mkdir()
        self.env = {**os.environ, 'VAULT_REPO': str(self.repo), 'VAULT_DATA_DIR': str(self.data),
                    'VAULT_RECIPIENT': str(self.recipients), 'PATH': str(self.bin) + os.pathsep + os.environ['PATH']}
        self.private = self.root / 'dummy-private'
        identity = self.private / 'inputs/vault/identity.txt'
        identity.parent.mkdir(parents=True)
        shutil.copyfile(self.identity, identity)
        self.home = self.root / 'dummy-home'
        self.keyring_file = self.home / '.local/share/keyrings/login.keyring'
        self.keyring_file.parent.mkdir(parents=True)
        self.keyring_file.write_bytes(self.keyring.MAGIC + b'DUMMY_ENCRYPTED_BYTES')
        self.old_recovery = self.home / '.local/state/arch-blueprint/keyring/recovery.age'
        self.old_recovery.parent.mkdir(parents=True)
        self.old_recovery.write_bytes(native(['age', '--armor', '-r', self.recipient], input=b'b' * 64))
        self.stage = self.root / 'staging'
        self.stage.mkdir(mode=0o700)
        self.ctx = {'revisions': {'blueprint': native(['git', '-C', str(ROOT), 'rev-parse', 'HEAD']).decode().strip(),
                                  'credentials': INPUTS_COMMIT, 'vault': VAULT_REV},
                    'features': ['vault', 'keyring'], 'required_owners': ['vault', 'keyring']}

    def shim(self, command, body):
        path = self.bin / command
        path.write_text('#!' + sys.executable + '\n' + body)
        path.chmod(0o700)

    def backup(self, success=True):
        before = set((self.repo / 'backups').iterdir())
        result = subprocess.run(['bash', str(self.backup_script)], env=self.env, capture_output=True, timeout=30)
        self.assertEqual(result.returncode == 0, success, 'Native owner backup outcome differs')
        self.assertEqual([p for p in self.runtime.iterdir() if p.name != 'backup.lock'], [])
        after = set((self.repo / 'backups').iterdir())
        self.assertFalse(any(p.name.startswith('.partial.') for p in after))
        if success:
            self.assertEqual(len(after - before), 1)
            return (after - before).pop()
        self.assertEqual(after, before)

    def restored(self, archive, name='restored'):
        target = self.root / name
        self.restore.restore(archive, self.identity, target, self.root / (name + '.json'))
        return target

    def consistent(self, folder):
        with contextlib.closing(sqlite3.connect(folder / 'db.sqlite3')) as db:
            self.assertEqual(db.execute('PRAGMA integrity_check').fetchall(), [('ok',)])
            name, checksum = db.execute('SELECT attachment, sha256 FROM fixture').fetchone()
        return hashlib.sha256((folder / 'attachments' / name).read_bytes()).hexdigest() == checksum

    def export(self, mutate=None, write=None):
        provider = self.keyring.native
        def fixture_provider(args, data=None):
            # The sole unavailable provider is a synthetic unlock value. Native
            # age-keygen/age still wrap it; no TPM, sudo or real keyring is read.
            if args[0] == 'sudo':
                return b'b' * 64
            result = provider(args, data)
            if args[:2] == ['age', '--armor'] and mutate:
                mutate()
            return result
        with patch.object(self.keyring.sys.stdin, 'isatty', return_value=True), \
                patch.object(self.keyring, 'native', side_effect=fixture_provider), \
                contextlib.redirect_stdout(io.StringIO()):
            self.keyring.export(self.private, write or self.sink.private_write, self.home)

    def stage_keyring(self):
        self.export()
        folder = self.private / 'inputs/keyring'
        manifest = json.loads((folder / 'manifest.json').read_text())
        for name, checksum in manifest['files'].items():
            self.assertEqual(hashlib.sha256((folder / 'files' / name).read_bytes()).hexdigest(), checksum)
        self.assertEqual(hashlib.sha256((folder / 'recovery.age').read_bytes()).hexdigest(), manifest['recovery_sha256'])
        self.assertEqual(native(['age', '-d', '-i', str(self.identity), str(folder / 'recovery.age')]), b'b' * 64)
        self.assertEqual((folder / 'original-recovery.age').read_bytes(), self.old_recovery.read_bytes())
        shutil.copytree(folder, self.stage / 'keyring')

    def test_online_sqlite_integrity_does_not_prove_attachment_consistency(self):
        # Force a real writer between native tar file copy and online .backup.
        # The existing owner quite correctly reports SQLite PASS; the cross-file
        # assertion detects why this result cannot certify a consistent kit.
        actual = shutil.which('sqlite3')
        self.shim('sqlite3', 'import hashlib, os, pathlib, sqlite3, sys\n'
                  'if sys.argv[1] == "-readonly":\n'
                  ' p=pathlib.Path(os.environ["VAULT_DATA_DIR"])\n'
                  ' value=b"DUMMY_GENERATION_2"\n'
                  ' (p/"attachments/item").write_bytes(value)\n'
                  ' with sqlite3.connect(p/"db.sqlite3") as db:\n'
                  '  db.execute("UPDATE fixture SET sha256=?", (hashlib.sha256(value).hexdigest(),))\n'
                  'os.execv(' + repr(actual) + ', [' + repr(actual) + ']+sys.argv[1:])\n')
        target = self.restored(self.backup())
        self.assertFalse(self.consistent(target))
        self.assertFalse((self.stage / 'vault').exists())

    def test_stopped_fixture_writer_native_owners_and_envelope_roundtrip(self):
        writer = self.root / 'writer.py'
        writer.write_text('import hashlib, pathlib, signal, sqlite3, sys\n'
                          'p=pathlib.Path(sys.argv[1])\n'
                          'def stop(*_):\n'
                          ' value=b"DUMMY_FINAL_GENERATION"\n'
                          ' (p/"attachments/item").write_bytes(value)\n'
                          ' with sqlite3.connect(p/"db.sqlite3") as db:\n'
                          '  db.execute("UPDATE fixture SET sha256=?", (hashlib.sha256(value).hexdigest(),))\n'
                          ' sys.exit(0)\n'
                          'signal.signal(signal.SIGTERM, stop)\n'
                          'print("READY", flush=True)\n'
                          'signal.pause()\n')
        process = subprocess.Popen([sys.executable, str(writer), str(self.data)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            self.assertTrue(select.select([process.stdout], [], [], 10)[0], 'Fixture writer readiness timeout')
            self.assertEqual(process.stdout.readline(), b'READY\n')
            process.terminate()
            process.communicate(timeout=10)
            self.assertEqual(process.returncode, 0)  # Full stop BEFORE any copy.
        finally:
            if process.poll() is None:
                process.kill()
            process.communicate(timeout=10)
        archive = self.backup()
        self.assertTrue(self.consistent(self.restored(archive)))
        (self.stage / 'vault').mkdir()
        shutil.copyfile(archive, self.stage / 'vault/native.tar.gz.age')
        self.stage_keyring()
        candidate = self.root / 'candidate.age'
        self.kit.create(self.stage, self.ctx, [self.recipient], candidate)
        proof = self.kit.inspect(candidate, self.identity, self.ctx)
        self.assertEqual(set(v['owner'] for v in proof['manifest']['files'].values()), {'vault', 'keyring'})
        store = self.root / 'accepted'
        receipt = self.kit.promote(candidate, self.identity, store, self.ctx)
        self.assertEqual(json.loads((store / 'latest.json').read_text()), receipt)
        # Independent fixture extraction only; production D1 still has no restore.
        plain = self.root / 'outer.tar'
        native(['age', '-d', '-i', str(self.identity), '-o', str(plain), str(candidate)])
        with tarfile.open(plain) as tar:
            roundtrip = self.root / 'roundtrip.age'
            roundtrip.write_bytes(tar.extractfile('payload/vault/native.tar.gz.age').read())
            self.assertEqual(tar.extractfile('payload/keyring/files/login.keyring').read(), self.keyring_file.read_bytes())
        self.assertTrue(self.consistent(self.restored(roundtrip, 'roundtrip')))

    def test_keyring_change_add_remove_refuse_and_preserve_previous_staging(self):
        self.stage_keyring()
        previous = {p.relative_to(self.stage): p.read_bytes() for p in self.stage.rglob('*') if p.is_file()}
        folder = self.private / 'inputs/keyring'
        previous_export = {p.relative_to(folder): p.read_bytes() for p in folder.rglob('*') if p.is_file()}
        original = self.keyring_file.read_bytes()
        actions = [lambda: self.keyring_file.write_bytes(self.keyring.MAGIC + b'DUMMY_CHANGED'),
                   lambda: self.keyring_file.with_name('late').write_bytes(b'DUMMY_LATE'),
                   self.keyring_file.unlink]
        for change in actions:
            with self.subTest(change=actions.index(change)):
                self.keyring_file.write_bytes(original)
                self.keyring_file.with_name('late').unlink(missing_ok=True)
                with self.assertRaisesRegex(ValueError, 'BUSY'):
                    self.export(change)
                self.assertEqual({p.relative_to(folder): p.read_bytes() for p in folder.rglob('*') if p.is_file()}, previous_export)
                self.assertEqual({p.relative_to(self.stage): p.read_bytes() for p in self.stage.rglob('*') if p.is_file()}, previous)

    def test_keyring_interrupted_output_rolls_back_native_export(self):
        self.export()
        folder = self.private / 'inputs/keyring'
        before = {p.relative_to(folder): p.read_bytes() for p in folder.rglob('*') if p.is_file()}
        count = 0
        def interrupted(path, value):
            nonlocal count
            count += 1
            if count == 2:
                raise KeyboardInterrupt()
            self.sink.private_write(path, value)
        with self.assertRaises(KeyboardInterrupt):
            self.export(write=interrupted)
        self.assertEqual({p.relative_to(folder): p.read_bytes() for p in folder.rglob('*') if p.is_file()}, before)

    def test_native_age_failure_preserves_previous_owner_backup(self):
        previous = self.backup()
        content = previous.read_bytes()
        self.shim('age', 'import pathlib, sys\n'
                  'pathlib.Path(sys.argv[sys.argv.index("-o")+1]).write_bytes(b"DUMMY_PARTIAL")\n'
                  'sys.exit(1)\n')
        self.backup(success=False)
        self.assertEqual(previous.read_bytes(), content)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--vault-source', required=True, type=Path)
    parser.add_argument('--credentials-source', required=True, type=Path)
    OPTIONS = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(Staging)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    print(json.dumps({'native_owner_staging': 'PASS' if result.wasSuccessful() else 'FAIL',
                      'cases': result.testsRun, 'vault_revision': VAULT_REV,
                      'credentials_revision': INPUTS_COMMIT,
                      'fixture_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                      'owner_source_sha256': getattr(Staging, 'source_hashes', {}),
                      'production_barrier': 'NOT_PROVEN', 'workstation': 'NOT_PROVEN'}, sort_keys=True))
    raise SystemExit(0 if result.wasSuccessful() else 1)
