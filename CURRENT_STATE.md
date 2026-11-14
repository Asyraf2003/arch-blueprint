# CURRENT_STATE — Personal Arch v2

## Thorough cache cleanup and help navigation — 14 November 2026 follow-up

- Operator physical acceptance: holding Copilot while pressing all letter shortcuts continues to work. The earlier physical-key timing gap is CLOSED by this explicit report; retain the accepted controller and bindings. Operator's native update/clean/info report PASS, Telegram7.4.4-1 captured on main31ec965, recovery CURRENT source/packages matched, system/user failed services0/0. This does not establish fresh-machine restore parity or subjective audio acceptance.
- Reopened cleanup breadth and help discovery. Read-only inventory showed remaining area dominated by retained yay/pacman archives, active Codex runtime and Blueprint models/source. Native policy now clears selected HTTP/code/GPU caches under known browser/Electron cache roots, uv through its lock-aware native cache clean (no force), and src/pkg in recognized local/legacy package build roots. Package pruning also covers those build archive locations. makepkg/yay/pacman activity blocks cleanup. Symlink/owner guards and installed/CURRENT/PREVIOUS-GREEN archive retention remain.
- Browser login preservation is explicit: cookies, token/site storage, sessions, IndexedDB, keyring and profiles are outside cleanup targets. Fixtures prove that mixed cache/profile trees retain byte-identical synthetic authentication/site-storage data while disposable leaves disappear. Native scope36 targets all under cache, no site-storage targets; no active Codex runtime symlink points into uv cache. No login contents were read or exported.
- Native expanded clean PASS:6.97→6.33GiB,655.8MiB reduction; home available846.01→846.65GiB. Largest retained paths: yay~2.0GiB, pacman~1.8GiB, Codex runtime~1.7GiB, Blueprint models/source/archives~915.7MiB. Footer uses two decimals and explains retained content and cache rebuild effects. Manual invocation when space is needed; no scheduled clean or RAM cache drop.
- helpme now navigates both physical shortcuts and grouped per-command help routes; helpme shortcuts and helpme commands select each view. New docs/76-command-reference.md covers operator commands, examples, boundaries and links to owners. Expanded thin Wi-Fi/Bluetooth/hotspot/volume/mic/brightness/transfer help; fixed downloads examples and Super naming. Reading help remains provider-independent. Existing audio manual retained; broader capability/subjective acceptance is not inferred from documentation.
- The previously recorded Wi-Fi composition-fixture gap is now repaired in tests only: fixture layout includes native package prerequisites and current component owners; hotspot fake uplink accepts/validates the existing band parameter.8 composition and15 hotspot cases PASS without changing native Wi-Fi/hotspot behavior. The guarded historical portal upgrader recognizes the existing provider-independent help banner while retaining strict body-drift rejection;11 upgrade cases PASS. All11 Wi-Fi workflow suites now pass locally.
- Current native lsusb enumerates USB successfully; usbutils explicit native reconstruction intent retained. info JSON confirms USB data and active Copilot. Regression10 cleanup,3 presentation,10 maintenance and22 CLI PASS. Private native proof logs are in maintenance/20261114. CI uses native per-workflow/ref cancellation to avoid accumulating obsolete checks during required one-file pushes. Publish final reviewed files one per commit as Asyraf with Enliani co-author; refresh non-GREEN CURRENT at final clean main.

## Copilot and readable maintenance repair — 14 November 2026

- Operator reopened keyboard reliability and info/clean presentation after the earlier delivery. Prior H/G dispatcher checks did not prove actual Copilot letter routing; the old engineering-closure statement below is superseded by this follow-up.
- Root cause verified on real X11/Openbox: upstream Copilot key type selects level2 under its firmware Shift+Super. The old first-level-only F23 mapping produced no Mod3 state, so letter bindings never fired. The session owner now maps F23 on all levels into Mod3, subscribes to XKB map/new-keyboard events, repairs layout resets after modifiers are released, and runs under native user systemd restart supervision. Removed the duplicate legacy Super observer. Busy feature actions now wait instead of silently dropping a second shortcut.
- Native private-display proof PASS: all14 configured Copilot letters over3 cycles,2 layout resets (one while Super was held), normal Super, standalone Copilot and Super+Copilot exactly once;48 expected actions. Actual desktop proof PASS: service crash/restart and two injected firmware Copilot+G chords toggled the existing Drive timer OFF/ON, restored initial ON and left PC mode unchanged. Operator has since confirmed all Copilot letter shortcuts work while Copilot is held; no unrelated live feature was toggled.
- Readable info deployed/tested: Indonesian battery/RAM/storage/CPU/service summary first, raw technical details below, additive JSON preserved. Native battery80%, AC connected at its80% limit, full capacity67.0/75.0Wh (89.3%); no invented battery duration while not discharging. Native system/user failed services0/0.
- Readable clean deployed/tested: successful deletion ends with allocated cache before/after, reduction, free space, retained recovery and rebuild effect. Native cleanup reclaimed13.2MiB; installed/CURRENT/PREVIOUS-GREEN archives and private/runtime/model state retained. Unit regressions3 presentation,10 maintenance,7 cleanup,8 shortcut/queue and21 CLI PASS. Native proof logs remain private outside Git.
- Publication/CI: source d080c6f461e6210982b8ce28789c5d9ac574f356 published one file per commit/push as Asyraf with Enliani co-author. Update PC Worktree Checks43552788515 (including native Ubuntu Copilot routing) and Ephemeral guest43552788509 PASS. Native update-pc preflight CLEAN,77/77 links correct, final F23 mapping and actual desktop G OFF/ON PASS. Task-created temporary failure directories removed; native proof logs stay private. Close by capturing CURRENT at final clean HEAD, retaining PREVIOUS-GREEN; no package upgrade, reboot or automatic GREEN attestation in this repair.
- Separate existing validation gap observed when the autostart path triggered wifi-smart CI43552409195: tests/test-wifi-blueprint.py composition fixture lacks camera/eye-package and other newer reconstruction inputs. Its test and reconcile source are unchanged from pre-repair main30d18c0; it fails before testing Wi-Fi behavior. This unrelated fixture is not evidence of a native Wi-Fi regression; broad Wi-Fi validation is not claimed by this repair.

## Delivered workstation maintenance — 14 November 2026 (operator acceptance pending)

- GOAL: complete update pc/info pc/clean pc, compact home, single canonical Blueprint main, explicit capture of approved current intent, native package maintenance, recovery-safe cleanup and one-file main publication as authenticated Asyraf with Enliani/Liya co-author. User wants one final manual acceptance batch after implementation and technical testing.
- Operator audio choice is CLOSED: existing PipeWire + EasyEffects, with spatial available; conversation ANC stays in the existing AI ecosystem. Reuse native/upstream capabilities and real examples first; change tuning only for actual deficits. KZ AZ15 is the corrected Bluetooth model; KZ Zenith physical tuning switches and real negotiated codec are not yet observed. No inferred cable EQ, forced aptX variant, licensed Atmos claim or personal-voice calibration.
- Home delivered: canonical single worktree projects/arch-blueprint on main. Eleven old worktrees reconciled;73 dirty states matched main,33 superseded,1 already incorporated; unique translation/theme/inventory additions retained. Historical refs are preserved; no destructive history rewrite. Go/nvm moved to projects/development; AI repo to projects/ai; loose deployment helpers to projects/maintenance/legacy. npm remains a compatibility link to cache.
- Native developer state (.codex, .claude, .claude.json, .gemini including Antigravity, .agents, .android) moved atomically to projects/.tools with exact HOME aliases, same device/inode and private0700 parent. Active sessions keep the same files; Codex login readback PASS. Global native authentication was not regenerated or committed. A home-launched Codex CLI now defaults to projects with HOME as an additional writable root; existing project working directories are preserved. Hidden aliases remain visible when hidden files are shown.
- Vaultwarden data migration now PASS on the real host: stopped writers, same-filesystem move to projects/infrastructure/vaultwarden/data, updated private envs/native backup units, same Compose project/image/network, mount and alive health verified, prior backup activation restored. Temporary migration backup removed. Old visible vaultwarden-data directory is gone. No Drive reset/resync, credential rotation, boot mutation or forced reboot.
-76 managed source/config links now include8 EasyEffects presets, audio policy and service. Standard native ~/.config, ~/.local, cache and security identities keep their owners. helpme is shortcut-only with actual Openbox bindings, physical keyboard labels and Super naming. Copilot + letter hides firmware-supplied Super/Shift; standalone Copilot and Super + Copilot are listed. X11 names and internal observer commands are absent. Every visible operator script supports help and --help without starting a provider. Scripts own their detailed manuals; audio help records device evidence, implementation, limits and usage.
- Playback cutover: existing OEM Dynamic/Balanced converter preset reused with its defaults and final limiter, rather than custom widening. Headphone spatial uses installed KEMAR +/-30deg converted to measured four-path LL/LR/RL/RR IR, with final limiter and no invented KZ EQ. EasyEffects owns DSP/routing/autoload; native route descriptions (not port IDs) are used. Unknown endpoints stay flat; audio refresh registers a newly connected headset. Metadata pins generated assets and converter source. No custom routing worker remains.
- Conversation ANC uses EasyEffects built-in RNNoise, standard model, VAD OFF, no extra gate, wet65% (remaining35% original background). AI audio/mic/received controls and recovery behavior are independent from tuning/flat. Production ai audio on/status/off/status PASS; restored OFF after testing. Native F9/F9/F10/F10 dispatch PASS with physical input gain preserved. Synthetic isolated native EE/PipeWire/WP loads true-stereo HRTF and reads RNNoise controls; real graph routing PASS. No personal audio or hardware microphone was recorded.
- Verification: final native update/cleanup/info all exit0. Post-update isolated native audio proof PASS;21 CLI,10 maintenance,19 real-rclone MYPC,4 wireless-discovery,7 VPN/Drive and7 read-only feature-status checks PASS. At code1d0154cbfee71cb5c24bcf3edfa59f1853effb31, Ephemeral guest CI43548895525 and Update PC CI43548895495 PASS. MYPC CI43546241967 PASS. Source/config publication completed one file per commit as Asyraf with Enliani co-author. Closing proof/CI records remain in the private maintenance state directory.
- Initial cache cleanup PASS:13,075,079,168 ->4,921,569,280 bytes;8,153,509,888 bytes reclaimed;6 matching yay archives retained. Real recovery generations, installed runtimes/models, profiles, private state and native identities retained. Historical recovery GREEN is shown with source/package matching and is not reused as proof of the changed generation.
- Access boundary changed: full native host sudo, GitHub HTTPS and user/system buses are now available. Earlier sandbox denials were environment limitations, not broken host credentials. No extra operator CLI round trip is required for native maintenance.
- CI policy reconciliation: current installed official chatgpt-bin is retained by the explicit current-workstation capture request; configured signed vendor repo is captured. Historical AUR chatgpt-desktop and retired hotkeys remain excluded. Native means configured pacman repositories, not exclusively Arch core/extra.
- Native packages updated: linux7.3.4.arch1-1 and linux-lts6.18.63-2 installed, plus the selected repository/AUR upgrades. Running kernel remains7.2.15-arch1-1. The first native pass correctly reported PARTIAL when the running kernel module directory disappeared after upgrade; NumberPad was affected. Restored ONLY that exact module subtree from the official signed linux7.2.15.arch1-1 archive, without kernel downgrade or boot writes. Native uinput and user NumberPad verification then PASS. Installed stock kernel-modules-hook and enabled its package-owned cleanup for future boot; no forced reboot or automatic GREEN attestation.
- NEXT: one operator manual acceptance batch: subjective speaker tuning/flat, actual jack/AZ15 spatial, conversation ANC, F9/F10, H/G and normal UX. Broader helpme explanations and the unused Super+A/AppFlowy binding are deferred; Orca was stopped while its binding was retained. No engineering blocker remains in this workstation-maintenance delivery. Full fresh-machine/client restore parity and physical cross-network handover remain unproven; do not call the changed kernel generation GREEN before its actual proof.

