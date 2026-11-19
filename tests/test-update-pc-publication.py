#!/usr/bin/env python3
"""Offline Git publication regressions; never touches the operator's repository."""
import importlib.util
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    'maintenance_publication', ROOT / 'desired/host/zenbook/maintenance/manage.py')
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

WIFI = 'desired/host/zenbook/bin/wifi'
AUDIO = 'desired/host/zenbook/audio/audio-settings.json'


def git(directory, *args, check=True):
    result = subprocess.run(['git', '-C', str(directory), *args],
                            text=True, capture_output=True, check=False)
    if check and result.returncode:
        raise AssertionError('Git failed: ' + ' '.join(args) + '\n' + result.stderr)
    return result.stdout.strip()


class IsolatedMainPublication(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name) / 'home'
        self.home.mkdir()
        self.repo = self.home / 'projects/arch-blueprint'
        self.repo.mkdir(parents=True)
        self.remote = Path(tmp.name) / 'origin.git'
        subprocess.run(['git', 'init', '--bare', str(self.remote)], check=True, capture_output=True)
        git(self.repo, 'init', '-b', 'main')
        git(self.repo, 'config', 'user.name', 'Fixture')
        git(self.repo, 'config', 'user.email', 'fixture@example.invalid')
        (self.repo / WIFI).parent.mkdir(parents=True)
        (self.repo / WIFI).write_text('#!/usr/bin/env bash\necho stable\n')
        (self.repo / WIFI).chmod(0o755)
        (self.repo / AUDIO).parent.mkdir(parents=True)
        (self.repo / AUDIO).write_text('{"audio": "stable"}\n')
        (self.repo / 'docs').mkdir()
        (self.repo / 'docs/shared.md').write_text('shared original\n')
        git(self.repo, 'add', '.')
        git(self.repo, 'commit', '-qm', 'main baseline')
        git(self.repo, 'remote', 'add', 'origin', str(self.remote))
        git(self.repo, 'push', '-u', 'origin', 'main')
        git(self.repo, 'switch', '-c', 'feat/test-worktree')
        live = self.home / 'bin/wifi'
        live.parent.mkdir()
        live.symlink_to(self.repo / WIFI)
        live_audio = self.home / '.config/arch-blueprint/audio-settings.json'
        live_audio.parent.mkdir(parents=True)
        live_audio.symlink_to(self.repo / AUDIO)
        patch.object(m, 'REPO', self.repo).start()
        patch.object(m, 'HOME', self.home).start()
        patch.object(m, 'STATE', self.home / 'state/arch-blueprint').start()
        patch.object(m, 'SYSTEM_ROOT', self.home / 'system').start()
        patch.object(m, 'STATIC', {AUDIO: '.config/arch-blueprint/audio-settings.json'}).start()
        patch.object(m, 'capture_native_state', return_value=[]).start()
        self.addCleanup(patch.stopall)
        m.CAPTURE_LINK_REPO = None
        m.LAST_PUBLICATION_REPO = None
        self.addCleanup(lambda: setattr(m, 'CAPTURE_LINK_REPO', None))
        self.addCleanup(lambda: setattr(m, 'LAST_PUBLICATION_REPO', None))

    def make_feature_change(self):
        (self.repo / WIFI).write_text('#!/usr/bin/env bash\necho feature\n')
        git(self.repo, 'add', WIFI)
        git(self.repo, 'commit', '-qm', 'feature Wi-Fi test')
        return git(self.repo, 'rev-parse', 'HEAD')

    def push_main_change(self, path=WIFI, data='#!/usr/bin/env bash\necho remote\n'):
        with tempfile.TemporaryDirectory() as d:
            clone = Path(d) / 'writer'
            subprocess.run(['git', 'clone', '-b', 'main', str(self.remote), str(clone)],
                           check=True, capture_output=True)
            git(clone, 'config', 'user.name', 'Fixture')
            git(clone, 'config', 'user.email', 'fixture@example.invalid')
            (clone / path).write_text(data)
            git(clone, 'add', path)
            git(clone, 'commit', '-qm', 'remote main change')
            git(clone, 'push', 'origin', 'HEAD:main')
        return git(self.repo, 'ls-remote', 'origin', 'refs/heads/main').split()[0]

    def test_feature_publishes_live_to_main_without_checkout_or_audio_loss(self):
        feature = self.make_feature_change()
        (self.repo / AUDIO).write_text('{"audio": "operator-dirty"}\n')
        before = git(self.repo, 'status', '--porcelain')
        self.assertEqual(m.synchronize(), [])
        self.assertEqual(git(self.repo, 'branch', '--show-current'), 'feat/test-worktree')
        self.assertEqual(git(self.repo, 'rev-parse', 'HEAD'), feature)
        self.assertEqual(git(self.repo, 'status', '--porcelain'), before)
        self.assertEqual(git(self.repo, 'show', 'origin/main:' + WIFI),
                         '#!/usr/bin/env bash\necho feature')
        self.assertEqual(git(self.repo, 'show', 'origin/main:' + AUDIO),
                         '{"audio": "operator-dirty"}')
        self.assertEqual((self.home / 'bin/wifi').resolve(), (self.repo / WIFI))
        self.assertEqual(m.LAST_PUBLICATION_REPO, m.STATE / 'publication-main')
        self.assertEqual(git(self.repo, 'ls-remote', 'origin', 'refs/heads/main').split()[0],
                         git(m.LAST_PUBLICATION_REPO, 'rev-parse', 'HEAD'))

    def test_unlinked_feature_docs_are_not_merged_into_main(self):
        self.make_feature_change()
        (self.repo / 'docs').mkdir(exist_ok=True)
        (self.repo / 'docs/feature.md').write_text('draft feature\n')
        git(self.repo, 'add', 'docs/feature.md')
        git(self.repo, 'commit', '-qm', 'unrelated feature documentation')
        self.assertEqual(m.synchronize(), [])
        self.assertNotIn('docs/feature.md', git(self.repo, 'ls-tree', '-r', '--name-only', 'origin/main'))

    def test_new_feature_linked_script_is_discovered_in_canonical_main(self):
        new = 'desired/host/zenbook/bin/operator-tool'
        source = self.repo / new
        source.write_text('#!/usr/bin/env bash\necho portable\n')
        source.chmod(0o755)
        (self.home / 'bin/operator-tool').symlink_to(source)
        self.assertEqual(m.synchronize(), [])
        self.assertIn('echo portable', git(self.repo, 'show', 'origin/main:' + new))
        self.assertEqual((self.home / 'bin/operator-tool').resolve(), source)

    def test_remote_change_to_same_feature_script_fails_closed(self):
        self.make_feature_change()
        remote_before = self.push_main_change()
        with self.assertRaisesRegex(m.Refused, 'main also changed active linked files'):
            m.synchronize()
        self.assertEqual(git(self.repo, 'ls-remote', 'origin', 'refs/heads/main').split()[0],
                         remote_before)
        self.assertEqual(git(self.repo, 'branch', '--show-current'), 'feat/test-worktree')

    def test_remote_advance_on_unrelated_path_fast_forwards_shadow(self):
        self.make_feature_change()
        self.push_main_change('docs/shared.md', 'remote documentation\n')
        self.assertEqual(m.synchronize(), [])
        self.assertEqual(git(self.repo, 'show', 'origin/main:' + WIFI),
                         '#!/usr/bin/env bash\necho feature')

    def test_resume_unpushed_one_file_commit_before_new_live_capture(self):
        self.make_feature_change()
        self.assertEqual(m.synchronize(), [])
        shadow = m.STATE / 'publication-main'
        prior_main = git(self.repo, 'ls-remote', 'origin', 'refs/heads/main').split()[0]
        (shadow / 'docs/shared.md').write_text('unpublished documentation\n')
        git(shadow, 'add', 'docs/shared.md')
        git(shadow, '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid',
            'commit', '-qm', 'unpublished file')
        pending = git(shadow, 'rev-parse', 'HEAD')
        self.assertNotEqual(prior_main, pending)
        (self.repo / WIFI).write_text('#!/usr/bin/env bash\necho next\n')
        self.assertEqual(m.synchronize(), [])
        self.assertEqual(git(self.repo, 'show', 'origin/main:' + WIFI),
                         '#!/usr/bin/env bash\necho next')
        commits = git(shadow, 'rev-list', pending + '..HEAD').splitlines()
        self.assertEqual(len(commits), 1)
        self.assertEqual(git(shadow, 'rev-parse', 'HEAD'),
                         git(self.repo, 'ls-remote', 'origin', 'refs/heads/main').split()[0])

    def test_diverged_pending_commit_preserved_without_force_push(self):
        self.make_feature_change()
        self.assertEqual(m.synchronize(), [])
        shadow = m.STATE / 'publication-main'
        (shadow / AUDIO).write_text('{"audio": "pending"}\n')
        git(shadow, 'add', AUDIO)
        git(shadow, '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid',
            'commit', '-qm', 'pending')
        pending = git(shadow, 'rev-parse', 'HEAD')
        remote = self.push_main_change(AUDIO, '{"audio": "remote"}\n')
        with self.assertRaisesRegex(m.Refused, 'diverged'):
            m.synchronize()
        self.assertEqual(git(shadow, 'rev-parse', 'HEAD'), pending)
        self.assertEqual(git(self.repo, 'ls-remote', 'origin', 'refs/heads/main').split()[0], remote)

    def test_staged_publication_index_is_not_overwritten(self):
        self.make_feature_change()
        self.assertEqual(m.synchronize(), [])
        shadow = m.STATE / 'publication-main'
        (shadow / AUDIO).write_text('{"audio": "review"}\n')
        git(shadow, 'add', AUDIO)
        status = git(shadow, 'status', '--porcelain')
        with self.assertRaisesRegex(m.Refused, 'staged index'):
            m.synchronize()
        self.assertEqual(git(shadow, 'status', '--porcelain'), status)


if __name__ == '__main__':
    unittest.main(verbosity=2)
