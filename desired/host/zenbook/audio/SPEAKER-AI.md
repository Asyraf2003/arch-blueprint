# Received-audio noise suppression

`ai speaker on/off` is the operator-selected control, distinct from `ai mic`
and `audio on/off`. No arguments after `speaker` report state and usage.
Default OFF, no saved enable preference/autostart/service/package addition.
RNNoise LADSPA from the existing noise-suppression-for-voice package runs on
CPU, not the AMD NPU. It suppresses noise in received audio, not acoustic noise
in the room, echo cancellation, speaker identity separation or lossless music.

The native default output is filtered without changing its saved selection,
physical gain/mute or any microphone state. Applications follow normal native
output selection; explicitly routed alternate devices are not promised the
same processing. A foreground ON command starts one owned event worker and one
on-demand PipeWire client plus native pactl event subscription. The worker only
queries target/graph on relevant output/server/card events; it writes only its
owned filter's target metadata. It does not continuously scan devices or sample
microphones. Changing the native default output retargets the filter. Loss of
the provider/session/default device fails with UNAVAILABLE, removes the owned
DSP and leaves native routing; it does not force a device or silently restart.

## Native chain and preserved OEM behavior

Targetless-filter creation alone did not intercept a stream targeting the
physical speaker in the installed WirePlumber policy. This was caught in the
private graph test before live deployment; merely creating nodes is not proof.
Use an explicit current native target and update it through filter metadata on
native events. A stable OEM smart-filter name plus explicit ordering on both
filters gives: app -> RNNoise -> OEM tuning -> internal speaker. On a different
output, the speaker-specific OEM correction bypasses as before.

Both activation orders and each OFF order are proven in a private native graph.
The old blanket output-filter conflict guard now allows only the exact other
owned processor, validating native client PID/start/session/receipt. Other
smart/EasyEffects output filters remain conflicts, even if renamed similarly;
missing/stale ownership is not an exception. Device-matching, port-specific
bypass and the OEM tuning graph/coefficients/limiter remain unchanged.

Stereo48kHz, VAD threshold0, grace150ms, retroactive grace0 and dry mix0 avoid
adding the optional lookahead/gate that can cut speech. This does not guarantee
voice preservation or remove native/network buffering. Real speech quality,
headset changes, long calls and perceived latency remain operator tests.

## Ownership, lifecycle and recovery

Scripts are canonical bin/ai, bin/audio and bin/pc-health. Existing CLI
materialization owns ai/health; existing audio/reconcile.py owns audio/assets.
No new hidden asset directory, config-management layer or policy replacement.
Install these matching versions together for interoperation. Deployment never
turns on either processor. Existing active audio blocks replacement until OFF;
do not forcibly restart a working filter to deploy code.

Private generated state/logs/config under
XDG_RUNTIME_DIR/arch-blueprint/ai-speaker are not recovery inputs. Owner receipt
binds filter and worker PID/start/argv, boot and PipeWire cookie; the graph must
confirm the filter node's actual client belongs to the recorded process.
The lock serializes commands. Repeated ON keeps the existing owner. OFF stops
only verified processes and removes its receipt after nodes are gone; stale or
foreign processes are not signalled. Child processes use native setpriv parent
death signalling; worker SIGKILL and filter death are covered by native proof.
After interrupted/provider restart, query reports UNAVAILABLE until reviewed
`ai speaker off` cleanup, then explicit ON. Native preferences need no rollback
because the feature never writes a virtual default or physical gain/mute.

For file rollback, first use ai speaker off and audio off if active, review live
drift, restore ai/health from the bounded deployment backup and audio through its
existing hash-guarded module backup, then refresh the full CLI receipt after
canonical/live equality. Keep newer runtime choices, unrelated files and private
received documents. Fresh reconstruction uses existing package manifests/CLI
workflow plus existing OEM audio apply/verify, then operator runtime proof.

Proof: seven speaker ownership/config tests, thirty mic/dispatch regressions,
fourteen OEM tests and six health query-only tests PASS. Private native
PipeWire/WirePlumber (hardware monitors disabled) proves both ON orders,
default-output switch, OFF, filter exit, worker SIGKILL, native link restoration
and unchanged target gain/mute/default. Silent synthetic streams only; no real
mic/call recording or physical output. This is not a noise-quality benchmark.

Operator explicitly deferred listening: installed OFF, not operator-accepted,
not in helpme and not promoted to G in the checklist. No further test setup is
required until the operator is available.

Sources: [WirePlumber smart filters](https://pipewire.pages.freedesktop.org/wireplumber/policies/smart_filters.html),
[RNNoise provider](https://github.com/werman/noise-suppression-for-voice), native
installed filter-utils.lua and the project-owned private native graph proof.
