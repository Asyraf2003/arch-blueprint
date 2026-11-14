#!/usr/bin/env python3
"""Bounded speaker ownership and config tests; never use the host audio server."""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('speaker_ai',str(ROOT/'desired/host/zenbook/bin/ai'))
spec=importlib.util.spec_from_loader(loader.name,loader);ai=importlib.util.module_from_spec(spec);loader.exec_module(ai)


class Speaker(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup);self.root=Path(self.tmp.name)
        env=patch.dict(os.environ,HOME=str(self.root));env.start();self.addCleanup(env.stop)

    def test_config_is_stereo_48k_without_gate_lookahead_or_default_mutation(self):
        p=self.root/'base';p.write_text('context.modules = [\n]\n')
        with patch.object(ai,'BASE',p):text=ai.speaker_config('physical_output')
        self.assertIn('audio.rate = 48000',text)
        self.assertIn('noise_suppressor_stereo',text)
        self.assertIn('"Retroactive VAD Grace (ms)" = 0.0',text)
        self.assertIn('"VAD Threshold (%)" = 0.0',text)
        self.assertIn('node.name = "physical_output"',text)
        self.assertIn('filter.smart.before = [ "blueprint_audio" ]',text)
        self.assertIn('filter.smart.targetable = false',text)
        self.assertNotIn('set-default',text)

    def test_missing_owner_status_never_starts_or_changes_audio(self):
        with patch.dict(os.environ,XDG_RUNTIME_DIR=str(self.root)),patch.object(ai,'graph',return_value=[]),\
                patch.object(ai,'command',side_effect=AssertionError('mutation')),\
                patch.object(ai.subprocess,'Popen',side_effect=AssertionError('spawn')),\
                contextlib.redirect_stdout(io.StringIO()) as output:
            self.assertEqual(ai.speaker_run([]),0)
            self.assertIn('AI_SPEAKER=OFF',output.getvalue())
        self.assertEqual(list(self.root.iterdir()),[])

    def test_symlink_runtime_rejected_without_audio_query(self):
        (self.root/'arch-blueprint').symlink_to('/tmp')
        with patch.dict(os.environ,XDG_RUNTIME_DIR=str(self.root)),patch.object(ai,'graph',side_effect=AssertionError('query')):
            with self.assertRaises(ai.Unavailable):ai.speaker_run(['on'])

    def test_worker_identity_rejects_other_command_or_reused_pid(self):
        argv=['python',str(Path(ai.__file__).resolve()),'--speaker-worker','/runtime','a'*32]
        r=dict(worker_pid=99,worker_start='12',worker_argv=argv)
        for identity,expected in [(('12',argv),True),(('13',argv),False),(('12',['sleep','60']),False),(None,False)]:
            with patch.object(ai,'process_identity',return_value=identity):self.assertEqual(ai.speaker_worker_alive(r),expected)

    def test_forged_oem_smart_filter_is_refused(self):
        node=dict(type='PipeWire:Interface:Node',info={'props':{'node.name':'blueprint_audio_input',
                  'media.class':'Audio/Sink','filter.smart':True,'filter.smart.name':'blueprint_audio'}})
        with patch.dict(os.environ,XDG_RUNTIME_DIR=str(self.root)):
            with self.assertRaises(ai.Unavailable):ai.speaker_conflicts([node])

    def test_missing_default_and_virtual_filter_are_unavailable(self):
        with patch.object(ai,'command',return_value='missing'):
            with self.assertRaises(ai.Unavailable):ai.speaker_target([])
        node=dict(type='PipeWire:Interface:Node',info={'props':{'node.name':'filter',
                  'media.class':'Audio/Sink','filter.smart':True}})
        with patch.object(ai,'command',return_value='filter'):
            with self.assertRaises(ai.Unavailable):ai.speaker_target([node])

    def test_unknown_speaker_arguments_are_rejected_without_side_effects(self):
        with contextlib.redirect_stdout(io.StringIO()),patch.object(ai,'graph',side_effect=AssertionError('query')):
            self.assertEqual(ai.speaker_run(['max']),2)

    def test_refresh_tunes_the_owned_received_filter_without_spawning(self):
        root=self.root/'arch-blueprint/ai-speaker';root.mkdir(parents=True,mode=0o700)
        record={'pid':123};(root/'owner.json').write_text(json.dumps(record))
        with patch.dict(os.environ,XDG_RUNTIME_DIR=str(self.root)),patch.object(ai,'graph',return_value=[]),\
                patch.object(ai,'speaker_owned') as owned,patch.object(ai,'speaker_conflicts'),\
                patch.object(ai,'tune_mic') as tune,\
                patch.object(ai.subprocess,'Popen',side_effect=AssertionError('spawn')),\
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(ai.speaker_run(['refresh']),0)
        tune.assert_called_once_with(record,received=True)
        owned.assert_called_once_with([],record)


if __name__=='__main__':unittest.main()
