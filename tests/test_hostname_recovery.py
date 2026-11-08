"""Verify stale-cookie recovery with real private xauth files, without root/X writes."""
import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

SOURCE = Path(__file__).resolve().parents[1] / 'scripts/set-zenbook-hostname.py'
spec = importlib.util.spec_from_file_location('hostname_recovery', SOURCE)
hostname = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hostname)
REAL_RUN = subprocess.run


def record(host, cookie):
    return f'0100 {len(host):04x} {host.encode().hex()} 0001 30 0012 {b"MIT-MAGIC-COOKIE-1".hex()} 0010 {cookie}'


class HostnameRecovery(unittest.TestCase):
    def check_case(self, valid_cookies, expected_cookie):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            auth = home / '.Xauthority'
            auth.touch(mode=0o600)
            old_cookie, new_cookie = '11' * 16, '22' * 16
            REAL_RUN(['xauth', '-f', str(auth), 'nmerge', '-'],
                     input=record('frankenstein', old_cookie) + '\n' +
                     record('asyraf-zenbook', new_cookie) + '\n',
                     text=True, capture_output=True, check=True)
            before = auth.read_bytes()
            root_calls = []

            def run(args, **kwargs):
                if args == ['sudo', '-v']:
                    return subprocess.CompletedProcess(args, 0)
                if args[:3] == ['sudo', 'python3', '-c']:
                    root_calls.append(args)
                    return subprocess.CompletedProcess(args, 0)
                if args == ['xset', 'q']:
                    probe = REAL_RUN(['xauth', '-f', kwargs['env']['XAUTHORITY'], 'nlist'],
                                     capture_output=True, text=True, check=True).stdout.split()
                    self.assertEqual(bytes.fromhex(probe[2]), b'asyraf-zenbook')
                    return subprocess.CompletedProcess(args, 0 if probe[8] in valid_cookies else 1)
                return REAL_RUN(args, **kwargs)

            with patch.object(hostname.os, 'geteuid', return_value=1000), \
                    patch.object(hostname.socket, 'gethostname', return_value='asyraf-zenbook'), \
                    patch.object(hostname.Path, 'home', return_value=home), \
                    patch.dict(os.environ, {'XAUTHORITY': str(auth), 'DISPLAY': ':0'}), \
                    patch.object(hostname.subprocess, 'run', side_effect=run):
                if expected_cookie is None:
                    with self.assertRaises(RuntimeError):
                        hostname.main()
                    self.assertEqual(auth.read_bytes(), before)
                    self.assertFalse(root_calls)
                else:
                    hostname.main()
                    entries = REAL_RUN(['xauth', '-f', str(auth), 'nlist'],
                                       capture_output=True, text=True, check=True).stdout.splitlines()
                    matching = [line.split()[8] for line in entries
                                if bytes.fromhex(line.split()[2]) == b'zenbook']
                    self.assertEqual(matching, [expected_cookie])
                    self.assertEqual(len(root_calls), 1)

    def test_only_cookie_accepted_by_x_server_is_aliased(self):
        self.check_case({'22' * 16}, '22' * 16)

    def test_no_valid_active_cookie_keeps_identity_and_authority_unchanged(self):
        self.check_case(set(), None)

    def test_two_valid_cookies_do_not_allow_an_arbitrary_choice(self):
        self.check_case({'11' * 16, '22' * 16}, None)


if __name__ == '__main__':
    unittest.main()
