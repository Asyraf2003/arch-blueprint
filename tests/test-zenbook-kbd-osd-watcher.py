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
        self.bin = self.root / "bin"
        self.bin.mkdir()
        mock = self.bin / "zenbook-osd"
        mock.write_text("#!/usr/bin/env bash\nprintf '%s:%s\\n' \"$1\" \"$2\" >> \"$OSD_TEST_LOG\"\n")
        mock.chmod(0o755)
        self.watch = self.bin / "zenbook-kbd-osd-watch"
        self.watch.write_bytes(WATCH.read_bytes())
        self.watch.chmod(0o755)
        self.env = dict(os.environ, ZENBOOK_KBD_LED_PATH=str(self.led),
                        OSD_TEST_LOG=str(self.log), XDG_RUNTIME_DIR=str(self.root))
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
        time.sleep(0.25)
        self.assertIsNone(self.proc.poll())

    def lines(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def test_no_popup_on_start_and_only_on_change(self):
        self.start()
        self.assertEqual(self.lines(), [])
        self.led.write_text("0\n")
        time.sleep(0.25)
        self.assertEqual(self.lines(), ["keyboard:status"])
        self.led.write_text("1\n")
        time.sleep(0.25)
        self.assertEqual(self.lines(), ["keyboard:status", "keyboard:status"])
        time.sleep(0.25)
        self.assertEqual(len(self.lines()), 2)

    def test_second_instance_exits_without_duplicate(self):
        self.start()
        second = subprocess.run([str(self.watch)], env=self.env,
                                capture_output=True, timeout=3)
        self.assertEqual(second.returncode, 0)
        self.led.write_text("2\n")
        time.sleep(0.25)
        self.assertEqual(self.lines(), ["keyboard:status"])

    def test_missing_led_exits_before_start(self):
        self.led.unlink()
        result = subprocess.run([str(self.watch)], env=self.env,
                                capture_output=True, timeout=3)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b'unreadable keyboard LED', result.stderr)

    def test_out_of_range_ignored(self):
        self.start()
        self.led.write_text("oops\n")
        time.sleep(0.22)
        self.assertEqual(self.lines(), [])
        self.led.write_text("0\n")
        time.sleep(0.22)
        self.assertEqual(self.lines(), ["keyboard:status"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
