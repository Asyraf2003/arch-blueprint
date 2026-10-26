#!/usr/bin/env python3
"""New installer seam: native age/Git; synthetic owners, no device or host apply."""
import importlib.util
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
import bootstrap
import paired_opening as paired
import recovery_consumer as consumer
import recovery_kit as kit
import phone_boot_key


def fixture(name):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


owners = fixture('native-recovery-inputs')
native = owners.native


class Consumer(owners.InputOwners):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(prefix='consumer-opening-')
        cls.addClassCleanup(cls.temporary.cleanup)
        cls.fallback = Path(cls.temporary.name) / 'emergency'
        opening = fixture('native-recovery-opening')
        phrase = secrets.token_urlsafe(24)
        code, transcript, _ = opening.tty([opening.SCRIPT, 'enroll', '--opening', cls.fallback], [phrase] * 3)
        if code or b'OUTER_OPENING=ENROLLED' not in transcript:
            raise AssertionError('Synthetic emergency enrollment failed; transcript withheld')

    def setUp(self):
        super().setUp()
        self.emergency = self.root / 'emergency'
        shutil.copytree(self.fallback, self.emergency)
        self.pair = self.root / 'paired'
        fallback_hash = kit.sha(self.emergency / 'manifest.json')
        self.pair_hash = paired.enroll(self.pair, self.emergency, fallback_hash)
        pair = paired.inspect(self.pair, self.pair_hash)
        self.recipients = [pair['recipient'], pair['emergency_recipient']]
        # All inner owners use this fixture's native identity, independently of
        # the outer routine key. Old source inputs deliberately differ.
        shutil.copyfile(self.keys[0], self.stage / 'credentials/inputs/vault/identity.txt')
        self.all_sealed()
        self.create()
        self.store = self.root / 'store'
        kit.promote(self.candidate, self.pair / 'identity.txt', self.store, self.ctx)
        self.code = self.private_source
        native(['git', '-C', str(self.code), 'remote', 'add', 'origin', consumer.PRIVATE_URL])
        (self.code / '.gitignore').write_text('checkouts/\n')
        self.runtime = native(['git', '-C', str(ROOT), 'rev-parse', 'HEAD']).decode().strip()
        self.mapping = {'schema': 1, 'installer': {'connected': True, 'entrypoint': 'install', 'revision': self.runtime},
                        'vault': {'connected': True, 'revision': self.ctx['revisions']['vault']}}
        (self.code / 'recovery-map.json').write_bytes(kit.encoded(self.mapping))
        (self.code / 'inputs').mkdir()
        (self.code / 'inputs/credentials.json').write_text('{"legacy":"DUMMY_OLD_SOURCE_INPUT"}')
        self.profile = {'schema': 1, 'paired': str(self.pair), 'paired_manifest_sha256': self.pair_hash,
                        'emergency': str(self.emergency), 'emergency_manifest_sha256': fallback_hash,
                        'kit': {'context': self.ctx, 'sha256': kit.sha(self.candidate), 'store': str(self.store)}}
        (self.code / consumer.PROFILE).write_bytes(kit.encoded(self.profile))
        self.commit_policy()
        self.base = self.root / 'inputs-cache'

    def commit_policy(self):
        native(['git', '-C', str(self.code), 'add', '.'])
        native(['git', '-C', str(self.code), '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid',
                '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Synthetic recovery selection'])

    def prepare(self):
        return consumer.prepare(self.code, ROOT, fetch_phone=False, base=self.base, vault_source=self.repo)

    def test_complete_inputs_are_private_outside_git_and_code_is_separate(self):
        view = self.prepare()
        marker = consumer.validate_view(view, ROOT)
        self.assertNotEqual(marker['private_revision'], self.ctx['revisions']['credentials'])
        self.assertNotEqual(marker['runtime_revision'], self.ctx['revisions']['blueprint'])
        self.assertFalse((view / '.git').exists())
        self.assertEqual(kit.decode((view / 'inputs/credentials.json').read_bytes()), self.credentials)
        self.assertEqual((view / 'inputs/keyring/files/login.keyring').read_bytes(), self.cipher)
        self.assertEqual((view / 'files/projects/dummy/.env').read_bytes(), b'DUMMY_PROJECT_ENV=1\n')
        for path in (view, *view.rglob('*')):
            self.assertEqual(path.stat().st_mode & 0o077, 0)
        copied = consumer.view_code(view, marker)
        self.assertEqual((copied / 'inputs/credentials.json').read_text(), '{"legacy":"DUMMY_OLD_SOURCE_INPUT"}')
        before = (view / 'inputs/credentials.json').stat().st_ino
        self.assertEqual(self.prepare(), view)
        self.assertEqual((view / 'inputs/credentials.json').stat().st_ino, before)

    def test_tampered_input_and_private_code_preserve_original_snapshot(self):
        view = self.prepare()
        target = view / 'inputs/recovery/ssh_key'
        target.write_bytes(b'DUMMY_LOCAL_DRIFT')
        with self.assertRaisesRegex(kit.KitError, 'RECOVERY_VIEW_CHANGED'):
            self.prepare()
        self.assertEqual(target.read_bytes(), b'DUMMY_LOCAL_DRIFT')
        (self.code / 'start').write_text('raise RuntimeError("UNREVIEWED")')
        with self.assertRaises(kit.KitError):
            self.prepare()

    def test_wrong_hash_and_incomplete_owner_selection_do_not_materialize(self):
        for field, value in (('sha256', '0' * 64), ('context', {**self.ctx, 'required_owners': ['vault']})):
            path = self.code / consumer.PROFILE
            profile = {**self.profile, 'kit': {**self.profile['kit'], field: value}}
            path.write_bytes(kit.encoded(profile)); self.commit_policy()
            with self.assertRaises(kit.KitError):
                self.prepare()
            self.assertFalse(self.base.exists())

    def test_materialize_refuses_corruption_wrong_selection_and_existing_destination(self):
        output = self.root / 'new-owners'
        with self.assertRaisesRegex(kit.KitError, 'ARCHIVE_SELECTION_MISMATCH'):
            kit.materialize(self.candidate, self.pair / 'identity.txt', self.ctx, output, '0' * 64)
        self.assertFalse(output.exists())
        broken = self.root / 'broken.age'; broken.write_bytes(self.candidate.read_bytes()[:-16])
        with self.assertRaisesRegex(kit.KitError, 'AGE_OPERATION_FAILED'):
            kit.materialize(broken, self.pair / 'identity.txt', self.ctx, output, kit.sha(broken))
        self.assertFalse(output.exists())
        kit.materialize(self.candidate, self.pair / 'identity.txt', self.ctx, output, kit.sha(self.candidate))
        before = (output / 'credentials/inputs/credentials.json').stat().st_ino
        with self.assertRaisesRegex(kit.KitError, 'MATERIALIZED_OUTPUT_EXISTS'):
            kit.materialize(self.candidate, self.pair / 'identity.txt', self.ctx, output, kit.sha(self.candidate))
        self.assertEqual((output / 'credentials/inputs/credentials.json').stat().st_ino, before)

    def test_missing_emergency_capsule_refuses_local_plan_before_materialization(self):
        shutil.rmtree(self.emergency)
        with self.assertRaisesRegex(kit.KitError, 'RECOVERY_PHONE_REQUIRED'):
            self.prepare()
        self.assertFalse(self.base.exists())

    def test_cold_stage_and_relocation_keep_snapshot_and_separate_openers(self):
        view = self.prepare()
        target = self.root / 'target'
        staged = bootstrap.stage(target, view, ROOT)
        opening = target / 'var/lib/arch-blueprint-install/recovery-openings'
        self.assertFalse((staged / '.git').exists())
        self.assertEqual(kit.sha(opening / 'device-v1/identity.txt'), kit.sha(self.pair / 'identity.txt'))
        shutil.rmtree(self.pair)
        self.assertEqual(bootstrap.stage(target, self.root / 'missing-new-clone', ROOT), staged)
        home = self.root / 'target-home'; home.mkdir()
        relocated = home / '.local/state/arch-blueprint/recovery-inputs/installed/credentials'
        code = home / 'projects/arch-credentials'
        consumer.user_parents(home, relocated, os.getuid(), os.getgid())
        consumer.copy_view(staged, relocated, code, ROOT)
        consumer.deliver_openings(staged, opening, home, os.getuid(), os.getgid(), ROOT)
        delivered = home / '.local/share/arch-blueprint/recovery'
        paired.verify(delivered / 'device-v1', self.pair_hash)
        self.assertEqual(kit.current(delivered / 'kit-v1')['archive_sha256'], self.profile['kit']['sha256'])
        for parent in (home / '.local/share', home / '.local/state/arch-blueprint/recovery-inputs'):
            self.assertEqual(parent.stat().st_uid, os.getuid())
        consumer.deliver_openings(staged, opening, home, os.getuid(), os.getgid(), ROOT)

    def test_interrupted_opening_stage_repairs_only_missing_owned_output(self):
        view = self.prepare()
        target = self.root / 'target'
        with patch.object(consumer, 'stage_openings', side_effect=OSError('Synthetic interruption')):
            with self.assertRaises(OSError):
                bootstrap.stage(target, view, ROOT)
        self.assertTrue((target / 'var/lib/arch-blueprint-install/credentials/recovery-view.json').is_file())
        bootstrap.stage(target, view, ROOT)
        self.assertTrue((target / 'var/lib/arch-blueprint-install/recovery-openings/device-v1/manifest.json').is_file())

    def test_power_loss_during_opening_stage_leaves_no_partial_final_directory(self):
        view = self.prepare()
        destination = self.root / 'new-openings'
        driver = '''import os,sys
from pathlib import Path
sys.path.insert(0,sys.argv[1])
import recovery_consumer as c
native=c.paired.publish
def interrupted(*args,**kwargs):
    native(*args,**kwargs)
    os._exit(77)
c.paired.publish=interrupted
c.stage_openings(Path(sys.argv[2]),Path(sys.argv[3]),Path(sys.argv[4]))
'''
        result = subprocess.run([sys.executable, '-B', '-c', driver, str(ROOT / 'scripts/installer'),
                                 str(view), str(destination), str(ROOT)], capture_output=True)
        self.assertEqual(result.returncode, 77)
        self.assertFalse(destination.exists())
        consumer.stage_openings(view, destination, ROOT)
        self.assertEqual(kit.current(destination / 'kit-v1')['archive_sha256'], self.profile['kit']['sha256'])

    def test_power_loss_during_delivery_cannot_publish_partial_key_bytes(self):
        view = self.prepare()
        staged = self.root / 'staged'; consumer.stage_openings(view, staged, ROOT)
        home = self.root / 'home'; home.mkdir()
        driver = '''import os,sys
from pathlib import Path
sys.path.insert(0,sys.argv[1])
import recovery_consumer as c
def interrupted(incoming,outgoing,*args):
    outgoing.write(incoming.read(8));outgoing.flush();os.fsync(outgoing.fileno())
    os._exit(77)
c.shutil.copyfileobj=interrupted
c.deliver_openings(Path(sys.argv[2]),Path(sys.argv[3]),Path(sys.argv[4]),os.getuid(),os.getgid(),Path(sys.argv[5]))
'''
        result = subprocess.run([sys.executable, '-B', '-c', driver, str(ROOT / 'scripts/installer'),
                                 str(view), str(staged), str(home), str(ROOT)], capture_output=True)
        self.assertEqual(result.returncode, 77)
        target = home / '.local/share/arch-blueprint/recovery'
        self.assertEqual(list((target / 'device-v1').iterdir()), [])
        consumer.deliver_openings(view, staged, home, os.getuid(), os.getgid(), ROOT)
        paired.verify(target / 'device-v1', self.pair_hash)
        self.assertEqual(kit.current(target / 'kit-v1')['archive_sha256'], self.profile['kit']['sha256'])

    def test_atomic_directory_publish_preserves_an_existing_empty_destination(self):
        source, destination = self.root / 'source', self.root / 'foreign-empty'
        source.mkdir();destination.mkdir()
        (source / 'data').write_bytes(b'DUMMY_COPY')
        with self.assertRaises(FileExistsError):
            consumer.publish_directory(source, destination)
        self.assertEqual(list(destination.iterdir()), [])
        self.assertEqual((source / 'data').read_bytes(), b'DUMMY_COPY')

    def test_iso_preflight_gets_private_revision_from_non_git_input_view(self):
        view = self.prepare()
        expected = consumer.validate_view(view, ROOT)['private_revision']
        body = '''set -Eeuo pipefail
REPO=$1
source "$REPO/scripts/installer/common.sh"
source "$REPO/scripts/installer/iso.sh"
ARCH_BLUEPRINT_CREDENTIALS_DIR=$2
fail() { echo PREFLIGHT_REFUSED >&2; exit 81; }
check_operator_input
[[ $ISO_CREDENTIALS_REVISION == "$3" ]]
'''
        result = subprocess.run(['bash', '-c', body, 'fixture', str(ROOT), str(view), expected], capture_output=True)
        self.assertEqual(result.returncode, 0, 'Non-Git private preflight failed; values withheld')
        self.assertEqual(result.stdout, b'')

    def test_phone_local_boot_reader_is_pinned_and_never_displays_without_tty(self):
        phone = self.root / 'phone'; phone.mkdir(mode=0o700)
        paired.publish(self.pair, phone / 'device-v1', self.pair_hash)
        receipt = kit.promote(self.candidate, self.pair / 'identity.txt', phone / 'kit-v1', self.ctx)
        self.assertTrue(phone_boot_key.publish(phone, self.ctx, receipt))
        native(['git', 'init', '-q', str(self.root / 'unrelated-git')])
        command = [sys.executable, '-B', str(phone / 'boot-key.py')]
        result = subprocess.run(command, capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn(self.credentials['identity']['luks_passphrase'].encode(), result.stdout + result.stderr)
        later = self.root / 'later.age'
        kit.create(self.stage, self.ctx, self.recipients, later)
        kit.promote(later, self.pair / 'identity.txt', phone / 'kit-v1', self.ctx)
        latest = (phone / 'kit-v1/latest.json').read_bytes()
        self.assertNotEqual(kit.current(phone / 'kit-v1'), receipt)
        opening = fixture('native-recovery-opening')
        code, transcript, _ = opening.tty([phone / 'boot-key.py'], [])
        self.assertEqual(code, 0, 'Native local display failed; transcript withheld')
        self.assertIn(self.credentials['identity']['luks_passphrase'].encode(), transcript)
        self.assertEqual((phone / 'kit-v1/latest.json').read_bytes(), latest)
        self.assertEqual(list(phone.glob('.boot-input-*')), [])
        selection = kit.decode((phone / 'phone-kit-selection.json').read_bytes())
        reader = phone / 'kit-reader' / selection['reader_sha256'] / 'recovery_kit.py'
        reader.write_text('DUMMY_LOCAL_DRIFT')
        code, transcript, _ = opening.tty([phone / 'boot-key.py'], [])
        self.assertNotEqual(code, 0)
        self.assertNotIn(self.credentials['identity']['luks_passphrase'].encode(), transcript)
        with self.assertRaisesRegex(kit.KitError, 'PHONE_BOOT_READER_CONFLICT'):
            phone_boot_key.publish(phone, self.ctx, receipt)


if __name__ == '__main__':
    # Parent cases already have accepted proof; run only the new consumer seam.
    suite = unittest.TestSuite(Consumer(name) for name in Consumer.__dict__ if name.startswith('test_'))
    raise SystemExit(not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful())
