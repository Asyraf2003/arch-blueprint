#!/usr/bin/env python3
"""AUR ABI transition regressions: no sudo, network, packages or host mutation."""
import importlib.util
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
FILE = ROOT / 'desired/host/zenbook/maintenance/aur_bridge.py'
spec = importlib.util.spec_from_file_location('blueprint_aur_bridge_test', FILE)
b = importlib.util.module_from_spec(spec)
spec.loader.exec_module(b)


def info(name, version, *, provides='None', depends='None'):
    return {'Name': name, 'Version': version, 'Provides': provides, 'Depends On': depends}


class AbiTransition(unittest.TestCase):
    def setUp(self):
        self.installed = {
            'libjxl': info('libjxl', '0.12.0-1',
                           provides='libjxl.so=0.12-64 libjxl_threads.so=0.12-64'),
            'python-dlib': info('python-dlib', '20.0.1-2',
                                depends='python libjxl.so=0.12-64 libjxl_threads.so=0.12-64'),
            'howdy-git': info('howdy-git', 'r592.d3ab993-1',
                              depends='python-dlib python-opencv'),
        }
        self.foreign = {'python-dlib', 'howdy-git'}

    def test_pacman_multiline_metadata_is_parsed_without_losing_sonames(self):
        output = """Name            : python-dlib
Version         : 20.0.1-2
Depends On      : cblas libjxl.so=0.12-64
                  libjxl_threads.so=0.12-64 python
Provides        : None

Name            : libjxl
Version         : 0.12.0-1
Provides        : libjxl.so=0.12-64 libjxl_threads.so=0.12-64
"""
        parsed = b.package_info(output)
        self.assertEqual(len(parsed), 2)
        self.assertIn('libjxl_threads.so=0.12-64',
                      parsed['python-dlib']['Depends On'].split())

    def test_rebuilds_only_directly_affected_aur_package(self):
        newer = info('libjxl', '0.13.0-1',
                     provides='libjxl.so=0.13-64 libjxl_threads.so=0.13-64')
        affected = b.abi_transitions(self.installed, self.foreign,
                                     lambda _: newer)
        self.assertEqual(affected, {'python-dlib': {
            ('libjxl.so=0.12-64', 'libjxl'),
            ('libjxl_threads.so=0.12-64', 'libjxl')}})

    def test_no_rebuild_if_repo_still_provides_old_soname(self):
        newer = info('libjxl', '0.13.0-1',
                     provides='libjxl.so=0.12-64 libjxl.so=0.13-64 '
                              'libjxl_threads.so=0.12-64 libjxl_threads.so=0.13-64')
        self.assertEqual(b.abi_transitions(self.installed, self.foreign,
                                           lambda _: newer), {})

    def test_no_rebuild_if_provider_version_is_unchanged(self):
        self.assertEqual(b.abi_transitions(
            self.installed, self.foreign,
            lambda _: self.installed['libjxl']), {})

    def test_unattended_path_never_prompts_when_no_abi_transition(self):
        seen = []
        with patch.object(b, 'execute', side_effect=lambda cmd, **kw:
                          seen.append(cmd)), patch.object(b, 'scan', return_value={}):
            b.upgrade(Path('/fixture'))
        self.assertEqual(seen[0], ['sudo', '-n', 'pacman', '-Sy', '--noconfirm'])
        self.assertEqual(seen[1], b.YAY_UNATTENDED)
        self.assertIn('--answerupgrade', seen[1])
        self.assertIn('--noconfirm', seen[1])

    def test_unknown_abi_break_fails_before_installed_package_mutation(self):
        seen = []
        with patch.object(b, 'execute', side_effect=lambda cmd, **kw:
                          seen.append(cmd)), patch.object(b, 'scan',
                          return_value={'unknown-aur': {('foo.so=1-64', 'foo')}}):
            with self.assertRaisesRegex(b.BridgeError, 'unsupported'):
                b.upgrade(Path('/fixture'))
        self.assertEqual(seen, [['sudo', '-n', 'pacman', '-Sy', '--noconfirm']])

    def test_reviewed_source_revision_must_be_pinned(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            file = root / 'desired/host/zenbook/packages/providers.json'
            file.parent.mkdir(parents=True)
            file.write_text('{}')
            with self.assertRaisesRegex(b.BridgeError, 'reviewed AUR commit'):
                b.pinned_source(root, 'python-dlib')

    def test_observed_head_does_not_authorize_new_build_source(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            file = root / 'desired/host/zenbook/packages/providers.json'
            file.parent.mkdir(parents=True)
            file.write_text('{"python-dlib": {"source": "https://aur.archlinux.org/python-dlib.git", '
                            '"captured_commit": "' + 'b' * 40 + '", '
                            '"reviewed_build_commit": "' + 'a' * 40 + '"}}')
            self.assertEqual(b.pinned_source(root, 'python-dlib')[1], 'a' * 40)

    def test_verified_prepared_candidate_reuses_approved_build(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo = root / 'repository'
            providers = repo / 'desired/host/zenbook/packages/providers.json'
            providers.parent.mkdir(parents=True)
            commit = 'a' * 40
            providers.write_text(json.dumps({'python-dlib': {
                'source': 'https://aur.archlinux.org/python-dlib.git',
                'reviewed_build_commit': commit}}))
            cache = root / 'state'
            cache.mkdir()
            archive = cache / 'python-dlib-20.0.1-2.1-x86_64.pkg.tar.zst'
            archive.write_bytes(b'verified package test')
            changed = {('libjxl.so=0.12-64', 'libjxl')}
            receipt = {'source': 'https://aur.archlinux.org/python-dlib.git',
                       'commit': commit, 'filename': archive.name,
                       'sha256': hashlib.sha256(archive.read_bytes()).hexdigest(),
                       'changed': sorted([list(item) for item in changed])}
            (cache / 'receipt.json').write_text(json.dumps(receipt))
            with patch.object(b, 'prepared_location', return_value=cache), \
                    patch.object(b, 'verify_archive') as verified:
                self.assertEqual(b.prepared_candidate(repo, changed), archive)
                verified.assert_called_once_with(archive, changed)
                archive.write_bytes(b'tampered bytes')
                with self.assertRaisesRegex(b.BridgeError, 'hash mismatch'):
                    b.prepared_candidate(repo, changed)
                receipt['sha256'] = hashlib.sha256(archive.read_bytes()).hexdigest()
                receipt['commit'] = 'b' * 40
                (cache / 'receipt.json').write_text(json.dumps(receipt))
                self.assertIsNone(b.prepared_candidate(repo, changed))

    def test_prepare_reuses_verified_build_without_host_upgrade(self):
        with patch.object(b, 'scan', return_value={
                  'python-dlib': {('libjxl.so=0.12-64', 'libjxl')}}), \
                patch.object(b.shutil, 'which', return_value='/usr/bin/provider'), \
                patch.object(b, 'prepared_candidate',
                             return_value=Path('/fixture/verified.pkg.tar.zst')), \
                patch.object(b, 'build_in_clean_root') as build, \
                patch.object(b, 'execute') as run:
            b.prepare(Path('/fixture/repo'))
            build.assert_not_called()
            run.assert_not_called()

    def test_split_debug_archive_is_not_selected_as_main_package(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            main = root / 'python-dlib-20.0.1-2.1-x86_64.pkg.tar.zst'
            debug = root / 'python-dlib-debug-20.0.1-2.1-x86_64.pkg.tar.zst'
            main.write_bytes(b'main fixture')
            debug.write_bytes(b'debug fixture')

            def pacman_query(cmd, **kwargs):
                self.assertEqual(cmd[:2], ['pacman', '-Qp'])
                name = 'python-dlib-debug' if cmd[-1] == debug else 'python-dlib'
                return subprocess.CompletedProcess(cmd, 0, name + ' 20.0.1-2.1\n', '')

            with patch.object(b, 'execute', side_effect=pacman_query):
                self.assertEqual(b.select_main_archive(root, 'python-dlib'), main)
                main.unlink()
                with self.assertRaisesRegex(b.BridgeError, 'main archive; got 0'):
                    b.select_main_archive(root, 'python-dlib')

    def test_resume_uses_successful_build_without_compiling_again(self):
        with tempfile.TemporaryDirectory(prefix='blueprint-aur-bridge-', dir='/var/tmp') as temporary:
            work = Path(temporary)
            source = work / 'source'
            source.mkdir()
            (source / 'PKGBUILD').write_text(
                '_build_cpu=1\n_build_cuda=0\npkgrel=2.1\n')
            changed = {('libjxl.so=0.12-64', 'libjxl')}
            package = work / 'root/home/builder/build/python-dlib-20.0.1-2.1-x86_64.pkg.tar.zst'
            package.parent.mkdir(parents=True)
            package.write_bytes(b'main archive fixture')
            archive = work / package.name
            with patch.object(b, 'scan', return_value={'python-dlib': changed}), \
                    patch.object(b.shutil, 'which', return_value='/usr/bin/native'), \
                    patch.object(b, 'prepared_candidate', return_value=None), \
                    patch.object(b, 'pinned_source',
                                 return_value=('https://aur.archlinux.org/python-dlib.git',
                                               'a' * 40)), \
                    patch.object(b, 'execute', return_value=subprocess.CompletedProcess(
                        ['git'], 0, 'a' * 40 + '\n', '')) as execute, \
                    patch.object(b, 'select_main_archive', return_value=package), \
                    patch.object(b, 'copy_built_candidate', return_value=archive), \
                    patch.object(b, 'verify_archive') as verify, \
                    patch.object(b, 'retain_candidate') as retain, \
                    patch.object(b, 'remove_scratch') as cleanup, \
                    patch.object(b, 'build_in_clean_root') as rebuild:
                b.prepare(Path('/fixture/repo'), resume_scratch=work)
                rebuild.assert_not_called()
                verify.assert_called_once_with(archive, changed)
                retain.assert_called_once_with(Path('/fixture/repo'), archive, changed)
                cleanup.assert_called_once_with(work)
                execute.assert_called_once()

    def test_transaction_plan_stages_prepared_archive_without_upgrade(self):
        changed = {('libjxl.so=0.12-64', 'libjxl')}
        candidate = Path('/fixture/python-dlib-20.0.1-2.1-x86_64.pkg.tar.zst')
        with patch.object(b, 'scan', return_value={'python-dlib': changed}), \
                patch.object(b, 'prepared_candidate', return_value=candidate), \
                patch.object(b, 'staged_native_upgrade') as stage, \
                patch.object(b, 'remove_scratch') as cleanup:
            b.plan(Path('/fixture/repo'))
            self.assertTrue(stage.called)
            self.assertEqual(stage.call_args.args[1], candidate)
            self.assertEqual(stage.call_args.kwargs, {'dry_run': True})
            self.assertEqual(cleanup.call_args.args[0], stage.call_args.args[0])

    def test_staged_plan_does_not_issue_install_command(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            archive = root / 'python-dlib-20.0.1-2.1-x86_64.pkg.tar.zst'
            archive.write_text('fixture')
            calls = []
            def fake(command, **kwargs):
                calls.append([str(item) for item in command])
                return subprocess.CompletedProcess(command, 0, '', '')
            with patch.object(b, 'execute', side_effect=fake), \
                    patch.object(b, 'temporary_pacman_config',
                                 return_value=root / 'pacman.conf'), \
                    patch.object(b.shutil, 'copy2'):
                b.staged_native_upgrade(root, archive, dry_run=True)
            self.assertEqual(len(calls), 3)
            self.assertEqual(calls[0][0], 'repo-add')
            self.assertIn('-Sy', calls[1])
            self.assertIn('--print', calls[2])
            self.assertNotIn('-Syu', calls[1])
            self.assertFalse(any('-Syu' in cmd and '--print' not in cmd for cmd in calls))

    def test_staged_archive_rejects_obsolete_dependency(self):
        old = """Name : python-dlib
Depends On : libjxl.so=0.12-64
"""
        with patch.object(b, 'execute', return_value=subprocess.CompletedProcess(
                [], 0, old, '')):
            with self.assertRaisesRegex(b.BridgeError, 'obsolete SONAME'):
                b.verify_archive(Path('/fixture.pkg.tar.zst'),
                                 {('libjxl.so=0.12-64', 'libjxl')})


if __name__ == '__main__':
    unittest.main(verbosity=2)
