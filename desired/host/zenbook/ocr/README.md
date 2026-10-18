# Local screen/image text extraction

Approved CLI: `ocr layar` selects an X11 region and copies its recognized text;
`ocr FILE` does the same for one image. No arguments shows readiness and usage,
without screen capture or clipboard reads/writes. `ocr --help` is pure help.
This is the general Windows Snipping Tool Text Actions subset, newly added to
the original matrix; not evidence of an ASUS-only feature, Windows redaction,
table reconstruction, automatic translation or NPU execution.

## Operator steps

1. Run `ocr layar` in a terminal. Do not append a filename.
2. Hold the left mouse button, drag a rectangle around visible text, and release.
3. Wait for `OCR=COPIED` in the terminal.
4. Click a scratch editor/chat input and press Ctrl+V.

For an existing picture instead, run `ocr "/path/to/picture.jpg"`; do not put
`layar` before the filename. Press Escape to cancel a region selection. Test
one selection first; cancellation and chosen-image accuracy can follow.

The local X session may use a Linux abstract Unix socket while its filesystem
socket is absent. Probe the abstract endpoint first, falling back only for a
missing/refused endpoint; the same local numeric DISPLAY and native peer
identity are retained. Do not recreate host sockets or require logout/startx
as a workaround. Issue107 fixes the failure before the selector launches.

## Native providers and behavior

PP-OCRv3 detects Latin text blocks on CPU using the already declared native
python-opencv/NumPy. Its2,423,490byte OpenCV Zoo model is pinned at revision
47534e27c9851bb1128ccc0102f1145e27f23f98 and SHA256
03f550c6b406fda8bf54bd8327815f6c7e2edd98cea02348c93d879254366587.
Model, metadata and full Apache2 license are canonical and materialize under
~/bin/.ocr,0600. It is a detector, not an NPU workload or remote AI service.

A second native OpenCV model, Latin PP-OCRv5 mobile, reads the rectified lines.
It is7,904,513bytes/SHA256
b20bd37c168a570f583afbc8cd7925603890efbcdc000a59e22c269d160b5f5a,
from RapidAI's pinned v3.10.0 ONNX distribution. The publisher model card and
upstream PaddleOCR/RapidOCR licenses declare Apache2; both full licenses are
retained. Its502-character map is extracted unchanged from that verified model's
metadata (SHA861eed560fd9f87161fef28a3672f0cba8ff797853c60e8d3bbd9e787a5a9570).
The generic greedy CTC decode removes repeated/blank tokens and retains learned
spaces; it does not substitute expected words. Lines with mean selected-token
confidence below0.5 are omitted. Scores are model heuristics, not accuracy proof.
No Paddle/RapidOCR/ONNX Runtime package is installed: existing OpenCV DNN CPU
runs both networks. No application-specific crop, preset or vocabulary is used.

Tesseract `eng+ind` remains only the document fallback when no detected line
produces accepted text. Explicit
language data uses declared Arch packages tesseract/tesseract-data-eng/
tesseract-data-ind; native dependencies own Leptonica and orientation data.
First installed provider5.5.3-1, language packages2:4.1.0-5. Existing
xfce4-screenshooter owns selection/capture, xclip owns X11 clipboard, and native
util-linux/setpriv bounds OCR/capture child lifetime. No service, startx hook,
runtime model download, network/cloud request, new GUI library or change
to existing `ss`/PrintScreen shortcuts.

FILE is read-only and fed through stdin to a bounded child of the same CLI.
Detected quadrilaterals are rectified, enlarged up to4× toward42pixel line height,
and inverted for a dark local background. Lines are read top-to-bottom; complex
column/table reading order is not reconstructed. Latin username/UI text and
lettering inside pictures use the same path; there is no Instagram-specific crop,
text substitution or per-application setting. If no line yields text, the former
PSM3 document pass is a bounded fallback. Line pixels stay in memory; an
anonymous memfd carries original input to the Tesseract fallback. No extracted
line files are written. The user filename
is never interpreted as a Tesseract option or image-list filename. Normal readable raster input is intended; PDF conversion
is not included. File size40MiB, decoded16Mpixel and whole engine30s bounds reject oversized/slow input;
OpenCV uses2CPU threads, max detector edge1280 rounded to32, at most100blocks,
recognition uses48pixel height and variable width320–2048; one shared27s work
budget sits within the30s outer process deadline. A line that is too long is
UNAVAILABLE instead of being silently truncated. Deadline failure returns
UNAVAILABLE before any clipboard copy, rather than silently publishing a partial result.
These are practical limits, not an untrusted-image decoder sandbox. Sparse,
tiny, blurry, stylized or complex-column text can be wrong or missed. Empty OCR
is UNAVAILABLE and preserves the current clipboard. A successful copy reports
only character count, not image/text contents, in the terminal.

