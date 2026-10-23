#!/usr/bin/env python3
"""No hardware or X11 required. Exercise the firmware LED-change watcher with mocks."""
import os
from pathlib import Path
import subprocess
import tempfile
import time
import unittest

WATCH = Path(__file__).resolve().parents[1] / "desired/host/zenbook/bin/zenbook-kbd-osd-watch"


class KeyboardWatcherTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.led = self.root / "brightness"
        self.led.write_text("3\n")
        self.log = self.root / "events.txt"
        self.ready = self.root / "ready.txt"
        self.bin = self.root / "bin"
        self.bin.mkdir()
        mock = self.bin / "zenbook-osd"
        mock.write_text("#!/usr/bin/env bash\nprintf '%s:%s\\n' \"$1\" \"$2\" >> \"$OSD_TEST_LOG\"\n")
        mock.chmod(0o755)
        # A sysfs read returns a complete value. Atomic fixture replacement
        # avoids transient empty reads caused by truncating an ordinary file.
        sleeper = self.bin / "sleep"
        sleeper.write_text('#!/bin/sh\nprintf ".\\n" >> "$OSD_TEST_READY"\nexec /usr/bin/sleep "$@"\n')
        sleeper.chmod(0o755)
        self.watch = self.bin / "zenbook-kbd-osd-watch"
        self.watch.write_bytes(WATCH.read_bytes())
        self.watch.chmod(0o755)
        self.env = dict(os.environ, ZENBOOK_KBD_LED_PATH=str(self.led),
                        OSD_TEST_LOG=str(self.log), OSD_TEST_READY=str(self.ready),
                        XDG_RUNTIME_DIR=str(self.root), PATH=str(self.bin) + ':' + os.environ['PATH'])
        self.proc = None

    def tearDown(self):
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=2)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=2)

    def start(self):
        self.proc = subprocess.Popen([str(self.watch)], env=self.env,
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.wait_until(lambda: self.ready.exists())
        self.assertIsNone(self.proc.poll())

    def wait_until(self, predicate):
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            if predicate():
                return
            time.sleep(0.01)
        self.fail('watcher fixture did not reach the expected state')

    def set_led(self, text):
        candidate = self.led.with_suffix('.new')
        candidate.write_text(text)
        candidate.replace(self.led)

    def wait_cycles(self, count=2):
        previous = len(self.ready.read_text().splitlines())
        self.wait_until(lambda: len(self.ready.read_text().splitlines()) >= previous + count)

    def lines(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def test_no_popup_on_start_and_only_on_change(self):
        self.start()
        self.assertEqual(self.lines(), [])
        self.set_led("0\n")
        self.wait_until(lambda: len(self.lines()) >= 1)
        self.assertEqual(self.lines(), ["keyboard:status"])
        self.set_led("1\n")
        self.wait_until(lambda: len(self.lines()) >= 2)
        self.assertEqual(self.lines(), ["keyboard:status", "keyboard:status"])
        self.wait_cycles()
        self.assertEqual(len(self.lines()), 2)

    def test_second_instance_exits_without_duplicate(self):
        self.start()
        second = subprocess.run([str(self.watch)], env=self.env,
                                capture_output=True, timeout=3)
        self.assertEqual(second.returncode, 0)
        self.set_led("2\n")
        self.wait_until(lambda: len(self.lines()) >= 1)
        self.assertEqual(self.lines(), ["keyboard:status"])

    def test_missing_led_exits_before_start(self):
        self.led.unlink()
        result = subprocess.run([str(self.watch)], env=self.env,
                                capture_output=True, timeout=3)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b'unreadable keyboard LED', result.stderr)

    def test_out_of_range_ignored(self):
        self.start()
        self.set_led("oops\n")
        self.wait_cycles()
        self.assertEqual(self.lines(), [])
        self.set_led("0\n")
        self.wait_until(lambda: len(self.lines()) >= 1)
        self.assertEqual(self.lines(), ["keyboard:status"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
