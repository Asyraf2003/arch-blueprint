#!/usr/bin/env python3
"""Mock-only tests for Proton CLI status, idempotency and readback semantics."""
import contextlib
import io
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch

REPO = Path(__file__).resolve().parents[1]
VPN = runpy.run_path(str(REPO / 'desired/host/zenbook/bin/vpn'), run_name='vpn_under_test')
STATE = VPN['status']
CHANGE = VPN['change']
RUN = VPN['run']
ERROR = VPN['VPNError']


class VPNTests(unittest.TestCase):
    def test_connected_status(self):
        def mock(action, timeout=15):
            return subprocess.CompletedProcess([], 0, 'Status: Connected\nServer: SG-FREE#23\n', '')
        with patch.dict(STATE.__globals__, {'proton': mock}):
            self.assertTrue(STATE())

    def test_nonzero_disconnected_period_is_valid(self):
        def mock(action, timeout=15):
            return subprocess.CompletedProcess([], 1, '', 'Disconnected.\n')
        with patch.dict(STATE.__globals__, {'proton': mock}):
            self.assertFalse(STATE())

    def test_disconnected_status_line(self):
        def mock(action, timeout=15):
            return subprocess.CompletedProcess([], 0, 'Status: Disconnected\n', '')
        with patch.dict(STATE.__globals__, {'proton': mock}):
            self.assertFalse(STATE())

    def test_disconnect_nonzero_with_valid_readback(self):
        state = {'connected': True}
        calls = []
        def mock(action, timeout=15):
            calls.append(action)
            if action == 'disconnect':
                state['connected'] = False
                return subprocess.CompletedProcess([], 1, 'Disconnected.\n', '')
            if state['connected']:
                return subprocess.CompletedProcess([], 0, 'Status: Connected\n', '')
            return subprocess.CompletedProcess([], 1, '', 'Disconnected.\n')
        with patch.dict(CHANGE.__globals__, {'proton': mock}):
            with contextlib.redirect_stdout(io.StringIO()) as stdout:
                CHANGE(False)
        self.assertEqual(stdout.getvalue().strip(), 'VPN=OFF')
        self.assertEqual(calls, ['status','disconnect','status'])

    def test_connect_and_idempotent_on(self):
        state = {'connected': False}
        calls = []
        def mock(action, timeout=15):
            calls.append(action)
            if action == 'connect':
                state['connected'] = True
                return subprocess.CompletedProcess([], 0, 'Connected.\n', '')
            if state['connected']:
                return subprocess.CompletedProcess([], 0, 'Status: Connected\n', '')
            return subprocess.CompletedProcess([], 1, 'Disconnected.\n', '')
        with patch.dict(CHANGE.__globals__, {'proton': mock}):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                CHANGE(True)
                CHANGE(True)
        self.assertEqual(out.getvalue().strip().splitlines(), ['VPN=ON','VPN=ON'])
        self.assertEqual(calls, ['status','connect','status','status'])

    def test_nonzero_failure_without_state_change_raises(self):
        def mock(action, timeout=15):
            if action == 'connect':
                return subprocess.CompletedProcess([], 1, '', 'Connection refused')
            return subprocess.CompletedProcess([], 1, 'Disconnected.\n', '')
        with patch.dict(CHANGE.__globals__, {'proton': mock}):
            with self.assertRaises(ERROR):
                CHANGE(True)

    def test_misleading_error_text_is_not_a_status(self):
        def mock(action, timeout=15):
            return subprocess.CompletedProcess([], 1, '', 'Error: Failed. Disconnected.\n')
        with patch.dict(STATE.__globals__, {'proton': mock}):
            with self.assertRaises(ERROR):
                STATE()

    def test_invalid_arguments_do_not_touch_provider(self):
        for args in ([], ['invalid'], ['on','off']):
            with self.subTest(args=args):
                with contextlib.redirect_stderr(io.StringIO()):
                    self.assertEqual(RUN(args), 2)

    def test_on_off_toggle_dispatch(self):
        for args, initial, expected in [
            (['on'], False, True),
            (['off'], True, False),
            (['toggle'], False, True),
            (['toggle'], True, False),
        ]:
            with self.subTest(args=args):
                changes = []
                with tempfile.TemporaryDirectory() as temp:
                    with patch.dict(os.environ, {'XDG_RUNTIME_DIR': temp}):
                        with patch.dict(RUN.__globals__, {
                            'status': lambda: initial,
                            'change': changes.append
                        }):
                            self.assertEqual(RUN(args), 0)
                self.assertEqual(changes, [expected])


if __name__ == '__main__':
    unittest.main()
