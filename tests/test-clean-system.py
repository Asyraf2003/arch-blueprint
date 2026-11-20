#!/usr/bin/env python3
"""Destructive cleanup proof on disposable files only."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
SOURCE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/maintenance/manage.py'
spec = importlib.util.spec_from_file_location('maintenance', SOURCE)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

class Cleanup(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name)
        for name in ('.cache/thumbnails', '.cache/mesa_shader_cache', '.cache/Codex', '.cache/codex-runtimes', '.cache/arch-blueprint', '.config/browser', 'documents'):
            p = self.home / name
            p.mkdir(parents=True)
            (p / 'keep').write_text('fixture')
        self.addCleanup(patch.stopall)
        patch.object(m, 'HOME', self.home).start()
        patch.dict(os.environ, XDG_CACHE_HOME=str(self.home / '.cache')).start()

    def test_symlink_cache_is_never_followed(self):
        p = self.home / '.cache/thumbnails'
        import shutil
        shutil.rmtree(p)
        p.symlink_to(self.home / 'documents')
        self.assertNotIn(p, m.user_cache_candidates())
        self.assertTrue((self.home / 'documents/keep').is_file())

    def test_live_runtimes_models_profiles_and_recovery_are_excluded(self):
        self.assertEqual({p.name for p in m.user_cache_candidates()}, {'thumbnails', 'mesa_shader_cache'})

    def test_deep_cleanup_preserves_login_packages_and_runtimes(self):
        preserved = []
        for browser in ('Codex', 'BraveSoftware'):
            profile = self.home / '.cache' / browser / 'Default'
            for name in ('Cache', 'Code Cache', 'Network', 'Local Storage', 'IndexedDB', 'Session Storage'):
                folder = profile / name; folder.mkdir(parents=True)
                item = folder / ('Cookies' if name == 'Network' else 'fixture')
                item.write_text('keep' if name not in ('Cache', 'Code Cache') else 'disposable')
                if name not in ('Cache', 'Code Cache'): preserved.append(item)
            nested = profile / 'Local Storage/Cache'; nested.mkdir(); (nested / 'token').write_text('keep')
            preserved.append(nested / 'token')
        build = self.home / '.cache/arch-blueprint/npu-vtd/package'; build.mkdir(parents=True)
        for name in ('PKGBUILD', 'source.tar.gz', 'installed.pkg.tar.zst'):
            item = build / name; item.write_text('keep'); preserved.append(item)
        for name in ('src', 'pkg'):
            folder = build / name; folder.mkdir(); (folder / 'discard').write_text('build')
        with patch.object(m, 'protected_packages', return_value=set()), \
             patch.object(m, 'package_candidates', return_value=([], [])), \
             patch.object(m, 'run', return_value=subprocess.CompletedProcess([], 1, '', '')):
            self.assertEqual(m.clean(argparse.Namespace(preview=False, yes=True)), 0)
        self.assertTrue(all(p.read_text() == 'keep' for p in preserved))
        self.assertFalse((build / 'src/discard').exists())
        self.assertFalse((self.home / '.cache/Codex/Default/Cache/fixture').exists())
        self.assertTrue((self.home / '.cache/codex-runtimes/keep').exists())
        self.assertTrue((self.home / '.config/browser/keep').exists())

    def test_nested_cache_and_build_parent_symlinks_are_never_followed(self):
        browser = self.home / '.cache/Codex/Default'; browser.mkdir()
        (browser / 'Cache').symlink_to(self.home / 'documents')
        (self.home / '.cache/arch-blueprint/npu-vtd').symlink_to(self.home / 'documents')
        candidates = m.user_cache_candidates()
        self.assertNotIn(browser / 'Cache', candidates)
        self.assertFalse(any('npu-vtd' in str(p) for p in candidates))
        self.assertTrue((self.home / 'documents/keep').exists())

    def test_uv_uses_native_owner_without_force(self):
        (self.home / '.cache/uv').mkdir()
        calls = []
        def fake(argv, **kwargs):
            calls.append(list(map(str, argv)))
            return subprocess.CompletedProcess(argv, 1 if argv[0] == 'pgrep' else 0, '', '')
        with patch.object(m, 'protected_packages', return_value=set()), \
             patch.object(m, 'package_candidates', return_value=([], [])), \
             patch.object(m.shutil, 'which', return_value='/usr/bin/uv'), patch.object(m, 'run', side_effect=fake):
            m.clean(argparse.Namespace(preview=False, yes=True))
        uv = next(call for call in calls if call[0] == '/usr/bin/uv')
        self.assertEqual(uv, ['/usr/bin/uv', 'cache', 'clean', '--cache-dir', str(self.home / '.cache/uv'), '--no-progress'])
        self.assertNotIn('--force', uv)

    def test_bad_recovery_refuses_before_any_cache_deletion(self):
        with patch.object(m, 'protected_packages', side_effect=m.Refused('manifest invalid')):
            with self.assertRaises(m.Refused):
                m.clean(argparse.Namespace(preview=False, yes=True))
        self.assertTrue((self.home / '.cache/thumbnails/keep').is_file())

    def test_exact_installed_and_both_recovery_versions_survive(self):
        root = self.home / 'packages'
        root.mkdir()
        for name in ('old', 'installed', 'previous', 'current', 'invalid'):
            (root / (name + '.pkg.tar.zst')).write_text(name)
        (root / 'old.pkg.tar.zst.sig').write_text('signature')
        outside = self.home / 'documents/keep'
        (root / 'link.pkg.tar.zst').symlink_to(outside)
        versions = {'old': '0', 'installed': '3', 'previous': '1', 'current': '2'}
        def fake(argv, **kw):
            name = Path(argv[-1]).name.split('.')[0]
            return subprocess.CompletedProcess(argv, 1 if name == 'invalid' else 0, '' if name == 'invalid' else 'pkg ' + versions[name] + '\n', '')
        def compare(argv, **kwargs):
            return subprocess.CompletedProcess(argv, 0, str((int(argv[1]) > int(argv[2])) -
                                                        (int(argv[1]) < int(argv[2]))) + '\n', '')
        with patch.object(m, 'run', side_effect=fake), \
                patch.object(m.subprocess, 'run', side_effect=compare):
            old, keep = m.package_candidates(root, {('pkg', '1'), ('pkg', '2'), ('pkg', '3')})
        self.assertEqual({p.name for p in old}, {'old.pkg.tar.zst', 'old.pkg.tar.zst.sig'})
        self.assertEqual(len(keep), 4)
        for path in old: m.remove_regular(path)
        self.assertTrue((root / 'previous.pkg.tar.zst').exists())
        self.assertTrue(outside.exists())

    def test_keep_two_latest_plus_older_verified_generation(self):
        root = self.home / 'archives'
        root.mkdir()
        for version in (1, 2, 3, 4, 5):
            (root / f'pkg-{version}-1-x86_64.pkg.tar.zst').write_text('fixture')
        def query(argv, **kwargs):
            version = Path(argv[-1]).name.split('-')[1]
            return subprocess.CompletedProcess(argv, 0, f'pkg {version}-1\n', '')
        def version_compare(argv, **kwargs):
            x, y = [int(value.split('-')[0]) for value in argv[1:3]]
            return subprocess.CompletedProcess(argv, 0, str((x > y) - (x < y)) + '\n', '')
        with patch.object(m, 'run', side_effect=query), \
                patch.object(m.subprocess, 'run', side_effect=version_compare):
            old, keep = m.package_candidates(root, {('pkg', '1-1')})
        self.assertEqual({p.name for p in keep}, {
            'pkg-1-1-x86_64.pkg.tar.zst', 'pkg-4-1-x86_64.pkg.tar.zst',
            'pkg-5-1-x86_64.pkg.tar.zst'})
        self.assertEqual({p.name for p in old}, {
            'pkg-2-1-x86_64.pkg.tar.zst', 'pkg-3-1-x86_64.pkg.tar.zst'})

    def test_manifest_integrity_is_validated(self):
        directory = self.home / 'state'
        directory.mkdir()
        (directory / 'state.json').write_text(json.dumps({'schema': 1, 'CURRENT': None, 'PREVIOUS-GREEN': None}))
        with self.assertRaises(m.Refused): m.protected_packages(directory)

    def test_preview_and_cancel_preserve_user_caches(self):
        with patch.object(m, 'protected_packages', return_value=set()), patch.object(m, 'package_candidates', return_value=([], [])), patch.object(m, 'run', return_value=subprocess.CompletedProcess([], 1, '', '')):
            self.assertEqual(m.clean(argparse.Namespace(preview=True, yes=False)), 0)
            self.assertEqual(m.clean(argparse.Namespace(preview=False, yes=False)), 0)
        self.assertTrue((self.home / '.cache/thumbnails/keep').exists())

class YaySources(unittest.TestCase):
    def test_declared_ignored_downloads_only_and_no_recovery_package(self):
        import subprocess
        with tempfile.TemporaryDirectory() as temp:
            home=Path(temp);directory=home/'.cache/yay/fixture';directory.mkdir(parents=True)
            subprocess.run(['git','init',str(directory)],capture_output=True,check=True)
            (directory/'.gitignore').write_text('*.zip\n*.zst\n')
            (directory/'.SRCINFO').write_text('source = payload.zip::https://example.invalid/file\nsource = current.pkg.tar.zst::https://example.invalid/pkg\nsource = ../outside.zip::https://example.invalid/no\nsource = alias.zip::https://example.invalid/alias\nsource = tracked.sh\n')
            for name in ('payload.zip','current.pkg.tar.zst','tracked.sh'):
                (directory/name).write_text('fixture')
            outside=home/'outside.zip';outside.write_text('keep')
            (directory/'alias.zip').symlink_to(outside)
            with patch.object(m,'HOME',home):
                self.assertEqual(m.yay_source_candidates(),[directory/'payload.zip'])
            self.assertEqual(outside.read_text(),'keep')


if __name__ == '__main__': unittest.main(verbosity=2)
