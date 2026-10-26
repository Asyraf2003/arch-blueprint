#!/usr/bin/env python3
"""Isolated controller/worker tests: no real ALS, LED, F4 or X session mutation."""
import importlib.machinery
import importlib.util
import errno
import fcntl
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'desired/host/zenbook/bin/kbd'


class KeyboardAuto(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='kbd-auto-test-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.led = self.root / 'led'
        self.led.mkdir()
        for name, value in {'brightness': '2', 'max_brightness': '3',
                            'trigger': '[none]', 'brightness_hw_changed': '0'}.items():
            (self.led / name).write_text(value)
        self.iio = self.root / 'iio'
        self.als = self.iio / 'iio:device7'
        self.als.mkdir(parents=True)
        for name, value in {'name': 'als', 'in_illuminance_raw': '20',
                            'in_illuminance_scale': '0.1', 'in_illuminance_offset': '0'}.items():
            (self.als / name).write_text(value)
        self.session = self.root / 'session'
        self.session.write_text('fake-x-server:1')
        # Only the fixture changes paths/session/event source. Production has no
        # test environment overrides and always uses the kernel poll interface.
        source = SOURCE.read_text().replace(
            "LED = Path('/sys/class/leds/asus::kbd_backlight')", f'LED = Path({str(self.led)!r})'
        ).replace("IIO = Path('/sys/bus/iio/devices')", f'IIO = Path({str(self.iio)!r})')
        begin, end = source.index('def session():'), source.index('\n\ndef alive(')
        source = source[:begin] + f'def session():\n    return Path({str(self.session)!r}).read_text()\n' + source[end:]
        begin, end = source.index('class HardwareEvents:'), source.index('\n\ndef process(')
        source = source[:begin] + '''class HardwareEvents:
    def __init__(self):
        self.before = (LED / 'brightness_hw_changed').read_text()
    def changed(self):
        return (LED / 'brightness_hw_changed').read_text() != self.before
    def close(self):
        pass
''' + source[end:]
        begin, end = source.index('class KeyboardActivity:'), source.index('\n\nclass HardwareEvents:')
        self.idle = self.root / 'keyboard_idle'
        self.idle.write_text('0')
        source = source[:begin] + f'''class KeyboardActivity:
    def __init__(self):
        self.path = Path({str(self.idle)!r})
    def idle(self):
        return float(self.path.read_text())
    def close(self):
        pass
''' + source[end:]
        self.script = self.root / 'kbd'
        self.script.write_text(source)
        self.script.chmod(0o755)
        self.tools = self.root / 'tools'
        self.tools.mkdir()
        sudo = self.tools / 'sudo'
        sudo.write_text('''#!/usr/bin/env python3
from pathlib import Path
import sys
path = Path(sys.argv[-1])
root = path.parent.parent
value = sys.stdin.read()
with (root / 'writes').open('a') as log: log.write(value)
fail = root / 'fail'
if fail.exists():
    mode = fail.read_text()
    if mode != 'always': fail.unlink()
    if mode == 'after': path.write_text(value)
    if mode == 'mismatch':
        path.write_text('1')
        sys.exit(0)
    sys.exit(1)
path.write_text(value)
''')
        sudo.chmod(0o755)
        self.env = dict(os.environ, XDG_RUNTIME_DIR=str(self.root),
                        PATH=f'{self.tools}:/usr/bin:/bin')
        self.state = self.root / 'arch-blueprint/kbd'
        loader = importlib.machinery.SourceFileLoader('kbd_fixture', str(self.script))
        spec = importlib.util.spec_from_loader(loader.name, loader)
        self.module = importlib.util.module_from_spec(spec)
        loader.exec_module(self.module)
        self.addCleanup(self.cleanup_worker)

    def cleanup_worker(self):
        if self.state.exists():
            record = self.record()
            if self.module.alive(record):
                os.kill(record['pid'], signal.SIGTERM)
                for _ in range(80):
                    if not self.module.alive(record):
                        break
                    time.sleep(.1)

    def record(self):
        return self.module.read_record(self.state)

    def call(self, *args, ok=True):
        result = subprocess.run([sys.executable, str(self.script), *args],
                                env=self.env, capture_output=True, text=True, timeout=10)
        if ok:
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def wait_for(self, predicate):
        for _ in range(60):
            if predicate():
                return
            time.sleep(.1)
        self.fail('worker condition timed out: ' + str(self.record()))

    def level(self):
        return (self.led / 'brightness').read_text().strip()

    def test_on_off_keeps_current_level_and_idempotence(self):
        self.call('on')
        self.assertEqual(self.level(), '3')
        pid = self.record()['pid']
        self.call('on')
        self.assertEqual(self.record()['pid'], pid)
        self.assertIn('KBD=AUTO', self.call().stdout)
        self.call('off')
        self.assertEqual(self.level(), '3')
        self.call('off')
        self.assertEqual(self.level(), '3')
        self.assertIn('KBD=OFF', self.call().stdout)

    def test_typing_timeout_then_wake_retains_ambient_hysteresis(self):
        self.call('on')
        self.idle.write_text('29.9')
        time.sleep(.3)
        self.assertEqual(self.level(), '3')
        self.idle.write_text('30')
        self.wait_for(lambda: self.record().get('typing_idle') and self.level() == '0')
        self.assertIn('IDLE', self.call().stdout)
        # Sensor is now between thresholds: wake must restore ambient3, not
        # keep the timeout's0 as the remembered ALS target.
        (self.als / 'in_illuminance_raw').write_text('200')
        self.idle.write_text('0')
        self.wait_for(lambda: not self.record().get('typing_idle') and self.level() == '3')

    def test_typing_in_bright_room_stays_off(self):
        self.call('on')
        self.idle.write_text('31')
        self.wait_for(lambda: self.level() == '0')
        (self.als / 'in_illuminance_raw').write_text('500')
        self.idle.write_text('0')
        self.wait_for(lambda: not self.record().get('typing_idle') and self.record().get('lux') == 50)
        self.assertEqual(self.level(), '0')

    def test_f4_while_timed_out_still_stops_auto(self):
        self.call('on');self.idle.write_text('31')
        self.wait_for(lambda: self.level() == '0')
        (self.led / 'brightness_hw_changed').write_text('1')
        (self.led / 'brightness').write_text('1')
        self.wait_for(lambda: self.record().get('state') == 'MANUAL')
        self.idle.write_text('0');time.sleep(.2)
        self.assertEqual(self.level(), '1')

    def test_off_while_timed_out_keeps_off(self):
        self.call('on');self.idle.write_text('31')
        self.wait_for(lambda: self.level() == '0')
        self.call('off');self.assertEqual(self.level(), '0')

    def test_sensor_transitions_and_hysteresis(self):
        self.call('on')
        for raw, wanted in [('200', '3'), ('400', '0'), ('200', '0'), ('50', '3')]:
            (self.als / 'in_illuminance_raw').write_text(raw)
            if raw == '200':
                time.sleep(1.2)
                self.assertEqual(self.level(), wanted)
            else:
                self.wait_for(lambda: self.level() == wanted)

    def test_normal_worker_termination_restores_snapshot(self):
        self.call('on')
        os.kill(self.record()['pid'], signal.SIGTERM)
        self.wait_for(lambda: self.record().get('state') == 'OFF')
        self.assertEqual(self.level(), '2')
        self.assertEqual(self.record()['recovery'], 'RESTORED')

    def test_f4_event_at_same_level_stops_auto_and_preserves_manual(self):
        self.call('on')
        (self.led / 'brightness_hw_changed').write_text('3')
        self.wait_for(lambda: self.record().get('state') == 'MANUAL')
        self.assertEqual(self.level(), '3')
        self.call('off')
        self.assertEqual(self.level(), '3')

    def test_external_level_change_stops_without_hardware_event(self):
        self.call('on')
        (self.led / 'brightness').write_text('1')
        self.wait_for(lambda: self.record().get('state') == 'MANUAL')
        self.call('off')
        self.assertEqual(self.level(), '1')
        self.call('on')
        self.call('off')
        self.assertEqual(self.level(), '3')

    def test_native_trigger_takeover_is_manual_and_never_cleared(self):
        self.call('on')
        (self.led / 'trigger').write_text('none [timer]')
        self.wait_for(lambda: self.record().get('state') == 'MANUAL')
        self.call('off')
        self.assertEqual((self.led / 'trigger').read_text(), 'none [timer]')
        self.assertEqual(self.level(), '3')

    def test_unknown_running_worker_lock_prevents_receipt_overwrite(self):
        self.state.mkdir(parents=True)
        with (self.state / 'run.lock').open('a') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            self.assertIn('worker lain', self.call('on', ok=False).stderr)
            self.assertFalse((self.state / 'owner.json').exists())
            self.assertFalse((self.root / 'writes').exists())

    def test_kernel_event_reader_accepts_enodata_and_uses_poll(self):
        loader = importlib.machinery.SourceFileLoader('kbd_native_reader', str(SOURCE))
        spec = importlib.util.spec_from_loader(loader.name, loader)
        native = importlib.util.module_from_spec(spec)
        loader.exec_module(native)
        with patch.object(native.os, 'open', return_value=123), \
                patch.object(native.os, 'read', side_effect=OSError(errno.ENODATA, 'No data')), \
                patch.object(native.os, 'close') as close, \
                patch.object(native.select, 'poll') as poll:
            poll.return_value.poll.side_effect = [[], [(123, 2)]]
            events = native.HardwareEvents()
            self.assertFalse(events.changed())
            self.assertTrue(events.changed())
            events.close()
            close.assert_called_once_with(123)

    def test_new_x_session_stops_without_restoring_into_new_session(self):
        self.call('on')
        self.session.write_text('new-x-server:2')
        self.wait_for(lambda: self.record().get('state') == 'OFF')
        self.assertEqual(self.level(), '3')

    def test_sensor_failure_recovers_then_reports_unavailable(self):
        self.call('on')
        (self.als / 'in_illuminance_raw').write_text('nan')
        self.wait_for(lambda: self.record().get('state') == 'UNAVAILABLE')
        self.assertEqual(self.level(), '2')
        self.assertIn('UNAVAILABLE', self.call(ok=False).stderr)

    def test_failed_write_including_partial_write_restores_previous(self):
        for mode in ('before', 'after', 'mismatch'):
            (self.root / 'fail').write_text(mode)
            result = self.call('on', ok=False)
            self.assertIn('UNAVAILABLE', result.stderr)
            self.assertEqual(self.level(), '2')
            self.assertEqual(self.record()['recovery'], 'RESTORED')

    def test_recovery_failure_is_not_success(self):
        (self.root / 'fail').write_text('always')
        result = self.call('on', ok=False)
        self.assertIn('RECOVERY_FAILED', result.stderr)
        self.assertEqual(self.record()['state'], 'UNAVAILABLE')
        self.assertIn('RECOVERY_FAILED', self.call('off', ok=False).stderr)

    def test_missing_sensor_invalid_scale_or_other_trigger_never_write(self):
        for filename, text in [('in_illuminance_scale', '0'),
                               ('in_illuminance_raw', '-50')]:
            path = self.als / filename
            before = path.read_text()
            path.write_text(text)
            self.assertIn('UNAVAILABLE', self.call('on', ok=False).stderr)
            path.write_text(before)
        (self.led / 'trigger').write_text('none [timer]')
        self.call('on', ok=False)
        (self.led / 'trigger').write_text('[none]')
        self.als.rename(self.root / 'missing-als')
        self.call('on', ok=False)
        self.assertFalse((self.root / 'writes').exists())

    def test_stale_pid_is_not_signalled_or_claimed_on(self):
        self.state.mkdir(parents=True)
        record = dict(state='AUTO', pid=os.getpid(), start='wrong',
                      script=str(self.script), token='wrong')
        self.module.save(self.state, record)
        self.assertIn('owner auto hilang', self.call(ok=False).stderr)
        self.assertIn('owner auto hilang', self.call('off', ok=False).stderr)
        self.call('on')
        self.call('off')

    def test_pid_identity_is_strict_about_starttime_command_and_script(self):
        record = dict(pid=99, start='123', script=self.module.SCRIPT, token='a')
        with patch.object(self.module, 'process', return_value=('123', ['python3', self.module.SCRIPT, '_watch', 'a'])):
            self.assertTrue(self.module.alive(record))
            self.assertFalse(self.module.alive(dict(record, token='b')))
            self.assertFalse(self.module.alive(dict(record, start='124')))
            self.assertFalse(self.module.alive(dict(record, script='/other')))

    def test_conversion_uses_offset_and_hysteresis_limits(self):
        (self.als / 'in_illuminance_offset').write_text('10')
        self.assertEqual(self.module.lux(self.als), 3.0)
        self.assertEqual(self.module.target(10, 0), 3)
        self.assertEqual(self.module.target(30, 3), 0)
        self.assertEqual(self.module.target(20, 2), 2)

    def test_invalid_cli_never_writes(self):
        for args in [('auto', 'on'), ('auto', 'off'), ('1',), ('status',), ('auto', 'bad')]:
            self.call(*args, ok=False)
        self.assertFalse((self.root / 'writes').exists())


if __name__ == '__main__':
    unittest.main(verbosity=2)
