"""Face-auth file/phase failure fixtures; no real PAM, IR or face enrollment."""
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from test_installer_contract import ROOT, module, payloads, runtime, identity, phase_stubs, post, shell

with patch.dict('sys.modules', {'identity': identity, 'payloads': payloads, 'runtime': runtime}):
    auth = module('auth')


class AuthFiles(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='auth-fixture-')
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.operator = {'username': 'frank', 'uid': os.getuid(), 'gid': os.getgid(),
                         'home': '/home/frank', 'hostname': 'frank-box', 'shell': '/bin/bash'}
        self.pam = self.root / 'etc/pam.d'
        self.pam.mkdir(parents=True)
        self.original = {'sudo': '# native sudo\nauth include system-auth\naccount include system-auth\n',
                         'login': '# native login\nauth required pam_nologin.so\nauth include system-local-login\nsession include system-local-login\n'}
        for name, text in self.original.items():
            (self.pam / name).write_text(text)
            (self.pam / name).chmod(0o644)
        self.config = self.root / 'etc/howdy/config.ini'
        self.config.parent.mkdir()
        self.config.write_bytes(b'# native package config\n')
        self.config.chmod(0o644)
        for mocker in (patch.object(payloads, 'ROOT_OWNER', (os.getuid(), os.getgid())),
                       patch.object(auth, 'package_config', return_value=self.config.read_bytes())):
            mocker.start()
            self.addCleanup(mocker.stop)

    def call(self, stage, revision='a' * 40):
        auth.lifecycle(stage, self.operator, ROOT, self.root, revision, '/dev/v4l/by-path/fixture-ir-index0')

    def test_ambiguous_login_anchor_prevents_even_config_or_browser_auth_writes(self):
        (self.pam / 'login').write_text(self.original['login'] * 2)
        with self.assertRaises(ValueError):
            self.call('config')
        self.assertEqual(self.config.read_bytes(), b'# native package config\n')
        self.assertFalse((self.pam / 'browser-auth').exists())
        self.assertFalse((self.root / 'var/lib/arch-blueprint-install/auth').exists())

    def test_native_config_pam_retry_and_rollback_keep_password_path_and_originals(self):
        self.call('config')
        self.assertIn('device_path = /dev/v4l/by-path/fixture-ir-index0', self.config.read_text())
        self.assertEqual((self.pam / 'browser-auth').stat().st_mode & 0o777, 0o644)
        self.call('pam')
        for name in self.original:
            included = 'system-local-login' if name == 'login' else 'system-auth'
            text = (self.pam / name).read_text()
            self.assertTrue(runtime.pam_valid(text, included, name == 'login'))
            self.assertEqual(text.replace('auth        sufficient      pam_howdy.so\n', ''), self.original[name])
        inode = (self.pam / 'sudo').stat().st_ino
        self.call('pam')
        self.call('verify')
        self.assertEqual((self.pam / 'sudo').stat().st_ino, inode)
        self.call('rollback')
        for name, text in self.original.items():
            self.assertEqual((self.pam / name).read_text(), text)
        self.assertFalse((self.pam / 'browser-auth').exists())
        self.assertEqual(self.config.read_bytes(), b'# native package config\n')

    def test_second_pam_write_failure_restores_first_and_config_remains_retryable(self):
        self.call('config')
        original_put = payloads.put
        def fail_login(candidate, destination, before):
            if destination == self.pam / 'login':
                raise OSError('fixture write failure')
            return original_put(candidate, destination, before)
        with patch.object(payloads, 'put', side_effect=fail_login):
            with self.assertRaises(OSError):
                self.call('pam')
        for name, text in self.original.items():
            self.assertEqual((self.pam / name).read_text(), text)
        self.call('pam')
        self.call('verify')

    def test_foreign_edit_and_changed_source_are_preserved(self):
        self.call('config')
        self.call('pam')
        (self.pam / 'sudo').write_text('# foreign change\n' + (self.pam / 'sudo').read_text())
        with self.assertRaises(ValueError):
            self.call('pam')
        with self.assertRaises(ValueError):
            self.call('rollback')
        self.assertTrue((self.pam / 'sudo').read_text().startswith('# foreign change'))
        with self.assertRaises(ValueError):
            self.call('config', 'b' * 40)

    def test_interrupted_config_write_recovers_owned_files_before_retry(self):
        original_put = payloads.put
        def crash_after_write(candidate, destination, before):
            original_put(candidate, destination, before)
            raise KeyboardInterrupt()
        with patch.object(payloads, 'put', side_effect=crash_after_write):
            with self.assertRaises(KeyboardInterrupt):
                self.call('config')
        self.call('config')
        self.call('pam')
        self.call('verify')
        self.call('rollback')
        self.assertEqual(self.config.read_bytes(), b'# native package config\n')
        self.assertFalse((self.pam / 'browser-auth').exists())

    def test_native_list_is_scoped_to_selected_user_and_never_prints_labels(self):
        with patch.object(auth.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, '0,2026-10-22 04:00:00,PRIVATE_LABEL\n\n', '')) as run:
            with contextlib.redirect_stdout(io.StringIO()) as output:
                self.assertTrue(auth.enrolled('frank'))
            self.assertEqual(output.getvalue(), '')
            self.assertEqual(run.call_args.args[0], ['howdy', '--plain', '--user', 'frank', 'list'])
        with patch.object(auth.subprocess, 'run', return_value=subprocess.CompletedProcess([], 1, '', 'native error')):
            with self.assertRaises(ValueError):
                auth.enrolled('frank')

    def test_models_use_the_declared_native_package_without_another_download(self):
        folder = self.root / 'package-models'
        folder.mkdir()
        paths = [folder / name for name in auth.MODEL_NAMES]
        for path in paths:
            path.write_bytes(b'NATIVE_MODEL_FIXTURE')
        with patch.object(auth, 'native', return_value=('\n'.join(map(str, paths)) + '\n').encode()) as native, \
                patch.object(auth, 'validate_models') as validate:
            auth.models()
            native.assert_called_once_with('pacman', '-Qlq', 'howdy-git')
            validate.assert_called_once_with(folder)
            paths[-1].unlink()
            with self.assertRaises(ValueError):
                auth.models()

    def test_enrollment_failure_blocks_pam_but_projects_and_welcome_continue(self):
        state = self.root / 'user-state'
        state.mkdir()
        (state / 'pending').touch()
        result = shell(post(f'''STATE={str(state)!r}
{phase_stubs()}
auth_enroll() {{ return 49; }}
finish_handoff() {{ echo FALSE_HANDOFF; }}
install_resume
'''))
        self.assertEqual(result.returncode, 49, result.stderr)
        called = (state / 'phases').read_text().splitlines()
        self.assertIn('github_projects', called)
        self.assertNotIn('auth_pam', called)
        self.assertNotIn('howdy_setup', called)
        self.assertNotIn('FALSE_HANDOFF', result.stdout)
        self.assertIn('Welcome to Arch Frankenstein', result.stdout)
        report = json.loads((state / 'installation-report.json').read_text())
        phases = {p['name']: p['status'] for p in report['phases']}
        self.assertEqual(phases['PROVISIONING_auth_pam'], 'BLOCKED')
        self.assertEqual(report['final'], 'FAILED')


if __name__ == '__main__':
    unittest.main()
