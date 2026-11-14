# Package Reconstruction Classification

Current operator override, 14 November 2026: explicit `update pc` capture preserves the installed workstation, including the signed OpenAI repository's `chatgpt-bin` currently installed and used. `packages/native.txt` records explicit packages from configured pacman sync repositories, including this separately configured vendor; it does not mean every package comes from Arch core/extra. The vendor configuration is captured in `desired/host/zenbook/etc/pacman.d/openai-chatgpt.conf`, with required trusted package/database signatures. On a fresh installation, use the official OpenAI repository/trust bootstrap before resolving this package. The retired AUR `chatgpt-desktop`, historical installation commands and retired Openbox hotkeys remain excluded. The 10 October retirement record is historical; it is not a command to uninstall the current application during maintenance.

Status: GREEN/CLOSED for package reconstruction intent and install contract; end-to-end proof remains the clean reconstruction.

## Authority

Package lifecycle remains Arch-native:
- pacman owns official repository packages;
- foreign/AUR packages retain their native/AUR build-install lifecycle;
- Git should record operator-approved package intent, not pretend to replace pacman.

`core/packages/` is point-in-time package evidence, not canonical desired state. Git history preserves earlier snapshots; the working-tree files are refreshed from the latest reviewed live inventory when that evidence materially changes.

## Current live evidence

Captured on 2026-09-20 and persisted into `core/packages/`:
- `pacman.explicit.txt`: current union of explicitly installed native + foreign packages;
- `pacman.foreign.txt`: current explicitly installed foreign packages;
- `orphans.txt`: current orphan set, currently only `pamtester-debug`.

The previous January 2026 snapshot remains available through Git history and must not be treated as current state. These refreshed files are still evidence, not the final Model A install manifest.

## Already-justified package capabilities

The following capabilities are already required by accepted project contracts. Their concrete package providers belong in reconstruction intent unless a later explicit replacement decision changes the capability.

### Base / boot / storage / security

Current providers include:
- `base`;
- `linux`, `linux-lts`, `linux-firmware`, `amd-ucode`;
- `mkinitcpio`, `cryptsetup`, `dosfstools`, `efibootmgr`, `sbctl`;
- `sudo`;
- `zram-generator`.

These support the already-closed Arch + direct-UKI + LUKS + Secure Boot baseline.

### Desktop / session / accepted user-config contracts

Current providers directly referenced by canonical Openbox/bash/session state include:
- `openbox`, `xorg-server`, `xorg-xinit`;
- `alacritty`;
- `thunar`;
- `feh`;
- `rofi`, `rofimoji`, `xclip`;
- `brightnessctl`;
- `playerctl`;
- `spotify-launcher`;
- `obs-studio`;
- `telegram-desktop`;
- `chromium`;
- foreign `brave-bin`;

Canonical rc.xml invokes these capabilities directly or through already-classified local launch wrappers.

### Network / audio

Current documented baseline requires:
- `networkmanager`;
- PipeWire/WirePlumber capability, with current explicit providers including `pipewire-alsa`, `pipewire-pulse`, and `wireplumber`;
- `alsa-utils` remains part of the current audio tooling.

### Supporting desktop integration

Current explicit providers include:
- `thunar-archive-plugin`, `thunar-volman`, `tumbler`;
- `gvfs`, `gvfs-mtp`;
- `xdg-desktop-portal-gtk`, `xdg-user-dirs`;
- `xarchiver`;
- `flameshot` (direct clipboard capture and interactive annotation);
- `libnotify`, `upower`;
- current fonts and graphics/runtime providers.

Whether every supporting package must remain explicitly listed versus arrive transitively is an implementation detail for the later manifest; capability ownership is the relevant intent.

## Current workstation/tooling candidates

These packages are explicit now and plausibly serve the repository scope of restoring the work environment, but the repository does not yet contain enough decision evidence to silently promote every one as mandatory intent.

### Development / engineering

- `aws-cli-v2`
- `base-devel`
- `bc`
- `cmake`
- `composer`
- `docker`
- `docker-compose`
- `fd`
- `fzf`
- `git`
- `github-cli`
- `go`
- `gopls`
- `go-tools`
- `gradle`
- `jdk21-openjdk`
- `kotlin`
- `less`
- `mariadb`
- `meson`
- `nano`
- `neovim`
- `nginx`
- `nodejs`
- `npm`
- `pacman-contrib`
- `php`
- `php-fpm`
- `php-gd`
- `phpmyadmin`
- `php-sqlite`
- `postgresql`
- `python-pipx`
- `python-virtualenv`
- `rclone`
- `ripgrep`
- `socat`
- `tree`
- `uv`
- `zip`
- `zoxide`

