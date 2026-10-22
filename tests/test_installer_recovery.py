"""Private fixtures: native SSH parsing, file journal and OAuth refresh semantics."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from test_installer_contract import ROOT, identity, module, payloads, post, shell

vault = module('vault')
with patch.dict('sys.modules', {'identity': identity, 'payloads': payloads, 'vault': vault}):
    recovery = module('recovery')


def config(token='DUMMY_OLD', crypt='DUMMY_CRYPT'):
    return f'[ArchClone]\ntype = drive\ntoken = {token}\n[ArchBackupCrypt]\ntype = crypt\nremote = ArchClone:Backup\npassword = {crypt}\n'.encode()


class PrivateFiles(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix='installer-private-')
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.operator = {'username': 'frank', 'hostname': 'frank-box', 'uid': os.getuid(),
                         'gid': os.getgid(), 'home': '/home/workspaces/frank', 'shell': '/bin/bash'}
        owner = patch.object(payloads, 'ROOT_OWNER', (os.getuid(), os.getgid()))
        owner.start()
        self.addCleanup(owner.stop)

    def apply(self, name='user_rclone', content=None, **kwargs):
        recovery.install(name, content if content is not None else config(), name,
                         self.operator, self.root, 'a' * 40, **kwargs)

    def path(self, name='user_rclone'):
        return recovery.target(name, self.operator, self.root)[0]

    def test_root_and_user_configs_restore_to_distinct_owned_paths(self):
        self.apply()
        self.apply('root_rclone', config('DUMMY_ROOT'))
        self.assertEqual(self.path().read_bytes(), config())
        self.assertEqual(self.path('root_rclone').read_bytes(), config('DUMMY_ROOT'))
        for name in ('user_rclone', 'root_rclone'):
            self.assertEqual(self.path(name).stat().st_mode & 0o777, 0o600)

    def test_native_token_refresh_is_preserved_instead_of_replaced_by_old_snapshot(self):
        self.apply()
        path = self.path()
        path.write_bytes(config('DUMMY_REFRESHED'))
        self.apply()
        self.assertEqual(path.read_bytes(), config('DUMMY_REFRESHED'))
        with self.assertRaises(ValueError):
            self.apply(mode='rollback')
        self.assertEqual(path.read_bytes(), config('DUMMY_REFRESHED'))

    def test_plain_my_drive_without_crypt_restores_and_preserves_token_refresh(self):
        original = b'[ArchClone]\ntype = drive\ntoken = DUMMY_OLD\n'
        refreshed = original.replace(b'DUMMY_OLD', b'DUMMY_REFRESHED')
        for name in ('root_rclone', 'user_rclone'):
            with self.subTest(name=name):
                self.apply(name, original)
                self.path(name).write_bytes(refreshed)
                self.apply(name, original)
                self.assertEqual(self.path(name).read_bytes(), refreshed)

    def test_crypt_alias_and_shared_drive_cannot_replace_the_raw_my_drive_target(self):
        for content in (b'[ArchClone]\ntype = crypt\nremote = Other:\n',
                        b'[ArchClone]\ntype = alias\nremote = Other:\n',
                        b'[ArchClone]\ntype = drive\nteam_drive = DUMMY_SHARED\n'):
            with self.subTest(content=content):
                with self.assertRaises(ValueError):
                    self.apply(content=content)
                self.assertFalse(self.path().exists())

    def test_crypt_identity_drift_is_preserved_and_not_silently_accepted(self):
        self.apply()
        self.path().write_bytes(config(crypt='DIFFERENT_DUMMY_CRYPT'))
        with self.assertRaises(ValueError):
            self.apply()
        self.assertEqual(self.path().read_bytes(), config(crypt='DIFFERENT_DUMMY_CRYPT'))

    def test_foreign_existing_input_is_not_overwritten(self):
        path = self.path()
        path.parent.mkdir(parents=True)
        path.write_bytes(b'operator config')
        with self.assertRaises(ValueError):
            self.apply()
        self.assertEqual(path.read_bytes(), b'operator config')

    def test_interruption_after_write_recovers_then_reapplies_from_same_source(self):
        native = payloads.save
        def interrupted(path, value):
            if value['status'] == 'COMMITTED':
                raise KeyboardInterrupt()
            native(path, value)
        with patch.object(payloads, 'save', side_effect=interrupted), self.assertRaises(KeyboardInterrupt):
            self.apply()
        self.apply()
        self.assertEqual(self.path().read_bytes(), config())
        self.apply(mode='rollback')
        self.assertFalse(self.path().exists())

    def test_native_ssh_fingerprint_is_checked_before_installing_the_private_key(self):
        key = self.root / 'dummy-key'
        subprocess.run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', 'DUMMY_PASS', '-f', str(key)], check=True, capture_output=True)
        fingerprint = subprocess.check_output(['ssh-keygen', '-E', 'sha256', '-lf', str(key)], text=True).split()[1]
        with self.assertRaises(ValueError):
            self.apply('ssh_key', key.read_bytes(), expected_fingerprint='SHA256:WrongDummy')
        self.assertFalse(self.path('ssh_key').exists())
        self.apply('ssh_key', key.read_bytes(), expected_fingerprint=fingerprint)
        self.assertEqual(self.path('ssh_key').read_bytes(), key.read_bytes())

    def test_missing_unrelated_rclone_mapping_does_not_block_selected_ssh_source(self):
        private = self.root / 'private'
        (private / 'inputs/recovery').mkdir(parents=True)
        (private / 'inputs/recovery/key').write_bytes(b'DUMMY_KEY')
        (private / 'inputs/recovery.json').write_text(json.dumps({'schema': 1, 'ssh_passphrase': '', 'artifacts': {
            'ssh_key': {'kind': 'file', 'path': 'inputs/recovery/key'},
            'root_rclone': {'kind': 'vault-note', 'item_id': ''},
            'user_rclone': {'kind': 'vault-note', 'item_id': ''}}}))
        self.assertEqual(recovery.source('ssh_key', private, self.root)[0], b'DUMMY_KEY\n')
        with self.assertRaises(ValueError):
            recovery.source('root_rclone', private, self.root)


class Continuation(unittest.TestCase):
    def test_stored_passphrase_reaches_native_sealing_stdin_without_a_tty(self):
        script = (ROOT / 'desired/host/zenbook/ssh-agent/reconcile.sh').read_text().rsplit('\ncase ${1:-} in', 1)[0]
        with tempfile.TemporaryDirectory() as temporary:
            private = Path(temporary)
            (private / 'inputs').mkdir()
            (private / 'inputs/recovery.json').write_text(json.dumps({'ssh_passphrase': 'DUMMY_TPM_INPUT'}))
            helper = private / 'reconciler-functions.sh'
            helper.write_text(script)
            result = shell(f'''source {str(helper)!r}
ARCH_BLUEPRINT_CREDENTIALS_DIR={temporary!r}
CAPTURE={str(private / 'native-sealing-stdin')!r}
sudo() {{
    if [[ $1 == -n ]]; then shift; fi
    case "$1" in
        systemd-creds)
            if [[ $2 == encrypt ]]; then cat > "$CAPTURE"; fi
            ;;
        install|rm|chown|chmod|mv) : ;;
        *) return 93 ;;
    esac
}}
enroll_credential
''', env={'XDG_RUNTIME_DIR': temporary})
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((private / 'native-sealing-stdin').read_text(), 'DUMMY_TPM_INPUT')
            self.assertNotIn('DUMMY_TPM_INPUT', result.stdout + result.stderr)

    def test_private_file_configs_continue_when_vault_notes_are_blocked(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary) / 'state'
            state.mkdir()
            private = Path(temporary) / 'private'
            (private / 'inputs').mkdir(parents=True)
            (private / 'inputs/recovery.json').write_text(json.dumps({'artifacts': {
                'ssh_key': {'kind': 'vault-note'}, 'user_rclone': {'kind': 'file'}, 'root_rclone': {'kind': 'file'}}}))
            result = shell(post(f'''STATE={str(state)!r}
ARCH_BLUEPRINT_RECOVERY=1
ARCH_BLUEPRINT_CREDENTIALS_DIR={str(private)!r}
export ARCH_BLUEPRINT_CREDENTIALS_DIR
recovery_ready() {{ :; }}
recovery_vault_ready() {{ return 47; }}
recovery_ssh_file() {{ echo FALSE_SSH; }}
recovery_user_rclone() {{ echo USER_FILE; }}
recovery_root_rclone() {{ echo ROOT_FILE; }}
recovery_resume
'''))
            self.assertEqual(result.returncode, 47, result.stderr)
            self.assertIn('USER_FILE', result.stdout)
            self.assertIn('ROOT_FILE', result.stdout)
            self.assertNotIn('FALSE_SSH', result.stdout)

    def test_missing_ssh_still_restores_root_and_user_rclone_then_reports_partial(self):
        with tempfile.TemporaryDirectory() as temporary:
            result = shell(post(f'''STATE={temporary!r}
ARCH_BLUEPRINT_RECOVERY=1
recovery_ready() {{ :; }}
recovery_vault_ready() {{ :; }}
recovery_dependency() {{ echo recovery_vault_ready; }}
recovery_ssh_file() {{ return 47; }}
recovery_ssh_agent() {{ echo FALSE_AGENT; }}
recovery_user_rclone() {{ echo USER_CONFIG; }}
recovery_root_rclone() {{ echo ROOT_CONFIG; }}
recover() {{ echo FALSE_RECOVERED; }}
recovery_resume
'''))
            self.assertEqual(result.returncode, 47, result.stderr)
            self.assertIn('USER_CONFIG', result.stdout)
            self.assertIn('ROOT_CONFIG', result.stdout)
            self.assertNotIn('FALSE_AGENT', result.stdout)
            self.assertNotIn('FALSE_RECOVERED', result.stdout)
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)


if __name__ == '__main__':
    unittest.main()
