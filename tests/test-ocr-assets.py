#!/usr/bin/env python3
"""OCR asset lifecycle faults on private directories; no desktop/media access."""
import importlib.util,shutil,sys,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('ocr_assets',ROOT/'desired/host/zenbook/ocr/reconcile.py')
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)

class Assets(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(prefix='ocr-assets-');self.addCleanup(self.tmp.cleanup)
        self.root=Path(self.tmp.name)
        self.a=patch.object(m,'TARGET',self.root/'assets');self.a.start();self.addCleanup(self.a.stop)
        self.b=patch.object(m,'STATE',self.root/'state');self.b.start();self.addCleanup(self.b.stop)
        self.tools=patch.object(m.subprocess,'run');self.tools.start();self.addCleanup(self.tools.stop)
    def latest(self):return m.STATE/'latest.json'
    def backup(self):
        import json
        return Path(json.loads(self.latest().read_text())['backup'])
    def test_fresh_apply_verify_and_rollback_to_absence(self):
        m.apply();m.verify();backup=self.backup()
        for name in m.NAMES:self.assertEqual((m.TARGET/name).stat().st_mode&0o777,0o600)
        m.rollback(backup);self.assertEqual(list(m.TARGET.iterdir()),[]);self.assertFalse(self.latest().exists())
    def test_update_rollback_restores_previous_receipt_and_remains_manageable(self):
        m.apply();first=self.backup();before=self.latest().read_bytes()
        m.apply();m.rollback(self.backup());self.assertEqual(self.latest().read_bytes(),before)
        m.verify();m.rollback(first);self.assertEqual(list(m.TARGET.iterdir()),[])
    def test_fresh_apply_completes_exact_bootstrap_metadata_and_preserves_it_on_rollback(self):
        m.TARGET.mkdir()
        existing=[name for name in m.NAMES if not name.endswith('.onnx')]
        for name in existing:shutil.copy2(m.HERE/name,m.TARGET/name)
        m.apply();m.verify();m.rollback(self.backup())
        self.assertEqual(sorted(p.name for p in m.TARGET.iterdir()),sorted(existing))
        for name in existing:self.assertEqual((m.TARGET/name).read_bytes(),(m.HERE/name).read_bytes())
    def test_verification_failure_restores_absence(self):
        with patch.object(m,'verify',side_effect=RuntimeError('injected verify failure')):
            with self.assertRaisesRegex(RuntimeError,'injected'):m.apply()
        self.assertEqual(list(m.TARGET.iterdir()),[]);self.assertFalse(self.latest().exists())
    def test_unmanaged_existing_file_is_not_overwritten(self):
        m.TARGET.mkdir();p=m.TARGET/m.NAMES[0];p.write_bytes(b'operator-file')
        with self.assertRaises(RuntimeError):m.apply()
        self.assertEqual(p.read_bytes(),b'operator-file');self.assertFalse(self.latest().exists())
    def test_drift_blocks_apply_and_rollback_before_other_mutations(self):
        m.apply();backup=self.backup();p=m.TARGET/m.NAMES[0];p.write_bytes(b'changed')
        prior={n:(m.TARGET/n).read_bytes() for n in m.NAMES}
        for action in (m.apply,lambda:m.rollback(backup)):
            with self.assertRaises(RuntimeError):action()
            self.assertEqual(prior,{n:(m.TARGET/n).read_bytes() for n in m.NAMES})
    def test_changed_backup_is_refused_before_rollback(self):
        m.apply();m.apply();backup=self.backup();(backup/m.NAMES[0]).write_bytes(b'changed')
        before=self.latest().read_bytes()
        with self.assertRaises(RuntimeError):m.rollback(backup)
        self.assertEqual(self.latest().read_bytes(),before);m.verify()
    def test_symlink_target_is_refused(self):
        elsewhere=self.root/'elsewhere';elsewhere.mkdir();m.TARGET.symlink_to(elsewhere,target_is_directory=True)
        with self.assertRaises(RuntimeError):m.apply()
        self.assertEqual(list(elsewhere.iterdir()),[])
    def test_unrelated_backup_is_refused(self):
        with self.assertRaises(RuntimeError):m.rollback(self.root/'foreign')

if __name__=='__main__':unittest.main(verbosity=2)