### Hardware / recovery / operator diagnostics

- `acpica`
- `acpi_call`
- `ddrescue`
- `dmidecode`
- `exfatprogs`
- `htop`
- `i2c-tools`
- `libinput-tools`
- `nvme-cli`
- `speedtest-cli`
- `testdisk`
- `traceroute`
- `xorg-xev`
- `xorg-xinput`
- `xorg-xrandr` — read-only panel/topology status for OLED Pixel Shift; rendering uses the existing Picom/base-devel packages and public plugin API
- `xorg-xset` — minimal X11 DPMS/display-idle control for the accepted OLED power policy
- `xprintidle` — minimal X11 idle-time primitive used by canonical `bat` suspend policy

### Media / device / workstation extras

- `bluez`, `bluez-utils`
- `calf`
- `easyeffects`
- `gnome-keyring`
- `ibus`
- `imagemagick`
- `libwebp-utils`
- `linux-lts-headers`
- `lsp-plugins-lv2`
- `noise-suppression-for-voice`
- `pipewire-libcamera`
- `python-opencv`
- `satty`
- `seahorse`
- `ttf-dejavu`
- `ttf-jetbrains-mono-nerd`
- `ttf-nerd-fonts-symbols`
- `vulkan-radeon`
- `webkit2gtk-4.1`
- `xfce4-settings`
- `zam-plugins-lv2`

## Promoted Foreign/AUR Intent

The canonical foreign manifest is:

- `brave-bin`;
- `debtap`;
- `howdy-git`;
- `pamtester`;
- `python-dlib`;
- `yay`.

This six-package AUR set is authoritative for the current reconstruction baseline. ChatGPT Desktop (previously AUR `chatgpt-desktop`, briefly vendor-signed `chatgpt-bin`) is excluded after a 2026-10-10 GUI/display incident.

Historical candidates such as `chatgpt-debug`, `python-inquirerpy`, and `waydroid-script-git` are not part of current intent. Steam/Waydroid-related exclusions are documented below.

## Orphan state

`pamtester-debug` is the only current `pacman -Qdtq` result.

Orphan status alone is not authorization to remove it.
The existing cleanup policy requires usage/ownership classification first.

## Decision

Operator selected **Model A — faithful workstation baseline**.

The reconstruction target is the accepted working workstation, not merely a machine that boots.

This does **not** mean blindly reinstalling every package or copying every file currently present. Current state is evidence; operator-approved intent remains the filter.

Package intent therefore includes accepted development/tooling/operator capabilities required to return the machine to its working role within the project restore goal. One-off debug packages, historical residue, obsolete providers, and incidental state remain excluded unless evidence promotes them.

## Workstation reconstruction layers

Package reconstruction is only one layer of the faithful workstation baseline.

### 1. Native/foreign package capability

Restore the accepted package capabilities through pacman/AUR/native package mechanisms.

Exact packages may change only through an explicit provider/ownership decision; package presence alone is not authority.

### 2. Canonical user/system configuration

Restore operator-approved configuration already canonicalized in this project, including current Openbox/session/shell/application configuration and future boundaries promoted through the same workflow.

### 3. Operator scripts and local workflow tools

Scripts under locations such as `~/bin` and `~/.local/bin` belong in reconstruction only when their ownership and source are made explicit.

Do not copy arbitrary local binaries/scripts merely because they exist.

### 4. Editor/development environment

Neovim configuration, language toolchains, editor integrations, and similar working-environment state are part of the faithful workstation target when accepted as current workflow.

The accepted workstation capability target also includes local AI coding tools used by the operator, specifically:
- OpenAI Codex local/CLI workflow;
- Claude local/CLI workflow.

This records required workstation capabilities, not a guessed package/install mechanism. Their exact provider, install source, authentication, and private credential recovery remain separate boundaries to classify.

Their concrete source of truth still needs boundary-by-boundary classification; this decision does not silently promote unknown local state.

### 5. Project source/data

Project source should be restored from its authoritative project repository/source where one exists rather than duplicated into the Arch blueprint.

Large/private/non-repository project data needs an explicit external recovery owner. The exact provider is not decided here.

### 6. Secrets, environment values, and privacy-sensitive state

Secrets, credentials, private keys, project `.env` values, tokens, and similar state are not normal Git desired state.

They require an explicitly selected secure recovery source or regeneration workflow. Sanitized templates may live in Git when useful.

### 7. Personal/generated/cache state

Caches, generated artifacts, browser sessions, machine IDs, and personal data are not promoted into canonical workstation intent merely to make a byte-for-byte clone.

They are restored, regenerated, or intentionally omitted according to the owning boundary.

## Consequence

The reconstruction goal is behavioral/workflow fidelity:

