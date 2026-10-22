#!/usr/bin/env python3
"""Offline safety tests for guarded rollout; no NetworkManager mutation."""
import importlib.machinery
import importlib.util
from pathlib import Path
import unittest
import sys
sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[1]
path = ROOT / "pilot/wifi-portal-rollout.py"
loader = importlib.machinery.SourceFileLoader("portal_rollout", str(path))
spec = importlib.util.spec_from_loader(loader.name, loader)
p = importlib.util.module_from_spec(spec)
loader.exec_module(p)


class Contract(unittest.TestCase):
    def test_expected_baseline_has_no_portal_or_watcher(self):
        base = p.old_wifi_source()
        self.assertNotIn("    portal)\n", base)
        self.assertNotIn("    watch)\n", base)
        self.assertIn('cmd="${1:-status}"', base)

    def test_normalize_operator_experiment_preserves_baseline(self):
        base = p.old_wifi_source()
        live = base.replace(
            'cmd="${1:-status}"',
            'check_captive_portal() {\n    :\n}\n\ncmd="${1:-status}"', 1)
        live = live.replace('        ;;\n\n    forget)\n',
                            '        check_captive_portal\n        ;;\n\n'
                            '    watch)\n'
                            '        portal_watch_check() {\n'
                            '                check_captive_portal\n'
                            '        }\n'
                            '        portal_watch_check\n'
                            '        ;;\n\n    forget)\n', 1)
        self.assertEqual(p.normalize_live(live), base)

    def test_watch_nested_invocation_does_not_pass_as_connect_hook(self):
        base = p.old_wifi_source()
        live = base.replace(
            'cmd="${1:-status}"',
            'check_captive_portal() {\n    :\n}\n\ncmd="${1:-status}"', 1)
        live = live.replace(
            '    forget)\n',
            '    watch)\n                check_captive_portal\n        ;;\n\n    forget)\n', 1)
        with self.assertRaisesRegex(RuntimeError, 'portal call changed'):
            p.normalize_live(live)

    def test_unrelated_change_not_normalized_away(self):
        base = p.old_wifi_source()
        altered = base.replace("WIFI=ON", "WIFI=OTHER", 1)
        self.assertNotEqual(p.normalize_live(altered), base)


if __name__ == "__main__":
    unittest.main()
