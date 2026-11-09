#!/usr/bin/env python3
"""Recovery and ownership guards; never accesses a real boot device or TPM."""
import hashlib
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

N = runpy.run_path(str(Path(__file__).resolve().parents[1]/'desired/host/zenbook/boot/reconcile.py'))
G = N['stage'].__globals__


class BootSafety(unittest.TestCase):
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
            self.assertEqual(saved[0]['state'],'ROLLED_BACK')


if __name__ == '__main__':
    unittest.main(verbosity=2)
