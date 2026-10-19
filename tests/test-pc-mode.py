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
  with patch.object(m,'call',side_effect=RuntimeError('broken script')),patch.object(m,'stop_native',side_effect=lambda:done.append('worker')),patch.object(m,'cleanup_camera',side_effect=lambda:done.append('camera-node')),patch.object(m,'native_audio',side_effect=lambda k:done.append(k)),patch.object(m,'camera_rule',side_effect=lambda mode:done.append(mode)),patch.object(m,'verify_default'):
   # Provider errors are represented by the CLI's Unavailable/OSError contract.
   m.call.side_effect=m.Unavailable('broken effect script');m.default_mode()
  self.assertEqual(done,['worker','camera-node','source','sink','default']);self.assertEqual(m.mode(),'default')
  self.assertFalse((m.STATE/'resume.json').exists())
 def test_partial_failure_does_not_skip_speaker_or_erase_default_intent(self):
  done=[]
  with patch.object(m,'call',return_value=''),patch.object(m,'stop_native',side_effect=m.Unavailable('failed')),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio',side_effect=lambda k:done.append(k)),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):
   with self.assertRaises(m.Unavailable):m.default_mode()
  self.assertEqual(done,['source','sink']);self.assertEqual(m.mode(),'default')
 def test_repeat_default_does_not_consume_or_change_obsolete_resume_state(self):
  m.atomic(m.MODE,'default\n');m.atomic(m.STATE/'resume.json','obsolete invalid JSON')
  with patch.object(m,'call'),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):
   m.default_mode();m.default_mode()
  self.assertEqual((m.STATE/'resume.json').read_text(),'obsolete invalid JSON')
 def test_corrupt_mode_can_still_select_recovery(self):
  m.atomic(m.MODE,'damaged')
  with patch.object(m,'call'),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):m.default_mode()
  self.assertEqual(m.mode(),'default')
 def test_ai_and_startx_reset_manual_effects_and_start_only_automatic_owners(self):
  old='{"mic":true,"speaker":true,"audio":true,"teks":true,"bingkai":true,"mata":true,"kamera":false,"kbd":false}\n'
  for initial,args in [('default',['ai']),('ai',['ai']),('ai',['_session'])]:
   with self.subTest(initial=initial,args=args):
    m.atomic(m.MODE,initial+'\n');m.atomic(m.STATE/'resume.json',old);calls=[];rules=[]
    def call(*argv,**kw):
     calls.append((Path(argv[0]).name,*argv[1:]))
     self.assertEqual(m.mode(),'ai' if calls[-1] in [('kbd','on'),('zenbook-camera','start')] else 'default')
     return ''
    with patch.object(m,'call',side_effect=call),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule',side_effect=rules.append),patch.object(m,'verify_default') as verify:
     m.run(args)
    self.assertEqual(m.mode(),'ai');verify.assert_called_once()
    self.assertEqual(rules,['default','ai'])
    self.assertEqual(calls,[('ai','teks','off'),('ai','mic','off'),('ai','speaker','off'),('audio','off'),('kbd','off'),('zenbook-camera','stop'),('kbd','on'),('zenbook-camera','start')])
    self.assertEqual((m.STATE/'resume.json').read_text(),old)
 def test_ai_recovery_failure_prevents_any_activation(self):
  with patch.object(m,'call') as call,patch.object(m,'stop_native',side_effect=m.Unavailable('worker stuck')),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule') as rule,patch.object(m,'verify_default'):
   with self.assertRaisesRegex(m.Unavailable,'pemulihan belum lengkap'):m.ai_mode()
  self.assertEqual(m.mode(),'default');rule.assert_called_once_with('default')
  self.assertFalse(any(x.args[1:] in [('on',),('start',)] for x in call.call_args_list))
 def test_ai_startup_failure_recovers_default_and_reports_failure(self):
  for failure in [('kbd','on'),('zenbook-camera','start')]:
   with self.subTest(failure=failure):
    calls=[];rules=[]
    def call(*args,**kw):
     action=(Path(args[0]).name,*args[1:]);calls.append(action)
     if action==failure:raise m.Unavailable('startup failed')
     return ''
    with patch.object(m,'call',side_effect=call),patch.object(m,'stop_native') as stop,patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule',side_effect=rules.append),patch.object(m,'verify_default'):
     with self.assertRaisesRegex(m.Unavailable,'kembali ke pc default'):m.ai_mode()
    self.assertEqual(m.mode(),'default');self.assertEqual(stop.call_count,2)
    self.assertEqual(rules,['default','ai','default'])
    self.assertEqual(calls[-1],('zenbook-camera','stop'))
    if failure==('kbd','on'):self.assertNotIn(('zenbook-camera','start'),calls)
 def test_ai_permission_failure_recovers_before_starting_any_worker(self):
  def rule(selected):
   if selected=='ai':raise m.Unavailable('rule failed')
  with patch.object(m,'call') as call,patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule',side_effect=rule),patch.object(m,'verify_default'):
   with self.assertRaisesRegex(m.Unavailable,'rule failed.*kembali ke pc default'):m.ai_mode()
  self.assertEqual(m.mode(),'default')
  self.assertFalse(any(x.args[1:] in [('on',),('start',)] for x in call.call_args_list))
 def test_ai_failed_rollback_is_unavailable_and_retains_default_intent(self):
  def call(*args,**kw):
   if (Path(args[0]).name,*args[1:])==('kbd','on'):raise m.Unavailable('startup failed')
   return ''
  with patch.object(m,'call',side_effect=call),patch.object(m,'stop_native',side_effect=[None,m.Unavailable('recovery failed')]),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio') as native,patch.object(m,'camera_rule'),patch.object(m,'verify_default'):
   with self.assertRaisesRegex(m.Unavailable,'startup failed.*DEFAULT belum lengkap.*recovery failed'):m.ai_mode()
  self.assertEqual(m.mode(),'default');self.assertEqual(native.call_count,4)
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
