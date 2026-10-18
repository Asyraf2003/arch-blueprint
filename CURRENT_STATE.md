# CURRENT_STATE — Personal Arch v2

Updated: 2026-10-19
Phase: INSTALLER IMPLEMENTATION — DRAFT PR #92 / PHYSICAL RECONSTRUCTION PROOF PENDING
Status: RESUME + CANONICAL PAYLOAD + EVIDENCE GATES IMPLEMENTED; NO INSTALLER E2E PASS

This file is the single current operational handoff.
Stable goal/method live in `PROJECT_DOCTRINE.md` and `AGENTS.md`.
Historical workstation runtime evidence below is retained; it does not certify this installer.

## Installer checkpoint (2026-10-19)

**GOAL / authority:** installer-only reconstruction from canonical main, with explicit
operator authorization for safe tests, commit/push and existing draft PR #92 updates.
Dedicated worktree: `/home/asyraf/projects/arch-blueprint-installer`, branch
`feat/one-command-clean-installer`. Do not touch feature payloads, other agents'
worktrees or unmerged feature PRs. No merge is authorized.

**FACT / implemented:**
- Environment-aware `bash install`; read-only check/plan, ISO/target resume and reports.
- No default disk. Exact device-specific ERASE confirmation, firmware-default and busy
  device checks precede writes. GPT/2 GiB ESP/LUKS2/ext4 identities and the original
  revision are durably journaled. Resume never dispatches partition/format operations.
  Cleanup releases only owned resources after identity rechecks; foreign mounts remain.
- Independent committed snapshots omit ignored files, secrets and worktree pointers.
  Root/asyraf/guest passwords remain interactive; canonical sudo policy is retained.
  Native mkinitcpio/sbctl produce direct UKIs, with per-file JSON signing checks and
  exact ESP/BootCurrent validation. Microsoft/OEM defaults are required and retained.
- Native/AUR dependencies, canonical payload bytes/modes/owners and existing host
  reconcilers are integrated. Dynamic bin discovery carries future promoted features.
  NVM/Node/Codex, editor providers, guest session and local database are orchestrated.
- Official Vault recovery requires explicit old-server-off/USB confirmation and
  independent health proof. Projects/private mappings are explicit; secret targets
  must be untracked and ignored. Missing inputs cannot produce completion receipts.
- Ordinary authenticated login starts provisioning; the final reboot/login launches
  canonical Openbox and verification once. No autologin. Interrupted handoffs retry.
- Mode-0600 text/JSON reports require every contract. Missing/stale runtime acceptance
  cannot yield READY. Acceptance binds to boot/revision/packages/security artifacts.
  Compatibility is bounded to the observed transaction/runtime, without update immunity.

**PROOF / safe checks:** 78 installer tests PASS, including simulated fresh-format ->
pacstrap failure -> resume with exactly one format sequence, cold ISO recovery,
resource preservation, stale package-lock refusal/recovery, PAM and signing semantics,
Git snapshots/private restore, report completeness and graphical handoff failures.
Bash syntax, Python compile, ShellCheck 0.11.0 and whitespace checks PASS. Push/PR CI
and GitGuardian passed at `a8d2fbd`; latest head checks are linked in PR #92.
Existing exclusion (6), maintenance-worktree (5), database (17), keyboard watcher (4)
and OSD (6) tests passed. Two broad CLI Bash failures reproduce on unchanged upstream
bashrc (operator PATH and optional zoxide/fzf); feature behavior was not changed.

**PROOF / fresh unmodified candidate:** `a8d2fbda9620b04ca6186fb2ee8f534081afbc57`
(tree `49c5b6de08fa6c922aaeee30a8377544eb25d6bc`) ran against a separate fresh 80 GiB
QCOW2 with official Arch ISO 2026.10.01, SHA256
`684ded26c63240ff4a41e8c25ee84ea6da233f557364821f13d12c2b0a9059a5`.
KVM uses emulated UM3406GA-VM-TEST DMI, persistent swtpm and test-only EDK2
stable202608 (`2970e5699ba6267f3384ffab20f96647578aebc8`) with upstream
SecureBootDefaultKeysDxe and an independent public fixture certificate. Tools were
signature-verified/extracted into a private cache; host packages/firmware were untouched.
Signed cached packages accelerated downloads with normal signature verification.
This uses direct official ISO kernel/initramfs, not Ventoy/menu proof.