- Copilot + G regression CLOSED: old MYPC local paths and failed-job status blocked the shortcut after home consolidation. Owner now maps seven existing pairs into three home roots, excludes independently owned child subtrees from parent pairs and preserves byte-identical accepted listings/original history. No resync/force/new Google IDs. Native dry-run7/7 with zero delete notices, real normal sync7/7 and dispatcher ON/OFF/ON PASS; timer and watcher restored active.
- Copilot + H native proof PASS: existing KDE-bound phone retained its ADB trust; operator supplied the current connection endpoint after enabling Wireless debugging. Real dispatcher ON/OFF passed and original OFF was restored, with no personal recording. Native Avahi was installed but inactive; enabling it restored both Avahi and ADB mDNS discovery. Native providers recovered the correct paired endpoint from a simulated stale saved IP/port, without switching the actual Wi-Fi.4 isolated tests cover changed port and rejection of unrelated/untrusted phones. Real cross-network handover remains a physical/manual observation, not claimed from simulation.

- Task closure: temporary worktree/live backups, bundle, pending staging, private audio source/build copies, signed-kernel download staging and synthetic proof temporary directories removed. Small native proof/publication logs remain outside Git. Real recovery generations, MYPC histories and the exact signed prior-kernel archive are preserved. Final clean-HEAD CURRENT capture is not a GREEN attestation.

- Last operator correction CLOSED: inspected the actual UM3406GA keyboard diagrams/legends (ASUS E26502 p15/p40). Generic next/previous/play-pause bindings are omitted from built-in-keyboard helpme; Super/Copilot, printed F numbers, letters and arrows remain. No replacement music shortcut was invented. Read-only PC health now distinguishes USB and Wi-Fi mirroring. Document portal recovered through its native user service; recorded/reset the stale11November OLED diagnostic after current source/panel API PASS, preserving session OFF. hp off recovered stale USB state without recording a phone. Final system/user failed-unit lists are clear. OCR still explicitly reports its pre-existing missing xfce4-screenshooter provider; availability of that extra feature is not claimed.

## COMPLETED five-domain recovery programme — 12 November 2026

- Operator-selected five domains are **5/5 accepted**. The domain programme is closed, not a claim that the entire workstation is GREEN. Live/personal recovery evidence and independently user-attested secrets are distinguished.
- Domain1 ext4 two-generation/TPM recovery: Issue #367 CLOSED. Follow-up #383 verified the actual updated-kernel boot on 12 Nov: Linux `7.2.15-arch1-1`, both UKI contents/PCR signatures and canonical boot inputs, owned firmware entry, owned and automatic TPM unseal, 11 selected runtime helpers and native update-pc preflight all PASS. Operator confirms SSD unlocked automatically on this boot. CURRENT recovery manifest `13285a4ef2e2cf60334c46f96921cb859e282bddb897bddf8c776ef456189669` is now GREEN at clean native main `322f2731fd70748943768ffe280aae87c871f5bd`; PREVIOUS-GREEN `199b542d8a5a28fa32bc36dee742db0eafb52b8f09ff385e2ae0766183baa87b` and both immutable proof hashes remain valid. Proof: `~/.local/state/arch-blueprint/recovery-followup-383/acceptance-*.json`. No boot/LUKS/key/package changes or extra reboot; full fresh-machine reconstruction and missing offline package artifacts are not certified by this boot proof.
- Domain2 MYPC two-way Google Drive: Issue #371 CLOSED; all seven folder pairs native synced and archive-before-delete/Trash tested PASS. Preserve root ID/listings/receipts/history; never blindly resync or reinitialize. Operator updated the requirement later on 12 Nov: MYPC auto sync must run in both AI and default modes, while Vaultwarden auto backup and other AI extras remain AI-only. MYPC watcher/timer still have manual controls via ds.
- Domain3 Vaultwarden change-driven encrypted snapshots: Issue #374 CLOSED, PR #375 merged; native worker/tests/actual deployment PASS, backup checker installed; the existing work-mode policy stops automatic backup and maintains manual backup. No old ciphertext or live data changed by Domain4.
- Domain4 independent Google-first recovery: Issue #376 CLOSED as completed, PR #378/380 merged. On 12 Nov operator CLI: 4/4 isolated recovery tests PASS; `GOOGLE_RECOVERY_ROOT=PASS`, `FRESH_VAULT_SNAPSHOT=ENCRYPTED_AND_OPENABLE`, `PASSPHRASE_SEAL=VERIFIED`, `CLOUD_READBACK_AND_DECRYPT=PASS`, `DOMAIN4_CLOUD_KIT=PASS`; Google My Drive `ArchBlueprintRecovery/v1/20261112T004757Z-7df34631ba1d` contains complete ciphertext kit outside seven MYPC folders. Operator explicitly confirmed independently saving Gmail address, Google password, unused eight Google 2FA backup codes, and new passphrase (without disclosing values). Restorer is bundled and does not require private GitHub access. Snapshot is point-in-time; **fresh-device full Vaultwarden client restore remains untested**, so not independently VERIFIED end to end.
- Domain5 repo-consolidation evaluation: Issue #381 CLOSED as completed. Inspected current GitHub metadata and owner README: `arch-blueprint`, `vault`, `arch-credentials` are ALL CURRENTLY PRIVATE; Blueprint is intended to become public only after an explicit separate review. Accepted conclusion: **KEEP ALL THREE SEPARATE**; Blueprint owns publishable configuration/source, vault owns encrypted backup snapshots, arch-credentials owns private recovery inputs. No merge, transfer, key rotation or visibility changes. Full risk/decision in `docs/40-repository-boundaries.md`.
- Security note: original raw age private identity exists within private `arch-credentials` Git; encrypted snapshots and the opener are both accessible under the same GitHub account. Separate repo visibility does not prevent exposure after a full account compromise. Existing off-GitHub Google recovery kit reduces dependency on that account for emergency access but does not erase preexisting key exposure; historical secret/permissions audit is required before *publishing* Blueprint, and any key rotation/history rewrite requires operator approval.
- **NEXT recovery follow-up**: complete independent fresh-environment Vaultwarden recovery verification, preserving the live server, data, keys and histories. CURRENT's updated-kernel proof is closed; do not rerun it. A future public Blueprint visibility change requires current-tree AND history privacy review and separate explicit authorization. Reconcile stale private README recovery instructions with the Google kit before relying on them. Existing raw-key confidentiality risk requires an explicit separately approved key/history plan; never rotate automatically.
- Completion: **5/5 original domains accepted**, with CURRENT recovery baseline GREEN on the updated kernel. Full fresh-device/client restore remains unverified. Subsequent meaningful commits must retain authentic Liya publication plus Asyraf co-author trailers; do not rewrite merged history to retrofit missing trailers.


## Current execution checkpoint — 10Nov2026

- Operator mandates simple/precise/fast work: standard Linux providers first,
  install/integrate/basic-check/move on; early questions only for actual preference
  conflicts, external inputs or safety boundaries. Rule persisted in AGENTS.md.
  Avoid re-auditing known facts or excessive tests for ordinary package installs.
- Progress ledger BEFORE evidence reconciliation:645 classified rows;452 marked
  implemented/tested (70.1%),444 deployed (68.8%),361 verified (56.0%). Earlier65%
  was an engineering estimate, not a measured final percentage. Several new
  native proofs are not mapped yet. Never label this READY or user-accepted.
- TaskFirst repaired/deployed: pending cleanup graph exactly matched the allowed
  post-delete journal state, so existing strict recover succeeded. Added guarded
  ExecStartPre recover and bounded Restart=on-failure (3/60s,5s delay). Ownership
  checks unchanged.9 native namespace cases PASS including interrupted cleanup;
  native active/readback/systemd-analyze PASS. Backup taskfirst/deploy/backup.50mvtaer.
- Wi-Fi Smart repaired using native NM property: ConnectivityCheckAvailable=true
  but ConnectivityCheckEnabled=false in NM internal state dated9Nov. Existing
  accepted baseline required the checker enabled. Held the optimizer, restored
  native property, refreshed per-device validation FULL, then restored the gate.
  All8 assets/receipt match, user timer ACTIVE, native worker SETTLING.74 V2 tests
  PASS. No connection activation/forced handover. Private rollback property record
  ~/.local/state/arch-blueprint/capability-delivery/wifi-connectivity-before.json.
  Read-only proof /tmp/wifi-native-proof-4l6ac94x/proof.json; no eligible cached
  alternative observed, so real handover is not proven on this network.
- OLED verify reporting corrected to6/6; runtime and6 owned assets PASS.
- Aggregate host verify: boot content/TPM policy,5 source packages and input PASS;
  stops at KNOWN unrecovered encrypted SSH key, not a newly discovered regression.
  Operator previously does not know its passphrase. Preserve key and disabled
  autoload; native GitHub HTTPS works. Do not repeat credential recovery probes
  or rotate credentials. Independent gesture/fokus/audio/camera/OCR/captions/
  TaskFirst verify all PASS (/var/tmp/blueprint-priority-components.json).
- Bluetooth native controller enabled for operator-requested device pairing.
  First numeric-comparison attempt timed out waiting for chat; no pairing PASS.
  A temporary local confirmation probe was stopped during workflow discussion.
  No phone payload/content read; KDE/phone integration remains deferred. Actual
  pairing/stream proof is external/manual, not a blocker for installing defaults.
- NEXT: finish standard utility/security support, reconcile new proof and scope
  into the existing matrix, publish focused one-file commits, then finish only
  actual remaining feasible engineering. One final operator checklist; no forced
  reboot, no locker and no AI chat/search/image-edit integration.

Earlier sections below are dated evidence/history; this checkpoint and latest
explicit operator decisions supersede stale pending/next-step statements.

## Operator optional-feature decisions — 10Nov2026

- Printer/scanner: optional/noncritical, prepare standard native support only.
- PC voice control: interesting, EXPERIMENTAL and OFF by default; not a stable
  foundation acceptance blocker. Never interpret arbitrary dictation as commands.
- AI image editing: explicitly EXCLUDED, alongside AI chat and AI search.
- VM/RDP and screen reader were unfamiliar to operator; explained briefly.
  Standard native tools may stay optional; no guest OS or remote-access server
  rollout requested. Do not spend foundation time building these subsystems.
- Continue foundation first, then daily AI; phone integration deferred explicitly.


## ACTIVE foundation priority — 2026-11-10

- Latest operator instruction: first Wi-Fi Smart, Bluetooth connection, battery/
  power and OLED; next daily AI (Win+H/camera/mic/speaker); phone integration and
  uncommon extras later. User explicitly says defer KDE/phone preparation now.
  Do not request USB/phone steps again during foundation work. Optional-feature
  preferences are answered in the section above.
- Efficiency instruction remains: direct bounded execution/testing for simple
  reversible work, early requests only for actual external inputs or real
  preferences. No per-feature acceptance; one final report/checklist.
- Win+H is now DEPLOYED after17 private native tests including real speech,
  stationary noise rejection, focus guard, Escape cancel, SIGKILL cleanup and
  binary/text clipboard/history preservation;26 units PASS. CPU WebRTC VAD+
  Whisper, local memory only. No automatic microphone listener. Six guarded CLI
  updates (captions/ai/hp/baca/fokus/cast) and RC Win+H applied through existing
  owners; canonical/live/workflow receipt MATCH592bbd614c9372c6ce909713e97fb55688a7cb82366a79682f2491f7bf410644.
  Backup before-voice-hub-neqdjrvr; RC rollback.pending.r0ntHX. Sources still need
  one-file commits/publication. Physical dictation quality acceptance pending.
- Phone native pairing is saved (D-Bus isPaired=true, type=phone), reachability
  became false after earlier reachable observation. No phone data/content read.
  hp hub/sms source and native UI available,15 regressions PASS. android-udev
  installed; add native manifest. Peer setup/testing is explicitly deferred now.
- Foundation probe: OLED live renderer ACTIVE and source/receipt matches6 assets
  (verify output still hardcodes5/5, correct report only). Battery native boot
  default is100%/balanced, display-off3min/suspend30min, EPP balance_performance;
  current42% discharging and limit100 is consistent with that existing per-boot
  rule. Prior80% was manual previous-session choice, never blindly restore it.
  Bluetooth daemon active, AutoEnable=false by accepted intent, radio OFF and
  no paired accessories; platform/adapter rfkill entries are separate. No device
  connection can be claimed without an actual accessory.
- Wi-Fi initial inactive result used WRONG SYSTEM manager; canonical units are
  USER units. Correct user-unit/feature query next, no force activation based on
  that false alarm. NM connected:full, current network outside configured home
  pair; preserve scoped/trusted connection intent and avoid forced handover.
- Real defect: root blueprint-taskfirst.service failed07:04 after route churn,
  reason foreign/drifted qdisc/filter/interface; recover also refused takeover.
  Read actual ownership/state/qdiscs before repairing. Never delete foreign TC
  state or restart in a loop. This is now the next foundation causal boundary.


