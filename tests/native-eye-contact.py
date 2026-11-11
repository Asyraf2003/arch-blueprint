#!/usr/bin/env python3
"""Explicit offline native proof with public portrait; never opens RGB/IR/X/audio.
Usage: python3 -B tests/native-eye-contact.py /path/to/public-portrait.jpg
The fixture must be Google MediaPipe portrait.jpg; no generated/private frames saved.
"""
import hashlib,importlib.machinery,importlib.util,json,statistics,sys,time
from pathlib import Path
import cv2 as cv,numpy as np
ROOT=Path(__file__).resolve().parents[1];assets=ROOT/'desired/host/zenbook/camera'
loader=importlib.machinery.SourceFileLoader('native_eye_broker',str(ROOT/'desired/host/zenbook/bin/zenbook-camera'))
spec=importlib.util.spec_from_loader(loader.name,loader);cam=importlib.util.module_from_spec(spec);loader.exec_module(cam)
cam.EYE_MODEL=assets/'face_landmarker.task';cam.EYE_CODE=assets/'eye_contact.py';cam.MODEL=assets/'selfie_segmenter_landscape.tflite';cam.FACE_MODEL=assets/'face_detection_yunet_2023mar.onnx'
cv.setNumThreads(2)
frame=cv.imread(sys.argv[1]);assert frame is not None
# Explicit public fixture only, identity checked from the reviewed download.
assert hashlib.sha256(Path(sys.argv[1]).read_bytes()).hexdigest()=='a6f11efaa834706db23f275b6115058fa87fc7f14362681e6abe14e82749de3e', 'use the reviewed public portrait fixture'
frame=cv.resize(frame,(640,640));blank=np.zeros_like(frame)
eye=cam.EyeContact();checks=[];times=[]
try:
    assert eye.mp.__version__=='1.1.1'
    for i in range(35):
        before=frame.copy();started=time.monotonic();out=eye.process(cv,frame,(i+1)*.033);times.append((time.monotonic()-started)*1000)
        assert eye.state=='FACE_FOUND' and out.shape==frame.shape and out.dtype==np.uint8
        assert np.array_equal(frame,before),'source must not be modified'
        assert np.any(out!=frame),'public portrait should receive an actual geometric correction'
        changed=np.any(out!=frame,axis=2)
        assert changed.sum()<frame.shape[0]*frame.shape[1]*.06,'only small eye regions may change'
    checks.append('real_CPU_landmarks_actual_eye_warp_source_unchanged')
    out=eye.process(cv,blank,2.)
    assert eye.state=='NO_FACE' and np.array_equal(out,blank);checks.append('no_face_returns_same_frame_no_stale_warp')
    net=cam.load_model(cv);tracker=cam.Framing(cv)
    started=time.monotonic();out=eye.process(cv,frame,3.);out=cam.effects(cv,np,net,out,True,tracker,3.)
    combined=(time.monotonic()-started)*1000
    assert out.shape==frame.shape and out.dtype==np.uint8;checks.append('eye_blur_framing_compose_same_frame')
    # OFF doesn't import/call MediaPipe in the broker effects path.
    assert cam.effects(cv,np,net,frame,False,None,4.) is frame;checks.append('existing_all_OFF_path_unchanged')
finally:eye.close()
assert eye.model is None;checks.append('native_model_explicit_close')
print(json.dumps(dict(result='PASS',checks=checks,runtime='native pacman MediaPipe1.1.1 CPU/OpenCV'+cv.__version__,model_sha=cam.EYE_MODEL_SHA,code_sha=cam.EYE_CODE_SHA,fixture_sha=hashlib.sha256(Path(sys.argv[1]).read_bytes()).hexdigest(),median_ms=statistics.median(times[5:]),p95_ms=sorted(times[5:])[28],combined_one_sample_ms=combined,operator_acceptance=False,physical_capture=False),indent=2))
