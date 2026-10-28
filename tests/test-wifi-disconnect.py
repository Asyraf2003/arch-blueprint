#!/usr/bin/env python3
"""Disconnect safety contracts; no real NetworkManager or radio is touched."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Disconnect(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        for name in ('bash', 'awk'):
            (self.root / name).symlink_to(shutil.which(name))
        provider = self.root / 'nmcli'
        provider.write_text('#!' + sys.executable + '\n' + '''import json, os, sys
with open(os.environ['LOG'], 'a') as f: f.write(json.dumps(sys.argv[1:])+'\\n')
if sys.argv[-1] == 'status':
    print(os.environ.get('DEVICES', ''), end='')
sys.exit(int(os.environ.get('FAIL', '0')))
''')
        provider.chmod(0o755)
        self.env = {'PATH': str(self.root), 'HOME': str(self.root), 'LOG': str(self.root/'calls'), 'LC_ALL': 'C'}

    def invoke(self, *args, devices='', fail=0):
        return subprocess.run([str(ROOT/'desired/host/zenbook/bin/wifi'), 'disconnect', *args],
                              env={**self.env, 'DEVICES': devices, 'FAIL': str(fail)},
                              capture_output=True, text=True, timeout=5)

    def calls(self):
        p=self.root/'calls'
        return [json.loads(x) for x in p.read_text().splitlines()] if p.exists() else []

    def test_single_radio_uses_discovered_name(self):
        self.assertEqual(self.invoke(devices='lo:loopback\nwlan7:wifi\n').returncode, 0)
        self.assertEqual(self.calls()[-1], ['device','disconnect','wlan7'])

    def test_old_host_name_remains_supported(self):
        self.assertEqual(self.invoke(devices='wlp98s0:wifi\n').returncode, 0)
        self.assertEqual(self.calls()[-1][-1], 'wlp98s0')

    def test_absent_or_ambiguous_radio_never_mutates(self):
        for devices in ('lo:loopback\n', 'wlan0:wifi\nwlan1:wifi\n'):
            self.assertEqual(self.invoke(devices=devices).returncode, 2)
        self.assertTrue(all(call[-1]=='status' for call in self.calls()))

    def test_explicit_device_must_be_wifi(self):
        devices='eth0:ethernet\nwlan0:wifi\nwlan1:wifi\n'
        self.assertEqual(self.invoke('eth0',devices=devices).returncode, 2)
        self.assertEqual(self.invoke('wlan1',devices=devices).returncode, 0)
        self.assertEqual(self.calls()[-1], ['device','disconnect','wlan1'])

    def test_failed_discovery_is_not_empty_success(self):
        self.assertEqual(self.invoke(fail=37).returncode, 37)
        self.assertEqual(len(self.calls()), 1)

    def test_extra_arguments_fail_before_provider(self):
        self.assertEqual(self.invoke('wlan0','extra').returncode, 2)
        self.assertEqual(self.calls(), [])


if __name__ == '__main__': unittest.main()
