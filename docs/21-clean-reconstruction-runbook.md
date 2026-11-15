# Clean Reconstruction Runbook

Status: CANONICAL EXECUTION PLAN — final independent fresh reconstruction remains unproven; active target and checkpoint belong in CURRENT_STATE.md.

## Purpose

This document is the shortest path from a fresh Arch target to the accepted Personal Arch v2 workstation baseline.

It is an execution map, not a second source of truth for boundary details. When a step needs exact policy or proof, follow the referenced canonical document.

A clean reconstruction is the only proof that may close the final project gate.

## Inputs

Required public/canonical input:
- this `arch-blueprint` repository.

Required private/external inputs:
- independent Google recovery access and the off-device recovery passphrase;
- the COMPLETE encrypted kit and its bundled restorer, followed by authenticated
  old-account Vaultwarden client recovery (see docs/19-private-recovery.md);
- selected private recovery artifacts only for features that consume them:
  - root/user rclone configs, kept distinct, when recovering the historical archive;
    current MYPC uses fresh native Google OAuth and does not require that archive;
  - SSH private key only when the captured SSH-autoload feature is enabled;
- operator-selected account password;
- LUKS recovery passphrase from its approved off-machine recovery source;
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
- Native repository packages (current manifest is authoritative):
  `desired/host/zenbook/packages/native.txt`;
- Foreign/AUR package intent (current manifest is authoritative):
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

During installation, use umask022 for ordinary system directories and public
configuration. Create private inputs separately with0700 directories/0600 files;
a blanket umask077 before pacstrap can leave pre-existing `/etc` or
`/var/cache/pacman` inaccessible to the operator or pacman's native download user.
Mount the ESP with `umask=0077` and retain that option in the generated fstab.

From the verified ArchISO with the target encrypted root mounted at `/mnt`, stage
the native boot owner using `arch-chroot -S /mnt python3
/home/asyraf/projects/arch-blueprint/desired/host/zenbook/boot/reconcile.py stage`.
The current offline arch-chroot mode creates a PID namespace; systemd's TPM probe
in its child processes can consequently report container-other/partial despite a
working native TPM. The upstream systemd mode preserves the actual TPM context.
Keep the boot owner's checks and verify both generated UKIs before first boot.
Use the existing password to boot the staged UKI before enrolling TPM against its
actual PCRs; the ISO's PCR state is not the installed system's boot state.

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

Then bootstrap `yay` through the native AUR source-build path and install the other AUR entries from:
- `desired/host/zenbook/packages/foreign.txt`.

Then build the five repository-owned provider recipes with
`bash desired/host/zenbook/reconcile.sh packages` and run `verify-packages`.
These names are not AUR targets; use their canonical PKGBUILDs and pacman.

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

Wallpaper materialization: after the native packages and CLI/session payloads are present, run `bash desired/host/zenbook/wallpaper/reconcile.sh apply` and its `verify` command. This supplies the canonical `wp` CLI, all three artworks (mountain, black and Nakal), owner startup and accepted help text without depending on Downloads. Existing main `wp cycle` and session-bound pixmap receipts remain supported. The host's PC mode remains the owner of aggregate on/off choices; test visual changes deliberately in Openbox. See `docs/32-zenbook-feature-checklist.md` for the earlier feature acceptance. Existing startup must match a reviewed baseline/current candidate; unknown drift is refused. Guarded rollback preserves both current six-asset and earlier five-asset snapshots.

For maintenance, establish the reviewed main links with
`scripts/bootstrap-main-maintenance.sh`; follow `docs/75-maintenance-and-home.md`.
Explicit `update pc` captures approved live intent and uses native package owners.
Orphan handling is report-only. Cleanup retains installed/CURRENT/PREVIOUS-GREEN
archives, browser login/site storage, runtimes, models and actual recovery inputs.
The historical `clean-system` and `update` wrappers are not required payloads.

For the UM3406GA daily battery/power boundary, canonical `bat` owns the proven native charge-threshold/platform-profile controls plus the accepted Openbox/X11 idle policy: display DPMS off after 3 minutes and idle suspend request after 10 minutes. The policy uses `xorg-xset` and `xprintidle`; Openbox autostart launches `bat idle-daemon`. Do not add a full desktop power manager merely to reproduce this bounded behavior.

