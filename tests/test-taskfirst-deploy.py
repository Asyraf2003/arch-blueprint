#!/usr/bin/env python3
"""Root-only files fixture: all targets, state and systemctl redirected/mocked."""
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('deploy',ROOT/'desired/host/zenbook/taskfirst/reconcile.py')
d=importlib.util.module_from_spec(spec);spec.loader.exec_module(d)
if os.getuid()!=0:raise SystemExit('UNAVAILABLE: run as root for root-owner file verification; no live paths used')


class Deploy(unittest.TestCase):
    def setUp(self):
        temp=tempfile.TemporaryDirectory(prefix='taskfirst-files-test.');self.addCleanup(temp.cleanup)
        self.root=Path(temp.name)
        self.files=[(d.HERE/'helper',self.root/'helper',0o755),(d.HERE/'feedback.py',self.root/'feedback.py',0o644)]
        def install(data,path,mode):path.write_bytes(data);path.chmod(mode)
        self.install=install
        def run(*args,**kwargs):
            if args[:5]==('sudo','-n','rm','-f','--'):
                target=Path(args[5]);self.assertEqual(target.parent,self.root);target.unlink(missing_ok=True)
            else:raise AssertionError('unexpected native command: '+repr(args))
        for p in (patch.object(d,'files',return_value=self.files),patch.object(d,'STATE',self.root/'state'),
                  patch.object(d,'quiet'),patch.object(d,'ctl'),patch.object(d,'install',side_effect=install),patch.object(d,'run',side_effect=run)):
            p.start();self.addCleanup(p.stop)

    def test_replay_verify_and_absent_baseline_restore(self):
        d.apply();d.verify();d.apply();d.verify()
        latest=json.loads((d.STATE/'latest.json').read_text())
        # Latest backup restores previous files, not original absence.
        backups=sorted(d.STATE.glob('backup.*'),key=lambda p:p.stat().st_mtime_ns)
        original=json.loads((backups[0]/'receipt.json').read_text())
        d.rollback(original['backup'])
        self.assertFalse(self.files[0][1].exists());self.assertFalse(self.files[1][1].exists())

    def test_foreign_file_and_drift_preserved(self):
        self.files[0][1].write_bytes(b'foreign')
        with self.assertRaises(RuntimeError):d.apply()
        self.assertEqual(self.files[0][1].read_bytes(),b'foreign')
        self.files[0][1].unlink();d.apply()
        receipt=json.loads((d.STATE/'latest.json').read_text());self.files[0][1].write_bytes(b'edited')
        with self.assertRaises(RuntimeError):d.rollback(receipt['backup'])
        self.assertEqual(self.files[0][1].read_bytes(),b'edited')

    def test_partial_write_failure_restores_absence(self):
        def install(data,path,mode):
            if path==self.files[1][1]:raise OSError('injected write error')
            self.install(data,path,mode)
        with patch.object(d,'install',side_effect=install):
            with self.assertRaises(OSError):d.apply()
        self.assertFalse(self.files[0][1].exists());self.assertFalse(self.files[1][1].exists())

    def test_symlink_and_foreign_restore_receipt_refused(self):
        self.files[0][1].symlink_to(self.root/'other')
        with self.assertRaises(RuntimeError):d.apply()
        self.files[0][1].unlink();d.apply()
        receipt=json.loads((d.STATE/'latest.json').read_text())
        receipt['before'][0]['path']='/unrelated/path'
        with self.assertRaises(RuntimeError):d.restore(receipt)

    def test_reconstruct_matching_active_files_does_not_redeploy(self):
        d.apply()
        receipt=(d.STATE/'latest.json').read_bytes()
        with patch.object(d,'quiet',side_effect=AssertionError('must not stop active matching worker')), \
             patch.object(d,'install',side_effect=AssertionError('must not rewrite matching files')), \
             patch.object(d,'enable') as enable, patch.object(d,'verify_auto'):
            d.reconstruct()
        enable.assert_called_once_with()
        self.assertEqual(receipt,(d.STATE/'latest.json').read_bytes())

    def test_reconstruct_drift_does_not_overwrite_active_worker(self):
        d.apply();target=self.files[0][1];target.write_bytes(b'operator drift')
        with patch.object(d,'quiet',side_effect=RuntimeError('worker active')):
            with self.assertRaisesRegex(RuntimeError,'worker active'):d.reconstruct()
        self.assertEqual(target.read_bytes(),b'operator drift')


if __name__=='__main__':unittest.main()
