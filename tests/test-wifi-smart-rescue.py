#!/usr/bin/env python3
"""Bounded local recovery proofs with fake radio, including actual worker death."""
import copy
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace as Obj
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('rescue_fixtures',str(ROOT/'tests/test-wifi-smart.py'))
spec=importlib.util.spec_from_loader(loader.name,loader)
f=importlib.util.module_from_spec(spec);loader.exec_module(f)
h=f.h


class Rescue(unittest.TestCase):
    def setUp(self):
        temp=tempfile.TemporaryDirectory(prefix='wifi-rescue-fixture-');self.addCleanup(temp.cleanup)
        self.root=Path(temp.name)
        for item in (patch.dict(os.environ,{'XDG_STATE_HOME':temp.name}),patch.object(h,'HERE',self.root),
                     patch.object(h,'clock',return_value=1000),patch.object(h.subprocess,'run')):
            item.start();self.addCleanup(item.stop)
        self.store=h.Store();self.state=self.store.load();self.n=f.Native()
        self.n.link={**f.OLD,**f.NEW,'active_path':'/new/2'}
        current=self.n.current
        self.n.current=lambda:{**current(),'backend_owner':self.n.backend_owner()} if self.n.link else None
        for peer in self.n.peers:peer['backend_owner']=self.n.backend_owner()
        self.n.pump=lambda:None
        self.radio=True;self.reason='none'
        self.n.client=Obj(wireless_get_enabled=lambda:self.radio)
        self.n.NM=Obj(DeviceStateReason=Obj(USER_REQUESTED='user'))
        self.n.device=Obj(get_active_connection=lambda:
                          Obj(get_uuid=self.n.connection_uuid,get_path=lambda:self.n.link['active_path']) if self.n.link else None,
                          get_state_reason=lambda:self.reason)
        self.n.can_recover=lambda journal:h.Native.can_recover(self.n,journal)
        self.journal=dict(phase='ACTIVATING',old_uuid='old',old_bssid=f.OLD['bssid'],old_hash='old-hash',old_security=f.OLD['security'],
                          old_active_path='/old/1',old_healthy=True,target_uuid='new',target_hash='new-hash',
                          target_active_path='/new/2',backend_owner=':fixture.1',hotspot_was_on=False,started=990)
        self.state['handover']=self.journal;self.store.save(self.state)

    def recover(self):h.recover_worker(self.n,self.store,self.state)

    def assert_held(self):
        self.assertTrue((self.root/'disabled').is_file())
        self.assertNotIn(('activate','old'),self.n.calls)

    def test_interrupted_owned_target_restores_original_and_holds_automation(self):
        self.recover()
        self.assertEqual(self.n.connection_uuid(),'old')
        self.assertEqual(self.journal['phase'],'RESTORED')
        self.assertTrue(self.journal['rescue_attempted'])
        self.assertIn('new',self.state['failed'])
        self.assertTrue((self.root/'disabled').is_file())
        self.assertEqual(self.n.hs.events,[])

    def test_native_already_on_original_requires_no_activation(self):
        self.n.link=copy.deepcopy(f.OLD)
        self.recover();self.assert_held()
        self.assertEqual(self.journal['phase'],'RESTORED')

    def test_manual_same_uuid_reactivation_is_not_overwritten(self):
        self.n.link['active_path']='/manual/new'
        with self.assertRaises(h.Unavailable):self.recover()
        self.assert_held()

    def test_radio_off_or_explicit_disconnect_refuses_rescue(self):
        for radio,reason in ((False,'none'),(True,'user')):
            self.radio=radio;self.reason=reason;self.n.link=None
            with self.assertRaises(h.Unavailable):self.recover()
            self.assert_held()

    def test_backend_restart_or_profile_edit_refuses_rescue(self):
        with patch.object(self.n,'backend_owner',return_value=':different'):
            with self.assertRaises(h.Unavailable):self.recover()
        with patch.object(self.n,'identity',return_value='edited'):
            with self.assertRaises(h.Unavailable):self.recover()
        self.assert_held()

    def test_old_or_future_recovery_lease_is_refused(self):
        for started in (1,1001):
            self.journal['started']=started
            with self.assertRaises(h.Unavailable):self.recover()
            self.assert_held()

    def test_legacy_journal_without_backend_identity_keeps_safe_refusal(self):
        self.journal.pop('backend_owner')
        with self.assertRaises(h.Unavailable):self.recover()
        self.assert_held()

    def test_original_or_new_hotspot_is_never_paused_by_stop_post(self):
        self.journal['hotspot_was_on']=True
        with self.assertRaises(h.Unavailable):self.recover()
        self.journal['hotspot_was_on']=False;self.n.hs.active=True
        with self.assertRaises(h.Unavailable):self.recover()
        self.assertEqual(self.n.hs.events,[]);self.assert_held()

    def test_changed_old_ap_security_refuses_before_activation(self):
        self.n.peers[0]['security']='changed'
        with self.assertRaises(h.Unavailable):self.recover()
        self.assert_held();self.assertEqual(self.journal['phase'],'RESCUE_FAILED')

    def test_stale_scan_requests_guarded_refresh_before_restore(self):
        self.n.scan_time=1
        def scan(journal):
            self.assertTrue(self.n.can_recover(journal));self.n.scan_time=1000000
        with patch.object(self.n,'recovery_scan',side_effect=scan,create=True) as refresh:self.recover()
        refresh.assert_called_once()
        self.assertEqual(self.journal['phase'],'RESTORED')

    def test_native_recovery_scan_rechecks_ownership_after_request(self):
        def scan(*_):self.n.scan_time+=120000
        with patch.object(self.n,'wait',side_effect=scan,create=True):
            h.Native.recovery_scan(self.n,self.journal)
        def takeover(*_):self.n.link['active_path']='/manual/new'
        with patch.object(self.n,'wait',side_effect=takeover,create=True):
            with self.assertRaisesRegex(h.Unavailable,'manual/radio/backend'):
                h.Native.recovery_scan(self.n,self.journal)
        self.assertNotIn(('activate','old'),self.n.calls)

    def test_failed_restore_is_not_retried(self):
        self.n.fail='both-fail'
        with self.assertRaises(h.Unavailable):self.recover()
        count=self.n.calls.count(('activate','old'))
        with self.assertRaises(h.Unavailable):self.recover()
        self.assertEqual(self.n.calls.count(('activate','old')),count)
        self.assertEqual(self.journal['phase'],'RESCUE_FAILED')

    def test_completed_stop_post_does_not_construct_nm_client(self):
        self.journal['phase']='VERIFIED';self.store.save(self.state)
        with patch.object(h,'Native') as native:h.run(['recover'])
        native.assert_not_called()
        self.assertFalse((self.root/'disabled').exists())

    def test_nm_unavailable_still_inhibits_automatic_work(self):
        with patch.object(h,'Native',side_effect=h.Unavailable('NM unavailable')):
            with self.assertRaises(h.Unavailable):h.run(['recover'])
        self.assert_held()


