# Automatic camera framing

Public control: `ai bingkai on/off`; no arguments after bingkai report state,
tracking/zoom and usage. Independent from `ai kamera on/off` (background blur).
Both use the existing Camera AI input. Default OFF on a newly started broker;
repeat start in the same session preserves runtime choice. Capture remains lazy:
no physical RGB capture until an application reads Camera AI. IR/Howdy and
physical camera ownership/permissions are unchanged. No new service/package.

OpenCV Haar cascade runs on CPU, not AMD NPU. The pinned upstream 4.13.0
frontalface_alt2 XML and framing-model.json are canonical assets. Full Intel
license notice remains inside the XML. Existing installed OpenCV data is package
owned under opencv5, but the pinned copy avoids changing data path/detector with
an unrelated package update. The asset is 540616 bytes, SHA256
7b0c967d9abbdfbde025eb9c786947d151b6426040d07a8f9562ed8fd90724b4.
No biometric identity, enrollment, saved face image, remote model or network API.

The detector reads a 384px-wide image at most once per120ms. A nearby face stays
the primary subject while tracking; initial/reacquired subject uses largest face.
This is proximity selection, not recognition or a promise to exclude other people.
Target face height28% of crop, maximum1.5x digital zoom; output remains1920x1080.
Crop/pan uses speed-adaptive low-pass smoothing and a bounded movement rate.
A filtered target derivative raises cutoff from2Hz toward15Hz during fast motion;
normalized movement limits are1.8 frame-width/height per second for pan and.95
frame-scale per second for zoom. These are image coordinates, not cm/Mach.
At rest it damps small noise, with no target extrapolation/overshoot. The
controller is a small local 1€-style speed-adaptive filter, not a new framework.
Rendering uses one floating-point isotropic affine sample map instead of rounding
each ROI edge; fine pans can produce intermediate subpixel images without
aspect/zoom steps from integer crop edges. Small movement has
no distance deadzone: it starts adjusting on the next valid motion update.
Between Haar detections, sparse Lucas-Kanade optical flow tracks up to32 points
in the primary face on each processed frame. One previous384px grayscale image
and these points are retained in memory, with no accumulated video queue.
Detector refresh corrects drift gradually. Flow cannot extend the800ms face-loss
window indefinitely. Missing optical primitives refuse activation before a
request is written; lost points defer to the detector without stopping video. Face loss
holds the last crop for800ms, then widens smoothly using current live frames.
Profiles, fast movement, occlusion, dim light or multiple faces can confuse this
classic detector; operator movement/comfort proof is required. Digital crop
reduces captured field of view/detail. It is not a privacy boundary.

The existing single latest-frame capture buffer is unchanged. Detection uses the
normal image before blur; processing blur and rendering the crop use that same
frame. There is no extra capture/inference thread or FIFO. Turning framing OFF
immediately returns full framing while keeping blur choice; blur OFF retains any
requested framing. Idle clears the old crop before the next application capture.
Status reports the worker's applied mode, not a promise of a detected face.

## Apply, verify and recovery

Materialize matching bin/ai, bin/zenbook-camera and bin/pc-health with the existing
bounded CLI workflow. camera/reconcile.py apply/verify handles the two new assets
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
CLI files, remove only the two newly introduced unchanged assets, restart with the
previous blur choice and refresh receipt against the corresponding canonical
revision. Preserve unrelated runtime choices/data. Generated owner/request/crop
state is not copied as recovery input; the new broker starts framing OFF.

## Evidence and remaining proof

Sixteen synthetic framing tests,32 broker tests,10 camera-system recovery tests,
31 mic/dispatch tests and6 read-only health tests pass. They cover model rejection,
crop bounds/aspect/zoom/slew, face loss, primary selection, empty scenes,
next-frame small-retreat optical motion, missing primitives and lost points,
independent toggles, old-worker refusal, latest-frame and native ownership guards.

Two existing operator-supplied recordings were processed locally in memory,
90frames each, without saved frames/audio or published media paths/content.
Blur+framing median/p95:23.90/36.27ms and17.58/28.87ms; comparison blur-only
22.16/29.10ms and17.49/27.43ms. A face was acquired in both samples. This measures
processing only, excluding capture/decode/network/display; no call-latency claim.
Slow processing can drop old frames through the existing latest-frame policy.

Bounded live deployment: IDLE/opener checks, exact old-file hashes, two new assets,
prior blurON preserved, framingOFF, no physical camera opened. Native toggle
ON/OFF/readback, model/RGB/IR ownership and full CLI equality PASS. Private proof
camera-framing-proof.gn5wtaby. First operator trial requested smoother response; clarified that small retreat
should start adjusting while moving rather than wait and catch up. Initial
distance deadzones and350ms easing contributed. Running full detection every
frame was rejected locally (median37.48/27.97ms, p9543.27/35.49ms), not deployed.
Current candidate removes the distance gate, uses120ms easing and lightweight
per-frame optical motion between detections. Local90frame tests: combined
blur/framing median26.32/21.75ms, p9543.18/34.10ms; these are processing samples,
not an end-to-end or universal frame-rate guarantee. Synthetic small2% retreat
updates on the next frame without another Haar detection.

Current flow update was deployed only with native IDLE/no app readers, preserving
operator blurON/framingON, no physical capture; native model/ownership/IR and full
CLI receipt MATCH. Private flow-deploy.json/flow-summary.json and prior broker
backup share camera-framing-proof.gn5wtaby. This flow-only candidate was still
rejected by the operator as delayed and unnatural.

Latest refinement uses adaptive smoothing plus fractional affine rendering,
without changing detection/model/capture rates or training.16 framing tests
PASS, including fractional0.2px pans, synthetic ramp following without overshoot
and stationary-noise damping;32 broker regressions PASS. On one synthetic legal
0.12-width/sec path, worst following error after startup decreased from3.122 to
1.160 frames; this is controller error, not measured end-to-end camera latency.
In-memory processing90frames per existing clip: median23.60/17.91ms,
p9536.33/26.33ms, maximum40.00/33.40ms. No media saved/uploaded.

Adaptive update applied after IDLE/no-reader and old-hash checks, restoring prior
blurON/framingON. Native ownership/IR/model and full CLI receipt MATCH.
Private adaptive-summary.json/adaptive-deploy.json and
zenbook-camera-before-adaptive share the same proof directory. Latest operator
naturalness/stop-start trial request sent; not GREEN,
not in helpme until accepted. AI speaker listening remains separately deferred.

Sources: [speed-adaptive filtering research](https://gery.casiez.net/1euro/),
[OpenCV affine/interpolation](https://docs.opencv.org/4.x/da/d54/group__imgproc__transform.html),
[OpenCV optical flow](https://docs.opencv.org/4.x/d4/dee/tutorial_optical_flow.html),
[OpenCV cascade classifier](https://docs.opencv.org/4.x/db/d28/tutorial_cascade_classifier.html),
[pinned model and embedded license](https://github.com/opencv/opencv/blob/4.13.0/data/haarcascades/haarcascade_frontalface_alt2.xml).
