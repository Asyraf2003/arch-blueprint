"""Service ownership/failure simulation; every provider is recorded, never live."""
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from test_installer_contract import ROOT, identity, module, payloads, post, shell

with patch.dict('sys.modules', {'identity': identity, 'payloads': payloads}):
    services = module('services')


class NativeServices(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='installer-services-')
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.operator = {'username': 'frank', 'hostname': 'frank-box', 'uid': os.getuid(),
                         'gid': os.getgid(), 'home': '/home/frank', 'shell': '/bin/bash'}
        self.units = {unit: {'LoadState': 'loaded', 'UnitFileState': 'disabled' if enable else 'static',
                             'ActiveState': 'inactive'}
                      for rows in services.COMPONENTS.values() for unit, enable, _ in rows}
        self.units['systemd-resolved.service'] = {'LoadState': 'loaded', 'UnitFileState': 'disabled', 'ActiveState': 'inactive'}
        self.calls = []
        self.failure = None
        def ctl(component, action, unit, **kwargs):
            self.calls.append((component, action, unit))
            if self.failure == (action, unit):
                raise subprocess.CalledProcessError(47, [action, unit])
            if action == 'enable':
                self.units[unit]['UnitFileState'] = 'enabled'
            elif action == 'disable':
                self.units[unit]['UnitFileState'] = 'disabled'
            elif action in ('start', 'restart'):
                self.units[unit]['ActiveState'] = 'active'
            elif action == 'stop':
                self.units[unit]['ActiveState'] = 'inactive'
        for patched in (patch.object(payloads, 'ROOT_OWNER', (os.getuid(), os.getgid())),
                        patch.object(services, 'unit_info', side_effect=lambda component, unit: self.units[unit].copy()),
                        patch.object(services, 'ctl', side_effect=ctl),
                        patch.object(services.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0))):
            patched.start()
            self.addCleanup(patched.stop)

    def call(self, mode, component, revision='a' * 40):
        with contextlib.redirect_stdout(io.StringIO()):
            services.lifecycle(mode, component, self.operator, ROOT, self.root, revision)

    def state(self, component):
        folder = self.root / ('home/frank/.local/state/arch-blueprint-install/services' if component == 'audio'
                              else 'var/lib/arch-blueprint-install/services')
        return folder / (component + '.json')

    def test_scoped_units_and_native_configuration_restore_without_unrelated_reset(self):
        resolver = self.root / 'etc/resolv.conf'
        resolver.parent.mkdir(parents=True)
        resolver.write_text('nameserver 10.0.2.3\n')
        self.call('apply', 'network')
        self.call('verify', 'network')
        self.assertEqual(resolver.read_bytes(), (ROOT / 'core/etc-snapshots/00-baseline/resolv.conf').read_bytes())
        self.assertNotIn(('network', 'restart', 'NetworkManager.service'), self.calls)
        self.assertFalse(any('getty@' in unit or 'docker' in unit or 'tailscale' in unit for _, _, unit in self.calls))
        self.call('rollback', 'network')
        self.assertEqual(resolver.read_text(), 'nameserver 10.0.2.3\n')
        self.assertFalse((self.root / 'etc/NetworkManager/conf.d/90-dns-none.conf').exists())

    def test_competing_resolver_refuses_before_any_config_write_or_service_action(self):
        self.units['systemd-resolved.service']['ActiveState'] = 'active'
        with self.assertRaises(ValueError):
            self.call('apply', 'network')
        self.assertFalse((self.root / 'etc/resolv.conf').exists())
        self.assertEqual(self.calls, [])

    def test_already_enabled_active_native_units_keep_their_before_state_on_repeat(self):
        self.units['acpid.service'].update(UnitFileState='enabled', ActiveState='active')
        self.call('apply', 'power')
        initial = json.loads(self.state('power').read_text())['units']
        self.call('apply', 'power')
        self.call('rollback', 'power')
        self.assertEqual(json.loads(self.state('power').read_text())['units'], initial)
        self.assertEqual(self.calls, [])

    def test_failed_native_start_can_retry_without_losing_original_enablement(self):
        self.failure = ('start', 'acpid.service')
        with self.assertRaises(subprocess.CalledProcessError):
            self.call('apply', 'power')
        receipt = json.loads(self.state('power').read_text())
        self.assertEqual(receipt['status'], 'APPLYING')
        self.assertEqual(receipt['units']['acpid.service']['UnitFileState'], 'disabled')
        self.failure = None
        self.call('apply', 'power')
        self.call('verify', 'power')
        self.call('rollback', 'power')
        self.assertEqual(self.units['acpid.service']['UnitFileState'], 'disabled')
        self.assertEqual(self.units['acpid.service']['ActiveState'], 'inactive')

    def test_drift_after_success_is_preserved_and_does_not_start_any_unit(self):
        self.call('apply', 'time')
        config = self.root / 'etc/systemd/timesyncd.conf'
        config.write_text('operator changed time config\n')
        self.calls.clear()
        with self.assertRaises(ValueError):
            self.call('apply', 'time')
        self.assertEqual(config.read_text(), 'operator changed time config\n')
        self.assertEqual(self.calls, [])

    def test_source_change_refuses_without_unit_mutation(self):
        self.call('apply', 'power')
        self.calls.clear()
        with self.assertRaises(ValueError):
            self.call('apply', 'power', 'b' * 40)
        self.assertEqual(self.calls, [])

    def test_static_generated_units_are_started_without_enablement(self):
        self.units['dev-zram0.swap']['UnitFileState'] = 'generated'
        self.call('apply', 'storage')
        self.assertIn(('storage', 'start', 'dev-zram0.swap'), self.calls)
        self.assertNotIn(('storage', 'enable', 'dev-zram0.swap'), self.calls)
        self.units['fstrim.timer']['UnitFileState'] = 'static'
        with self.assertRaises(ValueError):
            self.call('apply', 'storage')
        self.assertNotIn(('storage', 'enable', 'fstrim.timer'), self.calls[3:])

    def test_audio_daemons_and_sockets_restore_their_initial_inactive_state(self):
        self.call('apply', 'audio')
        self.call('verify', 'audio')
        self.call('rollback', 'audio')
        for unit, enable, _ in services.COMPONENTS['audio']:
            self.assertEqual(self.units[unit]['ActiveState'], 'inactive')
            if enable:
                self.assertEqual(self.units[unit]['UnitFileState'], 'disabled')
        for unit in ('pipewire.service', 'pipewire-pulse.service'):
            self.assertNotIn(('audio', 'enable', unit), self.calls)

    def test_clock_only_restarts_once_to_load_the_new_time_configuration(self):
        self.units['systemd-timesyncd.service']['ActiveState'] = 'active'
        self.call('apply', 'time')
        self.call('apply', 'time')
        self.assertEqual(self.calls.count(('time', 'restart', 'systemd-timesyncd.service')), 1)

    def test_partial_rollback_does_not_certify_a_foreign_config_as_restored(self):
        self.call('apply', 'time')
        config = self.root / 'etc/systemd/timesyncd.conf'
        config.write_text('foreign edit\n')
        with self.assertRaises(ValueError):
            self.call('rollback', 'time')
        self.assertEqual(config.read_text(), 'foreign edit\n')
        self.assertEqual(json.loads(self.state('time').read_text())['status'], 'ROLLING_BACK')


class ServiceContinuation(unittest.TestCase):
    def test_network_failure_does_not_stop_time_storage_power_radio_or_audio(self):
        with tempfile.TemporaryDirectory() as temporary:
            result = shell(post(f'''STATE={temporary!r}
ARCH_BLUEPRINT_SERVICES=1
services_ready() {{ :; }}
service_component() {{ echo "$1" >> "$STATE/components"; [[ $1 != network ]]; }}
services_resume
'''))
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertEqual((Path(temporary) / 'components').read_text().splitlines(),
                             ['network', 'time', 'storage', 'power', 'radio', 'audio'])
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)
            report = json.loads((Path(temporary) / 'installation-report.json').read_text())
            self.assertEqual(report['final'], 'FAILED')
            self.assertFalse((Path(temporary) / 'services.done').exists())


if __name__ == '__main__':
    unittest.main()
