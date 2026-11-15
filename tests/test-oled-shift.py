#!/usr/bin/env python3
"""Temporary-file/provider tests. Never open the real display or start units."""
import copy
import importlib.machinery
import importlib.util
import json
import os
import re
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import MagicMock, patch


ROOT = Path(__file__).resolve().parents[1]


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


shift = module('oled_shift', ROOT / 'desired/host/zenbook/oled/shift.py')
deploy = module('oled_deploy', ROOT / 'pilot/oled-shift.py')
EDID = '00' * 128


def xrandr_text(extra='', geometry='1920x1200+0+0', orientation='normal'):
    return f'''Screen 0: minimum 320 x 200, current 1920 x 1200, maximum 16384 x 16384
eDP-1 connected primary {geometry} (0x51) {orientation} (normal left inverted right x axis y axis) 302mm x 189mm
    EDID:
''' + ''.join('        ' + EDID[i:i+32] + '\n' for i in range(0, len(EDID), 32)) + '''    CRTC: 0
    Transform: 1.000000 0.000000 0.000000
               0.000000 1.000000 0.000000
               0.000000 0.000000 1.000000
              filter:
    1920x1200 (0x51) 154MHz +HSync -VSync *current +preferred
''' + extra


class Event:
    def __init__(self, waits=None, callback=None):
        self.values = iter(waits or [False] * 9)
        self.delays = []
        self.callback = callback
        self.stopped = False

    def is_set(self):
        return self.stopped

    def set(self):
        self.stopped = True

    def wait(self, delay):
        self.delays.append(delay)
        if self.callback:
            self.callback()
        return next(self.values, True)


