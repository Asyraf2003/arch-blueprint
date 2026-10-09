# CURRENT_STATE — Personal Arch v2

Updated: 2026-10-09
Phase: CLEAN RECONSTRUCTION — INSTALLER IMPLEMENTATION
Status: INSTALLER CANDIDATE IMPLEMENTED / SAFE CHECKS PASS / PHYSICAL PROOF PENDING

This file is the single current operational handoff.
Stable goal/method live in `PROJECT_DOCTRINE.md` and `AGENTS.md`.
Historical evidence/docs do not override this checkpoint.

## Latest bounded scope — Zenbook CLI Controls + Bash Hygiene (2026-10-09)

Operator authorization for this slice is canonical implementation and safe/read-only validation only. It does not authorize installer/other-work changes, a branch change, reset/stash/commit/push, `update-pc` execution, live deployment, receipt/rollback changes, raw-evidence edits or Openbox shortcut changes. The reconstruction checkpoint below is retained; its earlier commit authorization does not apply to this slice.

**FACT / canonical proof:**
- `desired/host/zenbook/bin/vol`, `mic` and `light` are regular executable mode-755 canonical payloads. Audio targets the default PipeWire sink/source via `wpctl`; integer percentages are bounded to 0..100, with explicit mute/unmute/status. `light` selects only `amdgpu_bl1` through `brightnessctl`, passes an explicit zero minimum, and describes driver percentage rather than nits. No argument means read-only status; invalid arguments are rejected before provider invocation. Provider errors retain their exit status.
- `helpme` documents all three commands and the already-existing Bash maintenance/audit dispatchers. Existing Openbox shortcut text and configuration are retained.
- Task-specific live `~/.bashrc` inspection established that `date` is an Indonesian-locale/time-format alias and that the `github-audit-command-wrapper-v1` shell function routes exactly five date-shaped arguments to `~/.local/bin/github-audit`, otherwise using `command git "$@"`. Both behaviors are now canonical. The audit executable remains an external provider; no executable named `git` was introduced.
- Canonical Bash keeps its interactive guard, prompt, color aliases, home-relative PATH precedence, zoxide/fzf integration when available, NVM and the accepted SSH agent socket. `update pc` still delegates to `~/bin/update-pc`. The excluded historical `~/bin/update` payload and its `update-pc` exclusion are retained.
- Existing pilots remain unchanged. The dynamic local-workflow batch discovers the three new payloads without a new installation mechanism.

**PROOF:** `python3 tests/test-zenbook-cli.py` passed 21 tests using an isolated PATH and temporary provider mocks. Tests cover every integer 0..100 for all three controls, decimal leading zeros, malformed/out-of-range/extra arguments with zero provider calls, status without mutation, mute/unmute idempotence, preserved mute while setting volume, missing providers, propagated backend errors, and Bash date/update/Git dispatch and essential integrations. The maintenance-dispatch test invokes only a temporary fake `update-pc`; the real maintenance command was never executed. Individual `bash -n` and ShellCheck 0.11.0 checks passed for all five changed Bash payloads. `pilot/bashrc.sh validate`, `pilot/helpme.sh validate` and `pilot/local-workflow-scripts.sh validate` returned `candidate_validation=PASS`; isolated receipt/rollback sentinels remained identical.

**STATUS:** canonical implementation and safe proof for this bounded scope are CLOSED. **GAP:** live materialization and physical behavior of the new controls, plus the external Git-audit provider's real runtime behavior, are not claimed by mock proof. No apply/enrollment/maintenance/Git mutation occurred. **NEXT VALID STEP for this slice:** report the uncommitted files and validation; any live apply or hardware test is a separate operator-authorized action.

## GOAL

Operator mission (2026-10-08): implement a single Arch ISO entry point for UM3406GA reconstruction with resumable native phases, automatic reboot continuation, private recovery separation, per-component proof, and a public-readiness audit. Repository implementation, safe tests, documentation, and a work-branch commit are authorized. Destructive execution on this workstation, public visibility changes, and history rewriting are not authorized.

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
- 130 native targets: 127 accepted workstation packages plus native reconstruction prerequisites `acpid`, `zram-generator`, `systemd-ukify`;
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

Openbox gesture checkpoint (2026-10-08):
- accepted live X11 behavior: natural two-finger scrolling and Touchégg three-finger DOWN show desktop, UP restore windows, LEFT/RIGHT Alt-Tab-style window switching;
- Touchégg 2.0.18 daemon was enabled/active and a single client successfully connected; four-finger LEFT/RIGHT workspace switching is configured but awaits explicit behavior proof;
- canonical Touchégg XML, Openbox autostart trigger, native package intent (`touchegg`, `wmctrl`), host reconciler, and `update-pc` reconcile hook are now committed;
- **PENDING**: operator pull and live gesture-reconciler apply/verify, then post-`startx` persistence and four-finger runtime proof. Do not mark this new slice CLOSED until these pass.

Bluetooth service/radio policy checkpoint (2026-10-08):
- Fresh-runtime failure was missing daemon activation: `bluetooth.service` inactive, and `bt status` timed out (`BT_EXIT=124`). After manual start, `bluetoothctl list/show` confirmed controller `hci0` (specific MAC omitted from current handoff for publication minimization) and `Powered: no`; `bt on` returned `BLUETOOTH=ON`, `bt status` returned `Powered: yes`, `BT_STATUS_EXIT=0`.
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

## Installer implementation proof (2026-10-08)

