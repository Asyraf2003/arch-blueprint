#!/usr/bin/env python3
"""Safe native-trial decisions; no actual network/service access."""
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace as Obj
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('safe_trial',ROOT/'pilot/wifi-smart-trial.py')
p=importlib.util.module_from_spec(spec);spec.loader.exec_module(p)


class Trial(unittest.TestCase):
    def setUp(self):
        self.native=Obj(current=lambda:dict(uuid='active',trusted=True),healthy=lambda:True,
                        validation_available=lambda:True,portal=lambda:False,same=lambda _:True)
        self.state={};self.ticks=[];self.records=[]
        def tick(native,store,state,policy,shadow=False):
            self.assertTrue(shadow)
            self.ticks.append(True)
            state['shadow_evaluation']=dict(at=1000,healthy=True,decision='keep')
        self.helper=Obj(clock=lambda:1000,tick=tick)
        self.policy=dict(scan_max_age_seconds=90)

    def test_fresh_healthy_keep_can_qualify_normal_enablement(self):
        frames,safe=p.assess(self.native,self.helper,None,self.state,self.policy,0,self.records.append)
        self.assertTrue(safe);self.assertEqual(len(frames),1);self.assertEqual(len(self.ticks),1)

    def test_shadow_switch_proposal_never_qualifies_enablement(self):
        def tick(*args,**kwargs):self.state['shadow_evaluation']=dict(at=1000,healthy=True,decision='would_switch')
        self.helper.tick=tick
        _,safe=p.assess(self.native,self.helper,None,self.state,self.policy,0,self.records.append)
        self.assertFalse(safe)

    def test_stale_previous_keep_cannot_manufacture_new_success(self):
        self.state['shadow_evaluation']=dict(at=900,healthy=True,decision='keep')
        self.helper.tick=lambda *a,**k:None
        _,safe=p.assess(self.native,self.helper,None,self.state,self.policy,0,self.records.append)
        self.assertFalse(safe)

    def test_manual_connection_change_during_trial_refuses_enablement(self):
        calls=iter((True,False));self.native.same=lambda _:next(calls)
        _,safe=p.assess(self.native,self.helper,None,self.state,self.policy,0,self.records.append)
        self.assertFalse(safe)

    def test_untrusted_or_unvalidated_connection_cannot_begin_trial(self):
        self.native.validation_available=lambda:False
        with self.assertRaises(RuntimeError):p.assess(self.native,self.helper,None,self.state,self.policy,0,self.records.append)
        self.assertEqual(self.ticks,[])


