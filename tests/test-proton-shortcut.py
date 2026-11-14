#!/usr/bin/env python3
"""Mock-only Copilot VPN/Drive dispatcher tests; never changes routing or sync."""
import contextlib
import io
from pathlib import Path
import runpy
import unittest
import tempfile
import threading
import time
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

    def test_drive_toggle_ignores_failed_last_job_and_preserves_timer_intent(self):
        for initially_on in (False,True):
            state={'on':initially_on};events=[]
            def call(*args,**kwargs):
                events.append(tuple(map(str,args)))
                if args[0]=='systemctl':
                    self.assertIn('drive-sync.timer',args)
                    self.assertNotIn('drive-sync.service',args)
                    return 'active' if state['on'] else 'inactive'
                self.assertEqual(Path(args[0]).name,'ds')
                state['on']=args[1]=='on'
                return ''
            with patch.dict(TOGGLE.__globals__,call=call,notify=lambda _:None):
                TOGGLE('sync')
            self.assertEqual(state['on'],not initially_on)
            self.assertEqual(len(events),3)

    def test_busy_action_is_queued_instead_of_discarding_the_next_shortcut(self):
        entered=threading.Event();release=threading.Event();actions=[];errors=[]
        def toggle(domain):
            actions.append(domain)
            if domain=='baca':entered.set();release.wait(3)
        def invoke(domain):
            try:MODULE['run']([domain])
            except Exception as e:errors.append(str(e))
        with tempfile.TemporaryDirectory() as temp, patch.dict(TOGGLE.__globals__,
                root=lambda:Path(temp),toggle=toggle,notify=lambda _:None):
            first=threading.Thread(target=invoke,args=('baca',));second=threading.Thread(target=invoke,args=('fokus',))
            first.start();self.assertTrue(entered.wait(2));second.start();time.sleep(.05)
            self.assertTrue(second.is_alive())
            release.set();first.join(3);second.join(3)
        self.assertEqual(errors,[]);self.assertEqual(actions,['baca','fokus'])


if __name__ == '__main__':
    unittest.main()
