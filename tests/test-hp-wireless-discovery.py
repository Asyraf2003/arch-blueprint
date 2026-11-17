#!/usr/bin/env python3
"""Phone identity and changed-port recovery; all providers are isolated mocks."""
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch
from subprocess import CompletedProcess

ROOT = Path(__file__).resolve().parents[1]
module = runpy.run_path(str(ROOT/'desired/host/zenbook/bin/hp-wireless'))
select = module['select_trusted_wireless']


class WirelessDiscovery(unittest.TestCase):
    def resolve(self, services, reachable=True, authorized=True):
        attempts=[];saved=[]
        target='192.168.2.7:45678'
        def connected(value):
            attempts.append(value)
            return authorized and value == target
        providers=dict(read_endpoint=lambda:'192.168.1.7:5555',
                       read_kde_id=lambda:'a'*32,
                       kde_ip=lambda _: '192.168.2.7' if reachable else None,
                       connected=connected,run_adb=lambda *a: services,
                       save_endpoint=saved.append)
        return providers,attempts,saved,target

    def test_kde_26083_exact_upstream_available_format(self):
        device='a'*32
        output=('- POCO F6: '+device+' on 192.168.11.38 via LAN (paired and reachable)\n'
                '- Other: '+('b'*32)+' (paired)\n')
        self.assertEqual(module['kde_devices'](output),{device:'192.168.11.38'})

    def test_changed_ip_and_tls_port_follow_only_bound_phone(self):
        providers,attempts,saved,target=self.resolve(
            'other _adb-tls-connect._tcp 192.168.2.8:45678\n'
            'ours _adb-tls-connect._tcp 192.168.2.7:45678\n')
        with patch.dict(select.__globals__,providers):
            self.assertEqual(select(timeout=0,clock=lambda:0),target)
        self.assertEqual(attempts,['192.168.2.7:5555',target])
        self.assertEqual(saved,[target])

    def test_kde_recovers_after_network_rebind_without_adopting_other_id(self):
        providers,attempts,saved,target=self.resolve(
            'other _adb-tls-connect._tcp 192.168.2.8:45678\n'
            'ours _adb-tls-connect._tcp 192.168.2.7:45678\n')
        time_now=[0.0]
        requested=[]
        def fake_kde(device_id):
            requested.append(device_id)
            return '192.168.2.7' if len(requested)>=3 else None
        def sleep(seconds):
            time_now[0]+=seconds
        providers['kde_ip']=fake_kde
        with patch.dict(select.__globals__,providers), \
                patch.object(module['subprocess'],'run',return_value=CompletedProcess([],0)) as refresh:
            result=select(timeout=1.0,sleep=sleep,clock=lambda:time_now[0])
        self.assertEqual(result,target)
        self.assertEqual(saved,[target])
        self.assertEqual(attempts,['192.168.2.7:5555',target])
        self.assertEqual(requested,['a'*32]*3)
        refresh.assert_called_once()
        self.assertEqual(refresh.call_args.args[0],['kdeconnect-cli','--refresh'])

    def test_kde_disconnected_never_falls_back_to_stale_adb_after_retry(self):
        providers,attempts,saved,_=self.resolve(
            'other _adb-tls-connect._tcp 192.168.2.8:45678\n',reachable=False)
        time_now=[0.0]
        def sleep(seconds): time_now[0]+=seconds
        with patch.dict(select.__globals__,providers), \
                patch.object(module['subprocess'],'run',return_value=CompletedProcess([],0)):
            with self.assertRaisesRegex(module['Unavailable'],'KDE_NOT_REACHABLE'):
                select(timeout=1.0,sleep=sleep,clock=lambda:time_now[0])
        self.assertEqual(attempts,[])
        self.assertEqual(saved,[])

    def test_unreachable_identity_never_tries_stale_address(self):
        providers,attempts,saved,_=self.resolve('',reachable=False)
        with patch.dict(select.__globals__,providers):
            with self.assertRaisesRegex(module['Unavailable'],'KDE_NOT_REACHABLE'):
                select(timeout=0,clock=lambda:0)
        self.assertEqual(attempts,[]);self.assertEqual(saved,[])

    def test_other_phone_is_not_adopted(self):
        providers,attempts,saved,_=self.resolve('other _adb-tls-connect._tcp 192.168.2.8:45678\n')
        with patch.dict(select.__globals__,providers):
            with self.assertRaisesRegex(module['Unavailable'],'KDE_ADB_UNAVAILABLE'):
                select(timeout=0,clock=lambda:0)
        self.assertEqual(attempts,['192.168.2.7:5555']);self.assertEqual(saved,[])

    def test_mdns_presence_cannot_bypass_adb_pairing(self):
        providers,attempts,saved,target=self.resolve('ours _adb-tls-connect._tcp 192.168.2.7:45678\n',authorized=False)
        with patch.dict(select.__globals__,providers):
            with self.assertRaisesRegex(module['Unavailable'],'KDE_ADB_UNAVAILABLE'):
                select(timeout=0,clock=lambda:0)
        self.assertIn(target,attempts);self.assertEqual(saved,[])


if __name__=='__main__': unittest.main(verbosity=2)
