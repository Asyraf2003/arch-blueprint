#!/usr/bin/env python3
"""Critical recovery contracts. Native process test only touches its private fixture."""
import importlib.machinery,importlib.util,json,os,subprocess,sys,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('pc_mode',str(ROOT/'desired/host/zenbook/bin/pc'))
spec=importlib.util.spec_from_loader(loader.name,loader);m=importlib.util.module_from_spec(spec);loader.exec_module(m)
class Mode(unittest.TestCase):
 def setUp(self):
  t=tempfile.TemporaryDirectory(prefix='pc-mode-');self.addCleanup(t.cleanup);self.root=Path(t.name)
  for name,value in {'BIN':self.root/'bin','CONFIG':self.root/'config/arch-blueprint','MODE':self.root/'config/arch-blueprint/pc-mode','STATE':self.root/'state','RUNTIME':self.root/'run'}.items():
   p=patch.object(m,name,value);p.start();self.addCleanup(p.stop)
  m.BIN.mkdir();m.STATE.mkdir()
 def test_existing_behavior_remains_ai_without_marker(self):self.assertEqual(m.mode(),'ai')
 def test_query_never_switches_or_stops_anything(self):
  with patch.object(m,'call',side_effect=AssertionError('mutation')),patch.object(m,'stop_native',side_effect=AssertionError('mutation')):m.run([])
  self.assertFalse(m.MODE.exists())
 def test_default_survives_broken_effect_scripts_and_runs_independent_paths(self):
  done=[]
  with patch.object(m,'snapshot',return_value={'mic':True,'speaker':False}),patch.object(m,'call',side_effect=RuntimeError('broken script')),patch.object(m,'stop_native',side_effect=lambda:done.append('worker')),patch.object(m,'cleanup_camera',side_effect=lambda:done.append('camera-node')),patch.object(m,'native_audio',side_effect=lambda k:done.append(k)),patch.object(m,'camera_rule',side_effect=lambda mode:done.append(mode)),patch.object(m,'verify_default'):
   # Provider errors are represented by the CLI's Unavailable/OSError contract.
   m.call.side_effect=m.Unavailable('broken effect script');m.default_mode()
  self.assertEqual(done,['worker','camera-node','source','sink','default']);self.assertEqual(m.mode(),'default')
  self.assertEqual(m.read(m.STATE/'resume.json'),{'mic':True,'speaker':False})
 def test_partial_failure_does_not_skip_speaker_or_erase_default_intent(self):
  done=[]
  with patch.object(m,'snapshot',return_value={}),patch.object(m,'call',return_value=''),patch.object(m,'stop_native',side_effect=m.Unavailable('failed')),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio',side_effect=lambda k:done.append(k)),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):
   with self.assertRaises(m.Unavailable):m.default_mode()
  self.assertEqual(done,['source','sink']);self.assertEqual(m.mode(),'default')
 def test_repeat_default_keeps_original_experiment_choices(self):
  m.atomic(m.MODE,'default\n');m.atomic(m.STATE/'resume.json','{"mic":true}\n')
  with patch.object(m,'snapshot',side_effect=AssertionError('overwrite')),patch.object(m,'call'),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):m.default_mode()
  self.assertEqual(m.read(m.STATE/'resume.json'),{'mic':True})
 def test_corrupt_mode_can_still_select_recovery(self):
  m.atomic(m.MODE,'damaged')
  with patch.object(m,'snapshot',side_effect=AssertionError('snapshot')),patch.object(m,'call'),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):m.default_mode()
  self.assertEqual(m.mode(),'default')
 def test_ai_restores_only_prior_enabled_choices(self):
  m.atomic(m.MODE,'default\n');m.atomic(m.STATE/'resume.json','{"mic":true,"speaker":false,"kamera":true}\n');calls=[]
  with patch.object(m,'camera_rule'),patch.object(m,'call',side_effect=lambda *args,**kw:calls.append(tuple(str(x) for x in args))):m.ai_mode()
  self.assertEqual(m.mode(),'ai');self.assertEqual([x[1:] for x in calls],[('mic','on'),('kamera','on')])
 def test_session_default_does_not_run_ai_startup(self):
  m.atomic(m.MODE,'default\n')
  with patch.object(m,'default_mode') as off,patch.object(m,'ai_mode',side_effect=AssertionError('AI start')):m.run(['_session'])
  off.assert_called_once()
 def test_symlink_policy_is_not_overwritten(self):
  target=self.root/'foreign';target.write_text('keep');m.MODE.parent.mkdir(parents=True);m.MODE.symlink_to(target)
  with self.assertRaises(m.Unavailable):m.atomic(m.MODE,'default\n')
  self.assertEqual(target.read_text(),'keep')
 def test_verification_refuses_orphan_caption_capture_node(self):
  rule=self.root/'rule';rule.write_text('default');assets=self.root/'assets';assets.mkdir();(assets/'camera-default.rules').write_text('default')
  source={'name':'native','properties':{'device.api':'alsa'}}
  def call(*args,**kw):
   if args[0]=='pw-dump':return json.dumps([{'info':{'props':{'node.name':'blueprint_live_captions'}}}])
   return 'native'
  with patch.object(m,'RULE',rule),patch.object(m,'ASSETS',assets),patch.object(m,'nodes',return_value=[]),patch.object(m,'call',side_effect=call),patch.object(m,'physical',return_value=source),patch.object(m,'pulse',return_value=[source]),patch.object(m,'owned',return_value=False):
   with self.assertRaisesRegex(m.Unavailable,'capture eksperimen'):m.verify_default()
 def test_exact_native_worker_stop_leaves_foreign_process_alive(self):
  script=m.BIN/'kbd';script.write_text('import time;time.sleep(30)\n')
  a=subprocess.Popen([sys.executable,str(script),'_watch','private-token']);b=subprocess.Popen([sys.executable,'-c','import time;time.sleep(30)'])
  self.addCleanup(lambda:b.wait(timeout=5));self.addCleanup(b.terminate)
  self.addCleanup(lambda:a.wait(timeout=5));self.addCleanup(lambda:a.terminate() if a.poll() is None else None)
  m.stop_native();self.assertIsNotNone(a.poll());self.assertIsNone(b.poll())
 def test_all_on_controllers_refuse_default_before_hardware_access(self):
  m.atomic(m.MODE,'default\n')
  with patch.dict(os.environ,XDG_CONFIG_HOME=str(m.CONFIG.parent),HOME=str(self.root/'home'),XDG_RUNTIME_DIR=str(self.root/'run'),XDG_STATE_HOME=str(self.root/'state')),patch('subprocess.run',side_effect=AssertionError('test isolation: native call forbidden')),patch('subprocess.Popen',side_effect=AssertionError('test isolation: native process forbidden')):
   for name,args in [('ai',['mic','on']),('ai',['speaker','on']),('ai',['teks','on']),('audio',['on']),('kbd',['on']),('zenbook-camera',['on']),('zenbook-captions',['on'])]:
    data=__import__('runpy').run_path(str(ROOT/'desired/host/zenbook/bin'/name))
    with self.subTest(name=name,args=args),self.assertRaisesRegex(data['Unavailable'],'pc default'):data['run'](args)
if __name__=='__main__':unittest.main(verbosity=2)
