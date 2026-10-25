"""Native Git source/ciphertext fixtures and strict phase continuation."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from test_installer_contract import module, post, shell

vault = module('vault')


class SourceAndData(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix='installer-vault-')
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.home = self.root / 'home'
        self.private = self.root / 'private'
        (self.private / 'inputs').mkdir(parents=True)
        self.upstream = self.root / 'upstream'
        self.upstream.mkdir()
        self.git(self.upstream, 'init', '-qb', 'main')
        self.git(self.upstream, 'config', 'user.name', 'Fixture')
        self.git(self.upstream, 'config', 'user.email', 'fixture@example.invalid')
        (self.upstream / 'scripts').mkdir()
        (self.upstream / 'scripts/bootstrap.sh').write_text('#!/bin/bash\nexit 99\n')
        (self.upstream / 'backups').mkdir()
        (self.upstream / 'backups/vaultwarden-20261020T010203-123.tar.gz.age').write_bytes(b'OLD_DUMMY_CIPHER')
        self.code = self.commit()
        (self.upstream / 'backups/vaultwarden-20261022T010203-123.tar.gz.age').write_bytes(b'NEW_DUMMY_CIPHER')
        self.data = self.commit()
        mapping = {'repositories': {'vault': vault.NAME}, 'vault': {'connected': True, 'revision': self.code}}
        (self.private / 'recovery-map.json').write_text(json.dumps(mapping))
        (self.private / 'inputs/credentials.json').write_text(json.dumps({'github': {'token': 'FAKE_VAULT_SOURCE_TOKEN'}}))
        config = self.root / 'gitconfig'
        config.write_text(f'[url "{self.upstream.as_uri()}"]\n\tinsteadOf = {vault.URL}\n')
        environ = patch.dict(os.environ, {'GIT_CONFIG_GLOBAL': str(config), 'GIT_CONFIG_NOSYSTEM': '1'})
        environ.start()
        self.addCleanup(environ.stop)
        native = vault.run
        def run(args, env=None):
            self.assertNotIn('FAKE_VAULT_SOURCE_TOKEN', ' '.join(args))
            if args[0] == 'gh':
                return b'PRIVATE\n'
            return native(args, env)
        provider = patch.object(vault, 'run', side_effect=run)
        provider.start()
        self.addCleanup(provider.stop)

    @staticmethod
    def git(path, *args):
        return subprocess.check_output(['git', '-C', str(path), *args], stderr=subprocess.PIPE, text=True).strip()

    def commit(self):
        self.git(self.upstream, 'add', '.')
        self.git(self.upstream, '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Fixture revision')
        return self.git(self.upstream, 'rev-parse', 'HEAD')

    def test_reviewed_code_pin_fetches_latest_ciphertext_independently(self):
        repo = vault.prepare(self.private, self.home)
        self.assertEqual(self.git(repo, 'rev-parse', 'HEAD'), self.code)
        self.assertEqual((repo / 'backups/vaultwarden-20261022T010203-123.tar.gz.age').read_bytes(), b'NEW_DUMMY_CIPHER')
        receipt = json.loads((self.home / '.local/state/vaultwarden-recovery/source.json').read_text())
        self.assertEqual(receipt['code_revision'], self.code)
        self.assertEqual(receipt['data_revision'], self.data)
        self.assertNotIn('FAKE_VAULT_SOURCE_TOKEN', (repo / '.git/config').read_text())

    def test_restore_retry_keeps_original_archive_after_remote_data_advances(self):
        repo = vault.prepare(self.private, self.home)
        archive = repo / 'backups/vaultwarden-20261022T010203-123.tar.gz.age'
        state = self.home / '.local/state/vaultwarden-recovery'
        (state / 'restore.json').write_text(json.dumps({'context': {'archive': str(archive)}}))
        (self.upstream / 'backups/vaultwarden-20261023T010203-123.tar.gz.age').write_bytes(b'LATER')
        self.commit()
        vault.prepare(self.private, self.home)
        self.assertFalse((repo / 'backups/vaultwarden-20261023T010203-123.tar.gz.age').exists())

    def test_foreign_checkout_and_local_edits_are_preserved(self):
        repo = vault.prepare(self.private, self.home)
        script = repo / 'scripts/bootstrap.sh'
        script.write_text('operator edit')
        with self.assertRaises(ValueError):
            vault.prepare(self.private, self.home)
        self.assertEqual(script.read_text(), 'operator edit')

    def test_untracked_code_is_not_executed_or_removed(self):
        repo = vault.prepare(self.private, self.home)
        extra = repo / 'scripts/operator-script'
        extra.write_text('preserve')
        with self.assertRaises(ValueError):
            vault.prepare(self.private, self.home)
        self.assertEqual(extra.read_text(), 'preserve')

    def packaged(self):
        relative = 'recovery-kit/owners/vault/vaultwarden-20261025T010203-123.tar.gz.age'
        archive = self.private / relative
        archive.parent.mkdir(parents=True)
        archive.write_bytes(b'DUMMY_SELECTED_PHONE_SNAPSHOT')
        mapping = json.loads((self.private / 'recovery-map.json').read_text())
        mapping['vault'].update(archive=archive.name, archive_source=relative,
                                archive_sha256=hashlib.sha256(archive.read_bytes()).hexdigest())
        (self.private / 'recovery-map.json').write_text(json.dumps(mapping))
        return archive

    def test_packaged_archive_stays_outside_git_and_does_not_fetch_backup_branch(self):
        packaged = self.packaged()
        native = vault.git
        def git(repo, *args, **kwargs):
            self.assertNotIn('+refs/heads/main:refs/remotes/origin/main', args)
            return native(repo, *args, **kwargs)
        with patch.object(vault, 'git', side_effect=git):
            repo = vault.prepare(self.private, self.home)
        state = self.home / '.local/state/vaultwarden-recovery'
        receipt = json.loads((state / 'source.json').read_text())
        saved = Path(receipt['archive_path'])
        self.assertFalse(saved.is_relative_to(repo))
        self.assertEqual(saved.read_bytes(), packaged.read_bytes())
        self.assertFalse((repo / 'backups' / packaged.name).exists())
        self.assertIsNone(receipt['data_revision'])

    def test_packaged_restore_retry_uses_its_owned_ciphertext_after_input_changes(self):
        packaged = self.packaged()
        repo = vault.prepare(self.private, self.home)
        state = self.home / '.local/state/vaultwarden-recovery'
        source = json.loads((state / 'source.json').read_text())
        (state / 'restore.json').write_text(json.dumps({'context': {
            'archive': source['archive_path'], 'archive_sha256': source['archive_sha256']}}))
        packaged.unlink()
        self.assertEqual(vault.prepare(self.private, self.home), repo)
        saved = Path(source['archive_path']); saved.write_bytes(b'DUMMY_DRIFT')
        with self.assertRaises(ValueError):
            vault.prepare(self.private, self.home)
        self.assertEqual(saved.read_bytes(), b'DUMMY_DRIFT')

    def test_packaged_selection_rejects_hash_drift_and_path_escape(self):
        packaged = self.packaged()
        packaged.write_bytes(b'DUMMY_DRIFT')
        with self.assertRaises(ValueError):
            vault.prepare(self.private, self.home)
        self.assertFalse((self.home / '.local/state/vaultwarden-recovery/source.json').exists())
        path = self.private / 'recovery-map.json'
        data = json.loads(path.read_text()); data['vault']['archive_source'] = '../' + packaged.name
        path.write_text(json.dumps(data))
        with self.assertRaises(ValueError):
            vault.prepare(self.private, self.home)


class Continuation(unittest.TestCase):
    def run_failure(self, failed):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            phases = ('vault_ready', 'vault_source', 'vault_packages', 'vault_provider', 'vault_restore',
                      'vault_server', 'vault_tailnet', 'vault_backup', 'vault_client', 'vault_setup')
            stubs = '\n'.join(f'{name}() {{ echo {name} >> "$STATE/calls"; }}' for name in phases)
            result = shell(post(f'''STATE={temporary!r}
ARCH_BLUEPRINT_VAULT=1
{stubs}
{failed}() {{ return 47; }}
vault_resume
'''))
            self.assertEqual(result.returncode, 47, result.stderr)
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)
            data = json.loads((state / 'installation-report.json').read_text())
            return {p['name'].removeprefix('PROVISIONING_'): p for p in data['phases']}, (state / 'calls').read_text().splitlines()

    def test_cli_provider_failure_still_restores_server_tailnet_and_backup(self):
        phases, calls = self.run_failure('vault_provider')
        for name in ('vault_restore', 'vault_server', 'vault_tailnet', 'vault_backup'):
            self.assertIn(name, calls)
        self.assertEqual(phases['vault_client']['status'], 'BLOCKED')

    def test_tailnet_pending_still_sets_up_backup_and_blocks_client(self):
        phases, calls = self.run_failure('vault_tailnet')
        self.assertIn('vault_backup', calls)
        self.assertNotIn('vault_client', calls)
        self.assertEqual(phases['vault_setup']['status'], 'BLOCKED')

    def test_restore_failure_blocks_native_server_without_cancelling_provider(self):
        phases, calls = self.run_failure('vault_restore')
        self.assertIn('vault_provider', calls)
        for name in ('vault_server', 'vault_tailnet', 'vault_backup', 'vault_client'):
            self.assertEqual(phases[name]['status'], 'BLOCKED')


if __name__ == '__main__':
    unittest.main()