## ACTIVE capability delivery scope — 2026-11-10 06:04+07

- Latest operator steering: continue autonomously to finished delivery/report,
  then operator tests camera/mic/etc individually. No per-feature acceptance
  requests during engineering. Keep full original mission except explicit
  exclusions: no AI chat and no AI search. Focus AI on Win+H-like voice typing
  into the current application, camera effects, microphone/speaker noise
  processing, captions and practical integrated capabilities.
- Workflow correction requested by operator: execute straightforward reversible
  changes/tests directly, ask early for actual external data/actions, reserve
  analysis for decision-bearing risk/behavior. Avoid long hypothetical branches.
  External KDE Connect install/pairing was requested asynchronously; official Play
  link/instructions sent, native PC hub opened. Pairing now reachable1 on10Nov;
  no notification/SMS/clipboard content was read or sent by the agent. Phone model/
  Android version remains unknown; obtain it when needed for actual debugging.
- Voice noise defect: a deterministic16s stationary noise input caused raw
  Whisper to hallucinate words. Added native WebRTC gate via libfvad-blueprint
  1.0-1, pinned99fd86bbb8093a8d0433db3da1d8959c1682adcc, source SHA256
  b62df9d1e1dac51b64f508f259952a6430808c095766d3d0bb650c8425763cf5.
  Native upstream make-check PASS, installed30KiB. Real gate sees only7/1600
  voiced10ms noise frames (reject), accepts public JFK speech; require200ms
  speech before ASR. Same gate covers captions, legacy8s clipboard and global
  voice. Added as fifth local PKGBUILD in existing source package coordinator.
- Global voice pre-VAD native suite16 checks PASS, source not yet deployed.
  Found/fixed a Finish shutdown pipe deadlock: pw-record reader must keep draining
  while shutdown/finish discards new audio. Added base64 placeholder safety
  regression and real Unicode/multi-MIME paste proof PASS;26 unit tests PASS.
  Post-VAD full native suite is rerunning under private DBus activation env and
  X11/PipeWire. A failed negative fixture contained JFK speech because default
  sink changes also moved the earlier public player; corrected fixture pauses
  ALL its own ffmpeg players and drains buffered speech before testing noise.
  Current log /var/tmp/blueprint-global-voice-vad-native.log. Do not claim post-VAD
  global voice deployed/PASS until this finishes. No physical mic was recorded.
- Phone hub source now adds hp hub / hp sms to open native KDE Connect UI only,
  no automatic pairing or send action.15 regression tests PASS. Native cast with
  corrected private /tmp isolation PASS6 lifecycle checks, proof
  /var/tmp/cast-native-03rlawm2. No host socket/capture/network change.
- Additional steering: operator emphasizes Windows-like Android integration:
  notifications, clipboard, screen/control and internet sharing. Keep one final
  pairing/phone-permissions checklist after host software is ready. KDE Connect
  native daemon/CLI available, current device count0 (no trusted pair). Provider
  plugins include notifications/clipboard/share/SMS/telephony/SFTP/remote input.
  Never send a test SMS/message/notification to a real contact or trust unknown
  LAN devices automatically. No phone content has been read.
  Existing hp on/off is USB scrcpy with private adb server, native clipboard
  autosync disabled to avoid competing with KDE Connect, audio stays on phone.
  Complete native hub/workflow integration and classify real peer constraints.
- Do not implement local chat/semantic search or Recall/search-timeline agent
  merely to increase coverage. Preserve existing accepted browser/Codex workflow;
  excluding new chat/search is not permission to remove existing working tools.
  Qwen/Nomic downloads are unused task cache, not deployed user features.
- Current dictation is only a foreground8s-to-clipboard path. It does NOT yet
  satisfy global Win+H typing. Implement a bounded on-demand session with a
  nonfocus-stealing UI/hotkey, chosen native/AI mic, guarded focused-app output,
  explicit stop/cancel, no auto-enter, no persistent audio/transcript, and native
  tests against public audio in private X11/PipeWire. Preserve clipboard/defaults.
- Known baseline issue remains OLED startup: Picom package XDG autostart starts
  an ordinary compositor after Openbox, conflicting with the existing canonical
  OLED renderer. Fresh probe also reports incomplete eDP identity/transform/
  filter; distinguish transient snapshot parsing from compositor ownership.
  Repair accepted OLED lifecycle using native autostart ownership, not a new
  compositor or desktop. Abstract-socket source fixes await guarded deployment.
- NPU examine after fresh login PASS with installed memory limits. Actual NPU
  workload remains unproven; source package contains unused wrong NPU3 archive.
  Correct provider artifact/path, or classify genuine driver/model constraints.
- New proof06:22: corrected amdxdna-vtd-blueprint to20261109.2e3c5ce-2,
  exact Strix archive66826978bytes at pinned public VTD2e3c5ce. Git blob
  94b91299a6a8896d49716594f3a29ece56d3e7d5, SHA256
  1d3a9b2195619c40e5e9303d61a0c399385ba178cff29482d8d3aa861f4af35d.
  Installed at native XRT-selected /usr/share/xrt/amdxdna/bins/xrt_smi_strx.a;
  old wrong NPU3 file removed by native package upgrade. Real UID1000 GEMM PASS,
  vendor report51.0TOPS, Default power mode unchanged. Trace proves /dev/accel
  I/O. Logs in ~/.local/state/arch-blueprint/capability-delivery/proof/npu-gemm-strx.*.
  This proves a diagnostic accelerator workload, not NPU-backed ASR/RNNoise.
- OLED live repair deployed: canonical native Picom autostart Hidden override
  prevents a duplicate compositor; initial missing driver metadata is retried
  for at most12sec without guessing identity. Old ordinary Picom stopped by
  exact pidfd, existing OLED renderer restarted through its native owner.
  _session ACTIVE, same eDP geometry/DPMS/preferences.55 regressions PASS.
  Installation receipt now owns6 assets; old receipt shapes remain accepted.
- Global voice source implemented but NOT DEPLOYED/VERIFIED yet: Win+H toggle,
  on-demand nonfocus GTK indicator, VAD-separated utterances/local Whisper,
  Escape cancel, focus/source/session guards and native CopyQ MIME restore.
  First native paste proof PASS with GTK and binary/text clipboard preservation.
  Full private caption/global-voice suite is currently running; log
  /var/tmp/blueprint-global-voice-native.log. Do not claim this Win+H flow READY.
- Retired only newly installed llama-cpp (no reverse dependencies). ggml remains
  owned by Whisper and optional Vulkan backend. Added python-xlib for scoped
  Escape handling; no new input daemon/uinput permission. Qwen/Nomic unused cache
  remains outside runtime; no local AI chat/search implementation is planned.
- NEXT: deploy global voice typing and repair OLED lifecycle, then reconcile
  capability inventory/exclusions and finish in-scope implementation/runtime/
  regression proof before the one final operator report. Boot actual proof
  waits for the next voluntary reboot; do not force one or reintroduce a locker.


## ACTIVE boot/lock recovery — 2026-11-10 05:22+07

- Operator explicitly rejects i3lock and authorizes all changes necessary for
  Blueprint boot and SSD automatic unlock. This supersedes the prior boot/LUKS/
  TPM approval block for this repair. Do not ask for that authorization again.
  Do not add another screen locker/autolock substitute. Existing password
  recovery must remain. No disk formatting, TPM clearing or credential rotation.
- i3lock and xss-lock REMOVED through pacman; packages no longer present.
  Removed Win+L binding in canonical/live RC via existing pilot, apply/post-apply
  PASS; Openbox reconfigured without ending the session. The earlier xss-lock
  startup was already rolled back in canonical/live shared startup. No replacement
  locker added. RC removal rollback.pending.kb1WT6 is private deployment state.
  Mission inventory marks the rejected lock feature OPERATOR_EXCLUDED.
- Deployed explicit native boot owner: desired/host/zenbook/boot/reconcile.py and
  native mkinitcpio/ukify templates. Current root identity was discovered, mapper
  frankenstein-root preserved. No user data/root mapping/partition changed.
  Both native initramfs images and UKIs built successfully for linux7.2.14 and
  linux-lts6.18.60. Actual PE kernel/initramfs bytes, root/TPM command line,
  cryptsetup+TPM+PCR-phase dependencies, four signed PCR policies and recomputed
  policy digests PASS. TPM CRB is built into both kernels, not a missing module.
- Real SSD passphrase validated against original slot0 (first local input failed
  before mutation; second succeeded). New systemd TPM2 token0 / keyslot1 enrolled;
  original password slot0 retained. Passphrase only traversed a local masked
  dialog and anonymous memory file; never command arguments, disk keyfile or Git.
  Policy: static SHA256 PCR7 plus future PCR12=zeros for direct UEFI/no external
  arguments, signed SHA256 PCR11 for actual UKI boot phases. Root private policy
  key /etc/kernel/pcr-private-key.pem0600; public key/signatures embedded by ukify.
- BOOT PROMOTED: firmware entry0000 named Arch Blueprint directly loads
  /EFI/Linux/arch-linux.efi. BootOrder0000,0003,0002,0004,0005,0006; timeout0.
  Existing UEFI OS0003, Windows residual entry and native recovery entries kept.
  Fallback systemd-boot selects arch-blueprint.conf with timeout0 and LTS entry.
  Main/LTS direct UKIs and ordinary native initramfs recovery coexist.
- Native boot verify and unchanged-input reconstruct PASS (read-only replay,
  no image rewrite). Five recovery/ownership regressions PASS. Real TPM fixture
  four checks PASS on a TEMPORARY REGULAR-FILE volume: signed enrollment/unseal,
  tampered signature refusal and original password recovery. No real-root format
  or PCR reset/extension. Root policy enrollment configured for the NEXT boot;
  actual direct boot / automatic root unlock remains UNVERIFIED until that boot.
  No forced reboot. Do not report that a real unattended boot already passed.
- Secure Boot remains OFF as inherited, firmware Setup Mode OFF, no sbctl keys.
  TPM policy signatures are not a restored Secure Boot chain. Earlier pre-install
  signed UKI/Secure Boot claims are historical; docs60/42 now distinguish this.
  Do not enroll/replace firmware trust keys blindly or pretend Secure Boot ON.
- Native private rollback: /var/lib/arch-blueprint/boot/before-1r0wrk3d includes
  original config/firmware listing and root0600 LUKS header backup. Existing owner
  receipt /var/lib/arch-blueprint/boot/current.json. Explicit boot rollback refuses
  drift and restores files/firmware selection without overwriting a header or
  wiping the password slot; its contract retains the added TPM token explicitly.
- Earlier desktop additions are LIVE: launcher/clipboard/settings/notification/
  accessibility/remote keys and CopyQ. Accepted direct-Mod3 Copilot bindings kept;
  old nested keychain regression rejected. Lock startup/binding exceptions above
  supersede prior prepared/live statements. No app preference acceptance claimed.
- Remaining mission is NOT READY: NPU actual GEMM, local Qwen/Nomic integration,
  feasible AI/accessibility/security/utility gaps, inventory reconciliation and
  baseline lifecycle proof. Operator has rebooted twice since earlier evidence;
  temporary logs/source clones under /tmp may be gone. Reuse permanent receipts.
- Known baseline issue pending repair: old native cast test shared filesystem
  /tmp across net/PID namespaces, unlinked an X pathname and interrupted OLED.
  Openbox stayed usable through abstract socket; operator reboot superseded that
  path issue. Test now mounts private /tmp and keeps proof in /var/tmp (rerun
  pending). OLED/baca/fokus source abstract-peer fallback has52 OLED regressions
  PASS but is not yet deployed. OLED fresh-session compositor conflict also needs
  causal verification; never claim it GREEN from the earlier restoration alone.
- NEXT: publish canonical boot/lock repair and its exact proof/limits; continue
  authorized safe baseline repairs and capability mission. Actual boot proof is
  the next voluntary operator reboot, not a new approval/acceptance round.


## ACTIVE Windows capability delivery — 2026-11-09 23:42+07

- Mission: all feasible w11 seven-domain capabilities in this running Blueprint,
  preserving Openbox/X11, preferences and native owners. Routine reversible
  implementation/deployment is authorized; no disruptive reboot or disk/boot/
  LUKS/Secure Boot/TPM/credential changes. Final operator acceptance only.
- Source: w11 commit509c37ac441434cafa44e6e37e9abdbb63ba9171,
  /tmp/blueprint-w11-reference. Blueprint base8c4f77d, branch
  feat/windows-capability-delivery-20261109, Issue364 and draft PR365.
  Explicit relevant ports only; main pc/OLED/wallpaper/MYPC/backup retained.
