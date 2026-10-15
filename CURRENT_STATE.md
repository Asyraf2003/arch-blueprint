# CURRENT_STATE — Personal Arch v2

Updated: 2026-10-15
Phase: FIRST FRESH RECONSTRUCTION / OPERATOR-TESTED FEATURE ITERATIONS
Status: BT VOICE QUALITY FAILED / A-B OFF-ON AND ECHO DIRECTION PENDING / CAMERA CALL SYNC ACCEPTED / PORTRAIT MOTION STILL OPEN

This file is the single current operational handoff.
Stable goal/method live in `PROJECT_DOCTRINE.md` and `AGENTS.md`.
Historical evidence/docs do not override this checkpoint.

## GOAL

Prove that a fresh Arch installation can be rebuilt into the accepted Personal Arch v2 workstation from:
- canonical repository intent;
- explicitly classified provider/generated state;
- explicitly classified private recovery inputs;

without depending on undocumented state or chat history.

## CURRENT FACT

Current operator-directed slice (2026-10-15):
- LATEST OPERATOR REPORT20:17–20:21: explicitly BT headset AZ15 in WhatsApp call. Remote listener confirms audio/video synchronized and background blur present. Scope is SYNC PASS, not final portrait/motion/FPS acceptance. Voice intermittently muffled/chopped/unintelligible, background conversation still passes, echo/repetition reported. Mic quality therefore FAILED despite native routing/CI PASS; no helpme acceptance or next feature. Asked same-headset/same-call `ai mic off`20–30s then ON, compare chopping/echo; separately asked who hears whose echoed voice. These are the required discriminators before choosing gate/DSP/transport/AEC fix, not another policy permission gate.
- Read-only live failure probe: Brave input→Mic AI→public AZ15, HFP/mSBC16k mono transport, AI virtual/raw unity and unmuted, no accidental raw bypass proven. Snapshot `operator-bt-voice-failure-graph.json` in follow deployment. Journal transport errors20:15:11/20:16:11/20:16:26 may reflect preceding profile/hotplug tests; do not label them cause of later voice failure. No kernel BT entries/recent user journal entries at20:22:40. Short pw-top startup snapshots show BT ERR1/capture ERR2, AI630.9us per256/48k cycle (B/Q~0.12); not sustained xrun rate/CPU-starvation proof. Do not raise global gate/restart devices during active call or install echo processing before A/B/echo source is known.
- LATEST HEADSET POLICY/IMPLEMENTATION: operator selected headset mic through AI on app demand, music when capture ends, native laptop fallback on disconnect. Canonical/live `ai mic on/off` now uses installed WirePlumber smart filter target `{ media.class = "Audio/Source", bluez5.loopback = true }`, targetable public Mic AI, passive capture. Native best-target fallback applies without a BT headset; no package/service/extra process or manual BT-profile controller. Input mono/stereo validated from props or EnumFormat. Actual linked input is shown by `ai mic`; legacy pinned receipts retain their recovery path.
- Plain untargeted probe was rejected: best-target selected temporary `Audio/Source/Internal` HFP node, making profile alternate. It was never applied to public CLI. Native smart public target resolved it: private8s capture remained linked to public AZ15 source, HFP/mSBC stable, release returned A2DP/aptX. All probe defaults/filter/gains/mutes restored; audio discarded, no audio files. Probe evidence `/home/asyraf/.local/state/arch-blueprint/ai-mic-native-follow-probe.8n88b9nq`; earlier failed-probe recovery confirmed return to A2DP.
- Follow deployment `/home/asyraf/.local/state/arch-blueprint/ai-mic-follow-deploy.pf40rorx` contains previous controller/config, source/owner before metadata, guarded deploy script and native proofs. Public migration occurred with no app captures and previous AI unity/unmuted, PID380971→402226, preserved all raw/virtual gains/mutes/default and idle A2DP. Helper SHA c8a6c2f7010dc74ba935a84e6e4e464d0e13bd0d422d5355050e9f9e363c5196. Recovery: close app captures, guard controller/hash/source/core identities, OFF current owner; restore old controller and recreate pinned filter only on an available physical input, carrying native undo preference, never copying old PID/owner JSON as live state. Changed physical origin is not blindly restored.
- Native follow proof: real six-second stereo48k capture from public mono AZ15 through RNNoise delivered1835008bytes (discarded), stable mSBC. Repeated ON same PID; existing mic37/mute/unmute PASS, OFF routes open capture to physical with mute retained, fresh ON moves it back still muted, explicit unmute/100 restores tested initial state. Raw gains/mutes unchanged, capture close→A2DP. At this stage PID403254.29 mic fixtures PASS including mono EnumFormat, hotplug/recovery, changed origin and server/serial guards; no claim improved subjective café noise yet.
- Operator disconnected BT: native links auto-fell back to analog laptop while keeping Mic AI default/PID403254 (`native-unplug-proof.json`). Later live evidence found BT reconnected: same PID linked to recreated public source serial2214 (old1332), idle A2DP; this is actual reconnect proof (`native-reconnect-proof.json`), no repeat toggle needed. Explicit OFF/ON after replaced origin PASS with all input/AI gain/mute preserved; final PID420578, AUTO/BT/idle A2DP. A previous attempted disconnected capture/OFF/ON command has no completed artifact and is NOT proof. Latest CLI canonical/live/receipt MATCH sha256:2915a4578d5137dbed72c3c315bf78c49386b1e8570803b6981d6e867bc3d019. No helpme change before subjective acceptance.
- Scope/limits: single AZ15 proven, multiple simultaneous BT headsets not selected/tested; wired output detected but exposed generic analog port cannot identify mic capsule. Opening an explicitly selected raw device may bypass default routing; test Default/Mic AI. Native policy controls profile change only during capture. Real disconnect was idle, not an in-flight call continuity proof; reconnect/mono profile routing and OFF recovery are proven separately. Windows official Classic Audio docs confirm HFP on input/communications and A2DP otherwise; LE stereo+mic requires compatible hardware/driver, not proven on AZ15. This guides behavior, not a claim ASUS DSP was ported.
- Final follow publication:3b866aa committed/pushed, PR #47 description and Issue #40 updated. All checks PASS: routing-recovery, ownership-and-recovery(run38733389040), contracts, GitGuardian. Candidate source/live SHA c8a6c2... and CLI receipt2915a457... match. Async A/B/return-music/camera-sync operator question pending; existing helpme unchanged. An isolated Chromium audio-default test was deliberately skipped before launch because operator Brave had begun capture. Read-only actual graph instead proves Brave input→Mic AI→public AZ15, HFP/mSBC active (`operator-live-capture-routing.json` in follow snapshot); no extra stream/browser or audio file. This proves real Brave routing, not voice quality/default-selection settings or WhatsApp DSP cause. Don't ask operator to close a call just to repeat routing proof.
- LATEST CHECKPOINT: operator supplied both motion videos; no further raw-video request needed. OFF is `2026-10-15 16-21-57.mp4` (useful camera scene after~8s); ON is `2026-10-15 16-22-34.mp4`. Offline479 same-input samples show pinned MediaPipe Selfie Segmenter landscape median inference4.65ms versus PPHumanSeg15.68ms. This measures inference only, not capture-to-call latency or annotated accuracy. Some window/clothing false positives improve visually; aggregate foreground fraction is not quality proof and the candidate still has errors.
- Explicit new regression: mic in WhatsApp/Brave café call still carries dishes/background speech and own voice sounds muffled; OBS mic is good. Live graph confirms Brave uses Mic AI. Additional browser/call DSP is a hypothesis, not established cause. Do not globally raise VAD threshold and sacrifice the accepted OBS voice. RNNoise cannot identify the operator among other speakers.
- Mic bounded tune deployed without restarting filter/Brave: threshold stays50%, grace500→150ms, retroactive lookahead100→0ms, DryMix0. Native readback, same filter PID, routes/default, source gains/mutes PASS. Backup `/home/asyraf/.local/state/arch-blueprint/ai-mic-tune-deploy.wx83q6v8`. This removes the configured100ms lookahead, not measured end-to-end100ms improvement. Operator WhatsApp/OBS retest pending;21 mic regression tests PASS. Existing helpme preserved.
- Camera candidate canonical/live: pinned Apache-2.0 Google Selfie Segmenter landscape TFLite250177bytes/SHA490e9ea734313e0de10fa0cd9e3c6133e36ea4db2b7a49bde9ef019f72796b8e, existing OpenCV CLASSIC/CPU loader, no new package/service/NPU. Reader drains physical pipeline into one latest complete-frame slot; slow inference discards old frames. AI ON never sends raw while preparing a mask. The separate A/V lag report justifies testing queue handling; the earlier pan classification defect alone did not prove queue lag.120 actual FullHD OFF-video samples: full inference+portrait+output-colorspace median25.0ms/p9528.0ms/max32.5ms, excluding capture/decode/write/network/display.
- Idle reload completed after descriptor/owner/identity gate; mode ON preserved, worker272765→383016, READY/IDLE. New helper SHAa4a53239933911d91771fcfbe47df9dd1437ce3102136e0d49b0032a756e6f73. Native model/ownership/IR-root verify PASS. Backup `/home/asyraf/.local/state/arch-blueprint/camera-low-latency-deploy.6xbrmsgp` contains old helper/model/metadata/license and guarded one-time deploy script/native-deploy-proof.json. Old live PPHumanSeg removed only after new proof; previous bytes retained in backup and Git af809b5.32 broker +10 ownership +21 mic tests PASS. Offline evidence is private under `/home/asyraf/.local/state/arch-blueprint/camera-motion-analysis.mxl5md0b`; no user media in Git. Earlier camera/current-equality statements below are historical.
- Latest native FullHD pipeline PASS: ON1800reader frames in60.12s, queue median0.9ms/p951.6ms, CPU-processing+colorspace+write median19.6ms/p9521.6ms; no queued frame drops needed during this unloaded trial. Warm RSS239408KiB→213392KiB, no sustained growth observed over this minute. OFF90frames/3.01s and ON90frames/3.01s PASS; same worker, final ON/IDLE, physical openers none. Metadata/log only in snapshot `native-stream-proof.json`, no media saved. Queue timestamps begin after pipe decode, not exposure; neither call A/V latency nor hours-long stability is proven. Canonical/live/receipt MATCH sha256:beb5bd36d4df008d3aa369cbbb74c981845feee891d2a81544a6918099475d80, autostart/helpme unchanged.
- Timestamp discriminator then found a separate concrete startup defect: ffprobe read15 repeated black timestamps103.2s old before live frames. Installed loopback0.15.4 source confirms sustain_framerate duplicates last buffer without updating its timestamp; set-caps had enabled it. Bounded fix disables/readbacks sustain on the owned output FD and refreshes precomputed black every existing100ms idle tick, without physical capture. Idle hash/descriptor-gated reload preserved ON, worker383016→387199. Native180packets/6.51s: zero nonincreasing PTS, first timestamp fresh (~12ms after probe launch), normal median gap33.1ms; max525.3ms is initial physical-camera startup. This fixes the observed stale-timestamp defect, not proof it caused WhatsApp lag. Latest helper SHA8baef07ea656b6748ac852d4269d2477c375ab8d65fe37ebde0095cd1342d592; latest CLI canonical/live/receipt d30345f49b51b6a1ff0cbb144fa550d2b16f779b80f3676b43a285a15ebcff3f. Timestamp backup `/home/asyraf/.local/state/arch-blueprint/camera-timestamps-deploy.flcfkhd8` has previous a4a532... helper/deploy/proof. The one-minute memory/CPU trial above predates this timestamp-only refinement; the180packet run verifies latest version. No camera acceptance yet.
- Wired headset metadata is in mic tuning snapshot `wired-headset-probe.json`: Headphones active, same analog stereo node/port; ALSA exposes Capture/Mic Boost only, no separate selection control. No mixer changes. Original377d9b4 camera/mic-buffer code pushed and all CI PASS; follow-headset change above is a new iteration requiring its own commit/CI. PR #47 remains draft/stacked on #45; Issue #40/#46 active; no merge.
- latest operator decision: use existing Fn/Fx and rc.xml functions directly; document the shortcut and purpose in upper helpme sections, without adding redundant wrapper scripts. Existing GREEN CLI vol/mic/light remain unchanged. Candidate kbd was withdrawn from canonical/live after equality proof; Issue #29 and PR #30 are closed, not merged;
- operator confirms F1 mute, F2/F3 volume and F4 keyboard backlight already work. Those shortcuts are now documented in INPUT / MEDIA helpme; native firmware, bindings and OSD watcher were preserved;
- proceed through the checklist continuously. Audio/Dolby was an example, not a priority decision. Ask CLI/UX questions only for real new functions and continue independent work while waiting; preserve a handoff when session capacity becomes low;
- operator declined additional bat full24/timer semantics: keep existing profile/percentage/dot syntax. Defaults are 100%, balanced, display-off 3 minutes and suspend 30 minutes. Implemented in existing bat with generated boot-ID receipt and short flock, initialized on first bat/existing idle-daemon after a new boot. Same-boot invocations/startx retain manual choices; no new public CLI/service/daemon;
- bat tests: 10/10 isolated PASS for legacy syntax/aliases, same-boot persistence, changed boot ID, concurrent initialization, unavailable interfaces and failure recovery. Live apply read back 100%/balanced/3/30 and X11 DPMS Off=180 enabled. Operator reported successful status/manual-setting tests; helpme appended after confirmation. Real next-boot observation remains pending; don't count fixture boot change as real reboot proof;
- bat recovery snapshot is `/home/asyraf/.local/state/arch-blueprint/bat-deploy.9VpRdiC1` (bat, power-idle.conf, charge-limit, profile, helpme). Generated boot receipt is `${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/bat/initialized-boot`; it does not belong in Git. Review any later manual changes before restoring the snapshot;
- operator selected numeric-only EPP presets: epp 1=power, 2=balance_performance, 3=performance; no on/off/status. No args shows current/all policy values plus usage. Canonical/live ~/bin/epp now implemented; 11 isolated tests PASS including preflight, partial-write/readback failure and honest recovery failure;
- EPP live proof: 1→2→3→2 read back correctly across all 12 policies; scaling_driver/governor and platform_profile unchanged, final balance_performance. Runtime-only native preference; no saved preset, autostart, service or package. Reboot/resume preference persistence not claimed. Competing power managers power-profiles-daemon/tlp/tuned/auto-cpufreq inactive at apply;
- EPP backup `/home/asyraf/.local/state/arch-blueprint/epp-deploy.9hs4j41r` contains all native before values and live proof; live command previously absent. Host runtime recovery epp 2 matches snapshot; deployment rollback requires revision/file identity review and receipt refresh, not blind removal. Operator answered “bisa” to A/B/C test; EPP runtime accepted. CPU EPP appended at bottom of helpme with previous output preserved as exact prefix; backup /home/asyraf/.local/state/arch-blueprint/helpme-epp.mne6jrmn. Issue #34 / PR #35 (ready for review, not merged) tracks this slice; implementation commit c915670 was pushed on feat/zenbook-epp based on PR #33;
- bat pushed as 21a346d, draft PR #33 based on shortcut-docs PR #31; runtime accepted but real reboot proof remains pending;
- EPP PR #35 GitHub checks PASS: native-controls, contracts and GitGuardian. Operator acceptance is recorded; no automatic merge.
- EPP/helpme final batch equality: canonical/live/receipt sha256:bcf37a73d1a5002080e34a2b6f560e846a94a5947b459dc564a687a5f85e584c;
- next independent checklist gaps: Sleep Assistant kernel state freeze/mem/disk and mem_sleep only s2idle; no active swapon entries, resume=0:0. Hibernation storage/resume prerequisite not ready; no swap/boot changes authorized by this observation. Need actual drain/use-case before that high-risk branch;
- Night Light operator policy: AUTO warm 19:00–05:00, normal from05:00 local time. Implemented ~/bin/malam on (4500K manual), off (native restore/stop), auto (continuous native clock). Startx calls malam auto; manual on/off lasts until another command or a new X session. No saved manual preference/timer/systemd service;
- native provider redshift1.12-15 installed and added to canonical native manifest. Generated config/PID receipt/log/lock live only under XDG_RUNTIME_DIR/arch-blueprint/malam-*; exact local X-server identity and PID/starttime/command are checked. Missing/conflicting provider or crashed ownership reports UNAVAILABLE; recovery after lost process is a new X session rather than blind reset;
- Night Light proof:13 tests PASS including real Redshift dummy clock at04/05/18/19/23 without touching host time/display. Live warm changes full LUT; on/off and auto/off restore every CRTC LUT hash exactly; repeated auto retains same PID. Operator answered “berhasil” on A/B/C, then NIGHT LIGHT / EYE CARE appended at bottom of helpme with old output preserved as exact prefix;
- Night Light snapshot /home/asyraf/.local/state/arch-blueprint/malam-deploy.nnmwpx0q contains pre-change autostart/helpme, CLI previously absent, LUT/native proof and deployed file hashes. Review hashes/drift before recovery. Script/config/autostart/package intent is canonical; runtime generation is not Git state. Issue #36 / PR #37 tracks this slice (implementation124bc0d pushed). First Ubuntu CI run failed opening the dummy test config under /tmp (fopen Permission denied); native Arch/operator proof remains accepted. Upstream v1.12 permits exactly ~/.config/redshift.conf, not an arbitrary subtree; fixture now exclusively creates that exact path (preserves/skips any existing operator config). CI rerun after2ec2197 PASS: native-clock-lifecycle, contracts and GitGuardian; no runner security profile was weakened; next-startx, real wall-clock transitions and suspend/resume observations still pending;
- final Night Light/helpme CLI canonical/live/receipt match sha256:629d484c1099f6057a63c21f9c07630883b3d4d7ccbf54039375b287466b3dff;
- operator described existing NumberPad corner UX: right hold~1s ON, left taps alternate normal/max brightness, right tap OFF. Those controls are now documented in upper INPUT / MEDIA helpme, canonical/live equal, all other text unchanged. No NumberPad driver/UX/service changes and no pad wrapper; Issue #38. Backup /home/asyraf/.local/state/arch-blueprint/helpme-numberpad.ft1kagh6. Touchpad pointer disable remains unselected, not a reason to alter NumberPad;
- AI mic Issue #40 / PR #41: ~/bin/ai on/off controller implemented; ON sets Mic AI default and moves captures from the physical mic, OFF restores previous configured/automatic default and routes. No new package/service/autostart; RNNoise CPU, not NPU. Existing mic CLI remains unchanged and controls the current default source;
- AI mic15 fixture tests PASS. Native library load/default ON→OFF/idempotence PASS; temporary pw-record capture discarded to null verified PHYSICAL→AI→PHYSICAL. Existing mic37/mute/unmute and initial-muted path PASS. Physical gain (27% at baseline) and other media defaults unchanged; repeated ON retains manual virtual volume/PID. Virtual source starts unity at each fresh activation;
- AI mic first native attempt failed because absolute plugin stem was invalid for LADSPA name search; rollback of default/gain/mute and no leftover node were verified. Fixed to basename from installed upstream template; native error verbosity and exit-code reporting added. Native proofs above are after fix;
- AI mic backup /home/asyraf/.local/state/arch-blueprint/ai-mic-deploy.fcta0unt. Persistent undo receipt is ${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/ai-mic/owner.json because native default choice is remembered across boots. Runtime config/log/lock remain in XDG_RUNTIME_DIR. Receipt is generated, not canonical or enabled preference. Boot/core cookie/PID/starttime guard stale identities; interrupted setup is not ON. Recovery after lost mute state uses explicit muted default and says mic unmute. Actual reboot/core-restart proof not yet performed;
- AI mic/helpme accepted canonical/live/receipt sha256:3b57f034ffe169d1765561f3807388b3deb76ad6877244f8a4e0443d27aace86. Operator replied “ai nya berhasil” after the OBS A/B question; runtime noise/return-to-raw workflow accepted. AI MICROPHONE appended at bottom of helpme with old output preserved as exact prefix; backup /home/asyraf/.local/state/arch-blueprint/helpme-ai-mic.bazd5yv6. Numeric latency/actual reboot/core restart remain unmeasured. Last deliberate test state was AI OFF, hardware/default/mute restored; subsequent operator choices are runtime state, do not normalize them;
- operator progress answer: parity approximately30% before Night Light (18 G-labelled rows /61 relevant, some G scope partial); reconstruction preparation approximately75% is engineering estimate, not final clone-to-ready proof. Checklist now notes accepted warm-color rows separately; no claim unsupported OEM runtime is ported;
- comprehensive Windows/MyASUS → Arch capability checklist is `docs/32-zenbook-feature-checklist.md`, tracked in Issue #27;
- operator authorized implementation per feature, canonical scripts/reconstruction, commit/push + Issue/PR; while waiting for behavioral reports, independent analysis may continue. Failed feature proof returns focus to that feature. No automatic merge;
- wallpaper policy: `wp on/off` only (no status or second preset); user CLI in `~/bin/wp`, media moved from `/home/asyraf/download/wp6899583-dark-mountain-wallpapers.jpg` to `~/bin/.wp/mountain.jpg`, full image without cropping and black remainder;
- operator reported wallpaper successful and requested helpme plus automatic ON at startx. Runtime on/off is accepted GREEN; the new auto-on hook is materialized but its next-startx visual observation has not been separately reported;
- Openbox now runs `"$HOME/bin/wp" on &` each session. No mode is saved/read anymore; off applies only to the current session. No wallpaper daemon, package addition or DPMS change. WALLPAPER was appended at the bottom of helpme after confirmation, with old output proven unchanged;
- wallpaper recovery artifact: `/home/asyraf/.local/state/arch-blueprint/wp/deploy/backup.M8YBUXr5`; use wallpaper reconciler rollback. The source JPEG was moved only after canonical/live hash equality, SHA256 `3522f064cab97ff06c97a5e9d9ca09000fe16b990da53dee669993d5e934b4ad`;
- the pre-existing local screenshot fix from canonical commit f69179c was retained unchanged in this branch after proving it equals live ~/bin/ss. Remote main lacked this already-working change; it was the sole unrelated batch mismatch. No screenshot behavior was reimplemented;
- helpme-before-shortcuts backup is `/home/asyraf/.local/state/arch-blueprint/helpme-shortcuts.laI6EW64/helpme`; latest bat/helpme canonical/live/receipt equality was refreshed after deployment;
- CLI regression suite: 19/21 PASS, two Bash integration failures in unchanged baseline (`test_essential_shell_integrations`: hardcoded `/home/asyraf/.local/bin`; `test_optional_providers_may_be_absent`: unconditional optional-provider calls). Audio/brightness tests PASS. Do not claim suite GREEN or change unrelated shell scope;
- read-only mapping additionally found native UMA carveout options 512 MB/1/2/4/6 GB, current index 0 with 512 MiB VRAM. No write; changes require next boot and separate recovery/proof;
- historical idle snapshots 3/10 and 10/30 below predate the selected 100%/balanced/3/30 boot policy. Operator may change values during a boot; those changes are expected and must not be normalized away;
- full-access execution now reaches X11 and PipeWire. Read-only proof: eDP-1 primary 1920x1200 at 60.00Hz; DPMS enabled Off=600; PipeWire 1.6.9 default hardware sink 57/source 58 and no filters. Runtime node IDs are generated, not portable constants. Prior namespace-access limitation below is historical;

A genuinely fresh Arch target is now running on the UM3406GA and the first clean reconstruction is in progress.

Decision-bearing proof already established on this fresh target:
- fresh Arch boots and reaches TTY -> `startx` -> Openbox;
- canonical native/AUR package intent has been installed;
- touchpad tap-to-click is persistent through the canonical Xorg rule;
- accepted touchpad acceleration is `libinput AccelSpeed=0.7`;
- integrated ASUS NumberPad hardware/protocol/service/custom UX is GREEN;
- `desired/host/zenbook/input/reconcile.sh apply` returns `ZENBOOK_INPUT_APPLY=PASS`;
- TPM2-backed SSH passphrase storage + `ssh-agent.socket` autoload is GREEN;
- canonical SSH replay returns `SSH_TPM_CREDENTIAL=REUSED`, `SSH_AGENT_SOCKET=PASS`, `SSH_TPM_CREDENTIAL=PASS`, and `SSH_KEY_AUTOLOAD=PASS`;
- the TPM/SSH replay bug caused by probing a root-only credential directory as the operator was fixed in canonical `main`;
- final reboot/login -> `startx` proof returned `NUMPAD_RUNTIME_SERVICE=PASS`, `ZENBOOK_INPUT_RECONCILE=PASS`, SSH TPM/agent PASS markers, and `ZENBOOK_HOST_VERIFY=PASS`;
- UM3406GA input and TPM-backed SSH autoload are therefore CLOSED;
- fresh-runtime audio is GREEN: PipeWire/WirePlumber speaker playback and microphone record/playback were behaviorally proven on the fresh target; Linux exposes ALC294 plus the CSC3551/CS35L41 speaker-amplifier path with Cirrus firmware loaded;
- kernel/UKI mismatch encountered after a package update was resolved through the canonical mkinitcpio UKI lifecycle: rebuilt `/boot/EFI/Linux/arch-linux.efi`, proved both UKI `.uname` and embedded kernel payload as `7.2.9-arch1-1`, then a full power-off/cold boot returned `uname -r = 7.2.9-arch1-1`;
- fresh maintenance proof is GREEN: post-boot `update pc` completed package update, `ZENBOOK_INPUT_APPLY=PASS`, `NUMPAD_RUNTIME_SERVICE=PASS`, `ZENBOOK_INPUT_RECONCILE=PASS`, canonical drift NONE, repo CLEAN, and final `UPDATE_PC=PASS`.


Canonical package intent:
- current native manifest:129 entries (128 on the parent branch + redshift for Night Light; older127-count prose was stale);
- 7 AUR packages.

Initial baseline exclusions:
- Steam;
- Waydroid/Android desktop workflow.

Private recovery:
- Bitwarden Secure Notes are the approved initial recovery owner;
- exact root rclone config, user rclone config, and SSH private key are stored there under their file names;
- operator account password is set/regenerated interactively;
- Howdy biometric state is re-enrolled;
- Wi-Fi and provider sessions are re-entered/re-authenticated.

Local database contents:
- MariaDB/PostgreSQL workstation data is seed/dev state;
- regenerate through application migrations/seeds;
- authoritative production data remains owned by deployed environments.

Local web administration checkpoint (2026-10-12):
- live manual recovery established MariaDB 13.0.2, PHP-FPM, Nginx and phpMyAdmin operational, with `/phpmyadmin/` returning HTTP 200 and HTML rather than PHP source;
- MariaDB was verified listening exclusively on `127.0.0.1:3306` after a config drop-in and restart; Nginx was verified exclusively on `127.0.0.1:80` after restart (reload alone retained the wildcard listener);
- `root@localhost` successfully authenticated over TCP with no password, by explicit operator preference for local development; `AllowNoPassword=true` was applied to phpMyAdmin cookie configuration and the operator confirmed access;
- the initial Zenbook-specific web/database reconciler passed 8 regression tests and live proof. Cross-PC reuse is now explicit: canonical code under `desired/portable/dev-db/`, compatible wrapper under `desired/host/zenbook/dev-db/`, bootstrap `scripts/setup-local-dev-db.sh`, and portable contract `docs/26-portable-local-dev-db.md`;
- **LIVE PROOF 2026-10-12:** operator pulled main through commit `7ee410a`, ran `test_local_dev_db_web.py` (8/8 PASS), then ran `sudo python3 desired/host/zenbook/dev-db/reconcile.py apply`; output included `UPDATED=/etc/nginx/arch-blueprint-phpmyadmin.conf`, `BACKUP=/etc/nginx/nginx.conf.bak-blueprint-20261012172655`, `UPDATED=/etc/nginx/nginx.conf`, and `LOCAL_DEV_DB_WEB=PASS`. The `apply` command itself invokes its runtime `verify`, which checks both localhost listeners, TCP passwordless root, HTML response and rejection of direct sensitive config access. The canonical replay has therefore passed first live apply/runtime verification. Browser login after the managed routing replacement has not yet been separately rechecked; do not imply that extra proof exists.

Openbox gesture checkpoint (2026-10-08):
- accepted live X11 behavior: natural two-finger scrolling and Touchégg three-finger DOWN show desktop, UP restore windows, LEFT/RIGHT Alt-Tab-style window switching;
- Touchégg 2.0.18 daemon was enabled/active and a single client successfully connected; four-finger LEFT/RIGHT workspace switching is configured but awaits explicit behavior proof;
- canonical Touchégg XML, Openbox autostart trigger, native package intent (`touchegg`, `wmctrl`), host reconciler, and `update-pc` reconcile hook are now committed;
- **PENDING**: operator pull and live gesture-reconciler apply/verify, then post-`startx` persistence and four-finger runtime proof. Do not mark this new slice CLOSED until these pass.

Bluetooth service/radio policy checkpoint (2026-10-08):
- Fresh-runtime failure was missing daemon activation: `bluetooth.service` inactive, and `bt status` timed out (`BT_EXIT=124`). After manual start, `bluetoothctl list/show` confirmed controller `08:F9:7E:52:9D:5A` and `Powered: no`; `bt on` returned `BLUETOOTH=ON`, `bt status` returned `Powered: yes`, `BT_STATUS_EXIT=0`.
- Operator accepted policy: Wi-Fi is critical/automatic; Bluetooth daemon enabled at boot but Bluetooth **radio** toggled only by explicit `bt on` / `bt off`. `bt off` applied soft rfkill.
- After `systemctl enable bluetooth.service`, a reboot with no `bt on` yielded service `active`, `Powered: no`, `PowerState: off-blocked`, and both `hci0` and `asus-bluetooth` soft-blocked yes / hard-blocked no.
- `/etc/bluetooth/main.conf` [Policy] was then set to `AutoEnable=false` (local config, not raw-file payload). Following a BlueZ service restart, proof returned `active`, `Powered: no`, `PowerState: off-blocked`. The reboot proof above preceded the explicit AutoEnable setting; no claim of an additional post-edit reboot.
- Replay contract is documented in Gate 4 of `docs/21-clean-reconstruction-runbook.md`; canonical `bt` script itself needs no change. Bluetooth radio remains OFF by policy until explicitly enabled.

Maintenance/update closure:
- canonical `desired/host/zenbook/bin/update-pc` is materialized to `~/bin/update-pc`;
- `~/bin` is the managed operator-script directory boundary, with explicit historical exclusions and separate live targets for `ds`/`secure-launch`;
- new or modified managed scripts are reported before mutation with interactive actions: `l` detail, `y` promote+validate+commit+push, `n` skip promotion and continue package update;
- a successful `~/bin` promotion refreshes the generated batch receipt only after canonical/live equality is proven;
- runtime proof on 2026-09-21 promoted new `~/bin/laptop-hardware-snapshot` automatically to `desired/host/zenbook/bin/laptop-hardware-snapshot`, pushed commit `ac8a029`, and proved canonical/live/receipt batch identity `sha256:f0ef03580e7908504a79fbc7c187439cc168896f5827cc50821d42eb067d7607`;
- the same historical runtime completed package update with nothing pending, ORPHANS=0, cache policy installed:0/uninstalled:0, targeted user-cache cleanup PASS, and final `UPDATE_PC=PASS`;
- fresh reconstruction maintenance proof on 2026-10-07 completed after the UKI/kernel mismatch was repaired: 29 packages upgraded, input reconcile PASS, ORPHANS=3 reported-only (`howdy-git-debug`, `pamtester-debug`, `python-dlib-debug`), cache policy installed:0/uninstalled:0, targeted user-cache cleanup PASS, `BLUEPRINT_STATUS=CLEAN`, `DRIFT_DETECTED=0`, and final `UPDATE_PC=PASS`.

## PORTABLE LOCAL DEVELOPMENT DATABASE — OPEN SECOND-HOST PROOF

- Operator intent (2026-10-12): MariaDB/phpMyAdmin setup is software-specific, **not** tied to UM3406GA/Zenbook hardware; make it reusable across compatible Arch PCs.
- Canonical implementation moved to `desired/portable/dev-db/` and a one-command explicit Arch package+config workflow `scripts/setup-local-dev-db.sh` now owns first-time setup.
- Portable replay includes PHP `mysqli`/`pdo_mysql` enablement and full root-auth credential inspection, in addition to the already-proven localhost-only Nginx/MariaDB and phpMyAdmin cookie policy.
- The old Zenbook runtime proof predates portability refactoring. Unit regression/CI checks and new live runtime still require independent proof. **Do not claim another PC is already GREEN** until its `apply`/`verify`/browser-login proof is provided.

## GREEN / CLOSED OWNERSHIP BOUNDARIES

Do not reopen without contradictory evidence, plausible staleness, or a new causal dependency.

- boot/storage/Secure Boot/direct-UKI reconstruction model;
- operator account + sudo policy;
- native/AUR package reconstruction intent and bootstrap contract;
- Alacritty;
- bashrc/bash_profile;
- xinitrc + Openbox session;
- Openbox rc.xml/autostart;
- local workflow scripts including secure-launch, ss, ds, bat, bt, maria, pc-health, sai, wifi, helpme, and hardened update-pc maintenance workflow;
- Neovim/development-environment ownership;
- Codex/Claude provider ownership;
- Drive Sync reconstruction shell;
- local database-data classification;
- Howdy/PAM reconstruction ownership;
- private recovery ownership;
- UM3406GA touchpad/NumberPad reconstruction contract;
- TPM-backed SSH agent autoload specialization and canonical replay;
- UM3406GA battery/power native-control slice: `BAT0/charge_control_end_threshold` exists, platform profiles expose `quiet balanced performance`, canonical `bat` owns threshold/profile controls, and X11 idle policy is canonicalized as display-off after 3 minutes plus suspend request after 10 minutes; runtime DPMS proof returned `Off: 180` and enabled, while the 10-minute behavioral wait-test is intentionally deferred as low-value because the host exposes only `s2idle` and the policy path is already materialized;
- OLED/display protection boundary: preserved Windows evidence proves ASUS Pixel Shift is implemented at least partly through the userspace `AsusOLEDShifter.exe` helper and Pixel Refresh through an OLED screensaver path; current Arch runtime discovery found no ASUS/OLED/pixel native interface under the relevant sysfs platform/class paths. Decision: retain the already-canonical 3-minute DPMS display-off policy as the high-value protection, do not invent an unmeasured Pixel Shift clone, and reopen only if a real Linux-native interface or reliable OEM cadence/offset evidence appears;
- CPU/GPU/NPU capability boundary: runtime reports AMD Ryzen AI 7 445 with 6 cores / 12 threads, `amd-pstate-epp` scaling, EPP `balance_performance`; Radeon 840M/Krackan2 `1002:1902` is bound to `amdgpu`; NPU `1022:17f0` is bound to `amdxdna`, module loaded, with `/dev/accel/accel0` present. This closes device/driver exposure for the compute stack; workload-specific benchmarking or application acceleration remains optional/use-case driven, not a baseline blocker;
- camera/IR capability boundary: fresh Arch exposes four V4L2 nodes from the Shinetech USB camera assembly. `video0/1` identify the FHD camera function on USB interface path ending `1.0`; `video2/3` identify the IR camera function on the same physical device via interface path ending `1.2`. This matches the preserved Windows RGB + IR camera model. Windows Studio Effects behaviors (auto framing, eye contact, blur) remain optional userspace parity work and do not block hardware readiness because RGB, IR, and the AMD NPU are all exposed independently on Linux;
- keyboard/sensor exposure: `/sys/class/leds/asus::kbd_backlight` exists with brightness range 0..3 and currently reports 3, so keyboard backlight is natively exposed; `asus::camera` LED is also present. IIO `iio:device0` reports `NAME=als` and exposes readable illuminance/intensity raw channels plus scale/offset metadata (`in_illuminance_raw`, `in_illuminance_scale=0.1`, `in_illuminance_offset=0`), so the ambient-light sensor is actionable from Linux userspace. Automatic keyboard-backlight behavior remains an optional UX policy, not a baseline requirement. No ASUS `fnlock` sysfs interface was exposed at the checked paths, so Fn-lock control is not assumed;
- platform exposure: MediaTek MT7922 `14c3:0616` is bound to `mt7921e`; preserved Windows evidence identifies the adapter as Wi-Fi 6E/6 GHz capable. Exact Linux 6 GHz channel enumeration is intentionally not pursued because `iw` is absent and this does not change any current decision. USB4/Thunderbolt sysfs exposes `domain0` with security mode `user`; `thunderbolt` and `ucsi_acpi` modules are loaded. Bluetooth runtime exposes `hci0`; both `hci0` and `asus-bluetooth` rfkill entries report soft-blocked=no and hard-blocked=no, closing Bluetooth capability exposure.

Key active docs:
- `docs/11-account-sudo.md`;
- `docs/12-package-reconstruction.md`;
- `docs/13-local-workflow-scripts.md`;
- `docs/14-development-environment.md`;
- `docs/15-ai-coding-provider-ownership.md`;
- `docs/16-drive-sync-reconstruction.md`;
- `docs/17-local-database-data.md`;
- `docs/18-howdy-pam-reconstruction.md`;
- `docs/19-private-recovery.md`;
- `docs/21-clean-reconstruction-runbook.md`;
- `docs/23-zenbook-input-reconstruction-2026-10-07.md`;
- `docs/24-tpm-ssh-agent-autoload-2026-10-07.md`.

## DEFERRED / NON-BLOCKING

These do not block the current reconstruction proof:
- current multi-week bulk Drive Sync convergence;
- broad/generic Nix-style generation machinery beyond the proven host-level composition need;
- optional Gentoo-inspired specialization outside already-proven host-specific requirements;
- historical evidence cleanup/privacy publication cleanup;
- obsolete historical dotfile/doc mismatches that are not causal;
- Secure Boot/sbctl key hierarchy finalization is intentionally late-stage unless it becomes a prerequisite for another goal. The fresh target currently reports Secure Boot disabled and no installed sbctl key state; this is not causal to current workstation readiness or the repaired UKI boot path, but final security closure remains required before declaring the end-state reconstruction fully GREEN.

## GAP

The first fresh reconstruction is **in progress**, not merely planned.

Remaining decision-bearing gaps:
- observe wallpaper automatically ON at the next startx, even after off in the previous session. Runtime on/off and helpme are already accepted. Full feature inventory and blocked/optional parity branches are recorded in `docs/32-zenbook-feature-checklist.md` (Issue #27). Hardware exposure convergence from Issue #9 is already materially closed; it is not a request to repeat discovery.
- late-stage boot/security closure: establish the intended Secure Boot/sbctl key state only when the workstation baseline is mature enough for final security proof, rather than letting non-causal security work block current capability convergence.

Fresh-reconstruction housekeeping closure on 2026-10-07:
- Steam/Waydroid exclusion proof returned PASS;
- preserved pre-canonical stash contained only the rotated SSH recovery fingerprint;
- that fingerprint was promoted into canonical `docs/19-private-recovery.md`;
- stash vs current HEAD then returned no diff and the stash was dropped;
- no preserved stash remains.

## NEXT VALID STEP

Active mic regression Issue #40 / camera Issue #46 / draft PR #47. BT WhatsApp voice subjective proof FAILED: intermittent chopping/muffle/echo, background speech not isolated. A/V sync accepted by remote listener; blur appears, remaining motion/FPS/portrait scope not accepted. Required next evidence: same-headset OFF/ON comparison and echo direction (async questions pending). Do not normalize volume, raise VAD, force codecs, restart active app/device, add AEC or advance next feature before this discriminator. Existing native follow/hotplug/CI proof remains valid only for routing/lifecycle. Persist report in Issue/PR; no new helpme acceptance yet.

Reuse the preserved PC evidence and existing GREEN; do not repeat broad hardware discovery. Secure Boot/sbctl remains a late closure item unless it becomes causally required earlier.

The host-level reconciler remains the canonical entry point for already-CLOSED specializations:

```bash
bash desired/host/zenbook/reconcile.sh apply
bash desired/host/zenbook/reconcile.sh verify
```

## PROOF REQUIRED TO CLOSE PROJECT BASELINE

The final baseline closes only when a fresh target independently proves:
- boot/storage/security GREEN;
- account/sudo GREEN;
- current native manifest +7 AUR intent satisfied;
- Openbox/session/user-config workflows GREEN;
- network/audio/device essentials GREEN;
- development workflow GREEN;
- Howdy/password authentication GREEN;
- Bitwarden-restored SSH/rclone private inputs functional;
- Drive Sync shell reaches intended execution path;
- accepted provider/application workflows functional;
- excluded Steam/Waydroid state not reintroduced.

Until then:

```text
FIRST FRESH RECONSTRUCTION IN PROGRESS
FINAL CLEAN RECONSTRUCTION PROOF PENDING
```


AI mic next decision: operator selected exactly `ai mic on/off` and asked if OBS recording is suitable. Answer given: compare two~15s recordings with identical speech/noise and disable OBS noise suppression for the A/B. Operator explicitly selected automatic default replacement/restoration. Implementation/native proof is now complete; operator has now reported success; runtime effect accepted, while measured latency and restart observations remain separate pending proof. Existing mic uses @DEFAULT_AUDIO_SOURCE@; routing/mute/gain semantics must be designed around that GREEN contract. RNNoise filter-chain example and LADSPA are already installed; do not rediscover Windows audio broadly or claim NPU use. Native changes were applied/tested with recovery; final deliberate test returned to the original default/gain/mute. Current state is operator-controlled.

NumberPad helpme current canonical/live/receipt identity after documentation: sha256:e8f24c9915ecfbd4f718acecaa2908235a35d1172ffb1f58de624d3b39f76b3c.

Gesture proof update15October: `bash desired/host/zenbook/gesture/reconcile.sh verify` returned TOUCHEGG_CLIENT=PASS and OPENBOX_GESTURE_VERIFY=PASS. This closes config/service/materialization verification; operator subsequently reported runtime3/4-finger success. A separate next-startx persistence observation remains pending.

Keyboard auto [Issue #43](https://github.com/Asyraf2003/arch-blueprint/issues/43): operator simplified CLI to `kbd on/off` only; these control auto, while F4 keeps native brightness control and stops auto. Every startx starts auto again; explicit OFF stops auto and preserves current lamp level. This supersedes the first `kbd auto on/off` / restore-on-OFF candidate. No numeric/manual brightness wrapper. Provider remains dedicated IIO ALS (not webcam), lux=(raw+offset)×scale; initial thresholds10/30lux hysteresis need comfort/physical-response proof. No package/service. Canonical ~/bin/kbd + one autostart block; runtime lock/receipt/log under XDG_RUNTIME_DIR/arch-blueprint/kbd, PID/starttime/command and pidfd stop, X identity and unknown-worker lock refusal. No saved enabled preference.

Proof:17 fixture PASS, including OFF keeps current LED, normal termination/failure restores snapshot, manual/F4 event/trigger takeover, sensor failure, partial-write/readback recovery, failed recovery still UNAVAILABLE, stale PID/run-lock and X session change. Native short-CLI proof level1→ON3→OFF3 PASS; repeated ON same PID; external write2→MANUAL and OFF retains2. Original3 restored then final AUTO enabled for operator trial. Earlier native-proof.json records the superseded CLI; native-proof-short-cli.json is final semantics. Operator reports successful short-CLI/runtime ALS response and accepts the F4/manual design. Next-startx/resume and further sensor-location observation remain pending separately. Vol/mic/OSD/watcher/rc.xml/helpme preserved. Operator answered berhasil for short-CLI/runtime ALS response; KEYBOARD AUTO appended at bottom helpme with old output as exact prefix. Backup /home/asyraf/.local/state/arch-blueprint/helpme-kbd-auto.nnsffezb. Backup `/home/asyraf/.local/state/arch-blueprint/kbd-auto-deploy.t0i0dbt0` contains autostart.before, CLI ABSENT, native-before/deployed hashes, old/new proof and CLI migration receipt. Old worker stopped before changing signal protocol. Runtime OFF preserves current LED; crash/lost owner refuses false success, F4 fallback or explicit new ON from current level. Deployment rollback: stop valid worker, review hashes/drift, remove only matching new hook/CLI and refresh receipts; never restore entire old autostart over newer features. Gesture docs PR #44 (Issue #42), no merge.

Keyboard short-CLI canonical/live/receipt MATCH sha256:87396c76ccb01d88137df91ea0b811c4abadba87abfb7611abdbce58dfcf1b05; Openbox autostart MATCH sha256:e649b765e4399ab4e34fc8d3f77cc06433df2d7327cae44a6e2beb02fb03ae1a. Final implementation669d2a5 pushed as PR #45. Operator revised CLI/asked webcam-as-light-sensor; recommendation given dedicated ALS avoids webcam dependency. Updated A/B/C short-CLI test subsequently accepted by operator; OFF preserves current level. Current final deliberate test state AUTO, original LED3; respect subsequent operator changes.

## ACTIVE CAMERA CHECKPOINT — Issue #46 / draft PR #47

Operator intent: one global `ai kamera on/off`, AI ON by default when an application uses the camera. OFF means normal picture through the same input, not disabled camera. No per-app CLI. No repeat of the abstract backend question. Current candidate is single public “Camera AI”, CPU blur with pinned Selfie Segmenter landscape; simultaneous clients and fully transparent cached/hardcoded device selections are not proven. The following initial PPHumanSeg/classic/bokeh deployments are chronological history; the top checkpoint defines the current helper/model/receipt.

Materialized canonical state:
- `~/bin/ai` dispatches the camera domain while preserving existing mic semantics; `~/bin/zenbook-camera` is the internal broker. Model/license/metadata live in `~/bin/.ai/`.
- Openbox adds `"$HOME/bin/zenbook-camera" start &`. A new X-server identity defaults ON; a repeated start in the same session preserves manual OFF. Startup hook is deployed, actual next startx not observed.
- Native `linux-headers7.2.9`, `v4l2loopback-dkms/utils0.15.4` plus dkms3.4.4 installed; manifest132 entries. Main7.2.9 and LTS6.18.55 DKMS vermagic and both generated UKI .uname/full embedded kernel hashes PASS. No kernel upgrade. Historical sbctl no-key closure remains separate.
- Model6,163,938bytes, OpenCV Zoo commit47534e27c9851bb1128ccc0102f1145e27f23f98, SHA256552d8a984054e59b5d773d24b9b12022b22046ceb2bbc4c9aaeaceb36a9ddf24, Apache2. Existing OpenCV5/NumPy/FFmpeg provider, two CPU inference threads; no NPU workload or OBS plugin install.
- Exact onboard RGB stable ID_PATH pci-0000:63:00.4-usb-0:1:1.0 (video0/1 this boot) root:blueprint-camera0660; IR interface1.2 (video2/3) root:root0600. `/etc/udev/rules.d/71-zenbook-camera-ai.rules` removes physical uaccess; empty private system group, operator not a member. Worker runs with operator UID/private GID via existing sudo. Other USB cameras unaffected. Root IR read retained; Howdy /dev/video2 and PAM configuration unchanged. Root access is not proof of face authentication.
- Dynamic loopback “Camera AI” currently video4, stable `/dev/camera-ai`, FullHD1920×1080 YU12@30. Native client-usage events start RGB capture only while a reader uses it; idle releases raw RGB and publishes black. Default ON does not mean always-open physical camera. CLI changes request mode on the same worker/input.

Decision-bearing proof (15October):
-29 broker fixtures,10 native ownership/recovery fixtures,17 AI mic/dispatch fixtures PASS after portrait candidate; earlier classic fix had26 broker tests and original candidate24. Includes RGB/IR separation, model CPU primitive, partial writes, blur compositing, stale owner/PID, full stdout-pipe child shutdown, node recovery identity, ACL/rule rollback guards and partial-deploy recovery.
- Synthetic loopback demand0→1→0 and cleanup PASS. Actual RGB FullHD ON→OFF→ON→IDLE→STOP after shutdown fix PASS, short trials~24–27.5 worker FPS. Native owned idle-worker SIGKILL fault injection -> UNAVAILABLE -> explicit ON known-orphan recovery -> live capture/cleanup PASS. No video/image files retained.
- Native ownership apply -> verify -> original full ACL/rule rollback readback -> reapply PASS. Ordinary-user raw opens denied, private-GID broker actual capture PASS; root IR read retained. Final active apply snapshot `/home/asyraf/.local/state/arch-blueprint/camera-system/backup.n761oofu`; prior rollback proof snapshot backup.vbig6ldr. Both contain original old rule ABSENT/full ACLs; use final snapshot for bounded recovery.
- Real Chromium154 isolated temporary profile/localhost getUserMedia, permission UI autoaccept only (no fake camera). Camera AI is the only enumerated video input; selected by default. Same live1920×1080 track across public ON/OFF/ON,75 displayed frames each2.5s phase; close -> broker READY/IDLE and raw release PASS. Displayed frames are not independent inference FPS or latency proof.
- Installed libobs32.2.2 + linux-v4l2 source instance receives93 real frames; its device list only Camera AI (bus-info suffix expected), raw RGB/IR open denied. Existing OBS profile/scenes untouched. First harness used context-free obs_get_source_properties and crashed because upstream V4L2 properties dereferences source context; corrected to private source. Final harness expected a bare label but OBS adds bus info; native capture/enumeration evidence is valid, visual quality still pending.
- Concurrent FFmpeg readers are NOT GREEN: first time-bounded harness counted timestamps across idle/start and was inconclusive; frame-count rerun returned60 frames on one reader and EBUSY/zero on the other. Single-app tests remain valid. Discuss whether simultaneous OBS/browser use is needed before changing backend; no unsupported all-app guarantee. Native null-output muxer also reported repeated DTS; timestamp/startup compatibility remains open, not silently dismissed as quality PASS.

Lifecycle/reconstruction/recovery:
- Install native manifest via existing package workflow, materialize canonical bin and Openbox through their existing workflows, then `python -B desired/host/zenbook/camera/reconcile.py apply` and `verify`. Native apply requires closed physical users and snapshots rule/full ACLs before change; exact-device rules only. TTY apply requires the startup hook. Camera is not yet added to host aggregate reconciler because its accepted behavior is not GREEN.
- Runtime owner/request/log/locks in `$XDG_RUNTIME_DIR/arch-blueprint/ai-camera`; PID/starttime/script/token/X-session checked. Generated persistent node undo `${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/ai-camera/node.json` handles kernel nodes outliving the worker; boot/UID/script/rdev/name guards, no live/foreign/busy node takeover. Neither is saved enabled preference or Git payload. New explicit ON can recover a known dead node after readers close; missing providers/ownership fail UNAVAILABLE.
- Native policy recovery: `python -B desired/host/zenbook/camera/reconcile.py rollback /home/asyraf/.local/state/arch-blueprint/camera-system/backup.n761oofu` only same boot/device identities and no rule drift. Restores original rule/ACL, verifies readback. Does not delete packages/group/assets or stop foreign applications. Stop the known broker with `~/bin/zenbook-camera stop` when readers are closed; OFF is not stop. Then roll back matching helper/AI/hook/assets from the inspected deployment snapshot/revision, preserving newer features; refresh native receipts. Never restore an entire old autostart/helpme over newer additions.
- Deployment snapshot `/home/asyraf/.local/state/arch-blueprint/camera-ai-deploy.evt11v98` has initial ai/autostart/native/helpme/package/UKI evidence, model/prototype/ownership/private-GID/browser/OBS/multi-reader proofs and deployed hashes. No captured frame files. Existing ai mic runtime left operator-controlled.
- Initial camera deployment CLI receipt was sha256:dac888b7c426353aaf0d9be174a9ab046fea631482b912c07c733683f9809ea1 (historical; latest below); autostart MATCH/receipt sha256:c3cf124c25c810891f1407f142e4626a14c4dc0760190b2712654eaaa35db4db. Older keyboard-only receipt hashes above are historical. Camera helpme has NOT been appended; awaiting operator acceptance. Last deliberate camera test ended READY/ON/IDLE; respect later operator choices.

GitHub checks on implementation1be0096 PASS: ownership-and-recovery, routing-recovery, contracts, GitGuardian. Those results do not by themselves prove later commits.

Operator visual/engine fix (latest checkpoint):
- Original four supplied images are correctly classified by operator: Screenshoton.png/Screenshoton2.png ON; Screenshotoff.png/Screenshot.png OFF. Later reused paths are different captures, so do not confuse batches. New engine comparison used the OFF images, not inference on already-processed ON images.
- Same pinned model+blob+crop, installed OpenCV5.0.0 CPU: NEW/CLASSIC class agreement85.49% and83.44%; max output difference~0.9996/~0.9998. Visible left shoulder probability NEW0.00139/0.00188 vs CLASSIC0.99904/0.99944 on the two raw inputs. This is strong local engine/model compatibility evidence; do not generalize to all models/platforms or call it an upstream-acknowledged bug. Initial probability-alpha/argmax hypothesis is not the primary proven cause; changing mask thresholds would not recover a~0.001 shoulder. Preprocessing remains matched upstream within5.96e-8.
- Installed OpenCV5 headers /usr/include/opencv5/opencv2/dnn/dnn.hpp1086,1138 and Python readNetFromONNX.__doc__ expose ENGINE_CLASSIC and AUTO selecting NEW first. load_model now explicitly selects CLASSIC on>=5 and CPU backend/target; OpenCV4 uses its existing classic one-argument loader. Missing classic on5+ fails UNAVAILABLE, never AUTO fallback. Two threads/OpenCL disabled. Same SHA-pinned model and same probability blending, no new package/model/framework/service or NPU claim.
-53 tests PASS (26broker+10ownership+17mic). Added5-classic requirement/CPU target/missing-classic refusal and4-native-signature regression. Real classic model synthetic FullHD inference/compositing without physical capture PASS,~15.6–19.3ms after first25.9ms on blank input; this is not real-scene FPS/latency proof. Old raw probe single forward timings CLASSIC~11.4–14.2ms vs NEW~8.1–8.5ms, not warmed benchmarks.
- Deployed helper after idle/no-other-openers gate, preserved manual OFF, worker209569->255185 READY/IDLE with model loaded classic; virtual node remained video4. Native model/ownership/IR root verify PASS. Classic-only deployment CLI receipt matched sha256:ae04c3d0b7a8ce54f38c83a9a61acc7b0074a6a636affcae8fedc82156ed35b2 (historical; portrait candidate below); older dac888 batch hash is historical. Openbox hash unchanged c3cf124c25c810891f1407f142e4626a14c4dc0760190b2712654eaaa35db4db.
- Bounded rollback snapshot /home/asyraf/.local/state/arch-blueprint/camera-classic-deploy.a8osnqtw contains previous helper, owner/log before restart and deployment proof. Helper changed SHA ec9590bfb29370b75a0a64150642fea8032e7e1d92c8ade4a8f8fc53a4991ac0 ->04462ea1f53542a8c834ac5efc56b71e13c18650fead83e284104f6ad334d739. To roll back only this fix, close readers, validate helper/owner identity and hashes, stop known broker, restore previous helper0755 atomically, restart previous on/off choice, refresh CLI receipt; native rule/group/model/autostart are unchanged. Do not blind-restore owner.json or resurrect stale PIDs.
- Operator retest supplied new /home/asyraf/Screenshot2.png and Screenshot.png at15:57: rendered background blur with face, shoulders and raised arm retained, major half-body blur absent. Some finger-edge halo and sofa leakage remain. These captures demonstrate a large improvement after reload, not perfect segmentation or subjective acceptance. Operator then explicitly rejected heavy censorship-like blur and rough transitions, requesting soft portrait bokeh and smoother boundaries. No new assistant physical capture; user-supplied images only. Classic-only last observed workerREADY/OFF/IDLE, mixed-trial FPS29.6 was not separate ON benchmark. No OBS profile/source modifications by assistant.
- Numeric old raw comparison persisted in /home/asyraf/.local/state/arch-blueprint/camera-ai-deploy.evt11v98/raw-engine-comparison-proof.json; classic synthetic proof there too. Original four files disappeared after successful probe, so later expanded private preview/ROI experiment could not run and is not evidence. New retest file hashes/metadata stored in classic deployment backup. No portrait copied/published into Git, no offline preview artifact claimed.

Latest portrait candidate:
- User clarified soft lens-like bokeh, unobtrusive transition, no heavy censorship-like blur. No additional preset/CLI requested. Candidate keeps the CLASSIC engine and pinned model.
- portrait() refines probability mask at half resolution with existing ximgproc guidedFilter (gray image guide, radius8,eps0.0004). Background colour is weighted by (1-mask)^2 before quarter-resolution Gaussian blur/sigma2.5 then divided by blurred weights. This avoids spreading foreground clothing/skin colour into visible background. Nominal full-resolution sigma~10px versus prior~48px. No broad feather; finite denominator handles all-person/empty background. Guidance primitive preflight fails UNAVAILABLE before worker READY if missing; no extra package.
-29 broker fixture tests PASS;10ownership/17mic unchanged tests PASS (56 total). New evidence: uniform background near contrasting person retains neutral colour (no red/dark halo), opaque foreground preserved, large sinusoidal background shapes retained at bounded attenuation, missing-guided-filter refusal. Real CLASSIC/model synthetic FullHD processing6frames PASS: first64.7ms, warmed20.7–25.8ms. No real-scene FPS/latency/quality claim from blank input.
- Materialized while idle/no-other-readers with operator OFF preserved; worker255185->262780 READY/OFF/IDLE, node video4/stable alias. CLI canonical/live/receipt now MATCH sha256:63a73ef95ffd8366905b57ee544c8b6874be7f7e1a2c1c11b57910ed66481e75. Helper SHA a2f28807415c77e0bd80b8325f76072921819cc8e26610bc9f00adbac7e4941e. Native model/ownership/IR-root verify PASS. Openbox/native rule/model/mic/OBS configuration unchanged.
- Bokeh deploy snapshot /home/asyraf/.local/state/arch-blueprint/camera-bokeh-deploy.s4t3nbqo stores previous classic-only helper, owner/log before restart, native-deploy-proof.json and bokeh-synthetic-proof.json. Previous helper SHA04462ea1f53542a8c834ac5efc56b71e13c18650fead83e284104f6ad334d739; rollback uses the same close-readers/identity/hash-guarded stop/atomic restore/restart prior mode/refresh receipt procedure described for the classic fix. Do not restore generated owner IDs. No assistant physical capture/new portrait image file for this candidate.
- Operator retest at16:05/16:06 supplied replacement Screenshot.png/Screenshot2.png; inspected clear face with soft background blur, including tilted-camera scene. Operator says style basically OK and requests slightly stronger blur; however, reports transient clear background after pan. Explicit discriminator answer: video immediately moves, only background blur catches up. This is mask/classification stability, not proven end-to-end video buffering. Current blur() sets input/forwards on each exact frame, with no mask reuse or1s update timer. Do not speculate that an FFmpeg/async capture rewrite fixes it.
- Operator priority decision: FACE STAYS SHARP, improve mask; rejected proposal to blur entire frame on camera motion. No full-frame fallback/black/freeze/identity heuristic without new policy. Explained that PPHumanSeg treats all people as foreground, so another person can remain clear; no privacy guarantee is accepted or offered.
- Next bounded tune: sigma2.5->3.0 in the two normalized Gaussian operations (+20%,~12FullHDpx).29broker tests PASS again;4da7c51 CI PASS ownership-and-recovery/routing-recovery/contracts/GitGuardian. Reload subsequently ran after source idle/no-other-openers gate; preserved manual ON, worker262780->272765 READY/ON/IDLE and node video4. Canonical/live/receipt MATCH sha256:d602f1bed00a751a70a4ce41496ac4539a2359b9465469b7f49787499b28a405; helper SHA942516bae9c7f60aad3da8ef6fa8e79b42920fcf920433918444fae86f79d409. Native model/ownership/IR verify PASS, no new physical capture. Snapshot /home/asyraf/.local/state/arch-blueprint/camera-bokeh-tune-deploy.asti4jl8 contains previous helper a2f288..., native-deploy-proof.json and previous owner/log; same bounded guarded helper rollback procedure.696e739 CI ownership-and-recovery/routing-recovery/contracts/GitGuardian all PASS.
- Required motion evidence requested: local3–5s ai kamera off recording with the same pan, operator provides path. Source was subsequently observed idle; tuning reload already complete, so no additional shutdown request needed. This permits offline same-input frame/mask analysis instead of guessing from stills or capturing behind the operator. Existing static raw comparison remains valid and must not be re-requested. No new model/package/native policy added, helpme/host aggregate unchanged. Concurrency, timestamp/startx/resume/Howdy remain independent. PR #47 draft; no merge.
