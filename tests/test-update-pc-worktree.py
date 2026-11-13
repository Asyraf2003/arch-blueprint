#!/usr/bin/env python3
"""Canonical links, publication boundaries and command routing without touching the host."""
import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('maintenance', ROOT / 'desired/host/zenbook/maintenance/manage.py')
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

class Maintenance(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name)
        self.repo = self.home / 'projects/arch-blueprint'
        self.src = self.repo / 'desired/host/zenbook/bin/example'
        self.src.parent.mkdir(parents=True)
        self.src.write_text('#!/usr/bin/env bash\necho fixture\n')
        self.src.chmod(0o755)
        self.live = self.home / 'bin/example'
        self.live.parent.mkdir()
        self.addCleanup(patch.stopall)
        patch.object(m, 'REPO', self.repo).start()
        patch.object(m, 'HOME', self.home).start()
        patch.object(m, 'STATIC', {}).start()

    def test_identical_copy_becomes_link_and_edit_reaches_canonical(self):
        self.live.write_bytes(self.src.read_bytes())
        m.deploy_links()
        self.assertEqual(self.live.resolve(), self.src)
        self.live.write_text('#!/usr/bin/env bash\necho edited\n')
        self.assertIn('edited', self.src.read_text())
        self.assertEqual(m.link_status()[0]['status'], 'LINKED')

    def test_drift_or_foreign_link_cannot_be_clobbered(self):
        self.live.write_text('operator changes')
        with self.assertRaises(m.Refused): m.deploy_links()
        self.assertEqual(self.live.read_text(), 'operator changes')
        self.live.unlink()
        outside = self.home / 'outside'
        outside.write_text('keep')
        self.live.symlink_to(outside)
        with self.assertRaises(m.Refused): m.capture_live()
        self.assertEqual(outside.read_text(), 'keep')

    def test_new_bin_script_is_captured_but_hidden_runtime_is_excluded(self):
        self.live.write_bytes(self.src.read_bytes()); self.live.chmod(0o755)
        (self.home / 'bin/.private-token').write_text('private fixture')
        new = self.home / 'bin/new-script'
        new.write_text('#!/usr/bin/env bash\necho new\n'); new.chmod(0o755)
        m.capture_live()
        self.assertTrue(self.src.with_name('new-script').is_file())
        self.assertFalse(self.src.with_name('.private-token').exists())

    def test_capture_validates_before_importing(self):
        self.live.write_text('#!/usr/bin/env python3\ndef invalid(:\n'); self.live.chmod(0o755)
        with self.assertRaises(SyntaxError): m.capture_live()
        self.assertIn('fixture', self.src.read_text())

    def test_local_origin_gets_one_file_per_commit_with_liya_attribution(self):
        def git(*args):
            return subprocess.check_output(['git', '-C', str(self.repo), *args], text=True).strip()
        git('init', '-b', 'main')
        git('config', 'user.name', 'Fixture')
        git('config', 'user.email', 'fixture@example.invalid')
        git('add', '.')
        git('commit', '-qm', 'baseline')
        baseline = git('rev-parse', 'HEAD')
        remote = self.home / 'origin.git'
        subprocess.run(['git', 'init', '--bare', str(remote)], check=True, capture_output=True)
        git('remote', 'add', 'origin', str(remote))
        git('push', '-u', 'origin', 'main')
        self.live.write_text('#!/usr/bin/env bash\necho updated\n')
        self.live.chmod(0o755)
        new = self.home / 'bin/new-script'
        new.write_text('#!/usr/bin/env bash\necho new\n')
        new.chmod(0o755)
        with patch.object(m, 'capture_native_state', return_value=[]):
            self.assertEqual(m.synchronize(), [])
        commits = git('rev-list', baseline + '..HEAD').splitlines()
        self.assertEqual(len(commits), 2)
        for commit in commits:
            self.assertEqual(len(git('diff-tree', '--no-commit-id', '--name-only', '-r', commit).splitlines()), 1)
            self.assertIn(m.COAUTHOR, git('show', '-s', '--format=%B', commit))
        self.assertEqual(git('rev-parse', 'HEAD'), git('ls-remote', 'origin', 'refs/heads/main').split()[0])
        self.assertTrue(self.live.is_symlink())
        self.assertTrue(new.is_symlink())

    def test_help_of_all_scripts_exits_without_providers(self):
        env = dict(os.environ, HOME=str(self.home), ARCH_BLUEPRINT_REPO=str(ROOT))
        for file in sorted((ROOT / 'desired/host/zenbook/bin').iterdir()):
            if file.is_file() and not file.name.startswith('.'):
                with self.subTest(script=file.name):
                    result = subprocess.run([str(file), '--help'], env=env, text=True, capture_output=True, timeout=5)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertTrue(result.stdout.strip())
        self.assertFalse((self.home / '.config').exists())

if __name__ == '__main__': unittest.main(verbosity=2)