class WorkerDeath(unittest.TestCase):
    def test_second_local_process_recovers_durable_journal_after_sigterm(self):
        with tempfile.TemporaryDirectory(prefix='wifi-worker-death-') as name:
            root=Path(name);driver=root/'worker.py'
            driver.write_text('''import copy,importlib.machinery,importlib.util,json,os,signal,sys,time
from pathlib import Path
loader=importlib.machinery.SourceFileLoader('fake_radio',sys.argv[1])
spec=importlib.util.spec_from_loader(loader.name,loader);f=importlib.util.module_from_spec(spec);loader.exec_module(f)
h=f.h;h.HERE=Path(sys.argv[2]);n=f.Native();store=h.Store();n.scan_time=int(h.clock()*1000)
n.link={**f.OLD,**f.NEW,'active_path':'/new/2'}
current=n.current;n.current=lambda:{**current(),'backend_owner':n.backend_owner()}
for peer in n.peers:peer['backend_owner']=n.backend_owner()
h.subprocess.run=lambda *a,**k:None
with store.lock():
    state=store.load()
    if sys.argv[3]=='prepare':
        state['handover']=dict(phase='ACTIVATING',old_uuid='old',old_bssid=f.OLD['bssid'],old_hash='old-hash',old_security=f.OLD['security'],old_active_path='/old/1',old_healthy=True,target_uuid='new',target_hash='new-hash',target_active_path='/new/2',backend_owner=n.backend_owner(),hotspot_was_on=False,started=h.clock())
        store.save(state);print('DURABLE',flush=True);signal.pause()
    else:
        h.recover_worker(n,store,state)
        print(json.dumps(dict(uuid=n.connection_uuid(),phase=state['handover']['phase'],held=(h.HERE/'disabled').is_file())))
''')
            env={**os.environ,'XDG_STATE_HOME':str(root/'state')}
            command=[sys.executable,'-u',str(driver),str(ROOT/'tests/test-wifi-smart.py'),str(root)]
            worker=subprocess.Popen(command+['prepare'],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
            try:
                self.assertEqual(worker.stdout.readline().strip(),'DURABLE')
                worker.terminate();worker.wait(timeout=5)
                self.assertLess(worker.returncode,0)
                restored=subprocess.run(command+['recover'],env=env,capture_output=True,text=True,timeout=10,check=False)
                self.assertEqual(restored.returncode,0,restored.stderr)
                result=json.loads(restored.stdout.splitlines()[-1])
                self.assertEqual(result,dict(uuid='old',phase='RESTORED',held=True))
            finally:
                if worker.poll() is None:worker.kill();worker.wait(timeout=5)
                worker.stdout.close();worker.stderr.close()


if __name__=='__main__':unittest.main()
