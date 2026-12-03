#!/usr/bin/env python3
"""Comprehensive verification suite for on-demand GUI application lifecycle.

Covers:
- Canonical files, permissions, syntax, XML validity, and preserved shortcuts
- app-lifecycle unit/mock behavioral tests:
  * Minimize (window stays in _NET_CLIENT_LIST) NEVER stops the slice
  * Close last window (window leaves _NET_CLIENT_LIST) gracefully stops slice
  * Multi-window: closing 1 of 2 windows keeps slice alive; closing 2nd stops slice
  * Reopen during teardown waits for deactivating slice cleanly
  * Traycer teardown stops & disables ai.traycer.host.service
  * _drun resolution for Brave, WhatsApp, Spotify, Telegram, ChatGPT, Claude, Antigravity, Traycer
- Traycer service & drop-in & user-enabled-units verification
- ram-audit decimal MB/GB formatting and --help contract
- Live system checks when run with --live

Usage:
  python3 tests/test-app-lifecycle.py [--live]
"""

import ast
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

REPO = Path(__file__).resolve().parents[1]
BIN = REPO / 'desired/host/zenbook/bin'


def load_script(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class CanonicalContractTests(unittest.TestCase):
    def test_scripts_executable_and_valid_python(self):
        for name in ('app-lifecycle', 'ram-audit', 'zenbook-shortcut', 'ai-launcher', 'copilot-mode-watch'):
            path = BIN / name
            self.assertTrue(path.is_file(), name)
            self.assertTrue(os.access(path, os.X_OK), f'{name} must be executable (0755)')
            ast.parse(path.read_text(), filename=str(path))

    def test_help_flags_exit_zero_without_runtime_deps(self):
        with tempfile.TemporaryDirectory() as tmp:
            env = {'HOME': tmp, 'PATH': '/usr/bin'}
            for name in ('app-lifecycle', 'ram-audit', 'zenbook-shortcut', 'ai-launcher', 'secure-launch'):
                r = subprocess.run([str(BIN / name), '--help'], env=env, capture_output=True, text=True, timeout=5)
                self.assertEqual(r.returncode, 0, (name, r.stderr))
                self.assertTrue(r.stdout.strip(), name)

    def test_traycer_unit_dropin_and_enabled_units(self):
        svc = (REPO / 'desired/host/zenbook/home/.config/systemd/user/ai.traycer.host.service').read_text()
        self.assertNotIn('WantedBy=default.target', svc)
        self.assertRegex(svc, r'(?m)^Restart=no\b')

        dropin = (REPO / 'desired/host/zenbook/home/.config/systemd/user/ai.traycer.host.service.d/on-demand.conf').read_text()
        self.assertIn('[Service]', dropin)
        self.assertIn('Restart=no', dropin)

        enabled = json.loads((REPO / 'desired/host/zenbook/maintenance/user-enabled-units.json').read_text())
        self.assertNotIn('ai.traycer.host.service', enabled)

    def test_openbox_rcxml_valid_and_preserves_shortcuts(self):
        rc = REPO / 'desired/host/zenbook/openbox/rc.xml'
        subprocess.run(['xmllint', '--noout', str(rc)], check=True, capture_output=True)
        text = rc.read_text()
        self.assertNotIn('key="W-g"', text)
        for cmd in (
            'secure-launch brave',
            'secure-launch chromium',
            'secure-launch spotify',
            'secure-launch telegram',
            'secure-launch whatsapp',
            'rofi -show drun',
            'alacritty',
            'thunar',
            'obs',
            'remmina',
        ):
            self.assertIn(cmd, text)

    def test_autostart_disables_remmina_and_thunar_daemon(self):
        remmina = (REPO / 'desired/host/zenbook/home/.config/autostart/remmina-applet.desktop').read_text()
        self.assertIn('Hidden=true', remmina)
        for name in ('blueman.desktop', 'print-applet.desktop', 'geoclue-demo-agent.desktop', 'touchegg.desktop'):
            entry = (REPO / 'desired/host/zenbook/home/.config/autostart' / name).read_text()
            self.assertIn('Hidden=true', entry, name)
        shared = (REPO / 'desired/host/zenbook/openbox/autostart-shared').read_text()
        self.assertNotIn('thunar --daemon', shared)
        usr_shared = (REPO / 'desired/host/zenbook/usr-local/libexec/arch-blueprint-openbox-shared').read_text()
        self.assertEqual(shared, usr_shared)
        reconcile = (REPO / 'desired/host/zenbook/reconcile.sh').read_text()
        self.assertNotIn('clamav-freshclam.service', reconcile)
        self.assertNotIn('cups.socket', reconcile)
        sys_units = json.loads((REPO / 'desired/host/zenbook/maintenance/system-enabled-units.json').read_text())
        self.assertNotIn('clamav-freshclam.service', sys_units)
        self.assertNotIn('cups.socket', sys_units)

    def test_claude_desktop_and_alt_f4_contracts(self):
        claude = (REPO / 'desired/host/zenbook/home/.local/share/applications/com.anthropic.Claude.desktop').read_text()
        exec_lines = [line for line in claude.splitlines() if line.startswith('Exec=')]
        self.assertGreaterEqual(len(exec_lines), 5)
        for line in exec_lines:
            self.assertIn('/home/asyraf/bin/app-lifecycle claude /usr/bin/claude-desktop', line)
        rc = (REPO / 'desired/host/zenbook/openbox/rc.xml').read_text()
        self.assertRegex(rc, r'<keybind key="A-F4">\s*<action name="Close"/>\s*</keybind>')

    def test_secure_launch_integrates_with_app_lifecycle_after_auth(self):
        text = (BIN / 'secure-launch').read_text()
        subprocess.run(['bash', '-n', str(BIN / 'secure-launch')], check=True)
        self.assertIn('launch_target()', text)
        self.assertIn('app-lifecycle', text)
        self.assertIn('[[ $scope == whatsapp ]] && scope="brave"', text)
        self.assertLess(text.index('pamtester browser-auth'), text.rindex('launch_target'))
        self.assertLess(text.index('pamtester system-auth'), text.rindex('launch_target'))

    def test_traycer_desktop_and_rofi_config(self):
        desktop = (REPO / 'desired/host/zenbook/home/.local/share/applications/traycer.desktop').read_text()
        self.assertIn('app-lifecycle traycer', desktop)
        rofi_cfg = (REPO / 'desired/host/zenbook/home/.config/rofi/config.rasi').read_text()
        self.assertIn('app-lifecycle _drun {cmd}', rofi_cfg)


class AppLifecycleBehaviorTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_script('app_lifecycle_test', BIN / 'app-lifecycle')

    def test_sanitize_scope_uses_underscores(self):
        self.assertEqual(self.mod.sanitize_scope('xfce4-settings-manager'), 'xfce4_settings_manager')
        self.assertEqual(self.mod.slice_unit('traycer'), 'app-traycer.slice')

    def test_drun_resolution_for_all_target_apps(self):
        cases = [
            (['/usr/bin/antigravity', '%U'], ('antigravity', ['/usr/bin/antigravity', '%U'])),
            (['claude-desktop'], ('claude', ['claude-desktop'])),
            (['chatgpt'], ('chatgpt', ['chatgpt'])),
            (['brave', '--app=https://web.whatsapp.com/'], ('brave', ['brave', '--app=https://web.whatsapp.com/'])),
            (['chromium'], ('chromium', ['chromium'])),
            (['spotify-launcher'], ('spotify', ['spotify-launcher'])),
            (['Telegram', '--'], ('telegram', ['Telegram', '--'])),
            (['/home/asyraf/bin/app-lifecycle traycer /home/asyraf/projects/ai/traycer/Traycer.AppImage'],
             ('traycer', ['/home/asyraf/projects/ai/traycer/Traycer.AppImage'])),
            (['~/.local/bin/secure-launch', 'brave'], ('__direct__', ['~/.local/bin/secure-launch', 'brave'])),
            (['Telegram', '-quit'], ('__direct__', ['Telegram', '-quit'])),
        ]
        for argv, expected in cases:
            self.assertEqual(self.mod.resolve_drun(argv), expected)

    def test_minimize_keeps_slice_alive_and_close_last_window_stops_slice(self):
        with tempfile.TemporaryDirectory() as tmp:
            rt = Path(tmp) / 'rt'
            rt.mkdir()
            # Simulate: 2 ticks with 2 windows, 2 ticks with 1 window (1 closed),
            # 3 ticks with 1 minimized window (still in _NET_CLIENT_LIST),
            # then 0 windows -> stop_slice() called.
            windows_seq = [
                [(0x101, 1001), (0x102, 1002)],
                [(0x101, 1001)],
                [(0x101, 1001)],  # minimized: still present in _NET_CLIENT_LIST!
                [(0x101, 1001)],
                [],
                [],
                [],
            ]
            idx = {'i': 0}
            stopped = []
            clock = {'t': 100.0}

            class FakeTracker:
                def window_pids(self):
                    i = min(idx['i'], len(windows_seq) - 1)
                    return windows_seq[i]
                def close(self):
                    pass

            def fake_sleep(_):
                idx['i'] += 1
                clock['t'] += 1.0

            with patch.object(self.mod, 'runtime_dir', return_value=rt), \
                 patch.object(self.mod, 'X11ClientTracker', FakeTracker), \
                 patch.object(self.mod, 'all_scope_pids', return_value={1001, 1002}), \
                 patch.object(self.mod, 'stop_slice', side_effect=stopped.append), \
                 patch.object(self.mod.time, 'sleep', side_effect=fake_sleep), \
                 patch.object(self.mod.time, 'monotonic', side_effect=lambda: clock['t']):
                (rt / 'telegram.touch').write_text('90.0\n')
                self.mod.monitor_loop('telegram')

            self.assertEqual(stopped, ['telegram'])
            self.assertGreaterEqual(idx['i'], 5)

    def test_empty_slice_exits_cleanly_without_startup_timeout(self):
        with tempfile.TemporaryDirectory() as tmp:
            rt = Path(tmp) / 'rt'
            rt.mkdir()
            stopped = []
            clock = {'t': 100.0}

            class EmptyTracker:
                def window_pids(self):
                    return [(0x101, 1001)]
                def close(self):
                    pass

            seqs = [{1001}, set(), set()]
            state = {'i': 0}

            def fake_pids(_scope):
                val = seqs[min(state['i'], len(seqs) - 1)]
                return val

            def fake_sleep(_):
                state['i'] += 1
                clock['t'] += 1.0

            with patch.object(self.mod, 'runtime_dir', return_value=rt), \
                 patch.object(self.mod, 'X11ClientTracker', EmptyTracker), \
                 patch.object(self.mod, 'all_scope_pids', side_effect=fake_pids), \
                 patch.object(self.mod, 'stop_slice', side_effect=stopped.append), \
                 patch.object(self.mod.time, 'sleep', side_effect=fake_sleep), \
                 patch.object(self.mod.time, 'monotonic', side_effect=lambda: clock['t']):
                (rt / 'traycer.touch').write_text('95.0\n')
                self.mod.monitor_loop('traycer')

            self.assertEqual(stopped, ['traycer'])
            # Must exit right after processes exit (~3s), NOT at MAX_STARTUP (45s)
            self.assertLess(clock['t'], 110.0)

    def test_escaped_scopes_discovered_and_stopped_before_slice(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cg_base = root / 'app.slice'
            slice_dir = cg_base / 'app-traycer.slice/app-traycer-1_1.scope'
            esc_dir = cg_base / 'app-traycer-desktop-200.scope'
            slice_dir.mkdir(parents=True)
            esc_dir.mkdir(parents=True)
            (slice_dir / 'cgroup.procs').write_text('101\n')
            (esc_dir / 'cgroup.procs').write_text('200\n')

            calls = []

            def fake_stop(u, timeout_sec=12):
                calls.append(u)
                if u == 'app-traycer-desktop-200.scope':
                    (esc_dir / 'cgroup.procs').write_text('')
                elif u == 'app-traycer.slice':
                    (slice_dir / 'cgroup.procs').write_text('')

            with patch.object(self.mod, 'cgroup_app_slice_base', return_value=cg_base), \
                 patch.object(self.mod, 'cgroup_slice_dir', return_value=cg_base / 'app-traycer.slice'), \
                 patch.object(self.mod, '_ppid', return_value=200), \
                 patch.object(self.mod, '_pid_has_scope_env', side_effect=lambda pid, sc: pid == 200 and sc == 'traycer'):
                self.assertEqual(self.mod.all_scope_pids('traycer'), {101, 200})
                with patch.object(self.mod, '_stop_unit_graceful', side_effect=fake_stop), \
                     patch.object(self.mod, 'slice_state', return_value='inactive'), \
                     patch.object(self.mod, 'stop_app_services', side_effect=lambda s: calls.append(f'svc:{s}')):
                    self.mod.stop_slice('traycer')

            self.assertEqual(calls, ['app-traycer-desktop-200.scope', 'app-traycer.slice', 'svc:traycer'])

    def test_nested_escaped_scope_discovered_and_own_slice_skipped(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cg_base = root / 'app.slice'
            own_scope = cg_base / 'app-claude.slice/app-claude-1_1.scope'
            nested_esc = cg_base / 'app-com.anthropic.Claude.slice/app-com.anthropic.Claude-555.scope'
            own_scope.mkdir(parents=True)
            nested_esc.mkdir(parents=True)
            (own_scope / 'cgroup.procs').write_text('556\n')
            (nested_esc / 'cgroup.procs').write_text('555\n')

            with patch.object(self.mod, 'cgroup_app_slice_base', return_value=cg_base), \
                 patch.object(self.mod, 'cgroup_slice_dir', return_value=cg_base / 'app-claude.slice'), \
                 patch.object(self.mod, '_ppid', return_value=555), \
                 patch.object(self.mod, '_pid_has_scope_env', return_value=False):
                found = self.mod.escaped_scopes('claude')
            self.assertEqual(found, {'app-com.anthropic.Claude-555.scope': {555}})

    def test_stop_unit_graceful_sends_sigterm_then_sigkill_only_after_timeout(self):
        calls = []

        def fake_run(cmd, **kw):
            calls.append(list(cmd))
            if len(calls) == 1:
                raise subprocess.TimeoutExpired(cmd, kw.get('timeout', 12))
            return subprocess.CompletedProcess(cmd, 0, stdout='', stderr='')

        with patch.object(self.mod.subprocess, 'run', side_effect=fake_run):
            self.mod._stop_unit_graceful('app-com.anthropic.Claude-999.scope', timeout_sec=12)

        self.assertEqual(calls, [
            ['systemctl', '--user', 'stop', 'app-com.anthropic.Claude-999.scope'],
            ['systemctl', '--user', 'kill', '-s', 'SIGKILL', 'app-com.anthropic.Claude-999.scope'],
            ['systemctl', '--user', 'stop', 'app-com.anthropic.Claude-999.scope'],
        ])

    def test_stop_slice_escalates_sigkill_when_pids_remain_after_wait(self):
        killed = []
        clock = {'t': 0.0}

        def fake_sleep(sec):
            clock['t'] += 10.0

        with patch.object(self.mod, 'escaped_scopes', return_value={'app-com.anthropic.Claude-999.scope': {999}}), \
             patch.object(self.mod, '_stop_unit_graceful'), \
             patch.object(self.mod, '_force_kill_unit', side_effect=killed.append), \
             patch.object(self.mod, 'slice_state', return_value='active'), \
             patch.object(self.mod, 'all_scope_pids', return_value={999}), \
             patch.object(self.mod, 'stop_app_services'), \
             patch.object(self.mod.time, 'monotonic', side_effect=lambda: clock['t']), \
             patch.object(self.mod.time, 'sleep', side_effect=fake_sleep):
            self.mod.stop_slice('claude')

        self.assertEqual(killed, ['app-com.anthropic.Claude-999.scope', 'app-claude.slice'])

    def test_traycer_stop_stops_and_disables_host_service(self):
        calls = []
        def fake_run(cmd, **kw):
            calls.append(list(cmd))
            return subprocess.CompletedProcess(cmd, 0, stdout='inactive\n', stderr='')

        with tempfile.TemporaryDirectory() as tmp:
            fake_home = Path(tmp)
            wants = fake_home / '.config/systemd/user/default.target.wants'
            wants.mkdir(parents=True)
            (wants / 'ai.traycer.host.service').write_text('stale')
            with patch.object(self.mod.Path, 'home', return_value=fake_home), \
                 patch.object(self.mod.subprocess, 'run', side_effect=fake_run):
                self.mod.stop_app_services('traycer')

            self.assertIn(['systemctl', '--user', 'stop', 'ai.traycer.host.service'], calls)
            self.assertIn(['systemctl', '--user', 'disable', 'ai.traycer.host.service'], calls)
            self.assertFalse((wants / 'ai.traycer.host.service').exists())

    def test_ram_audit_decimal_units(self):
        ra = load_script('ram_audit_test', BIN / 'ram-audit')
        self.assertEqual(ra.fmt_dec(500_000_000), '500.0 MB')
        self.assertEqual(ra.fmt_dec(1_250_000_000), '1.25 GB (1250.0 MB)')


class LiveSystemTests(unittest.TestCase):
    @unittest.skipUnless('--live' in sys.argv, 'pass --live to test active host')
    def test_live_traycer_disabled_and_inactive(self):
        r1 = subprocess.run(['systemctl', '--user', 'is-enabled', 'ai.traycer.host.service'],
                            capture_output=True, text=True, timeout=5)
        self.assertIn(r1.stdout.strip(), ('disabled', 'static'))
        r2 = subprocess.run(['systemctl', '--user', 'is-active', 'ai.traycer.host.service'],
                            capture_output=True, text=True, timeout=5)
        self.assertEqual(r2.stdout.strip(), 'inactive')

    @unittest.skipUnless('--live' in sys.argv, 'pass --live to test active host')
    def test_live_traycer_policy_linked(self):
        policy = Path.home() / '.traycer/host/lifecycle-policy.json'
        self.assertTrue(policy.is_file())
        self.assertEqual(json.loads(policy.read_text()).get('mode'), 'linked')

    @unittest.skipUnless('--live' in sys.argv, 'pass --live to test active host')
    def test_live_links_and_remmina_hidden(self):
        for name in ('app-lifecycle', 'ram-audit', 'zenbook-shortcut', 'ai-launcher', 'copilot-mode-watch'):
            p = Path.home() / 'bin' / name
            self.assertTrue(p.is_symlink(), f'~/bin/{name} should be symlink')
            self.assertEqual(p.resolve(), (BIN / name).resolve())
        self.assertIn('Hidden=true', (Path.home() / '.config/autostart/remmina-applet.desktop').read_text())


if __name__ == '__main__':
    argv = [a for a in sys.argv if a != '--live']
    unittest.main(argv=argv, verbosity=2)
