# Optional eye contact: ai mata on/off

Local CPU correction within the existing Camera AI input, separate from blur
(`ai kamera`) and framing (`ai bingkai`). Default OFF at a new broker/session;
no saved preference, daemon, second webcam/input, capture pipeline or NPU claim.
Noargs reads state/usage without model inference or physical camera access.
ON validates the provider/assets before changing the request. OFF removes only
this effect; blur/framing choices remain. An old broker is UNAVAILABLE instead
of guessing OFF; close its app readers before a controlled update.

## Provider, model and bounded integration

The original GPL3 natural correction is by doczeus in
[Hkshoonya/nvidia-broadcast-linux](https://github.com/Hkshoonya/nvidia-broadcast-linux),
pinned02adaf9e5a5e7be6ef282879872d0502b7ecf20a. eye_contact.py retains attribution
and GPL-3.0-or-later license (full text LICENSE.eye-contact). One adaptation:
replace its automatic shared-landmarker import with an explicit refusal unless
Camera AI supplies landmarks. No upstream app installer, profiles, autostart,
CUDA, PyTorch, audio engine or virtual-camera takeover is installed. This adapter
is distributed with the corresponding GPL source/license; do not strip it.

Google FaceLandmarker float16/1,3,758,596bytes, Apache-2.0, supplies478 same-frame
normalized face/iris points. Official MediaPipe1.1.1 CPU/XNNPACK is explicitly
selected; input is scaled to at most640px. One synchronous inference per current
frame, unique monotonically increasing timestamps; no stale async eye coordinates
applied to a later face. Corrections run before existing blur/crop. The existing
latest-frame capture drops stale source frames; it does not grow a FIFO delay.
No face is unchanged; upstream guards both eyes together for blinks/extreme gaze,
limits shift, feathers only eye regions and resets smoothing after demand ends.
This is landmark-guided geometric eye warping, not a learned generative gaze
renderer or Windows Studio Effects binary. It can look unnatural, especially
with glasses, occlusion, tiny faces, head turns or extreme gaze; real comfort is
NOT PASSED. It does not recognize identity or provide a privacy guarantee.

Native public portrait probe: about11ms median/16ms p95 for detection+warp on
640square input. One combined eye+blur+framing sample about42ms on that fixture;
not a sustained1080p/call benchmark or30fps promise. Adding this optional CPU
feature can lower FPS/increase frame processing time. Existing source queue
bounds still prevent ever-growing frame backlog, not all latency. No one is
asked to hold a call during technical validation.

## Apply/verify/reconstruction

Build the ordinary pacman recipe as the operator:

```sh
cd desired/host/zenbook/camera/eye-package
makepkg -si
```

`python-mediapipe-blueprint`1.1.1-1 is a LOCAL RECIPE in foreign.txt, not an AUR
lookup. It repackages the official manylinux wheel with pinned URL/SHA256,
keeping native pacman dependency ownership. It does not install pip or a venv,
replace Python/OpenCV, or run a downloaded app installer. Existing native
OpenCV5/Python3.14 work in the offline probe although the full NV Broadcast
application's unrelated dependency policy targets OpenCV4. The focused vision
runtime depends on native certifi/matplotlib/absl/flatbuffers; native source
imports treat sounddevice as optional, so audio-task recorder support is not
installed or used. This is not a complete pip-extras/audio package promise.
First native dependencies11packages70.69MiB; provider122.27MiB. No new service,
boot hook, model download at camera ON or physical device access during package
installation. Rebuild this package for Python site-directory changes/upgrades;
review native ABI/model compatibility before lifting the pinned runtime gate.

Then materialize matching ai/zenbook-camera/pc-health and canonical camera assets
through the existing bounded workflow. camera/reconcile.py apply/verify includes
this model, effect source/metadata/licenses with the prior camera assets under
~/bin/.ai,0600. Apply retains existing rule/private RGB group/IR root policy;
never blindly reapply while readers are active. Verify exact hashes/modes/full
CLI receipt and native camera ownership. Noargs/status do not infer/capture.
A prior IDLE broker may be stopped with its existing exact-owner control after
checking no application readers, then restarted only in a valid X session.
If no X server is active, materialize files/assets and leave stopped: the existing
startx hook starts the new broker later; do not start X or a physical camera to
turn a technical readiness claim green. New eye choice remains OFF.

Runtime receipts contain only state/owner/metrics, never facial landmarks,
biometric templates, frames or image history. No face sample, audio, network
request or cloud is used at ON. The pinned model/assets are sufficient offline.
The standard native provider may create normal font caches; those are generated,
not secret recovery inputs. The selected eye model/source are canonical and
verified; do not overwrite OEM ICC/audio data or the physical IR authentication.

## Recovery/update and proof

Turn `ai mata off` to remove correction, retaining the same Camera AI input.
For file rollback, close readers, stop the exact owned broker normally, verify
current files match the deployed revision, restore only matching ai/broker/health
files, remove only matching newly added eye assets and refresh the full CLI
receipt. Refuse later drift. Existing camera node/udev/group/IR recovery remains
owned by camera/reconcile.py and the broker; don't delete arbitrary /dev/videoN.
The package can remain installed OFF or be removed by pacman when unused. Do not
remove shared native dependencies blindly. Runtime state is not a reconstruction
input. New provider/model revisions require independent hashes, license review,
offline inference/warp/composition and ordinary close/ownership proof first.

Fourteen retained upstream synthetic eye tests prove directional correction,
natural binocular disparity, guarded blink/extreme gaze, smoothing and alpha
preservation; no native face/camera input. Five local controller/asset contracts
prove independent toggles, query-only, provider failure before request change,
old-worker refusal and pinned assets. Existing32camera/18framing/10system and
31mic tests remain part of the regression boundary. Five native offline checks
use the explicitly hashed public Google portrait, actual478points/eye warp,
no-face/no-stale warp, combined blur/framing, existing OFF path and native close.
No physical capture or private image output is saved. These technical checks are
not operator comfort/call/long-session proof. Source/model/raw operator media
must not be confused; private recordings are never pushed with this feature.

Later test in the same Camera AI input: compare `ai mata on/off` while glancing
slightly down/side, blink and turn away; eyes should look comfortable and blinks
remain intact. Compare sharpness/FPS/lag, then combine with blur/framing. Leave
OFF if uncomfortable; report the specific artifact for a bounded fix. Tests are
explicitly deferred to the next session; no helpme/G before acceptance.

Sources: [Google Face Landmarker guide](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker/python),
[pinned upstream correction](https://github.com/Hkshoonya/nvidia-broadcast-linux/blob/02adaf9e5a5e7be6ef282879872d0502b7ecf20a/src/nvbroadcast/video/eye_contact.py),
[official MediaPipe1.1.1 distribution](https://pypi.org/project/mediapipe/1.1.1/).
