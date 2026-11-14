#!/usr/bin/env python3
"""OEM provenance and endpoint separation; no audio devices opened."""
import hashlib,json
from pathlib import Path
import unittest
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
if __name__=='__main__':unittest.main(verbosity=2)