- This checkpoint supersedes earlier in-progress package/deployment statements.
  Native manifest175/175 installed; core27 and utility163-package transactions
  completed. scrcpy5, Whisper1.9.5, OCR, XRT, accessibility, KDE Connect, CopyQ,
  Remmina, QEMU, CUPS/scanning, Recoll, fwupd and Vulkan llama.cpp are installed.
  Native source-built qrcp, MediaPipe and patched GNOME Network Displays are
  installed. foreign.txt retains six genuine AUR packages; local PKGBUILDs are
  coordinated by the existing host reconciler (source_packages), not AUR names.
- Twelve capability CLIs plus bat are materialized with guarded before hashes;
  canonical/live receipt refreshed after deployment. Accepted Proton shortcut
  implementation was matched to its source branch and ported with19 PASS tests.
  Existing private VPN profile/credentials unchanged. Battery80%, balanced,
  EPP balance_performance retained; bat power1/2/3 adds coordinated transitions,
  13 regression tests and native no-op power2 readback PASS.
- Native proof PASS: OCR6 private-X11 plus6 scene checks; OEM audio9 private
  PipeWire checks; Android13 private-X11 lifecycle plus isolated real adb/scrcpy;
  qrcp13 loopback/QR/HTTP checks; captions/dictation12 private PipeWire/X11 checks
  using public JFK sample; MediaPipe eye5 public-portrait checks (median12.42ms,
  p9513.02ms). No user media or physical quality acceptance is claimed.
  ai speaker ON/status/OFF preserves native defaults; CPU RNNoise only.
- Owned Picom/OLED restoration ACTIVE, camera broker restored with blur ON/IDLE,
  framing/eye OFF. No image saved. TaskFirst enabled/active; native ownership8,
  controlled congestion5 and focused feedback/worker18 tests PASS. Retry deadline
  defect fixed/deployed. WAN ICMP outages cause bounded bypass/retry; no real-WAN
  performance improvement claimed. User/system failed units were zero.
- Radeon VA-API real encode/decode30 synthetic frames PASS. Vulkan0 reports
  AMD Radeon840M/RADV GFX1153. Local Qwen download is resumable/in progress:
  ~/.cache/arch-blueprint/local-ai/Qwen3-0.6B-Q8_0.gguf, pinned upstream revision
  and hash in /tmp/blueprint-local-model.json; do not restart partial blindly.
- NPU: native device0000:64:00.1, XRT Gorgon Point3, firmware1.1.2.64. Default
  memlock8MiB caused mmap64MiB/EAGAIN; bounded256MiB still-UID1000 examine PASS.
  Canonical PAM memlock and user@1000.service limit installed/readback PASS;
  existing processes retain old limits until future login or per-process update.
  GEMM has NOT passed. Runtime trace selects xrt_smi_strx.a under
  /usr/share/xrt/amdxdna/bins. Initial NPU3 data package was the wrong artifact/
  location and is unused; replace it with exact pinned Strix runtime archive,
  then prove actual workload. Selective VTD checkout currently fetching archive/
  strx at2e3c5ce2cc7c1d3801df837b8b1089142783c2f1. Never claim driver=acceleration.
- Utility firmware package hooks regenerated linux/linux-lts initramfs and ran
  sbctl hook, contrary to the earlier pre-transaction expectation. Both builds
  succeeded; dm-crypt and systemd-cryptsetup/generator are included. Active
  frankenstein.conf and LTS recovery entries, kernel files and bootloader configs
  unchanged; /boot/EFI/Linux remains empty. No boot/LUKS/Secure Boot/TPM config
  changed. Actual reboot remains final operator acceptance, never force it.
- Inventory docs/34-windows-capability-delivery.json:645 defined source table
  rows,645 classified, contexts/duplicates are not unique achievements. Mapping
  remains interim (90 IMPLEMENTABLE_PENDING after one operator exclusion).
  Earlier user percentage~56% was provisional verification coverage, NOT READY.
  USER ACCEPTED remains false for this mission.
- Prepared but NOT LIVE: nonconflicting launcher/clipboard/lock/settings/capture/
  display/notification bindings and xss-lock/CopyQ startup. Native GUI proof and
  guarded deployment remain. Current native cast test uses private namespaces.
- Remaining engineering: finish NPU artifacts/workload, local AI/semantic and
  other feasible AI/accessibility/utility gaps, desktop integration, matrix,
  regression/lifecycle/review/publication. SSH encrypted key/passphrase and login
  keyring remain external credential boundaries; do not change auth or silently
  enable unverified autoload. Peer pairing/receiver, proprietary licensing,
  hardware limits and hibernation/boot safety boundaries must stay explicit.
- Rollback: ~/.local/state/arch-blueprint/capability-delivery/current-backup
  points to private before snapshot with hashes/modes/absence. Camera/OCR/captions/
  TaskFirst have existing owner backups. Original mirrorlist restored exactly;
  bounded HTTP1 pacman downloader exists only in a private task config. Test logs
  /tmp/blueprint-capability-tests. No raw private evidence belongs in public Git.
- NEXT: correct NPU archive and run real GEMM, finish native cast proof, deploy
  desktop after isolated GUI validation, finish local AI and reconcile pending
  rows. Do not stop at audit/PR or report READY while feasible work remains.


## ACTIVE recovery checkpoint — 2026-11-09 (post-Windows reinstall)

- GOAL/PHASE: full Blueprint workstation recovery on UM3406GA. FIRST FRESH
  RECONSTRUCTION IN PROGRESS; final proof pending. Operator wants reboot → login
  as asyraf → startx → normal Blueprint workflow. Routine bounded recovery is
  authorized. No OS reinstall/data deletion or boot/LUKS/UKI/Secure Boot/boot-TPM
  changes. Separate explicit approval was granted ONLY for SSH TPM credentials.
- AUTHORITY: sections below the historical divider describe the PREVIOUS install;
  reuse as intent/reference, never as runtime GREEN on this installation. Current
  manifests override old counts. Repository /home/asyraf/arch-blueprint is canonical.
- LOWERCASE MYPC DECISION9NOV: operator clarified the apparent missing-folder
  interruption: home folders were renamed to lowercase. Sync ONLY media, music,
  pictures, documents, videos, downloads and templates, both ways. Other home
  directories (including projects/bin/arch-blueprint/go/vaultwarden-data and
  desktop/public) are outside this scope. This supersedes the original3-folder
  capitalized selection and resolves the pending folder-location question.
  Native XDG preferences now use the operator's lowercase desktop/downloads/
  templates/public/documents/music/pictures/videos/projects paths; projects is
  an existing preference, not an additional sync target. Setup records/installs
  this canonical file and the new helpers/units. Native xdg-user-dir readback PASS.
  Drive root MYPC keeps its exact existing ID. Renamed3 children IN PLACE with
  IDs preserved; added music/pictures/videos/templates and read back all7.
  Folder ID mapping: docs16. Old capitalized receipts/listings remain retained;
  transition snapshot before-lowercase-seven-20261109T020020Z under MYPC state
  contains old3 pair states, XDG preferences and before/after Drive metadata.
  Changed endpoint names require explicitly initialized new lowercase pairs;
  normal runs still never auto-resync. Native7-pair init PASS09:05:28+07;
  Drive connector observed the access marker in each of the7 children.
  Eight real-rclone isolated tests PASS, including bidirectional data on every
  selected pair, excluded home data, legacy-state retention and the existing
  marker/deletion/history/init guards. Missing LAST selected folder also stops
  all pairs before marker writes. Previous13 unchanged Xauth/Tailscale/backup
  tests reused,21 relevant isolated tests total. Normal native run PASS09:06:39+07,
  Result=success/ExecMainStatus0; timer and recursive watcher active again.
  Canonical/live helper, watcher, units and XDG config are the new seven-folder
  scope. Installer backup install.xW3wVJ. Publication: Issue361/PR362.
- BOUNDED POWER OBSERVATION9NOV08:51+07: native docker stats0.00% CPU/~55.77MiB
  for idle Vault. A12s CPU delta observed tailscaled0.809%, dockerd0.046%, local
  watcher0.0% of one core while Drive was blocked on the earlier path mismatch.
  Battery sample8.205W discharge/67.020Wh full is whole-system power, not
  per-service attribution. No controlled ON/OFF battery comparison was run;
  no battery/scheduling policy change was requested or applied in that question.
- IDENTITY: UID/GID1000:1000, wheel, usable password; sudo canonical NOPASSWD
  root:root0440 and visudo/native sudo PASS. Old later wheel PASSWD drop-in
  overrode it; now retired with backup. Native hostname/static readback now
  zenbook per operator correction8Nov. Compact canonical/live Bash prompt
  renders asyraf@zenbook$; existing3 X11 aliases preserved (see below).
  Original boot/storage identifiers were deliberately preserved.
- REUSED PROOF: native manifest137/137; shell, Neovim config, Alacritty, wallpaper
  and37 CLI/config/assets from preceding recovery. Native package proof remains
  applicable: no manifest package removed. All6 AUR targets now installed:
  brave-bin1:1.99.55-1, debtap3.6.3-1, howdy-git r592.d3ab993-1,
  pamtester0.1.2-4, python-dlib20.0.1-2, yay13.1.0-1. AUR PKGBUILDs/install
  hooks reviewed, source checksums passed, makepkg as operator/pacman install.
  Dlib's provided CPU-only build switch selected; CUDA not installed. Generated
  debug companion packages were not promoted as desired intent or auto-removed.
  Latest Tailscale clarification adds native package138. Operator installed
  tailscale1.104.5-1 from Arch with native signature/hooks PASS; original137
  package proof is reused. Native age1.3.2-1 and sqlite3.54.1-1 ownership also
  proven and promoted as restore dependencies; native manifest reached140 installed
  intended packages. Native inotify-tools4.26.270-1 added9Nov for recursive
  local sync events; signature/hooks PASS, manifest now141 installed targets.
  No full system upgrade was performed.
- DESKTOP PASS: rc.xml exactly canonical, reconfigured current :2; autostart via
  guarded pilot with receipt MATCH; shared startup installed. Regular .xinitrc
  recovered with local backup/native install (old pilot supports symlinks only),
  now exact canonical → existing canonical openbox-session-start. No session
  terminated: original :0/:1/:2 all retained. Frankenstein sync/first-boot units
  disabled; custom menu retired to backup, package-native menu fallback retained.
  OSD deployment PASS; LED watcher/Copilot watcher running. Super+Return launched
  a new Alacritty. Super+B launched Brave through secure-launch; actual browser
  and GPU argv use Vulkan. F11 stayed fullscreen at0.1/0.6/2.6s and restored.
  Earlier negative synthetic test was a focus issue, corrected by explicit focus.
- AUTH PASS: canonical Howdy config and browser-auth root:root0644, semantic
  single pam_howdy rule before native sudo/login anchors; login acct_mgmt PASS.
  Operator enrolled face locally. Real browser-auth identified asyraf and
  authenticated without stdin. Password system-auth and browser-auth paths also
  independently PASS. No biometric/password contents entered Git.
- DEVICE PROOF: gesture reconciler apply/verify PASS, daemon enabled and exactly
  one client. NumberPad apply and static verify PASS; runtime explicitly DEFERRED
  UNTIL_X11_RELOGIN because input/i2c/uinput/numberpad groups were newly added.
  OLED5/5 files plus startup PASS; native9-position API probe and production
  ACTIVE on :2 at60s/±1px,1920x1200. Replaced only the prior ordinary Picom on :2;
  other sessions untouched. Fokus on/status/off PASS, reusing OLED compositor.
  Camera reconciler/model/private RGB and root IR ownership PASS; broker streamed
  five1920x1080 frames without saving images, reported6.2fps (short-run evidence,
  not30fps/quality acceptance). Camera ends ON/IDLE. Kbd AUTO/ambient/idle proof
  observed. Night light AUTO started successfully, later observed OFF: do not
  override a possible operator toggle. DPMS enabled Off180s, bat idle3/10min.
  Physical Fn/gestures/NumberPad/display/audio acceptance still pending.
- AUDIO/NETWORK: native PipeWire/WirePlumber running, real Chromium stream linked
  to ALC294; AI mic on/default route/off restored original source/gain. OEM assets
  verify PASS; on/status/off correctly BYPASS on active headphone port. Speaker
  listening/DSP and headset/BT physical acceptance unclaimed. Smart Wi-Fi8/8
  files/receipt PASS, gate enabled, timer active, worker BUSY_HEALTHY deferred
  handover; NM connected:full, no forced disconnect. Bluetooth daemon enabled/
  active, AutoEnable=false, radio powered:no/soft-blocked. Hotspot left OFF.
