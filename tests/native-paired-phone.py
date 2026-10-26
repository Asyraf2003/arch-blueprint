#!/usr/bin/env python3
"""New paired-opening peer over native SFTP; isolated Linux provider, not ADB."""
import importlib.util
import json
import os
from pathlib import Path
import pwd
import re
import secrets
import select
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest
import uuid

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts/installer'))
import paired_opening as paired
import recovery_kit as kit
from recovery_phone import sftp_quote

spec = importlib.util.spec_from_file_location('capsule_fixture', Path(__file__).with_name('native-recovery-opening.py'))
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)


def native(args):
    result = subprocess.run(args, stdin=subprocess.DEVNULL, capture_output=True, timeout=15)
    if result.returncode:
        raise AssertionError('native paired-peer provider failed; output withheld')
    return result.stdout


def failure_tag(process):
    if process.poll() is not None:
        _, stderr = process.communicate(timeout=3)
        failure = re.search(rb'PAIRED_PHONE=FAIL \(([A-Za-z0-9_]+)\); values withheld', stderr)
        if failure:
            return failure[1].decode()
    return 'not-ready'


class NativePairedPhone(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Native sshd StrictModes requires a private ancestor in the NSS home.
        base = Path(pwd.getpwuid(os.geteuid()).pw_dir) / '.cache'
        base.mkdir(exist_ok=True, mode=0o700)
        cls.temporary = tempfile.TemporaryDirectory(prefix='paired-peer-proof-', dir=base)
        cls.addClassCleanup(cls.temporary.cleanup)
        cls.root = Path(cls.temporary.name)
        cls.emergency = cls.root / 'emergency'
        phrase = secrets.token_urlsafe(24)
        code, output, _ = fixture.tty([fixture.SCRIPT, 'enroll', '--opening', cls.emergency], [phrase] * 3)
        if code or b'OUTER_OPENING=ENROLLED' not in output:
            raise AssertionError('native dummy capsule setup failed; transcript withheld')
        cls.emergency_hash = kit.sha(cls.emergency / 'manifest.json')
        cls.pair = cls.root / 'paired'
        cls.pair_hash = paired.enroll(cls.pair, cls.emergency, cls.emergency_hash)
        cls.kit_context = {'revisions': {'blueprint':'1'*40,'credentials':'2'*40,'vault':'3'*40},
                           'features':['drive','keyring','projects','vault'], 'required_owners':sorted(kit.OWNERS)}
        staging=cls.root/'kit-staging';staging.mkdir(mode=0o700)
        for owner in kit.OWNERS:
            (staging/owner).mkdir(mode=0o700);(staging/owner/'dummy.bin').write_bytes(b'DUMMY_NATIVE_KIT_'+owner.encode())
        selected=paired.inspect(cls.pair,cls.pair_hash)
        cls.candidate=cls.root/'kit.age'
        kit.create(staging,cls.kit_context,[selected['recipient'],selected['emergency_recipient']],cls.candidate)
        cls.kit_hash=kit.sha(cls.candidate)
        cls.clients = []
        for name in ('first-client', 'new-pc-client', 'wrong-host'):
            path = cls.root / name
            native(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', str(path)])
            cls.clients.append(path)

    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='case-', dir=self.root)
        self.addCleanup(temporary.cleanup)
        self.case = Path(temporary.name)
        self.phone = self.case / 'phone'

    def start(self, mode='push', client=0, ttl=20, kit_hash=''):
        with socket.socket() as probe:
            probe.bind(('127.0.0.1', 0));port = probe.getsockname()[1]
        session = uuid.uuid4().hex
        client_public = native(['ssh-keygen', '-y', '-f', str(self.clients[client])]).decode().strip()
        process = subprocess.Popen([sys.executable, '-B', str(ROOT / 'scripts/installer/phone_recovery_peer.py'),
                    '--root', str(self.phone), '--client-public-key', client_public,
                    '--paired-sha256', self.pair_hash, '--emergency-sha256', self.emergency_hash,
                    '--session', session, '--mode', mode, '--port', str(port), '--ttl', str(ttl),
                    '--kit-sha256', kit_hash],
                    stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        def cleanup():
            if process.poll() is None:
                process.terminate()
            try:
                process.communicate(timeout=6)
            except subprocess.TimeoutExpired:
                process.kill();process.communicate(timeout=3)
        self.addCleanup(cleanup)
        deadline = time.monotonic() + 8
        ready = False
        while time.monotonic() < deadline:
            if select.select([process.stdout], [], [], .2)[0]:
                line = process.stdout.readline()
                if line.startswith(b'PHONE_FINGERPRINT='):
                    ready = True;break
                if not line and process.poll() is not None:
                    break
        if not ready:
            self.fail('native peer did not start: ' + failure_tag(process) + '; transcript withheld')
        # Independent fixture-owner source, never ssh-keyscan self-approval.
        public = native(['ssh-keygen', '-y', '-f', str(self.phone / 'transport/host_ed25519')]).decode().strip()
        known = self.case / ('known-' + session)
        known.write_text('fixture-phone ' + public + '\n');known.chmod(0o600)
        return {'process':process,'port':port,'session':session,'client':self.clients[client],'known':known,'public':public}

    def transfer(self, peer, batch, known=None):
        return subprocess.run(['sftp','-F','/dev/null','-P',str(peer['port']),'-i',str(peer['client']),
                    '-o','HostKeyAlias=fixture-phone','-o','UserKnownHostsFile='+str(known or peer['known']),
                    '-o','GlobalKnownHostsFile=/dev/null','-o','StrictHostKeyChecking=yes','-o','IdentityAgent=none',
                    '-o','IdentitiesOnly=yes','-o','BatchMode=yes','-o','ConnectTimeout=3','-b','-',
                    pwd.getpwuid(os.geteuid()).pw_name+'@127.0.0.1'],input=batch.encode(),capture_output=True,timeout=10)

    def checked(self, peer, batch):
        self.assertEqual(self.transfer(peer,batch).returncode,0,'native SFTP failed; output withheld')

    def push(self, peer, corrupt=False):
        batch='mkdir paired\nmkdir emergency\n'
        for source,target,names in ((self.pair,'paired',paired.FILES),(self.emergency,'emergency',fixture.opening.FILES)):
            for name in sorted(names):batch+='put '+sftp_quote(source/name)+' '+target+'/'+name+'\n'
        self.checked(peer,batch)
        inboxes = list(self.phone.glob('.phone-session-*/transfer'))
        self.assertEqual(len(inboxes), 1)
        for owner in ('paired', 'emergency'):
            folder = inboxes[0] / owner
            self.assertEqual(folder.stat().st_mode & 0o077, 0, 'native SFTP directory is not private')
            for path in folder.iterdir():
                self.assertEqual(path.stat().st_mode & 0o077, 0, 'native SFTP file is not private')
        if corrupt:
            bad=self.case/'bad-identity';bad.write_bytes(b'changed transfer bytes')
            self.checked(peer,'put '+sftp_quote(bad)+' paired/identity.txt\n')

    def challenge(self, peer):
        value=paired.inspect(self.pair,self.pair_hash)
        plain=self.case/('probe-'+peer['session']);plain.write_bytes(os.urandom(64));plain.chmod(0o600)
        encrypted=plain.with_suffix('.age')
        native(['age','--recipient',value['recipient'],'--output',str(encrypted),str(plain)])
        marker=self.case/('check-'+peer['session']);marker.write_text(peer['session']+'\n')
        self.checked(peer,'put '+sftp_quote(encrypted)+' challenge.age\nput '+sftp_quote(marker)+' OPENING_CHECK.part\nrename OPENING_CHECK.part OPENING_CHECK\n')
        result=self.case/('result-'+peer['session'])
        deadline=time.monotonic()+8
        while time.monotonic()<deadline:
            if self.transfer(peer,'get result.json '+sftp_quote(result)+'\n').returncode==0:
                value=kit.decode(result.read_bytes())
                self.assertFalse(value['requires_input'])
                self.assertEqual(value['challenge_sha256'],kit.sha(plain))
                self.assertEqual(value['session'],peer['session'])
                return value
            time.sleep(.2)
        self.fail('native peer opening result not available: ' + failure_tag(peer['process']))

    def stop(self,peer):
        marker=self.case/('stop-'+peer['session']);marker.write_text(peer['session']+'\n')
        self.checked(peer,'put '+sftp_quote(marker)+' STOP.part\nrename STOP.part STOP\n')
        stdout,stderr=peer['process'].communicate(timeout=6)
        self.assertEqual(peer['process'].returncode,0,'native peer failed; output withheld')
        self.assertIn(b'PHONE_SESSION=CLOSED',stdout)
        self.assertNotIn(b'AGE-SECRET-KEY-',stdout+stderr)

    def publish_kit(self,peer,context=None):
        request=self.case/('kit-check-'+peer['session'])
        request.write_bytes(kit.encoded({'schema':1,'session':peer['session'],'sha256':self.kit_hash,
                                        'context':context or self.kit_context}))
        self.checked(peer,'put '+sftp_quote(self.candidate)+' kit.age.part\nrename kit.age.part kit.age\n'
                     'put '+sftp_quote(request)+' KIT_CHECK.part\nrename KIT_CHECK.part KIT_CHECK\n')

    def kit_result(self,peer):
        path=self.case/('kit-result-'+peer['session']);deadline=time.monotonic()+8
        while time.monotonic()<deadline:
            if self.transfer(peer,'get kit-result.json '+sftp_quote(path)+'\n').returncode==0:
                return kit.decode(path.read_bytes())
            if peer['process'].poll() is not None:break
            time.sleep(.2)
        self.fail('native kit result not ready: '+failure_tag(peer['process']))

    def test_complete_kit_push_then_fresh_pc_pull_opens_without_input(self):
        first=self.start();self.push(first);self.challenge(first);self.publish_kit(first)
        result=self.kit_result(first);self.assertEqual(result['archive_sha256'],self.kit_hash)
        self.assertFalse(result['requires_input']);self.stop(first)
        second=self.start('pull',client=1)
        pulled=self.case/'fresh-pc-kit.age';self.checked(second,'get kit.age '+sftp_quote(pulled)+'\n')
        self.assertEqual(kit.sha(pulled),self.kit_hash)
        proof=kit.inspect(pulled,self.pair/'identity.txt',self.kit_context)
        self.assertEqual(set(proof['manifest']['context']['required_owners']),kit.OWNERS)
        self.challenge(second);self.publish_kit(second)
        verified=self.kit_result(second);self.assertEqual(verified['status'],'PHONE_KIT_VERIFIED')
        self.stop(second)

    def test_pinned_retained_kit_pull_preserves_newer_phone_current(self):
        first=self.start();self.push(first);self.challenge(first);self.publish_kit(first);self.kit_result(first);self.stop(first)
        selected=kit.current(self.phone/'kit-v1')
        staging=self.case/'later-staging'
        for owner in kit.OWNERS:
            path=staging/owner/'dummy';path.parent.mkdir(parents=True,mode=0o700)
            path.write_bytes(b'DUMMY_LATER_GENERATION')
        later=self.case/'later.age'
        recipient=paired.inspect(self.pair,self.pair_hash)['recipient']
        kit.create(staging,self.kit_context,[recipient],later)
        kit.promote(later,self.phone/'device-v1/identity.txt',self.phone/'kit-v1',self.kit_context)
        latest=(self.phone/'kit-v1/latest.json').read_bytes()
        self.assertNotEqual(kit.current(self.phone/'kit-v1')['archive_sha256'],self.kit_hash)
        peer=self.start('pull',client=1,kit_hash=self.kit_hash)
        pulled=self.case/'retained.age';self.checked(peer,'get kit.age '+sftp_quote(pulled)+'\n')
        self.assertEqual(kit.sha(pulled),self.kit_hash)
        self.challenge(peer);self.publish_kit(peer)
        result=self.kit_result(peer)
        self.assertEqual(result['status'],'PHONE_KIT_VERIFIED')
        self.assertEqual(result['receipt'],selected)
        self.stop(peer)
        self.assertEqual((self.phone/'kit-v1/latest.json').read_bytes(),latest)

    def test_wrong_kit_context_keeps_previous_native_current(self):
        first=self.start();self.push(first);self.challenge(first);self.publish_kit(first);self.kit_result(first);self.stop(first)
        previous=kit.current(self.phone/'kit-v1')
        second=self.start();self.push(second);self.challenge(second)
        wrong={**self.kit_context,'features':['changed-selection']};self.publish_kit(second,wrong)
        stdout,stderr=second['process'].communicate(timeout=8)
        self.assertNotEqual(second['process'].returncode,0)
        self.assertEqual(kit.current(self.phone/'kit-v1'),previous)
        self.assertNotIn(b'AGE-SECRET-KEY-',stdout+stderr)

    def test_push_then_new_pc_pull_opens_without_phrase_and_preserves_phone_pin(self):
        first=self.start();self.push(first);self.challenge(first);self.stop(first)
        paired.verify(self.phone/'device-v1',self.pair_hash)
        second=self.start('pull',client=1)
        self.assertEqual(first['public'],second['public'])
        fresh=self.case/'fresh-pc';fresh.mkdir(mode=0o700)
        batch=''
        for name in paired.FILES:batch+='get paired/'+name+' '+sftp_quote(fresh/name)+'\n'
        self.checked(second,batch)
        for path in fresh.iterdir():path.chmod(0o600)
        paired.verify(fresh,self.pair_hash)
        self.challenge(second);self.stop(second)
        self.assertFalse(list(self.phone.glob('.phone-session-*')))

    def test_wrong_ssh_host_pin_blocks_transfer_before_any_routine_key_is_installed(self):
        peer=self.start(ttl=3)
        wrong=self.case/'wrong-known'
        wrong.write_text('fixture-phone '+self.clients[2].with_suffix('.pub').read_text())
        self.assertNotEqual(self.transfer(peer,'pwd\n',known=wrong).returncode,0)
        self.assertFalse((self.phone/'device-v1').exists())
        stdout,_=peer['process'].communicate(timeout=7)
        self.assertIn(b'PHONE_SESSION=CLOSED',stdout)
        self.assertFalse(list(self.phone.glob('.phone-session-*')))

    def test_changed_key_in_transfer_is_rejected_without_publishing_receiver(self):
        peer=self.start();self.push(peer,corrupt=True)
        marker=self.case/'bad-check';marker.write_text(peer['session']+'\n')
        self.checked(peer,'put '+sftp_quote(marker)+' OPENING_CHECK.part\nrename OPENING_CHECK.part OPENING_CHECK\n')
        stdout,stderr=peer['process'].communicate(timeout=7)
        self.assertNotEqual(peer['process'].returncode,0)
        self.assertIn(b'PAIRED_OPENING_HASH_MISMATCH',stderr)
        self.assertNotIn(b'AGE-SECRET-KEY-',stdout+stderr)
        self.assertFalse((self.phone/'device-v1').exists())
        self.assertFalse(list(self.phone.glob('.phone-session-*')))

    def test_incomplete_marker_is_not_observed_before_atomic_publish(self):
        peer=self.start();self.push(peer)
        incomplete=self.case/'incomplete-marker';incomplete.write_bytes(b'')
        self.checked(peer,'put '+sftp_quote(incomplete)+' OPENING_CHECK.part\n')
        time.sleep(.4)
        self.assertIsNone(peer['process'].poll(),'partial marker killed the receiver')
        self.assertFalse((self.phone/'device-v1').exists())
        self.challenge(peer);self.stop(peer)


if __name__=='__main__':
    result=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(NativePairedPhone))
    print(json.dumps({'paired_peer_cases':result.testsRun,'result':'PASS' if result.wasSuccessful() else 'FAIL',
                      'android_ui_or_device':'NOT_PROVEN','workstation':'NOT_PROVEN'}))
    raise SystemExit(0 if result.wasSuccessful() else 1)
