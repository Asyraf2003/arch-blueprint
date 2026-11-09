#!/usr/bin/env python3
"""No physical capture: pinned assets, independent toggles, old-worker/fault refusal."""
import contextlib
import importlib.machinery
import importlib.util
import io,json,os,sys,tempfile,unittest
from pathlib import Path
from unittest.mock import patch,Mock
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('eye_camera_control',str(ROOT/'desired/host/zenbook/bin/zenbook-camera'))
spec=importlib.util.spec_from_loader(loader.name,loader);cam=importlib.util.module_from_spec(spec);loader.exec_module(cam)

class Control(unittest.TestCase):
    def test_corrupt_or_symlink_assets_refuse_before_loading_runtime(self):
        with tempfile.TemporaryDirectory() as temp:
            asset=Path(temp)/'bad';asset.write_text('bad')
            with patch.object(cam,'EYE_MODEL',asset),self.assertRaisesRegex(cam.Unavailable,'checksum'):cam.EyeContact()
            link=Path(temp)/'link';link.symlink_to(asset)
            with patch.object(cam,'EYE_MODEL',link),self.assertRaisesRegex(cam.Unavailable,'checksum'):cam.EyeContact()

    def test_three_effects_are_independent_and_queries_do_not_write_or_infer(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp)/'arch-blueprint/ai-camera';root.mkdir(parents=True);owner=root/'owner.json'
            cam.save(owner,dict(state='READY',session='test',token='t',enabled=False,framing=True,eye=False,active=False,backend='OpenCV CPU'))
            save=cam.save
            def acknowledge(path,value):
                save(path,value)
                if path.name=='request.json':
                    record=cam.read(owner);record.update({k:value[k] for k in ('enabled','framing','eye')});record['applied']=value['sequence'];save(owner,record)
            with patch.dict(os.environ,XDG_RUNTIME_DIR=temp),patch.object(cam,'session',return_value='test'),patch.object(cam,'alive',return_value=True),patch.object(cam,'save',side_effect=acknowledge),patch.object(cam,'EyeContact') as eye,patch.object(cam,'Framing'),patch.object(cam.subprocess,'Popen') as launch,contextlib.redirect_stdout(io.StringIO()):
                cam.run(['mata','on']);r=cam.read(owner);self.assertTrue(r['eye']);self.assertTrue(r['framing']);self.assertFalse(r['enabled'])
                eye.return_value.close.assert_called_once()
                cam.run(['bingkai','off']);cam.run(['on']);r=cam.read(owner);self.assertTrue(r['eye']);self.assertFalse(r['framing']);self.assertTrue(r['enabled'])
                before=(root/'request.json').read_bytes();count=eye.call_count;cam.run(['mata']);self.assertEqual((root/'request.json').read_bytes(),before);self.assertEqual(eye.call_count,count)
                cam.run(['mata','off']);r=cam.read(owner);self.assertFalse(r['eye']);self.assertFalse(r['framing']);self.assertTrue(r['enabled']);launch.assert_not_called()

    def test_provider_failure_preserves_prior_request(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp)/'arch-blueprint/ai-camera';root.mkdir(parents=True)
            cam.save(root/'owner.json',dict(state='READY',session='test',eye=False));cam.save(root/'request.json',dict(eye=False))
            before=(root/'request.json').read_bytes()
            with patch.dict(os.environ,XDG_RUNTIME_DIR=temp),patch.object(cam,'session',return_value='test'),patch.object(cam,'EyeContact',side_effect=cam.Unavailable('runtime absent')):
                with self.assertRaisesRegex(cam.Unavailable,'runtime absent'):cam.run(['mata','on'])
            self.assertEqual((root/'request.json').read_bytes(),before)

    def test_old_worker_does_not_guess_eye_off(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp)/'arch-blueprint/ai-camera';root.mkdir(parents=True);cam.save(root/'owner.json',dict(state='READY'))
            with patch.dict(os.environ,XDG_RUNTIME_DIR=temp),patch.object(cam,'alive',return_value=True),self.assertRaisesRegex(cam.Unavailable,'broker lama'):cam.run(['mata'])

    def test_assets_match_code_and_canonical_metadata(self):
        camera=ROOT/'desired/host/zenbook/camera';meta=json.loads((camera/'eye-model.json').read_text())
        import hashlib
        self.assertEqual(hashlib.sha256((camera/'face_landmarker.task').read_bytes()).hexdigest(),cam.EYE_MODEL_SHA)
        self.assertEqual(hashlib.sha256((camera/'eye_contact.py').read_bytes()).hexdigest(),cam.EYE_CODE_SHA)
        self.assertEqual(cam.EYE_CODE_SHA,meta['code_sha256'])

if __name__=='__main__':unittest.main(verbosity=2)
