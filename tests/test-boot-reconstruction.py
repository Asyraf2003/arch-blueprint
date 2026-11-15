#!/usr/bin/env python3
"""Recovery and ownership guards; never accesses a real boot device or TPM."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch

N = runpy.run_path(str(Path(__file__).resolve().parents[1]/'desired/host/zenbook/boot/reconcile.py'))
G = N['stage'].__globals__


class BootSafety(unittest.TestCase):
    def priority_fixture(self,root,fail_auto=False):
        before=dict(keyslots={'0':{'password':'retained'},'1':{},'2':{}},tokens={
            '0':dict(type='systemd-tpm2',keyslots=['1']),
            '1':dict(type='systemd-tpm2',keyslots=['2'])})
        meta=json.loads(json.dumps(before));calls=[];saved=[]
        data=dict(identity={'device':'/dev/fixture'},token='1',recovery_slots=['0'],state='ACTIVE')
        def command(*args,**kwargs):
            calls.append(args)
            if args[:2]==('cryptsetup','luksHeaderBackup'):
                Path(args[-1]).write_bytes(b'private fixture header')
            if args[:2]==('cryptsetup','config'):
                self.assertEqual(args[4],'2')
                if args[-1]=='prefer':meta['keyslots']['2']['priority']=2
                else:meta['keyslots']['2'].pop('priority',None)
            if fail_auto and args[:2]==('cryptsetup','open') and '--token-id' not in args:
                raise subprocess.CalledProcessError(1,args)
        return before,meta,calls,saved,data,command

    def test_preference_changes_only_owned_slot_and_tests_automatic_unseal(self):
        with tempfile.TemporaryDirectory() as temp:
            before,meta,calls,saved,data,command=self.priority_fixture(Path(temp))
            with patch.dict(G,STATE=Path(temp),receipt=lambda:data,verify=lambda:None,
                            metadata=lambda _:json.loads(json.dumps(meta)),run=command,save=saved.append):
                N['prefer_owned_token']()
            expected=json.loads(json.dumps(before));expected['keyslots']['2']['priority']=2
            self.assertEqual(meta,expected)
            self.assertEqual(saved[0]['preferred_token_slot'],'2')
            self.assertTrue(any('--token-id' in c for c in calls))
            self.assertTrue(any(c[:2]==('cryptsetup','open') and '--token-id' not in c for c in calls))
            self.assertFalse(any('wipe' in a or 'restore' in a for c in calls for a in c))

    def test_failed_automatic_unseal_restores_priority_without_restoring_header(self):
        with tempfile.TemporaryDirectory() as temp:
            before,meta,calls,saved,data,command=self.priority_fixture(Path(temp),fail_auto=True)
            with patch.dict(G,STATE=Path(temp),receipt=lambda:data,verify=lambda:None,
                            metadata=lambda _:json.loads(json.dumps(meta)),run=command,save=saved.append):
                with self.assertRaises(subprocess.CalledProcessError):N['prefer_owned_token']()
            self.assertEqual(meta,before)
            self.assertFalse(saved)
            self.assertEqual([c[-1] for c in calls if c[:2]==('cryptsetup','config')],['prefer','normal'])

    def test_preference_refuses_password_slot_or_unknown_ownership_before_mutation(self):
        with tempfile.TemporaryDirectory() as temp:
            before,meta,calls,saved,data,command=self.priority_fixture(Path(temp))
            meta['tokens']['1']['keyslots']=['0']
            with patch.dict(G,STATE=Path(temp),receipt=lambda:data,verify=lambda:None,
                            metadata=lambda _:meta,run=command):
                with self.assertRaisesRegex(RuntimeError,'preserve password'):N['prefer_owned_token']()
            self.assertFalse(calls)

    def test_preference_is_idempotent_and_rechecks_automatic_unseal(self):
        with tempfile.TemporaryDirectory() as temp:
            before,meta,calls,saved,data,command=self.priority_fixture(Path(temp))
            meta['keyslots']['2']['priority']=2
            with patch.dict(G,STATE=Path(temp),receipt=lambda:data,verify=lambda:None,
                            metadata=lambda _:meta,run=command,save=saved.append):N['prefer_owned_token']()
            self.assertFalse(any(c[:2]==('cryptsetup','config') for c in calls))
            self.assertFalse(list(Path(temp).glob('token-priority-*')))

    def enrollment_fixture(self, root):
        identity = dict(device='/dev/fixture', mapper='fixture', uuid='fixture')
        data = dict(identity=identity, state='ACTIVE', token='0', recovery_slots=['0'])
        before = dict(keyslots={'0': {'password': 'unchanged'}, '1': {}},
                      tokens={'0': dict(type='systemd-tpm2', keyslots=['1'])})
        after = json.loads(json.dumps(before))
        after['keyslots']['2'] = {}
        after['tokens']['1'] = dict(type='systemd-tpm2', keyslots=['2'])
        signature = root/'signature.json';signature.write_text('{}')
        return identity, data, before, after, signature

    def test_repair_enrollment_checks_current_signature_and_retains_old_slots(self):
        with tempfile.TemporaryDirectory() as temp:
            identity, data, before, after, signature = self.enrollment_fixture(Path(temp))
            calls=[];saved=[]
            with patch.dict(G, receipt=lambda:data, root_identity=lambda:identity,
                            verify_images=lambda _:None, metadata=Mock(side_effect=[before, after]),
                            run=lambda *a, **k:calls.append(a), save=lambda d:saved.append(dict(d))), \
                 patch.dict(os.environ, SUDO_UID=str(os.getuid())), \
                 patch('subprocess.run', return_value=subprocess.CompletedProcess([], 0, b'test-only-password\n')):
                N['enroll'](replace_owned=True, signature=signature)
            enrollment = next(c for c in calls if c[0]=='systemd-cryptenroll')
            self.assertIn('--tpm2-pcrs=7:sha256+12:sha256', enrollment)
            self.assertIn('--tpm2-signature='+str(signature), enrollment)
            self.assertFalse(any('wipe' in a for c in calls for a in c))
            self.assertEqual(saved[0]['previous_token'], '0')
            self.assertEqual(saved[0]['token'], '1')
            self.assertEqual(saved[0]['state'], 'ACTIVE')
            self.assertIn('--test-passphrase', calls[0])

    def test_foreign_tpm_token_refuses_repair_before_password_or_enrollment(self):
        with tempfile.TemporaryDirectory() as temp:
            identity, data, before, _, signature = self.enrollment_fixture(Path(temp))
            before['tokens']['foreign'] = dict(type='systemd-tpm2', keyslots=['3'])
            with patch.dict(G, receipt=lambda:data, root_identity=lambda:identity,
                            verify_images=lambda _:None, metadata=lambda _:before,
                            run=lambda *a, **k:self.fail('mutation before ownership refusal')):
                with self.assertRaisesRegex(RuntimeError, 'foreign TPM'):
                    N['enroll'](replace_owned=True, signature=signature)

    def test_rebind_retains_known_history_and_releases_stale_slot_preference(self):
        for retained in ([], ['6']):
            with self.subTest(retained=retained), tempfile.TemporaryDirectory() as temp:
                identity, data, before, _, signature = self.enrollment_fixture(Path(temp))
                data.update(previous_token='7', retained_tokens=retained, preferred_token_slot='1')
                before['keyslots']['1']['priority']=2
                for token,slot in [('7','3')]+([('6','4')] if retained else []):
                    before['tokens'][token]=dict(type='systemd-tpm2',keyslots=[slot])
                    before['keyslots'][slot]={}
                after=json.loads(json.dumps(before))
                after['tokens']['1']=dict(type='systemd-tpm2',keyslots=['2']);after['keyslots']['2']={}
                saved=[]
                with patch.dict(G,receipt=lambda:data,root_identity=lambda:identity,
                                verify_images=lambda _:None,metadata=Mock(side_effect=[before,after]),
                                run=lambda *a,**k:None,save=lambda d:saved.append(dict(d))), \
                     patch.dict(os.environ,SUDO_UID=str(os.getuid())), \
                     patch('subprocess.run',return_value=subprocess.CompletedProcess([],0,b'test-only-password\n')):
                    N['enroll'](replace_owned=True,signature=signature)
                self.assertEqual(saved[0]['token'],'1')
                self.assertEqual(saved[0]['previous_token'],'0')
                self.assertEqual(saved[0]['retained_tokens'],sorted(before['tokens']))
                self.assertNotIn('preferred_token_slot',saved[0])
                self.assertEqual(after['keyslots']['1']['priority'],2)

    def test_explicit_rebind_verifies_enrolls_then_tests_new_preference(self):
        calls=[]
        def probe(*args,**kw):
            calls.append('probe');raise subprocess.CalledProcessError(1,args,stderr='old PCR policy')
        with patch.dict(G,receipt=lambda:dict(state='ACTIVE',identity={'device':'/dev/fixture'},token='0'),
                        verify=lambda:calls.append('verify'),
                        run=probe,
                        enroll=lambda **kw:calls.append(('enroll',kw)),
                        prefer_owned_token=lambda:calls.append('prefer')):
            N['rebind_policy']()
        self.assertEqual(calls,['verify','probe',('enroll',dict(replace_owned=True)),'prefer'])

    def test_current_policy_rebind_never_prompts_or_allocates_another_slot(self):
        calls=[]
        with patch.dict(G,receipt=lambda:dict(state='ACTIVE',identity={'device':'/dev/fixture'},token='0'),
                        verify=lambda:calls.append('verify'),
                        run=lambda *a,**kw:calls.append(a),
                        enroll=lambda **_:self.fail('current policy prompted/enrolled'),
                        prefer_owned_token=lambda:calls.append('prefer')):
            N['rebind_policy']()
        self.assertEqual(calls[0],'verify');self.assertEqual(calls[-1],'prefer')
        self.assertIn('--token-id',calls[1]);self.assertIn('0',calls[1])

    def test_native_cryptenroll_noop_requires_current_token_unseal_without_receipt_mutation(self):
        with tempfile.TemporaryDirectory() as temp:
            identity,data,before,_,signature=self.enrollment_fixture(Path(temp));calls=[]
            with patch.dict(G,receipt=lambda:data,root_identity=lambda:identity,
                            verify_images=lambda _:None,metadata=Mock(side_effect=[before,before]),
                            run=lambda *a,**kw:calls.append(a),save=lambda _:self.fail('noop receipt rewritten')), \
                 patch.dict(os.environ,SUDO_UID=str(os.getuid())), \
                 patch('subprocess.run',return_value=subprocess.CompletedProcess([],0,b'test-only-password\n')):
                N['enroll'](replace_owned=True,signature=signature)
            self.assertIn('--token-id',calls[-1]);self.assertEqual(calls[-1][-1],'/dev/fixture')

    def test_rebind_refuses_inactive_setup_before_prompt_or_mutation(self):
        with patch.dict(G,receipt=lambda:dict(state='STAGED'),
                        verify=lambda:self.fail('inactive setup advanced'),
                        enroll=lambda **_:self.fail('inactive setup enrolled')):
            with self.assertRaisesRegex(RuntimeError,'active owned'):N['rebind_policy']()

    def test_rebind_enrollment_failure_does_not_advance_preference(self):
        with patch.dict(G,receipt=lambda:dict(state='ACTIVE',identity={'device':'/dev/fixture'},token='0'),verify=lambda:None,
                        run=Mock(side_effect=subprocess.CalledProcessError(1,[])),
                        enroll=Mock(side_effect=RuntimeError('enrollment failed')),
                        prefer_owned_token=lambda:self.fail('failed enrollment advanced')):
            with self.assertRaisesRegex(RuntimeError,'enrollment failed'):N['rebind_policy']()

    def test_missing_signature_refuses_new_slot_before_password_prompt(self):
        with tempfile.TemporaryDirectory() as temp:
            identity, data, before, _, signature = self.enrollment_fixture(Path(temp))
            signature.unlink()
            with patch.dict(G, receipt=lambda:data, root_identity=lambda:identity,
                            verify_images=lambda _:None, metadata=lambda _:before), \
                 patch('subprocess.run', side_effect=AssertionError('password prompt before signature refusal')):
                with self.assertRaisesRegex(RuntimeError, 'current-boot PCR signature'):
                    N['enroll'](replace_owned=True, signature=signature)

    def test_lost_old_token_is_not_recorded_as_success(self):
        with tempfile.TemporaryDirectory() as temp:
            identity, data, before, after, signature = self.enrollment_fixture(Path(temp))
            del after['tokens']['0']
            with patch.dict(G, receipt=lambda:data, root_identity=lambda:identity,
                            verify_images=lambda _:None, metadata=Mock(side_effect=[before, after]),
                            run=lambda *a, **k:None, save=lambda _:self.fail('accepted lost token')), \
                 patch.dict(os.environ, SUDO_UID=str(os.getuid())), \
                 patch('subprocess.run', return_value=subprocess.CompletedProcess([], 0, b'test-only-password\n')):
                with self.assertRaisesRegex(RuntimeError, 'existing keyslot/token changed'):
                    N['enroll'](replace_owned=True, signature=signature)

    def test_policy_repair_is_explicit_and_never_part_of_reconstruct(self):
        data = dict(state='ACTIVE', identity={})
        calls=[]
        with patch.dict(G, receipt=lambda:data, config_files=lambda _:{}, verify=lambda:calls.append('verify'),
                        rebind_policy=lambda:self.fail('automatic PCR rebind'),
                        repair_policy=lambda:self.fail('automatic policy key rotation')):
            N['reconstruct']()
        self.assertEqual(calls, ['verify'])

    def test_repair_requires_current_owned_boot_before_generating_keys(self):
        data = dict(state='ACTIVE', firmware_entry='0001')
        with patch.dict(G, receipt=lambda:data, verify=lambda:None,
                        output=lambda *_:'BootCurrent: 0002\n',
                        run=lambda *a, **k:self.fail('mutation before current-boot refusal')):
            with self.assertRaisesRegex(RuntimeError, 'boot the owned direct UKI'):
                N['repair_policy']()

    def test_failed_policy_repair_restores_files_only_while_header_is_unchanged(self):
        from cryptography.hazmat.primitives import serialization
        from cryptography.hazmat.primitives.asymmetric import rsa
        public = rsa.generate_private_key(public_exponent=65537, key_size=3072).public_key().public_bytes(
            serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo)
        for header_changed in (False, True):
            with self.subTest(header_changed=header_changed), tempfile.TemporaryDirectory() as temp:
                root=Path(temp);state=root/'state';state.mkdir()
                private=root/'private.pem';private.write_bytes(b'old-private')
                pub=root/'public.pem';pub.write_bytes(public)
                receipt=state/'current.json';receipt.write_bytes(b'old-receipt')
                for name in ('arch-linux.efi','arch-linux-lts.efi'):
                    path=root/'boot/EFI/Linux'/name;path.parent.mkdir(parents=True,exist_ok=True)
                    path.write_bytes(b'old-uki')
                for kernel in ('linux','linux-lts'):
                    (root/'boot'/('initramfs-'+kernel+'.img')).write_bytes(b'old-initramfs')
                before=dict(keyslots={'0':{},'1':{}},tokens={'0':dict(type='systemd-tpm2')})
                meta=json.loads(json.dumps(before))
                data=dict(state='ACTIVE',firmware_entry='0001',identity={'device':'/dev/fixture'},token='0')
                def command(*args, **kwargs):
                    if args[:2]==('cryptsetup','luksHeaderBackup'):
                        Path(args[-1]).write_bytes(b'private-header-fixture')
                    elif args[:2]==('openssl','genpkey'):
                        Path(args[-1]).write_bytes(b'new-private')
                    elif args[:2]==('openssl','pkey'):
                        Path(args[-1]).write_bytes(b'new-public')
                    elif args[0]=='mkinitcpio':
                        (root/'boot/EFI/Linux/arch-linux.efi').write_bytes(b'partial-new-uki')
                        if not header_changed:raise RuntimeError('injected build failure')
                    return subprocess.CompletedProcess(args,0,b'fixture-signature')
                def enrollment(**kwargs):
                    meta['tokens']['1']={'type':'systemd-tpm2'}
                    raise RuntimeError('injected failure after header changed')
                def path(value):
                    value=str(value)
                    return root/value.lstrip('/') if value=='/boot' or value.startswith('/boot/') else Path(value)
                with patch.dict(G,STATE=state,PRIVATE=private,PUBLIC=pub,Path=path,
                                receipt=lambda:data,verify=lambda:None,
                                verify_images=lambda _:None,metadata=lambda _:json.loads(json.dumps(meta)),
                                output=lambda *_:'BootCurrent: 0001\n',run=command,enroll=enrollment):
                    with self.assertRaisesRegex(RuntimeError,'injected'):
                        N['repair_policy']()
                self.assertEqual(private.read_bytes(),b'new-private' if header_changed else b'old-private')
                self.assertEqual((root/'boot/EFI/Linux/arch-linux.efi').read_bytes(),
                                 b'partial-new-uki' if header_changed else b'old-uki')
                if not header_changed:self.assertEqual(receipt.read_bytes(),b'old-receipt')
                backups=list(state.glob('policy-repair-*'))
                self.assertEqual(len(backups),1)
                self.assertTrue((backups[0]/'luks.header').is_file())

    def test_current_root_identity_is_preserved_instead_of_hardcoded_old_mapping(self):
        def output(*args):
            return {('findmnt', '-n', '-o', 'SOURCE', '/'): '/dev/mapper/existing-root',
                    ('cryptsetup', 'status', 'existing-root'): ' device: /dev/test-root-device\n',
                    ('cryptsetup', 'luksUUID', '/dev/test-root-device'): '11111111-2222-3333-4444-555555555555'}[args]
        with patch.dict(G, output=output):
            identity = N['root_identity']()
        self.assertEqual(identity['mapper'], 'existing-root')
        cmdline = N['cmdline'](identity).decode()
        self.assertIn('root=/dev/mapper/existing-root', cmdline)
        self.assertIn('rd.luks.options='+identity['uuid']+'=tpm2-device=auto', cmdline)
        self.assertNotIn('cryptroot', cmdline)

    def test_unencrypted_or_network_root_cannot_be_mistaken_for_target_disk(self):
        with patch.dict(G, output=lambda *_: '/dev/nvme0n1p2'):
            with self.assertRaisesRegex(RuntimeError, 'existing LUKS mapper'):
                N['root_identity']()

    def test_token_slot_is_not_counted_as_password_recovery(self):
        data = dict(keyslots={'0': {}, '1': {}}, tokens={'0': dict(type='systemd-tpm2', keyslots=['1'])})
        self.assertEqual(N['password_slots'](data), {'0'})
        del data['keyslots']['0']
        self.assertEqual(N['password_slots'](data), set())

    def test_rollback_refuses_drift_before_any_firmware_write(self):
        with tempfile.TemporaryDirectory() as temp:
            state = Path(temp);backup = state/'before-fixture';backup.mkdir()
            managed = state/'native-config';managed.write_bytes(b'operator changed this')
            (backup/'before.json').write_text(json.dumps({str(managed): None}))
            identity = dict(mapper='root')
            data = dict(identity=identity, state='ACTIVE', backup=str(backup),
                        deployed={str(managed): 'old-reviewed-digest'})
            with patch.dict(G, STATE=state, receipt=lambda:data, root_identity=lambda:identity,
                            run=lambda *_:self.fail('firmware mutated before drift refusal')):
                with self.assertRaisesRegex(RuntimeError, 'preserving changed boot state'):
                    N['rollback']()
            self.assertEqual(managed.read_bytes(), b'operator changed this')

    def test_direct_uki_activation_sets_fallback_variables_without_loader_info(self):
        for fail_variable_write in (False, True):
            with self.subTest(fail_variable_write=fail_variable_write), tempfile.TemporaryDirectory() as temp:
                root=Path(temp);backup=root/'before-fixture';backup.mkdir()
                (backup/'before.json').write_text('{}')
                identity=dict(device='/dev/fixture',mapper='root')
                data=dict(identity=identity,state='ENROLLED',token='0',recovery_slots=['0'],backup=str(backup))
                meta=dict(keyslots={'0':{},'2':{}},tokens={'0':dict(type='systemd-tpm2',keyslots=['2'])})
                entries='BootOrder: 000A,0002\nBoot000A* Arch Blueprint HD(...)\\EFI\\Linux\\arch-linux.efi\n'
                calls=[];saved=[]
                def path(value):
                    value=str(value)
                    return root/value.lstrip('/') if value.startswith(('/boot/','/sys/')) else Path(value)
                def output(*args):
                    if args[0]=='efibootmgr':return entries
                    if args[0]=='findmnt':return '/dev/vda1'
                    if args==('lsblk','-n','-o','PKNAME','/dev/vda1'):return 'vda'
                    if args==('lsblk','-n','-o','PARTN','/dev/vda1'):return '1'
                    self.fail(args)
                def command(*args):
                    calls.append(args)
                    if args[0]=='bootctl':
                        self.assertEqual(args[1],'--variables=yes')
                        if fail_variable_write:raise subprocess.CalledProcessError(1,args)
                with patch.dict(G,Path=path,receipt=lambda:data,root_identity=lambda:identity,
                                verify_images=lambda _:None,metadata=lambda _:meta,
                                output=output,run=command,save=lambda d:saved.append(dict(d))):
                    if fail_variable_write:
                        with self.assertRaises(subprocess.CalledProcessError):N['activate']()
                        self.assertEqual(data['state'],'ENROLLED')
                    else:
                        N['activate']()
                        self.assertEqual(data['state'],'ACTIVE')
                        self.assertIn(('bootctl','--variables=yes','set-timeout','0'),calls)
                        self.assertIn(('bootctl','--variables=yes','set-default','arch-blueprint.conf'),calls)
                        self.assertIn('timeout 0',(root/'boot/loader/loader.conf').read_text())
                        self.assertFalse(list((root/'sys').rglob('LoaderInfo-*')))

    def test_rollback_selects_original_boot_and_does_not_restore_luks_header_or_wipe_slots(self):
        with tempfile.TemporaryDirectory() as temp:
            state = Path(temp);backup = state/'before-fixture';backup.mkdir()
            managed = state/'native-config';managed.write_bytes(b'new')
            (backup/'original').write_bytes(b'original')
            (backup/'before.json').write_text(json.dumps({str(managed):dict(content='original',mode=0o600)}))
            (backup/'efibootmgr.txt').write_text('BootOrder: 0003,0002\nTimeout: 2 seconds\n')
            identity = dict(mapper='root');calls=[];saved=[]
            data = dict(identity=identity,state='ACTIVE',backup=str(backup),
                        deployed={str(managed):hashlib.sha256(b'new').hexdigest()},
                        firmware_order='0000,0003,0002',firmware_entry='0000',created_firmware_entry=True,
                        loader_variables={'LoaderEntryDefault':'','LoaderConfigTimeout':''})
            def command(*args):
                if not calls:self.assertEqual(managed.read_bytes(), b'new')
                calls.append(args)
            with patch.dict(G,STATE=state,receipt=lambda:data,root_identity=lambda:identity,
                            output=lambda *_:'BootOrder: 0000,0003,0002\n',run=command,save=saved.append):
                N['rollback']()
            self.assertEqual(calls[0],('efibootmgr','--bootorder','0003,0002'))
            self.assertEqual(managed.read_bytes(), b'original')
            self.assertFalse(any(a[0] in ('cryptsetup','systemd-cryptenroll') for a in calls))
            self.assertIn(('bootctl','--variables=yes','set-default',''),calls)
            self.assertIn(('bootctl','--variables=yes','set-timeout',''),calls)
            self.assertEqual(saved[0]['state'],'ROLLED_BACK')


if __name__ == '__main__':
    unittest.main(verbosity=2)
