#!/usr/bin/env python3
"""Mock-only nmcli VPN tests; no live NetworkManager operations."""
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
PROFILE = 'proton-wg'


class VPNTests(unittest.TestCase):
    def provider(self, initially_active, profile_rows=None, failed_action=False, no_transition=False):
        state = {'on': initially_active}
        calls = []
        def mock(*args, timeout=20):
            calls.append(args)
            self.assertNotIn('protonvpn', args)
            self.assertNotIn('secret', ' '.join(args).lower())
            if args == ('-t', '-f', 'NAME,TYPE', 'connection', 'show'):
                rows = profile_rows if profile_rows is not None else ['proton-wg:wireguard', 'Ruang - hms:802-11-wireless']
                return subprocess.CompletedProcess([], 0, '\n'.join(rows)+'\n', '')
            if args == ('-t', '-f', 'NAME,TYPE', 'connection', 'show', '--active'):
                rows = ['Ruang - hms:802-11-wireless', 'tailscale0:tun']
                if state['on']:
                    rows.append('proton-wg:wireguard')
                return subprocess.CompletedProcess([], 0, '\n'.join(rows)+'\n', '')
            if args in (
                ('--wait', '60', 'connection', 'up', 'id', 'proton-wg'),
                ('--wait', '60', 'connection', 'down', 'id', 'proton-wg'),
            ):
                if not failed_action and not no_transition:
                    state['on'] = args[3] == 'up'
                return subprocess.CompletedProcess([], 1 if failed_action else 0,
                                                   '', 'mock failure' if failed_action else '')
            raise AssertionError(args)
        return state, calls, mock

    def test_active_status(self):
        state, calls, mock = self.provider(True)
        with patch.dict(STATE.__globals__, {'nmcli': mock}):
            self.assertTrue(STATE())
        self.assertEqual(len(calls), 2)

    def test_disconnected_status(self):
        state, calls, mock = self.provider(False)
        with patch.dict(STATE.__globals__, {'nmcli': mock}):
            self.assertFalse(STATE())
        self.assertEqual(len(calls), 2)

    def test_missing_profile_refused(self):
        state, calls, mock = self.provider(False, profile_rows=['tailnet:tun'])
        with patch.dict(STATE.__globals__, {'nmcli': mock}):
            with self.assertRaises(ERROR):
                STATE()
        self.assertEqual(len(calls), 1)

    def test_duplicate_profile_refused(self):
        state, calls, mock = self.provider(False, profile_rows=['proton-wg:wireguard']*2)
        with patch.dict(STATE.__globals__, {'nmcli': mock}):
            with self.assertRaises(ERROR):
                STATE()

    def test_wrong_profile_type_refused(self):
        state, calls, mock = self.provider(False, profile_rows=['proton-wg:802-11-wireless'])
        with patch.dict(STATE.__globals__, {'nmcli': mock}):
            with self.assertRaises(ERROR):
                STATE()

    def test_on(self):
        state, calls, mock = self.provider(False)
        with patch.dict(CHANGE.__globals__, {'nmcli': mock}):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                CHANGE(True)
        self.assertTrue(state['on'])
        self.assertIn(('--wait', '60', 'connection', 'up', 'id', 'proton-wg'), calls)
        self.assertEqual(out.getvalue().strip(), 'VPN=ON')

    def test_off(self):
        state, calls, mock = self.provider(True)
        with patch.dict(CHANGE.__globals__, {'nmcli': mock}):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                CHANGE(False)
        self.assertFalse(state['on'])
        self.assertIn(('--wait', '60', 'connection', 'down', 'id', 'proton-wg'), calls)
        self.assertEqual(out.getvalue().strip(), 'VPN=OFF')

    def test_on_off_idempotent(self):
        for initial in (False, True):
            with self.subTest(initial=initial):
                state, calls, mock = self.provider(initial)
                with patch.dict(CHANGE.__globals__, {'nmcli': mock}):
                    with contextlib.redirect_stdout(io.StringIO()) as out:
                        CHANGE(initial)
                self.assertEqual(state['on'], initial)
                self.assertTrue(all(c[0] != '--wait' for c in calls))
                self.assertEqual(out.getvalue().strip(), 'VPN='+('ON' if initial else 'OFF'))

    def test_command_failure_never_claims_success(self):
        state, calls, mock = self.provider(False, failed_action=True)
        with patch.dict(CHANGE.__globals__, {'nmcli': mock}):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                with self.assertRaises(ERROR):
                    CHANGE(True)
        self.assertEqual(out.getvalue(), '')
        self.assertFalse(state['on'])

    def test_readback_mismatch_never_claims_success(self):
        state, calls, mock = self.provider(True, no_transition=True)
        with patch.dict(CHANGE.__globals__, {'nmcli': mock}):
            with self.assertRaises(ERROR):
                CHANGE(False)
        self.assertTrue(state['on'])

    def test_invalid_arguments(self):
        for args in ([], ['invalid'], ['on','off']):
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(RUN(args), 2)

    def test_dispatch(self):
        for args, initially_active, target in [
            (['on'], False, True), (['off'], True, False),
            (['toggle'], False, True), (['toggle'], True, False),
        ]:
            with self.subTest(args=args):
                changes = []
                with tempfile.TemporaryDirectory() as tmp:
                    with patch.dict(os.environ, {'XDG_RUNTIME_DIR': tmp}):
                        with patch.dict(RUN.__globals__, {
                            'status': lambda: initially_active,
                            'change': changes.append
                        }):
                            self.assertEqual(RUN(args), 0)
                self.assertEqual(changes, [target])

    def test_no_proton_cli_dependency(self):
        script = (REPO / 'desired/host/zenbook/bin/vpn').read_text()
        self.assertNotIn("['protonvpn'", script)
        self.assertIn("'nmcli'", script)
        self.assertNotIn('gnome-keyring', script)


if __name__ == '__main__':
    unittest.main()
