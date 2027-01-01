# Native playback and AI conversation audio

Operator decision, 14 November 2026: use existing PipeWire + EasyEffects providers and examples first; tune further only for an observed deficiency. The actual device is UM3406GA, KZ Zenith with the operator-described CCA cable, and KZ AZ15 Bluetooth earhooks (operator corrected the earlier AZ10 label).

`audio help` is the complete operator manual. `audio on` restores playback tuning, `audio flat` removes it, `audio spatial on/off` selects headphone spatialization, and `audio gui` opens EasyEffects. `ai audio on/off` (alias `ai mic on/off`) controls Mic AI noise suppression inside the existing AI ecosystem; received call audio stays RAW by operator choice (`ai speaker` retired). F9 toggles mic mute and F10 toggles Mic AI. `helpme` explains actual shortcuts only.

## Reused inputs

The existing UM3406GA OEM tuning provenance remains in tuning.json: DAX3 XML SHA256 8487b7bfeca9f246924325a60cf82f6d617ed4e696e2e64272a9b9e61f747598, codec ALC294 1043:1584. The MIT converter is pinned at edfe4e0040cc41b2793581be1922fe79036e4f2c. Its Dynamic/Balanced EasyEffects preset and defaults are reused directly, including disabled autogain and final limiter. The raw private XML is not committed. No custom speaker widening or speculative headphone EQ is added. This is native OEM-derived speaker tuning, not licensed Atmos object decoding or proven Windows parity.

Headphone spatialization reuses the installed MIT KEMAR normal-pinna measurements through libmysofa. scripts/build-audio-spatial.py adapts two standard virtual speaker directions (+/-30 degrees) to EasyEffects true-stereo LL/LR/RL/RR impulse format, retaining measured cross paths and timing. Metadata records source/output hashes. A limiter follows the spatial stage. This is generic HRTF, not personalized KZ Zenith frequency correction. Speaker presets never reach the headphone port; speaker spatialization is not claimed. Unknown outputs start flat; a newly connected headset is registered with audio refresh before native autoload handles subsequent transitions.

The upstream w11 reference separates ASUS capture/receive cancellation from Dolby playback. EasyEffects built-in RNNoise supplies conversation noise reduction. Standard model and VAD OFF are retained; wet65% follows the request to retain a soft background floor. Upstream reports #2572 (chopped speech) and #5154 (a distinct Deep Noise Remover CPU-load issue) informed the decision to avoid extra gates, stacked denoisers and unnecessary heavy models. These reports do not prove a defect on this PC. Native PipeWire WebRTC echo cancellation exists for correlated speaker echo; it is not a substitute for receive-side speech denoising. No personal voice recording or voice calibration was performed.

## Ownership and capture

The native blueprint-easyeffects.service runs the existing application. EasyEffects owns DSP, input/output routing and device/route autoload. The small control.py adapter selects native presets; no custom routing daemon remains. The retired OEM worker was stopped with its existing ownership checks before cutover. The hardware sink/source stay default; physical volume/mute are not rewritten by preset changes. Shared analog speaker/jack routes use native **descriptions**, as required by EasyEffects8.3.2, rather than port identifiers.

Eight saved presets and operator audio-settings.json are linked to canonical source. Impulse assets are installed under the provider's normal data directory. Autoload records containing live endpoint identities and generated neutral fallbacks remain native generated state, recreated from semantic policy. Saved GUI presets are captured by update pc; unsaved GUI edits must first be saved using the application's preset workflow. Private app profiles and authentication are excluded.

## Evidence

- Native isolated EasyEffects8.3.2, PipeWire and WirePlumber proof loads the four-channel HRTF, reads back RNNoise settings and verifies real app -> EasyEffects -> synthetic sink links. No physical device or personal audio is opened.
- Native production ai audio on/status/off/status passed. F9 twice remained muted, F10 twice remained unmuted, and physical capture gain was unchanged.
- Unit fixtures cover OEM hashes, headphone separation, true-stereo asset hash, route-description autoload, foreign link rejection, bounded transitions, help without providers and preservation of background signal.
- Real KZ AZ15 codec negotiation, jack insertion/BT continuity, subjective audio benefit and fresh-PC reconstruction remain separate operator/hardware proofs.

Sources: https://github.com/Asyraf2003/w11/blob/main/docs/05-dolby-audio.md ; https://github.com/antoinecellerier/speaker-tuning-to-easyeffects ; https://wwmm.github.io/easyeffects/ ; https://github.com/wwmm/easyeffects/issues/2572 ; https://github.com/wwmm/easyeffects/issues/5154 ; https://docs.pipewire.org/page_module_echo_cancel.html
