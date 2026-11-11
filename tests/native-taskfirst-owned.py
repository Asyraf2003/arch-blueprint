#!/usr/bin/env python3
"""Run only in a disposable network namespace: sudo unshare --net python -B ..."""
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
spec=importlib.util.spec_from_file_location('native',ROOT/'desired/host/zenbook/taskfirst/native.py')
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
if os.getuid()!=0 or os.stat('/proc/self/ns/net').st_ino==os.stat('/proc/1/ns/net').st_ino:
    raise SystemExit('UNAVAILABLE: explicit root in a disposable network namespace required')


class Ownership(unittest.TestCase):
    def setUp(self):
        temp=tempfile.TemporaryDirectory(prefix='taskfirst-owned-test.');self.addCleanup(temp.cleanup)
        self.state=Path(temp.name)/'state';self.owner=m.Owned(self.state)
        self.iface='bptest0'
        m.run('/usr/bin/ip','link','add',self.iface,'type','dummy')
        m.run('/usr/bin/ip','link','set',self.iface,'up')
        self.before=m.Owned.qdiscs(self.iface)

    def tearDown(self):
        # Tests exclusively own this entire disposable namespace and its links.
        if self.owner.record:
            ifb=self.owner.record['ifb']
            if m.Owned.link(ifb):m.run('/usr/bin/ip','link','del',ifb)
        if m.Owned.link(self.iface):m.run('/usr/bin/ip','link','del',self.iface)
        self.owner.close()

    def test_apply_rates_exact_restore(self):
        self.owner.start(self.iface);self.owner.rates(10,5)
        actual=self.owner.verify()
        self.assertEqual(actual['ifb_qdisc'][0]['options']['bandwidth'],1250000)
        self.assertEqual(next(x for x in actual['qdisc'] if x.get('root'))['options']['bandwidth'],625000)
        ifb=self.owner.record['ifb'];self.owner.cleanup();self.owner.cleanup()
        self.assertIsNone(m.Owned.link(ifb));self.assertEqual(m.Owned.qdiscs(self.iface),self.before)

    def test_measurement_failure_unlimits_before_cleanup(self):
        self.owner.start(self.iface);self.owner.rates(12,6)
        self.owner.rates(None,None)
        actual=self.owner.verify()
        self.assertEqual(actual['ifb_qdisc'][0]['options']['bandwidth'],'unlimited')
        self.assertEqual(next(x for x in actual['qdisc'] if x.get('root'))['options']['bandwidth'],'unlimited')
        self.owner.cleanup()

    def test_partial_rate_failure_restores_without_guessing(self):
        self.owner.start(self.iface);original=m.run
        def fail(*args):
            if 'change' in args and self.iface in args:raise m.Unavailable('injected second rate failure')
            return original(*args)
        with patch.object(m,'run',side_effect=fail):
            with self.assertRaises(m.Unavailable):self.owner.rates(9,4)
        self.owner.cleanup();self.assertEqual(m.Owned.qdiscs(self.iface),self.before)

    def test_reloaded_receipt_recovers_partial_rate(self):
        self.owner.start(self.iface);self.owner.rates(10,5)
        r=self.owner.record;r['pending']='rate_ifb_qdisc';self.owner.save()
        self.owner.close();self.owner=m.Owned(self.state)
        self.owner.cleanup();self.assertEqual(m.Owned.qdiscs(self.iface),self.before)

    def test_restart_recovers_completed_cleanup_command_before_receipt_readback(self):
        # Reassociation interrupted the real worker at this exact boundary:
        # native noqueue is restored, but the journal still says cleanup pending.
        self.owner.start(self.iface);original=m.run
        def interrupt(*args):
            value=original(*args)
            if args==('/usr/bin/tc','qdisc','del','dev',self.iface,'root'):
                raise m.Unavailable('simulated link transition after root deletion')
            return value
        with patch.object(m,'run',side_effect=interrupt):
            with self.assertRaises(m.Unavailable):self.owner.cleanup()
        ifb=self.owner.record['ifb'];self.owner.close();self.owner=m.Owned(self.state)
        self.owner.cleanup()
        self.assertFalse(self.owner.path.exists());self.assertIsNone(m.Owned.link(ifb))
        self.assertEqual(m.Owned.qdiscs(self.iface),self.before)

    def test_foreign_qdisc_before_apply_is_preserved(self):
        m.run('/usr/bin/tc','qdisc','add','dev',self.iface,'root','pfifo','limit','50')
        before=m.Owned.qdiscs(self.iface)
        with self.assertRaises(m.Unavailable):self.owner.start(self.iface)
        self.assertEqual(m.Owned.qdiscs(self.iface),before)
        self.assertFalse(self.owner.path.exists())

    def test_foreign_filter_takeover_refuses_cleanup(self):
        self.owner.start(self.iface)
        m.run('/usr/bin/tc','filter','add','dev',self.iface,'parent','ffff:','protocol','all','pref','11111','matchall','action','gact','pass')
        actual=self.owner.graph()
        with self.assertRaises(m.Unavailable):self.owner.cleanup()
        self.assertEqual(self.owner.graph(),actual)

    def test_namespace_receipt_mismatch_refused(self):
        self.owner.start(self.iface);self.owner.record['namespace']+=1;self.owner.save()
        before=self.owner.graph()
        with self.assertRaises(m.Unavailable):self.owner.cleanup()
        self.assertEqual(self.owner.graph(),before)

    def test_setup_kill_gap_is_unlimited_and_refuses_blind_recovery(self):
        original=m.run
        def fail(*args):
            out=original(*args)
            if 'qdisc' in args and 'add' in args and 'b010:' in args:
                raise m.Unavailable('injected death after native mutation, before receipt')
            return out
        with patch.object(m,'run',side_effect=fail):
            with self.assertRaises(m.Unavailable):self.owner.start(self.iface)
        root=next(x for x in m.Owned.qdiscs(self.iface) if x.get('root'))
        self.assertEqual(root['options']['bandwidth'],'unlimited')
        with self.assertRaises(m.Unavailable):self.owner.cleanup()


if __name__=='__main__':unittest.main()
