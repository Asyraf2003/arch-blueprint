"""Dummy private inputs, real Git snapshots, fault injection; no host accounts/disks."""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]


def module(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts/installer' / (name + '.py'))
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


identity = module('identity')
with patch.dict(sys.modules, {'identity': identity}):
    bootstrap = module('bootstrap')


class Bootstrap(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='native-bootstrap-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.private = self.root / 'private with spaces'
        self.private.mkdir()
        self.git(self.private, 'init', '-q')
        self.git(self.private, 'remote', 'add', 'origin', bootstrap.PRIVATE_URL)
        (self.private / 'README.md').write_text('Only operator guide fixture')
        (self.private / '.gitignore').write_text('checkouts/\n')
        self.revision = self.git(ROOT, 'rev-parse', 'HEAD')
        (self.private / 'recovery-map.json').write_text(json.dumps({
            'schema': 1, 'installer': {'revision': self.revision, 'connected': True, 'entrypoint': 'install'}}))
        self.config = self.private / 'inputs/credentials.json'
        self.config.parent.mkdir()
        self.data = {'schema': 1, 'identity': {
            'username': 'frank', 'hostname': 'frank-box', 'uid': '2401', 'gid': '2402',
            'home': '/home/workspaces/frank', 'root_password': 'dummy:root value',
            'user_password': 'dummy user value', 'guest_password': 'dummy guest value',
            'luks_passphrase': 'dummy LUKS value'}}
        self.save()
        self.git(self.private, 'add', '.')
        self.git(self.private, '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.test',
                 '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Dummy private snapshot')

    @staticmethod
    def git(path, *args):
        return subprocess.run(['git', '-C', str(path), *args], capture_output=True,
                              check=True, text=True).stdout.strip()

    def save(self):
        self.config.write_text(json.dumps(self.data))

    def test_private_snapshot_uses_native_git_and_carries_local_input_edits(self):
        self.data['identity']['user_password'] = 'dummy changed locally'
        self.save()
        (self.private / 'inputs/vault').mkdir()
        (self.private / 'inputs/vault/identity.txt').write_text('DUMMY-IDENTITY-NOT-A-REAL-KEY')
        cache = self.private / 'checkouts/unrelated'
        cache.mkdir(parents=True)
        (cache / 'do-not-copy').touch()
        target = self.root / 'target'
        path = bootstrap.stage(target, self.private)
        self.assertTrue((path / '.git').is_dir())
        self.assertEqual(bootstrap.input_files(path), bootstrap.input_files(self.private))
        self.assertFalse((path / 'checkouts').exists())
        self.assertEqual(self.git(path, 'remote', 'get-url', 'origin'), bootstrap.PRIVATE_URL)
        self.assertEqual(path.stat().st_mode & 0o777, 0o700)
        self.assertEqual((path / 'inputs/credentials.json').stat().st_mode & 0o777, 0o600)
        self.assertNotIn('credential.helper', (path / '.git/config').read_text())

    def test_cold_resume_preserves_original_input_when_new_clone_changes(self):
        target = self.root / 'target'
        path = bootstrap.stage(target, self.private)
        original = (path / 'inputs/credentials.json').read_bytes()
        self.data['identity']['user_password'] = 'different future input'
        self.save()
        self.assertEqual(bootstrap.stage(target, self.private), path)
        self.assertEqual((path / 'inputs/credentials.json').read_bytes(), original)

    def test_existing_handoff_conflict_is_preserved(self):
        path = bootstrap.snapshot(self.private, self.root / 'handoff')
        self.data['identity']['root_password'] = 'new dummy input'
        self.save()
        with self.assertRaises(ValueError):
            bootstrap.snapshot(self.private, path)
        self.assertNotEqual((path / 'inputs/credentials.json').read_bytes(), self.config.read_bytes())

    def test_handoff_public_runtime_modes_survive_private_umask(self):
        source = self.root / 'runtime-source'
        source.mkdir()
        self.git(source, 'init', '-q')
        script = source / 'script'
        script.write_text('#!/bin/sh\nexit 0\n')
        script.chmod(0o755)
        (source / 'README').write_text('public runtime fixture\n')
        self.git(source, 'add', '.')
        self.git(source, '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.test',
                 '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Runtime fixture')
        profile, _ = bootstrap.inputs(self.private)
        self.private.chmod(0o700)
        self.config.chmod(0o600)
        previous = os.umask(0o077)
        try:
            with patch.object(identity, 'load', return_value=profile), \
                 patch.object(bootstrap, 'snapshot', return_value=self.private), \
                 patch.object(sys, 'path', [str(ROOT / 'scripts/installer'), *sys.path]), \
                 patch.object(bootstrap.os, 'chown'):
                bootstrap.handoff(self.private, repo=source)
            # Inspect the mask without leaving a process-global test side effect.
            self.assertEqual(os.umask(0o077), 0o077)
        finally:
            os.umask(previous)
        cached = self.private / 'checkouts/arch-blueprint' / self.git(source, 'rev-parse', 'HEAD')
        self.assertEqual((cached / 'script').stat().st_mode & 0o777, 0o755)
        self.assertEqual((cached / 'README').stat().st_mode & 0o777, 0o644)
        self.assertEqual(self.private.stat().st_mode & 0o777, 0o700)
        self.assertEqual(self.config.stat().st_mode & 0o777, 0o600)
        self.assertFalse((cached / 'inputs').exists())
        self.assertEqual(self.git(cached, 'status', '--porcelain'), '')

    def test_wrong_source_pin_refuses_before_copy(self):
        mapping = self.private / 'recovery-map.json'
        data = json.loads(mapping.read_text())
        data['installer']['revision'] = '0' * 40
        mapping.write_text(json.dumps(data))
        target = self.root / 'target'
        with self.assertRaises(ValueError):
            bootstrap.stage(target, self.private)
        self.assertFalse(target.exists())

    def test_bootstrap_code_edits_are_rejected_but_input_edits_are_allowed(self):
        (self.private / 'README.md').write_text('Unreviewed guide')
        with self.assertRaises(ValueError):
            bootstrap.validate(self.private)

    def test_symlink_input_cannot_escape_snapshot(self):
        (self.private / 'inputs/escape').symlink_to('/etc/passwd')
        with self.assertRaises(ValueError):
            bootstrap.stage(self.root / 'target', self.private)

    def test_missing_guest_and_line_breaks_reject_before_any_provider(self):
        for key, value in [('guest_password', ''), ('root_password', 'dummy\nsecond line'),
                           ('luks_passphrase', 'dummy\x00')]:
            with self.subTest(key=key), patch.object(bootstrap, 'native', side_effect=AssertionError('provider')):
                previous = self.data['identity'][key]
                self.data['identity'][key] = value
                self.save()
                with self.assertRaises(ValueError):
                    bootstrap.luks(self.private, 'format', '/dev/dummy')
                self.data['identity'][key] = previous

    def test_native_luks_protocol_is_stdin_exact_bytes_without_trailing_newline(self):
        with patch.object(bootstrap, 'native', return_value=b'') as native:
            bootstrap.luks(self.private, 'format', '/dev/dummy')
            bootstrap.luks(self.private, 'open', '/dev/dummy')
        for call in native.call_args_list:
            argv = call.args[0]
            self.assertNotIn('dummy LUKS value', repr(argv))
            self.assertEqual(call.kwargs['input'], b'dummy LUKS value')
            self.assertIn('--key-file', argv)
        self.assertEqual(native.call_args_list[0].args[0][1], 'luksFormat')
        self.assertEqual(native.call_args_list[1].args[0][1], 'open')

    def test_native_password_failure_continues_other_accounts_and_resume_reuses_p_state(self):
        profile, _ = bootstrap.inputs(self.private)
        state = {'root': b'L', 'frank': b'L', 'guest': b'P'}
        changed = []
        def provider(argv, **kwargs):
            if argv[:2] == ['passwd', '-S']:
                return argv[2].encode() + b' ' + state[argv[2]] + b' date\n'
            self.assertEqual(argv, ['chpasswd'])
            user, value = kwargs['input'].decode().rstrip('\n').split(':', 1)
            changed.append(user)
            self.assertEqual(value, self.data['identity']['root_password' if user == 'root' else 'user_password'])
            if user == 'root':
                raise ValueError('dummy provider refusal')
            state[user] = b'P'
            return b''
        output = io.StringIO()
        with patch.object(identity, 'load', return_value=profile), patch.object(bootstrap, 'native', side_effect=provider), contextlib.redirect_stdout(output):
            with self.assertRaises(ValueError):
                bootstrap.passwords(self.private)
        self.assertEqual(changed, ['root', 'frank'])
        self.assertIn('guest STATUS=PASS', output.getvalue())
        self.assertNotIn('dummy', output.getvalue())

    def test_tpm_native_key_file_is_memfd_with_exact_input_and_closes(self):
        seen = []
        def provider(argv, **kwargs):
            fd = kwargs['pass_fds'][0]
            self.assertEqual(os.read(fd, 1000), b'dummy LUKS value')
            self.assertIn('--unlock-key-file=/proc/self/fd/' + str(fd), argv)
            self.assertNotIn('sudo', argv)
            seen.append(fd)
            raise ValueError('dummy failure')
        with patch.object(bootstrap, 'native', side_effect=provider):
            with self.assertRaises(ValueError):
                bootstrap.enroll(self.private, '/dev/dummy')
        with self.assertRaises(OSError):
            os.fstat(seen[0])

    def test_provider_diagnostics_do_not_escape_cli(self):
        output = io.StringIO()
        with patch.object(bootstrap.subprocess, 'run', return_value=subprocess.CompletedProcess([], 1, b'dummy PASSWORD', b'dummy PASSWORD')), contextlib.redirect_stderr(output):
            code = bootstrap.main(['format', str(self.private), '/dev/dummy'])
        self.assertEqual(code, 2)
        self.assertNotIn('PASSWORD', output.getvalue())


class FoundationFailures(unittest.TestCase):
    def test_package_preflight_uses_empty_target_database_and_preserves_failure(self):
        for status in (0, 65):
            with self.subTest(status=status), tempfile.TemporaryDirectory() as folder:
                body = f'''set -Eeuo pipefail
REPO={str(ROOT)!r}
source "$REPO/scripts/installer/common.sh"
source "$REPO/scripts/installer/iso.sh"
ISO_RUNTIME={folder!r}
fail() {{ echo "$*" >&2; exit 41; }}
pacman() {{
    [[ $1 == -Sp && $2 == --dbpath && $3 == "$ISO_RUNTIME"/* ]] || return 92
    [[ -d $3/local && -z $(ls -A "$3/local") && -L $3/sync ]] || return 93
    [[ $(readlink "$3/sync") == /var/lib/pacman/sync ]] || return 94
    echo NATIVE_FRESH_DB_CALLED
    return {status}
}}
resolve_packages
'''
                result = subprocess.run(['bash', '-c', body], text=True, capture_output=True)
                self.assertEqual(result.returncode, 41 if status else 0, result.stderr)
                self.assertEqual(list(Path(folder).iterdir()), [])
                if status:
                    self.assertIn('NATIVE_FRESH_DB_CALLED', result.stderr)

    def test_failed_boot_blocks_tpm_but_private_check_and_welcome_continue(self):
        with tempfile.TemporaryDirectory() as folder:
            body = f'''set -Eeuo pipefail
source {str(ROOT / 'scripts/installer/postboot.sh')!r}
source "$REPO/scripts/installer/foundation.sh"
STATE={folder!r}
ARCH_BLUEPRINT_FOUNDATION=1
foundation_boot() {{ echo boot >> "$STATE/calls"; false; echo INVALID >> "$STATE/calls"; }}
foundation_accounts() {{ echo accounts >> "$STATE/calls"; }}
foundation_private() {{ echo private >> "$STATE/calls"; }}
tpm_enroll() {{ echo INVALID >> "$STATE/calls"; }}
tpm_reboot_observed() {{ return 1; }}
foundation_resume
'''
            result = subprocess.run(['bash', '-c', body], text=True, capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual((Path(folder) / 'calls').read_text().splitlines(), ['boot', 'accounts', 'private'])
            journal = (Path(folder) / 'provisioning.tsv').read_text()
            self.assertIn('PROVISIONING_tpm_enroll\tBLOCKED', journal)
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)
            self.assertIn('FOUNDATION=PARTIAL', result.stdout)
            self.assertFalse((Path(folder) / 'provisioned.done').exists())

    def test_iso_failure_reports_failed_step_without_successful_boot(self):
        with tempfile.TemporaryDirectory() as folder:
            body = f'''set -Eeuo pipefail
REPO={str(ROOT)!r}
source "$REPO/scripts/installer/common.sh"
source "$REPO/scripts/installer/iso.sh"
ISO_RUNTIME={folder!r}
iso_start_summary
iso_complete PREFLIGHT
iso_complete STORAGE
ISO_CURRENT_STEP=PACKAGES
exit 57
'''
            result = subprocess.run(['bash', '-c', body], text=True, capture_output=True)
            self.assertEqual(result.returncode, 57)
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)
            self.assertIn('ISO_PACKAGES', result.stdout)
            self.assertIn('TARGET_BOOT', result.stdout)
            reports = list(Path(folder).glob('blueprint-report.*/installation-report.json'))
            report = json.loads(reports[0].read_text())
            checks = {c['name']: c['status'] for c in report['checks']}
            self.assertEqual(checks['ISO_PREFLIGHT'], 'PASS')
            self.assertEqual(checks['ISO_STORAGE'], 'PASS')
            self.assertEqual(checks['ISO_PACKAGES'], 'FAIL')

    def test_guest_policy_listing_requires_explicit_negative_even_with_zero_exit(self):
        for listing, status, expected in (
                ('User guest is not allowed to run sudo on frank-box.', 0, 0),
                ('User guest is not allowed to run sudo on frank-box.', 1, 0),
                ('User guest may run the following commands on frank-box: ALL', 0, 1),
                ('sudo: policy plugin unavailable', 1, 1)):
            with self.subTest(listing=listing):
                body = f'''set -Eeuo pipefail
source {str(ROOT / 'scripts/installer/postboot.sh')!r}
TARGET_HOSTNAME=frank-box
TARGET_HOME=/home/workspaces/frank
id() {{ case "$1" in -nG) echo guest ;; -u) echo 2402 ;; -g) echo 2403 ;; esac; }}
sudo() {{
    if [[ $1 == env ]]; then printf '%s\n' {listing!r}; return {status}; fi
    if [[ $1 == stat ]]; then echo 2402:2403:700; return 0; fi
    if [[ $1 == -u && $2 == guest ]]; then return 0; fi
    return 92
}}
guest_account_ok
'''
                result = subprocess.run(['bash', '-c', body], text=True, capture_output=True)
                self.assertEqual(result.returncode, expected, result.stderr)


if __name__ == '__main__':
    unittest.main()
