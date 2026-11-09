#!/usr/bin/env python3
"""Speaker port/identity, DSP provenance and ownership/recovery contracts."""
import copy
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('audio',str(ROOT/'desired/host/zenbook/bin/audio'))
spec=importlib.util.spec_from_loader(loader.name,loader);audio=importlib.util.module_from_spec(spec);loader.exec_module(audio)

class Audio(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix='audio-test-');self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name)
        self.node=dict(id=57,type='PipeWire:Interface:Node',info={'props':{'node.name':audio.SINK,'media.class':'Audio/Sink','alsa.components':audio.CODEC+',00100004','object.serial':57}})
        self.sinks=[dict(name=audio.SINK,active_port=audio.PORT,mute=True,volume={'left':{'value':12345}})]
        p=patch.object(audio,'command',side_effect=self.command);p.start();self.addCleanup(p.stop)
        self.calls=[]

    def command(self,*a):
        self.calls.append(a)
        if a==('pactl','-f','json','list','sinks'):return json.dumps(self.sinks)
        raise AssertionError(f'unexpected mutation: {a}')

    def test_speaker_only_never_writes_gain_mute_default(self):
        result=audio.speaker_state([self.node]);self.assertTrue(result[0])
        self.assertEqual(self.calls,[('pactl','-f','json','list','sinks')])
        self.assertTrue(self.sinks[0]['mute']);self.assertEqual(self.sinks[0]['volume']['left']['value'],12345)

    def test_headphone_and_unknown_port_bypass(self):
        for port in ['analog-output-headphones',None,'future-port']:
            self.sinks[0]['active_port']=port
            enabled,reason,node=audio.speaker_state([self.node])
            self.assertFalse(enabled);self.assertIn('dibypass',reason)

    def test_missing_speaker_bypass_but_wrong_codec_refused(self):
        self.assertFalse(audio.speaker_state([])[0])
        self.node['info']['props']['alsa.components']='other'
        with self.assertRaisesRegex(audio.Unavailable,'codec'):audio.speaker_state([self.node])

    def test_ambiguous_target_never_activated(self):
        self.assertFalse(audio.speaker_state([self.node,copy.deepcopy(self.node)])[0])

    def test_output_filter_conflict_but_mic_is_not_conflict(self):
        mic=dict(type='PipeWire:Interface:Node',info={'props':{'media.class':'Audio/Source','filter.smart':True,'node.name':'blueprint_mic_ai'}})
        audio.conflicts([mic])
        mic['info']['props']['media.class']='Audio/Sink'
        with self.assertRaises(audio.Unavailable):audio.conflicts([mic])

    def test_speaker_name_alone_is_not_permission_to_stack(self):
        node=dict(type='PipeWire:Interface:Node',info={'props':{'media.class':'Audio/Sink','filter.smart':True,
                    'node.name':'blueprint_speaker_ai','filter.smart.name':'blueprint_speaker_ai','client.id':91}})
        with patch.dict(os.environ,XDG_RUNTIME_DIR=str(self.root)):
            self.assertFalse(audio.known_speaker_filter([node],node))
            with self.assertRaises(audio.Unavailable):audio.conflicts([node])

    def test_speaker_allowance_requires_same_native_client_session_and_start(self):
        root=self.root/'arch-blueprint/ai-speaker';root.mkdir(parents=True)
        record=dict(pid=123,start='77',boot=Path('/proc/sys/kernel/random/boot_id').read_text().strip(),cookie=111)
        (root/'owner.json').write_text(json.dumps(record))
        node=dict(type='PipeWire:Interface:Node',info={'props':{'media.class':'Audio/Sink','filter.smart':True,
                  'node.name':'blueprint_speaker_ai','filter.smart.name':'blueprint_speaker_ai','client.id':91}})
        client=dict(id=91,type='PipeWire:Interface:Client',info={'props':{'application.process.id':123}})
        core=dict(type='PipeWire:Interface:Core',info={'cookie':111})
        with patch.dict(os.environ,XDG_RUNTIME_DIR=str(self.root)):
            for start,argv,allowed in [('77',['pipewire','-c',str(root/'filter.conf')],True),
                                      ('78',['pipewire','-c',str(root/'filter.conf')],False),
                                      ('77',['pipewire','-c','/foreign'],False)]:
                with patch.object(audio,'process',return_value=(start,argv)):
                    self.assertEqual(audio.known_speaker_filter([node,client,core],node),allowed)
                    if allowed:audio.conflicts([node,client,core])

    def test_owner_cannot_signal_foreign_or_reused_process(self):
        argv=[sys.executable,str(Path(audio.__file__).resolve()),'--worker','/runtime','a'*32]
        r=dict(pid=55,start='123',argv=argv)
        for info in [None,('124',argv),('123',['foreign'])]:
            with patch.object(audio,'process',return_value=info):self.assertFalse(audio.alive(r))
        with patch.object(audio,'process',return_value=('123',argv)):self.assertTrue(audio.alive(r))
        r['argv']=['/usr/bin/sleep','30']
        with patch.object(audio,'process',return_value=('123',r['argv'])):self.assertFalse(audio.alive(r))

    def test_status_requires_fresh_live_worker(self):
        p=self.root/'status.json';p.write_text(json.dumps(dict(pid=55,phase='ACTIVE',updated=0)))
        with patch.object(audio,'alive',return_value=True):
            with self.assertRaises(audio.Unavailable):audio.ready(dict(pid=55),p)

    def test_missing_assets_report_unavailable(self):
        with patch.object(audio,'ASSETS',self.root):
            with self.assertRaises(FileNotFoundError):audio.preflight()

    def test_real_assets_hash_and_native_graph_shape(self):
        assets=ROOT/'desired/host/zenbook/audio';meta=json.loads((assets/'tuning.json').read_text())
        self.assertEqual(meta['source_xml_sha256'],'8487b7bfeca9f246924325a60cf82f6d617ed4e696e2e64272a9b9e61f747598')
        for name,h in meta['files'].items():self.assertEqual(audio.hashlib.sha256((assets/name).read_bytes()).hexdigest(),h)
        base=self.root/'base.conf';base.write_text('context.modules = [\n]\n')
        with patch.object(audio,'ASSETS',assets),patch.object(audio,'BASE',base):text=audio.config(audio.SINK,'a'*32)
        self.assertIn('"filter.smart.targetable" = false',text)
        self.assertIn('"node.dont-fallback" = true',text)
        self.assertNotIn('@IRS@',text)
        self.assertNotIn('nofail',text[text.index('"libpipewire-module-filter-chain"'):])

    def test_owned_nodes_require_actual_child_client(self):
        class Child:pid=123
        client=dict(id=1,type='PipeWire:Interface:Client',info={'props':{'application.process.id':123}})
        nodes=[dict(id=2+i,type='PipeWire:Interface:Node',info={'props':{'node.name':name,'client.id':1}}) for i,name in enumerate([audio.INPUT,audio.OUTPUT])]
        self.assertEqual(len(audio.owned_nodes([client,*nodes],Child())),2)
        client['info']['props']['application.process.id']=456
        with self.assertRaises(audio.Unavailable):audio.owned_nodes([client,*nodes],Child())

    def test_off_absent_and_status_do_not_write_audio(self):
        with patch.dict(os.environ,XDG_RUNTIME_DIR=str(self.root)):
            self.assertEqual(audio.run([]),0)
            self.assertEqual(audio.run(['off']),0)
        self.assertEqual(self.calls,[])

class Deployment(unittest.TestCase):
    def test_apply_rollback_and_drift_guard(self):
        spec=importlib.util.spec_from_file_location('audio_deploy',ROOT/'desired/host/zenbook/audio/reconcile.py')
        d=importlib.util.module_from_spec(spec);spec.loader.exec_module(d)
        with tempfile.TemporaryDirectory(prefix='audio-deploy-test-') as temp:
            root=Path(temp);d.STATE=root/'state';d.STATE.mkdir()
            d.TARGETS=[root/str(i) for i in range(len(d.SOURCES))]
            with patch.object(d,'active'):
                d.apply();d.verify()
                receipt=json.loads((d.STATE/'latest.json').read_text())
                d.TARGETS[0].write_text('manual drift')
                with self.assertRaisesRegex(RuntimeError,'drift'):d.rollback(receipt['backup'])
                d.put(d.SOURCES[0],d.TARGETS[0],0o755)
                d.rollback(receipt['backup'])
                self.assertFalse(any(p.exists() for p in d.TARGETS))

if __name__=='__main__':unittest.main()
