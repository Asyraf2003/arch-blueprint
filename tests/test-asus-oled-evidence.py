#!/usr/bin/env python3
"""Read-only checks against the separately retained ASUS raw capture."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('asus_evidence', ROOT / 'scripts/analyze-asus-oled-shifter.py')
evidence = importlib.util.module_from_spec(spec)
spec.loader.exec_module(evidence)
CAPTURE = Path(os.environ.get('ASUS_OLED_CAPTURE', str(ROOT.parent / 'arch/pc/pc/zenbook-um3406ga/raw/oled-care-2026-09-26')))


@unittest.skipUnless((CAPTURE / 'AsusOLEDShifter.exe').is_file(), 'external OEM capture unavailable; not redistributed')
class CapturedEvidence(unittest.TestCase):
    def test_config_to_native_timer_and_offset_values(self):
        result = evidence.analyze(CAPTURE / 'AsusOLEDShifter.exe', CAPTURE / 'config.ini')
        self.assertEqual(result['kind'], 'STATIC_BINARY_EVIDENCE')
        self.assertEqual(result['default_interval_seconds'], 200)
        self.assertEqual(result['captured_timer_milliseconds'], 200000)
        self.assertEqual(result['wallpaper_radius_px'], 1)
        self.assertEqual(result['desktop_icon_radius_px'], 1)
        self.assertEqual(result['fse_offsets_px'], [[0, 0], [1, 0], [1, 1], [0, 1],
                                                 [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]])
        self.assertEqual([x['import'] for x in result['anchors']],
                         ['GetPrivateProfileIntW', 'SetTimer', 'WaitForMultipleObjects', 'SetWindowPos'])

    def test_modified_binary_is_rejected_before_deductions(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'modified.exe'
            raw = bytearray((CAPTURE / 'AsusOLEDShifter.exe').read_bytes())
            raw[0x56f60 - 0x1600] ^= 1
            path.write_bytes(raw)
            with self.assertRaisesRegex(evidence.EvidenceError, 'Unknown binary hash'):
                evidence.analyze(path)

    def test_configuration_cannot_execute_code_or_interpolation(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'config.ini'
            path.write_text('[SystemInfo]\nShiftInterval=$(touch UNEXPECTED)\n')
            with self.assertRaises(ValueError):
                evidence.analyze(CAPTURE / 'AsusOLEDShifter.exe', path)
            self.assertFalse((Path(directory) / 'UNEXPECTED').exists())

    def test_captured_config_checksum_is_explained_by_line_endings(self):
        raw = (CAPTURE / 'config.ini').read_bytes()
        canonical = raw.replace(b'\r\n', b'\n')
        windows = canonical.replace(b'\n', b'\r\n')
        self.assertEqual(hashlib.sha256(windows).hexdigest(),
                         '4a7a8bd08c983dc7a8d41e82d43a214a5a0ef4cc1d081337fbb0366e56678e11')

    def test_analysis_leaves_captured_files_unchanged(self):
        names = ['AsusOLEDShifter.exe', 'config.ini']
        before = {name: (CAPTURE / name).read_bytes() for name in names}
        json.dumps(evidence.analyze(CAPTURE / names[0], CAPTURE / names[1]))
        self.assertEqual(before, {name: (CAPTURE / name).read_bytes() for name in names})


if __name__ == '__main__':
    unittest.main()
