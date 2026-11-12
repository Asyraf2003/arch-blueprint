#!/usr/bin/env python3
"""Fault-injected AP lifecycle tests. No real radio, profile or secret access."""
import copy
import importlib.machinery
import importlib.util
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
loader = importlib.machinery.SourceFileLoader('hotspot', str(ROOT/'desired/host/zenbook/bin/hotspot'))
spec = importlib.util.spec_from_loader(loader.name, loader)
h = importlib.util.module_from_spec(spec); loader.exec_module(h)
CAPS = '''Frequencies:
 * 2412.0 MHz [1] (20.0 dBm)
 * 5180.0 MHz [36] (20.0 dBm) (no IR)
valid interface combinations:
 * #{ managed, P2P-client } <= 2, #{ AP } <= 1, #{ P2P-device } <= 1,
   total <= 3, #channels <= 1
'''


class Fake:
    def __init__(self):
        self.conn = None; self.nic = None; self.running = False
        self.changes = []; self.fail = None; self.secret = ('zenbook', 'test-only-pass')
        self.net = dict(device='wlan0', station='wlan0', phy='0', uuid='original-uplink',
                        band='bg', channel=1, route={'dev': 'wlan0', 'gateway': '192.0.2.1'})

    def profile(self, state): return self.conn
    def uplink(self): return copy.deepcopy(self.net)
    def credentials(self, conn): return self.secret
    def configure(self, conn, state, name, password, band, ch):
        self.changes.append('configure'); self.conn = object(); self.secret = name, password
        if self.fail == 'uplink-before-create': self.net['uuid'] = 'foreign-uplink'
    def interface(self): return copy.deepcopy(self.nic)
    def active(self, state): return self.running
    def create(self, state, uplink):
        self.changes.append('create')
        self.nic = dict(phy='0', mac=state['mac'], origin='wlx'+state['mac'].replace(':',''),kind='AP', index=99, channel=1)
        if self.fail == 'create-partial': raise h.Unavailable('reply lost after creation')
        if self.fail == 'create-foreign':
            self.nic['mac'] = 'foreign'; self.nic['origin']='foreign'; raise h.Unavailable('foreign interface appeared')
    def ready(self,state):
        if self.fail=='udev': raise h.Unavailable('udev not ready')
    def forward_on(self,state,uplink,store): pass
    def forward_off(self,state): pass
    def up(self, state):
        self.changes.append('up'); self.running = True
        if self.fail == 'up-partial': raise h.Unavailable('activation reply lost')
        if self.fail == 'interrupt': raise KeyboardInterrupt()
    def verify(self, state, uplink):
        self.changes.append('verify')
        if self.fail == 'verify': raise h.Unavailable('uplink changed')
    def down(self, state):
        self.changes.append('down')
        if self.fail == 'down': raise h.Unavailable('deactivation failed')
        self.running = False
    def delete(self): self.changes.append('delete'); self.nic = None