`ocr layar` allows120s for manual selection. Escape cancellation is CANCELLED/
exit130 when the native selector completes without an image; provider errors
are UNAVAILABLE/nonzero. Capture lives only under a0700 temporary directory in
the operator's private XDG_RUNTIME_DIR; normal completion, failure, timeout,
Ctrl+C/TERM/HUP remove it. A forced SIGKILL/power loss can leave that generated
temporary directory until the runtime directory is discarded; do not claim
crash-proof erasure. It is not canonical state or a reconstruction input.

OCR/capture children get native parent-death SIGKILL, so a crashed CLI does not
leave ongoing recognition/selection. Normal errors first terminate/wait then
force only the exact child if necessary. No unrelated process is signalled.
No recognized-text file, screenshot history or OCR receipt is saved. Source
images are never changed. Native thumbnail/cache policy is not a new OCR history.

Only successful nonempty recognition writes UTF8_STRING clipboard. Native xclip
then remains the normal X selection owner until replaced or the X session ends;
that small owner is necessary for Ctrl+V after the CLI returns, not an OCR
daemon. A bounded readback confirms exact text. If another clipboard selection
wins during verification, return UNAVAILABLE without overwriting that newer
selection. OFF does not apply to this one-shot command: do not clear user
clipboard or invent an always-running OCR service. `pc-health --features` shows
readiness as MANUAL/on-demand, never ON screen observation.

## Apply, verify, recovery

1. Install the declared Tesseract language packages and existing python-opencv
   via the normal native manifest workflow. From this directory run
   `python3 -B reconcile.py apply` then `python3 -B reconcile.py verify` to
   materialize/verify both models, character map, metadata and full licenses. Model is already canonical;
   apply does not download or alter native packages. Keep the printed backup path.
2. Materialize only `bin/ocr` and matching `bin/pc-health`,0755, through bounded
   existing CLI materialization. Keep all previous GREEN scripts intact.
3. Verify source/live/full CLI receipt. `ocr` should report READY with eng+ind;
   `pc-health --features` reports on-demand readiness without capture/clipboard
   mutation. Do not test against the operator's current screen or private images
   during deployment.
4. Operator later runs `ocr layar`, selects visible text, then Ctrl+V into a
   scratch editor; compare spelling. Run `ocr ~/Pictures/example.png` on a chosen
   image and paste. Escape a new selection: previous clipboard should remain.
   Operator testing is active from19October; explain one step at a time and
   append helpme only after acceptance, with existing sections retained.

Cancel a running command with Escape/Ctrl+C as applicable. File rollback requires
no active OCR invocation; compare installed hashes with the deployed candidate,
remove only the matching new ocr file and restore backed-up pc-health, then
refresh the full CLI receipt. Refuse changed files. For detector assets use `python3 -B reconcile.py rollback BACKUP`: it checks
active receipt, deployed hashes, backup hashes and previous receipt before mutation;
changed files are refused. Update rollback restores previous management receipt.
No input image, user
clipboard/history, audio/network setting or document needs restoring. Packages
remain normal pacman-owned and should be removed only if no longer needed.

## Proof

`tests/test-local-ocr.py`: private Xvfb, fake providers, clipboard/source/cancel/
failure/readiness/no-display/timeout/parent-death contracts. No actual user screen
or clipboard is accessed. `tests/native-local-ocr.py`: private Xvfb +private D-Bus,
native text2image creates an explicit public bilingual fixture; native engine and
xclip produce exact text both from TIFF and actual selected screen region.
Also query unchanged, blank/invalid input unchanged, native Escape cleanup.
Set `OCR_ABSTRACT_ONLY=1` to remove only the fresh private Xvfb filesystem
socket (`-noreset`) and repeat the real native selection/cancellation proof.
`tests/test-x11-session-transport.py` covers six readers on real private Xvfb,
abstract-only operation, filesystem fallback, stopped/remote/invalid sessions
and unchanged native PID/start identity.
`tests/test-ocr-assets.py` covers fresh/update/fault/drift/symlink/backup recovery.
`tests/native-ocr-scene.py` runs actual model/Tesseract on generated public clear,
disjoint UI-like and angled-scene text, blank and invalid input, without X/clipboard.
The explicitly supplied private mixed-layout screenshot is used only for local
comparison; neither image nor recognized contents is published to Git/GitHub.
Synthetic accuracy/timing is not general real-document acceptance. No private
media or recognized operator text is put into Git/GitHub.

Sources: [RapidOCR recognizer export/SHA manifest](https://github.com/RapidAI/RapidOCR/blob/7cfd3d9ef786a2e538ca30df700325e72e85b5f5/python/rapidocr/default_models.yaml),
[recognizer publisher/license](https://www.modelscope.cn/models/RapidAI/RapidOCR),
[OpenCV Zoo detector/source/license](https://github.com/opencv/opencv_zoo/tree/47534e27c9851bb1128ccc0102f1145e27f23f98/models/text_detection_ppocr),
[Microsoft Text Actions/local recognition](https://support.microsoft.com/en-au/windows/apps/use-snipping-tool-to-capture-screenshots),
[Tesseract native CLI](https://tesseract-ocr.github.io/tessdoc/Command-Line-Usage.html),
[Arch Tesseract](https://archlinux.org/packages/extra/x86_64/tesseract/).
