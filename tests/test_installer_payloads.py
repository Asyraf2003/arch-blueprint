"""Fresh files, durable recovery and drift preservation in disposable roots only."""
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from test_installer_contract import ROOT, payloads, post, shell


class PowerCut(BaseException):
    pass


class FreshFiles(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='installer-files-')
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        self.root = self.folder / 'target'
        self.repo = self.folder / 'source'
        self.operator = {'username': 'frank', 'hostname': 'frank-box',
                         'uid': max(1, os.getuid()), 'gid': max(1, os.getgid()),
                         'home': '/home/workspaces/frank', 'shell': '/bin/bash'}
        self.home = self.root / 'home/workspaces/frank'
        self.state = self.root / 'var/lib/arch-blueprint-install/payloads'
        self.mapping = self.repo / 'scripts/installer/payloads.json'
        self.mapping.parent.mkdir(parents=True)
        (self.repo / 'desired/host/zenbook/bin').mkdir(parents=True)
        self.rows = [['home', 'bashrc', '.bashrc', '0644'],
                     ['home', 'openbox', '.config/openbox/rc.xml', '0644'],
                     ['root', 'root-file', '/etc/blueprint-fixture.conf', '0644']]
        for source in ('bashrc', 'openbox', 'root-file'):
            (self.repo / source).write_text('canonical ' + source + '\n')
        for name in ('ds', 'secure-launch', 'helpme'):
            path = self.repo / 'desired/host/zenbook/bin' / name
            path.write_text('#!/bin/bash\necho fixture\n')
            path.chmod(0o755)
        self.write_map()
        owner = patch.object(payloads, 'ROOT_OWNER', (os.getuid(), os.getgid()))
        owner.start()
        self.addCleanup(owner.stop)

    def write_map(self):
        self.mapping.write_text(json.dumps(self.rows))

    def call(self, mode, revision='a' * 40):
        with contextlib.redirect_stdout(io.StringIO()):
            if mode == 'verify-pending':
                payloads.materialize('verify', self.repo, self.operator, self.root, revision, pending_override=True)
            else:
                payloads.materialize(mode, self.repo, self.operator, self.root, revision)

    def journal(self):
        return json.loads((self.state / 'journal.json').read_text())

    def pending_skeleton(self):
        (self.home / '.local/state/arch-blueprint-install').mkdir(parents=True)
        (self.home / '.local/state/arch-blueprint-install/pending').touch()
        skeleton = self.root / 'etc/skel/.bashrc'
        skeleton.parent.mkdir(parents=True)
        skeleton.write_text('native skeleton\n')
        (self.home / '.bashrc').write_bytes(skeleton.read_bytes())
        (self.home / '.bashrc').chmod(0o644)

    def cut_after_first_write(self):
        native_put = payloads.put
        def interrupted(*args):
            native_put(*args)
            raise PowerCut()
        with patch.object(payloads, 'put', side_effect=interrupted), self.assertRaises(PowerCut):
            self.call('apply')
        self.assertEqual(self.journal()['status'], 'APPLYING')

    def test_empty_root_home_materializes_correct_paths_modes_owners_and_receipt(self):
        self.assertFalse(self.home.exists())
        self.call('apply')
        self.call('verify')
        receipt = json.loads((self.state / 'receipt.json').read_text())
        self.assertEqual(len(receipt['files']), 6)
        for record in receipt['files']:
            path = Path(record['path'])
            self.assertTrue(path.is_relative_to(self.root))
            self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(), record['sha256'])
            metadata = path.stat()
            self.assertEqual((metadata.st_mode & 0o7777, metadata.st_uid, metadata.st_gid),
                             (record['mode'], record['uid'], record['gid']))
        self.assertEqual((self.home / '.local/bin/secure-launch').stat().st_mode & 0o777, 0o711)
        self.assertEqual((self.home / '.local/bin/ds').stat().st_mode & 0o777, 0o755)
        self.assertFalse((self.home / 'bin/secure-launch').exists())
        self.assertEqual((self.state / 'receipt.json').stat().st_mode & 0o777, 0o600)

    def test_exact_files_are_reused_and_repeat_apply_retains_original_owned_rollback(self):
        self.home.mkdir(parents=True)
        reused = self.home / '.bashrc'
        reused.write_bytes((self.repo / 'bashrc').read_bytes())
        reused.chmod(0o644)
        before = payloads.snapshot(reused)
        self.call('apply')
        journal = (self.state / 'journal.json').read_bytes()
        inode = (self.home / 'bin/helpme').stat().st_ino
        self.call('apply')
        self.call('verify')
        self.assertEqual((self.state / 'journal.json').read_bytes(), journal)
        self.assertEqual((self.home / 'bin/helpme').stat().st_ino, inode)
        self.call('rollback')
        self.call('rollback')
        self.assertEqual(payloads.snapshot(reused), before)
        self.assertFalse((self.home / 'bin/helpme').exists())
        self.assertFalse((self.state / 'receipt.json').exists())

    def test_drift_in_later_openbox_or_helpme_target_prevents_all_payload_writes(self):
        for relative in ('.config/openbox/rc.xml', 'bin/helpme'):
            with self.subTest(relative=relative):
                target = self.home / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text('operator AppFlowy/helpme overlay\n')
                before = payloads.snapshot(target)
                with self.assertRaisesRegex(ValueError, 'Existing payload differs'):
                    self.call('apply')
                self.assertEqual(payloads.snapshot(target), before)
                self.assertFalse((self.home / '.bashrc').exists())
                self.assertFalse((self.root / 'etc/blueprint-fixture.conf').exists())
                self.assertFalse((self.state / 'receipt.json').exists())
                target.unlink()

    def test_matching_bytes_with_wrong_mode_are_preserved_as_drift(self):
        self.home.mkdir(parents=True)
        target = self.home / '.bashrc'
        target.write_bytes((self.repo / 'bashrc').read_bytes())
        target.chmod(0o600)
        before = payloads.snapshot(target)
        with self.assertRaises(ValueError):
            self.call('apply')
        self.assertEqual(payloads.snapshot(target), before)

    def test_symlink_parent_is_refused_without_touching_referenced_files(self):
        self.home.mkdir(parents=True)
        outside = self.folder / 'outside'
        outside.mkdir()
        (self.home / '.config').symlink_to(outside, target_is_directory=True)
        with self.assertRaises(ValueError):
            self.call('apply')
        self.assertEqual(list(outside.iterdir()), [])
        self.assertFalse((self.home / '.bashrc').exists())

    def test_duplicate_traversal_and_symlink_sources_fail_before_write(self):
        original = self.rows.copy()
        for row in (self.rows[0], ['home', 'bashrc', '../escape', '0644'],
                    ['root', 'bashrc', '/etc/../escape', '0644']):
            self.rows = original + [row]
            self.write_map()
            with self.subTest(row=row), self.assertRaises(ValueError):
                self.call('apply')
            self.assertFalse((self.home / '.bashrc').exists())
        self.rows = original
        self.write_map()
        (self.repo / 'bashrc').unlink()
        (self.repo / 'bashrc').symlink_to(self.repo / 'openbox')
        with self.assertRaises(ValueError):
            self.call('apply')
        self.assertFalse((self.home / '.bashrc').exists())

    def test_native_skeleton_is_backed_up_and_first_login_handoff_is_preserved(self):
        self.pending_skeleton()
        self.rows.append(['home', 'profile', '.bash_profile', '0644'])
        self.write_map()
        (self.repo / 'profile').write_text('canonical profile\n')
        handoff = self.home / '.bash_profile'
        handoff.write_text('private continue handoff\n')
        original = (self.home / '.bashrc').read_bytes()
        with patch.object(payloads.subprocess, 'check_output', return_value='bash\n'):
            self.call('apply')
        self.assertEqual(handoff.read_text(), 'private continue handoff\n')
        self.assertEqual((self.home / '.bash_profile.canonical').read_text(), 'canonical profile\n')
        self.call('rollback')
        self.assertEqual((self.home / '.bashrc').read_bytes(), original)
        self.assertEqual(handoff.read_text(), 'private continue handoff\n')
        self.assertFalse((self.home / '.bash_profile.canonical').exists())

    def test_payload_receipt_transitions_from_pending_profile_to_canonical_after_handoff(self):
        self.pending_skeleton()
        self.rows.append(['home', 'profile', '.bash_profile', '0644'])
        self.write_map()
        (self.repo / 'profile').write_text('canonical profile\n')
        (self.home / '.bash_profile').write_text('temporary first-login handoff\n')
        (self.home / '.bash_profile').chmod(0o644)
        with patch.object(payloads.subprocess, 'check_output', return_value='bash\n'):
            self.call('apply')
        pending_receipt = json.loads((self.state / 'receipt.json').read_text())
        self.assertTrue(pending_receipt['context']['pending'])
        (self.home / '.local/state/arch-blueprint-install/pending').unlink()
        self.call('verify-pending')
        canonical = self.home / '.bash_profile.canonical'
        self.assertEqual(canonical.read_text(), 'canonical profile\n')
        (self.home / '.bash_profile').write_bytes(canonical.read_bytes())
        (self.home / '.bash_profile').chmod(0o644)
        canonical.unlink()
        self.call('apply')
        self.call('verify')
        receipt = json.loads((self.state / 'receipt.json').read_text())
        self.assertFalse(receipt['context']['pending'])
        self.assertIn(str(self.home / '.bash_profile'), {item['path'] for item in receipt['files']})

    def test_failed_apply_restores_prior_receipt_and_owned_files(self):
        self.state.mkdir(parents=True)
        receipt = self.state / 'receipt.json'
        receipt.write_text('previous receipt\n')
        receipt.chmod(0o600)
        native_put = payloads.put
        injected = False
        def failed(candidate, destination, before):
            nonlocal injected
            native_put(candidate, destination, before)
            if destination == receipt and not injected:
                injected = True
                raise OSError('injected failure after receipt write')
        with patch.object(payloads, 'put', side_effect=failed), self.assertRaises(OSError):
            self.call('apply')
        self.assertEqual(receipt.read_text(), 'previous receipt\n')
        self.assertFalse((self.home / '.bashrc').exists())
        self.assertEqual(self.journal()['status'], 'ROLLED_BACK')

    def test_interrupted_apply_recovers_on_same_source_retry(self):
        self.cut_after_first_write()
        with self.assertRaises(ValueError):
            self.call('verify')
        self.call('apply')
        self.call('verify')
        self.assertEqual(self.journal()['status'], 'COMMITTED')

    def test_sigkill_recovery_removes_only_the_recorded_staging_inode(self):
        script = '''import json,os,signal,sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import payloads
payloads.ROOT_OWNER=(os.getuid(),os.getgid())
native_put=payloads.put
def killed(*args):
    native_put(*args)
    os.kill(os.getpid(),signal.SIGKILL)
payloads.put=killed
payloads.materialize('apply',Path(sys.argv[2]),json.loads(sys.argv[3]),Path(sys.argv[4]),'a'*40)
'''
        result = subprocess.run([sys.executable, '-B', '-c', script, str(ROOT / 'scripts/installer'),
                                 str(self.repo), json.dumps(self.operator), str(self.root)], capture_output=True)
        self.assertEqual(result.returncode, -9, result.stderr)
        self.assertEqual(len(list(self.home.glob('.blueprint-*'))), 1)
        foreign = self.home / '.blueprint-operator-owned'
        foreign.write_text('foreign unrelated file\n')
        self.call('apply')
        self.call('verify')
        self.assertEqual(list(self.home.glob('.blueprint-*')), [foreign])
        self.assertEqual(foreign.read_text(), 'foreign unrelated file\n')

    def test_interrupted_apply_refuses_changed_source_without_touching_owned_file(self):
        self.cut_after_first_write()
        before = payloads.snapshot(self.home / '.bashrc')
        with self.assertRaisesRegex(ValueError, 'source/context differs'):
            self.call('apply', 'b' * 40)
        self.assertEqual(payloads.snapshot(self.home / '.bashrc'), before)
        self.assertEqual(self.journal()['status'], 'APPLYING')

    def test_rollback_preserves_foreign_edit_and_reports_recovery_required(self):
        self.call('apply')
        target = self.home / '.bashrc'
        target.write_text('new operator edit\n')
        before = payloads.snapshot(target)
        with self.assertRaises(ValueError):
            self.call('rollback')
        self.assertEqual(payloads.snapshot(target), before)
        self.assertFalse((self.home / 'bin/helpme').exists())
        self.assertEqual(self.journal()['status'], 'RECOVERY_REQUIRED')

    def test_identical_concurrent_file_with_different_inode_is_not_owned_by_apply(self):
        target = self.home / '.bashrc'
        def concurrent(candidate, destination, before):
            destination.write_bytes(candidate.read_bytes())
            destination.chmod(candidate.stat().st_mode & 0o777)
            raise OSError('concurrent writer won')
        with patch.object(payloads, 'put', side_effect=concurrent), self.assertRaises(ValueError):
            self.call('apply')
        self.assertTrue(target.exists())
        self.assertEqual(target.read_bytes(), (self.repo / 'bashrc').read_bytes())
        self.assertEqual(self.journal()['status'], 'RECOVERY_REQUIRED')

    def test_power_cut_during_baseline_restore_can_resume_rollback(self):
        self.pending_skeleton()
        with patch.object(payloads.subprocess, 'check_output', return_value='bash\n'):
            self.cut_after_first_write()
        native_put = payloads.put
        def interrupted(*args):
            native_put(*args)
            raise PowerCut()
        with patch.object(payloads, 'put', side_effect=interrupted), self.assertRaises(PowerCut):
            self.call('rollback')
        self.assertEqual((self.home / '.bashrc').read_text(), 'native skeleton\n')
        self.call('rollback')
        self.assertEqual(self.journal()['status'], 'ROLLED_BACK')

    def test_verify_requires_receipt_for_current_rendered_files_and_source(self):
        self.call('apply')
        receipt = self.state / 'receipt.json'
        good = receipt.read_bytes()
        receipt.write_text('{}\n')
        with self.assertRaises(ValueError):
            self.call('verify')
        receipt.write_bytes(good)
        with self.assertRaises(ValueError):
            self.call('verify', 'b' * 40)
        self.call('verify')


