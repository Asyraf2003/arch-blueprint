#!/usr/bin/env python3
"""Offline checks for the upgrade source, no writes to the live machine."""
import importlib.machinery
import importlib.util
import json
from pathlib import Path
import tempfile
import sys
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
src=ROOT/'pilot/wifi-portal-upgrade.py'
loader=importlib.machinery.SourceFileLoader('wifi_upgrade',str(src))
spec=importlib.util.spec_from_loader(loader.name,loader)
u=importlib.util.module_from_spec(spec);loader.exec_module(u)


class Upgrade(unittest.TestCase):
    def test_old_cli_reconstruction_preserves_every_other_command(self):
        new=u.SRC_WIFI.read_text()
        old=u.old_wifi_source()
        self.assertIn('link|open)',old)
        self.assertNotIn('link|open|skip)',old)
        self.assertIn('wifi portal [open]',old)
        self.assertEqual(
            old.replace('link|open)','link|open|skip)',1)
               .replace('wifi portal [open]','wifi portal [open|skip]'),
            new)

    def test_openbox_addition_preserves_existing_startup(self):
        original=u.ANCHOR+'# personal desktop hook\n'+u.MARKER+'echo ready\n'
        changed=u.desired_openbox(original)
        self.assertIn('blueprint-wifi-portal.service',changed)
        self.assertIn('# personal desktop hook',changed)
        self.assertIn('echo ready',changed)
        self.assertEqual(u.desired_openbox(changed),changed)

    def test_additional_body_help_copy_still_refuses_unknown_drift(self):
        with tempfile.TemporaryDirectory() as temp:
            source=Path(temp)/'wifi'
            source.write_text(u.SRC_WIFI.read_text()+'\n# wifi portal [open|skip]\n')
            with patch.object(u,'SRC_WIFI',source):
                with self.assertRaisesRegex(RuntimeError,'unexpected portal help definition'):
                    u.old_wifi_source()

    def test_noncanonical_openbox_hook_is_rejected(self):
        original=u.ANCHOR+'systemctl --user start blueprint-wifi-portal.service\n'
        with self.assertRaisesRegex(RuntimeError,'unknown portal hook'):
            u.desired_openbox(original)

    def test_existing_canonical_hook_after_other_startup_is_preserved_byte_for_byte(self):
        original=u.ANCHOR+u.MARKER+'echo native-input-ready\n'+u.openbox_addition()+'echo desktop-ready\n'
        self.assertEqual(u.desired_openbox(original),original)

    def test_duplicate_known_hook_is_rejected(self):
        original=u.ANCHOR+u.openbox_addition()+u.openbox_addition()
        with self.assertRaisesRegex(RuntimeError,'unknown portal hook'):u.desired_openbox(original)

    def test_hook_before_environment_import_is_rejected(self):
        original=u.openbox_addition()+u.ANCHOR
        with self.assertRaisesRegex(RuntimeError,'unknown portal hook'):u.desired_openbox(original)

    def test_expected_asset_boundary_is_eight_existing_paths(self):
        expected=u.owned_paths()
        self.assertEqual(len(expected),8)
        self.assertIn(str(Path.home()/'bin/.wifi-smart/helper'),expected)
        self.assertIn(str(Path.home()/'.config/systemd/user/blueprint-wifi-portal.service'),expected)

    def test_native_wake_safety_net_exists_without_new_loop(self):
        service=(u.BUNDLE/'blueprint-wifi-smart.service').read_text()
        self.assertIn('ExecStartPre=-/usr/bin/systemctl --user --no-block start blueprint-wifi-portal.service',service)
        self.assertIn('ExecStart=%h/bin/.wifi-smart/helper tick',service)


class GuardedUpgrade(unittest.TestCase):
    def setUp(self):
        temp=tempfile.TemporaryDirectory(prefix='wifi-upgrade-fixture-');self.addCleanup(temp.cleanup)
        self.root=Path(temp.name)
        for directory in ('bin/.wifi-smart','state','live','snapshot'):(self.root/directory).mkdir(parents=True,exist_ok=True)
        for name,path in (('LIVE_WIFI',self.root/'live/wifi'),('LIVE_OPENBOX',self.root/'live/autostart'),('LATEST',self.root/'state/latest.json'),('ROLL',self.root/'rollout')):
            p=patch.object(u,name,path);p.start();self.addCleanup(p.stop)
        home=patch.object(Path,'home',return_value=self.root);home.start();self.addCleanup(home.stop)
        self.flag=self.root/'bin/.wifi-smart/disabled'
        u.LIVE_WIFI.write_bytes(u.SRC_WIFI.read_bytes());u.LIVE_OPENBOX.write_bytes(b'current startup\n')
        u.LATEST.write_text(json.dumps(dict(after={'owned':'hash'},backup='previous')))

    def test_upgrade_hold_verifies_files_without_enabling_automatic_handover(self):
        old_receipt=u.LATEST.read_bytes();calls=[]
        def run(*args):
            calls.append(args)
            if args[-1]=='apply':u.LATEST.write_text(json.dumps(dict(after={'owned':'hash-v2'},backup='new-backup')))
        with patch.object(u,'preflight',return_value=(u.LIVE_WIFI.read_bytes(),old_receipt,u.LIVE_OPENBOX.read_bytes(),u.LIVE_OPENBOX.read_bytes())), \
             patch.object(u,'owned_paths',return_value={'owned'}),patch.object(u,'run',side_effect=run), \
             patch.object(u,'write',wraps=u.write) as write:
            snapshot=u.apply(hold=True)
        self.assertTrue((snapshot/'manifest.json').is_file())
        self.assertFalse(any(args[-1]=='enable' for args in calls))
        self.assertTrue(any(args[-1]=='verify' for args in calls))
        write.assert_not_called()

    def test_rollback_restores_previous_automation_intent_and_removes_upgrade_hold(self):
        snapshot=self.root/'snapshot'
        (snapshot/'wifi.before').write_bytes(b'previous wifi\n')
        (snapshot/'openbox.before').write_bytes(b'previous startup\n')
        (snapshot/'receipt.before').write_bytes(b'previous receipt\n')
        (snapshot/'manifest.json').write_text(json.dumps(dict(wifi_mode=0o755,openbox_mode=0o755,openbox_new='current startup\n',reconcile_backup='previous')))
        self.flag.write_text('upgrade hold\n')
        with patch.object(u,'run') as run:u.rollback(snapshot)
        self.assertFalse(self.flag.exists())
        self.assertEqual(u.LIVE_WIFI.read_bytes(),b'previous wifi\n')
        self.assertEqual(u.LIVE_OPENBOX.read_bytes(),b'previous startup\n')
        run.assert_any_call('systemctl','--user','enable',u.GATE)
        run.assert_any_call('systemctl','--user','start',u.GATE)


if __name__=='__main__':
    unittest.main()
