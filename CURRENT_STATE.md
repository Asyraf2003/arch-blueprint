# CURRENT_STATE — Personal Arch v2

## Active checkpoint — 14 November 2026

GOAL: finish relevant Arch Blueprint work and close PR/Issue backlog until v2 is
independently GREEN, stable, recoverable and reconstructable. PHASE: final
workstation acceptance and independent reconstruction/security proof. **The
whole project is NOT GREEN.** GitHub is the remaining-work backlog.

Operator intent: **Arch + Arch Blueprint**, with native package/system/application
owners. The Frankenstein runtime/MVP is retired. Nix/Gentoo names in the doctrine
remain design references, not runtime dependencies. Boot-generation menu work is
explicitly deferred. Preserve accepted features, private data and recovery.

Publication: authenticated **Asyraf2003**, one file per commit/push, with
`Co-authored-by: Enliani <349168006+enliani01@users.noreply.github.com>`.
This supersedes older Liya-publisher wording. Do not rewrite published history.

## Active update pc correction — Issue #398

Operator-selected immediate priority: explicit update pc automatically discovers
all operator-applied configuration/scripts/package intent in native configuration
boundaries, including new non-executable files, without per-file enrollment or
repeated approval. Working live configuration is latest intent; actual credentials,
profiles, cache and runtime stay outside publication. Existing component aliases
are preserved; newly discovered files use mirrored home/etc/usr-local paths.

Implemented in the existing maintenance owner: centralized root discovery,
pacman mtree default comparison, fixed read-only root discovery, new/nested and
non-executable files, modes and observed deletions, package removals and one-file
publication. Existing native hidden helper/settings directories are captured as
ordinary-file snapshots; their providers' symlink contracts remain intact. Model
binaries, build receipts and private/runtime state stay excluded. Original owner
aliases remain compatible; no new file requires registration.

Native `source ~/bin/.bashrc; update pc --git-only` completed exit0 with
`CONFIGURATION_DISCOVERY=PASS files=173`, `NATIVE_CAPTURE=PASS`,78 managed links
and `UPDATE_PC_GIT_ONLY=PASS`; it published the actual operator's bash-init.bash
(mode0644), source-based bashrc, current audio/configuration and implementation,
one file per commit as Asyraf with Enliani co-author. The final resumed native pass also
covered hidden-provider settings:207 captured files, NATIVE_CAPTURE/78links/PASS,
remote main equals7723825b3a0aa35c4a041f0ef89f740bfe02e5e6 and worktree clean.
An externally terminated intermediate run left one unpublished commit; exact
commit-order resume preserved it and completed publication without reset.
Final privacy projection also keeps non-secret settings from mixed JSON/INI files
while omitting actual credential fields; live files and external-credential
references are preserved. Its native incremental publish/readback is the last check. Relevant proof:20 maintenance
regressions (new app/nested/non-executable/hidden config, mode/delete, removed
packages, credentials/runtime separation and local-remote per-file authorship),
22 CLI,3 presentation and4 native-entry tests PASS. No package update or live
service/boot change was performed by the git-only command.

## Current proof and closed boundaries

- **Latest physical boot accepted:** running `linux 7.3.4-arch1-1` matches installed
  `linux 7.3.4.arch1-1`; installed LTS is `6.18.63-2`. Operator explicitly confirms
  this restart unlocked SSD automatically and reached normal desktop. Native boot
  owner `verify` passes content/PCR signatures for BOTH UKIs and canonical inputs/
  TPM policy. `BootCurrent=0000` matches the owned direct Arch Blueprint UKI;
  native `cryptsetup open --test-passphrase --token-only` succeeds on slot2.
  No boot/LUKS/enrollment/firmware changes or agent-triggered reboot were made.
- **Secure Boot remains OPEN:** installed sbctl `0.18-2`, but no local signing
  hierarchy (`sbctl status: Installed=no`); Setup Mode disabled, Secure Boot
  disabled, Microsoft/vendor PK/KEK/db retained. PCR signatures are separate from
  Secure Boot signatures. Preserve password slots, old TPM tokens and preferred
  working RSA2048 slot; do not repeat the closed RSA3072/priority repair.
- **Frankenstein runtime removed:** pacman removed only `frankenstein-core` and
  `frankenstein-openbox` `0.2.0-1`; native Arch dependencies remain. Before removal,
  both legacy services were disabled/inactive, no runtime consumer was found,
  and xinitrc/Openbox/vol/mic resolved to Blueprint. All77 managed links still
  match. Installed snapshot equals actual package inventory after removal;
  provider coverage PASS. Releases retained in pacman cache for historical
  recovery generations. Old private archive directory names/hostname migration
  compatibility are historical input layouts, not runtime dependencies.
- **Fresh session executable fixed:** xinitrc directly executes
  `~/.local/bin/openbox-session-start`; main now retains its required executable
  bit (`e8dd6ab`). Existing normal desktop operation is preserved.
