"""Real file installation without Google, systemd activation, or a desktop session."""
import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import unittest

REPO = Path(__file__).resolve().parents[1]
INSTALLER = REPO / 'scripts/setup-mypc-sync.sh'


class MYPCInstallation(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.home = Path(self.temp.name)
        self.bin = self.home / 'test-bin'
        self.bin.mkdir()
        self.env = dict(os.environ, HOME=str(self.home), XDG_STATE_HOME=str(self.home / '.local/state'),
                        PATH=str(self.bin) + ':' + os.environ['PATH'])
        (self.bin / 'inotifywait').write_text('#!/bin/sh\nexit 0\n')
        (self.bin / 'inotifywait').chmod(0o755)
        # Any call to these providers fails and leaves evidence, including a
        # background call whose nonzero status might otherwise be ignored.
        for name in ('systemctl', 'rclone', 'sudo', 'dbus-run-session'):
            p = self.bin / name
            p.write_text('#!/bin/sh\nprintf "%s\\n" "$0 $*" >> "$HOME/forbidden-calls"\nexit 98\n')
            p.chmod(0o755)

    def run_installer(self, *args, ok=True):
        p = subprocess.run(['bash', str(INSTALLER), *args], env=self.env,
                           text=True, capture_output=True, timeout=20)
        if ok:
            self.assertEqual(p.returncode, 0, p.stderr)
        else:
            self.assertNotEqual(p.returncode, 0)
        self.assertFalse((self.home / 'forbidden-calls').exists())
        return p

    def snapshot(self):
        return {str(p.relative_to(self.home)): (p.read_bytes(), p.stat().st_mode & 0o777,
                                                p.stat().st_mtime_ns)
                for p in self.home.rglob('*') if p.is_file() and not p.is_symlink()}

    def seed_private_state(self):
        for rel, data in {
            '.config/rclone/rclone.conf': b'[MYPC]\ntype=drive\ntoken=synthetic-kept-token\n',
            '.local/state/arch-blueprint/mypc-sync/documents/accepted.path1.lst': b'accepted listing',
            '.local/state/arch-blueprint/mypc-sync/documents/initialized.json': b'{"retained":true}',
            '.history/mypc/documents/previous/drive/keep': b'recoverable old version',
        }.items():
            path = self.home / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            path.chmod(0o600)
        enabled = self.home / '.config/systemd/user/timers.target.wants/drive-sync.timer'
        enabled.parent.mkdir(parents=True)
        enabled.symlink_to('../drive-sync.timer')
        return enabled

    def test_fresh_install_is_complete_without_auth_or_activation(self):
        self.run_installer()
        self.assertIn('MYPC_FILES_VERIFY=PASS', self.run_installer('verify').stdout)
        self.assertFalse((self.home / '.config/rclone').exists())
        for rel in ('media/music', 'media/pictures', 'media/videos', 'documents/templates', 'downloads'):
            self.assertTrue((self.home / rel).is_dir())
        for name in ('mypc-sync', 'mypc-watch', 'ds'):
            self.assertEqual((self.home / '.local/bin' / name).stat().st_mode & 0o777, 0o755)
        for name in ('drive-sync.service', 'drive-sync.timer', 'drive-sync-watch.service'):
            self.assertEqual((self.home / '.config/systemd/user' / name).stat().st_mode & 0o777, 0o644)

    def test_reinstall_and_verification_preserve_credentials_history_and_scheduler_intent(self):
        enabled = self.seed_private_state()
        private_before = self.snapshot()
        self.run_installer('apply')
        for rel, expected in private_before.items():
            self.assertEqual(self.snapshot()[rel], expected)
        self.assertEqual(os.readlink(enabled), '../drive-sync.timer')
        installed = self.snapshot()
        self.assertIn('UNCHANGED', self.run_installer('apply').stdout)
        self.run_installer('verify')
        self.assertEqual(self.snapshot(), installed)
        self.assertEqual(len(list((self.home / '.local/state/arch-blueprint/mypc-sync').glob('install.*'))), 1)

    def test_verification_is_read_only_when_missing_or_drifted(self):
        before = self.snapshot()
        self.run_installer('verify', ok=False)
        self.assertEqual(self.snapshot(), before)
        self.run_installer()
        target = self.home / '.config/systemd/user/drive-sync.timer'
        target.write_text('operator drift')
        before = self.snapshot()
        self.assertIn('differs', self.run_installer('verify', ok=False).stderr)
        self.assertEqual(self.snapshot(), before)

    def test_wrong_modes_are_detected_and_repaired_by_apply(self):
        self.run_installer()
        for rel in ('.local/bin/mypc-watch', '.config/systemd/user/drive-sync.service', '.config/openbox/autostart'):
            target = self.home / rel
            target.chmod(0o600)
            self.assertIn('mode differs', self.run_installer('verify', ok=False).stderr)
            self.run_installer('apply')
            self.run_installer('verify')

    def test_foreign_symlink_is_preserved(self):
        target = self.home / '.local/bin/mypc-sync'
        target.parent.mkdir(parents=True)
        foreign = self.home / 'operator-script'
        foreign.write_text('working custom provider')
        target.symlink_to(foreign)
        self.assertIn('Foreign link refused', self.run_installer('apply', ok=False).stderr)
        self.assertEqual(foreign.read_text(), 'working custom provider')
        self.assertEqual(target.resolve(), foreign)

    def test_host_composition_really_installs_and_verifies_mypc(self):
        source = REPO / 'desired/host/zenbook/reconcile.sh'
        # Run the actual composition functions, replacing unrelated hardware/root
        # providers only. The MYPC installer still runs as a real child process.
        library = source.read_text().split('\ncase ${1:-} in\n', 1)[0]
        library = library.replace(library.splitlines()[3], 'SCRIPT_DIR=' + shlex.quote(str(source.parent)), 1)
        stubs = '''
source_packages() { :; }
sudo() { if [[ $1 == test ]]; then return 1; fi; return 0; }
systemctl() { :; }
cmp() { :; }
python3() { :; }
bash() { if [[ $1 == "$MYPC_INSTALLER" ]]; then command bash "$@"; fi; }
'''
        def compose(action, ok):
            p = subprocess.run(['bash', '-c', library + stubs + '\n' + action], env=self.env,
                               capture_output=True, text=True, timeout=20)
            self.assertEqual(p.returncode == 0, ok, p.stderr)
            self.assertFalse((self.home / 'forbidden-calls').exists())
            return p
        compose('verify', False)
        self.assertFalse((self.home / '.config/rclone').exists())
        self.assertIn('MYPC_FILES=PASS', compose('apply', True).stdout)
        self.assertIn('MYPC_FILES_VERIFY=PASS', compose('verify', True).stdout)
        (self.home / '.config/systemd/user/drive-sync.timer').unlink()
        self.assertIn('Missing MYPC file', compose('verify', False).stderr)


if __name__ == '__main__':
    unittest.main()
