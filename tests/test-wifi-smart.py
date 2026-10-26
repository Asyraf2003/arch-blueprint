#!/usr/bin/env python3
"""Policy/ownership/failure proofs; no real Wi-Fi or saved credential access."""
import contextlib
import copy
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('smart',str(ROOT/'desired/host/zenbook/wifi-smart/helper'))
spec=importlib.util.spec_from_loader(loader.name,loader);h=importlib.util.module_from_spec(spec);loader.exec_module(h)
POLICY=json.loads((ROOT/'desired/host/zenbook/wifi-smart/policy.json').read_text())
OLD=dict(uuid='old',active_path='/old/1',signal=75,frequency=2412,bssid='02:00:00:00:00:01',device='wlan0',group='home',
         trusted=True,security='wpa-psk|1|0|256',profile_hash='old-hash')
NEW=dict(uuid='new',path='/ap/2',signal=70,frequency=5805,bssid='02:00:00:00:00:02',
         trusted=True,security='wpa-psk|1|0|256',profile_hash='new-hash')


class HS:
    def __init__(self):self.active=False;self.events=[];self.fail=None
    def preflight(self,target):
        self.events.append('preflight')
        if self.fail=='preflight':raise h.Unavailable('no-IR channel')
    def pause(self):self.events.append('pause')
    def resume(self):
        self.events.append('resume')
        if self.fail=='resume':raise h.Unavailable('restore failed')


class Native:
    def __init__(self):
        self.policy=POLICY
        self.link=copy.deepcopy(OLD);self.peers=[copy.deepcopy(OLD),copy.deepcopy(NEW)]
        self.hs=HS();self.calls=[];self.fail=None;self.scan_time=1000000;self.good=True;self.portal_active=False;self.portal_on_new=False
    def current(self):return copy.deepcopy(self.link)
    def same(self,current):return self.link is not None and all(self.link[k]==current[k] for k in ('uuid','active_path','device','group'))
    def freshness(self):return self.scan_time
    def scan(self,current):self.calls.append('scan');self.scan_time+=120000
    def candidates(self,current,failover=False):
        self.calls.append(('candidates',failover))
        return self.peers
    def healthy(self):return self.good
    def portal(self):return self.portal_active or (self.portal_on_new and self.connection_uuid()=='new')
    def refresh_connectivity(self):self.calls.append('refresh_connectivity')
    def validation_available(self):return True
    def traffic(self):return None
    def identity(self,uuid):return uuid+'-hash'
    def backend_owner(self):return ':fixture.1'
    def target_valid(self,target):return target.get('trusted',False)
    def connection_uuid(self):return self.link['uuid'] if self.link else None
    def activate(self,uuid,bssid=None,started=None):
        self.calls.append(('activate',uuid))
        self.link=copy.deepcopy(OLD if uuid=='old' else {**OLD,**NEW,'active_path':'/new/2'})
        if uuid=='old':self.link['active_path']='/old/restored'
        if started:started(self.link['active_path'])
        if self.fail=='partial' and uuid=='new':raise h.Unavailable('partial activation')
        if self.fail=='foreign' and uuid=='new':self.link['uuid']='manual';raise h.Unavailable('manual choice')
    def internet(self,uuid):
        self.calls.append(('internet',uuid))
        return not (self.fail in ('internet','both-fail') and uuid=='new') and not(self.fail=='both-fail' and uuid=='old')
    def can_recover(self,j):return self.connection_uuid() in (None,'old','new') and self.fail!='refuse'
    @contextlib.contextmanager
    def hotspot(self):yield self.hs


