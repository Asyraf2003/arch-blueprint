#!/usr/bin/env python3
"""Firmware setter/delayed allocation fixtures; never writes real sysfs."""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import sys
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('vram',str(ROOT/'desired/host/zenbook/bin/vram'))
spec=importlib.util.spec_from_loader(loader.name,loader);vram=importlib.util.module_from_spec(spec);loader.exec_module(vram)
TEXT='0: Minimum (512 MB)\n1: (1 GB)\n2: (2 GB)\n3: Medium (4 GB)\n4: (6 GB)\n'

class Uma(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix='vram-fixture-');self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);self.dev=self.root/'device';(self.dev/'uma').mkdir(parents=True)
        (self.dev/'uma/carveout_options').write_text(TEXT);(self.dev/'uma/carveout').write_text('0')
        (self.dev/'mem_info_vram_total').write_text(str(512*1024**2))
        self.boot=self.root/'boot';self.boot.write_text('boot1')
        self.writes=[];self.fail=None
        for p in [patch.object(vram,'discover',return_value=self.dev),patch.object(vram,'BOOT',self.boot),
                  patch.object(vram,'write',side_effect=self.write),patch.dict(os.environ,XDG_STATE_HOME=str(self.root/'state'))]:
            p.start();self.addCleanup(p.stop)
        self.journal=self.root/'state/arch-blueprint/vram/last-request.json'

    def write(self,device,index):
        self.assertEqual(device,str(self.dev));self.writes.append(index)
        mode=self.fail
        if mode!='always':self.fail=None
        if mode in ('before','always'):raise vram.Unavailable('permission/provider failure')
        if mode=='foreign':(self.dev/'uma/carveout').write_text('4');raise vram.Unavailable('foreign setting')
        (self.dev/'uma/carveout').write_text(str(index))
        if mode=='after':raise vram.Unavailable('reply lost after write')
        if mode=='mismatch':(self.dev/'uma/carveout').write_text('0')

    def call(self,*args):
        out=io.StringIO()
        with contextlib.redirect_stdout(out):result=vram.run(list(args))
        return result,out.getvalue()

    def test_exact_mapping_all_presets_and_delayed_effect(self):
        for preset in range(1,6):
            code,out=self.call(str(preset));self.assertEqual(code,0)
            self.assertEqual(int((self.dev/'uma/carveout').read_text()),preset-1)
            self.assertEqual((self.dev/'mem_info_vram_total').read_text(),str(512*1024**2))
            if preset>1:self.assertIn('PENDING_OR_MISMATCH',out)
        self.assertEqual(self.writes,[1,2,3,4])

    def test_same_setting_idempotent_no_firmware_write(self):
        code,out=self.call('1');self.assertEqual(code,0);self.assertIn('ALREADY_SET',out)
        self.assertEqual(self.writes,[]);self.assertFalse(self.journal.exists())

    def test_snapshot_persisted_before_native_mutation(self):
        def write(device,index):
            r=json.loads(self.journal.read_text());self.assertEqual(r['phase'],'PREPARED')
            self.assertEqual(r['before']['setting'],0);self.assertEqual(r['requested'],2)
            (self.dev/'uma/carveout').write_text(str(index))
        with patch.object(vram,'write',side_effect=write):self.call('3')
        self.assertEqual(json.loads(self.journal.read_text())['phase'],'ACCEPTED_REBOOT_REQUIRED')

    def test_before_after_and_readback_failure_restore_prior_setting(self):
        for mode in ('before','after','mismatch'):
            self.fail=mode
            with self.assertRaises(vram.Unavailable):self.call('3')
            self.assertEqual((self.dev/'uma/carveout').read_text(),'0')
            self.assertEqual(json.loads(self.journal.read_text())['phase'],'RESTORED_AFTER_FAILURE')

    def test_recovery_failure_is_not_success(self):
        def write(device,index):
            if index==2:(self.dev/'uma/carveout').write_text('2');raise vram.Unavailable('partial write')
            raise vram.Unavailable('restore denied')
        with patch.object(vram,'write',side_effect=write):
            with self.assertRaisesRegex(vram.Unavailable,'RECOVERY_FAILED'):self.call('3')
        self.assertEqual(json.loads(self.journal.read_text())['phase'],'RECOVERY_FAILED')
        with self.assertRaisesRegex(vram.Unavailable,'RECOVERY_FAILED'):self.call()

    def test_foreign_setting_after_error_is_not_overwritten(self):
        self.fail='foreign'
        with self.assertRaisesRegex(vram.Unavailable,'RECOVERY_FAILED'):self.call('3')
        self.assertEqual(self.writes,[2]);self.assertEqual((self.dev/'uma/carveout').read_text(),'4')

    def test_new_boot_effective_memory_closes_pending_not_index_only(self):
        self.call('3');self.boot.write_text('boot2')
        self.assertNotIn('VERIFIED_AFTER_BOOT',self.call()[1])
        (self.dev/'mem_info_vram_total').write_text(str(2048*1024**2))
        self.assertIn('VERIFIED_AFTER_BOOT',self.call()[1])

    def test_external_change_not_reported_as_verified(self):
        self.call('3');(self.dev/'uma/carveout').write_text('1');self.boot.write_text('boot2')
        self.assertIn('OVERRIDDEN',self.call()[1]);self.assertNotIn('VERIFIED_AFTER_BOOT',self.call()[1])

    def test_options_format_or_values_change_is_unavailable(self):
        for text in [TEXT.replace('6 GB','8 GB'),TEXT+'5: (8 GB)\n','broken',TEXT+'0: (512 MB)\n']:
            with self.assertRaises(vram.Unavailable):vram.options(text)
        self.assertEqual(self.writes,[])

    def test_status_readonly_no_journal_creation(self):
        code,out=self.call();self.assertEqual(code,0);self.assertIn('VRAM_ACTIVE=512 MiB',out)
        self.assertFalse((self.root/'state').exists());self.assertEqual(self.writes,[])

    def test_symlink_refused_before_firmware_write(self):
        (self.root/'state').symlink_to('/tmp')
        with self.assertRaisesRegex(vram.Unavailable,'symlink'):self.call('2')
        self.assertEqual(self.writes,[])

    def test_hardware_or_boot_changes_before_write_refused(self):
        real=vram.snapshot
        calls=0
        def snapshot():
            nonlocal calls
            calls+=1;r=real()
            if calls>1:r['boot']='different'
            return r
        with patch.object(vram,'snapshot',side_effect=snapshot):
            with self.assertRaisesRegex(vram.Unavailable,'berubah sebelum write'):self.call('2')
        self.assertEqual(self.writes,[])

    def test_missing_interface_is_unavailable_without_write(self):
        (self.dev/'uma/carveout').unlink()
        with self.assertRaises(FileNotFoundError):self.call('3')
        self.assertEqual(self.writes,[])

if __name__=='__main__':unittest.main()
