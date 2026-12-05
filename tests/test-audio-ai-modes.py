#!/usr/bin/env python3
"""Native provider adapter boundaries, with temporary homes and fake routing."""
import contextlib,importlib.util,io,json,os
from pathlib import Path
import tempfile,unittest
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[1]
s=importlib.util.spec_from_file_location('eecontrol',ROOT/'desired/host/zenbook/audio/control.py')
a=importlib.util.module_from_spec(s);s.loader.exec_module(a)
class Modes(unittest.TestCase):
 def setUp(self):
  self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup);self.root=Path(self.temp.name)
  self.addCleanup(patch.stopall)
  for key,value in [('POLICY',self.root/'policy.json'),('DATA',self.root/'data'),('CONFIG',self.root/'config')]:patch.object(a,key,value).start()
 def test_speaker_headphone_and_voice_choices_are_independent(self):
  p=dict(a.DEFAULT);self.assertEqual(a.names(p),('Blueprint Speaker','Blueprint Headphones Spatial','Blueprint Mic Flat'))
  p['received']=True;p['mic']=True
  self.assertEqual(a.names(p),('Blueprint Speaker ANC','Blueprint Headphones Spatial ANC','Blueprint Mic ANC'))
  p['mode']='flat';self.assertEqual(a.names(p),('Blueprint Flat ANC','Blueprint Flat ANC','Blueprint Mic ANC'))
 def test_foreign_policy_link_is_refused(self):
  f=self.root/'foreign';f.write_text('keep');a.POLICY.symlink_to(f)
  with self.assertRaises(a.Unavailable):a.save(dict(a.DEFAULT))
  self.assertEqual(f.read_text(),'keep')
 def test_autoload_uses_native_route_description_not_port_identifier(self):
  sink={'name':a.SINK,'channel_map':'front-left,front-right','ports':[{'name':'analog-output-speaker','description':'Speakers'},{'name':'analog-output-headphones','description':'Headphones'}]}
  with patch.object(a,'command',side_effect=[json.dumps([sink]),'[]']):a.autoload(dict(a.DEFAULT))
  self.assertEqual(json.loads((a.DATA/'autoload/output'/(a.SINK+':Speakers.json')).read_text())['preset-name'],'Blueprint Speaker')
  self.assertEqual(json.loads((a.DATA/'autoload/output'/(a.SINK+':Headphones.json')).read_text())['preset-name'],'Blueprint Headphones Spatial')
 def test_refresh_off_does_not_start_provider(self):
  with patch.object(a,'service_active',return_value=False),patch.object(a,'ensure',side_effect=AssertionError('start')),contextlib.redirect_stdout(io.StringIO()):
   self.assertEqual(a.main(['refresh']),0)
 def test_ensure_restarts_only_owned_replaced_binary(self):
  for executable, restart in [('/usr/bin/easyeffects (deleted)', True),
                              ('/usr/bin/easyeffects', False),
                              ('/tmp/easyeffects (deleted)', False)]:
   with self.subTest(executable=executable), patch.object(a,'service_active',return_value=True), \
        patch.object(a,'command',return_value='123') as command, \
        patch.object(a.os,'readlink',return_value=executable), patch.object(a,'request') as request:
    a.ensure()
    request.assert_called_once_with('get_global_bypass')
    self.assertEqual(command.call_count, 2 if restart else 1)
    if restart:
     self.assertEqual(command.call_args.args, ('systemctl','--user','restart',a.UNIT))
 def test_failed_transition_restores_prior_effect_selection(self):
  p=dict(a.DEFAULT);p['mode']='flat';a.save(p)
  with patch.object(a,'apply',side_effect=[a.Unavailable('provider failed'),None]) as apply:
   with self.assertRaises(a.Unavailable):a.main(['on'])
  self.assertEqual(apply.call_args_list[-1].args[0],p);self.assertEqual(a.policy(),p)
 def test_noise_presets_have_no_extra_gate_and_preserve_background_floor(self):
  for path in (ROOT/'desired/host/zenbook/audio/presets').rglob('*ANC.json'):
   p=json.loads(path.read_text());body=p[next(iter(p))]
   self.assertFalse(body['rnnoise#0']['enable-vad'])
   self.assertAlmostEqual(10**(body['rnnoise#0']['wet']/20),.65)
   self.assertFalse(any(k.startswith('gate') for k in body['plugins_order']))
if __name__=='__main__':unittest.main(verbosity=2)
