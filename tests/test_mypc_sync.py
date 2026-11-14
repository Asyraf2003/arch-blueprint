"""Exercise real bisync on two isolated local trees, with no Google credentials."""
import importlib.machinery
import importlib.util
import os
from pathlib import Path
import subprocess
import shutil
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
        backups = list((self.home / '.history/mypc/documents').glob('*/drive/from-drive'))
        self.assertTrue(backups)
        self.assertIn('edited in cloud', [item.read_text() for item in backups])
        (right / 'from-pc').unlink()
        self.sync()
        self.assertFalse((left / 'from-pc').exists())
        self.assertTrue(list((self.home / '.history/mypc/documents').glob('*/local/from-pc')))
        self.assertFalse((self.cloud / '.history').exists())

    def test_local_delete_is_archived_before_bisync_and_failed_archive_stops_delete(self):
        left,right=self.home/'documents',self.cloud/'documents'
        (left/'keep').write_text('recover this');self.sync(initial=True)
        (left/'keep').unlink()
        original=mypc.run;seen=[]
        def guarded(args,**kwargs):
            if args[1]=='bisync' and args[2]==str(left):
                copies=list((self.home/'.history/mypc/documents').glob('*/drive/keep'))
                self.assertTrue(copies)
                self.assertEqual(copies[-1].read_text(),'recover this')
                self.assertTrue((right/'keep').exists())
                seen.append(True)
            return original(args,**kwargs)
        with patch.object(mypc,'run',side_effect=guarded):self.sync()
        self.assertTrue(seen)
        (left/'second').write_text('retained remotely');self.sync()
        (left/'second').unlink()
        def fail_archive(args,**kwargs):
            if args[1]=='copy' and args[2]=='MYPC:documents':
                raise subprocess.CalledProcessError(1,args)
            return original(args,**kwargs)
        with patch.object(mypc,'run',side_effect=fail_archive):
            with self.assertRaises(RuntimeError):self.sync()
        self.assertEqual((right/'second').read_text(),'retained remotely')

    def test_renames_both_directions_and_history_is_not_uploaded(self):
        left,right=self.home/'documents',self.cloud/'documents'
        for name in ('local-old','drive-old','stable'):(left/name).write_text(name)
        self.sync(initial=True)
        (left/'local-old').rename(left/'local-new');self.sync()
        self.assertFalse((right/'local-old').exists());self.assertTrue((right/'local-new').exists())
        (right/'drive-old').rename(right/'drive-new');self.sync()
        self.assertFalse((left/'drive-old').exists());self.assertTrue((left/'drive-new').exists())
        (self.home/'.history/private-fixture').write_text('never upload')
        self.sync();self.assertFalse((self.cloud/'.history').exists())

    def test_nested_and_history_symlinks_are_refused_without_remote_changes(self):
        self.sync(initial=True)
        outside=Path(self.tmp.name)/'outside';outside.mkdir();(outside/'private').write_text('private fixture')
        (self.home/'documents/link').symlink_to(outside,target_is_directory=True)
        with self.assertRaises(RuntimeError):self.sync()
        self.assertFalse((self.cloud/'documents/link').exists())
        (self.home/'documents/link').unlink()
        # Retain the existing archive; a replaced history root must not redirect writes.
        (self.home/'.history').rename(self.home/'.history-retained')
        (self.home/'.history').symlink_to(outside,target_is_directory=True)
        with self.assertRaises(RuntimeError):self.sync()
        self.assertFalse((outside/'mypc').exists())

    def test_corrupt_listing_refuses_run_without_resync(self):
        self.sync(initial=True)
        left,right=self.home/'documents',self.cloud/'documents'
        (left/'keep').write_text('keep');self.sync()
        listings=list((self.state/'documents').glob('*.path1.lst'))
        self.assertEqual(len(listings),1)
        listings[0].write_text('broken fixture listing\n')
        with self.assertRaises(RuntimeError):self.sync()
        self.assertEqual((right/'keep').read_text(),'keep')

    def test_dry_run_does_not_archive_or_propagate_local_delete(self):
        left,right=self.home/'documents',self.cloud/'documents'
        (left/'keep').write_text('keep');self.sync(initial=True)
        (left/'keep').unlink()
        mypc.synchronize(self.home,self.state,dry=True)
        self.assertTrue((right/'keep').exists())
        self.assertFalse(list((self.home/'.history/mypc/documents').glob('*/drive/keep')))

    def test_unchanged_nested_directories_do_not_break_prearchive(self):
        left,right=self.home/'documents',self.cloud/'documents'
        for name in ('nested/deep/unchanged','website/index.html','deleted'):
            p=left/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text('recoverable')
        self.sync(initial=True)
        self.sync()
        (left/'deleted').unlink();self.sync()
        copies=list((self.home/'.history/mypc/documents').glob('*/drive/deleted'))
        self.assertTrue(copies);self.assertEqual(copies[-1].read_text(),'recoverable')
        self.assertFalse((right/'deleted').exists())
        self.assertFalse(list((self.home/'.history/mypc/documents').glob('*/drive/nested/deep/unchanged')))

    def test_existing_pair_and_legacy_histories_survive_policy_upgrade(self):
        command=mypc.bisync_command
        def legacy(local,remote,state,backups,stamp,**kwargs):
            args=command(local,remote,state,backups,stamp,**kwargs)
            args[args.index('--backup-dir1')+1]=str(self.state/'history'/local.name/stamp)
            args+=['--backup-dir2','MYPC:.history/'+local.name+'/'+stamp]
            return args
        (self.home/'documents/keep').write_text('recover')
        with patch.object(mypc,'bisync_command',side_effect=legacy):self.sync(initial=True)
        legacy_dir=self.cloud/'.history';legacy_dir.mkdir(exist_ok=True)
        (legacy_dir/'retained').write_text('old history')
        listing_names={p.name for p in (self.state/'documents').glob('*.lst')}
        (self.home/'documents/keep').unlink();self.sync()
        self.assertEqual({p.name for p in (self.state/'documents').glob('*.lst')},listing_names)
        self.assertEqual((legacy_dir/'retained').read_text(),'old history')
        self.assertTrue(list((self.home/'.history/mypc/documents').glob('*/drive/keep')))

    def test_nested_home_move_keeps_pair_history_and_never_resyncs(self):
        for name in mypc.FOLDERS:
            (self.home/name/'original').write_text(name)
        self.sync(initial=True)
        old = {name: {p.name: p.read_bytes() for p in (self.state/name).glob('*.lst')}
               for name in mypc.LOCAL_PATHS}
        for name, relative in mypc.LOCAL_PATHS.items():
            (self.home/name).rename(self.home/relative)
        for name in mypc.FOLDERS:
            (mypc.local_path(self.home,name)/'added').write_text(name+' added')
        (self.home/'documents/templates/original').unlink()
        (self.cloud/'music/original').write_text('changed on Drive')
        commands=[];native=mypc.run
        def observed(args,**kwargs):
            commands.append(args)
            return native(args,**kwargs)
        with patch.object(mypc,'run',side_effect=observed):
            self.sync()
        self.assertTrue(commands)
        self.assertFalse(any('--resync' in args for args in commands))
        for name in mypc.FOLDERS:
            self.assertEqual((self.cloud/name/'added').read_text(),name+' added')
        self.assertEqual((self.home/'media/music/original').read_text(),'changed on Drive')
        self.assertFalse((self.cloud/'templates/original').exists())
        self.assertTrue(list((self.home/'.history/mypc/templates').glob('*/drive/original')))
        for name in ('music','pictures','videos'):
            self.assertFalse((self.cloud/'media'/name).exists())
        self.assertFalse((self.cloud/'documents/templates').exists())
        for name,files in old.items():
            for file,data in files.items():
                self.assertEqual((self.state/name/file).read_bytes(),data)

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
        with self.assertRaises(RuntimeError):
            self.sync()
        self.assertEqual((left / 'keep').read_text(), 'local only')
        self.assertFalse((right / mypc.MARKER).exists())

    def test_mass_local_delete_is_archived_then_propagated(self):
        left, right = self.home / 'pictures', self.cloud / 'pictures'
        for number in range(7):
            (left / f'photo{number}').write_text(f'unique-{number}')
        self.sync(initial=True)
        for number in range(7):
            (left / f'photo{number}').unlink()
        self.sync()
        for number in range(7):
            self.assertFalse((right / f'photo{number}').exists())
            backups = list((self.home / '.history/mypc/pictures').glob(
                f'*/drive/photo{number}'))
            self.assertEqual(len(backups), 1)
            self.assertEqual(backups[0].read_text(), f'unique-{number}')
        self.assertTrue((right / mypc.MARKER).is_file())

    def test_mass_drive_delete_is_archived_locally_then_propagated(self):
        left, right = self.home / 'pictures', self.cloud / 'pictures'
        for number in range(7):
            (left / f'photo{number}').write_text(f'unique-{number}')
        self.sync(initial=True)
        for number in range(7):
            (right / f'photo{number}').unlink()
        self.sync()
        for number in range(7):
            self.assertFalse((left / f'photo{number}').exists())
            backups = list((self.home / '.history/mypc/pictures').glob(
                f'*/local/photo{number}'))
            self.assertEqual(len(backups), 1)
            self.assertEqual(backups[0].read_text(), f'unique-{number}')

    def test_one_pair_archive_failure_does_not_block_other_pairs(self):
        self.sync(initial=True)
        (self.home / 'pictures' / 'blocked').write_text('must stay local')
        (self.home / 'documents' / 'independent').write_text('must sync')
        original = mypc.run
        def fail_pictures(args, **kwargs):
            if args[1] == 'copy' and args[2] == 'MYPC:pictures':
                raise subprocess.CalledProcessError(1, args)
            return original(args, **kwargs)
        with patch.object(mypc, 'run', side_effect=fail_pictures):
            with self.assertRaisesRegex(RuntimeError, 'pictures'):
                self.sync()
        self.assertFalse((self.cloud / 'pictures' / 'blocked').exists())
        self.assertEqual((self.cloud / 'documents' / 'independent').read_text(),
                         'must sync')
        self.sync()
        self.assertEqual((self.cloud / 'pictures' / 'blocked').read_text(),
                         'must stay local')

    def test_one_invalid_local_pair_does_not_block_healthy_pairs(self):
        self.sync(initial=True)
        (self.home / 'templates').rename(self.home / 'templates-hidden')
        (self.home / 'documents' / 'good').write_text('kept')
        with self.assertRaisesRegex(RuntimeError, 'templates'):
            self.sync()
        self.assertEqual((self.cloud / 'documents' / 'good').read_text(), 'kept')
        self.assertTrue((self.cloud / 'templates' / mypc.MARKER).exists())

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
