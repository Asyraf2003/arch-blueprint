# Local Voice Dictation (Copilot + D)

Operator control: `Copilot + D` (`zenbook-shortcut dikte` / `ai dikte toggle`);
`ai dikte off` or `Esc` cancels; `ai dikte verify` verifies the model SHA-256;
`ai dikte on` records 8 seconds to clipboard.

- **Model**: OpenAI `whisper-large-v3-turbo` (`ggml-large-v3-turbo-q8_0.bin`,
  874,188,075 bytes, MIT license), pinned in `model.json` and installed at
  `~/bin/.teks/ggml-large-v3-turbo-q8_0.bin` (`0600`).
- **Runtime**: Arch `whisper-cpp` + `ggml-vulkan` on Radeon 840M GPU with
  automatic CPU fallback (`-ng`), WebRTC VAD (`libfvad`), and PipeWire
  (`pw-record`) capturing the active default microphone (PC built-in, wired/USB
  headset, Bluetooth headset, or `blueprint_mic_ai`).
- **UX**: Focus an input field, press `Copilot + D` -> standalone 56×56 circular
  vector mic icon appears centered on screen (`gtk-layer-shell` overlay with
  exclusive keyboard intercept for `Enter`/`Esc`). Keep speaking continuously
  while active; press `Enter`, `Copilot + D`, click the mic icon, or stay silent
  for 5 seconds -> trims trailing silence, transcribes locally, closes the mic,
  and types directly into the focused form via Wayland `wtype` without touching
  the user's clipboard.

---

## Historical Live Captions notes (superseded by Dikte-only Rust engine)

Operator control: `ai teks on/off`; `ai teks` reads state and shows usage.
Default OFF at boot/startx. No autostart, enabled preference, new service or
cloud API. The optional popup stays near the bottom, above application windows,
without taking keyboard focus. Close × or `ai teks off` stops the whole feature.
The deployed baseline detects and preserves the source language automatically.

## Native ownership and privacy

Arch's signed `whisper-cpp`/`ggml` packages own inference; GTK3/python-gobject
and PipeWire/WirePlumber already provide the GUI/audio primitives. The native
manifest declares whisper-cpp and GTK3 explicitly. No pip/PyTorch/server or
replacement audio policy. The first tested provider is whisper-cpp1.9.5-1,
ggml0.26.0-1. CPU target, four threads while explicitly active; no AMD NPU/GPU claim.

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
Silence below the small RMS threshold and WebRTC VAD (libfvad) skip inference
when no speech is detected. The first analysis needs
3seconds; next analysis is no more often than1second. The latest6seconds are
revisable text, not appended transcript history. If processing is slower than
capture, the ring drops old data rather than queueing old chunks. An8second
ASR timeout reports failure and closes the feature. Quiet speech, music and
language switches can still produce omissions/errors; VAD is not speaker identity.
The decoder uses Whisper's standard audio context (`-ac 0`), rather than
truncating it to512 encoder frames. This internal context includes padding;
the captured speech ring remains6seconds. A longer inference still delays the
next update:1second is a minimum scheduling interval, not guaranteed refresh.
Expect a few seconds of caption delay, not immediate words or a guaranteed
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
other PipeWire/Whisper processes or reset the sound server. Packages remain
pacman-owned; updating provider/model requires offline/native/cleanup proof
before promotion.

## Proof and remaining acceptance

### Offline latency correction — 19 October 2026

The operator reported matching speech delayed3–4seconds plus imprecise words.
Before choosing tuning, native whisper-cli was compared on public Google FLEURS
read speech: six Indonesian and six English recordings, with six of the twelve
held back until the candidate was chosen. Selection used the shortest complete
archive members available in a bounded8MiB download per language, before ASR;
this is a small convenience sample, not a representative speech benchmark.
Dataset revision `70bb2e84b976b7e960aa89f1c648e09c59f894dd`, CC BY4.0;
recordings/references/PCM hashes and private results are in
`~/.local/state/arch-blueprint/captions-latency-v2.xu5mcabs/`.

The selected change keeps the exact base-q5_1 model, automatic language,
greedy decoder,6second ring and single inference. FIRST4→3seconds, STEP2→1second,
CPU2→4threads and audio context512→native default0. Lower context/different beam
search harmed word accuracy; a trial small-q5_1 improved Indonesian recognition
but needed roughly3.4–5.3seconds per inference and was not installed. No model,
language lock, framework, package, capture provider or routing policy was added.
Four active CPU threads can cost more CPU; no battery/resource-saving claim.

`tests/offline-caption-latency.py` verifies the explicit public PCM/model hashes,
then feeds WAV bytes directly to native inference without playback/capture/UI.
The baseline profiles are pinned independently of the current script defaults.
Full-utterance WER normalizes case/punctuation and counts substitutions,
insertions and deletions; it does not measure the on-screen revisable window or
word-by-word streaming lag. Run the same manifest with baseline/native4 profiles
to reproduce the comparison; `--seconds full 3` includes a short startup prefix.

| Six full recordings per language | Before | Candidate |
|---|---:|---:|
| Indonesian WER (81 reference words) |33/81 =40.7% |30/81 =37.0% |
| English WER (87 reference words) |10/87 =11.5% |7/87 =8.0% |
| Median Indonesian inference |1.47s |1.41s |
| Median English inference |1.48s |1.44s |

The independent holdout also improved slightly: Indonesian16→15errors/49words,
English3→2errors/41words. Indonesian errors remain substantial; this is a modest
improvement, not a solved recognition-quality claim or model quality ranking.

`tests/offline-caption-replay.py MANIFEST BEFORE_SOURCE OUTPUT_JSON` exercises
the actual decoder and ring with those public samples arriving in real time,
without constructing the capture engine or opening a window. Only ASR children
run. The prior accepted routing/window/child lifecycle proof below is reused;
operator media and previously accepted HP/other features are not tested again.
Current contract tests add first-caption/cadence, slow-inference latest-ring and
source-reset-during-inference coverage. Dispatch tests isolate PC-mode config
instead of reading the operator's current native-bypass selection.
The native decoder replay produced first text at5.578→4.538seconds and6→8updates
over the same16.54second feed; both ASR/reader threads stopped normally. This
measures startup and update cadence, not an absolute spoken-word lag bound.

Real video quality/lag remains operator acceptance, not an offline PASS.
Caption helpme/G remains gated by that acceptance; preserve `pc default` when
selected. File deployment must remain OFF and never initialize critical devices
merely to request a caption trial.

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
[PipeWire pw-cat](https://docs.pipewire.org/page_man_pw-cat_1.html),
[Google FLEURS dataset/card](https://huggingface.co/datasets/google/fleurs/tree/70bb2e84b976b7e960aa89f1c648e09c59f894dd).