class Smart(unittest.TestCase):
    def setUp(self):
        temp=tempfile.TemporaryDirectory(prefix='wifi-smart-fixture-');self.addCleanup(temp.cleanup)
        env=patch.dict(os.environ,{'XDG_STATE_HOME':temp.name,'XDG_RUNTIME_DIR':temp.name})
        env.start();self.addCleanup(env.stop)
        self.store=h.Store();self.state=self.store.load();self.n=Native()
        self.state['validation']=dict(key=h.evidence_key(OLD)+'|'+OLD['active_path'],at=1000,status='full')

    def choose(self,current=OLD,peers=None,now=1000,scan=1000000,healthy=True):
        return h.choose(current,peers or [NEW],self.state,now,scan,POLICY,healthy)

    def test_good_5ghz_survives_stronger_24ghz_signal(self):
        current={**OLD,'signal':65,'frequency':5805}
        self.assertIsNone(self.choose(current,[{**NEW,'signal':100,'frequency':2412}]))
        self.assertNotIn('candidate',self.state)

    def test_5ghz_advantage_and_two_distinct_scans_required(self):
        self.assertIsNone(self.choose())
        self.assertIsNone(self.choose(scan=1000000))
        self.assertEqual(self.state['candidate']['count'],1)
        self.assertEqual(self.choose(scan=1120000)['uuid'],'new')

    def test_weak_5ghz_loses_to_usable_24ghz(self):
        current={**OLD,'signal':40,'frequency':5805}
        peer={**NEW,'signal':65,'frequency':2412}
        self.assertIsNone(self.choose(current,[peer]))
        self.assertEqual(self.choose(current,[peer],scan=1120000)['uuid'],'new')

    def test_cooldown_failed_backoff_and_low_signal(self):
        self.state['last_switch']=950;self.assertIsNone(self.choose())
        self.state.clear();self.state['failed']={'new':950};self.assertIsNone(self.choose())
        self.state.clear();self.assertIsNone(self.choose(peers=[{**NEW,'signal':20}]))

    def test_outage_can_consider_weak_saved_wifi_that_healthy_roaming_avoids(self):
        weak={**NEW,'signal':25,'frequency':2412}
        self.assertIsNone(self.choose(peers=[weak],healthy=True))
        self.assertIsNone(self.choose(peers=[weak],healthy=False))
        self.assertEqual(self.choose(peers=[weak],healthy=False,scan=1120000)['uuid'],'new')

    def test_6ghz_candidate_can_be_considered_during_outage(self):
        six={**NEW,'signal':65,'frequency':5975}
        self.assertGreater(h.score(65,5975),-1000)
        self.assertIsNone(self.choose(peers=[six],healthy=False))
        self.assertEqual(self.choose(peers=[six],healthy=False,scan=1120000)['uuid'],'new')

    def test_only_current_network_never_probes_other_profile(self):
        self.assertIsNone(self.choose(peers=[OLD]));self.assertNotIn('candidate',self.state)

    def test_portal_stops_scans_handover_and_discards_stale_candidate(self):
        self.n.portal_active=True
        self.state.update(observed_uuid='old',observed_active_path='/old/1',
                          settle_until=0,candidate={'uuid':'new','count':2})
        with patch.object(h,'clock',return_value=1000):
            h.tick(self.n,self.store,self.state,POLICY)
        self.assertNotIn('candidate',self.state)
        self.assertEqual(self.n.calls,[])
        self.assertNotIn('handover',self.store.load())

    def test_portal_blocks_handover_before_hotspot_or_network_changes(self):
        self.n.portal_active=True
        with self.assertRaisesRegex(h.Unavailable,'captive portal active'):
            h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        self.assertEqual(self.n.calls,[])
        self.assertEqual(self.n.hs.events,[])
        self.assertNotIn('handover',self.state)

    def test_standalone_no_scan_no_handover(self):
        self.n.link=None
        h.tick(self.n,self.store,self.state,POLICY)
        self.assertEqual(self.n.calls,[])

    def test_settling_and_cooldown_avoid_scans(self):
        with patch.object(h,'clock',return_value=1000):
            h.tick(self.n,self.store,self.state,POLICY)
        self.assertEqual(self.n.calls,[])
        self.state.update(settle_until=0,last_switch=950)
        with patch.object(h,'clock',return_value=1000):h.tick(self.n,self.store,self.state,POLICY)
        self.assertEqual(self.n.calls,[])

    def test_stale_scan_waits_for_bounded_scan_budget(self):
        self.state.update(observed_uuid='old',observed_active_path='/old/1',settle_until=0,last_scan_request=990)
        self.n.scan_time=100
        with patch.object(h,'clock',return_value=1000):h.tick(self.n,self.store,self.state,POLICY)
        self.assertEqual(self.n.calls,[])

    def test_success_journal_before_activation_and_hotspot_resume(self):
        self.n.hs.active=True
        original=self.n.activate
        def activate(*args):
            j=self.store.load()['handover'];self.assertEqual(j['phase'],'ACTIVATING');original(*args)
        with patch.object(self.n,'activate',side_effect=activate):
            self.assertTrue(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertEqual(self.n.hs.events,['preflight','pause','resume'])
        self.assertEqual(self.store.load()['handover']['phase'],'VERIFIED')

    def test_failed_internet_and_partial_activation_restore_previous(self):
        for mode in ('internet','partial'):
            self.n=Native();self.n.fail=mode
            self.assertFalse(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
            self.assertEqual(self.n.connection_uuid(),'old')
            self.assertEqual(self.store.load()['handover']['phase'],'RESTORED')
            self.assertIn('new',self.store.load()['failed'])

    def test_foreign_manual_takeover_is_not_overwritten(self):
        self.n.fail='foreign'
        with self.assertRaisesRegex(h.Unavailable,'ownership changed'):
            h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        self.assertNotIn(('activate','old'),self.n.calls)
        self.assertEqual(self.store.load()['handover']['phase'],'RECOVERY_REFUSED')

    def test_recovery_failure_explicit_and_blocks_future_handover(self):
        self.n.fail='both-fail'
        with self.assertRaisesRegex(h.Unavailable,'RECOVERY_FAILED'):
            h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        with self.assertRaisesRegex(h.Unavailable,'unfinished'):
            h.tick(self.n,self.store,self.state,POLICY)

    def test_hotspot_unsupported_channel_refused_before_network_mutation(self):
        self.n.hs.active=True;self.n.hs.fail='preflight'
        with self.assertRaises(h.Unavailable):h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        self.assertEqual(self.n.calls,[]);self.assertNotIn('handover',self.state)

    def test_same_profile_manual_reactivation_guard_before_handover(self):
        self.n.link['active_path']='/manually-reconnected/3'
        with self.assertRaises(h.Unavailable):h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        self.assertEqual(self.n.calls,[])

    def test_user_timer_gate_is_stopped_outside_group(self):
        self.n.link=None
        with patch.object(h.subprocess,'run') as run:
            h.gate(self.n)
        self.assertEqual(run.call_args.args[0],['systemctl','--user','stop',h.TIMER])

    def test_healthy_non_group_wifi_can_confirm_saved_alternative(self):
        self.n.link['group']=None
        self.state.update(observed_uuid='old',observed_active_path='/old/1',settle_until=0)
        with patch.object(h,'clock',return_value=1000):
            h.tick(self.n,self.store,self.state,POLICY)
        self.assertIn(('candidates',False),self.n.calls)
        self.assertNotIn(('activate','new'),self.n.calls)

    def test_offline_non_group_wifi_uses_all_saved_candidate_mode(self):
        self.n.link['group']=None;self.n.good=False
        self.state.update(observed_uuid='old',observed_active_path='/old/1',settle_until=0)
        with patch.object(h,'clock',return_value=1000):
            h.tick(self.n,self.store,self.state,POLICY)
        self.assertIn('refresh_connectivity',self.n.calls)
        self.assertIn(('candidates',True),self.n.calls)
        self.assertNotIn(('activate','new'),self.n.calls)

    def test_failover_accepts_new_portal_when_old_internet_is_down(self):
        self.n.good=False;self.n.fail='internet';self.n.portal_on_new=True
        with patch.object(h.subprocess,'run') as run:
            self.assertTrue(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertEqual(self.n.connection_uuid(),'new')
        self.assertEqual(self.store.load()['handover']['phase'],'VERIFIED')
        self.assertTrue(run.called)

    def test_good_internet_is_never_replaced_with_candidate_portal(self):
        self.n.good=True;self.n.fail='internet';self.n.portal_on_new=True
        self.assertFalse(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertEqual(self.n.connection_uuid(),'old')
        self.assertEqual(self.store.load()['handover']['phase'],'RESTORED')

    def test_offline_old_wifi_restored_without_claiming_internet(self):
        self.n.good=False;self.n.fail='both-fail'
        self.assertFalse(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertEqual(self.n.connection_uuid(),'old')
        self.assertEqual(self.store.load()['handover']['phase'],'RESTORED')
        self.assertNotIn(('internet','old'),self.n.calls)

    def test_skipped_portal_can_seek_backup_without_portal_lock(self):
        self.n.good=False;self.n.portal_active=True
        self.state.update(observed_uuid='old',observed_active_path='/old/1',settle_until=0)
        with patch.object(h,'portal_skipped',return_value=True), patch.object(h,'clock',return_value=1000):
            h.tick(self.n,self.store,self.state,POLICY)
        self.assertIn(('candidates',True),self.n.calls)

    def test_no_backup_notifies_only_once_until_internet_recovers(self):
        self.n.good=False
        self.n.peers=[copy.deepcopy(OLD)]
        self.state.update(observed_uuid='old',observed_active_path='/old/1',settle_until=0)
        with patch.object(h,'clock',return_value=1000), patch.object(h.subprocess,'run') as run:
            h.tick(self.n,self.store,self.state,POLICY)
            h.tick(self.n,self.store,self.state,POLICY)
            self.assertEqual(run.call_count,1)
            self.n.good=True
            h.tick(self.n,self.store,self.state,POLICY)
            self.n.good=False
            h.tick(self.n,self.store,self.state,POLICY)
            self.assertEqual(run.call_count,2)

    def test_gate_enables_checks_for_active_wifi_outside_home_group(self):
        self.n.link['group']=None
        with patch.object(h.subprocess,'run') as run:
            h.gate(self.n)
        self.assertEqual(run.call_args_list[0].args[0],['systemctl','--user','start',h.TIMER])
        self.assertEqual(run.call_args_list[1].args[0],['systemctl','--user','--no-block','start','blueprint-wifi-smart.service'])

    def test_backup_excludes_autoconnect_off_ap_profiles_and_ambiguous_ssids(self):
        class Obj:
            def __init__(self,**kw):self.__dict__.update(kw)
        class Connection:
            def __init__(self,uuid,ssid,autoconnect=True,mode='infrastructure'):
                self.uuid=uuid;self.ssid=ssid;self.autoconnect=autoconnect;self.mode=mode
            def get_uuid(self):return self.uuid
            def get_setting_wireless_security(self):return Obj(get_key_mgmt=lambda:'wpa-psk',get_num_protos=lambda:0)
            def get_setting_connection(self):return Obj(props=Obj(autoconnect=self.autoconnect),get_metered=lambda:0)
            def get_setting_wireless(self):
                return Obj(props=Obj(mode=self.mode),
                           get_ssid=lambda:Obj(get_data=lambda:self.ssid.encode()))
        class AP:
            def __init__(self,ssid):self.ssid=ssid
            def get_last_seen(self):return 999
            def connection_valid(self,c):return c.ssid==self.ssid
            def get_path(self):return '/ap/'+self.ssid
            def get_strength(self):return 80
            def get_frequency(self):return 2412
            def get_bssid(self):return '02:00:00:00:00:01'
            def get_flags(self):return 1
            def get_wpa_flags(self):return 0
            def get_rsn_flags(self):return 256
            def get_max_bitrate(self):return 144000
        connections=[
            Connection('approved','Allowed'),
            Connection('disabled','NeverAuto',autoconnect=False),
            Connection('hotspot','PersonalAP',mode='ap'),
            Connection('ambiguous1','Shared'),
            Connection('ambiguous2','Shared')
        ]
        native=h.Native.__new__(h.Native)
        native.policy=POLICY
        native.identity=lambda ident:ident+'-hash'
        native.client=Obj(get_connections=lambda:connections,get_dbus_name_owner=lambda:':fixture.1')
        native.device=Obj(
            get_available_connections=lambda:connections,
            get_access_points=lambda:[AP(name) for name in
                   ('Allowed','NeverAuto','PersonalAP','Shared')])
        with patch.object(h,'clock',return_value=1000):
            peers=native.candidates(OLD,failover=True)
        self.assertEqual([c['uuid'] for c in peers],['approved'])

    def test_private_state_and_new_boot_forgets_old_session_journal(self):
        self.state.update(secret_free='metadata');self.store.save(self.state)
        self.assertEqual(self.store.path.stat().st_mode&0o777,0o600)
        self.state['boot']='old';self.store.save(self.state)
        self.assertNotIn('secret_free',self.store.load())


if __name__=='__main__':unittest.main()
