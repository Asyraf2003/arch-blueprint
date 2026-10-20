#!/usr/bin/env python3
"""Work/daily orchestration against private native-owner simulations."""
import contextlib,importlib.machinery,importlib.util,io,os,subprocess,sys,tempfile,unittest
sys.dont_write_bytecode=True
from types import SimpleNamespace
from pathlib import Path
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('pc_work',str(ROOT/'desired/host/zenbook/bin/pc'))
m=importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name,loader));loader.exec_module(m)

class Work(unittest.TestCase):
 def setUp(self):
  tmp=tempfile.TemporaryDirectory(prefix='pc-work-');self.addCleanup(tmp.cleanup);self.root=Path(tmp.name)
  for name,path in {'BIN':self.root/'bin','MODE':self.root/'config/pc-mode','STATE':self.root/'state'}.items():
   p=patch.object(m,name,path);p.start();self.addCleanup(p.stop)
  m.BIN.mkdir();m.STATE.mkdir();m.atomic(m.MODE,'ai\n')
  self.calls=[];self.flags_at_stop=[];self.desktop={};self.eligible=True;self.broken=None;self.ignore_unit=False
  self.units={name:dict(ActiveState='active',UnitFileState='enabled') for name in ('drive-sync.timer','drive-sync.service','blueprint-taskfirst.service','vaultwarden-backup.timer')}
  self.units['drive-sync.timer']['UnitFileState']='disabled'
  for name in ('blueprint-wifi-smart.service','blueprint-wifi-smart.timer','blueprint-wifi-smart-gate.service'):
   self.units[name]=dict(ActiveState='inactive',UnitFileState='enabled' if 'gate' in name else 'static')
  p=patch.object(m,'call',side_effect=self.call);p.start();self.addCleanup(p.stop)
  stdout=contextlib.redirect_stdout(io.StringIO());stdout.__enter__();self.addCleanup(stdout.__exit__,None,None,None)
 def call(self,*args,**kw):
  a=tuple(str(x) for x in args);self.calls.append(a)
  if self.broken and self.broken in a:raise m.Unavailable('provider fixture failed')
  if a[0] in [str(m.BIN/n) for n in ('wp','malam','bat')]:
   self.desktop[Path(a[0]).name]=a[1:];return 'OK'
  if a[:2]==('sudo','-n'):a=a[2:]
  self.assertEqual(a[0],'systemctl')
  a=list(a[1:]);user=bool(a and a[0]=='--user')
  if user:a.pop(0)
  op=a.pop(0)
  if op=='show':
   self.assertIn(a[0],self.units);return '\n'.join(k+'='+v for k,v in self.units[a[0]].items())
  self.assertIn(op,('start','stop','enable','disable','reset-failed'))
  now='--now' in a;a=[x for x in a if x!='--now']
  for unit in a:
   self.assertIn(unit,self.units)
   if self.ignore_unit and unit=='blueprint-taskfirst.service':continue
   if op in ('enable','disable'):self.units[unit]['UnitFileState']='enabled' if op=='enable' else 'disabled'
   if op in ('start','stop') or now:
    active=op in ('start','enable')
    self.units[unit]['ActiveState']='active' if active else 'inactive'
    if unit.startswith('blueprint-wifi-smart') and not active:
     self.flags_at_stop.append((m.BIN/'.wifi-smart/disabled').is_file())
    if unit=='blueprint-wifi-smart-gate.service' and active:
     self.units[unit]['ActiveState']='inactive'
     self.units['blueprint-wifi-smart.timer']['ActiveState']='active' if self.eligible and not (m.BIN/'.wifi-smart/disabled').exists() else 'inactive'
  return ''
 def test_off_and_daily_restore_each_native_owner_and_idle(self):
  m.work_mode(False)
  self.assertEqual(self.desktop,{'wp':('off',),'malam':('off',),'bat':('.1','..10')})
  self.assertTrue(all(self.flags_at_stop));self.assertTrue((m.BIN/'.wifi-smart/disabled').exists())
  for unit in ('drive-sync.timer','drive-sync.service','blueprint-wifi-smart.timer','blueprint-taskfirst.service','vaultwarden-backup.timer'):
   self.assertEqual(self.units[unit]['ActiveState'],'inactive')
  for unit in ('blueprint-wifi-smart-gate.service','blueprint-taskfirst.service','vaultwarden-backup.timer'):
   self.assertEqual(self.units[unit]['UnitFileState'],'disabled')
  m.work_mode(True)
  self.assertEqual(self.desktop,{'wp':('on',),'malam':('auto',),'bat':('.3','..30')})
  self.assertFalse((m.BIN/'.wifi-smart/disabled').exists())
  for unit in ('drive-sync.timer','blueprint-wifi-smart.timer','blueprint-taskfirst.service','vaultwarden-backup.timer'):
   self.assertEqual(self.units[unit]['ActiveState'],'active')
 def test_no_unrelated_owner_or_manual_backup_is_controlled(self):
  m.work_mode(False);m.work_mode(True)
  joined='\n'.join(' '.join(a) for a in self.calls)
  for forbidden in ('vaultwarden-backup.service','docker','tailscale','touchegg','NetworkManager','bluetooth','ssh','set-volume','set-mute','zenbook-camera','kbd'):
   self.assertNotIn(forbidden,joined)
  self.assertEqual(m.MODE.read_text(),'ai\n')
 def test_desktop_failure_does_not_skip_independent_schedulers(self):
  self.broken=str(m.BIN/'wp')
  with self.assertRaisesRegex(m.Unavailable,'wallpaper.*provider fixture failed'):m.work_mode(False)
  self.assertEqual(self.desktop['bat'],('.1','..10'))
  self.assertEqual(self.units['vaultwarden-backup.timer']['ActiveState'],'inactive')
 def test_unit_zero_exit_with_wrong_readback_is_not_success(self):
  self.ignore_unit=True
  with self.assertRaisesRegex(m.Unavailable,'TaskFirst.*belum sesuai'):m.work_mode(False)
  self.assertEqual(self.units['vaultwarden-backup.timer']['ActiveState'],'inactive')
 def test_group_ineligible_smart_wifi_is_valid_daily_native_only(self):
  self.eligible=False;m.work_mode(True)
  self.assertEqual(self.units['blueprint-wifi-smart.timer']['ActiveState'],'inactive')
  self.assertEqual(self.units['blueprint-wifi-smart-gate.service']['UnitFileState'],'enabled')
 def test_smart_off_waits_for_worker_and_never_kills_handover(self):
  self.units['blueprint-wifi-smart.service']['ActiveState']='activating'
  with patch.object(m.time,'monotonic',side_effect=[0,21]),self.assertRaisesRegex(m.Unavailable,'evaluasi Smart Wi-Fi masih berjalan'):
   m.work_mode(False)
  self.assertTrue((m.BIN/'.wifi-smart/disabled').exists())
  self.assertFalse(any(a[2:]==('stop','blueprint-wifi-smart.service') for a in self.calls))
  self.assertEqual(self.units['vaultwarden-backup.timer']['ActiveState'],'inactive')
 def test_failed_smart_worker_is_not_reported_as_normal_off(self):
  self.units['blueprint-wifi-smart.service']['ActiveState']='failed'
  with self.assertRaisesRegex(m.Unavailable,'tidak berhenti normal'):m.smart_wifi(False)
 def test_foreign_symlink_flag_is_refused_before_unit_change(self):
  target=self.root/'foreign';target.write_text('keep')
  flag=m.BIN/'.wifi-smart/disabled';flag.parent.mkdir();flag.symlink_to(target)
  with self.assertRaises(m.Unavailable):m.smart_wifi(False)
  self.assertEqual(target.read_text(),'keep');self.assertEqual(self.calls,[])
 def test_sync_stop_failure_is_reported_without_skipping_other_owners(self):
  self.broken='drive-sync.service'
  with self.assertRaisesRegex(m.Unavailable,'Drive Sync.*provider fixture failed'):m.work_mode(False)
  self.assertEqual(self.units['blueprint-taskfirst.service']['ActiveState'],'inactive')
  self.assertEqual(self.units['vaultwarden-backup.timer']['ActiveState'],'inactive')
 def test_native_off_dispatch_applies_work_mode_after_critical_mode(self):
  order=[]
  def critical():order.append('critical');m.atomic(m.MODE,'off\n')
  with patch.object(m,'default_mode',side_effect=critical),patch.object(m,'work_mode',side_effect=lambda on:order.append(on)),patch.object(m,'boot_defaults') as boot:
   m.run(['ai','off'])
  self.assertEqual(order,['critical',False]);boot.assert_not_called()
 def test_ai_failure_uses_final_off_mode_for_independent_work_owners(self):
  def fail():m.atomic(m.MODE,'off\n');raise m.Unavailable('camera unavailable')
  with patch.object(m,'ai_mode',side_effect=fail),patch.object(m,'work_mode') as work,patch.object(m,'boot_defaults') as boot:
   with self.assertRaisesRegex(m.Unavailable,'camera unavailable'):m.run(['_session'])
  work.assert_called_once_with(False);boot.assert_called_once()
 def test_persisted_off_session_and_repeated_off_are_idempotent(self):
  m.atomic(m.MODE,'off\n')
  with patch.object(m,'default_mode'),patch.object(m,'ai_mode',side_effect=AssertionError('wrong startup')),patch.object(m,'boot_defaults') as boot:
   m.run(['_session']);m.run(['ai','off'])
  boot.assert_called_once();self.assertEqual(self.desktop['bat'],('.1','..10'))
 def test_taskfirst_reconstruction_does_not_reenable_selected_work_mode(self):
  spec=importlib.util.spec_from_file_location('work_taskfirst',ROOT/'desired/host/zenbook/taskfirst/reconcile.py')
  d=importlib.util.module_from_spec(spec);spec.loader.exec_module(d)
  config=self.root/'native-config';policy=config/'arch-blueprint/pc-mode';policy.parent.mkdir(parents=True);policy.write_text('off\n')
  def ctl(*args,**kw):
   return SimpleNamespace(returncode=1 if args[0]=='is-enabled' else 0,stdout='inactive\n')
  with patch.dict(os.environ,XDG_CONFIG_HOME=str(config)),patch.object(d,'verify'),patch.object(d,'ctl',side_effect=ctl) as calls,patch.object(d,'enable',side_effect=AssertionError('must stay OFF')):
   d.reconstruct()
  self.assertIn(('disable','--now',d.UNIT),[c.args for c in calls.call_args_list])
 def test_taskfirst_work_verification_rejects_failed_worker(self):
  spec=importlib.util.spec_from_file_location('failed_taskfirst',ROOT/'desired/host/zenbook/taskfirst/reconcile.py')
  d=importlib.util.module_from_spec(spec);spec.loader.exec_module(d)
  with patch.object(d,'verify'),patch.object(d,'pc_off',return_value=True),patch.object(d,'ctl',return_value=SimpleNamespace(returncode=1,stdout='failed\n')):
   with self.assertRaisesRegex(RuntimeError,'disabled and inactive'):d.verify_auto()
 def test_portable_session_retains_sync_default_without_host_controller(self):
  ds=self.root/'.local/bin/ds';ds.parent.mkdir(parents=True)
  ds.write_text('#!/bin/bash\nprintf "%s\\n" "$1" >> "$SYNC_LOG"\n');ds.chmod(0o755)
  # Replace only the real desktop provider; execute the actual wrapper/traps.
  script=(ROOT/'desired/portable/openbox/openbox-session-start').read_text().replace('/usr/bin/openbox-session','/usr/bin/true')
  log=self.root/'sync-log'
  for has_pc in (False,True):
   if has_pc:
    p=m.BIN/'pc';p.write_text('#!/bin/sh\nexit 0\n');p.chmod(0o755)
   log.unlink(missing_ok=True)
   r=subprocess.run(['bash'],input=script,text=True,capture_output=True,env=dict(os.environ,HOME=str(self.root),SYNC_LOG=str(log)),timeout=4)
   self.assertEqual(r.returncode,0,r.stderr)
   self.assertEqual(log.read_text().splitlines(),['off'] if has_pc else ['on','off'])

if __name__=='__main__':unittest.main(verbosity=2)