- **Native package intent:** current manifests, installed.json, providers.json,
  toolchains.json and five local PKGBUILDs own their existing classes. Signed
  vendor `chatgpt-bin` is explicitly retained by the14Nov operator override;
  historical AUR chatgpt-desktop/retired hotkeys remain excluded. NPU XRT packages
  are installed; prior real GEMM PASS proves only the diagnostic workload, not
  NPU ASR/camera acceleration.
- **Copilot accepted:** all physical letter shortcuts work while held (operator
  report). Current all-level F23 mapping, XKB reset recovery and native systemd
  restart supervision preserve standalone Copilot/Super+Copilot and normal
  Super. Native private-display48-action proof and real G OFF/ON proof are valid.
  Use physical labels in helpme; absent UM3406 media keys remain omitted.
- **Maintenance accepted:** operator's update/clean/info PASS; native managers
  had0/0 failed units at closure. Explicit update captures approved live intent;
  no unattended reverse reconciliation. Cleanup preserves browser cookies/site
  storage/tokens/sessions, runtimes/models and actual recovery generations while
  clearing allowlisted disposable caches. Native655.8MiB expanded cleanup and
  prior8.15GB cleanup proof remain valid; do not rerun cleanup for confirmation.
- **Home and services:** canonical main is `~/projects/arch-blueprint`; developer
  state resides under `projects/.tools` with accepted HOME aliases. Vaultwarden
  production data is `~/projects/infrastructure/vaultwarden/data`; native move,
  same Compose identity/mount/image/health and restored backup activation PASS.
  Temporary completed-cutover backups were removed; actual recovery preserved.
- **Audio implemented/deployed/tested:** PipeWire+EasyEffects, OEM Dynamic/Balanced
  with final limiter, measured four-path KEMAR HRTF, native route descriptions,
  unknown endpoints flat. Conversation ANC stays in existing AI owners: RNNoise
  standard model, VAD off, wet65%, no added gate. Native synthetic DSP/routing,
  AI audio lifecycle and F9/F10 dispatch PASS. Subjective quality, physical jack/
  AZ15 spatial and codec observation are still operator acceptance, not inferred.
- **Drive/phone:** MYPC normal7/7 native sync and archive-before-delete/Trash
  proof accepted; timers/watchers run in AI AND default modes. Preserve seven
  remote IDs, listings, exclusions and histories; no resync/force/reset/pruning.
  Copilot G fix and actual H wireless ON/OFF PASS, restored original mode.
  Avahi/ADB discovered the existing trusted phone after a simulated stale endpoint;
  physical cross-network handover remains unproven. Do not send private messages.
- **Daily AI proof:** native post-VAD global dictation17 cases and26 units PASS,
  speech/noise rejection/focus guard/clipboard cleanup proven on private public
  fixtures. Source is deployed; no automatic listener or saved personal audio.
  Camera/IR/OCR/captions/TaskFirst/OLED have their existing native owners and
  scoped proof. Subjective camera/caption/dictation acceptance stays #364.
- **OLED interrupt:** this boot's probe failed11:41 after the12s bounded metadata
  wait: `identitas/transform/filter eDP-1 tidak lengkap`, no lease. Current
  status/ready and exact10Nov source/panel proof PASS. Existing `oled _session`
  recovered the worker; active-session PASS and user failed list clear. Root cause
  of initial missing metadata/next natural startup acceptance remains #397; no
  speculative timeout increase, display modeset, or false root-cause closure.

## Recovery facts and limits

- Five original recovery domains were accepted12Nov; this is **not** whole-project
  or fresh-device parity. Ext4 CURRENT/PREVIOUS-GREEN manifests, immutable proofs,
  rollback history and exact prior kernel archive remain preserved. Current source/
  packages changed since the old GREEN; never carry that attestation forward.
