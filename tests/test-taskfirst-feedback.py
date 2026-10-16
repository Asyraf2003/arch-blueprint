#!/usr/bin/env python3
"""Counterexamples and bypass contracts for experimental feedback, no network."""
import importlib.util
import math
from pathlib import Path
import sys
import unittest

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('feedback',ROOT/'desired/host/zenbook/taskfirst/feedback.py')
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)


class FeedbackTests(unittest.TestCase):
    def test_busy_start_causal_probe_learns_lower_baseline(self):
        f=m.Feedback()
        self.assertEqual(f.sample(.5,200,20),(None,None))
        self.assertEqual(f.sample(1,200,20),(12,None))
        for t,rtt in ((1.5,150),(2,40),(2.5,5),(3,3)):
            f.sample(t,rtt,12)
        self.assertEqual(f.phase,'TRACK')
        self.assertLessEqual(f.baseline,5)
        self.assertIsNotNone(f.rates[0])

    def test_no_improvement_never_keeps_arbitrary_cap(self):
        f=m.Feedback()
        for t in (.5,1,2,3,4,5,6,7):f.sample(t,200,20)
        self.assertEqual(f.rates,(None,None))
        self.assertIn('probe did not help',f.reason)
        for t in (8,10,30,60):
            self.assertEqual(f.sample(t,200,20),(None,None))

    def test_initial_low_delay_does_not_probe_or_cap(self):
        f=m.Feedback()
        for t in (.5,1,2,3,4):self.assertEqual(f.sample(t,3,20),(None,None))
        self.assertEqual(f.baseline,3)

    def test_lost_measurement_releases_calibration_and_tracking(self):
        for track in (False,True):
            f=m.Feedback();f.sample(.5,200,20);f.sample(1,200,20)
            if track:
                for t in (1.5,2,2.5,3):f.sample(t,3,12)
                self.assertEqual(f.phase,'TRACK')
            self.assertEqual(f.sample(4,None,20),(None,None))
            self.assertIsNone(f.baseline)
            self.assertIn('UNAVAILABLE',f.reason)

    def test_sustained_idle_releases_probe_without_learning_congested_gap(self):
        f=m.Feedback();f.sample(.5,200,20);f.sample(1,200,20)
        self.assertNotEqual(f.sample(1.5,140,.02),(None,None))
        self.assertIsNone(f.baseline)
        self.assertEqual(f.sample(4.5,40,.02),(None,None))
        self.assertEqual(f.reason,'IDLE; bypass')

    def test_idle_releases_previous_cap_and_uses_idle_baseline(self):
        f=m.Feedback();f.sample(.5,200,20);f.sample(1,200,20)
        for t in (1.5,2,2.5,3):f.sample(t,3,12)
        for t in (4,5,6,7):f.sample(t,3,.02)
        self.assertEqual(f.rates,(None,None))
        self.assertEqual(f.baseline,3)

    def test_common_clock_reset_directions_have_no_static_profile(self):
        for rx,tx,expected in ((20,0,(12,None)),(0,20,(None,12)),(20,10,(12,6))):
            f=m.Feedback();f.sample(.5,100,rx,tx)
            self.assertEqual(f.sample(1,100,rx,tx),expected)
        f=m.Feedback();self.assertEqual(f.rates,(None,None));self.assertIsNone(f.baseline)

    def test_two_high_samples_reduce_and_low_samples_recover_upward(self):
        f=m.Feedback();f.sample(.5,2,.02);f.sample(1,30,20);f.sample(1.5,30,20)
        self.assertLess(f.rates[0],20)
        old=f.rates[0];f.sample(4,2,old)
        self.assertGreater(f.rates[0],old)

    def test_bad_input_and_clock_reversal_rejected(self):
        for args in ((1,float('nan'),20),(1,5,-1),(float('inf'),5,20)):
            with self.assertRaises(ValueError):m.Feedback().sample(*args)
        f=m.Feedback();f.sample(1,5,20)
        with self.assertRaises(ValueError):f.sample(.5,5,20)

    def test_increased_latency_unaffected_by_our_caps_bypasses(self):
        f=m.Feedback();f.sample(.5,3,.02)
        for t in (1,1.5,2,3,4,5,6,7,8):f.sample(t,200,20)
        self.assertEqual(f.rates,(None,None))
        self.assertIn('NO_RELIEF',f.reason)

    def test_native_low_cap_does_not_cancel_itself_as_idle(self):
        # Actual failure boundary: observed .76 => probe .456 < old .5 gate.
        for rx,tx in ((.76,0),(0,.76)):
            f=m.Feedback();f.sample(.5,120,rx,tx);f.sample(1,120,rx,tx)
            loads=(.456,0) if rx else (0,.456)
            self.assertTrue(f.load_active(*loads))
            for t,rtt in ((1.5,90),(2,30),(2.5,8),(3,4)):
                f.sample(t,rtt,*loads)
            self.assertEqual(f.phase,'TRACK')
            self.assertLessEqual(f.baseline,8)
            self.assertNotEqual(f.rates,(None,None))
            f.sample(4,50,*loads);f.sample(4.5,50,*loads)
            self.assertNotEqual(f.rates,(None,None))
            self.assertEqual(f.reason,'REDUCE_DELAY')

    def test_bursty_probe_gaps_do_not_reset_or_claim_dirty_baseline(self):
        f=m.Feedback();f.sample(.5,200,20);f.sample(1,200,20)
        f.idle(1.5)
        self.assertEqual(f.phase,'CALIBRATE');self.assertIsNone(f.baseline)
        f.sample(2,80,12);f.idle(2.5)
        f.sample(3,5,12);f.sample(3.5,4,12)
        self.assertEqual(f.phase,'TRACK')
        self.assertEqual(f.rates,(12,None))

    def test_worker_idle_path_preserves_learned_baseline_for_next_burst(self):
        f=m.Feedback();f.sample(.5,3,20);f.sample(1,3,20)
        for t in (2,3,4,5):f.idle(t)
        self.assertEqual(f.baseline,3)
        f.sample(6,60,20);f.sample(6.5,60,20)
        self.assertNotEqual(f.rates,(None,None))
        self.assertEqual(f.reason,'REDUCE_DELAY')

    def test_idle_without_measurements_still_respects_probe_deadline(self):
        f=m.Feedback();f.sample(.5,200,20);f.sample(1,200,20)
        f.sample(6,200,12)
        self.assertEqual(f.idle(7),(None,None))
        self.assertIn('probe did not help',f.reason)


if __name__=='__main__':unittest.main()
