#!/usr/bin/env python3
"""Native chpasswd on a disposable root only; source PC accounts never change."""
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts/installer'))
import bootstrap


class NativePasswordRecovery(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix='native-password-root-');self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);(self.root/'etc').mkdir()
        (self.root/'etc/passwd').write_text('root:x:0:0:root:/root:/bin/bash\nfixture:x:2401:2401::/home/fixture:/bin/bash\nguest:x:2402:2402::/home/guest:/bin/bash\n')
        (self.root/'etc/shadow').write_text('root:!:1:0:99999:7:::\nfixture:!:1:0:99999:7:::\nguest:!:1:0:99999:7:::\n')
        (self.root/'etc/group').write_text('root:x:0:\nfixture:x:2401:\nguest:x:2402:\n')
        (self.root/'etc/shadow').chmod(0o600)
        self.folder=self.root/'private';(self.folder/'inputs').mkdir(parents=True)
        self.hash=subprocess.check_output(['openssl','passwd','-6','-stdin'],input=b'dummy-native-password\n').decode().strip()
        self.data={'schema':1,'identity':{'username':'fixture','hostname':'fixture','uid':'2401','gid':'2401',
            'password_format':'shadow','root_password':'!','user_password':self.hash,'guest_password':self.hash,'luks_passphrase':'d'*64}}
        self.save();self.profile=bootstrap.identity.from_private(self.folder)

    def save(self):(self.folder/'inputs/credentials.json').write_text(json.dumps(self.data))

    def apply(self):
        output=io.StringIO()
        with patch.object(bootstrap.identity,'load',return_value=self.profile),contextlib.redirect_stdout(output):
            bootstrap.passwords(self.folder,self.root)
        self.assertNotIn(self.hash,output.getvalue())

    def test_native_hash_restore_preserves_locked_root_and_is_idempotent(self):
        self.apply();content=(self.root/'etc/shadow').read_text()
        rows={line.split(':')[0]:line.split(':')[1] for line in content.splitlines()}
        self.assertEqual(rows,{'root':'!','fixture':self.hash,'guest':self.hash})
        self.assertEqual(bootstrap.expected_password_status(self.folder,'root'),'L')
        self.assertEqual(bootstrap.expected_password_status(self.folder,'fixture'),'P')
        self.apply();self.assertEqual(content,(self.root/'etc/shadow').read_text())

    def test_existing_foreign_password_is_preserved_and_reported(self):
        foreign=subprocess.check_output(['openssl','passwd','-6','-stdin'],input=b'different-fixture-password\n').decode().strip()
        shadow=self.root/'etc/shadow';shadow.write_text(shadow.read_text().replace('fixture:!:','fixture:'+foreign+':'))
        with self.assertRaisesRegex(ValueError,'account password incomplete'):self.apply()
        self.assertIn('fixture:'+foreign+':',shadow.read_text())

    def test_plaintext_and_unknown_hash_modes_are_not_confused(self):
        self.data['identity']['user_password']='not-a-hash';self.save()
        with self.assertRaises(ValueError):bootstrap.inputs(self.folder)
        self.data['identity']['password_format']='plaintext';self.save()
        self.assertEqual(bootstrap.expected_password_status(self.folder,'root'),'P')
        self.data['identity']['password_format']='other';self.save()
        with self.assertRaises(ValueError):bootstrap.inputs(self.folder)


if __name__=='__main__':
    if os.geteuid()!=0:raise SystemExit('Run this isolated native account fixture through the local root test actor.')
    unittest.main(verbosity=2)
