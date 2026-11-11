#!/usr/bin/env python3
"""Exercise guarded camera permission recovery using temporary files only."""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('camera_system', ROOT / 'desired/host/zenbook/camera/reconcile.py')
system = importlib.util.module_from_spec(spec)
spec.loader.exec_module(system)


class CameraSystem(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='camera-system-test-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.state = self.root / 'state'
        self.backup = self.state / 'backup.fixture'
        self.backup.mkdir(parents=True)
        self.rule = self.root / '71-camera.rules'
        self.rule.write_text('deployed canonical rule\n')
        self.acl = self.backup / 'acls.before'
        self.acl.write_text('# file: /dev/video0\nuser::rw-\ngroup::rw-\nother::---\n')
        self.nodes = [dict(path='/dev/video0', sysfs='/sys/class/video4linux/video0',
                           route=system.RGB, index='0', rdev=20736)]
        self.metadata = dict(uid=os.getuid(), boot=Path('/proc/sys/kernel/random/boot_id').read_text().strip(),
                             nodes=self.nodes, rule_before='ABSENT', deployed_rule_sha256=system.sha(self.rule),
                             acl_sha256=system.sha(self.acl))
        self.save_metadata()
        self.patch('STATE', self.state)
        self.patch('RULE', self.rule)
        self.patch('nodes', Mock(return_value=self.nodes))
        self.trigger = self.patch('trigger', Mock())
        self.command = self.patch('command', Mock(side_effect=self.native))

    def patch(self, key, value):
        context = patch.object(system, key, value)
        self.addCleanup(context.stop)
        return context.start()

    def save_metadata(self):
        (self.backup / 'snapshot.json').write_text(json.dumps(self.metadata))

    def native(self, *args):
        if args[:4] == ('sudo', '-n', 'rm', '--'):
            Path(args[4]).unlink()
        elif args[0] == 'getfacl':
            return self.acl.read_text()
        return ''

    def unchanged(self):
        self.assertTrue(self.rule.exists())
        self.command.assert_not_called()
        self.trigger.assert_not_called()

    def test_corrupt_acl_snapshot_is_rejected_before_rule_mutation(self):
        self.acl.write_text('corrupt')
        with self.assertRaisesRegex(RuntimeError, 'snapshot ACL rusak'):
            system.rollback(self.backup)
        self.unchanged()

    def test_ai_off_policy_preserves_native_camera_during_reconstruction(self):
        config=self.root/'config';policy=config/'arch-blueprint/pc-mode'
        policy.parent.mkdir(parents=True);policy.write_text('off\n')
        with patch.dict(os.environ,XDG_CONFIG_HOME=str(config)),patch.object(system,'verify') as verify,patch.object(system,'preflight',side_effect=AssertionError('must not enable AI')):
            system.apply()
        verify.assert_called_once_with();self.unchanged()

    def test_ai_off_verify_uses_native_rule_and_never_runs_ai_preflight(self):
        config=self.root/'config';policy=config/'arch-blueprint/pc-mode'
        policy.parent.mkdir(parents=True);policy.write_text('off\n')
        native=self.root/'canonical/pc/camera-default.rules';native.parent.mkdir(parents=True);native.write_bytes(self.rule.read_bytes())
        with patch.dict(os.environ,XDG_CONFIG_HOME=str(config)),patch.object(system,'BIN',self.root/'canonical/bin'),patch.object(system.os,'access',return_value=True),patch.object(system,'preflight',side_effect=AssertionError('AI preflight')):
            system.verify()
        self.unchanged()

    def test_rule_drift_is_never_overwritten_by_rollback(self):
        self.rule.write_text('later operator change')
        with self.assertRaisesRegex(RuntimeError, 'rule berubah'):
            system.rollback(self.backup)
        self.unchanged()

    def test_different_boot_does_not_restore_old_device_numbers(self):
        self.metadata['boot'] = 'another-boot'
        self.save_metadata()
        with self.assertRaisesRegex(RuntimeError, 'beda boot'):
            system.rollback(self.backup)
        self.unchanged()

    def test_replaced_physical_device_is_not_touched(self):
        self.metadata['nodes'][0]['rdev'] = 9
        self.save_metadata()
        self.patch('nodes', Mock(return_value=[dict(self.nodes[0], rdev=20736)]))
        with self.assertRaisesRegex(RuntimeError, 'identitas physical'):
            system.rollback(self.backup)
        self.unchanged()

    def test_foreign_operator_snapshot_is_rejected(self):
        self.metadata['uid'] = os.getuid() + 1
        self.save_metadata()
        with self.assertRaisesRegex(RuntimeError, 'bukan milik'):
            system.rollback(self.backup)
        self.unchanged()

    def test_symlink_snapshot_is_not_followed(self):
        alias = self.state / 'backup.alias'
        alias.symlink_to(self.backup, target_is_directory=True)
        with self.assertRaisesRegex(RuntimeError, 'symlink'):
            system.rollback(alias)
        self.unchanged()

    def test_valid_rollback_restores_acl_and_proves_readback(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            system.rollback(self.backup)
        self.assertIn('CAMERA_NATIVE_RECOVERY=RESTORED', output.getvalue())
        self.assertFalse(self.rule.exists())
        self.trigger.assert_called_once_with(self.nodes)
        self.assertTrue(any('setfacl' in call.args for call in self.command.call_args_list))

    def test_wrong_acl_readback_never_reports_recovery_success(self):
        def native(*args):
            return 'wrong ACL' if args[0] == 'getfacl' else self.native(*args)
        self.command.side_effect = native
        output = io.StringIO()
        with contextlib.redirect_stdout(output), self.assertRaisesRegex(RuntimeError, 'readback'):
            system.rollback(self.backup)
        self.assertNotIn('RESTORED', output.getvalue())

    def test_atomic_rule_staging_failure_preserves_current_rule(self):
        candidate = self.root / 'candidate.rules'
        candidate.write_text('new approved rule')
        original = self.rule.read_bytes()

        def native(*args):
            if 'install' in args:
                Path(args[-1]).write_text('partial')
                raise RuntimeError('install failed after partial write')
            return self.native(*args)

        self.command.side_effect = native
        with self.assertRaisesRegex(RuntimeError, 'partial write'):
            system.install_rule(candidate)
        self.assertEqual(self.rule.read_bytes(), original)
        self.assertEqual(list(self.root.glob('.camera-ai.*.tmp')), [])

    def test_apply_rule_failure_invokes_bounded_recovery(self):
        here = self.root / 'canonical'
        here.mkdir()
        for name in (*system.ASSET_NAMES, system.RULE_NAME):
            (here / name).write_text('fixture payload')
        self.patch('HERE', here)
        self.patch('ASSETS', self.root / 'bin/.ai')
        self.patch('preflight', Mock(return_value=self.nodes))
        self.patch('openers', Mock(return_value=[]))
        self.patch('verify', Mock(side_effect=RuntimeError('not deployed')))
        self.patch('install_rule', Mock(side_effect=RuntimeError('rule apply failed')))
        recover = self.patch('rollback', Mock())
        with patch.object(system.grp, 'getgrnam', return_value=SimpleNamespace(gr_mem=[], gr_gid=999999)), \
                patch.dict(os.environ, DISPLAY=':fixture'), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaisesRegex(RuntimeError, 'rule apply failed'):
                system.apply()
        recover.assert_called_once()
        self.assertEqual(recover.call_args.args[0].parent, self.state)


if __name__ == '__main__':
    unittest.main(verbosity=2)