- Domain4 Google kit: native encrypted upload/readback/decrypt, SQLite checks,
  passphrase seal and COMPLETE publication PASS. The operator independently saved
  Gmail/password/eight unused Google2FA backup codes/recovery passphrase without
  disclosing them. The restorer is bundled and needs no private GitHub access.
  It is a **point-in-time snapshot**. Fresh-environment old-vault client login and
  actual encrypted-item readability remain unverified (#395).
- Domain3 Vaultwarden automatic encrypted backups are AI-mode only; manual backup
  stays available. MYPC auto-sync is independent of that policy.
- Keep `arch-blueprint`, `vault`, `arch-credentials` separate and private. Raw age
  identity exists in private credential history. Public Blueprint publication
  requires current-tree/history privacy review and separate authorization; no key
  rotation, visibility change or history rewrite is approved.
- Legacy SSH passphrase remains unrecovered, autoload disabled. Accepted GitHub
  HTTPS works. Do not repeat credential probes or generate/rotate keys. Root/user
  rclone private configs remain distinct. Host aggregate verify historically stops
  at that known SSH branch; independent component proof remains valid.
- Offline package archives were incomplete; captured provider intent alone cannot
  certify offline restoration. Do not download/rebuild the whole cache for a new
  audit without a concrete reconstruction dependency.

## Remaining backlog and proof gates

- #364 P0: final manual workstation acceptance and actual remaining hardware/audio
  failures. One consolidated operator checklist is pending; fix reported failures.
  Selected-screen OCR provider repair is now CLOSED: native xfce4-screenshooter
  is declared/installed; existing six-case private-Xvfb/public-fixture proof PASS
  (real region, file, cancel, blank/invalid preservation, query). No private capture.
- #393 P0: independent fresh Arch reconstruction remains OPEN. Exact target:
  `~/projects/maintenance/blueprint-fresh-20261114`,64GiB qcow2/private OVMF/vTPM,
  2vCPU/4GiB; only loopback SSH22293 and readonly native9p source share. Verified
  official Arch2026.11.01 ISO SHA256/signature (Pierre key3E80CA...54449A5C);
  installed ASCII-armored Arch keyring was dearmored only into a disposable file.
  ISO booted through UEFI; native TPM firmware/driver/system/libraries, DNS and
  exact disk serial `BPV2FRESH20261114` PASS. New1GiB ESP plus LUKS2/ext4 root
  created. **ROOT_READY; base installation was interrupted**. On the current native
  observation QEMU PID is missing and SSH22293 is refused; vTPM process is still
  alive. No guest failure cause is inferred. Retain exact disk/NVRAM/vTPM/journal
  and `proof/install-base.log`; resume this target, never rerun its formatting step. Source frozen at
  `2f4ff464a80125f3fce361fab9694fbc2d6fcdb1` in the readonly shallow Git source;
  do not silently replace it or recreate/format this target. Native ISO lacks Git;
  target Git will clone the source after pacstrap via arch-chroot and verify SHA.
  QEMU/swtpm exact PIDs are in `run/qemu.pid`/`run/swtpm.pid`, actual argv and
  `target.json` retained. Native QMP/prelaunch proof is in `proof/prelaunch.json`.
  The HTTP bootstrap failed; direct readonly9p succeeded and HTTP was retired.
  Private test inputs/SSH key are synthetic guest-only, never production credentials.
  No installed-system boot, TPM automatic unlock or full parity is claimed yet.
  This VM cannot certify physical peripherals or a second physical PC.
- #394 P1: Secure Boot/sbctl finalization after independent recovery readiness,
  reviewed exact signing/enrollment/PCR7 transition and specific approval.
- #395 P1: recovery from independent Google artifact into an isolated server/client,
  with locally entered secrets and old-account readable-item proof. Never replace
  the production data/server or print private vault content.
- #396 P1: compatible second physical PC identity/access and native proof missing;
  adapt host facts rather than copy Zenbook UUIDs/TPM/EDID/security state.
- #99 optional: Miracast needs an available compatible receiver; no receiver proof.
- #397 P2: discriminate/reproduce OLED startup metadata failure on natural session.

All52 historical PRs were reviewed against current main and **closed as
superseded**, with original body/history retained and explicit current-owner/
remaining-gate rationale. GitHub now reports0 open PRs. This does not certify
unperformed acceptance. All62 obsolete Issues were disposed with explicit evidence/remaining-owner
links; seven active Issues above remain decided and concretely blocked or pending. Boot menu selection stays deferred.

NEXT VALID STEP: complete Issue #398 with focused regression and real native
`update pc --git-only` publication/readback, one file per commit as Asyraf + Liya.
Then return to #393: current QEMU PID is missing, not a live install; inspect/resume
its same source-pinned ROOT_READY disk and vTPM without reformatting. Routine
isolated guest install/security/boots remain authorized; physical host changes
and production cutover stay gated.

Maintenance npm-inventory failure fix is deployed at ec1efa3: failure list now
exists before provider calls, preserves prior toolchains and continues independent
unit capture. New regression49ee263 and all11 maintenance cases PASS.

Recent relevant validation:13 VPN,8 shortcut,4 Domain4,11 maintenance,4 native
entry,22 CLI,13 recovery-generation cases PASS; package/provider coverage PASS;
changed Markdown relative links and diff whitespace PASS. Proof is scoped to
these behaviors. Latest Ephemeral guest CI43580739367 at2f4ff46 PASS; package-exclusion and Wi-Fi
CI43579612766/43579610413 PASS. Update PC CI43579607039 PASS (maintenance and
native Copilot routing); obsolete canceled predecessors are not passing proof. Full independent reconstruction
remains NOT_PROVEN.

Temporary work files may be removed after successful verification. Preserve
unfinished-cutover rollback and actual recovery generations. Existing uncommitted
EasyEffects application runtime state predates this task; preserve it, and do not
attest a dirty current generation GREEN. A separate live bashrc change appeared
during this task and is also preserved outside its commits. Host recovery CURRENT
0271476b is non-GREEN; PREVIOUS-GREEN13285a4e remains intact.

Detailed earlier evidence/identities are retained in Git history at
[the pre-closure handoff](https://github.com/Asyraf2003/arch-blueprint/blob/0ca1a976e3ce845b1f829527b202e8456c1d391c/CURRENT_STATE.md).
That record is historical evidence, not an alternate scheduler. Current doctrine,
operator intent and this checkpoint supersede its old pending/next-step prose.
