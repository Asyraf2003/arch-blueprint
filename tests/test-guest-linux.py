#!/usr/bin/env python3
"""Kernel/PAM tests in disposable mount, PID and network namespaces only.

Local: python3 tests/test-guest-linux.py (unprivileged user namespace).
CI: sudo unshare --mount --net --pid --fork --mount-proc python3 tests/test-guest-linux.py --inside
The privileged path binds synthetic account databases, never changes host accounts.
"""
import ctypes as C
import ctypes.util
import json
import importlib.util
import os
from pathlib import Path
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / 'desired/host/zenbook/guest'))
import session
import manage


def launch():
    command = ['unshare', '--user', '--map-root-user', '--mount', '--net', '--pid', '--fork',
               '--mount-proc', sys.executable, str(Path(__file__).resolve()), '--inside']
    probe = subprocess.run(command[:command.index(sys.executable)] + ['true'], capture_output=True, text=True)
    if probe.returncode:
        print('SKIP kernel namespace tests: user/mount/PID namespaces unavailable')
        return 0
    return subprocess.call(command)


def check_namespace():
    # Prevent accidental sudo execution in the host mount/PID namespace.
    if os.geteuid() != 0 or os.getpid() != 1:
        raise RuntimeError('must be PID 1 in an isolated mount/PID namespace')
    subprocess.run(['mount', '--make-rprivate', '/'], check=True)


class LinuxTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='arch-guest-linux-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.home, self.runtime, self.baseline = [self.root / name for name in ('home', 'runtime', 'baseline')]
        for path in (self.home, self.runtime, self.baseline):
            path.mkdir(mode=0o700)
        (self.baseline / 'clean').write_text('baseline')
        original_run = session.run
        def native_run(*args, **kwargs):
            if not full_uid_mapping() and args[0].endswith('/mount'):
                # Unprivileged tmpfs mounts cannot use noswap. Production and
                # privileged CI retain it; this fixture only tests data lifetime.
                args = tuple(value.replace(',noswap,', ',') for value in args)
            command = args[0]
            if command.startswith('/usr/bin/') and not Path(command).exists():
                command = shutil.which(Path(command).name) or command
            return original_run(command, *args[1:], **kwargs)
        self.native_run = native_run
        def backend(*args, **kwargs):
            if args[0] in ('/usr/bin/systemctl', '/usr/bin/loginctl', '/usr/bin/find', '/usr/bin/nmcli'):
                return ''  # Host services/temp dirs are never operated on.
            return self.native_run(*args, **kwargs)
        self.patches = [patch.object(session, 'HOME', self.home), patch.object(session, 'RUNTIME', self.runtime),
                        patch.object(session, 'BASELINE', self.baseline), patch.object(session, 'run', side_effect=backend),
                        patch.object(session, 'guest_processes', return_value=[]),
                        patch.object(session, 'trusted', side_effect=self.trusted_fixture),
                        patch.object(session, 'firewall_ready'), patch.object(session, 'private_sockets'),
                        patch.object(session, 'temporary_roots', return_value=['/tmp', '/var/tmp', '/dev/shm'])]
        for item in self.patches:
            item.start()
            self.addCleanup(item.stop)
        self.addCleanup(self.unmount)
        self.life = session.Lifecycle(0, 0)

    def trusted_fixture(self, path):
        # Only /tmp (the fixture parent) is excluded from the production ancestor
        # check. All baseline/state entries retain actual root ownership/modes.
        for part in (path, *path.parents):
            if part == self.root.parent:
                break
            info = part.lstat()
            if part.is_symlink() or info.st_uid != 0 or info.st_mode & 0o022:
                raise RuntimeError('untrusted fixture')

    def unmount(self):
        if session.mounted():
            self.native_run('/usr/bin/umount', '--', str(self.home))
        self.home.chmod(0o700)

    def test_real_tmpfs_logout_relogin_and_disk_fallback_mode(self):
        self.home.chmod(0)
        self.life.open(os.getpid())
        self.assertTrue(session.mounted())
        self.assertEqual(self.home.stat().st_mode & 0o777, 0o700)
        (self.home / 'cookies').write_text('browser session')
        (self.home / 'download').write_text('temporary file')
        (self.home / 'clean').write_text('changed')
        self.life.close(os.getpid())
        self.assertFalse(session.mounted())
        self.assertEqual(self.home.stat().st_mode & 0o777, 0)
        self.life.open(os.getpid())
        self.assertFalse((self.home / 'cookies').exists())
        self.assertFalse((self.home / 'download').exists())
        self.assertEqual((self.home / 'clean').read_text(), 'baseline')

    def test_real_mount_seed_failure_seals_disk_home(self):
        with patch.object(session.shutil, 'copytree', side_effect=OSError('seed interrupted')):
            with self.assertRaisesRegex(OSError, 'seed interrupted'):
                self.life.open(os.getpid())
        self.assertFalse(session.mounted())
        self.assertEqual(self.home.stat().st_mode & 0o777, 0)
        self.life.open(os.getpid())
        self.assertEqual((self.home / 'clean').read_text(), 'baseline')

    def test_kernel_namespace_exit_simulates_power_loss_without_shutdown_cleanup(self):
        # The child creates its mount and exits without close_session/reset.
        self.home.chmod(0)
        body = ('import os,subprocess,sys; from pathlib import Path; p=Path(sys.argv[1]); '
                'subprocess.run(["mount","--make-rprivate","/"],check=True); '
                'subprocess.run(["mount","-t","tmpfs","arch-guest",str(p)],check=True); '
                '(p/"old-session").write_text("discard"); os._exit(0)')
        subprocess.run(['unshare', '--mount', '--fork', sys.executable, '-c', body, str(self.home)], check=True)
        self.assertFalse(session.mounted())
        self.assertFalse((self.home / 'old-session').exists())
        self.life.open(os.getpid())
        self.assertFalse((self.home / 'old-session').exists())

    def test_readonly_baseline_or_symlink_is_rejected_before_mount(self):
        (self.baseline / 'escape').symlink_to('/etc/passwd')
        with self.assertRaisesRegex(RuntimeError, 'untrusted'):
            self.life.open(os.getpid())
        self.assertFalse(session.mounted())

    def test_native_nft_uid_reject_and_operator_unaffected(self):
        nft = shutil.which('nft')
        if not nft:
            self.skipTest('nft is unavailable')
        probe = subprocess.run([nft, 'list', 'tables'], capture_output=True)
        if probe.returncode:
            self.skipTest('sandbox denies nft netlink; privileged CI required')
        uid = 12345
        rules = manage.file_payloads(uid, {})[Path('/etc/arch-blueprint/guest.nft')][0]
        rulefile = self.root / 'rules.nft'
        rulefile.write_bytes(rules)
        self.native_run('/usr/bin/nft', '-f', str(rulefile))
        self.native_run('/usr/bin/nft', '-f', str(rulefile))  # Real atomic replay.
        try:
            session.firewall_ready_original(uid)
        except RuntimeError as error:
            generated = self.native_run('/usr/bin/nft', '-n', '-j', 'list', 'chain', 'inet', 'arch_guest', 'output')
            raise AssertionError('generated fixture rule schema: ' + generated) from error
        # A real root namespace can exercise a second UID; rootless mappings
        # cannot. The numeric rule/schema check still runs wherever supported.
        if not full_uid_mapping():
            self.skipTest('additional UID unavailable in rootless namespace')
        self.native_run('/usr/bin/ip', 'link', 'set', 'lo', 'up')
        server = socket.socket()
        self.addCleanup(server.close)
        server.bind(('127.0.0.1', 0))
        server.listen()
        port = server.getsockname()[1]
        allowed = socket.create_connection(('127.0.0.1', port), timeout=1)
        allowed.close()
        body = 'import socket,sys; socket.create_connection(("127.0.0.1",int(sys.argv[1])),timeout=1)'
        result = subprocess.run([sys.executable, '-c', body, str(port)], user=uid, group=uid,
                                extra_groups=[], capture_output=True)
        self.assertNotEqual(result.returncode, 0, 'guest must not reach local administrative server')

    def test_native_pam_password_session_permission_and_relogin(self):
        if not full_uid_mapping():
            self.skipTest('native PAM and second UID require privileged isolated CI')
        pam = C.CDLL(ctypes.util.find_library('pam'))
        if not hasattr(pam, 'pam_start_confdir'):
            self.skipTest('Linux-PAM pam_start_confdir unavailable')
        # Replace only account databases inside this private namespace. Real host
        # shadow/passwords are never read, copied, logged, or modified.
        uid = 12345
        password = secrets.token_urlsafe(18)
        hashed = subprocess.run(['openssl', 'passwd', '-6', '-stdin'], input=password + '\n',
                                text=True, capture_output=True, check=True).stdout.strip()
        database = {
            'passwd': f'root:x:0:0::/root:/bin/bash\nasyraf:x:1000:1000::/home/asyraf:/bin/bash\nguest:x:{uid}:{uid}::{self.home}:/bin/bash\n',
            'group': f'root:x:0:\nasyraf:x:1000:\nguest:x:{uid}:\n',
            'shadow': f'root:*:20000:0:99999:7:::\nasyraf:*:20000:0:99999:7:::\nguest:{hashed}:20000:0:99999:7:::\n',
        }
        for name, data in database.items():
            source = self.root / name
            source.write_text(data)
            source.chmod(0o600 if name == 'shadow' else 0o644)
            subprocess.run(['mount', '--bind', str(source), '/etc/' + name], check=True)
            self.addCleanup(subprocess.run, ['umount', '/etc/' + name], check=True)
        self.root.chmod(0o755)
        private = self.root / 'operator-private'
        private.mkdir(mode=0o700)
        (private / 'secret').write_text('operator sentinel')
        os.chown(private, 1000, 1000)
        os.chown(private / 'secret', 1000, 1000)
        helper = self.root / 'pam-helper.py'
        # Native PAM executes the real lifecycle; only external service calls are
        # replaced because the fixture has no systemd daemon or host profile DB.
        helper.write_text(f'''import sys
from pathlib import Path
sys.path.insert(0, {str(REPO / 'desired/host/zenbook/guest')!r})
import session
session.HOME=Path({str(self.home)!r})
session.RUNTIME=Path({str(self.runtime)!r})
session.BASELINE=Path({str(self.baseline)!r})
original=session.run
def run(*args, **kw):
    if args[0] in ('/usr/bin/systemctl','/usr/bin/loginctl','/usr/bin/find','/usr/bin/nmcli'): return ''
    return original(*args, **kw)
session.run=run
def trusted(path):
    for part in (path,*path.parents):
        if part==Path({str(self.root.parent)!r}): break
        st=part.lstat()
        if part.is_symlink() or st.st_uid!=0 or st.st_mode & 0o022: raise RuntimeError('unsafe fixture')
session.trusted=trusted
session.firewall_ready=lambda uid: None
session.private_sockets=lambda uid: None
session.main()
''')
        helper.chmod(0o700)
        pamdir = self.root / 'pam.d'
        pamdir.mkdir()
        (pamdir / 'login').write_text('auth required pam_unix.so\naccount required pam_unix.so\n'
                                    f'session requisite pam_exec.so {sys.executable} -I {helper}\n')
        class Message(C.Structure):
            _fields_ = [('style', C.c_int), ('msg', C.c_char_p)]
        class Response(C.Structure):
            _fields_ = [('resp', C.c_void_p), ('code', C.c_int)]
        callback_type = C.CFUNCTYPE(C.c_int, C.c_int, C.POINTER(C.POINTER(Message)), C.POINTER(C.POINTER(Response)), C.c_void_p)
        libc = C.CDLL(None)
        libc.calloc.argtypes = [C.c_size_t, C.c_size_t]
        libc.calloc.restype = C.c_void_p
        libc.strdup.argtypes = [C.c_char_p]
        libc.strdup.restype = C.c_void_p
        @callback_type
        def conversation(count, messages, response, _data):
            replies = C.cast(libc.calloc(count, C.sizeof(Response)), C.POINTER(Response))
            for index in range(count):
                if messages[index].contents.style in (1, 2):
                    replies[index].resp = libc.strdup(password.encode())
            response[0] = replies
            return 0
        class Conversation(C.Structure):
            _fields_ = [('conv', callback_type), ('data', C.c_void_p)]
        conv = Conversation(conversation, None)
        pam.pam_start_confdir.argtypes = [C.c_char_p, C.c_char_p, C.POINTER(Conversation), C.c_char_p, C.POINTER(C.c_void_p)]
        for name in ('pam_authenticate', 'pam_acct_mgmt', 'pam_open_session', 'pam_close_session', 'pam_end'):
            getattr(pam, name).argtypes = [C.c_void_p, C.c_int]
        for iteration in range(2):
            handle = C.c_void_p()
            self.assertEqual(pam.pam_start_confdir(b'login', b'guest', C.byref(conv), str(pamdir).encode(), C.byref(handle)), 0)
            try:
                self.assertEqual(pam.pam_authenticate(handle, 0), 0)
                self.assertEqual(pam.pam_acct_mgmt(handle, 0), 0)
                self.assertEqual(pam.pam_open_session(handle, 0), 0)
                self.assertTrue(session.mounted())
                self.assertEqual(self.home.stat().st_uid, uid)
                self.assertEqual((self.home / 'clean').read_text(), 'baseline')
                self.assertFalse((self.home / 'cookies').exists())
                body = ('from pathlib import Path; import sys; h=Path(sys.argv[1]); '
                        '(h/"cookies").write_text("own browser session"); '
                        '(h/"download").write_text("temporary"); '
                        '(h/"clean").write_text("customized"); '
                        'p=Path(sys.argv[2]); '
                        'exec("try:\\n p.read_text()\\n raise RuntimeError(\\\"operator readable\\\")\\nexcept PermissionError: pass")')
                result = subprocess.run([sys.executable, '-c', body, str(self.home), str(private / 'secret')],
                                        user=uid, group=uid, extra_groups=[], text=True, capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(pam.pam_close_session(handle, 0), 0)
                self.assertFalse(session.mounted())
                self.assertEqual(self.home.stat().st_mode & 0o777, 0)
                self.assertEqual((private / 'secret').read_text(), 'operator sentinel')
                operator_read = subprocess.run([sys.executable, '-c', 'from pathlib import Path;import sys;assert Path(sys.argv[1]).read_text()=="operator sentinel"', str(private / 'secret')],
                                               user=1000, group=1000, extra_groups=[], capture_output=True)
                self.assertEqual(operator_read.returncode, 0)
            finally:
                pam.pam_end(handle, 0)
        # Operator login bypasses both guest hooks even if the guest helper is
        # missing. This proves the native PAM skip, including session close.
        operator = 'auth required pam_permit.so\naccount required pam_permit.so\nsession include system-local-login\n'
        operator = manage.pam_candidate(manage.pam_candidate(operator, 'account'), 'session')
        operator = operator.replace('/usr/local/libexec/arch-guest-session', '/nonexistent-guest-helper')
        (pamdir / 'login').write_text(operator)
        (pamdir / 'system-local-login').write_text('session required pam_permit.so\n')
        handle = C.c_void_p()
        self.assertEqual(pam.pam_start_confdir(b'login', b'asyraf', C.byref(conv), str(pamdir).encode(), C.byref(handle)), 0)
        try:
            self.assertEqual(pam.pam_authenticate(handle, 0), 0)
            self.assertEqual(pam.pam_acct_mgmt(handle, 0), 0)
            self.assertEqual(pam.pam_open_session(handle, 0), 0)
            self.assertEqual(pam.pam_close_session(handle, 0), 0)
        finally:
            pam.pam_end(handle, 0)

    def test_private_unix_socket_acl_denies_guest_and_preserves_operator(self):
        if not full_uid_mapping():
            self.skipTest('second UID requires privileged isolated CI')
        if not shutil.which('setfacl'):
            self.skipTest('acl tools unavailable')
        self.root.chmod(0o755)
        directory = self.root / 'admin-socket'
        directory.mkdir(mode=0o755)
        endpoint = directory / 'server.sock'
        server = socket.socket(socket.AF_UNIX)
        self.addCleanup(server.close)
        server.bind(str(endpoint))
        endpoint.chmod(0o777)
        server.listen(4)
        self.native_run('/usr/bin/setfacl', '-m', 'u:12345:---', '--', str(directory))
        body = 'import socket,sys;s=socket.socket(socket.AF_UNIX);s.settimeout(1);s.connect(sys.argv[1])'
        for uid, permitted in ((12345, False), (1000, True)):
            result = subprocess.run([sys.executable, '-c', body, str(endpoint)], user=uid, group=uid,
                                    extra_groups=[], capture_output=True)
            self.assertEqual(result.returncode == 0, permitted)

    def test_private_bluetooth_bus_denies_persistent_mutations(self):
        if not full_uid_mapping():
            self.skipTest('second UID requires privileged isolated CI')
        spec = importlib.util.spec_from_file_location('host_proof', REPO / 'tests/verify-guest-host.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        module.verify_bluetooth_policy(REPO / 'desired/host/zenbook/guest/80-arch-guest-bluetooth.conf', username='nobody')


def full_uid_mapping():
    return any(int(line.split()[2]) > 12345 for line in Path('/proc/self/uid_map').read_text().splitlines())


if __name__ == '__main__':
    if '--inside' not in sys.argv:
        sys.exit(launch())
    check_namespace()
    session.firewall_ready_original = session.firewall_ready
    unittest.main(argv=[sys.argv[0]], verbosity=2)
