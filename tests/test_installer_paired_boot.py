"""First-boot policy fault injection; temporary keys only, no host disk/TPM."""
import base64
import contextlib
import io
import json
import os
from pathlib import Path
import shlex
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts/installer'))
import paired_boot as boot

PUBLIC = b'DUMMY PUBLIC KEY\n'
SECRET = 'DUMMY first boot opening value'


def token(public=PUBLIC, slot='1'):
    value = {'type': 'systemd-tpm2', 'keyslots': [slot], 'tpm2-pcr-bank': 'sha256',
             'tpm2-pcrs': [], 'tpm2_pubkey_pcrs': [11],
             'tpm2_pubkey': base64.b64encode(public).decode() if public is not None else '',
             'tpm2-blob': 'DUMMY', 'tpm2-policy-hash': 'DUMMY'}
    if public is None:
        value.update({'tpm2-pcrs': [7]})
        del value['tpm2_pubkey_pcrs'], value['tpm2_pubkey']
    return value


def metadata(*tokens):
    slots = {'0': {'type': 'luks2', 'key_size': 64, 'kdf': {'type': 'argon2id'}}}
    for value in tokens:
        slots.update({s: {'type': 'luks2', 'key_size': 64} for s in value['keyslots']})
    return {'keyslots': slots, 'tokens': {str(n): value for n, value in enumerate(tokens)}}


def pe(path, sections):
    """Small bounded PE-section fixture; native ukify proof is separate."""
    start = 0x80
    data = bytearray(start + 24 + len(sections) * 40)
    struct.pack_into('<I', data, 0x3c, start)
    data[start:start+4] = b'PE\0\0'
    struct.pack_into('<H', data, start+6, len(sections))
    for number, (name, content) in enumerate(sections.items()):
        section = start + 24 + number * 40
        data[section:section+8] = name.encode().ljust(8, b'\0')
        struct.pack_into('<I', data, section+8, len(content))
        struct.pack_into('<II', data, section+16, len(content), len(data))
        data.extend(content)
    path.write_bytes(data)


