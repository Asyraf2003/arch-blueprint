#!/usr/bin/env python3
"""Fixture proofs for the captive portal UI worker; no Wi-Fi mutations."""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
import sys
from types import ModuleType, SimpleNamespace as Obj
sys.dont_write_bytecode = True
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
PATH = ROOT / "desired/host/zenbook/wifi-smart/portal"
loader = importlib.machinery.SourceFileLoader("portal_worker", str(PATH))
spec = importlib.util.spec_from_loader(loader.name, loader)
p = importlib.util.module_from_spec(spec)
loader.exec_module(p)
REAL_LAUNCH = p.launch_browser
REAL_REFRESH = p.refresh_connectivity


class Portal(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="portal-fixture-")
        self.addCleanup(tmp.cleanup)
        env = patch.dict(os.environ, {"XDG_RUNTIME_DIR": tmp.name, "DISPLAY": ":0"})
        env.start()
        self.addCleanup(env.stop)
        self.refresh = patch.object(p, "refresh_connectivity")
        self.refresh_mock = self.refresh.start()
        self.addCleanup(self.refresh.stop)
        self.launch = patch.object(p, "launch_browser", return_value=True)
        self.launch_mock = self.launch.start()
        self.addCleanup(self.launch.stop)
        self.notification = patch.object(p, "notify_failure")
        self.notify_mock = self.notification.start()
        self.addCleanup(self.notification.stop)
        self.status_value = {"key": "a|/active/1", "state": "portal"}
        self.status_patch = patch.object(p, "wifi_status", side_effect=lambda: self.status_value)
        self.status_patch.start()
        self.addCleanup(self.status_patch.stop)
        self.systemctl = patch.object(p.subprocess, "run",
                                      return_value=p.subprocess.CompletedProcess([],0))
        self.systemctl_mock = self.systemctl.start()
        self.addCleanup(self.systemctl.stop)

    def test_portal_opens_only_once_per_active_connection(self):
        p.event()
        p.event()
        self.launch_mock.assert_called_once()
        statefile, _ = p.state_paths()
        self.assertEqual(json.loads(statefile.read_text())["key"], "a|/active/1")
        self.assertEqual(statefile.stat().st_mode & 0o777, 0o600)

    def test_full_clears_previous_portal_and_allows_new_login(self):
        p.event()
        self.status_value = {"key": "a|/active/1", "state": "full"}
        p.event()
        self.status_value = {"key": "a|/active/1", "state": "portal"}
        p.event()
        self.assertEqual(self.launch_mock.call_count, 2)

    def test_network_change_opens_new_login_without_touching_old_tabs(self):
        p.event()
        self.status_value = {"key": "b|/active/2", "state": "portal"}
        p.event()
        self.assertEqual(self.launch_mock.call_count, 2)

    def test_unknown_state_never_launches(self):
        self.status_value = {"key": "a|/active/1", "state": "unknown"}
        with patch.object(p.time, "sleep"):
            p.event()
        self.launch_mock.assert_not_called()

    def test_no_active_wifi_clears_state_without_launch(self):
        p.event()
        self.status_value = None
        p.event()
        self.launch_mock.assert_called_once()
        self.assertFalse(p.state_paths()[0].exists())

    def test_browser_failure_notifies_once_and_requires_manual_retry(self):
        self.launch_mock.return_value = False
        p.event()
        self.notify_mock.assert_called_once()
        self.assertTrue(json.loads(p.state_paths()[0].read_text())["attempted"])
        p.event()
        self.launch_mock.assert_called_once()
        self.notify_mock.assert_called_once()

    def test_no_gui_session_defers_until_gui_is_available(self):
        with patch.dict(os.environ, {"DISPLAY": ""}):
            p.event()
        self.launch_mock.assert_not_called()
        p.event()
        self.launch_mock.assert_called_once()

    def test_manual_skip_locks_out_repeated_browser_open_for_same_wifi(self):
        p.skip()
        self.launch_mock.assert_not_called()
        statefile, _ = p.state_paths()
        skipped = statefile.with_name("skip.json")
        self.assertEqual(json.loads(skipped.read_text())["key"], "a|/active/1")
        self.assertEqual(skipped.stat().st_mode & 0o777, 0o600)
        p.event()
        self.launch_mock.assert_not_called()

    def test_skip_released_after_login_succeeds(self):
        p.skip()
        self.status_value = {"key": "a|/active/1", "state": "full"}
        p.event()
        self.status_value = {"key": "a|/active/1", "state": "portal"}
        p.event()
        self.launch_mock.assert_called_once()

    def test_skip_does_not_disarm_new_wifi_portal(self):
        p.skip()
        self.status_value = {"key": "b|/active/2", "state": "portal"}
        p.event()
        self.launch_mock.assert_called_once()

    def test_skip_not_allowed_on_full_internet(self):
        self.status_value = {"key": "a|/active/1", "state": "full"}
        p.skip()
        self.assertFalse(p.state_paths()[0].with_name("skip.json").exists())

    def test_healthy_duplicate_events_reuse_validation_until_expiry(self):
        self.status_value["state"] = "full"
        with patch.object(p, "clock", return_value=1000):
            p.event()
            p.event()
        self.refresh_mock.assert_called_once()
        with patch.object(p, "clock", return_value=1300):
            p.event()
        self.assertEqual(self.refresh_mock.call_count, 2)
        self.launch_mock.assert_not_called()

    def test_reconnection_forces_revalidation_even_with_fresh_cache(self):
        self.status_value["state"] = "full"
        with patch.object(p, "clock", return_value=1000):
            p.event()
            self.status_value["key"] = "a|/active/reconnected"
            p.event()
        self.assertEqual(self.refresh_mock.call_count, 2)

    def test_expired_full_validation_detects_new_portal_episode(self):
        self.status_value["state"] = "full"
        with patch.object(p, "clock", return_value=1000):
            p.event()
        def expired():
            self.status_value["state"] = "portal"
        self.refresh_mock.side_effect = expired
        with patch.object(p, "clock", return_value=1300):
            p.event()
        self.launch_mock.assert_called_once()

    def test_revalidation_after_login_clears_episode_and_skip(self):
        with patch.object(p, "clock", return_value=1000):
            p.event()
        self.refresh_mock.reset_mock()
        self.status_value["state"] = "full"
        with patch.object(p, "clock", return_value=1001):
            p.event()
        self.refresh_mock.assert_called_once()
        self.assertNotIn("attempted", json.loads(p.state_paths()[0].read_text()))

    def test_portal_rechecks_without_reopening_or_timing_out_login(self):
        with patch.object(p, "clock", return_value=1000):
            p.event()
        with patch.object(p, "clock", return_value=10000):
            p.event()
        self.assertEqual(self.refresh_mock.call_count, 2)
        self.launch_mock.assert_called_once()

    def test_unknown_state_does_not_split_the_same_login_episode(self):
        p.event()
        self.status_value["state"] = "unknown"
        with patch.object(p.time, "sleep"):
            p.event()
        self.status_value["state"] = "portal"
        p.event()
        self.launch_mock.assert_called_once()

    def test_attempt_is_journalled_before_launch_and_survives_worker_failure(self):
        def failed_launch():
            self.assertTrue(json.loads(p.state_paths()[0].read_text())["attempted"])
            raise OSError("worker interrupted after launch request")
        self.launch_mock.side_effect = failed_launch
        with self.assertRaises(OSError):
            p.event()
        p.event()
        self.launch_mock.assert_called_once()

    def test_manual_open_clears_skip_and_prevents_duplicate_automatic_tab(self):
        p.skip()
        p.open_login()
        p.event()
        self.launch_mock.assert_called_once()
        self.assertFalse(p.state_paths()[0].with_name("skip.json").exists())

    def test_legacy_successful_open_marker_is_honored(self):
        statefile, _ = p.state_paths()
        p.save_state(statefile, {"key": self.status_value["key"]})
        p.event()
        self.launch_mock.assert_not_called()

    def test_legacy_open_marker_survives_unknown_connectivity_during_upgrade(self):
        statefile, _ = p.state_paths()
        p.save_state(statefile, {"key": self.status_value["key"]})
        self.status_value["state"] = "unknown"
        with patch.object(p.time, "sleep"):
            p.event()
        self.status_value["state"] = "portal"
        p.event()
        self.launch_mock.assert_not_called()

    def test_unopened_validation_cache_cannot_suppress_v1_browser_after_rollback(self):
        for kind in ("full", "portal", "unknown"):
            with self.subTest(kind=kind), patch.dict(os.environ, {"DISPLAY": ""}), patch.object(p.time, "sleep"):
                self.status_value["state"] = kind
                p.event()
                saved = json.loads(p.state_paths()[0].read_text())
                self.assertNotIn("key", saved)
                self.assertEqual(saved["validated_key"], self.status_value["key"])

    def test_timed_out_browser_launch_is_not_retried(self):
        with patch.object(p, "launch_browser", wraps=REAL_LAUNCH):
            with patch.object(p.shutil, "which", side_effect=lambda name: "/bin/" + name):
                self.systemctl_mock.side_effect = p.subprocess.TimeoutExpired("systemd-run", 7)
                self.assertFalse(p.launch_browser())
        self.systemctl_mock.assert_called_once()

    def test_failed_nm_check_never_caches_stale_full_as_new_validation(self):
        self.status_value["state"] = "full"
        self.refresh_mock.side_effect = REAL_REFRESH
        self.systemctl_mock.return_value = p.subprocess.CompletedProcess([], 1)
        with self.assertRaisesRegex(RuntimeError, "validation failed"):
            p.event()
        self.assertFalse(p.state_paths()[0].exists())
        self.launch_mock.assert_not_called()

    def test_unsafe_portal_state_cannot_redirect_episode_journal(self):
        statefile, _ = p.state_paths()
        target = statefile.with_name("foreign")
        target.write_text("untouched")
        statefile.symlink_to(target)
        with self.assertRaisesRegex(RuntimeError, "unsafe portal state"):
            p.event()
        self.assertEqual(target.read_text(), "untouched")
        self.launch_mock.assert_not_called()

    def test_link_is_printed_without_network_checks(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            p.portal_link()
        self.assertIn("LOGIN_URL=http://neverssl.com/", out.getvalue())
        self.assertIn("Open WiFi login", out.getvalue())


class DualStackPortal(unittest.TestCase):
    def test_ipv6_full_suppresses_false_login_and_expiry_starts_one_episode(self):
        states={p.socket.AF_INET:2,p.socket.AF_INET6:4}
        enabled=[True]
        class Device:
            def get_iface(self):return 'wlan0'
            def get_state(self):return 100
            def get_active_connection(self):return Obj(get_uuid=lambda:'one',get_path=lambda:'/active/1')
            def get_connectivity(self,family):return states[family]
        nm=Obj(DeviceWifi=Device,DeviceState=Obj(ACTIVATED=100),ConnectivityState=Obj(FULL=4,PORTAL=2),
               Client=Obj(new=lambda _:Obj(get_devices=lambda:[Device()],connectivity_check_get_available=lambda:True,
                                           connectivity_check_get_enabled=lambda:enabled[0])))
        gi=ModuleType('gi');gi.require_version=lambda *_:None
        repository=ModuleType('gi.repository');repository.NM=nm
        with tempfile.TemporaryDirectory(prefix='portal-dual-stack-') as root, \
             patch.dict(os.environ,{'XDG_RUNTIME_DIR':root,'DISPLAY':':0'}), \
             patch.dict(sys.modules,{'gi':gi,'gi.repository':repository}), \
             patch.object(p,'refresh_connectivity'),patch.object(p,'clock',return_value=1000), \
             patch.object(p,'launch_browser',return_value=True) as launch:
            self.assertEqual(p.wifi_status()['state'],'full')
            p.event();launch.assert_not_called()
            states[p.socket.AF_INET6]=0
            p.event();p.event();self.assertEqual(launch.call_count,1)
            states[p.socket.AF_INET6]=4;p.event()
            states[p.socket.AF_INET6]=0;p.event()
            self.assertEqual(launch.call_count,2)
            enabled[0]=False;states[p.socket.AF_INET6]=4
            self.assertEqual(p.wifi_status()['state'],'unknown')


if __name__ == "__main__":
    unittest.main()
