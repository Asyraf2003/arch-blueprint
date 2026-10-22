#!/usr/bin/env python3
"""Offline checks for the upgrade source, no writes to the live machine."""
import importlib.machinery
import importlib.util
from pathlib import Path
import sys
import unittest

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

    def test_noncanonical_openbox_hook_is_rejected(self):
        original=u.ANCHOR+'systemctl --user start blueprint-wifi-portal.service\n'
        with self.assertRaisesRegex(RuntimeError,'unknown portal hook'):
            u.desired_openbox(original)

    def test_expected_asset_boundary_is_eight_existing_paths(self):
        expected=u.owned_paths()
        self.assertEqual(len(expected),8)
        self.assertIn(str(Path.home()/'bin/.wifi-smart/helper'),expected)
        self.assertIn(str(Path.home()/'.config/systemd/user/blueprint-wifi-portal.service'),expected)

    def test_native_wake_safety_net_exists_without_new_loop(self):
        service=(u.BUNDLE/'blueprint-wifi-smart.service').read_text()
        self.assertIn('ExecStartPre=-/usr/bin/systemctl --user --no-block start blueprint-wifi-portal.service',service)
        self.assertIn('ExecStart=%h/bin/.wifi-smart/helper tick',service)


if __name__=='__main__':
    unittest.main()
