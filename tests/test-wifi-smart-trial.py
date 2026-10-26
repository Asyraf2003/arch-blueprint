#!/usr/bin/env python3
"""Safe native-trial decisions; no actual network/service access."""
import importlib.util
from pathlib import Path
import sys
from types import SimpleNamespace as Obj
import unittest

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


if __name__=='__main__':unittest.main()
