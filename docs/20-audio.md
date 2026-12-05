# Audio Stack

## Baseline (Evidence)
- pipewire (running, socket-activated)
- pipewire-pulse (running, socket-activated) => PulseAudio compatibility layer
- wireplumber (enabled + running) => session manager

Evidence:
- systemctl --user status wireplumber pipewire pipewire-pulse

## Packages present
- pipewire, wireplumber
- pipewire-alsa, pipewire-pulse, pipewire-jack (compat layers)
- alsa-* (ALSA base)
- sof-firmware (SoF firmware)

## About \"pipewire-session-manager\"
Walaupun runtime session manager yang aktif adalah WirePlumber, paket pipewire-session-manager TIDAK boleh dianggap sampah di sistem ini karena menjadi dependency (reverse deps) untuk beberapa paket penting:
- pipewire-alsa, pipewire-jack, pipewire-pulse
- gst-plugin-pipewire
dan turunannya (mpv, obs-studio, ffmpeg, dll)

Evidence:
- pactree -r pipewire-session-manager

Decision:
- KEEP (do not remove) sampai ada bukti resmi/upgrade path yang menghilangkan dependency ini tanpa memutus stack multimedia.

## Smart Rust Media Engine (5 December 2026)
- Resident user daemon `blueprint-media.service` (`blueprint media daemon`) manages on-demand native PipeWire `filter-chain` DSP workers (`blueprint_spatial_ai`, `blueprint_speaker_oem`, `blueprint_mic_ai`, `blueprint_speaker_ai`) using installed `lsp-plugins-lv2`, `librnnoise_ladspa.so`, and pinned KEMAR/OEM IR assets.
- Background `blueprint-easyeffects.service` is stopped/disabled to eliminate idle GUI daemon RAM (~60–90 MiB); `audio gui` remains available for manual EasyEffects inspection.
- Unused PipeWire DSP workers spin down automatically (`0.0 MiB` DSP RAM when idle). Hardware sinks/sources stay default; routing is applied per-stream so music and calls can split cleanly.
- Full architecture and open manual acceptance gates: [docs/79-rust-smart-media-architecture.md](79-rust-smart-media-architecture.md).
