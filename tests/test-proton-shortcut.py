#!/usr/bin/env python3
"""Mock-only Copilot VPN dispatcher tests; never changes routing."""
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
    def provider(self, initially_connected, fail=False, mismatch=False, malformed=False):
        state = {'on': initially_connected}
        events = []
        notes = []
        def mock(*args, query=False, limit=None):
            self.assertEqual(Path(args[0]).name, 'vpn')
            events.append((args[1], query, limit))
            if args[1] == 'status':
                return 'VPN='+('ON' if state['on'] else 'OFF')
            if args[1] == 'toggle':
                if fail:
                    raise UNAVAILABLE('mock provider failed')
                if not mismatch:
                    state['on'] = not state['on']
                return 'BROKEN' if malformed else 'VPN='+('ON' if not initially_connected else 'OFF')
            raise AssertionError(args)
        return state, events, notes, mock

    def check_toggle(self, initial, expected):
        state, events, notes, mock = self.provider(initial)
        with patch.dict(TOGGLE.__globals__, {'call': mock, 'notify': notes.append}):
            with contextlib.redirect_stdout(io.StringIO()) as result:
                TOGGLE('vpn')
        self.assertEqual(state['on'], expected)
        self.assertEqual([x[0] for x in events], ['toggle', 'status'])
        self.assertEqual(events[0][2], 140)
        self.assertTrue(events[1][1])
        self.assertEqual(result.getvalue().strip(), 'VPN '+('ON' if expected else 'OFF'))
        self.assertEqual(notes, ['VPN '+('ON' if expected else 'OFF')])

    def test_connect_from_off(self):
        self.check_toggle(False, True)

    def test_disconnect_from_on(self):
        self.check_toggle(True, False)

    def test_readonly_status(self):
        state, events, notes, mock = self.provider(True)
        with patch.dict(STATES.__globals__, {'call': mock}):
            self.assertEqual(STATES('vpn'), [True])
        self.assertEqual([x[0] for x in events], ['status'])
        self.assertEqual(notes, [])

    def test_failed_toggle_not_reported_as_success(self):
        state, events, notes, mock = self.provider(True, fail=True)
        with patch.dict(TOGGLE.__globals__, {'call': mock, 'notify': notes.append}):
            with self.assertRaises(UNAVAILABLE):
                TOGGLE('vpn')
        self.assertEqual([x[0] for x in events], ['toggle'])
        self.assertEqual(notes, [])

    def test_mismatched_readback_fails(self):
        state, events, notes, mock = self.provider(True, mismatch=True)
        with patch.dict(TOGGLE.__globals__, {'call': mock, 'notify': notes.append}):
            with self.assertRaises(UNAVAILABLE):
                TOGGLE('vpn')
        self.assertEqual([x[0] for x in events], ['toggle', 'status'])
        self.assertEqual(notes, [])

    def test_malformed_helper_output_fails(self):
        state, events, notes, mock = self.provider(True, malformed=True)
        with patch.dict(TOGGLE.__globals__, {'call': mock, 'notify': notes.append}):
            with self.assertRaises(UNAVAILABLE):
                TOGGLE('vpn')
        self.assertEqual(notes, [])



