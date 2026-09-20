# Package Reconstruction Classification

Status: DECISION GATE — no install manifest is canonical yet.

## Authority

Package lifecycle remains Arch-native:
- pacman owns official repository packages;
- foreign/AUR packages retain their native/AUR build-install lifecycle;
- Git should record operator-approved package intent, not pretend to replace pacman.

Historical files under `core/packages/` are point-in-time evidence only.

## Current live evidence

Captured on 2026-09-20:
- 126 explicitly installed native/repository packages;
- 10 explicitly installed foreign packages;
- current orphan set: `pamtester-debug`.

The January 2026 package snapshots are stale against both current live state and newer repository decisions.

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
- `steam`;
- `telegram-desktop`;
- `chromium`;
- foreign `brave-bin`;
- foreign `chatgpt-desktop`.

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
- `xfce4-screenshooter`;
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
- `waydroid`
- `webkit2gtk-4.1`
- `xfce4-settings`
- `zam-plugins-lv2`

## Foreign/AUR decision candidates

Current explicit foreign packages:
- `brave-bin` — already justified by canonical launcher contract;
- `chatgpt-desktop` — already justified by canonical launcher contract;
- `chatgpt-debug` — debug-symbol package; no reconstruction requirement established;
- `debtap` — no reconstruction requirement established;
- `howdy-git` — belongs to the already-investigated PAM/Howdy capability, but package reconstruction policy has not yet promoted its exact provider;
- `pamtester` — no standalone reconstruction requirement established;
- `python-dlib` — associated with current local Python/Howdy ecosystem, exact ownership not yet canonicalized here;
- `python-inquirerpy` — no reconstruction requirement established;
- `waydroid-script-git` — no reconstruction requirement established;
- `yay` — current AUR helper; useful bootstrap mechanism, but not itself an OS lifecycle owner.

## Orphan state

`pamtester-debug` is the only current `pacman -Qdtq` result.

Orphan status alone is not authorization to remove it.
The existing cleanup policy requires usage/ownership classification first.

## Decision gate

The unresolved policy is the meaning of "restore environment kerja < 2 jam" for currently explicit workstation packages.

Two bounded models are valid:

### Model A — faithful workstation baseline

Canonical package intent includes the current accepted development/tooling/operator environment, not only packages strictly necessary to boot and launch Openbox.

One-off/debug/residue packages are excluded only by explicit evidence/decision.

Consequence:
- fresh reconstruction returns much closer to the current working machine immediately;
- package manifest is larger, but uses normal pacman/AUR lifecycle and adds little custom machinery.

### Model B — minimal system baseline

Canonical package intent includes only the proven OS/boot/desktop/network/audio contracts.
Development, diagnostics, media extras, and other workload packages remain optional/post-reconstruction.

Consequence:
- smaller baseline;
- fresh Arch can reach technical GREEN while still requiring substantial manual workstation setup afterward.

No manifest should be promoted until the operator chooses the policy meaning of the project restore goal.