- DEV PASS: NVMv0.40.7 exact recorded commit; Node24.20.0/npm11.19.0 defaults.
  Neovim startup PASS, plugin lock25/25, all10 Mason providers executable and11
  Treesitter parsers. Codex0.167.0 already usable; official native Claude2.1.319
  installed, Claude authentication unproven. Local DB reconcile/verify PASS:
  loopback-only80/3306, passwordless local root per policy, PHP/HTML/config denial.
  Stock PHP contained a documentation-example mysqli line causing reconciler
  ambiguity; native exact extension lines enabled with backup (also iconv).
- WORKFLOW: update-pc default path corrected to ~/arch-blueprint;5 existing
  worktree regressions PASS, guarded pilot apply and workflow batch receipt MATCH
  (397c4f50018f4ce43bad090db3a2ded85fb10b9346b3934343441352fb4e6729).
  Full update pc NOT run: boot-hook/package upgrade must not cross boot gate.
  Earlier encrypted whole-home Drive shell proof is superseded by the MYPC
  decision below. Existing ds/timer/session selection remains the lifecycle.
- CREDENTIAL BLOCKERS: recovered SSH key0600 matches approved fingerprint
  SHA256:bkvGAdIa2Kg2iZi0PPbWie23352St4NE9Qbz09RX8M8. Operator does NOT know its
  encryption passphrase. SSH autoload therefore failed and was stopped/disabled;
  ssh-agent.socket remains enabled. Unverified newly sealed credential parked
  root-only in recovery backup, not active. No key rotation/decryption bypass.
  Old root/archive rclone config absent. MYPC user OAuth now PASS; user config
  exists0600, correct dedicated root. No SSH recovery PASS is claimed.
  Google create/edit/delete both ways now PASS; disposable fixtures cleaned.
  Native host GitHub HTTPS authentication also PASS (two private clones below).
  Earlier sandbox gh failure was not host credential proof.
- NEW OPERATOR DECISIONS8NOV: create a new uppercase MYPC with Documents,
  Media and Downloads; explicitly select bidirectional sync; run Docker
  Vaultwarden locally on this Zenbook. Existing lowercase mypc/ArchBackup data
  preserved. Whole-home restore remains out of scope; later explicit old-vault
  recovery is closed below.
  Operator later clarified that Vaultwarden access uses Tailscale, not merely
  localhost. This supersedes the temporary localhost/Caddy HTTPS adapter;
  the final native Tailscale path now passed as recorded below.
- ORIGINAL8NOV MYPC FACT (naming superseded above): root1b95ayLXQ00VqYEUof1VO0TElfQFQTTf0 and its3 children were
  created/read back through Drive. Exact IDs in docs16. User helper and existing
  service/timer/ds materialized; local3 folders exist. File proof PASS; backup
  ~/.local/state/arch-blueprint/mypc-sync/install.BtjBXW. Latest helper receipt
  matches canonical after final copy. Operator host activation returned Google
  OAuth PASS. All3 initialized receipts exist; real user-service journal at
  22:55:32+07 reports Documents/Media/Downloads PASS and Finished new service.
  Operator final output returned active and MYPC_ACTIVATION=PASS. Repeated
  native journal completions prove periodic scheduling. Disposable files were
  uploaded/read back from PC and created/edited through Drive then read back
  locally. PC edit also read back through Drive; the old remote file ID moved
  to .history as intended, so current-folder discovery is required after edit.
  Disposable deletion propagation/cleanup PASS: only .mypc-access remains in
  Documents locally/cloud. Deleted cloud counterpart retained locally with its
  exact edited contents; deleted PC counterpart's Drive ID moved to history.
  Installer's later host backup is install.kTNJ4s. Google marker readbacks PASS.
  New service invokes ~/.local/bin/mypc-sync as user; old root uploader is no
  longer its dependency. Bisync keeps local persistent listings, access markers,
  50% deletion guard, conflict copies and both-side history. No automatic resync.
- ORIGINAL8NOV MYPC PROOF:7 real-rclone isolated-local-provider tests PASS: create/update both
  ways, conflicts retain both contents, deletes both ways retain history,
  local/cloud marker absence stops work, missing folder stops all pairs,
  mass-deletion guard, init skip and wrong-state rejection. Log:
  /tmp/blueprint-mypc-tests.log. This is engine proof, not Google/timer proof.
- PROMPT PROOF: guarded bashrc pilot apply and canonical/live/receipt MATCH,
  fresh interactive Bash renders asyraf@zenbook$.
  scripts/set-zenbook-hostname.py prepares private Xauthority aliases + root
  identity backups/readback. First operator attempt correctly halted before
  native hostname writes on conflicting stale same-display cookies. Selector
  now probes real X authorization for each candidate privately;3 isolated real
  xauth-file tests PASS (one valid, none valid, multiple valid). Retried native
  execution returned X11_HOST_ALIASES=3 and HOSTNAME=zenbook; /etc/hostname
  independently read back zenbook. Native root backup hostname-before-39b5nzkc;
  user private cookie backup hostname/before-d26_lnxr. No logout/reboot needed.
- VAULTWARDEN/TAILSCALE PASS: project arch-vaultwarden now uses the restored
  archive image digest and bind data below; original arch-vaultwarden_data retained. Native tailscale1.104.5-1 installed,
  daemon enabled, operator authenticated. setup-vaultwarden-tailscale.py derives
  Self.DNSName, stores private runtime env and configures background private
  Serve443 to http://127.0.0.1:8222. Native owned-handler/Funnel-false readback and
  normal HTTPS /alive passed, VAULTWARDEN_TAILSCALE=PASS at23:24:43+07.
  Actual SERVER_URL is in ~/.config/arch-blueprint/vaultwarden/tailscale.env,
  mode0600; verified.json under private vaultwarden-tailscale state. Do not put
  real tailnet names, node state/tokens or peer inventory in public Git.
  Five Serve/DNS ownership tests and single-backend Compose assertions PASS;
  original17 isolated tests (7 bisync+3 Xauth+7 Tailscale/runtime). Existing foreign
  vault/Serve/Funnel state is refused. Setup used up/default closed registration;
  restored-account login/readback is separately proven below, beyond /alive.
  Another-device use remains observation. Actual URL and Self-hosted choice given.
  Temporary Caddy container removed after native authentication/preflight; its
  data/config volumes retained. Old local-HTTPS config/helper/Caddyfile remain
  in ~/.local/state/arch-blueprint/vaultwarden-before-tailscale for reviewed
  rollback. Native Serve pre-state/env snapshot before-zklto5ue. Existing local
  CA trust is now unused P2 cleanup, not required by the Tailscale endpoint.
- VAULT DATA RECOVERY CLOSED: operator explicitly requires old GitHub backup
  contents; empty new server is not acceptance. A newer7Nov packaged native
  snapshot in arch-credentials was selected over older Oct21 Vault archives.
  Ciphertext SHA2566c22379e7031fa299bccc37f71f2c97f6ff6f9c40db99d469fadfc23ab3554ec.
  Vault code pin173e218468b7bcb7ceacd3496e656b1f66cef6ca; private input pin
  b29e36b8ccec878b5cd274ab39cac8a25898d792. Native host cloned both privately
  into ~/projects/vault and ~/projects/arch-credentials. Retained age identity
  opened the newest snapshot automatically; no secrets entered Blueprint/chat.
  Existing native restore.py returned PASS, SQLite integrity PASS,1 old user
  and153 encrypted items at ~/vaultwarden-data. Running server was unchanged.
  Source/restore journals: ~/.local/state/vaultwarden-recovery/{source,restore}.json.
  Prepared activate-restored-vaultwarden.py selects this owned data directory
  and archive's observed image digest, retains original named volume, verifies
  HTTPS, and invokes source Vault client.py with private local inputs to observe
  old items without rendering values. Tailscale retry preserves data/image;
  7 runtime guard tests PASS (17 total relevant isolated checks with bisync/Xauth).
  NATIVE CUTOVER PASS at23:48:26+07: observed archive image digest pulled,
  bound restored data Healthy, native HTTPS PASS,1 active user/153 encrypted DB
  records. Original source Bitwarden CLI2026.10.0/integrity-pinned provider
  authenticated/unlocked/synced and observed151 old items without exposing values,
  then locked its isolated cache. VAULT_CLIENT=PASS, VAULT_RESTORE_CUTOVER=PASS,
  old blank volume retained. restore.json now ACTIVATED; client.json/cutover.json
  under private vaultwarden-recovery state retain proof and rollback env/mounts.
  This closes old-item recovery; do not confuse server health with this proof.
- EXECUTION ACCESS9NOV: unrestricted host execution/network now supplied by the
  session; actual UID1000/groups and sudo -n true PASS. Native system/user managers
  are reachable. Earlier sandbox denial is historical, not a current blocker.
  Drive timer active, last service Result=success/ExecMainStatus0. Native
  vaultwarden-backup.timer is absent; its old calendar owner is superseded by
  the operator-selected native change watcher recorded below.
  Earlier activation was delegated to the operator with command:
  bash /home/asyraf/arch-blueprint/scripts/finish-mypc-vaultwarden.sh
  It runs the native identity correction, Docker/Tailscale startup, Google OAuth
  if needed, bisync init/dry-run/manual native service and timer. Operator owns
  browser Google consent (now completed) and first vault account/master password. Missing auth
  or native failure is nonzero; never report100% from file-only proof.
- AUTOMATION DECISION9NOV/CLOSED: operator selected Vault backup ONLY WHEN
  DATA CHANGES, batching120s, not a calendar schedule. Native tailscaled/docker
  are enabled+active; persisted Serve443 resumes via the daemon, independent of
  startx (upstream documented; actual reboot not forced). Drive has a recursive
  inotify-tools watcher tied by Wants/PartOf to its existing timer; local events
  wait5 quiet seconds and queue behind an active sync. Drive-origin changes
  still use1min after the previous run plus transfer/provider time. Native event
  at06:33:28 started sync06:33:33, before scheduled06:33:36. ds off stopped the
  watcher; ds on restored it. Guarded Openbox pilot installed the saved-mode
  MYPC startx block with receipt MATCH; default ai starts, off/default stops.
  Full PC mode was not switched, preserving unrelated missing-provider state.
  Fixture cleanup hit the existing50% deletion guard when3 of4 entries were
  removed together. Restored ONLY the known probe from Drive, then deleted its
  file and empty directories in small passes. No force/resync/guard change.
  Native all3 pairs PASS, Result=success/ExecMainStatus0; cloud Documents has
  only .mypc-access, fixture absent locally. Last completion06:40:48+07.
- ENCRYPTED GITHUB BACKUP PASS9NOV: setup-vaultwarden-backup.sh installs native
  vaultwarden-backup.path/service and updates pc's automatic owner to .path.
  Database+WAL changes trigger the120s worker; boot/watcher startup catches
  missed changes by private fingerprint. Unchanged data/cache/SHM produce no
  snapshot. Native source backup.sh supplies consistent SQLite integrity,
  attachments/keys, private /run plaintext staging, age encryption BEFORE Git.
  Only ciphertext snapshots go through native push-backup.sh to PRIVATE
  Asyraf2003/vault. Recipient derived locally; identity/credentials stay private.
  Source implementation remains pin173e218; only backup data history advances.
  Recovery's separately shallow pin/main roots first blocked ff-only push;
  completing Git ancestry repaired it without source/history replacement. The
  installer now handles shallow recovery clones. Actual failed publication
  retried the SAME ciphertext successfully, no repeated archive on each outage.
  Initial native remote commit3ecce43561ba25cceb0f28e0d20dede225a6d963;
  age decryption+archive/SQLite check PASS:1 user,153 encrypted records,
  attachments and RSA key present. Proof plaintext removed from private /run.
  A same-value SQLite metadata write (no account/item change) triggered the
  installed watcher; after120s a SECOND encrypted backup pushed automatically,
  commit25d3e4d,06:34:48+07. No plaintext contents rendered. Root path stop also
  stopped its service; restart reported UNCHANGED with no extra archive.
  Private success/pending state: /var/lib/arch-blueprint/vaultwarden-backup.
  Rollback files: vaultwarden-backup-before.Cf5B43s7 in /var/lib/arch-blueprint.
  Three isolated tests PASS: retry existing ciphertext, changes during upload
  get another snapshot, unchanged/cache/SHM do not trigger backups. Prior17
  engine/Xauth/Tailscale tests reused;20 relevant isolated tests total.
