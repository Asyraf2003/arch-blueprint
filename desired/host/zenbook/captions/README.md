# Local Live Captions

Operator control: `ai teks on/off`; `ai teks` reads state and shows usage.
Default OFF at boot/startx. No autostart, enabled preference, new service or
cloud API. The optional popup stays near the bottom, above application windows,
without taking keyboard focus. Close × or `ai teks off` stops the whole feature.
This is speech-to-text in the original detected language, not translation,
speaker separation or a promise of Windows transcription accuracy.

## Native ownership and privacy

Arch's signed `whisper-cpp`/`ggml` packages own inference; GTK3/python-gobject
and PipeWire/WirePlumber already provide the GUI/audio primitives. The native
manifest declares whisper-cpp and GTK3 explicitly. No pip/PyTorch/server or
replacement audio policy. The first tested provider is whisper-cpp1.9.5-1,
ggml0.26.0-1. CPU target, two threads; no AMD NPU/GPU claim.

Pinned multilingual base-q5_1 weighs59707625bytes (about57MiB); SHA256
422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898.
`model.json` pins its source revision/URL, size, hash and MIT license. It is
downloaded/reverified by the bounded asset reconciler, not committed as a large
Git binary. The full upstream license is retained in LICENSE.model.

`pw-record` uses native `stream.capture.sink=true` and default output selection;
there is no explicit `--target auto` (that literal target failed the native
probe). Initial ownership follows process ID through the native Client/Node
relationship. Verified Links must come from Audio/Sink, never Audio/Source.
No microphone/default/gain/mute write, playback interruption, device loading,
Bluetooth profile change or camera access. Playback includes all apps routed
to the selected output, including music/multiple speakers; this is not call
classification. Default output changes are delegated to WirePlumber. Native
relinking is checked every2seconds; changed name/serial or a missing route clears
the old audio/text. Up to6seconds is allowed for relink before UNAVAILABLE.

Audio is PCM16mono16kHz, in one bounded6second in-memory ring, continuously
drained. No WAV/audio/transcript file, terminal transcription log or network
inference. One inference at a time reads a memory WAV through stdin; stdout
must be explicitly `-otxt -of -` because stdin-only CLI did not print results.
Silence below the small RMS threshold skips inference. The first analysis needs
4seconds; next analysis is no more often than2seconds. The latest6seconds are
revisable text, not appended transcript history. If processing is slower than
capture, the ring drops old data rather than queueing old chunks. An8second
ASR timeout reports failure and closes the feature. Quiet speech, music and
language switches can still produce omissions/errors; RMS is not a speech VAD.
The public-English sample took about1.4seconds inference per4/6second window;
expect a few seconds of caption delay, not immediate words or a guaranteed
latency/accuracy for Indonesian, calls or mixed languages. Model and inference
buffers remain in RAM while active; OFF releases worker/children and memory.
RAM is not locked against OS swap/coredumps; no stronger confidentiality claim.

## Lifecycle, apply, verify, recovery

1. Install declared native providers through the existing package manifest.
2. Materialize matching `bin/ai`, `bin/zenbook-captions`, `bin/pc-health` using the
   existing bounded CLI ownership/receipt workflow. Preserve all other CLI files.
3. `python3 desired/host/zenbook/captions/reconcile.py apply` downloads or reuses a
   hash-verified cache, atomically materializes model/metadata/license under
   `~/bin/.teks/`0600 and records a private bounded asset backup. It refuses
   active/stale runtime, symlinks, unreviewed existing assets and drift.
4. `.../reconcile.py verify` checks size/hash/metadata/license/modes and native
   provider availability without capture or activation.
5. `ai teks` should be OFF. In a normal X11 session, explicitly ON, play speech,
   check text/overlay/quality, then OFF. Only the operator can accept the visual
   and transcription result. `pc-health --features` only queries status.

