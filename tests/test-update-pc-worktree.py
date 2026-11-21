#!/usr/bin/env python3
"""Canonical links, publication boundaries and command routing without touching the host."""
import importlib.util
import json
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
        patch.object(m, 'SYSTEM_ROOT', self.home / 'system').start()
        patch.object(m, 'STATE', self.home / 'state').start()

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
        with self.assertRaises(m.Refused): m.capture_live()
        self.assertIn('fixture', self.src.read_text())

    def test_new_nonexecutables_nested_scripts_and_new_app_config_need_no_registration(self):
        for relative, text in [('bin/bash-init.bash', 'export WORKFLOW=live\n'),
                               ('bin/helpers/defaults.conf', 'enabled=true\n'),
                               ('.config/new-app/settings.toml', 'theme="dark"\n'),
                               ('.local/bin/tool.conf', 'mode=operator\n')]:
            live=self.home/relative;live.parent.mkdir(parents=True,exist_ok=True)
            live.write_text(text);live.chmod(0o644)
        captured=m.capture_live()
        for source, live in captured.items():
            self.assertEqual((self.repo/source).read_bytes(),Path(live).read_bytes())
            self.assertEqual((self.repo/source).stat().st_mode&0o777,Path(live).stat().st_mode&0o777)
        self.assertEqual((self.src.parent/'bash-init.bash').read_text(),'export WORKFLOW=live\n')
        config=self.repo/'desired/host/zenbook/home/.config/new-app/settings.toml'
        self.assertEqual(config.read_text(),'theme="dark"\n')
        (self.home/'.config/new-app/settings.toml').write_text('theme="light"\n')
        m.capture_live()
        self.assertEqual(config.read_text(),'theme="light"\n')

    def test_script_materialization_preserves_new_companions_and_nested_modes(self):
        pilot = self.repo / 'pilot/local-workflow-scripts.sh'
        pilot.parent.mkdir()
        pilot.write_bytes((ROOT / 'pilot/local-workflow-scripts.sh').read_bytes())
        self.live.write_text('#!/usr/bin/env bash\necho previous\n')
        self.live.chmod(0o755)
        for name in ('new-helper.bash', 'helpers/defaults.conf', 'helpers/.settings'):
            source = self.src.parent / name
            target = self.home / 'bin' / name
            source.parent.mkdir(parents=True, exist_ok=True)
            target.parent.mkdir(parents=True, exist_ok=True)
            source.write_text('SETTING=canonical\n')
            source.chmod(0o644)
            target.write_text('SETTING=previous\n')
            target.chmod(0o755)
        environment = dict(os.environ, HOME=str(self.home), XDG_STATE_HOME=str(self.home / 'state'))
        def invoke(*args):
            return subprocess.run(['bash', str(pilot), *args], env=environment,
                                  capture_output=True, text=True, check=True).stdout
        preflight = dict(line.split('=', 1) for line in invoke('preflight').splitlines()
                         if line.startswith(('canonical_batch=', 'apply_precondition_live_batch=')))
        live = preflight['apply_precondition_live_batch']
        rollback = dict(line.split('=', 1) for line in invoke(
            'prepare-rollback', '--expect-live-batch', live).splitlines())['rollback_artifact']
        self.assertTrue((Path(rollback) / 'helpers/.settings').is_file())
        result = invoke('apply', '--expect-canonical-batch', preflight['canonical_batch'],
                        '--expect-live-batch', live, '--rollback', rollback)
        self.assertIn('post_apply_proof=PASS', result)
        for source in self.src.parent.rglob('*'):
            if source.is_file():
                target = self.home / 'bin' / source.relative_to(self.src.parent)
                self.assertEqual(target.read_bytes(), source.read_bytes())
                self.assertEqual(target.stat().st_mode & 0o777, source.stat().st_mode & 0o777)
        self.assertFalse(Path(rollback).exists())

    def test_credentials_profiles_and_runtime_are_excluded_without_blocking_valid_config(self):
        files={'.config/app/settings.conf':'theme=light\n',
               '.config/app/auth.json':'{"access_token":"private fixture"}',
               '.config/rclone/rclone.conf':'token=private fixture',
               '.config/app/cache/runtime.json':'private fixture',
               '.config/browser/Local State':'private fixture',
               '.config/browser/Default/Preferences':'private fixture',
               'bin/.private-token':'private fixture'}
        for relative,text in files.items():
            p=self.home/relative;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
        m.capture_live()
        self.assertEqual((self.repo/'desired/host/zenbook/home/.config/app/settings.conf').read_text(),'theme=light\n')
        imported='\n'.join(p.read_text() for p in self.repo.rglob('*') if p.is_file())
        self.assertNotIn('private fixture',imported)

    def test_mixed_settings_keep_configuration_and_omit_credentials_without_live_writes(self):
        for relative,text in [('app/ui.pref','[settings]\ntheme=dark\nsecret=private fixture\napi_key=${PROVIDER_KEY}\n'),
                              ('app/mixed.json','{"theme":"dark","access_token":"private fixture","api_key":"${PROVIDER_KEY}"}')]:
            live=self.home/'.config'/relative;live.parent.mkdir(parents=True,exist_ok=True)
            live.write_text(text)
            m.capture_live()
            source=self.repo/'desired/host/zenbook/home/.config'/relative
            self.assertIn('dark',source.read_text())
            self.assertNotIn('private fixture',source.read_text())
            self.assertIn('${PROVIDER_KEY}',source.read_text())
            self.assertEqual(live.read_text(),text)

    def test_pacman_metadata_selects_modified_and_unowned_system_config(self):
        import gzip,hashlib
        etc=m.SYSTEM_ROOT/'etc';etc.mkdir(parents=True)
        (etc/'stock.conf').write_text('native default\n')
        (etc/'edited.conf').write_text('operator intent\n')
        (etc/'new-app').mkdir();(etc/'new-app/preferences.conf').write_text('new setting\n')
        database=m.SYSTEM_ROOT/'var/lib/pacman/local/fixture-1';database.mkdir(parents=True)
        with gzip.open(database/'mtree','wt') as stream:
            for name in ('stock.conf','edited.conf'):
                stream.write('./etc/'+name+' sha256digest='+hashlib.sha256(b'native default\n').hexdigest()+'\n')
        m.capture_live()
        root=self.repo/'desired/host/zenbook/etc'
        self.assertFalse((root/'stock.conf').exists())
        self.assertEqual((root/'edited.conf').read_text(),'operator intent\n')
        self.assertEqual((root/'new-app/preferences.conf').read_text(),'new setting\n')

    def test_observed_live_removal_is_versioned_without_resurrecting_old_config(self):
        live=self.home/'.config/new-app/settings.conf';live.parent.mkdir(parents=True)
        live.write_text('setting=operator\n')
        source=self.repo/'desired/host/zenbook/home/.config/new-app/settings.conf'
        m.capture_live();self.assertTrue(source.is_file())
        live.unlink();m.capture_live()
        self.assertFalse(source.exists())

    def test_hidden_native_settings_are_captured_but_models_and_cache_are_not(self):
        settings=self.home/'bin/.provider/policy.conf';settings.parent.mkdir()
        settings.write_text('setting=operator\n')
        (settings.parent/'model.onnx').write_bytes(b'installed model fixture')
        cache=settings.parent/'.cache';cache.mkdir();(cache/'state.json').write_text('{"runtime":true}')
        m.capture_live()
        root=self.repo/'desired/host/zenbook/home/bin/.provider'
        self.assertEqual((root/'policy.conf').read_text(),'setting=operator\n')
        self.assertFalse((root/'model.onnx').exists())
        self.assertFalse((root/'.cache').exists())
        self.assertFalse(settings.is_symlink())

    def test_live_file_mode_changes_are_captured_even_when_bytes_are_identical(self):
        self.live.write_bytes(self.src.read_bytes());self.live.chmod(0o644)
        m.capture_live()
        self.assertEqual(self.src.stat().st_mode&0o777,0o644)

    def test_biometric_data_generated_backups_and_php_secrets_stay_private(self):
        for name in ('etc/howdy/models/user.dat','etc/passwd-','etc/app/settings.conf.pacnew',
                     'etc/app/settings.conf.bak-blueprint-123'):
            self.assertTrue(m.private_or_runtime(name),name)
        self.assertTrue(m.has_secret("$cfg['blowfish_secret'] = 'private fixture';\n"))
        self.assertFalse(m.has_secret('access_token=${PROVIDER_TOKEN}\n'))
        self.assertFalse(m.has_secret('password=\ntheme=dark\n'))
        self.assertFalse(m.private_or_runtime('.config/vaultwarden-backup/recipient.txt'))
        self.assertFalse(m.has_secret('#!/usr/bin/python3\npassword = provider.read_secret()\n'))
        self.assertTrue(m.has_secret('#!/usr/bin/python3\npassword = "private fixture"\n'))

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

    def test_removed_packages_are_removed_from_reconstruction_intent(self):
        import json
        packages=self.repo/'desired/host/zenbook/packages';packages.mkdir(parents=True)
        (packages/'providers.json').write_text(json.dumps({'removed':{'kind':'aur'},'kept':{'kind':'aur'}}))
        (packages/'foreign.txt').write_text('removed\nkept\n')
        maintenance=packages.parent/'maintenance';maintenance.mkdir()
        (maintenance/'capture-map.json').write_text('{}')
        def inventory(*options):
            return {} if options==('-n',) else {'kept':'1-1'}
        with patch.object(m,'recovery_module',return_value=SimpleNamespace(packages=inventory)), \
                patch.object(m.shutil,'which',return_value=None), \
                patch.object(m,'run',return_value=subprocess.CompletedProcess([],0,'','')):
            self.assertEqual(m.capture_native_state(),[])
        self.assertEqual((packages/'foreign.txt').read_text(),'kept\n')
        self.assertEqual(set(json.loads((packages/'providers.json').read_text())),{'kept'})

    def test_capture_observed_aur_head_cannot_replace_reviewed_build_commit(self):
        packages = self.repo / 'desired/host/zenbook/packages'
        packages.mkdir(parents=True)
        approved = 'a' * 40
        observed = 'b' * 40
        (packages / 'providers.json').write_text(json.dumps({
            'python-dlib': {'kind': 'aur', 'source': 'https://aur.archlinux.org/python-dlib.git',
                            'captured_commit': approved,
                            'reviewed_build_commit': approved,
                            'reviewed_build_policy': 'cpu-only'}}))
        (packages / 'foreign.txt').write_text('python-dlib\n')
        (packages.parent / 'maintenance').mkdir()
        cache = self.home / '.cache/yay/python-dlib/.git'
        cache.mkdir(parents=True)
        def inventory(*options):
            if options == ('-n',):
                return {}
            return {'python-dlib': '20.0.1-2'}
        def fake(argv, **kwargs):
            argv = list(map(str, argv))
            if argv[0] == 'git' and 'get-url' in argv:
                return subprocess.CompletedProcess(argv, 0, 'https://aur.archlinux.org/python-dlib.git\n', '')
            if argv[0] == 'git' and 'rev-parse' in argv:
                return subprocess.CompletedProcess(argv, 0, observed + '\n', '')
            return subprocess.CompletedProcess(argv, 0, '', '')
        with patch.object(m, 'recovery_module',
                          return_value=SimpleNamespace(packages=inventory)), \
                patch.object(m.shutil, 'which', return_value=None), \
                patch.object(m, 'run', side_effect=fake):
            self.assertEqual(m.capture_native_state(), [])
        captured = json.loads((packages / 'providers.json').read_text())['python-dlib']
        self.assertEqual(captured['captured_commit'], observed)
        self.assertEqual(captured['reviewed_build_commit'], approved)
        self.assertEqual(captured['reviewed_build_policy'], 'cpu-only')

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
        helper=self.home/'bin/bash-init.bash';helper.write_text('export SETTING=live\n');helper.chmod(0o644)
        config=self.home/'.config/new-app/settings.conf';config.parent.mkdir(parents=True)
        config.write_text('setting=live \n')
        with patch.object(m, 'capture_native_state', return_value=[]):
            self.assertEqual(m.synchronize(), [])
        commits = git('rev-list', baseline + '..HEAD').splitlines()
        self.assertEqual(len(commits), 4)
        for commit in commits:
            self.assertEqual(len(git('diff-tree', '--no-commit-id', '--name-only', '-r', commit).splitlines()), 1)
            self.assertIn(m.COAUTHOR, git('show', '-s', '--format=%B', commit))
            self.assertEqual(git('show','-s','--format=%an <%ae>',commit),
                             'Asyraf <177545839+Asyraf2003@users.noreply.github.com>')
        self.assertEqual(git('rev-parse', 'HEAD'), git('ls-remote', 'origin', 'refs/heads/main').split()[0])
        self.assertTrue(self.live.is_symlink())
        self.assertTrue(new.is_symlink())
        self.assertEqual(helper.read_text(),'export SETTING=live\n')
        self.assertEqual(helper.stat().st_mode&0o777,0o644)
        self.assertEqual(config.read_text(),'setting=live \n')
        # Resume an interrupted publication before creating another commit.
        helper.write_text('export SETTING=pending\n')
        git('add','--','desired/host/zenbook/bin/bash-init.bash')
        git('commit','-qm','pending one-file operator commit')
        pending=git('rev-parse','HEAD')
        config.write_text('setting=next\n')
        original=m.git;events=[]
        def observed(*args,**kwargs):
            events.append(args)
            return original(*args,**kwargs)
        with patch.object(m,'capture_native_state',return_value=[]),patch.object(m,'git',side_effect=observed):
            self.assertEqual(m.synchronize(),[])
        first_push=next(i for i,event in enumerate(events) if event[0]=='push')
        first_commit=next(i for i,event in enumerate(events) if 'commit' in event)
        self.assertLess(first_push,first_commit)
        self.assertEqual(events[first_push],('push','origin',pending+':main'))
        self.assertEqual(git('rev-parse','HEAD'),git('ls-remote','origin','refs/heads/main').split()[0])

    def test_help_of_all_scripts_exits_without_providers(self):
        env = dict(os.environ, HOME=str(self.home), ARCH_BLUEPRINT_REPO=str(ROOT))
        for file in sorted((ROOT / 'desired/host/zenbook/bin').iterdir()):
            if file.is_file() and os.access(file,os.X_OK) and not file.name.startswith('.'):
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
                patch.object(m, 'aur_bridge_module', return_value=SimpleNamespace(
                    upgrade=lambda source: None, BridgeError=RuntimeError)), \
                patch.object(m, 'refresh_features', return_value=[]), \
                patch.object(m, 'protected_packages', return_value=set()), \
                patch.object(m, 'package_candidates', return_value=([], [])):
            self.assertEqual(m.update(args), 0)
        self.assertEqual(captures, [('before-packages', True),
                                    ('before-packages', False), ('after-packages', False)])

if __name__ == '__main__': unittest.main(verbosity=2)
