#!/usr/bin/env python3
"""Mock-only Proton VPN shortcut regression tests; never changes host routing."""
import contextlib
import io
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

REPO = Path(__file__).resolve().parents[1]
MODULE = runpy.run_path(str(REPO / 'desired/host/zenbook/bin/zenbook-shortcut'), run_name='shortcut_under_test')
TOGGLE = MODULE['toggle']
STATES = MODULE['states']
UNAVAILABLE = MODULE['Unavailable']


class ProtonShortcutTests(unittest.TestCase):
    def setup_provider(self, initial, status_override=None, stay_put=False, fail_action=False):
        state = {'connected': initial}
        calls = []
        notifications = []
        def provider(*args, query=False, limit=None):
            calls.append((args, query, limit))
            self.assertEqual(args[0], 'protonvpn')
            if args[1] == 'status':
                self.assertTrue(query)
                return status_override if status_override is not None else ('Status: Connected' if state['connected'] else 'Status: Disconnected')
            self.assertIn(args[1], ('connect', 'disconnect'))
            self.assertEqual(limit, 120)
            if fail_action:
                raise UNAVAILABLE('mock Proton connection failure')
            if not stay_put:
                state['connected'] = args[1] == 'connect'
            return ''
        return state, calls, notifications, provider

    def test_connect_when_disconnected(self):
        state, calls, messages, provider = self.setup_provider(False)
        with patch.dict(TOGGLE.__globals__, {'call': provider, 'notify': messages.append}):
            with contextlib.redirect_stdout(io.StringIO()) as stdout:
                TOGGLE('vpn')
        self.assertTrue(state['connected'])
        self.assertEqual([item[0][1] for item in calls], ['status', 'connect', 'status'])
        self.assertEqual(stdout.getvalue().strip(), 'Proton VPN ON')
        self.assertEqual(messages, ['Proton VPN ON'])

    def test_disconnect_when_connected(self):
        state, calls, messages, provider = self.setup_provider(True)
        with patch.dict(TOGGLE.__globals__, {'call': provider, 'notify': messages.append}):
            with contextlib.redirect_stdout(io.StringIO()) as stdout:
                TOGGLE('vpn')
        self.assertFalse(state['connected'])
        self.assertEqual([item[0][1] for item in calls], ['status', 'disconnect', 'status'])
        self.assertEqual(stdout.getvalue().strip(), 'Proton VPN OFF')
        self.assertEqual(messages, ['Proton VPN OFF'])

    def test_status_only_never_changes_network(self):
        state, calls, messages, provider = self.setup_provider(True)
        with patch.dict(TOGGLE.__globals__, {'call': provider, 'notify': messages.append}):
            self.assertEqual(STATES('vpn'), [True])
        self.assertTrue(state['connected'])
        self.assertEqual([x[0][1] for x in calls], ['status'])
        self.assertEqual(messages, [])

    def test_unknown_status_fails_closed(self):
        state, calls, messages, provider = self.setup_provider(False, status_override='Status: Connecting')
        with patch.dict(TOGGLE.__globals__, {'call': provider, 'notify': messages.append}):
            with self.assertRaises(UNAVAILABLE):
                TOGGLE('vpn')
        self.assertEqual([x[0][1] for x in calls], ['status'])
        self.assertEqual(messages, [])

    def test_failed_command_never_notifies_success(self):
        state, calls, messages, provider = self.setup_provider(False, fail_action=True)
        with patch.dict(TOGGLE.__globals__, {'call': provider, 'notify': messages.append}):
            with self.assertRaises(UNAVAILABLE):
                TOGGLE('vpn')
        self.assertEqual([x[0][1] for x in calls], ['status', 'connect'])
        self.assertEqual(messages, [])

    def test_readback_mismatch_fails(self):
        state, calls, messages, provider = self.setup_provider(False, stay_put=True)
        with patch.dict(TOGGLE.__globals__, {'call': provider, 'notify': messages.append}):
            with self.assertRaises(UNAVAILABLE):
                TOGGLE('vpn')
        self.assertEqual([x[0][1] for x in calls], ['status', 'connect', 'status'])
        self.assertEqual(messages, [])


if __name__ == '__main__':
    unittest.main()
