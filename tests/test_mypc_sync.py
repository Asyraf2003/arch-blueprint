"""Exercise real bisync on two isolated local trees, with no Google credentials."""
import importlib.machinery
import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

SOURCE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/drive-sync/mypc-sync'
loader = importlib.machinery.SourceFileLoader('mypc_sync', str(SOURCE))
spec = importlib.util.spec_from_loader(loader.name, loader)
mypc = importlib.util.module_from_spec(spec)
loader.exec_module(mypc)


class RealBisync(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root = Path(self.tmp.name)
        self.home, self.cloud, self.state = (root / item for item in ('home', 'cloud', 'state'))
        self.home.mkdir()
        self.cloud.mkdir()
        self.state.mkdir()
        for name in mypc.FOLDERS:
            (self.home / name).mkdir()
            (self.cloud / name).mkdir()
        self.config = root / 'rclone.conf'
        self.config.write_text(f'[MYPC]\ntype = alias\nremote = {self.cloud}\n')
        self.env = patch.dict(os.environ, {'RCLONE_CONFIG': str(self.config)})
        self.env.start()
        self.addCleanup(self.env.stop)

    def sync(self, initial=False):
        mypc.synchronize(self.home, self.state, initial=initial)

    def test_both_directions_conflicts_and_recoverable_deletions(self):
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'from-pc').write_text('pc')
        (right / 'from-drive').write_text('cloud')
        self.sync(initial=True)
        self.assertEqual((right / 'from-pc').read_text(), 'pc')
        self.assertEqual((left / 'from-drive').read_text(), 'cloud')
        (left / 'from-pc').write_text('edited on pc')
        (right / 'from-drive').write_text('edited in cloud')
        self.sync()
        self.assertEqual((right / 'from-pc').read_text(), 'edited on pc')
        self.assertEqual((left / 'from-drive').read_text(), 'edited in cloud')
        (left / 'from-pc').write_text('left conflict')
        (right / 'from-pc').write_text('right conflict')
        os.utime(left / 'from-pc', (1700000010, 1700000010))
        os.utime(right / 'from-pc', (1700000020, 1700000020))
        self.sync()
        contents = {p.read_text() for p in left.glob('from-pc*')}
        self.assertIn('left conflict', contents)
        self.assertIn('right conflict', contents)
        (left / 'from-drive').unlink()
        self.sync()
        self.assertFalse((right / 'from-drive').exists())
        backups = list((self.cloud / '.history/documents').rglob('from-drive'))
        self.assertTrue(backups)
        self.assertEqual(backups[0].read_text(), 'edited in cloud')
        (right / 'from-pc').unlink()
        self.sync()
        self.assertFalse((left / 'from-pc').exists())
        self.assertTrue(list((self.state / 'history/documents').rglob('from-pc')))

    def test_exact_seven_lowercase_pairs_and_excluded_home_data(self):
        expected = {'media', 'music', 'pictures', 'documents', 'videos', 'downloads', 'templates'}
        self.assertEqual(set(mypc.FOLDERS), expected)
        for name in expected:
            (self.home / name / 'from-pc').write_text(name + ' pc fixture')
            (self.cloud / name / 'from-drive').write_text(name + ' cloud fixture')
        for name in ('projects', 'bin', 'vaultwarden-data', 'desktop', 'public'):
            (self.home / name).mkdir()
            (self.home / name / 'excluded').write_text('fictional excluded fixture')
        legacy = self.state / 'Documents'
        legacy.mkdir()
        receipt = legacy / 'initialized.json'
        receipt.write_text('legacy receipt retained')
        self.sync(initial=True)
        for name in expected:
            self.assertEqual((self.cloud / name / 'from-pc').read_text(), name + ' pc fixture')
            self.assertEqual((self.home / name / 'from-drive').read_text(), name + ' cloud fixture')
        for name in ('projects', 'bin', 'vaultwarden-data', 'desktop', 'public', 'Documents'):
            self.assertFalse((self.cloud / name).exists())
        self.assertEqual(receipt.read_text(), 'legacy receipt retained')

    def test_missing_marker_stops_run_instead_of_reseeding(self):
        self.sync(initial=True)
        left, right = self.home / 'documents', self.cloud / 'documents'
        (right / 'keep').write_text('keep')
        (left / mypc.MARKER).unlink()
        with self.assertRaises(RuntimeError):
            self.sync()
        self.assertEqual((right / 'keep').read_text(), 'keep')
        self.assertFalse((left / mypc.MARKER).exists())

    def test_missing_folder_blocks_all_pairs(self):
        (self.home / 'templates').rmdir()
        with self.assertRaises(RuntimeError):
            self.sync(initial=True)
        self.assertFalse((self.home / 'documents' / mypc.MARKER).exists())

    def test_missing_cloud_marker_aborts_without_deleting_local_data(self):
        self.sync(initial=True)
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'keep').write_text('local only')
        (right / mypc.MARKER).unlink()
        with self.assertRaises(subprocess.CalledProcessError):
            self.sync()
        self.assertEqual((left / 'keep').read_text(), 'local only')
        self.assertFalse((right / mypc.MARKER).exists())

    def test_mass_deletion_guard_preserves_cloud_data(self):
        left, right = self.home / 'documents', self.cloud / 'documents'
        for number in range(5):
            (left / f'file{number}').write_text(str(number))
        self.sync(initial=True)
        for number in range(4):
            (left / f'file{number}').unlink()
        with self.assertRaises(subprocess.CalledProcessError):
            self.sync()
        self.assertTrue(all((right / f'file{number}').exists() for number in range(5)))

    def test_init_is_not_an_automatic_resync_for_established_pairs(self):
        self.sync(initial=True)
        (self.home / 'documents' / 'new').write_text('wait for normal run')
        self.sync(initial=True)
        self.assertFalse((self.cloud / 'documents' / 'new').exists())

    def test_wrong_state_identity_is_refused(self):
        self.sync(initial=True)
        (self.state / 'documents/initialized.json').write_text('{}')
        with self.assertRaises(RuntimeError):
            self.sync()


if __name__ == '__main__':
    unittest.main()