Generated session/PID/token/heartbeat/source receipts under
`$XDG_RUNTIME_DIR/arch-blueprint/ai-teks` contain no recognized text or audio and
are never copied as recovery inputs. No enabled preference is reconstructed.
Status never starts GTK/capture/ASR. Missing provider/model or lost worker is
UNAVAILABLE, not false OFF/ON. ON is idempotent; OFF verifies no capture node
remains. Unknown/reused PIDs are never signaled. Children set parent-death
SIGTERM before native exec; worker crash cannot intentionally leave capture or
ASR detached. Normal session exit, window close or OFF stops both children.
A stale worker receipt must be cleared through OFF before ON, not adopted.

Runtime recovery: `ai teks off`, inspect any UNAVAILABLE cause, then retry ON.
An explicit RECOVERY_FAILED is not silently cleared as success. Do not kill
other PipeWire/Whisper processes or reset the sound server. File rollback:
OFF/recovery first, review deployed hashes, restore exact prior CLI files and
refresh the existing full CLI receipt. Run `reconcile.py rollback BACKUP` for
the matching unchanged asset deployment; drift/foreign backup is refused.
Packages remain pacman-owned and are not removed by file rollback. Updating
provider/model requires this same offline/native/cleanup proof before promotion.

## Proof and remaining acceptance

Isolated contracts cover the ring bound, in-memory WAV/explicit text stdout,
silence gate, sink-only routing/direct-vs-client PID ownership, source serial
replacement/reset, stale PID/query/dispatch, missing model, asset fault recovery
and guarded rollback. Native Xvfb+private PipeWire/Pulse/WirePlumber proof disables
physical monitors and uses null sinks/public speech only: default A->B output
follow, unrelated input unchanged, silent no-ASR, same-worker ON, OFF cleanup,
worker SIGKILL child cleanup and close-window cleanup. The native proof is
`tests/native-live-captions.py`, launched under dbus-run-session with pinned
CAPTIONS_MODEL, public CAPTIONS_SAMPLE and a private Xvfb. No operator display or
physical audio is driven by that proof. Xvfb is a downloaded/signature-verified
extracted test binary here, not an installed laptop package.

Local result:18caption contract tests,31mic/dispatch,7speaker,6health query and
6exclusion contracts PASS. The final private native proof passed10scenarios,
including SIGKILL during active inference and X-server exit while processing;
source A->B and original source/gain/mute remained correct. The GTK popup was
visually inspected with public speech. Private summary is retained under
~/.local/state/arch-blueprint/live-captions-proof; raw native fixture was
/tmp/captions-native-gd35gap9. No raw user media was accessed for this proof.

Bounded deployment completed OFF with old CLI/receipt/absent-helper checks,
atomic three-CLI materialization and guarded asset deployment. No capture or
popup was started on the operator display. Source/live/full CLI receipt
41efe458d8014b5e688d495707d8aa0a8155d108f901195404a02bc171ab2c2c MATCH;
asset verify PASS and actual audio defaults/gain/mute unchanged. Backups:
live-captions-proof/deploy.vyeasdln and captions/deploy/backup.3mp21hf3.
Operator A/B/C speech-text/ON-OFF/close test requested; helpme remains unchanged.

Real Indonesian/video/call transcription accuracy, popup comfort, headset/BT,
long sessions and fresh-install replay remain operator/extended proof. Do not
add helpme or primary G before operator acceptance. Existing mic/camera/speaker
runtime choices and accepted behavior are separate and preserved.

Sources: [whisper.cpp CLI](https://github.com/ggml-org/whisper.cpp/tree/v1.9.5/examples/cli),
[model distribution](https://github.com/ggml-org/whisper.cpp/blob/v1.9.5/models/README.md),
[Arch native provider](https://archlinux.org/packages/extra/x86_64/whisper-cpp/),
[PipeWire pw-cat](https://docs.pipewire.org/page_man_pw-cat_1.html).
