#!/usr/bin/env python3
"""Offline V2 trust, performance, history and adaptive lifecycle proofs."""
import copy
import importlib.machinery
import importlib.util
import json
import os
import socket
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace as Obj
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('smart_fixtures',str(ROOT/'tests/test-wifi-smart.py'))
spec=importlib.util.spec_from_loader(loader.name,loader)
fixtures=importlib.util.module_from_spec(spec);loader.exec_module(fixtures)
h=fixtures.h
POLICY=fixtures.POLICY
OLD,NEW=fixtures.OLD,fixtures.NEW


class Connection:
    def __init__(self,uuid,ssid,key='wpa-psk',auto=True,mode='infrastructure',eap=None):
        self.uuid,self.ssid,self.key,self.auto,self.mode,self.eap=uuid,ssid,key,auto,mode,eap
        self.protocols=[]
    def get_uuid(self):return self.uuid
    def get_setting_connection(self):return Obj(props=Obj(autoconnect=self.auto),get_metered=lambda:0)
    def get_setting_wireless(self):
        return Obj(props=Obj(mode=self.mode),get_ssid=lambda:Obj(get_data=lambda:self.ssid.encode()))
    def get_setting_wireless_security(self):
        return Obj(get_key_mgmt=lambda:self.key,get_num_protos=lambda:len(self.protocols),
                   get_proto=lambda i:self.protocols[i]) if self.key else None
    def get_setting_802_1x(self):return self.eap


class AP:
    def __init__(self,ssid,key='wpa-psk',bssid='02:00:00:00:00:02'):
        self.ssid,self.key,self.bssid=ssid,key,bssid
        self.rsn=256 if key else 0
    def connection_valid(self,c):return c.ssid==self.ssid and c.key==self.key
    def get_last_seen(self):return 999
    def get_path(self):return '/ap/'+self.ssid+'/'+str(self.key)
    def get_strength(self):return 70
    def get_frequency(self):return 5180
    def get_bssid(self):return self.bssid
    def get_flags(self):return 1 if self.key else 0
    def get_wpa_flags(self):return 0
    def get_rsn_flags(self):return self.rsn
    def get_max_bitrate(self):return 300000


def native_fixture(connections,aps,policy=None):
    native=h.Native.__new__(h.Native)
    native.policy=copy.deepcopy(policy or POLICY)
    native.client=Obj(get_connections=lambda:connections,get_dbus_name_owner=lambda:':fixture.1')
    native.device=Obj(get_available_connections=lambda:connections,get_access_points=lambda:aps)
    native.identity=lambda uuid:uuid+'-hash'
    return native


