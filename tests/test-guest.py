#!/usr/bin/env python3
"""Safe guest contract tests: no real accounts, services, credentials or host mounts."""
import importlib.util
import json
import os
from pathlib import Path
import pwd
import shutil
import subprocess
import sys
import tempfile
import types
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

REPO = Path(__file__).resolve().parents[1]
HERE = REPO / 'desired/host/zenbook/guest'
sys.path.insert(0, str(HERE))
import manage
import session


class BaselineTests(unittest.TestCase):
    def test_cleanup_refuses_alias_outside_known_temporary_roots(self):
        with patch.object(Path, 'is_dir', return_value=True), \
             patch.object(Path, 'resolve', return_value=Path('/operator-data')):
            with self.assertRaisesRegex(RuntimeError, 'unexpected temporary/spool'):
                session.temporary_roots()

    def test_cleanup_refuses_non_root_owned_temporary_roots(self):
        with patch.object(Path, 'is_dir', return_value=True), \
             patch.object(Path, 'resolve', lambda path: path), \
             patch.object(Path, 'stat', return_value=types.SimpleNamespace(st_uid=1000)):
            with self.assertRaisesRegex(RuntimeError, 'unexpected temporary/spool'):
                session.temporary_roots()

    def test_deterministic_shared_baseline_without_private_data(self):
        with tempfile.TemporaryDirectory() as temp:
            a, b = Path(temp) / 'a', Path(temp) / 'b'
            manage.build_baseline(a)
            manage.build_baseline(b)
            files = {p.relative_to(a): p.read_bytes() for p in a.rglob('*') if p.is_file()}
            self.assertEqual(files, {p.relative_to(b): p.read_bytes() for p in b.rglob('*') if p.is_file()})
            policy = manage.features()
            for name in policy['shared_scripts']:
                target = a / ('.local/bin' if name == 'secure-launch' else 'bin') / name
                self.assertTrue(target.is_file(), name)
                self.assertEqual(target.stat().st_mode & 0o777, 0o755)
            for name in policy['private_scripts']:
                self.assertFalse((a / 'bin' / name).exists(), name)
            for name in ('.ssh', '.config/rclone', '.config/gh', '.config/systemd/user/drive-sync.service', '.config/BraveSoftware'):
                self.assertFalse((a / name).exists(), name)
            self.assertFalse(any(p.is_symlink() for p in a.rglob('*')))
            rc = (a / '.config/openbox/rc.xml').read_text()
            self.assertNotIn('/home/asyraf', rc)
            self.assertIn('zenbook-osd volume', rc)
            self.assertIn('secure-launch brave', rc)
            self.assertIn('secure-launch spotify', rc)
            self.assertIn('zenbook-shortcut wallpaper', rc)
            self.assertIn('flameshot full --path ~/media/pictures', rc)
            self.assertIn('flameshot gui', rc)
            self.assertNotIn('~/bin/ss', rc)
            self.assertNotIn('ss', policy['shared_scripts'])
            self.assertIn('flameshot', policy['shared_commands'])
            for domain in policy['private_shortcut_domains']:
                self.assertNotIn('zenbook-shortcut ' + domain + '<', rc)
            self.assertIn('W-S-x', rc)

    def test_guest_dispatcher_rejects_private_internal_events(self):
        source = manage.HOST / 'bin/zenbook-shortcut'
        # The canonical executable intentionally has no .py suffix.
        from importlib.machinery import SourceFileLoader
        module = types.ModuleType('shortcut_contract')
        module.__file__ = str(source)
        with patch.object(sys, 'dont_write_bytecode', True):
            SourceFileLoader('shortcut_contract', str(source)).exec_module(module)
        policy = json.dumps(manage.features())
        with patch.object(module.pwd, 'getpwuid', return_value=types.SimpleNamespace(pw_name='guest')), patch.object(Path, 'read_text', return_value=policy), patch.object(module, 'call', side_effect=AssertionError('private provider invoked')):
            for args in (['_pc_event'], ['pc'], ['sync'], ['server'], ['_exec', 'sudo', 'anything']):
                with self.assertRaisesRegex(module.Unavailable, 'pribadi'):
                    module.run(args)

    def test_unknown_or_private_shortcut_is_removed_recursively(self):
        policy = manage.features()
        text = '''<openbox_config xmlns="http://openbox.org/3.4/rc"><keyboard>
<keybind key="W-a"><keybind key="a"><action name="Execute"><command>~/bin/ds on</command></action></keybind></keybind>
<keybind key="W-b"><action name="Execute"><command>sudo anything</command></action></keybind>
<keybind key="W-c"><action name="Execute"><command>systemctl start private.service</command></action></keybind>
<keybind key="W-d"><action name="Execute"><command>unclassified-new-app</command></action></keybind>
<keybind key="W-e"><action name="Execute"><command>~/bin/zenbook-shortcut _exec ~/bin/ai dikte toggle</command></action></keybind>
</keyboard></openbox_config>'''
        rendered = manage.render_openbox(text, policy)
        self.assertNotIn('~/bin/ds', rendered)
        self.assertNotIn('private.service', rendered)
        self.assertNotIn('unclassified-new-app', rendered)
        self.assertNotIn('ai dikte', rendered)
        self.assertEqual(len(ET.fromstring(rendered).find(manage.NS + 'keyboard')), 1)

    def test_new_shared_feature_flows_from_manifest_without_second_copy(self):
        policy = manage.features()
        policy['shared_commands'].append('new-system-app')
        self.assertTrue(manage.allowed('new-system-app', policy))
        policy['shared_scripts'].append('new-script')
        self.assertTrue(manage.allowed('~/bin/new-script status', policy))

    def test_new_operator_files_default_private_without_guest_registration(self):
        with tempfile.TemporaryDirectory() as temp:
            host = Path(temp)
            (host / 'bin').mkdir()
            guest = host / 'guest'
            guest.mkdir()
            policy = {'shared_scripts': ['shared-tool'], 'private_scripts': {'owner-tool': 'Operator'}}
            (guest / 'features.json').write_text(json.dumps(policy))
            for name, mode in [('shared-tool', 0o755), ('owner-tool', 0o755),
                               ('new-tool', 0o755), ('new-helper.bash', 0o644),
                               ('.new-settings', 0o644)]:
                source = host / 'bin' / name
                source.write_text('operator intent\n')
                source.chmod(mode)
            with patch.object(manage, 'HOST', host), patch.object(manage, 'HERE', guest):
                actual = manage.features()
                self.assertEqual(actual, manage.features())
                self.assertEqual(actual['shared_scripts'], ['shared-tool'])
                for name in ('new-tool', 'new-helper.bash', '.new-settings'):
                    self.assertIn(name, actual['private_scripts'])
                    self.assertFalse(manage.allowed('~/bin/' + name, actual))
                for invalid in (
                        {'shared_scripts': ['missing'], 'private_scripts': {}},
                        {'shared_scripts': [], 'private_scripts': {'missing': 'Operator'}},
                        {'shared_scripts': ['shared-tool'], 'private_scripts': {'shared-tool': 'Operator'}}):
                    with self.subTest(invalid=invalid):
                        (guest / 'features.json').write_text(json.dumps(invalid))
                        with self.assertRaisesRegex(ValueError, 'invalid guest script policy'):
                            manage.features()

    def test_unsafe_manifest_path_refused(self):
        for name in ('/etc/shadow', '../.ssh/id_ed25519', 'foo/../../bar'):
            with self.assertRaises(ValueError):
                manage.safe_relative(name)

    def test_account_gate_cannot_skip_native_checks_and_replay_is_exact(self):
        text = '#%PAM-1.0\n-account [success=1 default=ignore] pam_systemd_home.so\naccount required pam_unix.so\n'
        after = manage.pam_candidate(text, 'account')
        self.assertLess(after.index(manage.ACCOUNT_GATE), after.index('-account'))
        self.assertEqual(manage.pam_candidate(after, 'account'), after)
        self.assertEqual(after.replace(manage.ACCOUNT_GATE, ''), text)

    def test_login_hook_precedes_systemd_home_access_and_unknown_anchor_fails(self):
        text = '#%PAM-1.0\nauth sufficient pam_howdy.so\nsession include system-local-login\n'
        after = manage.pam_candidate(text, 'session')
        self.assertLess(after.index(manage.SESSION_GATE), after.index('session include'))
        self.assertEqual(manage.pam_candidate(after, 'session'), after)
        for value in ('session required pam_unix.so\n', text + text, after.replace('requisite', 'optional')):
            with self.assertRaises(ValueError):
                manage.pam_candidate(value, 'session')

    def test_non_guest_pam_fast_path_and_guest_remote_denied(self):
        for user in ('asyraf', 'root', 'other'):
            with patch.object(sys, 'argv', ['arch-guest-session']), patch.dict(os.environ, PAM_USER=user):
                with patch.object(session, 'identity', side_effect=AssertionError('operator path touched')):
                    session.main()
        with patch.object(sys, 'argv', ['arch-guest-session']), patch.dict(os.environ, PAM_USER='guest', PAM_TYPE='account', PAM_SERVICE='sshd'):
            with patch.object(os, 'geteuid', return_value=0), self.assertRaisesRegex(RuntimeError, 'local TTY'):
                session.main()

    def test_shared_launcher_keeps_operator_auth_and_uses_real_identity(self):
        text = (manage.HOST / 'bin/secure-launch').read_text()
        self.assertIn('$(id -un) == guest', text)
        self.assertIn('--use-angle=vulkan', text)
        self.assertIn('/usr/bin/sudo -n /usr/bin/pamtester browser-auth', text)
        self.assertLess(text.index('$(id -un) == guest'), text.index('# Face first'))

    def test_spotify_shortcut_uses_existing_howdy_gate(self):
        rc = (manage.HOST / 'openbox/rc.xml').read_text()
        launcher = (manage.HOST / 'bin/secure-launch').read_text()
        self.assertIn('<command>~/bin/zenbook-shortcut _exec ~/.local/bin/secure-launch spotify</command>', rc)
        self.assertNotIn('<command>spotify-launcher</command>', rc)
        self.assertIn('spotify)\n    cmd=(/usr/bin/spotify-launcher)', launcher)
        self.assertLess(launcher.index('spotify)'), launcher.index('pamtester browser-auth'))
        self.assertIn('pamtester system-auth "$USER" authenticate', launcher)
        self.assertIn('--password-store=basic', launcher)

    def test_operator_password_fallback_uses_minimal_centered_cli_ui(self):
        text = (manage.HOST / 'bin/secure-launch').read_text()
        self.assertIn('/usr/bin/sudo -n /usr/bin/pamtester browser-auth', text)
        self.assertIn('pamtester system-auth "$USER" authenticate', text)
        self.assertIn('-password', text)
        self.assertIn('$(hostname -s):~$ Face ID failed, Input password : ', text)
        self.assertNotIn('-mesg "Face ID failed"', text)
        self.assertIn('-theme-str', text)
        self.assertIn('font: "monospace 13"', text)
        self.assertIn('location: center', text)
        self.assertIn('anchor: center', text)
        self.assertIn('width: 850px', text)
        self.assertIn('background-color: #000000', text)
        self.assertIn('children: [inputbar]', text)
        self.assertIn('children: [prompt, entry]', text)
        self.assertNotIn('children: [message, inputbar]', text)
        self.assertIn('expand: false;', text)
        self.assertIn('</dev/null', text)
        self.assertEqual(text.count('--password-store=basic'), 3)
        self.assertNotIn('--password-store=gnome-libsecret', text)
        self.assertLess(text.index('pamtester browser-auth'), text.index('rofi -dmenu'))

    def test_password_gate_preserves_owner_password_and_root_rotation(self):
        text = 'account required pam_unix.so\n-password [success=1 default=ignore] pam_systemd_home.so\npassword required pam_unix.so\n'
        after = manage.system_auth_candidate(text)
        self.assertEqual(manage.system_auth_candidate(after), after)
        self.assertLess(after.index(manage.PASSWORD_GATE), after.index('-password'))
        with patch.object(sys, 'argv', ['helper']), patch.dict(os.environ, PAM_USER='guest', PAM_TYPE='password'), patch.object(os, 'geteuid', return_value=0):
            with patch.object(os, 'getuid', return_value=12345), self.assertRaisesRegex(RuntimeError, 'only root'):
                session.main()
            with patch.object(os, 'getuid', return_value=0):
                session.main()

    def test_pid_reuse_cannot_signal_operator(self):
        with patch.object(session.signal, 'pidfd_send_signal') as send:
            session.signal_guest(os.getpid(), os.getuid() + 10000, session.signal.SIGTERM)
            send.assert_not_called()
            session.signal_guest(os.getpid(), os.getuid(), session.signal.SIGTERM)
            send.assert_called_once()

    def test_logind_user_manager_does_not_block_next_login_cleanup(self):
        def command(*args):
            if args[1] == 'list-sessions':
                return '4 12345 guest - 123 manager - no -\n'
            return 'online' if args[-2] == 'State' else 'manager'
        with patch.object(session, 'run', side_effect=command):
            self.assertFalse(session.active_sessions(12345))
        with patch.object(session, 'run', side_effect=lambda *a: command(*a).replace('manager', 'user')):
            self.assertTrue(session.active_sessions(12345))

    def test_privileged_runtime_ignores_python_environment_injection(self):
        self.assertEqual((HERE / 'session.py').read_text().splitlines()[0], '#!/usr/bin/python3 -I')
        with tempfile.TemporaryDirectory() as temp:
            marker = Path(temp) / 'injected'
            (Path(temp) / 'sitecustomize.py').write_text(f'from pathlib import Path;Path({str(marker)!r}).touch()\n')
            env = {**os.environ, 'PYTHONPATH': temp, 'PAM_USER': 'asyraf'}
            result = subprocess.run([str(HERE / 'session.py')], env=env, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertFalse(marker.exists())

    def test_firewall_checks_numeric_uid_base_chain_and_both_fib_encodings(self):
        for flags, route in (('daddr', 'local'), (['daddr'], 'local'), (['daddr'], 2)):
            data = {'nftables': [
                {'chain': {'type': 'filter', 'hook': 'output'}},
                {'rule': {'expr': [
                    {'match': {'op': '==', 'left': {'meta': {'key': 'skuid'}}, 'right': 12345}},
                    {'match': {'op': '==', 'left': {'fib': {'result': 'type', 'flags': flags}}, 'right': route}},
                    {'reject': {'type': 'icmpx'}}]}}]}
            with patch.object(session, 'run', return_value=json.dumps(data)):
                session.firewall_ready(12345)
                with self.assertRaises(RuntimeError):
                    session.firewall_ready(1000)
            data['nftables'][0]['chain']['hook'] = 'input'
            with patch.object(session, 'run', return_value=json.dumps(data)), self.assertRaisesRegex(RuntimeError, 'output base chain'):
                session.firewall_ready(12345)


class LifecycleTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root = Path(self.tmp.name)
        self.home, self.runtime, self.baseline = root / 'home', root / 'run', root / 'baseline'
        for directory in (self.home, self.runtime, self.baseline):
            directory.mkdir()
        (self.baseline / 'clean').write_text('baseline')
        self.calls = []
        self.is_mounted = False
        self.patches = [patch.object(session, 'HOME', self.home), patch.object(session, 'RUNTIME', self.runtime),
                        patch.object(session, 'BASELINE', self.baseline), patch.object(session, 'trusted'),
                        patch.object(session, 'firewall_ready'), patch.object(session, 'clear_guest_connections'),
                        patch.object(session, 'private_sockets'),
                        patch.object(session, 'temporary_roots', return_value=[str(root)]),
                        patch.object(session.syslog, 'syslog'),
                        patch.object(session, 'active_sessions', return_value=False),
                        patch.object(session, 'guest_processes', return_value=[]),
                        patch.object(session, 'mounted', side_effect=lambda: self.is_mounted),
                        patch.object(session, 'run', side_effect=self.run_command),
                        patch.object(session.os, 'chown'), patch.object(session.time, 'sleep')]
        for item in self.patches:
            item.start()
            self.addCleanup(item.stop)
        self.addCleanup(lambda: self.home.chmod(0o700))
        # Test runner may be unprivileged. Permission enforcement has a separate
        # real namespace integration test; this model exercises lifecycle branches.
        self.real_chmod = Path.chmod
        def chmod(path, mode, **kw):
            self.real_chmod(path, 0o700 if path == self.home else mode, **kw)
        item = patch.object(Path, 'chmod', chmod)
        item.start()
        self.addCleanup(item.stop)
        self.life = session.Lifecycle(12345, 12345)

    def run_command(self, *args, **kwargs):
        self.calls.append(args)
        if args[0].endswith('/mount'):
            self.is_mounted = True
        elif args[0].endswith('/umount'):
            self.is_mounted = False
            for child in self.home.iterdir():
                if child.is_dir():
                    shutil.rmtree(child)
                else:
                    child.unlink()
        return ''

    def test_active_session_reset_and_parallel_open_refused_without_mutation(self):
        with patch.object(session, 'active_sessions', return_value=True):
            for operation in (self.life.reset, lambda: self.life.open(os.getpid())):
                with self.assertRaisesRegex(RuntimeError, 'active/opening'):
                    operation()
        self.assertEqual(self.calls, [])

    def test_open_reservation_prevents_reset_before_logind_registration(self):
        self.life.save(dict(phase='open', pid=os.getpid(), owner=session.process_token(os.getpid())))
        with self.assertRaisesRegex(RuntimeError, 'active/opening'):
            self.life.reset()
        self.assertEqual(self.calls, [])

    def test_logout_next_login_discards_browser_download_and_changed_config(self):
        self.life.open(os.getpid())
        for name in ('browser-cookies', 'download', 'clean'):
            (self.home / name).write_text('guest data')
        self.life.close(os.getpid())
        self.assertFalse(self.is_mounted)
        self.life.open(os.getpid())
        self.assertEqual((self.home / 'clean').read_text(), 'baseline')
        self.assertFalse((self.home / 'browser-cookies').exists())
        self.assertFalse((self.home / 'download').exists())

    def test_unrelated_failed_login_close_cannot_destroy_session(self):
        self.life.open(os.getpid())
        self.calls.clear()
        self.life.close(987654321)
        self.assertTrue(self.is_mounted)
        self.assertEqual(self.calls, [])

    def test_delayed_logind_close_retries_on_next_login(self):
        self.life.open(os.getpid())
        with patch.object(session, 'active_sessions', return_value=True):
            self.life.close(os.getpid())
        self.assertTrue(self.is_mounted)
        self.assertEqual(self.life.state()['phase'], 'closed')
        self.life.open(os.getpid())
        self.assertEqual((self.home / 'clean').read_text(), 'baseline')

    def test_busy_mount_close_finishes_pam_and_next_open_retries_cleanup(self):
        self.life.open(os.getpid())
        native = self.run_command
        def busy(*args, **kw):
            if args[0].endswith('/umount'):
                raise RuntimeError('target is busy')
            return native(*args, **kw)
        with patch.object(session, 'run', side_effect=busy):
            self.life.close(os.getpid())
        self.assertEqual(self.life.state()['phase'], 'closed')
        self.assertTrue(self.is_mounted)
        self.life.open(os.getpid())
        self.assertEqual((self.home / 'clean').read_text(), 'baseline')

    def test_crashed_login_and_interrupted_seed_recover_before_new_home(self):
        for phase in ('open', 'initializing'):
            self.life.save(dict(phase=phase, pid=987654321, owner='dead-owner'))
            self.is_mounted = True
            (self.home / 'stale').write_text('previous session')
            self.life.open(os.getpid())
            self.assertFalse((self.home / 'stale').exists())
            self.life.close(os.getpid())

    def test_failure_seed_unmounts_and_never_admits_partial_home(self):
        with patch.object(session.shutil, 'copytree', side_effect=OSError('disk full')):
            with self.assertRaisesRegex(OSError, 'disk full'):
                self.life.open(os.getpid())
        self.assertFalse(self.is_mounted)
        self.assertFalse(self.life.marker.exists())

    def test_missing_firewall_fails_before_home_or_session_mutation(self):
        with patch.object(session, 'firewall_ready', side_effect=RuntimeError('firewall absent')):
            with self.assertRaisesRegex(RuntimeError, 'firewall absent'):
                self.life.open(os.getpid())
        self.assertEqual(self.calls, [])

    def test_logind_unavailable_fails_closed(self):
        with patch.object(session, 'active_sessions', side_effect=OSError('no bus')):
            with self.assertRaises(OSError):
                self.life.reset()
        self.assertEqual(self.calls, [])

    def test_unknown_disk_files_are_retained_and_login_refused(self):
        (self.home / 'unexpected').write_text('retain')
        with self.assertRaisesRegex(RuntimeError, 'unexpected files'):
            self.life.open(os.getpid())
        self.assertEqual((self.home / 'unexpected').read_text(), 'retain')

    def test_orphan_processes_prevent_unmount_until_they_are_dead(self):
        self.is_mounted = True
        with patch.object(session, 'guest_processes', return_value=[987654321]), patch.object(session.os, 'kill'):
            with self.assertRaisesRegex(RuntimeError, 'still busy'):
                self.life.reset()
        self.assertTrue(self.is_mounted)
        self.assertFalse(any(call[0].endswith('/umount') for call in self.calls))

    def test_reset_idempotent_targets_only_guest(self):
        self.life.reset()
        self.life.reset()
        stopped = [call for call in self.calls if call[0].endswith('systemctl')]
        self.assertEqual(stopped, [('/usr/bin/systemctl', 'stop', 'user@12345.service')] * 2)
        deletions = [call for call in self.calls if call[0].endswith('/find')]
        self.assertTrue(all(call[-3:] == ('-uid', '12345', '-delete') for call in deletions))


class ProvisioningTests(unittest.TestCase):
    def test_full_apply_replay_and_verify_with_external_password_and_operator_sentinel(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            def path(*parts):
                result = Path(*parts)
                if str(result).startswith(('/etc/', '/var/lib/', '/usr/local/', '/usr/share/polkit-1/')):
                    return root / result.relative_to('/')
                return result
            for name, text in [('system-auth', 'account required pam_unix.so\npassword required pam_unix.so\n'),
                               ('login', 'auth include system-local-login\nsession include system-local-login\n')]:
                target = path('/etc/pam.d/' + name)
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(text)
            home, baseline, runtime = root / 'home', root / 'baseline', root / 'run'
            home.mkdir(mode=0o700)
            runtime.mkdir()
            sentinel = root / 'operator-private'
            sentinel.write_text('permanent operator data')
            guest = types.SimpleNamespace(pw_uid=12345, pw_gid=12345, pw_dir='/home/guest', pw_shell='/bin/bash')
            state = {'created': False, 'password': False}
            calls = []
            def lookup(name):
                if name == 'asyraf':
                    return types.SimpleNamespace(pw_uid=1000)
                if not state['created']:
                    raise KeyError(name)
                return guest
            def command(*args, **kw):
                calls.append(args)
                if args[0].endswith('/useradd'):
                    state['created'] = True
                if args[0].endswith('/passwd'):
                    return 'guest ' + ('P' if state['password'] else 'L') + ' status\n'
                if args[0].endswith('/chpasswd'):
                    self.assertTrue(kw['input'].startswith('guest:dummy-external-fixture'))
                    state['password'] = True
                if args[0].endswith('/nft') and args[1:] == ('-j', 'list', 'tables'):
                    return '{"nftables": []}'
                if args[0].endswith('/usermod'):
                    guest.pw_shell = args[args.index('-s') + 1]
                    if '-L' in args:
                        state['password'] = False
                return ''
            native_chmod = Path.chmod
            def chmod(target, mode, **kw):
                native_chmod(target, 0o700 if target == home and mode == 0 else mode, **kw)
            patches = [patch.object(manage, 'Path', side_effect=path), patch.object(manage, 'STATE', root / 'state'),
                       patch.object(manage, 'HELPER', path('/usr/local/libexec/arch-guest-session')),
                       patch.object(manage, 'SHARED_STARTUP', path('/usr/local/libexec/arch-blueprint-openbox-shared')),
                       patch.object(session, 'HOME', home), patch.object(session, 'BASELINE', baseline),
                       patch.object(session, 'RUNTIME', runtime), patch.object(session, 'run', side_effect=command),
                       patch.object(session, 'trusted'), patch.object(session, 'mounted', return_value=False),
                       patch.object(session, 'firewall_ready'), patch.object(session, 'verify_runtime'),
                       patch.object(session, 'private_sockets'),
                       patch.object(session, 'temporary_roots', return_value=[str(root)]),
                       patch.object(session, 'active_sessions', return_value=False), patch.object(session, 'guest_processes', return_value=[]),
                       patch.object(manage, 'operator_private'), patch.object(pwd, 'getpwnam', side_effect=lookup),
                       patch.object(manage.grp, 'getgrgid', return_value=types.SimpleNamespace(gr_name='guest')),
                       patch.object(os, 'getgrouplist', return_value=[12345]), patch.object(Path, 'chmod', chmod),
                       patch.object(manage.subprocess, 'run', return_value=types.SimpleNamespace(returncode=0, stdout='User guest is not allowed to run sudo on fixture.\n', stderr='')),
                       patch.object(sys.stdin, 'readline', return_value='dummy-external-fixture\n')]
            for item in patches:
                item.start()
            try:
                manage.apply(password_stdin=True)
                manage.apply()
                manage.verify()
                with patch.object(manage.subprocess, 'run', return_value=types.SimpleNamespace(returncode=0,stdout='(root) NOPASSWD: /usr/bin/systemctl',stderr='')), self.assertRaisesRegex(RuntimeError, 'sudo authority'):
                    manage.verify()
                self.assertEqual(sum(c[0].endswith('/useradd') for c in calls), 1)
                self.assertEqual(sum(c[0].endswith('/chpasswd') for c in calls), 1)
                self.assertEqual(sentinel.read_text(), 'permanent operator data')
                for candidate in (root / 'state').rglob('*'):
                    if candidate.is_file():
                        self.assertNotIn(b'dummy-external-fixture', candidate.read_bytes())
                self.assertIn(manage.SESSION_GATE, path('/etc/pam.d/login').read_text())
                manage.rollback()
                manage.rollback()
                self.assertEqual(guest.pw_shell, '/usr/bin/nologin')
                self.assertNotIn('arch-guest-session', path('/etc/pam.d/login').read_text())
                self.assertEqual(sentinel.read_text(), 'permanent operator data')
                manage.apply(password_stdin=True)
                self.assertEqual(guest.pw_shell, '/bin/bash')
            finally:
                for item in reversed(patches):
                    item.stop()

    def test_repeat_file_deployment_keeps_original_and_recovers_pending_write(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(manage, 'STATE', Path(temp) / 'state'), patch.object(session, 'trusted'):
            path = Path(temp) / 'pam'
            path.write_text('native original')
            deploy = manage.Deployment()
            deploy.install(path, b'first')
            deploy.install(path, b'first')
            self.assertEqual(path.read_bytes(), b'first')
            old = deploy.data['files'][str(path)]['old']
            self.assertEqual(manage.base64.b64decode(old['content']), b'native original')
            deploy.data['files'][str(path)]['pending'] = manage.hashlib.sha256(b'second').hexdigest()
            deploy.save()
            path.write_bytes(b'second')  # crash after atomic rename, before journal completion
            manage.Deployment().install(path, b'second')
            path.write_text('owner manual edit')
            with self.assertRaisesRegex(RuntimeError, 'local edit'):
                manage.Deployment().install(path, b'third')
            self.assertEqual(path.read_text(), 'owner manual edit')

    def test_provision_account_twice_creates_once_and_rejects_privileged_group(self):
        guest = types.SimpleNamespace(pw_uid=12345, pw_gid=12345, pw_dir='/home/guest', pw_shell='/bin/bash')
        state = {'created': False}
        def lookup(name):
            if name == 'asyraf':
                return types.SimpleNamespace(pw_uid=1000)
            if not state['created']:
                raise KeyError(name)
            return guest
        def run(*args, **kw):
            self.assertEqual(args[0], '/usr/bin/useradd')
            self.assertNotIn('-G', args)
            state['created'] = True
        with tempfile.TemporaryDirectory() as temp, patch.object(manage, 'STATE', Path(temp)), patch.object(session, 'trusted'), patch.object(pwd, 'getpwnam', side_effect=lookup), patch.object(manage.grp, 'getgrgid', return_value=types.SimpleNamespace(gr_name='guest')), patch.object(os, 'getgrouplist', return_value=[12345]), patch.object(session, 'run', side_effect=run) as command:
            deployment = manage.Deployment()
            manage.ensure_account(deployment)
            manage.ensure_account(manage.Deployment())
            self.assertEqual(command.call_count, 1)
            with patch.object(os, 'getgrouplist', return_value=[12345, 998]), self.assertRaisesRegex(RuntimeError, 'private primary group'):
                manage.ensure_account(deployment)

    def test_unmanaged_account_not_silently_adopted(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(manage, 'STATE', Path(temp)), patch.object(session, 'trusted'), patch.object(pwd, 'getpwnam'):
            with self.assertRaisesRegex(RuntimeError, 'unmanaged'):
                manage.ensure_account(manage.Deployment())

    def test_network_cleanup_never_deletes_operator_or_shared_profile(self):
        calls = []
        def run(*args):
            calls.append(args)
            if args[1:4] == ('-g', 'UUID', 'connection'):
                return 'operator\nshared\nguest-profile\n'
            if 'connection.permissions' in args:
                return {'operator': 'user:asyraf', 'shared': '', 'guest-profile': 'user:guest'}[args[-1]]
            return ''
        with patch.object(session, 'run', side_effect=run):
            session.clear_guest_connections()
        self.assertEqual([c[-1] for c in calls if 'delete' in c], ['guest-profile'])


class BluetoothTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.log = self.root / 'calls'
        self.env = {**os.environ, 'PATH': str(self.root) + ':/usr/bin', 'BT_TEST_LOG': str(self.log)}
        (self.root / 'id').write_text('#!/bin/sh\nprintf "%s\\n" "${BT_TEST_USER:-guest}"\n')
        for name in ('pkexec', 'sudo', 'rfkill', 'bluetoothctl'):
            (self.root / name).write_text('#!/bin/sh\nprintf "%s" "${0##*/}" >> "$BT_TEST_LOG"\nprintf " <%s>" "$@" >> "$BT_TEST_LOG"\nprintf "\\n" >> "$BT_TEST_LOG"\n'
                                          'if [ "$1" = info ]; then printf "Paired: %s\\n" "${BT_TEST_PAIRED:-yes}"; fi\n')
        for path in self.root.iterdir():
            path.chmod(0o755)

    def test_guest_cli_blocks_pairing_and_uses_only_fixed_broker(self):
        script = manage.HOST / 'bin/bt'
        for action in ('pair', 'trust', 'untrust', 'remove'):
            result = subprocess.run(['bash', str(script), action, '00:11:22:33:44:55'], env=self.env, capture_output=True)
            self.assertEqual(result.returncode, 77)
            self.assertFalse(self.log.exists())
        for args in [('on',), ('off',), ('connect', '00:11:22:33:44:55'), ('disconnect', '00:11:22:33:44:55')]:
            result = subprocess.run(['bash', str(script), *args], env=self.env, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)
        calls = self.log.read_text()
        self.assertNotIn('sudo ', calls)
        self.assertIn('pkexec </usr/local/libexec/arch-guest-bluetooth-device> <on>', calls)
        self.assertIn('<connect> <00:11:22:33:44:55>', calls)

    def test_broker_validates_arguments_and_refuses_unpaired_device(self):
        helper = self.root / 'helper'
        helper.write_text((HERE / 'bluetooth-device').read_text().replace('/usr/bin/bluetoothctl', str(self.root / 'bluetoothctl')))
        for args in [(), ('pair', '00:11:22:33:44:55'), ('on', 'extra'), ('connect', '--help'), ('connect', '00:11:22:33:44:55;id')]:
            result = subprocess.run(['bash', str(helper), *args], env=self.env, capture_output=True)
            self.assertEqual(result.returncode, 64)
            self.assertFalse(self.log.exists())
        result = subprocess.run(['bash', str(helper), 'connect', '00:11:22:33:44:55'],
                                env={**self.env, 'BT_TEST_PAIRED': 'no'}, capture_output=True)
        self.assertEqual(result.returncode, 77)
        self.assertNotIn('<connect>', self.log.read_text())
        result = subprocess.run(['bash', str(helper), 'connect', '00:11:22:33:44:55'], env=self.env, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('<connect> <00:11:22:33:44:55>', self.log.read_text())

    def test_polkit_grants_only_active_local_guest_hardware_action(self):
        node = shutil.which('node')
        if not node:
            self.skipTest('Node is required to evaluate the polkit JavaScript fixture')
        code = '''const fs=require('fs'),vm=require('vm'),assert=require('assert');let rule;
const polkit={Result:{YES:'yes',NO:'no'},addRule:r=>rule=r};
vm.runInNewContext(fs.readFileSync(process.argv[1],'utf8'),{polkit});
const action={id:'org.archblueprint.guest.bluetooth'};
assert.equal(rule(action,{user:'guest',local:true,active:true}),'yes');
for(const subject of [{user:'guest',local:true,active:false},{user:'guest',local:false,active:true}])assert.equal(rule(action,subject),'no');
assert.equal(rule(action,{user:'asyraf',local:true,active:true}),undefined);
for(const id of ['org.freedesktop.systemd1.manage-units','org.freedesktop.NetworkManager.settings.modify.system'])assert.equal(rule({id},{user:'guest',local:true,active:true}),'no');
'''
        result = subprocess.run([node, '-e', code, str(HERE / '50-arch-guest.rules')], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == '__main__':
    unittest.main(verbosity=2)
