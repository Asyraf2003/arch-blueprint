# Clean Reconstruction Runbook

Status: TECHNICAL RECONSTRUCTION REFERENCE — installer connection and fresh-target proof remain pending.

The sole operator guide is the README in
[`Asyraf2003/arch-credentials`](https://github.com/Asyraf2003/arch-credentials).
It includes GitHub access/clone and must eventually drive this sequence without
requiring the operator to open this technical reference or another guide.
Current private ownership is defined at the top of `docs/19-private-recovery.md`;
the approved implementation order is `docs/35-reconstruction-workflow-review.md`.
Latest operator decisions and `CURRENT_STATE.md` supersede historical gate prose.

Selected source: `install` + `scripts/installer`, imported from the existing
`one-command-clean-installer@a8af926` implementation. The private entrypoint pins
an exact blueprint commit and uses `install describe` to inspect assembly status.
Pending integration blocks deployment of the old mutators. Latest failure policy:
record component failures, continue independent work, mark failed dependencies
BLOCKED, and finish with Welcome plus a short result summary. Partial results
never imply GREEN. The existing postboot phase controller implements this policy; ISO/foundation
reporting and downstream integrations remain dependent jobs.

Target identity is supplied by the private input identity block (optional UID,
GID and home), validated before fresh disk changes, and persisted as the public
`/etc/arch-blueprint/operator.conf`. Native account creation, selected sudoers,
installer checks and home consumers use that record. Conflicting identities on
resume are preserved/refused rather than renamed. This code/fixture boundary is
connected; native stored passwords, ISO-to-boot handoff and target proof remain
job4. The private README remains the sole operator guide.

## Purpose

This document is the shortest path from a fresh Arch target to the accepted Personal Arch v2 workstation baseline.

It is an execution map, not a second source of truth for boundary details. When a step needs exact policy or proof, follow the referenced canonical document.

A clean reconstruction is the only proof that may close the final project gate.

## Inputs

Required public/canonical input:
- this `arch-blueprint` repository.

Required private inputs from the two operator-selected repositories:
- `Asyraf2003/arch-credentials`: bootstrap access/tokens, vault-backup opening
  material, target identity/password inputs and their one-guide instructions;
- `Asyraf2003/vault`: Vaultwarden infrastructure and backed-up data;
- after vault recovery, Notes containing the exact current:
  - root rclone config;
  - user rclone config;
  - SSH private key;
- operator-selected account password;
- LUKS passphrase from the operator-selected private input path;
- provider credentials needed to re-authenticate services such as Codex/Claude;
- Wi-Fi credentials as needed.

Regenerated rather than restored:
- Howdy face enrollment;
- NetworkManager profiles;
- SSH known_hosts;
- local MariaDB/PostgreSQL contents;
- generated Neovim Lazy/Mason/cache state;
- UKIs, firmware entries, TPM2 enrollment, and Secure Boot hierarchy.

## Canonical baseline

Current package intent:
- 145 native repository packages:
  `desired/host/zenbook/packages/native.txt`;
- 6 AUR packages plus three local native recipes (qrcp-blueprint, gnome-network-displays-blueprint and python-mediapipe-blueprint):
  `desired/host/zenbook/packages/foreign.txt`;

Initial-baseline exclusions:
- Steam;
- Waydroid/Android desktop workflow.

## Reconstruction order

### Gate 1 — Fresh Arch foundation

Build the accepted storage/boot foundation from the boot/storage documents:
- UEFI;
- ESP mounted at `/boot`;
- encrypted root using LUKS;
- ext4 root;
- zram;
- direct UKI primary boot;
- Secure Boot with native `sbctl` lifecycle;
- fresh TPM2 enrollment only after the encrypted boot path is proven.

Primary references:
- `docs/60-boot-baseline.md`;
- `docs/62-storage-baseline.md`;
- related mkinitcpio/fstab docs under `docs/4x-etc-*.md`.

Do not restore old UKI binaries, old TPM enrollment, NVRAM entries, or old Secure Boot private keys.

### Gate 2 — Operator identity

Reconstruct the operator account from:
- `desired/host/zenbook/account/operator.conf`;
- `docs/11-account-sudo.md`.

Set an operator-controlled password interactively.

Materialize:
- `desired/host/zenbook/sudoers/10-asyraf-nopasswd`.

Proof must establish UID/GID/home/shell, wheel membership, usable password state, sudoers syntax, and intended sudo capability.

### Gate 3 — Package capability

Install native packages from:
- `desired/host/zenbook/packages/native.txt`.

Then bootstrap `yay` through the native AUR source-build path and install the remaining five AUR entries (exclude qrcp-blueprint, gnome-network-displays-blueprint and python-mediapipe-blueprint, built separately from their canonical recipes) from:
- `desired/host/zenbook/packages/foreign.txt`.

Follow:
- `docs/12-package-reconstruction.md`.

Do not silently re-add excluded Steam/Waydroid/debug/orphan state.

### Gate 4 — Network and basic services

Restore the accepted NetworkManager/time/storage-maintenance/service baseline from the relevant docs.

Wi-Fi connection secrets are recreated/re-entered; private NetworkManager profiles are not Git payload.

Network and DNS must be proven before provider/bootstrap steps that require the internet.


Bluetooth is optional radio capability, unlike critical Wi-Fi connectivity. For the UM3406GA,
keep the BlueZ daemon enabled at boot but leave the radio OFF until the operator explicitly
uses the canonical `bt on` command:

1. With `bluez` and `bluez-utils` installed by the native manifest, run
   `sudo systemctl enable --now bluetooth.service`.
2. Edit `/etc/bluetooth/main.conf` without replacing unrelated BlueZ settings: ensure
   exactly one active `AutoEnable=false` entry under `[Policy]`. This file is
   machine-local/provider configuration; the policy and replay procedure belong here.
3. Run `bt off` to establish radio OFF / software-blocked state. The canonical `bt on`
   unblocks and powers on the controller, while `bt off` powers it off and blocks it.
   Never auto-run `bt on` from Openbox autostart, login or maintenance.
4. Verify `systemctl is-enabled bluetooth.service` is `enabled`, and
   `systemctl is-active bluetooth.service` is `active`. After a reboot **without**
   invoking `bt on`, `bluetoothctl show` must report `Powered: no` and
   `rfkill list bluetooth` must report `Soft blocked: yes`. If this differs on
   a fresh machine, investigate radio persistence separately rather than assuming
   enabling the daemon alone enforces radio OFF.

This is a documented Gate 4 service/radio replay, not a new `update-pc` hook.

### Gate 5 — Canonical user/session payloads

Materialize the accepted desired payloads:
- shell;
- Alacritty;
- Openbox session;
- Openbox autostart and rc.xml;
- xinitrc;
- operator scripts under `desired/host/zenbook/bin/`, including canonical `update-pc` and the canonical `bat` power-control interface;
- Neovim config/lock.

Use the existing bounded pilot/materialization contracts where applicable. Do not turn them into a generalized config manager during reconstruction.

Wallpaper slice (runtime accepted; Issue #27): after feh and the baseline CLI/session payloads are present, run `bash desired/host/zenbook/wallpaper/reconcile.sh apply` and `bash desired/host/zenbook/wallpaper/reconcile.sh verify`. This installs `~/bin/wp`, media under `~/bin/.wp/`, accepted helpme text and the canonical Openbox auto-on hook without relying on Downloads. In Openbox, prove `wp on`, `wp off`, and automatic ON after leaving the session and starting X again. Off is session-local by operator policy. The complete contract, test checklist and recovery command are in `docs/32-zenbook-feature-checklist.md`. The reconciler handles an absent user autostart on a fresh target; an existing autostart must match a reviewed baseline or current candidate before it is replaced. The native manifest declares existing xorg-xprop for private mode observation. After an explicit wp on/off or the normal startx hook, pc-health can validate the generated session receipt against native root pixmap properties; do not restore that runtime receipt from another boot/session. Missing state is honestly UNAVAILABLE without changing the wallpaper. See desired/host/zenbook/wallpaper/README.md.

Android QR transfer (Issue84, runtime operator accepted): local native pacman provider qrcp-blueprint is declared in foreign.txt; build desired/host/zenbook/transfer/package/PKGBUILD with makepkg and install the resulting package before CLI materialization (not an AUR target). The one-line upstream form patch is required, and its canonical source/patch hashes prevent silently dropping it; existing python-opencv, iproute2, util-linux and xdg-utils supply the other primitives. Materialize only canonical bin/kirim and bin/terima through the existing CLI workflow, mode0755, then verify hashes/full CLI receipt and noarg help. This does not start a server or change network policy. Temporary configs/QR/partial markers are generated, received documents stay user data; lifecycle and exact reviewed provider checksum live in desired/host/zenbook/transfer/README.md. Prove actual Android both directions before declaring this workflow GREEN or adding its controls to helpme.

Automatic camera framing (Issue90, operator test pending): matching ai/zenbook-camera/pc-health CLI payloads plus camera/reconcile.py apply/verify materialize the pinned YuNet ONNX, metadata and MIT license alongside the existing selfie model. Compatible OpenCV FaceDetectorYN is preflighted with actual empty inference; native5 and CI4.13 are tested. No laptop package/service/startup replacement. New broker framing defaults OFF; ai bingkai on/off stays independent of ai kamera blur. Never reload while apps read Camera AI. Apply/verify, idle-only update, recovery and performance limits are documented in desired/host/zenbook/camera/FRAMING.md. Runtime owner/crop state is regenerated, not a recovery input. Do not mark quality GREEN or add helpme before operator movement acceptance.

Local text extraction (Issues97/109, observed OCR runtime accepted19October): install declared tesseract/tesseract-data-eng/tesseract-data-ind and materialize matching bin/ocr plus bin/pc-health,0755, using bounded CLI workflow; run ocr/reconcile.py apply/verify for the pinned2.4MB PP-OCRv3 detector +7.9MB Latin PP-OCRv5 recognizer, character map, metadata and full Apache2licenses under ~/bin/.ocr, then verify source/live/full CLI receipt. Existing python-opencv/CPU detects/rectifies/recognizes text in one bounded child; Tesseract remains the document fallback. ocr layar / ocr FILE reuse native screenshot/xclip and CPU eng+ind; no autostart/service/cloud/history, existing ss remains unchanged. Status checks provider/language/model readiness only; deployment never captures user screen or reads/writes clipboard. Normal cleanup/cancellation and engine/parent-death bounds are documented in desired/host/zenbook/ocr/README.md, with explicit SIGKILL temporary-file limits and guarded file rollback. No private OCR text/image is a recovery input. Accepted OCR helpme entries are now canonical; this does not replace fresh-target proof.

Android USB screen/control (Issues95/113, Redmi12 runtime accepted19October): install declared scrcpy/android-tools providers and materialize matching bin/hp plus bin/pc-health through the bounded CLI workflow; verify0755/hashes/full CLI receipt. Leave OFF, no startx hook/service. Unique authorized USB only, exact-PID/title visible native first-frame window readiness (no legacy texture-log dependency), phone audio retained, private foreground loopback ADB with owned-process cleanup. No wireless debugging/root/recording/shared-server changes. USB trust keys are generated private state; reauthorize the new computer on Android rather than copying runtime receipts. Operator view/click/scroll/type/OFF/ON/× and native final OFF/owned cleanup accepted, so hp helpme is canonical. Other phones/unplug/longrun/new-target quality remain open; fresh reconstruction still needs its own proof. Lifecycle, optional udev boundary and rollback: desired/host/zenbook/mirror/README.md.

Eye contact CPU (Issue105, operator tests deferred): build/install camera/eye-package/PKGBUILD with native pacman dependencies; python-mediapipe-blueprint is a local recipe, not an AUR lookup or whole NV Broadcast/CUDA app. Materialize matching ai/zenbook-camera/pc-health; camera/reconcile.py apply/verify now includes the pinned FaceLandmarker model, effect source/metadata and complete GPL/Apache licenses under ~/bin/.ai. Preserve private RGB/IR policy, existing blur/framing choices and no active-reader reload. New ai mata defaults OFF; no new service/autostart preference, no capture during deployment. When no valid X session exists, install/verify files/assets and let the existing startx hook start the broker later. Native offline checks do not prove comfort/FPS/call quality; no helpme/G until acceptance. Full lifecycle, package/model update and drift-guarded rollback: desired/host/zenbook/camera/EYE-CONTACT.md.

Wireless Display (Issue99, receiver/operator tests deferred): build/install the local pacman recipe desired/host/zenbook/cast/package/PKGBUILD, including the pinned official shutdown backport. gnome-network-displays-blueprint is not an AUR lookup. Materialize only bin/cast and matching bin/pc-health through the existing CLI workflow, verify source/live/full CLI receipt and passive OFF; no autostart, capture, receiver discovery or network change on deployment/query. Native NM/wpa_supplicant owns P2P. Audio is not automatically rerouted; active/activatable firewalld is refused pending reviewed zone policy. Lifecycle, exact owned module cleanup, updates, recovery and real-TV test list: desired/host/zenbook/cast/README.md. Native private picker/crash tests do not prove TV streaming; no helpme/G before acceptance.

Local Live Captions (Issue93, operator test pending): install declared whisper-cpp/GTK3 providers; materialize matching ai/zenbook-captions/pc-health via the bounded CLI workflow; run captions/reconcile.py apply/verify for the pinned multilingual model, metadata and MIT license under ~/bin/.teks. Leave ai teks OFF; no startx hook/service. Native PipeWire sink-monitor capture never intentionally targets the mic or changes defaults/gain. Bounded6second in-memory ring, first analysis3s/minimum interval1s, one CPU4thread inference with standard audio context, no stored audio/transcript; source/session/child cleanup, update and drift-guarded recovery in desired/host/zenbook/captions/README.md. Generated runtime receipts are not recovery inputs. Accuracy/comfort requires operator acceptance before helpme/G; preserve an operator-selected pc ai off instead of automatically switching critical devices for a trial.

Received-audio noise suppression (Issue86, listening explicitly deferred): materialize matching bin/ai and bin/pc-health through the existing CLI workflow and bin/audio with its existing audio/reconcile.py apply/verify. Existing noise-suppression-for-voice, PipeWire/WirePlumber, pactl and util-linux providers suffice; no new package/service/autostart. Leave ai speaker OFF after reconstruction until explicitly requested. Both processors require matching versions for exact owned smart-filter chaining. Generated worker/filter receipts are runtime state, never recovery inputs. Technical native routing proof does not establish speech quality; operator listening remains NOT PASSED and no helpme entry. Full lifecycle, guarded file rollback, failure cleanup and tests: desired/host/zenbook/audio/SPEAKER-AI.md.

For the maintenance workflow, materialize `desired/host/zenbook/bin/update-pc` to `~/bin/update-pc` using its bounded pilot and preserve the accepted policy from `docs/13-local-workflow-scripts.md`: `~/bin` is the managed operator-script directory boundary, new/modified scripts require explicit interactive review before promotion, historical exclusions remain excluded, orphan handling is report-only, and pacman cache retention is 0/0. The historical `clean-system` and `update` wrappers are not required reconstruction payloads.

For the UM3406GA daily battery/power boundary, canonical `bat` owns the proven native charge-threshold/platform-profile controls plus the accepted Openbox/X11 idle policy: display DPMS off after 3 minutes and idle suspend request after 10 minutes. The policy uses `xorg-xset` and `xprintidle`; Openbox autostart launches `bat idle-daemon`. Do not add a full desktop power manager merely to reproduce this bounded behavior.

For the UM3406GA input boundary, run:

```bash
bash desired/host/zenbook/input/reconcile.sh apply
```

This exact-host reconciler owns touchpad tap-to-click persistence, pinned ASUS NumberPad userspace state, groups/udev/modules, the custom accepted NumberPad UX, and the X11/Openbox service lifecycle. If it reports `SESSION_RELOGIN_REQUIRED=1`, perform a full logout/login before runtime proof. Then enter X/Openbox and run `bash desired/host/zenbook/input/reconcile.sh verify`. See `docs/23-zenbook-input-reconstruction-2026-10-07.md`.

### Gate 5b — Retired ChatGPT Desktop (explicit exclusion)

ChatGPT Desktop is **not** a Zenbook reconstruction package after the 2026-10-10 display incident. Do not install AUR `chatgpt-desktop` or vendor `chatgpt-bin`, and do not bootstrap the vendor repository. Keep ChatGPT Web and Codex CLI. Historical evidence: `docs/29-chatgpt-official-arch.md`.

### Gate 6 — Development environment

Follow:
- `docs/14-development-environment.md`.

Reconstruct:
- NVM from its provider at the accepted baseline;
- Node default used by the current workflow;
- Neovim generated providers via Lazy/Mason rather than copying generated directories.

Native package-provided development tools remain pacman-owned.

### Gate 6b — Portable local MariaDB and phpMyAdmin

Hardware-independent for the operator's compatible personal Arch machines. Use the **explicit** package + configuration entry point after establishing pacman/network/sudo:

```bash
bash scripts/setup-local-dev-db.sh apply
bash scripts/setup-local-dev-db.sh verify
```

See `docs/26-portable-local-dev-db.md` for the cross-PC policy and `docs/25-local-db-web-reconstruction-2026-10-12.md` for original Zenbook proof. This step configures localhost-only services with the operator's explicitly chosen blank-password MariaDB root. It fails closed on unknown vhosts/credentials and does **not** run automatically on arbitrary PCs or at boot.
### Gate 7 — Howdy/PAM

Follow:
- `docs/18-howdy-pam-reconstruction.md`.

Materialize exact operator-owned Howdy config and `browser-auth`.

Apply the bounded semantic Howdy activation to package-owned `sudo` and `login` PAM files rather than replacing those files wholesale.

Re-enroll the operator face locally.

The historical `howdy test` compatibility patch is conditional only if the installed provider still exhibits that diagnostic failure.

### Gate 8 — Private recovery

Follow:
- `docs/19-private-recovery.md`.

Recover the Vaultwarden service/data using repo `vault` and the opening/access
inputs in repo `arch-credentials`, then restore the existing Notes or the explicit
source selected in the private mapping. Do not assume independent cloud access.
The USB-only bootstrap adapter is a scheduled implementation boundary; this
reference is not permission to run setup over the active vault.

Restore the distinct artifacts:
- root rclone config → `/root/.config/rclone/rclone.conf`, root:root 0600;
- user rclone config → `~/.config/rclone/rclone.conf`, asyraf:asyraf 0600;
- SSH private key → `~/.ssh/id_ed25519`, asyraf:asyraf 0600.

After the SSH private key is restored, materialize the Zenbook TPM-backed agent path with:

```bash
bash desired/host/zenbook/ssh-agent/reconcile.sh setup
```

On a genuinely fresh installation, `setup` asks for the SSH key passphrase once to create a local TPM2-sealed credential, then enables the package-owned `ssh-agent.socket`, materializes the canonical askpass helper/user service, loads the key, and proves the expected fingerprint. The TPM credential itself never belongs in Git and is regenerated locally after reinstall. See `docs/24-tpm-ssh-agent-autoload-2026-10-07.md`.

Regenerate/re-enter/re-authenticate the other private states according to the recovery table.

After Gate 8 prerequisites are satisfied, the already-proven host specializations can be converged through one bounded entry point:

```bash
bash desired/host/zenbook/reconcile.sh apply
bash desired/host/zenbook/reconcile.sh verify
```

This is only a composition layer over independently GREEN boundary reconcilers. It does not replace the gate order, package ownership, provider recovery, or the final clean-reconstruction proof.

### Gate 9 — Drive Sync shell

Follow:
- `docs/16-drive-sync-reconstruction.md`.

Materialize:
- the two user systemd units;
- root `arch-drive-sync` script;
- dedicated sudoers rule.

Preserve policy:
- timer exists but is not enabled by default;
- bulk backup convergence is not a prerequisite for workstation reconstruction GREEN.

### Gate 10 — AI coding providers

Follow:
- `docs/15-ai-coding-provider-ownership.md`.

Reinstall Codex from its official standalone provider and re-authenticate.

Claude is an accepted capability but had no live local installation at baseline; install/authenticate from its provider when materializing that capability.

### Gate 11 — Projects and local data

Restore project source from each authoritative project repository/source.

Local MariaDB/PostgreSQL contents are regenerated through application migrations/seeds. Do not restore raw local database directories merely because they existed on the old workstation.

Personal/generated/cache/browser-session state remains outside canonical reconstruction unless another owning boundary explicitly requires it.

## Final proof

A reconstruction may be declared GREEN only after the fresh target independently proves at least:

1. boot/storage/security:
   - encrypted root boots;
   - direct UKI path is active;
   - Secure Boot/signature state is correct;
   - recovery passphrase remains usable;
2. identity/elevation:
   - operator account identity matches intent;
   - sudo policy validates and behaves as intended;
3. package intent:
   - every native manifest target is installed;
   - every foreign manifest target is installed from the intended source class;
4. session/desktop:
   - TTY login → `startx` → Openbox works;
   - canonical shortcuts and launcher workflows behave as accepted;
   - canonical `update-pc` is materialized and its preflight/runtime path behaves according to the accepted maintenance contract;
5. network/audio/device essentials:
   - accepted network path works;
   - PipeWire/WirePlumber audio baseline works;
   - UM3406GA touchpad tap-to-click and accepted integrated NumberPad UX survive a fresh login/X session;
   - `desired/host/zenbook/input/reconcile.sh verify` returns `ZENBOOK_INPUT_RECONCILE=PASS`;
6. development workflow:
   - shell, Neovim, language/tool providers, Git/SSH, and accepted dev commands work;
7. authentication:
   - password path works;
   - Howdy face auth works where intended while password fallback remains available;
8. private recovery:
   - restored SSH access works;
   - `desired/host/zenbook/ssh-agent/reconcile.sh verify` returns `SSH_AGENT_SOCKET=PASS`, `SSH_TPM_CREDENTIAL=PASS`, and `SSH_KEY_AUTOLOAD=PASS`;
   - Git/SSH no longer requires repeated private-key passphrase entry after login;
   - rclone remotes resolve with the restored private configs;
9. Drive Sync shell:
   - units/script/sudo rule validate;
   - an explicit manual trigger can reach the intended rclone execution path;
10. accepted application/provider capability:
   - browser/desktop tools and Codex workflow launch as expected;
11. excluded state:
   - Steam/Waydroid are not accidentally reintroduced by the reconstruction.

## Final-state rule

While this runbook is being executed against the genuinely fresh Arch target, the correct status is:

```text
FIRST FRESH RECONSTRUCTION IN PROGRESS
FINAL CLEAN RECONSTRUCTION PROOF PENDING
```

Do not label the project end-to-end GREEN merely because the current live machine matches canonicalized slices.

After a successful fresh reconstruction, record only the decision-bearing proof in `CURRENT_STATE.md` and move optional experiment/specialization work behind explicit later decisions.


### Native encrypted keyring addition (#72)

After baseline GNOME Keyring, systemd/TPM and accepted operator sudo policy exist,
restore the private native keyring directory, `recovery.age` and independently
recoverable SSH key. Use the explicit recovery/apply/verify procedure in
`desired/host/zenbook/keyring/README.md`. A genuinely new empty vault instead uses
`reconcile.py setup`; setup refuses existing vaults/artifacts and is not a reset.
Do not run setup over restored application credentials. This addition is not yet
in the aggregate host reconciler: operator no-dialog/next-login acceptance and
external private backup are pending. Never claim clone-only reconstruction of
these private credentials. No public keyring control is added to helpme.


### Accepted automatic TaskFirst (#63 / PR78)

After native packages and NetworkManager/host prerequisites, the host aggregate
now delegates to `python3 -B desired/host/zenbook/taskfirst/reconcile.py reconstruct`
and its read-only `verify-auto` path. Matching installed files on an active worker
are verified/reused without redeployment/restart; missing/changed files still pass
the explicit quiet/ownership/rollback gate. Startup uses the existing canonical
blueprint-taskfirst.service; no app/per-Wi-Fi setup or public CLI.

Operator accepted a bounded OFF45/ON90/OFF45 call/download trial as clearer/more
stable ON. Ping RTT gain was not demonstrated; failed baseline probes bypassed
safely. Automatic native unit was enabled after acceptance and same-PID replay
proved. Actual next-boot/roaming/hotspot/VPN and new-network behavior remain runtime
observations, not implied by installed-file equality or whole-host rebuild proof.
For fault recovery, native lifecycle disable stops/removes owned queues; rollback
requires receipt/drift review. Do not restore a stale runtime owner journal.

Critical-device control (Issue111, updated20October): materialize matching pc/ai/audio/kbd/zenbook-camera/zenbook-captions/pc-health/helpme through the bounded CLI workflow and audio/reconcile.py; retain existing Openbox pc _session and pinned ~/bin/.pc camera-rule assets. pc ai off replaces pc default, stops critical AI/keyboard automation and restores native audio/RGB with F4 manual; individual ON commands remain available after recovery. OEM speaker tuning is ON in both modes and excluded from AI cleanup. pc ai initializes keyboard AUTO/on-demand Camera AI blur ON with manual AI effects OFF. Selected-mode persistence remains. pc ai off additionally disables wallpaper/Night Light/sync/Smart Wi-Fi/TaskFirst/automatic backup and sets idle1/10minutes; pc ai restores their daily defaults and idle3/30. Manual backup stays available. Materialize matching autostart/session wrapper so independent startup does not override OFF; TaskFirst reconstruction respects the selected mode. The same session hook sets brightness/volume50% once per boot with native readback and a generated boot-ID receipt, preserving later manual changes and mute. No new service, capture, whole-host replay or automatic reboot. Busy camera recovery/ownership and rollback: desired/host/zenbook/pc/README.md. Actual next-boot/startx and operator quality acceptance remain separate from fixture/status proof.
