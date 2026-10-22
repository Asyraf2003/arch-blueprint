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
sys.dont_write_bytecode = True
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
PATH = ROOT / "desired/host/zenbook/wifi-smart/portal"
loader = importlib.machinery.SourceFileLoader("portal_worker", str(PATH))
spec = importlib.util.spec_from_loader(loader.name, loader)
p = importlib.util.module_from_spec(spec)
loader.exec_module(p)


class Portal(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="portal-fixture-")
        self.addCleanup(tmp.cleanup)
        env = patch.dict(os.environ, {"XDG_RUNTIME_DIR": tmp.name, "DISPLAY": ":0"})
        env.start()
        self.addCleanup(env.stop)
        self.refresh = patch.object(p, "refresh_connectivity")
        self.refresh.start()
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

    def test_browser_failure_notifies_and_does_not_mark_handled(self):
        self.launch_mock.return_value = False
        p.event()
        self.notify_mock.assert_called_once()
        self.assertFalse(p.state_paths()[0].exists())

    def test_no_gui_session_defers_until_gui_is_available(self):
        with patch.dict(os.environ, {"DISPLAY": ""}):
            p.event()
        self.launch_mock.assert_not_called()
        p.event()
        self.launch_mock.assert_called_once()

    def test_link_is_printed_without_network_checks(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            p.portal_link()
        self.assertIn("LOGIN_URL=http://neverssl.com/", out.getvalue())
        self.assertIn("Open WiFi login", out.getvalue())


if __name__ == "__main__":
    unittest.main()
