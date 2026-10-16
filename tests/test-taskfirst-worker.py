#!/usr/bin/env python3
"""Run the real worker loop with fake clock/counters/owner; no network I/O."""
import contextlib
import importlib.machinery
import io
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/taskfirst'
sys.path.insert(0, str(HERE))
h = importlib.machinery.SourceFileLoader('taskfirst_worker_test', str(HERE / 'helper')).load_module()


class WorkerTests(unittest.TestCase):
    def run_worker(self, stop_at, idle_after=None):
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

        def rtt(_):
            probe_calls.append(clock[0])
            return 120 if len(probe_calls) <= 2 else 4

        output = io.StringIO()
        with patch.object(h, 'Owned', Owner), patch.object(h, 'stopping', False), \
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


if __name__ == '__main__':
    unittest.main()
