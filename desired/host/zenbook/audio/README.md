# OEM speaker tuning: audio on/off

One tuning, operator-selected `audio on` / `audio off`, no numbered presets.
No arguments reports actual ACTIVE/BYPASS state and usage. The existing
`pc _session` hook starts this OEM tuning in both `pc ai` and `pc ai off`.
This is baseline speaker processing, separate from AI effects. Manual
`audio off` remains available for explicit bypass/recovery. The target is this unit's internal ALC294/Cirrus speaker path; it is
not the proprietary Dolby Atmos renderer. Existing `vol`, `mic`, Fn keys and
AI microphone are preserved. Physical gain/mute and default output preferences
are never written by the controller.

## Provenance and limits

The source is the exact UM3406GA DAX3 XML saved in
[Asyraf2003/pc](https://github.com/Asyraf2003/pc/tree/main/pc/zenbook-um3406ga):
`DEV_0294_SUBSYS_10431584_PCI_SUBSYS_15841043.xml`, SHA256
`8487b7bfeca9f246924325a60cf82f6d617ed4e696e2e64272a9b9e61f747598`.
Only endpoint `internal_speaker`, operating mode `normal` is present.

[MIT converter](https://github.com/antoinecellerier/speaker-tuning-to-easyeffects/tree/edfe4e0040cc41b2793581be1922fe79036e4f2c)
is pinned at `edfe4e0040cc41b2793581be1922fe79036e4f2c`. Dynamic/Balanced
reproduces the default selected profile/voicing as far as the converter maps it.
Checked-in `graph.json` and `speaker.irs` are the reviewed generated runtime
intent; hashes, source and build versions live in `tuning.json`. Raw vendor
licensing/security XML blobs are not runtime inputs. Fresh reconstruction needs
these committed assets, not the PC clone, converter, SciPy or Windows partition.

The chain includes normalized minimum-phase audio-optimizer + IEQ10% FIR,
speaker PEQ (534Hz −8dB bell, 430Hz +4dB low shelf, 70Hz high pass), 10kHz
high shelf +5dB left only as specified in the XML, speech-presence correction,
six active regulator bands, OEM +3.375dB volmax input gain and final −1dBFS
limiter. Different left/right correction is retained rather than flattened.
There are no invented generic music/movie preset curves.

This is a static port of supported tuning; adaptive IEQ, proprietary multichannel
Atmos rendering, the complete volume-leveler/companion DRC and undocumented
hardware stages are not reproduced. Autogain and experimental virtual-bass or
level-restore extras remain disabled. Maximizing tuning does not mean raising
hardware volume, removing speaker protection or enabling unmapped algorithms.
OFF removes this feature entirely, including static speaker correction; it is
the existing raw Linux path, not a claim about Windows' own “Off” implementation.
No measured power/latency/Windows sound equivalence claim.

To regenerate explicitly in a temporary build directory, read the pinned source
first, provide the exact XML, and install NumPy2.5.4/SciPy1.18.1 into a disposable
venv (the existing host NumPy was reused during this conversion):

```sh
python dolby_to_pipewire.py /path/to/DEV_0294_SUBSYS_10431584_PCI_SUBSYS_15841043.xml \
  --profile dynamic --variant balanced --prefix Zenbook \
  --output-dir /temporary/output \
  --target-sink alsa_output.pci-0000_63_00.6.analog-stereo \
  --no-activate --no-color
```

Do not follow the converter's printed daemon-restart instructions: this feature
loads its own on-demand native filter client. Extract `filter.graph`, replace
its two convolver filenames with `@IRS@`, retain generated FIR and MIT notice,
update hashes, validate plugin controls and repeat native/operator proofs before
promotion. The initial converter's correction design check reported max0.03dB;
that is not an independent Windows-response measurement.

## Routing and lifecycle

The worker checks DMI `Zenbook 14 UM3406GA`, exact analog sink name, codec
`HDA:10ec0294,10431584`, and active port `analog-output-speaker`. The same sink
also serves the headphone jack, so node-name matching alone is insufficient.
A native `pactl subscribe` child follows sink/card/server events. A headphone or
unknown port removes the DSP client; BYPASS reports the reason. Return to the
speaker creates a fresh verified child and native WirePlumber relinks streams.
Missing speaker also waits in BYPASS. Port selection and hardware volume remain
native/user-owned. Event handling is asynchronous; a short route-transition
interval can exist, so real jack-switch behavior needs operator proof.

The pair uses [WirePlumber smart-filter linking](https://pipewire.pages.freedesktop.org/wireplumber/policies/smart_filters.html),
not a replacement default sink. Streams targeting the speaker are intercepted;
BT/HDMI/USB/other sink targets bypass naturally. The virtual filter is not
targetable and has low default priority. Its gain stays at native unity, with
the physical speaker's existing volume control. Avoid selecting the filter
manually in GUI tools. An existing output smart filter/EasyEffects blocks
activation to avoid stacked correction; the AI mic is a source and is unaffected.
The bounded exception is the exact verified owned `ai speaker` denoiser,
explicitly ordered before this tuning. Stable filter name `blueprint_audio`
does not change the per-process random link group. Composition and recovery
contracts: [SPEAKER-AI.md](SPEAKER-AI.md); listening acceptance is still deferred.

`audio off` sends TERM only to a verified worker (UID/PID/starttime/exact argv
and random token). Its Popen children are reaped; parent-death signalling also
ends filter/subscription after abrupt worker death. Node ownership is checked
against the child client PID. Failed/missing providers and changed server core
stop the worker with UNAVAILABLE; no automatic restart, raw mic changes, service
restart or blind kill. The speaker returns to normal native routing when nodes
disappear. A stale receipt can be cleared with OFF, then a fresh ON may recover.

Runtime lock/config/status/log/owner live only under
`$XDG_RUNTIME_DIR/arch-blueprint/audio`. This is generated per-user process state,
not a saved ON preference. No new system service or audio package is required:
existing PipeWire1.6.9/WirePlumber0.5.18/LSP-LV2 1.2.35 provide the runtime.
Calf is already installed but this selected profile's chain only needs LSP.

## Files and reconstruction

```sh
python desired/host/zenbook/audio/reconcile.py apply
python desired/host/zenbook/audio/reconcile.py verify
```

Files-only apply installs `~/bin/audio` and hidden assets under `~/bin/.audio`.
It never starts DSP or changes audio. Existing unowned files, symlinks and drift
are refused; active worker blocks file replacement. Missing runtime providers
are reported on ON. The general CLI materializer alone does not materialize
hidden assets: use this reconciler for reconstruction.

Recovery after reviewing drift:

```sh
audio off
python desired/host/zenbook/audio/reconcile.py rollback BACKUP
```

Recovery is hash-guarded files-only restore/removal; it never copies runtime PIDs
or changes volume/default/mute. After operator speaker A/B acceptance, helpme and the host aggregate include
this files-only slice. Startup ON is owned by the existing PC hook; physical jack observation
can follow without claiming active-call continuity.

## Proof

- `tests/test-audio-oem.py`:12 tests for actual tuning hashes, speaker/headphone
  port decisions, codec ambiguity, no gain/mute/default mutations, output-filter
  conflicts versus mic, process identity, fresh status and file recovery/drift.
- `tests/native-audio-oem.py`:private native PipeWire/WirePlumber, no hardware
  monitors. Synthetic null outputs and simulated port evidence/events exercise
  real CLI/worker/provider and smart-filter linking, bypass/relink, other output,
  gain/mute retention, missing provider, worker-death cleanup and repeated ON.
  Actual hardware jack/BT continuity and audio quality are separate operator proof.
- Initial isolated DSP capture (48kHz float stereo):140544 captured frames from
  two different quiet tone channels followed by near-full-scale synthetic noise;
  finite output, dominant L440/R880Hz preserved, peak0.891250014 (−1dBFS ceiling).
  Alignment608samples/12.67ms includes private client/capture buffering and is
  not standalone DSP or WhatsApp latency. No real microphone/media was captured
  and no signal went to a physical output. Detailed local proof paths belong in
  CURRENT_STATE. Do not claim hours-long stability from this trial.

Operator acceptance requires speaker ON/OFF listening at the same comfortable
volume, own `vol`/mute controls, then jack plug/unplug if available. Helpme is
appended only after accepted results.
