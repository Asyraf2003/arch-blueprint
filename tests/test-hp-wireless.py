#!/usr/bin/env python3
"""Pure/mock tests for Copilot+H wireless Android mirroring; never contacts a phone."""
import contextlib
import io
from pathlib import Path
import runpy
import subprocess
import unittest
from unittest.mock import patch

SOURCE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/bin/hp-wireless'
MODULE = runpy.run_path(str(SOURCE), run_name='wireless_under_test')
UNAVAILABLE = MODULE['Unavailable']


class WirelessDiscovery(unittest.TestCase):
    def test_only_authorized_wireless_transports_are_selected(self):
        output = '''List of devices attached
USB002 device product:x model:POCO
192.168.1.42:37815 device product:y
adb-ABCD-XYZ._adb-tls-connect._tcp device
192.168.1.44:39990 offline
192.168.1.45:39991 unauthorized
'''
        self.assertEqual(MODULE['devices'](output),
                         ['192.168.1.42:37815',
                          'adb-ABCD-XYZ._adb-tls-connect._tcp'])

    def test_malformed_or_public_endpoints_refused(self):
        for candidate in ('8.8.8.8:5555', '192.168.1.42:0',
                          '192.168.1.42:99999', 'not-an-address',
                          '192.168.1.42:5555;rm', '192.168.1.42'):
            with self.subTest(candidate=candidate):
                self.assertFalse(MODULE['endpoint'](candidate))
        self.assertTrue(MODULE['endpoint']('192.168.1.42:37761'))

    def test_mdns_only_accepts_tls_connect_service(self):
        output = '''List of discovered mdns services
adb-A _adb._tcp 192.168.1.3:5555
adb-B _adb-tls-pairing._tcp 192.168.1.4:33555
adb-C _adb-tls-connect._tcp 192.168.1.5:33666
'''
        self.assertEqual(MODULE['mdns'](output), ['192.168.1.5:33666'])

    def test_existing_pairing_avoids_mdns_and_connect(self):
        calls=[]
        def adb(*args):
            calls.append(args)
            if args == ('devices', '-l'):
                return 'List of devices attached\n192.168.1.42:37815 device\n'
            if args == ('-s','192.168.1.42:37815','get-state'):
                return 'device\n'
            self.fail('unexpected ADB command: '+repr(args))
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,run_adb=adb):
            serial=MODULE['select_trusted_wireless']()
        self.assertEqual(serial,'192.168.1.42:37815')
        self.assertEqual(len(calls),2)

    def test_mdns_reuses_existing_tls_pairing_without_pair_request(self):
        calls=[]
        def adb(*args):
            calls.append(args)
            if args == ('devices','-l'):
                if ('connect','192.168.1.42:37815') in calls:
                    return '192.168.1.42:37815 device\n'
                return 'List of devices attached\n'
            if args == ('mdns','services'):
                return 'adb-C _adb-tls-connect._tcp 192.168.1.42:37815\n'
            if args == ('connect','192.168.1.42:37815'):
                return 'connected\n'
            if args == ('-s','192.168.1.42:37815','get-state'):
                return 'device\n'
            self.fail('unexpected ADB command: '+repr(args))
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,run_adb=adb):
            self.assertEqual(MODULE['select_trusted_wireless'](), '192.168.1.42:37815')
        self.assertNotIn('pair',[call[0] for call in calls])

    def test_multiple_authorized_devices_fail_closed(self):
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,
                        run_adb=lambda *args:
                            '192.168.1.42:37815 device\n192.168.1.43:37816 device\n'):
            with self.assertRaisesRegex(UNAVAILABLE, 'lebih dari satu'):
                MODULE['select_trusted_wireless']()

    def test_only_unpaired_device_fails_without_credential_bypass(self):
        calls=[]
        def adb(*args):
            calls.append(args)
            if args == ('devices','-l'):
                return 'List of devices attached\n'
            if args == ('mdns','services'):
                return 'List of discovered mdns services\n'
            self.fail('unexpected ADB operation: '+repr(args))
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,run_adb=adb):
            with self.assertRaisesRegex(UNAVAILABLE, 'otorisasi'):
                MODULE['select_trusted_wireless']()
        self.assertEqual([x[0] for x in calls],['devices','mdns'])

    def test_status_without_runtime_never_contacts_phone(self):
        with patch.dict(MODULE['main'].__globals__,{
                'secure_root':lambda create: Path('/nonexistent-hp-wireless-test-only'),
                'run_adb':lambda *args:self.fail('status contacted ADB')}):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                MODULE['main'](['status'])
        self.assertEqual(out.getvalue().strip(),'HP_WIRELESS=OFF')

    def test_minimized_active_window_still_counts_as_on(self):
        record = {'phase':'READY','child':{'pid':234, 'start':'5'}}
        with patch.dict(MODULE['ready'].__globals__, {
                'owner':lambda rec:True,
                'same':lambda rec:True,
                'visible':lambda pid:self.fail('must not require a visible window for active status')}):
            self.assertTrue(MODULE['ready'](record))

    def test_mirroring_preserves_original_usb_and_requests_screen_off(self):
        text=SOURCE.read_text()
        self.assertIn("'--serial=' + serial",text)
        self.assertIn("'--turn-screen-off'",text)
        self.assertIn("'--no-audio'",text)
        self.assertIn("'--pdeathsig', 'KILL'",text)
        self.assertNotIn("run_adb('pair'",text)
        self.assertNotIn("run_adb('tcpip'",text)
        self.assertNotIn("kill-server",text)
        self.assertNotIn("select-usb",text)


if __name__ == '__main__':
    unittest.main()