class Hotspot(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='hotspot-fixture-'); self.addCleanup(self.tmp.cleanup)
        env = patch.dict(os.environ, XDG_STATE_HOME=self.tmp.name); env.start(); self.addCleanup(env.stop)
        self.store = h.Store(); self.lock = self.store.lock(); self.addCleanup(self.lock.close)
        self.native = Fake()

    def start(self, state=None, ask=lambda n,p:(n,p)):
        return h.start(self.native, self.store, state, ask)

    def test_channel_parser_real_iw_decimal_and_guards(self):
        self.assertEqual(h.channel('channel 1 (2412 MHz)', CAPS), ('bg', 1))
        for info in ('channel 36 (5180 MHz)', 'channel 1 (5955 MHz)', 'no channel'):
            with self.assertRaises(h.Unavailable): h.channel(info, CAPS)
        with self.assertRaises(h.Unavailable): h.channel('channel 1 (2412 MHz)', CAPS.replace('#{ AP }', '#{ P2P-GO }'))

    def test_secret_never_written_to_journal_and_uplink_preserved(self):
        net = copy.deepcopy(self.native.net)
        state = self.start()
        self.assertEqual(state['phase'], 'ON'); self.assertEqual(self.native.net, net)
        self.assertNotIn(self.native.secret[1], self.store.path.read_text())
        self.assertEqual(self.store.path.stat().st_mode & 0o777, 0o600)

    def test_same_active_settings_no_profile_write_or_reactivation(self):
        state = self.start(); self.native.changes.clear()
        self.start(state)
        self.assertEqual(self.native.changes, ['verify'])

    def test_enter_keeps_values_and_bad_input_has_no_mutation(self):
        with patch.object(sys.stdin, 'isatty', return_value=True), patch('builtins.input', return_value=''), patch.object(h.getpass, 'getpass', return_value=''):
            self.assertEqual(h.prompt('zenbook', 'existing-pass'), ('zenbook', 'existing-pass'))
        for name, password in [('x'*33, 'existing-pass'), ('zenbook','short')]:
            with self.assertRaises(h.Unavailable): self.start(ask=lambda n,p:(name,password))
        self.assertEqual(self.native.changes, []); self.assertIsNone(self.store.load())

    def test_no_tty_rejected_before_mutation(self):
        with patch.object(sys.stdin, 'isatty', return_value=False):
            with self.assertRaises(h.Unavailable): h.start(self.native,self.store,None)
        self.assertEqual(self.native.changes, [])

    def test_shortcut_requires_prior_cli_configuration(self):
        with self.assertRaisesRegex(h.Unavailable, 'hotspot on'):
            h.start(self.native, self.store, None, reuse=True)
        self.assertEqual(self.native.changes, [])
        self.assertIsNone(self.store.load())

    def test_shortcut_reuses_profile_without_configuration_or_prompt(self):
        state = self.start()
        h.stop(self.native, self.store, state)
        before = copy.deepcopy(self.native.secret)
        self.native.changes.clear()
        def forbidden_prompt(*_):
            self.fail('shortcut must not request credentials')
        result = h.start(self.native, self.store, state, ask=forbidden_prompt, reuse=True)
        self.assertEqual(result['phase'], 'ON')
        self.assertEqual(self.native.secret, before)
        self.assertEqual(self.native.changes, ['create', 'up', 'verify'])
        self.assertNotIn(before[1], self.store.path.read_text())

    def test_shortcut_refuses_channel_drift_without_network_mutation(self):
        state = self.start()
        h.stop(self.native, self.store, state)
        self.native.changes.clear()
        self.native.net['channel'] = 6
        with self.assertRaisesRegex(h.Unavailable, 'Kanal Wi-Fi'):
            h.start(self.native, self.store, state, reuse=True)
        self.assertEqual(self.native.changes, [])
        self.assertEqual(self.store.load()['phase'], 'OFF')

    def test_shortcut_active_state_does_not_restart_hotspot(self):
        state = self.start()
        self.native.changes.clear()
        result = h.start(self.native, self.store, state, reuse=True)
        self.assertEqual(result['phase'], 'ON')
        self.assertEqual(self.native.changes, ['verify'])

    def test_partial_creation_activation_verify_failure_cleans_owned_only(self):
        for failure in ('create-partial', 'up-partial', 'verify','udev'):
            with self.subTest(failure=failure):
                self.native = Fake(); self.native.fail = failure
                with self.assertRaises(h.Unavailable): self.start()
                self.assertIsNone(self.native.nic); self.assertFalse(self.native.running)
                self.assertEqual(self.store.load()['phase'],'OFF')

    def test_interrupt_also_cleans_ap(self):
        self.native.fail='interrupt'
        with self.assertRaises(KeyboardInterrupt): self.start()
        self.assertIsNone(self.native.nic); self.assertFalse(self.native.running)

    def test_foreign_interface_appearing_during_create_not_deleted(self):
        self.native.fail='create-foreign'
        with self.assertRaisesRegex(h.Unavailable,'RECOVERY_FAILED'): self.start()
        self.assertNotIn('delete',self.native.changes)
        self.assertEqual(self.native.nic['mac'],'foreign')
        self.assertEqual(self.store.load()['phase'],'RECOVERY_FAILED')

    def test_changed_uplink_before_create_refused(self):
        self.native.fail='uplink-before-create'
        with self.assertRaises(h.Unavailable): self.start()
        self.assertNotIn('create',self.native.changes)

    def test_off_idempotent_and_profile_retained(self):
        state=self.start(); conn=self.native.conn
        h.stop(self.native,self.store,state); self.native.changes.clear()
        h.stop(self.native,self.store,state)
        self.assertEqual(self.native.changes,[]); self.assertIs(self.native.conn,conn)
        self.assertEqual(state['phase'],'OFF')

    def test_foreign_boot_mac_phy_ifindex_are_not_taken_over(self):
        state=self.start()
        for key,value in [('boot','old-boot'),('mac','different'),('phy','99'),('ifindex',101)]:
            changed=copy.deepcopy(state); changed[key]=value; self.native.changes.clear()
            with self.assertRaises(h.Unavailable): h.stop(self.native,self.store,changed)
            self.assertEqual(self.native.changes,[])

    def test_reconfiguration_uses_existing_profile_and_no_uplink_write(self):
        state=self.start(); profile_uuid=state['uuid']; net=copy.deepcopy(self.native.net)
        self.native.changes.clear()
        updated=self.start(state,lambda n,p:('new-name','new-test-pass'))
        self.assertEqual(updated['uuid'],profile_uuid); self.assertEqual(self.native.net,net)
        self.assertEqual(self.native.changes[:3],['down','delete','configure'])

    def test_store_symlink_refused(self):
        self.store.path.symlink_to(Path(self.tmp.name)/'foreign')
        with self.assertRaises(h.Unavailable): h.Store()

    def test_nm_scan_mode_and_random_mac_keep_original_creation_identity(self):
        state=self.start();self.native.nic.update(kind='managed',mac='nm-randomized')
        self.assertTrue(h.owned(self.native,state))
        h.stop(self.native,self.store,state)
        self.assertIsNone(self.native.nic)

    def test_cleanup_failure_is_explicit_and_does_not_delete_active_link(self):
        self.native.fail='down'
        with patch.object(self.native,'verify',side_effect=h.Unavailable('failed verification')):
            with self.assertRaisesRegex(h.Unavailable,'RECOVERY_FAILED'): self.start()
        self.assertTrue(self.native.running)
        self.assertNotIn('delete',self.native.changes)
        self.assertEqual(self.store.load()['phase'],'RECOVERY_FAILED')


if __name__=='__main__': unittest.main()
