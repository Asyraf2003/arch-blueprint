#!/usr/bin/env python3
"""Input-owner staging: native file formats; no live inputs or provider login.

Default CI uses a tiny explicit private-check provider stub. --credentials-source
runs these same new cases against the pinned actual private check code instead.
"""
import argparse
import copy
import importlib.util
import json
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('assembly_fixture', Path(__file__).with_name('native-recovery-assembly.py'))
fixtures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixtures)
kit, assembly, native = fixtures.kit, fixtures.assembly, fixtures.native
import staged_inputs

INPUTS_COMMIT = '07ac146ff9a81440b09b132e017754aace682494'
OPTIONS = None


class InputOwners(fixtures.Assembly):
    # Keep only this subclass's cases; the accepted parent suite runs separately.
    def setUp(self):
        super().setUp()
        if OPTIONS and OPTIONS.credentials_source:
            self.private_source = OPTIONS.credentials_source
            revision = INPUTS_COMMIT
        else:
            self.private_source = self.root / 'stub-private-check-code'
            self.private_source.mkdir()
            native(['git', 'init', '-q', str(self.private_source)])
            (self.private_source / 'start').write_text('import json\n'
                'def check(root):\n'
                ' value=json.loads((root/"inputs/credentials.json").read_text())\n'
                ' return 0 if value["vault"]["master_password"] else 2\n')
            for name in ('installer_source.py', 'recovery_inputs.py', 'keyring_inputs.py'):
                (self.private_source / name).write_text('# Explicit fixture provider only\n')
            native(['git', '-C', str(self.private_source), 'add', '.'])
            native(['git', '-C', str(self.private_source), '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid',
                    '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Dummy private checker boundary'])
            revision = native(['git', '-C', str(self.private_source), 'rev-parse', 'HEAD']).decode().strip()
        self.ctx['revisions']['credentials'] = revision
        self.ctx['required_owners'] = sorted(kit.OWNERS)
        self.ctx['features'] += ['projects']
        for owner in staged_inputs.OWNERS:
            (self.stage / owner).mkdir(mode=0o700)
            (self.stage / owner / 'inputs').mkdir(mode=0o700)
        # Disposable values are generated per case, never retained in source.
        dummy = lambda: 'fixture-' + secrets.token_hex(16)
        self.credentials = {'schema': 1, 'identity': {'username': 'fixture', 'hostname': 'fixture-host',
            **{field: dummy() for field in ('root_password', 'user_password', 'guest_password', 'luks_passphrase')}},
            'github': {'token': dummy()},
            'vault': {'email': 'dummy@example.invalid', 'master_password': dummy()},
            'tailscale': {'auth_key': ''}}
        self.write_json('credentials', 'credentials.json', self.credentials)
        identity = self.stage / 'credentials/inputs/vault/identity.txt'
        identity.parent.mkdir()
        native(['age-keygen', '-o', str(identity)])
        key = self.root / 'dummy-ssh'
        native(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', str(key)])
        self.recovery = {'schema': 1, 'ssh_passphrase': '', 'artifacts': {
            name: {'kind': 'file', 'path': 'inputs/recovery/' + name} for name in ('ssh_key', 'user_rclone', 'root_rclone')}}
        self.write_json('recovery', 'recovery.json', self.recovery)
        folder = self.stage / 'recovery/inputs/recovery'
        folder.mkdir()
        shutil.copyfile(key, folder / 'ssh_key')
        for name in ('user_rclone', 'root_rclone'):
            (folder / name).write_text('[ArchClone]\ntype = drive\ntoken = DUMMY_' + name + '\n')
        self.projects = {'schema': 1, 'selection_complete': True, 'projects': [{
            'repository': 'Example/dummy', 'private_files': [{'source_repository': 'Asyraf2003/arch-credentials',
                'source_path': 'inputs/project-state/dummy.env', 'destination': 'projects/dummy/.env'}]}]}
        self.write_json('projects', 'projects.json', self.projects)
        target = self.stage / 'projects/files/projects/dummy/.env'
        target.parent.mkdir(parents=True)
        target.write_bytes(b'DUMMY_PROJECT_ENV=1\n')

    def write_json(self, owner, name, value):
        (self.stage / owner / 'inputs' / name).write_bytes(kit.encoded(value))

    def seal(self, owner):
        checksum = staged_inputs.seal(owner, self.stage / owner, self.ctx, self.private_source)
        self.expected[owner] = checksum
        return checksum

    def all_sealed(self):
        for owner in sorted(staged_inputs.OWNERS):
            self.seal(owner)

    def create(self):
        return assembly.create(self.stage, self.ctx, self.expected, self.recipients,
                               self.candidate, self.repo, self.private_source)

    def test_all_five_selected_owners_roundtrip_and_expected_manifest_binding(self):
        self.all_sealed()
        self.create()
        proof = kit.inspect(self.candidate, self.keys[1], self.ctx)
        self.assertEqual({record['owner'] for record in proof['manifest']['files'].values()}, kit.OWNERS)
        self.assertEqual(proof['manifest']['files']['projects/files/projects/dummy/.env']['sha256'],
                         kit.sha(self.stage / 'projects/files/projects/dummy/.env'))
        self.scratch_removed()

    def test_missing_credential_native_input_or_native_rejection_has_no_receipt(self):
        self.credentials['vault']['master_password'] = ''
        self.write_json('credentials', 'credentials.json', self.credentials)
        with self.assertRaisesRegex(kit.KitError, 'CREDENTIALS_NATIVE_CHECK_FAILED'):
            self.seal('credentials')
        self.assertFalse((self.stage / 'credentials/manifest.json').exists())
        (self.stage / 'credentials/inputs/vault/identity.txt').unlink()
        with self.assertRaisesRegex(kit.KitError, 'INPUT_OWNER_LAYOUT_INVALID'):
            self.seal('credentials')

    def test_private_checker_requires_selected_git_object_not_working_tree(self):
        self.ctx['revisions']['credentials'] = '0' * 40
        with self.assertRaisesRegex(kit.KitError, 'CREDENTIALS_SOURCE_OBJECT_MISSING'):
            self.seal('credentials')

    def test_unknown_project_choice_is_not_intentionally_empty(self):
        self.projects['selection_complete'] = False
        self.write_json('projects', 'projects.json', self.projects)
        with self.assertRaises(ValueError):
            self.seal('projects')
        self.assertFalse((self.stage / 'projects/manifest.json').exists())
        self.projects = {'schema': 1, 'selection_complete': True, 'projects': []}
        self.write_json('projects', 'projects.json', self.projects)
        shutil.rmtree(self.stage / 'projects/files')
        self.seal('projects')

    def test_every_mapped_project_file_must_be_staged_and_no_extras(self):
        path = self.stage / 'projects/files/projects/dummy/.env'
        path.unlink()
        with self.assertRaisesRegex(kit.KitError, 'PROJECT_STAGED_FILE_MISSING'):
            self.seal('projects')
        path.write_bytes(b'DUMMY')
        (path.parent / 'extra').write_bytes(b'DUMMY_UNMAPPED')
        with self.assertRaisesRegex(kit.KitError, 'INPUT_OWNER_LAYOUT_INVALID'):
            self.seal('projects')

    def test_recovery_file_formats_and_dependency_on_native_vault(self):
        path = self.stage / 'recovery/inputs/recovery/user_rclone'
        saved = path.read_bytes()
        path.write_bytes(b'private DUMMY_INJECTED_CONFIG_LINE')
        with self.assertRaisesRegex(kit.KitError, 'RCLONE_NATIVE_FORMAT_INVALID'):
            self.seal('recovery')
        path.write_bytes(saved)
        self.recovery['artifacts']['ssh_key'] = {'kind': 'vault-note', 'item_id': '00000000-0000-4000-8000-000000000001'}
        self.write_json('recovery', 'recovery.json', self.recovery)
        (self.stage / 'recovery/inputs/recovery/ssh_key').unlink()
        self.ctx['required_owners'].remove('vault')
        with self.assertRaisesRegex(kit.KitError, 'RECOVERY_VAULT_DEPENDENCY_MISSING'):
            self.seal('recovery')
        self.ctx['required_owners'].append('vault')
        # This certifies only mapping/dependency; no selected note is accessed.
        self.seal('recovery')

    def test_manifest_revision_file_hash_and_independent_selection_are_enforced(self):
        self.all_sealed()
        manifest = self.stage / 'projects/manifest.json'
        original = manifest.read_bytes()
        selected = self.expected['projects']
        value = kit.decode(original)
        value['revision'] = '0' * 40
        manifest.write_bytes(kit.encoded(value))
        self.expected['projects'] = kit.sha(manifest)
        with self.assertRaisesRegex(kit.KitError, 'INPUT_MANIFEST_CONTEXT_MISMATCH'):
            self.create()
        manifest.write_bytes(original)
        self.expected['projects'] = '0' * 64
        with self.assertRaisesRegex(kit.KitError, 'OWNER_SELECTION_MISMATCH'):
            self.create()
        self.expected['projects'] = selected
        path = self.stage / 'projects/files/projects/dummy/.env'
        path.write_bytes(b'DUMMY_REPLACED_BYTES')
        with self.assertRaisesRegex(kit.KitError, 'INPUT_MANIFEST_HASH_MISMATCH'):
            self.create()
        self.assertFalse(self.candidate.exists())
        self.scratch_removed()

    def test_seal_preserves_existing_receipt_and_refuses_git_or_link_outputs(self):
        self.seal('projects')
        path = self.stage / 'projects/manifest.json'
        before = path.read_bytes()
        with self.assertRaisesRegex(kit.KitError, 'INPUT_MANIFEST_EXISTS'):
            self.seal('projects')
        self.assertEqual(path.read_bytes(), before)
        with self.assertRaisesRegex(kit.KitError, 'OUTSIDE_GIT'):
            staged_inputs.seal('projects', self.repo, self.ctx)
        (self.stage / 'recovery/link').symlink_to(path)
        with self.assertRaises(kit.KitError):
            self.seal('recovery')

    def test_inflight_file_change_during_native_check_never_seals(self):
        original = staged_inputs.content
        def change(*args, **kwargs):
            result = original(*args, **kwargs)
            (self.stage / 'projects/files/projects/dummy/.env').write_bytes(b'DUMMY_CHANGED')
            return result
        with patch.object(staged_inputs, 'content', side_effect=change), self.assertRaisesRegex(kit.KitError, 'INPUT_CHANGED_DURING_VALIDATION'):
            self.seal('projects')
        self.assertFalse((self.stage / 'projects/manifest.json').exists())

    def test_duplicate_json_and_mapping_control_characters_are_rejected(self):
        path = self.stage / 'projects/inputs/projects.json'
        path.write_bytes(b'{"schema":1,"schema":1}')
        with self.assertRaisesRegex(kit.KitError, 'DUPLICATE_JSON_KEY'):
            self.seal('projects')
        self.projects['projects'][0]['private_files'][0]['source_path'] = 'inputs/tab\tinjected'
        self.write_json('projects', 'projects.json', self.projects)
        with self.assertRaisesRegex(kit.KitError, 'PROJECT_MAPPING_CONTROL_CHARACTER'):
            self.seal('projects')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--credentials-source', type=Path)
    OPTIONS = parser.parse_args()
    # Inheritance shares setup/helpers, not the already accepted parent cases.
    cases = [name for name in InputOwners.__dict__ if name.startswith('test_')]
    result = unittest.TextTestRunner(verbosity=2).run(unittest.TestSuite(InputOwners(name) for name in sorted(cases)))
    print(json.dumps({'input_owner_cases': result.testsRun, 'result': 'PASS' if result.wasSuccessful() else 'FAIL',
                      'private_check': INPUTS_COMMIT if OPTIONS.credentials_source else 'explicit CI provider stub',
                      'real_inputs_or_items': 'NOT_PROVEN', 'workstation': 'NOT_PROVEN'}))
    raise SystemExit(0 if result.wasSuccessful() else 1)