```text
fresh Arch
+ accepted package capabilities
+ canonical config/scripts
+ editor/dev environment
+ authoritative project sources
+ explicitly classified secret/private recovery inputs
→ working workstation
→ independently prove GREEN
```

## Promoted Zenbook package intent

Current same-machine reconstruction intent is now materialized as:
- `desired/host/zenbook/packages/native.txt` — 125 promoted native/repository packages;
- `desired/host/zenbook/packages/foreign.txt` — 6 promoted AUR packages;

Promotion rule used:
- Model A preserves the accepted current workstation package capability on the same Zenbook;
- `chatgpt-debug` is excluded because it is explicitly debug-only state with no reconstruction requirement;
- `pamtester-debug` is not promoted because it is a current orphan/dependency artifact, not explicit package intent;
- operator explicitly excluded Steam and the Android/Waydroid PC ecosystem from the initial reconstruction baseline;
- `python-inquirerpy` is also excluded because current evidence showed it only supporting the excluded `waydroid-script-git` workflow;
- no other explicit package is removed merely because its role is not yet beautifully documented.

This manifest is intentionally **host-scoped** for the first clean reconstruction proof. Portable-vs-host extraction across package capabilities should happen only when a second machine or concrete portability requirement provides evidence for that split.

Local Codex and Claude workflows remain accepted workstation capabilities but are intentionally outside these package manifests because their provider lifecycle is classified separately in `docs/15-ai-coding-provider-ownership.md`.

The package install/bootstrap contract below is the accepted reconstruction path. End-to-end validation occurs during the first clean reconstruction.


## Reconstruction install contract

### Native packages

The native manifest remains pacman-owned.

Reconstruction primitive:
- read package names from `desired/host/zenbook/packages/native.txt` into an argv array;
- run pacman sync/install with `--needed`;
- let pacman resolve repository dependencies normally;
- do not encode package versions from the current machine unless a future requirement proves version pinning is necessary.

Validation before mutation on a fresh target:
- every manifest entry must resolve in the configured sync repositories;
- package database/repository configuration must be healthy;
- missing targets fail closed before the install transaction.

Post-install proof:
- every manifest target is installed;
- unexpected missing targets are reported explicitly;
- dependency packages remain pacman-owned and are not promoted to explicit intent merely because pacman installed them.

This is a package deployment class, not the regular-file materializer class.

### Foreign packages

A `pacman -Qm` result proves only that a package is foreign to the currently configured sync databases. It does not by itself prove AUR provenance.

Arch-native source-build foundation remains:
```text
reviewed PKGBUILD/source
→ makepkg as normal user
→ pacman installs resulting package
```

`base-devel` and `git` are already present in the native Zenbook manifest, so a fresh target can bootstrap an AUR helper if the approved foreign packages are proven AUR-backed.

An AUR helper such as `yay` may be used as a convenience adapter after bootstrap, but it must not become a new package lifecycle authority.

Historical AUR provenance proof (2026-09-20; superseded for ChatGPT as of 2026-10-10):
- the final seven promoted foreign package names are absent from the configured pacman sync repositories;
- all seven resolve through AUR metadata: `brave-bin`, `chatgpt-desktop`, `debtap`, `howdy-git`, `pamtester`, `python-dlib`, and `yay`;
- therefore the **historical** seven-package foreign manifest was AUR-backed under the reviewed evidence; the **current** manifest has six names, without `chatgpt-desktop`;
- VCS package revisions may naturally differ from later AUR metadata snapshots; provenance does not imply permanent version pinning.

AUR bootstrap consequence:
- `yay` cannot be assumed available before AUR bootstrap because it is itself in AUR;
- fresh reconstruction must first build/install `yay` through the Arch-native AUR foundation (`git` + reviewed PKGBUILD + `makepkg` + pacman);
- only after that bootstrap may `yay` act as a convenience adapter for the remaining promoted AUR package names;
- `yay` remains an adapter, not lifecycle authority.


## Bounded AUR bootstrap/install contract

All six currently promoted AUR package names are AUR-backed. Both historical `chatgpt-desktop` AUR and vendor `chatgpt-bin` are excluded from current reconstruction intent.

No custom package manager or package-orchestration framework is required.

### Ordering

1. Install the native manifest first with pacman.
2. Account/sudo reconstruction must already be GREEN enough to provide:
   - normal non-root user `asyraf`;
   - working unrestricted sudo according to the approved policy.
3. Bootstrap `yay` manually through the normal AUR source-build path:
   - clone the AUR git repository for `yay`;
   - review the `PKGBUILD` and accompanying build files;
   - run `makepkg` as the normal user;
   - install the built package through makepkg/pacman.
