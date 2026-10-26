"""Configured-target finalization; mock native disk calls, no real mounts."""
from pathlib import Path
import tempfile
import unittest

from test_installer_contract import iso, shell


class ConfiguredCleanup(unittest.TestCase):
    def fixture(self, *, busy=False, deferred=0, unmount=0, configure=0,
                owned=1, expected='253:0', observed='253:0'):
        with tempfile.TemporaryDirectory(prefix='configured-cleanup-') as temporary:
            root = Path(temporary)
            journal = root / 'journal'; journal.mkdir()
            (journal / 'phase').write_text('CONFIGURED\n')
            body = f'''
TARGET_ROOT={str(root / 'target')!r}
JOURNAL={str(journal)!r}
ISO_OWNS_ROOT=1
ISO_OWNS_CRYPT={owned}
ISO_ROOT_ID={expected!r}
DISK=/dev/fixture
LUKS=/dev/fixture2
stage_private() {{ :; }}
stage_operator() {{ :; }}
arch-chroot() {{ echo CHROOT; return {configure}; }}
phase() {{ printf '%s\\n' "$1" > "$JOURNAL/phase"; }}
sync() {{ echo SYNC; }}
umount() {{ echo UNMOUNT; return {unmount}; }}
lsblk() {{ printf '%s' {observed!r}; }}
cryptsetup() {{
    [[ $1 == close ]] || return 98
    if [[ $2 == --deferred ]]; then
        [[ $# == 3 && $3 == cryptroot ]] || return 97
        echo DEFERRED_CLOSE
        return {deferred}
    fi
    [[ $# == 2 && $2 == cryptroot ]] || return 96
    echo IMMEDIATE_CLOSE
    return {5 if busy else 0}
}}
iso_summary() {{ echo SUMMARY_RESULT_$1; }}
systemctl() {{
    [[ $1 == reboot && $2 == --firmware-setup ]] || return 95
    echo FIRMWARE_REBOOT
}}
continue_iso
printf 'OWNERSHIP_FINAL=%s:%s\\n' "$ISO_OWNS_ROOT" "$ISO_OWNS_CRYPT"
'''
            result = shell(iso(body))
            return result, (journal / 'phase').read_text().strip()

    def test_normal_close_needs_no_deferred_removal(self):
        result, phase = self.fixture()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(phase, 'CONFIGURED')
        self.assertEqual(result.stdout.count('IMMEDIATE_CLOSE'), 1)
        self.assertNotIn('DEFERRED_CLOSE', result.stdout)
        self.assertIn('OWNERSHIP_FINAL=0:0', result.stdout)
        self.assertIn('FIRMWARE_REBOOT', result.stdout)

    def test_busy_owned_mapping_defers_until_shutdown_then_reboots(self):
        result, phase = self.fixture(busy=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(phase, 'CONFIGURED')
        steps = ('UNMOUNT', 'IMMEDIATE_CLOSE', 'DEFERRED_CLOSE',
                 'ISO_CRYPT_CLOSE=DEFERRED_UNTIL_SHUTDOWN', 'SUMMARY_RESULT_0', 'FIRMWARE_REBOOT')
        self.assertEqual([result.stdout.index(step) for step in steps],
                         sorted(result.stdout.index(step) for step in steps))
        self.assertIn('OWNERSHIP_FINAL=0:0', result.stdout)

    def test_deferred_failure_preserves_native_error_and_blocks_reboot(self):
        result, phase = self.fixture(busy=True, deferred=71)
        self.assertEqual(result.returncode, 71)
        self.assertEqual(phase, 'CONFIGURED')
        self.assertIn('DEFERRED_CLOSE', result.stdout)
        self.assertNotIn('SUMMARY_RESULT_0', result.stdout)
        self.assertNotIn('FIRMWARE_REBOOT', result.stdout)

    def test_replaced_mapping_is_never_closed_or_rebooted(self):
        result, _ = self.fixture(busy=True, observed='253:9')
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn('IMMEDIATE_CLOSE', result.stdout)
        self.assertNotIn('DEFERRED_CLOSE', result.stdout)
        self.assertNotIn('FIRMWARE_REBOOT', result.stdout)
        self.assertIn('unowned or replaced', result.stderr)

    def test_missing_ownership_identity_never_closes_mapping(self):
        for owned, expected in ((0, '253:0'), (1, '')):
            with self.subTest(owned=owned, expected=expected):
                result, _ = self.fixture(busy=True, owned=owned, expected=expected)
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn('IMMEDIATE_CLOSE', result.stdout)
                self.assertNotIn('DEFERRED_CLOSE', result.stdout)
                self.assertNotIn('FIRMWARE_REBOOT', result.stdout)

    def test_failed_unmount_never_closes_mapping(self):
        result, phase = self.fixture(unmount=63)
        self.assertEqual(result.returncode, 63)
        self.assertEqual(phase, 'CONFIGURED')
        self.assertNotIn('IMMEDIATE_CLOSE', result.stdout)
        self.assertNotIn('DEFERRED_CLOSE', result.stdout)
        self.assertNotIn('FIRMWARE_REBOOT', result.stdout)

    def test_failed_target_configuration_blocks_finalization(self):
        result, _ = self.fixture(configure=64)
        self.assertEqual(result.returncode, 64)
        self.assertNotIn('UNMOUNT', result.stdout)
        self.assertNotIn('IMMEDIATE_CLOSE', result.stdout)
        self.assertNotIn('DEFERRED_CLOSE', result.stdout)
        self.assertNotIn('FIRMWARE_REBOOT', result.stdout)


if __name__ == '__main__':
    unittest.main()
