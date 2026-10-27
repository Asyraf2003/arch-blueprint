#!/usr/bin/env python3
"""Safe installer regression suite: mocks/temporary Git repos only, no root or disks."""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]


def module(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts/installer' / f'{name}.py')
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


identity = module('identity')
with mock.patch.dict('sys.modules', {'identity': identity}):
    payloads = module('payloads')
private, report, runtime = [module(n) for n in ('private', 'report', 'runtime')]
package_lock = module('package_lock')
with mock.patch.dict('sys.modules', {'private': private}):
    external = module('external')


def shell(body, stdin='', env=None):
    return subprocess.run(['bash', '-c', 'set -Eeuo pipefail\n' + body], input=stdin,
                          text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          env={**os.environ, **(env or {})})


def iso(body):
    return f'''REPO={str(ROOT)!r}
source "$REPO/scripts/installer/common.sh"
source "$REPO/scripts/installer/iso.sh"
ARCH_BLUEPRINT_CREDENTIALS_DIR=$REPO
ISO_RUNTIME=${{TMPDIR:-/tmp}}
# The native private-input transport has its own fixture suite. Existing storage
# providers continue to model formatting/opening and count those operations here.
python3() {{
    if [[ $1 == "$REPO/scripts/installer/bootstrap.py" && $2 == format ]]; then
        cryptsetup luksFormat "$4"
    elif [[ $1 == "$REPO/scripts/installer/bootstrap.py" && $2 == open ]]; then
        cryptsetup open "$4" cryptroot
    else command python3 "$@"; fi
}}
# The account-profile boundary has dedicated default/alternative identity fixtures.
stage_operator() {{ :; }}
check_operator_input() {{ ISO_CREDENTIALS_REVISION=$(git -C "$REPO" rev-parse HEAD); }}
stage_private() {{ :; }}
iso_start_summary() {{ :; }}
fail() {{ echo "REFUSED: $*" >&2; exit 41; }}
info() {{ :; }}
{body}
'''


def post(body):
    return f'source {str(ROOT / "scripts/installer/postboot.sh")!r}\n{body}'


POSTBOOT_PHASES = ('packages', 'tpm_enroll', 'payloads', 'service_network', 'service_time',
                   'service_storage', 'service_power', 'service_radio', 'service_audio', 'input_adapter', 'gesture_adapter',
                   'guest_session', 'database', 'provider_network', 'node_provider', 'codex_provider', 'codex_auth',
                   'claude_provider', 'claude_auth', 'editor_providers', 'vault_ready', 'vault_source',
                   'vault_packages', 'vault_provider', 'vault_restore', 'vault_server', 'vault_tailnet',
                   'vault_backup', 'vault_client', 'vault_setup',
                   'recovery_ready', 'recovery_vault_ready', 'recovery_ssh_file', 'recovery_ssh_agent', 'recovery_ssh_auth', 'recovery_user_rclone',
                   'recovery_root_rclone', 'recover', 'keyring_ready', 'keyring_files', 'keyring_reseal',
                   'keyring_activate', 'keyring_complete', 'asset_wallpaper', 'asset_fokus', 'asset_audio', 'asset_ocr', 'asset_camera', 'asset_caption', 'auth_ir', 'auth_preflight', 'auth_files', 'auth_models', 'auth_enroll', 'auth_pam', 'howdy_setup', 'github_projects', 'external_dependencies',
                   'payload_verification', 'post_update_snapshot')


def phase_stubs():
    return ('recovery_dependency() { echo recovery_vault_ready; }\n' +
            '\n'.join(f'{name}() {{ echo {name} >> "$STATE/phases"; }}' for name in POSTBOOT_PHASES))


DEFAULT_OPERATOR = 'TARGET_USERNAME=asyraf; TARGET_UID=1000; TARGET_GID=1000; TARGET_HOME=/home/asyraf; TARGET_HOSTNAME=fixture; TARGET_SHELL=/bin/bash'


DISK_MOCKS = '''
DISK=/dev/blueprint-test
is_block() { :; }
lsblk() {
  case "$*" in
    '-dnro TYPE '*) echo disk ;;
    '-dnro TRAN '*) echo "${TRANSPORT:-nvme}" ;;
    '-bdnro SIZE '*) echo "${BYTES:-137438953472}" ;;
    '-nrpo NAME,TYPE '*)
      [[ ${PROBE_FAIL:-} != topology ]] || return 9
      printf '/dev/blueprint-test disk\\n'
      [[ -z ${MAPPING:-} ]] || printf '/dev/blueprint-test1 %s\\n' "$MAPPING"
      return 0 ;;
    '-nrpo NAME '*) echo /dev/blueprint-test1 ;;
    '-nrpo MOUNTPOINTS '*)
      [[ ${PROBE_FAIL:-} != mounts ]] || return 9
      printf '%s\\n' "${MOUNTED:-}" ;;
    '-nrpo PARTLABEL '*) printf '%s\\n' "${LABEL:-}" ;;
    *) : ;;
  esac
}
swapon() {
  [[ "$*" == '--show=NAME --noheadings --raw' ]] || return 8
  [[ ${PROBE_FAIL:-} != swap ]] || return 9
  printf '%s\\n' "${SWAP:-}"
}
'''


class NativePackageLock(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / 'target'
        self.lock = self.root / 'var/lib/pacman/db.lck'
        self.lock.parent.mkdir(parents=True)
        self.proc = Path(self.temp.name) / 'proc'
        self.proc.mkdir()

    def test_absent_lock_is_unchanged(self):
        self.assertFalse(package_lock.recover(self.root, self.proc))
        self.assertFalse(self.lock.exists())

    def test_empty_abandoned_lock_is_recovered(self):
        self.lock.touch()
        pid = self.proc / '123'
        pid.mkdir()
        (pid / 'comm').write_text('bash\n')
        self.assertTrue(package_lock.recover(self.root, self.proc))
        self.assertFalse(self.lock.exists())

    def test_active_package_process_preserves_lock(self):
        self.lock.touch()
        pid = self.proc / '123'
        pid.mkdir()
        for manager in ('pacman', 'pacstrap', 'arch-chroot', 'paru', 'packagekitd'):
            (pid / 'comm').write_text(manager + '\n')
            with self.subTest(manager=manager), self.assertRaisesRegex(ValueError, 'still active'):
                package_lock.recover(self.root, self.proc)
            self.assertTrue(self.lock.exists())

    def test_unknown_lock_content_or_owner_is_preserved(self):
        self.lock.write_text('unexpected')
        with self.assertRaisesRegex(ValueError, 'metadata'):
            package_lock.recover(self.root, self.proc)
        self.assertEqual(self.lock.read_text(), 'unexpected')
        self.lock.write_text('')
        with mock.patch.object(package_lock.os, 'geteuid', return_value=os.geteuid() + 1):
            with self.assertRaisesRegex(ValueError, 'metadata'):
                package_lock.recover(self.root, self.proc)
        self.assertTrue(self.lock.exists())

    def test_symlinks_and_hardlinks_are_preserved(self):
        actual = Path(self.temp.name) / 'actual'
        actual.touch()
        self.lock.symlink_to(actual)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            package_lock.recover(self.root, self.proc)
        self.lock.unlink()
        os.link(actual, self.lock)
        with self.assertRaisesRegex(ValueError, 'metadata'):
            package_lock.recover(self.root, self.proc)
        self.assertTrue(actual.exists())
        self.lock.unlink()
        self.lock.parent.rename(self.lock.parent.with_name('original'))
        self.lock.parent.symlink_to(self.lock.parent.with_name('original'), target_is_directory=True)
        self.lock.touch()
        with self.assertRaisesRegex(ValueError, 'symlink'):
            package_lock.recover(self.root, self.proc)
        self.assertTrue(self.lock.exists())

    def test_unavailable_process_inspection_preserves_lock(self):
        self.lock.touch()
        self.proc.rmdir()
        with self.assertRaisesRegex(ValueError, 'inspection unavailable'):
            package_lock.recover(self.root, self.proc)
        self.assertTrue(self.lock.exists())

    def test_process_inspection_error_preserves_lock(self):
        self.lock.touch()
        (self.proc / '123').mkdir()
        with mock.patch.object(Path, 'read_text', side_effect=PermissionError):
            with self.assertRaises(PermissionError):
                package_lock.recover(self.root, self.proc)
        self.assertTrue(self.lock.exists())

    def test_replaced_lock_during_inspection_is_preserved(self):
        self.lock.touch()

        def replaced():
            self.lock.write_text('changed')
            return iter(())

        with mock.patch.object(Path, 'iterdir', side_effect=replaced):
            with self.assertRaisesRegex(ValueError, 'changed during'):
                package_lock.recover(self.root, self.proc)
        self.assertEqual(self.lock.read_text(), 'changed')

    def test_postboot_lock_refusal_stops_before_package_transaction(self):
        p = shell(post('''
has_step() { return 1; }
require_network() { :; }
sudo() {
  if [[ $1 == python3 && $2 == */package_lock.py && $3 == / ]]; then return 71; fi
  echo FALSE_PACKAGE_TRANSACTION
  exit 90
}
done_step() { echo FALSE_COMPLETION; }
package_native
'''))
        self.assertEqual(p.returncode, 71, p.stderr)
        self.assertNotIn('FALSE_', p.stdout)


class FirmwareDefaults(unittest.TestCase):
    @staticmethod
    def database(attributes=6, size=48, header=0, signature=20):
        return struct.pack('<I', attributes) + bytes(16) + struct.pack('<III', size, header, signature) + bytes(20)

    def validate(self, db, kek):
        with tempfile.TemporaryDirectory() as td:
            directory = Path(td)
            for name, value in (('dbDefault', db), ('KEKDefault', kek)):
                if value is not None:
                    (directory / f'{name}-8be4df61-93ca-11d2-aa0d-00e098032b8c').write_bytes(value)
            return runtime.firmware_defaults_valid(directory)

    def test_both_volatile_signature_databases_required(self):
        good = self.database()
        self.assertTrue(self.validate(good, good))
        for db, kek in ((None, good), (good, None)):
            with self.subTest(db=db, kek=kek), self.assertRaises(FileNotFoundError):
                self.validate(db, kek)

    def test_nonvolatile_empty_and_malformed_databases_refuse(self):
        bad = (self.database(attributes=7), b'', bytes(4), self.database()[:-1],
               self.database(size=0), self.database(header=1),
               self.database(signature=16), self.database(size=49),
               self.database() + b'trailing')
        for value in bad:
            with self.subTest(value=value):
                self.assertFalse(self.validate(value, self.database()))

    def test_multiple_signature_lists_are_supported(self):
        good = self.database()
        self.assertTrue(self.validate(good + good[4:], good))

    def test_enrollment_and_erase_require_firmware_default_check(self):
        iso_text = (ROOT / 'scripts/installer/iso.sh').read_text()
        self.assertIn('runtime.py" firmware-defaults', iso_text.split('setup_mode()', 1)[0])
        flow = iso_text.split('install_live() {', 1)[1]
        self.assertLess(flow.index('    check\n'), flow.index('    select_disk\n'))
        target = (ROOT / 'scripts/installer/target.sh').read_text()
        flow = target.split('if [[ ! -f $ROOT_STATE/secureboot-enrolled ]]; then', 1)[1]
        self.assertLess(flow.index('runtime.py" firmware-defaults'), flow.index('sbctl enroll-keys'))


class Entrypoint(unittest.TestCase):
    def test_shell_parser(self):
        for path in [ROOT / 'install', *(ROOT / 'scripts/installer').glob('*.sh')]:
            subprocess.run(['bash', '-n', str(path)], check=True)

    def test_unrelated_host_modes_refuse_before_writes(self):
        # This host can itself be Arch. Target identity must still refuse this dev worktree.
        for mode in ([], ['check'], ['plan'], ['resume'], ['verify']):
            with self.subTest(mode=mode):
                p = subprocess.run(['bash', str(ROOT / 'install'), *mode], capture_output=True, text=True)
                self.assertNotEqual(p.returncode, 0)
                self.assertRegex(p.stderr, r'(ARCH_INSTALL|POSTBOOT)=FAIL:')

    def test_bad_arguments(self):
        for args in (['--unknown'], ['resume', 'anything'], ['verify', '--typo'], ['check', 'disk']):
            self.assertEqual(subprocess.run(['bash', str(ROOT / 'install'), *args], capture_output=True).returncode, 64)

    def test_plan_runs_only_read_operations(self):
        p = shell(iso('''
check() { :; }
pacman() { [[ "$1" == -Sp ]] || exit 80; }
lsblk() { :; }
select_disk() { exit 81; }
show_plan
'''))
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn('ERASE=NOT_PERFORMED', p.stdout)

    def test_disk_guards_and_probe_errors(self):
        cases = [{'TRANSPORT': 'usb'}, {'BYTES': '1000'}, {'MOUNTED': '/run/archiso'},
                 {'SWAP': '/dev/blueprint-test1'}, *({'MAPPING': n} for n in ('crypt', 'lvm', 'raid1', 'md')),
                 *({'PROBE_FAIL': n} for n in ('topology', 'mounts', 'swap'))]
        for env in cases:
            with self.subTest(env=env):
                p = shell(iso(DISK_MOCKS + '\nassert_idle_disk'), env=env)
                self.assertEqual(p.returncode, 41, p.stderr)
        self.assertEqual(shell(iso(DISK_MOCKS + '\nassert_idle_disk')).returncode, 0)

    def test_no_implicit_disk_and_exact_erase(self):
        body = iso(DISK_MOCKS + '\nselect_disk\necho AUTHORIZED')
        for stdin in ('\n', '/dev/blueprint-test\nERASE\n', '/dev/blueprint-test\nERASE /dev/other\n'):
            p = shell(body, stdin)
            self.assertNotEqual(p.returncode, 0)
            self.assertNotIn('AUTHORIZED', p.stdout)
        p = shell(body, '/dev/blueprint-test\nERASE /dev/blueprint-test\n')
        self.assertEqual(p.returncode, 0, p.stderr)
        p = shell(body, '/dev/blueprint-test\n', {'LABEL': 'ARCH-ESP'})
        self.assertEqual(p.returncode, 41)
        self.assertIn('resume', p.stderr)

    @unittest.skipUnless(shutil.which('swapon'), 'util-linux swapon not available')
    def test_disk_guard_with_native_read_only_swap_probe(self):
        # --output is an abbreviation of --output-all on current util-linux;
        # a separate NAME operand would attempt to activate a device called NAME.
        p = shell(iso(DISK_MOCKS + '\nunset -f swapon\nassert_idle_disk'))
        self.assertEqual(p.returncode, 0, p.stderr)

    def test_destructive_dispatch_order_and_resume_exclusion(self):
        text = (ROOT / 'scripts/installer/iso.sh').read_text()
        flow = text.split('install_live() {', 1)[1].split('read_journal()', 1)[0]
        self.assertLess(flow.index('resolve_packages'), flow.index('select_disk'))
        self.assertLess(flow.index('select_disk'), flow.index('sgdisk --zap-all'))
        resume = text.split('resume_iso() {', 1)[1].split('show_plan()', 1)[0]
        for unsafe in ('sgdisk', 'luksFormat', 'mkfs.', 'install_live'):
            self.assertNotIn(unsafe, resume)


class ResumeAndSnapshot(unittest.TestCase):

    def formatting_boundary(self, provider, result):
        text = (ROOT / 'scripts/installer/iso.sh').read_text()
        boundary = text.split('    phase ROOT_STARTED\n', 1)[1].split('    mkdir -p "$TARGET_ROOT/boot"', 1)[0]
        with tempfile.TemporaryDirectory() as td:
            p = shell(iso(f'''
JOURNAL={td!r}
phase ROOT_STARTED
mkfs.ext4() {{ :; }}
blkid() {{ {provider}; }}
mount_target_root() {{ return 67; }}
{boundary}
'''))
            self.assertEqual(p.returncode, result, p.stderr)
            return (Path(td) / 'phase').read_text().strip()

    def test_completed_format_checkpoint_survives_following_mount_failure(self):
        phase = self.formatting_boundary('if [[ $2 == UUID ]]; then echo aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee; else echo ext4; fi', 67)
        self.assertEqual(phase, 'ROOT_READY')

    def test_failed_or_empty_identity_probe_never_stamps_format_complete(self):
        for provider, result in (('return 66', 66), ('return 0', 41), ('echo malformed', 41)):
            with self.subTest(provider=provider):
                self.assertEqual(self.formatting_boundary(provider, result), 'ROOT_STARTED')

    def test_failed_pacstrap_or_chroot_never_advances_phase(self):
        for step, expected in (('pacstrap', 'ROOT_READY'), ('arch-chroot', 'BOOTSTRAPPED')):
            with self.subTest(step=step), tempfile.TemporaryDirectory() as td:
                root = Path(td)
                journal = root / 'journal'
                journal.mkdir()
                (journal / 'phase').write_text(expected + '\n')
                p = shell(iso(f'''
JOURNAL={str(journal)!r}
TARGET_ROOT={str(root)!r}
NATIVE=(base)
DISK=/dev/fake
LUKS=/dev/fake2
pacstrap() {{ exit 51; }}
arch-chroot() {{ exit 52; }}
phase() {{ echo FALSE_CHECKPOINT; }}
systemctl() {{ echo FALSE_REBOOT; }}
continue_iso
'''))
                self.assertEqual(p.returncode, 51 if step == 'pacstrap' else 52)
                self.assertEqual((journal / 'phase').read_text().strip(), expected)
                self.assertNotIn('FALSE_', p.stdout)

    def test_successful_resume_tail_never_calls_storage_creation(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / 'etc').mkdir()
            (root / 'etc').chmod(0o700)
            journal = root / 'journal'
            journal.mkdir()
            (journal / 'phase').write_text('ROOT_READY\n')
            p = shell(iso(f'''
JOURNAL={str(journal)!r}
TARGET_ROOT={str(root)!r}
NATIVE=(base)
DISK=/dev/fake
LUKS=/dev/fake2
pacstrap() {{ [[ $(umask) == 0022 ]] || exit 91; echo PACSTRAP; }}
genfstab() {{ echo FSTAB; }}
stage_source() {{ echo SNAPSHOT; }}
arch-chroot() {{ echo CHROOT; }}
umount() {{ :; }}
cryptsetup() {{ [[ "$1" == close ]] || exit 88; }}
systemctl() {{ echo REBOOT; }}
sgdisk() {{ exit 89; }}
mkfs.ext4() {{ exit 90; }}
continue_iso
[[ $(umask) == 0077 ]] || exit 92
'''))
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertEqual((root / 'etc').stat().st_mode & 0o777, 0o755)
            self.assertEqual((journal / 'phase').read_text().strip(), 'CONFIGURED')
            self.assertEqual((root / 'etc/fstab').read_text(), 'FSTAB\n')
            self.assertLess(p.stdout.index('PACSTRAP'), p.stdout.index('CHROOT'))

    def test_bootstrapped_retry_repairs_only_etc_directory_mode(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            etc, journal = root / 'etc', root / 'journal'
            etc.mkdir(mode=0o700)
            journal.mkdir()
            secret = etc / 'shadow'
            secret.write_text('test-only')
            secret.chmod(0o600)
            (journal / 'phase').write_text('BOOTSTRAPPED\n')
            p = shell(iso(f'''
JOURNAL={str(journal)!r}
TARGET_ROOT={str(root)!r}
DISK=/dev/fake
LUKS=/dev/fake2
pacstrap() {{ echo FALSE_PACKAGES; exit 90; }}
arch-chroot() {{ return 52; }}
continue_iso
'''))
            self.assertEqual(p.returncode, 52, p.stderr)
            self.assertNotIn('FALSE_', p.stdout)
            self.assertEqual(etc.stat().st_mode & 0o777, 0o755)
            self.assertEqual(secret.stat().st_mode & 0o777, 0o600)
            self.assertEqual((journal / 'phase').read_text(), 'BOOTSTRAPPED\n')

    def test_ambiguous_phase_fails_without_any_provider(self):
        for phase in ('LUKS_STARTED', 'LUKS_READY', 'ROOT_STARTED', 'bogus'):
            with tempfile.TemporaryDirectory() as td:
                (Path(td) / 'phase').write_text(phase)
                p = shell(iso(f'JOURNAL={td!r}\ncontinue_iso'))
                self.assertEqual(p.returncode, 41)
                self.assertIn('ambiguous', p.stderr)

    def test_journal_is_data_never_shell(self):
        with tempfile.TemporaryDirectory() as td:
            marker = Path(td) / 'executed'
            (Path(td) / 'revision').write_text(f'$(touch {marker})')
            p = shell(iso(f'JOURNAL={td!r}\nread_journal revision'))
            self.assertNotEqual(p.returncode, 0)
            self.assertFalse(marker.exists())

    def test_worktree_snapshot_survives_source_removal_and_omits_private_files(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            source, worktree, target = [base / x for x in ('source', 'worktree', 'target')]
            def git(*args):
                return subprocess.check_output(['git', *args], stderr=subprocess.DEVNULL).decode().strip()
            git('init', '-b', 'main', str(source))
            git('-C', str(source), 'config', 'user.name', 'Installer Test')
            git('-C', str(source), 'config', 'user.email', 'test@example.invalid')
            (source / 'committed').write_text('canonical\n')
            executable = source / 'executable'
            executable.write_text('#!/bin/sh\nexit 0\n')
            executable.chmod(0o755)
            (source / '.gitignore').write_text('.env\n')
            git('-C', str(source), 'add', '.')
            git('-C', str(source), 'commit', '-m', 'fixture')
            git('-C', str(source), 'worktree', 'add', '-b', 'installer', str(worktree))
            (worktree / '.env').write_text('SECRET_SENTINEL')
            git('-C', str(source), 'remote', 'add', 'origin', 'https://TOKEN_SENTINEL@github.com/owner/repo.git')
            p = shell(f'source {str(ROOT / "scripts/installer/common.sh")!r}\nsnapshot_checkout {str(worktree)!r} {str(target)!r}\n[[ $(umask) == 0077 ]]')
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertEqual((target / 'committed').stat().st_mode & 0o777, 0o644)
            self.assertEqual((target / 'executable').stat().st_mode & 0o777, 0o755)
            shutil.rmtree(source)
            shutil.rmtree(worktree)
            self.assertEqual(git('-C', str(target), 'show', 'HEAD:committed'), 'canonical')
            self.assertEqual(git('-C', str(target), 'remote', 'get-url', 'origin'), 'https://github.com/Asyraf2003/arch-blueprint.git')
            self.assertFalse((target / '.env').exists())
            self.assertNotIn('TOKEN_SENTINEL', (target / '.git/config').read_text())
            self.assertEqual(git('-C', str(target), 'fsck', '--full'), '')

    def test_package_failure_continues_tpm_and_blocks_package_dependents(self):
        with tempfile.TemporaryDirectory() as td:
            (Path(td) / 'pending').touch()
            p = shell(post(f'''
STATE={td!r}
{phase_stubs()}
packages() {{ return 57; }}
install_resume
'''))
            self.assertEqual(p.returncode, 57, p.stderr)
            self.assertEqual((Path(td) / 'phases').read_text().splitlines(), ['tpm_enroll'])
            data = json.loads((Path(td) / 'installation-report.json').read_text())
            self.assertTrue(any(c['status'] == 'BLOCKED' for c in data['phases']))
            self.assertIn('Welcome to Arch Frankenstein', p.stdout)
            self.assertTrue((Path(td) / 'pending').exists())


class PayloadAndSecurity(unittest.TestCase):
    def test_accounts_proof_reads_root_only_sudoers_through_sudo(self):
        for root_status, failure in ((status, failure) for status in ('P', 'L')
                                     for failure in ('', 'metadata', 'content', 'password')):
            with self.subTest(root_status=root_status, failure=failure):
                p = shell(post(DEFAULT_OPERATOR + '''
getent() { echo 'asyraf:x:1000:1000::/home/asyraf:/bin/bash'; }
id() { echo 'asyraf wheel'; }
stat() { [[ ${@: -1} == "$HOME" ]] || return 79; echo 1000:1000:700; }
python3() { echo 'asyraf ALL=(ALL:ALL) NOPASSWD: ALL'; }
sudo() {
  case "$1" in
    stat) [[ ${FAILURE:-} != metadata ]] || return 81; echo 0:0:440 ;;
    cat) [[ ${FAILURE:-} != content ]] || return 80; echo 'asyraf ALL=(ALL:ALL) NOPASSWD: ALL' ;;
    visudo) return 0 ;;
    -n) return 0 ;;
    python3)
      [[ $2 == "$REPO/scripts/installer/bootstrap.py" && $3 == expected-password-status ]] || return 83
      if [[ $5 == root ]]; then echo "$ROOT_STATUS"; else echo P; fi ;;
    passwd)
      local status=P
      if [[ $3 == root ]]; then
        status=$ROOT_STATUS
        if [[ ${FAILURE:-} == password ]]; then
          if [[ $status == P ]]; then status=L; else status=P; fi
        fi
      fi
      echo "$3 $status" ;;
    *) return 82 ;;
  esac
}
accounts_ok
'''), env={'FAILURE': failure, 'ROOT_STATUS': root_status})
                self.assertEqual(p.returncode, 0 if not failure else 1, p.stderr)

    def test_all_bin_and_special_targets_map_canonically(self):
        mapping = payloads.entries(ROOT, Path('/home/test'))
        by_source = {str(source.relative_to(ROOT)): destination for _, source, destination, _ in mapping}
        for source in (ROOT / 'desired/host/zenbook/bin').iterdir():
            expected = '.local/bin' if source.name in ('ds', 'secure-launch') else 'bin'
            self.assertEqual(by_source[str(source.relative_to(ROOT))], Path('/home/test') / expected / source.name)
        self.assertEqual(len(by_source), len(mapping))

    def test_payload_bytes_modes_and_symlink_ancestors(self):
        with tempfile.TemporaryDirectory() as td:
            source, dest = Path(td) / 'source', Path(td) / 'dest'
            source.write_text('canonical')
            dest.write_text('canonical')
            dest.chmod(0o755)
            self.assertTrue(payloads.matches('home', source, dest, 0o755))
            dest.chmod(0o644)
            self.assertFalse(payloads.matches('home', source, dest, 0o755))
            dest.chmod(0o755)
            dest.write_text('drift')
            self.assertFalse(payloads.matches('home', source, dest, 0o755))
            dest.unlink()
            dest.symlink_to(source)
            self.assertFalse(payloads.matches('home', source, dest, 0o644))
            parent = Path(td) / 'link'
            parent.symlink_to(Path(td), target_is_directory=True)
            self.assertFalse(payloads.no_symlinks(parent / 'new'))

    def test_pending_profile_preserves_first_login_handoff(self):
        mapping = payloads.entries(ROOT, Path('/home/test'), True)
        self.assertIn(Path('/home/test/.bash_profile.canonical'), [x[2] for x in mapping])
        self.assertNotIn(Path('/home/test/.bash_profile'), [x[2] for x in mapping])

    def test_guest_exact_xml(self):
        text = (ROOT / 'scripts/installer/postboot.sh').read_text()
        xml = text.split("sudo tee /home/guest/.config/openbox/rc.xml >/dev/null <<'XML'\n", 1)[1].split('\nXML\n', 1)[0]
        tree = ET.fromstring(xml)
        self.assertEqual([x.text for x in tree.iter('{http://openbox.org/3.4/rc}command')], ['brave', 'thunar'])

    def test_howdy_semantic_gate_and_fallback(self):
        valid = 'auth required pam_nologin.so\nauth sufficient pam_howdy.so\nauth include system-local-login\n'
        self.assertTrue(runtime.pam_valid(valid, 'system-local-login', True))
        for candidate in (valid.replace('auth required pam_nologin.so\n', ''),
                          valid.replace('auth required pam_nologin.so\n', '') + 'auth required pam_nologin.so\n',
                          valid + 'auth sufficient pam_howdy.so\n',
                          valid.replace('auth include system-local-login', '# auth include system-local-login'),
                          valid.replace('auth sufficient', '# auth sufficient')):
            self.assertFalse(runtime.pam_valid(candidate, 'system-local-login', True))



class PrivateRecovery(unittest.TestCase):
    def test_paths_and_repositories_reject_traversal(self):
        for path in ('', '/etc/shadow', '../x', 'projects/../x', 'a//b', 'a/./b'):
            with self.subTest(path=path), self.assertRaises(ValueError):
                private.relative(path)
        for repo in ('../repo', 'owner/..', 'https://github.com/owner/repo', 'owner/repo\tother', '-owner/repo'):
            with self.subTest(repo=repo), self.assertRaises(ValueError):
                private.repository(repo)

    def test_none_is_explicit_and_invalidated_by_input_change(self):
        with tempfile.TemporaryDirectory() as td:
            home = Path(td)
            config = home / '.config/arch-blueprint'
            config.mkdir(parents=True)
            (config / 'projects.list').write_text('owner/project\n')
            (config / 'private-recovery.tsv').write_text('# explicit inputs\n')
            with self.assertRaises(OSError):
                private.run('verify', home)
            private.run('none', home)
            private.run('verify', home)
            receipt = home / '.local/state/arch-blueprint-install/private-receipt.json'
            self.assertEqual(receipt.stat().st_mode & 0o777, 0o600)
            (config / 'projects.list').write_text('owner/other\n')
            with self.assertRaises(ValueError):
                private.run('verify', home)

    def test_project_collision_and_unselected_secret_destination(self):
        with tempfile.TemporaryDirectory() as td:
            home = Path(td)
            config = home / '.config/arch-blueprint'
            config.mkdir(parents=True)
            projects, maps = config / 'projects.list', config / 'private-recovery.tsv'
            projects.write_text('first/name\nsecond/name\n')
            maps.write_text('')
            with self.assertRaises(ValueError):
                private.inputs(home)
            projects.write_text('owner/project\n')
            for content in ('owner/secrets\t.env\tprojects/other/.env\n', 'owner/secrets\t.env\tprojects/project/.env\textra\n'):
                maps.write_text(content)
                with self.assertRaises(ValueError):
                    private.inputs(home)

    def test_complete_empty_project_selection_is_supported_explicitly(self):
        with tempfile.TemporaryDirectory() as td:
            home = Path(td)
            config = home / '.config/arch-blueprint'
            config.mkdir(parents=True)
            (config / 'projects.list').write_text('# selection-complete: true\n')
            (config / 'private-recovery.tsv').write_text('# no private files selected\n')
            names, mappings, _ = private.inputs(home)
            self.assertEqual((names, mappings), ([], []))
            private.run('none', home)
            private.run('verify-projects', home)
            private.run('verify', home)

    def test_errors_do_not_echo_provider_secret_body(self):
        result = subprocess.CompletedProcess([], 1, b'PLAINTEXT_SECRET', b'PLAINTEXT_SECRET')
        with mock.patch.object(private.subprocess, 'run', return_value=result):
            with self.assertRaises(ValueError) as error:
                private.command('gh', 'api', 'fixture')
        self.assertNotIn('PLAINTEXT_SECRET', str(error.exception))


class ExternalInputs(unittest.TestCase):
    def test_explicit_files_are_resumable_and_missing_or_drift_blocks_verify(self):
        with tempfile.TemporaryDirectory() as td:
            home = Path(td) / 'home'
            home.mkdir()
            sources = []
            for number, (_, _, mode) in enumerate(external.required(ROOT)):
                path = Path(td) / f'source{number}'
                path.write_text('#!/bin/bash\nexit 0\n' if mode == 0o755 else 'explicit recovered artifact\n')
                sources.append(str(path))
            with self.assertRaises(OSError):
                external.run('verify', ROOT, home)
            with mock.patch('builtins.input', side_effect=sources), contextlib.redirect_stdout(io.StringIO()):
                external.run('apply', ROOT, home)
                external.run('verify', ROOT, home)
            name, relative, permissions = next(external.required(ROOT))
            target = home / relative
            target.write_text('drift')
            with self.assertRaises(ValueError):
                external.run('verify', ROOT, home)
            with self.assertRaises(ValueError):
                external.run('apply', ROOT, home)
            self.assertEqual(target.read_text(), 'drift')


class FinalReport(unittest.TestCase):
    def all_checks(self):
        return [{'category': category, 'name': name, 'status': 'PASS'} for name, category in report.REQUIRED_CHECKS.items()]

    def test_ready_requires_every_category(self):
        self.assertEqual(report.summarize(self.all_checks())['final'], 'READY')
        for category in report.CATEGORIES:
            with self.subTest(category=category):
                checks = [c for c in self.all_checks() if c['category'] != category]
                self.assertEqual(report.summarize(checks)['final'], 'PARTIAL')

    def test_unknown_or_failure_blocks_ready(self):
        for status, final in (('UNVERIFIED', 'PARTIAL'), ('FAIL', 'FAILED')):
            for category in report.CATEGORIES:
                checks = self.all_checks() + [{'category': category, 'name': 'missing', 'status': status}]
                self.assertEqual(report.summarize(checks)['final'], final)

    def test_reports_private_with_welcome_and_honest_readiness(self):
        with tempfile.TemporaryDirectory() as td:
            state = Path(td)
            findings = state / 'findings'
            for complete in (False, True):
                checks = self.all_checks() if complete else [c for c in self.all_checks() if c['category'] != 'UPDATE_COMPATIBILITY']
                findings.write_text(''.join(f"{c['category']}\t{c['name']}\t{c['status']}\n" for c in checks))
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(report.write(findings, state), complete)
                for suffix in ('txt', 'json'):
                    self.assertEqual((state / f'installation-report.{suffix}').stat().st_mode & 0o777, 0o600)
                self.assertIn('Welcome to Arch Frankenstein', (state / 'installation-report.txt').read_text())

    def test_duplicate_evidence_refused(self):
        with tempfile.TemporaryDirectory() as td:
            findings = Path(td) / 'findings'
            findings.write_text('BOOT\tboot\tPASS\nBOOT\tboot\tPASS\n')
            with self.assertRaises(ValueError):
                report.write(findings, Path(td))


class MountedResume(unittest.TestCase):
    def test_adopts_only_matching_recorded_mounts(self):
        for mismatch in (False, True):
            with self.subTest(mismatch=mismatch), tempfile.TemporaryDirectory() as td:
                root = Path(td)
                journal = root / 'boot/arch-blueprint-install'
                journal.mkdir(parents=True)
                revision = subprocess.check_output(['git', '-C', str(ROOT), 'rev-parse', 'HEAD']).decode().strip()
                fields = {'phase': 'BOOTSTRAPPED', 'root-uuid': 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee',
                          'luks-uuid': 'bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee',
                          'esp-partuuid': 'cccccccc-bbbb-cccc-dddd-eeeeeeeeeeee',
                          'luks-partuuid': 'dddddddd-bbbb-cccc-dddd-eeeeeeeeeeee', 'revision': revision}
                for name, value in fields.items():
                    (journal / name).write_text(value + '\n')
                p = shell(iso(f'''
TARGET_ROOT={str(root)!r}
mountpoint() {{ :; }}
findmnt() {{
    case "$*" in
        '-nro MAJ:MIN '*) echo 253:0 ;;
        '-nro UUID '*) echo {'wrong-identity' if mismatch else fields['root-uuid']} ;;
        '-nro SOURCE '*) echo /dev/fake1 ;;
        *) exit 89 ;;
    esac
}}
lsblk() {{
    case "$*" in
        '-dnro MAJ:MIN '*) echo 253:0 ;;
        '-dnro PKNAME '*) echo fake ;;
        *) exit 89 ;;
    esac
}}
blkid() {{
    case "${{@: -1}}" in
        /dev/fake1) echo {fields['esp-partuuid']} ;;
        /dev/fake2) echo {fields['luks-partuuid']} ;;
        *) exit 89 ;;
    esac
}}
cryptsetup() {{
    case "$1" in
        status) echo ' device: /dev/fake2' ;;
        luksUUID) echo {fields['luks-uuid']} ;;
        *) exit 89 ;;
    esac
}}
arch-chroot() {{ echo RESUMED_CHROOT; }}
umount() {{ :; }}
# Only closing the already-verified mapping is allowed after the mocked chroot.
continue_iso() {{ echo RESUMED_VERIFIED_TARGET; }}
resume_mounted
'''))
                self.assertEqual(p.returncode, 41 if mismatch else 0, p.stderr)
                self.assertEqual('RESUMED_VERIFIED_TARGET' in p.stdout, not mismatch)

    def test_iso_resume_selects_resume_without_reformat(self):
        # Dispatch the real resume entry: an existing mount must enter adoption,
        # never the fresh-disk preparation or destructive installation path.
        p = shell(iso('''
check() { :; }
installer_lock() { :; }
mountpoint() { :; }
resume_mounted() { echo VERIFIED_MOUNTED_RESUME; }
prepare_mountpoint() { exit 90; }
install_live() { exit 91; }
resume_iso
'''))
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn('VERIFIED_MOUNTED_RESUME', p.stdout)


class PrivateFileIntegration(unittest.TestCase):
    def test_real_git_private_file_restore_and_drift(self):
        with tempfile.TemporaryDirectory() as td:
            home = Path(td) / 'home'
            project = home / 'projects/project'
            source = Path(td) / 'private-source'
            for checkout, name in ((project, 'owner/project'), (source, 'owner/secrets')):
                checkout.mkdir(parents=True)
                def git(*args):
                    return subprocess.check_output(['git', '-C', str(checkout), *args], stderr=subprocess.DEVNULL)
                git('init', '-b', 'main')
                git('config', 'user.name', 'Installer Test')
                git('config', 'user.email', 'test@example.invalid')
                git('remote', 'add', 'origin', f'https://github.com/{name}.git')
                if checkout == project:
                    (checkout / '.gitignore').write_text('.env\n')
                else:
                    (checkout / '.env').write_text('PRIVATE_SENTINEL=value\n')
                git('add', '.')
                git('commit', '-m', 'fixture')
            config = home / '.config/arch-blueprint'
            config.mkdir(parents=True)
            (config / 'projects.list').write_text('owner/project\n')
            (config / 'private-recovery.tsv').write_text('owner/secrets\t.env\tprojects/project/.env\n')
            original = private.command
            def provider(*args):
                if args[:3] == ('gh', 'repo', 'view'):
                    return b'PRIVATE\n'
                if args[:3] == ('gh', 'repo', 'clone'):
                    subprocess.run(['git', 'clone', '--no-local', str(source), args[-1]], check=True, capture_output=True)
                    subprocess.run(['git', '-C', args[-1], 'remote', 'set-url', 'origin', 'https://github.com/owner/secrets.git'], check=True)
                    return b''
                return original(*args)
            with mock.patch.object(private, 'command', side_effect=provider):
                private.run('apply', home)
                private.run('verify', home)
                private.run('apply', home)  # retry is idempotent
                destination = project / '.env'
                self.assertEqual(destination.read_text(), 'PRIVATE_SENTINEL=value\n')
                self.assertEqual(destination.stat().st_mode & 0o777, 0o600)
                destination.write_text('local divergence\n')
                with self.assertRaises(ValueError):
                    private.run('verify', home)
                with self.assertRaises(ValueError):
                    private.run('apply', home)
                self.assertEqual(destination.read_text(), 'local divergence\n')
                destination.unlink()
                destination.symlink_to(source / '.env')
                with self.assertRaises(ValueError):
                    private.run('apply', home)


class BinaryAndProof(unittest.TestCase):

    def test_sbctl_success_exit_cannot_hide_unsigned_or_missing_artifacts(self):
        paths = ['/boot/EFI/Linux/arch-linux.efi', '/boot/EFI/Linux/arch-linux-lts.efi']
        valid = [{'file_name': path, 'is_signed': 1} for path in paths]
        self.assertTrue(runtime.signed_files_valid(valid, paths))
        for records in ([], valid[:1], valid + valid[:1], [valid[0], valid[0]],
                        [{'file_name': paths[0], 'is_signed': True}, valid[1]],
                        [{'file_name': paths[0], 'is_signed': 0}, valid[1]],
                        [{'file_name': paths[0], 'is_signed': -1}, valid[1]],
                        [{'file_name': '/boot/foreign.efi', 'is_signed': 1}, valid[1]]):
            with self.subTest(records=records), mock.patch.object(runtime, 'output', return_value=json.dumps(records).encode()):
                self.assertFalse(runtime.main('signatures', ROOT))
        with mock.patch.object(runtime, 'output', return_value=json.dumps(valid).encode()):
            self.assertTrue(runtime.main('signatures', ROOT))

    def test_uefi_entry_requires_exact_current_disk_and_path(self):
        partuuid = 'cccccccc-bbbb-cccc-dddd-eeeeeeeeeeee'
        entry = (f'Boot0005* Arch Linux UKI Direct HD(1,GPT,{partuuid},0x800,0x400000)'
                 r'/File(\EFI\Linux\arch-linux.efi)' + '\n')
        self.assertTrue(runtime.direct_entry('BootCurrent: 0005\n' + entry, partuuid))
        self.assertFalse(runtime.direct_entry('BootCurrent: 0004\n' + entry, partuuid))
        self.assertFalse(runtime.direct_entry('BootCurrent: 0005\n' + entry, 'wrong-disk'))
        self.assertFalse(runtime.direct_entry('BootCurrent: 0005\n' + entry.replace('arch-linux.efi', 'arch-linux-lts.efi'), partuuid))
        self.assertFalse(runtime.direct_entry(entry, partuuid))
        self.assertTrue(runtime.direct_entry(entry, partuuid, current_only=False))

    def test_first_login_parent_directories_have_explicit_operator_ownership(self):
        # Execute the exact directory creation command with a recording provider;
        # implicit install -d parents do not inherit -o/-g from its last operand.
        target = (ROOT / 'scripts/installer/target.sh').read_text()
        command = target.split('# install -d applies ownership', 1)[1].split('if [[ ! -f', 1)[0]
        command = command[command.index('install -d'):]
        p = shell(DEFAULT_OPERATOR + '\ninstall() { printf "%s\\n" "$@"; }\n' + command)
        self.assertEqual(p.returncode, 0, p.stderr)
        args = p.stdout.splitlines()
        self.assertIn('1000', args)
        self.assertEqual([a for a in args if a.startswith('/home/')], [
            '/home/asyraf/.local', '/home/asyraf/.local/state',
            '/home/asyraf/.local/state/arch-blueprint-install'])

    def test_boot_config_modes_are_public_while_journal_remains_private(self):
        target = (ROOT / 'scripts/installer/target.sh').read_text()
        self.assertIn('install -d -m 0755 /etc/kernel', target)
        self.assertIn('/etc/kernel/cmdline', target.split('chmod 0644 ', 1)[1].split('\n', 1)[0])
        iso_text = (ROOT / 'scripts/installer/iso.sh').read_text()
        self.assertIn('mount -t vfat -o umask=022 "$ESP" "$temporary"', iso_text)
        self.assertIn('mount -t vfat -o umask=022 "$ESP" "$TARGET_ROOT/boot"', iso_text)

    def test_pe_payload_uses_virtual_length_and_rejects_bad_bounds(self):
        data = bytearray(512)
        struct.pack_into('<I', data, 0x3c, 64)
        data[64:68] = b'PE\0\0'
        struct.pack_into('<H', data, 70, 1)
        struct.pack_into('<H', data, 84, 0)
        data[88:96] = b'.uname\0\0'
        struct.pack_into('<I', data, 96, 5)
        struct.pack_into('<II', data, 104, 16, 256)
        data[256:261] = b'7.2\0\n'
        with tempfile.TemporaryDirectory() as td:
            image = Path(td) / 'uki'
            image.write_bytes(data)
            self.assertEqual(runtime.pe_section(image, '.uname'), b'7.2\0\n')
            with self.assertRaises(ValueError):
                runtime.pe_section(image, '.linux')
            struct.pack_into('<I', data, 96, 17)
            image.write_bytes(data)
            with self.assertRaises(ValueError):
                runtime.pe_section(image, '.uname')

    def test_missing_individual_critical_check_blocks_ready(self):
        all_checks = FinalReport().all_checks()
        for name in report.REQUIRED_CHECKS:
            with self.subTest(name=name):
                checks = [c for c in all_checks if c['name'] != name]
                self.assertEqual(report.summarize(checks)['final'], 'PARTIAL')

    def test_runtime_acceptance_rechecks_current_fingerprint(self):
        with tempfile.TemporaryDirectory() as td:
            (Path(td) / 'runtime-accepted.sha256').write_text('old-proof\n')
            p = shell(post(f'''STATE={td!r}
python3() {{ echo new-current-fingerprint; }}
acceptance_current
'''))
            self.assertNotEqual(p.returncode, 0)

    def test_failed_snapshot_provider_never_looks_successful_in_if_context(self):
        with tempfile.TemporaryDirectory() as td:
            p = shell(f'''source {str(ROOT / 'scripts/installer/common.sh')!r}
git() {{ if [[ $* == *rev-parse* ]]; then printf '%040d\\n' 0; else return 55; fi; }}
if snapshot_checkout /source {str(Path(td) / 'target')!r}; then echo FALSE_PASS; else echo REFUSED; fi
''')
            self.assertEqual(p.returncode, 0)
            self.assertIn('REFUSED', p.stdout)
            self.assertNotIn('FALSE_PASS', p.stdout)


class SimulatedISO(unittest.TestCase):
    def test_fresh_pacstrap_failure_then_resume_never_formats_twice(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            root = base / 'target'
            log = base / 'calls'
            mocks = f'''
TARGET_ROOT={str(root)!r}
ISO_RUNTIME={td!r}
LOG={str(log)!r}
check() {{ :; }}
setup_mode() {{ :; }}
is_block() {{ :; }}
select_disk() {{ DISK=/dev/blueprint-simulation; }}
stage_source() {{ echo snapshot >> "$LOG"; }}
findmnt() {{
    case "$*" in
      '-rn -o TARGET') echo / ;;
      '-nro MAJ:MIN '*) echo 253:0 ;;
      '-nro UUID '*) echo aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee ;;
      '-nro SOURCE '*) echo /dev/blueprint-simulation1 ;;
      *) return 96 ;;
    esac
}}
# Override only the provider-facing preparation; the real phase engine follows.
prepare_mountpoint() {{ mkdir -p "$TARGET_ROOT"; }}
mountpoint() {{ :; }}
lsblk() {{
    case "$*" in
      '-pnro PATH,PARTN '*) printf '/dev/blueprint-simulation1 1\\n/dev/blueprint-simulation2 2\\n' ;;
      '-dnro MAJ:MIN '*) echo 253:0 ;;
      '-dnro PKNAME '*) echo blueprint-simulation ;;
      *) return 96 ;;
    esac
}}
blkid() {{
    case "$*" in
      '-s PARTUUID -o value /dev/blueprint-simulation1') echo cccccccc-bbbb-cccc-dddd-eeeeeeeeeeee ;;
      '-s PARTUUID -o value /dev/blueprint-simulation2') echo dddddddd-bbbb-cccc-dddd-eeeeeeeeeeee ;;
      '-s UUID -o value /dev/mapper/cryptroot') echo aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee ;;
      '-s TYPE -o value /dev/mapper/cryptroot') echo ext4 ;;
      *) return 96 ;;
    esac
}}
pacman() {{ echo "pacman $1" >> "$LOG"; }}
sgdisk() {{ echo "sgdisk $1" >> "$LOG"; }}
partprobe() {{ :; }}
udevadm() {{ :; }}
mkfs.fat() {{ echo mkfs.fat >> "$LOG"; }}
mkfs.ext4() {{ echo mkfs.ext4 >> "$LOG"; }}
cryptsetup() {{
    case "$1" in
      luksUUID) echo bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee ;;
      status) echo ' device: /dev/blueprint-simulation2' ;;
      *) echo "cryptsetup $1" >> "$LOG" ;;
    esac
}}
mount() {{
    [[ $1 != --move ]] || exit 97
    if [[ ${{@: -1}} == "$TARGET_ROOT/boot" ]]; then
      cp -a {str(base / 'esp-storage')!r}/. "$TARGET_ROOT/boot/"
    fi
}}
pacstrap() {{
    echo pacstrap >> "$LOG"
    [[ ${{FAIL_PACSTRAP:-0}} != 1 ]] || return 55
    mkdir -p "$TARGET_ROOT/etc"
}}
genfstab() {{ echo 'simulated-fstab'; }}
arch-chroot() {{ echo chroot >> "$LOG"; }}
umount() {{
    echo umount >> "$LOG"
    if [[ $1 != -R ]]; then
      mkdir -p {str(base / 'esp-storage')!r}
      cp -a "$1/." {str(base / 'esp-storage')!r}/
      rm -rf "$1/arch-blueprint-install"
    fi
}}
systemctl() {{ echo reboot >> "$LOG"; }}
'''
            p = shell(iso(mocks + '\ninstall_live'), env={'FAIL_PACSTRAP': '1'})
            self.assertEqual(p.returncode, 55, p.stderr)
            journal = root / 'boot/arch-blueprint-install/phase'
            self.assertEqual(journal.read_text().strip(), 'ROOT_READY')
            self.assertNotIn('chroot', log.read_text())
            p = shell(iso(mocks + '\nresume_mounted'))
            self.assertEqual(p.returncode, 0, p.stderr)
            calls = log.read_text().splitlines()
            self.assertEqual(calls.count('sgdisk --zap-all'), 1)
            self.assertEqual(calls.count('mkfs.ext4'), 1)
            self.assertEqual(calls.count('mkfs.fat'), 1)
            self.assertEqual(calls.count('cryptsetup luksFormat'), 1)
            self.assertEqual(calls.count('pacstrap'), 2)
            self.assertEqual(calls.count('chroot'), 1)
            self.assertEqual(calls.count('reboot'), 1)
            self.assertEqual(journal.read_text().strip(), 'CONFIGURED')


class AutomaticHandoff(unittest.TestCase):

    def test_explicit_fail_also_reports_and_retains_pending(self):
        with tempfile.TemporaryDirectory() as td:
            (Path(td) / 'pending').touch()
            p = shell(post(f'''STATE={td!r}
{phase_stubs()}
packages() {{ fail 'Missing recovery input'; }}
install_resume
'''))
            self.assertEqual(p.returncode, 1)
            data = json.loads((Path(td) / 'installation-report.json').read_text())
            self.assertEqual(data['final'], 'FAILED')
            self.assertIn('PHASE=packages STATUS=FAIL', p.stdout)
            self.assertTrue((Path(td) / 'pending').exists())

    def test_mock_postboot_stages_handoff_and_retries_interrupted_finalization(self):
        with tempfile.TemporaryDirectory() as td:
            home = Path(td)
            state = home / '.local/state/arch-blueprint-install'
            state.mkdir(parents=True)
            (state / 'pending').touch()
            (home / '.bash_profile.canonical').write_text('canonical staged profile\n')
            phases = POSTBOOT_PHASES
            definitions = '\n'.join(f'{name}() {{ echo {name} >> "$STATE/phases"; }}' for name in phases)
            p = shell(post(f'''
HOME={str(home)!r}
STATE={str(state)!r}
{DEFAULT_OPERATOR}
TARGET_UID={os.getuid()}
TARGET_GID={os.getgid()}
{definitions}
has_step() {{ [[ $1 == payloads ]]; }}
python3() {{ :; }}
pacman() {{ echo 'fixture 1.0'; }}
sudo() {{
    if [[ $1 == systemctl ]]; then echo reboot >> "$STATE/phases"; fi
}}
install_resume
'''))
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertEqual((state / 'phases').read_text().splitlines(), [*phases, 'reboot'])
            self.assertFalse((state / 'pending').exists())
            self.assertTrue((state / 'provisioned.done').is_file())
            self.assertTrue((state / 'first-session.pending').is_file())
            self.assertEqual((home / '.bash_profile').read_bytes(),
                             (ROOT / 'scripts/installer/first-login-profile.sh').read_bytes())
            self.assertTrue((home / '.bash_profile.canonical').exists())
            # A crash before the provisioned marker is durable must finish staging,
            # without rerunning packages or touching storage.
            (state / 'provisioned.done').unlink()
            p = shell(post(f'''
HOME={str(home)!r}
STATE={str(state)!r}
{DEFAULT_OPERATOR}
TARGET_UID={os.getuid()}
TARGET_GID={os.getgid()}
packages() {{ exit 99; }}
has_step() {{ [[ $1 == payloads || $1 == handoff-ready ]]; }}
python3() {{ :; }}
sudo() {{ :; }}
install_resume
'''))
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertTrue((state / 'provisioned.done').exists())
            self.assertFalse((state / 'pending').exists())

    def test_failed_startx_retains_one_time_profile_for_retry(self):
        with tempfile.TemporaryDirectory() as td:
            home = Path(td)
            state = home / '.local/state/arch-blueprint-install'
            state.mkdir(parents=True)
            (home / 'projects/arch').mkdir(parents=True)
            (home / 'projects/arch/arch-blueprint').symlink_to(ROOT, target_is_directory=True)
            p = shell(post(f'''
HOME={str(home)!r}
STATE={str(state)!r}
touch "$STATE/provisioned.done"
stage_first_session
tty() {{ echo /dev/tty1; }}
startx() {{ return 52; }}
bash() {{ startx; }}
unset DISPLAY
source "$HOME/.bash_profile"
'''))
            self.assertEqual(p.returncode, 52, p.stderr)
            self.assertTrue((state / 'first-session.pending').exists())
            self.assertEqual((home / '.bash_profile').read_bytes(),
                             (ROOT / 'scripts/installer/first-login-profile.sh').read_bytes())
            self.assertEqual((home / '.bash_profile').stat().st_mode & 0o777, 0o644)

    def test_handoff_preserves_an_unrecognized_existing_login_profile(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            state = home / '.local/state/arch-blueprint-install'
            state.mkdir(parents=True)
            profile = home / '.bash_profile'
            profile.write_text('operator profile\n')
            profile.chmod(0o644)
            p = shell(post(f'''HOME={str(home)!r}
STATE={str(state)!r}
TARGET_UID={os.getuid()}
TARGET_GID={os.getgid()}
stage_first_session
'''))
            self.assertEqual(p.returncode, 1)
            self.assertEqual(profile.read_text(), 'operator profile\n')
            self.assertFalse((state / 'first-session.pending').exists())

    def test_graphical_handoff_releases_lock_for_nested_verifier(self):
        with tempfile.TemporaryDirectory() as td:
            state = Path(td)
            (state / 'provisioned.done').touch()
            (state / 'first-session.pending').touch()
            p = shell(post(f'''STATE={td!r}
unset DISPLAY
installer_lock "$STATE/installer.lock"
tpm_reboot_observed() {{ return 0; }}
startx() {{ flock -n "$STATE/installer.lock" -c 'echo VERIFIER_LOCK_AVAILABLE'; }}
install_resume
'''))
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertIn('VERIFIER_LOCK_AVAILABLE', p.stdout)

    def test_resume_retries_reboot_before_launching_first_graphical_session(self):
        with tempfile.TemporaryDirectory() as td:
            state = Path(td)
            (state / 'provisioned.done').touch()
            (state / 'first-session.pending').touch()
            p = shell(post(f'''STATE={td!r}
unset DISPLAY
tpm_reboot_observed() {{ return 1; }}
sudo() {{ echo REQUESTED_REBOOT; }}
startx() {{ echo FALSE_GRAPHICAL_BOOT_PROOF; }}
install_resume
'''))
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertIn('REQUESTED_REBOOT', p.stdout)
            self.assertNotIn('FALSE_GRAPHICAL_BOOT_PROOF', p.stdout)
            self.assertTrue((state / 'first-session.pending').exists())

    def test_started_x_restores_canonical_profile_and_opens_verifier(self):
        with tempfile.TemporaryDirectory() as td:
            home = Path(td)
            state = home / '.local/state/arch-blueprint-install'
            state.mkdir(parents=True)
            (state / 'first-session.pending').touch()
            (state / 'provisioned.done').touch()
            (home / '.bash_profile').write_text('temporary handoff\n')
            (home / '.bash_profile').write_bytes((ROOT / 'scripts/installer/first-login-profile.sh').read_bytes())
            (home / '.bash_profile').chmod(0o644)
            (home / '.bash_profile.canonical').write_bytes((ROOT / 'desired/portable/bash/bash_profile').read_bytes())
            (home / '.bash_profile.canonical').chmod(0o644)
            tools = home / 'test-tools'
            tools.mkdir()
            terminal = tools / 'alacritty'
            terminal.write_text('#!/bin/bash\nprintf "%s\\n" "$@" > "$HOME/terminal.args"\n')
            terminal.chmod(0o755)
            session = home / '.local/bin/openbox-session-start'
            session.parent.mkdir()
            session.write_text('#!/bin/bash\nfor i in {1..100}; do [[ -f $HOME/terminal.args ]] && exit 0; sleep 0.02; done\nexit 93\n')
            session.chmod(0o755)
            p = shell(f'''
source {str(ROOT / 'scripts/installer/first-session.sh')!r}
HOME={str(home)!r}
STATE={str(state)!r}
PATH={str(tools)!r}:$PATH
TARGET_UID={os.getuid()}
TARGET_GID={os.getgid()}
first_session_context() {{ :; }}
handoff_failure_report() {{ echo REPORT_WELCOME; }}
pgrep() {{ :; }}
python3() {{
  case "$2" in
    verify)
      if [[ ! -f "$STATE/final-receipt" ]]; then touch "$STATE/pending-receipt"; return 1; fi
      echo verify >> "$STATE/payloads"; return 0 ;;
    verify-pending) echo verify-pending >> "$STATE/payloads"; return 0 ;;
    apply) echo apply >> "$STATE/payloads"; touch "$STATE/final-receipt"; return 0 ;;
  esac
  return 2
}}
first_session
''')
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertFalse((state / 'first-session.pending').exists())
            self.assertEqual((home / '.bash_profile').read_bytes(), (ROOT / 'desired/portable/bash/bash_profile').read_bytes())
            self.assertFalse((home / '.bash_profile.canonical').exists())
            self.assertEqual((state / 'payloads').read_text().splitlines(), ['verify-pending', 'apply', 'verify'])
            self.assertIn(str(ROOT / 'scripts/installer/verification-terminal.sh'), (home / 'terminal.args').read_text())

    def test_first_session_receipt_failure_keeps_retry_bridge_and_pending_marker(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            state = home / '.local/state/arch-blueprint-install'
            state.mkdir(parents=True)
            (state / 'first-session.pending').touch()
            (home / '.bash_profile').write_bytes((ROOT / 'scripts/installer/first-login-profile.sh').read_bytes())
            (home / '.bash_profile').chmod(0o644)
            (home / '.bash_profile.canonical').write_bytes((ROOT / 'desired/portable/bash/bash_profile').read_bytes())
            (home / '.bash_profile.canonical').chmod(0o644)
            p = shell(f'''
source {str(ROOT / 'scripts/installer/first-session.sh')!r}
HOME={str(home)!r}
STATE={str(state)!r}
TARGET_UID={os.getuid()}
TARGET_GID={os.getgid()}
first_session_context() {{ :; }}
handoff_failure_report() {{ echo REPORT_WELCOME; }}
python3() {{ return 1; }}
first_session
''')
            self.assertEqual(p.returncode, 3)
            self.assertTrue((state / 'first-session.pending').exists())
            self.assertEqual((home / '.bash_profile').read_bytes(),
                             (ROOT / 'scripts/installer/first-login-profile.sh').read_bytes())
            self.assertTrue((home / '.bash_profile.canonical').exists())

    def test_first_session_rejects_wrong_context_before_profile_write(self):
        with tempfile.TemporaryDirectory() as td:
            p = shell(f'''
source {str(ROOT / 'scripts/installer/first-session.sh')!r}
HOME={td!r}
handoff_failure_report() {{ echo REPORT_WELCOME; }}
first_session
''')
            self.assertEqual(p.returncode, 2)
            self.assertFalse((Path(td) / '.bash_profile').exists())

    def test_provisioning_failure_report_keeps_phase_and_never_logs_command(self):
        with tempfile.TemporaryDirectory() as td:
            state = Path(td)
            (state / 'pending').touch()
            p = shell(post(f'''
STATE={td!r}
{phase_stubs()}
packages() {{ local password=SECRET_SENTINEL; return 57; }}
install_resume
'''))
            self.assertEqual(p.returncode, 57)
            data = json.loads((state / 'installation-report.json').read_text())
            self.assertEqual(data['final'], 'FAILED')
            self.assertIn({'category': 'PACKAGES', 'name': 'PROVISIONING_packages', 'status': 'FAIL', 'reason': 'exit:57'}, data['checks'])
            self.assertNotIn('SECRET_SENTINEL', p.stdout + p.stderr + json.dumps(data))
            self.assertTrue((state / 'pending').exists())

    def test_cancelled_acceptance_invalidates_previous_ready(self):
        with tempfile.TemporaryDirectory() as td:
            state = Path(td)
            findings = state / 'fixture'
            findings.write_text(''.join(f"{category}\t{name}\tPASS\n" for name, category in report.REQUIRED_CHECKS.items()))
            with contextlib.redirect_stdout(io.StringIO()):
                report.write(findings, state)
            p = shell(post(f'''STATE={td!r}
accept_runtime() {{ return 62; }}
verify_report() {{ echo FALSE_VERIFICATION; }}
verify_with_acceptance
'''))
            self.assertEqual(p.returncode, 62)
            self.assertNotIn('FALSE_VERIFICATION', p.stdout)
            self.assertEqual(json.loads((state / 'installation-report.json').read_text())['final'], 'PARTIAL')

    def test_verification_invalidates_stale_ready_before_provider_error(self):
        with tempfile.TemporaryDirectory() as td:
            state = Path(td)
            findings = state / 'fixture'
            findings.write_text(''.join(f"{category}\t{name}\tPASS\n" for name, category in report.REQUIRED_CHECKS.items()))
            with contextlib.redirect_stdout(io.StringIO()):
                report.write(findings, state)
            self.assertEqual(json.loads((state / 'installation-report.json').read_text())['final'], 'READY')
            p = shell(post(f'''
STATE={td!r}
python3() {{
    if [[ $1 == *runtime.py ]]; then return 73; fi
    command python3 "$@"
}}
verify_report
'''))
            self.assertEqual(p.returncode, 73)
            data = json.loads((state / 'installation-report.json').read_text())
            self.assertEqual(data['final'], 'PARTIAL')
            self.assertIn('Welcome to Arch Frankenstein', (state / 'installation-report.txt').read_text())

    def test_report_context_whitelists_identifiers_and_hashes_only(self):
        with tempfile.TemporaryDirectory() as td:
            state = Path(td)
            findings = state / 'findings'
            findings.write_text('')
            context = {'revision': 'a'*40, 'tree': 'b'*40, 'package_set_sha256': 'c'*64,
                       'boot_id': 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee'}
            with contextlib.redirect_stdout(io.StringIO()):
                report.write(findings, state, context)
            self.assertEqual(json.loads((state / 'installation-report.json').read_text())['context'], context)
            with self.assertRaises(ValueError):
                report.write(findings, state, {'password': 'SECRET_SENTINEL'})


class RebootedISOResume(unittest.TestCase):
    def resume_fixture(self, fault=''):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            fixture = base / 'esp-storage'
            journal = fixture / 'arch-blueprint-install'
            journal.mkdir(parents=True)
            mounts = base / 'mounts'
            mounts.mkdir()
            root = base / 'target'
            revision = subprocess.check_output(['git', '-C', str(ROOT), 'rev-parse', 'HEAD']).decode().strip()
            values = {'phase': 'BOOTSTRAPPED', 'revision': revision,
                      'esp-partuuid': 'cccccccc-bbbb-cccc-dddd-eeeeeeeeeeee',
                      'luks-partuuid': 'dddddddd-bbbb-cccc-dddd-eeeeeeeeeeee',
                      'luks-uuid': 'bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee',
                      'root-uuid': 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee'}
            if fault == 'revision':
                values['revision'] = 'f'*40
            if fault == 'phase':
                values['phase'] = 'ROOT_STARTED'
            if fault == 'executable-journal':
                values['revision'] = f'$(touch {base}/EXECUTED)'
            for name, value in values.items():
                (journal / name).write_text(value + '\n')
            if fault == 'missing-journal':
                (journal / 'root-uuid').unlink()
            definitions = f'''
TARGET_ROOT={str(root)!r}
ISO_RUNTIME={td!r}
FIXTURE_ESP={str(fixture)!r}
MOUNTS={str(mounts)!r}
LOG={str(base / 'calls')!r}
FAULT={fault!r}
check() {{ :; }}
prepare_mountpoint() {{ mkdir -p "$TARGET_ROOT"; }}
is_block() {{ [[ -n $1 ]]; }}
mountpoint() {{ local dst=${{@: -1}}; [[ -f $MOUNTS/${{dst//\\//_}} ]]; }}
lsblk() {{
    case "$*" in
        '-dnro TYPE /dev/fake1') echo part ;;
        '-dnro TYPE /dev/fake') echo disk ;;
        '-dnro TRAN '*) echo nvme ;;
        '-bdnro SIZE '*) echo 137438953472 ;;
        '-nrpo NAME,TYPE '*) printf '/dev/fake disk\\n/dev/fake1 part\\n/dev/fake2 part\\n' ;;
        '-nrpo MOUNTPOINTS '*) : ;;
        '-dnro PKNAME '*) echo fake ;;
        '-dnro MAJ:MIN '*) echo 253:0 ;;
        *) : ;;
    esac
}}
swapon() {{ :; }}
blkid() {{
    case "$*" in
        '-p -s PART_ENTRY_TYPE '*)
            if [[ $FAULT == parttype-probe ]]; then echo c12a7328-f81f-11d2-ba4b-00a0c93ec93b; return 93; fi
            if [[ $FAULT == parttype ]]; then echo wrong-type; else echo c12a7328-f81f-11d2-ba4b-00a0c93ec93b; fi ;;
        '-s TYPE -o value /dev/fake1') echo vfat ;;
        '-s TYPE -o value /dev/mapper/cryptroot') echo ext4 ;;
        '-s PARTUUID -o value /dev/fake1') echo cccccccc-bbbb-cccc-dddd-eeeeeeeeeeee ;;
        '-t PARTUUID='*) echo /dev/fake2 ;;
        '-s UUID -o value /dev/mapper/cryptroot')
            if [[ $FAULT == root-uuid ]]; then echo wrong-root; else echo aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee; fi ;;
        *) return 94 ;;
    esac
}}
cryptsetup() {{
    case "$1" in
        luksUUID)
            if [[ $FAULT == luks-uuid ]]; then echo wrong-luks; else echo bbbbbbbb-bbbb-cccc-dddd-eeeeeeeeeeee; fi ;;
        open) echo OPEN >> "$LOG" ;;
        close) echo CLOSE >> "$LOG" ;;
        *) return 94 ;;
    esac
}}
findmnt() {{
    if [[ $* == '-nro MAJ:MIN '* ]]; then echo 253:0; else return 94; fi
}}
mount() {{
    local dst=${{@: -1}} src=${{@: -2:1}}
    [[ ! ( $FAULT == root-mount && $src == /dev/mapper/cryptroot ) ]] || return 55
    [[ ! ( $FAULT == esp-mount && $dst == "$TARGET_ROOT/boot" ) ]] || return 56
    mkdir -p "$dst"
    if [[ $src == /dev/fake1 ]]; then cp -a "$FIXTURE_ESP/." "$dst/"; fi
    touch "$MOUNTS/${{dst//\\//_}}"
    echo "MOUNT $dst" >> "$LOG"
}}
umount() {{
    local dst=${{@: -1}}
    echo "UNMOUNT $dst" >> "$LOG"
    rm -f "$MOUNTS/${{dst//\\//_}}"*
    if [[ $dst != "$TARGET_ROOT" ]]; then rm -rf "$dst/arch-blueprint-install"; fi
}}
continue_iso() {{
    if [[ $FAULT == signal ]]; then kill -TERM "$BASHPID"; fi
    echo CONTINUED_VERIFIED_TARGET
}}
sgdisk() {{ echo FALSE_ERASE; exit 99; }}
mkfs.ext4() {{ echo FALSE_FORMAT; exit 99; }}
'''
            p = shell(iso(definitions + '\nresume_iso'), '/dev/fake1\n')
            calls = (base / 'calls').read_text() if (base / 'calls').exists() else ''
            self.assertNotIn('FALSE_', p.stdout)
            self.assertEqual(list(mounts.iterdir()), [], p.stderr + calls)
            self.assertEqual(list(base.glob('blueprint-esp.*')), [], p.stderr + calls)
            self.assertFalse((base / 'EXECUTED').exists())
            return p, calls

    def test_rebooted_iso_validates_then_mounts_without_formatting(self):
        p, calls = self.resume_fixture()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn('CONTINUED_VERIFIED_TARGET', p.stdout)
        self.assertEqual(calls.splitlines().count('OPEN'), 1)
        self.assertEqual(calls.splitlines().count('CLOSE'), 1)

    def test_bad_metadata_releases_only_temporary_esp(self):
        for fault in ('revision', 'phase', 'missing-journal', 'executable-journal', 'luks-uuid'):
            with self.subTest(fault=fault):
                p, calls = self.resume_fixture(fault)
                self.assertNotEqual(p.returncode, 0)
                self.assertNotIn('CONTINUED_VERIFIED_TARGET', p.stdout)
                self.assertNotIn('OPEN', calls)
                self.assertNotIn('CLOSE', calls)

    def test_non_esp_or_failed_low_level_partition_probe_never_mounts(self):
        for fault in ('parttype', 'parttype-probe'):
            with self.subTest(fault=fault):
                p, calls = self.resume_fixture(fault)
                self.assertNotEqual(p.returncode, 0)
                self.assertNotIn('CONTINUED_VERIFIED_TARGET', p.stdout)
                self.assertEqual(calls, '')

    def test_root_uuid_mismatch_closes_only_just_opened_mapping(self):
        p, calls = self.resume_fixture('root-uuid')
        self.assertNotEqual(p.returncode, 0)
        self.assertEqual(calls.splitlines().count('OPEN'), 1)
        self.assertEqual(calls.splitlines().count('CLOSE'), 1)
        self.assertNotIn('CONTINUED_VERIFIED_TARGET', p.stdout)

    def test_failed_root_mount_releases_mapping_and_temporary_esp(self):
        p, calls = self.resume_fixture('root-mount')
        self.assertEqual(p.returncode, 55, p.stderr)
        self.assertEqual(calls.splitlines().count('CLOSE'), 1)

    def test_failed_final_esp_mount_releases_owned_root(self):
        p, calls = self.resume_fixture('esp-mount')
        self.assertEqual(p.returncode, 56, p.stderr)
        self.assertIn('UNMOUNT ', calls)
        self.assertEqual(calls.splitlines().count('CLOSE'), 1)

    def test_termination_releases_owned_resources_and_keeps_error_status(self):
        p, calls = self.resume_fixture('signal')
        self.assertEqual(p.returncode, 143, p.stderr)
        self.assertEqual(calls.splitlines().count('CLOSE'), 1)
        self.assertNotIn('CONTINUED_VERIFIED_TARGET', p.stdout)

    def test_cleanup_never_unmounts_preexisting_or_replaced_root(self):
        p = shell(iso('''
TARGET_ROOT=/never-a-real-target
ISO_OWNS_ROOT=0
ISO_OWNS_CRYPT=0
ISO_TEMP_ESP=
umount() { echo FALSE_UNMOUNT; }
iso_cleanup 17
'''))
        self.assertEqual(p.returncode, 17)
        self.assertNotIn('FALSE_UNMOUNT', p.stdout)
        p = shell(iso('''
TARGET_ROOT=/never-a-real-target
ISO_OWNS_ROOT=1
ISO_ROOT_ID=253:0
ISO_OWNS_CRYPT=0
ISO_TEMP_ESP=
findmnt() { echo 254:9; }
umount() { echo FALSE_UNMOUNT; }
iso_cleanup 18
'''))
        self.assertEqual(p.returncode, 18)
        self.assertNotIn('FALSE_UNMOUNT', p.stdout)
        self.assertIn('PENDING', p.stderr)
        p = shell(iso('''ISO_OWNS_ROOT=0
ISO_OWNS_CRYPT=1
ISO_ROOT_ID=253:0
ISO_TEMP_ESP=
lsblk() { echo 254:9; }
cryptsetup() { echo FALSE_CLOSE; }
iso_cleanup 19
'''))
        self.assertEqual(p.returncode, 19)
        self.assertNotIn('FALSE_CLOSE', p.stdout)
        self.assertIn('PENDING', p.stderr)

    def test_exit_trap_propagates_cleanup_failure_without_hiding_original_error(self):
        for original, replaced, expected in ((0, False, 0), (0, True, 1),
                                              (23, False, 23), (23, True, 23)):
            with self.subTest(original=original, replaced=replaced):
                p = shell(iso(f'''
iso_track_resources
ISO_OWNS_ROOT={int(replaced)}
ISO_ROOT_ID=253:0
findmnt() {{ echo 254:9; }}
umount() {{ echo FALSE_UNMOUNT; }}
exit {original}
'''))
                self.assertEqual(p.returncode, expected, p.stderr)
                self.assertNotIn('FALSE_UNMOUNT', p.stdout)
                self.assertEqual('PENDING' in p.stderr, replaced)


if __name__ == '__main__':
    unittest.main()
