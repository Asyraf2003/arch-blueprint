#!/usr/bin/env python3
"""OEM provenance and endpoint separation; no audio devices opened."""
import hashlib,json,importlib.util,os,shutil,tempfile
from contextlib import contextmanager
from pathlib import Path
import unittest
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[1]/'desired/host/zenbook/audio'
class OEM(unittest.TestCase):
 def test_preserved_tuning_hashes(self):
  meta=json.loads((ROOT/'tuning.json').read_text())
  self.assertEqual(meta['codec'],'HDA:10ec0294,10431584')
  for name,digest in meta['files'].items():self.assertEqual(hashlib.sha256((ROOT/name).read_bytes()).hexdigest(),digest)
 def test_speaker_uses_converter_profile_and_final_limiter(self):
  p=json.loads((ROOT/'presets/output/Blueprint Speaker.json').read_text())['output']
  self.assertEqual(p['plugins_order'][-1],'limiter#0')
  self.assertTrue(p['convolver#0']['kernel-name'].startswith('BlueprintOEM-Dynamic-Balanced'))
  self.assertTrue(p['autogain#0']['bypass'])
 def test_headphones_never_use_laptop_correction(self):
  for file in (ROOT/'presets/output').glob('*Headphones*.json'):
   p=json.loads(file.read_text())['output']
   self.assertEqual(p['convolver#0']['kernel-name'],'Blueprint-KEMAR30')
   self.assertFalse(any(k.startswith('equalizer') for k in p['plugins_order']))
 def test_flat_has_no_playback_processing(self):
  p=json.loads((ROOT/'presets/output/Blueprint Flat.json').read_text())['output']
  self.assertEqual(p['plugins_order'],[])
 def test_true_stereo_asset_is_reproducible(self):
  p=ROOT/'irs/Blueprint-KEMAR30.irs';meta=json.loads(p.with_suffix('.json').read_text())
  self.assertEqual(hashlib.sha256(p.read_bytes()).hexdigest(),meta['output_sha256'])
  self.assertEqual(meta['channels'],['LL','LR','RL','RR'])
class Reconstruction(unittest.TestCase):
 @contextmanager
 def deployment(self):
  with tempfile.TemporaryDirectory(prefix='audio-reconstruction-') as directory:
   home=Path(directory)
   with patch.object(Path,'home',return_value=home),patch.dict(os.environ,{
       'XDG_STATE_HOME':str(home/'.local/state'),'XDG_RUNTIME_DIR':str(home/'runtime')}):
    spec=importlib.util.spec_from_file_location('audio_deployment',ROOT/'reconcile.py')
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    module.STATE.mkdir(parents=True)
    yield module

 def test_fresh_apply_and_rollback_preserve_prelinked_cli_and_exact_asset(self):
  with self.deployment() as m:
   cli=m.TARGETS[0];cli.parent.mkdir(parents=True);cli.symlink_to(m.SOURCES[0])
   asset=m.TARGETS[1];asset.parent.mkdir(parents=True);shutil.copy2(m.SOURCES[1],asset)
   m.apply();m.verify()
   self.assertTrue(cli.is_symlink())
   backup=json.loads((m.STATE/'latest.json').read_text())['backup']
   m.rollback(backup)
   self.assertTrue(cli.is_symlink())
   self.assertEqual(asset.read_bytes(),m.SOURCES[1].read_bytes())
   self.assertFalse(m.TARGETS[2].exists())

 def test_fresh_apply_refuses_different_existing_configuration(self):
  with self.deployment() as m:
   cli=m.TARGETS[0];cli.parent.mkdir(parents=True);cli.write_text('operator change\n');cli.chmod(0o755)
   with self.assertRaisesRegex(RuntimeError,'existing/drift'):m.apply()
   self.assertEqual(cli.read_text(),'operator change\n')
   self.assertFalse(m.TARGETS[1].exists())
   self.assertFalse((m.STATE/'latest.json').exists())
if __name__=='__main__':unittest.main(verbosity=2)
