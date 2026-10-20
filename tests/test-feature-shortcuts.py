#!/usr/bin/env python3
"""Shortcut transactions with fake providers and private runtime only."""
import contextlib
import copy
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('shortcuts',str(ROOT/'desired/host/zenbook/bin/zenbook-shortcut'))
spec=importlib.util.spec_from_loader(loader.name,loader)
sc=importlib.util.module_from_spec(spec);loader.exec_module(sc)


class Shortcuts(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(prefix='feature-shortcuts-');self.addCleanup(self.tmp.cleanup)
        self.env=patch.dict(os.environ,XDG_RUNTIME_DIR=self.tmp.name,DISPLAY=':999')
        self.env.start();self.addCleanup(self.env.stop)
        self.flags={command:False for group in sc.GROUPS.values() for command in group}
        self.actions=[];self.notifications=[];self.mode='ai';self.fail=None;self.queries=[]
        for name,value in [('call',self.call),('notify',self.notifications.append),('wallpaper',lambda:self.flags[('wp',)]),('bluetooth',lambda:self.flags[('bt',)]),('units',self.units)]:
            p=patch.object(sc,name,value);p.start();self.addCleanup(p.stop)

    def units(self,names,user=False): return self.flags[('ds',) if user else ('maria',)]

    def call(self,*args,query=False,limit=None):
        command=(Path(args[0]).name,*map(str,args[1:]))
        if query:
            self.queries.append(command)
            if command==('pc',):return 'PC_MODE='+self.mode+'\n'
            if self.fail==('query',command):raise sc.Unavailable('fixture provider status failed')
            prefix=sc.PREFIXES[command]
            value=('AUTO' if command in (('kbd',),('malam',)) else 'ON') if self.flags[command] else 'OFF'
            return prefix+'='+value+' (fixture)\n'
        if command[:2]==('alacritty','-e'):
            self.flags[('hotspot',)]=True;self.actions.append(('hotspot','on'));return ''
        self.actions.append(command)
        if self.fail==command:raise sc.Unavailable('fixture action failed')
        if command[0]=='pc':
            self.assertEqual(command,('pc','_toggle'))
            self.mode='off' if self.mode=='ai' else 'ai';return 'PC_SHORTCUT_MODE='+self.mode
        self.flags[command[:-1]]=command[-1]=='on'
        return ''

    def invoke(self,domain):
        with contextlib.redirect_stdout(io.StringIO()) as out:self.assertEqual(sc.run([domain]),0)
        return out.getvalue()

    def test_each_group_switches_real_state_twice(self):
        for domain in sc.GROUPS:
            with self.subTest(domain=domain):
                self.assertIn(' ON',self.invoke(domain));self.assertIn(' OFF',self.invoke(domain))
                self.assertTrue(all(not self.flags[c] for c in sc.GROUPS[domain]))

    def test_camera_one_call_controls_blur_framing_and_eye(self):
        self.invoke('kamera')
        self.assertEqual(self.actions,[('ai','kamera','on'),('ai','bingkai','on'),('ai','mata','on')])

    def test_audio_combines_both_ai_directions_and_never_oem(self):
        self.invoke('audio');self.invoke('audio')
        self.assertEqual(self.actions,[('ai','mic','on'),('ai','speaker','on'),('ai','mic','off'),('ai','speaker','off')])
        self.assertNotIn(('audio','off'),self.actions)

    def test_partial_group_first_press_aligns_all_off(self):
        self.flags[('ai','kamera')]=True
        self.invoke('kamera')
        self.assertEqual(self.actions,[('ai','kamera','off'),('ai','bingkai','off'),('ai','mata','off')])

    def test_failed_status_never_invents_off_and_enables(self):
        self.fail=('query',('ai','mata'))
        with self.assertRaisesRegex(sc.Unavailable,'status failed'):self.invoke('kamera')
        self.assertEqual(self.actions,[])

    def test_on_failure_is_honest_and_next_press_can_clear_partial_group(self):
        self.fail=('ai','speaker','on')
        with self.assertRaisesRegex(sc.Unavailable,'action failed'):self.invoke('audio')
        self.assertTrue(self.flags[('ai','mic')]);self.assertFalse(self.flags[('ai','speaker')])
        self.assertEqual(self.notifications,[])
        self.fail=None;self.assertIn('OFF',self.invoke('audio'))
        self.assertFalse(any(self.flags[c] for c in sc.GROUPS['audio']))

    def test_off_failure_still_attempts_other_group_members(self):
        for c in sc.GROUPS['kamera']:self.flags[c]=True
        self.fail=('ai','kamera','off')
        with self.assertRaises(sc.Unavailable):self.invoke('kamera')
        self.assertEqual(self.actions,[('ai','kamera','off'),('ai','bingkai','off'),('ai','mata','off')])
        self.assertEqual(self.notifications,[])

    def test_success_requires_fresh_readback(self):
        old=self.call
        def ignored(*args,**kw):
            if not kw.get('query'):return ''
            return old(*args,**kw)
        with patch.object(sc,'call',side_effect=ignored),self.assertRaisesRegex(sc.Unavailable,'status gabungan'):
            self.invoke('audio')
        self.assertEqual(self.notifications,[])

    def test_reserved_vpn_cannot_control_tailscale_or_fabricate_on(self):
        with self.assertRaisesRegex(sc.Unavailable,'VPN belum'):self.invoke('vpn')
        self.assertEqual(self.actions,[]);self.assertEqual(self.queries,[])

    def test_pc_direct_internal_commit_without_super_request_is_noop(self):
        self.invoke('pc');self.assertEqual(self.actions,[]);self.assertEqual(self.mode,'ai')

    def test_requested_pc_commit_toggles_once_and_reuses_native_modes(self):
        path=sc.root()
        for expected in ('off','ai'):
            sc.pending(path,lambda d:d.update(time=sc.time.monotonic(),pc=True,selected=False))
            self.invoke('pc');self.assertEqual(self.mode,expected)
            before=len(self.actions);self.invoke('pc');self.assertEqual(len(self.actions),before)
        self.assertEqual(self.actions,[('pc','_toggle'),('pc','_toggle')])

    def test_letter_consumption_cancels_same_sequences_pc_request(self):
        path=sc.root();sc.pending(path,lambda d:d.update(time=sc.time.monotonic(),pc=True,selected=False))
        self.invoke('baca');self.invoke('pc')
        self.assertEqual(self.mode,'ai');self.assertEqual(self.actions,[('baca','on')])

    def test_stale_request_cannot_change_mode(self):
        sc.pending(sc.root(),lambda d:d.update(time=sc.time.monotonic()-10,pc=True,selected=False))
        self.invoke('pc');self.assertEqual(self.actions,[])

    def test_unknown_state_strings_are_unavailable(self):
        for text in ('AI_MIC=ON_FAKE','AI_MIC=OFF\nAI_MIC=ON','AI_MIC=UNAVAILABLE','AI_MIC=AUTO'):
            with patch.object(sc,'call',return_value=text),self.assertRaises(sc.Unavailable):sc.flag(('ai','mic'))

    def test_malam_auto_is_active_and_next_on_uses_existing_manual_on(self):
        self.flags[('malam',)]=True;self.invoke('malam');self.invoke('malam')
        self.assertEqual(self.actions,[('malam','off'),('malam','on')])

    def test_hotspot_on_keeps_interactive_credentials_in_terminal_only(self):
        self.invoke('hotspot');self.invoke('hotspot')
        self.assertEqual(self.actions,[('hotspot','on'),('hotspot','off')])

    def test_runtime_symlink_is_rejected(self):
        path=sc.root();(path/'pending.json').symlink_to(Path(self.tmp.name)/'foreign')
        with self.assertRaisesRegex(sc.Unavailable,'symlink'):self.invoke('baca')
        self.assertEqual(self.actions,[])


class StateReaders(unittest.TestCase):
    def test_timed_out_query_cleans_its_child_process_group(self):
        with tempfile.TemporaryDirectory(prefix='shortcut-query-') as tmp:
            child=Path(tmp)/'child'
            code=('import subprocess,sys,time;from pathlib import Path;'
                  'p=subprocess.Popen([sys.executable,"-c","import time;time.sleep(60)"]);'
                  'Path(sys.argv[1]).write_text(str(p.pid));time.sleep(60)')
            with self.assertRaisesRegex(sc.Unavailable,'batas waktu'):
                sc.call(sys.executable,'-c',code,str(child),query=True,limit=.5)
            pid=int(child.read_text());proc=Path('/proc')/str(pid)/'stat'
            self.assertTrue(not proc.exists() or proc.read_text().rsplit(')',1)[1].split()[0]=='Z')

    def test_native_provider_nonzero_is_never_success(self):
        with self.assertRaisesRegex(sc.Unavailable,'fixture refused'):
            sc.call(sys.executable,'-c','import sys;print("fixture refused",file=sys.stderr);sys.exit(7)',query=True)

    def test_bluetooth_blocked_radio_is_off_without_bluez_controller(self):
        with patch.object(sc,'call',return_value=json.dumps({'rfkilldevices':[dict(type='bluetooth',soft='blocked')]})) as call:
            self.assertFalse(sc.bluetooth());self.assertEqual(call.call_count,1)

    def test_missing_bluetooth_controller_is_not_assumed_off(self):
        with patch.object(sc,'call',side_effect=['{"rfkilldevices":[]}',sc.Unavailable('No default controller')]),self.assertRaises(sc.Unavailable):
            sc.bluetooth()

    def test_service_query_does_not_treat_unknown_or_failed_as_off(self):
        for value in ('','activating','failed','active\ninactive'):
            with patch.object(sc,'call',return_value=value),self.assertRaises(sc.Unavailable):sc.units(('nginx.service',))


if __name__=='__main__':unittest.main(verbosity=2)
