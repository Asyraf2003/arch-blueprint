#!/usr/bin/env python3
"""Run the real worker loop with fake clock/counters/owner; no network I/O."""
import contextlib
import importlib.machinery
import io
from pathlib import Path
import sys
import subprocess
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/taskfirst'
sys.path.insert(0, str(HERE))
h = importlib.machinery.SourceFileLoader('taskfirst_worker_test', str(HERE / 'helper')).load_module()


class WorkerTests(unittest.TestCase):
    def run_worker(self, stop_at, idle_after=None, timeout_at=None):
        clock = [0.]
        ticks = [0., 0.]
        probe_calls = []
        writes = []
        cleanups = []
        load_cap = [None]

        class Owner:
            record = None
            def __init__(self, _): pass
            def start(self, _): self.record = {'fake': True}
            def verify(self): pass
            def rates(self, rx, tx):
                writes.append((clock[0], rx, tx)); load_cap[0] = rx
            def cleanup(self): cleanups.append(True); self.record = None
            def close(self): pass

        def sleep(seconds):
            clock[0] += seconds

        def counters(_):
            elapsed = clock[0] - ticks[0]
            load = .76 if load_cap[0] is None else load_cap[0]
            if idle_after is not None and clock[0] >= idle_after:
                load = 0
            ticks[1] += load * elapsed * 1e6 / 8
            ticks[0] = clock[0]
            if clock[0] >= stop_at:
                h.stopping = True
            return (int(ticks[1]), 0)

        native_rtt=h.rtt
        def ping(*args,**kw):
            self.assertEqual(args[0][0],'/usr/bin/ping')
            self.assertEqual(kw['timeout'],2)
            if len(probe_calls)==timeout_at:
                clock[0]+=2
                raise subprocess.TimeoutExpired(args[0],2)
            value=120 if len(probe_calls)<=2 else 4
            return subprocess.CompletedProcess(args[0],0,f'rtt min/avg/max/mdev = {value}/{value}/{value}/0 ms','')

        def rtt(iface):
            probe_calls.append(clock[0])
            return native_rtt(iface)

        output = io.StringIO()
        with patch.object(h, 'Owned', Owner), patch.object(h, 'stopping', False), \
             patch.object(h.subprocess, 'run', side_effect=ping), \
             patch.object(h, 'context', return_value=('fake0', 1, 'gateway', 'activation')), \
             patch.object(h, 'counters', side_effect=counters), patch.object(h, 'rtt', side_effect=rtt), \
             patch.object(h, 'time', SimpleNamespace(monotonic=lambda: clock[0], sleep=sleep)), \
             contextlib.redirect_stdout(output):
            h.serve()
        self.assertTrue(cleanups)
        return output.getvalue(), writes, probe_calls

    def test_real_worker_keeps_measuring_its_own_subthreshold_cap(self):
        output, writes, probes = self.run_worker(9)
        self.assertTrue(any(rx is not None and .45 < rx < .46 for _, rx, _ in writes))
        self.assertIn('BASELINE_LEARNED', output)
        self.assertGreater(len(probes), 2)
        self.assertNotIn('IDLE; bypass', output)

    def test_real_idle_removes_caps_and_stops_rtt_probes(self):
        output, writes, probes = self.run_worker(15, idle_after=7)
        self.assertIn('IDLE; bypass', output)
        self.assertTrue(any(time >= 10 and rx is None and tx is None for time, rx, tx in writes))
        self.assertTrue(all(time < 7 for time in probes))

    def test_timed_out_probe_releases_cap_and_worker_keeps_observing(self):
        output,writes,probes=self.run_worker(19,timeout_at=3)
        self.assertIn('UNAVAILABLE_MEASUREMENT; bypass',output)
        self.assertTrue(any(rx is not None for _,rx,_ in writes),'test must reach an applied cap before timeout')
        self.assertTrue(any(t>=3 and rx is None and tx is None for t,rx,tx in writes))
        self.assertGreater(len(probes),3,'worker must survive and continue after timeout')
        self.assertTrue(any(t>10 for t in probes))
        self.assertTrue(any(b-a>=10 for a,b in zip(probes,probes[1:])),
                        'failed probe must not be repeated during its retry deadline')

    def test_normal_packet_loss_remains_unavailable(self):
        with patch.object(h.subprocess,'run',return_value=subprocess.CompletedProcess([],1,'','')):
            self.assertIsNone(h.rtt('fake0'))


if __name__ == '__main__':
    unittest.main()