4. After `yay` is installed, use it only as a convenience adapter to install the remaining promoted AUR names:
   - `brave-bin`;
      - `debtap`;
   - `howdy-git`;
   - `pamtester`;
   - `python-dlib`.
5. Review AUR build-file changes as part of the AUR trust model. Do not treat helper automation as equivalent to official repository trust.

`base-devel`, `git`, `go`, and `sudo` are already included in the native Zenbook manifest, so no extra bootstrap package universe is needed.

### Proof

Package reconstruction is locally proven when:
- every entry in `desired/host/zenbook/packages/native.txt` is installed;
- every entry in `desired/host/zenbook/packages/foreign.txt` is installed;
- native targets resolve through configured sync repositories;
- promoted foreign targets resolve through the intended AUR source at reconstruction time;
- excluded debug/orphan evidence is not accidentally promoted merely as a side effect.

The first clean reconstruction remains the end-to-end proof that this documented path works from a fresh Arch state.


## Initial-baseline exclusions decided 2026-09-20

Operator explicitly excluded the following from the first Personal Arch v2 reconstruction baseline:
- Steam;
- Android/Waydroid desktop ecosystem.

Consequences:
- `steam` is not part of the promoted native package manifest;
- `waydroid` is not part of the promoted native package manifest;
- `waydroid-script-git` is not part of the promoted AUR manifest;
- `python-inquirerpy` is not promoted because current live metadata showed it required only by the excluded Waydroid script workflow;
- exclusion is from the initial baseline, not a permanent ban. These can return later as optional application/experiment boundaries if explicitly desired.

General graphics providers such as `vulkan-radeon` remain because they have independent system value.

## ChatGPT Desktop incident / retired provider (2026-10-10)

**CURRENT DECISION: EXCLUDED.** ChatGPT Desktop is no longer part of the Zenbook UM3406GA Arch/Xorg/Openbox reconstruction baseline. The only supported ChatGPT access is the web browser; Codex CLI remains in the workstation developer-tools scope. There is no current OpenAI Desktop package intent, no vendor bootstrap gate, and no ChatGPT Openbox hotkey.

Historical FACT: AUR `chatgpt-desktop` was replaced by the official signed `chatgpt-bin 26.1007.21434-1`. Package installation and configuration sync passed, but the operator reported severe display malfunction after Super+G, requiring restart. Boot journal review found no conclusive AMD GPU hang or ChatGPT crash. Treat this as **GUI FAILED, ROOT CAUSE OPEN**, not proof that the app is globally broken.

The operator requested removal. Retire locally using `scripts/retire-chatgpt-desktop.sh`, with nonrecursive `pacman -R chatgpt-bin`; preserve profile/login data and reconcile Openbox/helpme through the existing rollback pilots. The active Codex installer feature branch must not be modified.

Do not rewrite the point-in-time raw snapshots in `core/packages/`. Chronological upstream and failure evidence is retained in `docs/29-chatgpt-official-arch.md`, explicitly marked historical. Vendor repo config warning `openai-chatgpt` is separately open pending exact filesystem config proof.

## Blueprint source packages

The camera MediaPipe runtime, libfvad dictation support, qrcp upload fix,
Network Displays shutdown fix and AMD VTD validation archive use the reviewed
PKGBUILDs in this repository.
They are not AUR package names and are not listed in `foreign.txt`.
`bash desired/host/zenbook/reconcile.sh packages` builds missing/older recipes
as the operator with makepkg and installs their exact package through pacman;
`verify-packages` checks the installed recipe versions. The normal host apply
and verify delegate to these paths. A newer or foreign provider is never
silently downgraded. Build directories remain in the user's ordinary
`~/.cache/arch-blueprint/package-builds` for inspection/rollback; installed
package files retain pacman's ownership. Models and private runtime state are
not source package substitutes. VTD data is unmodified public AMD validation
material, not firmware and not a proprietary OEM evidence export.

## Retired credential packages (12 November 2026)

The package lists and historical baseline in the earlier sections reflect
their observation dates. The active Zenbook native desired manifest now
explicitly excludes `gnome-keyring` and `seahorse`; the host retirement
procedure also removes `proton-vpn-cli`, `proton-vpn-daemon` and
`python-proton-keyring-linux`. The retained WireGuard connection `proton-wg`
is NetworkManager-owned, not Proton CLI-owned. Retain KWallet and KIO as
package dependencies of KDE Connect, CopyQ/qtkeychain, libsecret, GCR,
Howdy/PAM, and the separate TPM-backed SSH agent. Avoid recursive pacman
removal: `pacman -R` targets only the known removable packages.
See `scripts/retire-gnome-keyring.sh` for guarded migration.
