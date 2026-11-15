#!/usr/bin/env python3
"""Run the real SSH CLI against isolated intent and native-command boundaries."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

SOURCE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/ssh-agent/reconcile.sh'


class CapturedSshIntent(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.script = self.root / 'desired/host/zenbook/ssh-agent/reconcile.sh'
        self.script.parent.mkdir(parents=True)
        shutil.copy2(SOURCE, self.script)
        self.policy = self.script.parent.parent / 'maintenance/user-enabled-units.json'
        self.policy.parent.mkdir()
        self.policy.write_text('[]\n')
        self.home = self.root / 'home'
        self.home.mkdir()
        self.log = self.root / 'calls.jsonl'
        binaries = self.root / 'commands'
        binaries.mkdir()
        self.env = dict(os.environ, HOME=str(self.home), XDG_RUNTIME_DIR=str(self.root / 'runtime'),
                        PATH=str(binaries) + os.pathsep + os.environ['PATH'], CALL_LOG=str(self.log),
                        UNIT_STATE='LoadState=loaded\nUnitFileState=disabled\nActiveState=inactive\n',
                        QUERY_EXIT='0')
        self.executable(binaries / 'systemctl', '''#!/usr/bin/python3
import json,os,sys
with open(os.environ['CALL_LOG'],'a') as stream:stream.write(json.dumps(sys.argv[1:])+'\\n')
if sys.argv[1:4] != ['--user','show','ssh-key-autoload.service']:raise SystemExit(97)
print(os.environ['UNIT_STATE'],end='')
raise SystemExit(int(os.environ['QUERY_EXIT']))
''')
        self.executable(binaries / 'cat', '''#!/usr/bin/bash
if [[ ${1:-} == /sys/class/dmi/id/product_name ]]; then
    printf '%s\\n' 'Zenbook 14 UM3406GA'
else
    exec /usr/bin/cat "$@"
fi
''')
        for name in ('sudo', 'systemd-analyze', 'systemd-creds', 'ssh-add', 'ssh-keygen'):
            self.executable(binaries / name, '''#!/usr/bin/python3
import json,os,sys
with open(os.environ['CALL_LOG'],'a') as stream:stream.write(json.dumps([sys.argv[0],*sys.argv[1:]])+'\\n')
raise SystemExit(98)
''')

    @staticmethod
    def executable(path, text):
        path.write_text(text)
        path.chmod(0o755)

    def run_cli(self, action):
        return subprocess.run(['/usr/bin/bash', str(self.script), action], env=self.env,
                              text=True, capture_output=True, timeout=10)

    def calls(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()] if self.log.exists() else []

    def test_disabled_intent_needs_no_private_key_and_never_activates(self):
        for action in ('reconstruct', 'verify-intent'):
            with self.subTest(action=action):
                result = self.run_cli(action)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn('SSH_KEY_AUTOLOAD=DISABLED; CAPTURED_USER_INTENT=PASS', result.stdout)
        self.assertEqual(len(self.calls()), 2)
        self.assertTrue(all(call[:3] == ['--user', 'show', 'ssh-key-autoload.service'] for call in self.calls()))
        self.assertFalse((self.home / '.ssh').exists())

    def test_missing_native_unit_is_a_valid_fresh_disabled_state(self):
        self.env['UNIT_STATE'] = 'LoadState=not-found\nUnitFileState=\nActiveState=inactive\n'
        result = self.run_cli('reconstruct')
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_disabled_intent_does_not_require_legacy_agent_runtime(self):
        self.env.pop('XDG_RUNTIME_DIR')
        result = self.run_cli('verify-intent')
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_disabled_intent_does_not_read_or_modify_existing_private_key(self):
        key = self.home / '.ssh/id_ed25519'
        key.parent.mkdir()
        key.write_bytes(b'synthetic preserved key fixture')
        key.chmod(0o600)
        before = key.read_bytes(), key.stat().st_mode
        result = self.run_cli('reconstruct')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((key.read_bytes(), key.stat().st_mode), before)
        self.assertEqual(len(self.calls()), 1)

    def test_active_or_enabled_drift_is_refused_without_stopping_service(self):
        for state in ('LoadState=loaded\nUnitFileState=disabled\nActiveState=active\n',
                      'LoadState=loaded\nUnitFileState=enabled\nActiveState=inactive\n'):
            with self.subTest(state=state):
                self.env['UNIT_STATE'] = state
                result = self.run_cli('reconstruct')
                self.assertNotEqual(result.returncode, 0)
        self.assertTrue(all(call[:2] == ['--user', 'show'] for call in self.calls()))

    def test_native_bus_failure_is_not_accepted_as_disabled(self):
        self.env['QUERY_EXIT'] = '1'
        result = self.run_cli('verify-intent')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('cannot read native SSH autoload state', result.stderr)
        self.assertNotIn('CAPTURED_USER_INTENT=PASS', result.stdout)

    def test_incomplete_native_state_is_rejected(self):
        self.env['UNIT_STATE'] = 'LoadState=loaded\nUnitFileState=disabled\n'
        self.assertNotEqual(self.run_cli('verify-intent').returncode, 0)

    def test_invalid_or_missing_captured_policy_cannot_skip_private_requirements(self):
        for policy in ('{}', '[1]', 'not json'):
            with self.subTest(policy=policy):
                self.policy.write_text(policy)
                result = self.run_cli('reconstruct')
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('cannot read captured SSH autoload intent', result.stderr)
        self.policy.unlink()
        self.assertNotEqual(self.run_cli('reconstruct').returncode, 0)
        self.assertEqual(self.calls(), [])

    def test_enabled_intent_retains_strict_private_prerequisite(self):
        self.policy.write_text('["ssh-key-autoload.service"]')
        for action in ('reconstruct', 'verify-intent'):
            with self.subTest(action=action):
                result = self.run_cli(action)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('SSH private key missing', result.stderr)
                self.assertNotIn('CAPTURED_USER_INTENT=PASS', result.stdout)
        self.assertEqual(self.calls(), [])

    def test_explicit_setup_and_verify_stay_strict_when_capture_is_disabled(self):
        for action in ('setup', 'verify'):
            with self.subTest(action=action):
                result = self.run_cli(action)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('SSH private key missing', result.stderr)
        self.assertEqual(self.calls(), [])


if __name__ == '__main__':
    unittest.main()
