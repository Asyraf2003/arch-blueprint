"""Identity flow with disposable profiles and recording account providers."""
from ctypes.util import find_library
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

from test_installer_contract import ROOT, identity, payloads, shell

DEFAULT = {'username': 'asyraf', 'hostname': 'arch-frankenstein', 'uid': 1000,
           'gid': 1000, 'home': '/home/asyraf', 'shell': '/bin/bash'}
ALTERNATIVE = {'username': 'frank', 'hostname': 'frank-box', 'uid': 2401,
               'gid': 2402, 'home': '/home/workspaces/frank', 'shell': '/bin/bash'}
SECRET = 'FAKE_SECRET_NOT_FOR_PUBLIC_IDENTITY'


def private_input(root, profile):
    (root / 'inputs').mkdir(parents=True)
    value = {key: str(item) for key, item in profile.items() if key != 'shell'}
    value.update(root_password=SECRET, user_password=SECRET, luks_passphrase=SECRET)
    (root / 'inputs/credentials.json').write_text(json.dumps(
        {'schema': 1, 'identity': value, 'github': {'token': SECRET}}))


def assignments(profile):
    return '\n'.join('TARGET_' + name + '=' + shlex.quote(str(profile[key]))
                     for name, key in [('USERNAME', 'username'), ('UID', 'uid'), ('GID', 'gid'),
                                       ('HOME', 'home'), ('HOSTNAME', 'hostname'), ('SHELL', 'shell')])