For the UM3406GA input boundary, run:

```bash
bash desired/host/zenbook/input/reconcile.sh apply
```

This exact-host reconciler owns touchpad tap-to-click persistence, pinned ASUS NumberPad userspace state, groups/udev/modules, the custom accepted NumberPad UX, and the X11/Openbox service lifecycle. If it reports `SESSION_RELOGIN_REQUIRED=1`, perform a full logout/login before runtime proof. Then enter X/Openbox and run `bash desired/host/zenbook/input/reconcile.sh verify`. See `docs/23-zenbook-input-reconstruction-2026-10-07.md`.

For the complete accepted host composition, use `bash desired/host/zenbook/reconcile.sh apply` after the canonical CLI batch and native packages are materialized. This includes Smart Wi-Fi V2: fresh reconstruction installs its eight managed assets and enables the login gate automatically; later applies verify the bundle while preserving an explicit manual/recovery hold. The CLI batch supplies the existing `hotspot` coordinator as an owner-only dependency. `dnsmasq`, `iw` and `python-gobject` are listed in the native manifest. NetworkManager retains connection authority; the optimizer starts at user login and native Wi-Fi events, and captive login is launched in the owner desktop session. Follow with `bash desired/host/zenbook/reconcile.sh verify`. See `desired/host/zenbook/wifi-smart/README.md` and `pilot/wifi-smart-v2-report.md` for policy, native proof and physical acceptance limits. Existing guest shared startup and private Wi-Fi profiles remain unchanged.

OLED Pixel Shift is permanent owner-session intent in both PC AI and default
modes: the captured ASUS ±1px/nine-position pattern every60seconds, selected
by the operator (the captured OEM interval remains200seconds). A Picom
XRender plugin shifts the final composed image without output modesetting.
The host reconciler delegates to `python3 pilot/oled-shift.py reconstruct`,
which builds the plugin locally and installs the CLI/helper/plugin/two
user units and a separate Openbox startup block after X11 environment import.
It activates now if a display is available, otherwise on the next startx.
Startup validates saved helper/plugin/panel proof; a fresh target or changed helper/plugin
runs the bounded native probe automatically before starting the worker.
`verify` checks the five files plus startup while preserving unrelated Openbox
configuration. Existing base-devel/Picom supply the build/API dependencies;
`xorg-xrandr` is explicit for read-only output status. An existing compositor
is refused. The old RandR write path was rejected after operator-observed
flicker; the Picom path passed native visual observation.
`oled off` is a temporary stop for this session; the next startx resumes normal
protection. Existing `bat`/`pc` idle owners remain unchanged. See
`docs/33-asus-oled-pixel-shift.md` and `desired/host/zenbook/oled/README.md`.

### Gate 5b — Current signed vendor application

The 14 November operator capture supersedes the old vendor-package exclusion.
Preserve the current signed vendor `chatgpt-bin` through the provider/trust
bootstrap in `packages/providers.json` and `docs/12-package-reconstruction.md`.
The historical AUR `chatgpt-desktop` and retired hotkeys remain excluded.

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

First execute the independent Google-first recovery chain in
`docs/19-private-recovery.md`, including isolated old-vault client acceptance.
Then restore selected artifacts from their explicit recovery owner when required:
- historical root rclone config → `/root/.config/rclone/rclone.conf`, root:root 0600;
- historical user rclone config → `~/.config/rclone/rclone.conf`, asyraf:asyraf 0600;
- SSH private key, if selected → `~/.ssh/id_ed25519`, asyraf:asyraf 0600.

An empty historical Vault Note selector is not a current MYPC authentication
blocker. Re-authenticate MYPC through its native owner below. Never overwrite a
working current profile with historical archive config just to fill those slots.

After the SSH private key is restored, materialize the Zenbook TPM-backed agent path with:

```bash
bash desired/host/zenbook/ssh-agent/reconcile.sh setup
```

