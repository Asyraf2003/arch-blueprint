#!/usr/bin/env python3
"""Controller tests use disposable processes, never the real X11 display."""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
import warnings
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'desired/host/zenbook/bin/malam'
sys.dont_write_bytecode = True  # ~/bin canonical directory contains payloads only.
loader = importlib.machinery.SourceFileLoader('malam', str(SOURCE))
spec = importlib.util.spec_from_loader(loader.name, loader)
malam = importlib.util.module_from_spec(spec)
loader.exec_module(malam)


class Controller(unittest.TestCase):
    def setUp(self):
        # This controller deliberately hands a live native process to the X
        # session. Keep Popen's expected handoff warning out of fixture output.
        warnings.filterwarnings('ignore', category=ResourceWarning, message=r'subprocess .* is still running')
        self.tmp = tempfile.TemporaryDirectory(prefix='malam-test-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        # Isolate controller fixtures from the operator's live color process.
        guard = patch.object(malam, 'competing', return_value=None)
        guard.start()
        self.addCleanup(guard.stop)
        self.provider = self.root / 'redshift'
        self.provider.write_text('''#!/usr/bin/python3
import os, signal, sys, time
print('READY', flush=True)
if os.environ.get('MALAM_TEST_FAIL'):
    print('fixture RandR failed', flush=True)
    sys.exit(23)
signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
while True:
    time.sleep(0.02)
''')
        self.provider.chmod(0o755)
        self.addCleanup(self.cleanup_children)

    def cleanup_children(self):
        for state in self.root.glob('arch-blueprint/*/owner.json'):
            record = json.loads(state.read_text())
            if malam.alive(record):
                malam.stop(record)
        subprocess._cleanup()

    def invoke(self, *args, fail=False):
        env = dict(DISPLAY=':99', XDG_RUNTIME_DIR=str(self.root),
                   MALAM_TEST_FAIL='1' if fail else '')
        with patch.dict(os.environ, env), patch.object(malam, 'session', return_value='server-A'), \
                patch.object(malam.shutil, 'which', return_value=str(self.provider)), \
                contextlib.redirect_stdout(io.StringIO()) as output:
            result = malam.run(list(args))
            return result, output.getvalue()

    def record(self):
        return json.loads(next(self.root.glob('arch-blueprint/*/owner.json')).read_text())

    def test_status_without_owner_creates_no_files(self):
        code, out = self.invoke()
        self.assertEqual(code, 0)
        self.assertIn('MALAM=OFF', out)
        self.assertIn('malam auto', out)
        self.assertFalse((self.root / 'arch-blueprint').exists())

    def test_manual_on_off_lifecycle(self):
        self.assertIn('MALAM=ON', self.invoke('on')[1])
        record = self.record()
        self.assertTrue(malam.alive(record))
        self.assertIn('temp-day=4500', Path(record['config']).read_text())
        self.assertIn('MALAM=ON', self.invoke()[1])
        self.assertIn('warna awal dipulihkan', self.invoke('off')[1])
        self.assertFalse(malam.alive(record))

    def test_auto_schedule_and_manual_override(self):
        self.invoke('auto')
        first = self.record()
        cfg = Path(first['config']).read_text()
        self.assertIn('dawn-time=05:00', cfg)
        self.assertIn('dusk-time=19:00', cfg)
        self.assertIn('temp-day=6500', cfg)
        self.assertIn('temp-night=4500', cfg)
        self.invoke('on')
        self.assertFalse(malam.alive(first))
        self.assertEqual(self.record()['mode'], 'on')
        self.invoke('off')
        self.invoke('auto')
        self.assertEqual(self.record()['mode'], 'auto')

    def test_repeating_same_mode_does_not_duplicate_process(self):
        self.invoke('auto')
        first = self.record()
        self.assertIn('tidak menduplikasi', self.invoke('auto')[1])
        self.assertEqual(self.record()['pid'], first['pid'])

    def test_missing_provider_does_not_stop_working_mode(self):
        self.invoke('on')
        first = self.record()
        with patch.dict(os.environ, DISPLAY=':99', XDG_RUNTIME_DIR=str(self.root)), \
                patch.object(malam, 'session', return_value='server-A'), \
                patch.object(malam.shutil, 'which', return_value=None):
            with self.assertRaisesRegex(malam.Unavailable, 'belum terpasang'):
                malam.run(['auto'])
        self.assertTrue(malam.alive(first))

    def test_startup_failure_cannot_be_reported_as_success(self):
        with self.assertRaisesRegex(malam.Unavailable, 'fixture RandR failed'):
            self.invoke('on', fail=True)
        self.assertFalse(malam.alive(self.record()))
        with self.assertRaisesRegex(malam.Unavailable, 'recovery'):
            self.invoke('off')

    def test_pid_identity_mismatch_does_not_signal_foreign_process(self):
        self.invoke('auto')
        record = self.record()
        record['start'] = 'wrong-start-time'
        self.assertFalse(malam.alive(record))
        with self.assertRaises(malam.Unavailable), patch.object(os, 'kill') as kill:
            malam.stop(record)
        kill.assert_not_called()

    def test_other_color_owner_is_rejected_before_stopping_current(self):
        self.invoke('on')
        first = self.record()
        with patch.object(malam, 'competing', side_effect=malam.Unavailable('conflicting owner')):
            with self.assertRaisesRegex(malam.Unavailable, 'conflicting owner'):
                self.invoke('auto')
        self.assertTrue(malam.alive(first))

    def test_unsupported_cli_never_creates_state(self):
        for args in [('status',), ('auto', 'on'), ('2',)]:
            self.assertEqual(self.invoke(*args)[0], 2)
        self.assertFalse((self.root / 'arch-blueprint').exists())

    def test_invalid_display_has_clear_reason(self):
        for display in ['', 'wayland-0', 'remote:0']:
            with self.assertRaisesRegex(malam.Unavailable, 'X11 lokal'):
                malam.session(display)

    def test_state_from_old_x_server_is_never_signaled(self):
        self.invoke('on')
        record = self.record()
        malam.stop(record)
        state = next(self.root.glob('arch-blueprint/*/owner.json'))
        record['session'] = 'old-server'
        state.write_text(json.dumps(record))
        with patch.object(os, 'kill') as kill:
            self.invoke('off')
        kill.assert_not_called()

    def test_symlink_receipt_is_refused(self):
        self.invoke('on')
        record = self.record()
        malam.stop(record)
        state = next(self.root.glob('arch-blueprint/*/owner.json'))
        state.unlink()
        state.symlink_to(self.root / 'unrelated-file')
        with self.assertRaisesRegex(malam.Unavailable, 'symlink'):
            self.invoke('auto')
        state.unlink()


@unittest.skipUnless(shutil.which('redshift'), 'native Redshift provider not installed')
class NativeClock(unittest.TestCase):
    def test_native_clock_boundaries_without_changing_display_or_system_time(self):
        # POSIX TZ changes only this disposable dummy-backend process's local
        # hour. Verify Redshift's real parser/clock logic, including midnight.
        # Ubuntu's packaged Redshift AppArmor profile rejects config under
        # /tmp; v1.12 permits exactly ~/.config/redshift.conf. Never replace an
        # operator config. A fresh CI runner has no such file.
        cfg = Path.home() / '.config/redshift.conf'
        cfg.parent.mkdir(parents=True, exist_ok=True)
        text = malam.config('auto')
        try:
            with cfg.open('x') as output:
                output.write(text)
        except FileExistsError:
            self.skipTest('existing Redshift config preserved; run native clock test on a fresh runner')
        try:
            for hour, period, temp in [(4, 'Night', 4500), (5, 'Daytime', 6500),
                                       (18, 'Daytime', 6500), (19, 'Night', 4500),
                                       (23, 'Night', 4500)]:
                utc_hour = time.gmtime().tm_hour
                offset = utc_hour - hour
                env = dict(os.environ, TZ=f'TEST{offset:+d}', LC_ALL='C')
                child = subprocess.Popen(['redshift', '-v', '-r', '-m', 'dummy', '-c', str(cfg)],
                                         env=env, stdout=subprocess.PIPE,
                                         stderr=subprocess.STDOUT, text=True)
                try:
                    time.sleep(0.12)
                    child.terminate()
                    output = child.communicate(timeout=3)[0]
                    self.assertEqual(child.returncode, 0, output)
                    self.assertIn(f'Period: {period}', output)
                    self.assertIn(f'Color temperature: {temp}K', output)
                finally:
                    if child.poll() is None:
                        child.kill()
                        child.wait()
        finally:
            # Do not remove a config changed by someone during the test.
            if cfg.read_text() == text:
                cfg.unlink()


if __name__ == '__main__':
    unittest.main()
