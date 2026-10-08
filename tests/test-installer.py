#!/usr/bin/env python3
"""No root, block devices, package transactions or network in this test suite."""
import importlib.util
import os
from pathlib import Path
import pty
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("pam", ROOT / "installer/pam.py")
pam = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pam)


class RunnerTests(unittest.TestCase):
    def execute(self, body: str, directory: Path) -> subprocess.CompletedProcess:
        return subprocess.run(["bash", "-c", "set -Eeuo pipefail\n"
                               f"STATE_DIR='{directory}'\nINSTALLER_REPO='{ROOT}'\nsource '{ROOT}/installer/common.sh'\n" + body],
                              text=True, capture_output=True)

    def test_critical_failure_stops_before_later_mutation(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            result = self.execute('bad() { false; touch "$STATE_DIR/unsafe"; }\n'
                                  'run_stage boot critical bad\ntouch "$STATE_DIR/later"', p)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse((p / "unsafe").exists())
            self.assertFalse((p / "later").exists())
            self.assertEqual((p / "checkpoints/boot").read_text().strip(), "failed")

    def test_optional_failure_continues_and_stays_retryable(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            result = self.execute('bad() { false; touch "$STATE_DIR/unsafe"; }\n'
                                  'ok() { touch "$STATE_DIR/later"; }\n'
                                  'run_stage camera optional bad\nrun_stage desktop critical ok', p)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue((p / "later").exists())
            self.assertFalse((p / "unsafe").exists())
            retry = self.execute('ok() { touch "$STATE_DIR/retried"; }\nrun_stage camera optional ok', p)
            self.assertEqual(retry.returncode, 0)
            self.assertTrue((p / "retried").exists())

    def test_resume_skips_success_and_reruns_interrupted_phase(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            initial = self.execute('ok() { echo mutation >> "$STATE_DIR/mutations"; }\nrun_stage base critical ok', p)
            self.assertEqual(initial.returncode, 0)
            self.execute('ok() { echo mutation >> "$STATE_DIR/mutations"; }\nrun_stage base critical ok', p)
            self.assertEqual((p / "mutations").read_text().splitlines(), ["mutation"])
            self.execute('checkpoint packages running\nok() { echo package >> "$STATE_DIR/mutations"; }\nrun_stage packages critical ok', p)
            self.assertEqual((p / "checkpoints/packages").read_text().strip(), "done")

    def test_ambiguous_destructive_write_never_repeats(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            result = self.execute('proof() { test -e "$STATE_DIR/formatted"; }\n'
                                  'write() { echo attempt >> "$STATE_DIR/writes"; false; }\n'
                                  'destructive_once disk proof write', p)
            self.assertNotEqual(result.returncode, 0)
            retry = self.execute('proof() { test -e "$STATE_DIR/formatted"; }\n'
                                 'write() { echo REFORMAT >> "$STATE_DIR/writes"; }\n'
                                 'destructive_once disk proof write', p)
            self.assertNotEqual(retry.returncode, 0)
            self.assertEqual((p / "writes").read_text().splitlines(), ["attempt"])

    def test_write_succeeded_before_crash_adopts_exact_proof(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            self.execute('checkpoint disk pending\ntouch "$STATE_DIR/formatted"', p)
            result = self.execute('proof() { test -e "$STATE_DIR/formatted"; }\n'
                                  'write() { touch "$STATE_DIR/reformatted"; }\n'
                                  'destructive_once disk proof write', p)
            self.assertEqual(result.returncode, 0)
            self.assertFalse((p / "reformatted").exists())
            self.assertEqual((p / "checkpoints/disk").read_text().strip(), "done")

    def test_parallel_lock_refuses_second_runner(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            result = self.execute('lock_state\nbash -c "source \'%s/installer/common.sh\'; STATE_DIR=\'%s\'; lock_state"\necho parent-kept' % (ROOT, p), p)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("another installer", result.stderr)

    def test_state_is_data_not_shell(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            (p / "config.tsv").write_text("INSTALL_ID\t$(touch " + str(p / "injected") + ")\n")
            result = self.execute("load_config", p)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse((p / "injected").exists())

    def test_dry_run_has_no_mutation_tool_path(self):
        with tempfile.TemporaryDirectory() as temp:
            trap = Path(temp) / "bin"
            trap.mkdir()
            for name in ("mkfs.fat", "mkfs.ext4", "sfdisk", "cryptsetup", "pacstrap", "systemctl", "sudo", "curl"):
                path = trap / name
                path.write_text('#!/bin/bash\necho "UNSAFE TOOL INVOKED" >&2\nexit 99\n')
                path.chmod(0o755)
            result = subprocess.run(["bash", str(ROOT / "install.sh"), "--dry-run"],
                                    env={"PATH": f"{trap}:/usr/bin:/bin"}, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertNotIn("UNSAFE TOOL INVOKED", result.stderr)

    def test_iso_guard_refuses_live_host(self):
        # Source the guard only, with no destructive code dispatch.
        with tempfile.TemporaryDirectory() as temp:
            result = self.execute(f"source '{ROOT}/installer/iso.sh'\niso_preflight", Path(temp))
            self.assertNotEqual(result.returncode, 0)
            self.assertRegex(result.stderr, "Arch ISO|Arch live ISO|run as root")

    def test_direct_uki_entry_identity_and_case(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            uuid = '12345678-1234-1234-1234-123456789abc'
            entries = ('Boot0002* Arch Linux UKI Direct HD(1,GPT,' + uuid.upper() + ',0x800,0x200000)/File(\\EFI\\Linux\\arch-linux.efi)\n'
                       'Boot0003* Arch Linux UKI Direct HD(1,GPT,wrong,0x800,0x200000)/File(\\EFI\\Linux\\arch-linux.efi)\n')
            (p / 'entries').write_text(entries)
            result = self.execute(f'direct_entry {uuid} < "$STATE_DIR/entries"', p)
            self.assertEqual(result.stdout.strip(), '0002')
            missing = self.execute('direct_entry 99999999-1234-1234-1234-123456789abc < "$STATE_DIR/entries"', p)
            self.assertEqual(missing.stdout.strip(), '')

    def test_full_mock_first_boot_then_retry_independent_failure(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            body = f'''source '{ROOT}/installer/target.sh'
target_guard() {{ lock_state; }}
network_ready() {{ :; }}
pacman() {{ :; }}
desktop_dependencies() {{ :; }}
native_packages() {{ echo native >> "$STATE_DIR/trace"; }}
aur_packages() {{ echo aur >> "$STATE_DIR/trace"; false; }}
payloads() {{ echo payloads >> "$STATE_DIR/trace"; }}
howdy_pam() {{ echo pam >> "$STATE_DIR/trace"; }}
bluetooth_policy() {{ echo bluetooth >> "$STATE_DIR/trace"; }}
private_recovery_gate() {{ echo private-gate >> "$STATE_DIR/trace"; }}
host_reconcile() {{ echo host >> "$STATE_DIR/trace"; false; }}
development() {{ echo development >> "$STATE_DIR/trace"; }}
providers() {{ echo "$1" >> "$STATE_DIR/trace"; }}
verify_target() {{ echo report >> "$STATE_DIR/trace"; }}
systemctl() {{ echo "systemctl $*" >> "$STATE_DIR/trace"; }}
target_main --resume-target
echo parent-kept
'''
            result = self.execute(body, p)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn('claude', (p / 'trace').read_text())
            self.assertTrue((p / 'complete').exists())
            result = self.execute(body.replace('false;', ':;'), p)
            self.assertEqual(result.returncode, 0, result.stderr)
            trace = (p / 'trace').read_text().splitlines()
            self.assertEqual(trace.count('native'), 1)
            self.assertEqual(trace.count('payloads'), 1)
            self.assertEqual(trace.count('aur'), 2)
            self.assertEqual(trace.count('host'), 2)

    def test_mock_iso_resume_has_no_destructive_dispatch(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            (p / 'target/boot/EFI/Linux').mkdir(parents=True)
            for kernel in ('linux','linux-lts'):
                (p / f'target/boot/EFI/Linux/arch-{kernel}.efi').write_text('mock UKI')
            body = f'''source '{ROOT}/installer/iso.sh'
TARGET="$STATE_DIR/target"
require_cmds() {{ :; }}
iso_preflight() {{ :; }}
resume_storage() {{ echo adopt >> "$STATE_DIR/trace"; }}
open_root() {{ echo unlock >> "$STATE_DIR/trace"; }}
rootfs_proof() {{ :; }}
mount_root() {{ :; }}
bootstrap() {{ echo bootstrap >> "$STATE_DIR/trace"; }}
configure_target() {{ echo configure >> "$STATE_DIR/trace"; }}
arch-chroot() {{ :; }}
sleep() {{ :; }}
systemctl() {{ echo reboot >> "$STATE_DIR/trace"; }}
partition_fresh() {{ echo DESTRUCTIVE >> "$STATE_DIR/trace"; false; }}
destructive_once() {{ echo DESTRUCTIVE >> "$STATE_DIR/trace"; false; }}
iso_main --resume
'''
            result = self.execute(body, p)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertNotIn('DESTRUCTIVE', (p / 'trace').read_text())
            self.assertIn('reboot', (p / 'trace').read_text())

    def test_private_recovery_prompts_read_operator_not_manifest(self):
        # Real tty stdin, external operations replaced. Three empty responses
        # must skip three artifacts rather than consume the internal manifest.
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            script = (f"set -Eeuo pipefail\nSTATE_DIR='{p}'\nINSTALLER_REPO='{ROOT}'\n"
                      f"source '{ROOT}/installer/common.sh'\nsource '{ROOT}/installer/target.sh'\n"
                      'INSTALL_HOME="$STATE_DIR/user"\ncommand() { return 1; }\nrestore_private')
            master, slave = pty.openpty()
            process = subprocess.Popen(['bash','-c',script], stdin=slave,
                                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            try:
                os.write(master, b'\n\n\n')
                stdout, stderr = process.communicate(timeout=5)
            finally:
                if process.poll() is None: process.kill()
                os.close(master)
                os.close(slave)
            self.assertEqual(process.returncode, 0, stderr)
            self.assertEqual(stdout.count('Recover '), 3)
            self.assertEqual(stderr.count('Absolute path'), 3)
            self.assertFalse((p / 'user').exists())

    def test_busy_disk_mount_refused_before_write(self):
        with tempfile.TemporaryDirectory() as temp:
            result = self.execute(f'''source '{ROOT}/installer/iso.sh'
lsblk() {{ if [[ "$*" == *MAJ:MIN* ]]; then echo 7:999; else echo /dev/mockdisk; fi; }}
findmnt() {{ echo 7:999; }}
disk_is_idle /dev/mockdisk
touch "$STATE_DIR/unsafe"
''', Path(temp))
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('target descendant mounted', result.stderr)
            self.assertFalse((Path(temp) / 'unsafe').exists())

    def test_bootstrap_snapshot_readable_private_state_protected(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            (p / 'source').mkdir(mode=0o755)
            (p / 'source/component.sh').write_text('canonical fixture\n')
            (p / 'source/component.sh').chmod(0o644)
            (p / 'config.tsv').write_text('identity fixture\n')
            result = self.execute(f'''source '{ROOT}/installer/iso.sh'
umask 077
TARGET="$STATE_DIR/target"
pacstrap() {{ mkdir -p "$TARGET/etc"; }}
genfstab() {{ echo mock-fstab; }}
git() {{ tar -C "$STATE_DIR/source" -cf - .; }}
bootstrap
''', p)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((p / 'target/opt/arch-blueprint').stat().st_mode & 0o777, 0o755)
            self.assertEqual((p / 'target/opt/arch-blueprint/component.sh').stat().st_mode & 0o777, 0o644)
            self.assertEqual((p / 'target/var/lib/arch-blueprint').stat().st_mode & 0o777, 0o700)
            self.assertEqual((p / 'target/var/lib/arch-blueprint/config.tsv').stat().st_mode & 0o777, 0o600)


class PamTests(unittest.TestCase):
    sudo = "#%PAM-1.0\nauth include system-auth\naccount include system-auth\n"
    login = "#%PAM-1.0\nauth requisite pam_nologin.so\nauth include system-local-login\naccount include system-local-login\n"

    def test_password_and_nologin_preserved_with_idempotency(self):
        for name, text in (("sudo", self.sudo), ("login", self.login)):
            after = pam.activate(text, name)
            self.assertEqual(after.count("pam_howdy.so"), 1)
            self.assertEqual(pam.activate(after, name), after)
            self.assertIn("auth include system-auth" if name == "sudo" else "auth include system-local-login", after)
        after = pam.activate(self.login, "login")
        self.assertLess(after.index("pam_nologin"), after.index("pam_howdy"))

    def test_anchor_ambiguity_and_unknown_howdy_fail_closed(self):
        for text in ("auth required pam_unix.so\n", self.sudo + "auth include system-auth\n",
                     "auth required pam_howdy.so\n" + self.sudo):
            with self.assertRaises(ValueError): pam.activate(text, "sudo")
        with self.assertRaises(ValueError): pam.activate("auth include system-local-login\n", "login")

    def test_all_candidates_validated_before_write_and_backup(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp)
            (p / "sudo").write_text(self.sudo)
            (p / "login").write_text("invalid\n")
            with self.assertRaises(ValueError): pam.apply(p)
            self.assertEqual((p / "sudo").read_text(), self.sudo)
            (p / "login").write_text(self.login)
            pam.apply(p)
            self.assertEqual((p / "sudo.pre-arch-blueprint").read_text(), self.sudo)
            pam.apply(p)
            self.assertEqual((p / "sudo").read_text().count("pam_howdy.so"), 1)


if __name__ == "__main__":
    unittest.main(verbosity=2)
