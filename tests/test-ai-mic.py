#!/usr/bin/env python3
"""Native routing state transitions with a disposable fake audio server."""
import contextlib
import copy
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
loader = importlib.machinery.SourceFileLoader('ai_cli', str(ROOT/'desired/host/zenbook/bin/ai'))
spec = importlib.util.spec_from_loader(loader.name, loader)
ai = importlib.util.module_from_spec(spec)
loader.exec_module(ai)
RAW = 'alsa_input.fixture'


class Routing(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='ai-mic-test-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.sources = {RAW: dict(index=58, name=RAW, mute=False, volume={'L': {'value': 17990}})}
        self.streams = {10: dict(index=10, source=58, properties={}),
                        11: dict(index=11, source=58, properties={})}
        self.default, self.preference, self.core = RAW, None, 111
        self.running = False
        self.starts = 0
        self.calls = []
        self.fail_move = False
        self.raw_serial = 58
        self.capture_target = RAW
        self.best = RAW
        self.channels = 2
        self.controls = dict(ai.MIC_CONTROLS)
        self.capture_serial = 200
        self.capture_owner = 99
        self.fail_controls = False
        base = self.root/'base.conf'; base.write_text('context.modules = [\n]\n')
        plugin = self.root/'plugin.so'; plugin.touch()
        for target, value in [('command', self.command), ('graph', self.graph),
                              ('process_identity', self.identity), ('BASE', base), ('PLUGIN', plugin)]:
            p = patch.object(ai, target, value); p.start(); self.addCleanup(p.stop)
        for p in [patch.dict(os.environ, HOME=str(self.root), XDG_RUNTIME_DIR=str(self.root), XDG_STATE_HOME=str(self.root)),
                  patch.object(ai.subprocess, 'Popen', self.start),
                  patch.object(ai.os, 'kill', self.kill)]:
            p.start(); self.addCleanup(p.stop)

    def graph(self):
        result = [dict(id=0, type='PipeWire:Interface:Core', info={'cookie': self.core})]
        for name, data in self.sources.items():
            result.append(dict(id=data['index'], type='PipeWire:Interface:Node', info={'props': {
                'node.name': name, 'object.serial': self.raw_serial if name == RAW else 100,
                'media.class': 'Audio/Source', 'audio.channels': data.get('channels', self.channels),
                'node.virtual': name == ai.SOURCE}}))
        entries = [] if self.preference is None else [dict(subject=0, key='default.configured.audio.source', value={'name': self.preference})]
        result.append(dict(type='PipeWire:Interface:Metadata', props={'metadata.name': 'default'}, metadata=entries))
        if self.running:
            result.append(dict(id=88, type='PipeWire:Interface:Client', info={'props': {
                'application.process.id': self.capture_owner}}))
            result.append(dict(id=89, type='PipeWire:Interface:Node', info={'props': {
                'node.name': ai.CAPTURE, 'client.id': 88, 'object.serial': self.capture_serial},
                'params': {'Props': [{'params': [x for pair in self.controls.items() for x in pair]}]}}))
            if self.capture_target in self.sources:
                result.append(dict(id=900, type='PipeWire:Interface:Link', info={'props': {
                    'link.input.node': 89, 'link.output.node': self.sources[self.capture_target]['index']}}))
        return result

    def command(self, *args):
        self.calls.append(args)
        if args[:4] == ('pactl', '-f', 'json', 'list'):
            data = self.sources.values() if args[4] == 'sources' else self.streams.values()
            return json.dumps(list(data))
        if args == ('pactl', 'get-default-source'):
            return self.default
        if args[:2] == ('pactl', 'set-default-source'):
            self.default = self.preference = args[2]
        elif args[:2] == ('pactl', 'set-source-mute'):
            self.sources[args[2]]['mute'] = args[3] == '1'
        elif args[:2] == ('pactl', 'set-source-volume'):
            self.assertEqual(args[2], ai.SOURCE, 'never write physical gain')
        elif args[:2] == ('pactl', 'move-source-output'):
            index = int(args[2])
            if self.fail_move and index == 11 and args[3] == ai.SOURCE:
                self.fail_move = False
                raise ai.Unavailable('fixture move failure')
            self.streams[index]['source'] = self.sources[args[3]]['index']
        elif args == ('wpctl', 'clear-default', '1'):
            self.preference, self.default = None, self.best
        elif args[0] == 'pw-metadata':
            self.preference = json.loads(args[-2])['name']
            self.default = self.preference if self.preference in self.sources else RAW
        elif args[:2] == ('pw-cli', 'set-param'):
            self.assertEqual(args[2:4], ('89', 'Props'))
            values = json.loads(args[4])['params']
            self.controls.update(zip(values[::2], values[1::2]))
            if self.fail_controls:
                self.fail_controls = False
                raise ai.Unavailable('fixture controls failure after partial apply')
        else:
            raise AssertionError(f'unexpected command {args}')
        return ''

    def identity(self, pid):
        cfg = self.root/'arch-blueprint/ai-mic/filter.conf'
        return ('1234', ['pipewire', '-c', str(cfg)]) if self.running else None

    def start(self, *args, **kwargs):
        self.starts += 1
        self.running = True
        self.sources[ai.SOURCE] = dict(index=100, name=ai.SOURCE, mute=False, volume={'L': {'value': 65536}})
        self.streams[99] = dict(index=99, source=58, properties={'node.name': ai.CAPTURE})
        class Child:
            pid = 99
            def poll(child): return None if self.running else 1
        return Child()

    def kill(self, *args):
        self.running = False
        self.sources.pop(ai.SOURCE, None)
        self.streams.pop(99, None)
        if self.default == ai.SOURCE: self.default = RAW

    def invoke(self, action=None):
        args = [] if action is None else ['mic', action]
        with contextlib.redirect_stdout(io.StringIO()) as output, contextlib.redirect_stderr(io.StringIO()):
            result = ai.run(args)
        self.assertEqual(result, 0)
        return output.getvalue()

    def record(self):
        return json.loads((self.root/'arch-blueprint/ai-mic/owner.json').read_text())

    def test_on_off_default_gain_and_capture_routes(self):
        gain = copy.deepcopy(self.sources[RAW]['volume'])
        self.invoke('on')
        self.assertEqual(self.default, ai.SOURCE)
        self.assertEqual([self.streams[i]['source'] for i in (10, 11)], [100, 100])
        self.assertEqual(self.streams[99]['source'], 58, 'filter input cannot follow itself')
        self.invoke('off')
        self.assertEqual((self.default, self.preference), (RAW, None))
        self.assertEqual([s['source'] for s in self.streams.values()], [58, 58])
        self.assertEqual(self.sources[RAW]['volume'], gain)
        self.assertFalse(self.running)

    def test_initial_mute_moves_to_virtual_before_raw_is_released(self):
        self.sources[RAW]['mute'] = True
        self.invoke('on')
        self.assertTrue(self.sources[ai.SOURCE]['mute'])
        self.assertFalse(self.sources[RAW]['mute'])
        muted = self.calls.index(('pactl', 'set-source-mute', ai.SOURCE, '1'))
        released = self.calls.index(('pactl', 'set-source-mute', RAW, '0'))
        self.assertLess(muted, released)
        self.sources[ai.SOURCE]['mute'] = False  # mic unmute on the active default
        self.invoke('off')
        self.assertFalse(self.sources[RAW]['mute'])

    def test_current_virtual_mute_survives_off(self):
        self.invoke('on')
        self.sources[ai.SOURCE]['mute'] = True
        self.invoke('off')
        self.assertTrue(self.sources[RAW]['mute'])

    def test_external_physical_mute_is_not_undone(self):
        self.invoke('on')
        self.sources[RAW]['mute'] = True
        self.invoke('off')
        self.assertTrue(self.sources[RAW]['mute'])

    def test_partial_capture_failure_restores_default_and_routes(self):
        self.fail_move = True
        with self.assertRaisesRegex(ai.Unavailable, 'fixture move failure'):
            self.invoke('on')
        self.assertEqual((self.default, self.preference), (RAW, None))
        self.assertEqual([s['source'] for s in self.streams.values()], [58, 58])
        self.assertFalse(self.running)
        self.assertFalse((self.root/'arch-blueprint/ai-mic/owner.json').exists())

    def test_explicit_native_preference_is_restored_even_if_device_absent(self):
        self.preference = 'alsa_input.unplugged_usb'
        self.invoke('on'); self.invoke('off')
        self.assertEqual(self.preference, 'alsa_input.unplugged_usb')
        self.assertEqual(self.default, RAW)

    def test_later_external_default_choice_is_retained(self):
        self.invoke('on')
        self.default = self.preference = 'user_selected_usb'
        self.invoke('off')
        self.assertEqual((self.default, self.preference), ('user_selected_usb', 'user_selected_usb'))

    def test_idempotent_on_does_not_spawn_again(self):
        self.invoke('on'); self.invoke('on')
        self.assertEqual(self.starts, 1)

    def test_existing_filter_tuning_keeps_routes_gain_mute_and_pid(self):
        self.invoke('on')
        self.controls.update({'rnnoise:VAD Grace Period (ms)': 500,
                              'rnnoise:Retroactive VAD Grace (ms)': 100})
        before = (copy.deepcopy(self.sources), copy.deepcopy(self.streams), self.record())
        self.invoke('on')
        self.assertEqual(self.controls, ai.MIC_CONTROLS)
        self.assertEqual((self.sources, self.streams, self.record()), before)
        self.assertEqual(self.starts, 1)

    def test_tuning_partial_failure_restores_previous_controls(self):
        self.invoke('on')
        self.controls['rnnoise:Retroactive VAD Grace (ms)'] = 100
        before = copy.deepcopy(self.controls)
        self.fail_controls = True
        with self.assertRaisesRegex(ai.Unavailable, 'controls failure'):
            self.invoke('on')
        self.assertEqual(self.controls, before)
        self.assertTrue(self.running)

    def test_tuning_refuses_foreign_capture_client(self):
        self.invoke('on')
        self.capture_owner = 12345
        before = len(self.calls)
        with self.assertRaisesRegex(ai.Unavailable, 'owner kontrol'):
            self.invoke('on')
        self.assertFalse(any(call[:2] == ('pw-cli', 'set-param') for call in self.calls[before:]))

    def test_config_sets_soft_anc_without_hard_vad_gate(self):
        config = ai.filter_config(RAW)
        self.assertIn('"Retroactive VAD Grace (ms)" = 0.0', config)
        self.assertIn('"VAD Grace Period (ms)" = 150.0', config)
        self.assertIn('"VAD Threshold (%)" = 0.0', config)
        self.assertIn('"Dry Mix" = 0.35', config)

    def test_refresh_does_not_enable_off_mic(self):
        self.assertIn('AI_MIC=OFF',self.invoke('refresh'))
        self.assertFalse(self.running)
        self.assertEqual(self.starts,0)

    def test_explicit_mute_unmute_cover_physical_and_ai_without_restarting(self):
        self.invoke('on')
        for action, expected in [('mute',True),('mute',True),('unmute',False),('unmute',False)]:
            self.invoke(action)
            self.assertEqual(self.sources[RAW]['mute'],expected)
            self.assertEqual(self.sources[ai.SOURCE]['mute'],expected)
        self.assertEqual(self.starts,1)
        self.assertEqual(self.sources[RAW]['volume'],{'L': {'value': 17990}})

    def test_float32_dry_mix_readback_is_accepted_without_rewriting(self):
        self.invoke('on')
        self.controls['rnnoise:Dry Mix']=0.3499999940395355
        self.calls.clear()
        self.invoke('refresh')
        self.assertFalse(any(call[:2]==('pw-cli','set-param') for call in self.calls))

    def test_unmute_refuses_interrupted_setup_or_reused_pinned_input(self):
        self.invoke('on');record=self.record();record['ready']=False
        receipt=self.root/'arch-blueprint/ai-mic/owner.json'
        receipt.write_text(json.dumps(record))
        with self.assertRaisesRegex(ai.Unavailable,'belum selesai'):self.invoke('unmute')
        record['ready']=True;record.pop('follow');receipt.write_text(json.dumps(record))
        self.raw_serial=999
        with self.assertRaisesRegex(ai.Unavailable,'identitas'):self.invoke('unmute')

    def test_lost_provider_recovery_mutes_before_restoring_default(self):
        self.invoke('on'); self.kill()
        with self.assertRaises(ai.Unavailable): self.invoke()
        self.assertIn('mic dibisukan', self.invoke('off'))
        self.assertTrue(self.sources[RAW]['mute'])

    def test_changed_physical_serial_refuses_unsafe_recovery(self):
        self.invoke('on')
        # Preserve recovery for receipts from the accepted pinned-input version.
        record = self.record(); record.pop('follow')
        (self.root/'arch-blueprint/ai-mic/owner.json').write_text(json.dumps(record))
        self.raw_serial = 999
        with self.assertRaisesRegex(ai.Unavailable, 'identitas berubah'): self.invoke('off')
        self.assertTrue(self.running)
        self.assertTrue(self.record())

    def test_auto_input_switch_and_off_use_live_physical_target(self):
        self.invoke('on')
        gain = copy.deepcopy(self.sources[RAW]['volume'])
        headset = 'bluez_input.fixture'
        self.sources[headset] = dict(index=77, name=headset, mute=False,
                                    volume={'M': {'value': 32768}}, channels=1)
        self.capture_target = self.best = headset
        self.assertIn('INPUT_SOURCE=' + headset + ' (AUTO)', self.invoke())
        self.invoke('on')
        self.assertEqual(self.starts, 1)
        self.invoke('off')
        self.assertEqual(self.default, headset)
        self.assertEqual([self.streams[i]['source'] for i in (10, 11)], [77, 77])
        self.assertEqual(self.sources[RAW]['volume'], gain)
        self.assertEqual(self.sources[headset]['volume'], {'M': {'value': 32768}})

    def test_initial_bluetooth_can_disappear_without_blocking_laptop_recovery(self):
        self.invoke('on')
        # Origin no longer exists; native filter now binds a real replacement.
        self.sources.pop(RAW)
        replacement = 'alsa_input.laptop'
        self.sources[replacement] = dict(index=77, name=replacement, mute=False,
                                        volume={'L': {'value': 17990}})
        self.capture_target = self.best = replacement
        self.assertIn('INPUT_SOURCE=' + replacement, self.invoke())
        self.sources[ai.SOURCE]['mute'] = True
        self.invoke('off')
        self.assertEqual(self.default, replacement)
        self.assertTrue(self.sources[replacement]['mute'])
        self.assertFalse(self.running)

    def test_native_bluetooth_mono_format_without_audio_channels_property(self):
        self.channels = 1
        self.invoke('on'); self.invoke('off')
        node = dict(id=1, type='PipeWire:Interface:Node', info={'props': {
            'node.name': 'bluez_input.fixture', 'media.class': 'Audio/Source', 'node.virtual': False},
            'params': {'EnumFormat': [{'mediaSubtype': 'raw', 'channels': 1}]}})
        self.assertIs(ai.physical_node([node], 'bluez_input.fixture'), node)

    def test_auto_config_targets_public_bluetooth_and_remains_passive(self):
        config = ai.filter_config(RAW, follow=True)
        self.assertIn('filter.smart = true', config)
        self.assertIn('media.class = "Audio/Source" bluez5.loopback = true', config)
        self.assertIn('node.passive = true', config)
        self.assertNotIn('target.object =', config)

    def test_auto_input_rejects_internal_node_and_ambiguous_links(self):
        self.invoke('on')
        native = self.graph()
        next(n for n in native if n.get('id') == 58)['info']['props']['media.class'] = 'Audio/Source/Internal'
        with self.assertRaisesRegex(ai.Unavailable, 'publik'):
            ai.capture_input(native, self.record())
        native = self.graph()
        native.append(dict(id=901, type='PipeWire:Interface:Link', info={'props': {
            'link.input.node': 89, 'link.output.node': 123}}))
        with self.assertRaisesRegex(ai.Unavailable, 'unik'):
            ai.capture_input(native, self.record())

    def test_off_restores_temporarily_unmuted_origin_after_auto_switch(self):
        self.sources[RAW]['mute'] = True
        self.invoke('on')
        replacement = 'bluez_input.fixture'
        self.sources[replacement] = dict(index=77, name=replacement, mute=False,
                                        volume={'M': {'value': 65536}}, channels=1)
        self.capture_target = self.best = replacement
        self.sources[ai.SOURCE]['mute'] = False
        self.invoke('off')
        self.assertTrue(self.sources[RAW]['mute'])
        self.assertFalse(self.sources[replacement]['mute'])

    def test_mute_guard_rejects_changed_server_or_reused_physical_name(self):
        node = ai.physical_node(self.graph(), RAW)
        self.core = 222
        with self.assertRaisesRegex(ai.Unavailable, 'identitas mic berubah'):
            ai.guarded_mute(node, True, 111)
        self.core = 111
        self.raw_serial = 999
        with self.assertRaisesRegex(ai.Unavailable, 'identitas mic berubah'):
            ai.guarded_mute(node, True, 111)
        self.assertFalse(any(call[:2] == ('pactl', 'set-source-mute') for call in self.calls))

    def test_reconnected_origin_does_not_restore_old_mute_to_new_device(self):
        self.sources[RAW]['mute'] = True
        self.invoke('on')
        self.sources[ai.SOURCE]['mute'] = False
        self.raw_serial = 999
        self.invoke('off')
        self.assertFalse(self.sources[RAW]['mute'])
        self.assertFalse(self.running)

    def test_server_restart_never_writes_old_hardware_ids(self):
        self.invoke('on'); self.core = 222
        self.calls.clear(); self.invoke('off')
        self.assertIn(('pactl', 'set-source-mute', RAW, '1'), self.calls)
        self.assertIsNone(self.preference)
        self.assertTrue(self.sources[RAW]['mute'])

    def test_boot_change_cannot_signal_a_reused_pid(self):
        self.invoke('on')
        with patch.object(ai, 'boot_id', return_value='next-boot'):
            self.assertFalse(ai.alive(self.record()))
            with patch.object(ai.os, 'kill') as kill:
                ai.stop(self.record())
            kill.assert_not_called()

    def test_interrupted_setup_is_not_reported_on_and_can_be_undone(self):
        self.sources[RAW]['mute'] = True
        self.invoke('on')
        record = self.record(); record['ready'] = False
        (self.root/'arch-blueprint/ai-mic/owner.json').write_text(json.dumps(record))
        with self.assertRaises(ai.Unavailable): self.invoke()
        with self.assertRaises(ai.Unavailable): self.invoke('on')
        self.invoke('off')
        self.assertEqual(self.default, RAW)
        self.assertTrue(self.sources[RAW]['mute'])

    def test_missing_plugin_does_not_mutate_audio(self):
        ai.PLUGIN.unlink()
        with self.assertRaisesRegex(ai.Unavailable, 'tidak tersedia'): self.invoke('on')
        self.assertFalse(self.calls)

    def test_other_domains_are_unavailable(self):
        with self.assertRaises(ai.Unavailable): ai.run(['npu', 'on'])

    def test_speaker_dispatch_does_not_run_mic_state_machine(self):
        with patch.object(ai,'speaker_run',return_value=0) as speaker:
            self.assertEqual(ai.run(['speaker','on']),0)
            speaker.assert_called_once_with(['on'])
        self.assertFalse(self.calls)

    def test_missing_camera_provider_does_not_touch_audio(self):
        with patch.object(ai, 'CAMERA', self.root/'missing-camera'):
            with self.assertRaisesRegex(ai.Unavailable, 'provider Camera AI'):
                ai.run(['kamera', 'on'])
        self.assertFalse(self.calls)

    def test_camera_dispatch_preserves_mic_state_and_only_accepts_on_off(self):
        helper = self.root/'camera'
        helper.write_text('#!/bin/true\n'); helper.chmod(0o755)
        with patch.object(ai, 'CAMERA', helper), \
                patch.object(ai.subprocess, 'run', return_value=SimpleNamespace(returncode=0)) as run:
            self.assertEqual(ai.run(['kamera', 'on']), 0)
            run.assert_called_once_with([str(helper), 'on'], check=False)
            run.reset_mock()
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(ai.run(['kamera', 'stop']), 2)
            run.assert_not_called()
        self.assertFalse(self.calls)

    def test_framing_dispatch_preserves_audio_and_rejects_internal_commands(self):
        helper=self.root/'camera';helper.write_text('#!/bin/true\n');helper.chmod(0o755)
        with patch.object(ai,'CAMERA',helper),patch.object(ai.subprocess,'run',return_value=SimpleNamespace(returncode=0)) as run:
            self.assertEqual(ai.run(['bingkai','on']),0)
            run.assert_called_once_with([str(helper),'bingkai','on'],check=False)
            run.reset_mock()
            with contextlib.redirect_stdout(io.StringIO()): self.assertEqual(ai.run(['bingkai','start']),2)
            run.assert_not_called()
        self.assertFalse(self.calls)


if __name__ == '__main__':
    unittest.main()
