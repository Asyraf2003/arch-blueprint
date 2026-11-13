#!/usr/bin/env python3
"""Pure/mock tests for Copilot+H wireless Android mirroring; never contacts a phone."""
import contextlib
import io
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from types import SimpleNamespace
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
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,
                        {'run_adb':adb, 'read_endpoint':lambda:None, 'read_kde_id':lambda:None}):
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
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,
                        {'run_adb':adb, 'read_endpoint':lambda:None, 'read_kde_id':lambda:None}):
            self.assertEqual(MODULE['select_trusted_wireless'](), '192.168.1.42:37815')
        self.assertNotIn('pair',[call[0] for call in calls])

    def test_multiple_authorized_devices_fail_closed(self):
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,
                        run_adb=lambda *args:
                            '192.168.1.42:37815 device\n192.168.1.43:37816 device\n',
                        read_endpoint=lambda:None,
                        read_kde_id=lambda:None):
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
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,
                        {'run_adb':adb, 'read_endpoint':lambda:None, 'read_kde_id':lambda:None}):
            with self.assertRaisesRegex(UNAVAILABLE, 'SETUP_REQUIRED'):
                MODULE['select_trusted_wireless'](timeout=0)
        self.assertEqual([x[0] for x in calls],['devices','mdns'])

    def test_delayed_mdns_discovery_during_adb_startup(self):
        times=[0.0]
        browses=[0]
        connected=[False]
        calls=[]
        target='192.168.1.42:37815'
        def adb(*args):
            calls.append(args)
            if args==('devices','-l'):
                return target+' device\n' if connected[0] else 'List of devices attached\n'
            if args==('mdns','services'):
                browses[0]+=1
                return ('adb-C _adb-tls-connect._tcp '+target+'\n'
                        if browses[0]>=3 else 'List of discovered mdns services\n')
            if args==('connect',target):
                connected[0]=True
                return 'connected'
            if args==('-s',target,'get-state'):
                return 'device\n'
            self.fail('unexpected ADB command: '+repr(args))
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,
                        {'run_adb':adb, 'read_endpoint':lambda:None, 'read_kde_id':lambda:None}):
            serial=MODULE['select_trusted_wireless'](
                timeout=2.0,
                sleep=lambda seconds:times.__setitem__(0,times[0]+seconds),
                clock=lambda:times[0])
        self.assertEqual(serial,target)
        self.assertEqual(browses[0],3)
        self.assertEqual(calls.count(('connect',target)),1)

    def test_discovered_but_unpaired_is_not_reported_as_debugging_off(self):
        calls=[]
        target='192.168.1.42:37815'
        def adb(*args):
            calls.append(args)
            if args==('devices','-l'):
                return 'List of devices attached\n'
            if args==('mdns','services'):
                return 'adb-C _adb-tls-connect._tcp '+target+'\n'
            if args==('connect',target):
                raise UNAVAILABLE('ADB failed to authenticate')
            self.fail('unexpected ADB command: '+repr(args))
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,
                        {'run_adb':adb, 'read_endpoint':lambda:None, 'read_kde_id':lambda:None}):
            with self.assertRaisesRegex(UNAVAILABLE,'ADB_NOT_AUTHORIZED'):
                MODULE['select_trusted_wireless'](timeout=0)
        self.assertEqual(calls.count(('connect',target)),1)

    def test_adopt_uses_verified_native_adb_without_pairing_or_mdns(self):
        address='192.168.11.79:5555'
        calls=[]
        stored=[]
        def native(*args):
            calls.append(args)
            if args == ('-s',address,'get-state'):
                return 'device\n'
            self.fail('unexpected ADB: '+repr(args))
        with patch.dict(MODULE['adopt'].__globals__, {
                'secure_root':lambda create:Path('/nonexistent-wireless-adopt-only'),
                'run_adb':native,
                'save_endpoint':stored.append,
                'read_endpoint':lambda:address,
                'pair_device':lambda *args:self.fail('must not pair')}):
            with contextlib.redirect_stdout(io.StringIO()) as output:
                MODULE['adopt'](address)
        self.assertEqual(calls,[('-s',address,'get-state')])
        self.assertEqual(stored,[address])
        self.assertIn('HP_WIRELESS_CONFIG=READY',output.getvalue())

    def test_adopt_rejects_missing_trust_without_persisting(self):
        address='192.168.11.79:5555'
        stored=[]
        with patch.dict(MODULE['adopt'].__globals__, {
                'secure_root':lambda create:Path('/nonexistent-wireless-adopt-only'),
                'run_adb':lambda *args:'unauthorized\n',
                'save_endpoint':stored.append}):
            with self.assertRaisesRegex(UNAVAILABLE,'ADB_ENDPOINT_NOT_READY'):
                MODULE['adopt'](address)
        self.assertEqual(stored,[])

    def test_adopt_rejects_untrusted_external_address_before_contact(self):
        with patch.dict(MODULE['adopt'].__globals__, {
                'run_adb':lambda *args:self.fail('invalid address contacted')}):
            with self.assertRaisesRegex(UNAVAILABLE,'alamat'):
                MODULE['adopt']('8.8.8.8:5555')

    def test_stale_offline_adb_is_disconnected_only_by_exact_endpoint(self):
        address='192.168.11.79:5555'
        calls=[]
        def adb(*args):
            calls.append(args)
            if args == ('devices','-l'):
                return ('List of devices attached\n'
                        '596a2e8 device\n'
                        +address+' offline\n'
                        '192.168.11.88:5555 offline\n')
            if args == ('disconnect',address):
                return 'disconnected '+address+'\n'
            if args == ('connect',address):
                return 'connected to '+address+'\n'
            if args == ('-s',address,'get-state'):
                return 'device\n'
            self.fail('unexpected ADB call '+repr(args))
        with patch.dict(MODULE['connected'].__globals__,{'run_adb':adb}):
            self.assertTrue(MODULE['connected'](address))
        self.assertEqual(calls,[
            ('devices','-l'),('disconnect',address),
            ('connect',address),('-s',address,'get-state')])
        self.assertNotIn(('disconnect',),calls)

    def test_healthy_adb_never_disconnects_or_reconnects(self):
        address='192.168.11.79:5555'
        calls=[]
        def adb(*args):
            calls.append(args)
            if args == ('devices','-l'):
                return address+' device product:peridot\n'
            if args == ('-s',address,'get-state'):
                return 'device\n'
            self.fail('unexpected ADB call '+repr(args))
        with patch.dict(MODULE['connected'].__globals__,{'run_adb':adb}):
            self.assertTrue(MODULE['connected'](address))
        self.assertEqual(calls,[('devices','-l'),('-s',address,'get-state')])

    def test_unauthorized_adb_is_not_reconnected_or_bypassed(self):
        address='192.168.11.79:5555'
        calls=[]
        def adb(*args):
            calls.append(args)
            if args == ('devices','-l'):
                return address+' unauthorized\n'
            self.fail('must not attempt reconnect or pairing: '+repr(args))
        with patch.dict(MODULE['connected'].__globals__,{'run_adb':adb}):
            self.assertFalse(MODULE['connected'](address))
        self.assertEqual(calls,[('devices','-l')])

    def test_stale_transport_reconnect_must_verify_state(self):
        address='192.168.11.79:5555'
        calls=[]
        def adb(*args):
            calls.append(args)
            if args == ('devices','-l'):
                return address+' offline\n'
            if args == ('disconnect',address):
                return 'disconnected\n'
            if args == ('connect',address):
                return 'already connected to '+address+'\n'
            if args == ('-s',address,'get-state'):
                raise UNAVAILABLE('error: device offline')
            self.fail('unexpected ADB call '+repr(args))
        with patch.dict(MODULE['connected'].__globals__, {
                'run_adb':adb, 'time':SimpleNamespace(sleep=lambda delay:None)}):
            self.assertFalse(MODULE['connected'](address))
        self.assertEqual(calls.count(('disconnect',address)),1)
        self.assertEqual(calls.count(('connect',address)),1)
        self.assertEqual(calls.count(('-s',address,'get-state')),5)

    def test_saved_endpoint_bypasses_mdns_with_native_adb_trust(self):
        address='192.168.1.42:37815'
        with patch.dict(MODULE['select_trusted_wireless'].__globals__, {
                'read_endpoint':lambda:address,
                'read_kde_id':lambda:None,
                'connected':lambda endpoint:endpoint==address,
                'run_adb':lambda *args:self.fail('direct reconnect must not need mDNS')}):
            self.assertEqual(MODULE['select_trusted_wireless'](),address)

    def test_saved_endpoint_unreachable_has_targeted_error(self):
        address='192.168.1.42:37815'
        def adb(*args):
            if args == ('devices','-l'):
                return 'List of devices attached\n'
            if args == ('mdns','services'):
                return 'List of discovered mdns services\n'
            self.fail('unexpected ADB command: '+repr(args))
        with patch.dict(MODULE['select_trusted_wireless'].__globals__, {
                'read_endpoint':lambda:address,
                'read_kde_id':lambda:None,
                'connected':lambda addr:False,
                'run_adb':adb}):
            with self.assertRaisesRegex(UNAVAILABLE,'SAVED_ENDPOINT_UNREACHABLE'):
                MODULE['select_trusted_wireless'](timeout=0)

    def test_setup_connects_without_pair_when_already_authorized(self):
        address='192.168.1.42:37815'
        stored=[]
        calls=[]
        globals_={
            'sys':SimpleNamespace(stdin=SimpleNamespace(isatty=lambda:True)),
            'secure_root':lambda create:Path('/nonexistent-wireless-setup-test-only'),
            'input':lambda message:address,
            'connected':lambda value:calls.append(value) or True,
            'save_endpoint':stored.append,
            'pair_device':lambda *args:self.fail('already paired; must not prompt'),
        }
        with patch.dict(MODULE['setup'].__globals__,globals_):
            with contextlib.redirect_stdout(io.StringIO()) as output:
                MODULE['setup']()
        self.assertEqual(calls,[address])
        self.assertEqual(stored,[address])
        self.assertIn('ADB_TRUST=VERIFIED',output.getvalue())

    def test_setup_pairs_only_after_trust_check_and_never_saves_code(self):
        address='192.168.1.42:37815'
        pairing='192.168.1.42:43512'
        answers=iter((address,pairing))
        states=iter((False,True))
        stored=[]
        pair_calls=[]
        globals_={
            'sys':SimpleNamespace(stdin=SimpleNamespace(isatty=lambda:True)),
            'secure_root':lambda create:Path('/nonexistent-wireless-setup-test-only'),
            'input':lambda prompt:next(answers),
            'connected':lambda addr:next(states),
            'getpass':SimpleNamespace(getpass=lambda prompt:'123456'),
            'pair_device':lambda addr,code:pair_calls.append((addr,code)),
            'save_endpoint':stored.append,
        }
        with patch.dict(MODULE['setup'].__globals__,globals_):
            with contextlib.redirect_stdout(io.StringIO()) as output:
                MODULE['setup']()
        self.assertEqual(pair_calls,[(pairing,'123456')])
        self.assertEqual(stored,[address])
        self.assertNotIn('123456',output.getvalue())

    def test_pair_invocation_sends_code_only_via_stdin(self):
        calls=[]
        def adb(args,**kwargs):
            calls.append((args,kwargs))
            return subprocess.CompletedProcess(args,0,'Successfully paired to device\n','')
        with patch.object(subprocess,'run',side_effect=adb):
            MODULE['pair_device']('192.168.1.42:43512','123456')
        args,kwargs=calls[0]
        self.assertEqual(args,['adb','pair','192.168.1.42:43512'])
        self.assertEqual(kwargs['input'],'123456\n')
        self.assertNotIn('123456',repr(args))

    def test_saved_endpoint_uses_private_file_and_no_pairing_secret(self):
        with tempfile.TemporaryDirectory() as tmp:
            with patch.dict(os.environ,{'XDG_CONFIG_HOME':tmp}):
                MODULE['save_endpoint']('192.168.1.42:37815')
                path=Path(tmp)/'arch-blueprint/hp-wireless.json'
                self.assertEqual(path.stat().st_mode & 0o777,0o600)
                self.assertEqual(MODULE['read_endpoint'](),'192.168.1.42:37815')
                self.assertNotIn('123456',path.read_text())

    def test_kde_connect_parser_binds_exact_paired_device_id(self):
        device='d3ff6f8a73ad439f9aabea4b14a8efab'
        other='0123456789abcdef0123456789abcdef'
        output=(
            '- POCO F6: '+device+' on 172.30.20.21 via LAN (paired and reachable)\n'
            '- Random Device: '+other+' on 172.30.20.39 via LAN (unpaired)\n'
            '1 device found\n')
        self.assertEqual(MODULE['kde_devices'](output),{device:'172.30.20.21'})
        self.assertNotIn(other,MODULE['kde_devices'](output))

    def test_kde_connect_follows_new_ip_before_using_stale_endpoint(self):
        device='d3ff6f8a73ad439f9aabea4b14a8efab'
        before='192.168.11.79:5555'
        after='172.30.20.21:5555'
        calls=[]
        writes=[]
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,{
                'read_endpoint':lambda:before,
                'read_kde_id':lambda:device,
                'kde_ip':lambda seen:'172.30.20.21' if seen==device else None,
                'connected':lambda ep:calls.append(ep) or ep==after,
                'save_endpoint':lambda ep:writes.append(ep),
                'run_adb':lambda *args:self.fail('must not run legacy mDNS')
            }):
            self.assertEqual(MODULE['select_trusted_wireless'](),after)
        self.assertEqual(calls,[after])
        self.assertEqual(writes,[after])
        self.assertNotIn(before,calls)

    def test_bound_kde_phone_unavailable_never_tries_stale_endpoint(self):
        device='d3ff6f8a73ad439f9aabea4b14a8efab'
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,{
                'read_endpoint':lambda:'192.168.11.79:5555',
                'read_kde_id':lambda:device,
                'kde_ip':lambda seen:None,
                'connected':lambda ep:self.fail('stale ADB endpoint must not be contacted'),
                'run_adb':lambda *args:self.fail('unrelated ADB scan forbidden'),
            }):
            with self.assertRaisesRegex(UNAVAILABLE,'KDE_NOT_REACHABLE'):
                MODULE['select_trusted_wireless']()

    def test_bound_kde_detected_but_adb_unavailable_fails_closed(self):
        device='d3ff6f8a73ad439f9aabea4b14a8efab'
        with patch.dict(MODULE['select_trusted_wireless'].__globals__,{
                'read_endpoint':lambda:'192.168.11.79:5555',
                'read_kde_id':lambda:device,
                'kde_ip':lambda seen:'172.30.20.21',
                'connected':lambda ep:False,
                'save_endpoint':lambda ep:self.fail('must not save unverified IP')
            }):
            with self.assertRaisesRegex(UNAVAILABLE,'KDE_ADB_UNAVAILABLE'):
                MODULE['select_trusted_wireless']()

    def test_binding_requires_kde_ip_match_and_native_adb_authorization(self):
        device='d3ff6f8a73ad439f9aabea4b14a8efab'
        address='172.30.20.21:5555'
        writes=[]
        valid={
            'read_endpoint':lambda:address,
            'kde_ip':lambda observed:'172.30.20.21',
            'run_adb':lambda *args:'device\n',
            'save_endpoint':lambda value,**kwargs:writes.append((value,kwargs)),
            'read_kde_id':lambda:device
        }
        with patch.dict(MODULE['bind_kde'].__globals__,valid):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                MODULE['bind_kde'](device)
        self.assertEqual(writes,[(address,{'kde_device_id':device})])
        self.assertIn('KDE_CONNECT_BIND=VERIFIED',out.getvalue())

        with patch.dict(MODULE['bind_kde'].__globals__,{
                **valid,'kde_ip':lambda observed:'172.30.20.99',
                'save_endpoint':lambda *a,**k:self.fail('no bind on wrong IP')
            }):
            with self.assertRaisesRegex(UNAVAILABLE,'binding ditolak'):
                MODULE['bind_kde'](device)

    def test_private_config_keeps_kde_id_after_endpoint_update(self):
        with tempfile.TemporaryDirectory() as tmp:
            device='d3ff6f8a73ad439f9aabea4b14a8efab'
            with patch.dict(os.environ,{'XDG_CONFIG_HOME':tmp}):
                MODULE['save_endpoint']('172.30.20.21:5555',kde_device_id=device)
                MODULE['save_endpoint']('172.30.22.25:5555')
                self.assertEqual(MODULE['read_endpoint'](),'172.30.22.25:5555')
                self.assertEqual(MODULE['read_kde_id'](),device)
                saved=Path(tmp)/'arch-blueprint/hp-wireless.json'
                self.assertEqual(saved.stat().st_mode & 0o777,0o600)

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