- `install.sh` is a real entry point: guarded Arch ISO storage/bootstrap/configure/reboot path plus installed-target continuation, status, verification, optional retry, interactive private recovery and explicit Secure Boot/TPM actions.
- Storage identity is generated fresh; ESP journal and encrypted-root phase files are durable. `--resume` has no partition/format dispatch; ambiguous interrupted formatting fails closed for explicit recovery. Root-target UUID checks prevent normal target actions on an unrelated installed machine.
- Canonical payloads are materialized directly; native/AUR lifecycle and existing host reconcilers retained. Host independent mode attempts input/SSH/gesture separately and classifies absent SSH recovery as GAP. DMI guards were replaced by causal interface/topology checks as explicitly requested.
- Automatic continuation uses a root-owned committed snapshot `/opt/arch-blueprint` and tty9 systemd oneshot; no root autologin or continuous reconciliation. Bluetooth boot default is radio OFF and BlueZ daemon enabled.
- Private recovery uses external files/Bitwarden with ownership/mode; passwords/passphrases are interactive provider primitives. No secret from the live workstation was imported. Howdy enrollment, provider auth and security reboot proof remain explicit.
- 18 safe Python/Bash tests PASS: critical error stop, independent error continuation/retry, checkpoint idempotence/interruption, no automatic reformat, crash identity adoption, process lock, data-only parsing, real-TTY recovery prompt routing, busy-disk refusal, operator-readable/root-owned source snapshot with private state protected, pure EFI identity parser, full mock first-boot and ISO resume branches, dry-run mutation traps, and semantic PAM anchor/password/nologin preservation.
- Bash syntax, ShellCheck 0.11.0 (installer and changed reconcilers), XML/JSON/payload/manifest checks, git whitespace checks and `systemd-analyze verify installer/*.service`: PASS. ShellCheck was downloaded into `/tmp`; no host package mutation.
- NVM provider v0.40.7 annotated tag resolves to accepted commit `f0b0c6bb0b281ceeb106c8cf9ab8fde141215092`; official Node v24.20.0 release manifest is available. These are provider availability proofs, not a runtime development-workflow proof. Neovim reconstruction restores its lock rather than updating it.
- Windows evidence was read directly from `/home/asyraf/projects/arch/pc/pc/zenbook-um3406ga`; no OEM binaries/ICC/XML imported. Feature matrix in `docs/26-hardware-feature-parity.md` distinguishes driver exposure from Dolby/NPU/GPU/video/AI workload proof.
- Docker CLI exists but daemon socket is absent; QEMU executable is absent. No daemon/tool installation or physical test was done. Mock/dry-run/static validation is the available safe proof; no VM/real install PASS is claimed.
- Public audit script scans working tracked/untracked/ignored files, refs/reflog/history and all local objects plus Git config without printing matched values. Initial full-object scan: 152 working files, 617 historical blobs, 3 author identity variants. No high-risk secret regex matches; historical UUID/MAC/fingerprint and author/host metadata remain in private history. Ignored generated Python bytecode is not source.
- Public disposition: keep original private; recommend a sanitized new public tree/history. Visibility, history, keyslots and firmware on the development workstation were not changed. `docs/27-public-readiness-audit.md` documents limitations; THIRD_PARTY_NOTICES records GPLv2 NumberPad derivative obligations separately from project MIT.

The implementation candidate is **IMPLEMENTED_UNVERIFIED on actual fresh hardware**. Existing GREEN belongs to its persisted behavioral evidence; it is not transferred automatically to a future install. Run `bash tests/check.sh` with ShellCheck installed; physical test instructions are in README and the architecture/runbook docs.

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
- installer integration and safe tests are implemented as a candidate; actual Arch ISO execution, physical reboot/resume, enrollment and end-state behavior remain unverified. Hardware exposure mapping is already closed and must not be rediscovered.
- late-stage boot/security closure: establish the intended Secure Boot/sbctl key state only when the workstation baseline is mature enough for final security proof, rather than letting non-causal security work block current capability convergence.

Fresh-reconstruction housekeeping closure on 2026-10-07:
- Steam/Waydroid exclusion proof returned PASS;
- preserved pre-canonical stash contained only the rotated SSH recovery fingerprint;
- that fingerprint was promoted into canonical `docs/19-private-recovery.md`;
- stash vs current HEAD then returned no diff and the stash was dropped;
- no preserved stash remains.

## NEXT VALID STEP

Review/release the committed candidate on `feat/zenbook-reconstruction-installer`, then separately authorize a fresh physical/UEFI-VM installation. Remote availability/merge has not been performed in this implementation session. Do not run storage/enrollment against the development workstation.

Handoff conflict repaired: the previous header/GAP/next-step text requested further hardware discovery while its own persisted evidence declared Issue #9 capability exposure complete. Reuse the closed evidence; do not re-probe the workstation. Feature parity beyond driver exposure remains unproven.

Mutation gate: repository files and safe temporary/mock tests only. Fresh physical install and Secure Boot/LUKS enrollment on real hardware require a separate operator-approved execution.

The existing host reconciler remains the composition owner for input, SSH TPM, and gesture specializations. Preserve its GREEN behavior while adding capability-aware installer integration.

## PROOF REQUIRED TO CLOSE PROJECT BASELINE

The final baseline closes only when a fresh target independently proves:
- boot/storage/security GREEN;
- account/sudo GREEN;
- 130 native + 7 AUR intent satisfied;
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
