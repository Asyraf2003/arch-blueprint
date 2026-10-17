# Automatic camera framing

Public control: `ai bingkai on/off`; no arguments after bingkai report state,
tracking/zoom and usage. Independent from `ai kamera on/off` (background blur).
Both use the existing Camera AI input. Default OFF on a newly started broker;
repeat start in the same session preserves runtime choice. Capture remains lazy:
no physical RGB capture until an application reads Camera AI. IR/Howdy and
physical camera ownership/permissions are unchanged. No new service/package.

OpenCV YuNet FaceDetectorYN runs locally on the CPU with the OpenCV backend and
CPU target, not AMD NPU. The pinned 2023mar ONNX weighs232589 bytes, SHA256
8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4.
framing-model.json pins the OpenCV Zoo revision/source; LICENSE.yunet contains
the full upstream MIT notice. No biometric identity/enrollment, saved face
image, remote inference or new package/service. The existing OpenCV provider
must support this YuNet version; activation checks the hash/API and actually
runs one empty inference before requesting ON. Missing/incompatible engines
report UNAVAILABLE. Native OpenCV5 AUTO uses its new graph engine here; forcing
CLASSIC through the environment failed its shape preflight and is not deployed.
CI uses OpenCV4.13 contrib headless because Ubuntu's older system OpenCV is not
sufficient to exercise this model; this does not install anything on the laptop.

Every processed current frame is resized without aspect distortion and padded
to the fixed320x320 input. Detection threshold .75, NMS .3, topK1000; coordinates
are floating point and mapped back from the actual image region, with padding
excluded. Invalid/nonfinite boxes fail rather than silently rendering a crop.
A nearby face stays the primary subject while tracking; initial/reacquired
subject uses largest face. This is proximity selection, not recognition or a
promise to exclude other people. The old Haar120ms refresh and optical-flow
history are removed: the pinned YuNet model is now the direct current-frame
observation, with only one320px scratch canvas and crop/controller state.

Target face height28% of crop, maximum1.5x digital zoom; output1920x1080.
Existing speed-adaptive2..15Hz low-pass and bounded slew remain unchanged:
1.8 normalized frame-width/height per second pan,.95 frame-scale/sec zoom,
50ms derivative smoothing. These are image coordinates, not physical cm/Mach.
No distance gate, extrapolation, fabricated frames or extra render queue.
One floating isotropic affine sample map allows subpixel movement without
integer ROI/aspect jumps. A missed face holds the last measured target for800ms,
then widens smoothly using current frames; no indefinite stale-face lock.
Face occlusion, profiles, lighting and multiple people can still confuse the
model. Operator naturalness proof is required; digital crop reduces field of
view/detail and is not a privacy boundary.

The existing single latest-frame capture buffer is unchanged. Detection uses the
normal image before blur; processing blur and rendering the crop use that same
frame. There is no extra capture/inference thread or FIFO. Turning framing OFF
immediately returns full framing while keeping blur choice; blur OFF retains any
requested framing. Idle clears the old crop before the next application capture.
Status reports the worker's applied mode, not a promise of a detected face.

## Apply, verify and recovery

Materialize matching bin/ai, bin/zenbook-camera and bin/pc-health with the existing
bounded CLI workflow. camera/reconcile.py apply/verify handles the pinned assets
with the existing model/ownership checks, source hashes and native lifecycle.
A fresh installation installs the existing packages/CLI/assets before exposing
capture. Materializing files alone does not reload a worker already in memory.

For an existing session, defer reload while Camera AI has any app reader. After
read-only IDLE/opener verification, stop only the owned broker, deploy reviewed
files/assets, start with the prior blur choice, then prove IDLE, independent toggle
readback, native camera/model ownership and full CLI receipt. Do not interrupt a
call. Broker restarts can require the app to reopen its selected Camera AI input.
No preferences, face enrollment, udev permissions or startup hook are rewritten.

Runtime recovery: ai bingkai off returns full framing; ai kamera off additionally
removes blur if desired. Missing/corrupt model or old worker lacking the new field
is UNAVAILABLE, never a false ON/OFF. If worker fails, use the existing identity-
guarded stop/recovery path after app readers close; do not grant raw RGB/IR access.
File rollback after drift review: stop idle owned broker, restore the three prior
CLI files, restore the matching model/metadata/license from the reviewed prior revision, restart with the
previous blur choice and refresh receipt against the corresponding canonical
revision. Preserve unrelated runtime choices/data. Generated owner/request/crop
state is not copied as recovery input; the new broker starts framing OFF.

