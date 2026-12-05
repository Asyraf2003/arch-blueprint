"""KDE background toggle and unified HP help; no physical daemon or pairing changes."""
import contextlib
import importlib.machinery
import importlib.util
import io
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/bin'


def load(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


kde = load('hp_kde_control', ROOT / 'hp-kde')
hp = load('hp_ecosystem', ROOT / 'hp')


class KDEBackground(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        home = Path(self.tmp.name)
        self.paths = ((home / '.config/autostart/org.kde.kdeconnect.daemon.desktop', kde.AUTOSTART),
                      (home / '.local/share/dbus-1/services/org.kde.kdeconnect.service', kde.DBUS))
        p = patch.object(kde, 'masks', return_value=self.paths)
        p.start()
        self.addCleanup(p.stop)

    def test_off_on_disable_both_activation_paths_without_unpairing(self):
        with (patch.object(kde, 'reload_dbus') as reload,
              patch.object(kde, 'stop_native') as stopped,
              patch.object(kde, 'start_native') as started,
              patch.object(kde, 'pids', return_value=[]),
              patch.dict('os.environ', {'DISPLAY': ''}),
              contextlib.redirect_stdout(io.StringIO())):
            kde.disable()
            self.assertTrue(kde.checked_masks())
            self.assertEqual(reload.call_count, 1)
            stopped.assert_called_once()
            self.assertTrue(all(path.read_text() == expected for path, expected in self.paths))
            kde.enable()
            self.assertFalse(kde.checked_masks())
            self.assertEqual(reload.call_count, 2)
            started.assert_called_once()

    def test_native_process_replaced_by_package_upgrade_is_still_native(self):
        self.assertTrue(kde.native_executable('/usr/bin/kdeconnectd'))
        self.assertTrue(kde.native_executable('/usr/bin/kdeconnectd (deleted)'))
        self.assertFalse(kde.native_executable('/tmp/kdeconnectd'))
        self.assertFalse(kde.native_executable('/usr/bin/kdeconnectd-old (deleted)'))

    def test_off_refuses_foreign_daemon_before_writing_any_mask(self):
        with patch.object(kde, 'pids', side_effect=kde.Unavailable('foreign KDE process')), \
                patch.object(kde, 'write_masks') as write:
            with self.assertRaisesRegex(kde.Unavailable, 'foreign KDE process'):
                kde.disable()
        write.assert_not_called()
        self.assertTrue(all(not path.exists() for path, _ in self.paths))

    def test_openbox_login_and_pc_mode_do_not_autostart_kde_or_mirroring(self):
        autostart = (ROOT.parent/'openbox/autostart').read_text()
        self.assertNotIn('"$HOME/bin/hp" kde on', autostart)
        self.assertNotIn('KDE Connect background', autostart)
        self.assertNotIn('"$HOME/bin/hp" wireless on', autostart)
        pc_source = (ROOT / 'pc').read_text()
        self.assertNotIn("'kde','on'", pc_source)
        self.assertNotIn("'kde', 'on'", pc_source)

    def test_foreign_autostart_refused_unchanged(self):
        path = self.paths[0][0]
        path.parent.mkdir(parents=True)
        path.write_text('user owned custom startup')
        with self.assertRaisesRegex(kde.Unavailable, 'pihak lain'):
            kde.checked_masks()
        self.assertEqual(path.read_text(), 'user owned custom startup')

    def test_status_never_starts_kde(self):
        with patch.object(kde, 'pids', return_value=[123]), \
                patch.object(kde, 'start_native') as start, \
                contextlib.redirect_stdout(io.StringIO()) as output:
            kde.status()
        self.assertIn('KDE_BACKGROUND=ON', output.getvalue())
        start.assert_not_called()

    def test_partial_override_is_not_silently_removed(self):
        path, body = self.paths[0]
        path.parent.mkdir(parents=True)
        path.write_text(body)
        with self.assertRaisesRegex(kde.Unavailable, 'parsial'):
            kde.checked_masks()

    def test_help_can_run_without_desktop_service(self):
        with contextlib.redirect_stdout(io.StringIO()) as output:
            kde.main(['help'])
        self.assertIn('hp kde {status|on|off}', output.getvalue())


class EcosystemHelp(unittest.TestCase):
    def test_hp_help_contains_every_phone_control(self):
        with contextlib.redirect_stdout(io.StringIO()) as output:
            self.assertEqual(hp.run(['help']), 0)
        text = output.getvalue()
        for snippet in ('hp kde', 'hp wireless', 'hp recover', 'hp hub', 'Copilot + H', 'USB'):
            self.assertIn(snippet, text)
        self.assertNotIn('tidak mengubah KDE background', text)
        self.assertIn('satu-satunya saklar fitur HP', text)

    def test_hp_dispatches_recover_to_hp_wireless(self):
        with patch.object(hp.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0)) as command:
            self.assertEqual(hp.run(['recover']), 0)
        argv = command.call_args.args[0]
        self.assertEqual(argv[0], hp.sys.executable)
        self.assertEqual(Path(argv[1]).name, 'hp-wireless')
        self.assertEqual(argv[2:], ['recover'])

    def test_hp_dispatches_kde_without_activating_other_owner(self):
        with patch.object(hp.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0)) as command:
            self.assertEqual(hp.run(['kde', 'status']), 0)
        argv = command.call_args.args[0]
        self.assertEqual(argv[0], hp.sys.executable)
        self.assertEqual(Path(argv[1]).name, 'hp-kde')
        self.assertEqual(argv[2:], ['status'])


