"""Fresh-file/owner overlap with a recorded compiler; no display activation."""
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]


class StagedCLI(unittest.TestCase):
    def test_only_exact_staged_cli_is_adopted_and_rollback_retains_it(self):
        spec = importlib.util.spec_from_file_location('fokus_assets', ROOT / 'desired/host/zenbook/fokus/reconcile.py')
        owner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(owner)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            owner.STATE = root / 'state'
            owner.STATE.mkdir()
            owner.TARGETS = [root / 'fokus', root / 'overlay', root / 'build.json']
            owner.TARGETS[0].write_bytes(owner.CLI.read_bytes())
            owner.TARGETS[0].chmod(0o755)
            def compile(args, **kwargs):
                Path(args[-1]).write_bytes(b'DUMMY_NATIVE_HELPER')
                return __import__('subprocess').CompletedProcess(args, 0)
            with patch.dict(os.environ, {'XDG_RUNTIME_DIR': str(root / 'runtime')}), \
                    patch.object(owner.shutil, 'which', return_value='/dummy/picom'), \
                    patch.object(owner.subprocess, 'run', side_effect=compile):
                owner.apply()
                receipt = __import__('json').loads((owner.STATE / 'latest.json').read_text())
                owner.rollback(receipt['backup'])
                self.assertEqual(owner.TARGETS[0].read_bytes(), owner.CLI.read_bytes())
                self.assertFalse(owner.TARGETS[1].exists())
                owner.TARGETS[0].write_bytes(b'operator edit')
                with self.assertRaisesRegex(RuntimeError, 'drift'):
                    owner.apply()


if __name__ == '__main__':
    unittest.main()