## Evidence and remaining proof

Current candidate:18 framing tests,32 broker and10 camera-system recovery tests
PASS locally on native OpenCV5. They cover executable model/hash/API/engine
preflight, crop bounds/aspect/subpixel/slew, next-frame retreat without the old
refresh delay, short miss/reacquisition without a widen cycle, eventual loss
with fresh video, invalid output, letterbox geometry/padding, primary selection,
independent toggles and old-worker refusal. Historical16 flow-candidate tests
were superseded where their implementation was removed.

Operator supplied a20.3s processed-output recording for local visual review.
Contact-sheet frames remain in a private local directory, never uploaded or
committed. At roughly2.5–4.5s and9s the old cascade missed a visibly tilted face;
repeating detection after a15-degree rotation found it in those same samples.
Increasing detector image size alone did not recover those tilted samples.
This proves a detector limitation on these frames, not the actual past broker's
loss timing or exact sensor-to-preview latency. Container60fps is not proof of
60fps camera input; the broker capture/output request remains30fps.

Identical203 processed-output samples at10Hz: Haar found a face on103, YuNet195.
Median/p95 detector call time9.41/11.84ms vs2.65/3.46ms. The8 misses include
partially out-of-frame close faces; this is sample coverage, not general model
accuracy. Replaying609 output observations at30Hz with the candidate never
entered LOST; held observations still count TRACKING, so this is not609detections.

Paired interleaved processing on two older local clips,90frames each after
10warmup frames: full blur+framing baseline median/p9531.41/44.43ms and
26.36/38.97ms; candidate32.42/38.59ms and27.65/34.69ms. Thus the full pipeline
median is about1–1.3ms slower despite faster individual scans, because detection
now runs each frame instead of every120ms. Tail processing was lower in these
samples. Neither this nor an earlier unpaired run guarantees30fps or measures
capture/network/display/call latency. Latest-frame dropping remains unchanged.
Private evidence: framing-review-ne4j8dnc; public records contain sanitized
metrics only. All6CI checks passed on sourceb15cfee, including native model
execution in OpenCV4.13; local runtime is OpenCV5.

YuNet deployed after IDLE/no app readers and exact previous hashes/receipt
checks. Broker/model/metadata/license were atomically materialized with bounded
rollback backups; prior blurON/framingON restored, no physical capture. Native
model/RGB/IR verification and full CLI canonical/live/receipt MATCH at
aed33f8a648da474a47d6a59d7856d0f8849c9c8d1b9bcbd36969f64c49a038d.
Private yunet-deploy.json/before-yunet-*/receipt-before-yunet share the review
directory. The former cascade remains unchanged in live assets only as a
bounded rollback input; it is not read by the candidate or required in a fresh
reconstruction. Operator30s movement/tilt/stop retrial was requested.
Naturalness acceptance remains pending; no helpme/GREEN yet.
AI speaker listening is separately deferred/OFF.


A later29.433s operator retrial recording was reviewed locally on18October.
YuNet found a face in860/883 processed-output observations at30Hz (97.4% sample
coverage, not generalized accuracy or actual past broker telemetry). The longest
consecutive missed run was18samples/about600ms while the face was very close and
partly outside the image. No output-probe missed run exceeded the800ms loss
window. Visual approach/retreat still shows framing/zoom changes; whole-scene
tilt is also visible. The renderer applies scale/translation only and cannot
create image rotation; output alone cannot distinguish source/application
motion or measure precise sensor-to-preview delay. Approximate background
transforms are not crop ground truth. No further code/live/settings changes
were made from this review. Private framing-review2.h2SoCxbS retains the local
analysis; no media is published. Operator comfort decision remains pending,
not GREEN and no helpme addition.

Sources: [OpenCV YuNet model/license/demo](https://github.com/opencv/opencv_zoo/tree/47534e27c9851bb1128ccc0102f1145e27f23f98/models/face_detection_yunet),
[FaceDetectorYN implementation](https://github.com/opencv/opencv/blob/5.0.0/modules/objdetect/src/face_detect.cpp),
[speed-adaptive filtering research](https://gery.casiez.net/1euro/),
[OpenCV affine/interpolation](https://docs.opencv.org/4.x/da/d54/group__imgproc__transform.html).
