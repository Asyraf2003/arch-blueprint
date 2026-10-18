# CURRENT_STATE — Personal Arch v2

Updated: 2026-10-18
Phase: INSTALLER IMPLEMENTATION — DRAFT PR #92 / PHYSICAL RECONSTRUCTION PROOF PENDING
Status: RESUME + CANONICAL PAYLOAD + EVIDENCE GATES IMPLEMENTED; NO INSTALLER E2E PASS

This file is the single current operational handoff.
Stable goal/method live in `PROJECT_DOCTRINE.md` and `AGENTS.md`.
Historical workstation runtime evidence below is retained; it does not certify this installer.

## Installer checkpoint (2026-10-18)

**GOAL / authority:** operator explicitly authorized installer-only changes, safe tests,
commit/push and updates to existing draft PR #92 on `feat/one-command-clean-installer`.
Dedicated worktree: `/home/asyraf/projects/arch-blueprint-installer`. Feature worktrees,
feature payloads in `desired/host/zenbook/bin/`, other branches and PR merges are excluded.
This current authorization supersedes historical per-slice no-push/no-branch gates.

**FACT / implemented:**
- Environment-aware `bash install`; read-only check/plan, ISO + target resume and evidence reports.
- Device-specific erasure and fresh preflight; ISO ESP journal with generated identities,
  exact original revision, mounted-target adoption and rebooted-ISO identity checks.
  Resume contains no partition/format dispatch. Pacstrap/chroot failures retain the stage.
- Self-contained committed Git snapshots omit ignored files, credentials and worktree pointers.
  Native mkinitcpio/sbctl signing, root/operator/guest accounts, BlueZ radio-off policy,
  first-login handoff and automatic reboot requests retain explicit security prompts.
- Installer payload mapping restores bytes/modes/owners and dynamic canonical bin content,
  including the separate ds/secure-launch targets. Existing host adapters remain owners.
  Native/AUR updates, NVM pin, Codex login, Lazy lock/Mason providers and dev database are integrated.
- Official Vault bootstrap is gated by old-server-off/USB confirmation and independent health.
  Distinct Bitwarden imports, project origins and explicit private file mappings are validated;
  secret destinations must be untracked and ignored. Reports contain only check results.
- Every required report check is mandatory: omission, stale acceptance, unavailable runtime
  or missing private/external input cannot produce READY. Acceptance is tied to boot,
  canonical revision, package set and security artifacts; compatibility is bounded to
  the tested package transaction plus accepted runtime, without future update immunity.

**PROOF:** 78 installer tests PASS locally, including real temporary Git private-file
restore/drift/refusal, worktree-snapshot independence, disk refusal/error cases, PAM
semantic gates, UKI PE section bounds, report omission/permission gates, failure-stop
semantics and a mocked fresh-ISO pacstrap failure followed by resume. That simulation
records exactly one partition/ESP/LUKS/ext4 creation and retries pacstrap before chroot
and reboot. Bash syntax/Python compile PASS. Existing exclusion (6), maintenance
worktree (5), database (17), keyboard watcher (4), OSD (6) checks also pass. The broad
CLI suite has two pre-existing Bash failures (hardcoded /home/asyraf PATH and unguarded
optional zoxide/fzf providers); both reproduce on the unchanged upstream bashrc.
These are feature-owned baseline/test conflicts and were not changed by the installer. No disk/enrollment/firmware/recovery action
was executed on the development workstation. CI result is recorded in PR #92.

**Latest boot correctness delta:** upstream `sbctl` verify implementation returns zero
for unsigned/missing artifacts. Verification now requires JSON records for both exact
UKI paths with integer `is_signed=1`; absent/duplicate/wrong/unsigned records refuse
PASS. UEFI entry creation and BootCurrent checks match the generated ESP GPT UUID,
not merely an old identical label. Explicit operator ownership for `.local` and
`.local/state`, public mode for nonsecret kernel/config files, and ESP `umask=022`
remove root-created path/permission blockers to first-login materialization and proof.
The ESP staging transition uses ordinary unmount/remount, avoiding unsupported
MS_MOVE under shared ISO mount parents; the fresh-failure/resume simulation rejects
any move operation and still passes.
ShellCheck 0.11.0 runs from a temporary downloaded binary; the host package set was
not changed. The preceding push/PR CI at `855d281` passed; final head CI is linked in
PR #92. No merge was performed.

**Latest one-command handoff delta:** after the post-provisioning reboot, an
ordinary authenticated `asyraf` TTY login now launches the canonical Openbox session
and a verification terminal once. No autologin or feature payload changes. The provisioning lock is released before
starting X so the nested verifier can acquire its own lock. The
canonical Bash profile is restored when X starts; failed startx retains the retry.
A durable prepared handoff can finish after interrupted finalization, while an
unobserved TPM reboot is retried before opening the session. Direct phase failures,
explicit fail calls and interruption handlers record the failed phase without raw
command/secret output. Verification first invalidates old READY, including before cancellable acceptance prompts, and records
revision/tree, boot ID and package-set hash in text/JSON. Eleven added tests cover
these branches, including a complete mocked provisioning sequence, finalized-state
retry, failed X, stale READY invalidation and context whitelist. All 51 installer
tests, Bash parser, ShellCheck 0.11.0 and Python compilation PASS locally. Latest
head CI and commits are recorded in draft PR #92; physical success is still unproven.

