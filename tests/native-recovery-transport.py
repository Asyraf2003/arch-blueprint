#!/usr/bin/env python3
"""C provider experiment: real OpenSSH/SFTP + age with disposable dummy input.

Run as a normal user: python3 -B tests/native-recovery-transport.py
Requires openssh server/client and age; no phone, network peer or real key access.
The SSH server binds only loopback, uses one temporary configuration, and accepts
only a generated test key. No login shell, personal SSH config, or daemon owner
is used. A private temporary directory under the invoking user's real NSS home
keeps StrictModes enabled (a /tmp ancestor fails its ownership checks).
This is transport evidence, not a recovery packager, pairing UI or Android test.
"""
import hashlib
import os
from pathlib import Path
import pwd
import shutil
import signal
import socket
import subprocess
import tempfile
import time
import unittest


def run(args, **kwargs):
    return subprocess.run(args, capture_output=True, timeout=15, **kwargs)


def successful(args):
    result = run(args)
    if result.returncode:
        raise AssertionError(f'{Path(args[0]).name} failed: {result.stderr.decode(errors="replace")}')
    return result.stdout


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


def quote(path):
    return '"' + str(path).replace('\\', '\\\\').replace('"', '\\"') + '"'


class NativeTransport(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if os.geteuid() == 0:
            raise RuntimeError('Run as a normal user; this experiment does not need root')
        cls.providers = {name: shutil.which(name) for name in
                         ('ssh-keygen', 'sshd', 'sftp', 'age', 'age-keygen')}
        if not all(cls.providers.values()):
            raise RuntimeError('Native openssh server/client and age are required')
        cls.account = pwd.getpwuid(os.getuid())
        cls.temporary = tempfile.TemporaryDirectory(prefix='.blueprint-transport.',
                                                    dir=cls.account.pw_dir)
        cls.addClassCleanup(cls.temporary.cleanup)
        cls.root = Path(cls.temporary.name)
        cls.remote = cls.root / 'peer'
        cls.remote.mkdir(mode=0o700)
        for name in ('host', 'other-host', 'client', 'other-client'):
            successful([cls.providers['ssh-keygen'], '-q', '-t', 'ed25519', '-N', '',
                        '-f', str(cls.root / name)])
        authorized = cls.root / 'authorized_keys'
        authorized.write_bytes((cls.root / 'client.pub').read_bytes())
        authorized.chmod(0o600)
        with socket.socket() as reservation:
            reservation.bind(('127.0.0.1', 0))
            cls.port = reservation.getsockname()[1]
        for name, key in (('known_hosts', 'host'), ('wrong_hosts', 'other-host')):
            (cls.root / name).write_text(f'[127.0.0.1]:{cls.port} ' +
                                        (cls.root / f'{key}.pub').read_text())
        (cls.root / 'unknown_hosts').write_text('')
        config = cls.root / 'sshd_config'
        config.write_text(f'''Port {cls.port}
ListenAddress 127.0.0.1
HostKey {quote(cls.root / 'host')}
PidFile {quote(cls.root / 'sshd.pid')}
AuthorizedKeysFile {quote(authorized)}
AllowUsers {cls.account.pw_name}
PasswordAuthentication no
KbdInteractiveAuthentication no
UsePAM no
StrictModes yes
DisableForwarding yes
PermitTTY no
PermitUserRC no
Subsystem sftp internal-sftp
ForceCommand internal-sftp -d {quote(cls.remote)}
''')
        successful([cls.providers['sshd'], '-t', '-f', str(config)])
        cls.log = (cls.root / 'sshd.log').open('w+')
        cls.addClassCleanup(cls.log.close)
        cls.server = subprocess.Popen([cls.providers['sshd'], '-D', '-e', '-f', str(config)],
                                      stdout=cls.log, stderr=cls.log, start_new_session=True)
        cls.addClassCleanup(cls.stop_server)
        deadline = time.monotonic() + 5
        while True:
            if cls.server.poll() is not None or time.monotonic() >= deadline:
                cls.log.seek(0)
                raise RuntimeError('Private SSH server not ready: ' + cls.log.read())
            try:
                with socket.create_connection(('127.0.0.1', cls.port), timeout=.1):
                    break
            except OSError:
                time.sleep(.03)
        cls.clear = cls.root / 'dummy.bin'
        cls.clear.write_bytes(b'Blueprint dummy recovery transport\n' + bytes(range(256)) * 8192)
        cls.identity = cls.root / 'age-identity.txt'
        successful([cls.providers['age-keygen'], '-o', str(cls.identity)])
        recipient = successful([cls.providers['age-keygen'], '-y', str(cls.identity)]).decode().strip()
        cls.cipher = cls.root / 'dummy.age'
        successful([cls.providers['age'], '-e', '-r', recipient, '-o', str(cls.cipher), str(cls.clear)])
        # Represents the last accepted snapshot; no test uploads over this path.
        cls.current = cls.remote / 'current.age'
        cls.current.write_bytes(cls.cipher.read_bytes())
        cls.current_digest = digest(cls.current)

    @classmethod
    def stop_server(cls):
        try:
            os.killpg(cls.server.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        cls.server.wait(timeout=5)

    def command(self, *, key='client', hosts='known_hosts', bandwidth=None):
        args = [self.providers['sftp'], '-F', '/dev/null', '-b', '-',
                '-P', str(self.port), '-i', str(self.root / key),
                '-o', 'IdentitiesOnly=yes', '-o', 'IdentityAgent=none',
                '-o', 'StrictHostKeyChecking=yes', '-o', 'UpdateHostKeys=no',
                '-o', f'UserKnownHostsFile={self.root / hosts}',
                '-o', 'GlobalKnownHostsFile=/dev/null', '-o', 'ConnectTimeout=3',
                '-o', 'ControlMaster=no', '-o', 'ControlPath=none']
        if bandwidth:
            args += ['-l', str(bandwidth)]
        return args + [f'{self.account.pw_name}@127.0.0.1']

    def transfer(self, batch, **kwargs):
        return run(self.command(**kwargs), input=batch.encode())

    def decrypt(self, source, name):
        output = self.root / name
        result = run([self.providers['age'], '-d', '-i', str(self.identity),
                      '-o', str(output), str(source)])
        return result, output

    def assert_previous_unchanged(self):
        self.assertEqual(digest(self.current), self.current_digest)

    def test_01_native_push_and_pull_preserve_bytes(self):
        uploaded = self.remote / 'received.part.age'
        downloaded = self.root / 'downloaded.age'
        result = self.transfer(f'put {quote(self.cipher)} {quote(uploaded)}\n'
                               f'get {quote(uploaded)} {quote(downloaded)}\n')
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        self.assertEqual(digest(uploaded), digest(self.cipher))
        self.assertEqual(digest(downloaded), digest(self.cipher))
        result, clear = self.decrypt(downloaded, 'roundtrip.bin')
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        self.assertEqual(digest(clear), digest(self.clear))
        self.assert_previous_unchanged()

    def test_02_changed_peer_pin_refuses_before_upload(self):
        target = self.remote / 'wrong-peer.age'
        result = self.transfer(f'put {quote(self.cipher)} {quote(target)}\n', hosts='wrong_hosts')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b'Host key verification failed', result.stderr)
        self.assertFalse(target.exists())
        self.assert_previous_unchanged()

    def test_03_unknown_peer_is_not_silently_paired(self):
        target = self.remote / 'unknown-peer.age'
        result = self.transfer(f'put {quote(self.cipher)} {quote(target)}\n', hosts='unknown_hosts')
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((self.root / 'unknown_hosts').read_bytes(), b'')
        self.assertFalse(target.exists())

    def test_04_unenrolled_client_refuses_before_upload(self):
        target = self.remote / 'unenrolled.age'
        result = self.transfer(f'put {quote(self.cipher)} {quote(target)}\n', key='other-client')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(target.exists())
        self.assert_previous_unchanged()

    def test_05_corrupt_or_truncated_cipher_is_not_success(self):
        original = self.cipher.read_bytes()
        corrupt = bytearray(original)
        corrupt[-1] ^= 1
        for name, data in (('truncated', original[:len(original) // 2]),
                           ('corrupt', corrupt)):
            with self.subTest(name=name):
                candidate = self.root / f'{name}.age'
                candidate.write_bytes(data)
                result, output = self.decrypt(candidate, f'{name}.bin')
                self.assertNotEqual(result.returncode, 0)
                # age can emit authenticated prefix chunks before detecting EOF
                # or a later corrupt chunk. Existence/nonempty output is not PASS.
                self.assertTrue(output.exists())
                self.assertNotEqual(digest(output), digest(self.clear))
                self.assert_previous_unchanged()

    def test_06_disconnect_keeps_previous_and_retry_transfers_whole_file(self):
        partial = self.remote / 'interrupted.part.age'
        process = subprocess.Popen(self.command(bandwidth=256), stdin=subprocess.PIPE,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                   start_new_session=True)
        try:
            process.stdin.write(f'put {quote(self.cipher)} {quote(partial)}\n'.encode())
            process.stdin.close()
            deadline = time.monotonic() + 8
            while not partial.exists() or partial.stat().st_size == 0:
                self.assertIsNone(process.poll(), 'transfer ended before interruption')
                self.assertLess(time.monotonic(), deadline, 'no partial transfer observed')
                time.sleep(.03)
            os.killpg(process.pid, signal.SIGTERM)
            self.assertNotEqual(process.wait(timeout=5), 0)
        finally:
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGTERM)
                process.wait(timeout=5)
            process.stdout.close()
            process.stderr.close()
        self.assertGreater(partial.stat().st_size, 0)
        self.assertLess(partial.stat().st_size, self.cipher.stat().st_size)
        result, _ = self.decrypt(partial, 'interrupted.bin')
        self.assertNotEqual(result.returncode, 0)
        self.assert_previous_unchanged()
        result = self.transfer(f'put {quote(self.cipher)} {quote(partial)}\n')
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        self.assertEqual(digest(partial), digest(self.cipher))
        result, clear = self.decrypt(partial, 'retried.bin')
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        self.assertEqual(digest(clear), digest(self.clear))
        self.assert_previous_unchanged()


if __name__ == '__main__':
    unittest.main(verbosity=2)
