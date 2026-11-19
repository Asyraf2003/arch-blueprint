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
        native_call.assert_any_call(pc.BIN / 'hp', 'kde', 'on', timeout=20)
        sync.assert_called_once_with(True)
        wifi.assert_called_once_with(ai)
        self.assertIn(call('vaultwarden-backup.path', ai), automatic.call_args_list)
        self.assertIn(call('blueprint-taskfirst.service', ai), automatic.call_args_list)
        self.assertEqual(len(automatic.call_args_list), 2)

    def test_default_keeps_drive_on_and_backup_off(self):
        self.verify_work_mode(False)

    def test_ai_keeps_drive_on_and_backup_on(self):
        self.verify_work_mode(True)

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
