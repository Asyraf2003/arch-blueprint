"""Focused read-only/mock tests for native manual connectivity controls."""
import contextlib
import importlib.machinery
import importlib.util
import io
from pathlib import Path
import unittest
from unittest.mock import call, patch

SOURCE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/bin/pc'
loader = importlib.machinery.SourceFileLoader('connectivity_pc', str(SOURCE))
spec = importlib.util.spec_from_loader(loader.name, loader)
pc = importlib.util.module_from_spec(spec)
loader.exec_module(pc)


class ConnectivityControls(unittest.TestCase):
    def test_wifi_status_does_not_mutate(self):
        with patch.object(pc, 'call', return_value='enabled') as invoke:
            with contextlib.redirect_stdout(io.StringIO()) as output:
                pc.connectivity_control('wifi', 'status')
        invoke.assert_called_once_with('nmcli', 'radio', 'wifi')
        self.assertEqual(output.getvalue().strip(), 'WIFI=ON')

    def test_wifi_off_refuses_active_drive_job(self):
        with patch.object(pc, 'unit_state', return_value={'ActiveState': 'activating'}), \
                patch.object(pc, 'call') as invoke:
            with self.assertRaisesRegex(pc.Unavailable, 'drive-sync.service'):
                pc.connectivity_control('wifi', 'off')
        invoke.assert_not_called()

    def test_wifi_on_uses_existing_provider_and_verifies_radio(self):
        def fake_call(*args, **kwargs):
            return 'enabled' if args == ('nmcli', 'radio', 'wifi') else 'WIFI=ON'
        with patch.object(pc, 'call', side_effect=fake_call) as invoke, \
                contextlib.redirect_stdout(io.StringIO()):
            pc.connectivity_control('wifi', 'on')
        invoke.assert_any_call(pc.BIN / 'wifi', 'on')
        invoke.assert_any_call('nmcli', 'radio', 'wifi')

    def test_sync_off_drains_inflight_job(self):
        def state(unit, user=False):
            return {'ActiveState': 'inactive' if unit == 'drive-sync.timer' else 'activating'}
        with patch.object(pc, 'call', return_value='') as invoke, \
                patch.object(pc, 'unit_state', side_effect=state), \
                contextlib.redirect_stdout(io.StringIO()) as output:
            pc.connectivity_control('sync', 'off')
        invoke.assert_called_once_with('systemctl', '--user', 'stop',
                                       'drive-sync.timer', timeout=20)
        self.assertIn('JOB=ACTIVATING', output.getvalue())
        self.assertIn('tidak dihentikan', output.getvalue())

    def test_sync_on_uses_current_policy(self):
        def state(unit, user=False):
            return {'ActiveState': 'active' if unit == 'drive-sync.timer' else 'inactive'}
        with patch.object(pc, 'sync_mode') as policy, \
                patch.object(pc, 'unit_state', side_effect=state), \
                contextlib.redirect_stdout(io.StringIO()):
            pc.connectivity_control('sync', 'on')
        policy.assert_called_once_with(True)

    def test_vault_off_does_not_interrupt_backup(self):
        with patch.object(pc, 'unit_state', return_value={'ActiveState': 'activating'}), \
                patch.object(pc, 'automatic_unit') as owner:
            with self.assertRaisesRegex(pc.Unavailable, 'backup Vaultwarden'):
                pc.connectivity_control('vault', 'off')
        owner.assert_not_called()

    def test_vault_off_uses_existing_systemd_owner(self):
        def state(unit, user=False):
            return {'ActiveState': 'inactive', 'UnitFileState': 'disabled'}
        with patch.object(pc, 'unit_state', side_effect=state), \
                patch.object(pc, 'automatic_unit') as owner, \
                contextlib.redirect_stdout(io.StringIO()) as output:
            pc.connectivity_control('vault', 'off')
        owner.assert_called_once_with('vaultwarden-backup.path', False)
        self.assertIn('VAULT_BACKUP=OFF', output.getvalue())

    def test_vault_off_resets_failed_service_after_intentional_stop(self):
        service_states = iter([
            {'ActiveState': 'inactive'},
            {'ActiveState': 'failed'},
            {'ActiveState': 'inactive'},
        ])

        def state(unit, user=False):
            if unit == 'vaultwarden-backup.service':
                return next(service_states)
            return {'ActiveState': 'inactive', 'UnitFileState': 'disabled'}

        with patch.object(pc, 'unit_state', side_effect=state), \
                patch.object(pc, 'automatic_unit') as owner, \
                patch.object(pc, 'call', return_value='') as invoke, \
                contextlib.redirect_stdout(io.StringIO()) as output:
            pc.connectivity_control('vault', 'off')
        owner.assert_called_once_with('vaultwarden-backup.path', False)
        invoke.assert_called_once_with('sudo', '-n', 'systemctl', 'reset-failed',
                                       'vaultwarden-backup.service', timeout=15)
        self.assertIn('VAULT_BACKUP=OFF', output.getvalue())


if __name__ == '__main__':
    unittest.main(verbosity=2)