class GuardedTrial(unittest.TestCase):
    """Exercise the operator-facing trial and its independent file recovery."""
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);self.events=[];self.active='original'
        self.bin=self.root/'bin';self.bin.mkdir()
        self.flag=self.bin/'disabled'
        self.policy=self.root/'policy.json';self.policy.write_text('{}')
        self.snapshot=self.root/'backup';self.snapshot.mkdir()
        self.output=self.root/'proof';self.output.mkdir()
        self.live={}
        self.native=Obj(current=lambda:dict(uuid=self.active,trusted=True),
                        healthy=lambda:True,validation_available=lambda:True,
                        backend_owner=lambda:':1.4',same=lambda old:old['uuid']==self.active,
                        connectivity=lambda:'full')
        class Store:
            def __init__(store,root=None):pass
            def lock(store):return contextlib.nullcontext()
            def load(store):return self.live.copy()
        self.helper=Obj(POLICY=self.policy,Native=lambda policy:self.native,Store=Store)
        def apply(hold=False):
            self.assertTrue(hold);self.events.append('apply-held');self.flag.touch()
            return self.snapshot
        def enable():
            self.events.append('enable');self.flag.unlink()
        def disable():
            self.events.append('disable');self.flag.touch()
        def verify():
            self.events.append('verify');self.assertTrue(self.flag.is_file())
        self.deployment=Obj(BIN=self.bin,verify=verify,enable=enable,disable=disable)
        self.upgrade=Obj(apply=apply,rollback=lambda backup:self.events.append('rollback'))
        self.modules={'trial_helper':self.helper,'trial_deployment':self.deployment,'trial_upgrade':self.upgrade}
        def assess(native,helper,store,state,policy,seconds,record):
            self.assertEqual(seconds,180)
            self.events.append('assess');record([]);return [],True
        self.assess=assess

    def run_trial(self,args=None):
        with patch.object(p,'module',side_effect=lambda name,path:self.modules[name]), \
             patch.object(p,'assess',side_effect=lambda *a:self.assess(*a)), \
             patch.object(p.tempfile,'mkdtemp',return_value=str(self.output)), \
             patch.object(p.os,'umask'),contextlib.redirect_stdout(io.StringIO()), \
             contextlib.redirect_stderr(io.StringIO()):
            result=p.main(args or ['--upgrade','--seconds','180','--enable-if-keep'])
        return result,json.loads((self.output/'proof.json').read_text())

    def test_verified_held_upgrade_enables_only_after_healthy_assessment(self):
        result,proof=self.run_trial()
        self.assertEqual(result,0);self.assertTrue(proof['enabled'])
        self.assertEqual(self.events,['apply-held','verify','assess','enable'])
        self.assertFalse(self.flag.exists());self.assertFalse(proof['forced_handover'])

    def test_nonqualifying_assessment_keeps_new_bundle_held(self):
        self.assess=lambda *a:([],False)
        result,proof=self.run_trial()
        self.assertEqual(result,0);self.assertFalse(proof['enabled'])
        self.assertTrue(self.flag.is_file());self.assertNotIn('enable',self.events)
        self.assertNotIn('rollback',self.events)

    def test_bundle_verification_failure_restores_previous_owned_files(self):
        self.deployment.verify=lambda:(_ for _ in ()).throw(RuntimeError('bundle mismatch'))
        result,proof=self.run_trial()
        self.assertEqual(result,1);self.assertIn('bundle mismatch',proof['error'])
        self.assertEqual(self.events,['apply-held','rollback'])

    def test_manual_takeover_during_upgrade_never_reenables_previous_engine(self):
        apply=self.upgrade.apply
        def changed(hold=False):
            snapshot=apply(hold);self.active='manual';return snapshot
        self.upgrade.apply=changed
        result,proof=self.run_trial()
        self.assertEqual(result,1);self.assertFalse(proof['enabled'])
        self.assertTrue(self.flag.is_file());self.assertNotIn('rollback',self.events)
        self.assertNotIn('enable',self.events)

    def test_manual_takeover_during_enablement_is_held_without_bundle_reactivation(self):
        enable=self.deployment.enable
        def changed():enable();self.active='manual'
        self.deployment.enable=changed
        result,proof=self.run_trial()
        self.assertEqual(result,1);self.assertFalse(proof['enabled'])
        self.assertTrue(self.flag.is_file());self.assertEqual(self.events[-2:],['enable','disable'])
        self.assertNotIn('rollback',self.events)

    def test_manual_hold_change_during_observation_preserves_operator_choice(self):
        def changed(native,helper,store,state,policy,seconds,record):
            self.flag.write_text('operator hold');record([]);return [],True
        self.assess=changed
        result,proof=self.run_trial()
        self.assertEqual(result,1);self.assertIn('preserving operator choice',proof['error'])
        self.assertEqual(self.flag.read_text(),'operator hold')
        self.assertNotIn('enable',self.events);self.assertNotIn('rollback',self.events)

    def test_unfinished_handover_rejects_upgrade_and_enablement(self):
        self.live={'handover':{'phase':'ACTIVATING'}}
        result,proof=self.run_trial()
        self.assertEqual(result,1);self.assertIn('unfinished handover',proof['error'])
        self.assertEqual(self.events,[])

    def test_shadow_resume_requires_an_existing_hold(self):
        result,proof=self.run_trial(['--seconds','180','--enable-if-keep'])
        self.assertEqual(result,1);self.assertIn('already held',proof['error'])
        self.assertEqual(self.events,[])


if __name__=='__main__':unittest.main()
