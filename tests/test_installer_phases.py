"""Component failure/continuation proof with temporary files and fake providers."""
import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest

from test_installer_contract import phase_stubs, post, report, shell


class IndependentPhases(unittest.TestCase):
    def run_failure(self, failing, code=47, body=None):
        with tempfile.TemporaryDirectory(prefix='installer-phases-') as temporary:
            state = Path(temporary)
            (state / 'pending').touch()
            command = body or f'return {code};'
            result = shell(post(f'''STATE={temporary!r}
{phase_stubs()}
{failing}() {{ {command} }}
finish_handoff() {{ echo FALSE_HANDOFF; }}
install_resume
'''))
            self.assertEqual(result.returncode, code, result.stderr)
            self.assertNotIn('FALSE_HANDOFF', result.stdout)
            self.assertTrue((state / 'pending').exists())
            self.assertFalse((state / 'provisioned.done').exists())
            data = json.loads((state / 'installation-report.json').read_text())
            phases = {c['name'].removeprefix('PROVISIONING_'): c for c in data['phases']}
            self.assertEqual(phases[failing]['status'], 'FAIL')
            self.assertEqual(phases['handoff']['status'], 'BLOCKED')
            self.assertEqual(data['final'], 'FAILED')
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)
            self.assertIn('Gagal (1): ' + failing, result.stdout)
            self.assertIn('Belum dibuktikan (', result.stdout)
            return phases, (state / 'phases').read_text().splitlines(), result

    def test_payload_failure_still_runs_guest_database_and_vault_but_blocks_configured_auth(self):
        phases, called, _ = self.run_failure('payloads')
        for name in ('tpm_enroll', 'guest_session', 'database', 'vault_setup', 'post_update_snapshot'):
            self.assertIn(name, called)
            self.assertEqual(phases[name]['status'], 'PASS')
        self.assertEqual(phases['howdy_setup']['status'], 'BLOCKED')
        self.assertNotIn('howdy_setup', called)
        for name in ('input_adapter', 'gesture_adapter', 'provider_network', 'node_provider', 'codex_provider', 'claude_provider', 'editor_providers', 'recovery_ready', 'github_projects', 'external_dependencies', 'payload_verification'):
            self.assertNotIn(name, called)
            self.assertEqual(phases[name]['status'], 'BLOCKED')
            self.assertIn('payloads', phases[name]['reason'])

    def test_input_failure_does_not_block_gestures_or_other_independent_owners(self):
        phases, called, _ = self.run_failure('input_adapter')
        for name in ('gesture_adapter', 'node_provider', 'codex_provider', 'codex_auth', 'claude_provider', 'claude_auth', 'editor_providers', 'vault_setup', 'recover', 'github_projects', 'payload_verification'):
            self.assertIn(name, called)
            self.assertEqual(phases[name]['status'], 'PASS')

    def test_vault_failure_blocks_recovery_but_projects_continue(self):
        phases, called, _ = self.run_failure('vault_setup')
        self.assertNotIn('recover', called)
        self.assertEqual(phases['recovery_vault_ready']['reason'], 'requires:vault_setup')
        self.assertEqual(phases['recover']['status'], 'BLOCKED')
        self.assertIn('github_projects', called)
        self.assertEqual(phases['github_projects']['status'], 'PASS')

    def test_strict_worker_never_marks_or_runs_tail_after_internal_failure(self):
        _, _, result = self.run_failure('node_provider', code=1,
                                       body='false; echo FALSE_PHASE_TAIL; done_step node_provider;')
        self.assertNotIn('FALSE_PHASE_TAIL', result.stdout)

    def test_explicit_fail_is_local_and_never_prints_command_or_secret(self):
        phases, called, result = self.run_failure('node_provider', code=1,
                                                body="local password=PHASE_SECRET_SENTINEL; fail 'Provider unavailable'; echo FALSE_TAIL;")
        self.assertIn('vault_setup', called)
        self.assertNotIn('PHASE_SECRET_SENTINEL', result.stdout + result.stderr + json.dumps(phases))
        self.assertNotIn('FALSE_TAIL', result.stdout)

    def test_operator_interrupt_stops_without_dispatching_later_components(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            (state / 'pending').touch()
            result = shell(post(f'''STATE={temporary!r}
{phase_stubs()}
packages() {{ return 130; }}
install_resume
'''))
            self.assertEqual(result.returncode, 130)
            self.assertFalse((state / 'phases').exists())
            self.assertTrue((state / 'pending').exists())

    def test_report_preserves_skip_and_blocked_reasons_and_partial_welcome(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            findings = state / 'findings'
            findings.write_text('')
            (state / 'provisioning.tsv').write_text(
                'FEATURES\tPROVISIONING_input_adapter\tSKIP\tunsupported:touchpad\n'
                'FEATURES\tPROVISIONING_dependent\tBLOCKED\trequires:input_adapter\n')
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertFalse(report.write(findings, state))
            data = json.loads((state / 'installation-report.json').read_text())
            self.assertEqual(data['final'], 'PARTIAL')
            text = (state / 'installation-report.txt').read_text()
            self.assertIn('Dilewati (1): input_adapter', text)
            self.assertIn('Terblokir (1): dependent', text)
            self.assertIn('Welcome to Arch Frankenstein', text)


if __name__ == '__main__':
    unittest.main()
