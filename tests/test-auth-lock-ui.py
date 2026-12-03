#!/usr/bin/env python3
"""Focused unit + isolated Xvfb regression suite for:
- secure-launch fullscreen Alacritty password fallback (preserving Howdy + PAM + guest)
- Copilot AI picker fullscreen Alacritty UI and lock-screen suppression
- zenbook-lock sleep/resume face+password X11 locker (grabs, embedded Alacritty, fallback)
"""

import ast
import ctypes as C
import fcntl
import importlib.machinery
import importlib.util
import os
from pathlib import Path
import pty
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

REPO = Path(__file__).resolve().parents[1]
BIN = REPO / 'desired/host/zenbook/bin'


def load_script(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class CanonicalAuthUITests(unittest.TestCase):
    def test_scripts_executable_syntax_and_help(self):
        for name in ('zenbook-lock', 'ai-launcher', 'copilot-mode-watch'):
            path = BIN / name
            self.assertTrue(path.is_file(), name)
            self.assertTrue(os.access(path, os.X_OK), f'{name} must be executable')
            ast.parse(path.read_text(), filename=str(path))
        subprocess.run(['bash', '-n', str(BIN / 'secure-launch')], check=True)
        with tempfile.TemporaryDirectory() as tmp:
            env = {'HOME': tmp, 'PATH': '/usr/bin'}
            for name in ('zenbook-lock', 'secure-launch', 'ai-launcher', 'copilot-mode-watch'):
                r = subprocess.run([str(BIN / name), '--help'], env=env, capture_output=True, text=True, timeout=5)
                self.assertEqual(r.returncode, 0, (name, r.stderr))
                self.assertTrue(r.stdout.strip(), name)

    def test_openbox_rcxml_has_fullscreen_alacritty_rules_and_valid_xml(self):
        rc = REPO / 'desired/host/zenbook/openbox/rc.xml'
        subprocess.run(['xmllint', '--noout', str(rc)], check=True, capture_output=True)
        root = ET.fromstring(rc.read_text())
        ns = {'o': 'http://openbox.org/3.4/rc'}
        apps = {
            (node.get('name'), node.get('class')): node
            for node in root.findall('.//o:applications/o:application', ns)
        }
        for app_name in ('blueprint-auth', 'blueprint-ai-launcher'):
            node = apps.get((app_name, 'Alacritty'))
            self.assertIsNotNone(node, f'missing Openbox rule for {app_name}')
            self.assertEqual(node.findtext('o:fullscreen', namespaces=ns), 'yes')
            self.assertEqual(node.findtext('o:decor', namespaces=ns), 'no')
            self.assertEqual(node.findtext('o:layer', namespaces=ns), 'above')
            self.assertEqual(node.findtext('o:focus', namespaces=ns), 'yes')

    def test_copilot_picker_uses_fullscreen_alacritty_default_font(self):
        watch = (BIN / 'copilot-mode-watch').read_text()
        self.assertIn("'--class', 'Alacritty,blueprint-ai-launcher'", watch)
        self.assertIn('\'window.startup_mode="Fullscreen"\'', watch)
        self.assertNotIn('font.size=', watch)
        picker = (BIN / 'ai-launcher').read_text()
        self.assertIn('curses.use_default_colors()', picker)
        self.assertIn("scr.addnstr(0, 0, 'Select AI application:', width-1)", picker)
        self.assertNotIn('A_BOLD', picker)
        self.assertNotIn('Enter buka', picker)
        self.assertNotIn('Esc batal', picker)
        self.assertIn("ITEMS = ('Claude', 'Antigravity', 'GPT', 'Traycer')", picker)

    def test_copilot_watch_suppresses_triggers_when_screen_locked(self):
        mod = load_script('copilot_watch_lock_test', BIN / 'copilot-mode-watch')
        with tempfile.TemporaryDirectory() as tmp:
            rt = Path(tmp)
            marker = rt / 'screen-lock.active'
            with patch.object(mod, 'RUNTIME', rt):
                self.assertFalse(mod.screen_locked())
                with marker.open('a') as fp:
                    fcntl.flock(fp, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    try:
                        self.assertTrue(mod.screen_locked())
                        mod.queue_launcher('Copilot tap')
                        mod.queue_toggle('Super+Copilot')
                        self.assertTrue(mod.JOBS.empty())
                    finally:
                        fcntl.flock(fp, fcntl.LOCK_UN)
                self.assertFalse(mod.screen_locked())

    def test_lock_service_autostart_and_maintenance_registration(self):
        svc = (REPO / 'desired/host/zenbook/openbox/blueprint-lock.service').read_text()
        self.assertIn('ExecCondition=%h/bin/zenbook-lock --available', svc)
        self.assertIn('ExecStart=%h/bin/zenbook-lock daemon', svc)
        self.assertIn('KillMode=process', svc)
        self.assertNotIn('NoNewPrivileges=yes', svc)

        autostart = (REPO / 'desired/host/zenbook/openbox/autostart').read_text()
        self.assertIn('blueprint-lock.service', autostart)
        self.assertIn('zenbook-lock', autostart)

        manage = load_script('manage_lock_test', REPO / 'desired/host/zenbook/maintenance/manage.py')
        self.assertEqual(
            manage.STATIC.get('desired/host/zenbook/openbox/blueprint-lock.service'),
            '.config/systemd/user/blueprint-lock.service',
        )
        self.assertIn('desired/host/zenbook/bin/zenbook-lock', manage.maps())

    def test_howdy_face_scan_suppresses_howdy_gtk_popup(self):
        for name in ('secure-launch', 'zenbook-lock'):
            text = (BIN / name).read_text()
            self.assertIn('DISPLAY', text, name)
            self.assertIn('PATH=/nonexistent', text, name)
            self.assertIn('/usr/lib/howdy/compare.py', text, name)


class SecureLaunchBehaviorTests(unittest.TestCase):
    def _make_stub_env(self, tmp, *, face_ok=False, alacritty_script='', pam_script=''):
        tmp = Path(tmp)
        home = tmp / 'home'
        stub = tmp / 'bin'
        runtime = tmp / 'runtime'
        home.mkdir()
        stub.mkdir()
        runtime.mkdir(mode=0o700)
        launched = tmp / 'launched.txt'

        # Copy secure-launch with /usr/bin/sudo and /usr/bin/brave replaced by stub paths.
        script = (BIN / 'secure-launch').read_text()
        script = script.replace('/usr/bin/sudo', str(stub / 'sudo'))
        script = script.replace('/usr/bin/brave', str(stub / 'brave'))
        launcher = tmp / 'secure-launch'
        launcher.write_text(script)
        launcher.chmod(0o755)

        (stub / 'sudo').write_text(f'#!/usr/bin/env bash\nexit {0 if face_ok else 1}\n')
        (stub / 'brave').write_text(f'#!/usr/bin/env bash\nprintf "%s\\n" "$*" > "{launched}"\n')
        (stub / 'alacritty').write_text(alacritty_script or '#!/usr/bin/env bash\nexit 0\n')
        (stub / 'pamtester').write_text(pam_script or '#!/usr/bin/env bash\nexit 1\n')
        for p in stub.iterdir():
            p.chmod(0o755)

        env = {
            'HOME': str(home),
            'USER': 'asyraf',
            'XDG_RUNTIME_DIR': str(runtime),
            'PATH': f'{stub}:/usr/bin:/bin',
        }
        return launcher, launched, env

    def test_face_success_launches_without_opening_alacritty(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / 'alacritty-called'
            launcher, launched, env = self._make_stub_env(
                tmp,
                face_ok=True,
                alacritty_script=f'#!/usr/bin/env bash\ntouch "{marker}"\nexit 0\n',
            )
            r = subprocess.run([str(launcher), 'brave'], env=env, capture_output=True, text=True, timeout=5)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertTrue(launched.is_file())
            self.assertFalse(marker.exists())

    def test_alacritty_exit_zero_without_token_never_launches_app(self):
        with tempfile.TemporaryDirectory() as tmp:
            args_log = Path(tmp) / 'alacritty-args.txt'
            launcher, launched, env = self._make_stub_env(
                tmp,
                face_ok=False,
                alacritty_script=f'#!/usr/bin/env bash\nprintf "%s\\n" "$@" > "{args_log}"\nexit 0\n',
            )
            r = subprocess.run([str(launcher), 'brave'], env=env, capture_output=True, text=True, timeout=5)
            self.assertNotEqual(r.returncode, 0)
            self.assertFalse(launched.exists())
            logged = args_log.read_text()
            self.assertIn('Alacritty,blueprint-auth', logged)
            self.assertIn('window.startup_mode="Fullscreen"', logged)

    def test_tty_prompt_wrong_then_right_password_launches_app(self):
        with tempfile.TemporaryDirectory() as tmp:
            pam = '#!/usr/bin/env bash\nIFS= read -r pw\n[[ "$pw" == "S3cr3t!" ]]\n'
            # Stub alacritty runs the -e child inside a real PTY and types wrong pw, then right pw.
            alacritty_py = f'''#!/usr/bin/env python3
import os, pty, select, subprocess, sys, time
idx = sys.argv.index('-e')
cmd = sys.argv[idx+1:]
master, slave = pty.openpty()
proc = subprocess.Popen(cmd, stdin=slave, stdout=slave, stderr=slave, close_fds=True)
os.close(slave)
out = bytearray()
def drain(wait=0.35):
    end = time.monotonic() + wait
    while time.monotonic() < end:
        if select.select([master], [], [], 0.05)[0]:
            try:
                chunk = os.read(master, 4096)
                if not chunk:
                    break
                out.extend(chunk)
            except OSError:
                break
drain(0.4)
os.write(master, b'wrong\\r')
drain(0.4)
os.write(master, b'S3cr3t!\\r')
proc.wait(timeout=5)
drain(0.2)
os.close(master)
open({str(Path(tmp) / 'pty.log')!r}, 'wb').write(out)
sys.exit(0)
'''
            launcher, launched, env = self._make_stub_env(
                tmp, face_ok=False, alacritty_script=alacritty_py, pam_script=pam
            )
            r = subprocess.run([str(launcher), 'brave'], env=env, capture_output=True, text=True, timeout=10)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertTrue(launched.is_file())
            pty_text = (Path(tmp) / 'pty.log').read_text(errors='replace')
            self.assertIn('Face not recognized. Enter password: ', pty_text)
            self.assertIn('Authentication failed.', pty_text)
            self.assertIn('*******', pty_text)  # masked asterisk echo
            self.assertNotIn('S3cr3t!', pty_text)  # actual password never echoed

    def test_tty_prompt_escape_cancels_without_launch(self):
        with tempfile.TemporaryDirectory() as tmp:
            alacritty_py = '''#!/usr/bin/env python3
import os, pty, select, subprocess, sys, time
idx = sys.argv.index('-e')
cmd = sys.argv[idx+1:]
master, slave = pty.openpty()
proc = subprocess.Popen(cmd, stdin=slave, stdout=slave, stderr=slave, close_fds=True)
os.close(slave)
time.sleep(0.3)
os.write(master, b'\\x1b')
proc.wait(timeout=5)
os.close(master)
sys.exit(0)
'''
            launcher, launched, env = self._make_stub_env(tmp, face_ok=False, alacritty_script=alacritty_py)
            r = subprocess.run([str(launcher), 'brave'], env=env, capture_output=True, text=True, timeout=10)
            self.assertNotEqual(r.returncode, 0)
            self.assertFalse(launched.exists())


class ZenbookLockIsolatedX11Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_script('zenbook_lock_test', BIN / 'zenbook-lock')
        cls.xvfb = None
        cls.display = None
        if shutil.which('Xvfb'):
            for num in range(91, 99):
                disp = f':{num}'
                proc = subprocess.Popen(
                    ['Xvfb', disp, '-screen', '0', '1024x768x24', '-nolisten', 'tcp', '-ac'],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                )
                time.sleep(0.6)
                if proc.poll() is None:
                    cls.xvfb = proc
                    cls.display = disp
                    break

    @classmethod
    def tearDownClass(cls):
        if cls.xvfb is not None and cls.xvfb.poll() is None:
            cls.xvfb.terminate()
            try:
                cls.xvfb.wait(timeout=3)
            except subprocess.TimeoutExpired:
                cls.xvfb.kill()

    def _xtest_type(self, disp, keys):
        lib = C.CDLL('libX11.so.6')
        xt = C.CDLL('libXtst.so.6')
        lib.XOpenDisplay.argtypes = [C.c_char_p]
        lib.XOpenDisplay.restype = C.c_void_p
        lib.XCloseDisplay.argtypes = [C.c_void_p]
        lib.XSync.argtypes = [C.c_void_p, C.c_int]
        lib.XStringToKeysym.argtypes = [C.c_char_p]
        lib.XStringToKeysym.restype = C.c_ulong
        lib.XKeysymToKeycode.argtypes = [C.c_void_p, C.c_ulong]
        lib.XKeysymToKeycode.restype = C.c_ubyte
        xt.XTestFakeKeyEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]

        dpy = lib.XOpenDisplay(disp.encode())
        self.assertTrue(dpy)
        try:
            shift_kc = lib.XKeysymToKeycode(dpy, lib.XStringToKeysym(b'Shift_L'))
            alt_kc = lib.XKeysymToKeycode(dpy, lib.XStringToKeysym(b'Alt_L'))
            for item in keys:
                if item == 'ALT_F4':
                    kc = lib.XKeysymToKeycode(dpy, lib.XStringToKeysym(b'F4'))
                    xt.XTestFakeKeyEvent(dpy, alt_kc, 1, 0)
                    xt.XTestFakeKeyEvent(dpy, kc, 1, 0)
                    xt.XTestFakeKeyEvent(dpy, kc, 0, 0)
                    xt.XTestFakeKeyEvent(dpy, alt_kc, 0, 0)
                elif item in ('Return', 'BackSpace', 'Escape'):
                    kc = lib.XKeysymToKeycode(dpy, lib.XStringToKeysym(item.encode()))
                    xt.XTestFakeKeyEvent(dpy, kc, 1, 0)
                    xt.XTestFakeKeyEvent(dpy, kc, 0, 0)
                elif item == '!':
                    kc = lib.XKeysymToKeycode(dpy, lib.XStringToKeysym(b'1'))
                    xt.XTestFakeKeyEvent(dpy, shift_kc, 1, 0)
                    xt.XTestFakeKeyEvent(dpy, kc, 1, 0)
                    xt.XTestFakeKeyEvent(dpy, kc, 0, 0)
                    xt.XTestFakeKeyEvent(dpy, shift_kc, 0, 0)
                elif item.isupper():
                    kc = lib.XKeysymToKeycode(dpy, lib.XStringToKeysym(item.lower().encode()))
                    xt.XTestFakeKeyEvent(dpy, shift_kc, 1, 0)
                    xt.XTestFakeKeyEvent(dpy, kc, 1, 0)
                    xt.XTestFakeKeyEvent(dpy, kc, 0, 0)
                    xt.XTestFakeKeyEvent(dpy, shift_kc, 0, 0)
                else:
                    kc = lib.XKeysymToKeycode(dpy, lib.XStringToKeysym(item.encode()))
                    xt.XTestFakeKeyEvent(dpy, kc, 1, 0)
                    xt.XTestFakeKeyEvent(dpy, kc, 0, 0)
                lib.XSync(dpy, 0)
                time.sleep(0.02)
        finally:
            lib.XCloseDisplay(dpy)

    def test_sleep_resume_unlocks_automatically_on_face_match(self):
        if not self.display:
            self.skipTest('Xvfb unavailable')
        with tempfile.TemporaryDirectory() as tmp:
            rt = Path(tmp) / 'rt'
            rt.mkdir(mode=0o700)
            r_fd, w_fd = os.pipe()
            driver_errors = []
            held_while_locked = []

            def driver():
                try:
                    assert select.select([r_fd], [], [], 4.0)[0], 'locker did not signal READY'
                    assert os.read(r_fd, 32) == b'READY\n'
                    held_while_locked.append(self.mod.is_flock_held(rt / 'arch-blueprint/screen-lock.active'))
                    os.kill(os.getpid(), signal.SIGUSR1)
                except Exception as exc:
                    driver_errors.append(exc)
                finally:
                    os.close(r_fd)

            t = threading.Thread(target=driver, daemon=True)
            t.start()
            ui_starts = []
            with patch.dict(os.environ, {'DISPLAY': self.display, 'XDG_RUNTIME_DIR': str(rt), 'LIBGL_ALWAYS_SOFTWARE': '1'}), \
                 patch.object(self.mod, 'lid_closed', return_value=False), \
                 patch.object(self.mod, 'howdy_settings', return_value=(False, True, '')), \
                 patch.object(self.mod, 'can_face_scan', return_value=(True, 'ready')), \
                 patch.object(self.mod, 'RESUME_CAMERA_SETTLE', 0.05), \
                 patch.object(self.mod, 'pause_dunst', return_value=True), \
                 patch.object(self.mod, 'restore_dunst'), \
                 patch.object(self.mod.EmbeddedAlacrittyUI, '_start', side_effect=lambda *a, **kw: ui_starts.append(1)), \
                 patch.object(self.mod, 'start_face_scan', side_effect=lambda u: subprocess.Popen(['/bin/true'])):
                rc = self.mod.run_lock(mode='sleep', ready_fd=w_fd)
            t.join(timeout=5.0)
            self.assertEqual(driver_errors, [])
            self.assertEqual(rc, 0)
            self.assertEqual(held_while_locked, [True])
            # Screen must remain pure black without ever launching Alacritty when face succeeds.
            self.assertEqual(ui_starts, [])
            self.assertFalse(self.mod.is_flock_held(rt / 'arch-blueprint/screen-lock.active'))

    def test_sleep_resume_face_fail_password_fallback_and_alt_f4_blocked(self):
        if not self.display:
            self.skipTest('Xvfb unavailable')
        with tempfile.TemporaryDirectory() as tmp:
            rt = Path(tmp) / 'rt'
            rt.mkdir(mode=0o700)
            r_fd, w_fd = os.pipe()
            seen_passwords = []
            driver_errors = []

            def fake_verify(user, pw):
                seen_passwords.append((user, pw))
                return pw == 'Ab1!'

            def driver():
                try:
                    assert select.select([r_fd], [], [], 4.0)[0], 'locker did not signal READY'
                    assert os.read(r_fd, 32) == b'READY\n'
                    os.kill(os.getpid(), signal.SIGUSR1)
                    time.sleep(0.5)
                    # Alt+F4 must NOT unlock or close the locker
                    self._xtest_type(self.display, ['ALT_F4'])
                    time.sleep(0.15)
                    # Wrong password must keep screen locked
                    self._xtest_type(self.display, ['b', 'a', 'd', 'Return'])
                    time.sleep(0.25)
                    # Mixed-case + Backspace + symbol password must unlock
                    self._xtest_type(self.display, ['A', 'b', 'x', 'BackSpace', '1', '!', 'Return'])
                except Exception as exc:
                    driver_errors.append(exc)
                finally:
                    os.close(r_fd)

            t = threading.Thread(target=driver, daemon=True)
            t.start()
            rendered_lines = []
            appended_history = []
            orig_render_line = self.mod.EmbeddedAlacrittyUI.render_line
            orig_append = self.mod.EmbeddedAlacrittyUI.append_lines

            def spy_render_line(ui_self, line):
                rendered_lines.append(line)
                return orig_render_line(ui_self, line)

            def spy_append(ui_self, committed, next_line):
                res = orig_append(ui_self, committed, next_line)
                appended_history.append(list(ui_self.lines))
                return res

            with patch.dict(os.environ, {'DISPLAY': self.display, 'XDG_RUNTIME_DIR': str(rt), 'LIBGL_ALWAYS_SOFTWARE': '1'}), \
                 patch.object(self.mod, 'lid_closed', return_value=False), \
                 patch.object(self.mod, 'howdy_settings', return_value=(False, True, '')), \
                 patch.object(self.mod, 'can_face_scan', return_value=(True, 'ready')), \
                 patch.object(self.mod, 'RESUME_CAMERA_SETTLE', 0.05), \
                 patch.object(self.mod, 'pause_dunst', return_value=True), \
                 patch.object(self.mod, 'restore_dunst'), \
                 patch.object(self.mod, 'account_faillocked', return_value=False), \
                 patch.object(self.mod, 'start_face_scan', side_effect=lambda u: subprocess.Popen(['/bin/false'])), \
                 patch.object(self.mod, 'verify_password', side_effect=fake_verify), \
                 patch.object(self.mod.EmbeddedAlacrittyUI, 'render_line', spy_render_line), \
                 patch.object(self.mod.EmbeddedAlacrittyUI, 'append_lines', spy_append):
                rc = self.mod.run_lock(mode='sleep', ready_fd=w_fd)
            t.join(timeout=5.0)
            self.assertEqual(driver_errors, [])
            self.assertEqual(rc, 0)
            self.assertEqual([pw for _u, pw in seen_passwords], ['bad', 'Ab1!'])
            self.assertIn('Face not recognized. Enter password: ****', rendered_lines)
            self.assertFalse(any('Ab1!' in line for line in rendered_lines))
            # Wrong password scrolls to next line preserving prior masked attempt + error.
            self.assertTrue(appended_history)
            self.assertIn('Face not recognized. Enter password: ***', appended_history[0])
            self.assertIn('Authentication failed.', appended_history[0])

    def test_dpms_idle_off_wakes_on_display_on_and_unlocks(self):
        if not self.display:
            self.skipTest('Xvfb unavailable')
        with tempfile.TemporaryDirectory() as tmp:
            rt = Path(tmp) / 'rt'
            rt.mkdir(mode=0o700)
            r_fd, w_fd = os.pipe()
            dpms_state = {'off': True}
            driver_errors = []

            def driver():
                try:
                    assert select.select([r_fd], [], [], 4.0)[0]
                    assert os.read(r_fd, 32) == b'READY\n'
                    time.sleep(0.6)
                    # Simulate user moving mouse/touchpad so Xorg wakes DPMS from Off -> On
                    dpms_state['off'] = False
                except Exception as exc:
                    driver_errors.append(exc)
                finally:
                    os.close(r_fd)

            t = threading.Thread(target=driver, daemon=True)
            t.start()
            ui_starts = []
            forced_off = []
            with patch.dict(os.environ, {'DISPLAY': self.display, 'XDG_RUNTIME_DIR': str(rt), 'LIBGL_ALWAYS_SOFTWARE': '1'}), \
                 patch.object(self.mod.DPMSState, 'is_screen_off', side_effect=lambda: dpms_state['off']), \
                 patch.object(self.mod.DPMSState, 'force_off', side_effect=lambda: forced_off.append(1)), \
                 patch.object(self.mod, 'can_face_scan', return_value=(True, 'ready')), \
                 patch.object(self.mod, 'pause_dunst', return_value=True), \
                 patch.object(self.mod, 'restore_dunst'), \
                 patch.object(self.mod.EmbeddedAlacrittyUI, '_start', side_effect=lambda *a, **kw: ui_starts.append(1)), \
                 patch.object(self.mod, 'start_face_scan', side_effect=lambda u: subprocess.Popen(['/bin/true'])):
                rc = self.mod.run_lock(mode='idle', ready_fd=w_fd)
            t.join(timeout=5.0)
            self.assertEqual(driver_errors, [])
            self.assertEqual(rc, 0)
            self.assertEqual(forced_off, [1])
            self.assertEqual(ui_starts, [])

    def test_alacritty_failure_falls_back_to_core_x11_unlock(self):
        if not self.display:
            self.skipTest('Xvfb unavailable')
        with tempfile.TemporaryDirectory() as tmp:
            rt = Path(tmp) / 'rt'
            rt.mkdir(mode=0o700)
            r_fd, w_fd = os.pipe()
            driver_errors = []

            def driver():
                try:
                    assert select.select([r_fd], [], [], 4.0)[0]
                    assert os.read(r_fd, 32) == b'READY\n'
                    time.sleep(0.15)
                    self._xtest_type(self.display, ['Escape', 'o', 'k', 'Return'])
                except Exception as exc:
                    driver_errors.append(exc)
                finally:
                    os.close(r_fd)

            t = threading.Thread(target=driver, daemon=True)
            t.start()
            with patch.dict(os.environ, {'DISPLAY': self.display, 'XDG_RUNTIME_DIR': str(rt)}), \
                 patch.object(self.mod, 'can_face_scan', return_value=(False, 'disabled')), \
                 patch.object(self.mod, 'pause_dunst', return_value=True), \
                 patch.object(self.mod, 'restore_dunst'), \
                 patch.object(self.mod.EmbeddedAlacrittyUI, '_start', lambda self_ui: None), \
                 patch.object(self.mod, 'verify_password', side_effect=lambda u, pw: pw == 'ok'):
                rc = self.mod.run_lock(mode='manual', ready_fd=w_fd)
            t.join(timeout=5.0)
            self.assertEqual(driver_errors, [])
            self.assertEqual(rc, 0)


if __name__ == '__main__':
    unittest.main(verbosity=2)