- Native check/plan resolved all 128 canonical native packages. Explicit erasure,
  GPT/ESP/LUKS2/ext4 and native pacstrap/chroot/accounts/both signed UKIs succeeded.
- SIGKILL during pacstrap retained ROOT_READY and native db.lck. Unmodified resume
  recovered the abandoned lock, preserving root/LUKS identities without reformatting.
- Declining enrollment retained BOOTSTRAPPED and cleaned owned resources. A newly
  booted ISO cold-resumed the same disk without reformatting or reasking passwords,
  then enrolled Microsoft/fixture OEM keys and reached CONFIGURED/bootstrap PASS.
- Signed UKI boot reached native login with Secure Boot enabled. `/etc` is 0755,
  `/etc/shadow` 0600; D-Bus/NetworkManager were active without manual repair.
- Authenticated asyraf TTY login automatically started provisioning. Native update,
  yay build and the full foreign manifest succeeded (including python-dlib/Howdy).
  Actual postboot TPM enrollment created a PCR7 token/slot 1, retaining recovery slot 0.
- Canonical payload application passed. The existing input adapter then refused the
  absent physical `ASUP1415:00 093A:300C Touchpad`. No adapter/feature was changed or
  bypassed. packages.done/tpm.done exist; payloads.done does not. Private text/JSON
  reports correctly say FINAL: FAILED (OPENBOX failure, remaining checks UNVERIFIED).
- Subsequent poweroff/start with no ISO/direct kernel or passphrase/keyboard input
  unlocked the same root. Boot ID changed from 6adff506-d8b3-42a5-be18-76aab5b8b7a3
  to 7ef418ff-8df2-4754-bbaa-9bbf38014971; root UUID stayed
  931bdee2-57d8-4e8d-bb55-e59ba096daa1. Secure Boot, exact BootCurrent ESP,
  embedded UKI/kernel, native signing-hook ownership, account policy, both package
  manifests, target context and payload verification passed independently afterward.
  Package-set SHA256: 876f49aea6b78209739a894e4890d9894a805836cb619eabd96ec277d58e3653.

Earlier test-assisted a9aa45a runs exposed native swapon syntax, cached blkid ESP
probing, protected sudoers reads and pacstrap inherited /etc mode bugs. These fixes
are included in the fresh candidate above, which needed no probe bridge, lock-helper
injection or manual directory repair. Existing regressions cover the fixes.
The virtual systemd 262 NvPCR setup/product/login services still fail with missing
NvPCR indexes; successful PCR7 LUKS unlock does not establish all TPM services GREEN.
VM/helper processes are stopped and the memory-only disposable credentials retired.
Private temporary evidence: `/home/asyraf/.cache/arch-blueprint-installer-vm.lt5rNR9Z`.
No actual workstation disk write, enrollment or private Vault restore was executed.

**GAP / blockers:**
- Physical UM3406GA input/gesture/NumberPad/audio/Howdy/password/guest and Openbox
  acceptance remain unproven through this installer. VM touchpad refusal is the
  reached hardware boundary; do not invent a hardware bypass to obtain READY.
- Physical firmware, PCR7 auto-unlock and recovery-passphrase behavior still need
  independent proof. Virtual NvPCR service incompatibility remains unclassified.
- Vault recovery needs old-server-off, recovery USB/key/passphrase and Tailscale.
  Official bootstrap has no general resume for existing data; partial recovery must
  be preserved and completed through the official procedure before continuing.
- Explicit recovery sources are required for canonical references lacking payloads:
  github-audit, emoji-grid.rasi and the OLED wallpaper. Do not fabricate feature files.
- Formatting interrupted before ROOT_READY requires explicit storage recovery;
  resume must not infer completion or automatically format again.

**NEXT VALID STEP:** use a disposable physical UM3406GA target plus the canonical
recovery inputs to pass the reached hardware/private boundary and final reboot/X11
acceptance. Keep PR #92 draft; do not merge or claim E2E/READY/100% identity.
**Readiness estimate:** 70% implementation/proof maturity, not an E2E success rate.
Fresh virtual ISO -> cold resume -> signed boot -> AUR -> TPM reboot is proven;
physical reconstruction and private/runtime acceptance remain open. Historical
workstation GREEN below is separate evidence and does not certify this installer.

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
