"""Real rclone copies into a temporary local alias; no account, host unit or cloud writes."""
import fcntl
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
OWNER = ROOT / 'desired/host/zenbook/libexec/arch-drive-sync'
CONTROLLER = ROOT / 'desired/host/zenbook/bin/ds'


class PersonalDrive(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='personal-drive-')
        self.addCleanup(self.temp.cleanup)
        self.folder = Path(self.temp.name)
        self.home = self.folder / 'home with spaces'
        self.home.mkdir()
        self.remote = self.folder / 'raw remote'
        self.config = self.folder / 'rclone.conf'
        # The provider is real; alias confines every destination to the fixture.
        # Runtime My Drive validation is tested separately, without network access.
        self.config.write_text('[ArchClone]\ntype = alias\nremote = ' + str(self.remote) + '\n')
        self.provider = shutil.which('rclone')
        self.assertIsNotNone(self.provider, 'Install native rclone for this fixture')
        for name in ('media', 'document', 'download'):
            (self.home / name / 'nested').mkdir(parents=True)
            (self.home / name / 'nested/original.bin').write_bytes(b'original\x00' + name.encode())
            (self.home / name / 'empty').mkdir()

    def shell(self, body, **env):
        return subprocess.run(['bash', '-c', 'set -Eeuo pipefail\nsource ' +
                               shlex.quote(str(OWNER)) + '\n' + body],
                              env={**os.environ, **env}, capture_output=True, text=True)

    def copy(self, provider=None, **env):
        args = [self.home, self.config, self.folder / 'copy.lock', provider or self.provider]
        return self.shell('copy_personal_folders ' + ' '.join(shlex.quote(str(x)) for x in args), **env)

    def test_only_three_raw_trees_copy_and_links_never_escape_them(self):
        outside = self.home / '.ssh'
        outside.mkdir()
        (outside / 'not-selected').write_text('PRIVATE_DUMMY_OUTSIDE')
        (self.home / 'media/outside-link').symlink_to(outside, target_is_directory=True)
        (self.home / 'download/key-link').symlink_to(outside / 'not-selected')
        result = self.copy(RCLONE_COPY_LINKS='true', RCLONE_LINKS='true')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('DRIVE_COPY_COMPLETED=3 DRIVE_COPY_FAILED=0', result.stdout)
        for source, destination in (('media', 'media'), ('document', 'documents'), ('download', 'downloads')):
            self.assertEqual((self.remote / 'mypc' / destination / 'nested/original.bin').read_bytes(),
                             (self.home / source / 'nested/original.bin').read_bytes())
            self.assertTrue((self.remote / 'mypc' / destination / 'empty').is_dir())
        self.assertEqual({p.name for p in (self.remote / 'mypc').iterdir()}, {'media', 'documents', 'downloads'})
        self.assertFalse((self.remote / 'mypc/media/outside-link').exists())
        self.assertFalse((self.remote / 'mypc/downloads/key-link').exists())
        self.assertFalse(list(self.remote.rglob('*.rclonelink')))
        self.assertNotIn('PRIVATE_DUMMY_OUTSIDE', result.stdout + result.stderr)

    def test_local_deletion_retains_remote_files_and_legacy_folders(self):
        legacy = self.remote / 'mypc/docs'
        legacy.mkdir(parents=True)
        (legacy / 'keep.txt').write_text('legacy original')
        self.assertEqual(self.copy().returncode, 0)
        original = (self.remote / 'mypc/media/nested/original.bin').read_bytes()
        (self.home / 'media/nested/original.bin').unlink()
        result = self.copy()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.remote / 'mypc/media/nested/original.bin').read_bytes(), original)
        self.assertEqual((legacy / 'keep.txt').read_text(), 'legacy original')

    def test_one_provider_failure_still_copies_other_folders_and_returns_failure(self):
        provider = self.folder / 'failing-provider'
        provider.write_text('#!/bin/sh\nif [ "$3" = ArchClone:mypc/documents ]; then exit 19; fi\nexec ' +
                            shlex.quote(self.provider) + ' "$@"\n')
        provider.chmod(0o755)
        result = self.copy(provider)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn('DRIVE_FOLDER=documents STATUS=FAIL REASON=PROVIDER', result.stderr)
        self.assertIn('DRIVE_COPY_COMPLETED=2 DRIVE_COPY_FAILED=1', result.stdout)
        self.assertTrue((self.remote / 'mypc/media/nested/original.bin').is_file())
        self.assertTrue((self.remote / 'mypc/downloads/nested/original.bin').is_file())

    def test_symlinked_source_is_preserved_and_other_folders_continue(self):
        shutil.rmtree(self.home / 'media')
        (self.home / 'media').symlink_to(self.home / 'document', target_is_directory=True)
        result = self.copy()
        self.assertEqual(result.returncode, 1)
        self.assertIn('DRIVE_FOLDER=media STATUS=FAIL REASON=SOURCE_DIRECTORY', result.stderr)
        self.assertTrue((self.home / 'media').is_symlink())
        self.assertFalse((self.remote / 'mypc/media').exists())
        self.assertTrue((self.remote / 'mypc/documents/nested/original.bin').is_file())

    def test_existing_copy_lock_reports_skipped_without_starting_a_second_copy(self):
        with (self.folder / 'copy.lock').open('w') as stream:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
            result = self.copy()
        self.assertEqual(result.returncode, 0)
        self.assertIn('DRIVE_COPY=SKIPPED REASON=ACTIVE_COPY', result.stdout)
        self.assertNotIn('STATUS=PASS', result.stdout)
        self.assertFalse(self.remote.exists())

    def test_runtime_accepts_only_plain_my_drive_and_does_not_print_credentials(self):
        for body, expected in (
            ('[ArchClone]\ntype = drive\ntoken = NEVER_PRINT\nroot_folder_id = OLD_SCOPE\n', 0),
            ('[ArchClone]\ntype = crypt\npassword = NEVER_PRINT\n', 2),
            ('[ArchClone]\ntype = alias\nremote = NEVER_PRINT\n', 2),
            ('[ArchClone]\ntype = drive\nteam_drive = NEVER_PRINT\n', 2),
            ('MALFORMED_NEVER_PRINT', 2),
        ):
            with self.subTest(expected=expected, body=body.splitlines()[0]):
                self.config.write_text(body)
                result = self.shell('plain_drive_config ' + shlex.quote(str(self.config)))
                self.assertEqual(result.returncode, expected)
                self.assertNotIn('NEVER_PRINT', result.stdout + result.stderr)

    def test_controller_prepares_user_folders_without_enabling_a_timer(self):
        for name in ('media', 'document', 'download'):
            shutil.rmtree(self.home / name)
        tools = self.folder / 'tools'
        tools.mkdir()
        (tools / 'systemctl').write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$DRIVE_TEST_CALLS"\n')
        (tools / 'systemctl').chmod(0o755)
        calls = self.folder / 'calls'
        result = subprocess.run(['bash', str(CONTROLLER), 'on'], env={**os.environ,
                                'HOME': str(self.home), 'PATH': str(tools) + ':' + os.environ['PATH'],
                                'DRIVE_TEST_CALLS': str(calls)}, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        for name in ('media', 'document', 'download'):
            self.assertEqual((self.home / name).stat().st_uid, os.getuid())
        self.assertEqual(calls.read_text(), '--user start drive-sync.timer\n')


if __name__ == '__main__':
    unittest.main()
