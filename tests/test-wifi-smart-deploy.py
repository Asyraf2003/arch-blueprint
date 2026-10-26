#!/usr/bin/env python3
"""Files-only replay/rollback ownership; redirected paths, no real systemd mutation."""
import importlib.machinery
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
loader=importlib.machinery.SourceFileLoader('deploy',str(ROOT/'desired/host/zenbook/wifi-smart/reconcile.py'))
spec=importlib.util.spec_from_loader(loader.name,loader);d=importlib.util.module_from_spec(spec);loader.exec_module(d)
canonical_payloads=d.payloads


class Deployment(unittest.TestCase):
    def setUp(self):
        temp=tempfile.TemporaryDirectory(prefix='smart-deploy-fixture-');self.addCleanup(temp.cleanup)
        self.root=Path(temp.name);self.files=[(self.root/'helper',b'payload1',0o755),(self.root/'unit',b'payload2',0o644)]
        for p in (patch.object(d,'payloads',return_value=self.files),patch.object(d,'STATE',self.root/'state'),patch.object(d,'BIN',self.root/'fake-bin'),patch.object(d,'quiet'),patch.object(d,'enabled',return_value=False),patch.object(d,'unit'),patch.object(d,'disable')):
            p.start();self.addCleanup(p.stop)

    def test_file_replay_verify_rollback_absent(self):
        d.apply();d.verify();receipt=json.loads((d.STATE/'latest.json').read_text())
        d.rollback(receipt['backup'])
        self.assertFalse(self.files[0][0].exists());self.assertFalse(self.files[1][0].exists())

    def test_unknown_existing_and_drift_refused(self):
        self.files[0][0].write_bytes(b'foreign')
        with self.assertRaises(RuntimeError):d.apply()
        self.files[0][0].unlink();d.apply();receipt=json.loads((d.STATE/'latest.json').read_text())
        self.files[0][0].write_bytes(b'operator-change')
        with self.assertRaises(RuntimeError):d.rollback(receipt['backup'])
        self.assertEqual(self.files[0][0].read_bytes(),b'operator-change')

    def test_partial_file_failure_restores_absent_baseline(self):
        original=d.write
        def write(path,data,mode):
            if path==self.files[1][0]:raise OSError('simulated filesystem error')
            original(path,data,mode)
        with patch.object(d,'write',side_effect=write):
            with self.assertRaises(OSError):d.apply()
        self.assertFalse(self.files[0][0].exists())

    def test_symlink_and_foreign_receipt_refused(self):
        self.files[0][0].symlink_to(self.root/'unknown')
        with self.assertRaises(RuntimeError):d.apply()
        self.files[0][0].unlink();d.apply();receipt=json.loads((d.STATE/'latest.json').read_text())
        receipt['after']['/unrelated/path']='foreign';path=Path(receipt['backup'])/'receipt.json';path.write_text(json.dumps(receipt))
        with self.assertRaises(RuntimeError):d.rollback(receipt['backup'])

    def test_fresh_reconstruction_enables_once(self):
        with patch.object(d,'enable') as enable:
            d.reconstruct();enable.assert_called_once_with()
            self.assertTrue((d.BIN/'disabled').exists())
            enable.reset_mock();d.reconstruct();enable.assert_not_called()

    def test_existing_reconstruction_preserves_disabled_and_no_systemd_calls(self):
        d.apply()
        with patch.object(d,'unit') as unit,patch.object(d,'enable') as enable:
            d.reconstruct();unit.assert_not_called();enable.assert_not_called()
        self.assertTrue((d.BIN/'disabled').exists())

    def test_incomplete_or_drifted_reconstruction_never_reapplies(self):
        d.apply();self.files[1][0].unlink()
        with patch.object(d,'apply') as apply,patch.object(d,'enable') as enable:
            with self.assertRaises(RuntimeError):d.reconstruct()
            apply.assert_not_called();enable.assert_not_called()
        self.files[1][0].write_bytes(b'foreign')
        with self.assertRaises(RuntimeError):d.reconstruct()

    def test_v2_keeps_existing_eight_file_deployment_boundary(self):
        files=canonical_payloads()
        self.assertEqual(len(files),8)
        self.assertEqual({path.name for path,_,_ in files},{
            'helper','portal','policy.json','blueprint-wifi-smart.service',
            'blueprint-wifi-smart.timer','blueprint-wifi-smart-gate.service',
            'blueprint-wifi-portal.service','80-blueprint-wifi-smart'})

    def test_unchanged_root_dispatcher_needs_no_privileged_reinstall(self):
        dispatcher=self.root/'dispatcher';dispatcher.write_bytes(b'owned');dispatcher.chmod(0o755)
        original=Path.stat
        def root_stat(path,*args,**kwargs):
            result=original(path,*args,**kwargs)
            if path==dispatcher:
                fields=list(result);fields[4]=0
                return os.stat_result(fields)
            return result
        with patch.object(d,'DISPATCH',dispatcher),patch.object(Path,'stat',root_stat),patch.object(d.subprocess,'run') as run:
            d.write(dispatcher,b'owned',0o755)
        run.assert_not_called()
        self.assertEqual(dispatcher.read_bytes(),b'owned')

    def test_receipted_version_upgrade_can_restore_exact_previous_bytes(self):
        d.apply()
        new=[(path,data+b'-v2',mode) for path,data,mode in self.files]
        with patch.object(d,'payloads',return_value=new):
            d.apply();receipt=json.loads((d.STATE/'latest.json').read_text())
            d.verify()
            d.rollback(receipt['backup'])
        for path,data,_ in self.files:self.assertEqual(path.read_bytes(),data)

    def test_bad_portal_source_or_policy_is_rejected_before_payload_writes(self):
        source=self.root/'source';source.mkdir()
        for name,text in (('helper','pass'),('portal','broken syntax !'),('policy.json','{}')):
            (source/name).write_text(text)
        with patch.object(d,'HERE',source),patch.object(d,'write') as write:
            with self.assertRaises(SyntaxError):d.apply()
            write.assert_not_called()
            (source/'portal').write_text('pass')
            (source/'policy.json').write_text('invalid json')
            with self.assertRaises(ValueError):d.apply()
            write.assert_not_called()


if __name__=='__main__':unittest.main()
