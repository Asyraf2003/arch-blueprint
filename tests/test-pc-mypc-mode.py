"""MYPC remains active in both PC modes; other owners keep original policy."""
import importlib.machinery
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import call, patch

SOURCE = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/bin/pc'
loader = importlib.machinery.SourceFileLoader('mypc_mode_pc', str(SOURCE))
spec = importlib.util.spec_from_loader(loader.name, loader)
pc = importlib.util.module_from_spec(spec)
loader.exec_module(pc)


class ModeIndependentMYPC(unittest.TestCase):
    def verify_work_mode(self, ai):
        with (patch.object(pc, 'call', return_value='') as native_call,
              patch.object(pc, 'sync_mode') as sync,
              patch.object(pc, 'smart_wifi') as wifi,
              patch.object(pc, 'automatic_unit') as automatic):
            pc.work_mode(ai)
        native_call.assert_any_call(pc.BIN / 'wifi', 'on')
        self.assertNotIn(call(pc.BIN / 'hp', 'kde', 'on', timeout=20), native_call.call_args_list)
        sync.assert_called_once_with(True)
        wifi.assert_called_once_with(ai)
        self.assertNotIn(call('vaultwarden-backup.path', ai), automatic.call_args_list)
        self.assertEqual(automatic.call_args_list, [call('blueprint-taskfirst.service', ai)])

    def test_default_keeps_drive_on_and_vault_independent(self):
        self.verify_work_mode(False)

    def test_ai_keeps_drive_on_and_vault_independent(self):
        self.verify_work_mode(True)

    def test_vault_backup_unit_allows_intentional_sigterm_and_setup_ignores_pc_mode(self):
        unit = (SOURCE.parents[1] / 'vaultwarden/vaultwarden-backup.service').read_text()
        self.assertIn('SuccessExitStatus=SIGTERM', unit)
        self.assertIn('Restart=on-failure', unit)
        setup = (SOURCE.parents[4] / 'scripts/setup-vaultwarden-backup.sh').read_text()
        self.assertIn('sudo systemctl enable --now vaultwarden-backup.path', setup)
        self.assertNotIn('disable --now vaultwarden-backup.path', setup)

    def test_openbox_starts_sync_in_every_saved_mode(self):
        autostart = (SOURCE.parents[1] / 'openbox/autostart').read_text()
        self.assertIn('ai|off|default) "$HOME/.local/bin/ds" on ;;', autostart)
        self.assertNotIn('off|default) "$HOME/.local/bin/ds" off ;;', autostart)

    def test_drive_on_starts_timer_and_verifies_state(self):
        with (patch.object(pc, 'call', return_value='') as subprocess_call,
              patch.object(pc, 'unit_state', return_value={'ActiveState': 'active'})):
            pc.sync_mode(True)
        subprocess_call.assert_called_once_with(
            'systemctl', '--user', 'start', 'drive-sync.timer')


if __name__ == '__main__':
    unittest.main()