class Engine(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='oled-engine-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.run = self.root / 'runtime'
        self.proof = self.root / 'state/native-probe.json'
        self.view = shift.parse_xrandr(xrandr_text())
        self.calls = []
        self.on = True
        self.fail_after_apply = False
        self.event = Event()
        self.rendering = False
        self.offset = [0, 0]
        for name, replacement in [('runtime', lambda: self.run), ('proof_path', lambda: self.proof),
                                  ('session', lambda: ':0:1234:5678'),
                                  ('snapshot', lambda: copy.deepcopy(self.view)),
                                  ('source_hash', lambda: 'helper-and-plugin-fixture'),
                                  ('start_renderer', self.start_renderer), ('stop_renderer', self.stop_renderer),
                                  ('render_offset', self.fake_render_offset),
                                  ('render_status', lambda lease: dict(pid=99, serial=1, offset=list(self.offset))),
                                  ('command', self.command)]:
            mock = patch.object(shift, name, replacement)
            mock.start()
            self.addCleanup(mock.stop)
        event = patch.object(shift.threading, 'Event', lambda: self.event)
        event.start()
        self.addCleanup(event.stop)

    def start_renderer(self, lease):
        self.rendering = True
        self.offset = [0, 0]
        lease['renderer'] = dict(pid=99, start='owned')
        shift.atomic_json(shift.lease_path(), lease)
        self.calls.append(('render-start',))

    def stop_renderer(self, lease):
        self.rendering = False
        self.offset = [0, 0]
        self.calls.append(('render-stop',))

    def fake_render_offset(self, lease, offset):
        self.offset = list(offset)
        self.calls.append(('render', *offset))
        if self.fail_after_apply:
            self.fail_after_apply = False
            raise shift.Unavailable('simulated failure after render changed')

    def command(self, *args):
        self.calls.append(args)
        self.assertEqual(args, ('xset', 'q'), 'all display-control writes are forbidden')
        return 'DPMS is Enabled\n  Monitor is ' + ('On' if self.on else 'Off') + '\n'

    def grant_fixture_proof(self):
        shift.atomic_json(self.proof, dict(api_pass=True, backend='PICOM_XRENDER', source_sha256=shift.source_hash(),
                          panel=shift.identity(self.view), frame=self.view['frame']))

    def lease(self, offset=(1, 0)):
        self.rendering = True
        self.offset = list(offset)
        value = dict(schema=2, renderer=dict(pid=99, start='owned'), session=':0:1234:5678', panel=shift.identity(self.view),
                     source_sha256=shift.source_hash(), frame=self.view['frame'], allowed_offsets=[list(offset)])
        shift.atomic_json(shift.lease_path(), value)
        return value

    def test_normal_capability_list_is_not_mistaken_for_active_rotation(self):
        shift.baseline(self.view)
        for orientation in ('left', 'inverted', 'normal x axis'):
            with self.subTest(orientation=orientation), self.assertRaises(shift.Unavailable):
                shift.baseline(shift.parse_xrandr(xrandr_text(orientation=orientation)))

    def test_negative_external_output_is_detected_and_refused(self):
        external = xrandr_text().replace('Screen 0:', 'Ignored 0:').replace('eDP-1', 'HDMI-1')
        external = external.replace('1920x1200+0+0 (0x51)', '1920x1200-1920+0 (0x51)')
        view = shift.parse_xrandr(xrandr_text(extra=external))
        self.assertEqual(view['active'], ['eDP-1', 'HDMI-1'])
        with self.assertRaises(shift.Unavailable):
            shift.baseline(view)

    def test_probe_reads_back_all_positions_restores_and_stays_off(self):
        original = copy.deepcopy(self.view)
        shift.execute(probe=True)
        self.assertEqual(self.view, original)
        proof = json.loads(self.proof.read_text())
        self.assertTrue(proof['api_pass'])
        self.assertEqual(proof['offsets'], [list(x) for x in shift.POSITIONS[1:] + ((0, 0),)])
        self.assertEqual(proof['interval_seconds'], 60)
        self.assertFalse(proof['physical_pixels_verified'])
        self.assertFalse(shift.lease_path().exists())
        self.assertEqual(len([x for x in self.calls if x[0] == 'render']), 9)
        self.assertTrue(all(x == ('xset', 'q') for x in self.calls if x[0] == 'xset'))

    def test_partial_provider_failure_restores_and_invalidates_old_pass(self):
        self.grant_fixture_proof()
        self.fail_after_apply = True
        with self.assertRaisesRegex(shift.Unavailable, 'simulated failure'):
            shift.execute(probe=True)
        self.assertTrue(shift.neutral(self.view))
        self.assertFalse(json.loads(self.proof.read_text())['api_pass'])
        self.assertFalse(shift.lease_path().exists())

    def test_interrupt_restores_without_successful_proof(self):
        self.event = Event([True])
        with self.assertRaisesRegex(shift.Unavailable, 'dihentikan'):
            shift.execute(probe=True)
        self.assertTrue(shift.neutral(self.view))
        self.assertFalse(json.loads(self.proof.read_text())['api_pass'])

    def test_worker_is_gated_before_native_proof(self):
        with self.assertRaises(shift.Unavailable):
            shift.execute()
        self.assertFalse(any(x[0] == 'render' for x in self.calls))
        self.assertFalse(shift.lease_path().exists())

    def test_manual_transform_is_preserved(self):
        self.view['panel']['matrix'][0] = 1.2
        with self.assertRaises(shift.Unavailable):
            shift.execute(probe=True)
        self.assertEqual(self.calls, [])
        self.assertEqual(self.view['panel']['matrix'][0], 1.2)

    def test_crash_lease_can_recover_without_worker(self):
        self.lease()
        self.assertEqual(shift.recover(), 'RESTORED_RENDERER_STOPPED')
        self.assertTrue(shift.neutral(self.view))

    def test_foreign_transform_is_never_overwritten_during_recovery(self):
        self.lease()
        self.view['panel']['matrix'][2] = 2.
        shift.recover()
        self.assertEqual(self.view['panel']['matrix'][2], 2.)
        self.assertFalse(shift.lease_path().exists())

    def test_hotplug_recovery_preserves_new_framebuffer(self):
        self.lease()
        self.view['frame'] = [3840, 1200]
        self.view['active'].append('HDMI-1')
        shift.recover()
        self.assertEqual(self.view['frame'], [3840, 1200])
        self.assertEqual(self.calls, [('render-stop',)])
        self.assertEqual(self.view['active'], ['eDP-1', 'HDMI-1'])

    def test_changed_panel_identity_refuses_recovery(self):
        self.lease()
        self.view['panel']['edid'] = 'different'
        shift.recover()
        self.assertEqual(self.view['panel']['edid'], 'different')

    def test_other_live_x_session_is_preserved(self):
        self.lease()
        with patch.object(shift, 'session', return_value=':0:111:222'), \
                patch.object(shift, 'server_alive', return_value=True):
            shift.recover()
        self.assertEqual(self.calls, [('render-stop',)])

    def test_dead_x_server_receipt_clears_without_display_write(self):
        self.lease()
        with patch.object(shift, 'session', return_value=':0:111:222'), \
                patch.object(shift, 'server_alive', return_value=False):
            self.assertEqual(shift.recover(), 'RESTORED_RENDERER_STOPPED')
        self.assertFalse(any(call[0] == 'render' for call in self.calls))

    def test_x_logout_cleans_dead_server_lease_without_opening_display(self):
        self.lease()
        with patch.object(shift, 'session', side_effect=OSError('socket gone')), \
                patch.object(shift, 'server_alive', return_value=False):
            self.assertEqual(shift.recover(), 'RESTORED_RENDERER_STOPPED')
        self.assertFalse(any(call[0] == 'render' for call in self.calls))
        self.assertFalse(shift.lease_path().exists())

    def test_active_session_requires_exact_owner_source_and_filter(self):
        self.grant_fixture_proof()
        self.lease()
        shift.active_session()
        self.view['panel']['filter'] = 'bilinear'
        with self.assertRaises(shift.Unavailable):
            shift.active_session()

    def test_worker_can_start_while_display_is_off_without_waking_it(self):
        self.grant_fixture_proof()
        self.on = False
        self.event = Event([True])
        shift.execute()
        self.assertFalse(any(x[0] == 'render' for x in self.calls))

    def test_x_server_replacement_stops_worker_without_display_writes(self):
        self.grant_fixture_proof()
        self.event = Event([False])
        with patch.object(shift, 'session', side_effect=[':0:1234:5678', ':0:99:100', ':0:99:100']), \
                patch.object(shift, 'server_alive', return_value=False), \
                self.assertRaisesRegex(shift.Unavailable, 'server X11 berubah'):
            shift.execute()
        self.assertFalse(any(x[0] == 'render' for x in self.calls))
        self.assertFalse(shift.lease_path().exists())

    def test_worker_interval_is_operator_60s_and_skips_sleep_catchup(self):
        self.grant_fixture_proof()
        self.event = Event([False, False, True])
        with patch.object(shift.time, 'clock_gettime', side_effect=[0, 60, 240]):
            shift.execute()
        mutations = [x for x in self.calls if x[0] == 'render']
        self.assertEqual(len(mutations), 2)
        self.assertEqual(self.event.delays, [60, 60, 60])
        self.assertTrue(shift.neutral(self.view))

    def test_many_steps_never_accumulate_displacement(self):
        self.grant_fixture_proof()
        self.event = Event([False] * 20 + [True])
        with patch.object(shift.time, 'clock_gettime', side_effect=range(0, 1260, 60)):
            shift.execute()
        mutations = [x for x in self.calls if x[0] == 'render']
        for args in mutations:
            self.assertLessEqual(abs(args[1]), 1)
            self.assertLessEqual(abs(args[2]), 1)
        self.assertEqual(self.view['panel']['matrix'], list(shift.IDENTITY))
        self.assertTrue(shift.neutral(self.view))

    def test_off_display_is_not_shifted_or_forced_on(self):
        self.grant_fixture_proof()
        self.event = Event([False, True], callback=lambda: setattr(self, 'on', False))
        with patch.object(shift.time, 'clock_gettime', side_effect=[0, 60]):
            shift.execute()
        self.assertFalse(any(x[0] == 'render' for x in self.calls))
        self.assertTrue(all(x == ('xset', 'q') for x in self.calls if x[0] == 'xset'))

    def test_stale_source_or_panel_proof_cannot_activate(self):
        self.grant_fixture_proof()
        self.view['panel']['edid'] = 'other-panel'
        with self.assertRaises(shift.Unavailable):
            shift.require_proof(self.view)
        self.grant_fixture_proof()
        with patch.object(shift, 'source_hash', return_value='changed-source'):
            with self.assertRaises(shift.Unavailable):
                shift.require_proof(self.view)

    def test_singleton_lock_refuses_concurrent_worker(self):
        with shift.lock(), self.assertRaises(shift.Unavailable):
            with shift.lock():
                self.fail('second worker acquired lock')

    def test_symlink_runtime_is_refused(self):
        foreign = self.root / 'foreign'
        foreign.mkdir()
        self.run.symlink_to(foreign, target_is_directory=True)
        with self.assertRaises(shift.Unavailable):
            with shift.lock():
                self.fail('followed symlink')


class RendererBoundary(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='oled-render-boundary-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.plugin = self.root / 'oled-render.so'
        self.plugin.write_bytes(b'compiled fixture')
        for name, replacement in [('runtime', lambda: self.root / 'run'),
                                  ('plugin_path', lambda: self.plugin), ('compositor_owner', lambda: 0)]:
            mock = patch.object(shift, name, replacement)
            mock.start(); self.addCleanup(mock.stop)

    def test_existing_compositor_is_never_replaced(self):
        with patch.object(shift, 'compositor_owner', return_value=42), \
                patch.object(shift.subprocess, 'Popen') as spawn, self.assertRaises(shift.Unavailable):
            shift.start_renderer({})
        spawn.assert_not_called()

    def test_spawn_uses_owned_plugin_vsync_and_full_render(self):
        lease = dict(schema=2)
        with patch.object(shift.subprocess, 'Popen', return_value=MagicMock(pid=99)) as spawn, \
                patch.object(shift, 'process_token', return_value='owned'), \
                patch.object(shift, 'render_offset'):
            shift.start_renderer(lease)
        args = spawn.call_args.args[0]
        self.assertEqual(args[0], '/usr/bin/picom')
        for arg in ('--config=/dev/null', '--backend=xrender', '--vsync', '--no-use-damage', '--dbus'):
            self.assertIn(arg, args)
        self.assertEqual(lease['renderer'], dict(pid=99, start='owned'))

    def test_acknowledgement_requires_current_request_serial(self):
        lease = dict(renderer=dict(pid=99, start='owned'))
        with patch.object(shift.time, 'monotonic_ns', return_value=123), \
                patch.object(shift, 'renderer_alive', return_value=True), \
                patch.object(shift, 'repaint'), \
                patch.object(shift, 'render_status', return_value=dict(serial=123, offset=[1, 0])):
            shift.render_offset(lease, (1, 0))
        self.assertEqual((shift.runtime() / 'render-offset').read_text(), '123 1 0\n')

    def test_reused_pid_is_never_signalled(self):
        with patch.object(shift, 'process_token', return_value='new-owner'), \
                patch.object(shift.os, 'kill') as kill:
            shift.stop_renderer(dict(renderer=dict(pid=99, start='old-owner')))
        kill.assert_not_called()

    def test_same_pid_exec_of_another_program_is_never_signalled(self):
        with patch.object(shift, 'process_token', return_value='owned'), \
                patch.object(Path, 'read_bytes', return_value=b'/usr/bin/unrelated\0'), \
                patch.object(shift.os, 'kill') as kill, self.assertRaises(shift.Unavailable):
            shift.stop_renderer(dict(renderer=dict(pid=99, start='owned')))
        kill.assert_not_called()

    def test_plugin_change_invalidates_source_proof_identity(self):
        before = shift.source_hash()
        self.plugin.write_bytes(b'different plugin')
        self.assertNotEqual(shift.source_hash(), before)

    def test_old_randr_lease_requires_its_old_recovery_helper(self):
        shift.atomic_json(shift.lease_path(), dict(schema=1))
        with self.assertRaisesRegex(shift.Unavailable, 'RandR lama'):
            shift.recover()
        self.assertTrue(shift.lease_path().exists())



class Deployment(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='oled-install-')
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name) / 'home'
        self.home.mkdir()
        self.environment = patch.dict(os.environ, HOME=str(self.home),
                XDG_CONFIG_HOME=str(self.home / '.config'),
                XDG_STATE_HOME=str(self.home / '.local/state'),
                XDG_RUNTIME_DIR=str(self.home / 'runtime'))
        self.environment.start()
        self.addCleanup(self.environment.stop)
        self.plugin = self.home / 'build/render.so'
        def build():
            self.plugin.parent.mkdir(parents=True, exist_ok=True)
            self.plugin.write_bytes(b'compiled plugin fixture')
            self.plugin.chmod(0o755)
        for name, replacement in [('plugin_source', lambda: self.plugin), ('build_plugin', build)]:
            mock = patch.object(deploy, name, replacement)
            mock.start(); self.addCleanup(mock.stop)

    def test_install_and_reapply_are_bounded_and_do_not_activate(self):
        deploy.install()
        before = {str(target): target.read_bytes() for _, target, _ in deploy.assets()}
        deploy.install()
        self.assertEqual(len(deploy.verify()), 6)
        self.assertEqual(before, {str(target): target.read_bytes() for _, target, _ in deploy.assets()})
        self.assertFalse(any('wants' in str(p) for p in self.home.rglob('*')))
        self.assertEqual(deploy.receipt_path().parent.stat().st_mode & 0o777, 0o700)
        self.assertEqual(deploy.startup_path().read_text().count(deploy.startup_block()), 1)

    def test_old_four_file_receipt_upgrades_to_renderer_bundle(self):
        deploy.install()
        target = self.home / '.local/libexec/arch-blueprint/oled-render.so'
        receipt = json.loads(deploy.receipt_path().read_text())
        del receipt['files'][str(target)]
        deploy.receipt_path().write_text(json.dumps(receipt))
        target.unlink()
        deploy.install()
        self.assertEqual(len(deploy.verify()), 6)
        self.assertEqual(target.read_bytes(), b'compiled plugin fixture')

    def test_fresh_apply_preserves_bootstrap_canonical_cli_and_startup_links(self):
        cli = self.home / 'bin/oled'
        cli.parent.mkdir(parents=True)
        cli.symlink_to(ROOT / 'desired/host/zenbook/bin/oled')
        startup = deploy.startup_path();startup.parent.mkdir(parents=True)
        startup.symlink_to(ROOT / 'desired/host/zenbook/openbox/autostart')
        deploy.install();deploy.verify();deploy.install()
        self.assertTrue(cli.is_symlink());self.assertTrue(startup.is_symlink())

    def test_foreign_cli_link_is_refused_before_replacing_other_files(self):
        cli = self.home / 'bin/oled';cli.parent.mkdir(parents=True)
        foreign = self.home / 'operator-file';foreign.write_text('operator content')
        cli.symlink_to(foreign)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            deploy.install()
        self.assertEqual(foreign.read_text(), 'operator content')
        self.assertTrue(cli.is_symlink())
        self.assertFalse((self.home / '.local/libexec/arch-blueprint/oled-shift').exists())

    def test_existing_pc_startup_is_preserved_outside_oled_block(self):
        target = deploy.startup_path()
        target.parent.mkdir(parents=True)
        old = deploy.IMPORT + '\n# independent owner\n"$HOME/bin/pc" _session &\n'
        target.write_text(old)
        deploy.install()
        self.assertEqual(target.read_text().replace(deploy.startup_block(), ''), old)
        deploy.install()
        self.assertEqual(target.read_text().count(deploy.BEGIN), 1)

    def test_missing_import_or_changed_oled_block_preserves_all_files(self):
        target = deploy.startup_path()
        target.parent.mkdir(parents=True)
        for text in ['operator startup\n', deploy.IMPORT + '\n' + deploy.BEGIN + '\nchanged\n' + deploy.END + '\n']:
            target.write_text(text)
            with self.assertRaises(ValueError):
                deploy.install()
            self.assertEqual(target.read_text(), text)
            self.assertTrue(all(not path.exists() for _, path, _ in deploy.assets()))

    def test_unchanged_reconstruction_preserves_active_worker_lease(self):
        deploy.install()
        path = self.home / 'runtime/arch-blueprint/oled-shift-0/lease.json'
        path.parent.mkdir(parents=True)
        path.write_text('active')
        deploy.install()
        self.assertEqual(path.read_text(), 'active')
        deploy.verify()

    def test_first_boot_without_display_defers_activation_until_openbox(self):
        with patch.dict(os.environ, {'DISPLAY': ''}):
            deploy.reconstruct()
        deploy.verify()
        self.assertIn('"$HOME/bin/oled" _session', deploy.startup_path().read_text())

    def test_runtime_unit_and_pc_modes_are_independently_owned(self):
        loader = importlib.machinery.SourceFileLoader('pc_mode_test', str(ROOT / 'desired/host/zenbook/bin/pc'))
        spec = importlib.util.spec_from_loader(loader.name, loader)
        pc = importlib.util.module_from_spec(spec)
        loader.exec_module(pc)
        commands = []
        with patch.object(pc, 'MODE', self.home / 'mode'), \
                patch.object(pc, 'call', side_effect=lambda *args, **_: commands.append(tuple(map(str, args))) or ''), \
                patch.object(pc, 'stop_native'), patch.object(pc, 'cleanup_camera'), \
                patch.object(pc, 'native_audio'), patch.object(pc, 'camera_rule'), \
                patch.object(pc, 'verify_default'), patch.object(pc, 'sync_mode'), \
                patch.object(pc, 'smart_wifi'), patch.object(pc, 'automatic_unit'):
            pc.default_mode(announce=False)
            pc.work_mode(False)
            self.assertEqual(pc.mode(), 'off')
            pc.ai_mode()
            pc.work_mode(True)
            self.assertEqual(pc.mode(), 'ai')
        self.assertTrue(commands)
        self.assertFalse(any(Path(word).name == 'oled' or Path(word).name.startswith('blueprint-oled-')
                             for args in commands for word in args))
        worker = ('native-start', ['/usr/bin/python3', str(self.home / '.local/libexec/arch-blueprint/oled-shift'), 'run'])
        self.assertFalse(pc.owned(worker), 'AI shutdown must not own the OLED process')
        unit = (ROOT / 'desired/host/zenbook/oled/blueprint-oled-shift.service').read_text()
        self.assertIn('Restart=on-abnormal', unit)
        self.assertNotIn('pc ', unit)
        canonical = (ROOT / 'desired/host/zenbook/openbox/autostart').read_text()
        self.assertLess(canonical.index(deploy.IMPORT), canonical.index(deploy.BEGIN))

    def test_unowned_file_or_symlink_is_preserved(self):
        target = self.home / 'bin/oled'
        target.parent.mkdir()
        target.write_text('operator version')
        with self.assertRaises(ValueError):
            deploy.install()
        self.assertEqual(target.read_text(), 'operator version')
        target.unlink()
        target.symlink_to('/bin/true')
        with self.assertRaises(ValueError):
            deploy.install()

    def test_modified_install_is_preserved_and_verify_fails(self):
        deploy.install()
        target = self.home / 'bin/oled'
        target.write_text('local modification')
        with self.assertRaises(ValueError):
            deploy.verify()
        with self.assertRaises(ValueError):
            deploy.install()
        self.assertEqual(target.read_text(), 'local modification')

    def test_install_failure_rolls_back_only_targeted_files(self):
        unrelated = self.home / 'keep.txt'
        unrelated.write_text('keep')
        original = deploy.atomic
        calls = 0

        def fail_once(*args):
            nonlocal calls
            calls += 1
            if calls == 2:
                raise OSError('simulated copy error')
            return original(*args)

        with patch.object(deploy, 'atomic', fail_once), self.assertRaises(OSError):
            deploy.install()
        self.assertTrue(all(not target.exists() for _, target, _ in deploy.assets()))
        self.assertFalse(deploy.receipt_path().exists())
        self.assertEqual(unrelated.read_text(), 'keep')

    def test_receipt_failure_restores_previous_startup_and_all_four_files(self):
        target = deploy.startup_path()
        target.parent.mkdir(parents=True)
        before = deploy.IMPORT + '\noperator_startup &\n'
        target.write_text(before)
        original = deploy.atomic

        def fail_receipt(path, *args):
            if path == deploy.receipt_path():
                raise OSError('receipt failed')
            return original(path, *args)

        with patch.object(deploy, 'atomic', fail_receipt), self.assertRaises(OSError):
            deploy.install()
        self.assertEqual(target.read_text(), before)
        self.assertTrue(all(not path.exists() for _, path, _ in deploy.assets()))

    def test_active_or_crashed_lease_blocks_file_replacement(self):
        path = self.home / 'runtime/arch-blueprint/oled-shift-0/lease.json'
        path.parent.mkdir(parents=True)
        path.write_text('{}')
        with self.assertRaisesRegex(ValueError, 'oled off'):
            deploy.install()
        self.assertTrue(all(not target.exists() for _, target, _ in deploy.assets()))

    def test_native_failure_report_keeps_probe_journal_and_never_requests_on(self):
        deploy.install()
        results = [subprocess.CompletedProcess([], 1, '', 'probe failed'),
                   subprocess.CompletedProcess([], 0, json.dumps({'native_api': 'UNVERIFIED'}), ''),
                   subprocess.CompletedProcess([], 0, 'driver rejected transform', '')]
        with patch.object(deploy.subprocess, 'run', side_effect=results) as call, \
                self.assertRaises(ValueError):
            deploy.native()
        report = json.loads((deploy.receipt_path().parent / 'native-run.json').read_text())
        self.assertFalse(report['api_pass'])
        self.assertFalse(report['production_worker_started'])
        self.assertEqual(report['probe_journal'], 'driver rejected transform')
        self.assertTrue(all('on' not in args.args[0] for args in call.call_args_list))


class CLI(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='oled-cli-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.home = self.root / 'home'
        self.tools = self.root / 'tools'
        self.tools.mkdir()
        self.log = self.root / 'calls'
        helper = self.home / '.local/libexec/arch-blueprint/oled-shift'
        helper.parent.mkdir(parents=True)
        helper.write_text('#!/bin/bash\nprintf "helper %s\\n" "$*" >> "$OLED_TEST_LOG"\n'
                          'if [[ $1 == ready && ${OLED_TEST_REJECT:-0} == 1 ]]; then exit 7; fi\n'
                          'if [[ $1 == ready && ${OLED_TEST_NEEDS_PROOF:-0} == 1 && ! -e "$OLED_TEST_PROOF" ]]; then exit 7; fi\n'
                          'if [[ $1 == active-session && ( ! -e "$OLED_TEST_ACTIVE" || -e "$OLED_TEST_STALE" ) ]]; then exit 7; fi\n')
        helper.chmod(0o755)
        systemctl = self.tools / 'systemctl'
        systemctl.write_text('#!/bin/bash\nprintf "systemctl %s\\n" "$*" >> "$OLED_TEST_LOG"\n'
                              'if [[ $* == *reset-failed* && ${OLED_TEST_NEW_UNITS:-0} == 1 ]]; then exit 1; fi\n'
                              'if [[ $* == *is-active* ]]; then [[ -e "$OLED_TEST_ACTIVE" ]] && exit 0; exit 3; fi\n'
                              'if [[ $* == *"stop blueprint-oled-shift.service"* ]]; then rm -f "$OLED_TEST_ACTIVE" "$OLED_TEST_STALE"; fi\n'
                              'if [[ $* == *"start blueprint-oled-shift.service"* ]]; then : > "$OLED_TEST_ACTIVE"; fi\n'
                              'if [[ $* == *"start blueprint-oled-shift-probe.service"* ]]; then : > "$OLED_TEST_PROOF"; fi\n')
        systemctl.chmod(0o755)
        self.env = {**os.environ, 'HOME': str(self.home), 'PATH': str(self.tools) + ':' + os.environ['PATH'],
                    'DISPLAY': ':0', 'OLED_TEST_LOG': str(self.log),
                    'OLED_TEST_ACTIVE': str(self.root / 'active'),
                    'OLED_TEST_PROOF': str(self.root / 'proof'),
                    'OLED_TEST_STALE': str(self.root / 'stale')}

    def cli(self, *args, **extra):
        return subprocess.run(['bash', str(ROOT / 'desired/host/zenbook/bin/oled'), *args],
                              env={**self.env, **extra}, capture_output=True, text=True)

    def test_status_is_read_only_and_invalid_command_does_nothing(self):
        self.assertEqual(self.cli('invalid').returncode, 2)
        self.assertFalse(self.log.exists())
        self.assertEqual(self.cli('status').returncode, 0)
        self.assertEqual(self.log.read_text(), 'helper status\n')

    def test_unproven_source_cannot_start_production_unit(self):
        result = self.cli('on', OLED_TEST_REJECT='1')
        self.assertEqual(result.returncode, 7)
        self.assertNotIn('start blueprint-oled-shift.service', self.log.read_text())

    def test_off_stops_both_units_then_recovers(self):
        self.assertEqual(self.cli('off').returncode, 0)
        self.assertEqual(self.log.read_text().splitlines(), [
            'systemctl --user stop blueprint-oled-shift.service blueprint-oled-shift-probe.service',
            'helper recover'])

    def test_test_starts_only_probe_without_enable(self):
        self.assertEqual(self.cli('test').returncode, 0)
        log = self.log.read_text()
        self.assertIn('start blueprint-oled-shift-probe.service', log)
        self.assertNotIn('start blueprint-oled-shift.service', log)
        self.assertNotIn('enable', log)

    def test_session_starts_once_and_second_startup_keeps_worker(self):
        self.assertEqual(self.cli('_session').returncode, 0)
        self.assertEqual(self.cli('_session').returncode, 0)
        self.assertEqual(self.log.read_text().count('start blueprint-oled-shift.service'), 1)
        self.assertNotIn('start blueprint-oled-shift-probe.service', self.log.read_text())

    def test_fresh_source_session_probes_once_before_starting(self):
        self.assertEqual(self.cli('_session', OLED_TEST_NEEDS_PROOF='1').returncode, 0)
        log = self.log.read_text()
        self.assertLess(log.index('start blueprint-oled-shift-probe.service'),
                        log.index('start blueprint-oled-shift.service'))

    def test_first_install_unloaded_units_do_not_prevent_startup(self):
        self.assertEqual(self.cli('_session', OLED_TEST_NEW_UNITS='1').returncode, 0)
        self.assertIn('start blueprint-oled-shift.service', self.log.read_text())

    def test_stale_previous_x_worker_is_replaced_after_recovery(self):
        Path(self.env['OLED_TEST_ACTIVE']).touch()
        Path(self.env['OLED_TEST_STALE']).touch()
        self.assertEqual(self.cli('_session').returncode, 0)
        log = self.log.read_text()
        self.assertLess(log.index('stop blueprint-oled-shift.service'), log.index('helper recover'))
        self.assertLess(log.index('helper recover'), log.index('start blueprint-oled-shift.service'))

    def test_session_without_display_fails_before_systemctl(self):
        self.assertEqual(self.cli('_session', DISPLAY='').returncode, 1)
        self.assertFalse(self.log.exists())


class KernelPanelIdentity(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='oled-kernel-edid-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        raw = bytearray(128)
        raw[:8] = bytes.fromhex('00ffffffffffff00')
        raw[-1] = (-sum(raw)) % 256
        self.edid = bytes(raw)

    def connector(self, name, status='connected', data=None):
        path = self.root / name
        path.mkdir()
        (path / 'status').write_text(status + '\n')
        (path / 'edid').write_bytes(self.edid if data is None else data)

    def read_kernel(self):
        with patch.object(shift, 'Path', return_value=self.root):
            return shift.kernel_edid('eDP-1')

    def missing_property(self):
        return re.sub(r'    EDID:\n(?:        [0-9a-f]{32}\n)+', '', xrandr_text())

    def test_absent_randr_property_uses_current_kernel_identity(self):
        reader = MagicMock(return_value=self.edid)
        view = shift.parse_xrandr(self.missing_property(), edid_reader=reader)
        reader.assert_called_once_with('eDP-1')
        self.assertEqual(view['panel']['edid'], shift.hashlib.sha256(self.edid).hexdigest())
        shift.baseline(view)

    def test_published_randr_identity_does_not_read_kernel(self):
        reader = MagicMock(side_effect=AssertionError('unnecessary kernel read'))
        shift.parse_xrandr(xrandr_text(), edid_reader=reader)
        reader.assert_not_called()

    def test_malformed_randr_identity_is_not_silently_replaced(self):
        reader = MagicMock(return_value=self.edid)
        text = self.missing_property().replace('    CRTC:', '    EDID:\n        corrupt\n    CRTC:')
        with self.assertRaisesRegex(shift.Unavailable, 'EDID'):
            shift.parse_xrandr(text, edid_reader=reader)
        reader.assert_not_called()

    def test_kernel_identity_does_not_bypass_other_randr_guards(self):
        reader = MagicMock(return_value=self.edid)
        with self.assertRaises(shift.Unavailable):
            shift.parse_xrandr(self.missing_property().replace('    CRTC: 0\n', ''), edid_reader=reader)
        reader.assert_not_called()

    def test_unique_current_connected_kernel_panel_is_accepted(self):
        self.connector('card1-eDP-1')
        self.connector('card0-eDP-1', status='disconnected', data=b'')
        self.connector('card0-HDMI-A-1')
        self.assertEqual(self.read_kernel(), self.edid)

    def test_ambiguous_connected_kernel_panels_are_refused(self):
        self.connector('card1-eDP-1')
        self.connector('card0-eDP-1')
        with self.assertRaisesRegex(shift.Unavailable, 'tunggal'):
            self.read_kernel()

    def test_invalid_header_checksum_and_missing_extension_are_refused(self):
        path = self.root / 'card1-eDP-1'
        self.connector(path.name)
        corrupt = bytearray(self.edid);corrupt[10] ^= 1
        extension = bytearray(self.edid);extension[126] = 1
        extension[-1] = 0;extension[-1] = (-sum(extension)) % 256
        for raw in (b'', b'\0' * 128, bytes(corrupt), self.edid[:64], bytes(extension)):
            with self.subTest(length=len(raw)):
                (path / 'edid').write_bytes(raw)
                with self.assertRaisesRegex(shift.Unavailable, 'valid'):
                    self.read_kernel()


class StartupMetadata(unittest.TestCase):
    def test_initial_incomplete_panel_metadata_is_retried_without_guessing_identity(self):
        view = {'actual': 'driver panel identity'}
        with patch.object(shift, 'snapshot', side_effect=[shift.Unavailable('identitas/transform/filter eDP-1 tidak lengkap.'), view]), patch.object(shift.time, 'sleep') as sleep:
            self.assertEqual(shift.initial_snapshot(), view)
            sleep.assert_called_once_with(.25)

    def test_incomplete_panel_does_not_wait_forever(self):
        with patch.object(shift, 'snapshot', side_effect=shift.Unavailable('identitas/transform/filter eDP-1 tidak lengkap.')), patch.object(shift.time, 'monotonic', side_effect=[0,13]), patch.object(shift.time, 'sleep') as sleep:
            with self.assertRaises(shift.Unavailable): shift.initial_snapshot()
            sleep.assert_not_called()

    def test_unrelated_driver_failure_is_not_hidden_by_startup_retry(self):
        with patch.object(shift, 'snapshot', side_effect=shift.Unavailable('unsupported transform')), patch.object(shift.time, 'sleep') as sleep:
            with self.assertRaises(shift.Unavailable): shift.initial_snapshot()
            sleep.assert_not_called()


if __name__ == '__main__':
    unittest.main()