class TargetIdentity(unittest.TestCase):
    def test_private_input_to_public_target_record_default_and_alternative(self):
        for profile in (DEFAULT, ALTERNATIVE):
            with self.subTest(profile=profile['username']), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                private_input(root / 'private', profile)
                selected = identity.stage(root / 'target', root / 'private')
                public = root / 'target/etc/arch-blueprint/operator.conf'
                self.assertEqual(selected, profile)
                self.assertEqual(identity.load(public), profile)
                self.assertNotIn(SECRET, public.read_text())
                self.assertEqual(public.stat().st_mode & 0o777, 0o644)
                self.assertEqual(public.parent.stat().st_mode & 0o777, 0o755)
                before = public.read_bytes()
                self.assertEqual(identity.stage(root / 'target'), profile)
                self.assertEqual(public.read_bytes(), before)

    def test_original_private_schema_derives_home_and_native_numeric_defaults(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            private_input(root, DEFAULT)
            path = root / 'inputs/credentials.json'
            data = json.loads(path.read_text())
            for key in ('home', 'uid', 'gid'):
                del data['identity'][key]
            path.write_text(json.dumps(data))
            self.assertEqual(identity.from_private(root), DEFAULT)

    def test_changed_private_selection_does_not_overwrite_resumable_target(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            private_input(root / 'first', DEFAULT)
            private_input(root / 'second', ALTERNATIVE)
            identity.stage(root / 'target', root / 'first')
            path = root / 'target/etc/arch-blueprint/operator.conf'
            before = path.read_bytes()
            with self.assertRaises(ValueError):
                identity.stage(root / 'target', root / 'second')
            self.assertEqual(path.read_bytes(), before)

    def test_invalid_selection_or_missing_input_never_creates_target_profile(self):
        for change in ({'username': 'root'}, {'username': 'guest'}, {'username': 'bad;command'},
                       {'uid': 0}, {'gid': -1}, {'home': '/root'}, {'home': '/home/a/../b'},
                       {'home': '/home/name with spaces'}, {'hostname': 'bad\nname'}):
            with self.subTest(change=change), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                private_input(root / 'private', {**ALTERNATIVE, **change})
                with self.assertRaises(ValueError):
                    identity.stage(root / 'target', root / 'private')
                self.assertFalse((root / 'target').exists())
        with tempfile.TemporaryDirectory() as temporary:
            with self.assertRaises(ValueError):
                identity.stage(Path(temporary) / 'target')

    def test_common_loader_uses_validated_target_fields_without_shell_identity_assignment(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / 'operator.conf'
            path.write_text(identity.conf(ALTERNATIVE))
            script = f'''REPO={str(ROOT)!r}
source "$REPO/scripts/installer/common.sh"
python3() {{ command python3 "$@" {str(path)!r}; }}
load_operator
printf '%s:%s:%s:%s:%s\\n' "$TARGET_USERNAME" "$TARGET_UID" "$TARGET_GID" "$TARGET_HOME" "$TARGET_HOSTNAME"
'''
            result = shell(script)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(), 'frank:2401:2402:/home/workspaces/frank:frank-box')

    def test_missing_identity_input_is_rejected_before_any_disk_provider(self):
        result = shell(f'''REPO={str(ROOT)!r}
source "$REPO/scripts/installer/common.sh"
source "$REPO/scripts/installer/iso.sh"
fail() {{ printf '%s\\n' "$*" >&2; exit 41; }}
check() {{ :; }}
setup_mode() {{ :; }}
installer_lock() {{ echo FALSE_LOCK; exit 99; }}
prepare_mountpoint() {{ echo FALSE_MOUNT; exit 99; }}
unset ARCH_BLUEPRINT_CREDENTIALS_DIR
install_live
''')
        self.assertEqual(result.returncode, 41, result.stderr)
        self.assertNotIn('FALSE_', result.stdout)

    def test_native_sudoers_parser_accepts_both_selected_identities(self):
        if not shutil.which('visudo'):
            self.skipTest('native visudo unavailable')
        with tempfile.TemporaryDirectory() as temporary:
            for profile in (DEFAULT, ALTERNATIVE):
                for name in identity.SUDOERS:
                    path = Path(temporary) / (profile['username'] + '-' + name)
                    path.write_bytes(identity.sudoers(name, profile))
                    path.chmod(0o440)
                    result = subprocess.run(['visudo', '-cf', str(path)], capture_output=True, text=True)
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    self.assertTrue(path.read_text().startswith(profile['username'] + ' ALL='))
                    if profile == DEFAULT:
                        self.assertEqual(path.read_bytes(), (ROOT / 'desired/host/zenbook/sudoers' / name).read_bytes())

    def test_account_provisioning_receives_selected_native_arguments_and_reuses_exact_account(self):
        for profile in (DEFAULT, ALTERNATIVE):
            for reuse in (False, True):
                with self.subTest(profile=profile['username'], reuse=reuse):
                    result, events = self.account_fixture(profile, reuse=reuse)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    if reuse:
                        self.assertNotIn('useradd ', events)
                        self.assertNotIn('groupadd ', events)
                    else:
                        self.assertIn(f'useradd -m -u {profile["uid"]} -g {profile["username"]} -d {profile["home"]} -G wheel -s /bin/bash {profile["username"]}', events)
                        self.assertIn(f'groupadd -g {profile["gid"]} {profile["username"]}', events)
                    self.assertIn(f'/etc/sudoers.d/10-{profile["username"]}-nopasswd', events)

    def test_native_identity_collisions_are_rejected_before_any_mutator(self):
        for conflict in ('uid', 'gid', 'user-home', 'group-id'):
            with self.subTest(conflict=conflict):
                result, events = self.account_fixture(ALTERNATIVE, conflict=conflict)
                self.assertEqual(result.returncode, 3, result.stderr)
                self.assertEqual(events, '')

    def test_materialized_drive_sudoers_uses_selected_identity_and_verifies_rendered_bytes(self):
        # Native install/cat/test operate only below the temporary root; privilege
        # and target UID metadata are recording providers, not real host chown.
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            repo = root / 'repo'
            source = repo / 'desired/host/zenbook/sudoers/arch-drive-sync'
            source.parent.mkdir(parents=True)
            source.write_bytes((ROOT / 'desired/host/zenbook/sudoers/arch-drive-sync').read_bytes())
            baseline = repo / 'desired/host/zenbook/account/operator.conf'
            baseline.parent.mkdir()
            baseline.write_bytes((ROOT / 'desired/host/zenbook/account/operator.conf').read_bytes())
            (repo / 'desired/host/zenbook/bin').mkdir()
            mapping = repo / 'scripts/installer/payloads.json'
            mapping.parent.mkdir(parents=True)
            destination = root / 'target/etc/sudoers.d/arch-drive-sync'
            mapping.write_text(json.dumps([['root', str(source.relative_to(repo)), str(destination), '0440']]))
            native_run, native_output = subprocess.run, subprocess.check_output
            def run(args, **kwargs):
                args = list(args)
                if args[0] == 'sudo':
                    args = args[1:]
                    if args[0] == 'install':
                        for option in ('-o', '-g'):
                            index = args.index(option)
                            del args[index:index+2]
                return native_run(args, **kwargs)
            def output(args, **kwargs):
                if args[:2] == ['sudo', 'stat']:
                    return f'0:0:{destination.stat().st_mode & 0o777:o}'.encode()
                return native_output(args[1:] if args[0] == 'sudo' else args, **kwargs)
            with patch.object(payloads.os, 'getuid', return_value=ALTERNATIVE['uid']), \
                    patch.object(payloads.os, 'getgid', return_value=ALTERNATIVE['gid']), \
                    patch.object(payloads.subprocess, 'run', side_effect=run), \
                    patch.object(payloads.subprocess, 'check_output', side_effect=output):
                payloads.run('apply', repo, Path(ALTERNATIVE['home']), ALTERNATIVE)
                payloads.run('verify', repo, Path(ALTERNATIVE['home']), ALTERNATIVE)
            self.assertTrue(destination.read_text().startswith('frank ALL='))
            self.assertNotIn('asyraf', destination.read_text())
            self.assertEqual(destination.stat().st_mode & 0o777, 0o440)

    def account_fixture(self, profile, reuse=False, conflict=''):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            expected = root / 'sudoers'
            expected.write_bytes(identity.sudoers('10-asyraf-nopasswd', profile))
            script = f'''source {str(ROOT / 'scripts/installer/accounts.sh')!r}
{assignments(profile)}
ROOT_STATE={temporary!r}
SOURCE={str(ROOT)!r}
CONFLICT={conflict!r}
REUSE={int(reuse)}
event() {{ printf '%s\\n' "$*" >> "$ROOT_STATE/events"; }}
getent() {{
    case "$1:$2" in
        passwd:"$TARGET_UID")
            if [[ $CONFLICT == uid ]]; then echo 'someone:x:2401:2402::/home/someone:/bin/bash'; fi ;;
        group:"$TARGET_GID")
            if [[ $CONFLICT == gid ]]; then echo 'someone:x:2402:'; fi ;;
        group:"$TARGET_USERNAME")
            if [[ $CONFLICT == group-id ]]; then echo "$TARGET_USERNAME:x:9999:";
            elif [[ $REUSE == 1 ]]; then echo "$TARGET_USERNAME:x:$TARGET_GID:"; fi ;;
        passwd:"$TARGET_USERNAME")
            if [[ $CONFLICT == user-home ]]; then echo "$TARGET_USERNAME:x:$TARGET_UID:$TARGET_GID::/home/wrong:/bin/bash";
            elif [[ $REUSE == 1 || -f $ROOT_STATE/created ]]; then echo "$TARGET_USERNAME:x:$TARGET_UID:$TARGET_GID::$TARGET_HOME:$TARGET_SHELL"; fi ;;
    esac
    return 0
}}
groupadd() {{ event groupadd "$@"; }}
useradd() {{ event useradd "$@"; touch "$ROOT_STATE/created"; }}
usermod() {{ event usermod "$@"; }}
chmod() {{ event chmod "$@"; }}
stat() {{ echo "$TARGET_UID:$TARGET_GID"; }}
python3() {{ cat {str(expected)!r}; }}
visudo() {{ event visudo "$@"; }}
install() {{ event install "$@"; }}
configure_operator
'''
            result = shell(script)
            events = (root / 'events').read_text() if (root / 'events').exists() else ''
            return result, events

    def test_actual_openbox_path_expansion_resolves_all_shortcuts_for_each_home(self):
        library = find_library('obt')
        if library is None:
            self.skipTest('native Openbox libobt unavailable')
        commands = [node.text for node in ET.parse(ROOT / 'desired/host/zenbook/openbox/rc.xml').iter()
                    if node.tag.endswith('command') and node.text and '~/' in node.text]
        self.assertGreater(len(commands), 20)
        script = '''import ctypes,json,sys
lib=ctypes.CDLL(sys.argv[1]); lib.obt_paths_expand_tilde.argtypes=[ctypes.c_char_p]; lib.obt_paths_expand_tilde.restype=ctypes.c_void_p
glib=ctypes.CDLL('libglib-2.0.so.0'); glib.g_free.argtypes=[ctypes.c_void_p]
result=[]
for command in json.load(sys.stdin):
 p=lib.obt_paths_expand_tilde(command.encode()); result.append(ctypes.string_at(p).decode()); glib.g_free(p)
print(json.dumps(result))
'''
        for profile in (DEFAULT, ALTERNATIVE):
            result = subprocess.run([sys.executable, '-c', script, library], input=json.dumps(commands),
                                    env={**os.environ, 'HOME': profile['home']}, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(json.loads(result.stdout), [command.replace('~/', profile['home'] + '/') for command in commands])

    def test_drive_source_uses_nss_home_and_rejects_disagreement_before_lock_or_copy(self):
        source = (ROOT / 'desired/host/zenbook/libexec/arch-drive-sync').read_text().split('exec 9>', 1)[0]
        for wrong in (False, True):
            with tempfile.TemporaryDirectory() as temporary:
                profile = Path(temporary) / 'operator.conf'
                profile.write_text(identity.conf(ALTERNATIVE))
                prelude = source.replace('profile=/etc/arch-blueprint/operator.conf', 'profile=' + shlex.quote(str(profile)))
                home = '/home/wrong' if wrong else ALTERNATIVE['home']
                result = shell(f'''getent() {{ echo 'frank:x:2401:2402::{home}:/bin/bash'; }}
{prelude}
printf '%s\\n' "$target_home"
''')
                self.assertEqual(result.returncode, 2 if wrong else 0, result.stderr)
                if not wrong:
                    self.assertEqual(result.stdout.strip(), ALTERNATIVE['home'])


if __name__ == '__main__':
    unittest.main()