**Latest ISO recovery delta:** failures after read-only ESP mount previously left
resources busy for the next resume. Fresh install and rebooted-ISO resume now track
only their own temporary ESP, newly opened cryptroot and newly mounted target.
Exit/signal cleanup unmounts only those resources, rechecks root/mapper device
identity and preserves foreign or replaced resources with an explicit PENDING result.
Adopted pre-existing mounts are never claimed for cleanup. Completed ext4 formatting
plus valid UUID/type is durably recorded as ROOT_READY before mounting, so later
mount failures can resume; failed/empty/malformed identity probes cannot stamp
format completion. Journal fields now require the exact UUID/commit shape, and Git
source/snapshot inspection failures are propagated instead of treated as empty clean
output. Nine new tests cover cold-ISO validation/mount/cleanup, wrong metadata/root,
failed mounts, termination, foreign identity and the formatting-to-mount boundary.
All 60 installer tests, ShellCheck, Bash syntax and Python compilation PASS locally.
No real disk/mount/enrollment operation was executed by these mocked tests.

**Latest native ISO delta:** official Arch ISO 2026.10.01 (SHA256
`684ded26c63240ff4a41e8c25ee84ea6da233f557364821f13d12c2b0a9059a5`)
boots under KVM/OVMF with its official kernel/initramfs and a serial console.
QEMU 11.1.2, OVMF and dependencies were signature-verified and extracted to a private
temporary cache; no host packages or firmware were changed. Only an 80 GiB regular
QCOW2 disk and the read-only ISO are attached. DMI is explicitly emulated, so this
is not ASUS hardware evidence or a Ventoy/menu test. Candidate `5708c13` passes
native ISO check/plan and resolves all 128 canonical native packages. The first
install attempt refused before formatting: `swapon --output NAME` is not supported
by current util-linux (`--output` abbreviates `--output-all`, leaving NAME as a
device operand). The installer now uses the explicit read-only `--show=NAME` query;
a regression executes the native provider instead of mocking away its syntax.
EXIT cleanup now explicitly exits with its resulting status: a failed EXIT trap
return alone otherwise preserves an original zero process status. All 62 tests,
ShellCheck and Bash syntax passed for that delta.
The corrected swap query then passed actual erasure cancellation (no partitions
created), explicit selected-device erasure, GPT/ESP/LUKS2/ext4 and pacstrap startup.
A SIGKILL injection during package download retained the same root/LUKS identities
and ROOT_READY, but mounted resume exposed an abandoned native `db.lck` blocker.
The new installer helper removes only an empty regular lock owned by root after
process inspection and path/inode checks; active package processes, symlink paths,
hardlinks, unknown ownership/content or inspection failures preserve the lock.
It runs only after target identity validation, before retrying pacstrap or the
postboot native/AUR transaction. The helper
was exercised as root against that exact virtual target and recovered its stale
lock; the original pinned installer then resumed pacstrap without formatting.
This test-assisted recovery is distinct from a fresh run of the new candidate.
All 71 installer tests and ShellCheck pass, including a changing lock, unavailable
process inspection and postboot refusal before any transaction/completion receipt.
Further virtual installation proof is pending.
Temporary VM workspace: `/home/asyraf/.cache/arch-blueprint-installer-vm.lt5rNR9Z`.

**Latest virtual bootstrap proof / firmware boundary:** the pinned candidate
`a9aa45a` completed real pacstrap (820 resolved packages/dependencies), entered
arch-chroot, configured native passwords for root/asyraf/guest, generated both UKIs
and signed them through native sbctl/mkinitcpio. Independent target JSON signature
verification returns success for both exact UKI paths. Versions: sbctl 0.18-2,
mkinitcpio 42.2-1, systemd 262-1, linux 7.2.11.arch1-1, linux-lts 6.18.57-2.
At the preceding checkpoint, enrollment stopped when `sbctl enroll-keys -m -f` could not read OVMF's
absent dbDefault; the journal remains BOOTSTRAPPED, not CONFIGURED or READY.
No firmware-key-retention bypass or target boot success is claimed. A disposable
volatile-default fixture write was refused by OVMF; this is a virtual firmware
capability boundary, not permission to change real hardware policy.
The candidate now checks both volatile dbDefault/KEKDefault signature-list bounds
in ISO preflight, before disk selection/erasure, and again immediately before
enrollment. This guard is proven to refuse the actual virtual firmware. A read-only
check of the active Zenbook's default databases passes (attributes 6, sizes 8529/3950
bytes); no workstation firmware was modified. These checks preserve the accepted
Microsoft/OEM retention policy; absent, unreadable, nonvolatile or malformed defaults
refuse instead of silently enrolling a reduced trust set. All 75 installer tests,
ShellCheck and Python/Bash syntax pass; latest head CI is recorded in PR #92.

