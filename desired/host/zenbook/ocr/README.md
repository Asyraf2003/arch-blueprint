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

Tesseract owns local OCR on CPU with `eng+ind`, two OpenMP threads. Explicit
language data uses declared Arch packages tesseract/tesseract-data-eng/
tesseract-data-ind; native dependencies own Leptonica and orientation data.
First installed provider5.5.3-1, language packages2:4.1.0-5. Existing
xfce4-screenshooter owns selection/capture, xclip owns X11 clipboard, and native
util-linux/setpriv bounds OCR/capture child lifetime. No service, startx hook,
model download outside pacman, network/cloud request, new GUI library or change
to existing `ss`/PrintScreen shortcuts.

FILE is read-only and fed through stdin to `tesseract stdin stdout -l eng+ind
--psm 3`. This avoids treating a caller-supplied filename as Tesseract options or
an image-list filename. Normal readable raster input is intended; PDF conversion
is not included. File size40MiB and engine30s bounds reject oversized/slow input;
these are practical limits, not an untrusted-image decoder sandbox. Sparse,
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

1. Install the three declared native packages via the normal manifest workflow.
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
refresh the full CLI receipt. Refuse changed files. No input image, user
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
Synthetic accuracy/timing is not general real-document acceptance. No private
media or recognized operator text is put into Git/GitHub.

Sources: [Microsoft Text Actions/local recognition](https://support.microsoft.com/en-au/windows/apps/use-snipping-tool-to-capture-screenshots),
[Tesseract native CLI](https://tesseract-ocr.github.io/tessdoc/Command-Line-Usage.html),
[Arch Tesseract](https://archlinux.org/packages/extra/x86_64/tesseract/).