class V2(unittest.TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory(prefix='wifi-v2-fixture-');self.addCleanup(tmp.cleanup)
        env=patch.dict(os.environ,{'XDG_STATE_HOME':tmp.name,'XDG_RUNTIME_DIR':tmp.name})
        env.start();self.addCleanup(env.stop)
        self.store=h.Store();self.state=self.store.load();self.n=fixtures.Native()
        self.state.update(observed_uuid='old',observed_active_path='/old/1',settle_until=0,
                          validation=dict(key=h.evidence_key(OLD)+'|/old/1',at=1000,status='full'))
        for item in (patch.object(h,'clock',return_value=1000),patch.object(h.time,'time',return_value=1000000)):
            item.start();self.addCleanup(item.stop)

    def record(self,ap,down,up):h.record_throughput(self.state,ap,down,up,POLICY)

    def choose(self,current=OLD,peers=None,healthy=True):
        peers=[NEW] if peers is None else peers
        self.assertIsNone(h.choose(current,peers,self.state,1000,1000000,POLICY,healthy))
        return h.choose(current,peers,self.state,1120,1120000,POLICY,healthy)

    def tick(self):h.tick(self.n,self.store,self.state,POLICY)

    def native_recovery_guard(self):
        self.n.pump=lambda:None
        self.n.client=Obj(wireless_get_enabled=lambda:True)
        self.n.NM=Obj(DeviceStateReason=Obj(USER_REQUESTED='user'))
        self.n.device=Obj(get_active_connection=lambda:
                          Obj(get_uuid=self.n.connection_uuid,get_path=lambda:self.n.link['active_path'])
                          if self.n.link else None,get_state_reason=lambda:'none')
        self.n.can_recover=lambda journal:h.Native.can_recover(self.n,journal)

    def test_faster_observed_wan_beats_stronger_signal(self):
        peer={**NEW,'signal':45,'frequency':2412}
        self.record(OLD,15,5);self.record(peer,100,30)
        self.assertEqual(self.choose(peers=[peer])['uuid'],'new')

    def test_upload_performance_matters_after_download(self):
        self.record(OLD,50,1);self.record(NEW,50,30)
        self.assertEqual(self.choose()['uuid'],'new')
        self.assertGreater(POLICY['performance']['download_weight'],.5)

    def test_fast_phy_never_overrides_known_slow_internet(self):
        peer={**NEW,'advertised_link_mbps':9600,'signal':100}
        self.record(OLD,100,40);self.record(peer,2,1)
        self.assertIsNone(self.choose(peers=[peer]))

    def test_unmeasured_phy_cannot_displace_measured_healthy_network(self):
        self.record(OLD,10,5)
        self.assertIsNone(self.choose(peers=[{**NEW,'advertised_link_mbps':9600}]))

    def test_link_estimate_is_labelled_and_never_stored_as_wan(self):
        metric=h.performance({**NEW,'advertised_link_mbps':1200},self.state,POLICY)
        self.assertEqual(metric['source'],'link_estimate')
        self.assertLess(metric['estimated_link_mbps'],1200)
        self.assertFalse(self.state.get('history'))

    def test_link_capacity_precedes_signal_without_wan_history(self):
        current={**OLD,'advertised_link_mbps':144}
        peer={**NEW,'advertised_link_mbps':1200,'signal':45}
        self.assertEqual(self.choose(current,[peer])['uuid'],'new')

    def test_history_expires_and_future_timestamps_are_ignored(self):
        self.record(NEW,100,30)
        entry=self.state['history'][h.evidence_key(NEW)]
        entry['internet']['at']=1
        self.assertEqual(h.performance(NEW,self.state,POLICY)['source'],'link_estimate')
        entry['internet']['at']=1000001
        self.assertEqual(h.performance(NEW,self.state,POLICY)['source'],'link_estimate')

    def test_profile_bssid_and_security_isolate_wan_evidence(self):
        self.record(NEW,100,30)
        for change in ({'profile_hash':'edited'},{'security':'open|0|0|0'},
                       {'bssid':'02:00:00:00:00:03'},{'uuid':'different'}):
            with self.subTest(change=change):
                self.assertEqual(h.performance({**NEW,**change},self.state,POLICY)['source'],'link_estimate')

    def test_history_ewma_and_private_bounded_storage(self):
        self.record(NEW,100,20);self.record(NEW,50,10)
        item=self.state['history'][h.evidence_key(NEW)]['internet']
        self.assertEqual((item['download_mbps'],item['upload_mbps']),(75,15))
        policy=copy.deepcopy(POLICY);policy['performance']['max_history_entries']=2
        for index in range(4):
            h.record_throughput(self.state,{**NEW,'uuid':str(index)},10,5,policy)
        self.assertEqual(len(self.state['history']),2)
        self.store.save(self.state)
        self.assertEqual(self.store.path.stat().st_mode&0o777,0o600)
        self.assertNotIn('ssid',self.store.path.read_text())

    def test_bad_measurements_are_rejected_without_writing_history(self):
        for value in (float('nan'),float('inf'),0,-1,100001):
            with self.subTest(value=value),self.assertRaises(h.Unavailable):self.record(NEW,value,10)
        self.assertFalse(self.state.get('history'))

    def test_reboot_keeps_history_but_discards_radio_and_transaction_state(self):
        self.record(NEW,100,30)
        self.state.update(boot='previous-boot',radio={'old':{}},handover={'phase':'ACTIVATING'},candidate={'count':2})
        self.store.save(self.state);loaded=self.store.load()
        self.assertEqual(loaded['history'],self.state['history'])
        self.assertFalse({'radio','handover','candidate'}&loaded.keys())

    def test_connection_reliability_penalizes_repeated_failures(self):
        other={**NEW,'uuid':'reliable'}
        self.record(OLD,10,5);self.record(NEW,100,40);self.record(other,80,30)
        for _ in range(12):h.record_result(self.state,NEW,False,POLICY)
        self.assertEqual(self.choose(peers=[NEW,other])['uuid'],'reliable')

    def test_signal_stability_penalizes_volatile_candidate(self):
        other={**NEW,'uuid':'stable'}
        self.record(OLD,10,5);self.record(NEW,100,40);self.record(other,90,35)
        h.observe_radio(self.state,[{**NEW,'signal':100},other],1000000,POLICY)
        h.observe_radio(self.state,[{**NEW,'signal':35},other],1120000,POLICY)
        radio=copy.deepcopy(self.state['radio'])
        h.observe_radio(self.state,[NEW],1120000,POLICY)
        self.assertEqual(self.state['radio'],radio)
        self.assertEqual(self.choose(peers=[NEW,other])['uuid'],'stable')

    def test_untrusted_candidates_never_enter_performance_ranking(self):
        for trusted in (False,None):
            peer={**NEW,'trusted':trusted,'advertised_link_mbps':9600}
            self.record(peer,10000,10000)
            self.assertIsNone(self.choose(peers=[peer],healthy=False))

    def test_confirmation_is_specific_to_bssid_and_security(self):
        for changed in ({'bssid':'02:00:00:00:00:03'},{'security':'sae|1|0|1024'},
                        {'profile_hash':'changed-profile'}):
            self.state.pop('candidate',None)
            self.assertIsNone(h.choose(OLD,[NEW],self.state,1000,1000000,POLICY))
            self.assertIsNone(h.choose(OLD,[{**NEW,**changed}],self.state,1120,1120000,POLICY))
            self.assertEqual(self.state['candidate']['count'],1)

    def test_old_confirmation_cannot_resume_after_a_long_gap(self):
        self.assertIsNone(h.choose(OLD,[NEW],self.state,1000,1000000,POLICY))
        self.assertIsNone(h.choose(OLD,[NEW],self.state,2000,2000000,POLICY))
        self.assertEqual(self.state['candidate']['count'],1)

    def test_legacy_profile_backoff_still_gates_v2_candidates(self):
        self.state['failed']={'new':950}
        self.assertIsNone(self.choose(healthy=False))

    def test_candidate_trust_is_rechecked_before_hotspot_pause(self):
        with patch.object(self.n,'target_valid',return_value=False):
            with self.assertRaisesRegex(h.Unavailable,'trust/security'):
                h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        self.assertEqual(self.n.hs.events,[])
        self.assertEqual(self.n.calls,[])

    def test_security_change_after_pause_rolls_back_without_activating_target(self):
        with patch.object(self.n,'target_valid',side_effect=[True,True,False]):
            self.assertFalse(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertNotIn(('activate','new'),self.n.calls)
        self.assertEqual(self.state['handover']['phase'],'RESTORED')
        self.assertIn('resume',self.n.hs.events)

    def test_security_change_during_hotspot_preflight_never_pauses_it(self):
        with patch.object(self.n,'target_valid',side_effect=[True,False]):
            self.assertFalse(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertNotIn('pause',self.n.hs.events)
        self.assertNotIn(('activate','new'),self.n.calls)

    def test_same_uuid_manual_takeover_during_validation_never_restores_over_it(self):
        for internet in (True,False):
            with self.subTest(internet=internet):
                self.n=fixtures.Native();self.native_recovery_guard()
                def takeover(uuid):
                    self.n.link['active_path']='/manual/new'
                    return internet
                with patch.object(self.n,'internet',side_effect=takeover):
                    with self.assertRaisesRegex(h.Unavailable,'ownership changed'):
                        h.handover(self.n,self.store,self.state,OLD,NEW,1000)
                self.assertNotIn(('activate','old'),self.n.calls)
                self.assertNotIn('resume',self.n.hs.events)
                self.assertEqual(self.n.link['active_path'],'/manual/new')
                self.assertEqual(self.state['handover']['phase'],'RECOVERY_REFUSED')

    def test_manual_reconnect_to_old_profile_after_pause_is_not_overwritten(self):
        self.native_recovery_guard()
        def takeover():
            self.n.hs.events.append('pause');self.n.link['active_path']='/manual/old'
        with patch.object(self.n.hs,'pause',side_effect=takeover):
            with self.assertRaisesRegex(h.Unavailable,'ownership changed'):
                h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        self.assertEqual(self.n.link['active_path'],'/manual/old')
        self.assertNotIn('resume',self.n.hs.events)
        self.assertEqual(self.n.calls,[])
        self.assertEqual(self.state['handover']['phase'],'RECOVERY_REFUSED')

    def test_manual_takeover_during_restoration_stops_before_hotspot_resume(self):
        self.native_recovery_guard()
        def internet(uuid):
            if uuid=='old':self.n.link['active_path']='/manual/old'
            return uuid=='old'
        with patch.object(self.n,'internet',side_effect=internet):
            with self.assertRaisesRegex(h.Unavailable,'RECOVERY_FAILED'):
                h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        self.assertEqual(self.n.link['active_path'],'/manual/old')
        self.assertNotIn('resume',self.n.hs.events)
        self.assertEqual(self.n.calls.count(('activate','old')),1)
        self.assertEqual(self.state['handover']['recovery_active_path'],'/old/restored')

    def test_manual_takeover_during_hotspot_resume_is_not_marked_verified(self):
        self.native_recovery_guard()
        def takeover():
            self.n.hs.events.append('resume');self.n.link['active_path']='/manual/new'
        with patch.object(self.n.hs,'resume',side_effect=takeover):
            with self.assertRaisesRegex(h.Unavailable,'ownership changed'):
                h.handover(self.n,self.store,self.state,OLD,NEW,1000)
        self.assertNotIn(('activate','old'),self.n.calls)
        self.assertEqual(self.state['handover']['phase'],'RECOVERY_REFUSED')

    def test_activation_and_restoration_paths_are_journalled_before_validation(self):
        self.native_recovery_guard()
        def internet(uuid):
            key='target_active_path' if uuid=='new' else 'recovery_active_path'
            self.assertEqual(self.store.load()['handover'][key],self.n.link['active_path'])
            return uuid=='old'
        with patch.object(self.n,'internet',side_effect=internet):
            self.assertFalse(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertEqual(self.state['handover']['phase'],'RESTORED')

    def test_cross_ssid_healthy_roaming_keeps_confirmation_and_cooldown(self):
        self.n.link['group']=None
        self.tick()
        self.assertNotIn(('activate','new'),self.n.calls)
        self.n.scan_time=1120000
        with patch.object(h,'clock',return_value=1120):self.tick()
        self.assertIn(('activate','new'),self.n.calls)
        self.n.calls.clear();self.tick()
        self.assertNotIn('scan',self.n.calls)
        self.assertFalse(any(isinstance(c,tuple) and c[0]=='activate' for c in self.n.calls))

    def test_healthy_evaluation_adapts_to_five_minutes(self):
        self.n.peers=[copy.deepcopy(OLD)]
        self.tick();self.n.calls.clear()
        with patch.object(h,'clock',return_value=1060):self.tick()
        self.assertEqual(self.n.calls,[])
        self.n.scan_time=1300000
        with patch.object(h,'clock',return_value=1300):self.tick()
        self.assertIn(('candidates',False),self.n.calls)

    def test_radio_degradation_bypasses_healthy_evaluation_delay(self):
        for change in ({'signal':55},{'link_rate_mbps':50}):
            self.n.calls.clear();self.n.link.update(OLD,link_rate_mbps=100)
            self.state['evaluation']=dict(next=2000,signal=75,healthy=True,link_rate_mbps=100)
            self.n.link.update(change)
            self.tick()
            self.assertIn(('candidates',False),self.n.calls)

    def test_reconnection_revalidates_and_settles_before_evaluation(self):
        self.n.link['active_path']='/old/reconnected'
        self.state['candidate']={'count':2}
        self.tick()
        self.assertEqual(self.n.calls,['refresh_connectivity'])
        self.assertNotIn('candidate',self.state)
        self.assertEqual(self.state['settle_until'],1120)

    def test_validation_expiry_detects_portal_before_any_scan(self):
        self.state['validation']['at']=0;self.state['candidate']={'count':2}
        def expire():
            self.n.calls.append('refresh_connectivity');self.n.good=False;self.n.portal_active=True
        with patch.object(self.n,'refresh_connectivity',side_effect=expire):self.tick()
        self.assertEqual(self.n.calls,['refresh_connectivity'])
        self.assertNotIn('candidate',self.state)

    def test_duplicate_outage_events_respect_degraded_interval(self):
        self.n.good=False;self.n.peers=[copy.deepcopy(OLD)]
        with patch.object(h.subprocess,'run'):
            self.tick();self.n.calls.clear()
            with patch.object(h,'clock',return_value=1010):self.tick()
        self.assertEqual(self.n.calls,[])

    def test_outage_confirmation_is_discarded_on_internet_recovery(self):
        self.state['validation']['status']='unknown'
        self.state['candidate']=dict(uuid='new',key=h.evidence_key(NEW),scan=880000,count=1,at=880)
        self.tick()
        self.assertIn('refresh_connectivity',self.n.calls)
        self.assertEqual(self.state['candidate']['count'],1)
        self.assertNotIn(('activate','new'),self.n.calls)

    def test_portal_lock_forces_revalidation_and_fresh_evaluation_after_login(self):
        self.state['evaluation']=dict(next=2000,signal=75,healthy=True)
        self.n.portal_active=True;self.n.good=False
        self.tick()
        self.n.portal_active=False;self.n.good=True
        self.tick()
        self.assertIn('refresh_connectivity',self.n.calls)
        self.assertIn(('candidates',False),self.n.calls)

    def test_ineligible_current_profile_never_causes_a_handover(self):
        self.n.link['trusted']=False
        self.tick()
        self.assertEqual(self.n.calls,[])

    def test_record_command_requires_verified_unchanged_trusted_wifi(self):
        with patch.object(h,'Native',return_value=self.n),patch.object(h,'Store',return_value=self.store):
            h.run(['record-throughput','80','20'])
            self.assertEqual(h.performance(OLD,self.store.load(),POLICY)['source'],'observed_internet')
            self.n.good=False
            with self.assertRaisesRegex(h.Unavailable,'not validated'):h.run(['record-throughput','90','30'])
            self.n.link['trusted']=False
            with self.assertRaisesRegex(h.Unavailable,'trusted active'):h.run(['record-throughput','90','30'])

    def test_v1_policy_retains_group_only_healthy_selection(self):
        policy={**POLICY,'version':1}
        self.n.policy=policy;self.n.link['group']=None
        h.tick(self.n,self.store,self.state,policy)
        self.assertEqual(self.n.calls,[])
        peer={**NEW,'trusted':False}
        self.assertIsNone(h.choose(OLD,[peer],self.state,1000,1000000,policy))
        self.assertEqual(h.choose(OLD,[peer],self.state,1120,1120000,policy)['uuid'],'new')

    def test_known_metered_candidate_is_outage_fallback_only(self):
        peer={**NEW,'metered':True}
        self.assertIsNone(self.choose(peers=[peer]))
        self.assertEqual(self.choose(peers=[peer],healthy=False)['uuid'],'new')

    def test_explicit_policy_can_allow_metered_healthy_selection_or_forbid_fallback(self):
        peer={**NEW,'metered':True};policy=copy.deepcopy(POLICY)
        policy['cost']['allow_metered_healthy']=True
        self.assertIsNone(h.choose(OLD,[peer],self.state,1000,1000000,policy))
        self.assertEqual(h.choose(OLD,[peer],self.state,1120,1120000,policy)['uuid'],'new')
        policy['cost']['allow_metered_failover']=False;self.state.pop('candidate',None)
        self.assertIsNone(h.choose(OLD,[peer],self.state,1200,1200000,policy,False))

    def test_learned_metering_expires_and_is_isolated_per_ap_and_profile(self):
        h.record_result(self.state,{**NEW,'metered':True},True,POLICY)
        self.assertFalse(h.cost_eligible(NEW,self.state,POLICY,True))
        self.assertTrue(h.cost_eligible({**NEW,'metered':False},self.state,POLICY,True))
        for change in ({'bssid':'different'},{'profile_hash':'edited'},{'security':'different'}):
            self.assertTrue(h.cost_eligible({**NEW,**change},self.state,POLICY,True))
        item=self.state['history'][h.evidence_key(NEW)]
        for at in (1,1000001):
            item['metered_at']=at
            self.assertTrue(h.cost_eligible(NEW,self.state,POLICY,True))

    def test_newly_discovered_metered_target_restores_healthy_network(self):
        self.native_recovery_guard();original=self.n.activate
        def activate(*args):
            original(*args)
            if args[0]=='new':self.n.link['metered']=True
        with patch.object(self.n,'activate',side_effect=activate):
            self.assertFalse(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertEqual(self.n.connection_uuid(),'old')
        self.assertNotIn(('internet','new'),self.n.calls)
        self.assertFalse(h.cost_eligible(NEW,self.state,POLICY,True))

    def test_metered_target_can_restore_connectivity_during_outage(self):
        self.n.good=False
        self.assertTrue(h.handover(self.n,self.store,self.state,OLD,{**NEW,'metered':True},1000))
        self.assertEqual(self.n.connection_uuid(),'new')

    def test_metering_discovered_during_validation_also_restores_healthy_network(self):
        self.native_recovery_guard();original=self.n.internet
        def internet(uuid):
            if uuid=='new':self.n.link['metered']=True
            return original(uuid)
        with patch.object(self.n,'internet',side_effect=internet):
            self.assertFalse(h.handover(self.n,self.store,self.state,OLD,NEW,1000))
        self.assertEqual(self.n.connection_uuid(),'old')
        self.assertFalse(h.cost_eligible(NEW,self.state,POLICY,True))

    def test_activity_uses_packet_rate_without_creating_throughput_history(self):
        state={}
        self.assertFalse(h.traffic_busy(state,OLD,(100,200),1000,POLICY))
        self.assertTrue(h.traffic_busy(state,OLD,(1060,200),1060,POLICY))
        self.assertTrue(h.traffic_busy(state,OLD,(1060,200),1061,POLICY))
        self.assertEqual(state['activity']['at'],1060)
        self.assertFalse(h.traffic_busy(state,OLD,(1060,200),1120,POLICY))
        self.assertNotIn('history',state)

    def test_activity_resets_on_counter_reset_reconnect_stale_or_missing_sample(self):
        for current,counts,now in ((OLD,(0,0),1120),({**OLD,'active_path':'/manual'},(9000,0),1120),
                                   (OLD,(9000,0),2000),(OLD,None,1120)):
            state={}
            h.traffic_busy(state,OLD,(100,0),1000,POLICY)
            h.traffic_busy(state,OLD,(1060,0),1060,POLICY)
            self.assertFalse(h.traffic_busy(state,current,counts,now,POLICY))

    def test_busy_healthy_network_revalidates_but_does_not_scan_or_switch(self):
        self.state['activity']=dict(key=h.evidence_key(OLD)+'|/old/1',at=940,rx=0,tx=0)
        self.state['candidate']={'count':2};self.state['validation']['at']=0
        self.n.traffic=lambda:(1200,0)
        self.tick()
        self.assertEqual(self.n.calls,['refresh_connectivity'])
        self.assertNotIn('candidate',self.state)

    def test_busy_outage_still_evaluates_saved_fallbacks(self):
        self.state['activity']=dict(key=h.evidence_key(OLD)+'|/old/1',at=940,rx=0,tx=0)
        self.n.traffic=lambda:(1200,0);self.n.good=False
        self.tick()
        self.assertIn(('candidates',True),self.n.calls)

    def test_idle_after_busy_requires_fresh_confirmation_before_handover(self):
        self.state['activity']=dict(key=h.evidence_key(OLD)+'|/old/1',at=940,rx=0,tx=0)
        self.state['candidate']={'count':2};self.n.traffic=lambda:(1200,0)
        self.tick()
        with patch.object(h,'clock',return_value=1060):self.tick()
        self.assertEqual(self.state['candidate']['count'],1)
        self.assertNotIn(('activate','new'),self.n.calls)
        self.n.scan_time=1120000
        with patch.object(h,'clock',return_value=1120):self.tick()
        self.assertIn(('activate','new'),self.n.calls)

    def test_native_roam_to_another_bssid_resets_previous_source_confirmation(self):
        self.state['candidate']=dict(uuid='new',key=h.evidence_key(NEW),scan=880000,count=1,at=880)
        self.n.link['bssid']='02:00:00:00:00:99'
        self.tick()
        self.assertEqual(self.state['candidate']['count'],1)
        self.assertNotIn(('activate','new'),self.n.calls)

    def test_unavailable_checker_never_causes_scans_or_outage_failover(self):
        self.n.validation_available=lambda:False
        self.state['candidate']={'count':2}
        self.tick()
        self.assertEqual(self.n.calls,[])
        self.assertNotIn('candidate',self.state)

    def test_shadow_confirms_real_policy_without_activating_or_pausing_hotspot(self):
        h.tick(self.n,self.store,self.state,POLICY,shadow=True)
        self.assertEqual(self.state['shadow_evaluation']['decision'],'confirming')
        self.n.scan_time=1120000
        with patch.object(h,'clock',return_value=1120):h.tick(self.n,self.store,self.state,POLICY,shadow=True)
        self.assertEqual(self.state['shadow_evaluation']['decision'],'would_switch')
        self.assertEqual(self.n.connection_uuid(),'old')
        self.assertEqual(self.n.hs.events,[])
        self.assertFalse(any(isinstance(call,tuple) and call[0]=='activate' for call in self.n.calls))
        self.assertNotIn('handover',self.state)

    def test_shadow_outage_does_not_send_operator_notifications(self):
        self.n.good=False;self.n.peers=[copy.deepcopy(OLD)]
        with patch.object(h,'notify_no_internet') as notify:
            h.tick(self.n,self.store,self.state,POLICY,shadow=True)
        notify.assert_not_called()


class DualStack(unittest.TestCase):
    def test_either_family_full_prevents_false_portal_or_outage(self):
        n=h.Native.__new__(h.Native)
        n.client=Obj(connectivity_check_get_available=lambda:True,connectivity_check_get_enabled=lambda:True)
        n.NM=Obj(ConnectivityState=Obj(FULL=4,PORTAL=2))
        for ipv4 in (0,2,4):
            for ipv6 in (0,2,4):
                with self.subTest(ipv4=ipv4,ipv6=ipv6):
                    n.device=Obj(get_connectivity=lambda family:ipv4 if family==socket.AF_INET else ipv6)
                    self.assertEqual(n.healthy(),4 in (ipv4,ipv6))
                    self.assertEqual(n.portal(),4 not in (ipv4,ipv6) and 2 in (ipv4,ipv6))

    def test_native_metering_maps_guesses_without_inventing_unknown_cost(self):
        self.assertEqual([h.Native.metered(value) for value in range(5)],[None,True,False,True,False])

    def test_disabled_checker_cannot_turn_cached_state_into_verified_internet(self):
        n=h.Native.__new__(h.Native)
        n.client=Obj(connectivity_check_get_available=lambda:True,connectivity_check_get_enabled=lambda:False)
        self.assertEqual(n.connectivity(),'unknown')


class Trust(unittest.TestCase):
    def setUp(self):
        self.connections=[Connection('first','First'),Connection('second','Second')]
        self.aps=[AP('First'),AP('Second')]
        self.native=native_fixture(self.connections,self.aps)
        timer=patch.object(h,'clock',return_value=1000);timer.start();self.addCleanup(timer.stop)

    def test_healthy_candidates_include_saved_profiles_across_ssids(self):
        peers=self.native.candidates({**OLD,'group':None})
        self.assertEqual({p['uuid'] for p in peers},{'first','second'})
        self.assertTrue(all(p['trusted'] for p in peers))
        self.assertEqual(peers[0]['advertised_link_mbps'],300)

    def test_identical_ssid_security_modes_are_matched_per_bssid(self):
        self.connections[:]=[Connection('secure','Shared'),Connection('open','Shared',key=None)]
        self.aps[:]=[AP('Shared'),AP('Shared',key=None,bssid='02:00:00:00:00:03')]
        peers=self.native.candidates(OLD)
        self.assertEqual([p['uuid'] for p in peers],['secure'])

    def test_saved_open_and_owe_require_explicit_ssid_and_bssid_approval(self):
        for key in (None,'owe'):
            c=Connection('open','Public',key=key);ap=AP('Public',key=key)
            self.assertFalse(self.native.trusted(c,ap))
            self.native.policy['trust']['open_bssids']=[{'ssid':'Public','bssid':ap.bssid}]
            self.assertTrue(self.native.trusted(c,ap))
            ap.bssid='02:00:00:00:00:04'
            self.assertFalse(self.native.trusted(c,ap))
            self.native.policy['trust']['open_bssids']=[]

    def test_disabled_ap_mode_unsaved_blocked_and_legacy_security_are_excluded(self):
        self.connections[:]=[Connection('disabled','Disabled',auto=False),Connection('ap','AP',mode='ap'),
                             Connection('blocked','Blocked'),Connection('wep','WEP',key='none'),Connection('wpa','WPA')]
        self.aps[:]=[AP(c.ssid,c.key) for c in self.connections]+[AP('Unsaved')]
        self.aps[-2].rsn=0
        self.native.policy['trust']['blocked_ssids']=['Blocked']
        self.assertEqual(self.native.candidates(OLD),[])

    def test_enterprise_requires_ca_and_server_identity_validation(self):
        c=Connection('enterprise','Work',key='wpa-eap');ap=AP('Work',key='wpa-eap')
        self.assertFalse(self.native.trusted(c,ap))
        ca,domain=False,None
        c.eap=Obj(get_property=lambda _:ca,get_system_ca_certs=lambda:False,get_ca_path=lambda:None,
                  get_domain_suffix_match=lambda:domain,get_domain_match=lambda:None,
                  get_num_eap_methods=lambda:1,get_eap_method=lambda _:'peap')
        self.assertFalse(self.native.trusted(c,ap))
        ca=True
        self.assertFalse(self.native.trusted(c,ap))
        domain='example.test'
        self.assertTrue(self.native.trusted(c,ap))

    def test_wpa1_only_profile_is_excluded_even_when_ap_also_advertises_rsn(self):
        self.connections[0].protocols=['wpa']
        self.assertFalse(self.native.trusted(self.connections[0],self.aps[0]))
        self.connections[0].protocols=['rsn']
        self.assertTrue(self.native.trusted(self.connections[0],self.aps[0]))

    def test_ca_fields_do_not_make_a_non_tls_enterprise_method_trusted(self):
        c=Connection('enterprise','Work',key='wpa-eap');ap=AP('Work',key='wpa-eap')
        c.eap=Obj(get_property=lambda _:True,get_system_ca_certs=lambda:True,get_ca_path=lambda:None,
                  get_domain_suffix_match=lambda:'example.test',get_domain_match=lambda:None,
                  get_num_eap_methods=lambda:1,get_eap_method=lambda _:'md5')
        self.assertFalse(self.native.trusted(c,ap))

    def test_ambiguous_compatible_profiles_are_excluded_per_ap(self):
        self.connections.append(Connection('duplicate','First'))
        self.assertEqual([p['uuid'] for p in self.native.candidates(OLD)],['second'])

    def test_target_recheck_detects_ap_security_and_profile_changes(self):
        target=self.native.candidates(OLD)[0]
        self.assertTrue(self.native.target_valid(target))
        self.aps[0].rsn=0
        self.assertFalse(self.native.target_valid(target))
        self.aps[0].rsn=256
        self.native.identity=lambda _: 'edited'
        self.assertFalse(self.native.target_valid(target))

    def test_current_ownership_includes_activation_bssid_security_and_profile(self):
        for field in ('active_path','bssid','security','profile_hash'):
            with self.subTest(field=field):
                self.native.current=lambda:{**OLD,field:'changed'}
                self.assertFalse(self.native.same(OLD))

    def test_profile_hash_never_requests_secrets_and_ignores_nm_bookkeeping(self):
        flags=object();seen=[];timestamp=1
        def serialize(value):
            seen.append(value)
            return Obj(unpack=lambda:{'connection':{'timestamp':timestamp,'id':'native'},
                                      '802-11-wireless':{'seen-bssids':[str(timestamp)],'ssid':[65]}})
        c=Obj(get_uuid=lambda:'one',to_dbus=serialize)
        n=h.Native.__new__(h.Native)
        n.NM=Obj(ConnectionSerializationFlags=Obj(NO_SECRETS=flags))
        n.client=Obj(get_connections=lambda:[c])
        first=n.identity('one');timestamp=2
        self.assertEqual(first,n.identity('one'))
        self.assertEqual(seen,[flags,flags])


class ActivationOwnership(unittest.TestCase):
    """Exercise native activation identities without a D-Bus client or radio."""
    def setUp(self):
        self.native=native_fixture([Connection('new','New')],[AP('New')])
        self.native.pump=lambda:None
        self.radio=True;self.reason='none';self.request_state='activating'
        self.old=Obj(get_uuid=lambda:'old',get_path=lambda:'/old/1')
        self.request=Obj(get_uuid=lambda:'new',get_path=lambda:'/new/2',
                         get_state=lambda:self.request_state)
        self.active=self.old
        self.native.client.wireless_get_enabled=lambda:self.radio
        self.native.device.get_active_connection=lambda:self.active
        self.native.device.get_state_reason=lambda:self.reason
        self.native.NM=Obj(ActiveConnectionState=Obj(ACTIVATED='activated',
                          DEACTIVATING='deactivating',DEACTIVATED='deactivated'),
                          DeviceStateReason=Obj(USER_REQUESTED='user'))
        self.journal=dict(old_uuid='old',old_hash='old-hash',old_active_path='/old/1',
                          target_uuid='new',target_hash='new-hash',target_active_path='/new/2')
        timer=patch.object(h,'clock',return_value=1000);timer.start();self.addCleanup(timer.stop)

    def test_recovery_refuses_same_profile_manual_reactivation(self):
        for uuid in ('old','new'):
            with self.subTest(uuid=uuid):
                self.active=Obj(get_uuid=lambda:uuid,get_path=lambda:'/manual/reconnected')
                self.assertFalse(self.native.can_recover(self.journal))

    def test_recovery_requires_known_target_activation_and_unchanged_profiles(self):
        self.active=self.request
        self.assertTrue(self.native.can_recover(self.journal))
        self.journal.pop('target_active_path')
        self.assertFalse(self.native.can_recover(self.journal))
        self.journal['target_active_path']='/new/2'
        self.native.identity=lambda uuid:'edited' if uuid=='new' else 'old-hash'
        self.assertFalse(self.native.can_recover(self.journal))

    def test_recovery_retains_radio_and_explicit_disconnect_guards(self):
        self.assertTrue(self.native.can_recover(self.journal))
        self.radio=False
        self.assertFalse(self.native.can_recover(self.journal))
        self.radio=True;self.active=None;self.reason='user'
        self.assertFalse(self.native.can_recover(self.journal))

    def test_missing_recovery_profile_refuses_without_an_activation(self):
        def missing(_):raise h.Unavailable('saved profile disappeared')
        self.native.identity=missing
        self.assertFalse(self.native.can_recover(self.journal))

    def test_native_activation_journals_request_then_waits_for_association(self):
        started=[]
        def complete(_):
            self.assertEqual(started,['/new/2'])
            self.active=self.request;self.request_state='activated'
        with patch.object(self.native,'wait',return_value=self.request,create=True) as request, \
             patch.object(h.time,'sleep',side_effect=complete) as sleep:
            path=self.native.activate('new',self.native.device.get_access_points()[0].bssid,started.append)
        self.assertEqual(path,'/new/2')
        self.assertEqual(sleep.call_count,1)
        self.assertEqual(request.call_args.args[1],'activate_connection_async')
        self.assertIs(request.call_args.args[2],self.native.client.get_connections()[0])
        self.assertIs(request.call_args.args[3],self.native.device)
        self.assertEqual(request.call_args.args[4],self.native.device.get_access_points()[0].get_path())

    def test_native_activation_rejects_manual_reconnect_even_with_requested_uuid(self):
        for state,uuid in (('activating','old'),('activated','new')):
            with self.subTest(state=state,uuid=uuid):
                self.active=self.old;self.request_state=state
                def start(*_):
                    self.active=Obj(get_uuid=lambda:uuid,get_path=lambda:'/manual/reconnected')
                    return self.request
                with patch.object(self.native,'wait',side_effect=start,create=True):
                    with self.assertRaisesRegex(h.Unavailable,'ownership'):
                        self.native.activate('new',self.native.device.get_access_points()[0].bssid,lambda _:None)

    def test_native_activation_waits_for_device_property_update(self):
        self.request_state='activated'
        with patch.object(self.native,'wait',return_value=self.request,create=True), \
             patch.object(h.time,'sleep',side_effect=lambda _:setattr(self,'active',self.request)) as sleep:
            self.assertEqual(self.native.activate('new',self.native.device.get_access_points()[0].bssid),'/new/2')
        self.assertEqual(sleep.call_count,1)

    def test_native_activation_failure_and_timeout_are_bounded(self):
        for state in ('deactivated','activating'):
            with self.subTest(state=state), \
                 patch.object(self.native,'wait',return_value=self.request,create=True), \
                 patch.object(h,'clock',side_effect=[1000,1026]), \
                 patch.object(h.time,'sleep') as sleep:
                self.request_state=state
                with self.assertRaises(h.Unavailable):
                    self.native.activate('new',self.native.device.get_access_points()[0].bssid,lambda _:None)
                sleep.assert_not_called()

    def test_missing_requested_ap_never_starts_an_unpinned_activation(self):
        with patch.object(self.native,'wait',create=True) as request:
            with self.assertRaises(h.Unavailable):
                self.native.activate('new','02:00:00:00:00:ff',lambda _:None)
        request.assert_not_called()


if __name__=='__main__':unittest.main()
