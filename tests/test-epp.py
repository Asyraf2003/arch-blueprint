#!/usr/bin/env python3
"""Exercise native EPP transactions in temporary policies, never live sysfs."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'desired/host/zenbook/bin/epp'


class Epp(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix='epp-test-')
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.cpu = self.root / 'cpufreq'
        self.cpu.mkdir()
        self.original = ['balance_performance', 'power', '173']
        for i, value in enumerate(self.original):
            policy = self.cpu / f'policy{i}'
            policy.mkdir()
            for attr, text in {
                'scaling_driver': 'amd-pstate-epp',
                'scaling_governor': 'powersave',
                'energy_performance_preference': value,
                'energy_performance_available_preferences':
                    'default performance balance_performance balance_power power custom',
            }.items():
                (policy / attr).write_text(text + '\n')
        script = SOURCE.read_text()
        self.assertEqual(script.count('cpufreq=/sys/devices/system/cpu/cpufreq'), 1)
        self.script = self.root / 'epp'
        self.script.write_text(script.replace(
            'cpufreq=/sys/devices/system/cpu/cpufreq', f'cpufreq={self.cpu}'))
        self.tools = self.root / 'tools'
        self.tools.mkdir()
        sudo = self.tools / 'sudo'
        sudo.write_text('''#!/usr/bin/env python3
import os, sys
from pathlib import Path
value = sys.stdin.read()
path = Path(sys.argv[-1])
root = Path(os.environ['EPP_TEST_ROOT'])
with (root / 'calls').open('a') as log:
    log.write(str(path) + '=' + value)
fail = os.environ.get('EPP_TEST_FAIL', '')
if path.parent.name == 'policy1' and not (root / 'failed').exists() and fail:
    (root / 'failed').touch()
    if fail == 'after':
        path.write_text(value)
    elif fail == 'mismatch':
        path.write_text('default\\n')
        sys.exit(0)
    sys.exit(1)
if fail == 'recovery' and (root / 'failed').exists():
    sys.exit(1)
path.write_text(value)
''')
        sudo.chmod(0o755)
        self.env = dict(os.environ, HOME=str(self.root), XDG_RUNTIME_DIR=str(self.root),
                        EPP_TEST_ROOT=str(self.root), PATH=f'{self.tools}:/usr/bin:/bin')

    def run_epp(self, *args, fail='', ok=True):
        result = subprocess.run(['bash', str(self.script), *args], text=True,
                                capture_output=True,
                                env=dict(self.env, EPP_TEST_FAIL=fail))
        if ok:
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertNotRegex(result.stdout, r'EPP=[123] ')
        return result

    def values(self):
        return [(self.cpu / f'policy{i}/energy_performance_preference').read_text().strip()
                for i in range(3)]

    def no_writes(self):
        self.assertFalse((self.root / 'calls').exists())

    def test_status_is_readonly_and_shows_mixed_and_choices(self):
        result = self.run_epp()
        self.assertIn('EPP=MIXED', result.stdout)
        self.assertIn('policy2=173', result.stdout)
        self.assertIn('epp 1', result.stdout)
        self.assertEqual(self.values(), self.original)
        self.no_writes()
        self.assertFalse((self.root / 'arch-blueprint').exists())

    def test_all_presets_write_all_policies_without_changing_governor(self):
        for preset, target in [('1', 'power'), ('2', 'balance_performance'), ('3', 'performance')]:
            self.assertIn(f'EPP={preset} ({target}, policy=3)', self.run_epp(preset).stdout)
            self.assertEqual(self.values(), [target] * 3)
            self.assertIn(f'EPP={target} (policy=3)', self.run_epp().stdout)
        for governor in self.cpu.glob('*/scaling_governor'):
            self.assertEqual(governor.read_text(), 'powersave\n')

    def test_invalid_args_never_write(self):
        for args in [('on',), ('off',), ('status',), ('0',), ('4',), ('1', '2')]:
            self.run_epp(*args, ok=False)
        self.no_writes()

    def test_missing_interface_and_empty_host_are_unavailable(self):
        path = self.cpu / 'policy2/energy_performance_preference'
        path.unlink()
        self.assertIn('UNAVAILABLE', self.run_epp('1', ok=False).stderr)
        self.no_writes()
        self.cpu.rename(self.root / 'unavailable')
        self.assertIn('UNAVAILABLE', self.run_epp(ok=False).stderr)

    def test_unsupported_preference_preflight_prevents_partial_write(self):
        (self.cpu / 'policy2/energy_performance_available_preferences').write_text('performance\n')
        self.assertIn('tidak didukung', self.run_epp('1', ok=False).stderr)
        self.assertEqual(self.values(), self.original)
        self.no_writes()

    def test_wrong_driver_is_not_assumed_supported(self):
        (self.cpu / 'policy2/scaling_driver').write_text('acpi-cpufreq\n')
        self.assertIn('perlu amd-pstate-epp', self.run_epp('1', ok=False).stderr)
        self.no_writes()

    def test_performance_governor_is_not_silently_replaced(self):
        (self.cpu / 'policy1/scaling_governor').write_text('performance\n')
        self.assertIn('governor performance', self.run_epp('1', ok=False).stderr)
        self.no_writes()
        self.run_epp('3')

    def test_failed_write_restores_distinct_prior_values(self):
        result = self.run_epp('3', fail='before', ok=False)
        self.assertIn('UNAVAILABLE', result.stderr)
        self.assertIn('RECOVERY=RESTORED', result.stderr)
        self.assertEqual(self.values(), self.original)

    def test_write_then_error_also_restores_failed_policy(self):
        result = self.run_epp('3', fail='after', ok=False)
        self.assertIn('RECOVERY=RESTORED', result.stderr)
        self.assertEqual(self.values(), self.original)

    def test_readback_mismatch_is_not_success(self):
        result = self.run_epp('3', fail='mismatch', ok=False)
        self.assertIn('readback tidak cocok', result.stderr)
        self.assertEqual(self.values(), self.original)

    def test_recovery_failure_is_reported_honestly(self):
        result = self.run_epp('3', fail='recovery', ok=False)
        self.assertIn('RECOVERY_FAILED', result.stderr)
        self.assertNotIn('RECOVERY=RESTORED', result.stderr)


if __name__ == '__main__':
    unittest.main()
