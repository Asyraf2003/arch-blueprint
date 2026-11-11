#!/usr/bin/env python3
"""Boot-policy tests with only temporary files and a mocked sudo/xset.

The production host paths are replaced in a temporary script copy; no live
sysfs, user config, service, display or reboot is touched.
"""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'desired/host/zenbook/bin/bat'
BOOT_A = '11111111-1111-1111-1111-111111111111'
BOOT_B = '22222222-2222-2222-2222-222222222222'


class BootPolicy(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='bat-boot-test-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.home = self.root / 'home'
        self.home.mkdir()
        self.battery = self.root / 'BAT0'
        self.battery.mkdir()
        self.limit = self.battery / 'charge_control_end_threshold'
        self.limit.write_text('60\n')
        (self.battery / 'capacity').write_text('50\n')
        (self.battery / 'status').write_text('Discharging\n')
        self.profile = self.root / 'platform_profile'
        self.profile.write_text('performance\n')
        self.boot = self.root / 'boot_id'
        self.boot.write_text(BOOT_A + '\n')
        self.config = self.home / '.config/arch-blueprint/power-idle.conf'
        self.config.parent.mkdir(parents=True)
        self.config.write_text('OFF_MINUTES=7\nSUSPEND_MINUTES=45\n')
        self.state = self.home / '.local/state/arch-blueprint/bat/initialized-boot'
        script = SOURCE.read_text()
        for old, new in (
            ('bat="/sys/class/power_supply/BAT0"', f'bat="{self.battery}"'),
            ('profile_path="/sys/firmware/acpi/platform_profile"', f'profile_path="{self.profile}"'),
            ('boot_id_path="/proc/sys/kernel/random/boot_id"', f'boot_id_path="{self.boot}"'),
        ):
            self.assertEqual(script.count(old), 1)
            script = script.replace(old, new)
        self.script = self.root / 'bat'
        self.script.write_text(script)
        self.tools = self.root / 'tools'
        self.tools.mkdir()
        self.log = self.root / 'sudo.log'
        self.failure_once = self.root / 'failed-once'
        self.provider('sudo', '''
printf '%s\\n' "$*" >> "$BAT_CALL_LOG"
if [[ ${BAT_FAIL_PROFILE:-0} == 1 && "$*" == *platform_profile* && ! -e "$BAT_FAILURE_ONCE" ]]; then
    : > "$BAT_FAILURE_ONCE"
    exit 37
fi
[[ ${1:-} != -n ]] || shift
exec "$@"
''')
        self.provider('xset', 'printf "%s\\n" "$*" >> "$BAT_XSET_LOG"\n')
        self.env = dict(os.environ, HOME=str(self.home),
                        XDG_CONFIG_HOME=str(self.home / '.config'),
                        XDG_STATE_HOME=str(self.home / '.local/state'),
                        PATH=str(self.tools) + ':' + os.environ['PATH'],
                        BAT_CALL_LOG=str(self.log),
                        BAT_FAILURE_ONCE=str(self.failure_once),
                        BAT_XSET_LOG=str(self.root / 'xset.log'))

    def provider(self, name, body):
        path = self.tools / name
        path.write_text('#!/bin/bash\nset -e\n' + body)
        path.chmod(0o755)

    def run_bat(self, *args, code=0, extra=None):
        result = subprocess.run([shutil.which('bash'), str(self.script), *args],
                                env={**self.env, **(extra or {})},
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        return result

    def assert_defaults(self):
        self.assertEqual(self.limit.read_text(), '100\n')
        self.assertEqual(self.profile.read_text(), 'balanced\n')
        self.assertEqual(self.config.read_text(), 'OFF_MINUTES=3\nSUSPEND_MINUTES=30\n')

    def test_first_use_initializes_defaults_and_keeps_status_fields(self):
        result = self.run_bat()
        self.assert_defaults()
        self.assertEqual(self.state.read_text(), BOOT_A + '\n')
        self.assertEqual(result.stdout, 'BATTERY=50%\nSTATE=Discharging\nCHARGE_LIMIT=100%\n'
                         'PROFILE=balanced\nDISPLAY_OFF=3min\nSUSPEND_IDLE=30min\n')

    def test_same_boot_preserves_manual_settings_across_invocations(self):
        self.run_bat('60', '3', '.7', '..45')
        before = self.log.read_text()
        result = self.run_bat('status')
        self.assertEqual(self.log.read_text(), before)
        self.assertIn('CHARGE_LIMIT=60%', result.stdout)
        self.assertIn('PROFILE=performance', result.stdout)
        self.assertIn('DISPLAY_OFF=7min', result.stdout)
        self.assertIn('SUSPEND_IDLE=45min', result.stdout)

    def test_next_boot_resets_previous_manual_changes(self):
        self.run_bat('80', '1', '.8', '..50')
        self.boot.write_text(BOOT_B + '\n')
        self.run_bat('status')
        self.assert_defaults()
        self.assertEqual(self.state.read_text(), BOOT_B + '\n')

    def test_existing_aliases_profiles_and_all_limit_endpoints(self):
        for arg, expected in [('desk', '60\n'), ('mobile', '80\n'),
                              ('full', '100\n'), ('40', '40\n'), ('100', '100\n')]:
            self.run_bat(arg)
            self.assertEqual(self.limit.read_text(), expected)
        for arg, expected in [('1', 'quiet\n'), ('2', 'balanced\n'), ('3', 'performance\n')]:
            self.run_bat(arg)
            self.assertEqual(self.profile.read_text(), expected)

    def epp_provider(self, code=0):
        folder=self.home/'bin';folder.mkdir(exist_ok=True)
        p=folder/'epp';p.write_text('#!/bin/bash\nprintf "%s\\n" "$1" >> "'+str(self.root/'epp.log')+'"\nexit '+str(code)+'\n');p.chmod(0o755)

    def test_combined_power_mode_selects_both_existing_owners(self):
        self.run_bat('status');self.epp_provider()
        for value,expected in [('1','quiet'),('2','balanced'),('3','performance')]:
            result=self.run_bat('power'+value)
            self.assertIn('POWER_MODE='+value,result.stdout)
            self.assertEqual(self.profile.read_text().strip(),expected)
        self.assertEqual((self.root/'epp.log').read_text().splitlines(),['1','2','3'])

    def test_epp_failure_restores_platform_profile_and_never_reports_power_success(self):
        self.run_bat('status');self.epp_provider(1)
        result=self.run_bat('power1',code=1)
        self.assertEqual(self.profile.read_text().strip(),'balanced')
        self.assertIn('POWER_RECOVERY=RESTORED',result.stderr)
        self.assertNotIn('POWER_MODE=',result.stdout)

    def test_profile_failure_does_not_call_epp(self):
        self.run_bat('status');self.epp_provider()
        result=self.run_bat('power1',code=1,extra={'BAT_FAIL_PROFILE':'1'})
        self.assertEqual(self.profile.read_text().strip(),'balanced')
        self.assertFalse((self.root/'epp.log').exists())
        self.assertNotIn('POWER_MODE=',result.stdout)

    def test_dot_directions_and_normalization_are_preserved(self):
        self.run_bat('7.', '45..')
        self.assertEqual(self.config.read_text(), 'OFF_MINUTES=7\nSUSPEND_MINUTES=45\n')
        self.run_bat('.12', '..5')
        self.assertEqual(self.config.read_text(), 'OFF_MINUTES=5\nSUSPEND_MINUTES=12\n')
        self.assertIn('dpms 0 0 300', (self.root / 'xset.log').read_text())

    def test_provider_failure_restores_values_and_does_not_mark_success(self):
        result = self.run_bat('status', code=1, extra={'BAT_FAIL_PROFILE': '1'})
        self.assertIn('UNAVAILABLE:', result.stderr)
        self.assertFalse(self.state.exists())
        self.assertEqual(self.limit.read_text(), '60\n')
        self.assertEqual(self.profile.read_text(), 'performance\n')
        self.assertEqual(self.config.read_text(), 'OFF_MINUTES=7\nSUSPEND_MINUTES=45\n')
        self.run_bat('status')
        self.assert_defaults()

    def test_missing_interface_does_not_mark_success(self):
        self.profile.unlink()
        result = self.run_bat('status', code=1)
        self.assertIn('UNAVAILABLE:', result.stderr)
        self.assertFalse(self.state.exists())
        self.assertEqual(self.limit.read_text(), '60\n')

    def test_disappearing_interface_is_unavailable_after_initialization(self):
        self.run_bat('status')
        self.profile.unlink()
        result = self.run_bat('status', code=1)
        self.assertIn('UNAVAILABLE:', result.stderr)

    def test_invalid_arguments_do_not_call_provider(self):
        for value in ('full24', 'garbage', '101', '39', '-1'):
            self.run_bat(value, code=2)
        self.assertFalse(self.log.exists())
        self.assertFalse(self.state.exists())

    def test_concurrent_first_uses_share_one_initialization(self):
        processes = [subprocess.Popen(['bash', str(self.script), 'status'], env=self.env,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE) for _ in range(2)]
        for process in processes:
            out, err = process.communicate(timeout=10)
            self.assertEqual(process.returncode, 0, out + err)
        self.assert_defaults()
        self.assertEqual(len(self.log.read_text().splitlines()), 2)


if __name__ == '__main__':
    unittest.main()