class OtherShortcutDomainTests(unittest.TestCase):
    def test_teks_is_notification_only(self):
        messages=[]
        with patch.dict(TOGGLE.__globals__, {
                'call': lambda *a, **k: self.fail('provider must not run'),
                'states': lambda *a: self.fail('state must not be queried'),
                'notify': messages.append}):
            with contextlib.redirect_stdout(io.StringIO()) as output:
                TOGGLE('teks')
        self.assertEqual(output.getvalue().strip(), 'Fitur ditunda')
        self.assertEqual(messages, ['Fitur ditunda'])

    def test_hp_shortcut_toggles_scrcpy_usb_screen(self):
        for initial in (False, True):
            with self.subTest(initial=initial):
                state={'on': initial}
                actions=[]
                messages=[]
                def observed(domain):
                    self.assertEqual(domain, 'hp')
                    return [state['on']]
                def provider(*args, query=False, limit=None):
                    self.assertEqual(Path(args[0]).name, 'hp')
                    self.assertEqual(args[1], 'off' if initial else 'on')
                    self.assertEqual(limit, 20 if initial else 40)
                    actions.append(args[1])
                    state['on']=not state['on']
                    return 'HP=OFF' if initial else 'HP=ON (USB)'
                with patch.dict(TOGGLE.__globals__, {'call':provider,
                        'states':observed, 'notify':messages.append}):
                    with contextlib.redirect_stdout(io.StringIO()) as output:
                        TOGGLE('hp')
                self.assertEqual(actions, ['off' if initial else 'on'])
                expected='Layar HP '+('OFF' if initial else 'ON')+' (USB)'
                self.assertEqual(messages, [expected])
                self.assertEqual(output.getvalue().strip(), expected)

    def test_hp_shortcut_rejects_unverified_scrcpy(self):
        notes=[]
        with patch.dict(TOGGLE.__globals__, {
                'call':lambda *args,**kwargs: 'HP=ON (USB)',
                'states':lambda domain:[False],
                'notify':notes.append}):
            with self.assertRaisesRegex(UNAVAILABLE, 'mirroring Android belum sesuai'):
                TOGGLE('hp')
        self.assertEqual(notes, [])

    def test_hp_shortcut_never_opens_kde_connect(self):
        with patch.object(TOGGLE.__globals__['subprocess'], 'Popen') as spawn, \
             patch.dict(TOGGLE.__globals__, {
                'call':lambda *args,**kwargs:'HP=ON (USB)',
                'states':lambda domain:[True],
                'notify':lambda msg:None}):
            with contextlib.redirect_stdout(io.StringIO()):
                # state ON triggers hp off, with a verification result ON mocked
                with self.assertRaises(UNAVAILABLE):
                    TOGGLE('hp')
        spawn.assert_not_called()

    def test_hotspot_key_only_toggles_without_terminal(self):
        for initial in (False, True):
            with self.subTest(initial=initial):
                state = {'on': initial}
                calls = []
                notes = []
                def provider(*args, query=False, limit=None):
                    calls.append((args, limit))
                    self.assertEqual(Path(args[0]).name, 'hotspot')
                    self.assertEqual(args[1], 'off' if initial else '_shortcut_on')
                    self.assertEqual(limit, None if initial else 95)
                    state['on'] = not initial
                    return 'HOTSPOT=OFF' if initial else 'HOTSPOT=ON'
                def observed(domain):
                    self.assertEqual(domain, 'hotspot')
                    return [state['on']]
                with patch.dict(TOGGLE.__globals__, {'call': provider,
                        'states': observed, 'notify': notes.append}):
                    with contextlib.redirect_stdout(io.StringIO()):
                        TOGGLE('hotspot')
                self.assertEqual(len(calls), 1)
                self.assertEqual(notes, ['Hotspot '+('OFF' if initial else 'ON')])

    def test_server_uses_maria_start_stop(self):
        for initial in (False, True):
            with self.subTest(initial=initial):
                state = {'on': initial}
                calls = []
                messages = []
                def mock(*args, query=False, limit=None):
                    calls.append(args)
                    self.assertEqual(Path(args[0]).name, 'maria')
                    self.assertEqual(args[1], 'stop' if initial else 'start')
                    state['on'] = not initial
                    return 'STACK_STOP=PASS' if initial else 'STACK_START=PASS'
                def observed(domain):
                    self.assertEqual(domain, 'server')
                    return [state['on']]
                with patch.dict(TOGGLE.__globals__, {'call': mock,
                        'states': observed, 'notify': messages.append}):
                    with contextlib.redirect_stdout(io.StringIO()):
                        TOGGLE('server')
                self.assertEqual(len(calls), 1)
                self.assertEqual(messages, ['Server web '+('OFF' if initial else 'ON')])

    def test_sync_uses_mypc_installed_path(self):
        for initial in (False, True):
            with self.subTest(initial=initial):
                state = {'on': initial}
                messages = []
                def mock(*args, query=False, limit=None):
                    self.assertEqual(args[0], Path.home()/'.local/bin/ds')
                    self.assertEqual(args[1], 'off' if initial else 'on')
                    state['on'] = not initial
                    return 'Drive Sync: OFF' if initial else 'Drive Sync: ON'
                def observed(domain):
                    self.assertEqual(domain, 'sync')
                    return [state['on']]
                with patch.dict(TOGGLE.__globals__, {'call': mock,
                        'states': observed, 'notify': messages.append}):
                    with contextlib.redirect_stdout(io.StringIO()):
                        TOGGLE('sync')
                self.assertEqual(messages, ['Drive Sync '+('OFF' if initial else 'ON')])

    def test_mod3_startup_uses_real_keycode(self):
        script = (REPO / 'desired/host/zenbook/openbox/autostart-shared').read_text()
        self.assertIn('xmodmap -pke', script)
        self.assertIn('$2 == "201"', script)
        self.assertIn('"XF86TouchpadOff"', script)
        self.assertIn('"XF86Assistant"', script)
        self.assertIn('xmodmap -e "add mod3 = $copilot_keysym"', script)
        self.assertIn('\\(0xc9\\)', script)
        self.assertNotIn("add mod3 = XF86Assistant'", script)
        self.assertNotIn("add mod3 = F23", script)

if __name__ == '__main__':
    unittest.main()