- CANONICAL GAP: main pc/rc references APIs/providers absent from current main:
  AI speaker/framing/eye/captions, TaskFirst, hp, layar,
  AppFlowy. Main ai explicitly supports only mic/camera. Some implementations
  exist on other repository histories (e.g.8cff2d6), not main ancestry; wholesale
  replacement would regress newer OLED/shared startup/wallpaper. Do not silently
  deploy those branches or claim these features restored. Baseline runtime first;
  source promotion requires bounded review preserving current GREEN.
- BOOT FACT: current systemd-boot entry frankenstein.conf loads ordinary
  /vmlinuz-linux + /initramfs-linux.img, mapper frankenstein-root. Kernel file and
  running kernel both7.2.14-arch1-1. Secure Boot disabled, direct-UKI target NOT
  reached; no boot mutation. Existing bootable foundation preserved for restart.
- RECOVERY/EVIDENCE: root backups /var/lib/arch-blueprint/recovery-20261108;
  user backups ~/.local/state/arch-blueprint/recovery-20261108; component receipts
  under existing state paths. Build/proof logs /tmp/blueprint-*-recovery.log,
  /tmp/blueprint-*-build.log, camera-stream-proof and nvim-verification logs.
- DELIVERY/PROOF: PR356 merged by rebase, preserving three one-file commits;
  main5cf4a3c. Actual update-pc --repo-preflight now resolves the new checkout,
  main CLEAN and UPDATE_PC=PASS (preflight only). Git author restored repo-locally
  from this repository's existing operator identity; global identity unchanged.
- INTERRUPT CLOSED: hostname change broke old-host Xauthority lookup on existing
  sessions; OLED exited on authorization failure. Preserved cookie file privately,
  added new-host aliases for all3 existing local cookies (no access-policy change),
  xset authenticated again and OLED _session returned native proof/ACTIVE. No
  failed system/user units remain. Fresh startx generates native new-host cookies.
- DELIVERY: source/native proof is reviewable through PR359 and Issue358.
  Publication preserves one-file commits and existing history. Ledger:
  ~/.local/state/arch-blueprint/mypc-sync/publication.json.
- CURRENT GOOGLE GAP: native rclone1.76 warns its shared Google client_id will
  retire during2026; upstream Drive docs confirm. Current OAuth/service work.
  A personal Google Cloud OAuth client is a separate credential setup required
  for long-term continuity; no invented/reused third-party client secret.
- NEXT VALID STEP: resume prior full-recovery checkpoint: normal startup/physical-device
  acceptance, missing provider source review, SSH credential recovery and
  separately gated boot/security closure. Operator client uses original restored
  account at private SERVER_URL under Self-hosted; do not create an empty one.
  Google personal OAuth client remains the explicit continuity gap above.
  Hostname/MYPC/server/data/backup slice is proven; full Blueprint is not100%.
  Actual reboot and another-device acceptance remain observations, not grounds
  to terminate the current sessions.

---
## HISTORICAL checkpoints — previous installation, not current runtime proof


## OLED Pixel Shift — operator60s permanent; native PASS (2026-10-27)

- LATEST INTENT: operator asks60s/100s now that Picom is smooth, explicitly
  requests a quick rg-guided interval update. Selected60s per original preference.
  This supersedes the200s cadence decision below, preserving ASUS raw evidence.
- CHANGE: INTERVAL60, unit/CLI/help/README/runbook/checklist/report and timer
  fixtures updated. Radius±1px,9 positions, Picom and both-PC-mode startup stay
  the proven implementation. No raw OEM200s, display dimensions or old proof
  numbers were rewritten. Plugin byte-identical to the accepted renderer.
- ACTUAL PC: guarded stop → reconstruct5/5 → auto native9-position probe →
  permanent production ACTIVE at60s. Real consecutive render interval
  60.059430696s; frame1920x1200/panel unchanged. New proof source SHA256
  8444156dbd27b28e643ee890b0f2ba21f16fd1c5ef2ac6a183e9179ef0e519fa.
  Native evidence: ~/.local/state/arch-blueprint/oled-shift/native-cadence-60.json.
  Backup pointer: /tmp/blueprint-oled-60s/backup.txt.
- PROOF:52 OLED and21 CLI tests freshly PASS; Bash/unit/whitespace checks PASS.
  Accepted unchanged pixel/render/recovery proofs reused. No new renderer,
  modeset, reboot, network or PC-mode switch. Old200s native proof below remains
  historical. Burn-in benefit remains unmeasured.
- DELIVERY: feat/zenbook-oled-60s from main6386284f. Ten meaningful changed files
  published separately through one-file commits/pushes/Issues/PRs to main,
  retaining prior52-PR delivery. Ledger: /tmp/blueprint-oled-60s/publication.json.
  Subjects [skip ci]; local proof; other worktrees untouched.
- NEXT: leave60s production ACTIVE and persistent. Interval update is complete;
  operator can inspect oled status and the report. No further activation gate.

## Historical200s OLED delivery — superseded cadence (2026-10-27)

- LATEST INTENT: operator requires permanent protection in repo/main and the
  actual PC in both AI/default modes, without returning routine engineering
  decisions to him. Follow the captured ASUS template: final cadence200s,
  radius±1px and9 FSE table positions. Whole eDP-1 coverage remains the selected
  Linux adapter. Operator explicitly accepts native Picom: no black flicker.
- REJECTED PATHS: xrandr CLI disables/re-enables CRTC when transformed bounds
  change. Direct XRRSetCrtcTransform/Config preserved mode77/output66 and logged
  0 disable events, yet operator STILL SAW BLACK FLICKER at real60s. Both paths
  are rejected for this host; their older API proofs below are historical only.
- FINAL IMPLEMENTATION: Picom13 public plugin API0.1/backend2.0, XRender/vsync,
  final composed-image integer copy only. No mode/resolution/refresh/brightness,
  gamma/CTM or idle writes. Xorg21.1.25 modesetting/glamor on AMD840M unchanged.
  Existing compositor is refused. Private PID/serial/offset present ack gates
  steps; proof hashes helper AND plugin. One-pixel edges/cursor alignment and
  full-damage compositor cost are documented; not OEM firmware compensation.
- RECONSTRUCTION: independent Openbox block after X11 environment import;
  host-reconcile delegation;5 managed assets; automatic new-source/panel probe;
  repeated startup/reconstruct preserves a valid worker. Picom is owned by the
  OLED unit, outside PC mode ownership. Manual off lasts this session; startx
  resumes intent. Installer rebuilds from canonical inputs, refuses drift,
  upgrades old4-file receipts and rolls back all5 files/startup/receipt on error.
  Public types.h is verbatim Picom v13 d87a5ba3/MPL-2.0 (omitted by Arch13-2).
  No OEM executable executed/copied. Native package intent already has build
  and Picom dependencies; xorg-xrandr is explicit for read-only status.
- ACTUAL PC PASS: install5/5 plus startup, automatic9-position native probe,
  production ACTIVE at200s. Combined helper/plugin SHA256
  7fb43f7529f6ac0ea71d6edf8efe1e3f3b55359f3ff3bb9b3c32324bff82ccac;
  plugin SHA256a1647c8c792285638c210d5a67ace01b4535a47f16af7df28921d7b9370f4659.
  Real interval200.080949615s, offset(1,0), frame1920x1200;0 RandR changes.
  Repeated _session/reconstruct retain PID2562936; exact installed Openbox block
  PASS. SIGKILL → owned renderer cleanup/neutral desktop → automatic restart
  controller2566461/Picom2566465, ack(0,0), NRestarts0→1. Both actual processes
  fail pc.owned (not AI-owned). Picom RSS8964KiB observed, not a GPU benchmark.
  No host mode switch, reboot or network reconnect performed.
- PROOF: OLED52 + CLI21 freshly PASS, one native isolated render script PASS
  (wallpaper+window,64000pixels×9 positions,0 mismatch). Accepted unchanged
  binary5/bat10/guest37 reused =126 applicable checks,74 fresh. Native unit
  validation/Bash/AST/whitespace and canonical plugin rebuild byte identity PASS.
  API/render proof and operator physical visual observation remain distinct.
- EVIDENCE: ~/.local/state/arch-blueprint/oled-shift/native-probe.json,
  native-render-prototype.json (operator accepted), native-render-permanent.json
  pass=true. /tmp/blueprint-oled-analysis/render-final-proof.json is the exact
  isolated pixel proof; render-backup-path.txt retains the pre-apply backup.
  Unrelated Openbox bytes, PC modes, bat/power, network and other worktrees
  preserved. Live helpme was not overwritten over unrelated drift; installed
  oled --help/status expose the final200s control. physical_pixels_verified and
  burn_in_benefit_measured stay false; no long-term panel-aging metric claimed.
- PUBLICATION COMPLETE: base79eeb745 → sourcefb480ec2357b reached main
  through51 separate one-file commits/pushes,51 merged one-file PRs and51
  completed file Issues. First PR#209 / last source PR#309; GitHub
  file lists and merge/issue states verified. Original PR204 closed as superseded,
  original feat/zenbook-oled-care history preserved. This final checkpoint is
  published by the same one-file Issue/PR/main path and closes umbrella203.
  Full SHA/PR/Issue evidence is /tmp/blueprint-oled-analysis/one-file-publication.json
  plus final-publication.json. All subjects [skip ci]; local proof; no Actions
  quota/billing/workflow changes. Other worktree files/local main are untouched.
- FINAL RECONSTRUCTION: canonical plugin rebuilt byte-identically; exact final
  reconstruct/verify5/5 retains controllerPID2566461 and healthy render ack.
  Proof: /tmp/blueprint-oled-analysis/final-reconstruction.json.
- NEXT: implementation/install/native proof/main delivery are complete. Leave
  production ACTIVE and startup persistent. Operator can inspect oled status
  and docs33. Full reboot/resume and long-term panel-aging effects remain
  unmeasured; no further implementation or permission gate is pending.

## Historical OLED permanent implementation / API proof (2026-10-26)

- LATEST INTENT: operator explicitly requires OLED protection permanent in the
  Arch Blueprint repository/main AND the actual PC, regardless of PC AI/default
  mode, then repeats continue and per-file commit/main push/PR/issue delivery.
  This supersedes the earlier initially-OFF pilot/visual-review activation gate.
  Radius±1px and60second cadence stay selected. Visual/panel aging measurements
  remain unclaimed; they are not a new permission gate against this activation.
- SCOPE: ~/projects/arch-blueprint-oled, feat/zenbook-oled-care. Existing
  bat/pc power-idle, mode selection, network, audio, camera and other recovery
  worktrees preserved. No reboot, forced logout or live mode switch performed.
- PROGRESS:4/5 stages closed (80%) while final publication is pending; source
  audit/design, permanent implementation/install and native proof are complete.
  Report and per-file main promotion are the final stage; retain final SHA/ledger.
- SOURCE FACT: pinned ASUS1.0.21.0 binary proves200s default/captured timing,
  wallpaper/icon initial1px radii and9-position±1px FSE table. This is static
  OEM evidence; whole-output RandR/nearest60s is the explicit Linux adapter.
  No OEM executable executed/copied, no firmware or anti-burn-in benefit claimed.
- PERMANENT IMPLEMENTATION: canonical Openbox startup has one separate OLED
  block after dbus X11 environment import, outside PC AI/default controller.
  Native lifecycle is systemd --user blueprint-oled-shift.service, Type=exec,
  ExecStopPost owned-transform recovery, Restart=on-abnormal. Manual oled off
  stops only this session; next startx resumes the normal permanent intent.
  Startup _session preserves an already-valid worker, replaces stale X-server
  workers, and automatically runs the bounded9-position probe only if saved
  source/panel proof is missing/stale. Session logout/replacement and DPMS-Off
  are handled without waking a display or clobbering another transform.
- RECONSTRUCTION: host reconcile apply delegates to pilot/oled-shift.py
  reconstruct; verify delegates to its read-only four-file+startup proof. A
  pre-display reconstruction installs persistent startup, then starts at the
  next Openbox session. xorg-xrandr is now explicit in native.txt. Installation
  adds only the OLED block to existing live Openbox; old unrelated bytes, mode
  and line order match the pre-apply backup after removing that exact block.