**Latest account-proof delta:** native sudo owns `/etc/sudoers.d` with root-only
traversal (0750). The final account check previously attempted unprivileged stat/cmp
and could falsely fail an otherwise correct target. These reads now use accepted
sudo access, preserving exact owner/mode/content checks. The regression verifies
success through sudo and refusal for changed metadata/content. All 76 tests passed
for that delta; the corrected account check also passes as the real VM operator.

**Latest virtual boot / TPM proof:** a test-only EDK2 stable202608 firmware build
(`2970e5699ba6267f3384ffab20f96647578aebc8`) includes the upstream
SecureBootDefaultKeysDxe driver and a separate public fixture certificate. No host
firmware/OEM key material is copied, and no installer enrollment policy is relaxed.
Both volatile default databases pass the candidate preflight. Cold ISO resume found
a real provider bug: cached `blkid -s PART_ENTRY_TYPE` returns empty for a valid ESP.
The candidate now uses low-level `blkid -p` and separately checks its exit status;
wrong types or failed probes (even with plausible output) refuse before mounting.
The pinned a9aa45a test used an explicit probe-only shell bridge to continue without
changing its recorded revision. It retained the root/LUKS identities, skipped
pacstrap and passwords already configured, enrolled Microsoft/fixture OEM keys,
created the exact ESP boot entry and reached ARCH_BOOTSTRAP=PASS / CONFIGURED.
This remains test-assisted execution, not a fresh E2E run of the latest candidate.

The virtual target then booted its signed UKI and accepted its LUKS passphrase.
Independent BootCurrent/ESP-path and embedded UKI/kernel checks pass; kernel is
7.2.11-arch1-1 and sbctl reports Secure Boot enabled with microsoft/builtin-db/KEK.
Native services exposed `/etc` mode 0700 inherited from the installer umask during
pacstrap -K; package extraction preserves an existing directory mode. Restoring only
that directory to 0755 starts D-Bus/NetworkManager and connects the virtual NIC.
The candidate now sets the target /etc directory explicitly and scopes umask 022
to pacstrap, retaining private installer umask 077 outside it. BOOTSTRAPPED retry
also repairs that directory without changing contained secret file permissions.

The actual installer TPM function was exercised independently as asyraf against
the pinned target: enrollment created a PCR7 token/keyslot 1 and retained recovery
keyslot 0. A subsequent VM poweroff/start, with ISO/direct kernel removed and no
passphrase or keyboard input, reached the same encrypted root and active network.
Boot IDs differ (469b292d-a5ca-48dc-96db-162de6cc0085 ->
c6d3f90c-1520-4fff-9a5d-4882ff21eba0). This proves virtual TPM auto-unlock for that
fixture only. Its systemd 262 NvPCR initialization services still report failures;
do not claim every TPM service GREEN or physical PCR7/recovery behavior proven.
All 78 safe regression tests, ShellCheck and Bash syntax pass, covering the new
low-level probe refusal and umask/directory/secret-permission recovery boundaries.

**GAP / blockers:**
- No fresh-UM3406GA or latest-candidate E2E installer proof. Test-assisted virtual
  ISO/resume/enrollment/signed boot and PCR7 auto-unlock are proven; physical firmware,
  TPM recovery and hardware contracts remain pending. The VM's systemd NvPCR service
  failures are separate from successful LUKS TPM unlock and remain unclassified.
- Formatting interrupted before ROOT_READY cannot be safely inferred; resume refuses
  automatic formatting and requires explicit storage recovery.
- Official `vault/scripts/bootstrap.sh` refuses existing recovery data and has no general
  resume operation. Installer preserves partial recovery and refuses overwrite; finish
  the official Vault procedure before resuming. No Vault repository code was changed.
- Canonical references lack in-repo payloads for `github-audit`, Rofi `emoji-grid.rasi`
  and `downloads/Telegram Desktop/Pure OLED Black.png`. Explicit file recovery is
  implemented; absent sources remain pending rather than fabricating feature content.
- Secure Boot enrollment, PCR7 TPM boot/recovery, Howdy/password, real guest isolation
  behavior, all accepted desktop/device behavior, USB age recovery and private project
  application behavior still require the target's independent proof.

**NEXT VALID STEP:** obtain a disposable target and recovery inputs; boot the official
ISO, run candidate check/plan/install, inject recoverable failures and collect text/JSON
reports after the required reboot and actual Openbox acceptance. Do not merge PR #92
or declare 100% identity until relevant physical and security contracts pass.
**Readiness estimate:** 70%, based on implemented orchestration, safe simulation and
isolated ISO/resume/signed-boot/TPM execution with the explicit test assists above,
not an end-to-end success rate. Existing workstation GREEN below remains its own evidence.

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
