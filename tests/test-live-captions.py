#!/usr/bin/env python3
"""Bounded media, routing, query and failure contracts; no live capture/display."""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import wave
from unittest.mock import Mock, patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
def load(name, path):
    loader=importlib.machinery.SourceFileLoader(name,str(path));spec=importlib.util.spec_from_loader(name,loader)
    value=importlib.util.module_from_spec(spec);loader.exec_module(value);return value
cap=load('captions',ROOT/'desired/host/zenbook/bin/zenbook-captions')
ai=load('captions_ai',ROOT/'desired/host/zenbook/bin/ai')
assets=load('captions_assets',ROOT/'desired/host/zenbook/captions/reconcile.py')


def node(i,name,kind,**props):
    return dict(id=i,type='PipeWire:Interface:Node',info={'props':dict(props,**{'node.name':name,'media.class':kind})})

def graph(kind='Audio/Sink', serial=33):
    return [node(1,cap.NODE,'Stream/Input/Audio',**{'application.process.id':123}),
            node(2,'output',kind,**{'object.serial':serial}),
            dict(type='PipeWire:Interface:Link',info={'input-node-id':1,'output-node-id':2})]


class CaptionContracts(unittest.TestCase):
    def test_ring_keeps_only_latest_six_seconds(self):
        ring=cap.Ring();ring.append(b'\0\0'*16000*7);ring.append(b'\1\0'*16000*2)
        data,total,_,generation=ring.snapshot()
        self.assertEqual(len(data),cap.MAX_BYTES);self.assertEqual(total,16000*2*9)
        self.assertEqual(data[-64000:],b'\1\0'*32000);self.assertEqual(generation,0)
        ring.reset();self.assertEqual(ring.snapshot()[0:2],(b'',0));self.assertEqual(ring.snapshot()[3],1)

    def test_wave_transport_is_mono_16khz_and_only_memory(self):
        raw=b'\4\0'*16000
        with wave.open(io.BytesIO(cap.wav_bytes(raw))) as wav:
            self.assertEqual((wav.getnchannels(),wav.getsampwidth(),wav.getframerate()),(1,2,16000))
            self.assertEqual(wav.readframes(16000),raw)

    def test_silence_does_not_schedule_asr(self):
        self.assertFalse(cap.audible(b''));self.assertFalse(cap.audible(b'\0\0'*16000))
        self.assertFalse(cap.audible(b'\1\0'*16000));self.assertTrue(cap.audible(b'\0\4'*16000))

    def test_only_verified_sink_monitor_is_allowed(self):
        self.assertEqual(cap.monitor(graph(),123),[('output','33')])
        for kind in ('Audio/Source','Stream/Output/Audio','Video/Source'):
            with self.subTest(kind=kind),self.assertRaises(cap.Unavailable):cap.monitor(graph(kind),123)
        with self.assertRaises(cap.Unavailable):cap.monitor(graph(),999)
        with self.assertRaises(cap.Unavailable):cap.monitor(graph()[:-1],123)

    def test_native_client_process_identity_can_own_the_node(self):
        items=graph();props=items[0]['info']['props'];del props['application.process.id'];props['client.id']=8
        items.append(dict(id=8,type='PipeWire:Interface:Client',info={'props':{'application.process.id':123}}))
        self.assertEqual(cap.monitor(items,123),[('output','33')])
        with self.assertRaises(cap.Unavailable):cap.monitor(items,124)

    def test_replaced_output_serial_discards_old_audio_and_text(self):
        engine=object.__new__(cap.Engine);engine.source=[('output','33')]
        engine.ring=cap.Ring();engine.ring.append(b'\0\4'*32000)
        engine.capture=Mock(pid=123);engine.publish=Mock()
        with patch.object(cap,'graph',return_value=graph(serial=44)):
            engine.route()
        self.assertEqual(engine.ring.snapshot()[0],b'');self.assertEqual(engine.source,[('output','44')])
        engine.publish.assert_called_once()

    def test_asr_has_explicit_memory_output_cpu_and_no_history(self):
        args=cap.asr_args()
        for option,value in [('-f','-'),('-of','-'),('-t','2'),('-l','auto')]:self.assertEqual(args[args.index(option)+1],value)
        self.assertIn('-otxt',args);self.assertIn('-ng',args);self.assertNotIn('-tr',args)
        self.assertNotIn('-oj',args);self.assertNotIn('--save-audio',args)

    def test_stale_or_reused_pid_is_not_alive(self):
        record=dict(pid=4,start='x',token='a'*32,argv=['python',cap.SCRIPT,'_worker','/fixture','a'*32])
        with patch.object(cap,'identity',return_value=('y',record['argv'])):self.assertFalse(cap.alive(record))
        with patch.object(cap,'identity',return_value=('x',record['argv'])):
            self.assertTrue(cap.alive(record));record['token']='b'*32;self.assertFalse(cap.alive(record))

    def test_initial_status_and_off_create_no_state_capture_or_display(self):
        with tempfile.TemporaryDirectory() as tmp,patch.dict(os.environ,XDG_RUNTIME_DIR=tmp), \
                patch.object(cap.subprocess,'Popen') as start,patch.object(cap,'graph') as query, \
                contextlib.redirect_stdout(io.StringIO()) as output:
            cap.run([]);cap.run(['off']);start.assert_not_called();query.assert_not_called()
            self.assertFalse((Path(tmp)/'arch-blueprint/ai-teks').exists())
            self.assertIn('AI_CAPTIONS=OFF',output.getvalue())

    def test_unknown_worker_is_unavailable_and_cannot_be_adopted(self):
        with tempfile.TemporaryDirectory() as tmp,patch.dict(os.environ,XDG_RUNTIME_DIR=tmp):
            path=Path(tmp)/'arch-blueprint/ai-teks';path.mkdir(parents=True,mode=0o700)
            (path/'owner.json').write_text(json.dumps(dict(phase='READY',pid=999)))
            with patch.object(cap,'alive',return_value=False),patch.object(cap.subprocess,'Popen') as start:
                for args in ([],['on']):
                    with self.assertRaises(cap.Unavailable):cap.run(args)
                start.assert_not_called()

    def test_symlink_runtime_is_refused_without_launch(self):
        with tempfile.TemporaryDirectory() as tmp,patch.dict(os.environ,XDG_RUNTIME_DIR=tmp):
            path=Path(tmp)/'arch-blueprint';path.mkdir();(path/'ai-teks').symlink_to('/tmp')
            with patch.object(cap.subprocess,'Popen') as start,self.assertRaises(cap.Unavailable):cap.run(['on'])
            start.assert_not_called()

    def test_dispatch_preserves_returncode_and_never_initializes_mic(self):
        with patch.object(ai,'CAPTIONS',Path(__file__)),patch.object(ai.os,'access',return_value=True), \
                patch.object(ai.subprocess,'run',return_value=Mock(returncode=9)) as call:
            self.assertEqual(ai.run(['teks','on']),9)
            call.assert_called_once_with([str(Path(__file__)),'on'],check=False)

    def test_child_stop_timeout_reports_recovery_failure(self):
        process=Mock();process.poll.return_value=None
        process.wait.side_effect=subprocess.TimeoutExpired('whisper-cli',3)
        with self.assertRaisesRegex(cap.Unavailable,'RECOVERY_FAILED'):cap.terminate(process)
        process.terminate.assert_called_once();process.kill.assert_not_called()

    def test_invalid_args_cannot_launch_anything(self):
        with patch.object(cap.subprocess,'Popen') as start,contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(cap.run(['start']),2);start.assert_not_called()

    def test_asset_rollback_refuses_foreign_backup_before_mutation(self):
        with patch.object(assets,'inactive'),self.assertRaises(RuntimeError):assets.rollback('/tmp/foreign')

    def test_fresh_asset_apply_verify_and_guarded_rollback(self):
        import hashlib
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);here=root/'source';here.mkdir();cache=root/'.cache/arch-blueprint/live-captions';cache.mkdir(parents=True)
            model=b'pinned model fixture';(cache/assets.NAMES[0]).write_bytes(model)
            meta=dict(model=assets.NAMES[0],sha256=hashlib.sha256(model).hexdigest(),size=len(model),url='https://invalid.example/model')
            (here/'model.json').write_text(json.dumps(meta));(here/'LICENSE.model').write_text('fixture license')
            target=root/'bin/.teks';state=root/'deploy'
            with patch.object(assets,'HERE',here),patch.object(assets,'TARGET',target), \
                    patch.object(assets,'STATE',state),patch.object(assets.Path,'home',return_value=root), \
                    patch.object(assets,'inactive'),patch.object(assets.subprocess,'run'), \
                    contextlib.redirect_stdout(io.StringIO()):
                assets.apply();assets.verify()
                receipt=json.loads((state/'latest.json').read_text());backup=Path(receipt['backup'])
                (target/'LICENSE.model').write_text('external change')
                with self.assertRaisesRegex(RuntimeError,'berubah'):assets.rollback(backup)
                self.assertTrue((target/assets.NAMES[0]).is_file())
                assets.install(here/'LICENSE.model',target/'LICENSE.model');assets.rollback(backup)
                self.assertFalse(any((target/n).exists() for n in assets.NAMES))

    def test_asset_apply_verification_failure_restores_absence(self):
        import hashlib
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);here=root/'source';here.mkdir();cache=root/'.cache/arch-blueprint/live-captions';cache.mkdir(parents=True)
            model=b'fixture';(cache/assets.NAMES[0]).write_bytes(model)
            (here/'model.json').write_text(json.dumps(dict(model=assets.NAMES[0],sha256=hashlib.sha256(model).hexdigest(),size=len(model))))
            (here/'LICENSE.model').write_text('fixture')
            target=root/'bin/.teks'
            with patch.object(assets,'HERE',here),patch.object(assets,'TARGET',target), \
                    patch.object(assets,'STATE',root/'deploy'),patch.object(assets.Path,'home',return_value=root), \
                    patch.object(assets,'inactive'),patch.object(assets,'verify',side_effect=RuntimeError('fixture failed')):
                with self.assertRaisesRegex(RuntimeError,'fixture failed'):assets.apply()
                self.assertFalse(any((target/n).exists() for n in assets.NAMES))

    def test_assets_verify_rejects_corrupt_model(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            for name in assets.NAMES:(root/name).write_text('bad');(root/name).chmod(0o600)
            with patch.object(assets,'TARGET',root),self.assertRaisesRegex(RuntimeError,'checksum'):assets.verify()


if __name__=='__main__':unittest.main(verbosity=2)
