#!/usr/bin/env python3
"""Focused Xvfb + D-Bus + Dunst tests for Alacritty-style notifications and Wi-Fi portal click."""
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import textwrap
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
DUNSTRC = ROOT / 'desired/host/zenbook/dunst/dunstrc'
PORTAL = ROOT / 'desired/host/zenbook/wifi-smart/portal'
PORTAL_MIRROR = ROOT / 'desired/host/zenbook/home/bin/.wifi-smart/portal'
AUTO_PORTAL = ROOT / 'desired/host/zenbook/home/bin/.wifi-smart/auto-portal'
AUTOSTART = ROOT / 'desired/host/zenbook/openbox/autostart'
MANAGE = ROOT / 'desired/host/zenbook/maintenance/manage.py'


def load_module(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class TestAlacrittyDunstContracts(unittest.TestCase):
    def test_dunstrc_alacritty_style_and_no_resident_daemon(self):
        text = DUNSTRC.read_text()
        for expected in (
            'origin = top-center',
            'width = (0, 304)',
            'height = (0, 48)',
            'font = "DejaVu Sans Mono 10"',
            'format = "%s\\n%b"',
            'icon_position = off',
            'show_indicators = false',
            'background = "#000000"',
            'foreground = "#eaeaea"',
            'corner_radius = 0',
            'browser = /usr/bin/brave --password-store=basic --new-tab',
            'mouse_left_click = open_url, close_current',
            'mouse_right_click = close_current',
            'mouse_middle_click = close_all',
            '[zenbook_osd]',
            'format = "%s"',
        ):
            self.assertIn(expected, text)
        self.assertNotIn('<b>', text)
        self.assertNotIn('xx-large', text)
        self.assertNotIn('vertical_padding', text)

        self.assertNotIn('blueprint-notify-click.service', AUTOSTART.read_text())
        manage = load_module('manage_dunst_test', MANAGE)
        self.assertNotIn('desired/host/zenbook/openbox/blueprint-notify-click.service', manage.STATIC)
        self.assertEqual(PORTAL.read_bytes(), PORTAL_MIRROR.read_bytes())
        self.assertTrue(os.access(PORTAL, os.X_OK))
        self.assertTrue(os.access(PORTAL_MIRROR, os.X_OK))
        self.assertIn('<a href="http://neverssl.com/">Klik untuk buka halaman login</a>',
                      AUTO_PORTAL.read_text())

    def test_portal_notify_sends_clickable_hyperlink(self):
        mod = load_module('portal_click_unit', PORTAL)
        with patch.object(mod.shutil, 'which', return_value='/usr/bin/dunstify'), \
             patch.object(mod.subprocess, 'run') as run_mock:
            mod.notify_portal_ready()
        args = run_mock.call_args.args[0]
        self.assertIn('WiFi login', args)
        self.assertIn(f'<a href="{mod.URL}">Klik untuk buka halaman login</a>', args)


@unittest.skipUnless(
    all(shutil.which(cmd) for cmd in ('Xvfb', 'dbus-run-session', 'dunst', 'dunstify', 'dunstctl', 'xdotool')),
    'Requires Xvfb, dbus-run-session, dunst, dunstify, dunstctl, xdotool',
)
class TestAlacrittyDunstLiveX11(unittest.TestCase):
    def test_geometry_caps_and_portal_only_click(self):
        with tempfile.TemporaryDirectory(prefix='bp-dunst-test-') as td:
            td_path = Path(td)
            browser_log = td_path / 'browser.log'
            fake_browser = td_path / 'fake-browser'
            fake_browser.write_text(f'#!/bin/sh\necho "$*" >> "{browser_log}"\n')
            fake_browser.chmod(0o755)
            test_rc = td_path / 'dunstrc'
            test_rc.write_text(DUNSTRC.read_text().replace(
                'browser = /usr/bin/brave --password-store=basic --new-tab',
                f'browser = {fake_browser}',
            ))

            driver = td_path / 'driver.py'
            driver.write_text(textwrap.dedent(f"""\
                import json, os, re, subprocess, time
                from pathlib import Path

                DISPLAY = ':93'
                env = dict(os.environ, DISPLAY=DISPLAY)
                xvfb = subprocess.Popen(['Xvfb', DISPLAY, '-screen', '0', '1920x1200x24'],
                                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                for _ in range(40):
                    if Path('/tmp/.X11-unix/X93').exists():
                        break
                    time.sleep(0.05)
                dunst = subprocess.Popen(['dunst', '-config', {str(test_rc)!r}],
                                         env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
                for _ in range(40):
                    if subprocess.run(['dunstctl', 'count'], env=env,
                                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
                        break
                    time.sleep(0.05)

                def geom():
                    out = subprocess.run(['xdotool', 'search', '--class', 'Dunst', 'getwindowgeometry'],
                                         env=env, capture_output=True, text=True, check=True).stdout
                    m = re.search(r'Position: (\\d+),(\\d+).*Geometry: (\\d+)x(\\d+)', out, re.S)
                    return tuple(int(g) for g in m.groups())

                # 1. Single-line OSD
                subprocess.run(['dunstify', '-a', 'zenbook-osd', '-t', '5000', '65%'], env=env, check=True)
                time.sleep(0.25)
                x1, y1, w1, h1 = geom()
                subprocess.run(['dunstctl', 'close-all'], env=env, check=True)
                time.sleep(0.15)

                # 2. Long multi-line body must cap at <= 322px (~5cm) wide and <= 34px (2 lines) tall
                subprocess.run(['dunstify', '-t', '5000', 'Judul notifikasi',
                                'Isi sangat panjang sekali untuk memastikan teks berhenti maksimal dua baris dan lebar sekitar lima sentimeter saja di layar OLED'],
                               env=env, check=True)
                time.sleep(0.25)
                x2, y2, w2, h2 = geom()
                subprocess.run(['dunstctl', 'close-all'], env=env, check=True)
                time.sleep(0.15)

                # 3. Non-portal notification with default action -> left-click closes cleanly WITHOUT invoking action/browser
                other = subprocess.Popen(['dunstify', '-a', 'Brave', '-A', 'default,Open', '-t', '5000',
                                          'WhatsApp', 'Pesan baru'], env=env,
                                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
                time.sleep(0.25)
                ox, oy, ow, oh = geom()
                subprocess.run(['xdotool', 'mousemove', str(ox + ow // 2), str(oy + oh // 2), 'click', '1'],
                               env=env, check=True)
                other_out = other.communicate(timeout=3)[0].strip()

                # 4. Wi-Fi portal notification with hyperlink -> left-click opens portal URL & closes
                subprocess.run(['dunstify', '-a', 'Wi-Fi', '-t', '5000',
                                'WiFi login', '<a href="http://neverssl.com/">Klik untuk buka halaman login</a>'],
                               env=env, check=True)
                time.sleep(0.25)
                px, py, pw, ph = geom()
                subprocess.run(['xdotool', 'mousemove', str(px + pw // 2), str(py + ph // 2), 'click', '1'],
                               env=env, check=True)
                time.sleep(0.3)
                displayed_after = subprocess.run(['dunstctl', 'count', 'displayed'],
                                                 env=env, capture_output=True, text=True, check=True).stdout.strip()

                dunst.terminate()
                dunst.communicate(timeout=3)
                xvfb.terminate()
                print(json.dumps({{
                    'osd': [x1, y1, w1, h1],
                    'long': [x2, y2, w2, h2],
                    'other_out': other_out,
                    'displayed_after': displayed_after,
                    'browser_log': Path({str(browser_log)!r}).read_text().strip() if Path({str(browser_log)!r}).exists() else '',
                }}))
            """))
            res = subprocess.run(['dbus-run-session', '--', 'python3', str(driver)],
                                 capture_output=True, text=True, timeout=20, check=False)
            self.assertEqual(res.returncode, 0, f'STDOUT:\n{res.stdout}\nSTDERR:\n{res.stderr}')
            data = json.loads(res.stdout.strip().splitlines()[-1])
            ox, oy, ow, oh = data['osd']
            self.assertAlmostEqual(ox + ow / 2, 960, delta=10)
            self.assertEqual(oy, 4)
            self.assertLessEqual(oh, 34)
            lx, ly, lw, lh = data['long']
            self.assertAlmostEqual(lx + lw / 2, 960, delta=10)
            self.assertLessEqual(lw, 322)
            self.assertLessEqual(lh, 48)
            self.assertNotEqual(data['other_out'], 'default')
            self.assertEqual(data['displayed_after'], '0')
            self.assertEqual(data['browser_log'], 'http://neverssl.com/')


if __name__ == '__main__':
    unittest.main()
