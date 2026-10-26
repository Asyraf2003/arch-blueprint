"""Explicit software fixture and complete referenced payloads; no host mutation."""
import contextlib
import io
import os
from pathlib import Path
import shutil
import tempfile
import unittest
from unittest.mock import patch

from test_installer_contract import ROOT, external, payloads, post, shell


class SoftwareVM(unittest.TestCase):
    def test_only_explicit_qemu_or_kvm_identity_selects_the_software_fixture(self):
        for model, provider, status, expected in (
                ('ArchBlueprint-Recovery-SoftwareVM', 'qemu', 0, 0),
                ('ArchBlueprint-Recovery-SoftwareVM', 'kvm', 0, 0),
                ('ArchBlueprint-Recovery-SoftwareVM', 'qemu', 1, 1),
                ('ArchBlueprint-Recovery-SoftwareVM', 'kvm', 1, 1),
                ('ArchBlueprint-Recovery-SoftwareVM', 'none', 1, 1),
                ('ArchBlueprint-Recovery-SoftwareVM', 'vmware', 0, 1),
                ('UM3406GA', 'kvm', 0, 1), ('QEMU Standard PC', 'qemu', 0, 1)):
            with self.subTest(model=model, provider=provider):
                body = f'''source {str(ROOT / 'scripts/installer/common.sh')!r}
cat() {{ printf '%s' {model!r}; }}
systemd-detect-virt() {{ printf '%s' {provider!r}; return {status}; }}
software_vm
'''
                self.assertEqual(shell(body).returncode, expected)

    def test_ssh_qemu_and_kvm_gates_still_require_native_tpm(self):
        text = (ROOT / 'desired/host/zenbook/ssh-agent/reconcile.sh').read_text()
        function = 'preflight() {' + text.split('preflight() {', 1)[1].split('\ncredential_works()', 1)[0]
        with tempfile.TemporaryDirectory(prefix='ssh-model-fixture-') as temporary:
            key = Path(temporary) / 'dummy-key'; key.write_bytes(b'DUMMY'); key.chmod(0o600)
            observed = Path(temporary) / 'tpm-called'
            for model, virtual, status, accepted in (
                    ('ArchBlueprint-Recovery-SoftwareVM', 'qemu', 0, True),
                    ('ArchBlueprint-Recovery-SoftwareVM', 'kvm', 0, True),
                    ('ArchBlueprint-Recovery-SoftwareVM', 'kvm', 1, False),
                    ('ArchBlueprint-Recovery-SoftwareVM', 'none', 1, False),
                    ('ArchBlueprint-Recovery-SoftwareVM', 'vmware', 0, False),
                    ('QEMU Standard PC', 'qemu', 0, False), ('UM3406GA', 'none', 1, True)):
                observed.unlink(missing_ok=True)
                body = f'''set -Eeuo pipefail
MODEL_SUFFIX=UM3406GA
SSH_KEY={str(key)!r}
fail() {{ printf '%s\\n' "$*" >&2; exit 41; }}
require_cmd() {{ :; }}
cat() {{ printf '%s' {model!r}; }}
systemd-detect-virt() {{ printf '%s' {virtual!r}; return {status}; }}
systemd-analyze() {{ touch {str(observed)!r}; return 31; }}
{function}
preflight
'''
                with self.subTest(model=model, virtual=virtual, status=status):
                    result = shell(body)
                    self.assertEqual(result.returncode, 41)
                    self.assertEqual(observed.exists(), accepted)
                    self.assertIn('TPM2 support unavailable' if accepted else 'refusing non-', result.stderr)

    def test_physical_phases_skip_but_software_failure_is_still_reported(self):
        with tempfile.TemporaryDirectory() as temporary:
            body = post(f'''STATE={temporary!r}
software_vm() {{ return 0; }}
local_placeholder=unused
declare -A PHASE_RESULTS=()
FIRST_PHASE_FAILURE=0
atomic_value "$STATE/provisioning.tsv" ''
input_adapter() {{ echo BAD_PHYSICAL_MUTATION; return 44; }}
packages() {{ return 61; }}
run_phase input_adapter
run_phase packages
[[ $FIRST_PHASE_FAILURE == 61 ]]
[[ ${{PHASE_RESULTS[input_adapter]}} == SKIP && ${{PHASE_RESULTS[packages]}} == FAIL ]]
''')
            result = shell(body)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertNotIn('BAD_PHYSICAL_MUTATION', result.stdout)
            self.assertIn('STATUS=SKIP REASON=unavailable:software-vm-physical-device', result.stdout)

    def test_physical_acceptance_cannot_be_certified_from_the_vm(self):
        result = shell(post('software_vm() { return 0; }\naccept_runtime\n'), stdin='AUTO\nAUTH\nGUEST\nACCEPT\n')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('cannot certify physical workstation', result.stderr)

    def test_referenced_external_tools_are_supplied_without_an_operator_file_prompt(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            mapping = {dest: (source, mode) for scope, source, dest, mode in payloads.entries(ROOT, home)
                       if scope == 'home'}
            needed = list(external.required(ROOT))
            self.assertTrue(needed)
            for name, relative, permissions in needed:
                destination = home / relative
                self.assertIn(destination, mapping, 'Guide cannot require an unrecorded source file: ' + name)
                source, mode = mapping[destination]
                self.assertEqual(mode, permissions)
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, destination);destination.chmod(mode)
            with patch('builtins.input', side_effect=AssertionError('unrecorded operator file prompt')), \
                    contextlib.redirect_stdout(io.StringIO()):
                external.run('apply', ROOT, home)
                external.run('verify', ROOT, home)


if __name__ == '__main__':
    unittest.main()
