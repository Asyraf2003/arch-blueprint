#!/usr/bin/env python3
"""Routine paired-key proof: native age, no live input or device connection."""
import importlib.util
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts/installer'))
import paired_opening as paired
import recovery_kit as kit
import recovery_opening as emergency
from phone_recovery_peer import client_key

spec = importlib.util.spec_from_file_location('opening_tty_fixture', Path(__file__).with_name('native-recovery-opening.py'))
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)


class PairedOpening(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(prefix='native-paired-opening-')
        cls.addClassCleanup(cls.temporary.cleanup)
        cls.root = Path(cls.temporary.name)
        cls.fallback = cls.root / 'emergency'
        cls.phrase = secrets.token_urlsafe(24)
        code, output, _ = fixture.tty([fixture.SCRIPT, 'enroll', '--opening', cls.fallback], [cls.phrase] * 3)
        if code or b'OUTER_OPENING=ENROLLED' not in output:
            raise AssertionError('dummy native emergency enrollment failed; transcript withheld')
        cls.emergency_hash = kit.sha(cls.fallback / 'manifest.json')
        cls.original = cls.root / 'routine'
        # Any wrapper TTY request on this ordinary path is a regression.
        with patch.object(emergency, 'local_tty', side_effect=AssertionError('routine path requested input')):
            cls.expected = paired.enroll(cls.original, cls.fallback, cls.emergency_hash)

    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='case-', dir=self.root)
        self.addCleanup(temporary.cleanup)
        self.case = Path(temporary.name)
        self.folder = self.case / 'routine'
        shutil.copytree(self.original, self.folder)

    def test_cli_opens_without_stdin_tty_or_passphrase_and_keeps_fallback_separate(self):
        result = subprocess.run([sys.executable, '-B', str(ROOT / 'scripts/installer/paired_opening.py'),
                                 'verify', '--paired', str(self.folder), '--expected-manifest', self.expected],
                                stdin=subprocess.DEVNULL, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, 0)
        self.assertIn(b'PAIRED_OPENING=VERIFIED', result.stdout)
        self.assertNotIn(b'AGE-SECRET-KEY-', result.stdout + result.stderr)
        self.assertNotIn(self.phrase.encode(), result.stdout + result.stderr)
        value = paired.inspect(self.folder, self.expected)
        self.assertNotEqual(value['recipient'], value['emergency_recipient'])
        self.assertEqual(value['emergency_manifest_sha256'], self.emergency_hash)
        self.assertEqual(kit.sha(self.fallback / 'manifest.json'), self.emergency_hash)

    def test_native_ssh_public_comment_is_data_and_never_bootstrap_code(self):
        key = self.case / 'ssh-client'
        subprocess.run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-C', 'fixture@native-host',
                        '-f', str(key)], check=True, capture_output=True)
        public = subprocess.check_output(['ssh-keygen', '-y', '-f', str(key)]).decode().strip()
        self.assertEqual(client_key(public), ' '.join(public.split()[:2]))
        self.assertEqual(client_key(public + " comment'; shell-text"), ' '.join(public.split()[:2]))
        for invalid in (public + '\n' + public, 'command=other ' + public):
            with self.assertRaisesRegex(kit.KitError, 'PHONE_CLIENT_KEY_INVALID'):
                client_key(invalid)

    def test_same_native_d1_kit_opens_automatically_and_with_emergency_capsule(self):
        value = paired.inspect(self.folder, self.expected)
        stage = self.case / 'staging'
        (stage / 'projects').mkdir(parents=True, mode=0o700)
        (stage / 'projects/dummy.txt').write_text('new routine/emergency recipient composition\n')
        ctx = {'revisions': {'blueprint': '1' * 40, 'credentials': '2' * 40, 'vault': '3' * 40},
               'features': ['projects'], 'required_owners': ['projects']}
        candidate = self.case / 'candidate.age'
        kit.create(stage, ctx, [value['recipient'], value['emergency_recipient']], candidate)
        proof = kit.inspect(candidate, self.folder / 'identity.txt', ctx)
        self.assertIn('projects/dummy.txt', proof['manifest']['files'])
        context = self.case / 'context.json'
        context.write_bytes(kit.encoded(ctx))
        driver = ('import sys,json;from pathlib import Path;sys.path.insert(0,sys.argv[1]);'
                  'import recovery_kit as kit;kit.inspect(Path(sys.argv[2]),Path(sys.argv[3]),'
                  'json.loads(Path(sys.argv[4]).read_text()));print("EMERGENCY_FALLBACK=PASS")')
        code, output, _ = fixture.tty(['-c', driver, ROOT / 'scripts/installer', candidate,
                                       self.fallback / 'identity.age', context], [self.phrase])
        self.assertEqual(code, 0, 'native fallback failed; transcript withheld')
        self.assertIn(b'EMERGENCY_FALLBACK=PASS', output)

    def test_explicit_private_copy_is_verified_and_idempotent(self):
        target = self.case / 'copied-device'
        self.assertEqual(paired.publish(self.folder, target, self.expected), self.expected)
        before = {n: kit.stable((target / n).stat()) for n in paired.FILES}
        paired.verify(target, self.expected)
        paired.publish(self.folder, target, self.expected)
        self.assertEqual(before, {n: kit.stable((target / n).stat()) for n in paired.FILES})
        self.assertTrue(all((target / n).stat().st_mode & 0o077 == 0 for n in paired.FILES))

    def test_existing_different_key_is_never_rotated_or_overwritten(self):
        target = self.case / 'existing'
        paired.publish(self.folder, target, self.expected)
        before = {n: (target / n).read_bytes() for n in paired.FILES}
        different = self.case / 'different'
        expected = paired.enroll(different, self.fallback, self.emergency_hash)
        with self.assertRaisesRegex(kit.KitError, 'PAIRED_OPENING_SELECTION_MISMATCH'):
            paired.publish(different, target, expected)
        with self.assertRaisesRegex(kit.KitError, 'PAIRED_OPENING_DESTINATION_EXISTS'):
            paired.enroll(target, self.fallback, self.emergency_hash)
        self.assertEqual(before, {n: (target / n).read_bytes() for n in paired.FILES})

    def test_unselected_emergency_or_changed_incoming_key_never_enrolls(self):
        target = self.case / 'new'
        with self.assertRaisesRegex(kit.KitError, 'OPENING_SELECTION_MISMATCH'):
            paired.enroll(target, self.fallback, '0' * 64)
        self.assertFalse(target.exists())
        (self.folder / 'identity.txt').write_bytes(b'changed incoming data')
        with self.assertRaisesRegex(kit.KitError, 'PAIRED_OPENING_HASH_MISMATCH'):
            paired.publish(self.folder, target, self.expected)
        self.assertFalse(target.exists())

    def test_native_private_public_binding_is_checked_even_with_rehashed_receipt(self):
        key = self.case / 'other-key'
        subprocess.run(['age-keygen', '-o', str(key)], check=True, capture_output=True)
        shutil.copyfile(key, self.folder / 'identity.txt')
        value = kit.decode((self.folder / 'manifest.json').read_bytes())
        value['files']['identity.txt'] = kit.sha(self.folder / 'identity.txt')
        (self.folder / 'manifest.json').write_bytes(kit.encoded(value))
        with self.assertRaisesRegex(kit.KitError, 'PAIRED_OPENING_NATIVE_IDENTITY_MISMATCH'):
            paired.inspect(self.folder, kit.sha(self.folder / 'manifest.json'))

    def test_git_link_and_broad_permissions_are_refused(self):
        repo = self.case / 'repo'
        subprocess.run(['git', 'init', '-q', str(repo)], check=True, capture_output=True)
        with self.assertRaisesRegex(kit.KitError, 'OUTSIDE_GIT'):
            paired.enroll(repo / 'key', self.fallback, self.emergency_hash)
        path = self.folder / 'identity.txt'
        path.chmod(0o644)
        with self.assertRaisesRegex(kit.KitError, 'PAIRED_OPENING_FILE_INVALID'):
            paired.inspect(self.folder, self.expected)
        path.unlink()
        path.symlink_to(self.original / 'identity.txt')
        with self.assertRaisesRegex(kit.KitError, 'PATH_CONFLICT'):
            paired.inspect(self.folder, self.expected)

    def test_changed_private_copy_never_reserves_target(self):
        target = self.case / 'new'
        original = shutil.copyfile
        def tamper(source, destination, *args, **kwargs):
            result = original(source, destination, *args, **kwargs)
            if Path(destination).name == 'identity.txt':
                Path(destination).write_bytes(b'dummy changed private copy')
            return result
        with patch.object(paired.shutil, 'copyfile', side_effect=tamper):
            with self.assertRaisesRegex(kit.KitError, 'PAIRED_OPENING_HASH_MISMATCH'):
                paired.publish(self.folder, target, self.expected)
        self.assertFalse(target.exists())
        self.assertFalse(list(self.case.glob('.paired-copy-*')))

    def test_failed_publication_preserves_concurrent_replacement(self):
        target = self.case / 'new'
        moved = self.case / 'old-reserved'
        def replace(*args, **kwargs):
            target.rename(moved)
            target.mkdir(mode=0o700)
            (target / 'keep').write_bytes(b'other owner data')
            raise OSError('injected link failure')
        with patch.object(paired.os, 'link', side_effect=replace):
            with self.assertRaises(OSError):
                paired.publish(self.folder, target, self.expected)
        self.assertEqual((target / 'keep').read_bytes(), b'other owner data')

    def test_native_publication_without_hard_links_keeps_private_files_and_refuses_existing(self):
        target = self.case / 'android-copy'
        with patch.object(paired.os, 'link', None):
            paired.publish(self.folder, target, self.expected)
            paired.verify(target, self.expected)
            existing = self.case / 'existing-candidate'
            existing.write_bytes(b'previous')
            with self.assertRaises(FileExistsError):
                kit.publish_exclusive(self.folder / 'identity.txt', existing)
            self.assertEqual(existing.read_bytes(), b'previous')
        for name in paired.FILES:
            self.assertEqual((target / name).stat().st_mode & 0o077, 0)


if __name__ == '__main__':
    result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(PairedOpening))
    print(json.dumps({'paired_opening_cases': result.testsRun, 'result': 'PASS' if result.wasSuccessful() else 'FAIL',
                      'real_devices_or_transport': 'NOT_PROVEN', 'workstation': 'NOT_PROVEN'}))
    raise SystemExit(0 if result.wasSuccessful() else 1)
