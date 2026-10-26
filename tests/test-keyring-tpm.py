#!/usr/bin/env python3
"""Fault boundaries plus optional isolated real GNOME/age restart proof."""
import importlib.machinery
import importlib.util
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'desired/host/zenbook/keyring'


def load(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


class FaultTests(unittest.TestCase):
    def setUp(self):
        self.h = load('helper_test', SOURCE / 'helper')
        self.r = load('reconcile_test', SOURCE / 'reconcile.py')
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def test_explicit_software_vm_keeps_native_tpm_prerequisite_and_rejects_other_hosts(self):
        for model, virtual, status, accepted in (('ArchBlueprint-Recovery-SoftwareVM', 'qemu', 0, True),
                                                ('ArchBlueprint-Recovery-SoftwareVM', 'kvm', 0, True),
                                                ('ArchBlueprint-Recovery-SoftwareVM', 'kvm', 1, False),
                                                ('ArchBlueprint-Recovery-SoftwareVM', 'none', 1, False),
                                                ('ArchBlueprint-Recovery-SoftwareVM', 'vmware', 0, False),
                                                ('QEMU Standard PC', 'qemu', 0, False), ('UM3406GA', 'none', 1, True)):
            with self.subTest(model=model, virtual=virtual), \
                    patch.object(self.r.os, 'getuid', return_value=1000), \
                    patch.object(self.r.Path, 'read_text', return_value=model), \
                    patch.object(self.r.subprocess, 'run', return_value=subprocess.CompletedProcess([], status, virtual)), \
                    patch.object(self.r, 'command', side_effect=RuntimeError('NATIVE_TPM_REQUIRED')) as native:
                with self.assertRaisesRegex(RuntimeError, 'NATIVE_TPM_REQUIRED' if accepted else 'mapped UM3406GA'):
                    self.r.preflight()
                if accepted:
                    native.assert_called_once_with(['/usr/bin/systemd-analyze', 'has-tpm2'])
                else:
                    native.assert_not_called()

    def test_missing_or_malformed_tpm_never_starts_daemon(self):
        for code, value in [(1, b''), (0, b''), (0, b'bad'), (0, b'a'*64+b'\n')]:
            with self.subTest(code=code, length=len(value)), \
                 patch.object(self.h, 'run', return_value=subprocess.CompletedProcess([], code, value)), \
                 patch.object(self.h, 'runtime', return_value=self.root), \
                 patch.object(self.h.os, 'execv') as execute:
                with self.assertRaisesRegex(RuntimeError, 'TPM credential unavailable'):
                    self.h.daemon()
                execute.assert_not_called()

    def test_private_age_envelope_recovers_without_tty_and_keeps_native_sealing_owner(self):
        private = self.root / 'private'
        (private / 'inputs/keyring').mkdir(parents=True)
        (private / 'inputs/vault').mkdir()
        recovery = self.root / 'recovery.age'
        recovery.write_bytes(b'DUMMY_NATIVE_AGE_ENVELOPE')
        identity = private / 'inputs/vault/identity.txt'
        identity.write_bytes(b'DUMMY_NATIVE_IDENTITY')
        (private / 'inputs/keyring/manifest.json').write_text(json.dumps({'schema': 1,
            'envelope': 'private-age-identity-v1', 'recovery_sha256': hashlib.sha256(recovery.read_bytes()).hexdigest()}))
        with patch.dict(os.environ, {'ARCH_BLUEPRINT_CREDENTIALS_DIR': str(private)}), \
                patch.object(self.r, 'preflight'), patch.object(self.r, 'RECOVERY', recovery), \
                patch.object(self.r.sys.stdin, 'isatty', return_value=False), \
                patch.object(self.r.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, b'a' * 64)) as native, \
                patch.object(self.r, 'seal') as seal:
            self.r.recover()
        self.assertIn(str(identity), native.call_args.args[0])
        seal.assert_called_once_with(b'a' * 64, replace=True)

    def test_legacy_ssh_recovery_keeps_its_tty_requirement(self):
        with patch.dict(os.environ, {}, clear=True), patch.object(self.r, 'preflight'), \
                patch.object(self.r, 'RECOVERY', self.root / 'unused.age'), \
                patch.object(self.r.sys.stdin, 'isatty', return_value=False):
            with self.assertRaisesRegex(RuntimeError, 'operator TTY'):
                self.r.recover()

    def test_default_session_or_locked_is_not_accepted(self):
        for alias, locked in [('o "/"', 'b false'),
                              ('o "/org/freedesktop/secrets/collection/session"', 'b false'),
                              ('o "/org/freedesktop/secrets/collection/login"', 'b true')]:
            with patch.object(self.h, 'bus', side_effect=[alias, locked]):
                self.assertFalse(self.h.unlocked())

    def test_existing_vault_is_never_initialized_over(self):
        vault = self.root / 'keyrings'; vault.mkdir()
        old = vault / 'login.keyring'; old.write_bytes(b'existing encrypted vault')
        with patch.object(self.r, 'KEYRINGS', vault):
            with self.assertRaisesRegex(RuntimeError, 'existing persistent keyring'):
                self.r.require_empty_vault()
        self.assertEqual(old.read_bytes(), b'existing encrypted vault')

    def test_transient_items_prevent_restart(self):
        with patch.object(self.r.provider, 'bus', side_effect=[
            'b true',
            'ao 1 "/org/freedesktop/secrets/collection/session"',
            'ao 1 "/org/freedesktop/secrets/collection/session/1"']):
            with self.assertRaisesRegex(RuntimeError, 'transient items'):
                self.r.require_empty_session()

    def test_fresh_absent_provider_allows_native_start_without_querying_collections(self):
        with patch.object(self.r.provider, 'bus', return_value='b false') as query:
            self.r.require_empty_session()
        self.assertEqual(query.call_count, 1)

    def test_missing_session_bus_is_not_mistaken_for_an_empty_provider(self):
        with patch.object(self.r.provider, 'bus', return_value=''):
            with self.assertRaisesRegex(RuntimeError, 'session bus ownership'):
                self.r.require_empty_session()

    def test_target_symlinks_and_overwrite_refused(self):
        real = self.root / 'original'; real.write_bytes(b'preserve')
        link = self.root / 'link'; link.symlink_to(real)
        for path in [link, real]:
            with self.assertRaises((RuntimeError, FileExistsError)):
                self.r.exclusive(path, b'replacement', 0o600)
        self.assertEqual(real.read_bytes(), b'preserve')

    def test_requested_modes_survive_private_process_umask(self):
        previous = os.umask(0o077)
        try:
            for mode in [0o755, 0o644, 0o600]:
                target = self.root / str(mode)
                self.r.exclusive(target, b'fixture', mode)
                self.assertEqual(target.stat().st_mode & 0o777, mode)
        finally:
            os.umask(previous)

    def test_invalid_credential_prevents_materialization(self):
        with patch.object(self.r, 'preflight'), patch.object(self.r, 'require_empty_session'), \
             patch.object(self.r.provider, 'password', side_effect=RuntimeError('TPM unavailable')), \
             patch.object(self.r, 'materialize') as deploy:
            with self.assertRaises(RuntimeError):
                self.r.apply()
            deploy.assert_not_called()

    def test_failed_restart_restores_stock_without_deleting_data(self):
        dropin = self.root / '10-blueprint-tpm.conf'
        dropin.write_bytes((SOURCE / dropin.name).read_bytes())
        vault = self.root / 'login.keyring'; vault.write_bytes(b'encrypted')
        recovery = self.root / 'recovery.age'; recovery.write_bytes(b'encrypted recovery')
        calls = []

        def ctl(*args):
            calls.append(args)
            if args[0] == 'restart' and calls.count(args) == 1:
                raise RuntimeError('startup failed')
            return b''

        with patch.object(self.r, 'preflight'), patch.object(self.r, 'require_empty_session'), \
             patch.object(self.r.provider, 'password', return_value=b'a'*64), \
             patch.object(self.r, 'materialize'), patch.object(self.r, 'DROPIN', dropin), \
             patch.object(self.r, 'systemctl', side_effect=ctl):
            with self.assertRaisesRegex(RuntimeError, 'stock daemon restored'):
                self.r.apply()
        self.assertFalse(dropin.exists())
        self.assertEqual(vault.read_bytes(), b'encrypted')
        self.assertEqual(recovery.read_bytes(), b'encrypted recovery')
        self.assertEqual(calls.count(('restart', self.r.UNIT)), 2)

    def test_disable_only_removes_owned_override(self):
        dropin = self.root / '10-blueprint-tpm.conf'; dropin.write_text('owned')
        with patch.object(self.r, 'preflight'), patch.object(self.r, 'DROPIN', dropin), \
             patch.object(self.r, 'systemctl') as ctl:
            self.r.disable()
        self.assertFalse(dropin.exists())
        ctl.assert_called_once_with('daemon-reload')


