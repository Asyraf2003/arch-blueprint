"""OEM assets with exact staged CLI; no live audio graph or gain changes."""
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]


class StagedCLI(unittest.TestCase):
    def test_exact_cli_accepts_native_assets_and_foreign_cli_still_refuses(self):
        spec = importlib.util.spec_from_file_location('oem_assets', ROOT / 'desired/host/zenbook/audio/reconcile.py')
        owner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(owner)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            owner.STATE = root / 'state'
            owner.STATE.mkdir()
            owner.TARGETS = [root / str(i) for i in range(len(owner.SOURCES))]
            owner.TARGETS[0].write_bytes(owner.SOURCES[0].read_bytes())
            owner.TARGETS[0].chmod(0o755)
            with patch.dict(os.environ, {'XDG_RUNTIME_DIR': str(root / 'runtime')}):
                owner.apply()
                receipt = json.loads((owner.STATE / 'latest.json').read_text())
                owner.rollback(receipt['backup'])
                self.assertEqual(owner.TARGETS[0].read_bytes(), owner.SOURCES[0].read_bytes())
                self.assertFalse(any(path.exists() for path in owner.TARGETS[1:]))
                owner.TARGETS[0].write_bytes(b'operator audio')
                with self.assertRaisesRegex(RuntimeError, 'drift'):
                    owner.apply()


if __name__ == '__main__':
    unittest.main()
