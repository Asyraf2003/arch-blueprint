# Rust Smart Media Architecture (Camera + Mic + Audio)

Status: **DEPLOYED RUNTIME (Technical Verification PASS · Partial Operator Acceptance PASS · Remaining Media Acceptance OPEN)**
Date: 2026-12-05
Tracking Issues: [#432](https://github.com/Asyraf2003/arch-blueprint/issues/432) (Rust Smart Media Engine & Open Manual Acceptance), [#433](https://github.com/Asyraf2003/arch-blueprint/issues/433) (OEM Speaker & Spatial AI Measured A/B Quality Optimization)
Host: ASUS Zenbook 14 OLED UM3406GA (`Realtek ALC294 1043:1584`, `KZ Zenith`, `KZ AZ15`, `USB2.0 FHD UVC WebCam 3277:0055`)

---

## 1. Hexagonal Architecture Overview

The smart media plane runs 100% inside the root zero-crate Rust Cargo workspace (`blueprint` multi-call binary, linked solely against `libc`, `libm`, `libgcc_s`) and manages native PipeWire `filter-chain` workers and the lazy-loaded C++ Camera ML library (`libbp_camera_ml.so`):

```text
  Openbox / CLI / Copilot Shortcuts / systemd user (`blueprint-media.service`)
                                │
                                ▼
  crates/cli (multi-call: media, audio, mic, vol, ai, pc, zenbook-camera, zenbook-shortcut)
                                │
                                ▼
  crates/app (NativeAudioAdapter, NativeAiAdapter)  ──► crates/ports (AudioPort, AiPort)
                                │
                                ▼
  crates/domain/src/media.rs  (pure Rust: device classifier, stream/X11 context router,
                               override scoping, PipeWire filter-chain config builders)
  crates/domain/src/{audio,ai,helpme}.rs
                                │
                                ▼
  crates/adapters/src/native/
   ├── media.rs   ──► pactl subscribe + pactl -f json + lazy dlopen(libX11.so.6)
   │                  + on-demand `pipewire -c` DSP workers (PR_SET_PDEATHSIG, 0 MiB idle)
   ├── camera.rs  ──► v4l2loopback ("Camera AI") + pure-Rust BT.601 BGR24→I420 (RAW/idle)
   │                  + lazy dlopen(libbp_camera_ml.so: RVM-ONNX bokeh, YuNet framing, MediaPipe eye)
   ├── audio.rs   ──► WirePlumber volume/mute + synced mute to virtual Mic AI + media CLI bridge
   └── ai.rs      ──► unified `ai`, `pc`, `pc-health`, and `zenbook-shortcut` toggle dispatch
```

---

## 2. Device & Context Intelligence

### 2.1 Output & Input Device Classification (`crates/domain/src/media.rs`)

| Class | Hardware / PipeWire Match | Automatic Media Policy | Automatic Call Policy |
| --- | --- | --- | --- |
| `SPEAKER` | `alsa_output.pci-0000_63_00.6.analog-stereo` + port `analog-output-speaker` | `blueprint_speaker_oem` (UM3406GA OEM FIR + PEQ + Dialog + Multiband + Limiter) | `RAW` (direct hardware) |
| `JACK` | `alsa_output.pci-0000_63_00.6.analog-stereo` + port `analog-output-headphones` (KZ Zenith) | `blueprint_spatial_ai` (4-ch true-stereo MIT KEMAR ±30° + Limiter) | `RAW` (direct hardware) |
| `BLUETOOTH_A2DP` | `bluez_output.*` stereo / A2DP (KZ AZ15) | `blueprint_spatial_ai` (MIT KEMAR ±30° + Limiter) | `RAW` (direct hardware) |
| `BLUETOOTH_HFP` | `bluez_output.*` mono / `headset-head-unit` / HFP | `RAW` (no spatialization on narrowband HFP) | `RAW` (direct hardware) |
| `RAW_EXTERNAL` | HDMI (`pci-0000_63_00.1`), USB DAC, unknown sinks | `RAW` (neutral; never receives laptop speaker EQ) | `RAW` (direct hardware) |

Input classification separates `LAPTOP_MIC` (`alsa_input.pci-0000_63_00.6.analog-stereo`), `BLUETOOTH_MIC` (`bluez_input.*`), and `EXTERNAL_MIC`. `blueprint_mic_ai` dynamically follows the active physical input source without altering physical gain or mute.

### 2.2 Per-Stream Split Routing & Collision Rules

1. **Music / Media** (`Spotify`, `mpv`, `vlc`, browser media tabs without active call/capture) → routed per-stream to active device's DSP sink (`blueprint_spatial_ai` or `blueprint_speaker_oem`, or hardware on RAW devices).
2. **Voice / Video Call** (`media.role` = `Phone`/`Communication`, `Zoom`, `Discord`, `Teams`, `Telegram` call, or `Brave`/`Chromium` with WebRTC stream, active mic capture, or active meeting window title via X11 `_NET_CLIENT_LIST`) → playback routed **directly to physical hardware (`RAW`)** and capture routed to **`blueprint_mic_ai`** (`80 Hz HPF → DeepFilterNet3 48 kHz LADSPA` `deep_filter_stereo`, `natural` 45 dB / `strong` 100 dB, with automatic RNNoise fallback → `3 kHz` vocal presence → `LSP limiter`). Received-voice ANC (`blueprint_speaker_ai`, DeepFilterNet3 60 dB) remains **manual only** (`ai speaker on` / `Copilot + A`).
3. **Simultaneous Split Routing**: When Spotify and a Call run at the same time, `blueprint-media` moves each `sink-input` independently — Spotify stays on Spatial/OEM while the Call stream goes directly to hardware RAW. If streams inside the same browser collide ambiguously during an active call, **RAW wins**.
4. **Studio / Raw Apps**: `OBS Studio`, `gnome-sound-recorder`, and plain `Telegram` media default to **RAW** unless explicitly overridden via Copilot shortcut or CLI.
5. **Idle RAM Reclamation**: Unused `pipewire -c` filter-chain workers terminate automatically after 15 s (output DSP) or 10 s (Mic AI), dropping DSP RAM back to **`0.0 MiB`** while keeping `blueprint-media.service` resident at ~`4.7 MiB` RSS.
6. **Session-Scoped Overrides**: Manual overrides (`audio flat|on|spatial|speaker`, `ai mic|speaker|audio`, `Copilot + A`) win over automatic policy and auto-expire once the observed active call/media session ends (or immediately on `media auto` / `audio auto`; use `--lock` to pin).

---

## 3. Camera AI Broker Architecture (`crates/adapters/src/native/camera.rs` & `crates/adapters/csrc/camera_ml.cpp`)

- **Default RAW Policy**: Starts with `blur = false`, `framing = false`, `eye = false`. AI effects activate only on explicit manual toggle (`Copilot + C`, `ai kamera on`, `ai bingkai on`, `ai mata on`).
- **RVM MobileNetV3 ONNX + Zero-Aura 6/10 Optical Bokeh**: Uses **Robust Video Matting (`rvm_mobilenetv3_fp32.onnx`)** via lazy `dlopen("libonnxruntime.so.1")` (`extra/onnxruntime-cpu 1.29.0-3`, `480×270`, `ds_ratio=0.75`) so hands, arms, clothing, and gestures stay sharp instead of head-only cropping. A fast single-channel `guidedFilter(4, 0.0002)` snaps alpha directly onto body/hair contours without outward dilation (zero ~1 cm aura halo), followed by a symmetric cubic S-curve `[0.12..0.88]` and foreground-excluded 6/10 optical disc bokeh (`r=6`).
- **Center-Stage Auto-Framing (`ai bingkai`)**: Uses YuNet (`score >= 0.52`) with a steady `1.22x` crisp pan-headroom crop (`0.82`, `cv::INTER_CUBIC`, widening gently only above `44%` face height so it never hunts/pumps zoom), a 2-state hysteresis FSM (`LOCKED` deadzone `±6.5% X / ±8.5% Y` + `0.38 s` dwell ↔ `GLIDING` critically-damped `max 0.14/s` ease), and a `5.0 s` occlusion hold.
- **Iris-Relocation Eye Contact (`ai mata`)**: Uses MediaPipe 478-point Face Landmarker 5-point iris geometry (`center + radius`), keeping eyelids/lashes 100% stationary, reconstructing vertically shaded sclera behind the old iris, and compositing the real iris + pupil + catchlight toward the top-bezel camera lens (up to `55%` eye-height upward for screen reading, `±32%` horizontal) with smooth blink fade.
- **Zero-ML-RAM when RAW or IDLE**: Uses pure-Rust BT.601 `bgr24_to_i420_pure` so `libbp_camera_ml.so` / OpenCV5 / ONNX Runtime / MediaPipe are never loaded while RAW or idle (idle RSS ~`8.4 MiB`, compatible with both 500 MB default and 2 GB VRAM). Active ML kernels unload automatically after 10 s idle.
- **Fault Recovery**: Transient `ffmpeg` capture dropouts (e.g., sleep/resume) recover in-place (up to 5 retries) without deleting `/dev/video4`. On cold restart or `Copilot+C` toggle while an app holds the node, `V4l2Output::open` safely adopts an existing virtual `"Camera AI"` loopback node under `run.lock` if `v4l2loopback-ctl delete` reports `Device or resource busy`.
- **IR Isolation**: Physical RGB (`/dev/video0`, `3277:0055`) remains isolated to private group `blueprint-camera` in `pc ai` mode; IR (`/dev/video2`, root `0600` for Howdy Face ID) is never accessed as a fallback.

---

## 4. Verification & Manual Acceptance Status (Honest Separation)

### 4.1 Automated & Technical Runtime Verification — **PASS**

| Check | Result | Evidence |
| --- | --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | 0 warnings across all 5 crates |
| `cargo test --workspace` | **PASS** | 28/28 tests (`0.18s`), covering device classifier, split routing, override expiry, 5 PipeWire graph builders (DeepFilterNet3 + RNNoise fallback), `bgr24_to_i420_pure`, emoji domain, and camera ML kernel probe |
| Release binary & linkage | **PASS** | 0 external Cargo crates, `ldd` linked solely to `libc`, `libm`, `libgcc_s`; `libbp_camera_ml.so` compiled with 0 warnings |
| Cutover & unit activation | **PASS** | `CUTOVER_VERIFY=PASS (64/64 links -> Rust blueprint)`; `blueprint-media.service` active (`4.7 MiB` RSS); `blueprint-easyeffects.service` stopped/disabled |
| `media test-dsp` | **PASS** | PipeWire base, KEMAR/OEM SHA-256 hashes, `libdeep_filter_ladspa.so` (`DEEPFILTER_LADSPA: PASS`), `lsp-plugins.lv2`, 5/5 filter-chain graphs valid |
| Live PipeWire 1.6.12 filter-chain smoke | **PASS** | All 4 graphs (`blueprint_spatial_ai`, `blueprint_speaker_oem`, `blueprint_mic_ai` DeepFilterNet3 48 kHz, `blueprint_speaker_ai` DeepFilterNet3 48 kHz) booted cleanly with 0 error log lines |
| Synthetic split routing + idle RAM reclaim | **PASS** | Simultaneous `paplay` (`Spotify -> SPATIAL_AI`, `Telegram Desktop [Phone] -> RAW`) verified; after 16 s idle, scoped override expired and DSP RAM dropped to `0.0 MiB` |
| Camera AI RVM live capture & recovery | **PASS** | `CAMERA_MODEL=PASS (RVM-ONNX+Bokeh)`; live 35-frame `/dev/video0 -> /dev/video4` capture at `14.5 fps` (15 fps night sensor), zero crashes, clean return to RAW (`8.4 MiB` idle RSS) |

### 4.2 Operator Manual & Subjective Acceptance — **PARTIAL PASS / REMAINING MEDIA ITEMS OPEN**

Operator accepted the full Camera AI suite (`ai kamera` RVM bokeh `"udah ok kamera"`, plus Center-Stage `ai bingkai`, iris-relocation `ai mata`, and `helpme` KAMERA AI `"bisa saya suka"`) and confirmed basic media routing plumbing works, while the remaining audio/sync acceptance gates stay explicitly **OPEN / PENDING**:

| Item | Status | Observed Result / Pending Proof |
| --- | --- | --- |
| **Camera AI blur/bokeh & foreground hands/edges** | **ACCEPTED (Operator PASS)** | Upgraded to `rvm_mobilenetv3_fp32.onnx` + single-channel `guidedFilter` + 6/10 foreground-excluded optical disc bokeh (zero aura); operator confirmed `"udah ok kamera"` |
| **Camera AI `ai bingkai` & `ai mata`** | **ACCEPTED (Operator PASS)** | Rewrote `ai bingkai` (steady `1.22x` `INTER_CUBIC` + `LOCKED`/`GLIDING` hysteresis + `5s` hold) and `ai mata` (stationary-eyelid iris relocation), added `KAMERA AI` to `helpme`; operator confirmed `"bisa saya suka"` |
| **Mic AI / Speaker ANC voice quality (DeepFilterNet3)** | **PENDING (Upgraded, Awaiting Listening Test)** | Replaced RNNoise (which sounded muffled) with full-band 48 kHz DeepFilterNet3 (`extra/deepfilternet-ladspa`); live PipeWire DSP verified PASS, awaiting operator voice/call listening test |
| **Bluetooth A2DP / HFP real hardware** (KZ AZ15) | **PENDING** | Physical AZ15 music A2DP ↔ call HFP transition and codec/audio continuity not yet tested live by operator |
| **Simultaneous real call routing** | **PENDING** | Real concurrent Zoom/Meet/WhatsApp/Telegram call + Spotify playback not yet verified by operator (only synthetic `paplay` verified) |
| **OEM Speaker & Spatial AI A/B quality** | **PENDING (Separate Issue `#433`)** | Requires level-matched, measured A/B evaluation against RAW rather than simply boosting effect intensity |
| **Full `pc ai` / `pc ai off` synchronization** | **PENDING** | End-to-end live physical switch of camera udev rules (`camera-ai.rules` ↔ `camera-default.rules`), broker stop/start, media override reset, and post-reboot/resume verification not yet completed by operator |