def isolated_native():
    """Child runs on a private bus/HOME; never touches the host keyring/TPM."""
    import time
    import json
    h = load('native_helper', SOURCE / 'helper')
    home = Path(os.environ['HOME'])
    value = b'a' * 64  # Public disposable vector, not a real vault credential.
    item = b'disposable-stdin-restart-proof'
    child = None
    launcher = ('import importlib.machinery,sys;'
                'h=importlib.machinery.SourceFileLoader("h",sys.argv[1]).load_module();'
                'h.password=lambda:b"a"*64;h.daemon()')

    def start():
        nonlocal child
        child = subprocess.Popen([sys.executable, '-B', '-c', launcher, str(SOURCE / 'helper')],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        h.verify()

    def stop():
        nonlocal child
        if child:
            child.terminate()
            child.wait(timeout=5)
            child = None

    try:
        start()
        subprocess.run(['secret-tool', 'store', '--label', 'Disposable fixture',
                        'proof', 'blueprint-keyring'], input=item, check=True, timeout=5)
        vault = home / '.local/share/keyrings/login.keyring'
        data = vault.read_bytes()
        assert data.startswith(b'GnomeKeyring\n\r\x00\n') and item not in data and value not in data
        stop(); start()
        result = subprocess.run(['secret-tool', 'lookup', 'proof', 'blueprint-keyring'],
                                capture_output=True, check=True, timeout=5)
        assert result.stdout.strip() == item
        # Independent recovery proof with disposable SSH key, no operator private key.
        identity = home / 'disposable-identity'
        subprocess.run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', str(identity)], check=True)
        encrypted = subprocess.run(['age', '--armor', '--recipient',
                                     identity.with_suffix('.pub').read_text().strip()],
                                    input=value, capture_output=True, check=True).stdout
        assert value not in encrypted
        recovered = subprocess.run(['age', '--decrypt', '--identity', str(identity)],
                                    input=encrypted, capture_output=True, check=True).stdout
        assert recovered == value
        print(json.dumps({'native_helper_stdin_exec': 'PASS', 'encrypted_vault': 'PASS',
                          'item_after_restart': 'MATCH', 'age_ssh_recovery': 'MATCH',
                          'host_keyring_touched': False}))
    finally:
        stop()


def native_parent():
    with tempfile.TemporaryDirectory(prefix='blueprint-keyring-native.') as tmp:
        home = Path(tmp)
        runtime = home / 'run'; runtime.mkdir(mode=0o700)
        (runtime / 'keyring').mkdir(mode=0o700)
        env = dict(os.environ, HOME=tmp, XDG_DATA_HOME=str(home / '.local/share'),
                   XDG_CONFIG_HOME=str(home / '.config'), XDG_CACHE_HOME=str(home / '.cache'),
                   XDG_RUNTIME_DIR=str(runtime))
        for key in ['DBUS_SESSION_BUS_ADDRESS', 'GNOME_KEYRING_CONTROL', 'DISPLAY', 'WAYLAND_DISPLAY']:
            env.pop(key, None)
        subprocess.run(['dbus-run-session', '--', sys.executable, '-B', __file__, '--native-child'],
                       env=env, check=True, timeout=35)


if __name__ == '__main__':
    if sys.argv[1:] == ['--native']:
        native_parent()
    elif sys.argv[1:] == ['--native-child']:
        isolated_native()
    else:
        unittest.main()
