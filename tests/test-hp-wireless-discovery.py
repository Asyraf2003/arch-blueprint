#!/usr/bin/env python3
"""Phone identity and changed-port recovery; all providers are isolated mocks."""
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch
from subprocess import CompletedProcess, TimeoutExpired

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
                       read_adb_serial=lambda:None,
                       kde_ip=lambda _: '192.168.2.7' if reachable else None,
                       avahi_kde_ip=lambda _: None,
                       connected=connected,run_adb=lambda *a: services,
                       avahi_mdns=lambda: [],save_endpoint=saved.append)
        return providers,attempts,saved,target

    def test_avahi_parses_real_poco_output_without_confusing_other_services(self):
        raw=('+;wlp98s0;IPv4;adb-596a2e8-UToCZb;_adb-tls-connect._tcp;local\n'
             '=;wlp98s0;IPv6;adb-596a2e8-UToCZb;_adb-tls-connect._tcp;local;'
             'Android-4.local;fe80::abcd;35771\n'
             '=;wlp98s0;IPv4;adb-596a2e8-UToCZb;_adb-tls-connect._tcp;local;'
             'Android-4.local;192.168.11.45;35771;"api=36.0"\n'
             '=;wlp98s0;IPv4;fake;_adb-tls-pairing._tcp;local;'
             'Android-5.local;192.168.11.99;36766\n')
        with patch.object(module['shutil'],'which',return_value='/usr/bin/avahi-browse'), \
                patch.object(module['subprocess'],'run',return_value=CompletedProcess([],0,raw,'')) as invoke:
            self.assertEqual(module['avahi_mdns'](),[('adb-596a2e8-UToCZb','192.168.11.45:35771')])
        self.assertEqual(invoke.call_args.args[0],
                         ['avahi-browse','-r','-p','-t','_adb-tls-connect._tcp'])

    def test_avahi_provider_failure_is_not_confused_with_empty_adb_service_list(self):
        with patch.object(module['shutil'],'which',return_value=None), \
                patch.object(module['subprocess'],'run') as invoke:
            with self.assertRaisesRegex(module['Unavailable'],'AVAHI_PROVIDER_MISSING'):
                module['avahi_mdns']()
        invoke.assert_not_called()
        with patch.object(module['shutil'],'which',return_value='/usr/bin/avahi-browse'), \
                patch.object(module['subprocess'],'run',side_effect=TimeoutExpired('avahi-browse',4)):
            with self.assertRaisesRegex(module['Unavailable'],'AVAHI_PROVIDER_TIMEOUT'):
                module['avahi_mdns']()
        with patch.object(module['shutil'],'which',return_value='/usr/bin/avahi-browse'), \
                patch.object(module['subprocess'],'run',return_value=CompletedProcess([],1,'',"avahi-browse: invalid option -- '4'")):
            with self.assertRaisesRegex(module['Unavailable'],'AVAHI_PROVIDER_ERROR.*invalid option'):
                module['avahi_mdns']()
        with patch.object(module['shutil'],'which',return_value='/usr/bin/avahi-browse'), \
                patch.object(module['subprocess'],'run',return_value=CompletedProcess([],0,'','')):
            self.assertEqual(module['avahi_mdns'](),[])

    def test_provider_failure_diagnosis_preserves_kde_identity_and_avoids_wrong_adb_claim(self):
        providers,attempts,saved,_=self.resolve('',authorized=False)
        providers['avahi_mdns']=lambda: (_ for _ in ()).throw(
            module['Unavailable']('AVAHI_PROVIDER_ERROR: invalid option'))
        with patch.dict(select.__globals__,providers):
            with self.assertRaisesRegex(module['Unavailable'],
                                        'KDE_ADB_PROVIDER_FAILED.*AVAHI_PROVIDER_ERROR'):
                select(timeout=0,clock=lambda:0)
        self.assertEqual(attempts,['192.168.2.7:5555'])
        self.assertEqual(saved,[])

    def test_empty_adb_mdns_uses_avahi_but_only_bound_kde_ip_and_adb_tls(self):
        providers,attempts,saved,_=self.resolve('',authorized=True)
        providers['avahi_mdns']=lambda: [('other','192.168.2.8:35771'),('ours','192.168.2.7:45678')]
        with patch.dict(select.__globals__,providers):
            self.assertEqual(select(timeout=0,clock=lambda:0),'192.168.2.7:45678')
        self.assertEqual(attempts,['192.168.2.7:5555','192.168.2.7:45678'])
        self.assertEqual(saved,['192.168.2.7:45678'])

    def test_avahi_is_discovery_only_and_does_not_bypass_adb_auth(self):
        providers,attempts,saved,_=self.resolve('',authorized=False)
        providers['avahi_mdns']=lambda: [('ours','192.168.2.7:45678')]
        with patch.dict(select.__globals__,providers):
            with self.assertRaisesRegex(module['Unavailable'],'autentikasi/koneksi belum berhasil'):
                select(timeout=0,clock=lambda:0)
        self.assertEqual(attempts,['192.168.2.7:5555','192.168.2.7:45678'])
        self.assertEqual(saved,[])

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
            with self.assertRaisesRegex(module['Unavailable'],'KDE_ADB_IDENTITY_MISMATCH'):
                select(timeout=0,clock=lambda:0)
        self.assertEqual(attempts,['192.168.2.7:5555']);self.assertEqual(saved,[])

    def test_mdns_presence_cannot_bypass_adb_pairing(self):
        providers,attempts,saved,target=self.resolve('ours _adb-tls-connect._tcp 192.168.2.7:45678\n',authorized=False)
        with patch.dict(select.__globals__,providers):
            with self.assertRaisesRegex(module['Unavailable'],'KDE_ADB_UNAVAILABLE'):
                select(timeout=0,clock=lambda:0)
        self.assertIn(target,attempts);self.assertEqual(saved,[])


    def test_late_avahi_advertisement_is_retried_without_new_pairing(self):
        providers,attempts,saved,target=self.resolve('',authorized=True)
        now=[0.0];calls=[]
        def sleep(seconds): now[0]+=seconds
        def avahi():
            calls.append(now[0])
            return [] if len(calls)<3 else [('ours',target)]
        providers['avahi_mdns']=avahi
        with patch.dict(select.__globals__,providers):
            self.assertEqual(select(timeout=1.5,sleep=sleep,clock=lambda:now[0]),target)
        self.assertGreaterEqual(len(calls),3)
        self.assertEqual(saved,[target])
        self.assertEqual(attempts,['192.168.2.7:5555',target])

    def test_adb_port_visible_before_transport_ready_is_retried(self):
        providers,attempts,saved,target=self.resolve('',authorized=False)
        now=[0.0]
        def sleep(seconds): now[0]+=seconds
        def connect(value):
            attempts.append(value)
            return value == target and attempts.count(target)>=2
        providers['connected']=connect
        providers['avahi_mdns']=lambda:[('ours',target)]
        with patch.dict(select.__globals__,providers):
            self.assertEqual(select(timeout=2.5,sleep=sleep,clock=lambda:now[0]),target)
        self.assertEqual(attempts,['192.168.2.7:5555',target,target])
        self.assertEqual(saved,[target])

    def test_lost_mdns_advertisement_retains_fresh_port_not_stale_fallback(self):
        providers,attempts,saved,target=self.resolve('',authorized=False)
        now=[0.0];reads=[0]
        def sleep(seconds): now[0]+=seconds
        def visible():
            reads[0]+=1
            return [('ours',target)] if reads[0]==1 else []
        def connect(value):
            attempts.append(value)
            return value==target and attempts.count(target)>=2
        providers['avahi_mdns']=visible
        providers['connected']=connect
        with patch.dict(select.__globals__,providers):
            self.assertEqual(select(timeout=1.5,sleep=sleep,clock=lambda:now[0]),target)
        self.assertEqual(attempts,['192.168.2.7:5555',target,target])
        self.assertEqual(saved,[target])

    def test_known_authorized_port_retries_after_transient_adbd_startup_without_mdns(self):
        providers,attempts,saved,_=self.resolve('',authorized=False)
        now=[0.0]
        def sleep(seconds): now[0]+=seconds
        def connect(value):
            attempts.append(value)
            return value == '192.168.2.7:5555' and attempts.count(value)>=2
        providers['connected']=connect
        with patch.dict(select.__globals__,providers):
            self.assertEqual(select(timeout=1.5,sleep=sleep,clock=lambda:now[0]),
                             '192.168.2.7:5555')
        self.assertEqual(attempts,['192.168.2.7:5555']*2)
        self.assertEqual(saved,['192.168.2.7:5555'])

    def test_no_advertisement_is_misreported_neither_as_debugging_off_nor_as_kde_failure(self):
        providers,attempts,saved,_=self.resolve('',authorized=False)
        now=[0.0];checks=[]
        def sleep(seconds): now[0]+=seconds
        def avahi():
            checks.append(now[0])
            return []
        providers['avahi_mdns']=avahi
        with patch.dict(select.__globals__,providers):
            with self.assertRaisesRegex(module['Unavailable'],'KDE_ADB_DISCOVERY_MISSING'):
                select(timeout=1.0,sleep=sleep,clock=lambda:now[0])
        self.assertGreaterEqual(len(checks),2)
        self.assertGreaterEqual(attempts.count('192.168.2.7:5555'),2)
        self.assertTrue(all(x == '192.168.2.7:5555' for x in attempts))
        self.assertEqual(saved,[])

    def test_bound_serial_follows_late_advertisement_past_gateway_ip(self):
        for provider in ('adb', 'avahi'):
            with self.subTest(provider=provider):
                providers,attempts,saved,target=self.resolve('')
                now=[0.0]
                gateway='192.168.2.1'
                foreign='adb-other123-Ab12Cd'
                bound='adb-596a2e8-Xy34Za'
                def advertise():
                    rows=[(foreign,gateway+':35357')]
                    return rows+[(bound,target)] if now[0]>=.6 else rows
                def adb(*args):
                    if provider=='adb' and args==('mdns','services'):
                        return '\n'.join(f'{name} _adb-tls-connect._tcp {endpoint}'
                                         for name,endpoint in advertise())
                    return ''
                providers.update(kde_ip=lambda _:gateway,read_adb_serial=lambda:'596a2e8',run_adb=adb)
                if provider=='avahi':
                    providers['avahi_mdns']=advertise
                with patch.dict(select.__globals__,providers):
                    self.assertEqual(select(timeout=1,clock=lambda:now[0],
                                            sleep=lambda seconds:now.__setitem__(0,now[0]+seconds)),target)
                self.assertEqual(attempts,[gateway+':5555',target])
                self.assertEqual(saved,[target])

    def test_bound_serial_reuses_authorized_transport_with_empty_discovery(self):
        providers,attempts,saved,_=self.resolve('')
        serial='adb-596a2e8-UToCZb._adb-tls-connect._tcp'
        def adb(*args):
            if args==('devices','-l'):
                return serial+' device\n'
            if args==('-s',serial,'get-state'):
                return 'device\n'
            return ''
        providers.update(read_adb_serial=lambda:'596a2e8',run_adb=adb)
        with patch.dict(select.__globals__,providers):
            self.assertEqual(select(timeout=0,clock=lambda:0),serial)
        self.assertEqual(attempts,[])
        self.assertEqual(saved,[])

    def test_avahi_kde_ip_real_parser_returns_only_bound_device_ipv4(self):
        dev='d3ff6f8a73ad439f9aabea4b14a8efab'
        raw=('=;wlp98s0;IPv6;'+dev+';_kdeconnect._udp;local;Android.local;fe80::1;1716\n'
             '=;wlp98s0;IPv4;other;_kdeconnect._udp;local;x.local;10.0.0.9;1716\n'
             '=;wlp98s0;IPv4;'+dev+';_kdeconnect._udp;local;Android.local;172.30.20.113;1716;\"id=x\"\n')
        with patch.object(module['shutil'],'which',return_value='/usr/bin/avahi-browse'), \
                patch.object(module['subprocess'],'run',return_value=CompletedProcess([],0,raw,'')):
            self.assertEqual(module['avahi_kde_ip'](dev),'172.30.20.113')
            self.assertIsNone(module['avahi_kde_ip']('f'*32))
        with patch.object(module['shutil'],'which',return_value=None):
            self.assertIsNone(module['avahi_kde_ip'](dev))

    def test_gateway_kde_ip_uses_avahi_direct_ip_for_bound_device_port(self):
        providers,attempts,saved,_=self.resolve('',authorized=False)
        providers['read_endpoint']=lambda:'192.168.11.12:46507'
        providers['kde_ip']=lambda _:'192.168.11.1'
        providers['avahi_kde_ip']=lambda _:'192.168.11.22'
        providers['connected']=lambda v:(attempts.append(v),v=='192.168.11.22:46507')[1]
        with patch.dict(select.__globals__,providers):
            self.assertEqual(select(timeout=0,clock=lambda:0),'192.168.11.22:46507')
        self.assertEqual(attempts,['192.168.11.22:46507'])
        self.assertEqual(saved,['192.168.11.22:46507'])


    def test_recover_enables_tcpip_heals_kde_and_saves_endpoint(self):
        calls=[]; saved=[]; healed=[]
        def fake_adb(*args):
            calls.append(args)
            if args==('devices','-l'):
                return '596a2e8 device usb:6-1 model:24069PC21G\n'
            if args==('-s','596a2e8','tcpip','5555'):
                return 'restarting in TCP mode port: 5555\n'
            return ''
        providers=dict(
            run_adb=fake_adb,
            read_adb_serial=lambda:'596a2e8',
            phone_wifi_ip=lambda s:'172.30.20.113',
            heal_kde_android=lambda s,wake=False:healed.append((s,wake)),
            connected=lambda addr:addr=='172.30.20.113:5555',
            save_endpoint=saved.append,
        )
        import contextlib, io
        with patch.object(module['shutil'],'which',return_value='/usr/bin/adb'), \
                patch.dict(module['recover'].__globals__,providers), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            module['recover'](sleep=lambda _:None)
        self.assertIn(('-s','596a2e8','tcpip','5555'),calls)
        self.assertEqual(healed,[('596a2e8',True)])
        self.assertEqual(saved,['172.30.20.113:5555'])
        self.assertIn('HP_RECOVER=READY',out.getvalue())
        self.assertIn('Kabel USB sudah boleh dicabut',out.getvalue())

    def test_recover_without_adb_prints_clear_two_path_guide(self):
        providers=dict(
            run_adb=lambda *a:'',
            read_adb_serial=lambda:'596a2e8',
            bound_transport=lambda _:None,
        )
        with patch.object(module['shutil'],'which',return_value='/usr/bin/adb'), \
                patch.dict(module['recover'].__globals__,providers):
            with self.assertRaisesRegex(module['Unavailable'],r'(?s)hp recover.*Wireless debugging'):
                module['recover'](sleep=lambda _:None)


    def test_heal_kde_android_sets_clipboard_and_hyperos_ops_and_restarts_on_wake(self):
        with patch.object(module['subprocess'],'run',return_value=CompletedProcess([],0,'','')) as invoke:
            module['heal_kde_android']('172.30.20.113:5555',wake=True)
        cmd=invoke.call_args.args[0]
        self.assertEqual(cmd[:4],['adb','-s','172.30.20.113:5555','shell'])
        script=cmd[4]
        for snippet in ('READ_LOGS','SYSTEM_ALERT_WINDOW','READ_CLIPBOARD',
                        '10008 allow','10021 allow','adb_allowed_connection_time 0',
                        'am force-stop org.kde.kdeconnect_tp'):
            self.assertIn(snippet,script)
        source=(ROOT/'desired/host/zenbook/bin/hp-wireless').read_text()
        self.assertNotIn('--no-clipboard-autosync',source)


if __name__=='__main__': unittest.main(verbosity=2)
