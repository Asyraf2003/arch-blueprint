# Rust Smart Media Architecture (Camera + Mic + Audio)

Status: **DEPLOYED RUNTIME (Technical Verification PASS · Operator Manual Acceptance OPEN)**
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
   │                  + lazy dlopen(libbp_camera_ml.so: TFLite blur, YuNet framing, MediaPipe eye)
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
2. **Voice / Video Call** (`media.role` = `Phone`/`Communication`, `Zoom`, `Discord`, `Teams`, `Telegram` call, or `Brave`/`Chromium` with WebRTC stream, active mic capture, or active meeting window title via X11 `_NET_CLIENT_LIST`) → playback routed **directly to physical hardware (`RAW`)** and capture routed to **`blueprint_mic_ai`** (80 Hz HPF → pre-gain → RNNoise `natural` → 3 kHz presence → LSP limiter). Received-voice ANC (`blueprint_speaker_ai`) remains **manual only** (`ai speaker on` / `Copilot + A`).
3. **Simultaneous Split Routing**: When Spotify and a Call run at the same time, `blueprint-media` moves each `sink-input` independently — Spotify stays on Spatial/OEM while the Call stream goes directly to hardware RAW. If streams inside the same browser collide ambiguously during an active call, **RAW wins**.
4. **Studio / Raw Apps**: `OBS Studio`, `gnome-sound-recorder`, and plain `Telegram` media default to **RAW** unless explicitly overridden via Copilot shortcut or CLI.
5. **Idle RAM Reclamation**: Unused `pipewire -c` filter-chain workers terminate automatically after 15 s (output DSP) or 10 s (Mic AI), dropping DSP RAM back to **`0.0 MiB`** while keeping `blueprint-media.service` resident at ~`4.7 MiB` RSS.
6. **Session-Scoped Overrides**: Manual overrides (`audio flat|on|spatial|speaker`, `ai mic|speaker|audio`, `Copilot + A`) win over automatic policy and auto-expire once the observed active call/media session ends (or immediately on `media auto` / `audio auto`; use `--lock` to pin).

---

## 3. Camera AI Broker Architecture (`crates/adapters/src/native/camera.rs`)

- **Default RAW Policy**: Starts with `blur = false`, `framing = false`, `eye = false`. AI effects activate only on explicit manual toggle (`Copilot + C`, `ai kamera on`, `ai bingkai on`, `ai mata on`).
- **Zero-ML-RAM when RAW or IDLE**: Uses pure-Rust BT.601 `bgr24_to_i420_pure` so `libbp_camera_ml.so` / OpenCV5 / TFLite / MediaPipe are never loaded while RAW or idle (idle RSS ~`8.4 MiB`). Active ML kernels unload automatically after 10 s idle.
- **Fault Recovery**: Transient `ffmpeg` capture dropouts (e.g., sleep/resume) recover in-place (up to 5 retries) without deleting `/dev/video4`. On cold restart, `V4l2Output::open` safely adopts an orphaned virtual `"Camera AI"` loopback node under `run.lock` if `v4l2loopback-ctl delete` reports `Device or resource busy`.
- **IR Isolation**: Physical RGB (`/dev/video0`, `3277:0055`) remains isolated to private group `blueprint-camera` in `pc ai` mode; IR (`/dev/video2`, root `0600` for Howdy Face ID) is never accessed as a fallback.

---

## 4. Verification & Manual Acceptance Status (Honest Separation)

### 4.1 Automated & Technical Runtime Verification — **PASS**

| Check | Result | Evidence |
| --- | --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | 0 warnings across all 5 crates |
| `cargo test --workspace` | **PASS** | 23/23 tests (`0.17s`), covering device classifier, split routing, override expiry, 5 PipeWire graph builders, `bgr24_to_i420_pure`, and camera ML kernel probe |
| Release binary & linkage | **PASS** | `3.2 MiB`, 0 external Cargo crates, `ldd` linked solely to `libc`, `libm`, `libgcc_s` |
| Cutover & unit activation | **PASS** | `CUTOVER_VERIFY=PASS (64/64 links -> Rust blueprint)`; `blueprint-media.service` active (`4.7 MiB` RSS); `blueprint-easyeffects.service` stopped/disabled |
| `media test-dsp` | **PASS** | PipeWire base, KEMAR/OEM SHA-256 hashes, `librnnoise_ladspa.so`, `lsp-plugins.lv2`, 5/5 filter-chain graphs valid |
| Live PipeWire 1.6.12 filter-chain smoke | **PASS** | All 4 graphs (`blueprint_spatial_ai`, `blueprint_speaker_oem`, `blueprint_mic_ai`, `blueprint_speaker_ai`) booted cleanly with 0 error log lines |
| Synthetic split routing + idle RAM reclaim | **PASS** | Simultaneous `paplay` (`Spotify -> SPATIAL_AI`, `Telegram Desktop [Phone] -> RAW`) verified; after 16 s idle, scoped override expired and DSP RAM dropped to `0.0 MiB` |
| Camera AI live broker recovery | **PASS** | Recovered orphaned `/dev/video4` → `READY (IDLE) | mode=RAW | RAM=8.4 MiB`; `ai kamera on/off` & `CAMERA_MODEL=PASS` verified |

### 4.2 Operator Manual & Subjective Acceptance — **OPEN / PENDING (NOT PASSED)**

Operator confirmed basic routing/system plumbing works, but final quality acceptance is **NOT PASSED** and remains explicitly open for the following items:

| Item | Status | Observed Gap / Pending Proof |
| --- | --- | --- |
| **Bluetooth A2DP / HFP real hardware** (KZ AZ15) | **PENDING** | Physical AZ15 music A2DP ↔ call HFP transition and codec/audio continuity not yet tested live by operator |
| **Simultaneous real call routing** | **PENDING** | Real concurrent Zoom/Meet/WhatsApp/Telegram call + Spotify playback not yet verified by operator (only synthetic `paplay` verified) |
| **Mic AI / ANC voice quality** | **NOT PASSED (Deficiency Observed)** | Operator reports RNNoise suppression attenuates broadly so human voice sounds slightly muffled while background noise leaks faintly; RNNoise's 22-band Bark attenuation cannot semantically separate road/water noise like full-band neural speech enhancement (e.g. DeepFilterNet) |
| **Camera AI segmentation & features** | **OPEN / PARTIAL** | Operator reports blur looks good, but foreground segmentation (`selfie_segmenter_landscape.tflite` 256×144) focuses mainly on head/shoulders and can blur hands/gestures compared to Windows 11 Studio Effects; `ai bingkai` (framing) and `ai mata` (eye-contact) subjective tests also remain pending |
| **OEM Speaker & Spatial AI A/B quality** | **PENDING (Separate Issue)** | Requires level-matched, measured A/B evaluation against RAW rather than simply boosting effect intensity |
| **Full `pc ai` / `pc ai off` synchronization** | **PENDING** | End-to-end live physical switch of camera udev rules (`camera-ai.rules` ↔ `camera-default.rules`), broker stop/start, media override reset, and post-reboot/resume verification not yet completed by operator |