- ACTUAL PC PASS: four assets/startup installed and verified; first startup
  automatically re-probed changed source, then production became ACTIVE.
  Native helper SHA25697b3a795d1de88013c7c8e751b22c282757af310101a4afc2df9f3a1c2502eca.
  Native-permanent proof: initial PID2255582; repeated _session and reconstruct
  retain PID; real(1,0) offset/frame1920x1200 observed. Controlled SIGKILL causes
  ExecStopPost to restore neutral, NRestarts0→1 and new PID2257087 ready. Exact
  installed Openbox block then re-executed without restarting that worker.
  This native proof is at ~/.local/state/arch-blueprint/oled-shift/native-permanent.json;
  native-probe.json is the automatic new-source9-position/restore proof.
- MODE INDEPENDENCE: actual pc.owned(pc.process(OLED_PID)) is false. Both PC
  default_mode/ai_mode plus work_mode paths pass isolated provider tests without
  any OLED control call; the host PC mode was not switched for testing. OLED
  starts directly from its own Openbox block regardless of the pc mode marker.
- PROOF: OLED44 + guest37 + CLI21 freshly PASS; binary5 and bat10 unchanged
  accepted results reused =117 applicable tests. Syntax/AST/JSON/whitespace,
  native systemd validation and4/4 files+Openbox block PASS. An unloaded-unit
  reset-failed rejection found on first startup was fixed and regression-tested;
  no successful activation was claimed until actual lease/readback proved it.
- RECOVERY: before-permanent backup path is retained in
  /tmp/blueprint-oled-analysis/permanent-backup-path.txt, under the private OLED
  state directory. Asset drift and changed/duplicate startup blocks are refused;
  failed copy/receipt restores prior files/startup. Identity/foreign-transform
  checks remain strict. Other worktree content and global receipts untouched.
- PUBLICATION: Issue203 https://github.com/Asyraf2003/arch-blueprint/issues/203,
  PR204 https://github.com/Asyraf2003/arch-blueprint/pull/204. Original18 commits
  end1263013; the permanent implementation adds one commit per changed file,
  each pushed separately to the feature branch, then every commit advanced to
  main separately. No multi-file merge commit/squash or forced push. All source
  and publication subjects use [skip ci], local tests only. Final verification
  ledger is /tmp/blueprint-oled-analysis/permanent-publication.json; proof ledger
  permanent-proof-ledger.json preserves117 tests and actual native results.
- NEXT: finish exact per-file main publication and PR/issue closure, then leave
  the production worker ACTIVE and startup persistent. Do not force reboot or
  reopen consent. Actual next-boot/resume and subjective edge/pointer comfort
  remain observation limits; no claim of physical compensation or wear metric.
  Docs33 and the component README explain install/control/recovery semantics.

## Main integration — all requested source features (2026-10-26)

- AUTHORIZATION: operator explicitly requests push to main, confirms ALL other features from source branch `7373627` are included, and requires one changed file per commit. This supersedes earlier no-merge restrictions. Keep other worktree files and live runtime unchanged; use local publication and `[skip ci]` because Actions minutes are exhausted.
- BASE / SCOPE: integrate from main `67a90b5` on this worktree's `integrate/zenbook-features-main` branch. All97 source-changed paths are accounted for; main's wallpaper on/off implementation already contains the source behavior plus accepted Nakal/cycle/session receipts and is retained. Guest lifecycle/shared startup, PC/Copilot and newer main fixes are preserved. Source provenance plan: `/tmp/zenbook-main-merge-oni2gnsw/plan.json`.
- RECONSTRUCTION: host apply delegates to existing input/SSH/gesture plus Fokus/audio and Wi-Fi reconstruct. Fresh V2 reconstruction installs/enables automatically, repeat apply preserves explicit holds. Native dependencies and owner hotspot coordinator are included. Guest private-profile Wi-Fi guard remains; new owner-only feature CLIs are explicitly classified private. Owner portal and feature startup are kept separate from the shared guest startup. All three wallpaper artworks are materialized; old five-asset and new six-asset rollback receipts are supported.
- PROOF:483 local tests across30 suites PASS. Logs `/tmp/zenbook-features-main-proof-r2y06chh`, including `final-test-results.json`; four wallpaper cases ran separately after their adjustment. All CLI/component Python/JSON/Bash syntax and whitespace PASS. Guest fixture isolation now redirects temporary/spool cleanup boundaries and explicitly tests unknown aliases/non-root ownership without weakening runtime checks. Native guest kernel namespace tests are not rerun in this sandbox. Existing Wi-Fi host activation proof remains below; source integration does not claim new physical acceptance for other features.
- MAIN PUBLICATION FACT: remote main verified at `9baedd55af073d7b3f922780565174d19355f5a6` after97 separate fast-forward updates, each containing exactly one changed file/commit. All206 uploaded object hashes match local Git exactly. Integration PR#202 (`https://github.com/Asyraf2003/arch-blueprint/pull/202`) records the delivery; its observed state is merged. The final CURRENT_STATE checkpoint is the98th file/commit and follows the same separate-push policy. Private `/tmp/zenbook-main-merge-oni2gnsw/push-ledger.json` preserves each SHA, file, server date and unique GitHub request ID. Other checked-out worktree files/branches are untouched; their local main may remain behind until its operator chooses to pull. No live apply/reboot/disconnect accompanied this main promotion.
- NEXT VALID STEP: operator manual acceptance of the already enabled Smart Wi-Fi; retain the native proof below and listed physical gaps. All requested source features are now in main. Do not repeat implementation, run background speedtests or claim physical acceptance for other feature slices from source publication alone.

## Smart Wi-Fi V2 — enabled on Arch, physical acceptance ongoing (2026-10-26)

- RESUMED / LATEST INTENT: operator now explicitly requests V2 active on the actual Arch system immediately and automatically when the PC/session starts. This supersedes the pause and the earlier wait-for-idle KEEP prerequisite for initial enablement; all runtime trust, activity, manual/portal and rollback protections remain. No forced reconnect, test handover, reboot or NetworkManager restart is requested. Existing user gate `WantedBy=default.target` provides automatic start at login; native NetworkManager retains boot-time connection authority.
- ENABLEMENT PASS: operator executed canonical `reconcile.py enable` on the host. Native proof `/tmp/wifi-native-proof-xs0q79_5/proof.json`: native_access=true, source_identity_verified=true,8/8 source and receipt matches, timer_state=active, Internet FULL, fresh scan cache and2 eligible saved-profile alternatives. Current AP trusted/nonmetered,5805MHz, signal86;585Mbps negotiated PHY is not WAN-throughput evidence. No owned transition observed. Direct filesystem proof confirms the hold absent and persistent `default.target.wants/blueprint-wifi-smart-gate.service` symlink matching canonical gate bytes.
- NORMAL STARTUP FACT: actual user journal at17:57:15+08:00 records gate start, adaptive timer started, `WIFI_SMART_TIMER=ACTIVE_WIFI`, and real V2 worker `WIFI_SMART=SETTLING`, completed successfully. Gate is oneshot and may correctly be inactive after completion; the timer is the persistent active trigger. Automatic start is at user login (`WantedBy=default.target`) plus native dispatcher events, not a claim that the optimizer runs before login. Actual reboot/suspend acceptance is still pending; no reboot or connection reset was performed.
- GOAL: operator now requires an effective Arch Wi-Fi engine informed by Android/AOSP, Windows 11 and the accepted Blueprint mechanisms, with evidence of actual functions and tests. Source publication alone is not completion of this expanded goal.
- LATEST AUTHORIZATION: operator grants access needed for this work and retains local-CLI push/PR/issue publication. Explicitly **do not deliberately disconnect the active Wi-Fi for testing**; use safe tests and prepare a local recovery mechanism independent of the ChatGPT connection. Never infer authorization to force a handover from the general access grant. Main promotion is now explicitly authorized above; unrelated worktree files remain out of scope.
- NATIVE FACT: operator ran `pilot/wifi-smart-proof.py` in the host terminal; private evidence `/tmp/wifi-native-proof-6p16wq7x/proof.json`: NM1.58.1, checker available/enabled, active user timer, current trusted nonmetered 5GHz/5805MHz Wi-Fi, strength76, per-device Internet FULL. Negotiated link81Mbps and AP-advertised1170Mbps are PHY evidence, not Internet throughput. Scan cache was stale, so saved alternative count is UNKNOWN, not proof of no alternatives. No transition was observed.
- CAUSAL FACT: readonly user-journal access works from the sandbox. Latest live smart-service messages repeatedly report `WIFI_SMART=NATIVE_ONLY_HEALTHY`; the native snapshot confirms `group=null`. The installed V1 engine is deliberately excluding the currently used healthy SSID from optimization, not failing its service. V2's all-saved-profile scope closes this boundary.
- BEFORE UPGRADE: all eight installed V1 assets matched their receipt and only2/8 matched V2 source. CLI was already canonical. Live Openbox contains the exact canonical portal block once, after environment import but relocated behind other startup. Guarded upgrade preserves these existing bytes; duplicated, unknown and pre-environment hooks remain rejected.
- ACCESS LIMIT: this agent's managed sandbox still denies host NetworkManager/systemd D-Bus even after the operator's access grant (latest readonly attempt `/tmp/wifi-native-proof-f3vpybdu/proof.json`). Host-terminal native access succeeds. Do not treat sandbox networking/D-Bus restrictions as a broken host Wi-Fi connection, and do not manufacture native proof from fixtures.
- SOURCE INCREMENT: dual IPv4/IPv6 Internet validation; fail closed when the native checker is disabled/unavailable; packet-activity deferral for healthy transfers without recording counters as WAN throughput; explicit known-metered healthy/fallback policy plus expiring AP/profile-scoped cost hints; fresh confirmation after native BSSID change; readonly bounded native evidence collector. Native evidence collects no credentials, cookies or portal forms.
- RECOVERY / TRIAL: local stop-post now permits one leased, ownership-proven Wi-Fi-only rescue after abrupt V2 worker death with original/current hotspot OFF. It refuses radio/manual/profile/AP-security/NM-instance changes and old journals, revalidates original Internet, and leaves automation held. Normal completed stop-post avoids constructing NM. The safe trial uses a held eight-file upgrade, a private shadow journal with activation/hotspot-pause blocked, 3s connection checks and 60s evaluation; it enables normal optimization only after a fresh healthy KEEP and no prior switch proposal. It preserves manual changes and provides guarded file rollback. No new permanent service is added.
- PROOF: **204 local tests PASS** (policy/recovery29, V2 74, native proof collector6, rescue15, safe trial13, portal27, deployment11, rollout4, upgrade10, hotspot15). Latest trial guard proof `/tmp/wifi-trial-guards-aobb9__n`: two new manual-takeover regressions fail against the previous trial source and all13 trial tests pass against the correction; the other191 suite results remain applicable to unchanged sources from `/tmp/smart-wifi-v2-proof.ksz92v9f`. Python/JSON/Bash syntax and whitespace PASS. An actual process SIGTERM plus second-process durable simulated-radio recovery and the actual completed stop-post entrypoint PASS; neither is physical failure-injection proof.
- NATIVE TRIAL PASS (BEFORE ENABLEMENT): operator launched `blueprint-wifi-v2-trial.service`, invocation `a97b496f9f6048cd8bf4108bd4179335`. Evidence `/tmp/wifi-safe-trial-t485r882/proof.json`: guarded upgrade and host verification PASS, 61/61 Internet FULL samples across180s, exact original/final connection identity unchanged, no connection activation requested or forced handover. Actual engine reported SETTLING then BUSY_HEALTHY and deferred discretionary optimization. It was left HELD at trial completion; the later explicit normal activation above supersedes that state.
- CURRENT DEPLOYMENT: all8 V2 assets match canonical bytes, modes and receipt. Host job verified dispatcher ownership; the sandbox maps its root owner to uid65534, so a sandbox `reconcile verify` root-ownership error is a namespace limitation, not live drift. Backup for guarded rollback: `/home/asyraf/.local/state/arch-blueprint/wifi-portal-upgrade/backup-jy4lu6x9` (reconcile bundle `/home/asyraf/.local/state/arch-blueprint/wifi-smart/deploy/backup.rpbnp8oi`). No deliberate disconnect, profile change or real failure injection was performed.
- TRIAL GUARD CORRECTION: connection takeover during file upgrade or enablement now preserves the operator's connection/hold instead of rolling files back and restarting the previous automatic engine. Eight new orchestration tests cover healthy enablement, nonqualifying hold, file failure rollback, both takeover windows, operator hold changes, unfinished journals and unheld shadow runs. Managed eight-file bundle is unchanged.
- CONTINUATION PASS (BEFORE ENABLEMENT): shadow-only `blueprint-wifi-v2-observe.service`, invocation `11cb139af6114bae932e4bcc153ebef6`, completed420s. Private `/tmp/wifi-safe-trial-8_140b6x/proof.json`:141/141 samples FULL, exact original/final connection unchanged, no requested activation, source verification PASS. SETTLING then BUSY_HEALTHY throughout evaluation; trial fresh_healthy_keep=false and enabled=false. Across both trials:202/202 FULL samples over600s of observation, not a continuous outage measurement or evidence of handover. Readonly packet evidence `/tmp/wifi-safe-trial-8_140b6x/traffic-observation.json` measured50.2 packets/s over5s, above the16pps activity gate; it did not measure WAN throughput.
- EARLIER OPERATOR DECISION (SUPERSEDED): wait for quiet traffic, then pause for manual testing. The readonly watcher was interrupted successfully (exit130); evidence remains `/tmp/wifi-idle-watch-4z4o7x3g/proof.json`. Its process is stopped. The operator now requests normal activation, while fresh KEEP and physical handover remain acceptance gaps rather than prerequisites for enablement.
- EARLIER DEVELOPMENT PUBLICATION: source/trial guard revision `a6509f51f5558e9beb05caae434f9aa34a3ccd5f` published exactly to the current branch, PR#193 remains draft/unmerged and Issue#61 updated through local commands. Operator reiterated exhausted GitHub Actions minutes: keep tests local and use `[skip ci]` for further publication. No connector or Actions job is used to publish.
- NEXT VALID STEP: preserve the enabled normal state for the operator's manual acceptance; observe actual native results rather than force handover, wait for idle or change thresholds. Publish this proven status/report through local commands with `[skip ci]`. Remaining native acceptance: quiet evaluation/KEEP, physical handover, new captive-login/expiry, rescue, hotspot-ON, sleep/resume and actual reboot. Keep existing backup paths above for guarded rollback. No further implementation is required unless these observations expose a defect.


