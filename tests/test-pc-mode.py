#!/usr/bin/env python3
"""Critical recovery contracts. Native process test only touches its private fixture."""
import contextlib,importlib.machinery,importlib.util,io,json,os,subprocess,sys,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('pc_mode',str(ROOT/'desired/host/zenbook/bin/pc'))
spec=importlib.util.spec_from_loader(loader.name,loader);m=importlib.util.module_from_spec(spec);loader.exec_module(m)
class Mode(unittest.TestCase):
 def setUp(self):
  t=tempfile.TemporaryDirectory(prefix='pc-mode-');self.addCleanup(t.cleanup);self.root=Path(t.name)
  for name,value in {'BIN':self.root/'bin','CONFIG':self.root/'config/arch-blueprint','MODE':self.root/'config/arch-blueprint/pc-mode','STATE':self.root/'state','RUNTIME':self.root/'run','DEV':self.root/'dev','VIDEO':self.root/'sys','BOOT':self.root/'boot'}.items():
   p=patch.object(m,name,value);p.start();self.addCleanup(p.stop)
  m.BIN.mkdir();m.STATE.mkdir();m.DEV.mkdir();m.VIDEO.mkdir();m.BOOT.write_text('private-boot\n')
  work=patch.object(m,'work_mode');work.start();self.addCleanup(work.stop)
  self.output=io.StringIO();stdout=contextlib.redirect_stdout(self.output);stdout.__enter__();self.addCleanup(stdout.__exit__,None,None,None)
 def test_existing_behavior_remains_ai_without_marker(self):self.assertEqual(m.mode(),'ai')
 def test_query_never_switches_or_stops_anything(self):
  calls=[]
  def call(*args,**kw):
   calls.append(tuple(str(x) for x in args))
   if args[0]=='pactl':
    self.assertIn(args[1],('get-default-source','get-default-sink'));return 'native'
   action=(Path(args[0]).name,*args[1:])
   statuses={('kbd',):'KBD=AUTO level=3 cahaya=1 lux',('audio',):'AUDIO=OFF',('ai','mic'):'AI_MIC=OFF',('ai','speaker'):'AI_SPEAKER=OFF',('ai','kamera'):'AI_CAMERA=ON (CPU; IDLE)',('ai','bingkai'):'AI_FRAMING=OFF',('ai','mata'):'AI_EYE=OFF',('ai','teks'):'AI_CAPTIONS=OFF'}
   self.assertIn(action,statuses);return statuses[action]
  device=dict(name='native',mute=False,properties={'device.api':'alsa'})
  with patch.object(m,'call',side_effect=call),patch.object(m,'pulse',return_value=[device]),patch.object(m,'stop_native',side_effect=AssertionError('mutation')),patch.object(m,'atomic',side_effect=AssertionError('mutation')):
   m.run([])
  self.assertFalse(m.MODE.exists())
  for text in ('Lampu keyboard : AUTO | lampu=ON','Mic AI : MANUAL | OFF','Speaker AI : MANUAL | OFF','Kamera AI : OTOMATIS SAAT DIPAKAI | ON (CPU; IDLE)','Teks audio : MANUAL | OFF','Mic sistem : NATIVE | UNMUTED'):
   self.assertIn(text,self.output.getvalue())
  self.assertEqual(len(calls),10)
 def test_query_prints_remaining_rows_and_incomplete_bypass_after_busy_camera(self):
  m.atomic(m.MODE,'default\n')
  with patch.object(m,'verify_default',side_effect=m.Unavailable('Camera AI video4 dibuka obs')),patch.object(m,'call',return_value='native'),patch.object(m,'pulse',return_value=[dict(name='native',mute=False,properties={'device.api':'alsa'})]),patch.object(m,'feature_status',side_effect=lambda item:(item[0]+' : MANUAL | OFF',False)):
   with self.assertRaisesRegex(m.Unavailable,'status belum lengkap'):m.run([])
  text=self.output.getvalue()
  for value in ('BYPASS=INCOMPLETE','Camera AI video4 dibuka obs','Mic AI : MANUAL | OFF','Teks audio : MANUAL | OFF','SUPER + Copilot :'):self.assertIn(value,text)
  self.assertNotIn('BYPASS=VERIFIED',text)
 def test_shortcut_toggle_uses_existing_owners_and_never_boot_defaults_or_status(self):
  for initial,expected in [('ai','off'),('off','ai'),('default','off')]:
   with self.subTest(initial=initial):
    m.atomic(m.MODE,initial+'\n')
    with patch.object(m,'default_mode',side_effect=lambda:m.atomic(m.MODE,'off\n')) as off,patch.object(m,'ai_mode',side_effect=lambda:m.atomic(m.MODE,'ai\n')) as ai,patch.object(m,'work_mode') as work,patch.object(m,'boot_defaults') as boot,patch.object(m,'show_status') as query:
     m.run(['_toggle'])
    self.assertEqual(m.mode(),expected);work.assert_called_once_with(expected=='ai')
    self.assertEqual(off.call_count,int(expected=='off'));self.assertEqual(ai.call_count,int(expected=='ai'))
    boot.assert_not_called();query.assert_not_called();self.assertIn('PC_SHORTCUT_MODE='+expected,self.output.getvalue())
 def test_shortcut_failure_never_reports_completion_and_still_applies_fallback_work(self):
  def failed():
   m.atomic(m.MODE,'off\n');raise m.Unavailable('fixture recovery fault')
  with patch.object(m,'ai_mode',side_effect=failed),patch.object(m,'work_mode') as work:
   m.atomic(m.MODE,'off\n')
   with self.assertRaisesRegex(m.Unavailable,'recovery fault'):m.run(['_toggle'])
  work.assert_called_once_with(False);self.assertNotIn('PC_SHORTCUT_MODE=',self.output.getvalue())
 def test_status_provider_timeout_malformed_and_error_are_not_off(self):
  item=('Mic AI','MANUAL | ','AI_MIC=',('ai','mic'))
  for outcome in (m.Unavailable('stale owner'),subprocess.TimeoutExpired('ai',3),'no status'):
   with self.subTest(outcome=outcome),patch.object(m,'call') as call:
    if isinstance(outcome,Exception):call.side_effect=outcome
    else:call.return_value=outcome
    text,failed=m.feature_status(item)
   self.assertTrue(failed);self.assertIn('UNAVAILABLE',text);self.assertNotIn('MANUAL | OFF',text)
 def test_keyboard_manual_and_auto_are_distinct_from_led_on_off(self):
  for status,expected in [('KBD=AUTO level=0 cahaya=50 lux','AUTO | lampu=OFF'),('KBD=OFF level=3 cahaya=1 lux','MANUAL | lampu=ON')]:
   with patch.object(m,'call',return_value=status):text,failed=m.feature_status(('Lampu keyboard','','KBD=',('kbd',)))
   self.assertFalse(failed);self.assertIn(expected,text)
 def test_default_survives_broken_effect_scripts_and_runs_independent_paths(self):
  done=[]
  with patch.object(m,'call',side_effect=RuntimeError('broken script')),patch.object(m,'stop_native',side_effect=lambda:done.append('worker')),patch.object(m,'cleanup_camera',side_effect=lambda:done.append('camera-node')),patch.object(m,'native_audio',side_effect=lambda k:done.append(k)),patch.object(m,'camera_rule',side_effect=lambda mode:done.append(mode)),patch.object(m,'verify_default'):
   # Provider errors are represented by the CLI's Unavailable/OSError contract.
   m.call.side_effect=m.Unavailable('broken effect script')
   with self.assertRaisesRegex(m.Unavailable,'tuning OEM'):m.default_mode()
  self.assertEqual(done,['worker','camera-node','source','sink','default']);self.assertEqual(m.mode(),'off')
  self.assertFalse((m.STATE/'resume.json').exists())
 def test_partial_failure_does_not_skip_speaker_or_erase_default_intent(self):
  done=[]
  with patch.object(m,'call',return_value=''),patch.object(m,'stop_native',side_effect=m.Unavailable('failed')),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio',side_effect=lambda k:done.append(k)),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):
   with self.assertRaises(m.Unavailable):m.default_mode()
  self.assertEqual(done,['source','sink']);self.assertEqual(m.mode(),'off')
 def test_repeat_default_does_not_consume_or_change_obsolete_resume_state(self):
  m.atomic(m.MODE,'default\n');m.atomic(m.STATE/'resume.json','obsolete invalid JSON')
  with patch.object(m,'call'),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):
   m.default_mode();m.default_mode()
  self.assertEqual((m.STATE/'resume.json').read_text(),'obsolete invalid JSON')
 def test_corrupt_mode_can_still_select_recovery(self):
  m.atomic(m.MODE,'damaged')
  with patch.object(m,'call'),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):m.default_mode()
  self.assertEqual(m.mode(),'off')
 def test_ai_and_startx_reset_manual_effects_and_start_only_automatic_owners(self):
  old='{"mic":true,"speaker":true,"audio":true,"teks":true,"bingkai":true,"mata":true,"kamera":false,"kbd":false}\n'
  for initial,args in [('default',['ai']),('ai',['ai']),('ai',['_session'])]:
   with self.subTest(initial=initial,args=args):
    m.atomic(m.MODE,initial+'\n');m.atomic(m.STATE/'resume.json',old);calls=[];rules=[]
    def call(*argv,**kw):
     calls.append((Path(argv[0]).name,*argv[1:]))
     self.assertEqual(m.mode(),'ai' if calls[-1] in [('kbd','on'),('zenbook-camera','start')] else 'off')
     return ''
    with patch.object(m,'call',side_effect=call),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule',side_effect=rules.append),patch.object(m,'verify_default') as verify,patch.object(m,'boot_defaults'):
     m.run(args)
    self.assertEqual(m.mode(),'ai');verify.assert_called_once()
    self.assertEqual(rules,['default','ai'])
    self.assertEqual(calls,[('ai','teks','off'),('ai','mic','off'),('ai','speaker','off'),('kbd','off'),('zenbook-camera','stop'),('audio','on'),('kbd','on'),('zenbook-camera','start')])
    self.assertEqual((m.STATE/'resume.json').read_text(),old)
 def test_ai_recovery_failure_prevents_any_activation(self):
  with patch.object(m,'call') as call,patch.object(m,'stop_native',side_effect=m.Unavailable('worker stuck')),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule') as rule,patch.object(m,'verify_default'):
   with self.assertRaisesRegex(m.Unavailable,'pemulihan belum lengkap'):m.ai_mode()
  self.assertEqual(m.mode(),'off');rule.assert_called_once_with('default')
  self.assertFalse(any(Path(x.args[0]).name in ('kbd','zenbook-camera') and x.args[1:] in [('on',),('start',)] for x in call.call_args_list))
 def test_ai_startup_failure_recovers_default_and_reports_failure(self):
  for failure in [('kbd','on'),('zenbook-camera','start')]:
   with self.subTest(failure=failure):
    calls=[];rules=[]
    def call(*args,**kw):
     action=(Path(args[0]).name,*args[1:]);calls.append(action)
     if action==failure:raise m.Unavailable('startup failed')
     return ''
    with patch.object(m,'call',side_effect=call),patch.object(m,'stop_native') as stop,patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule',side_effect=rules.append),patch.object(m,'verify_default'):
     with self.assertRaisesRegex(m.Unavailable,'kembali ke pc ai off'):m.ai_mode()
    self.assertEqual(m.mode(),'off');self.assertEqual(stop.call_count,2)
    self.assertEqual(rules,['default','ai','default'])
    self.assertEqual(calls[-1],('audio','on'))
    if failure==('kbd','on'):self.assertNotIn(('zenbook-camera','start'),calls)
 def test_ai_permission_failure_recovers_before_starting_any_worker(self):
  def rule(selected):
   if selected=='ai':raise m.Unavailable('rule failed')
  with patch.object(m,'call') as call,patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule',side_effect=rule),patch.object(m,'verify_default'):
   with self.assertRaisesRegex(m.Unavailable,'rule failed.*kembali ke pc ai off'):m.ai_mode()
  self.assertEqual(m.mode(),'off')
  self.assertFalse(any(Path(x.args[0]).name in ('kbd','zenbook-camera') and x.args[1:] in [('on',),('start',)] for x in call.call_args_list))
 def test_ai_failed_rollback_is_unavailable_and_retains_default_intent(self):
  def call(*args,**kw):
   if (Path(args[0]).name,*args[1:])==('kbd','on'):raise m.Unavailable('startup failed')
   return ''
  with patch.object(m,'call',side_effect=call),patch.object(m,'stop_native',side_effect=[None,m.Unavailable('recovery failed')]),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio') as native,patch.object(m,'camera_rule'),patch.object(m,'verify_default'):
   with self.assertRaisesRegex(m.Unavailable,'startup failed.*DEFAULT belum lengkap.*recovery failed'):m.ai_mode()
  self.assertEqual(m.mode(),'off');self.assertEqual(native.call_count,4)
 def test_session_default_does_not_run_ai_startup(self):
  m.atomic(m.MODE,'default\n')
  with patch.object(m,'default_mode') as off,patch.object(m,'ai_mode',side_effect=AssertionError('AI start')),patch.object(m,'boot_defaults'):m.run(['_session'])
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
 def camera_fixture(self):
  node=m.DEV/'video4';node.write_bytes(b'fixture, never real video')
  sysnode=m.VIDEO/node.name;sysnode.mkdir();(sysnode/'name').write_text('Camera AI\n')
  record=dict(name=node.name,rdev=node.stat().st_rdev,uid=os.getuid(),boot='private-boot',pid=99999999,start='123',script=str(m.BIN/'zenbook-camera'))
  path=m.STATE.parent/'ai-camera/node.json';m.atomic(path,json.dumps(record))
  return path,node
 def test_busy_delete_retains_receipt_and_gives_application_guidance(self):
  path,node=self.camera_fixture();before=path.read_bytes()
  def call(*args,**kw):
   self.assertIn(args,(('sudo','-n','v4l2loopback-ctl','query',node),('sudo','-n','v4l2loopback-ctl','delete',node)))
   if args[3]=='delete':raise m.Unavailable('/dev/video4: Device or resource busy')
   return ''
  with patch.object(Path,'is_char_device',return_value=True),patch.object(m,'process',return_value=None),patch.object(m,'call',side_effect=call),patch.object(m,'camera_holders',return_value='obs (PID 123)'):
   with self.assertRaisesRegex(m.Unavailable,'obs.*nonaktifkan sumber Camera AI.*pc ai off'):m.cleanup_camera()
  self.assertEqual(path.read_bytes(),before);self.assertTrue(node.exists())
 def test_verification_refuses_remaining_camera_with_and_without_receipt(self):
  receipt,node=self.camera_fixture()
  rule=self.root/'rule';rule.write_text('default');assets=self.root/'assets';assets.mkdir();(assets/'camera-default.rules').write_text('default')
  source={'name':'native','properties':{'device.api':'alsa'}}
  def call(*args,**kw):return '[]' if args[0]=='pw-dump' else 'native'
  with patch.object(Path,'is_char_device',return_value=True),patch.object(m,'RULE',rule),patch.object(m,'ASSETS',assets),patch.object(m,'nodes',return_value=[]),patch.object(m,'call',side_effect=call),patch.object(m,'physical',return_value=source),patch.object(m,'pulse',return_value=[source]),patch.object(m,'owned',return_value=False),patch.object(m,'camera_holders',return_value='obs (PID 123)'):
   for has_receipt in (True,False):
    with self.subTest(has_receipt=has_receipt),self.assertRaisesRegex(m.Unavailable,'camera-node: Camera AI.*obs'):m.verify_default()
    receipt.unlink(missing_ok=True)
  self.assertTrue(node.exists())
 def test_camera_recovery_deletes_only_proven_node_then_receipt(self):
  receipt,node=self.camera_fixture();calls=[]
  def call(*args,**kw):
   calls.append(args[3])
   if args[3]=='delete':node.unlink();(m.VIDEO/node.name/'name').unlink();(m.VIDEO/node.name).rmdir()
   return ''
  with patch.object(Path,'is_char_device',return_value=True),patch.object(m,'process',return_value=None),patch.object(m,'call',side_effect=call):m.cleanup_camera()
  self.assertEqual(calls,['query','delete']);self.assertFalse(node.exists());self.assertFalse(receipt.exists())
 def test_changed_camera_identity_is_never_deleted(self):
  receipt,node=self.camera_fixture();(m.VIDEO/node.name/'name').write_text('Foreign Camera')
  with patch.object(Path,'is_char_device',return_value=True),patch.object(m,'call',side_effect=AssertionError('native mutation')):
   with self.assertRaisesRegex(m.Unavailable,'node kamera berubah'):m.cleanup_camera()
  self.assertTrue(receipt.exists());self.assertTrue(node.exists())
 def test_exact_native_worker_stop_leaves_foreign_process_alive(self):
  script=m.BIN/'kbd';script.write_text('import time;time.sleep(30)\n')
  a=subprocess.Popen([sys.executable,str(script),'_watch','private-token']);b=subprocess.Popen([sys.executable,'-c','import time;time.sleep(30)'])
  self.addCleanup(lambda:b.wait(timeout=5));self.addCleanup(b.terminate)
  self.addCleanup(lambda:a.wait(timeout=5));self.addCleanup(lambda:a.terminate() if a.poll() is None else None)
  m.stop_native();self.assertIsNotNone(a.poll());self.assertIsNone(b.poll())
 def test_all_on_controllers_refuse_default_before_hardware_access(self):
  m.atomic(m.MODE,'default\n')
  with patch.dict(os.environ,XDG_CONFIG_HOME=str(m.CONFIG.parent),HOME=str(self.root/'home'),XDG_RUNTIME_DIR=str(self.root/'run'),XDG_STATE_HOME=str(self.root/'state')),patch('subprocess.run',side_effect=AssertionError('test isolation: native call forbidden')),patch('subprocess.Popen',side_effect=AssertionError('test isolation: native process forbidden')):
   for name,args in [('ai',['mic','on']),('ai',['speaker','on']),('ai',['teks','on']),('kbd',['on']),('zenbook-camera',['on']),('zenbook-captions',['on'])]:
    data=__import__('runpy').run_path(str(ROOT/'desired/host/zenbook/bin'/name))
    with self.subTest(name=name,args=args),self.assertRaisesRegex(data['Unavailable'],'pemulihan perangkat'):data['run'](args)
 def test_public_off_command_replaces_old_default_command(self):
  with patch.object(m,'default_mode') as off,patch.object(m,'ai_mode') as on:
   m.run(['ai','off']);off.assert_called_once();on.assert_not_called()
   with self.assertRaisesRegex(m.Unavailable,'SUPER \\+ Copilot'):m.run(['default'])
  with patch.object(m,'default_mode') as off,patch.object(m,'ai_mode') as on,patch.object(m,'boot_defaults') as boot:
   m.run(['ai']);on.assert_called_once();off.assert_not_called();boot.assert_not_called()
 def test_off_permits_manual_ai_state_without_claiming_incomplete_bypass(self):
  m.atomic(m.MODE,'off\n')
  with patch.object(m,'verify_default',side_effect=AssertionError('manual OFF mode is not a blanket bypass')),patch.object(m,'call',return_value='native'),patch.object(m,'pulse',return_value=[dict(name='native',mute=False,properties={'device.api':'alsa'})]),patch.object(m,'feature_status',side_effect=lambda item:(item[0]+' : MANUAL | ON',False)):
   m.run([])
  self.assertNotIn('BYPASS=INCOMPLETE',self.output.getvalue())
 def test_ai_off_never_stops_oem_worker_or_its_pipewire_child(self):
  self.assertFalse(m.owned(('1',['python3',str(m.BIN/'audio'),'--worker','private'])))
  self.assertFalse(m.owned(('1',['pipewire','-c',str(m.RUNTIME/'audio/filter.conf')])))
  self.assertTrue(m.owned(('1',['pipewire','-c',str(m.RUNTIME/'ai-speaker/filter.conf')])))
  calls=[]
  with patch.object(m,'call',side_effect=lambda *args,**kw:calls.append((Path(args[0]).name,*args[1:]))),patch.object(m,'stop_native'),patch.object(m,'cleanup_camera'),patch.object(m,'native_audio'),patch.object(m,'camera_rule'),patch.object(m,'verify_default'):
   m.run(['ai','off'])
  self.assertIn(('audio','on'),calls);self.assertNotIn(('audio','off'),calls)
  self.assertEqual(m.MODE.read_text(),'off\n')
 def test_boot_50_50_once_per_boot_preserves_later_manual_changes_and_mute(self):
  calls=[]
  def call(*args,**kw):
   calls.append(tuple(str(x) for x in args))
   if args[0]=='brightnessctl':return '32768' if args[-1]=='get' else '65535'
   if args[0]=='wpctl':return 'Volume: 0.50 [MUTED]'
   return ''
  with patch.object(m,'call',side_effect=call):
   m.boot_defaults();m.boot_defaults()
   self.assertEqual(sum(x==(str(m.BIN/'light'),'50') for x in calls),1)
   self.assertEqual(sum(x==(str(m.BIN/'vol'),'50') for x in calls),1)
   m.BOOT.write_text('next-private-boot\n');m.boot_defaults()
  self.assertEqual(sum(x==(str(m.BIN/'vol'),'50') for x in calls),2)
  self.assertFalse(any('set-mute' in x for x in calls))
 def test_partial_boot_failure_attempts_both_preferences_and_never_marks_success(self):
  calls=[]
  def call(*args,**kw):
   calls.append(tuple(str(x) for x in args))
   if Path(args[0]).name=='light':raise m.Unavailable('display unavailable')
   if args[0]=='wpctl':return 'Volume: 0.50'
   return ''
  with patch.object(m,'call',side_effect=call),self.assertRaisesRegex(m.Unavailable,'display unavailable'):
   m.boot_defaults()
  self.assertIn((str(m.BIN/'vol'),'50'),calls);self.assertFalse((m.STATE/'startup-boot').exists())
 def test_bad_boot_readback_is_not_accepted(self):
  def call(*args,**kw):
   if args[0]=='brightnessctl':return '10' if args[-1]=='get' else '100'
   if args[0]=='wpctl':return 'Volume: 0.80'
   return ''
  with patch.object(m,'call',side_effect=call),self.assertRaisesRegex(m.Unavailable,'kecerahan.*volume'):
   m.boot_defaults()
  self.assertFalse((m.STATE/'startup-boot').exists())
 def test_session_attempts_boot_preferences_even_if_critical_initialization_fails(self):
  with patch.object(m,'ai_mode',side_effect=m.Unavailable('camera busy')),patch.object(m,'boot_defaults') as boot:
   with self.assertRaisesRegex(m.Unavailable,'camera busy'):m.run(['_session'])
  boot.assert_called_once()
 def test_manual_off_provider_gate_is_open_but_recovery_marker_stays_closed(self):
  m.atomic(m.MODE,'off\n')
  with patch.dict(os.environ,XDG_CONFIG_HOME=str(m.CONFIG.parent),HOME=str(self.root/'home'),XDG_RUNTIME_DIR='',XDG_STATE_HOME=str(self.root/'state')),patch('subprocess.run',side_effect=AssertionError('native call forbidden')),patch('subprocess.Popen',side_effect=AssertionError('native process forbidden')):
   for name,args in [('ai',['mic','on']),('audio',['on']),('kbd',['on']),('zenbook-camera',['on']),('zenbook-captions',['on'])]:
    data=__import__('runpy').run_path(str(ROOT/'desired/host/zenbook/bin'/name))
    with self.subTest(name=name),self.assertRaisesRegex(data['Unavailable'],'XDG_RUNTIME_DIR'):data['run'](args)
if __name__=='__main__':unittest.main(verbosity=2)