class PairedBoot(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='paired-boot-fixture-')
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.folder = self.root / 'view'
        self.folder.mkdir()
        (self.folder / boot.consumer.MARKER).write_text('{}')
        self.policy = self.root / boot.POLICY.relative_to('/')
        self.ukis = self.root / 'ukis'
        self.ukis.mkdir()
        self.state = self.root / 'state'
        self.state.mkdir()
        (self.state / 'luks-uuid').write_text('fixture-target-uuid\n')
        self.efi = self.root / 'efivars'
        self.efi.mkdir()
        self.efi_value('SecureBoot', 1)
        self.efi_value('SetupMode', 0)

    def efi_value(self, name, value):
        (self.efi / (name + '-8be4df61-93ca-11d2-aa0d-00e098032b8c')).write_bytes(bytes(4) + bytes([value]))

    def policy_files(self):
        self.policy.mkdir(parents=True, mode=0o700)
        for name, value in (('public.pem', PUBLIC), ('private.pem', b'DUMMY PRIVATE KEY')):
            (self.policy / name).write_bytes(value)
            (self.policy / name).chmod(0o600)

    def images(self, public=PUBLIC, signatures=None):
        if signatures is None:
            signatures = {'sha256': [{'pcrs': [11], 'sig': 'DUMMY SIGNATURE'}]}
        for name in ('arch-linux.efi', 'arch-linux-lts.efi'):
            pe(self.ukis / name, {'.pcrpkey': public, '.pcrsig': json.dumps(signatures).encode()})

    @contextlib.contextmanager
    def target(self):
        with patch.object(boot, 'POLICY', self.policy), patch.object(boot, 'UKIS', self.ukis), \
                patch.object(boot, 'STATE', self.state), patch.object(boot, 'EFIVARS', self.efi), \
                patch.object(boot.bootstrap, 'validate'), patch.object(boot.os, 'geteuid', return_value=0), \
                patch.object(Path, 'is_block_device', return_value=True):
            yield

    def provider(self, before, after=None, failure=False):
        self.observed_fd = None
        self.commands = []
        reads = iter((before, after if after is not None else before))
        def native(argv, **kwargs):
            self.commands.append(argv)
            if argv[:2] == ['cryptsetup', 'luksUUID']:
                return b'fixture-target-uuid\n'
            if argv[:2] == ['cryptsetup', 'luksDump']:
                return json.dumps(next(reads)).encode()
            self.assertEqual(argv[0], 'systemd-cryptenroll')
            self.assertNotIn(SECRET, repr(argv))
            self.assertNotIn(SECRET, repr(kwargs))
            self.observed_fd, = kwargs['pass_fds']
            self.assertEqual(os.read(self.observed_fd, 1024), SECRET.encode())
            self.assertIn('--unlock-key-file=/proc/self/fd/' + str(self.observed_fd), argv)
            if failure:
                raise ValueError('DUMMY provider failure ' + SECRET)
            return b''
        return native

    def assert_fd_closed(self):
        self.assertIsNotNone(self.observed_fd)
        with self.assertRaises(OSError):
            os.fstat(self.observed_fd)

    def test_legacy_config_and_enroll_do_not_invoke_any_provider(self):
        (self.folder / boot.consumer.MARKER).unlink()
        with patch.object(boot.bootstrap, 'native', side_effect=AssertionError('provider')), \
                patch.object(boot.bootstrap, 'validate', side_effect=AssertionError('validation')):
            boot.config(self.folder, self.root)
            boot.enroll(self.folder, '/dev/fixture')
        self.assertFalse(self.policy.exists())

    def test_invalid_paired_view_refuses_before_key_generation(self):
        with patch.object(boot.bootstrap, 'validate', side_effect=ValueError('invalid view')), \
                patch.object(boot.bootstrap, 'native', side_effect=AssertionError('provider')):
            with self.assertRaises(ValueError):
                boot.config(self.folder, self.root)
        self.assertFalse(self.policy.exists())

    def test_native_openssl_config_is_private_and_idempotent(self):
        with patch.object(boot.bootstrap, 'validate'):
            boot.config(self.folder, self.root)
            paths = [self.policy, *self.policy.iterdir(), self.root / boot.CONFIG.relative_to('/')]
            state = {p: (p.stat().st_ino, p.stat().st_mtime_ns, p.read_bytes() if p.is_file() else None) for p in paths}
            boot.config(self.folder, self.root)
        self.assertEqual(state, {p: (p.stat().st_ino, p.stat().st_mtime_ns, p.read_bytes() if p.is_file() else None) for p in paths})
        self.assertEqual(self.policy.stat().st_mode & 0o777, 0o700)
        for path in self.policy.iterdir():
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
        self.assertIn(b'Phases=enter-initrd\n', (self.root / boot.CONFIG.relative_to('/')).read_bytes())

    def test_foreign_uki_configuration_is_preserved_without_generating_keys(self):
        path = self.root / boot.CONFIG.relative_to('/')
        path.parent.mkdir(parents=True)
        path.write_bytes(b'FOREIGN UKI POLICY')
        with patch.object(boot.bootstrap, 'validate'), \
                patch.object(boot.bootstrap, 'native', side_effect=AssertionError('provider')):
            with self.assertRaisesRegex(ValueError, 'UKI_CONFIG_CONFLICT'):
                boot.config(self.folder, self.root)
        self.assertEqual(path.read_bytes(), b'FOREIGN UKI POLICY')
        self.assertFalse(self.policy.exists())

    def test_public_key_mismatch_or_permissions_refuse_without_repair(self):
        with patch.object(boot.bootstrap, 'validate'):
            boot.config(self.folder, self.root)
            path = self.policy / 'public.pem'
            original = path.read_bytes()
            path.write_bytes(b'FOREIGN PUBLIC KEY')
            with self.assertRaisesRegex(ValueError, 'BOOT_POLICY_KEY_MISMATCH'):
                boot.config(self.folder, self.root)
            self.assertEqual(path.read_bytes(), b'FOREIGN PUBLIC KEY')
            path.write_bytes(original)
            path.chmod(0o644)
            with self.assertRaisesRegex(ValueError, 'BOOT_POLICY_NOT_PRIVATE'):
                boot.config(self.folder, self.root)
            self.assertEqual(path.stat().st_mode & 0o777, 0o644)

    def test_symlinked_config_refuses_before_touching_its_destination(self):
        path = self.root / boot.CONFIG.relative_to('/')
        path.parent.mkdir(parents=True)
        other = self.root / 'foreign'; other.write_bytes(b'FOREIGN')
        path.symlink_to(other)
        with patch.object(boot.bootstrap, 'validate'), self.assertRaisesRegex(ValueError, 'PATH_CONFLICT'):
            boot.config(self.folder, self.root)
        self.assertEqual(other.read_bytes(), b'FOREIGN')

    def test_exact_token_requires_policy_bank_and_one_existing_keyslot(self):
        self.assertEqual(boot.selected_token(metadata(token()), PUBLIC), '0')
        for change in ({'tpm2-pcrs': [7]}, {'tpm2_pubkey_pcrs': [7]}, {'tpm2_pubkey': 'OTHER'},
                       {'tpm2-pcr-bank': 'sha1'}, {'tpm2-pin': True}, {'tpm2_pcrlock': True},
                       {'tpm2_pubkey_ref': 'OTHER'}, {'keyslots': ['9']}, {'keyslots': []},
                       {'keyslots': ['1', '0']}, {'tpm2-blob': ''}, {'tpm2-policy-hash': ''}):
            value = metadata(token()); value['tokens']['0'].update(change)
            with self.subTest(change=change):
                self.assertIsNone(boot.selected_token(value, PUBLIC))

    def test_ambiguous_signed_or_final_tokens_refuse(self):
        for public in (PUBLIC, None):
            with self.subTest(public=public), self.assertRaisesRegex(ValueError, 'TOKEN_AMBIGUOUS'):
                boot.selected_token(metadata(token(public), token(public, slot='2')), public)

    def test_final_token_is_pcr7_only_without_signed_policy_or_pin(self):
        self.assertEqual(boot.selected_token(metadata(token(None))), '0')
        self.assertIsNone(boot.selected_token(metadata(token())))
        for change in ({'tpm2_pubkey_pcrs': [11]}, {'tpm2_pubkey': 'OTHER'}, {'tpm2-pin': True},
                       {'tpm2_pcrlock': True}, {'tpm2-pcr-bank': 'sha1'}):
            value = metadata(token(None)); value['tokens']['0'].update(change)
            with self.subTest(change=change):
                self.assertIsNone(boot.selected_token(value))

    def test_target_uuid_mismatch_or_regular_file_refuses_before_secret_read(self):
        for block, observed in ((False, b'fixture-target-uuid'), (True, b'wrong-device')):
            with self.subTest(block=block), self.target(), \
                    patch.object(Path, 'is_block_device', return_value=block), \
                    patch.object(boot.bootstrap, 'native', return_value=observed), \
                    patch.object(boot.bootstrap, 'inputs', side_effect=AssertionError('secret read')):
                with self.assertRaises(ValueError):
                    boot.enroll(self.folder, '/dev/fixture')

    def test_unsigned_or_wrong_key_uki_refuses_before_native_enrollment(self):
        self.policy_files()
        for public, signature in ((b'OTHER', None), (PUBLIC, {'sha256': [{'pcrs': [7], 'sig': 'OTHER'}]})):
            self.images(public, signature)
            with self.subTest(public=public), self.target(), \
                    patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata())), \
                    patch.object(boot.bootstrap, 'inputs', side_effect=AssertionError('secret read')):
                with self.assertRaises(ValueError):
                    boot.enroll(self.folder, '/dev/fixture')
            self.assertFalse(any(a[0] == 'systemd-cryptenroll' for a in self.commands))

    def test_preboot_enrollment_uses_memfd_and_preserves_recovery_slot(self):
        self.policy_files(); self.images()
        with self.target(), patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(), metadata(token()))), \
                patch.object(boot.bootstrap, 'inputs', return_value=({}, {'luks_passphrase': SECRET})):
            boot.enroll(self.folder, '/dev/fixture')
        argv = next(a for a in self.commands if a[0] == 'systemd-cryptenroll')
        self.assertIn('--tpm2-pcrs=', argv)
        self.assertIn('--tpm2-public-key-pcrs=11', argv)
        self.assertFalse(any(a.startswith('--wipe-slot') for a in argv))
        self.assert_fd_closed()

    def test_preboot_resume_reuses_exact_token_without_reading_secret(self):
        self.policy_files(); self.images()
        with self.target(), patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(token()))), \
                patch.object(boot.bootstrap, 'inputs', side_effect=AssertionError('secret read')):
            boot.enroll(self.folder, '/dev/fixture')
        self.assertFalse(any(a[0] == 'systemd-cryptenroll' for a in self.commands))

    def test_foreign_token_is_preserved_even_beside_our_exact_token(self):
        self.policy_files(); self.images()
        for before in (metadata(token(None)), metadata(token(), token(None, '2'))):
            with self.subTest(before=before), self.target(), \
                    patch.object(boot.bootstrap, 'native', side_effect=self.provider(before)), \
                    patch.object(boot.bootstrap, 'inputs', side_effect=AssertionError('secret read')):
                with self.assertRaisesRegex(ValueError, 'FOREIGN_BOOT_TOKEN_PRESERVED'):
                    boot.enroll(self.folder, '/dev/fixture')

    def test_native_enrollment_cannot_claim_success_without_expected_token(self):
        self.policy_files(); self.images()
        with self.target(), patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(), metadata())), \
                patch.object(boot.bootstrap, 'inputs', return_value=({}, {'luks_passphrase': SECRET})):
            with self.assertRaisesRegex(ValueError, 'NATIVE_ENROLLMENT_UNPROVEN'):
                boot.enroll(self.folder, '/dev/fixture')
        self.assert_fd_closed()

    def test_recovery_slot_change_is_reported_after_native_enrollment(self):
        self.policy_files(); self.images()
        after = metadata(token()); del after['keyslots']['0']
        with self.target(), patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(), after)), \
                patch.object(boot.bootstrap, 'inputs', return_value=({}, {'luks_passphrase': SECRET})):
            with self.assertRaisesRegex(ValueError, 'BOOT_RECOVERY_SLOT_CHANGED'):
                boot.enroll(self.folder, '/dev/fixture')

    def test_finish_requires_native_secure_boot_and_setup_mode_off(self):
        for name, value in (('SecureBoot', 0), ('SetupMode', 1)):
            self.efi_value(name, value)
            with self.subTest(name=name), self.target(), \
                    patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(token()))), \
                    patch.object(boot.bootstrap, 'inputs', side_effect=AssertionError('secret read')):
                with self.assertRaisesRegex(ValueError, 'SECURE_BOOT_REQUIRED'):
                    boot.finish(self.folder, '/dev/fixture')
            self.assertEqual([a[0] for a in self.commands], ['cryptsetup'])
            self.efi_value(name, 1 if name == 'SecureBoot' else 0)

    def test_finish_replaces_signed_policy_with_final_pcr7_and_preserves_recovery(self):
        self.policy_files()
        with self.target(), patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(token()), metadata(token(None, '2')))), \
                patch.object(boot.bootstrap, 'inputs', return_value=({}, {'luks_passphrase': SECRET})):
            boot.finish(self.folder, '/dev/fixture')
        argv = next(a for a in self.commands if a[0] == 'systemd-cryptenroll')
        self.assertIn('--tpm2-pcrs=7:sha256', argv)
        self.assertIn('--tpm2-public-key=', argv)
        self.assertIn('--wipe-slot=tpm2', argv)
        self.assertNotIn('--wipe-slot=all', argv)
        self.assert_fd_closed()

    def test_finish_resume_does_not_reenroll_or_read_secret(self):
        self.policy_files()
        with self.target(), patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(token(None)))), \
                patch.object(boot.bootstrap, 'inputs', side_effect=AssertionError('secret read')):
            boot.finish(self.folder, '/dev/fixture')
        self.assertFalse(any(a[0] == 'systemd-cryptenroll' for a in self.commands))

    def test_finish_failure_preserves_error_and_closes_memfd_without_further_mutation(self):
        self.policy_files()
        with self.target(), patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(token()), failure=True)), \
                patch.object(boot.bootstrap, 'inputs', return_value=({}, {'luks_passphrase': SECRET})):
            with self.assertRaises(ValueError):
                boot.finish(self.folder, '/dev/fixture')
        self.assertEqual(sum(a[0] == 'systemd-cryptenroll' for a in self.commands), 1)
        self.assert_fd_closed()

    def test_finish_cannot_accept_unremoved_signed_policy_or_missing_recovery(self):
        self.policy_files()
        for after in (metadata(token()), metadata(token(), token(None, '2')),
                      {'tokens': metadata(token(None))['tokens'], 'keyslots': {'1': {'type': 'luks2'}}}):
            with self.subTest(after=after), self.target(), \
                    patch.object(boot.bootstrap, 'native', side_effect=self.provider(metadata(token()), after)), \
                    patch.object(boot.bootstrap, 'inputs', return_value=({}, {'luks_passphrase': SECRET})):
                with self.assertRaises(ValueError):
                    boot.finish(self.folder, '/dev/fixture')

    def test_cli_withholds_provider_values_and_invalid_pe_tracebacks(self):
        for error in (ValueError(SECRET), struct.error(SECRET), subprocess.SubprocessError(SECRET)):
            output = io.StringIO()
            with patch.object(boot.os, 'geteuid', return_value=0), \
                    patch.object(boot, 'enroll', side_effect=error), contextlib.redirect_stderr(output):
                self.assertEqual(boot.main(['enroll', str(self.folder), '/dev/fixture']), 2)
            self.assertNotIn(SECRET, output.getvalue())
            self.assertEqual(output.getvalue(), 'PAIRED_BOOT=FAIL (native policy/target required; values withheld)\n')