## Retained main baseline — guest and reconstruction acceptance

The baseline below remains accepted; its earlier phase labels describe that
slice and do not supersede the Smart Wi-Fi checkpoint above.

Updated: 2026-10-24
Phase: FIRST FRESH RECONSTRUCTION
Status: GUEST ACCEPTED / OWNER TTY2 LOGIN PASS / NO FURTHER TUNING

This file is the single current operational handoff.
Stable goal/method live in `PROJECT_DOCTRINE.md` and `AGENTS.md`.
Historical evidence/docs do not override this checkpoint.

## Ephemeral guest — issue #174 / PR #180 (2026-10-24)

AUTHORITY: operator authorized implementation, host apply, safe tests, issue/PR and promotion to main. The later unrestricted access context enabled privileged host work; earlier sandbox-only limits no longer describe current capability. Operator explicitly selected **block guest pair/trust/remove** to avoid persistent Bluetooth credentials while preserving existing operator pairs.

FACT: guest is provisioned as UID 1001 / GID 1002, `/home/guest`, `/bin/bash`, with only its private primary group and the owner-selected password entered through hidden input. No plaintext password is canonical. Native sudo explicitly reports no guest authority. Inactive HOME is empty, root-owned mode 000; active HOME is guest-owned tmpfs with nosuid/nodev/noswap. Guest PAM/user-manager core limits are zero, and lingering is disabled. The operator HOME remains 0700. Actual session architecture remains TTY → startx → Openbox; there is no display manager.

IMPLEMENTED: PAM prepares HOME before systemd user startup; flock/PID lease serializes guest logins. New login synchronously cleans only an ended guest session, its processes, temporary files and own-only NetworkManager profiles. Logind manager-class sessions do not count as borrower logins. A root login process may retain a HOME descriptor during close; cleanup then defers until the next open, while native PAM teardown completes. Failed initialization never exposes a writable disk HOME. Shared scripts/settings/shortcuts/assets come from canonical classification; private bindings and credential integrations are omitted. Common Openbox startup has one source installed independently of the guest lifecycle, so guest rollback retains the operator's shared helper. No operator HOME configuration was materialized.

ISOLATION: dedicated nft output policy rejects guest traffic to local host addresses; private database socket directories have guest-deny ACLs with service-start replay. Polkit denies general administrative actions. BlueZ policy denies pairing, trust/property writes, device removal, agent registration and direct connection methods; the active local guest can request only on/off or connect/disconnect to an already-paired device through a fixed, argument-checked pkexec helper. There is no guest sudo or systemd manage-units grant. Reset also covers native mail and lock spools. Containerd/Docker data roots were verified inaccessible to guest through existing 0700/0710 root ownership.

PROOF ON HOST: setup apply, repeated apply, verify, rollback twice, and reapply PASS. Root transient services exercised the actual `login` PAM stack and guest user manager in two consecutive sessions without switching physical VT. Openbox, wallpaper, Super+Return terminal, Super+F file manager, secure-launch and the existing Brave binary ran in a separate Xvfb display. Guest-created Downloads, mail-spool state, browser profile and runtime settings were discarded between sessions. Guest cannot read `/home/asyraf`; reset while active was refused. noswap and core=0 were verified. Root listener / guest rejection and private Unix-socket ACL tests passed. Bluetooth method denials and retained read access were exercised against the deployed policy on a private D-Bus, without powering the physical radio. Proof and screenshots: `/var/lib/arch-blueprint/guest/host-proof/`. The temporary Xvfb binary matched installed Xorg 21.1.25-2 and its official Arch package signature verified; no second desktop/application installation was made.

OPERATOR REGRESSION: five live configuration hashes (`rc.xml`, Openbox autostart, `.xinitrc`, `.bashrc`, `.bash_profile`) remain identical. Native `pamtester login asyraf acct_mgmt` PASS before/after rollback. The existing asyraf seat0 session and browser remained running. A guest-UID libX11 connection to the operator display :0 without authority was rejected; the operator X11 server remains cookie protected. Original checkout/other worktrees, preexisting untracked paths and concurrent edits were not overwritten. Work remains isolated in `/home/asyraf/projects/arch-blueprint-guest` on `feat/ephemeral-guest`, with native remote tracking restored after network access became available.

AUTOMATED PROOF: 35 guest contracts + 8 native Linux/PAM/nft/Unix-ACL/private-D-Bus tests + 59 operator regressions = **102 tests PASS locally and in merged main CI** ([run 40029457605](https://github.com/Asyraf2003/arch-blueprint/actions/runs/40029457605)). Earlier [CI run 39926887356](https://github.com/Asyraf2003/arch-blueprint/actions/runs/39926887356) passed the pre-host 95-test revision; it is historical proof, not the current release check. Host proof closed real native gaps: Shadow does not accept CREATE_MAIL_SPOOL as a login.defs override; sudo can return success while listing an explicitly denied account; PAM close can retain a busy mount. The current code handles all three. The firmware-LED fixture uses atomic values/readiness instead of timing-dependent truncation. Concurrent main changes through 91928a5 were integrated without altering their owner PC/Copilot behavior: the two newly canonical private providers are classified, Mod3 initialization is shared, the dispatcher guest gate also rejects internal PC events, and update-pc retains the Git-failure/package-update and backup-discovery fixes. Ubuntu CI requires dbus-tests for dbus-test-tool; dbus-bin alone does not provide it.

DELIVERY: [PR #180](https://github.com/Asyraf2003/arch-blueprint/pull/180) merged into main at `e758a617dccd1ecaf8ed9b17a0c1368bca86bb50`; all three post-merge workflows passed. Other main/feature checkouts and concurrent local work were preserved.

OWNER ACCEPTANCE (2026-10-24): the operator reports testing guest on physical TTY2 successfully and explicitly accepts the working feature as sufficient, with no further tuning requested. [Issue #174](https://github.com/Asyraf2003/arch-blueprint/issues/174) is complete on that authority. Do not reopen this slice or change the running guest/owner sessions without a new failure or operator request.

PROOF LIMITS: individual physical audio/brightness/Bluetooth device behaviors and ordinary reboot were not separately verified; they are recorded limits, not outstanding acceptance gates after owner sign-off. Power loss is covered by kernel namespace simulation. Bluetooth controller/class was absent under the existing radio-off state during automated proof. Privileged NumberPad/AI integrations remain outside the guest baseline. No forced shutdown or reboot was performed.

## Brave fullscreen mitigation (2026-10-17) — REPO COMMITTED / LIVE PROOF PENDING

- Live X11/Openbox proof: Brave default ANGLE OpenGL entered F11 fullscreen then reverted to maximized; fresh Brave profile behaved the same. Alacritty fullscreen was stable.
- Brave with `--disable-gpu` was stable; Brave with `--use-angle=vulkan` was also reported stable. `brave://gpu` subsequently confirmed `(gl=egl-angle,angle=vulkan)`, `ANGLE_VULKAN`, AMD Radeon 840M RADV Mesa 26.2.4, and hardware compositing. This isolates a renderer-path difference, not a proven root-cause patch in Chromium.
- Canonical Openbox `W-b` launches `~/.local/bin/secure-launch brave`; source of truth is `desired/host/zenbook/bin/secure-launch`. Only the `brave)` command now includes `--use-angle=vulkan`; PAM biometric/password fallback remains unchanged.
- The canonical `pilot/secure-launch.sh` enforces preflight, live hash/mode guards, rollback artifact and receipt. NEXT: on the target machine pull current main, run `bash pilot/secure-launch.sh preflight`, review live delta, then apply using pilot's guarded flow after approval. Verify Super+B, face/password gating, `brave://gpu`, and F11. Do not mark this slice GREEN until live proof.
- Desktop menu `.desktop` directly invokes `brave`; that entry point is NOT changed by this scoped secure-launch fix. Chromium was not tested and is not modified.

## GOAL

Prove that a fresh Arch installation can be rebuilt into the accepted Personal Arch v2 workstation from:
- canonical repository intent;
- explicitly classified provider/generated state;
- explicitly classified private recovery inputs;

without depending on undocumented state or chat history.

## CURRENT FACT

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
- 127 native packages (125 prior + `touchegg` and `wmctrl`);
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
- converge the remaining UM3406GA hardware capability slices captured under Issue #9: remaining platform capabilities.
- late-stage boot/security closure: establish the intended Secure Boot/sbctl key state only when the workstation baseline is mature enough for final security proof, rather than letting non-causal security work block current capability convergence.

Fresh-reconstruction housekeeping closure on 2026-10-07:
- Steam/Waydroid exclusion proof returned PASS;
- preserved pre-canonical stash contained only the rotated SSH recovery fingerprint;
- that fingerprint was promoted into canonical `docs/19-private-recovery.md`;
- stash vs current HEAD then returned no diff and the stash was dropped;
- no preserved stash remains.

## NEXT VALID STEP

Advance through Issue #9 using preserved `Asyraf2003/pc` Windows/hardware evidence before any new broad discovery. Battery/power, OLED/display protection, CPU/GPU/NPU, camera/IR, native keyboard-backlight, ambient-light sensor, Wi-Fi device/driver, Bluetooth controller, and USB4 host exposure are materially closed. Issue #9 hardware capability convergence is complete at the decision-bearing level. Secure Boot/sbctl finalization remains a late closure item unless it becomes causally required earlier.

Next hardware priority after baseline closure:
1. sensors/keyboard and remaining platform capability.

The host-level reconciler remains the canonical entry point for already-CLOSED specializations:

```bash
bash desired/host/zenbook/reconcile.sh apply
bash desired/host/zenbook/reconcile.sh verify
```

## PROOF REQUIRED TO CLOSE PROJECT BASELINE

The final baseline closes only when a fresh target independently proves:
- boot/storage/security GREEN;
- account/sudo GREEN;
- 127 native + 7 AUR intent satisfied;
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

- 12 Nov credential architecture decision: keep Howdy-first `secure-launch`,
  one-line PAM password fallback for the operator account, KWallet/KIO/KDE
  Connect/CopyQ, libsecret/GCR, TPM-backed SSH agent and NetworkManager
  `proton-wg`. Remove GNOME Keyring, Seahorse and the official Proton CLI
  dependency chain from desired intent. Browser launcher flags use the
  `basic` store to avoid Secret Service creation prompts, accepting weaker
  at-rest browser password/cookie-key protection; host migration first
  backs up browser metadata and refuses unknown keyring data. The canonical
  guarded one-time migration is `scripts/retire-gnome-keyring.sh`.
  Repo changes alone do NOT prove packages were removed or that every app
  remains popup-free after relogin.
