#!/usr/bin/env python3
"""Check app-launch auth branches without PAM, camera capture or GUI apps."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SOURCE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/bin/secure-launch'
STUB = '''#!/usr/bin/env python3
import json, os, pathlib, subprocess, sys
kind = pathlib.Path(sys.argv[0]).name
args = sys.argv[1:]
with open(os.environ['AUTH_TRACE'], 'a') as out:
    out.write(json.dumps({'tool':kind, 'args':args, 'uid':os.geteuid()})+'\\n')
if kind == 'sudo':
    assert args[0] == '-n'
    assert pathlib.Path(args[1]).name == 'pamtester'
    raise SystemExit(subprocess.run(args[1:]).returncode)
if kind == 'pamtester':
    value = sys.stdin.read()
    if args[0] == 'browser-auth':
        assert value == '', 'face attempt must not consume a password'
        raise SystemExit(int(os.environ['FACE_RC']))
    assert args[0] == 'system-auth'
    raise SystemExit(int(os.environ['FALLBACK_RC']))
if kind == 'rofi' and '-dmenu' in args:
    if os.environ.get('CANCEL') == '1': raise SystemExit(1)
    print(chr(120))
'''


class AuthControlFlow(unittest.TestCase):
    def run_case(self, face=0, fallback=0, cancel=False, app='brave'):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ('sudo', 'pamtester', 'rofi', 'brave', 'chromium', 'Telegram', 'chatgpt'):
                path = root / name
                path.write_text(STUB)
                path.chmod(0o755)
            script = SOURCE.read_text()
            for name in ('sudo', 'pamtester', 'brave', 'chromium', 'Telegram', 'chatgpt'):
                script = script.replace('/usr/bin/' + name, str(root / name))
            launcher = root / 'launch'
            launcher.write_text(script)
            env = dict(os.environ, PATH=str(root)+':/usr/bin', AUTH_TRACE=str(root/'trace'),
                       FACE_RC=str(face), FALLBACK_RC=str(fallback), CANCEL=str(int(cancel)))
            result = subprocess.run(['bash', str(launcher), app], env=env, input='',
                                    text=True, capture_output=True, timeout=10)
            trace = root / 'trace'
            events = [json.loads(x) for x in trace.read_text().splitlines()] if trace.exists() else []
            return result, events

    def test_face_success_elevates_only_auth_and_launches_as_caller(self):
        result, events = self.run_case()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual([x['tool'] for x in events], ['sudo', 'pamtester', 'brave'])
        self.assertEqual(events[1]['args'], ['browser-auth', os.environ['USER'], 'authenticate'])
        self.assertEqual(events[2]['uid'], os.geteuid())

    def test_face_failure_keeps_password_fallback(self):
        result, events = self.run_case(face=1)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual([x['tool'] for x in events], ['sudo', 'pamtester', 'rofi', 'pamtester', 'brave'])
        self.assertEqual(events[3]['args'][0], 'system-auth')

    def test_wrong_password_never_launches_app(self):
        result, events = self.run_case(face=1, fallback=1)
        self.assertEqual(result.returncode, 1)
        self.assertNotIn('brave', [x['tool'] for x in events])

    def test_cancel_never_launches_app(self):
        result, events = self.run_case(face=1, cancel=True)
        self.assertEqual(result.returncode, 1)
        self.assertNotIn('brave', [x['tool'] for x in events])

    def test_unknown_app_does_not_authenticate(self):
        result, events = self.run_case(app='unknown')
        self.assertEqual(result.returncode, 2)
        self.assertEqual(events, [])


if __name__ == '__main__':
    unittest.main(verbosity=2)
