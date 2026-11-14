#!/usr/bin/env python3
"""Canonical links, publication boundaries and command routing without touching the host."""
import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from types import SimpleNamespace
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

    def test_failed_npm_inventory_preserves_tools_and_still_captures_units(self):
        import json
        packages=self.repo/'desired/host/zenbook/packages';packages.mkdir(parents=True)
        (packages/'providers.json').write_text('{}')
        (packages/'foreign.txt').write_text('')
        tools=packages/'toolchains.json';tools.write_text('{"previous":"keep"}')
        maintenance=packages.parent/'maintenance';maintenance.mkdir()
        (maintenance/'capture-map.json').write_text('{}')
        def provider(argv,**kwargs):
            if argv[0]=='npm':return subprocess.CompletedProcess(argv,1,'','native inventory failed')
            self.assertEqual(argv[0],'systemctl')
            return subprocess.CompletedProcess(argv,0,'fixture.service enabled enabled\n','')
        with patch.object(m,'recovery_module',return_value=SimpleNamespace(packages=lambda *a:{})), \
                patch.object(m.shutil,'which',return_value='/fixture/provider'),patch.object(m,'run',side_effect=provider):
            self.assertEqual(m.capture_native_state(),['npm-global-tool-inventory'])
        self.assertEqual(json.loads(tools.read_text()),{'previous':'keep'})
        for scope in ('system','user'):
            self.assertEqual(json.loads((maintenance/(scope+'-enabled-units.json')).read_text()),['fixture.service'])

    def test_only_registered_impulses_bypass_text_validation(self):
        import hashlib,json
        directory=self.repo/'desired/host/zenbook/audio/irs';directory.mkdir(parents=True)
        ir=directory/'fixture.irs';data=b'RIFF'+bytes(4)+b'WAVE'+bytes([255,0,128])
        ir.write_bytes(data)
        (directory/'manifest.json').write_text(json.dumps({'files':{'fixture.irs':hashlib.sha256(data).hexdigest()}}))
        m.validate(ir)
        ir.write_bytes(data+b'changed')
        with self.assertRaises(m.Refused):m.validate(ir)
        foreign=self.repo/'desired/private.bin';foreign.write_bytes(bytes([255,0,128]))
        with self.assertRaises(m.Refused):m.validate(foreign)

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
                    result = subprocess.run([str(file), 'help'], env=env, text=True, capture_output=True, timeout=5)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertTrue(result.stdout.strip())
        self.assertFalse((self.home / '.config').exists())

    def test_user_refresh_only_reloads_existing_effects_and_keys(self):
        with patch.object(m,'run',return_value=subprocess.CompletedProcess([],0)) as run, \
                patch.dict(os.environ,DISPLAY=':99'):
            self.assertEqual(m.refresh_features(),[])
        self.assertEqual([tuple(map(str,c.args[0])) for c in run.call_args_list],[
            (str(self.home/'bin/ai'),'mic','refresh'),
            (str(self.home/'bin/ai'),'speaker','refresh'),
            (str(self.home/'bin/audio'),'refresh'),
            (str(self.home/'bin/copilot-mode-watch'),'--setup'),
            ('systemctl','--user','import-environment','DISPLAY'),
            ('systemctl','--user','daemon-reload'),
            ('systemctl','--user','restart','blueprint-copilot.service'),
            ('openbox','--reconfigure')])

    def test_user_refresh_collects_failures_and_continues(self):
        with patch.object(m,'run',side_effect=[OSError('blocked'),subprocess.CompletedProcess([],1),
                *[subprocess.CompletedProcess([],0) for _ in range(6)]]) as run, \
                patch.dict(os.environ,DISPLAY=':99'):
            self.assertEqual(m.refresh_features(),['ai:mic','ai:speaker'])
        self.assertEqual(run.call_count,8)

    def test_recovery_tracks_source_published_after_package_update(self):
        revision = ['initial']
        captures = []
        def synchronize():
            revision[0] = 'before-packages' if revision[0] == 'initial' else 'after-packages'
            return []
        def run(command, **kwargs):
            if 'capture' in command:
                captures.append((revision[0], '--before-update' in command))
            return subprocess.CompletedProcess(command, 0, stdout='', stderr='')
        args = SimpleNamespace(features_only=False, repo_preflight=False,
                               check=False, git_only=False, journal_days=None)
        with patch.object(m, 'synchronize', side_effect=synchronize), \
                patch.object(m, 'run', side_effect=run), \
                patch.object(m, 'refresh_features', return_value=[]):
            self.assertEqual(m.update(args), 0)
        self.assertEqual(captures, [('before-packages', True),
                                    ('before-packages', False), ('after-packages', False)])

if __name__ == '__main__': unittest.main(verbosity=2)