class FileEntryPoints(unittest.TestCase):
    def test_secure_launch_receipt_only_after_exact_target_and_0711_mode(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            target = home / '.local/bin/secure-launch'
            target.parent.mkdir(parents=True)
            source = ROOT / 'desired/host/zenbook/bin/secure-launch'
            target.write_bytes(source.read_bytes())
            target.chmod(0o755)
            receipt = home / '.local/state/personal-arch-v2/secure-launch/latest-successful.sha256'
            env = {**os.environ, 'HOME': str(home), 'XDG_STATE_HOME': str(home / '.local/state')}
            command = ['bash', str(ROOT / 'pilot/secure-launch.sh'), 'record-current']
            self.assertNotEqual(subprocess.run(command, env=env, capture_output=True).returncode, 0)
            self.assertFalse(receipt.exists())
            target.chmod(0o711)
            before = payloads.snapshot(target)
            result = subprocess.run(command, env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(payloads.snapshot(target), before)
            self.assertEqual(receipt.read_text().strip(), hashlib.sha256(source.read_bytes()).hexdigest())
            self.assertEqual(receipt.stat().st_mode & 0o777, 0o600)

    def test_file_failure_is_reported_and_verification_is_blocked_without_services(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            result = shell(post(f'''STATE={temporary!r}
ARCH_BLUEPRINT_FILES=1
files_packages_ready() {{ :; }}
payloads() {{ return 47; }}
payload_verification() {{ echo FALSE_VERIFY; }}
systemctl() {{ echo FALSE_ACTIVATION; return 93; }}
packages() {{ echo FALSE_PACKAGES; return 94; }}
files_resume
'''))
            self.assertEqual(result.returncode, 47, result.stderr)
            self.assertNotIn('FALSE_', result.stdout)
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)
            data = json.loads((state / 'installation-report.json').read_text())
            phases = {row['name']: row for row in data['phases']}
            self.assertEqual(phases['PROVISIONING_payloads']['status'], 'FAIL')
            self.assertEqual(phases['PROVISIONING_payload_verification']['status'], 'BLOCKED')
            self.assertEqual(data['final'], 'FAILED')


if __name__ == '__main__':
    unittest.main()