class PostbootDispatch(unittest.TestCase):
    def run_dispatch(self, *, paired=True, secure=True, status=0, answer=''):
        with tempfile.TemporaryDirectory(prefix='postboot-dispatch-') as temporary:
            root = Path(temporary)
            credentials = root / 'credentials'; credentials.mkdir()
            if paired:
                (credentials / 'recovery-view.json').write_text('{}')
            # Substitute only the unavailable block-device predicate in this
            # shell fixture. Real target/device binding is covered above.
            text = (ROOT / 'scripts/installer/postboot.sh').read_text()
            function = 'tpm_enroll() {' + text.split('tpm_enroll() {', 1)[1].split('\npayloads()', 1)[0]
            function = function.replace('[[ -b $device ]]', '[[ $device == /dev/fixture ]]')
            script = f'''set -Eeuo pipefail
STATE={shlex.quote(str(root))}
REPO={shlex.quote(str(ROOT))}
ARCH_BLUEPRINT_CREDENTIALS_DIR={shlex.quote(str(credentials))}
say() {{ :; }}
fail() {{ exit 47; }}
done_step() {{ touch "$STATE/done"; }}
tpm_token_ok() {{ return 1; }}
secure_boot_active() {{ return {0 if secure else 1}; }}
sudo() {{
    case "$1:$2" in
        cryptsetup:status) echo '  device: /dev/fixture' ;;
        blkid:*) echo crypto_LUKS ;;
        python3:*) printf '%s\\n' "$2" "$3" > "$STATE/dispatch"; return {status} ;;
        cryptsetup:luksDump) echo systemd-tpm2 ;;
        *) return 99 ;;
    esac
}}
{function}
tpm_enroll
'''
            result = subprocess.run(['bash', '-c', script], input=answer, text=True, capture_output=True)
            dispatched = (root / 'dispatch').read_text().splitlines() if (root / 'dispatch').exists() else []
            return result, dispatched, (root / 'done').exists()

    def test_paired_finish_has_no_confirmation_but_legacy_keeps_its_gate(self):
        result, dispatched, done = self.run_dispatch()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(Path(dispatched[0]).name, 'paired_boot.py')
        self.assertEqual(dispatched[1], 'finish')
        self.assertTrue(done)
        result, dispatched, done = self.run_dispatch(paired=False, answer='TPM\n')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(Path(dispatched[0]).name, 'bootstrap.py')
        self.assertEqual(dispatched[1], 'enroll')
        self.assertTrue(done)
        result, dispatched, done = self.run_dispatch(paired=False, answer='NO\n')
        self.assertEqual(result.returncode, 47)
        self.assertEqual(dispatched, [])
        self.assertFalse(done)

    def test_secure_boot_failure_blocks_both_dispatch_paths(self):
        for paired in (True, False):
            with self.subTest(paired=paired):
                result, dispatched, done = self.run_dispatch(paired=paired, secure=False, answer='TPM\n')
                self.assertEqual(result.returncode, 47)
                self.assertEqual(dispatched, [])
                self.assertFalse(done)

    def test_native_failure_never_creates_postboot_success_checkpoint(self):
        result, dispatched, done = self.run_dispatch(status=71)
        self.assertEqual(result.returncode, 71)
        self.assertEqual(dispatched[1], 'finish')
        self.assertFalse(done)


if __name__ == '__main__':
    unittest.main()