class CopilotHpToggleTests(unittest.TestCase):
    def setUp(self):
        self.shortcut = load('zenbook_shortcut_hp_test', ROOT / 'zenbook-shortcut')

    def test_copilot_h_off_to_on_starts_kde_and_wireless(self):
        state = {'kde': 'OFF', 'wireless': False}
        calls = []
        notes = []

        def fake_call(*args, query=False, limit=None, cwd=None):
            name = Path(args[0]).name
            rest = args[1:]
            calls.append((name, rest))
            if name == 'hp-wireless':
                if rest == ('status',):
                    return 'HP_WIRELESS=' + ('ON' if state['wireless'] else 'OFF')
                if rest == ('on',):
                    state['wireless'] = True
                    return 'HP_WIRELESS=ON'
                if rest == ('off',):
                    state['wireless'] = False
                    return 'HP_WIRELESS=OFF'
            if name == 'hp' and rest[:1] == ('kde',):
                if rest == ('kde', 'status'):
                    return f"KDE_BACKGROUND={state['kde']}\nKDE_PAIRING=PRESERVED"
                if rest == ('kde', 'on'):
                    state['kde'] = 'ON'
                    return 'KDE_BACKGROUND=ON'
                if rest == ('kde', 'off'):
                    state['kde'] = 'OFF'
                    return 'KDE_BACKGROUND=OFF'
            raise AssertionError((name, rest))

        with patch.object(self.shortcut, 'call', side_effect=fake_call), \
                patch.object(self.shortcut, 'notify', side_effect=notes.append), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            self.shortcut.toggle('hp')
        self.assertEqual(state, {'kde': 'ON', 'wireless': True})
        self.assertIn(('hp', ('kde', 'on')), calls)
        self.assertIn(('hp-wireless', ('on',)), calls)
        self.assertLess(calls.index(('hp', ('kde', 'on'))), calls.index(('hp-wireless', ('on',))))
        self.assertIn('HP ON', out.getvalue())
        self.assertEqual(len(notes), 1)

    def test_copilot_h_on_to_off_stops_both_even_when_only_kde_is_on(self):
        state = {'kde': 'ON', 'wireless': False}
        calls = []

        def fake_call(*args, query=False, limit=None, cwd=None):
            name = Path(args[0]).name
            rest = args[1:]
            calls.append((name, rest))
            if name == 'hp-wireless':
                if rest == ('status',):
                    return 'HP_WIRELESS=' + ('ON' if state['wireless'] else 'OFF')
                if rest == ('off',):
                    state['wireless'] = False
                    return 'HP_WIRELESS=OFF'
            if name == 'hp' and rest[:1] == ('kde',):
                if rest == ('kde', 'status'):
                    return f"KDE_BACKGROUND={state['kde']}\nKDE_PAIRING=PRESERVED"
                if rest == ('kde', 'off'):
                    state['kde'] = 'OFF'
                    return 'KDE_BACKGROUND=OFF'
            raise AssertionError((name, rest))

        with patch.object(self.shortcut, 'call', side_effect=fake_call), \
                patch.object(self.shortcut, 'notify'), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            self.shortcut.toggle('hp')
        self.assertEqual(state, {'kde': 'OFF', 'wireless': False})
        self.assertIn(('hp-wireless', ('off',)), calls)
        self.assertIn(('hp', ('kde', 'off')), calls)
        self.assertIn('HP OFF', out.getvalue())

    def test_copilot_h_on_reports_honest_status_when_phone_not_reachable(self):
        state = {'kde': 'OFF', 'wireless': False}
        calls = []
        notes = []

        def fake_call(*args, query=False, limit=None, cwd=None):
            name = Path(args[0]).name
            rest = args[1:]
            calls.append((name, rest))
            if name == 'hp-wireless':
                if rest == ('status',):
                    return 'HP_WIRELESS=OFF'
                if rest == ('on',):
                    raise self.shortcut.Unavailable('KDE_NOT_REACHABLE: POCO belum reachable')
                if rest == ('off',):
                    state['wireless'] = False
                    return 'HP_WIRELESS=OFF'
            if name == 'hp' and rest[:1] == ('kde',):
                if rest == ('kde', 'status'):
                    return f"KDE_BACKGROUND={state['kde']}\nKDE_PAIRING=PRESERVED"
                if rest == ('kde', 'on'):
                    state['kde'] = 'ON'
                    return 'KDE_BACKGROUND=ON'
                if rest == ('kde', 'off'):
                    state['kde'] = 'OFF'
                    return 'KDE_BACKGROUND=OFF'
            raise AssertionError((name, rest))

        with patch.object(self.shortcut, 'call', side_effect=fake_call), \
                patch.object(self.shortcut, 'notify', side_effect=notes.append), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            self.shortcut.toggle('hp')
        self.assertEqual(state, {'kde': 'ON', 'wireless': False})
        self.assertNotIn(('hp', ('kde', 'off')), calls)
        # Never falsely claim "HP ON" when KDE_NOT_REACHABLE!
        self.assertIn('HP belum tersambung', out.getvalue())
        self.assertNotIn('HP ON', out.getvalue())
        self.assertIn('KDE_NOT_REACHABLE', out.getvalue())
        self.assertEqual(len(notes), 1)
        self.assertIn('HP belum tersambung', notes[0])

        # Second Copilot+H press turns both OFF cleanly (masks re-applied).
        with patch.object(self.shortcut, 'call', side_effect=fake_call), \
                patch.object(self.shortcut, 'notify', side_effect=notes.append), \
                contextlib.redirect_stdout(io.StringIO()) as out_off:
            self.shortcut.toggle('hp')
        self.assertEqual(state, {'kde': 'OFF', 'wireless': False})
        self.assertIn(('hp', ('kde', 'off')), calls)
        self.assertIn('HP OFF', out_off.getvalue())

    def test_copilot_h_on_reports_sync_on_screen_off_when_adb_mdns_missing(self):
        state = {'kde': 'OFF', 'wireless': False}
        notes = []

        def fake_call(*args, query=False, limit=None, cwd=None):
            name = Path(args[0]).name
            rest = args[1:]
            if name == 'hp-wireless':
                if rest == ('status',):
                    return 'HP_WIRELESS=OFF'
                if rest == ('on',):
                    raise self.shortcut.Unavailable('KDE_ADB_DISCOVERY_MISSING: tidak melihat _adb-tls-connect._tcp')
            if name == 'hp' and rest[:1] == ('kde',):
                if rest == ('kde', 'status'):
                    return f"KDE_BACKGROUND={state['kde']}\nKDE_PAIRING=PRESERVED"
                if rest == ('kde', 'on'):
                    state['kde'] = 'ON'
                    return 'KDE_BACKGROUND=ON'
            raise AssertionError((name, rest))

        with patch.object(self.shortcut, 'call', side_effect=fake_call), \
                patch.object(self.shortcut, 'notify', side_effect=notes.append), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            self.shortcut.toggle('hp')
        self.assertEqual(state, {'kde': 'ON', 'wireless': False})
        self.assertIn('HP: Sync ON, Layar OFF (KDE_ADB_DISCOVERY_MISSING)', out.getvalue())
        self.assertIn('KDE Connect tersambung', notes[0])


if __name__ == '__main__':
    unittest.main(verbosity=2)