On a genuinely fresh installation, `setup` needs the existing SSH key passphrase
to create a new local TPM credential. The current legacy key's passphrase is
unrecovered; preserve it and disabled autoload rather than probing repeatedly or
rotating it. Authenticated GitHub HTTPS is the accepted working Git transport.
Only run the SSH setup after its actual private prerequisite is available; report
that branch separately. TPM credentials stay outside Git and are regenerated
locally. See `docs/24-tpm-ssh-agent-autoload-2026-10-07.md`.

Host composition follows the existing captured
`maintenance/user-enabled-units.json`: when `ssh-key-autoload.service` is absent,
`reconstruct`/`verify-intent` prove it inactive and not enabled without requiring
the legacy key, a TPM credential or passphrase input. They refuse an unexpectedly
active/enabled service rather than silently stopping it. When captured intent
enables autoload, the strict existing setup/verify path and private prerequisites
remain mandatory. Explicit `setup`/`reenroll` remain available for that feature.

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
- the three user systemd units (service, watcher and timer);
- the user `mypc-sync` helper and existing `ds` interface using
  `bash scripts/setup-mypc-sync.sh`.

The host composition already runs this file-only installer and its read-only
`verify` action. A separate installer invocation is unnecessary after a successful
host apply/verify. File verification does not authenticate Google or enable sync.

The operator selected a new ordinary Drive `MYPC` and two-way synchronization
of `media`, `music`, `pictures`, `documents`, `videos`, `downloads`, and
`templates` (the operator expanded the initial three-folder scope on9November2026). The new service runs
as the user; it does not use the old root whole-home upload or its credentials.
Complete the dedicated Google OAuth flow and initial bisync on the host before
starting its timer. Follow the exact folder ID and state/history procedure in
`docs/16-drive-sync-reconstruction.md`. Old encrypted-archive credentials remain
separate recovery inputs for that archive, not a prerequisite for MYPC.

Preserve policy:
- MYPC automatic sync runs in both AI and default PC modes, with manual ds control;
- bulk backup convergence is not a prerequisite for workstation reconstruction GREEN.

For the separately requested local Docker Vaultwarden server, follow
`desired/host/zenbook/vaultwarden/README.md`. `scripts/finish-mypc-vaultwarden.sh`
combines native hostname correction, Tailscale server setup, selected GitHub
Vault snapshot restore/activation and MYPC authentication/activation on the real
host. Recovery uses the original vault account, rather than creating a new empty
one. Require archive integrity, live HTTPS and authenticated old-item observation;
healthy HTTP alone does not prove recovery. Existing native Vault restore/client
code and private inputs stay in their owning private repositories.

The finish helper also installs the selected change-only encrypted Vault backup
owner. `vaultwarden-backup.path` batches database/WAL changes for120seconds and
uses the existing native age/SQLite backup and ciphertext-only private GitHub push.
AI PC mode enables this native path; default mode disables it. Require a native
encrypted push and decryption/integrity proof, not only an installed/enabled unit.
MYPC additionally watches recursive local file changes with a short debounce;
its timer still polls Drive, and Openbox applies saved sync mode on startx.

### Gate 10 — AI coding providers

Follow:
- `docs/15-ai-coding-provider-ownership.md`.

Restore the active NVM/Node/global npm versions from `packages/toolchains.json`,
including the recorded Codex package, then verify the actual login-shell provider
and re-authenticate when needed. The old standalone-only instruction is historical.
Current Claude Desktop/Antigravity intent comes from the current foreign/provider
manifests; do not infer a new Claude Code installation from an older capability
label. See the provider ownership document for the current distinction.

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
   - shell, Neovim, language/tool providers, accepted authenticated Git transport
     (currently HTTPS), captured SSH-autoload state, and accepted dev commands work;
7. authentication:
   - password path works;
   - Howdy face auth works where intended while password fallback remains available;
8. private recovery:
   - independent kit restore and authenticated old-vault client access work;
   - accepted authenticated GitHub HTTPS transport works;
   - selected SSH recovery/TPM autoload is proven separately if its legacy passphrase
     is available; otherwise record the known blocked branch without rotating it;
   - rclone remotes resolve with the restored private configs;
9. Drive Sync shell:
   - user units and `mypc-sync` validate;
   - OAuth resolves the exact new MYPC root;
   - an explicit manual trigger reaches the initialized bisync path and real
     stored-file changes propagate both ways;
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
