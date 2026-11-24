#!/usr/bin/env python3
"""Synthetic crop/selection/control regressions; no physical camera or media."""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import cv2 as cv
import numpy as np

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
loader = importlib.machinery.SourceFileLoader('framing_camera', str(ROOT/'desired/host/zenbook/bin/zenbook-camera'))
spec = importlib.util.spec_from_loader(loader.name, loader)
cam = importlib.util.module_from_spec(spec)
loader.exec_module(cam)
MODEL = ROOT/'desired/host/zenbook/camera/face_detection_yunet_2023mar.onnx'


class FramingTests(unittest.TestCase):
    @staticmethod
    def detections(faces):
        result=np.zeros((len(faces),15),np.float32)
        if len(faces):
            result[:,:4]=np.asarray(faces)*320/384
            result[:,14]=.95
        return (1,result if len(faces) else None)

    def tracker(self, faces=((270, 50, 38, 38),)):
        with patch.object(cam, 'FACE_MODEL', MODEL):
            result = cam.Framing(cv)
        result.detector = Mock()
        result.detector.detect.return_value = self.detections(faces)
        return result

    def test_pinned_model_loads_and_executes_on_native_opencv(self):
        with patch.object(cam, 'FACE_MODEL', MODEL):
            tracker=cam.Framing(cv)
        tracker.update(cv,np.zeros((216,384,3),np.uint8),0)
        self.assertEqual(tracker.state,'SEARCHING')
        self.assertEqual(tracker.detector.getInputSize(),(320,320))

    def test_corrupt_model_refuses_before_native_load(self):
        with tempfile.TemporaryDirectory() as tmp:
            model = Path(tmp)/'bad.xml'; model.write_text('corrupt')
            with patch.object(cam, 'FACE_MODEL', model), self.assertRaisesRegex(cam.Unavailable, 'checksum'):
                cam.Framing(cv)

    def test_missing_detector_is_unavailable_before_activation(self):
        with patch.object(cam,'FACE_MODEL',MODEL),patch.object(cv,'FaceDetectorYN_create',None), \
                self.assertRaisesRegex(cam.Unavailable,'YuNet'):
            cam.Framing(cv)

    def test_engine_that_constructs_but_cannot_infer_refuses_preflight(self):
        broken=Mock();broken.detect.side_effect=cv.error('incompatible engine')
        with patch.object(cam,'FACE_MODEL',MODEL), \
                patch.object(cv,'FaceDetectorYN_create',return_value=broken), \
                self.assertRaisesRegex(cam.Unavailable,'engine YuNet'):
            cam.Framing(cv)

    def test_moving_face_is_centered_with_bounded_smooth_aspect_crop(self):
        tracker = self.tracker()
        frame = np.zeros((180, 320, 3), np.uint8)
        previous = tracker.view
        for i in range(120):
            tracker.update(cv, frame, i/30)
            cx, cy, size = tracker.view
            self.assertGreaterEqual(size, 2/3)
            self.assertLessEqual(size, 1)
            self.assertGreaterEqual(cx-size/2, -1e-9)
            self.assertLessEqual(cx+size/2, 1+1e-9)
            self.assertGreaterEqual(cy-size/2, -1e-9)
            self.assertLessEqual(cy+size/2, 1+1e-9)
            self.assertLessEqual(max(abs(a-b) for a,b in zip(previous,tracker.view)), 1.8/30+1e-9)
            previous = tracker.view
        self.assertEqual(tracker.state, 'TRACKING')
        self.assertGreater(tracker.view[0], .6)
        self.assertLess(tracker.view[2], .75)
        self.assertEqual(tracker.render(cv, frame).shape, frame.shape)
        # Render normalized coordinates at the same scale in both dimensions.
        cx,cy,size=tracker.view
        w=round((cx+size/2)*320)-round((cx-size/2)*320)
        h=round((cy+size/2)*180)-round((cy-size/2)*180)
        self.assertLess(abs(w/h-320/180), .025)

    def test_subpixel_pan_has_intermediate_images_instead_of_integer_crop_jump(self):
        tracker=self.tracker()
        frame=np.zeros((180,320,3),np.uint8);frame[:,160:]=255
        images=[]
        for shift in (0., .2, .4, .6):
            tracker.view=(.5+shift/320,.5,.8)
            images.append(tracker.render(cv,frame))
        # All shifts below one pixel must produce distinct edge positions.
        for a,b in zip(images,images[1:]):self.assertTrue(np.any(a!=b))
        # The floating map has the same scale in x/y; no independently rounded
        # left/right/top/bottom crop edges.
        with patch.object(cv,'warpAffine',wraps=cv.warpAffine) as warp:
            tracker.render(cv,frame)
        matrix=warp.call_args.args[1]
        self.assertEqual(matrix[0,0],matrix[1,1])
        self.assertEqual(matrix[0,1],0)

    def test_adaptive_motion_keeps_up_with_ramp_without_overshoot(self):
        tracker=self.tracker();tracker.view=(.5,.5,.75)
        tracker.target=tracker.previous_target=tracker.view
        errors=[]
        for i in range(1,31):
            target=.5+.12*i/30
            tracker.target=(target,.5,.75);tracker.advance(i/30)
            self.assertLessEqual(tracker.view[0],target+1e-9)
            if i>8:errors.append(target-tracker.view[0])
        # <2 frames of following error for this known 0.12-width/sec path.
        self.assertLess(max(errors),.12*2/30)

    def test_adaptive_rest_damps_small_alternating_noise(self):
        tracker=self.tracker();tracker.view=(.5,.5,.8)
        tracker.target=tracker.previous_target=tracker.view
        positions=[]
        for i in range(120):
            tracker.target=(.5+(.0005 if i%2 else -.0005),.5,.8)
            tracker.advance(i/30)
            if i>30:positions.append(tracker.view[0])
        self.assertLess(max(positions)-min(positions),.0004)

    def test_detection_loss_widens_without_freezing_video(self):
        tracker = self.tracker(); frame=np.zeros((180,320,3),np.uint8)
        for i in range(60): tracker.update(cv,frame,i/30)
        self.assertLess(tracker.view[2],.8)
        tracker.detector.detect.return_value=(1,None)
        for i in range(60,210): tracker.update(cv,frame,i/30)
        self.assertEqual(tracker.state,'LOST')
        self.assertGreater(tracker.view[2],.999)
        # Render takes the *current* input even when no face can be detected.
        fresh=np.full_like(frame,173)
        self.assertTrue(np.all(tracker.render(cv,fresh)==173))

    def test_small_retreat_uses_the_next_observation_without_refresh_delay(self):
        tracker=self.tracker(((150,60,45,45),))
        frame=np.zeros((216,384,3),np.uint8)
        tracker.update(cv,frame,0);tracker.view=tracker.target
        before=tracker.view[2]
        tracker.detector.detect.return_value=self.detections(((150.45,60.45,44.1,44.1),))
        tracker.update(cv,frame,1/30)
        self.assertLess(tracker.view[2],before)
        self.assertEqual(tracker.last_seen,1/30)

    def test_brief_missed_observation_does_not_widen_then_reacquire(self):
        tracker=self.tracker(((150,60,38,38),))
        frame=np.zeros((216,384,3),np.uint8)
        tracker.update(cv,frame,0);tracker.view=tracker.target
        before=tracker.view
        tracker.detector.detect.return_value=(1,None)
        for i in range(1,20):tracker.update(cv,frame,i/30)
        self.assertEqual(tracker.view,before)
        self.assertEqual(tracker.state,'TRACKING')
        tracker.detector.detect.return_value=self.detections(((150,60,38,38),))
        tracker.update(cv,frame,20/30)
        self.assertEqual(tracker.view,before)

    def test_invalid_detector_output_never_sends_an_unvalidated_crop(self):
        for value in (float('nan'),float('inf'),-1):
            with self.subTest(value=value):
                tracker=self.tracker()
                result=self.detections(((150,60,38,38),));result[1][0,2]=value
                tracker.detector.detect.return_value=result
                with self.assertRaises(cam.Unavailable):
                    tracker.update(cv,np.zeros((216,384,3),np.uint8),0)

    def test_letterbox_preserves_geometry_and_ignores_faces_in_padding(self):
        tracker=self.tracker(((150,60,38,38),));frame=np.full((216,384,3),77,np.uint8)
        tracker.update(cv,frame,0)
        submitted=tracker.detector.detect.call_args.args[0]
        self.assertEqual(submitted.shape,(320,320,3))
        self.assertTrue(np.all(submitted[:180]==77))
        self.assertTrue(np.all(submitted[180:]==0))
        self.assertAlmostEqual(tracker.face[2],38/384)
        self.assertAlmostEqual(tracker.face[3],38/216)
        tracker=self.tracker(((10,270,30,30),))
        tracker.update(cv,frame,0)
        self.assertEqual(tracker.state,'SEARCHING')

    def test_primary_nearby_face_retained_when_larger_face_appears(self):
        tracker=self.tracker(((70,50,38,38),));frame=np.zeros((180,320,3),np.uint8)
        tracker.update(cv,frame,0)
        tracker.detector.detect.return_value=self.detections(((73,50,38,38),(260,10,80,80)))
        tracker.update(cv,frame,.2)
        self.assertLess(tracker.face[0],.3)

    def test_empty_scene_keeps_full_view_and_no_invalid_resize(self):
        tracker=self.tracker(());frame=np.zeros((180,320,3),np.uint8)
        tracker.update(cv,frame,0)
        self.assertEqual(tracker.state,'SEARCHING')
        self.assertIs(tracker.render(cv,frame),frame)

    def test_blur_and_framing_are_independent_and_detection_precedes_blur(self):
        frame=np.zeros((180,320,3),np.uint8);processed=np.ones_like(frame);net=Mock()
        with patch.object(cam,'blur',return_value=processed) as blur:
            self.assertIs(cam.effects(cv,np,net,frame,False,None,0),frame)
            blur.assert_not_called()
            self.assertIs(cam.effects(cv,np,net,frame,True,None,0),processed)
            tracker=Mock();tracker.render.side_effect=lambda _cv,image:image
            self.assertIs(cam.effects(cv,np,net,frame,False,tracker,0),frame)
            tracker.update.assert_called_once_with(cv,frame,0)
            self.assertIs(cam.effects(cv,np,net,frame,True,tracker,1),processed)
            tracker.render.assert_called_with(cv,processed)

    def test_toggle_preserves_other_effect_and_status_is_query_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)/'arch-blueprint/ai-camera';root.mkdir(parents=True)
            owner=root/'owner.json'
            cam.save(owner,dict(state='READY',session='fixture',token='t',enabled=False,
                                framing=False,active=False,backend='OpenCV CPU'))
            save=cam.save
            def acknowledge(path,value):
                save(path,value)
                if path.name=='request.json':
                    record=cam.read(owner)
                    record.update(enabled=value['enabled'],framing=value['framing'],applied=value['sequence'])
                    save(owner,record)
            with patch.dict(os.environ,XDG_RUNTIME_DIR=tmp,XDG_CONFIG_HOME=tmp), \
                    patch.object(cam,'session',return_value='fixture'), \
                    patch.object(cam,'alive',return_value=True),patch.object(cam,'save',side_effect=acknowledge), \
                    patch.object(cam,'Framing'),patch.object(cam.subprocess,'Popen') as launch, \
                    contextlib.redirect_stdout(io.StringIO()):
                cam.run(['bingkai','on'])
                self.assertFalse(cam.read(owner)['enabled'])
                self.assertTrue(cam.read(owner)['framing'])
                cam.run(['on'])
                self.assertTrue(cam.read(owner)['enabled'])
                self.assertTrue(cam.read(owner)['framing'])
                cam.run(['bingkai','off'])
                self.assertTrue(cam.read(owner)['enabled'])
                self.assertFalse(cam.read(owner)['framing'])
                before=(root/'request.json').read_bytes()
                cam.run(['bingkai'])
                self.assertEqual((root/'request.json').read_bytes(),before)
                launch.assert_not_called()

    def test_old_worker_does_not_silently_claim_framing_off(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)/'arch-blueprint/ai-camera';root.mkdir(parents=True)
            cam.save(root/'owner.json',dict(state='READY',enabled=True))
            with patch.dict(os.environ,XDG_RUNTIME_DIR=tmp,XDG_CONFIG_HOME=tmp), \
                    patch.object(cam,'alive',return_value=True), \
                    self.assertRaisesRegex(cam.Unavailable,'broker lama'):
                cam.run(['bingkai'])


if __name__=='__main__': unittest.main(verbosity=2)
