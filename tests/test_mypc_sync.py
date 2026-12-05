"""Exercise real MYPC asymmetric sync on two isolated local trees, with no Google credentials."""
import importlib.machinery
import importlib.util
import json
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


class RealAsymmetricSync(unittest.TestCase):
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

    def sync(self, initial=False, dry=False, folders=None, recover=False):
        mypc.synchronize(self.home, self.state, initial=initial, dry=dry, folders=folders, recover=recover)

    def user_files(self, directory):
        return sorted(
            p.relative_to(directory).as_posix()
            for p in directory.rglob('*')
            if p.is_file() and p.name != mypc.MARKER
        )

    def test_four_operator_cases_all_folders(self):
        """Verify exact operator rules:
        - PC 5, Drive 4 -> 5, 5
        - PC 2, Drive 5 -> 5, 5
        - PC deleted -> 0, 5 (and stays 0, 5 on repeated syncs)
        - Drive deleted -> 0, 0 (archived locally before removal)
        """
        # 1. PC 5, Drive 4 -> 5, 5
        left, right = self.home / 'documents', self.cloud / 'documents'
        for i in range(4):
            (left / f'f{i}.txt').write_text(f'shared-{i}')
            (right / f'f{i}.txt').write_text(f'shared-{i}')
        (left / 'f4.txt').write_text('pc-extra')
        self.sync(initial=True)
        self.assertEqual(len(self.user_files(left)), 5)
        self.assertEqual(len(self.user_files(right)), 5)
        self.assertEqual((right / 'f4.txt').read_text(), 'pc-extra')

        # 2. PC 2, Drive 5 (fresh files on Drive) -> 5, 5
        pic_l, pic_r = self.home / 'pictures', self.cloud / 'pictures'
        for i in range(2):
            (pic_l / f'p{i}.jpg').write_text(f'p-{i}')
        for i in range(5):
            (pic_r / f'p{i}.jpg').write_text(f'p-{i}')
        self.sync()
        self.assertEqual(len(self.user_files(pic_l)), 5)
        self.assertEqual(len(self.user_files(pic_r)), 5)

        # 3. PC deleted -> 0, 5 (kept on Drive, NOT re-downloaded to PC even on repeat syncs)
        for i in range(5):
            (left / f'f{i}.txt').unlink()
        self.sync()
        self.assertEqual(len(self.user_files(left)), 0)
        self.assertEqual(len(self.user_files(right)), 5)
        # Repeat sync must stay 0, 5!
        self.sync()
        self.assertEqual(len(self.user_files(left)), 0)
        self.assertEqual(len(self.user_files(right)), 5)

        # 4. Drive deleted -> 0, 0 (archived to ~/.history/mypc before local delete)
        for i in range(5):
            (pic_r / f'p{i}.jpg').unlink()
        self.sync()
        self.assertEqual(len(self.user_files(pic_l)), 0)
        self.assertEqual(len(self.user_files(pic_r)), 0)
        for i in range(5):
            backups = list((self.home / '.history/mypc/pictures').glob(f'*/local/p{i}.jpg'))
            self.assertEqual(len(backups), 1)
            self.assertEqual(backups[0].read_text(), f'p-{i}')
        self.assertFalse((self.cloud / '.history').exists())

    def test_edits_both_directions_and_conflicts(self):
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'from-pc').write_text('pc')
        (right / 'from-drive').write_text('cloud')
        self.sync(initial=True)
        self.assertEqual((right / 'from-pc').read_text(), 'pc')
        self.assertEqual((left / 'from-drive').read_text(), 'cloud')

        # Unilateral edits propagate cleanly with pre-overwrite archives.
        (left / 'from-pc').write_text('edited on pc')
        os.utime(left / 'from-pc', (1700000100, 1700000100))
        (right / 'from-drive').write_text('edited in cloud')
        os.utime(right / 'from-drive', (1700000100, 1700000100))
        self.sync()
        self.assertEqual((right / 'from-pc').read_text(), 'edited on pc')
        self.assertEqual((left / 'from-drive').read_text(), 'edited in cloud')
        self.assertTrue(list((self.home / '.history/mypc/documents').glob('*/drive/from-pc')))
        self.assertTrue(list((self.home / '.history/mypc/documents').glob('*/local/from-drive')))

        # Simultaneous conflicting edits preserve both versions (newer wins + numbered conflict).
        (left / 'from-pc').write_text('left conflict')
        (right / 'from-pc').write_text('right conflict')
        os.utime(left / 'from-pc', (1700000210, 1700000210))
        os.utime(right / 'from-pc', (1700000220, 1700000220))
        self.sync()
        contents = {p.read_text() for p in left.glob('from-pc*')}
        self.assertIn('left conflict', contents)
        self.assertIn('right conflict', contents)
        self.assertEqual((left / 'from-pc').read_text(), 'right conflict')
        self.assertEqual((right / 'from-pc').read_text(), 'right conflict')

    def test_pc_recreate_after_local_delete_uploads_again(self):
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'note.txt').write_text('v1')
        self.sync(initial=True)
        (left / 'note.txt').unlink()
        self.sync()
        self.assertFalse((left / 'note.txt').exists())
        self.assertEqual((right / 'note.txt').read_text(), 'v1')
        # Recreate on PC with new content -> uploads to Drive and archives old Drive version.
        (left / 'note.txt').write_text('v2 recreated')
        os.utime(left / 'note.txt', (1800000000, 1800000000))
        self.sync()
        self.assertEqual((right / 'note.txt').read_text(), 'v2 recreated')
        self.assertTrue(list((self.home / '.history/mypc/documents').glob('*/drive/note.txt')))

    def test_failed_archive_stops_remote_overwrite(self):
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'keep').write_text('v1')
        self.sync(initial=True)
        (left / 'keep').write_text('v2 modified')
        os.utime(left / 'keep', (1800000000, 1800000000))
        original = mypc.run
        def fail_archive(args, **kwargs):
            if args[1] == 'copy' and args[2] == 'MYPC:documents':
                raise subprocess.CalledProcessError(1, args)
            return original(args, **kwargs)
        with patch.object(mypc, 'run', side_effect=fail_archive):
            with self.assertRaises(RuntimeError):
                self.sync()
        self.assertEqual((right / 'keep').read_text(), 'v1')

    def test_nested_and_history_symlinks_are_refused_without_remote_changes(self):
        self.sync(initial=True)
        outside = Path(self.tmp.name) / 'outside'
        outside.mkdir()
        (outside / 'private').write_text('private fixture')
        (self.home / 'documents/link').symlink_to(outside, target_is_directory=True)
        with self.assertRaises(RuntimeError):
            self.sync()
        self.assertFalse((self.cloud / 'documents/link').exists())
        (self.home / 'documents/link').unlink()
        (self.home / '.history').rename(self.home / '.history-retained')
        (self.home / '.history').symlink_to(outside, target_is_directory=True)
        with self.assertRaises(RuntimeError):
            self.sync()
        self.assertFalse((outside / 'mypc').exists())

    def test_corrupt_snapshot_and_corrupt_legacy_listing_refuse_without_reset(self):
        self.sync(initial=True)
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'keep').write_text('keep')
        self.sync()
        snap = self.state / 'documents/snapshot.json'
        snap.write_text('{corrupt')
        with self.assertRaises(RuntimeError):
            self.sync()
        self.assertEqual((right / 'keep').read_text(), 'keep')

        # Missing snapshot + corrupt legacy listing also refuses.
        snap.unlink()
        bad_lst = self.state / 'documents' / (mypc.canonical_path(left) + '..MYPC_documents.path1.lst')
        bad_lst.write_text('broken listing\n')
        with self.assertRaises(RuntimeError):
            self.sync()
        self.assertEqual((right / 'keep').read_text(), 'keep')

    def test_explicit_recover_uploads_local_and_downloads_drive_without_deletes(self):
        self.sync(initial=True)
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'common.txt').write_text('same')
        self.sync()
        # Simulate lost history (like Dec 2 quota abort) + new files on both sides.
        (self.state / 'documents/snapshot.json').unlink()
        (left / 'local-new.pdf').write_text('from pc')
        (right / 'drive-new.pdf').write_text('from drive')
        # Normal run refuses without history.
        with self.assertRaises(RuntimeError):
            self.sync(folders=('documents',))
        # Explicit recover merges cleanly (5, 5) with zero deletes.
        self.sync(folders=('documents',), recover=True)
        self.assertEqual((right / 'local-new.pdf').read_text(), 'from pc')
        self.assertEqual((left / 'drive-new.pdf').read_text(), 'from drive')
        self.assertEqual((left / 'common.txt').read_text(), 'same')
        self.assertTrue((self.state / 'documents/snapshot.json').is_file())

    def test_legacy_bisync_listing_migrates_seamlessly(self):
        self.sync(initial=True)
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'kept.txt').write_text('kept')
        (left / 'deleted-on-pc.txt').write_text('keep on drive')
        (left / 'deleted-on-drive.txt').write_text('remove on pc')
        self.sync()
        # Replace snapshot.json with valid legacy .lst files matching prior state.
        snap = json.loads((self.state / 'documents/snapshot.json').read_text())
        (self.state / 'documents/snapshot.json').unlink()
        prefix = mypc.canonical_path(left) + '..MYPC_documents'
        for side, key in ((1, 'local'), (2, 'drive')):
            lines = ['# bisync listing v1 from 2026-12-04T10:00:00.000000000+0000']
            for rel, meta in snap[key].items():
                lines.append(f'- {meta["size"]} - - 2026-12-04T10:00:00.000000000+0000 {json.dumps(rel)}')
            (self.state / 'documents' / f'{prefix}.path{side}.lst').write_text('\n'.join(lines) + '\n')
        (left / 'deleted-on-pc.txt').unlink()
        (right / 'deleted-on-drive.txt').unlink()
        (left / 'brand-new.txt').write_text('new')
        self.sync(folders=('documents',))
        self.assertFalse((left / 'deleted-on-pc.txt').exists())
        self.assertTrue((right / 'deleted-on-pc.txt').exists())
        self.assertFalse((left / 'deleted-on-drive.txt').exists())
        self.assertFalse((right / 'deleted-on-drive.txt').exists())
        self.assertEqual((right / 'brand-new.txt').read_text(), 'new')

    def test_dry_run_makes_no_changes(self):
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'keep').write_text('keep')
        self.sync(initial=True)
        (left / 'new-local').write_text('x')
        (right / 'keep').unlink()
        self.sync(dry=True)
        self.assertTrue((left / 'keep').exists())
        self.assertFalse((right / 'new-local').exists())
        self.assertFalse(list((self.home / '.history/mypc/documents').glob('*/local/keep')))

    def test_nested_home_move_and_exact_seven_pairs(self):
        for name in mypc.FOLDERS:
            (self.home / name / 'original').write_text(name)
        self.sync(initial=True)
        for name, relative in mypc.LOCAL_PATHS.items():
            (self.home / name).rename(self.home / relative)
        for name in mypc.FOLDERS:
            (mypc.local_path(self.home, name) / 'added').write_text(name + ' added')
        (self.home / 'documents/templates/original').unlink()
        (self.cloud / 'music/original').write_text('changed on Drive')
        os.utime(self.cloud / 'music/original', (1800000000, 1800000000))
        self.sync()
        for name in mypc.FOLDERS:
            self.assertEqual((self.cloud / name / 'added').read_text(), name + ' added')
        self.assertEqual((self.home / 'media/music/original').read_text(), 'changed on Drive')
        # Local delete in templates keeps Drive copy (0, 5)!
        self.assertFalse((self.home / 'documents/templates/original').exists())
        self.assertTrue((self.cloud / 'templates/original').exists())
        for name in ('music', 'pictures', 'videos'):
            self.assertFalse((self.cloud / 'media' / name).exists())
        self.assertFalse((self.cloud / 'documents/templates').exists())

    def test_missing_markers_and_invalid_pair_isolation(self):
        self.sync(initial=True)
        left, right = self.home / 'documents', self.cloud / 'documents'
        (left / 'keep').write_text('local only')
        (right / mypc.MARKER).unlink()
        with self.assertRaises(RuntimeError):
            self.sync()
        self.assertEqual((left / 'keep').read_text(), 'local only')

        # Restore remote marker, break local marker on documents while templates stays healthy.
        (right / mypc.MARKER).touch()
        (left / mypc.MARKER).unlink()
        (self.home / 'templates/good').write_text('ok')
        with self.assertRaisesRegex(RuntimeError, 'documents'):
            self.sync()
        self.assertEqual((self.cloud / 'templates/good').read_text(), 'ok')

    def test_init_and_wrong_state_identity(self):
        self.sync(initial=True)
        (self.home / 'documents/new').write_text('wait')
        self.sync(initial=True)
        self.assertFalse((self.cloud / 'documents/new').exists())
        (self.state / 'documents/initialized.json').write_text('{}')
        with self.assertRaises(RuntimeError):
            self.sync()


if __name__ == '__main__':
    unittest.main()
