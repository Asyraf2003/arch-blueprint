# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-19
Phase: STAGE 5 — SESSION AND SYSTEM DESIRED-STATE MIGRATION
Status: OPENBOX AUTOSTART GREEN / CLOSED — RC.XML DEPENDENCY-AWARE READ-ONLY DISCOVERY NEXT

This file is the current operational handoff.
It records only evidence and decisions needed to continue Architecture Planning.
Historical material belongs elsewhere.

## GOAL

Understand and control the personal computing system vertically from hardware to user environment while keeping permanent complexity as low as possible.

Canonical method and authority rules:
- `PROJECT_DOCTRINE.md`
- `AGENTS.md`

## PHASE

IMPLEMENTATION PLANNING.

Final synthesis has been operator-approved. Architecture Planning Boundaries 1–10 are CLOSED.

Broad Discovery remains CLOSED. Stage 1 — Representation Decisions is CLOSED. Stage 2 — Read-only Observation / Validation Planning is CLOSED. Stage 3 — Deployment Mechanism Planning is CLOSED. The bounded non-mutating Alacritty pilot mechanism is built and the exact-current-live canonical payload promotion is complete. The next step is actual-machine read-only validation / observation / preflight. Stage 4 live apply has not begun.

Stage 3 planning is complete. The non-mutating pilot implementation and operator-approved canonical payload exist in the canonical repository, but no live target mutation is authorized. The first Stage 4 live apply remains blocked until actual-machine read-only validation/preflight produces the exact reviewed target precondition, delta, rollback path, and proof plan, followed by explicit operator mutation approval.

Targeted read-only discovery may temporarily reopen only a concrete decision-bearing boundary when planning exposes a GAP/UNKNOWN-GAP that can change that decision.

## FACT

### Live base
- Arch Linux.
- Current running kernel: `6.18.52-1-lts` (owned by `linux-lts 6.18.52-1`).
- ASUS Zenbook 14 UM3406GA.
- Openbox is the active graphical window manager.

### Repository state
- `~/projects/arch/arch-blueprint` is the canonical project-doctrine repository.
- `arch-blueprint/main` was synchronized with `origin/main` after doctrine/agent creation.
- `~/projects/arch/dotfiles` is historical/reference by default, not global live truth.
- Dotfiles active ownership must be proven per path.

### Dotfiles local changes observed
At the last proof:
- `nvim/lazy-lock.json` modified.
- `openbox/rc.xml` modified.
- `openbox/xinitrc` modified.

Do not reset, discard, overwrite, clean, or commit these changes merely for hygiene.

### TTY1 login boundary
Latest live proof:
- `getty@tty1.service` is loaded, active, enabled;
- its base fragment is `/usr/lib/systemd/system/getty@.service`, owned by `systemd 261.3-1`;
- its observed `ExecStart` invokes `/usr/bin/agetty`;
- `/usr/bin/login` is owned by `util-linux 2.42.3-1`;
- `/etc/pam.d/login` exists and is owned by `util-linux 2.42.3-1`.

The previous `systemctl show` invocation became a stopped shell job after printing the needed fields. This did not invalidate the fields already printed and is not currently a workflow blocker.

### Live login PAM content
Live `/etc/pam.d/login` currently contains:
- `pam_nologin.so` as requisite;
- custom-looking `auth sufficient pam_howdy.so`;
- `system-local-login` includes for auth/account/session/password;
- optional GNOME Keyring auth/session hooks.

The local pacman cache did not contain the exact `util-linux 2.42.3-1` package archive, so the package baseline could not yet be extracted locally.

Official Arch package metadata confirms:
- installed/current package version relevant to this checkpoint is `util-linux 2.42.3-1`;
- `etc/pam.d/login` is shipped by that package.

Do not infer that `pam_howdy.so` is the only local modification until the exact package baseline is diffed.

### Exact login PAM diff
Exact package baseline for `util-linux 2.42.3-1` was acquired from the matching Arch package archive and diffed against live `/etc/pam.d/login`.

The live file differs from the package baseline by exactly three lines:
- `auth sufficient pam_howdy.so`;
- `auth optional pam_gnome_keyring.so`;
- `session optional pam_gnome_keyring.so auto_start`.

No other behavioral difference was observed in the login PAM file.

Therefore:
- the package-default `system-local-login` structure remains intact;
- TTY1 login has two explicit local PAM extensions: Howdy face authentication and GNOME Keyring integration;
- `pam_howdy.so` ownership is already proven as `howdy-git`;
- GNOME Keyring PAM module ownership remains the only missing ownership fact for this branch.

### Closed TTY1 login ownership boundary
Latest proof closes the remaining ownership discriminator:
- `/usr/lib/security/pam_gnome_keyring.so` is owned by `gnome-keyring 1:50.0-1`.

TTY1 login ownership is now sufficiently mapped for current Discovery:

```text
systemd getty@tty1
→ util-linux agetty
→ util-linux login
→ util-linux login PAM baseline
   + local auth sufficient pam_howdy.so      → howdy-git
   + local GNOME Keyring auth/session hooks  → gnome-keyring
→ Bash login shell
```

There is no `getty@tty1.service` drop-in override.

The local PAM file is intentionally not package-default, but its drift is now fully classified as explicit package-backed policy extensions rather than unknown mutation.

### TTY1 package-integrity discriminator
Latest proof:
- `/usr/bin/agetty` is owned by `util-linux 2.42.3-1`;
- `getty@tty1.service` has no live drop-in override (`DropInPaths=`);
- `/etc/pam.d/login` is package-owned by `util-linux 2.42.3-1`, but package integrity reports:
  - modification-time mismatch;
  - size mismatch;
  - SHA256 checksum mismatch.

Therefore TTY1 cannot yet be classified as fully package-default at the PAM boundary.
The only active branch is the modified `/etc/pam.d/login` file.

### TTY1 activation boundary
Latest live proof:
- `getty@tty1.service` is `WantedBy=getty.target`;
- `getty.target` is loaded, active, static, and currently wants `getty@tty1.service`;
- the activation link is persistent:
  `/etc/systemd/system/getty.target.wants/getty@tty1.service -> /usr/lib/systemd/system/getty@.service`;
- current default target is `graphical.target`.

This selects the persistent `/etc` branch.
Runtime/generated `/run` activation is not the owner of TTY1 in the proven live path.

### Closed TTY1 persistent activation boundary
Latest proof:
- persistent link:
  `/etc/systemd/system/getty.target.wants/getty@tty1.service -> /usr/lib/systemd/system/getty@.service`;
- the link itself is not owned by any pacman package, so it is local persistent system state;
- package unit `getty@.service` declares:
  - `WantedBy=getty.target`;
  - `DefaultInstance=tty1`;
  - `Alias=autovt@.service`;
- system preset policy contains:
  `/usr/lib/systemd/system-preset/90-systemd.preset: enable getty@.service`.

Therefore the live TTY1 activation is:
- persisted under `/etc`;
- not itself a package file;
- structurally consistent with the package unit install relationship;
- consistent with systemd preset policy.

The trailing `NO_GETTY_PRESET_RULE` fallback text from the probe is not treated as evidence because a concrete matching preset line was already returned.

Historical identity of whoever created the symlink is not required for the current ownership decision.

### Default-target discriminator
Latest live proof:
- `/etc/systemd/system/default.target` is absent;
- effective default target from `systemctl get-default` is `graphical.target`.

Therefore the persistent local `/etc` policy branch is not active.
The next valid branch is systemd fallback resolution outside `/etc`.

### Closed default-target ownership boundary
Latest live proof:
- `/etc/systemd/system/default.target` is absent;
- `/run/systemd/system/default.target` is absent;
- `/usr/lib/systemd/system/default.target` exists as a symlink to `graphical.target`;
- it resolves to `/usr/lib/systemd/system/graphical.target`;
- the fallback symlink is owned by `systemd 261.3-1`;
- `systemctl get-default` reports `graphical.target`.

Therefore the effective default target is currently selected by the package-owned systemd fallback, with no persistent local override and no runtime override.

### Closed systemd target-chain boundary
Latest live proof:
- `graphical.target` is loaded/active/static and requires `multi-user.target`;
- `multi-user.target` is loaded/active/static and wants `getty.target`;
- `getty.target` is `WantedBy=multi-user.target`;
- live fragments for `graphical.target`, `multi-user.target`, and `getty.target` are all under `/usr/lib/systemd/system/` and owned by `systemd 261.3-1`.

Therefore the direct target chain that reaches TTY1 is package-owned and unambiguous:

```text
graphical.target
→ requires multi-user.target
→ wants getty.target
→ wants getty@tty1.service
```

Other dependencies observed in the same targets, including `display-manager.service` and `wifi-off-at-boot.service`, are not owners of the proven TTY1 path. They do not open a branch unless later evidence makes them causal to a current decision or blocker.

### Closed PID 1 ownership boundary
Latest live proof:
- PID 1 is `systemd`;
- observed command line:
  `/usr/lib/systemd/systemd --switched-root --system --deserialize=55`;
- `/sbin/init` resolves to `/usr/lib/systemd/systemd`;
- `/usr/sbin/init` resolves to `/usr/lib/systemd/systemd`;
- privileged resolution of the running process executable returns:
  `/usr/lib/systemd/systemd`;
- `/usr/lib/systemd/systemd` is owned by `systemd 261.3-1`.

Therefore the live PID 1 executable and package ownership are proven and this boundary is closed for current Discovery.

The earlier unprivileged `readlink -f /proc/1/exe` empty result is superseded only for this discriminator; the already-proven identity/cmdline/init-entry facts remain valid and must not be re-probed without a new staleness reason.

### Closed coarse pre-PID1 boot-entry boundary
Latest live proof:
- firmware reports UEFI 2.90 on x64;
- Secure Boot is enabled;
- TPM2 support is present;
- `bootctl status` reports a measured UKI and measured OS;
- current stub is `systemd-stub 261.3-1-arch`;
- current stub path is `/EFI/Linux/arch-linux.efi` on the ESP;
- the active EFI boot entry `Arch Linux UKI Direct` points directly to that same UKI;
- the default Boot Loader Specification Type #2 entry is `arch-linux.efi`, version `7.2.6-arch2-1`;
- the effective kernel command line is:
  `rd.luks.name=e0ce7874-422c-47a1-be1d-01c22e05b022=cryptroot root=/dev/mapper/cryptroot rw rd.luks.options=e0ce7874-422c-47a1-be1d-01c22e05b022=tpm2-device=auto`;
- `systemd-analyze time` reports a distinct initrd phase of 3.944s before userspace;
- the already-proven host PID 1 command line contains `--switched-root`.

Therefore the currently booted path is proven at coarse granularity as:

```text
UEFI firmware
→ direct EFI boot entry
→ /EFI/Linux/arch-linux.efi
→ systemd-stub UKI
→ kernel + initrd phase
→ switch-root
→ host /usr/lib/systemd/systemd as PID 1
```

This does not yet prove which initrd implementation/process performs the pre-switch-root userspace handoff. Do not infer mkinitcpio hook composition, initrd PID 1 implementation, LUKS unlock actor, or TPM policy details until separately proven.

### Closed initrd-to-host PID 1 handoff boundary
Latest current-boot journal proof, filtered to PID 1:
- `systemd[1]` reaches `Initrd Root Device`, `Initrd Root File System`, `Initrd File Systems`, and `Initrd Default Target`;
- `systemd[1]` runs/stops initrd-specific services including `initrd-parse-etc.service`, `initrd-cleanup.service`, and `initrd-udevadm-cleanup-db.service`;
- the same PID 1 reaches `Switch Root` and logs `Starting Switch Root...`;
- after the transition, host-side `systemd[1]` continues under hostname `zenbook`;
- host-side conditions that require `/etc/initrd-release` are then skipped, consistent with having left the initrd environment.

Therefore the pre-switch-root userspace owner is proven as systemd PID 1 in the initrd environment, and systemd performs the transition into the already-proven host systemd PID 1.

The boot handoff is now sufficiently mapped for current Discovery as:

```text
UEFI firmware
→ direct UKI EFI entry
→ systemd-stub UKI
→ kernel
→ systemd PID 1 in initrd userspace
→ Switch Root
→ host /usr/lib/systemd/systemd as PID 1
→ systemd target chain
→ TTY1/login
→ Bash
→ manual startx
→ Openbox
```

No deeper UKI extraction, initramfs file inspection, LUKS actor tracing, TPM PCR policy analysis, or Secure Boot key analysis is required for this already-closed handoff boundary unless a later decision makes one of those details causal.

### Closed root storage topology boundary
Latest live proof:
- root mount:
  - target `/`;
  - source `/dev/mapper/cryptroot`;
  - filesystem `ext4`;
  - options include `rw,relatime`;
- boot mount:
  - target `/boot`;
  - source `/dev/nvme0n1p1`;
  - filesystem `vfat`;
- physical system disk is `/dev/nvme0n1`, size 953.9G;
- `/dev/nvme0n1p1`:
  - partition size 1G;
  - FAT32/vfat;
  - filesystem UUID `5B7C-A058`;
  - PARTUUID `9fd2632d-0b83-4ca6-a085-dc570b7aa1be`;
  - mounted at `/boot`;
- `/dev/nvme0n1p2`:
  - partition size 952.9G;
  - encrypted container, version 2;
  - UUID `e0ce7874-422c-47a1-be1d-01c22e05b022`;
  - PARTUUID `a3266f30-3124-4907-a0b8-e287354a5a79`;
  - backs mapper `cryptroot`;
- `/dev/mapper/cryptroot`:
  - ext4 filesystem;
  - UUID `07fff0bd-c618-4f9b-8bd1-c5e823167da4`;
  - mounted as `/`;
- the encrypted-partition UUID exactly matches the already-proven kernel command-line `rd.luks.name=...` UUID;
- the ESP PARTUUID exactly matches the already-proven `bootctl status` current-stub/ESP partition.

Therefore the current system storage topology is proven as:

```text
/dev/nvme0n1
├─ nvme0n1p1  1G FAT32/vfat
│  └─ /boot (ESP, direct UKI source)
└─ nvme0n1p2  952.9G encrypted container v2
   └─ /dev/mapper/cryptroot
      └─ ext4
         └─ /
```

The concurrently visible `/dev/sda` Ventoy device and `zram0` swap device are not part of this root/boot ownership path and do not open a Discovery branch by themselves.

### Closed storage mount persistence boundary
Latest live proof:
- `/etc/fstab` contains an explicit root entry:
  - UUID `07fff0bd-c618-4f9b-8bd1-c5e823167da4`;
  - mountpoint `/`;
  - filesystem `ext4`;
  - options `rw,relatime`;
- `/etc/fstab` contains an explicit boot entry:
  - UUID `5B7C-A058`;
  - mountpoint `/boot`;
  - filesystem `vfat`;
  - explicit FAT mount options matching the live mount;
- live `boot.mount` is loaded/active with:
  - `FragmentPath=/run/systemd/generator/boot.mount`;
  - `SourcePath=/etc/fstab`;
  - `What=/dev/nvme0n1p1`;
  - `Where=/boot`;
- live `-.mount` is loaded/active with:
  - `FragmentPath=/run/systemd/generator/-.mount`;
  - `SourcePath=/etc/fstab`;
  - `UnitFileState=generated`;
  - `What=/dev/mapper/cryptroot`;
  - `Where=/`;
  - `Type=ext4`;
  - `Options=rw,relatime`.

Therefore both host-side root and boot mount units are generated by systemd from the current local `/etc/fstab`.

Root has two distinct proven roles that must not be conflated:
- early boot root discovery/activation is already proven through the kernel command line + initrd path using `rd.luks.name=...` and `root=/dev/mapper/cryptroot`;
- host-side persistent filesystem configuration also records the same root filesystem in `/etc/fstab`.

The extra `-p.service` / `LoadState.service`-style output in the probe was caused by option placement after `--`; it is command-parsing noise, not evidence of real services and does not invalidate the already-returned `-.mount` fields.

### Closed system software ownership-layer boundary
Latest live proof:
- `pacman` resolves to `/usr/bin/pacman`;
- installed pacman version is `7.1.0.r9.g54d9411-2`;
- `yay` resolves to `/usr/bin/yay`;
- `paru`, `pikaur`, and `trizen` are absent from PATH;
- `nix`, `nix-env`, and `nix-store` are absent from PATH;
- `flatpak`, `snap`, and `brew` are absent from PATH;
- alternate roots `/nix`, `/var/lib/flatpak`, `/var/lib/snapd`, `/snap`, and `/home/linuxbrew/.linuxbrew` are absent;
- current pacman foreign-package set is:
  - `brave-bin 1:1.95.102-1`;
  - `chatgpt-debug 26.915.31029-1`;
  - `chatgpt-desktop 26.915.31029-1`;
  - `debtap 3.6.3-1`;
  - `howdy-git r592.d3ab993-1`;
  - `pamtester 0.1.2-4`;
  - `pamtester-debug 0.1.2-4`;
  - `python-dlib 20.0.1-2`;
  - `python-inquirerpy 0.3.4-6`;
  - `waydroid-script-git 1:r189.d5289cf-1`;
  - `yay 13.0.1-1`.

Therefore the currently proven system-level software ownership model is:
- Arch/pacman is the native package database and system package ownership layer;
- yay/AUR contributes foreign packages that are still installed and tracked through pacman;
- no current Nix, Flatpak, Snap, or Homebrew system ownership layer is present.

This is current-state evidence only. It does not decide whether Nix should later be introduced, nor whether any foreign package should be removed.

### Persistent enabled system-unit inventory
Latest live proof enumerated enabled persistent system-level service/socket/timer/path unit files:
- `getty@.service` — enabled, preset enabled;
- `NetworkManager-dispatcher.service` — enabled, preset disabled;
- `NetworkManager.service` — enabled, preset disabled;
- `systemd-timesyncd.service` — enabled, preset enabled;
- `wifi-off-at-boot.service` — enabled, preset disabled;
- `systemd-userdbd.socket` — enabled, preset enabled.

Exactly six unit files matched this bounded inventory.

This inventory proves persistent enablement state only. A preset value of `disabled` does not by itself prove that a unit is locally defined or locally modified.

Previously proven evidence already classifies `getty@.service` as package-owned by `systemd 261.3-1`; do not re-probe that unit merely to repeat ownership proof.

### Closed enabled system-unit ownership classification
Latest live proof classifies the five previously unresolved enabled units:

- `NetworkManager-dispatcher.service`
  - fragment: `/usr/lib/systemd/system/NetworkManager-dispatcher.service`;
  - no drop-ins;
  - owned by `networkmanager 1.58.1-1`.

- `NetworkManager.service`
  - fragment: `/usr/lib/systemd/system/NetworkManager.service`;
  - no drop-ins;
  - owned by `networkmanager 1.58.1-1`.

- `systemd-timesyncd.service`
  - fragment: `/usr/lib/systemd/system/systemd-timesyncd.service`;
  - no drop-ins;
  - owned by `systemd 261.3-1`.

- `wifi-off-at-boot.service`
  - fragment: `/etc/systemd/system/wifi-off-at-boot.service`;
  - no drop-ins;
  - no pacman package owns the fragment;
  - therefore this is current local persistent system state.

- `systemd-userdbd.socket`
  - fragment: `/usr/lib/systemd/system/systemd-userdbd.socket`;
  - no drop-ins;
  - owned by `systemd 261.3-1`.

Combined with previously persisted ownership for `getty@.service`, the entire six-unit enabled persistent inventory is now classified:
- package-owned: `getty@.service`, `NetworkManager-dispatcher.service`, `NetworkManager.service`, `systemd-timesyncd.service`, `systemd-userdbd.socket`;
- local/unowned: `wifi-off-at-boot.service`.

No enabled unit in this bounded inventory has a live drop-in override.

### Closed local Wi-Fi boot/login policy boundary
Latest live proof for the only local enabled system unit:
- `wifi-off-at-boot.service` is a local unit at `/etc/systemd/system/wifi-off-at-boot.service`;
- it declares:
  - `After=NetworkManager.service`;
  - `Before=getty.target`;
  - `Requires=NetworkManager.service`;
  - `Type=oneshot`;
  - `ExecStart=/usr/bin/nmcli radio wifi off`;
  - `RemainAfterExit=yes`;
  - `WantedBy=multi-user.target`;
- effective runtime state is:
  - `ActiveState=active`;
  - `SubState=exited`;
  - `UnitFileState=enabled`;
  - `Type=oneshot`;
  - `RemainAfterExit=yes`;
- therefore active/exited is consistent with the declared one-shot + remain-after-exit design;
- `/usr/bin/nmcli` ownership was already proven earlier as `networkmanager 1.58.1-1` and must not be re-probed.

Combined with the already-proven Bash login behavior:
- local TTY login sources `~/.bash_profile`;
- that profile runs `nmcli radio wifi on` when `tty` matches `/dev/tty*`.

Therefore the current Wi-Fi lifecycle policy is sufficiently mapped as:

```text
boot reaches multi-user.target
→ local wifi-off-at-boot.service
→ NetworkManager required
→ nmcli radio wifi off
→ getty.target / TTY login
→ Bash login profile
→ nmcli radio wifi on for local TTY
```

This is an explicit local policy layered on package-owned NetworkManager, not an unknown service mutation.

### Persistent enabled user-unit inventory
Latest live proof for operator `asyraf` enumerates seven enabled persistent user-level unit files:
- `wireplumber.service` — enabled, preset enabled;
- `xdg-user-dirs.service` — enabled, preset enabled;
- `gnome-keyring-daemon.socket` — enabled, preset enabled;
- `p11-kit-server.socket` — enabled, preset enabled;
- `pipewire-pulse.socket` — enabled, preset enabled;
- `pipewire.socket` — enabled, preset enabled;
- `ssh-agent.socket` — enabled, preset enabled.

Previously persisted proof already classifies `ssh-agent.socket` as package-owned by `openssh 10.5p1-1`; do not re-probe its ownership.

This inventory proves enablement state only. Ownership of the other six effective fragments remains unresolved.

### Closed persistent user-unit ownership classification
Latest live proof classifies the six previously unresolved enabled user units:

- `wireplumber.service`
  - fragment: `/usr/lib/systemd/user/wireplumber.service`;
  - no drop-ins;
  - owned by `wireplumber 0.5.17-1`.

- `xdg-user-dirs.service`
  - fragment: `/usr/lib/systemd/user/xdg-user-dirs.service`;
  - no drop-ins;
  - owned by `xdg-user-dirs 0.20-1`.

- `gnome-keyring-daemon.socket`
  - fragment: `/usr/lib/systemd/user/gnome-keyring-daemon.socket`;
  - no drop-ins;
  - owned by `gnome-keyring 1:50.0-1`.

- `p11-kit-server.socket`
  - fragment: `/usr/lib/systemd/user/p11-kit-server.socket`;
  - no drop-ins;
  - owned by `p11-kit 0.26.5-1`.

- `pipewire-pulse.socket`
  - fragment: `/usr/lib/systemd/user/pipewire-pulse.socket`;
  - no drop-ins;
  - owned by `pipewire-pulse 1:1.6.8-1`.

- `pipewire.socket`
  - fragment: `/usr/lib/systemd/user/pipewire.socket`;
  - no drop-ins;
  - owned by `pipewire 1:1.6.8-1`.

Combined with previously persisted proof for `ssh-agent.socket` owned by `openssh 10.5p1-1`, all seven enabled persistent user units are package-owned and none has a live drop-in override.

No local/custom enabled user-unit state was found in this bounded inventory.

### Closed custom causal-path executable persistence boundary
Latest live proof for the three already-known custom user executables:

- `~/.local/bin/openbox-session-start`
  - exact path: `/home/asyraf/.local/bin/openbox-session-start`;
  - regular executable file, not a symlink;
  - Bash script;
  - resolves to itself;
  - not inside a Git working tree.

- `~/.local/bin/secure-launch`
  - exact path: `/home/asyraf/.local/bin/secure-launch`;
  - regular executable file, not a symlink;
  - Bash script;
  - resolves to itself;
  - not inside a Git working tree.

- `ds`
  - resolves in PATH to `/home/asyraf/.local/bin/ds`;
  - regular executable file, not a symlink;
  - Bash script;
  - resolves to itself;
  - not inside a Git working tree.

Direct repository search performed before requesting live CLI found:
- no tracked source for `secure-launch` in the historical `dotfiles` repository;
- `openbox-session-start` appears there only as a reference from `openbox/xinitrc`, not as the script source;
- `ds on` appears only in historical/reference documentation, not as a tracked `ds` executable source;
- `arch-blueprint` contains evidence references, not executable source copies.

Therefore the current persistence/source-of-truth for all three behavior-bearing scripts is local filesystem state under `~/.local/bin`.

This classification does not authorize moving, committing, refactoring, or redesigning them during Discovery.

### Drive Sync user-unit ownership
Latest live proof:
- `drive-sync.service`
  - fragment: `/home/asyraf/.config/systemd/user/drive-sync.service`;
  - no drop-ins;
  - no pacman package owns the fragment;
- `drive-sync.timer`
  - fragment: `/home/asyraf/.config/systemd/user/drive-sync.timer`;
  - no drop-ins;
  - no pacman package owns the fragment.

Therefore both Drive Sync user units are local persistent user configuration, not package-owned units.

This ownership classification does not change the previously persisted policy decision:
- Drive Sync is an independent component;
- Openbox may invoke `ds on/off` as a lifecycle hook;
- the known failed service state remains P2 and is not debugged merely because ownership is now known.

### Drive Sync unit source persistence
Direct repository search after live ownership classification found:
- no tracked `drive-sync.service` definition in `Asyraf2003/dotfiles`;
- no tracked `drive-sync.timer` definition in `Asyraf2003/dotfiles`;
- `arch-blueprint` contains only evidence/documentation references to those unit names, not executable unit-source copies.

Combined with the live fragments under `~/.config/systemd/user/`, both Drive Sync unit definitions are currently local-only persistent state.

The direct execution/activation contents of those local unit files remain the only unresolved part of this boundary.

### Drive Sync execution and timer boundary
Latest live unit-content proof:
- `drive-sync.service` is a oneshot user service with:
  `ExecStart=/usr/bin/sudo -n /usr/local/libexec/arch-drive-sync`;
- `drive-sync.timer` is a user timer with:
  - `OnActiveSec=5s`;
  - `OnUnitInactiveSec=1min`;
  - `AccuracySec=5s`;
  - `Unit=drive-sync.service`;
  - `WantedBy=timers.target`.

Therefore the timer/service relationship is:

```text
timers.target
→ drive-sync.timer
→ 5s after activation, then ~1min after each service becomes inactive
→ drive-sync.service
→ /usr/bin/sudo -n /usr/local/libexec/arch-drive-sync
```

The user service delegates execution across a privilege boundary via non-interactive sudo. The direct executable ownership of `/usr/local/libexec/arch-drive-sync` and the sudo authorization that permits this invocation are not yet classified.

Do not debug the known P2 service failure from this evidence alone.

### Drive Sync privileged executable boundary
Latest live proof:
- `/usr/local/libexec/arch-drive-sync`
  - regular executable file;
  - root-owned (`root:root`);
  - Bash script;
  - resolves to itself;
  - not owned by any pacman package;
  - not inside a Git working tree;
- direct repository search found no tracked `arch-drive-sync` source in the known project repositories;
- sudo policy source was found at:
  `/etc/sudoers.d/arch-drive-sync`;
- that policy contains:
  `asyraf ALL=(root) NOPASSWD: /usr/local/libexec/arch-drive-sync`;
- effective `sudo -l -U asyraf` output confirms the same exact NOPASSWD authorization.

Therefore the current Drive Sync privilege path is proven as:

```text
user drive-sync.service
→ /usr/bin/sudo -n
→ exact local sudoers authorization
→ root-owned local /usr/local/libexec/arch-drive-sync
```

The executable itself is local-only state. Package ownership of the sudoers policy file and the direct dependencies invoked by the script are not yet classified.

### Drive Sync local sudo policy and privileged script contents
Latest live proof:
- `/etc/sudoers.d/arch-drive-sync` is not owned by any pacman package, so the sudo authorization file is local persistent system state;
- `/usr/local/libexec/arch-drive-sync` contains a small privileged Bash wrapper that:
  - enables strict shell mode;
  - opens `/run/lock/arch-drive-sync.lock`;
  - uses `flock -n 9` to prevent concurrent runs;
  - then replaces itself with:
    `/usr/bin/rclone copy /home/asyraf ArchBackupCrypt:home --config /root/.config/rclone/rclone.conf --links --create-empty-src-dirs --stats 30s --stats-one-line`.

Therefore the immediate Drive Sync dependency boundary is now explicit:

```text
user drive-sync.service
→ local exact sudo NOPASSWD rule
→ local root-owned arch-drive-sync wrapper
   ├─ flock lock at /run/lock/arch-drive-sync.lock
   └─ /usr/bin/rclone
      ├─ source: /home/asyraf
      ├─ destination remote: ArchBackupCrypt:home
      └─ config: /root/.config/rclone/rclone.conf
```

The rclone configuration may contain secrets and must not be printed or committed merely for Discovery.

### Closed Drive Sync dependency ownership boundary
Latest live proof:
- `flock` resolves to `/usr/bin/flock` and is owned by `util-linux 2.42.3-1`;
- `/usr/bin/rclone` is owned by `rclone 1.75.1-1`;
- `/root/.config/rclone/rclone.conf` exists as a regular file;
- the rclone config is owned by `root:root`;
- permissions are `0600`;
- config contents were intentionally not read because only metadata was required for ownership classification.

Therefore the Drive Sync implementation boundary is sufficiently mapped for current Discovery:

```text
Openbox lifecycle hook
→ ~/.local/bin/ds                         [local-only user script]
→ drive-sync.timer / drive-sync.service [local-only user units]
→ sudo -n                               [package executable]
→ /etc/sudoers.d/arch-drive-sync        [local system policy]
→ /usr/local/libexec/arch-drive-sync    [local root-owned script]
   ├─ /usr/bin/flock                     [util-linux package]
   └─ /usr/bin/rclone                    [rclone package]
      └─ /root/.config/rclone/rclone.conf [local root-only config, mode 0600]
```

Drive Sync remains an independent component. Its previously observed failed runtime state remains P2 and is not a Discovery blocker.

### Authentication-policy persistence boundary
Repository evidence was checked directly after the PAM/login and application-launch authentication paths had already been proven live.

Current proven local policy state:
- `/etc/pam.d/login` is package-owned by `util-linux 2.42.3-1` but differs from the exact package baseline by the already-proven local Howdy and GNOME Keyring PAM extension lines;
- `/etc/pam.d/browser-auth` is a local unowned PAM service used by `secure-launch`;
- `pam_howdy.so` itself is package-owned by foreign package `howdy-git`;
- GNOME Keyring PAM module is package-owned by `gnome-keyring`.

Direct repository search found:
- no tracked `pam_howdy.so` policy source in the historical `dotfiles` repository;
- no tracked `browser-auth` service definition there;
- no tracked `pam_gnome_keyring.so` policy source there;
- matching terms in `arch-blueprint` are evidence/documentation only.

Therefore the current authentication policy customization under `/etc/pam.d` is live local state rather than repository-backed configuration.

This is a recoverability fact, not authorization to move or rewrite PAM files during Discovery.

### Howdy package implementation layout
Latest live package-manifest proof for `howdy-git` shows:
- package-managed configuration path: `/etc/howdy/config.ini`;
- CLI entry points: `/usr/bin/howdy` and `/usr/bin/howdy-gtk`;
- core implementation under `/usr/lib/howdy/`;
- PAM module: `/usr/lib/security/pam_howdy.so`;
- package-provided systemd drop-in:
  `/usr/lib/systemd/system/polkit-agent-helper@.service.d/10-howdy.conf`;
- package-provided dlib model data under `/usr/share/dlib-data/`.

This proves implementation/config installation layout, but not whether the live `/etc/howdy/config.ini` differs from the packaged baseline, nor where Howdy stores enrolled user-specific face models/state.

Do not infer user biometric-model storage from package names or generic Howdy defaults until the installed path-resolution code is inspected.

### Howdy live configuration and enrolled-model path
Latest live proof:
- pacman backup metadata reports `/etc/howdy/config.ini [modified]`, proving the live Howdy configuration differs from the packaged baseline;
- installed package path-resolution code defines:
  - config directory: `/etc/howdy`;
  - config file: `/etc/howdy/config.ini`;
  - package DLib data: `/usr/share/dlib-data`;
  - enrolled user-model directory: `/etc/howdy/models`;
  - enrolled user model path: `/etc/howdy/models/<user>.dat`;
  - log path: `/var/log/howdy`;
  - snapshot directory under `/var/log/howdy/snapshots`.

Therefore Howdy state is split between:
- package-owned implementation/model data under `/usr`;
- a package-installed but locally modified machine configuration at `/etc/howdy/config.ini`;
- enrolled biometric state under `/etc/howdy/models/<user>.dat`.

Biometric model contents must not be printed or committed during Discovery.

### Howdy live-state metadata and ownership
Latest live metadata proof:
- `/etc/howdy/config.ini`
  - regular file;
  - `root:root`;
  - mode `0644`;
  - size 4014 bytes;
  - owned by `howdy-git r592.d3ab993-1`;
  - already proven modified from the package baseline;
- `/etc/howdy/models`
  - directory;
  - `root:root`;
  - mode `0755`;
  - not owned by any pacman package;
- `/etc/howdy/models/asyraf.dat`
  - regular file;
  - `root:root`;
  - mode `0644`;
  - size 2814 bytes;
  - not owned by any pacman package.

Therefore Howdy persistence is now classified as:
- package implementation under `/usr`;
- package-owned but locally modified machine configuration at `/etc/howdy/config.ini`;
- local unowned enrolled biometric state under `/etc/howdy/models/asyraf.dat`.

Because the enrolled model file is mode `0644` and its immediate directory is mode `0755`, a local-readability security question is now open. Do not infer effective readability until ancestor traversal and another local account's access are proven.

### Howdy biometric model local-readability finding
Latest live access-control proof:
- `namei -l /etc/howdy/models/asyraf.dat` shows all ancestor directories are traversable by other users:
  - `/` mode `0555`;
  - `/etc` mode `0755`;
  - `/etc/howdy` mode `0755`;
  - `/etc/howdy/models` mode `0755`;
- enrolled model `/etc/howdy/models/asyraf.dat` is `root:root` mode `0644`;
- an explicit access test as the local `guest` account returned `GUEST_CAN_READ=YES`.

Therefore another local account can effectively read the enrolled Howdy model file.

What is proven:
- confidentiality of the enrolled model file is not restricted to root/asyraf;
- guest cannot be inferred to have write access from this evidence;
- no authentication bypass, model tampering, or replay capability has been proven.

This is a real security/privacy finding and must not be dismissed as cosmetic permission drift.

### Howdy enrolled-model implementation references
Latest live code-reference proof:
- `/usr/lib/howdy/cli/add.py` references `paths_factory.user_model_path(user)` while creating/enrolling a model;
- `/usr/lib/howdy/compare.py` loads that path with `json.load(...)` for authentication comparison;
- `/usr/lib/howdy/cli/test.py` also loads it with `json.load(...)`;
- list/remove/clear commands operate on the same per-user path.

Therefore the enrolled `.dat` file is JSON-backed application state used directly by Howdy's comparison/authentication path.

Its exact serialized fields and whether they contain biometric embeddings/templates are not yet proven. Do not inspect the enrolled file itself; inspect only package-owned implementation code.

### Howdy enrolled-model JSON semantics, partial
Latest live package-code proof:
- `cli/add.py` constructs each enrolled model record as:
  - `time`;
  - `label`;
  - `id`;
  - `data` initialized as an empty list;
- `compare.py` loads the per-user JSON file and, for every model, executes:
  `encodings += model["data"]`;
- therefore the `data` field from the enrolled JSON file is directly consumed as the known-encoding set for face comparison/authentication.

This proves that the guest-readable file contains authentication-relevant model data, but the exact values serialized into `data` are not yet proven from the captured code slice because the enrollment code that populates and writes `insert_model["data"]` was not included.

### Graphical session startup
Operator-controlled startup is proven:

```text
login TTY1
→ operator manually runs startx
→ /usr/bin/startx
→ xinit
→ ~/.xinitrc
→ ~/projects/arch/dotfiles/openbox/xinitrc
→ ~/.local/bin/openbox-session-start
→ /usr/bin/openbox-session
→ Openbox
```

There is no hidden automatic `startx` trigger in the proven path.

### Drive Sync
- `~/.local/bin/openbox-session-start` calls `ds on` before Openbox and `ds off` when the session exits.
- `ds` controls:
  - `drive-sync.timer`
  - `drive-sync.service`
- Operator decision: Drive Sync is an independent component.
- Openbox/startx may use its on/off switch as a lifecycle policy hook.
- Openbox does not own Drive Sync.
- Last observed state:
  - timer disabled;
  - timer inactive;
  - service failed.
- This is currently P2 because it does not block the active Discovery workflow or Openbox session.

### Live user-config ownership already proven
- `~/.xinitrc` → symlink to `~/projects/arch/dotfiles/openbox/xinitrc`.
- `~/.config/nvim` → symlink to `~/projects/arch/dotfiles/nvim`.
- `~/.config/openbox/rc.xml` → regular live file.
- `~/.config/openbox/autostart` → regular live file.
- `~/.config/openbox/environment` → regular live file.
- `~/.config/alacritty/alacritty.toml` → regular live file.
- `~/.bashrc`, `~/.bash_profile`, `~/.gitconfig` are regular live files and differ from their historical dotfiles equivalents.
- `dot` command was not present in PATH during live proof.

### Bash login/startup boundary
- The configured login shell for operator `asyraf` is `/bin/bash`.
- Therefore live `~/.bash_profile` and the `~/.bashrc` it sources are part of the proven local TTY login path before the operator manually runs `startx`.
- Live `~/.bash_profile` differs from historical `dotfiles/shell/bash_profile` by adding a local-TTY Wi-Fi hook:
  - when `tty` matches `/dev/tty*`, it runs `nmcli radio wifi on`;
  - failure is intentionally ignored with `|| true`.
- Live `~/.bashrc` no longer loads the historical modular dotfiles Bash framework.
- Its directly observed live responsibilities are:
  - interactive-shell guard;
  - `ls` and `grep` aliases;
  - prompt;
  - prepend `~/bin` and `~/.local/bin` to `PATH`;
  - initialize `zoxide`;
  - initialize `fzf`;
  - set `SSH_AUTH_SOCK=$XDG_RUNTIME_DIR/ssh-agent.socket`;
  - initialize NVM from `~/.nvm`.

These are behavioral facts from the live-vs-historical diff. They do not imply that the historical modular Bash layout should be restored.

### Direct Bash dependency ownership
Latest live proof:
- `nmcli` is `/usr/bin/nmcli`, owned by `networkmanager 1.58.1-1`.
- `NetworkManager.service` is loaded, active, enabled, and its fragment is `/usr/lib/systemd/system/NetworkManager.service`.
- Wi-Fi radio reported `enabled`.
- `zoxide` is `/usr/bin/zoxide`, owned by `zoxide 0.10.0-1`.
- `fzf` is `/usr/bin/fzf`, owned by `fzf 0.74.4-1`.
- `SSH_AUTH_SOCK` resolves to `/run/user/1000/ssh-agent.socket`, and that socket exists.
- `ssh-agent.socket` is enabled and active; `ssh-agent.service` is active/running.
- Other SSH-capable agents/sockets are also present (`gcr-ssh-agent`, `gpg-agent-ssh.socket`), but the live Bash environment explicitly points `SSH_AUTH_SOCK` at `ssh-agent.socket`; therefore they are not assumed to own the current shell's SSH path.
- `~/.nvm` is a real user-owned directory and Git checkout with remote `https://github.com/nvm-sh/nvm.git`.
- `~/.nvm/nvm.sh` and `~/.nvm/bash_completion` are present.
- Observed NVM checkout commit: `f0b0c6b`.

### Closed Bash dependency boundary
Latest live proof closes the remaining direct Bash dependency gaps:
- `/usr/bin/ssh-agent` is owned by `openssh 10.5p1-1`.
- `/usr/lib/systemd/user/ssh-agent.socket` is owned by the same `openssh` package and is enabled/active.
- `/usr/lib/systemd/user/ssh-agent.service` is owned by the same `openssh` package and is active; its unit-file state is `indirect`.
- NVM reports version `0.40.7`; the checkout HEAD is tagged `v0.40.7`.
- NVM current/default Node is `v24.20.0`.
- live `node`, `npm`, and `npx` resolve inside `~/.nvm/versions/node/v24.20.0/` and are not owned by pacman packages.

Therefore the Bash startup dependency boundary is sufficiently mapped for Discovery:
- Wi-Fi hook → NetworkManager package/service;
- zoxide/fzf → pacman packages;
- SSH agent → OpenSSH package + user units;
- Node toolchain → user-local NVM installation.

### Git and Alacritty live-vs-historical comparison
Latest live proof:
- live `~/.gitconfig` is a regular file and differs behaviorally from historical `dotfiles/git/gitconfig`;
- Git identity name changed from historical `Asyraf2003` to live `Asyraf`; email is unchanged;
- the historical `[include] path = ~/.config/git/local.gitconfig` is absent from the live file;
- live GitHub and gist credentials delegate directly to `!/usr/bin/gh auth git-credential`;
- historical repository documentation says `~/.config/git/local.gitconfig` was intended as local-only state containing GitHub CLI credential-helper and `safe.directory` configuration; this is historical evidence only.

Alacritty:
- live `~/.config/alacritty` is a real directory, not a symlink;
- live `alacritty.toml` is a regular user-owned file;
- historical config explicitly defined Shift+Return and JetBrainsMono font families;
- live config contains only `[font] size = 6.0` and `[colors.primary] background = "#000000"`;
- no include/import/delegation is visible in the live Alacritty config.

Therefore Alacritty ownership is self-contained sufficiently for current Discovery and requires no deeper dependency probe.

### Closed Git user-config boundary
Latest live proof:
- `/usr/bin/gh` is owned by `github-cli 2.101.0-1`;
- effective global Git identity and GitHub/gist credential-helper entries all originate from live `~/.gitconfig`;
- GitHub/gist credentials delegate to `!/usr/bin/gh auth git-credential`;
- no effective `include.path` or `safe.directory` entry appeared in the targeted global proof;
- `~/.config/git/local.gitconfig` is absent.

Therefore Git ownership is self-contained sufficiently for current Discovery:
- live `~/.gitconfig` owns global identity/helper configuration;
- GitHub credential-helper execution delegates to the package-owned GitHub CLI;
- the historical local include no longer participates in current live global Git configuration.

### Preserved active xinitrc state
Operator decision: PRESERVE.

Execution proof:
- local `openbox/xinitrc` was committed as `7e91893 openbox: preserve session-start wrapper`;
- push to `origin/main` succeeded;
- local and remote branch pointers matched after push;
- `openbox/xinitrc` became local-clean;
- unrelated local drift remained uncommitted:
  - `nvim/lazy-lock.json`;
  - `openbox/rc.xml`.

Remote verification:
- `Asyraf2003/dotfiles/main:openbox/xinitrc` now contains:
  `exec "$HOME/.local/bin/openbox-session-start"`.

Therefore the live graphical-session startup behavior is now preserved in the remote dotfiles repository without absorbing unrelated local drift.

### Active dotfiles working-tree drift
Latest local working-tree proof for the two paths directly live-owned through symlinks:

- `openbox/xinitrc`:
  - mode changed from `100644` to `100755`;
  - historical repository behavior: `exec openbox-session`;
  - current local/live behavior: `exec "$HOME/.local/bin/openbox-session-start"`;
  - because live `~/.xinitrc` symlinks to this working-tree file, this drift is behavior-bearing and directly part of the proven TTY → `startx` → Openbox path;
  - it is not incidental hygiene drift.

- `nvim/lazy-lock.json`:
  - this is the only changed path under `nvim`;
  - the observed change is confined to the plugin lock/version state;
  - no behavior-bearing Neovim config file is currently proven modified.

No additional `git status` probe is needed for these already-proven facts.

### Openbox live-vs-historical comparison
- `environment` is identical to the historical dotfiles version.
- `rc.xml` differs behaviorally:
  - Brave, Chromium, Steam, Telegram, and WhatsApp are delegated to `~/.local/bin/secure-launch` instead of being launched directly.
  - ChatGPT has a live keybinding that also delegates to `secure-launch`.
- `autostart` differs behaviorally:
  - live autostart runs `dbus-update-activation-environment --systemd --all`;
  - live autostart runs `thunar --daemon`;
  - live autostart sets wallpaper through `feh`;
  - historical explicit startup of PipeWire/WirePlumber/PipeWire Pulse and GTK portal is absent from live autostart.

This does not make historical dotfiles canonical.
It establishes the current behavioral drift only.

### Application-launch authentication boundary
Live `~/.local/bin/secure-launch` is a custom executable used by Openbox keybindings.

Its proven behavior:
- select an allowlisted application command;
- try `pamtester browser-auth "$USER" authenticate`;
- if that fails, collect the user password through `rofi`;
- authenticate the password through `pamtester system-auth`;
- execute the selected application only after successful authentication.

The custom PAM service `/etc/pam.d/browser-auth`:
- is not owned by any pacman package;
- uses `pam_howdy.so` as `sufficient`;
- falls through to `system-auth`.

`/usr/lib/security/pam_howdy.so` is owned by `howdy-git r592.d3ab993-1`.

No `secure-launch`, `browser-auth`, or `pam_howdy.so` reference was found in the checked `arch-blueprint` or historical `dotfiles` repositories.

Openbox therefore owns the keybinding/delegation point, not the face-recognition implementation.

### Session services displaced from historical Openbox autostart
At the latest live proof:
- `pipewire.service` active; triggered by `pipewire.socket`;
- `pipewire-pulse.service` active; triggered by `pipewire-pulse.socket`;
- `wireplumber.service` active and enabled;
- `xdg-desktop-portal.service` active;
- `xdg-desktop-portal-gtk.service` active.

The systemd user environment contained:
- `DBUS_SESSION_BUS_ADDRESS`;
- `DISPLAY=:0`;
- `XAUTHORITY=/home/asyraf/.Xauthority`.

`XDG_CURRENT_DESKTOP` was not present in that proof.

No current symptom makes the missing variable a blocker, so it is not an active investigation target.

### Closed Openbox live-config persistence boundary
Latest live proof for behavior-bearing Openbox configuration:

- `~/.config/openbox/rc.xml`
  - live blob: `919c3f55b78958ef758ec4c56d2016f50b0cdee2`;
  - live path is not inside a Git working tree;
  - historical `dotfiles/openbox/rc.xml` worktree blob: `cc4c35706fdc9a7a168a015823eae6707b6e9881`;
  - that repository path is currently modified/uncommitted;
  - the exact live blob is not present anywhere in reachable `dotfiles` repository history.

- `~/.config/openbox/autostart`
  - live blob: `8179c88e2656a2e983497a0e449ddfbed958fdd7`;
  - live path is not inside a Git working tree;
  - historical `dotfiles/openbox/autostart` worktree blob: `333c97e83d5197eccd29e35c99c2bd54fb109b8d`;
  - that repository path is clean;
  - the exact live blob is not present anywhere in reachable `dotfiles` repository history.

Therefore the current behavior-bearing live Openbox `rc.xml` and `autostart` are local-only source state and are not exactly recoverable from current reachable `dotfiles` history.

For `rc.xml`, three distinct states currently exist:
1. live `~/.config/openbox/rc.xml`;
2. uncommitted `dotfiles/openbox/rc.xml` worktree content;
3. committed repository history.

This is a recoverability/source-of-truth fact only. Do not normalize, copy, reset, or commit during Discovery without an explicit operator decision.

### Closed Bash startup persistence boundary
Latest live proof for the behavior-bearing Bash startup files:

- `~/.bash_profile`
  - live blob: `03fc512e010117bbb41b4ed1780e11d49a5ef227`;
  - historical `dotfiles/shell/bash_profile` worktree blob: `fbca55073796ad27bc83a9270702f6e638ac04d2`;
  - repository path is clean;
  - exact live blob is not present anywhere in reachable `dotfiles` history.

- `~/.bashrc`
  - live blob: `3c39ca00a1a7cd55c71fd76a47fe4a4139f522f5`;
  - historical `dotfiles/shell/bashrc` worktree blob: `ae852df537df18cdac045657bbca458d22d778b7`;
  - repository path is clean;
  - exact live blob is not present anywhere in reachable `dotfiles` history.

- `$HOME` is not itself a Git working tree.

Therefore current TTY/login-shell behavior carried by `~/.bash_profile` and `~/.bashrc` is local-only state and is not exactly recoverable from current reachable `dotfiles` history.

This does not authorize copying, normalizing, or committing those files during Discovery.

### Closed Git configuration persistence boundary
Latest live proof for `~/.gitconfig`:
- live blob: `964cac479b0b6b547368ad57ab16b52487c7fb97`;
- historical `dotfiles/git/gitconfig` worktree blob: `21c269c8e3db929f88ef56888d76282295433676`;
- repository path is clean;
- exact live blob is not present anywhere in reachable `dotfiles` history.

Therefore the current Git identity and GitHub/gist credential-helper configuration carried by live `~/.gitconfig` is local-only state and is not exactly recoverable from current reachable `dotfiles` history.

Previously proven Git semantics and package ownership remain valid and must not be re-probed without a staleness or causal reason.

### Closed Alacritty configuration persistence boundary
Latest live proof for `~/.config/alacritty/alacritty.toml`:
- live blob: `03c56f8816f8981a7d5b8f4673d1de8a198c31a8`;
- historical `dotfiles/alacritty/alacritty.toml` worktree blob: `2bf5eee888e59e4d25926c12de14756bee2b69fc`;
- repository path is clean;
- live config directory is not inside a Git working tree;
- exact live blob is not present anywhere in reachable `dotfiles` history.

Therefore current Alacritty configuration is local-only state and is not exactly recoverable from current reachable `dotfiles` history.

Previously proven Alacritty semantics remain closed and must not be re-probed without a valid reason.

### Closed Wi-Fi boot-policy recoverability boundary
Latest live proof:
- `/etc/systemd/system/wifi-off-at-boot.service` live blob is `53ee507fc4a43ad4fb85a00959fd0328fddbc499`;
- direct repository search found no tracked source for this unit in `Asyraf2003/dotfiles`;
- the exact live blob is not present anywhere in reachable `dotfiles` history.

Therefore the current boot-time Wi-Fi-off policy is local-only system state and is not exactly recoverable from the known dotfiles repository.

Its behavior and lifecycle relationship were already proven earlier and remain closed.

### UKI build/signing provenance, partial
Latest live proof:
- installed versions:
  - `linux 7.2.6.arch2-1`;
  - `mkinitcpio 42-1`;
  - `systemd 261.3-1`;
- live mkinitcpio presets:
  - `/etc/mkinitcpio.d/linux.preset`;
  - `/etc/mkinitcpio.d/linux-lts.preset`;
- `linux.preset` declares:
  - `ALL_kver="/boot/vmlinuz-linux"`;
  - `PRESETS=('default')`;
  - `default_uki="/boot/EFI/Linux/arch-linux.efi"`;
- `linux-lts.preset` declares:
  - `ALL_kver="/boot/vmlinuz-linux-lts"`;
  - `PRESETS=('default')`;
  - `default_uki="/boot/EFI/Linux/arch-linux-lts.efi"`;
- relevant live ALPM hooks include:
  - `/usr/share/libalpm/hooks/90-mkinitcpio-install.hook` with action `/usr/share/libalpm/scripts/mkinitcpio install`;
  - `/usr/share/libalpm/hooks/60-mkinitcpio-remove.hook` with action `/usr/share/libalpm/scripts/mkinitcpio remove`;
  - `/usr/share/libalpm/hooks/zz-sbctl.hook` with action `/usr/bin/sbctl sign-all -g`;
- the current `/boot/EFI/Linux/arch-linux.efi` is not owned by any pacman package, consistent with a generated boot artifact rather than a package payload.

This proves that the current kernel preset explicitly targets the live UKI path and that a Secure Boot signing hook exists. It does not yet prove the exact ALPM trigger relationship/order between UKI generation and signing.

### Closed UKI package-transaction pipeline ordering
Latest live hook proof plus official pacman ALPM-hook semantics establish:
- `90-mkinitcpio-install.hook`
  - owned by `mkinitcpio 42-1`;
  - triggers on relevant initcpio/firmware/systemd/cryptsetup/module paths and on kernel `usr/lib/modules/*/vmlinuz` install/upgrade;
  - also triggers on `mkinitcpio` / `mkinitcpio-git` package install/upgrade;
  - action is `PostTransaction`;
  - executes `/usr/share/libalpm/scripts/mkinitcpio install`.
- `zz-sbctl.hook`
  - owned by `sbctl 0.18-2`;
  - triggers on relevant EFI/boot/kernel paths including `usr/lib/modules/*/vmlinuz`;
  - action is `PostTransaction`;
  - executes `/usr/bin/sbctl sign-all -g`.
- official `alpm-hooks(5)` states hooks run in alphabetical filename order (ignoring the `.hook` suffix).

Therefore, for a package transaction that matches both hooks, the current live pipeline ordering is:

```text
package transaction completes
→ 90-mkinitcpio-install.hook
→ mkinitcpio install
→ linux.preset targets /boot/EFI/Linux/arch-linux.efi
→ zz-sbctl.hook
→ sbctl sign-all -g
```

This proves generation and signing are separate PostTransaction stages, with mkinitcpio generation ordered before sbctl signing.

### UKI signing pipeline semantics
Official current pacman and sbctl documentation was used only for upstream behavior semantics:
- pacman ALPM hooks execute in alphabetical filename order;
- `sbctl sign-all` signs all EFI binaries enrolled in sbctl's file database;
- `sbctl sign-all -g` additionally generates registered bundles before signing;
- `sbctl verify [FILE...]` checks whether selected EFI binaries are signed with the configured Signature Database Key.

Combined with live hook evidence, package transactions that trigger both hooks execute mkinitcpio generation before sbctl signing.

Current artifact-specific registration/signature state for `/boot/EFI/Linux/arch-linux.efi` remains to be proven live.

### Closed current UKI signing state
Latest live proof:
- `/usr/bin/sbctl` is owned by `sbctl 0.18-2`;
- `sbctl status` reports:
  - sbctl installed;
  - Setup Mode disabled;
  - Secure Boot enabled;
  - vendor keys: Microsoft;
- `/boot/EFI/Linux/arch-linux.efi` appears in sbctl's enrolled-file inventory;
- `sbctl verify /boot/EFI/Linux/arch-linux.efi` reports the current UKI is signed.

Therefore the live default Arch UKI is generated through the mkinitcpio preset pipeline, then covered by the separate sbctl PostTransaction signing stage, and the current artifact is recognized as signed under the active sbctl/Secure Boot state.

This closes current UKI build/signing provenance sufficiently for Discovery.

### sbctl state path discovery
Latest live path discovery found:
- package/support assets under `/usr/share/*` and pacman metadata under `/var/lib/pacman/local/sbctl-0.18-2/`;
- persistent sbctl state directory at `/var/lib/sbctl/`.

This identifies the live Secure Boot signing-state boundary. No key contents were read, hashed, copied, or exported.

### Closed sbctl local-state ownership/access boundary
Latest live metadata proof for `/var/lib/sbctl/`:
- `/var/lib/sbctl` itself is unowned by pacman and `root:root` mode `0755`;
- `GUID`, `bundles.json`, and `files.json` are unowned local files;
- `keys/PK`, `keys/KEK`, and `keys/db` are unowned local directories;
- private signing-key files:
  - `PK/PK.key`;
  - `KEK/KEK.key`;
  - `db/db.key`;
  are each `root:root` mode `0400`;
- corresponding PEM files are also `root:root` mode `0400`;
- none of these sbctl state/key paths is owned by a pacman package.

Therefore current Secure Boot signing capability depends on generated local sbctl state under `/var/lib/sbctl`, including root-readable-only private key material.

No key contents were read, hashed, copied, or exported.

The permissions observed do not indicate a local confidentiality exposure analogous to the Howdy model finding.

### Closed sbctl known-recovery coverage boundary
Repository evidence and previously mapped backup behavior establish:
- no tracked `/var/lib/sbctl` recovery definition exists in the known `arch-blueprint` or `dotfiles` repositories;
- historical `dotfiles/README.next.md` explicitly treats Secure Boot and private keys as outside dotfiles management;
- the already-proven Drive Sync implementation copies only `/home/asyraf`, so it does not cover `/var/lib/sbctl`.

Therefore the currently proven system has no known repository-backed or Drive-Sync-backed recovery path for sbctl signing state.

This is not proof that no external/off-machine backup exists anywhere; such a backup has not been proven either.

Classification:
- current signing keys are a local recoverability dependency;
- no active operational failure is present;
- record as P2 recoverability risk/dependency, deferred during Discovery.

### Closed LUKS keyslot/recovery topology boundary
Latest live proof from `systemd-cryptenroll /dev/nvme0n1p2`:
- slot `0`: `password`;
- slot `2`: `tpm2`.

Therefore the encrypted root container is not structurally dependent on TPM2 alone: an independent password-type LUKS2 keyslot exists alongside the TPM2 enrollment.

This proves the presence of a non-TPM recovery path at the keyslot topology level. It does not prove that the operator has recently tested or remembers the password credential, and no credential was entered or exposed during Discovery.

### UEFI removable fallback path exists
Latest live ESP proof:
- `/boot/EFI/BOOT/BOOTX64.EFI` exists.

Therefore the ESP contains the standard x86_64 UEFI removable-media fallback pathname.

This alone does not yet prove what binary it is, whether it is the same UKI as `/boot/EFI/Linux/arch-linux.efi`, whether it is package-owned/generated, or whether it is currently signed.

### UEFI fallback artifact identity, partial
Latest live proof for `/boot/EFI/BOOT/BOOTX64.EFI`:
- it exists at the standard x86_64 UEFI fallback path;
- it is not byte-identical to `/boot/EFI/Linux/arch-linux.efi`;
- file type is a PE32+ x86-64 EFI application;
- no pacman package owns the live fallback file;
- it is registered in sbctl's enrolled-file inventory;
- `sbctl verify` reports it is signed.

Therefore the fallback path is a distinct signed EFI artifact, not merely a duplicate of the default Arch UKI.

Its producer/identity remains unproven.

### UEFI fallback producer repository search
Direct search across the known `arch-blueprint` and `dotfiles` repositories found no tracked source or creation rule for:
- `BOOTX64.EFI`;
- `EFI/BOOT` fallback artifact creation/copying.

Any hits in `arch-blueprint` are current evidence text, not a producer definition.

Therefore repository evidence cannot identify the live fallback binary's producer; identification must come from the live binary and installed package-provided EFI candidates.

### UEFI fallback identified as systemd-boot with version drift
Latest live binary evidence:
- `/boot/EFI/BOOT/BOOTX64.EFI` embeds:
  - `LoaderInfo: systemd-boot 261.2-1-arch`;
  - `ID=systemd-boot`;
- installed package-provided x86_64 candidate:
  - `/usr/lib/systemd/boot/efi/systemd-bootx64.efi`;
  - owned by `systemd 261.3-1`;
  - same EFI application architecture/class.

Therefore the fallback artifact is identified as systemd-boot, but its embedded version (`261.2-1-arch`) is older than the currently installed systemd package source (`261.3-1`).

This is version drift, not proof of failure. The fallback binary remains previously proven sbctl-registered and signed.

### Workflow correction: UEFI fallback boundary was already sufficient
Operator workflow challenge triggered a canonical review.

Relevant doctrine:
- collect only minimum evidence needed to close a GAP;
- a check must have decision value;
- stop advancing when a boundary is closed;
- P2/P3 findings do not interrupt Discovery.

For the active UEFI/NVRAM recoverability boundary, sufficient live evidence had already been obtained before the latest paired-copy probe:
- standard fallback path `/boot/EFI/BOOT/BOOTX64.EFI` exists;
- it is a valid x86-64 EFI application;
- it is registered in sbctl and signed;
- embedded identity proves it is systemd-boot.

That is sufficient to establish that the ESP contains a signed standard fallback loader path independent of the existing NVRAM entry.

The later probe of `/boot/EFI/systemd/systemd-bootx64.efi` was optional context but no longer required by that decision boundary. Continuing deeper into copy provenance/version reconciliation would be premature branch expansion / overengineering during Discovery.

Latest optional evidence, retained without widening scope:
- `/boot/EFI/systemd/systemd-bootx64.efi` exists;
- it embeds systemd-boot `261.2-1-arch`;
- it is sbctl-registered and signed;
- it is not byte-identical to `/boot/EFI/BOOT/BOOTX64.EFI`;
- installed package `systemd 261.3-1` provides a newer source binary.

The 261.2 vs 261.3 mismatch is a non-blocking drift observation only; no failure is proven. Record/defer as P2 rather than opening another investigation.

## CONFLICT

Historical dotfiles documentation states several symlinks/config ownership relationships that are not true on the current live machine.

Therefore historical migration documents are reference evidence only unless revalidated live.

Historical `arch-blueprint` references also mention files that are absent from current `main`; this is P2 and not a Discovery blocker.

## GAP

Closed sufficiently for current Discovery:
- TTY1 login ownership;
- TTY1 persistent activation ownership;
- direct systemd target chain from `graphical.target` to `getty.target`;
- default-target ownership.

Closed sufficiently for current Discovery:
- PID 1 identity;
- PID 1 executable path;
- PID 1 package ownership.

No specific active GAP remains at this checkpoint.

## UNKNOWN-GAP

### Active graphical hardware → X session ownership boundary
Broader Discovery resumed after the UEFI/NVRAM fallback boundary closed.

Repository-only evidence was insufficient to prove the current live graphical ownership path. Historical repository evidence shows that `xorg-xinit` and `xf86-video-amdgpu` were explicitly installed at an earlier snapshot and that `/etc/X11` existed, but historical package/config inventories do not prove current live use.

Latest live proof selects the current branch:
- active X server process is `/usr/lib/Xorg -nolisten tcp :0 vt1 -keeptty ...`, running as `asyraf` on `tty1`;
- active display controller is AMD/ATI Krackan2 `[1002:1902]`;
- kernel driver in use is `amdgpu`;
- the running X session exposes exactly one RandR provider, named `modesetting`, with Source/Sink Output and Offload capabilities.

Therefore the live graphical stack is currently proven at this granularity as:

```text
AMD Krackan2 GPU
→ kernel amdgpu driver
→ active /usr/lib/Xorg server
→ RandR provider: modesetting
→ existing Openbox session
```

The historical presence of `xf86-video-amdgpu` does not prove it is the active Xorg DDX in this session; current provider evidence instead selects the `modesetting` branch.

Latest follow-up live proof:
- `/usr/lib/Xorg` is owned by `xorg-server 21.1.24-1`;
- the targeted local Xorg search returned `/etc/X11/xorg.conf.d/30-touchpad.conf` with `Driver "libinput"`;
- that match concerns the input-device boundary, not the GPU/display Device section;
- the same command also printed `NO_LOCAL_DEVICE_DRIVER_DIRECTIVE`, but this fallback is not valid negative evidence because `rg` had already emitted a real match and may have returned non-zero due to one searched path being absent.

Therefore Xorg server package ownership is closed, while GPU-driver selection remains the only active discriminator.

Latest local-config discriminator:
- the only existing `.conf` file under `/etc/X11` is `/etc/X11/xorg.conf.d/30-touchpad.conf`;
- targeted search found no GPU/display `Device` section, no `Driver "amdgpu"`, no `Driver "modesetting"`, and no `BusID` directive;
- therefore no local Xorg GPU/display driver-selection policy is present in the currently visible `/etc/X11` configuration set.

This closes the local-policy branch.

Latest active-session Xorg log proof closes the remaining runtime discriminator:
- the active Xorg log is `/home/asyraf/.local/share/xorg/Xorg.0.log`;
- Xorg reports `Matched modesetting as autoconfigured driver 1`;
- Xorg loads `/usr/lib/xorg/modules/drivers/modesetting_drv.so`;
- the active screen is `modeset(0)` using `/dev/dri/card1`;
- glamor acceleration initializes successfully on `AMD Radeon 840M Graphics`;
- DRI2 reports `radeonsi` as the DRI and VDPAU driver;
- no local GPU/display driver-selection directive exists under the currently visible `/etc/X11` configuration set.

Therefore the graphical hardware → X session ownership boundary is CLOSED sufficiently for current Discovery:

```text
AMD GPU
→ kernel amdgpu
→ package-owned xorg-server `/usr/lib/Xorg`
→ Xorg autoconfiguration
→ package-provided modesetting DDX
→ DRM device `/dev/dri/card1`
→ glamor/radeonsi acceleration
→ Openbox session
```

The historical presence of `xf86-video-amdgpu` is not evidence that its DDX is active in the current session.

Xorg's current log also reports DRM on kernel `6.18.52-1-lts`, whereas an earlier canonical checkpoint observed kernel `7.2.6-arch2-1`. Treat this as a potentially stale earlier kernel observation, not as an active blocker; do not investigate kernel selection unless a later decision makes it causal.

Do not inventory unrelated X11 configuration, Mesa/Vulkan, firmware, input devices, or monitor state.

### Active audio hardware → kernel/ALSA → PipeWire boundary
Broader Discovery resumed after the graphical hardware → X session boundary closed.

Repository evidence currently proves only the higher-level user-audio service baseline: PipeWire/PipeWire-Pulse are active/socket-activated and WirePlumber is active/enabled/package-owned. Historical `docs/20-audio.md` also records PipeWire/WirePlumber and `sof-firmware`, but it does not prove the current live hardware, kernel audio driver, ALSA card topology, or PipeWire device/node mapping.

Direct repository search found no current persisted evidence for `snd_*` driver ownership, SOF runtime topology, CS35L41 participation, or `wpctl` device/node state.

This boundary is selected next because audio is a hardware-specific daily-use path with high ownership and recoverability value, while its current lower layers remain unmapped. Do not treat historical package presence as live ownership proof and do not debug audio defects or clean packages during this Discovery boundary.

The first live topology probe has now selected the active branch:
- PCI audio controller `63:00.1` is AMD Radeon High Definition Audio `[1002:1640]`, using kernel driver/module `snd_hda_intel`;
- PCI audio controller `63:00.6` is AMD Ryzen HD Audio `[1022:15e3]`, using kernel driver/module `snd_hda_intel`;
- ALSA exposes exactly two cards, both `HDA-Intel`, backed by `snd_hda_intel`;
- PipeWire/WirePlumber exposes both controllers as ALSA devices;
- the active/default audio sink is `Ryzen HD Audio Controller Analog Stereo`;
- the active/default audio source is `Ryzen HD Audio Controller Analog Stereo`;
- the Radeon controller is visible as an ALSA device but has no sink/source in the captured topology.

Therefore the current desktop analog-audio path is selected as the Ryzen HD Audio branch. The `pcilib` label permission warning did not prevent controller/driver identification and is not an audio blocker.

Latest module-ownership proof closes the remaining audio discriminator:
- running kernel: `6.18.52-1-lts`;
- `snd_hda_intel` resolves to `/usr/lib/modules/6.18.52-1-lts/kernel/sound/hda/controllers/snd-hda-intel.ko.zst`;
- that exact module file is owned by `linux-lts 6.18.52-1`.

Therefore the audio hardware → kernel/ALSA → PipeWire/WirePlumber ownership boundary is CLOSED sufficiently for current Discovery:

```text
AMD Radeon HDA + AMD Ryzen HD Audio
→ linux-lts `snd_hda_intel`
→ ALSA HDA-Intel cards
→ PipeWire ALSA devices
→ WirePlumber policy/session layer
→ active Ryzen Analog Stereo sink/source
```

No codec/SOF/CS35L41/UCM/policy deep-dive is justified without a later causal symptom.

The prior canonical `7.2.6-arch2-1` kernel observation is now stale for current-runtime questions; current live kernel ownership is `linux-lts 6.18.52-1`. This supersedes the older kernel fact only where current runtime identity matters.

### Active Wi-Fi hardware → kernel → NetworkManager boundary
Broader Discovery resumed after the audio ownership boundary closed.

Repository evidence already proves NetworkManager ownership and the local Wi-Fi boot/login policy, but direct repository search found no persisted live proof for the wireless hardware identity, current kernel Wi-Fi driver/module, or the mapping of that device into NetworkManager.

This boundary is selected next because Wi-Fi is a daily-use hardware-specific path with high causal and recoverability value, while the higher-level NetworkManager policy is already mapped and should not be re-probed.

The first live topology probe has selected the active Wi-Fi branch:
- PCI controller `62:00.0` is MediaTek MT7922 802.11ax `[14c3:0616]`;
- the bound kernel driver/module is `mt7921e`;
- the wireless interface is `wlp98s0` and its sysfs device resolves to PCI `62:00.0`;
- the interface driver and module both resolve to `mt7921e`;
- NetworkManager sees `wlp98s0` as Wi-Fi and currently connected via connection `Wifi jauh`;
- NetworkManager also exposes `p2p-dev-wlp98s0` as a disconnected Wi-Fi P2P device;
- the `pcilib` label permission warning did not prevent controller/driver identification and is not a blocker.

Therefore the active Wi-Fi path is proven at this granularity as:

```text
MediaTek MT7922 PCIe
→ mt7921e kernel driver/module
→ wlp98s0
→ NetworkManager
→ active connection `Wifi jauh`
```

Latest module-ownership proof closes the remaining Wi-Fi discriminator:
- `mt7921e` resolves to `/usr/lib/modules/6.18.52-1-lts/kernel/drivers/net/wireless/mediatek/mt76/mt7921/mt7921e.ko.zst`;
- that exact module file is owned by `linux-lts 6.18.52-1`.

Therefore the Wi-Fi hardware → kernel → NetworkManager ownership boundary is CLOSED sufficiently for current Discovery:

```text
MediaTek MT7922 PCIe
→ linux-lts `mt7921e`
→ wlp98s0
→ package-owned NetworkManager
→ active connection `Wifi jauh`
```

No firmware/regulatory/powersave/DNS/roaming/throughput deep-dive is justified without a later causal symptom.

### Active camera hardware → kernel/V4L2 → Howdy boundary
Broader Discovery resumed after the Wi-Fi ownership boundary closed.

Repository evidence already closes Howdy's PAM/package/model semantics, but direct repository search found no persisted live evidence for `/dev/video*`, `uvcvideo`, infrared-camera identity, or the camera device path selected by Howdy.

The earlier PipeWire topology probe incidentally showed multiple `USB2.0 FHD UVC WebCam` V4L2/libcamera devices. That proves camera objects are visible to the multimedia stack, but it does not establish which physical/video node and kernel driver participate in Howdy authentication.

This boundary is selected next because it is a hardware-specific dependency of an existing GREEN authentication path and therefore has higher causal value than inactive Bluetooth or generic peripheral inventory.

Latest live topology proof selects the camera branch used by authentication:
- `/dev/video0` and `/dev/video1` are named `USB2.0 FHD UVC WebCam: USB2.0 F`, both on USB interface `1-1:1.0`, driver/module `uvcvideo`;
- `/dev/video2` and `/dev/video3` are named `USB2.0 FHD UVC WebCam: USB2.0 I`, both on USB interface `1-1:1.2`, driver/module `uvcvideo`;
- live Howdy configuration `/etc/howdy/config.ini` sets `device_path = /dev/video2`;
- therefore the Howdy authentication camera path selects `/dev/video2`, which maps to USB interface `1-1:1.2` and kernel module `uvcvideo`.

The `F`/`I` suffixes are recorded only as device-reported names; do not infer their physical function beyond what the live mapping proves unless later evidence requires it.

Latest module-ownership proof closes the remaining camera discriminator:
- `uvcvideo` resolves to `/usr/lib/modules/6.18.52-1-lts/kernel/drivers/media/usb/uvc/uvcvideo.ko.zst`;
- that exact module file is owned by `linux-lts 6.18.52-1`.

Therefore the camera hardware → kernel/V4L2 → Howdy authentication boundary is CLOSED sufficiently for current Discovery:

```text
USB UVC camera interface 1-1:1.2
→ linux-lts `uvcvideo`
→ /dev/video2
→ Howdy `device_path`
→ already-proven PAM authentication path
```

No exposure/IR/frame-quality/libcamera/Howdy-tuning deep-dive is justified without a later causal symptom.

### Active internal touchpad → kernel input → libinput → Xorg boundary
Broader Discovery resumed after the camera authentication boundary closed.

Repository evidence proves that the only live Xorg configuration file under `/etc/X11` is `/etc/X11/xorg.conf.d/30-touchpad.conf` and that it declares `Driver "libinput"`. However, the canonical repository does not yet persist the current touchpad hardware identity, event-node/sysfs path, kernel-side transport/driver relationship, or the live libinput/Xorg device mapping.

This boundary is selected next because it is a daily-use hardware path with an explicit local Xorg policy already present. Mapping the hardware below that policy has higher immediate ownership value than inactive Bluetooth or generic battery inventory.

Latest live topology proof selects the internal touchpad branch:
- kernel input node is `/dev/input/event13`;
- device-reported name is `ASUP1415:00 093A:300C Touchpad`;
- sysfs path is `/sys/devices/platform/AMDI0010:02/i2c-2/i2c-ASUP1415:00/0018:093A:300C.0001/input/input16`;
- libinput identifies the same device as `i2c:093a:300c`, seat0, with pointer+gesture capability;
- Xorg exposes the same named touchpad as pointer device id 10;
- the first sysfs driver probe returned the literal basename `driver` and no module at the event-node level; this is not sufficient to identify the actual kernel transport/input driver and must not be promoted to FACT.

Therefore the live user-space path is proven as:

```text
ASUP1415:00 093A:300C Touchpad
→ /dev/input/event13
→ libinput
→ Xorg input device id 10
```

Latest live ancestry/runtime proof closes the topology and effective-policy discriminators:
- event13 ancestry reaches HID device `0018:093A:300C.0001`, bound to driver `hid-multitouch` / module `hid_multitouch`;
- its parent I²C HID device `i2c-ASUP1415:00` is bound to `i2c_hid_acpi` / module `i2c_hid_acpi`;
- the lower platform controller reports driver `i2c_designware`, but the probe did not yield a valid module identity there; this lower controller module is not required for the current touchpad ownership decision unless later evidence makes it causal;
- `/etc/X11/xorg.conf.d/30-touchpad.conf` matches product `ASUP1415:00 093A:300C Touchpad`, requires `MatchIsTouchpad "on"`, selects `Driver "libinput"`, and sets tapping on;
- current Xorg log proves the touchpad applies both the package catchall InputClass and the local `ASUS Zenbook UM3406GA Touchpad` InputClass;
- Xorg then reports `Using input driver 'libinput'` for the touchpad, opens `/dev/input/event13`, identifies it as a touchpad, applies `Option "Tapping" "on"`, and creates XInput device id 10;
- the additional `/dev/input/mouse1` attempt fails and is not the active touchpad device path.

Therefore the live touchpad path is now proven as:

```text
ASUP1415:00 093A:300C touchpad
→ i2c_hid_acpi
→ hid_multitouch
→ /dev/input/event13
→ libinput
→ Xorg InputClass + local 30-touchpad.conf
→ XInput id 10
```

Remaining ownership proof is narrow: package ownership of the two actual kernel modules, the Xorg libinput driver module, and the local touchpad config file. Do not chase the lower `i2c_designware` module unless one of these ownership results leaves a real gap.

Do not tune gestures, acceleration, tapping, scrolling, palm rejection, or inspect unrelated external input devices.

### Active lid/power-event → session policy → suspend boundary
Broader Discovery resumed after the internal touchpad boundary closed.

Repository search found no current persisted live proof for lid-switch ownership, systemd-logind lid policy, active sleep inhibitors, or the current suspend path. Historical `docs/10-services-baseline.md` mentions `acpid.service`, but the already-proven current enabled-system-unit inventory does not include `acpid.service`; therefore that historical note must not be treated as current live ownership.

This boundary is selected next because lid/power handling is a hardware-specific laptop lifecycle path with high causal and recoverability value. It outranks inactive Bluetooth and generic peripheral inventory.

Latest non-destructive live proof selects the current lid/power branch:
- `/dev/input/event0` is named `Lid Switch`;
- its sysfs ancestry is ACPI-based under `PNP0C0D:00`, with driver `button`, parent embedded-controller node `PNP0C09:00` using driver `ec`;
- the probe's `module: module` strings are not valid kernel-module identities and must not be promoted to ownership facts;
- `systemd-logind.service` is active/running from `/usr/lib/systemd/system/systemd-logind.service`, owned by `systemd 261.3-1`;
- the effective config source view shows no uncommented local `HandleLidSwitch*` or `LidSwitchIgnoreInhibited` override in `/etc/systemd/logind.conf`;
- current inhibitors are NetworkManager and UPower, both for `sleep` in `delay` mode; no captured inhibitor claims `handle-lid-switch`.

Therefore the active ownership branch is ACPI lid input → package-owned systemd-logind, with no currently observed local lid-policy override or lid-specific inhibitor.

Latest D-Bus introspection exposes the runtime lid properties directly:
- `.HandleLidSwitch = "suspend"`;
- `.HandleLidSwitchDocked = "ignore"`;
- `.HandleLidSwitchExternalPower = ""` (no explicit external-power action);
- `LidSwitchIgnoreInhibited` is not exposed as a Manager D-Bus property in this build.

The follow-up shell loop incorrectly reported `NOT_EXPOSED` for the first three properties because its regex failed to account for the leading `.` printed by `busctl introspect`; those false negatives are discarded. The introspection values themselves are valid evidence.

Official current systemd documentation states that an unset/empty `HandleLidSwitchExternalPower=` is ignored, so `HandleLidSwitch=` remains the applicable action unless the docked/multi-display condition selects `HandleLidSwitchDocked=`. It also documents the default `LidSwitchIgnoreInhibited=yes` when no override is configured. Treat that as upstream behavior combined with the proven absence of a local override, not as a separately exposed live D-Bus property.

Latest udev proof closes the final causal discriminator:
- `/dev/input/event0` has `ID_INPUT=1` and `ID_INPUT_SWITCH=1`;
- both `TAGS` and `CURRENT_TAGS` contain `power-switch`.

Therefore the lid/power-event → systemd-logind → suspend-policy boundary is CLOSED sufficiently for current Discovery:

```text
ACPI Lid Switch (`PNP0C0D:00`)
→ /dev/input/event0
→ udev `power-switch` tag
→ package-owned systemd-logind
→ HandleLidSwitch=suspend
→ HandleLidSwitchDocked=ignore
→ no explicit external-power override
```

Current sleep inhibitors from NetworkManager and UPower are delay-mode `sleep` inhibitors, not lid-switch ownership overrides. No physical lid-close or forced-suspend test is required for current Discovery.

Do not inspect ACPI tables, kernel button internals, or power tuning unless a later symptom makes them causal.

### Active battery/AC → kernel power_supply → UPower boundary
Broader Discovery resumed after the lid/power lifecycle boundary closed.

Canonical repository search found no persisted current live proof for battery/AC power-supply devices or UPower's mapping of them. UPower is already observed as an active sleep-delay inhibitor, so it is part of the current laptop power path rather than a speculative package inventory item.

This boundary is selected next because battery/AC state is a daily-use hardware-specific laptop path with direct lifecycle and recoverability value. It outranks inactive Bluetooth and cosmetic desktop features.

Latest live topology proof selects the current battery/AC power path:
- kernel `power_supply` exposes `AC0` as `Mains`, online;
- kernel `power_supply` exposes `BAT0` as `Battery`, currently `Charging`;
- kernel `power_supply` exposes two USB-C sources under `USBC000:00`: source `001` online and source `002` offline, both using driver/module `ucsi_acpi`;
- `AC0` is on ACPI device `ACPI0003:00` with driver `ac`;
- `BAT0` is on ACPI device `PNP0C0A:00` with driver `battery`;
- the probe printed literal `module: module` for the ACPI `ac` and `battery` drivers; these are not valid module identities and must not be treated as ownership facts;
- UPower enumerates `battery_BAT0`, `line_power_AC0`, and both USB-C source devices;
- UPower native paths match the kernel power-supply names exactly;
- UPower identifies BAT0 as `ASUSTeK` / `ASUS Battery`, charging, and reports AC0 plus USB-C source 001 online while source 002 is offline.

Therefore the live user-space topology is proven as:

```text
ACPI AC0 + ACPI BAT0 + USB-C UCSI sources
→ kernel power_supply
→ UPower device mapping
```

Latest daemon ownership proof closes the final power-supply discriminator:
- effective `upower.service` ExecStart is `/usr/lib/upowerd`;
- `/usr/lib/upowerd` is owned by `upower 1.91.4-1`.

Therefore the battery/AC → kernel `power_supply` → UPower boundary is CLOSED sufficiently for current Discovery:

```text
ACPI AC0 (`ac`, built into running linux-lts)
+ ACPI BAT0 (`battery`, built into running linux-lts)
+ USB-C UCSI sources (`ucsi_acpi` → linux-lts)
→ kernel power_supply
→ upower.service / /usr/lib/upowerd → upower 1.91.4-1
```

Battery-health metrics, cycle count, charge thresholds, ASUS WMI controls, TLP, and power-profile tuning remain branch-dependent and are not required for this closed ownership boundary.

### Active zram → swap activation → generator/config ownership boundary
Broader Discovery resumed after the battery/AC → UPower boundary closed.

Repository evidence shows `zram-generator` in the explicit package inventory and historical storage evidence includes `zram0`, but direct repository search found no persisted current policy file such as `zram-generator.conf`, no current compression/size proof, and no current activation-owner mapping.

This boundary is selected next because zram is part of the active memory-pressure/swap path and therefore has higher system-level value than optional Bluetooth or cosmetic brightness controls.

Latest live topology/persistence proof selects the active zram branch:
- `/dev/zram0` is the only active swap device, size `4G`, used `0B`, priority `100`;
- `zramctl` reports algorithm `zstd`, disk size `4G`, mountpoint `[SWAP]`;
- `dev-zram0.swap` is loaded/active from generated fragment `/run/systemd/generator/dev-zram0.swap` and maps `What=/dev/zram0`;
- `systemd-zram-setup@zram0.service` is loaded and exited successfully from `/usr/lib/systemd/system/systemd-zram-setup@.service`;
- its effective ExecStart invokes `/usr/lib/systemd/system-generators/zram-generator --setup-device zram0`;
- the only discovered effective generator config is local `/etc/systemd/zram-generator.conf`, containing section `[zram0]` and no explicit options.

Therefore the active path is proven as:

```text
local /etc/systemd/zram-generator.conf
→ zram-generator
→ generated /run/systemd/generator/dev-zram0.swap
→ systemd-zram-setup@zram0.service
→ /dev/zram0
→ active swap (4G, zstd, priority 100)
```

Latest ownership proof closes the remaining zram discriminators:
- `zram` resolves to `/usr/lib/modules/6.18.52-1-lts/kernel/drivers/block/zram/zram.ko.zst`, owned by `linux-lts 6.18.52-1`;
- `/usr/lib/systemd/system-generators/zram-generator` is owned by `zram-generator 1.2.1-1`;
- `/usr/lib/systemd/system/systemd-zram-setup@.service` is owned by `zram-generator 1.2.1-1`;
- `/etc/systemd/zram-generator.conf` is not owned by any pacman package and is therefore local persistent state.

Therefore the zram → swap activation → generator/config ownership boundary is CLOSED sufficiently for current Discovery:

```text
local /etc/systemd/zram-generator.conf
→ zram-generator 1.2.1-1
→ generated dev-zram0.swap
→ systemd-zram-setup@zram0.service
→ linux-lts zram module
→ /dev/zram0
→ active swap (4G, zstd, priority 100)
```

The origin of the 4G size and zstd default is not needed for this ownership boundary and remains branch-dependent.

### Active display backlight → kernel sysfs → brightnessctl → local control boundary
Broader Discovery resumed after the zram ownership boundary closed.

Repository evidence shows `brightnessctl` in the explicit package inventory, but direct canonical search found no persisted current backlight device identity, sysfs driver ownership, brightnessctl mapping, or active local shortcut/control path.

This boundary is selected next because display brightness is a daily-use built-in laptop hardware path and therefore has higher current value than optional/on-demand Bluetooth. The goal is only to identify ownership and the effective control chain, not to tune brightness behavior.

Latest live topology proof selects the active display-backlight branch:
- `/sys/class/backlight` exposes a single display backlight device, `amdgpu_bl1`;
- its type is `raw`, current requested brightness is `60000`, actual brightness `13518`, maximum `400000`;
- its device path is under DRM connector `card1-eDP-1` on PCI GPU `63:00.0`;
- nearest bound kernel driver/module is `amdgpu`;
- `brightnessctl --list` maps display backlight device `amdgpu_bl1` and reports the same current/max values (15% requested brightness);
- the additional LED-class devices listed by brightnessctl are not part of the display-backlight path and do not open branches;
- live `~/.config/openbox/rc.xml` binds `XF86MonBrightnessDown` to `brightnessctl set 5%-` and `XF86MonBrightnessUp` to `brightnessctl set +5%`.

Therefore the active display-brightness control path is proven as:

```text
internal eDP panel
→ amdgpu_bl1 sysfs backlight
→ amdgpu kernel driver
→ brightnessctl
→ live Openbox XF86MonBrightnessDown/Up keybinds
```

Latest ownership proof closes the remaining display-backlight discriminators:
- `amdgpu` resolves to `/usr/lib/modules/6.18.52-1-lts/kernel/drivers/gpu/drm/amd/amdgpu/amdgpu.ko.zst`, owned by `linux-lts 6.18.52-1`;
- `/usr/bin/brightnessctl` is owned by `brightnessctl 0.5.1-3`;
- live `~/.config/openbox/rc.xml` is not owned by any pacman package and is local user state.

Therefore the display backlight → kernel sysfs → brightnessctl → local Openbox control boundary is CLOSED sufficiently for current Discovery:

```text
internal eDP panel
→ amdgpu_bl1
→ linux-lts `amdgpu`
→ brightnessctl 0.5.1-3
→ local ~/.config/openbox/rc.xml
→ XF86MonBrightnessDown / XF86MonBrightnessUp
```

No LED-class, Fn-key, ASUS WMI, or brightness-tuning deep-dive is justified from this closed boundary alone.

### Active ASUS hotkey → kernel input → Xorg/libinput → Openbox boundary
Broader Discovery resumed after the display-backlight boundary closed.

Canonical search found no persisted dedicated ASUS hotkey/Fn-key mapping. However, current-session Xorg evidence already captured `Asus WMI hotkeys` on `/dev/input/event6`, with Xorg applying the package `libinput keyboard catchall` and using input driver `libinput`. This evidence should be reused rather than re-probed.

This boundary is selected next because it is a daily-use laptop control path feeding the already-active Openbox user-control layer, and it has higher current value than optional/on-demand Bluetooth.

Known partial path:

```text
ASUS firmware/platform hotkeys
→ /dev/input/event6 (`Asus WMI hotkeys`)
→ libinput
→ Xorg
→ local Openbox keybinding policy (not yet mapped)
```

Latest live proof selects the ASUS hotkey kernel branch and exposes the relevant Openbox handlers:
- `/dev/input/event6` ancestry reaches platform device `/sys/devices/platform/asus-nb-wmi`;
- bound driver is `asus-nb-wmi`;
- backing kernel module is `asus_wmi`;
- live Openbox config contains bindings for `F21`, `XF86AudioMute`, `XF86AudioLowerVolume`, `XF86AudioRaiseVolume`, `XF86MonBrightnessDown`, `XF86MonBrightnessUp`, `XF86AudioMicMute`, `XF86AudioNext`, `XF86AudioPause`, `XF86AudioPlay`, and `XF86AudioPrev`;
- visible commands prove `wpctl` handles sink/source audio controls, `brightnessctl` handles display brightness, and `playerctl` handles media transport;
- the captured context did not include the actual command inside the `F21` binding, so its semantics remain a GAP and must not be inferred.

Combined with the already-proven Xorg evidence, the current partial path is:

```text
ASUS platform hotkeys
→ asus-nb-wmi / asus_wmi
→ /dev/input/event6 (`Asus WMI hotkeys`)
→ libinput / Xorg
→ local Openbox keybinding policy
→ wpctl / brightnessctl / playerctl handlers
```

Latest ownership/semantics proof closes the remaining ASUS hotkey discriminators:
- `asus_wmi` resolves to `/usr/lib/modules/6.18.52-1-lts/kernel/drivers/platform/x86/asus-wmi.ko.zst`, owned by `linux-lts 6.18.52-1`;
- `/usr/bin/wpctl` is owned by `wireplumber 0.5.17-1`;
- `/usr/bin/playerctl` is owned by `playerctl 2.4.1-5`;
- the exact live `F21` binding executes `wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle`, the same sink-mute action used by the explicit `XF86AudioMute` binding.

Therefore the ASUS hotkey → kernel input → Xorg/libinput → Openbox control boundary is CLOSED sufficiently for current Discovery:

```text
ASUS platform hotkeys
→ linux-lts `asus_wmi`
→ /dev/input/event6 (`Asus WMI hotkeys`)
→ libinput / Xorg
→ local ~/.config/openbox/rc.xml
→ wpctl / brightnessctl / playerctl package-backed handlers
```

`F21` is proven only as a key symbol bound to sink mute in the live Openbox config. No physical-key/Fn-label mapping is inferred. Fn-lock state, firmware tables, and unrelated keyboard devices remain outside this closed boundary.

None active for the UEFI/NVRAM fallback boundary.

The ESP contains a signed standard fallback systemd-boot path, so loss of the current firmware NVRAM entry does not leave the disk without a standard fallback EFI loader path.

End-to-end fallback boot success has not been destructively tested and is not required for current Discovery.

The observed systemd-boot 261.2 vs installed systemd 261.3 version drift is P2 and deferred.

### Closed Howdy biometric-state semantics
Latest live package-code proof closes the semantic discriminator:
- `face_encoder` is instantiated with `dlib.face_recognition_model_v1(...)`;
- enrollment computes:
  `face_encoder.compute_face_descriptor(frame, face_landmark, 1)`;
- the resulting face descriptor is converted with `.tolist()`;
- that value is appended to `insert_model["data"]`;
- the model list is then serialized with `json.dump(...)`;
- authentication later loads each model's `data` into its known `encodings` set.

Therefore `/etc/howdy/models/asyraf.dat` contains serialized face-recognition descriptors/templates used directly by Howdy authentication.

Combined with prior access proof:
- the file is `root:root` mode `0644`;
- all ancestors are traversable;
- the local `guest` account can read it.

Classification:
- confidentiality exposure of enrolled biometric authentication state is proven;
- write access, model tampering, replay, or authentication bypass are not proven;
- under the project interrupt model this is P2: a real non-blocking security/privacy defect, recorded and deferred rather than interrupting Discovery.

Howdy implementation, persistence, and enrolled-model ownership are now closed sufficiently for current Discovery.

### Discovery sufficiency checkpoint
Method review against `PROJECT_DOCTRINE.md` and `AGENTS.md` finds broad Discovery has reached minimum sufficient evidence for the next architectural decision.

Evidence basis:
- boot entry, initrd handoff, PID 1, target chain, TTY/login, Bash/startx, and Openbox ownership are mapped sufficiently;
- root storage/mount persistence and zram swap activation are mapped sufficiently;
- package/software ownership layers and enabled system/user unit ownership are classified;
- local Wi-Fi lifecycle policy and Wi-Fi hardware path are mapped;
- graphical GPU/Xorg, audio, camera/Howdy, touchpad, lid/suspend policy, battery/AC/UPower, display backlight, and ASUS hotkey paths are mapped sufficiently;
- application-launch authentication and key local persistence/recoverability boundaries are mapped;
- current unresolved findings are P2/deferred, with no P0/P1 blocker open.

No remaining unmapped subsystem is currently proven to be necessary for the next architecture decision. Bluetooth, deeper Fn-label mapping, battery-health/tuning, ACPI internals, and similar optional branches would be completeness work unless a later decision or symptom makes them causal.

Classification:
- broad hardware/peripheral expansion: `premature / redundant` unless tied to a concrete next decision;
- current technical GAP blocking phase progression: none proven;
- former unresolved boundary was the operator policy decision on whether to end broad Discovery and begin a bounded decision/planning phase; this was RESOLVED by the operator on 2026-09-19 in favor of ending broad Discovery and entering Architecture Planning.

### Architecture Planning Boundary 1 — user-session behavior source-of-truth & recovery

Status: DECIDED — B.

Concrete boundary:
- behavior-bearing user/session configuration and custom user executables that participate directly in the current GREEN TTY → startx → Openbox workflow;
- current proven members include live Openbox config, Bash startup config, Alacritty config, and custom scripts under `~/.local/bin`;
- Git global config is adjacent user-state but has lower coupling to session startup and should not force the ownership model for the entire boundary.

Persisted evidence:
- live Openbox `rc.xml` and `autostart` are local-only and are not exactly recoverable from reachable historical dotfiles history;
- live `~/.bash_profile` and `~/.bashrc` are local-only relative to the historical dotfiles repository and contain behavior used by the current login/session path;
- live Alacritty config is local-only relative to reachable historical dotfiles history;
- `~/.local/bin/openbox-session-start`, `secure-launch`, and `ds` are behavior-bearing local scripts and are not tracked as source in the known repositories;
- historical dotfiles are explicitly not authoritative for live state;
- current live behavior is GREEN and must not be normalized merely to match repository history.

Architectural pressure assessment:
- ownership: fragmented between live filesystem and historical repository; source authority is not singular;
- coupling: moderate, because Openbox/Bash/session-start scripts delegate to each other and to package-owned tools;
- state complexity: low-to-moderate; most state is small text/script configuration rather than opaque database state;
- recovery cost: meaningful, because several exact live behavior-bearing files cannot currently be reconstructed from tracked source;
- reproducibility value: high for these behavior-bearing files/scripts;
- rollback value: high if previous known-good text/script revisions are available;
- reconciliation burden: currently high conceptually because live and repository states can diverge with no declared reconciliation owner;
- hardware specificity: low for most user-session config, except individual commands/policies may be laptop-specific;
- experiment frequency: moderate; Openbox/config/scripts are actively edited during workstation evolution;
- abstraction pressure: real, but not yet proven to require a second package/config ownership system.

Candidate ownership models:
A. Preserve live-filesystem ownership with documentation/backups only.
B. Arch-native + Git-backed canonical source for selected behavior-bearing files/scripts, with deliberately simple one-way deployment/recovery semantics and no general reconciliation framework.
C. Introduce a local Nix/Home-Manager-style ownership boundary for this user-session configuration.

Current evidence does not justify a base-OS decision from this boundary alone.

Decision logic:
- A minimizes machinery but leaves the already-proven exact-recovery/source-authority problem largely intact.
- B directly addresses the proven recovery/source-authority problem while keeping the abstraction local and primitive.
- C may provide stronger declarative composition/rollback, but would introduce a new ownership layer and dual-system reconciliation burden that is not yet justified by the observed complexity of these mostly small text/script files.

Current evidence therefore favors B as the least permanent machinery that solves the proven problem. This is an architecture recommendation only; implementation is not authorized until the operator decides.

Operator decision:
- Git/repository is the canonical source for desired-state user-session configuration and behavior-bearing user scripts;
- the live filesystem is deployed/runtime state, not canonical desired state;
- this decision establishes ownership only and does **not** select a deployment mechanism;
- `simple one-way deployment` remains only a preferred minimal implementation hypothesis, not part of the contract;
- canonical ownership, deployment mechanism, generated/runtime state, secrets/private state, and package-owned state must remain distinct architecture concerns;
- existing GREEN remains contract;
- no copying, symlinking, cleanup, drift reconciliation, repo normalization, or migration is authorized during Architecture Planning.


GREEN to preserve:
- manual TTY → startx → Openbox workflow;
- current live Openbox behavior;
- current Bash startup behavior;
- current application-launch authentication behavior delegated through `secure-launch`;
- existing package-owned dependencies.

No targeted discovery is currently required for this decision: the ownership, divergence, and recoverability facts needed to distinguish A/B/C are already persisted.

### Architecture Planning Boundary 2 — deployment semantics for Git-canonical user-session state

Status: DECIDED — B.

Boundary 1 contract reused:
- Git/repository owns canonical desired state for selected behavior-bearing user-session files/scripts;
- live filesystem is deployed/runtime state;
- deployment mechanism remains undecided;
- generated/runtime, secrets/private, and package-owned state remain separate concerns.

Targeted repository discovery:
- historical `Asyraf2003/dotfiles` contains `bin/dot`;
- `dot link` implements direct symlink deployment for selected user paths including `~/bin`, Git config, Neovim, tmux, Alacritty, Openbox config, and `~/.xinitrc`;
- link-changing operations default to dry-run and require explicit `--apply`;
- its rollback mechanism records created links under XDG state and removes only links it created;
- it refuses an existing non-symlink target rather than overwriting it;
- the tool defaults to `DOTFILES_DIR=$HOME/.dotfiles` and expected branch `sync-origin-main`;
- current Discovery evidence says live `dot` is absent from PATH, current behavior-bearing files are regular live files rather than those historical symlinks, and the known historical repository is `~/projects/arch/dotfiles`;
- therefore the historical `dot link` mechanism is evidence/candidate design, not current active deployment ownership.

Architectural pressure:
- ownership separation: Boundary 1 explicitly distinguishes canonical desired state from deployed/runtime state;
- coupling: direct symlinks collapse source and runtime into the same inode/content path and make live edits immediate source-tree edits;
- recovery: both symlink and materialized deployment can recover from Git, but materialized deployment can preserve a clearer pre-apply decision gate;
- rollback: symlink deployment obtains source rollback by changing Git state; materialized deployment requires explicit redeploy after selecting a prior canonical revision;
- drift: symlink deployment suppresses source/runtime content drift by construction; materialized deployment permits drift and therefore needs an explicit detect/apply policy;
- experiment frequency: user-session config changes often enough that accidental source/runtime coupling matters;
- state complexity: the relevant files are mostly small text/scripts, so a general declarative state engine is not yet required;
- reconciliation burden: bidirectional sync is explicitly undesirable; any accepted model must keep canonical flow one-way from Git desired state to live runtime;
- abstraction pressure: enough to require explicit deployment semantics, not enough to justify a second system-wide ownership layer.

Candidate deployment semantics:

A. **Direct pointer deployment (symlinks)**
   - live path points directly into canonical repository content;
   - historical `dot link` demonstrates this model;
   - low deployment machinery and near-zero content drift;
   - but desired/runtime separation becomes weak because editing live content mutates canonical working-tree content immediately.

B. **Materialized one-way deployment**
   - canonical repository content is explicitly applied/materialized into separate live files;
   - no reverse synchronization from live to canonical;
   - deployment must be explicit and observable, with conflict/diff checks before mutation;
   - preserves the Boundary 1 distinction between desired state and runtime state;
   - exact implementation tool/script is deliberately NOT selected by this decision.

C. **Managed generated deployment (for example Nix/Home Manager)**
   - a declarative engine materializes or links runtime state from declarations;
   - provides stronger generation/rollback machinery;
   - introduces another ownership/reconciliation layer whose cost is not currently justified by this boundary's low-to-moderate state complexity.

Current evidence favors B at the semantic level because it preserves canonical/runtime separation while avoiding a second declarative ownership engine. This does not authorize or select any script, copy command, installer framework, symlink conversion, or migration procedure.

Operator decision:
- semantic contract is `Git canonical desired state → explicit deployment → live deployed/runtime state`;
- canonical desired state and runtime state are not the same identity;
- automatic reverse synchronization from live back to canonical is forbidden;
- runtime drift may exist technically but is not authoritative state;
- later architecture must be able to distinguish desired from deployed state without requiring a reconciliation daemon/engine;
- this decision does not select `cp`, `install`, `rsync`, any deployment tool, script/Makefile/`dot v2`, drift-detection mechanism, promotion workflow, rollback implementation, or repository layout;
- historical `dot link` remains evidence/reference only and is not reactivated;
- existing GREEN remains contract and no live-system mutation is authorized.


Explicit exclusions from Boundary 2:
- secrets/private state;
- package-owned files;
- generated caches/session/runtime data;
- system-level local state;
- exact repository layout;
- exact deployment command/tool implementation.

GREEN to preserve:
- all current live session behavior;
- live files remain untouched throughout Architecture Planning;
- historical repo drift is not reconciled during this phase.

### Architecture Planning Boundary 3 — secrets/private state ownership

Status: DECIDED — B.

Boundary contracts reused:
- Git/repository owns canonical desired state for selected non-secret user-session configuration/scripts;
- live filesystem is deployed/runtime state;
- deployment semantics are materialized one-way: canonical desired state → explicit deployment → live runtime;
- automatic reverse synchronization is forbidden;
- secrets/private, generated/runtime, and package-owned state remain separate concerns.

Persisted evidence relevant to this boundary:
- GitHub/gist authentication is delegated by live Git config to package-owned `gh auth git-credential`; the credential material itself is not represented as Git config source;
- GNOME Keyring is package-owned and active as a credential/runtime facility;
- root-only `/root/.config/rclone/rclone.conf` exists as local private config, mode `0600`, and was intentionally not read;
- Howdy enrollment state at `/etc/howdy/models/asyraf.dat` is local generated biometric/authentication state used directly by Howdy;
- sbctl signing capability depends on generated local state under `/var/lib/sbctl`, including private key material;
- historical dotfiles documentation described a separate private overlay/repository, but current live use of that historical mechanism is not established as authoritative by Discovery;
- current P2 findings about Howdy model readability and sbctl recovery remain deferred and do not authorize hardening here.

State-class distinction:

1. **Private desired configuration**
   Human-authored configuration that is intended to be reproducible but contains machine/private values.
   Examples may include private shell fragments or private service configuration, but inclusion must be proven per item.

2. **Generated credentials / authentication / cryptographic state**
   State created or managed by an application/security subsystem whose identity or lifecycle is not equivalent to source configuration.
   Proven examples include:
   - GitHub CLI credential storage path/behavior as delegated through `gh`;
   - GNOME Keyring-held credentials;
   - Howdy enrolled biometric model data;
   - sbctl signing keys/state.

3. **Sensitive runtime/generated data**
   Logs, sessions, caches, ephemeral tokens, sockets, and similar state remain runtime data unless a specific boundary proves otherwise.

Architectural pressure:
- ownership: private desired config and generated credentials have fundamentally different owners/lifecycles;
- recovery: desired private config benefits from canonical source, while generated credentials often require export/backup/re-enrollment rather than source deployment;
- reproducibility: high for private desired config, intentionally limited for machine/user identity credentials;
- rollback: source revision is meaningful for desired config but may be unsafe or invalid for rotated credentials/keys;
- coupling: credential stores are coupled to applications/security subsystems and should not be impersonated by the dotfiles deployment layer;
- reconciliation burden: treating all private state as Git-managed would create false ownership and likely secret-handling machinery;
- abstraction pressure: sufficient to require an explicit classification policy, not sufficient to mandate SOPS/age/Nix secrets or another secret-management platform.

Candidate ownership policies:

A. **All private state remains local/manual**
   - no private canonical desired-state repository;
   - lowest machinery;
   - weak reproducibility for genuinely desired private configuration.

B. **Split ownership by state class**
   - private human-authored desired configuration may have a separate protected canonical source when justified;
   - generated credentials/authentication/cryptographic state remain owned by their native application/system boundary;
   - those generated states use boundary-specific backup/export/re-enrollment/recovery semantics rather than normal config deployment;
   - sensitive runtime/generated data remains non-canonical runtime state.
   - exact storage, encryption, repository, backup, and deployment mechanisms remain undecided.

C. **Unified secrets/declarative management layer**
   - use a secrets engine such as encrypted declarative files integrated with Nix or another manager;
   - could centralize desired secret material;
   - introduces significant abstraction and risks taking ownership of state whose native application lifecycle is already meaningful.

Current evidence favors B because it preserves correct ownership boundaries without forcing generated security identity into Git-style configuration semantics.

Operator decision:
- split ownership by state class and lifecycle;
- private human-authored desired configuration may have a protected canonical source because it is operator-intent state;
- generated credentials, cryptographic keys, authentication enrollment, and biometric state remain owned by the native application/system lifecycle that creates and consumes them;
- reproducibility does not imply moving generated security identity into canonical config;
- when recovery is needed for generated security state, recovery is designed per boundary according to lifecycle and threat model;
- sensitive runtime/generated/ephemeral state remains runtime-only unless later evidence justifies different persistence/recovery semantics;
- sensitivity alone does not define an ownership domain;
- this decision defines ownership semantics only, not storage or secret-management implementation;
- private repository, encryption, SOPS/age, password manager, backup/export, key escrow/recovery, exact repository layout, and deployment mechanism for private desired config remain undecided;
- no secret/credential/key/model may be read, moved, copied, regenerated, exported, or re-enrolled during Architecture Planning;
- existing GREEN remains contract.


Important non-decisions:
- whether a separate private Git repository will exist;
- whether private desired config is encrypted at rest;
- whether SOPS/age/pass/Bitwarden/etc. is used;
- backup/export method for sbctl, Howdy, GH credentials, keyrings, SSH/GPG keys, or rclone config;
- repository layout;
- deployment tool;
- any P2 hardening.

Existing GREEN remains contract. No secret content is to be printed, copied, committed, exported, rotated, re-enrolled, or otherwise mutated during Architecture Planning.

### Architecture Planning Boundary 4 — system-level desired-state ownership

Status: DECIDED — B.

Prior contracts reused:
- Git/repository is canonical desired-state owner for selected operator-authored configuration;
- live filesystem is deployed/runtime state;
- deployment semantics are materialized one-way and explicit;
- generated/runtime, secrets/private, package-owned, and native security state remain distinct ownership classes;
- existing GREEN remains contract.

Persisted system-level evidence:
- local unowned operator/system-policy files exist, including:
  - `/etc/systemd/system/wifi-off-at-boot.service`;
  - `/etc/pam.d/browser-auth`;
  - `/etc/sudoers.d/arch-drive-sync`;
  - `/etc/systemd/zram-generator.conf`;
  - `/etc/X11/xorg.conf.d/30-touchpad.conf`;
  - `/usr/local/libexec/arch-drive-sync`;
- package-owned files with intentional local modifications also exist:
  - `/etc/pam.d/login` is owned by `util-linux` but carries proven local Howdy/GNOME-Keyring policy lines;
  - `/etc/howdy/config.ini` is package-owned by `howdy-git` and locally modified;
- generated/persistent activation state also exists:
  - e.g. `/etc/systemd/system/getty.target.wants/getty@tty1.service` is a local persistent symlink consistent with package install/preset semantics;
- generated boot artifacts and security/runtime state already have separate native owners and are outside this boundary;
- direct historical `dotfiles` search found no tracked source for `wifi-off-at-boot`, `browser-auth`, `arch-drive-sync`, `zram-generator.conf`, package-modified PAM/login policy, or Howdy config; `30-touchpad.conf` appears only as documentation/reference, not tracked source.

Architectural distinction required:

1. **Operator-authored local system desired state**
   Files/policies whose content is directly authored as operator intent and is not package payload.
   These are candidates for Git-canonical ownership.

2. **Package-owned but locally modified configuration**
   The package remains owner of the base file/schema/lifecycle.
   Operator intent exists only as a local delta/override relative to that package-owned baseline.
   Canonical ownership must not pretend the whole package payload is operator-owned merely because it was edited.

3. **Generated activation/artifact state**
   Symlinks, generated units/artifacts, caches, and similar outputs produced from package/install/runtime semantics are not canonical merely because they persist under `/etc` or another persistent path.

Architectural pressure:
- ownership: current system policy is fragmented across unowned local files, package-owned modified files, and generated state;
- coupling: high for PAM/authentication and sudo/systemd policy; moderate elsewhere;
- recovery cost: meaningful because several behavior-bearing root-owned files have no tracked source;
- reproducibility value: high for operator-authored policy, but whole-file reproducibility is dangerous for package-owned modified files whose upstream baseline can change;
- rollback value: high, especially for auth/service policy, but rollback must preserve package compatibility;
- reconciliation burden: blindly copying full package-owned files would create hidden package-vs-Git dual ownership;
- hardware specificity: some files are host-specific (touchpad/zram/laptop policy), but specificity alone does not remove operator ownership;
- abstraction pressure: enough to require system-level canonical semantics, but not yet enough to justify replacing Arch package/systemd ownership with NixOS.

Candidate ownership models:

A. **Keep system-level local policy live-only/manual**
   - package ownership remains simple;
   - no additional system-config deployment layer;
   - but the proven recoverability/source-authority gap for local system policy remains.

B. **Split canonical ownership by native owner**
   - operator-authored unowned system policy becomes Git-canonical desired state;
   - package-owned modified files keep the package as base owner, while Git-canonical state represents only operator intent/delta/override semantics;
   - generated activation/artifact state remains generated and is reconstructed from its owning mechanism rather than stored as canonical payload;
   - exact representation of deltas, host-specific values, deployment commands, validation, and rollback tooling remain undecided.

C. **Move system configuration under a declarative system manager/Nix-style owner**
   - a higher-level engine becomes owner of much of `/etc`, package/service intent, and generated system state;
   - potentially strong reproducibility/rollback;
   - currently introduces dominant system-level ownership and would trigger the project's NixOS/base-evaluation threshold rather than being treated as a casual local helper.

Current evidence favors B because it fixes the proven source-of-truth/recovery problem while respecting native package and generated-state ownership instead of flattening all persistent files into one Git domain.

Operator decision:
- operator-authored local system desired state uses Git as canonical source for operator intent;
- for package-owned but locally modified configuration, the package/upstream remains owner of the baseline while canonical state owns only operator intent relative to that baseline;
- a resulting live file does not become wholly operator-owned merely because it contains local modification;
- canonical representation for package-owned configuration is not assumed to be a literal patch/delta; exact representation is deferred and must be chosen per subsystem based on native extension mechanisms, compatibility, validation, and recovery requirements;
- prefer a native override/drop-in mechanism when the subsystem actually provides an appropriate one, but do not assume every subsystem does;
- generated/activation/artifact state remains owned by its generator/mechanism; canonical state stores operator-controlled input/intent needed for reconstruction when applicable, not generated output merely because it persists on disk;
- repository layout, repository count, patch/drop-in/template/full-file representation, compatibility guards, host profiles, privileged deployment, package installation ownership, service enablement semantics, validation, rollback, and migration remain undecided;
- no mutation of `/etc`, `/usr/local`, PAM, systemd units, sudoers, Howdy, boot artifacts, or generated state is authorized;
- existing GREEN remains contract.


Important non-decisions:
- exact repository layout;
- whether user and system desired state share a repository;
- full-file vs patch/drop-in/template representation for any package-owned modified config;
- host-profile mechanism;
- sudo/root deployment mechanism;
- validation tooling;
- rollback implementation;
- package installation/service-enable representation;
- any migration or cleanup.

No live system file may be copied, rewritten, moved, symlinked, patched, enabled, disabled, or otherwise reconciled during Architecture Planning.

### Architecture Planning Boundary 5 — software/package desired-state ownership

Status: DECIDED — B.

Prior contracts reused:
- Arch is the incumbent/preferred GREEN base, but not locked;
- Git/repository is canonical for operator-authored desired state;
- live/runtime state is not canonical merely because it exists;
- package-owned state retains native package ownership;
- generated state remains owned by its generator;
- local Nix is allowed only when a concrete boundary materially benefits enough to justify added ownership/reconciliation cost.

Persisted live evidence:
- pacman is the current native system package database/ownership layer;
- yay is present as the AUR helper, while AUR/foreign packages are still installed and tracked through pacman;
- no Nix, Flatpak, Snap, or Homebrew ownership layer is currently present;
- current Bash/toolchain evidence shows at least one user-local native lifecycle outside pacman: NVM owns the active Node toolchain under the user home;
- package-owned services/configuration are already treated separately from package presence.

Repository/reference evidence:
- historical dotfiles package design already separated native package intent from AUR intent;
- historical package profiles explicitly did not enable/disable/start/stop services merely because a package belonged to a profile;
- historical manifests/profile machinery are reference evidence only and do not define current desired package membership;
- `core/packages/pacman.explicit.txt` and historical package manifests are inventories/snapshots, not authority for current desired state unless promoted by a later operator decision.

Architectural distinction required:

1. **Machine software desired presence**
   Operator intent that a machine-level package/capability should be installed.
   Canonical desired state may record this intent, but the native package manager remains owner of installed package payload/database state.

2. **Foreign/AUR package desired presence**
   AUR/foreign origin is a provenance/risk distinction, not a separate package database owner after installation.
   Canonical intent should distinguish it when the installation/recovery path differs.

3. **User-local toolchain/runtime managers**
   Toolchains such as NVM have their own lifecycle and user-local installed state.
   Canonical architecture should represent operator intent/version/channel only where useful, without pretending the resulting runtime tree is canonical source.

4. **Project-specific dependencies/environments**
   These belong to project boundaries and are excluded from machine package desired-state ownership unless later evidence proves a cross-machine/system role.

5. **Service enablement/runtime activation**
   Package presence does not imply service enablement. Service policy remains a separate architecture boundary.

Architectural pressure:
- ownership: current package payload ownership is already clear under pacman, with selected native user-local managers;
- state complexity: installed package state is large, but operator intent is much smaller than the dependency closure/package database;
- recovery value: high for desired package/capability intent, low for snapshotting exact installed dependency closure as canonical source;
- reproducibility value: meaningful, but Arch rolling repository semantics make exact-version freezing a separate decision rather than a default;
- rollback value: package rollback has native/cache/repository constraints and should not be falsely equated with config rollback;
- reconciliation burden: introducing Nix for general machine packages would create dual package ownership and PATH/runtime collision pressure;
- experiment frequency: development toolchains may change frequently, but that does not by itself justify moving stable machine packages into a second owner;
- abstraction pressure: enough to canonicalize package intent/classification, not enough to replace pacman as machine package owner.

Candidate ownership models:

A. **Installed-state/manual intent**
   - pacman/yay/native tool managers remain owners;
   - no canonical package desired-state declaration;
   - lowest extra machinery, but weak rebuild intent and easy accumulation of accidental package state.

B. **Git-canonical package intent + native execution**
   - canonical source records operator desired package/capability intent;
   - pacman remains owner/executor for Arch repo packages;
   - AUR/foreign desired intent is classified separately when needed, with an AUR helper only as installation executor;
   - native user-local toolchain managers retain lifecycle ownership while canonical state may record desired manager/version/channel intent where decision-relevant;
   - installed dependency closure, package database, caches, and runtime trees are not canonical payload;
   - package presence remains separate from service enablement;
   - exact manifest/profile schema, version-pin policy, install tool, removal policy, and host-profile representation remain undecided.

C. **Split machine packages between pacman and Nix**
   - keep Arch/system-critical packages in pacman while moving a broad user/dev package subset under Nix;
   - may improve reproducibility for selected software;
   - creates a second general package owner and significant collision/reconciliation surface;
   - if this grows broad enough to become normal machine software ownership, it approaches the project's NixOS/base-evaluation threshold rather than remaining a local exception.

Current evidence favors B. It preserves Arch's native package ownership while making rebuild intent canonical without canonizing package-manager runtime state or adding a second broad package owner.

Operator decision:
- Git/repository owns canonical operator intent for required machine software/capabilities;
- pacman remains owner of installed Arch package state and dependency lifecycle;
- AUR/foreign provenance may alter installation path/risk classification, but resulting Arch package state remains in the pacman package database/lifecycle and does not create a second conceptual package owner;
- user-local toolchain managers such as NVM retain ownership of installed runtime/version trees; canonical state may record operator requirement/version/channel intent where useful;
- project dependencies remain project-owned and are not promoted automatically into machine package intent;
- package presence and service activation remain separate architecture boundaries;
- canonical package intent must not be generated mechanically from the entire installed package database; transitive/dependency/runtime packages are not direct desired state merely because they are installed;
- exact package/capability manifest, package-vs-capability representation, profiles/categories, version pinning, install implementation, pruning/removal semantics, AUR helper, host-specific sets, service activation, project development environment, local Nix for future development boundaries, and migration from historical manifests remain undecided;
- historical package profiles/manifests remain reference evidence and are not reactivated or regenerated from live package state during Architecture Planning;
- Nix is not a broad package owner; future local Nix use must be justified per concrete boundary, and broad dual-ownership pressure becomes evidence for base-OS evaluation;
- existing GREEN remains contract.


Important non-decisions:
- exact package list;
- package profiles/categories;
- repository layout;
- version pinning/floating policy;
- package removal/pruning semantics;
- AUR helper implementation;
- package install command/tool;
- service enablement;
- project dev-environment model;
- Nix use for an isolated future boundary;
- migration from historical package manifests.

No package installation, removal, upgrade, downgrade, pruning, profile migration, service change, or Nix installation is authorized during Architecture Planning.

### Architecture Planning Boundary 6 — service activation and lifecycle ownership

Status: DECIDED — B.

Prior contracts reused:
- package presence and service activation are separate boundaries;
- canonical source owns operator intent, not package/runtime databases;
- package-owned files keep package/native baseline ownership;
- generated activation state is not canonical merely because it persists;
- existing GREEN remains contract.

Persisted live evidence demonstrates multiple activation classes:
- package-owned units enabled consistently with package/system preset policy, such as `getty@.service` and `systemd-timesyncd.service`;
- package-owned units enabled despite preset-disabled metadata, such as `NetworkManager.service` and `NetworkManager-dispatcher.service`;
- an operator-authored local enabled unit, `wifi-off-at-boot.service`, whose lifecycle is explicit local policy;
- package-owned user sockets/services using socket or user-manager activation, including PipeWire, GNOME Keyring, p11-kit, and OpenSSH agent units;
- local Drive Sync user service/timer definitions with their own lifecycle; its failed runtime state remains a deferred P2 and is not debugged here;
- manual TTY → `startx` remains intentional GREEN and is not to be converted into an automatically started display/session service merely for uniformity.

Architectural distinctions required:

1. **Package/native activation baseline**
   Unit install metadata, vendor presets, socket activation, dependency activation, and package-native defaults remain part of the package/systemd ownership model.
   Canonical operator state must not duplicate these defaults merely because they are observable.

2. **Operator activation intent**
   Explicit operator policy that a service/socket/timer should be enabled, disabled, masked, or intentionally left manual/on-demand is eligible for canonical desired-state ownership.

3. **Generated activation state**
   Enablement symlinks, dependency-generated runtime units, and similar artifacts are outputs of systemd/package semantics, not canonical payload.
   Canonical source stores the operator intent/input needed to reconstruct them when that intent exists.

4. **Runtime state**
   Active/inactive/failed/running/exited is runtime state, not automatically desired state.
   A service being active now does not by itself mean canonical intent should require it active continuously.

5. **Manual/on-demand lifecycle**
   Intentional manual launch, socket activation, timer activation, application-triggered lifecycle, or explicit on-demand service use are first-class policies and must not be normalized into “enabled at boot”.

Architectural pressure:
- ownership: systemd already provides the native activation engine and package units/presets already define a baseline;
- coupling: activation decisions can strongly affect boot, networking, authentication, audio, and user session behavior;
- recovery value: high for explicit operator deviations/policies; low for serializing raw current runtime state;
- reproducibility value: high when canonical state captures operator lifecycle intent rather than generated symlinks;
- rollback value: meaningful but should operate on intent and native systemd semantics, not restore opaque runtime snapshots;
- reconciliation burden: canonizing every observed enabled/active unit would create noisy ownership over package defaults and runtime effects;
- abstraction pressure: enough to model explicit service policy, not enough to replace systemd with a higher-level reconciliation engine.

Candidate ownership models:

A. **Live/systemd-only service policy**
   - systemd/package presets/manual actions remain the only activation source;
   - no canonical operator service-intent representation;
   - lowest machinery, but explicit custom lifecycle policy is harder to recover/review.

B. **Git-canonical operator activation intent + native systemd execution**
   - package/vendor preset/default/dependency behavior remains native baseline;
   - canonical source records explicit operator lifecycle intent only where there is meaningful policy: enable/disable/mask/manual/on-demand/timer/socket expectations as appropriate;
   - systemd remains the executor/owner of generated enablement links and runtime state;
   - raw current active/enabled inventory is not automatically promoted into canonical intent;
   - service policy remains independent from package-presence intent;
   - exact representation, commands, ordering, validation, failure handling, and rollback implementation remain undecided.

C. **Higher-level declarative service manager**
   - service enablement/lifecycle broadly generated from another system-level declarative owner;
   - may improve holistic generation/rollback;
   - creates system-wide ownership pressure and approaches the project's NixOS/base-evaluation threshold.

Current evidence favors B because it captures the operator-specific lifecycle policies already proven on the machine while preserving systemd/package-native activation semantics and avoiding runtime-state canonization.

Operator decision:
- Git/repository owns explicit operator lifecycle intent; package/vendor/native activation baseline remains owned by package + systemd;
- canonical state does not redeclare the entire upstream/default activation state;
- explicit enable/disable, manual/on-demand behavior, timer/socket policy, or other meaningful operator deviation/requirement may be canonical intent;
- systemd/native mechanisms own generated activation state, including enablement symlinks and generated activation artifacts;
- runtime states such as active/inactive/failed/running/exited are observed state, not automatically desired state;
- manual/on-demand lifecycle is a valid policy and existing TTY → manual `startx` → Openbox remains GREEN contract;
- canonical lifecycle intent should record explicit operator requirements/deviations rather than snapshots of `systemctl` or package preset baselines;
- an upstream/package baseline change that does not violate explicit operator intent is not automatically drift;
- exact unit set, schema/representation, baseline pinning, boot-order representation, deployment actions, start/stop/restart semantics, health checks, failure policy, validation, rollback, and migration remain undecided;
- no enable/disable/start/stop/restart or unit-state mutation is authorized during Architecture Planning.


Important non-decisions:
- which exact services are operator-required;
- whether package-default behavior should ever be redundantly asserted;
- representation/schema for enable/disable/manual/on-demand intent;
- boot ordering representation;
- service start/stop during deployment;
- failure policy;
- health checks;
- restart policy changes;
- validation/rollback tooling;
- migration from current enablement state.

No unit may be enabled, disabled, masked, unmasked, started, stopped, restarted, reloaded, or rewritten during Architecture Planning.

### Architecture Planning Boundary 7 — recovery and rollback semantics

Status: DECIDED — B.

Prior contracts reused:
- Git/repository is canonical for operator-authored desired state;
- live filesystem is materialized deployed/runtime state;
- package/runtime/generated/security state retains native ownership;
- package intent, service lifecycle intent, private state, and generated state are distinct ownership classes;
- existing GREEN remains contract;
- current P2 findings remain deferred and must not become implementation side quests.

Persisted recovery evidence:
- several behavior-bearing user/session and system-policy files were proven not exactly recoverable from historical dotfiles state, which motivated canonical desired-state ownership;
- historical `dot` tooling demonstrated limited link/rollback mechanics, but it is not active ownership and its symlink model was not selected;
- Drive Sync is an independent component whose proven implementation copies `/home/asyraf` to an rclone remote; its last observed service state is failed and remains a deferred P2;
- Drive Sync does not cover system-local state such as `/var/lib/sbctl`;
- sbctl signing capability depends on generated cryptographic state under `/var/lib/sbctl`, for which no repository/Drive-Sync recovery path is currently proven;
- LUKS2 has a password-type slot alongside TPM2 enrollment, proving one independent recovery path exists at that boundary;
- UEFI has a signed fallback artifact, though version drift is recorded as P2;
- package, generated boot, credential, biometric, and runtime states already have different native lifecycles and cannot safely share one rollback semantic.

Recovery classes that must remain distinct:

1. **Desired-state history / rollback**
   - Git history can represent prior operator intent for canonical configuration/policy.
   - Selecting an earlier desired revision is not itself a live rollback until deployment/reconstruction occurs.

2. **Deployment rollback**
   - Materialized live configuration may require restoring a previously deployed known-good state or redeploying a prior canonical revision.
   - Exact deployment rollback mechanism remains undecided.

3. **Package/software recovery**
   - pacman/native managers own installed package state.
   - Reinstalling/reconstructing desired package intent is distinct from exact package-version rollback.
   - Exact version rollback/pinning remains a separate concern.

4. **Generated artifact reconstruction**
   - artifacts such as systemd-generated state or UKIs should normally be reconstructed from owning inputs/mechanisms rather than treated as canonical backup payload.

5. **Generated security identity / credential recovery**
   - sbctl keys, authentication enrollment, credentials, biometric state, and similar native-owner state require boundary-specific recovery, backup/export, re-enrollment, or regeneration according to lifecycle and threat model.
   - Git desired-state rollback is not a substitute.

6. **User/data backup**
   - personal/project/user data backup is a durability concern distinct from configuration desired-state recovery.
   - Drive Sync may participate in data backup, but its existence does not make it the owner of system recovery.

7. **Boot/lockout escape paths**
   - recovery paths such as LUKS password access or UEFI fallback are operational escape mechanisms, not configuration source-of-truth.

Architectural pressure:
- recovery cost: high enough to require explicit semantics because no single mechanism covers all ownership classes;
- rollback value: high for operator-authored config, but differs materially for packages, generated artifacts, and security identity;
- coupling: a global rollback mechanism could accidentally couple independent native lifecycles;
- reconciliation burden: one universal snapshot/restore model would either duplicate native ownership or restore stale/generated/security state blindly;
- reproducibility value: strongest for operator intent and reconstructible inputs, weaker or actively dangerous for opaque/native identity state;
- abstraction pressure: substantial enough to define a recovery architecture, but current evidence favors composition of native recovery mechanisms over one system-wide transactional owner.

Candidate recovery models:

A. **Unified machine backup/snapshot as primary recovery model**
   - treat a broad filesystem/system snapshot as the principal rollback/recovery mechanism;
   - simple mental model at first glance;
   - conflates desired intent, runtime state, generated artifacts, package state, credentials, and personal data;
   - risks restoring stale or incompatible native-owned state and weakens ownership clarity.

B. **Layered recovery by ownership/lifecycle**
   - Git history owns desired-state history;
   - materialized deployment gets an explicit deployment rollback/redeploy path;
   - pacman/native managers reconstruct package state from canonical intent, with exact-version rollback handled only when separately required;
   - generated artifacts are regenerated from canonical/native inputs;
   - generated credentials/keys/enrollment use boundary-specific recovery/re-enrollment semantics;
   - personal/data backup remains a separate durability layer;
   - boot/lockout recovery paths remain operational escape mechanisms;
   - no requirement for a reconciliation daemon or global transactional engine.

C. **System-wide generation/snapshot ownership**
   - adopt a system model where complete machine generations provide coordinated rollback/reconstruction;
   - can strongly unify rollback and reproducibility;
   - would make generation/transactional ownership a dominant system concern and therefore triggers explicit NixOS/base-OS evaluation rather than being added casually on top of Arch.

Current evidence favors B because the already-proven ownership classes have genuinely different lifecycles, and preserving those boundaries minimizes false ownership while still giving operator-controlled desired state a strong recovery path.

Operator decision:
- recovery is layered by ownership/lifecycle; there is no universal recovery/restore mechanism as the primary architecture semantic;
- ROLLBACK means returning to a known-good prior state after change/regression, while RECOVERY means restoring required capability/state after loss, corruption, lockout, or failure;
- Git history provides revision/source recovery for operator desired state but is not itself live-system rollback;
- materialized deployed configuration is recovered by redeploying canonical desired state; deployment rollback semantics remain undecided;
- package/runtime software is reconstructed through native package/tool managers from canonical operator intent; exact-version rollback is required only when a concrete boundary justifies it;
- generated artifacts/state should be regenerated from authoritative inputs through their owning mechanisms when possible and are not automatically backup payload;
- credentials, cryptographic keys, authentication enrollment, and biometric state require boundary-specific recovery based on lifecycle and threat model, not ordinary config rollback;
- personal/user data has a separate backup/recovery layer and is distinct from system desired-state reconstruction;
- boot/authentication/lockout recovery uses separate operational escape paths and is not desired-state rollback;
- rollback strength need not be equal across all layers; recovery requirement, acceptable loss, security impact, and recovery cost are determined per boundary;
- system-wide generations are not selected; if coordinated generations/atomic rollback becomes a dominant cross-boundary requirement, that is architectural pressure to evaluate NixOS/base OS rather than automatically layering Nix onto Arch;
- backup destination/product, snapshots, Drive Sync redesign, retention, RPO/RTO, restore testing, Git release/tag strategy, deployment rollback implementation, package-version rollback, sbctl/key recovery, credential/Howdy recovery, and disaster-recovery media remain undecided;
- no backup redesign, snapshot, key export, rollback test, package downgrade, or other recovery-related mutation is authorized during Architecture Planning;
- existing GREEN remains contract.


Important non-decisions:
- backup products or destinations;
- Drive Sync redesign or P2 repair;
- Git branch/tag/release workflow;
- deployment rollback implementation;
- snapshot filesystem/tool choice;
- exact pacman rollback/version policy;
- sbctl key backup/export/escrow;
- Howdy/credential recovery mechanism;
- disaster-recovery media;
- restore-test cadence;
- retention policy;
- RPO/RTO targets;
- migration or hardening.

No backup, restore, snapshot, export, re-enrollment, package rollback, boot mutation, Drive Sync repair, or credential/key operation is authorized during Architecture Planning.

### Architecture Planning Boundary 8 — change promotion, drift, and validation semantics

Status: DECIDED — B.

Why this boundary is required:
- Boundary 1 established Git/repository as canonical desired state;
- Boundary 2 established materialized one-way deployment and explicitly allows runtime drift technically while denying it authoritative status;
- the project goal includes safe experimentation, inspectability, recoverability, and low reconciliation burden;
- therefore Architecture Planning must define how experimental/live change, canonical intent, deployed state, drift, and validation relate before choosing deployment tooling.

Required state distinctions:

1. **Canonical desired state**
   - operator-approved intent in canonical source;
   - authoritative for managed desired-state boundaries.

2. **Deployed state**
   - the materialized state last intentionally applied from canonical intent;
   - may diverge later because of manual experimentation, package behavior, local edits, or runtime effects.

3. **Observed live state**
   - what currently exists/behaves on the machine;
   - evidence, not automatically desired state.

4. **Candidate change**
   - a proposed or experimental change not yet accepted as canonical intent.

5. **Drift**
   - a meaningful difference between canonical/deployed expectation and observed live state within a boundary that canonical architecture actually owns;
   - differences in package-native/generated/runtime state are not automatically drift if they do not violate explicit operator intent.

Architectural pressure:
- safe experimentation: live experiments must be possible without silently rewriting canonical source;
- ownership clarity: no automatic reverse synchronization from live to canonical;
- recovery: canonical source must remain a known operator-approved reference rather than absorbing accidental live state;
- inspectability: operator needs to distinguish expected deployment from current live behavior;
- reconciliation burden: continuous enforcement/daemon-style reconciliation is explicitly not required by current architecture;
- rollback: a failed candidate change should be rejectable without redefining canonical intent;
- experiment frequency: user/session and development configuration can change often enough that a promotion model matters;
- abstraction pressure: sufficient for explicit promotion/validation semantics, not for a continuous reconciliation engine.

Candidate change-flow models:

A. **Canonical-first only**
   - all managed changes must be authored in canonical source before live application;
   - strong source discipline;
   - weak fit for exploratory troubleshooting/experimentation where live testing is often the evidence source.

B. **Explicit bidirectional workflow without automatic reverse sync**
   - canonical-first changes are allowed;
   - live-first experiments are also allowed as candidate state;
   - a live experiment becomes canonical only through an explicit operator promotion/reconstruction step after review/validation;
   - canonical state never updates automatically from live;
   - drift detection is read-only/observational and may be invoked on demand or at bounded checkpoints, not continuously reconciled;
   - validation is boundary-specific and must prove required behavior/ownership before promotion or deployment is accepted;
   - exact diff tool, promotion command, validation suite, and metadata format remain undecided.

C. **Continuous reconciliation/enforcement**
   - an agent/daemon continuously converges live state toward canonical desired state;
   - reduces unmanaged drift but creates persistent machinery, can interfere with deliberate experiments, and increases reconciliation burden;
   - not justified by current evidence.

Current evidence favors B because it preserves safe live experimentation while keeping canonical ownership explicit and preventing accidental reverse synchronization.

Operator decision:
- architecture uses an explicit two-origin change workflow without automatic reverse synchronization or continuous reconciliation;
- canonical-first path: canonical candidate → boundary-appropriate validation → explicit deployment → live proof → accepted deployed state;
- live-first path: live experiment → observe/test → candidate → review against canonical/current intent → explicit operator promotion → canonical desired state → subsequent deployment again follows canonical-source semantics;
- live-first experimentation is valid for troubleshooting, hardware discovery, experimentation, and cases where correct behavior cannot be known before real testing;
- live change is not canonical intent; successful experiment is not canonical intent; GREEN is not automatic promotion;
- promotion requires explicit operator approval that the behavior becomes desired state;
- no live → automatic reverse sync → canonical path is allowed, and no background mechanism may silently redefine observed state as desired state;
- drift detection is observational/read-only; detection is not reconciliation;
- drift is meaningful only against state/intent within canonical ownership and must be judged by boundary semantics, not raw byte difference;
- package/generated/native-owned changes are not drift merely because they differ from earlier snapshots;
- validation is boundary-specific and proportional to risk/blast radius; security/boot/authentication boundaries require stronger proof than ordinary desktop preference;
- validation mechanism itself remains undecided;
- continuous reconciliation is not part of current architecture; if system-wide continuous convergence becomes a dominant cross-boundary concern, that is new abstraction pressure for base-OS/NixOS evaluation;
- hash/semantic drift representation, drift tooling, promotion tooling, Git branch/tag/PR workflow, CI, validation suite, deployment implementation, scheduled drift checks, and migration of existing drift remain undecided;
- no current drift reconciliation, live→canonical copying, promotion tooling, deployment tooling, or cleanup is authorized during Architecture Planning;
- existing GREEN remains contract.


Cross-boundary rules under B:
- live change is FACT/observed state until explicitly promoted;
- successful runtime behavior alone does not make a change canonical;
- canonical source may intentionally lag an experiment while evaluation is in progress;
- drift is only actionable within an owned boundary and only relative to explicit intent;
- package/upstream changes that remain compatible with operator intent are not drift merely because bytes differ;
- promotion and deployment are separate actions conceptually;
- validation requirements may differ by boundary and are not required to have equal strength.

Important non-decisions:
- exact drift-detection tool or algorithm;
- whether hashes, semantic comparisons, package queries, or subsystem-native checks are used;
- exact promotion command/workflow;
- staging branches/tags/PRs;
- CI;
- deployment implementation;
- validation command suites;
- automatic scheduling of drift checks;
- migration of current drift.

No current live drift may be reconciled, imported, overwritten, or promoted during Architecture Planning.

### Architecture Planning Boundary 9 — development and experimental environment ownership

Status: DECIDED — A.

Prior contracts reused:
- project dependencies remain project-owned and are not automatically promoted into machine package intent;
- machine package/capability intent is canonical but native package/tool managers retain runtime ownership;
- safe live experimentation is valid, but promotion to canonical desired state is explicit;
- Nix may enter only at a concrete boundary where it materially improves ownership/reproducibility/recovery enough to justify its reconciliation cost;
- broad Nix package/system ownership is not currently selected.

Targeted project-manifest evidence:
- `Asyraf2003/GlassPos` has project-local Composer dependency ownership through `composer.json`, including PHP `^8.2`;
- `Asyraf2003/schoolai` has Composer ownership plus npm/Vite dependency ownership through `composer.json` and `package.json`, including PHP `^8.3`;
- `Asyraf2003/meawpos-api` has Go module ownership through `go.mod`, including Go language version `1.26.2`;
- `Asyraf2003/kotlin-hyperpos` has Gradle/Kotlin/Android plugin ownership through Gradle files;
- current machine evidence separately shows a user-local NVM-owned Node runtime;
- repository search across the accessible user repositories found no current `flake.nix`, `shell.nix`, `.tool-versions`, `mise.toml`, devcontainer definition, Dockerfile, or common Compose file acting as a project-environment owner.

Architectural distinctions required:

1. **Project dependency graph**
   - Composer/npm/Go modules/Gradle and equivalent project-native manifests own project dependency intent.
   - Their lockfiles/native resolution state remain project lifecycle concerns.

2. **Toolchain/environment envelope**
   - runtime/compiler/interpreter versions, SDKs, system libraries, external services, and environment variables needed to execute the project are a distinct boundary from project dependency graphs.
   - ownership may remain with host/native tool managers when requirements are simple and compatible.

3. **Experimental environment**
   - temporary or project-specific tooling must not be promoted automatically into machine package intent.
   - environment isolation is valuable only when it removes real conflict, reproducibility, or experimentation cost.

4. **Local Nix role**
   - Nix is eligible only as a project-local environment envelope when a concrete project proves meaningful need for isolation, conflicting versions, reproducible system dependencies, disposable experimentation, or environment composition that native project/tool managers do not handle cleanly.
   - using Nix for a project does not automatically transfer project dependencies, machine packages, system services, or host configuration to Nix ownership.

Architectural pressure:
- ownership: current project dependencies already have clear native owners;
- coupling: project manifests are local to projects and currently avoid system-wide ownership;
- reproducibility value: project dependency manifests already provide meaningful reproducibility, while full environment reproducibility is not yet proven deficient;
- experiment frequency: development work changes frequently, making isolation potentially valuable in selected cases;
- reconciliation burden: adopting Nix as a default environment owner would add a new toolchain/PATH/environment layer across projects without a proven current need;
- state complexity: current evidence spans PHP/Node/Go/Kotlin stacks, but heterogeneity alone is not proof that native managers are failing;
- abstraction pressure: local Nix is plausible as a future per-project capability, but no current concrete project boundary proves it necessary.

Candidate ownership models:

A. **Project-native + native host/user toolchain ownership; no selected Nix role yet**
   - project manifests own project dependencies;
   - pacman/native user-local managers own host toolchains/runtime trees;
   - environment requirements may be documented/canonicalized per project using native semantics;
   - Nix remains an allowed future candidate only when a concrete project exposes a decision-relevant environment problem;
   - no permanent Nix layer is introduced merely because multiple languages exist.

B. **Nix as a default approved project-environment envelope**
   - project dependency manifests remain native, but Nix dev shells/environments become the normal outer environment mechanism;
   - improves reproducibility/isolation consistency;
   - introduces an additional environment owner across projects before current evidence demonstrates recurring conflicts or reconstruction failures.

C. **Broad Nix ownership for development software/toolchains**
   - move substantial developer runtimes/tools from pacman/NVM/native managers into Nix;
   - creates broad package/toolchain dual ownership and approaches the project's base-OS evaluation threshold.

Current evidence favors A. This is not a rejection of Nix: it means no current concrete development boundary has crossed the threshold needed to make Nix part of the target architecture. A future project may reopen a local Nix boundary with targeted evidence.

Operator decision:
- project-native mechanisms remain owners of project dependencies, including Composer, npm/package manifests, Go modules, Gradle, and equivalent project-native owners;
- toolchain/runtime envelopes currently remain owned by appropriate native host/user managers and must not be conflated with project dependency ownership;
- machine packages continue to follow Boundary 5 and native package ownership; project toolchain needs do not automatically redefine machine package architecture;
- Nix is NOT selected as the default development-environment owner at this time because current evidence shows heterogeneous stacks but not a recurring environment-management problem that justifies added abstraction;
- Nix remains an eligible local abstraction for a targeted project boundary when concrete evidence shows incompatible toolchains/versions, fragile system dependencies, expensive reconstruction, host-state contamination, native-manager collisions, difficult disposable experimentation, recurring setup reproducibility problems, or CI/deployment parity problems;
- reopening a local Nix evaluation for one project does not reopen the base-OS decision or make Nix the default for unrelated projects;
- if Nix later solves multiple local boundaries and grows into a broad developer-environment concern, that accumulation becomes abstraction pressure at the base-OS checkpoint;
- heterogeneity alone is insufficient evidence for abstraction;
- toolchain pinning, PHP/Node/Go/JDK version management, Android SDK management, development databases, containers, CI environment, per-project environment representation, and future Nix dev-shell implementation remain undecided;
- no Nix installation, flake/dev-shell creation, NVM/toolchain replacement, or project-environment mutation is authorized during Architecture Planning;
- existing GREEN remains contract.


Important non-decisions:
- exact per-project environment documentation/schema;
- toolchain pinning policy;
- PHP/Node/Go/JDK/Android SDK version-manager choices;
- database/service development environment;
- container use;
- local Nix implementation for a future project;
- CI environment;
- project secrets;
- migration of existing projects.

No Nix installation, toolchain migration, project manifest rewrite, containerization, package change, or development-environment mutation is authorized during Architecture Planning.

### Architecture Planning Boundary 10 — base-OS pressure checkpoint

Status: DECIDED — A.

Purpose:
Evaluate accumulated architecture pressure from Boundaries 1–9. This is not a distro feature comparison and must not be decided by counting how many concerns a distro can declaratively express.

Accumulated decisions and pressure:

1. **Canonical desired state**
   - Git/repository owns operator-authored desired state.
   - No system-wide configuration engine has been selected.

2. **Deployment**
   - desired state is materialized explicitly into separate live/runtime state;
   - no direct source/runtime identity is required;
   - no automatic reverse synchronization or reconciliation daemon is selected.

3. **Private/security state**
   - ownership is split by native lifecycle;
   - generated credentials, keys, authentication enrollment, and biometric state remain native-owner state rather than being pulled into one declarative secrets domain.

4. **System configuration**
   - operator-authored local policy may be Git-canonical;
   - package/upstream remains owner of package baselines;
   - generated state remains generator-owned;
   - native override/drop-in semantics are preferred when they actually exist.

5. **Software/packages**
   - pacman remains the native Arch package owner/executor;
   - AUR provenance does not create a second installed-package owner;
   - Nix is not a broad package owner;
   - user-local toolchain managers keep their native runtime ownership.

6. **Service lifecycle**
   - systemd/package presets/defaults remain native baseline;
   - Git owns only explicit operator lifecycle intent;
   - generated activation/runtime state remains systemd-owned;
   - manual/on-demand workflows are valid and preserved.

7. **Recovery**
   - recovery/rollback is layered by ownership/lifecycle;
   - no universal snapshot/generation owner is selected;
   - coordinated whole-system generations are not currently a dominant requirement.

8. **Change promotion/drift**
   - canonical-first and live-first experimentation are both valid;
   - promotion is explicit;
   - drift detection is observational rather than continuously reconciled;
   - no system-wide convergence engine is selected.

9. **Development environments**
   - project dependencies stay project-native;
   - native host/user toolchain managers remain current owners;
   - Nix is eligible only for a future project-local boundary with concrete evidence;
   - heterogeneity alone did not justify a default Nix environment layer.

Base-pressure assessment using project criteria:

- **ownership:** current target model aligns naturally with Arch/pacman/systemd/native subsystem ownership and does not require a competing global owner;
- **coupling:** added architecture is intentionally local and boundary-specific rather than cross-system;
- **state complexity:** canonical operator intent is much smaller than total live/package/runtime state and does not currently need whole-machine generation semantics;
- **recovery cost:** layered recovery is accepted; lack of atomic whole-system rollback is not currently proven to be a blocking recurring cost;
- **reproducibility value:** high where operator intent matters, but the project explicitly does not require total machine state to be declaratively reproduced;
- **rollback value:** important but boundary-specific; coordinated global generations are not selected as a requirement;
- **reconciliation burden:** current decisions deliberately avoid dual ownership and background convergence; introducing Nix broadly now would increase rather than reduce reconciliation burden;
- **hardware specificity:** laptop-specific behavior is mostly handled through native kernel/systemd/Xorg/package boundaries and does not currently require source-level distro ownership;
- **experiment frequency:** live-first experimentation remains important, and current architecture supports it without a global declarative controller;
- **abstraction pressure:** insufficient for NixOS or a source-based base at present.

NixOS threshold check:
- Nix has NOT become a dominant system concern;
- significant pacman/Nix dual ownership does NOT exist;
- no broad Nix development-environment ownership exists;
- no custom system-wide reconciliation/generation machinery has been selected;
- continuous convergence and coordinated whole-system generations are explicitly not current requirements.

Gentoo/source-level threshold check:
- source/build specialization is NOT a dominant cross-boundary concern;
- current hardware-specific paths are functioning through existing native kernel/package mechanisms;
- no repeated patch/USE/build-flag/source customization requirement is proven to justify source-based base ownership.

Candidate base decisions:

A. **Retain Arch as target base**
   - Arch remains incumbent/preferred base for the target architecture;
   - pacman/systemd/native subsystem lifecycle remain primary system owners;
   - Git-canonical operator intent and explicit materialized deployment are layered above those native owners;
   - local Nix and source-level mechanisms remain eligible future boundary tools when concrete evidence justifies them;
   - base-OS decision may be reopened only when accumulated architecture pressure materially changes.

B. **Open a bounded NixOS base evaluation before implementation**
   - justified only if current planning already demonstrates dominant need for system-wide generations, convergence, Nix ownership, or coordination;
   - current evidence does not demonstrate that threshold.

C. **Open a bounded source-oriented/Gentoo base evaluation before implementation**
   - justified only if source/build/hardware specialization is already a dominant concern;
   - current evidence does not demonstrate that threshold.

Current evidence strongly favors A.

Operator decision:
- retain Arch as the target base for Personal Arch v2 under current evidence and architecture pressure;
- this is not `Arch forever` and is not justified merely by migration cost or incumbency;
- Arch remains target base while native ownership plus bounded/local abstractions remain the lower-complexity architecture;
- Nix remains eligible for bounded/local problems when concrete evidence justifies it;
- source-level/Gentoo-like mechanisms remain eligible for bounded build, patching, or hardware-specialization problems when concrete evidence justifies them;
- reopen the NixOS/base checkpoint only when accumulated pressure becomes system-wide, such as broad Nix ownership, significant pacman/Nix dual-ownership burden, multiple boundaries requiring declarative generation/convergence, coordinated generations/rollback becoming dominant, or custom system-wide dependency/reconciliation/generation machinery substantially duplicating a declarative OS;
- reopen source-oriented/Gentoo base evaluation only when repeated source patching, compile-time customization, hardware-specific build specialization, or custom dependency/build composition becomes a dominant system concern;
- one local Nix use, one dev shell, one custom package, or one source patch is insufficient by itself to reopen the base decision;
- base re-evaluation is triggered by accumulated architectural pressure, not feature curiosity or distro preference;
- Boundaries 1–10 are CLOSED;
- no migration or live mutation is authorized before final synthesis review and explicit implementation approval.


Choosing A does not declare Arch permanently immutable. It closes the current base-selection checkpoint for this architecture version under current evidence. Re-evaluation remains evidence-triggered rather than preference-triggered.

Important non-decisions that remain implementation planning rather than base-selection questions:
- repository layout;
- deployment tooling;
- drift tooling;
- validation suites;
- package/capability manifest representation;
- privileged deployment;
- rollback implementation;
- recovery tooling;
- per-boundary private-state recovery;
- exact migration sequence.

No distro migration, Nix installation, source-based rebuild, package change, or live-system mutation is authorized during Architecture Planning.

## IMPLEMENTATION PLANNING BATCHING RULE

Decision gates are batched by dependency graph.

Batch all decisions whose evidence is sufficient, which are independent of each other, require no targeted discovery, perform no live mutation, and preserve existing GREEN.

Do not create gates for semantics already implied by Boundaries 1–10, for premature implementation details, or for choices that can be derived deterministically from prior decisions.

If a decision depends on another decision's result, close the prerequisite first and then emit the full next independent batch.

A GAP/CONFLICT/UNKNOWN-GAP blocks only the affected branch; unrelated independent decisions may continue.

Operator approval remains mandatory before live mutation and for irreversible/high-blast-radius choices.

## FINAL ARCHITECTURE SYNTHESIS

Status: COMPLETE — READY FOR OPERATOR REVIEW.
Architecture Planning Boundaries 1–10 are CLOSED.
Implementation is NOT authorized.

### Target architecture

Personal Arch v2 remains an Arch-based, native-owner-centric system.

The governing ownership flow is:

```text
operator-approved intent
        |
        v
Git canonical desired state
        |
        | explicit materialized deployment
        v
live deployed configuration
        |
        +--> native package/runtime owners
        +--> systemd/native activation
        +--> generated/native state
        +--> observed runtime behavior
```

Canonical source does not attempt to own all live bytes. It owns operator intent only where the architecture has explicitly assigned canonical ownership.

### Ownership model

| State / concern | Canonical or authority owner | Live/runtime owner |
| --- | --- | --- |
| User-session desired configuration and behavior-bearing user scripts | Git canonical desired state | Materialized live files/processes |
| Operator-authored local system policy | Git canonical operator intent | Native subsystem + materialized live system config |
| Package-owned locally modified config | Package/upstream owns baseline; Git owns operator intent relative to baseline | Package/native subsystem + live config |
| Machine software/capability requirement | Git canonical operator intent | pacman/native package manager |
| AUR/foreign Arch package | Git may own desired presence/provenance intent | pacman package database/lifecycle after installation |
| Explicit service lifecycle policy | Git canonical operator intent | systemd/native activation machinery |
| Package/vendor service baseline | package/vendor/systemd preset semantics | systemd |
| Project dependencies | project-native manifests/lockfiles | Composer/npm/Go/Gradle/equivalent project lifecycle |
| Development toolchain/runtime | operator intent only when useful | native host/user manager such as pacman/NVM/equivalent |
| Private human-authored desired config | protected canonical source is allowed | materialized/native consumer state |
| Generated credentials, crypto keys, auth enrollment, biometric state | native application/system lifecycle | native application/system lifecycle |
| Generated artifacts / activation output | authoritative inputs + owning generator | owning generator/mechanism |
| Runtime/session/cache/ephemeral state | non-canonical by default | runtime owner |
| Personal/user data | separate data-ownership/backup domain | applications/filesystem |
| Base OS | Arch for this architecture version | Arch/pacman/systemd/native Linux mechanisms |

### Canonical, deployed, generated, and runtime boundaries

The architecture distinguishes:

```text
CANONICAL DESIRED STATE
operator-approved intent
        |
        | explicit deployment
        v
DEPLOYED STATE
materialized configuration intentionally applied
        |
        +--> may later diverge through experiment/native behavior
        v
OBSERVED LIVE STATE
evidence of what the machine currently does
```

Generated state is separate:

```text
authoritative input / operator intent
        |
        v
native generator/mechanism
        |
        v
generated artifact/state
```

Generated output is not canonical merely because it persists on disk.

### Secrets/private-state classes

Sensitivity alone does not create one ownership domain.

1. **Private human-authored desired configuration**
   - may use a protected canonical source because it expresses operator intent.

2. **Generated credentials / cryptographic keys / authentication enrollment / biometric state**
   - remain owned by the native lifecycle that creates and consumes them;
   - recovery is boundary-specific and threat-model-aware;
   - reproducibility does not imply converting them into ordinary canonical config.

3. **Sensitive runtime/generated/ephemeral state**
   - remains runtime-only unless concrete evidence later establishes a different persistence/recovery requirement.

Storage, encryption, private-repository choice, escrow, export, and backup implementation remain undecided.

### Package, service, and project ownership

Package presence and service lifecycle remain separate.

```text
Git package/capability intent
        |
        v
pacman / native manager
        |
        v
installed package/runtime state
```

AUR changes provenance/installation path, not the installed Arch package owner.

```text
Git explicit lifecycle intent
        |
        v
systemd/native activation semantics
        |
        v
generated enablement + runtime state
```

Package/vendor defaults need not be redundantly copied into canonical state.

Manual/on-demand lifecycle is valid. Existing TTY → manual `startx` → Openbox remains an explicit GREEN contract.

Project dependencies remain project-owned:

```text
project repository
├─ Composer
├─ npm/package manifests
├─ Go modules
└─ Gradle/equivalent
```

Nix is not the default development-environment owner. It remains eligible for a future project-local boundary when concrete environment-management pressure is proven.

### Change promotion and drift semantics

Two change origins are valid:

```text
canonical-first
canonical candidate
→ boundary-appropriate validation
→ explicit deployment
→ live proof
→ accepted deployed state
```

```text
live-first
live experiment
→ observe/test
→ candidate
→ review against intent
→ explicit operator promotion
→ canonical desired state
→ later deployment follows canonical semantics
```

Hard rules:
- live change != canonical intent;
- successful experiment != canonical intent;
- GREEN != automatic promotion;
- no automatic reverse synchronization;
- no continuous reconciliation;
- drift detection is read-only/observational;
- byte difference != automatically semantic drift;
- package/generated/native-owner change is not drift unless it violates canonical operator intent.

Validation is proportional to risk/blast radius. Authentication, PAM, boot, encryption, and similar lockout-critical boundaries require stronger proof than ordinary desktop preference.

### Rollback and recovery semantics

ROLLBACK:
return to a known-good prior state after a change/regression.

RECOVERY:
restore required capability/state after loss, corruption, lockout, or failure.

The architecture uses layered recovery:

| Layer | Recovery / rollback semantic |
| --- | --- |
| Operator desired state | Git revision/source history |
| Materialized config | redeploy canonical desired state; exact rollback implementation deferred |
| Packages/toolchains | reconstruct via native manager from canonical intent; exact-version rollback only when justified |
| Generated artifacts | regenerate from authoritative inputs through owning mechanism |
| Credentials/keys/enrollment/biometric state | boundary-specific recovery/re-enrollment/export/backup according to lifecycle and threat model |
| Personal/user data | separate backup/recovery layer |
| Boot/auth lockout | separate operational escape/recovery paths |

No requirement exists that every layer have equal rollback strength.

### Explicit non-goals

The target architecture does NOT currently aim for:
- full-machine declarative ownership;
- byte-for-byte reproduction of all live state;
- Git ownership of package databases, caches, generated artifacts, credentials, or runtime state;
- automatic reverse synchronization from live state;
- continuous reconciliation/convergence;
- universal snapshot/restore as primary recovery semantics;
- coordinated whole-system generations as a default requirement;
- Nix as a default package, system-config, or development-environment owner;
- source-based rebuilding as a default system ownership model;
- automatic service activation from package presence;
- conversion of manual/on-demand workflows into automatic lifecycle for uniformity;
- mechanically promoting the installed package database into desired state;
- cleaning or normalizing historical/live drift merely because it exists;
- resolving deferred P2 findings as side effects of architecture migration.

### Base-OS reopen criteria

Arch remains target base while native ownership + bounded abstractions remain lower-complexity.

Open a NixOS/base evaluation only on **accumulated** pressure such as:
- Nix ownership becoming broad/system-wide;
- pacman/Nix dual ownership becoming a significant operational burden;
- multiple important boundaries requiring declarative generation/convergence;
- coordinated generations/atomic rollback becoming a dominant requirement;
- custom system-wide dependency/reconciliation/generation machinery substantially duplicating declarative-OS responsibilities.

Open a source-oriented/Gentoo-style base evaluation only on accumulated pressure such as:
- repeated source patching becoming normal operation;
- compile-time customization becoming system-wide;
- hardware-specific build specialization becoming dominant;
- custom dependency/build composition becoming a broad system concern.

One local Nix environment, one dev shell, one custom package, or one source patch is insufficient by itself.

### Implementation boundaries

These are implementation boundaries, not authorization to implement and not selections of specific tooling.

**I1 — Canonical representation and repository boundary**
- decide repository topology;
- decide public/private separation;
- decide host-specific vs portable representation;
- decide representation of operator intent for user config, system config, package/capability intent, and service lifecycle intent;
- preserve native package/generated/security ownership semantics.

**I2 — Observation, validation, and deployed-state boundary**
- define how canonical, last intentionally deployed, and observed live state can be distinguished;
- define boundary-appropriate validation;
- define read-only drift observation;
- no continuous reconciliation.

**I3 — Materialized deployment boundary**
- implement explicit canonical → live materialization;
- preserve canonical/live identity separation;
- define conflict/preflight behavior and privileged vs unprivileged application;
- no reverse synchronization;
- exact tool/mechanism remains undecided until implementation design.

**I4 — Promotion workflow boundary**
- implement explicit canonical-first and live-first promotion workflow;
- promotion remains operator-controlled;
- validation and promotion remain distinct from deployment.

**I5 — Desired-state migration boundary**
- migrate only operator-approved desired state;
- separate low-risk user/session state from higher-risk system/auth/boot policy;
- do not import package/generated/runtime state merely because it exists;
- do not reactivate historical dotfiles/profile behavior by default.

**I6 — Package and service intent boundary**
- establish current operator package/capability intent without cloning the installed dependency closure;
- establish explicit service lifecycle intent only where operator policy exists;
- preserve pacman/systemd native execution semantics.

**I7 — Private-state and recovery boundary**
- choose protected handling only for private human-authored desired config;
- design recovery separately for native security identity/credentials/keys/enrollment;
- keep personal/user data backup separate from system desired-state reconstruction.

**I8 — Historical-state retirement boundary**
- decommission or reclassify historical dotfiles/migration artifacts only after new canonical ownership and recovery proofs are GREEN;
- cleanup is last, not a prerequisite.

### Ordered migration plan

No stage below is authorized until operator approves this synthesis and the implementation direction.

**Stage 0 — Operator architecture review**
- approve/revise this synthesis;
- confirm implementation may begin;
- no mutation.

**Stage 1 — Representation decisions**
- resolve I1 decisions only: repository topology, private/public boundary, host-specific representation, intent representation;
- preserve current live system untouched;
- proof: every selected representation maps to an already-decided owner and does not create duplicate ownership.

**Stage 2 — Read-only proof layer**
- implement I2 before deployment mutation;
- establish read-only comparison/validation capable of distinguishing canonical, deployed expectation, and observed live state at the selected pilot boundary;
- proof: observation has no side effects and does not classify native/package/generated differences as drift without operator intent.

**Stage 3 — Deployment mechanism in non-destructive mode**
- implement I3 semantics with dry-run/preflight or equivalent non-mutating proof first;
- prove canonical → live direction, conflict behavior, privilege boundary, and absence of reverse sync;
- rollback path for the pilot must be explicit before first live apply.

**Stage 4 — Low-risk desired-state pilot**
- migrate one bounded, low-blast-radius operator-owned configuration slice;
- apply one slice only;
- prove expected behavior, exact ownership, rollback feasibility, and preservation of unrelated GREEN;
- only after GREEN may the same mechanism be trusted for another slice.

**Stage 5 — Session and system desired-state migration**
- migrate user-session behavior-bearing state in bounded slices;
- then migrate operator-authored system policy using native-owner semantics;
- package-owned modified files require subsystem-appropriate representation and compatibility proof;
- authentication/boot/lockout-critical state is last within this stage and requires stronger independent recovery/escape proof before mutation.

**Stage 6 — Package and service intent migration**
- establish operator-approved package/capability intent;
- establish explicit lifecycle intent without copying package presets or current runtime snapshots;
- prove pacman/systemd remain native owners;
- no pruning/removal merely because a package/unit is absent from initial canonical intent unless separately approved.

**Stage 7 — Private/recovery implementation**
- implement only the recovery/private-state mechanisms explicitly approved per boundary;
- do not collapse credentials/keys/enrollment into ordinary config management;
- keep data backup independent;
- deferred P2 findings remain separate unless explicitly promoted into this stage.

**Stage 8 — Reconstruction and retirement proof**
- perform bounded restore/rebuild/redeploy proofs appropriate to each ownership class;
- verify existing GREEN and recovery gates;
- only after proofs pass may historical dotfiles/migration artifacts be cleaned, archived, or retired;
- cleanup failure must not endanger the proven new architecture.

### Proof and rollback gates before mutation

Every live-mutation slice must pass all applicable gates.

**G1 — Ownership gate**
- exact boundary and owner are known;
- intended semantic change is explicit;
- unrelated abnormalities/P2 are excluded.

**G2 — Candidate gate**
- candidate desired state is explicit;
- boundary-appropriate syntax/semantic/native validation passes;
- secret/security state is not accidentally absorbed into the wrong ownership class.

**G3 — Rollback/recovery gate**
- rollback target or recovery path is known before mutation;
- the rollback strength is appropriate to the boundary;
- boot/authentication/lockout-critical changes require an independent escape/recovery path before apply.

**G4 — Preflight gate**
- expected live delta is observable before mutation where technically possible;
- conflicts or unrelated live drift cause STOP rather than implicit overwrite/reconciliation.

**G5 — Bounded apply gate**
- mutate one causal slice at a time;
- do not combine independent high-risk migrations merely for convenience.

**G6 — Live proof gate**
- prove the intended behavior and ownership after mutation;
- prove preserved GREEN relevant to the slice;
- observed success alone does not authorize unrelated promotion or cleanup.

**G7 — Failure gate**
- if proof fails, STOP;
- classify the failure;
- rollback/recover the current slice using its predeclared path;
- do not continue to later migration slices.

**G8 — Checkpoint gate**
- persist decision-bearing proof and accepted deployed state before advancing;
- only operator-approved behavior becomes canonical desired state.

### Final planning conclusion

Under current evidence, Personal Arch v2 is an Arch-native ownership architecture with Git-canonical operator intent layered above native Linux/package/application lifecycles.

It intentionally chooses:
- explicit ownership over total declarativity;
- materialized deployment over source/runtime identity;
- explicit promotion over reverse sync;
- observational drift over continuous reconciliation;
- layered recovery over universal restore;
- native project/tool/package/service owners over broad cross-cutting abstraction;
- evidence-triggered Nix/source-level use over default adoption.

This synthesis satisfies the Architecture Planning phase-exit content requirement: it provides an evidence-backed target ownership model and an ordered implementation plan with proof/rollback gates.

Phase transition to implementation is still BLOCKED pending explicit operator review/approval.

### Implementation Planning Stage 1 Decision 1 — canonical repository topology

Status: DECIDED — A.

Persisted repository evidence:
- `Asyraf2003/arch-blueprint` exists, is private, and is already the canonical project repository for doctrine/current-state decisions;
- it already contains architecture/evidence plus preliminary state domains under `core/` such as `home`, `packages`, `services`, `storage`, and evidence/snapshot material;
- `Asyraf2003/dotfiles` exists and is public, but Architecture Planning explicitly classified it as historical/reference rather than current authority;
- historical `dotfiles` contains executable/config material and old migration/package machinery that must not be silently reactivated;
- `Asyraf2003/dotfiles-private` exists as a private repository but is currently empty;
- generated credentials/keys/enrollment/biometric state are excluded from ordinary canonical-config ownership regardless of repository privacy.

Decision goal:
Choose the smallest repository topology that preserves the already-decided ownership classes without creating unnecessary cross-repository reconciliation.

Candidates:

A. **Single private canonical repository — `arch-blueprint`**
   - `arch-blueprint` becomes the canonical repository for operator-approved desired state as implementation proceeds;
   - public `dotfiles` remains historical/reference and may later become a publication/export target, but is not a second source of truth;
   - `dotfiles-private` remains unused unless a future concrete boundary proves a need that the canonical private repo cannot satisfy;
   - credentials/generated security identity remain excluded even though the repo is private;
   - lowest source-of-truth and reconciliation complexity.

B. **Split canonical: private system/host repo + public portable dotfiles**
   - `arch-blueprint` owns architecture, system/host-specific, and protected state;
   - `dotfiles` is promoted back into canonical ownership for a clearly bounded portable user-config subset;
   - requires explicit non-overlapping ownership rules and cross-repo reconstruction ordering;
   - preserves public/shareable dotfiles as a canonical product, but adds coordination cost.

C. **Three canonical repositories**
   - architecture/system, public portable user config, and private overlay each become separate canonical owners;
   - strongest visibility/separation;
   - highest coordination/recovery/reconciliation burden;
   - current empty `dotfiles-private` and current project goal do not provide evidence requiring this complexity.

Current evidence favors A because the existing canonical repo is already private and capable of holding operator-intent representations, while credentials/native security state remain excluded by ownership semantics rather than merely hidden by repository privacy.

Operator decision:
- `arch-blueprint` [PRIVATE] is the single canonical repository for operator-authored desired state in Personal Arch v2;
- it owns canonical architecture, operator-authored system intent, operator-authored user-session intent, package/capability intent, service/lifecycle intent, and private human-authored desired configuration when that configuration is genuinely operator intent;
- `dotfiles` [PUBLIC] remains historical/reference, is not canonical, and its old machinery must not be reactivated automatically; it may later be evaluated only as a derived/publication output if a concrete public-portable-dotfiles requirement exists;
- `dotfiles-private` [PRIVATE] is not canonical and remains unused unless a future concrete ownership/security/distribution/lifecycle requirement justifies a separate repository;
- single canonical repository does NOT mean repository ownership of all machine state;
- Boundary 3–7 ownership remains intact: generated credentials, cryptographic key material, authentication/biometric enrollment, package databases, generated systemd state, runtime state, project dependencies, personal data backups, and native application-owned generated state remain outside ordinary canonical repository ownership;
- repository splitting requires a concrete ownership, security, publication, access-control, or lifecycle reason; categorization alone is insufficient;
- no files may now be moved from `dotfiles`, historical machinery deleted/archived, `dotfiles-private` populated, symlinks created, config deployed, or live state reconciled;
- existing GREEN remains contract.


Important non-decisions:
- exact directory layout inside the selected repository;
- encryption for sensitive human-authored private config;
- public export/publication workflow;
- deployment tooling;
- host-profile schema;
- promotion tooling;
- migration of historical dotfiles.

No repository content migration or live-system mutation is authorized by this decision alone.

### Implementation Planning Stage 1 Decision 2 — portable vs host-specific desired-state representation

Status: DECIDED — B.

Prior contract:
- `arch-blueprint` [PRIVATE] is the single canonical repository;
- single-repository ownership does not imply one undifferentiated configuration class;
- native/generated/runtime/security state remains outside ordinary canonical desired-state ownership.

Persisted evidence shows both portable and host-bound operator intent:

Portable or potentially portable examples:
- user-session behavior such as shell/Openbox/Alacritty configuration and behavior-bearing user scripts, except where an individual setting explicitly depends on this machine;
- package/capability intent that is not hardware-specific;
- explicit service lifecycle policy whose semantics are operator-wide rather than tied to a device identity;
- project-independent operator workflow conventions.

Host-specific examples already proven on the current ASUS Zenbook:
- touchpad policy tied to the ASUS device identity/path and libinput/Xorg boundary;
- ASUS WMI hotkey behavior and laptop-specific control paths;
- display-backlight device behavior;
- hardware-specific audio/camera dependencies;
- boot/storage/LUKS/TPM/Secure-Boot topology;
- machine identity/hostname and any configuration whose correctness depends on this host's hardware, partitioning, firmware, or local system identity.

Historical repository material also demonstrates that some prior files mixed portable workstation behavior with machine-local assumptions. Historical material is reference only and must not define the new representation by inertia.

Required semantics:

1. **Portable operator intent**
   - state whose intended semantics are not proven to depend on one physical host;
   - may be reused on another compatible Arch machine without pretending hardware/runtime identity is identical.

2. **Host-specific operator intent**
   - state whose correctness or desired behavior depends on a particular host identity, hardware topology, boot/storage layout, device path/identity, or host-only policy;
   - must be represented explicitly as host-scoped intent rather than hidden inside generic portable state.

3. **Native/generated/runtime state**
   - remains outside both categories when ownership belongs to a native generator/application/runtime lifecycle;
   - host specificity alone does not make generated state canonical.

Architectural pressure:
- portability value: meaningful because the project explicitly targets recovery/reconstruction and future implementation changes;
- hardware specificity: real and already proven across several laptop boundaries;
- ownership clarity: implicit host assumptions inside generic config would make reconstruction on another machine ambiguous;
- permanent complexity: building a generalized multi-host abstraction framework is not justified because only one active host is currently proven;
- recovery: explicit host scoping helps distinguish reusable operator intent from hardware-bound reconstruction steps;
- reconciliation burden: one repo with explicit host scoping avoids cross-repo coordination.

Candidates:

A. **Treat all canonical desired state as current-host state**
   - simplest representation for one machine;
   - portable reuse is incidental;
   - weak distinction between reusable intent and host-bound assumptions;
   - future reconstruction on another machine would require rediscovery of which parts were actually portable.

B. **Portable-by-default with explicit host-specific scope**
   - canonical desired state is portable/shared when no concrete host dependency is proven;
   - host-bound intent is explicitly scoped to the relevant host;
   - host-specific scope is used only where evidence requires it, not as a blanket wrapper around everything;
   - exact directory/profile/template mechanism remains undecided;
   - no requirement for generic multi-host templating or inheritance machinery.

C. **Generalized multi-host abstraction now**
   - introduce parameterized host profiles/templates/conditional composition as a first-class framework before multiple host requirements exist;
   - highest abstraction cost and current evidence does not justify it.

Current evidence favors B because it makes real hardware/identity coupling visible without inventing a generalized fleet-management framework for a single operator machine.

Operator decision:
- portable-by-default applies only to operator intent that has no concrete host/hardware/identity dependency;
- host scope must be earned by evidence, but portability must not be forced through abstraction;
- state that is factually relevant only to the Zenbook is represented as host-specific intent without introducing a generalized host framework;
- native/generated/runtime/security state remains outside ordinary canonical desired state regardless of host specificity;
- exact host identifier, directory layout, overlay/inheritance mechanism, templates/variables, file split/duplication, deployment resolution, and future second-host support remain undecided;
- no live file migration, templating, host-profile generation, symlink creation, deployment, or historical cleanup is authorized;
- existing GREEN remains contract.

Important non-decisions:
- exact host identifier/name in repository structure;
- directory layout;
- overlay/inheritance mechanism;
- templates/variables;
- whether any particular existing file is split or duplicated;
- deployment resolution logic;
- future second-host support.

No live file migration, templating, host-profile generation, symlink creation, deployment, or historical cleanup is authorized by this decision.

### Implementation Planning Stage 1 Decision 3 — operator-owned file/script source representation

Status: DECIDED — A.

Exact scope:
Fully operator-authored, canonical-eligible text configuration and behavior-bearing scripts in user or system scope. This excludes package-owned baselines, generated/runtime state, credentials/keys/enrollment, and project dependencies.

Relevant FACT:
- Boundary 1/4 assigns Git ownership to operator-authored desired state;
- Boundary 2 requires canonical and live state to remain separate identities;
- current behavior-bearing examples are ordinary text/XML/TOML/shell/systemd-style source files/scripts;
- no evidence currently requires a general config-generation DSL.

Options:
A. **Native-source-first**
   - store intended file/script content in its native source form by default;
   - use templates/generation only for a concrete boundary that proves a need;
   - metadata such as target path/ownership/validation may be represented separately later.
B. **Generated-manifest-first**
   - represent settings primarily in a higher-level manifest and generate native files.
C. **Snapshot-first**
   - preserve live file trees/snapshots as canonical payload and derive desired state from them.

Recommendation: A.

Operator decision:
- use a minimal deterministic file materializer as the deployment mechanism class;
- canonical native payload → explicit deterministic materialization → live native target;
- preflight, rollback capture, proof, and receipt surround the mutation;
- do not generalize the pilot into tree-sync/config-management machinery until multiple concrete slices prove the same need;
- exact materialization primitive, wrapper/tool language, canonical/target path schema, metadata declaration format, multi-file behavior, and later privileged deployment path remain undecided implementation details;
- no file is deployed now;
- existing GREEN remains contract.

Operator decision:
- the required receipt semantics retain only the latest successful intentional-deployment checkpoint;
- Git remains owner of desired-state history; receipt is not a deployment history system;
- a failed deployment attempt MUST NOT replace or advance the latest successful deployment receipt;
- if last successful receipt = X and approved canonical desired = Y but deployment Y fails, then last successful deployment remains X and observed live is whatever evidence actually proves after failure;
- failed-attempt diagnostics may exist as transient/logging evidence but are not a successful deployment checkpoint and their retention/history is not an architecture requirement;
- receipt update must not claim success before deployment plus all required proof gates succeed;
- exact atomic replacement mechanism remains undecided;
- receipt path/schema, target/slice granularity, atomic replacement implementation, failed-attempt diagnostic handling, and first-deployment UX remain undecided;
- no receipt storage is created now;
- existing GREEN remains contract.

Operator decision:
- use Alacritty as the initial low-blast-radius pilot;
- Alacritty is only a proving boundary for desired/deployed/observed semantics and deployment workflow;
- this selection grants no special architectural ownership to Alacritty and does not authorize generalizing the pilot mechanism before it proves useful;
- do not migrate or modify the live Alacritty configuration now;
- exact canonical path, comparison algorithm, validation commands, deployment mechanism, rollback implementation, and migration of current live Alacritty config remain undecided;
- existing GREEN remains contract.

Operator decision:
- canonicalize human-authored structure/intent while keeping actual secret values external until a protection mechanism is explicitly selected;
- a private repository is not treated as a secret vault;
- do not commit plaintext secret values to Git history merely because the repository is private;
- generated credentials, cryptographic keys, biometric enrollment, keyring state, and other native-owned secret state remain governed by Boundary 3 and are not pulled into this representation decision;
- encryption/secret manager, value injection/materialization, rotation, escrow/recovery, and concrete secret-bearing configs remain undecided;
- no secret is read, moved, copied, exported, or committed;
- existing GREEN remains contract.

Operator decision:
- native-source-first is the default representation for canonical operator-owned files and scripts;
- canonical source should use the native subsystem format while no concrete transformation/template/generation requirement exists;
- template/generator use is a boundary-specific exception, not a default representation layer;
- this does not select repository paths, target-path metadata, ownership/mode metadata, templating machinery, or deployment tooling;
- no live file copying or migration is authorized;
- existing GREEN remains contract.

Consequence:
Keeps operator intent inspectable in the same language/format consumed by the native subsystem and avoids inventing a generator for simple files. It does not select deployment tooling or repository paths.

Still undecided:
- exact directory layout;
- target-path metadata format;
- templating mechanism for boundaries that later prove it necessary;
- file ownership/mode metadata representation;
- deployment tool.

No live file copying or migration is authorized.

### Implementation Planning Stage 1 Decision 4 — package/capability intent representation

Status: DECIDED — B.

Exact scope:
How canonical machine software intent expresses direct operator requirements. It does not define the package list, install tool, version policy, profiles, or removal behavior.

Relevant FACT:
- pacman remains the installed-package owner;
- canonical intent must not be generated from the whole installed package DB;
- AUR is provenance/install-path distinction, not a second installed-package owner;
- historical profile machinery is reference only;
- current evidence does not prove a need for a general capability resolver.

Options:
A. **Package-name-only**
   - every direct requirement is represented as a concrete package name.
B. **Minimal hybrid**
   - concrete package requirement is the default;
   - use an explicit semantic capability only where the operator requirement is genuinely provider-independent or multiple interchangeable providers matter;
   - capability records must bind to a concrete native implementation before deployment.
C. **Capability-first abstraction**
   - model software primarily as semantic capabilities with provider mapping/resolution for most requirements.

Recommendation: B.

Operator decision:
- use bounded pre-apply rollback capture;
- before first mutation, capture the exact pre-apply target state required to restore existing GREEN;
- capture only metadata genuinely required for faithful restoration;
- validate that the rollback capture is usable before mutation is authorized;
- rollback capture is generated/transient recovery state, not canonical desired state, not deployment receipt, not a general backup system, and not justification for whole-system snapshots;
- for first deployment canonical=Y, receipt=NONE, live GREEN=X, rollback capture must allow restoration to the relevant pre-apply X if materialization or required proof fails;
- successful receipt update occurs ONLY AFTER successful materialization plus required live proof;
- if apply or proof fails, previous successful receipt remains unchanged, rollback/recovery path is used according to failure semantics, and Y must not be claimed successfully deployed;
- direction remains canonical → live; automatic reverse sync remains forbidden;
- exact materialization primitive, wrapper/tool language, identity/hash algorithm, precondition implementation, rollback capture path/format/retention, restore primitive, receipt path/schema, and validation/proof commands remain undecided implementation details;
- no rollback artifact is created now;
- existing GREEN remains contract.

Operator decision:
- use a fail-closed optimistic precondition;
- preflight must capture identity of the live target state actually reviewed;
- apply may mutate only if the relevant target precondition still holds;
- if the target changes after review: STOP → re-observe → re-review → explicit approval/apply again;
- never overwrite a changed target silently;
- the precondition is scoped only to state causally relevant to the deployment target; unrelated changes outside the target must not block deployment without a causal reason;
- no persistent lock, daemon, or continuous enforcement is required;
- exact identity/hash algorithm, precondition implementation, CLI UX, preflight/apply command shape, and filesystem race-handling primitive remain undecided implementation details;
- no lock or precondition state is created now;
- existing GREEN remains contract.

Operator decision:
- observer must distinguish explicit three-state relations: canonical desired ↔ latest successful deployed, latest successful deployed ↔ observed live, and canonical desired ↔ observed live;
- NO-RECEIPT is a first-class state;
- the model must distinguish at minimum: never deployed; desired changed since last successful deployment; live changed since last successful deployment; desired and live currently converge while receipt differs; desired/deployed/live all equal;
- do not reduce these conditions to a single drift boolean;
- do not build a generalized state/event graph or reconciliation engine;
- reporting labels, UX, exit codes, serialization format, content-ID implementation, and semantic-drift messages remain implementation details;
- no observer is executed or implemented now;
- existing GREEN remains contract.

Operator decision:
- successful receipt must identify exact deployed content without storing the deployed payload;
- Git revision may be recorded as provenance/context, but exact content identity is the evidence needed to prove partial/sliced deployment precisely;
- receipt remains minimal: no deployed payload, no secret values, no duplicate canonical snapshot, and no deployment-history database;
- exact hash/content-ID algorithm, schema, path, Git-revision requirement, metadata fields, and storage implementation remain implementation details;
- no receipt is created now;
- existing GREEN remains contract.

Operator decision:
- use current live Alacritty as migration-input candidate because it is observed GREEN state and historical dotfiles are not authority;
- observed GREEN does NOT mean every current byte/setting is automatically desired intent;
- live state is evidence/candidate for review;
- promotion to canonical remains an explicit operator decision;
- do not use historical dotfiles as bootstrap authority;
- do not redesign Alacritty from scratch without a concrete requirement;
- exact canonical path, content capture/review procedure, possible intentional setting changes before first deployment, and promotion tooling remain undecided;
- no live Alacritty file is copied, edited, or promoted now;
- existing GREEN remains contract.

Operator decision:
- before the first successful Personal Arch v2 deployment, last-intentionally-deployed status is explicitly absent / NO-RECEIPT;
- valid state is canonical desired = X, last intentionally deployed = NONE, observed live = Y;
- do not bootstrap or fabricate a receipt from current live state;
- do not treat a canonical revision as implicitly deployed;
- existing live GREEN remains valid as observed state and migration-input evidence, but its provenance is not a Personal Arch v2 deployment;
- first-deployment UX/command and no-receipt presentation remain undecided;
- no receipt or baseline is created now;
- existing GREEN remains contract.

Operator decision:
- use layered content + semantic observation;
- exact-content comparison produces FACT about identity/divergence: canonical content == observed content or canonical content != observed content;
- content difference does not automatically become semantic/behavioral drift;
- semantic interpretation is boundary-specific and uses native meaning/validation only when decision-relevant;
- do not build a generic semantic normalization/parser engine;
- for simple boundaries such as Alacritty, exact identity remains useful deployment/comparison evidence even though semantic drift is a separate classification;
- hash algorithm, comparison/diff tooling, native semantic validators, reporting format, and exact receipt evidence fields remain undecided;
- no live comparison is run now;
- existing GREEN remains contract.

Operator decision:
- use an explicit generated deployment receipt/checkpoint to distinguish canonical desired, last intentionally deployed, and observed live state;
- canonical desired answers what the operator currently wants;
- deployment receipt answers what was last intentionally deployed;
- observed live answers what currently exists/effectively runs;
- deployment receipt is generated deployment state, not canonical desired state;
- receipt must remain minimal and evidence-oriented; do not turn it into a generalized deployment database, reconciliation state store, or history system without a concrete requirement;
- Git remains owner of canonical desired-state history;
- receipt must not write back canonical intent automatically, become reverse sync, store secret values, take ownership of native runtime/generated state, or be treated as proof that current live still equals deployed state;
- receipt proves only enough about an intentional deployment event/state for later comparison;
- live-first experiment remains valid: canonical=X, last intentionally deployed=X, observed live=Y, with Y remaining observed/candidate until explicit promotion;
- exact receipt path, schema, revision/hash identity, per-target evidence, retention, and behavior before first receipt remain undecided;
- no receipt is created now;
- existing GREEN remains contract.

Operator decision:
- use a minimal hybrid representation;
- concrete native package name is the default representation of machine software intent;
- semantic capability is used only when the requirement is genuinely provider-independent or has genuinely interchangeable providers;
- do not build a generic capability resolver;
- before deployment, every semantic capability must have a concrete native binding executable by the owning package mechanism;
- exact manifest syntax, actual package/capability set, AUR helper, version pinning, host-specific sets, pruning/removal semantics, and installation implementation remain undecided;
- no package state is changed;
- existing GREEN remains contract.

Consequence:
Preserves direct pacman/AUR reconstruction where the package itself is the intent, while avoiding hard-coding a package name when the actual requirement is a provider-independent capability. No generalized dependency/profile engine is introduced.

Still undecided:
- exact manifest syntax;
- actual desired package/capability set;
- AUR helper;
- version pinning;
- host-specific package sets;
- pruning/removal semantics;
- installation implementation.

No package state is changed.

### Implementation Planning Stage 1 Decision 5 — secret-bearing human-authored desired configuration

Status: DECIDED — A.

Exact scope:
Human-authored desired configuration that is operator-owned but contains secret-bearing values. This does NOT include generated credentials, cryptographic keys, authentication enrollment, biometric state, or native credential-store data, which remain native-owner state.

Relevant FACT:
- arch-blueprint is private but repository privacy does not redefine lifecycle ownership;
- Boundary 3 allows protected canonical source for human-authored private desired config but left storage/encryption implementation undecided;
- no secret-management mechanism has yet been justified or selected.

Options:
A. **Structure/intent canonical, secret value external until a protection mechanism is explicitly selected**
   - canonical source may contain non-secret structure, placeholders/references, and required semantics;
   - actual secret-bearing values are not committed as ordinary plaintext merely because the repo is private;
   - exact secure storage/encryption mechanism remains a later bounded decision.
B. **Plaintext secret-bearing values allowed in the private canonical repo**
   - lowest implementation complexity;
   - repository compromise/history becomes direct secret exposure.
C. **Require an encrypted-secret format now**
   - choose encrypted canonical secret payloads as part of Stage 1;
   - forces secret-management machinery before a concrete mechanism/threat-model decision.

Recommendation: A.

Consequence:
Preserves canonical intent without prematurely selecting SOPS/age/password-manager machinery and without treating a private Git repo as a credential vault.

Still undecided:
- encryption/secret manager;
- value injection/materialization method;
- rotation;
- escrow/recovery;
- which concrete configs actually contain secret-bearing values.

No secret is read, moved, copied, exported, or committed.


## STAGE 1 COMPLETION

Status: CLOSED.

Closed representation decisions:
- Decision 1: single private canonical repository = `arch-blueprint`;
- Decision 2: portable-by-default only where no concrete host dependency exists; explicit host scope is evidence-earned;
- Decision 3: native-source-first for operator-owned files/scripts;
- Decision 4: minimal hybrid package/capability representation;
- Decision 5: canonical structure/intent for secret-bearing human-authored config while actual secret values remain external until a protection mechanism is selected.

No additional Stage 1 operator gate is currently justified.

The following remain intentionally deferred because they are implementation details or depend on concrete later slices:
- exact directory names/layout;
- target-path metadata syntax;
- file owner/group/mode metadata representation;
- host overlay/inheritance syntax and collision resolution;
- package/capability manifest syntax;
- secret storage/encryption/injection mechanism;
- public export workflow;
- deployment/promotion tooling.

Derived constraints that do not require another operator decision:
- desired-state content and observational evidence/snapshots must remain semantically distinguishable even when stored in the same repository;
- evidence/snapshots do not become desired state by location or existence;
- generated/runtime/native-security state remains outside ordinary canonical desired-state payload;
- representation details must be chosen only when a concrete implementation slice makes them causal.


### Implementation Planning Stage 2 Decision 6 — initial pilot boundary

Status: DECIDED — A.

Exact scope:
Select the first low-risk managed boundary used to prove read-only canonical/deployed/live observation and later non-destructive deployment semantics. This selects a pilot only; it does not migrate the file now.

Relevant FACT:
- live Alacritty configuration is behavior-bearing, user-owned/local state and was proven not exactly recoverable from historical repository state;
- live Bash startup files are behavior-bearing but affect every interactive/login shell and initialize multiple dependencies;
- live Openbox configuration is behavior-bearing but directly controls the graphical session, keybindings, and session workflow;
- Stage 4 requires a low-blast-radius pilot before broader session/system migration.

Options:
A. **Alacritty configuration pilot**
   - ordinary user config;
   - low blast radius relative to shell/session/auth/boot boundaries;
   - native-source representation is straightforward;
   - failure does not prevent TTY login or Openbox startup.
B. **Bash startup pilot**
   - highly visible and easy to test;
   - larger blast radius because it affects shell startup and current NVM/SSH/fzf/zoxide behavior.
C. **Openbox configuration pilot**
   - directly representative of the desktop desired-state problem;
   - larger blast radius because it affects the active graphical session and keybindings.

Recommendation: A.

Consequence:
Alacritty becomes the first concrete boundary for Stage 2 observation/validation design and later Stage 3/4 dry-run/pilot work. This does not make Alacritty special in the final architecture.

Still undecided:
- exact canonical repository path;
- comparison algorithm;
- validation commands;
- deployment mechanism;
- rollback implementation;
- migration of the current live Alacritty config.

No live file is read/written by this decision beyond already-persisted evidence.

### Implementation Planning Stage 2 Decision 7 — deployed-state checkpoint semantics

Status: DECIDED — B.

Exact scope:
Define how the system distinguishes `canonical desired`, `last intentionally deployed`, and `observed live` state after deployment exists. This decides semantics, not storage path or tooling.

Relevant FACT:
- Boundary 2 requires canonical and runtime state to remain separate identities;
- Boundary 8 allows live drift/experimentation and forbids automatic reverse sync;
- final synthesis explicitly requires Stage 2 to distinguish canonical, last intentionally deployed, and observed live state;
- deriving `last deployed` from current live state would collapse deployed and observed state after any live-first experiment.

Options:
A. **Two-state only: canonical vs current live**
   - simplest;
   - cannot distinguish intentional deployment from later live experimentation/drift.
B. **Explicit deployment receipt/checkpoint**
   - successful deployment records a generated, non-canonical receipt/checkpoint identifying what canonical revision/state was intentionally applied and enough boundary-specific proof data to compare later;
   - receipt is generated deployment state, not operator desired state;
   - exact location/format/content remains implementation-specific.
C. **Git automatically records deployed state**
   - deployment mutates canonical history/metadata automatically to record live deployment;
   - couples runtime deployment back into canonical source and risks violating one-way ownership semantics.

Recommendation: B.

Consequence:
The architecture can later answer three separate questions: what is desired, what was intentionally applied, and what exists now, without reverse-syncing live state into Git.

Still undecided:
- receipt location;
- schema;
- whether it stores revision IDs, semantic hashes, per-target proof, or a subset;
- retention/history;
- comparison tooling;
- behavior before the first deployment receipt exists.

No receipt is created now.


### Implementation Planning Stage 2 Decision 8 — observed-state comparison semantics

Status: DECIDED — B.

Exact scope:
Define how read-only observation distinguishes exact source/content difference from semantic drift for canonical-owned native files, beginning with the Alacritty pilot. This does not choose a diff/hash/parser tool.

Relevant FACT:
- Boundary 8 already states byte difference does not automatically equal semantic drift;
- Decision 3 selected native-source-first representation;
- the Alacritty pilot is a fully operator-owned native TOML file with no proven include/import/delegation;
- deployment receipts need enough evidence to identify intentional deployed content, while live observation must remain capable of reporting later divergence.

Options:
A. **Exact-content-only comparison**
   - byte/hash identity is the sole drift criterion;
   - simple, but conflates harmless textual differences with semantic drift.
B. **Layered content + semantic observation**
   - exact content identity/difference may be recorded as factual content state;
   - semantic drift is evaluated separately using boundary-native meaning/validation when decision-relevant;
   - an exact-content mismatch is not silently ignored, but it is not automatically labeled behavioral/semantic drift;
   - no generic semantic-normalization engine is implied.
C. **Semantic-only normalized comparison**
   - ignore exact content identity and compare only normalized/effective semantics;
   - loses simple source/deployment identity and requires stronger parser/normalization machinery.

Recommendation: B.

Consequence:
For the pilot, observation can say `content differs` without pretending that the machine behavior necessarily differs. Deployment identity can still use exact content evidence where useful, while semantic validation remains boundary-specific.

Still undecided:
- hash algorithm;
- diff tool;
- parser/native validator;
- semantic normalization rules, if any;
- display/report format;
- exact receipt evidence fields.

No live comparison is run now.

### Implementation Planning Stage 2 Decision 9 — state before the first deployment receipt

Status: DECIDED — B.

Exact scope:
Define provenance semantics before Personal Arch v2 has ever intentionally deployed a managed target and therefore no deployment receipt exists.

Relevant FACT:
- current live Alacritty config predates the new deployment architecture;
- current live behavior is evidence/observed state and is GREEN, but there is no Personal Arch v2 deployment event proving it was intentionally applied from canonical desired state;
- Decision 7 says a receipt proves an intentional deployment event/state and must not be synthesized from observation.

Options:
A. **Bootstrap receipt from current live state**
   - mark the observed live config as last deployed without an actual deployment event.
B. **Explicit NO-RECEIPT / provenance-unknown state**
   - canonical may exist and live may be observed, but `last intentionally deployed by Personal Arch v2` is unknown/absent until the first successful intentional deployment;
   - current GREEN may be used as migration evidence/candidate, not retroactively labeled deployed.
C. **Treat current canonical revision as implicitly deployed**
   - assumes deployment provenance from desired state without a deployment event.

Recommendation: B.

Consequence:
The first migration remains epistemically honest: existing live state is preserved as observed GREEN, but the system does not fabricate deployment history.

Still undecided:
- UI/wording for the no-receipt state;
- how first deployment preflight presents current-live vs canonical candidate;
- exact migration/bootstrap command.

No receipt or baseline is created now.

### Implementation Planning Stage 2 Decision 10 — deployment receipt retention semantics

Status: DECIDED — A.

Exact scope:
Decide whether generated deployment receipts are only a latest-known deployment checkpoint or become their own historical event store. This does not choose path/schema/storage implementation.

Relevant FACT:
- Git already owns canonical desired-state history;
- Decision 7 requires receipt to remain minimal/evidence-oriented and explicitly rejects a generalized deployment history/database without a concrete requirement;
- rollback/recovery semantics are layered and do not require receipt history to replace Git history.

Options:
A. **Latest successful deployment checkpoint only**
   - architecture requires only the latest valid intentional-deployment evidence for the managed boundary/slice;
   - older receipt history is not a required architectural capability;
   - exact replacement/atomic-write mechanism is deferred.
B. **Append-only deployment receipt history**
   - retain every deployment event as a separate history stream;
   - provides richer audit data but duplicates part of Git/change history and adds state management.
C. **Ephemeral receipt**
   - receipt exists only during deployment and is discarded afterward;
   - fails to preserve the `last intentionally deployed` distinction for later drift observation.

Recommendation: A.

Consequence:
Receipt remains a checkpoint, not a second history database. Git continues to own desired-state history; the receipt only anchors the latest known intentional deployment for later comparison.

Still undecided:
- receipt path;
- schema;
- atomic replacement strategy;
- whether one logical receipt covers one target, one slice, or another bounded unit;
- retention of temporary/failed-attempt diagnostics.

No receipt storage is created now.


### Implementation Planning Stage 2 Decision 11 — initial canonical candidate provenance

Status: DECIDED — B.

Exact scope:
Choose the provenance policy for the first canonical Alacritty candidate. This decides what source is eligible to become the initial desired-state candidate; it does not copy or promote anything now.

Relevant FACT:
- current live Alacritty is GREEN, self-contained, user-owned, and not exactly recoverable from historical dotfiles;
- historical dotfiles Alacritty content differs and is explicitly non-authoritative;
- Boundary 8 permits live-first experimentation/migration input but requires explicit operator promotion before observed state becomes canonical intent;
- existing GREEN must not be normalized merely to match historical repository state.

Options:
A. **Historical-source bootstrap**
   - use historical dotfiles Alacritty content as the initial canonical candidate;
   - conflicts with current authority hierarchy unless the operator explicitly chooses to restore historical behavior.
B. **Current-live-as-candidate, explicit promotion required**
   - treat current live Alacritty content/behavior as migration-input evidence and the default source for constructing the initial candidate;
   - it remains observed/candidate state until explicitly reviewed/promoted;
   - no automatic copy/live-to-canonical synchronization is implied.
C. **Redesign from scratch before pilot**
   - create new desired Alacritty behavior independent of both current live and historical state;
   - increases change surface before the deployment mechanism itself has been proven.

Recommendation: B.

Consequence:
The pilot preserves current GREEN behavior by default while remaining epistemically correct: current live is not canonical until an explicit promotion step accepts it.

Still undecided:
- exact canonical file/path;
- exact content capture/review procedure;
- whether any current setting is intentionally changed before first deployment;
- promotion command/tool.

No live Alacritty file is copied, read back, edited, or promoted now.

### Implementation Planning Stage 2 Decision 12 — minimal successful-receipt identity

Status: DECIDED — B.

Exact scope:
Define the minimum identity semantics a successful deployment receipt must carry so later observation can know what content was intentionally deployed. This does not choose hash algorithm, schema, path, or storage implementation.

Relevant FACT:
- receipt must be minimal and evidence-oriented;
- Git owns desired-state history;
- Decision 8 keeps exact content identity useful as deployment/comparison evidence;
- one Git revision may contain changes for multiple managed targets, so repository revision alone does not necessarily identify the exact deployed target content;
- receipt must not store secret values or become a snapshot/history database.

Options:
A. **Canonical revision identity only**
   - record only the canonical Git revision associated with deployment;
   - simple, but weak for identifying exact per-target content in partial/sliced deployments.
B. **Exact deployed-content identity + optional canonical revision context**
   - receipt must identify the exact intentionally deployed content for its managed unit without storing the content itself;
   - canonical Git revision may be included as useful provenance/context but is not sufficient by itself;
   - exact identity mechanism remains undecided.
C. **Full deployed-content snapshot in receipt**
   - store the deployed source payload inside receipt state;
   - duplicates canonical content and pushes receipt toward a secondary state database.

Recommendation: B.

Consequence:
Receipt can later distinguish `this exact content was intentionally deployed` without duplicating Git or storing the file/secret payload.

Still undecided:
- hash/content-ID algorithm;
- receipt schema/path;
- whether Git revision context is mandatory or optional in implementation;
- target/slice granularity;
- file metadata identity fields.

No receipt is created now.

### Implementation Planning Stage 2 Decision 13 — three-state observation relation model

Status: DECIDED — B.

Exact scope:
Define which relations the read-only observer must distinguish among canonical desired, latest successful deployment receipt, and observed live. This is semantic output, not UI/tooling.

Relevant FACT:
- Decision 7 established three distinct state classes;
- Decision 9 permits canonical=X, receipt=NONE, live=Y before first deployment;
- live-first experimentation permits canonical=X, receipt=X, live=Y;
- canonical intent may change after deployment, yielding canonical=Y, receipt=X, live=X before the next deployment;
- collapsing these cases into a single `drift/no-drift` bit loses decision-relevant provenance.

Options:
A. **Canonical-vs-live only**
   - observer reports whether current live matches current desired state;
   - cannot distinguish pending desired change from post-deployment live divergence.
B. **Explicit three-state relations**
   - observer distinguishes at minimum:
     - canonical vs latest successful deployed identity;
     - latest successful deployed identity vs observed live;
     - canonical vs observed live as current convergence observation;
   - NO-RECEIPT remains an explicit state rather than fabricated equality;
   - semantic labels remain boundary-specific where exact-content relations do not establish behavior.
C. **Generalized state graph/event model**
   - represent arbitrary historical states/transitions and deployment events;
   - exceeds the current minimal receipt/checkpoint requirement.

Recommendation: B.

Consequence:
The observer can tell apart `desired changed but live still equals last deployment`, `live changed after deployment`, `never deployed`, and `currently converged` without creating a reconciliation engine.

Still undecided:
- report labels/UX;
- exit codes;
- serialization format;
- exact content-ID comparison implementation;
- semantic drift messages.

No observer is executed or implemented now.


## STAGE 2 COMPLETION

Status: CLOSED.

Closed contracts:
- Decision 6: Alacritty is the initial low-blast-radius proving boundary only;
- Decision 7: generated deployment receipt separates canonical desired, last intentionally deployed, and observed live state;
- Decision 8: exact-content divergence is FACT; semantic/behavioral drift is separately boundary-specific;
- Decision 9: before first successful Personal Arch v2 deployment, last-intentionally-deployed = NO-RECEIPT;
- Decision 10: only latest successful deployment checkpoint is required; failed attempts never advance it;
- Decision 11: current live Alacritty is migration-input candidate evidence, not automatic desired intent;
- Decision 12: receipt identifies exact deployed content without storing payload; Git revision is provenance/context only;
- Decision 13: observer distinguishes three explicit relations and does not collapse them into one drift boolean.

Stage 2 exit criterion is satisfied:
- canonical/deployed/observed semantics are explicit;
- first-deployment provenance is explicit;
- successful-vs-failed receipt semantics are explicit;
- observation distinguishes exact content facts from semantic classification;
- low-risk pilot boundary is selected;
- no unresolved decision-bearing observation/validation semantics are required before Stage 3.

Intentionally carried implementation details:
- hash/content-ID algorithm;
- diff/comparison tool;
- Alacritty native validator command;
- reporting format / labels / exit codes;
- receipt path/schema/serialization;
- target/slice implementation granularity;
- atomic receipt replacement implementation;
- failed-attempt diagnostic handling;
- first-deployment UX/command;
- exact canonical Alacritty path and candidate review/capture procedure.

These are not Stage 2 operator-policy gates and must be resolved only when causal in the appropriate implementation design.


### Implementation Planning Stage 3 Decision 14 — deployment mechanism class

Status: DECIDED — A.

Exact scope:
Select the mechanism class for canonical → live materialization of the Alacritty pilot. This decides architectural shape, not the exact command/tool implementation.

Relevant FACT:
- Boundary 2 requires explicit materialized deployment and separate canonical/live identity;
- symlink/source-runtime identity was rejected by architecture;
- continuous reconciliation/config-management engines were not selected;
- Alacritty pilot is one ordinary user-owned native config file;
- the project goal prefers the least permanent machinery satisfying the proven need.

Options:
A. **Minimal deterministic file materializer**
   - explicit one-way canonical → target materialization for managed file slices;
   - native file content remains the payload;
   - preflight, rollback capture, apply, proof, and receipt semantics are layered around the operation;
   - exact underlying primitive (`install`, copy+rename, another standard primitive, or a small wrapper) remains implementation detail.
B. **Tree synchronization mechanism as primary deployment model**
   - synchronize broader directory trees from canonical to live;
   - convenient for many files but increases accidental-scope/overwrite pressure for the single-file pilot.
C. **General configuration-management/reconciliation engine**
   - introduce a generalized deployment framework/controller now;
   - exceeds current evidence and conflicts with the no-continuous-reconciliation direction.

Recommendation: A.

Consequence:
The pilot proves the smallest reusable materialization contract without prematurely choosing a broad config-management framework. Generalization is earned only after multiple slices prove the same need.

Still undecided:
- exact command/tool;
- wrapper language, if any;
- canonical/target path schema;
- metadata declaration format;
- multi-file batching implementation;
- privileged deployment path for later system files.

No file is deployed now.

### Implementation Planning Stage 3 Decision 15 — preflight conflict / stale-observation policy

Status: DECIDED — B.

Exact scope:
Define what happens if the live target changes between read-only preflight/review and apply, or otherwise differs from the live precondition the apply was approved against.

Relevant FACT:
- live-first experimentation is valid;
- automatic reverse sync is forbidden;
- G4 requires unexpected live conflict to STOP rather than be implicitly overwritten;
- current live may diverge from canonical for legitimate reasons;
- blindly overwriting a newly changed live file would destroy unreviewed candidate state.

Options:
A. **Last-writer-wins overwrite**
   - deployment writes canonical content regardless of intervening live changes.
B. **Fail-closed optimistic precondition**
   - preflight records/derives the exact live precondition identity it inspected;
   - apply proceeds only if the target still matches that approved precondition (or an explicitly defined expected absence);
   - if live changed after preflight, STOP and re-observe/review;
   - no lock daemon or background reconciliation is required.
C. **Persistent lock/managed-state enforcement**
   - lock or continuously guard managed files against live changes;
   - conflicts with allowed live-first experimentation and adds permanent machinery.

Recommendation: B.

Consequence:
A reviewed canonical delta cannot silently overwrite a live experiment/change that appeared after review. The system behaves like optimistic concurrency rather than reconciliation.

Still undecided:
- exact precondition identity algorithm;
- time window between preflight and apply;
- CLI UX when conflict occurs;
- whether preflight/apply are one command or two phases;
- filesystem race-handling primitive.

No lock or precondition state is created now.

### Implementation Planning Stage 3 Decision 16 — pilot rollback capture semantics

Status: DECIDED — B.

Exact scope:
Define what rollback material must exist before the first live Alacritty apply, especially because first deployment has NO-RECEIPT and current GREEN live content may not yet exist in canonical history.

Relevant FACT:
- G3 requires rollback/recovery path before mutation;
- first deployment explicitly has NO-RECEIPT;
- current live Alacritty is GREEN observed state but is not automatically canonical;
- Git history alone cannot guarantee restoration of the exact pre-apply live file on the first deployment;
- whole-system snapshot semantics were rejected as the primary recovery model.

Options:
A. **Canonical-history-only rollback**
   - rollback always redeploys a prior Git revision;
   - insufficient for the first pilot if the exact pre-apply GREEN state is not yet canonical.
B. **Bounded pre-apply rollback capture**
   - before mutation, capture the exact current managed target state needed to restore the slice if apply/proof fails;
   - rollback capture is generated/transient recovery state, not canonical desired state and not a generalized backup system;
   - for a single regular user config file, capture only the target content plus metadata actually required for correct restoration;
   - retention after a successful proof/checkpoint is an implementation detail unless later recovery requirements justify more.
C. **Whole-filesystem/system snapshot before every deployment**
   - strongest blanket rollback but far beyond pilot blast radius and layered-recovery policy.

Recommendation: B.

Consequence:
The first pilot can restore the exact pre-apply GREEN target even before Personal Arch v2 has any successful deployment receipt, without inventing global snapshot machinery.

Still undecided:
- rollback artifact path/format;
- exact metadata fields;
- retention after successful proof;
- cleanup timing;
- restoration command;
- rollback behavior once a prior successful canonical/deployed state exists.

No rollback artifact is created now.


## STAGE 3 PLANNING COMPLETION

Status: CLOSED.

Closed contracts:
- Decision 14: use a minimal deterministic one-way file materializer; canonical native payload → explicit deterministic materialization → live native target;
- Decision 15: use fail-closed optimistic preconditions scoped to the causally relevant target state; stale reviewed state causes STOP/re-observe/re-review;
- Decision 16: use bounded pre-apply rollback capture sufficient to faithfully restore the pre-apply GREEN target; capture must be validated usable before mutation.

Deterministic consequences:
- preflight, rollback capture, materialization, live proof, and receipt are separate semantic steps around one bounded target mutation;
- deployment direction is canonical → live only;
- automatic reverse synchronization is forbidden;
- failed apply or failed required proof never advances the latest successful receipt;
- successful receipt update occurs only after materialization and required live proof succeed;
- unrelated state outside the deployment target cannot invalidate preconditions without a causal reason;
- no persistent lock, daemon, continuous enforcement, tree-sync default, generalized configuration-management engine, or whole-system snapshot is required.

Stage 3 planning exit criterion is satisfied:
- deployment mechanism class is selected;
- stale-live/conflict semantics are selected;
- rollback semantics before first mutation are selected;
- success/failure receipt ordering is already determined by prior contracts;
- directionality and reverse-sync prohibition are explicit;
- no unresolved operator-policy branch is required to design the non-mutating Alacritty pilot implementation.

Intentionally carried implementation details:
- exact materialization primitive and atomic filesystem operation;
- wrapper/tool language, if any;
- canonical Alacritty path and target metadata representation;
- exact content-ID/hash primitive;
- precondition implementation and race-handling primitive;
- Alacritty native syntax/semantic validator command;
- dry-run/reporting format and exit codes;
- rollback capture path/format/metadata/retention and restore primitive;
- receipt path/schema/serialization and exact atomic replacement implementation;
- failed-attempt diagnostics;
- first-deployment UX;
- later multi-file and privileged-system deployment mechanisms.

These are implementation-design choices. They must be derived using primitive-first, minimum sufficient machinery, official/native behavior where needed, and the closed proof/rollback contracts. They are not additional operator policy gates unless a concrete choice changes ownership, blast radius, rollback, recovery, or proof semantics.



## NON-MUTATING ALACRITTY PILOT IMPLEMENTATION CHECKPOINT

Status: BUILT IN CANONICAL REPOSITORY; LIVE TARGET UNTOUCHED.

### FACT

Canonical implementation:
- pilot implementation path: `pilot/alacritty.sh`;
- repository commit carrying the current implementation: `991c377a3176819c6e998c07299ee0c81aaf3142`;
- current Git blob SHA for the script: `98c0b40dceb1403a81bd8a80f302943ec2ca0111`;
- canonical native payload path selected by primitive-first implementation detail: `desired/portable/alacritty/alacritty.toml`;
- operator explicitly approved promotion policy A on 2026-09-19: exact current live Alacritty bytes, unchanged, are the desired canonical candidate;
- promotion forbids cleanup, normalization, reformatting, modernization, or setting changes;
- exact live bytes were captured read-only after approval from `~/.config/alacritty/alacritty.toml` as a regular non-symlink file, mode `0644`, size `59` bytes;
- captured SHA-256: `8812bdb3318ee9d4bdf9338c94e24ca1a46ad6a492b347bf89abfbfb61b1efe8`;
- captured bytes decode exactly to the canonical native TOML payload and were promoted unchanged to `desired/portable/alacritty/alacritty.toml`;
- canonical fetch-back size is `59` bytes and SHA-256 is the same `8812bdb3318ee9d4bdf9338c94e24ca1a46ad6a492b347bf89abfbfb61b1efe8`;
- canonical Git blob SHA is `03c56f8816f8981a7d5b8f4673d1de8a198c31a8`, which also matches the previously persisted live Git-blob identity for this exact file content;
- promotion commit: `565bff86ea0145b99d8523fead40e29977b0b5f6`;
- no cleanup, normalization, reformatting, modernization, or setting change was performed during promotion;
- managed live target remains `~/.config/alacritty/alacritty.toml`;
- generated state root is `${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/alacritty`;
- latest-successful receipt is exactly one SHA-256 content identity at `latest-successful.sha256`; it stores no payload, secret value, or deployment history;
- rollback capture is a per-attempt generated directory under the same state root, containing only pre-apply target content plus its existing mode;
- target mode is preserved rather than introducing a new mode policy during the pilot.

Implementation semantics:
- exact content identity uses SHA-256 through `sha256sum`;
- `observe` distinguishes canonical, NO-RECEIPT/receipt, and observed-live identities plus all three pairwise relations;
- candidate validation uses Alacritty's native documented dry-run migration path: `alacritty migrate --dry-run --config-file <candidate>`;
- `preflight` is read-only with respect to the managed target and reports candidate validation, canonical/live identities, exact apply precondition, preserved target mode, generated-state paths, and unified target delta;
- `apply` requires the exact reviewed `sha256:<HEX>` live precondition as an argument;
- the live identity is checked before rollback capture, after validated rollback capture, and again immediately before same-directory materialization;
- deterministic materialization stages canonical content in the target directory and uses `mv -fT` for the final filesystem replacement;
- required post-apply proof is exact live SHA-256 equality plus the same boundary-native Alacritty validation against the live target;
- receipt replacement happens only after materialization and post-apply proof PASS;
- proof failure or receipt-update failure attempts bounded rollback before any successful result is reported;
- rollback itself refuses to overwrite a post-materialization target whose content no longer equals the just-materialized candidate;
- no reverse sync, tree sync, daemon, continuous reconciliation, generic manifest engine, multi-file abstraction, host-overlay system, or absent-target deployment path was added.

Current pilot intentionally relies on the already-proven live boundary that the Alacritty target exists as a regular user-owned file. Supporting arbitrary absent/non-regular targets would add scope not required by this pilot.

### NON-MUTATING / SANDBOX PROOF

Proof was executed only against temporary sandbox paths, never against the operator's live Alacritty target:
- `bash -n`: PASS;
- first-deployment observation represented NO-RECEIPT distinctly and reported canonical/live divergence;
- preflight produced the reviewed live SHA-256 precondition and unified delta while the sandbox target hash remained unchanged and no receipt was created;
- simulated intervening live change caused apply to fail closed at the stale-precondition gate before materialization and without creating a receipt;
- simulated post-apply Alacritty-proof failure triggered rollback PASS, restored the exact pre-apply content hash and file mode, and left receipt absent;
- successful sandbox apply produced live content exactly equal to canonical, preserved the pre-apply file mode, wrote the receipt only after proof PASS, and subsequent observation reported all three relations MATCH;
- ShellCheck was not available in the execution sandbox, so no ShellCheck PASS is claimed.

The tested sandbox source Git blob SHA was compared against the canonical GitHub copy after transfer; the final repository script blob is `98c0b40dceb1403a81bd8a80f302943ec2ca0111`.

### GAP

The exact-live capture/promotion gap is CLOSED.

Remaining proof gap before Stage 4 mutation approval:
- run the built pilot against the actual installed Alacritty and actual live target in read-only mode;
- prove candidate validation, three-state observation, and preflight output on the current machine;
- capture the reviewed current live SHA-256 precondition from that preflight.

If live changed after the promotion capture, that is not reverse-synced into canonical. Observation/preflight must expose the difference and the later apply path remains bound to the reviewed current live precondition.

### GREEN

No command from this implementation session mutated:
- `~/.config/alacritty/alacritty.toml`;
- any live deployment receipt;
- any live rollback state.

Only the canonical Git repository was changed.

### DECISION / DERIVED IMPLEMENTATION DETAILS

No new operator-policy gate was introduced.

The following implementation details were derived directly from closed contracts:
- Bash wrapper, because the pilot is one regular user file and existing base primitives suffice;
- SHA-256 exact content identity;
- canonical portable path because no Alacritty host dependency is proven;
- XDG user-state location for generated receipt/rollback state;
- latest-successful receipt represented by one target-scoped hash file;
- same-directory staged file plus atomic rename for deterministic materialization;
- preserve current live mode rather than inventing target metadata policy;
- bounded content+mode rollback for this proven user-owned regular-file boundary.

These choices do not change ownership, blast radius, rollback semantics, security policy, or proof semantics and therefore do not require an additional operator decision.


## DECISIONS

- Operator workflow decision: Implementation Planning decision gates are batched by dependency graph; independent evidence-sufficient non-mutating gates should be presented together, while dependent gates wait for prerequisites.
- Operator decision: final synthesis approved; transition into Implementation Planning authorized.
- Operator decision: Stage 1 representation planning may proceed; this is not blanket authorization for live mutation.
- Operator decision: Architecture Planning Boundaries 1–10 are CLOSED; final synthesis was approved; Implementation Planning is active.
- Operator decision: Broad Discovery is CLOSED.
- Operator decision: current phase is Implementation Planning.
- Operator decision: all currently recorded P2 findings remain deferred and must not become automatic side quests.
- Operator decision: Arch is the target base for Personal Arch v2 under current evidence; this is not `Arch forever`, and the base checkpoint reopens only on accumulated architectural pressure.
- Operator decision: Nix/NixOS and Gentoo/source-level mechanisms may be considered only at concrete evidence-backed boundaries.
- Operator decision: do not perform distro feature-matching or raw boundary counting.
- Operator decision: assess boundaries by ownership, coupling, state complexity, recovery cost, reproducibility value, rollback value, reconciliation burden, hardware specificity, experiment frequency, and abstraction pressure.
- Operator decision: keep Arch as base while abstraction remains local and ownership cost remains low.
- Operator decision: local Nix is allowed when it materially improves a concrete boundary.
- Operator decision: dominant Nix system concern, significant dual ownership, or self-built system-wide reconciliation/generation machinery is evidence to evaluate NixOS as a base.
- Operator decision: Broad Discovery closure does not prohibit targeted minimum discovery for a planning GAP/UNKNOWN-GAP; after that discovery, return to the same planning boundary.
- Operator decision: Existing GREEN remains a contract.
- Current architecture direction: Arch target base for this architecture version; local Nix/source-level mechanisms remain eligible only for bounded evidence-backed problems; reopen base selection only on accumulated system-wide pressure.
- Live state outranks historical project material for actual-state questions.
- Operator decisions own intent/policy.
- Official Arch/upstream sources own upstream behavior/capability questions.
- Generic best practice does not override project goal.
- No dotfiles-v2/config-management framework is selected by default; implementation machinery requires evidence-backed planning and operator approval.
- Drive Sync is independent; Openbox only invokes its lifecycle switch.
- Manual `startx` is intentional current operator workflow.
- Openbox keybindings may delegate application-launch authentication to `secure-launch`; this does not make Openbox the owner of PAM/Howdy.
- Do not restore historical Openbox autostart commands merely because they are absent from the live file while the corresponding services remain active elsewhere.

## GREEN

Preserve unless explicitly reconsidered:
- Arch live base is working.
- Manual TTY → `startx` → Openbox flow works.
- Current Openbox session works.
- Current application-launch authentication path is part of existing GREEN and must not be normalized away during Architecture Planning without an explicit boundary decision.
- PipeWire/WirePlumber/portal services are currently active.
- Existing live user environment behavior should not be normalized merely to match historical dotfiles.
- `PROJECT_DOCTRINE.md` and `AGENTS.md` are canonical and synchronized to the local `arch-blueprint` checkout.

## INTERRUPTS

- Drive Sync failed state: P2, deferred.
- Stale historical documentation references: P2, deferred.
- Howdy enrolled biometric descriptor file is readable by local `guest`: P2 security/privacy defect, deferred; no write/bypass capability proven.
- sbctl Secure Boot signing keys are local generated state with no repository-backed or Drive-Sync-backed recovery path proven: P2 recoverability dependency, deferred.
- systemd-boot fallback copies embed 261.2-1-arch while installed systemd is 261.3-1: P2 version drift observation, deferred; no boot failure proven.

No P0/P1 blocker currently open.


## ALACRITTY ACTUAL-MACHINE READ-ONLY PREFLIGHT CHECKPOINT

Status: PASS; MANAGED LIVE TARGET UNCHANGED.

Actual-machine proof after canonical promotion:
- candidate validation: PASS;
- canonical identity: `sha256:8812bdb3318ee9d4bdf9338c94e24ca1a46ad6a492b347bf89abfbfb61b1efe8`;
- observed live identity: same SHA-256;
- latest successful receipt: `NO_RECEIPT`;
- canonical ↔ live: MATCH;
- canonical ↔ receipt: NO_RECEIPT;
- receipt ↔ live: NO_RECEIPT;
- reviewed apply precondition: `sha256:8812bdb3318ee9d4bdf9338c94e24ca1a46ad6a492b347bf89abfbfb61b1efe8`;
- target mode to preserve: `0644`;
- expected content delta: empty;
- rollback state root: `/home/asyraf/.local/state/personal-arch-v2/alacritty`;
- receipt path: `/home/asyraf/.local/state/personal-arch-v2/alacritty/latest-successful.sha256`.

Interpretation:
- the first Stage 4 deployment does not propose a semantic/content change;
- its purpose is to perform the first intentional canonical → live deployment event under the new mechanism and establish the first successful deployment receipt;
- even with identical bytes, apply still performs a filesystem replacement of the target, so it remains a real live mutation and still requires the full mutation gate;
- NO-RECEIPT remains epistemically distinct from current canonical/live convergence.

Remaining mutation-gate GAP:
- no actual-machine rollback artifact has yet been instantiated from the reviewed live target;
- therefore no exact rollback artifact path exists yet and actual-machine usability of that concrete capture has not yet been proven;
- sandbox proof of the rollback algorithm is insufficient to claim the concrete live rollback artifact is ready.

The next step must prepare and verify that bounded rollback capture without modifying the managed Alacritty target, then STOP and present the exact Stage 4 apply packet for explicit operator approval.


### Pilot proof-semantics correction after preflight

The actual-machine preflight exposed one implementation gap in the first pilot version:
- preflight reported target mode `0644`, but the apply precondition was previously bound only to content SHA-256;
- the mutation gate also requires a concrete rollback artifact/path proven usable before approval, while the first apply implementation created its rollback artifact internally only after apply started.

These are proof-semantics gaps, not new architecture decisions.

The pilot was corrected in canonical Git:
- commit: `b7c694a6e6719f22f00e145573f51fbe87aeef97`;
- script blob: `ea6851e80b4e5eb0927a2f6d4f86175ea5ba4987`;
- preflight now exposes both `apply_precondition_sha256` and `apply_precondition_mode`;
- new `prepare-rollback --expect-live ... --expect-mode ...` creates and validates the concrete bounded rollback artifact without modifying the managed Alacritty target;
- `apply` now requires the reviewed SHA-256, reviewed mode, and exact prepared rollback artifact path;
- apply rejects a stale content identity OR stale mode before materialization;
- apply no longer silently substitutes a newly-created rollback artifact for the artifact reviewed at the mutation gate.

This remains pilot-specific and does not add a generic backup/config-management framework.


### Corrected pilot local-sync proof

Actual-machine proof:
- local canonical checkout fast-forwarded to `97121d2323134ae5bed498d254ef974eaa2c7de9`;
- worktree remained clean;
- `bash -n pilot/alacritty.sh` PASS on the actual machine.

Therefore the corrected rollback-gate implementation is now the code that will be used for the remaining pilot proof. No live Alacritty target mutation occurred during this sync/syntax step.


## ALACRITTY CONCRETE ROLLBACK PREPARATION CHECKPOINT

Status: PASS; STAGE 4 MUTATION GATE READY.

Actual-machine rollback preparation proof:
- rollback artifact: `/home/asyraf/.local/state/personal-arch-v2/alacritty/rollback.pending.anPYGb`;
- rollback content identity: `sha256:8812bdb3318ee9d4bdf9338c94e24ca1a46ad6a492b347bf89abfbfb61b1efe8`;
- rollback target mode: `0644`;
- live identity after capture: unchanged at `sha256:8812bdb3318ee9d4bdf9338c94e24ca1a46ad6a492b347bf89abfbfb61b1efe8`;
- live mode after capture: unchanged at `0644`.

This concrete artifact is the exact artifact that the corrected `apply` command must consume. Apply validates the artifact against the reviewed SHA-256 and mode before any target mutation.

Stage 4 proposed mutation semantics:
- target: `/home/asyraf/.config/alacritty/alacritty.toml`;
- before content: SHA-256 `8812bdb3318ee9d4bdf9338c94e24ca1a46ad6a492b347bf89abfbfb61b1efe8`;
- after desired content: identical SHA-256;
- before/after mode: `0644`;
- expected semantic/content delta: none;
- mutation is nevertheless real because the materializer stages canonical content and atomically replaces the target path;
- post-apply proof requires exact target SHA-256 equality, mode `0644`, and Alacritty native validation PASS;
- only after post-apply proof PASS may the latest-successful receipt be atomically written;
- receipt content is the exact deployed SHA-256 hex only, with no payload;
- if post-apply proof or receipt update fails, bounded rollback is attempted from the prepared artifact;
- if rollback succeeds, the artifact is removed; if rollback fails, the artifact path is retained/reported for recovery;
- successful apply removes the consumed rollback artifact.

All pre-apply gates required by the current pilot contract are now proven. The only remaining gate is explicit operator approval of this exact Stage 4 mutation.


## ALACRITTY STAGE 4 APPLY EXECUTION REPORT

Operator executed the prepared Stage 4 apply command.

Reported command output:
- `apply=PASS`;
- `post_apply_proof=PASS`;
- `receipt=UPDATED`.

This proves the pilot wrapper completed its internal success path, including internal post-apply proof and receipt update, according to the executed implementation.

The deployment is not yet declared fully CLOSED from external observation alone. One independent read-only closure batch remains to verify:
- canonical / receipt / live all MATCH;
- receipt contains only the deployed SHA-256;
- target mode remains `0644`;
- the consumed rollback artifact no longer exists.

No further mutation is authorized or needed for this closure step.


## ALACRITTY PILOT FINAL CLOSURE

Status: GREEN / CLOSED.

Independent actual-machine post-apply proof:
- canonical identity: `sha256:8812bdb3318ee9d4bdf9338c94e24ca1a46ad6a492b347bf89abfbfb61b1efe8`;
- receipt identity: same SHA-256;
- live identity: same SHA-256;
- `canonical_vs_receipt=MATCH`;
- `receipt_vs_live=MATCH`;
- `canonical_vs_live=MATCH`;
- live target mode: `0644`;
- live target size: `59` bytes;
- receipt type: regular non-symlink;
- receipt mode: `0600`;
- receipt size: `65` bytes, exactly 64 hexadecimal SHA-256 characters plus newline;
- receipt content: only the deployed SHA-256 identity;
- consumed rollback artifact `rollback.pending.anPYGb`: ABSENT.

Closure conclusion:
- the first concrete canonical → live deployment completed successfully;
- the exact desired payload remained unchanged from the pre-apply GREEN live content;
- bounded rollback preparation was proven before mutation and its artifact was consumed after success;
- post-apply native validation passed;
- latest-successful receipt advanced only after proof PASS;
- independent observation confirmed canonical / receipt / live convergence;
- the Alacritty pilot is proven only for this concrete one-file slice.

Do not generalize this proof into a tree-sync engine, generic config-management layer, continuous reconciliation mechanism, or universal deployment abstraction. Any reuse must be justified by a second concrete slice demonstrating the same need.


## STAGE 5 ORCHESTRATION CHECKPOINT

Operator policy update:
- workflow orchestration is assistant-owned when the next valid step can be derived from project goal, closed architecture decisions, dependency graph, risk, and evidence;
- the operator is not the manual scheduler for deterministic workflow progression;
- operator decision gates remain only for genuine policy/preference trade-offs, insufficient evidence, irreversible/high-blast-radius decisions, or explicit live-mutation approval.

Current position:
- Architecture Planning Boundaries 1–10: CLOSED;
- Implementation Planning Stages 1–3: CLOSED;
- Stage 4 low-risk Alacritty pilot: GREEN / CLOSED;
- ordered migration plan therefore advances to Stage 5.

Stage 5 dependency ordering currently supported by evidence:
```text
TTY login
→ ~/.bash_profile
   → sources ~/.bashrc
→ operator manually runs startx
→ ~/.xinitrc
→ ~/.local/bin/openbox-session-start
→ Openbox
   ├─ rc.xml
   │  └─ ~/.local/bin/secure-launch for selected application launches
   └─ autostart

Drive Sync remains an independent component even where session startup invokes its lifecycle hook.
Higher-risk system/auth/boot policy follows user-session desired-state slices.
```

Candidate next-slice classification:
- `~/.bashrc`: FACT-rich, direct dependency ownership CLOSED, local-only behavior-bearing user state, no secret/generated ownership currently proven, syntax validation available with Bash, child-shell behavioral proof possible, user-space rollback; selected.
- `~/.bash_profile`: valid Stage 5 candidate but depends on `~/.bashrc`; defer until bashrc is GREEN.
- `~/.xinitrc` / `openbox-session-start`: behavior-bearing and important but downstream of shell/login state; end-to-end proof can affect graphical-session startup; defer.
- Openbox `rc.xml` / `autostart`: behavior-bearing but broader session blast radius and delegated dependencies; defer until earlier startup layers are canonical/recoverable.
- `secure-launch`: depends on custom PAM/authentication behavior and is therefore a higher-risk user-session sub-boundary; defer behind simpler session slices.
- Drive Sync: independent component with a known P2 failed runtime state and a privilege boundary; not selected merely because Openbox references its hook.
- system/auth/boot policy: explicitly later within Stage 5 and higher risk.

Selected next slice:
- `~/.bashrc`.

Epistemic state for selected slice:
- FACT: configured login shell is Bash; live `~/.bash_profile` sources `~/.bashrc`; live `~/.bashrc` is a regular local-only behavior-bearing file and differs from historical dotfiles; its known direct dependencies (zoxide, fzf, OpenSSH ssh-agent socket/service, NVM checkout/runtime) have already been classified; historical modular Bash must not be restored automatically.
- FACT: prior persisted live Git blob was `3c39ca00a1a7cd55c71fd76a47fe4a4139f522f5`, but this is historical evidence and is not assumed current for promotion/deployment.
- GAP: exact current live bytes, current SHA-256, current mode/size, and current syntax-validity after the latest project activity are not yet captured for this Stage 5 slice.
- CONFLICT: none currently.
- UNKNOWN-GAP: none currently.

Minimum discovery:
- verify current target remains a regular non-symlink file;
- capture exact SHA-256, mode, size, and exact bytes losslessly;
- run `bash -n` against the current live file.
No wider shell audit is justified before these results.


## STAGE 5 BASHRC CAPTURE / VALIDATION CHECKPOINT

Status: READ-ONLY PROOF PASS; LIVE TARGET UNCHANGED.

Actual-machine proof for `~/.bashrc`:
- target type: regular non-symlink;
- exact current SHA-256: `8339dd40d59a4c0a3ca6411db7f9dc0c33b006cc59f9a3a95378e06df0ffb967`;
- mode: `0644`;
- size: `619` bytes;
- exact Base64 capture decoded to exactly 619 bytes and reproduced the same SHA-256;
- `bash -n ~/.bashrc`: PASS.

Exact current behavior-bearing content includes:
- interactive-shell guard;
- `ls` and `grep` color aliases;
- prompt definition;
- `$HOME/bin` in PATH;
- literal `/home/asyraf/.local/bin` PATH entry from the Codex installer block;
- zoxide initialization;
- fzf Bash initialization;
- `SSH_AUTH_SOCK=$XDG_RUNTIME_DIR/ssh-agent.socket`;
- NVM initialization and Bash completion from `$HOME/.nvm`.

Ownership/security classification:
- no secret value, credential, cryptographic key, biometric enrollment, or generated security identity is present in the captured file;
- referenced zoxide/fzf/OpenSSH/NVM ownership/dependency boundaries were already CLOSED in Discovery;
- historical modular Bash configuration remains historical/reference and must not be restored automatically;
- the literal `/home/asyraf/.local/bin` path is a concrete identity-bound value. Therefore the exact-live file is not eligible for portable scope under Stage 1 Decision 2 unless that content is intentionally changed. Exact-live unchanged promotion, if approved, must be represented host-scoped.

Epistemic state:
- FACT: candidate bytes, identity, metadata, syntax, dependency ownership, and host-specific identity coupling are known;
- CONFLICT: none;
- GAP: no technical discovery gap blocks promotion classification;
- UNKNOWN-GAP: none.

Promotion gate:
- Architecture Boundary I4 / promotion semantics explicitly state: live change != canonical intent; successful behavior != canonical intent; GREEN != automatic promotion; promotion remains operator-controlled.
- Therefore orchestration policy cannot infer canonical intent merely from current GREEN.
- This is a genuine operator-intent gate, not a scheduling question.


## STAGE 5 BASHRC PROMOTION / IMPLEMENTATION CHECKPOINT

Status: PROMOTED; BOUNDED NON-MUTATING WRAPPER BUILT; LIVE TARGET UNCHANGED.

Operator promotion decision:
- exact current live `~/.bashrc` bytes are approved as canonical desired intent unchanged;
- preserve exact validated bytes;
- candidate is host-scoped because it contains literal `/home/asyraf/.local/bin`;
- do not rewrite that literal to `$HOME/.local/bin`;
- do not cleanup, normalize, reformat, correct comments, or change behavior;
- do not source content from historical dotfiles;
- future portability improvement is a separate candidate change with its own validation/proof.

Canonical payload:
- path: `desired/host/zenbook/bash/bashrc`;
- source: exact post-approval live capture;
- size: `619` bytes;
- SHA-256: `8339dd40d59a4c0a3ca6411db7f9dc0c33b006cc59f9a3a95378e06df0ffb967`;
- Git blob: `3c39ca00a1a7cd55c71fd76a47fe4a4139f522f5`;
- the canonical Git blob exactly matches the previously persisted live Git-blob identity from Discovery;
- promotion commit: `1748605dd2cd02359f679b0ad10d475eccbff381`.

Host-scope representation detail:
- `zenbook` is used as the concrete host scope for this file because current intent contains a literal operator/host identity path;
- this is a single concrete host directory, not a profile/overlay/inheritance framework;
- no generalized multi-host mechanism was introduced.

Bounded deployment wrapper:
- path: `pilot/bashrc.sh`;
- wrapper commit: `405fca9439b3ee31872921e5671345309aa39e66`;
- wrapper Git blob: `7d71aa45b0e221f89be29b35a919b50b0960a6d6`;
- managed live target: `~/.bashrc`;
- generated state root: `${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/bashrc`;
- latest-successful receipt: `latest-successful.sha256`;
- candidate/native validation: `bash -n -- <candidate>`;
- apply precondition covers exact live SHA-256 and mode;
- rollback artifact is prepared/validated before apply and must be supplied back to apply;
- materialization remains same-directory staged file + `mv -fT`;
- post-apply proof requires exact target SHA-256, preserved mode, and `bash -n` PASS;
- receipt advances only after post-apply proof PASS;
- failed proof/receipt update triggers bounded rollback;
- no reverse sync, daemon, continuous reconciliation, tree sync, generic manifest, multi-file abstraction, or generic materializer was added.

Why reusing the primitive class is justified:
- this is the second concrete regular user-owned one-file slice requiring the same canonical/deployed/observed distinction, optimistic precondition, bounded rollback, explicit materialization, and latest-successful receipt semantics;
- only the slice-specific canonical path, target path, state root, staging names, and native validator differ;
- reuse is implemented as a bounded Bash-specific wrapper rather than extracting a generic framework;
- a second concrete example proves the primitive class is reusable, but still does not prove a need for generalized config-management machinery.

Sandbox proof for `pilot/bashrc.sh`:
- wrapper `bash -n`: PASS;
- candidate validation: PASS;
- first observation: canonical/live MATCH with NO_RECEIPT;
- preflight: PASS with zero expected content delta and reviewed SHA-256 + mode;
- rollback preparation: PASS and live state unchanged;
- successful sandbox apply: `apply=PASS`, `post_apply_proof=PASS`, `receipt=UPDATED`;
- independent post-apply sandbox observation: canonical / receipt / live all MATCH;
- successful sandbox apply preserved mode `0644`;
- receipt contained only the deployed SHA-256 plus newline;
- consumed rollback artifact was absent after success.

No actual `~/.bashrc` mutation occurred during promotion, wrapper construction, or sandbox proof.


## STAGE 5 BASHRC ACTUAL-MACHINE PREFLIGHT CHECKPOINT

Status: PASS; LIVE TARGET UNCHANGED.

Actual-machine proof:
- local canonical checkout synchronized to `3c08c7dc5d6c9bd8f187380f95ebae5cdf1af10a`;
- worktree remained clean;
- `bash -n pilot/bashrc.sh`: PASS;
- canonical payload SHA-256: `8339dd40d59a4c0a3ca6411db7f9dc0c33b006cc59f9a3a95378e06df0ffb967`;
- canonical mode: `0644`;
- canonical size: `619` bytes;
- candidate validation: PASS;
- receipt: `NO_RECEIPT`;
- live identity: same SHA-256 as canonical;
- `canonical_vs_live=MATCH`;
- expected content delta: empty;
- reviewed apply precondition SHA-256: `sha256:8339dd40d59a4c0a3ca6411db7f9dc0c33b006cc59f9a3a95378e06df0ffb967`;
- reviewed apply precondition mode: `0644`;
- target mode preservation: `0644`;
- rollback root: `/home/asyraf/.local/state/personal-arch-v2/bashrc`;
- receipt path: `/home/asyraf/.local/state/personal-arch-v2/bashrc/latest-successful.sha256`.

Interpretation:
- the proposed first Bashrc deployment has no content delta and no intended behavior change;
- it remains a real materialized target replacement if later approved;
- NO_RECEIPT remains distinct from observed canonical/live convergence;
- no technical discovery GAP or CONFLICT remains before concrete rollback preparation.


## STAGE 5 BASHRC CONCRETE ROLLBACK CHECKPOINT

Status: PASS; MUTATION GATE READY.

Actual-machine rollback preparation proof:
- rollback artifact: `/home/asyraf/.local/state/personal-arch-v2/bashrc/rollback.pending.QML95Q`;
- rollback content identity: `sha256:8339dd40d59a4c0a3ca6411db7f9dc0c33b006cc59f9a3a95378e06df0ffb967`;
- rollback mode: `0644`;
- live identity after capture: unchanged at `sha256:8339dd40d59a4c0a3ca6411db7f9dc0c33b006cc59f9a3a95378e06df0ffb967`;
- live mode after capture: unchanged at `0644`.

The exact prepared artifact above is the artifact that apply must consume.

Proposed mutation semantics:
- target: `/home/asyraf/.bashrc`;
- current reviewed content: SHA-256 `8339dd40d59a4c0a3ca6411db7f9dc0c33b006cc59f9a3a95378e06df0ffb967`;
- canonical desired content: identical SHA-256;
- current/reviewed mode: `0644`;
- expected semantic/content delta: none;
- materialization is still a real filesystem replacement via same-directory staged file + `mv -fT`;
- apply refuses stale content identity or stale mode before materialization;
- apply validates the exact supplied rollback artifact before mutation;
- internal post-apply proof requires target SHA-256 equality, mode `0644`, and `bash -n` PASS;
- latest-successful receipt advances only after internal post-apply proof PASS;
- post-proof or receipt failure triggers bounded rollback from the prepared artifact;
- successful apply removes the consumed rollback artifact.

Independent closure proof after successful apply must additionally verify behavior relevant to the current Bashrc contract in a fresh interactive child Bash:
- shell reaches interactive initialization successfully;
- `~/.local/bin` and `~/bin` remain present in PATH;
- `SSH_AUTH_SOCK` resolves to `${XDG_RUNTIME_DIR}/ssh-agent.socket`;
- NVM remains loadable/present according to the current file semantics;
- zoxide/fzf initialization does not prevent shell startup;
- canonical / receipt / live all MATCH;
- consumed rollback artifact is absent.

Residual implementation limit inherited from the proven one-file primitive:
- the implementation performs an immediate pre-rename identity/mode recheck followed by atomic rename;
- there is no kernel-level content-hash compare-and-swap predicate across that tiny interval;
- an uncooperative concurrent writer could theoretically change the target between recheck and rename;
- no persistent lock/daemon is introduced because that would widen architecture and still would not constrain uncooperative writers;
- this is bounded optimistic precondition semantics, not mathematically perfect CAS.

All required pre-apply evidence for this concrete Bashrc slice is now available. No unrelated Stage 5 slice may be mutated as part of this approval.


## STAGE 5 BASHRC APPLY EXECUTION REPORT

Operator executed the prepared Bashrc apply command.

Reported output:
- `apply=PASS`;
- `post_apply_proof=PASS`;
- `receipt=UPDATED`.

This proves the Bashrc wrapper completed its internal success path according to the executed implementation.

The Bashrc slice is not yet CLOSED because independent post-apply closure proof remains required.

Required closure proof:
- canonical / receipt / live all MATCH;
- live target mode remains `0644`;
- live target size remains `619` bytes;
- receipt is a regular non-symlink with only the deployed SHA-256 plus newline;
- consumed rollback artifact `rollback.pending.QML95Q` is absent;
- a fresh interactive child Bash initializes successfully and preserves the relevant current Bashrc behavior contract:
  - `$HOME/bin` present in PATH;
  - `/home/asyraf/.local/bin` present in PATH;
  - `SSH_AUTH_SOCK=${XDG_RUNTIME_DIR}/ssh-agent.socket`;
  - NVM initialization remains available;
  - zoxide/fzf initialization does not prevent interactive shell startup.

No further live mutation is needed or authorized for closure.


## STAGE 5 BASHRC FINAL CLOSURE

Status: GREEN / CLOSED.

Independent actual-machine post-apply proof:
- canonical identity: `sha256:8339dd40d59a4c0a3ca6411db7f9dc0c33b006cc59f9a3a95378e06df0ffb967`;
- receipt identity: same SHA-256;
- live identity: same SHA-256;
- `canonical_vs_receipt=MATCH`;
- `receipt_vs_live=MATCH`;
- `canonical_vs_live=MATCH`;
- live target mode: `0644`;
- live target size: `619` bytes;
- receipt type: regular non-symlink;
- receipt mode: `0600`;
- receipt size: `65` bytes;
- receipt content: only the deployed SHA-256 identity plus newline;
- consumed rollback artifact `rollback.pending.QML95Q`: ABSENT.

Fresh interactive Bash proof:
- child interactive shell initialized successfully;
- `$HOME/bin` remained present in PATH;
- `/home/asyraf/.local/bin` remained present in PATH;
- `SSH_AUTH_SOCK` remained `${XDG_RUNTIME_DIR}/ssh-agent.socket`;
- NVM remained available;
- zoxide/fzf initialization did not prevent interactive shell startup.

Conclusion:
- the Bashrc Stage 5 slice is GREEN / CLOSED;
- existing GREEN behavior was preserved;
- the host-scoped exact-live intent is now canonical, intentionally unchanged;
- the literal host path remains a future portability candidate only, not part of this closed slice.

### Derived next Stage 5 slice

Dependency ordering now advances to `~/.bash_profile` because:
- it is the login-shell layer immediately above the now-GREEN `~/.bashrc`;
- it sources `~/.bashrc`, so its direct dependency is now canonical and GREEN;
- its already-proven current behavior is limited and bounded: on local TTY it enables Wi-Fi through `nmcli radio wifi on`, then sources `~/.bashrc`;
- NetworkManager/nmcli ownership and runtime dependency were already CLOSED during Discovery;
- it remains a regular user-space file with low rollback cost;
- Openbox/xinit/session-start are downstream and therefore remain deferred until this shell-login layer is closed.

Epistemic state for `~/.bash_profile`:
- FACT: Bash is the configured login shell; the file is behavior-bearing and part of the proven TTY login path;
- FACT: historical dotfiles differ and are reference only;
- FACT: its direct NetworkManager dependency ownership is already CLOSED;
- GAP: exact current bytes, SHA-256, mode/size, and current Bash syntax validity must be refreshed before promotion;
- CONFLICT: none;
- UNKNOWN-GAP: none.


## STAGE 5 BASH_PROFILE CAPTURE / VALIDATION CHECKPOINT

Status: READ-ONLY PROOF PASS; LIVE TARGET UNCHANGED.

Actual-machine proof for `~/.bash_profile`:
- target type: regular non-symlink;
- exact current SHA-256: `f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- mode: `0644`;
- size: `195` bytes;
- exact Base64 capture decoded to exactly 195 bytes and reproduced the same SHA-256;
- `bash -n ~/.bash_profile`: PASS.

Exact current content:
```bash
#
# ~/.bash_profile
#

[[ -f ~/.bashrc ]] && . ~/.bashrc

# Enable Wi-Fi after local TTY login
if [[ "$(tty 2>/dev/null)" == /dev/tty* ]]; then
    nmcli radio wifi on >/dev/null 2>&1 || true
fi
```

Ownership/dependency classification:
- the file is fully human-authored shell intent, not package/generated/runtime/security state;
- it sources the now-GREEN canonical `~/.bashrc`;
- `nmcli` and NetworkManager ownership/runtime dependency were already CLOSED in Discovery;
- failure of the Wi-Fi enable command is intentionally non-fatal via `|| true`;
- historical dotfiles remain reference only and are not candidate source.

Representation classification:
- no literal hostname, username-specific absolute path, device identity, hardware path, partition identity, firmware identity, or other concrete host-only value appears in the exact file;
- the semantics are expressed through standard shell/TTY and NetworkManager interfaces;
- under Stage 1 Decision 2, this exact candidate is therefore portable operator intent unless the operator rejects the behavior itself;
- no template/generator or host overlay is required.

Epistemic state:
- FACT: exact bytes, identity, metadata, syntax, direct dependency ownership, and representation class are known;
- CONFLICT: none;
- GAP: no technical discovery gap blocks promotion classification;
- UNKNOWN-GAP: none.

Promotion boundary:
- the closed promotion contract still applies: live GREEN != canonical intent automatically;
- therefore whether this exact current Wi-Fi-on-login + Bashrc-source behavior becomes desired canonical intent remains an operator-controlled policy decision;
- this is a genuine intent gate, not workflow scheduling.


## STAGE 5 BASH_PROFILE PROMOTION / IMPLEMENTATION CHECKPOINT

Status: PROMOTED; BOUNDED WRAPPER BUILT; LIVE TARGET UNCHANGED.

Operator promotion decision:
- exact current live 195-byte `~/.bash_profile` is approved unchanged as portable desired intent;
- approved behavior: source `~/.bashrc` when present; on local TTY attempt `nmcli radio wifi on`; preserve non-blocking `|| true` failure semantics;
- preserve exact validated bytes;
- no cleanup, reformat, comment change, Wi-Fi semantic change, failure-policy change, historical-dotfiles import, abstraction, or generalization;
- portability may be reopened only if future evidence proves dependency/capability incompatibility on another host.

Canonical payload:
- path: `desired/portable/bash/bash_profile`;
- exact size: `195` bytes;
- SHA-256: `f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- Git blob: `03fc512e010117bbb41b4ed1780e11d49a5ef227`;
- that Git blob matches the previously persisted live Git-blob identity from Discovery;
- promotion commit: `810eea2d39ab3d266ae60d1a0b3cb1961605ebc3`.

Bounded wrapper:
- path: `pilot/bash-profile.sh`;
- wrapper Git blob: `9c22255fd339d5dd0c8b19683b93cff08bce6a82`;
- wrapper creation commit: `8c9215fe43a70a67e5278f22caaf6bd054ecf9d0`;
- target: `~/.bash_profile`;
- generated state root: `${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/bash-profile`;
- candidate/native validation: `bash -n`;
- deployment remains one regular user file, same-directory staging + atomic rename, bounded rollback, latest-successful receipt;
- no generic materializer, tree sync, daemon, or reconciliation engine was introduced.

### Fail-closed mechanism correction before third slice

During Bash-profile wrapper construction, code review exposed a concrete proof-semantics gap in the previous slice-specific wrappers:
- reviewed live target SHA-256/mode were bound to apply;
- reviewed canonical candidate SHA-256 was not supplied as an apply precondition;
- therefore a valid but changed canonical payload between review and apply could have been deployed without re-review;
- rollback restore guard checked candidate content identity but not candidate mode.

This is causal to explicit-review semantics and Decision 15, not optional hardening.

Minimal correction applied to future-use wrappers:
- `apply` now requires `--expect-canonical sha256:<HEX>` in addition to reviewed live SHA-256/mode and rollback artifact;
- canonical identity is checked after validation and again immediately before materialization;
- staged content must match the reviewed canonical identity;
- rollback restore guard now checks both candidate content identity and candidate mode before overwrite;
- corrected `pilot/alacritty.sh` commit: `ee0c0435264966d32e2a2f5c3bbfcb0d984562bd`;
- corrected `pilot/bashrc.sh` commit: `db9ccde568adb7881f4a98b61a7239efbb63a71d`;
- `pilot/bash-profile.sh` was created from the corrected semantics.

Previously CLOSED Alacritty/Bashrc deployments remain valid:
- their independent closure proofs established the final live identities exactly matched their approved canonical identities;
- this correction changes future fail-closed apply semantics, not the already-proven final state;
- no closed live target was mutated by this correction.

Epistemic state:
- FACT: Bash-profile candidate bytes/representation/promotion are closed;
- FACT: future-use one-file wrapper semantics now bind both reviewed canonical and reviewed live state;
- GAP: local checkout has not yet synchronized these new commits and actual-machine wrapper syntax/validate/observe/preflight have not yet run;
- CONFLICT: none;
- UNKNOWN-GAP: none.


## STAGE 5 BASH_PROFILE ACTUAL-MACHINE PREFLIGHT CHECKPOINT

Status: PASS; LIVE TARGET UNCHANGED.

Actual-machine proof:
- local canonical checkout synchronized to `b19e7c94663a9505e0470535fb111afb38bd71aa`;
- worktree remained clean;
- `bash -n pilot/bash-profile.sh`: PASS;
- canonical payload SHA-256: `f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- canonical mode: `0644`;
- canonical size: `195` bytes;
- candidate validation: PASS;
- receipt: `NO_RECEIPT`;
- live identity: same SHA-256 as canonical;
- `canonical_vs_live=MATCH`;
- reviewed live apply precondition SHA-256: `sha256:f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- reviewed live apply precondition mode: `0644`;
- reviewed canonical identity: `sha256:f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- target mode preservation: `0644`;
- expected content delta: empty;
- rollback root: `/home/asyraf/.local/state/personal-arch-v2/bash-profile`;
- receipt path: `/home/asyraf/.local/state/personal-arch-v2/bash-profile/latest-successful.sha256`.

Interpretation:
- first Bash-profile deployment proposes no content or semantic change;
- apply will nevertheless be a real filesystem replacement;
- corrected wrapper semantics bind both reviewed canonical identity and reviewed live identity;
- no technical GAP/CONFLICT remains before concrete rollback preparation.


## STAGE 5 BASH_PROFILE CONCRETE ROLLBACK CHECKPOINT

Status: PASS; MUTATION GATE READY.

Actual-machine rollback preparation proof:
- rollback artifact: `/home/asyraf/.local/state/personal-arch-v2/bash-profile/rollback.pending.X0p56Z`;
- rollback content identity: `sha256:f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- rollback mode: `0644`;
- live identity after capture: unchanged at `sha256:f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- live mode after capture: unchanged at `0644`.

The exact prepared artifact above is the artifact that apply must consume.

Proposed mutation semantics:
- target: `/home/asyraf/.bash_profile`;
- reviewed canonical identity: `sha256:f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- reviewed live identity: same SHA-256;
- reviewed live mode: `0644`;
- expected content/semantic delta: none;
- apply remains a real filesystem replacement via same-directory staged file + `mv -fT`;
- apply checks reviewed canonical identity after validation and again immediately before materialization;
- apply checks reviewed live content/mode before materialization;
- apply validates the exact supplied rollback artifact before mutation;
- staged candidate must match the reviewed canonical identity;
- internal post-apply proof requires exact target SHA-256, preserved mode, and `bash -n` PASS;
- receipt advances only after post-apply proof PASS;
- proof/receipt failure triggers bounded rollback;
- rollback restore refuses overwrite unless target content and mode still equal the just-materialized candidate;
- successful apply removes the consumed rollback artifact.

Closure after successful apply remains independent:
- canonical / receipt / live must all MATCH;
- live mode/size must remain `0644` / `195`;
- receipt must contain only the deployed SHA-256 plus newline;
- consumed rollback artifact must be absent;
- a fresh login-shell-safe behavioral proof must verify that the file still sources `~/.bashrc` and does not block shell initialization. The Wi-Fi hook must not be force-tested by changing radio state merely for proof.

All required pre-apply evidence for this concrete Bash-profile slice is now available.


## STAGE 5 BASH_PROFILE APPLY EXECUTION REPORT

Operator executed the prepared Bash-profile apply command.

Reported output:
- `apply=PASS`;
- `post_apply_proof=PASS`;
- `receipt=UPDATED`.

This proves the Bash-profile wrapper completed its internal success path with the corrected reviewed-canonical + reviewed-live fail-closed semantics.

The Bash-profile slice is not yet CLOSED because independent post-apply closure proof remains required.

Required closure proof:
- canonical / receipt / live all MATCH;
- live SHA-256 remains `f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- live mode/size remain `0644` / `195`;
- receipt is a regular non-symlink with only the deployed SHA-256 plus newline;
- consumed rollback artifact `rollback.pending.X0p56Z` is absent;
- a fresh login-shell-safe child Bash initializes successfully;
- sourcing through `~/.bash_profile` still results in the already-GREEN Bashrc environment being present;
- closure must not deliberately toggle Wi-Fi state merely to prove the hook.

No further live mutation is needed or authorized for closure.


## STAGE 5 BASH_PROFILE FINAL CLOSURE

Status: GREEN / CLOSED.

Independent actual-machine post-apply proof:
- canonical identity: `sha256:f6625ab96c4c958ac5227c8897c2c12fd0728ff70dc425da217747c8feb981ea`;
- receipt identity: same SHA-256;
- live identity: same SHA-256;
- `canonical_vs_receipt=MATCH`;
- `receipt_vs_live=MATCH`;
- `canonical_vs_live=MATCH`;
- live target mode: `0644`;
- live target size: `195` bytes;
- receipt type: regular non-symlink;
- receipt mode: `0600`;
- receipt size: `65` bytes;
- receipt content: only the deployed SHA-256 identity plus newline;
- consumed rollback artifact `rollback.pending.X0p56Z`: ABSENT.

Fresh login + interactive Bash proof with stdin detached from a TTY:
- child login shell initialized successfully;
- `$HOME/bin` remained present in PATH through sourced Bashrc;
- `/home/asyraf/.local/bin` remained present in PATH;
- `SSH_AUTH_SOCK` remained `${XDG_RUNTIME_DIR}/ssh-agent.socket`;
- NVM remained available;
- because the proof shell had no local TTY, the Wi-Fi enable branch was not deliberately triggered.

Conclusion:
- the Bash-profile Stage 5 slice is GREEN / CLOSED;
- approved login-shell intent is now canonical and deployed;
- existing GREEN behavior was preserved;
- no historical-dotfiles behavior was reintroduced.


## STAGE 5 NEXT SLICE SELECTION — OPENBOX SESSION START

Selection: `~/.local/bin/openbox-session-start`.

Dependency graph after Bash-profile closure:

```text
TTY login
→ ~/.bash_profile                     [GREEN / CLOSED]
   → ~/.bashrc                        [GREEN / CLOSED]
→ operator runs startx
→ ~/.xinitrc
   → ~/.local/bin/openbox-session-start
      → ds on
      → /usr/bin/openbox-session
      → ds off after session exit
→ Openbox
```

Why this slice precedes `~/.xinitrc`:
- live `~/.xinitrc` is currently only an entrypoint/delegation layer to `~/.local/bin/openbox-session-start`;
- `openbox-session-start` is a regular executable local-only Bash script, not tracked in the historical dotfiles repository or canonical repo;
- canonicalizing the delegating parent before its local-only behavior-bearing dependency would leave the startup chain partially unrecoverable;
- dependency-first ordering matches the already-successful Bashrc-before-Bash-profile migration pattern;
- the script remains user-space and rollback cost is low relative to later Openbox/auth/system slices.

Known direct behavior from CLOSED Discovery:
- invokes `ds on` before Openbox;
- invokes `ds off` after the Openbox session exits;
- launches `/usr/bin/openbox-session`;
- Drive Sync remains an independent component even though this script invokes its lifecycle switch;
- known Drive Sync failed service state remains deferred P2 and must not be debugged merely because this caller is selected.

Epistemic state:
- FACT: target ownership, execution position, local-only persistence, and high-level dependencies are known;
- FACT: live `~/.xinitrc` delegates to this script;
- FACT: `ds` is a separate local-only executable/component and its known runtime defect is non-blocking P2;
- GAP: exact current script bytes, SHA-256, mode/size, and current Bash syntax validity must be refreshed;
- GAP: exact current direct command surface should be derived from the exact bytes to ensure no dependency has been added since Discovery;
- CONFLICT: none;
- UNKNOWN-GAP: none.

No promotion or mutation is implied by this selection.


## STAGE 5 OPENBOX_SESSION_START CAPTURE / VALIDATION CHECKPOINT

Status: READ-ONLY CAPTURE PASS; LIVE TARGET UNCHANGED.

Actual-machine proof for `~/.local/bin/openbox-session-start`:
- target type: regular non-symlink;
- mode: `0755`;
- size: `188` bytes;
- SHA-256: `bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- exact Base64 capture decodes to exactly 188 bytes and reproduces the same SHA-256;
- `bash -n`: PASS.

Exact current bytes:
```bash
#!/usr/bin/env bash
set -u

cleanup() {
    "$HOME/.local/bin/ds" off >/dev/null 2>&1 || true
}

trap cleanup EXIT HUP INT TERM

"$HOME/.local/bin/ds" on

/usr/bin/openbox-session
exit $?
```

Current semantics:
- `ds on` is invoked before Openbox;
- `/usr/bin/openbox-session` starts the graphical session;
- cleanup invokes `ds off` on normal exit and the declared trapped signals;
- cleanup failure is intentionally ignored;
- no `set -e` is present, so a nonzero `ds on` result does not itself force shell exit;
- the script returns the Openbox-session exit status.

Dependency classification:
- `$HOME/.local/bin/ds` is already proven local-only user-owned behavior from the independent Drive Sync component;
- Drive Sync remains an external component boundary for this slice. This caller may own the lifecycle hook without absorbing Drive Sync units, sudo policy, privileged wrapper, or secret-bearing rclone configuration into this slice;
- exact current bytes expose no new Drive Sync dependency beyond the already-mapped `ds` interface;
- `/usr/bin/openbox-session` is the other behavior-critical direct executable.

Representation classification:
- the exact script contains no literal hostname, username-specific absolute home path, hardware/device identity, partition identity, or firmware identity;
- `$HOME` is used for the user-local hook;
- absent contrary evidence, the file is a portable-intent candidate under Stage 1 Decision 2;
- portability classification is not yet promotion approval.

Epistemic state:
- FACT: exact bytes, identity, mode/size, syntax, execution semantics, and Drive Sync boundary are known;
- CONFLICT: none;
- UNKNOWN-GAP: none;
- GAP: actual ownership of `/usr/bin/openbox-session` is not yet persisted in canonical evidence. Close only this direct dependency gap before promotion classification.

Do not execute `openbox-session-start` merely for proof and do not debug the deferred Drive Sync P2 runtime state.


## STAGE 5 OPENBOX_SESSION_START DIRECT DEPENDENCY CLOSURE

Status: CLOSED; PROMOTION INTENT GATE NEXT.

Latest actual-machine proof:
- `/usr/bin/openbox-session` is owned by `openbox 3.6.1-14`.

Combined direct dependency boundary:
- `$HOME/.local/bin/ds` → already-proven local-only user script owned by the independent Drive Sync component;
- `/usr/bin/openbox-session` → package-owned by `openbox 3.6.1-14`;
- no additional direct executable dependency appears in the exact current script.

The exact current script remains:
- regular non-symlink;
- mode `0755`;
- size `188` bytes;
- SHA-256 `bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- Bash syntax PASS.

Representation classification:
- no literal hostname, username-specific absolute home path, hardware/device identity, partition identity, firmware identity, or other proven host-only value appears;
- user-local Drive Sync hook is referenced through `$HOME`;
- package-owned Openbox is referenced through stable absolute executable path `/usr/bin/openbox-session`;
- under current Stage 1 evidence this exact script is a portable desired-intent candidate;
- if a future host lacks the required Openbox or Drive Sync capability, portability classification can be reopened based on that new evidence rather than inventing an abstraction now.

Promotion boundary:
- live GREEN behavior is not automatically canonical desired intent;
- approving the exact script would make the current lifecycle semantics canonical:
  - invoke `ds on` before Openbox;
  - trap EXIT/HUP/INT/TERM and attempt `ds off`;
  - ignore cleanup failure;
  - launch `/usr/bin/openbox-session`;
  - return the Openbox-session exit status;
  - preserve the current absence of `set -e`, meaning a failed `ds on` does not automatically abort the script.

This is a genuine operator-intent gate.


## STAGE 5 OPENBOX_SESSION_START PROMOTION / IMPLEMENTATION CHECKPOINT

Status: PROMOTED; BOUNDED WRAPPER BUILT; LIVE TARGET UNCHANGED.

Operator promotion decision:
- exact current 188-byte `~/.local/bin/openbox-session-start` is approved unchanged as portable desired intent;
- exact live bytes remain the baseline;
- executable mode `0755` is explicitly approved as desired intent;
- accepted behavior:
  - `ds on` before Openbox;
  - failure of `ds on` does not automatically abort startup under current no-`set -e` semantics;
  - `/usr/bin/openbox-session` remains the session executable;
  - traps remain `EXIT HUP INT TERM`;
  - cleanup attempts `ds off`;
  - cleanup failure remains ignored;
  - Openbox exit status remains propagated;
- no shell hardening, fail-closed redesign, cleanup change, reformatting, abstraction/generalization, or historical import is part of this promotion;
- future failure-policy change requires a separate evidence-backed candidate/proof cycle.

Canonical payload:
- path: `desired/portable/openbox/openbox-session-start`;
- exact size: `188` bytes;
- SHA-256: `bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- Git blob: `09856061e292b1da61bcfc88c44333e9f1d033b9`;
- promotion commit: `2b96c0b88b38c1aaa3c3d151f0a0cd6fa0f3ad84`;
- fetch-back content is byte-for-byte identical to the approved live capture.

Executable-mode representation:
- GitHub file creation stores the payload content itself without using repository file-mode machinery as the deployment authority;
- because `0755` is part of this slice's approved desired intent, the slice-specific wrapper carries `DESIRED_MODE=755`;
- successful materialization must produce target mode `0755`;
- rollback still restores the exact pre-apply mode captured from live state;
- this is slice-specific metadata in the wrapper, not a generic target-metadata schema or host abstraction.

Bounded wrapper:
- path: `pilot/openbox-session-start.sh`;
- wrapper creation commit: `f89fb943a194e66683907d8c86d036efd0c1ab11`;
- wrapper Git blob: `c87e0f44925fd367ce1f27c1915fe26a2769d899`;
- managed target: `~/.local/bin/openbox-session-start`;
- generated state root: `${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/openbox-session-start`;
- candidate/native validation: `bash -n`;
- apply binds reviewed canonical identity, reviewed live identity, reviewed live mode, and exact rollback artifact;
- canonical identity is checked before staging and immediately before materialization;
- staged candidate must equal the reviewed canonical identity;
- successful target mode must equal desired `0755`;
- proof/receipt failure uses bounded rollback;
- rollback restore requires post-materialization candidate content+mode to still match before overwrite;
- no generic materializer, multi-file engine, tree sync, daemon, or reconciliation engine was introduced.

Dependency boundary remains:
- `ds` is an independent Drive Sync interface, not absorbed into this slice;
- `/usr/bin/openbox-session` is package-owned by `openbox 3.6.1-14`;
- no deeper Drive Sync debugging is authorized by this promotion.

Epistemic state:
- FACT: promotion content, desired executable mode, direct dependencies, and bounded deployment semantics are known;
- GAP: local checkout has not yet synchronized the promotion/wrapper, and actual-machine wrapper syntax/validate/observe/preflight have not yet run;
- CONFLICT: none;
- UNKNOWN-GAP: none.


## STAGE 5 OPENBOX_SESSION_START ACTUAL-MACHINE PREFLIGHT CHECKPOINT

Status: PASS; LIVE TARGET UNCHANGED.

Actual-machine proof:
- local canonical checkout synchronized to `9aef2d473866502c7410a9fbb4a9133eb97d706c`;
- worktree remained clean;
- `bash -n pilot/openbox-session-start.sh`: PASS;
- canonical payload SHA-256: `bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- canonical size: `188` bytes;
- slice-specific desired executable mode: `0755`;
- candidate validation: PASS;
- receipt: `NO_RECEIPT`;
- live identity: same SHA-256 as canonical;
- `canonical_vs_live=MATCH`;
- reviewed live apply precondition SHA-256: `sha256:bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- reviewed live apply precondition mode: `0755`;
- reviewed canonical identity: same SHA-256;
- desired target mode: `0755`;
- expected content delta: empty;
- rollback root: `/home/asyraf/.local/state/personal-arch-v2/openbox-session-start`;
- receipt path: `/home/asyraf/.local/state/personal-arch-v2/openbox-session-start/latest-successful.sha256`.

Interpretation:
- first deployment proposes no content, behavior, or mode change;
- apply remains a real filesystem replacement;
- wrapper binds reviewed canonical identity, reviewed live identity, reviewed live mode, and desired mode;
- no runtime execution of the session wrapper occurred during proof;
- no Drive Sync state was changed or debugged;
- no technical GAP/CONFLICT remains before concrete rollback preparation.


## STAGE 5 OPENBOX_SESSION_START CONCRETE ROLLBACK CHECKPOINT

Status: PASS; MUTATION GATE READY.

Actual-machine rollback preparation proof:
- rollback artifact: `/home/asyraf/.local/state/personal-arch-v2/openbox-session-start/rollback.pending.CYTDO3`;
- rollback content identity: `sha256:bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- rollback mode: `0755`;
- live identity after capture: unchanged at `sha256:bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- live mode after capture: unchanged at `0755`.

The exact prepared artifact above is the artifact that apply must consume.

Proposed mutation semantics:
- target: `/home/asyraf/.local/bin/openbox-session-start`;
- reviewed canonical identity: `sha256:bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- reviewed live identity: same SHA-256;
- reviewed live mode: `0755`;
- desired target mode: `0755`;
- expected content/semantic/mode delta: none;
- apply remains a real filesystem replacement via same-directory staged file + `mv -fT`;
- apply checks reviewed canonical identity after validation and immediately before materialization;
- apply checks reviewed live content/mode before materialization;
- staged candidate must match the reviewed canonical identity;
- staged and successful target mode must equal desired `0755`;
- apply validates the exact supplied rollback artifact before mutation;
- internal post-apply proof requires exact target SHA-256, desired mode `0755`, and `bash -n` PASS;
- receipt advances only after post-apply proof PASS;
- proof/receipt failure triggers bounded rollback;
- rollback restores exact pre-apply content+mode and refuses overwrite unless the post-materialization target still equals the candidate content+desired mode;
- successful apply removes the consumed rollback artifact.

Independent closure after successful apply must additionally prove:
- canonical / receipt / live all MATCH;
- live mode remains `0755`, size `188`;
- receipt contains only the deployed SHA-256 plus newline;
- consumed rollback artifact is absent;
- exact script bytes still parse with `bash -n`;
- do NOT execute `openbox-session-start` merely as closure proof, because that would invoke Drive Sync lifecycle and Openbox; runtime session behavior is already existing GREEN and will be exercised naturally by the next real graphical session.

Residual race limit:
- the wrapper still uses bounded optimistic precondition with final recheck immediately before atomic rename;
- it is not a kernel-level hash compare-and-swap against an uncooperative concurrent writer;
- no persistent lock/daemon is introduced.

All required pre-apply evidence for this concrete slice is now available.


## STAGE 5 OPENBOX_SESSION_START APPLY EXECUTION REPORT

Operator executed the prepared openbox-session-start apply command.

Reported output:
- `apply=PASS`;
- `post_apply_proof=PASS`;
- `receipt=UPDATED`.

This proves the slice-specific wrapper completed its internal success path with:
- reviewed canonical identity binding;
- reviewed live identity/mode binding;
- desired executable mode `0755`;
- bounded rollback protection;
- post-apply hash/mode/`bash -n` proof before receipt update.

The slice is not yet CLOSED because independent post-apply closure proof remains required.

Required closure proof:
- canonical / receipt / live all MATCH;
- live SHA-256 remains `bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- live mode/size remain `0755` / `188`;
- receipt is a regular non-symlink with only the deployed SHA-256 plus newline;
- consumed rollback artifact `rollback.pending.CYTDO3` is absent;
- `bash -n ~/.local/bin/openbox-session-start` still PASS;
- closure must not deliberately execute the script, Openbox, or Drive Sync.

No further live mutation is needed or authorized for closure.


## STAGE 5 OPENBOX_SESSION_START FINAL CLOSURE

Status: GREEN / CLOSED.

Independent actual-machine post-apply proof:
- canonical identity: `sha256:bbd8f471d0619f10bafb5ccc39c3f3df724720fb7f4be1d13ad579d2b2abdebe`;
- receipt identity: same SHA-256;
- live identity: same SHA-256;
- `canonical_vs_receipt=MATCH`;
- `receipt_vs_live=MATCH`;
- `canonical_vs_live=MATCH`;
- live target mode: `0755`;
- live target size: `188` bytes;
- live `bash -n`: PASS;
- receipt type: regular non-symlink;
- receipt mode: `0600`;
- receipt size: `65` bytes;
- receipt content: only the deployed SHA-256 identity plus newline;
- consumed rollback artifact `rollback.pending.CYTDO3`: ABSENT.

Conclusion:
- `~/.local/bin/openbox-session-start` is now canonical, deployed, and independently proven;
- approved lifecycle semantics and executable mode are preserved exactly;
- Drive Sync remains an independent external component boundary;
- closure did not deliberately execute Openbox or Drive Sync merely for proof.

### Next dependency position

With the delegated script now GREEN / CLOSED, the dependency graph returns to its parent:

```text
TTY login
→ ~/.bash_profile                    [GREEN / CLOSED]
   → ~/.bashrc                       [GREEN / CLOSED]
→ operator runs startx
→ ~/.xinitrc                         [NEXT]
   → ~/.local/bin/openbox-session-start [GREEN / CLOSED]
→ Openbox
```

Known persisted facts for `~/.xinitrc`:
- live `~/.xinitrc` is a symlink to `~/projects/arch/dotfiles/openbox/xinitrc`;
- that historical-dotfiles path was explicitly preserved and pushed previously because it carried active live behavior;
- its current known behavior is `exec "$HOME/.local/bin/openbox-session-start"`;
- historical dotfiles remain reference-only for Personal Arch v2 and must not automatically become canonical merely because live currently points there.

Epistemic state for the xinitrc slice:
- FACT: execution position, symlink ownership shape, and delegated child are known;
- FACT: delegated child is now GREEN / CLOSED;
- GAP: refresh exact current symlink target identity, resolved file bytes, mode/size, and Bash syntax after latest activity;
- CONFLICT: none;
- UNKNOWN-GAP: none.


## STAGE 5 XINITRC CAPTURE / VALIDATION CHECKPOINT

Status: READ-ONLY CAPTURE PASS; LIVE TARGET UNCHANGED.

Actual-machine proof for live `~/.xinitrc`:
- live path type: symlink;
- exact symlink target: `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc`;
- resolved path: same historical-dotfiles file;
- resolved target type: regular non-symlink;
- resolved SHA-256: `2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- resolved mode: `0755`;
- resolved size: `79` bytes;
- `bash -n`: PASS;
- exact Base64 capture decodes to exactly 79 bytes and reproduces the same SHA-256.

Exact resolved content:
```bash
# Minimal TTY to Openbox session
exec "$HOME/.local/bin/openbox-session-start"
```

Dependency classification:
- the only behavior-bearing delegated child is `$HOME/.local/bin/openbox-session-start`;
- that child is now GREEN / CLOSED in Personal Arch v2;
- no additional direct dependency appears in the exact xinitrc payload.

Representation classification:
- payload contains no literal hostname, username-specific absolute home path, device identity, hardware path, partition identity, or firmware identity;
- `$HOME` is used for the delegated user-local child;
- exact payload is therefore a portable desired-intent candidate under current Stage 1 evidence;
- resolved executable mode `0755` is behaviorally relevant for the current startx/xinit entrypoint and is a candidate desired mode if promoted.

Live-identity boundary:
- current live `~/.xinitrc` identity is a symlink into the historical dotfiles repository;
- Personal Arch v2 already CLOSED the deployment-mechanism decision as explicit materialization rather than symlink identity;
- historical dotfiles remain reference-only and are not canonical merely because live currently points there;
- therefore eventual deployment of an approved xinitrc candidate must replace the symlink with a regular materialized file at `~/.xinitrc`;
- that future mutation changes target identity class (symlink → regular file) while preserving approved payload semantics;
- no new symlink-management framework or repository coupling is required.

Epistemic state:
- FACT: symlink identity, resolved target, exact bytes/hash/mode/size, syntax, and direct dependency are known;
- FACT: delegated child is already GREEN / CLOSED;
- FACT: materialized deployment rather than symlink identity is already an architecture decision;
- CONFLICT: none;
- UNKNOWN-GAP: none;
- GAP: no technical discovery gap blocks promotion classification.

Promotion boundary:
- existing GREEN live behavior is not automatically canonical desired intent;
- operator approval is still required for exact payload + executable intent;
- promotion itself does not mutate the live symlink.


## STAGE 5 XINITRC PROMOTION / IMPLEMENTATION CHECKPOINT

Status: PROMOTED; SYMLINK-AWARE BOUNDED WRAPPER BUILT; LIVE TARGET UNCHANGED.

Operator promotion decision:
- exact current resolved 79-byte xinitrc payload is approved unchanged as portable desired intent;
- approved canonical content is:
```bash
# Minimal TTY to Openbox session
exec "$HOME/.local/bin/openbox-session-start"
```
- exact payload bytes and current behavior are preserved;
- desired materialized target mode is `0755`;
- delegated `openbox-session-start` dependency is already GREEN / CLOSED.

Content / behavior contract:
- no payload rewrite;
- no reformatting;
- no added abstraction;
- no startup-policy change.

Identity / ownership contract:
- current live `~/.xinitrc` is a symlink to `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc`;
- that symlink identity is not desired Personal Arch v2 state;
- successful deployment must produce a regular non-symlink materialized `~/.xinitrc`;
- historical dotfiles cease to be the live dependency for this slice after successful deployment;
- symlink → regular-file transition is intentional ownership/materialization change, not behavior drift;
- historical dotfiles are not cleaned up as part of this slice.

Canonical payload:
- path: `desired/portable/openbox/xinitrc`;
- size: `79` bytes;
- SHA-256: `2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- Git blob: `b888fbdab5709868c25fe362a5733bee5ed4b383`;
- promotion commit: `fb753c737b97e2d6a65948ecbe48471b9c8bf7b5`;
- fetch-back content is byte-for-byte identical to the approved resolved live payload.

Bounded deployment wrapper:
- path: `pilot/xinitrc.sh`;
- initial wrapper commit: `06478c74e189c69279ed5c719ba5df385b5cb48d`;
- observer fail-clean correction commit: `ea23b3943f13c1bb74aa6c94132d7d55367c35b0`;
- desired target type: regular non-symlink;
- desired target mode: `0755`;
- candidate/native validation: `bash -n`;
- generated state root: `${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/xinitrc`.

Symlink-aware precondition / rollback semantics:
- preflight and apply bind the reviewed exact symlink target string;
- they also bind the reviewed resolved content SHA-256 and resolved mode;
- apply additionally binds the reviewed canonical SHA-256;
- immediate pre-materialization checks revalidate canonical identity and the complete reviewed symlink state;
- successful materialization stages a regular `0755` candidate in the target directory and replaces the symlink via `mv -fT`;
- post-apply proof requires regular non-symlink target type, exact canonical content hash, mode `0755`, and `bash -n` PASS;
- receipt advances only after successful post-apply proof.

Rollback fidelity for the current symlink pre-state:
- rollback artifact records pre-apply type `SYMLINK`, exact symlink target, resolved SHA-256, and resolved mode;
- rollback does NOT copy, rewrite, or own the historical-dotfiles target file;
- before restoring the symlink, rollback verifies the external target path still represents the captured resolved content/mode;
- rollback then recreates the exact symlink identity and verifies the restored link target plus resolved content/mode;
- if the external historical target itself changed concurrently, rollback fails closed rather than pretending the pre-apply behavior was restored;
- this is a bounded slice-specific mechanism, not a generic symlink-management framework.

Known residual concurrency limit remains:
- the design is optimistic/fail-closed with final rechecks immediately before mutation;
- it is not a kernel-level CAS against an uncooperative writer in the tiny check→rename window;
- no persistent lock or daemon is introduced.

Epistemic state:
- FACT: promotion payload, desired mode/type, delegated dependency, and symlink-aware rollback semantics are defined;
- FACT: historical dotfiles remain reference-only and are not mutated by this deployment mechanism;
- GAP: the new wrapper has not yet been exercised on the actual machine; local checkout sync, wrapper `bash -n`, validate/observe/preflight, and exact symlink-precondition output are still required;
- CONFLICT: none;
- UNKNOWN-GAP: none.


## STAGE 5 XINITRC ACTUAL-MACHINE PREFLIGHT CHECKPOINT

Status: PASS; LIVE TARGET UNCHANGED.

Actual-machine proof:
- local canonical checkout synchronized to `61dc322d7deaa2207cfbba330b8480165751321a`;
- worktree remained clean;
- `bash -n pilot/xinitrc.sh`: PASS;
- canonical SHA-256: `2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- canonical size: `79` bytes;
- desired materialized mode: `0755`;
- candidate validation: PASS;
- receipt: `NO_RECEIPT`.

Reviewed live pre-state:
- target type: `SYMLINK`;
- exact link target: `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc`;
- resolved content identity: `sha256:2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- resolved mode: `0755`;
- canonical vs resolved live content: MATCH;
- materialization state: `SYMLINK_TRANSITION_REQUIRED`.

Desired post-state:
- target type: `REGULAR_NON_SYMLINK`;
- content identity: canonical SHA-256 above;
- mode: `0755`;
- semantic/content delta: none;
- identity/ownership delta: intentional symlink → regular materialized file.

Interpretation:
- payload behavior remains exactly GREEN;
- the only intended live-state change is ownership/materialization identity;
- historical dotfiles remain untouched;
- the symlink target is part of the reviewed precondition and must remain stable until mutation;
- no technical GAP/CONFLICT remains before concrete symlink-state rollback preparation.


## STAGE 5 XINITRC CONCRETE SYMLINK-STATE ROLLBACK CHECKPOINT

Status: PASS; MUTATION GATE READY.

Actual-machine rollback preparation proof:
- rollback artifact: `/home/asyraf/.local/state/personal-arch-v2/xinitrc/rollback.pending.lsJTdU`;
- rollback type: `SYMLINK`;
- rollback link target: `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc`;
- rollback resolved identity: `sha256:2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- rollback resolved mode: `0755`;
- live type after capture: `SYMLINK`;
- live exact link target after capture: unchanged;
- live resolved identity after capture: unchanged;
- live resolved mode after capture: unchanged at `0755`.

The exact prepared artifact above is the artifact that apply must consume.

Proposed mutation semantics:
- live target: `/home/asyraf/.xinitrc`;
- reviewed canonical identity: `sha256:2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- reviewed pre-apply target type: `SYMLINK`;
- reviewed exact symlink target: `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc`;
- reviewed resolved identity: same SHA-256;
- reviewed resolved mode: `0755`;
- desired post-apply target type: `REGULAR_NON_SYMLINK`;
- desired post-apply mode: `0755`;
- expected content/behavior delta: none;
- expected ownership/materialization delta: intentional symlink → regular materialized file.

Apply safety semantics:
- validate exact canonical candidate;
- recheck canonical identity;
- verify exact reviewed symlink target string;
- verify resolved content SHA-256 and mode;
- validate exact rollback artifact;
- stage the canonical payload in the target directory as mode `0755`;
- immediately recheck canonical + complete symlink precondition;
- replace symlink using same-directory staged regular file + `mv -fT`;
- post-apply proof requires regular non-symlink target, exact canonical hash, mode `0755`, and `bash -n` PASS;
- receipt advances only after post-apply proof PASS.

Rollback semantics:
- rollback only runs if the post-materialization target still equals the exact candidate regular file and mode;
- before recreating the old symlink, rollback verifies the historical target path still resolves to the captured hash/mode;
- rollback then recreates the exact original symlink target and verifies link identity + resolved content/mode;
- if the external historical target changed, rollback fails closed rather than claiming successful restoration;
- successful apply consumes/removes the rollback artifact;
- historical dotfiles themselves are not modified.

Independent closure after successful apply must prove:
- canonical / receipt / live content all MATCH;
- live type is `REGULAR_NON_SYMLINK`;
- live mode/size are `0755` / `79`;
- live `bash -n` PASS;
- receipt contains only deployed SHA-256 plus newline;
- consumed rollback artifact is absent;
- `readlink ~/.xinitrc` no longer returns the historical-dotfiles target;
- historical target file remains present and unchanged, but is no longer the live dependency for xinitrc.

Residual concurrency limit remains the already-approved bounded optimistic precondition model; no persistent lock/daemon is added.


## STAGE 5 XINITRC APPLY BLOCKED BEFORE MUTATION

Attempted approved apply returned:

`ERROR: supplied rollback artifact is not usable for the reviewed symlink state`

Interpretation:
- failure occurred in `validate_rollback_artifact` before staging/materialization;
- `mv -fT` was not reached;
- no receipt update was reached;
- therefore this report does not establish any mutation of `~/.xinitrc`;
- the exact same rollback artifact had passed validation during `prepare-rollback`, so current evidence is a CONFLICT rather than evidence that the artifact was originally malformed.

Known prepared artifact:
- `/home/asyraf/.local/state/personal-arch-v2/xinitrc/rollback.pending.lsJTdU`;
- expected type: `SYMLINK`;
- expected link target: `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc`;
- expected resolved identity: `sha256:2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- expected resolved mode: `0755`.

Epistemic state:
- FACT: apply was blocked before mutation by rollback-artifact validation;
- CONFLICT: artifact passed validation during creation but failed the same validation boundary during apply;
- GAP: determine whether the artifact path/files changed/disappeared, whether any stored field differs byte-for-byte from the reviewed values, and reconfirm live symlink state;
- UNKNOWN-GAP: none.

Do not recreate the rollback artifact, patch the wrapper, or retry apply until this conflict is discriminated.


## STAGE 5 XINITRC ROLLBACK VALIDATION CONFLICT RESOLUTION

Conflict discriminator result:
- rollback artifact directory is present, mode `0700`;
- all four artifact metadata files are regular non-symlinks, mode `0600`;
- stored `type=SYMLINK`: PASS;
- stored exact link target: PASS;
- stored resolved SHA-256: PASS;
- stored resolved mode `755`: PASS;
- mode format validation: PASS;
- live `~/.xinitrc` remains the reviewed symlink;
- live exact link target remains unchanged;
- live resolved SHA-256/mode remain unchanged;
- wrapper observe still reports canonical/live content MATCH and `SYMLINK_TRANSITION_REQUIRED`.

Root cause:
- `pilot/xinitrc.sh` apply dispatch forwarded the eleventh positional argument as `"$11"`;
- in Bash, unbraced `$11` is parsed as `11`, not positional parameter 11;
- because `$1` is `apply`, the rollback argument passed into `apply_candidate` became `apply1`;
- `validate_rollback_artifact` therefore correctly rejected the bogus rollback path before any mutation.

Minimal correction:
- changed only the dispatch argument from `"$11"` to `"${11}"`;
- correction commit: `e90402fa2f4021d989b4cb7db9109da3dcc36770`;
- corrected wrapper Git blob: `d722a1964247cfd6b66c19083b4b3a07aae354e5`;
- fetch-back confirms the apply call is now `apply_candidate "$3" "$5" "$7" "$9" "${11}"`;
- fetch-back scan found no remaining unbraced multi-digit positional references in the wrapper.

Scope:
- no deployment semantics changed;
- no canonical payload changed;
- no rollback artifact was recreated;
- no live state was mutated;
- no historical-dotfiles content was changed;
- existing operator-approved xinitrc ownership/materialization transition remains the same.

Epistemic state:
- FACT: artifact and live state are healthy and unchanged;
- FACT: exact wrapper defect and causal mechanism are identified;
- CONFLICT: resolved;
- GAP: corrected wrapper must be synchronized to the actual machine and pass local syntax/fetch-back proof before retrying live apply;
- UNKNOWN-GAP: none.


## STAGE 5 XINITRC CORRECTED-WRAPPER LOCAL PROOF

Status: PASS; ORIGINAL MUTATION GATE RESTORED.

Actual-machine proof after syncing the wrapper fix:
- local checkout fast-forwarded cleanly to `25a7432f7cf8fe01e0c90694d899a3ec93bb2825`;
- wrapper `bash -n`: PASS;
- apply dispatch is exactly:
  `apply_candidate "$3" "$5" "$7" "$9" "${11}"`;
- no unbraced multi-digit positional references remain;
- existing rollback artifact remains present and unchanged;
- rollback metadata still records:
  - type `SYMLINK`;
  - link target `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc`;
  - resolved identity `sha256:2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
  - resolved mode `0755`;
- live `~/.xinitrc` remains the reviewed symlink;
- exact link target remains unchanged;
- resolved SHA-256 remains canonical-identical;
- resolved mode/size remain `0755` / `79`;
- receipt remains `NO_RECEIPT`;
- observer still reports `canonical_vs_live_content=MATCH`;
- observer still reports `materialization_state=SYMLINK_TRANSITION_REQUIRED`.

Conclusion:
- previous apply failure was entirely explained by the fixed argument-forwarding defect;
- no new rollback capture is required;
- no new discovery is required;
- canonical/live/rollback review identities remain valid;
- deployment semantics and operator-approved ownership/materialization transition are unchanged.

The original mutation packet is therefore valid again.


## STAGE 5 XINITRC APPLY EXECUTION REPORT

Operator retried the already-approved xinitrc materialization mutation after the argument-forwarding fix.

Reported output:
- `apply=PASS`;
- `post_apply_proof=PASS`;
- `receipt=UPDATED`.

Internal success-path implications:
- reviewed canonical identity was accepted;
- reviewed symlink target + resolved hash/mode precondition was accepted;
- prepared rollback artifact was accepted;
- staged candidate materialized successfully;
- post-apply proof accepted target type/content/mode/syntax;
- receipt update completed.

This is not yet independent closure.

Required independent closure:
- canonical / receipt / live content all MATCH;
- live `~/.xinitrc` is a regular non-symlink;
- live mode is `0755`;
- live size is `79` bytes;
- live SHA-256 is `2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- `bash -n ~/.xinitrc` PASS;
- receipt is regular non-symlink, mode `0600`, size `65`, and contains only deployed SHA-256 plus newline;
- consumed rollback artifact `rollback.pending.lsJTdU` is absent;
- `readlink ~/.xinitrc` returns no historical-dotfiles target;
- historical file `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc` remains present and unchanged at the reviewed SHA-256/mode, proving it was not mutated during ownership transition.

No further live mutation is required for closure.


## STAGE 5 XINITRC FINAL CLOSURE

Status: GREEN / CLOSED.

Independent actual-machine closure proof:
- canonical identity: `sha256:2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`;
- receipt identity: same SHA-256;
- live content identity: same SHA-256;
- `canonical_vs_receipt=MATCH`;
- `receipt_vs_live=MATCH`;
- `canonical_vs_live_content=MATCH`;
- `materialization_state=DESIRED`;
- live target type: `REGULAR_NON_SYMLINK`;
- live mode: `0755`;
- live size: `79` bytes;
- live `bash -n`: PASS;
- `readlink ~/.xinitrc`: no link target;
- receipt type: regular non-symlink;
- receipt mode: `0600`;
- receipt size: `65` bytes;
- receipt content: only deployed SHA-256 plus newline;
- consumed rollback artifact `rollback.pending.lsJTdU`: ABSENT;
- historical reference file remains a regular non-symlink at the same SHA-256, mode `0755`, size `79`.

Conclusion:
- xinitrc ownership/materialization transition completed exactly as approved;
- content and behavior remained unchanged;
- live xinitrc is now independent of the historical dotfiles symlink;
- historical dotfiles were not modified by the transition;
- `~/.xinitrc` is canonical, deployed, and independently proven.

### Next Stage 5 branch selection

The graphical-session dependency position now reaches Openbox-managed user configuration.

Known sibling paths:
- `~/.config/openbox/environment`;
- `~/.config/openbox/autostart`;
- `~/.config/openbox/rc.xml`.

Selection: `~/.config/openbox/environment` first.

Rationale:
- it is an independent Openbox session configuration sibling;
- prior persisted evidence says its live content was identical to the historical dotfiles reference;
- unlike `rc.xml`, it is not currently known to delegate into the local-only `secure-launch` authentication path;
- `rc.xml` is intentionally deferred until its direct local auth-launch dependency boundary is handled or explicitly classified;
- `autostart` remains a separate sibling with behavior-bearing process startup and will follow its own evidence;
- choosing environment first reduces blast radius without changing dependency semantics or reopening broad discovery.

Epistemic state for the environment slice:
- FACT: live path was previously proven regular and identical to historical reference;
- GAP: exact current bytes/hash/mode/size and current equality to the historical reference need a bounded refresh because prior proof predates recent Stage 5 work;
- CONFLICT: none;
- UNKNOWN-GAP: none.


## STAGE 5 OPENBOX ENVIRONMENT REFRESH CHECKPOINT

Status: READ-ONLY REFRESH PASS; LIVE TARGET UNCHANGED.

Actual-machine proof:
- live path: `~/.config/openbox/environment`;
- live type: regular non-symlink;
- live SHA-256: `d31b90687e1a9cf10fe83cbfbffd1542f0f06d5d285c4414ab34fdba8ec84b5c`;
- live mode: `0755`;
- live size: `379` bytes;
- local historical reference has the same SHA-256, mode, and size;
- live vs local historical reference: IDENTICAL;
- remote historical reference blob previously fetched: `3311bd6feb066f30c9fc0e4904d25e507c52d34e`;
- remote historical reference exact size: `379` bytes;
- no active non-comment/non-blank lines exist.

Exact known content is an Openbox environment template consisting only of comments. It contains no active environment assignment.

Classification:
- no current behavior-bearing dependency is present in this file;
- no host-specific identity or secret is present;
- the literal `$HOME` occurrence is only explanatory comment text;
- current mode `0755` is observed live state, but no current active behavior requires executability;
- historical equality proves reference provenance, not a requirement to promote the file into Personal Arch v2.

Epistemic state:
- FACT: exact current identity, metadata, historical equality, and absence of active content are known;
- CONFLICT: none;
- UNKNOWN-GAP: none;
- GAP: operator policy is required only on whether this inactive file should be managed as desired state at all.

Overengineering guard:
- do not create a canonical payload, wrapper, receipt, or rollback mechanism merely because the file exists;
- management is justified only if the operator wants this inactive template itself to be an intentional recoverable state.


## STAGE 5 OPENBOX ENVIRONMENT MANAGEMENT DECISION

Status: INTENTIONALLY UNMANAGED / INERT UNDER CURRENT EVIDENCE.

Operator decision: B.

Rationale:
- current file carries no active desired behavior;
- no active environment assignment needs reconstruction;
- mere file existence does not justify canonical ownership;
- Personal Arch v2 canonical state represents operator intent, not every byte present in `$HOME`;
- managing this file now would introduce canonical payload, materialization, receipt, rollback, validation, and lifecycle machinery without a proven requirement.

Consequences:
- do not create a canonical payload;
- do not create a deployment wrapper/materializer entry;
- do not create a receipt;
- do not create rollback state;
- do not mutate the live file;
- do not mutate the historical file;
- do not normalize mode;
- observed executable mode `0755` is not a decision boundary because the file is intentionally unmanaged;
- current live state remains preserved exactly as-is.

Reopen condition:
- reopen only if new evidence shows `~/.config/openbox/environment` gains active behavior or becomes a real dependency of desired session state.

This decision closes the environment slice without deployment work.

### Next behavior-bearing Openbox sibling

Selected next slice: `~/.config/openbox/autostart`.

Rationale:
- it is behavior-bearing and participates directly in graphical-session startup;
- prior evidence shows live behavior differs from historical reference;
- known live responsibilities include systemd/DBus environment propagation, Thunar daemon startup, and wallpaper setup;
- unlike `rc.xml`, it is not currently known to depend on the custom `secure-launch → PAM/auth` chain;
- therefore autostart is the next lower-risk behavior-bearing sibling in the dependency graph.

Known historical remote reference for comparison:
- repository: `Asyraf2003/dotfiles`;
- path: `openbox/autostart`;
- Git blob: `333c97e83d5197eccd29e35c99c2bd54fb109b8d`;
- exact size: `166` bytes;
- SHA-256: `c512494725b84f70ed6b29e94c256ef1cc694432c2e451a7ffdd138bf68c4333`;
- historical active behavior starts PipeWire/WirePlumber/PipeWire Pulse explicitly, exports `XDG_CURRENT_DESKTOP=GNOME`, sleeps one second, then starts `/usr/lib/xdg-desktop-portal-gtk` in background.
- this is reference evidence only, not current desired state.

Known prior evidence is useful but predates recent Stage 5 work, so exact current live bytes/hash/mode/size and direct command surface must be refreshed before classification.


## STAGE 5 OPENBOX AUTOSTART CAPTURE CHECKPOINT

Status: READ-ONLY CAPTURE PASS; LIVE TARGET UNCHANGED.

Actual-machine proof:
- live path: `~/.config/openbox/autostart`;
- target type: regular non-symlink;
- SHA-256: `7ee92596980848bccd0ef8dc77f5b8ba88bd4d9123f93077a8b78a6f5c26cf92`;
- mode: `0755`;
- size: `685` bytes;
- `bash -n`: PASS;
- exact bytes were captured losslessly as Base64;
- live differs from both local and remote historical `dotfiles/openbox/autostart` reference;
- historical reference remains SHA-256 `c512494725b84f70ed6b29e94c256ef1cc694432c2e451a7ffdd138bf68c4333`, mode `0755`, size `166`.

Current active command surface only:
1. `dbus-update-activation-environment --systemd --all &`
2. `thunar --daemon &`
3. `feh --no-fehbg --bg-fill '/home/asyraf/downloads/Telegram Desktop/Pure OLED Black.png' &`

All other captured lines are comments/blank lines.

Representation classification:
- current exact payload contains a literal operator-home absolute wallpaper path;
- therefore exact-current representation is a HOST-SCOPED candidate under current evidence;
- this classification does not imply the wallpaper asset itself is canonical or managed;
- no normalization to `$HOME`, XDG paths, or another wallpaper location is authorized during capture.

Historical drift:
- historical autostart explicitly started PipeWire/WirePlumber/PipeWire Pulse, exported `XDG_CURRENT_DESKTOP=GNOME`, and started the GTK portal;
- none of those active lines are present in current live autostart;
- do not restore historical behavior merely because it is tracked.

Epistemic state:
- FACT: exact live content identity/metadata/syntax and active command surface are known;
- FACT: exact-current candidate is host-scoped due to the literal wallpaper path;
- FACT: live and historical references differ behaviorally;
- CONFLICT: none;
- GAP: package/native ownership of the three active executable commands is not yet refreshed for this slice;
- GAP: the literal wallpaper asset's current existence/type/identity is not yet proven;
- UNKNOWN-GAP: none.

Only those direct dependencies are decision-relevant before a promotion-intent gate. Do not inspect daemon internals, portal internals, Thunar settings, wallpaper history, or unrelated Openbox configuration.


## STAGE 5 OPENBOX AUTOSTART DIRECT DEPENDENCY CHECKPOINT

Status: DEPENDENCY BOUNDARY CLOSED; LIVE TARGET UNCHANGED.

Actual-machine direct dependency proof:
- `dbus-update-activation-environment` resolves to `/usr/bin/dbus-update-activation-environment`, owned by `dbus 1.16.2-1`;
- `thunar` resolves to `/usr/bin/thunar`, owned by `thunar 4.20.10-1`;
- `feh` resolves to `/usr/bin/feh`, owned by `feh 3.13.1-1`.

Literal wallpaper dependency:
- path: `/home/asyraf/downloads/Telegram Desktop/Pure OLED Black.png`;
- type: regular non-symlink;
- SHA-256: `e5b74bb3a6778f3c54a4d5bb2b6304e9fddad426e0afd091c3c5cdce30fbbd04`;
- mode: `0644`;
- size: `309146` bytes.

Dependency classification:
- all active executable commands are package/native-owned;
- no local-only executable dependency is present in the current autostart payload;
- the wallpaper is an external personal-data asset referenced by the desired session behavior;
- Personal Arch v2 architecture already separates personal-data backup/recovery from operator-authored configuration ownership;
- therefore the wallpaper asset is not absorbed into the autostart canonical payload or deployment machinery merely because it is referenced;
- exact-current autostart remains HOST-SCOPED because the approved live behavior currently contains the literal `/home/asyraf/...` wallpaper path.

Known exact-current candidate:
- live SHA-256: `7ee92596980848bccd0ef8dc77f5b8ba88bd4d9123f93077a8b78a6f5c26cf92`;
- mode: `0755`;
- size: `685` bytes;
- shell syntax proof: PASS;
- active behavior:
  1. propagate environment through `dbus-update-activation-environment --systemd --all &`;
  2. start `thunar --daemon &`;
  3. apply the literal wallpaper with `feh --no-fehbg --bg-fill ... &`;
- historical PipeWire/WirePlumber/portal startup behavior is absent and must not be restored.

Epistemic state:
- FACT: exact live payload/metadata, active commands, command ownership, and wallpaper dependency identity are known;
- FACT: exact-current representation is host-scoped;
- FACT: wallpaper asset is external personal-data state, not config ownership;
- CONFLICT: none;
- GAP: no technical discovery gap blocks promotion intent;
- UNKNOWN-GAP: none.

Promotion itself would not mutate the live file or wallpaper.


## STAGE 5 OPENBOX AUTOSTART PROMOTION / IMPLEMENTATION CHECKPOINT

Status: PROMOTED; BOUNDED WRAPPER BUILT; LIVE TARGET UNCHANGED.

Operator promotion decision:
- exact current 685-byte live `~/.config/openbox/autostart` is approved unchanged as HOST-SCOPED desired intent for `zenbook`;
- exact validated bytes are preserved;
- desired mode remains `0755`;
- active behavior preserved exactly:
  - `dbus-update-activation-environment --systemd --all &`;
  - `thunar --daemon &`;
  - exact `feh --no-fehbg --bg-fill '/home/asyraf/downloads/Telegram Desktop/Pure OLED Black.png' &`;
- all comments are preserved;
- historical PipeWire/WirePlumber/portal startup lines remain absent.

Representation:
- canonical path: `desired/host/zenbook/openbox/autostart`;
- exact size: `685` bytes;
- SHA-256: `7ee92596980848bccd0ef8dc77f5b8ba88bd4d9123f93077a8b78a6f5c26cf92`;
- Git blob: `8179c88e2656a2e983497a0e449ddfbed958fdd7`;
- promotion commit: `ae5a906a89ed0de7767ebc1d267b560c9eb7c3c4`;
- host scope is justified only by the literal user-specific wallpaper path;
- no rewrite to `$HOME`, variable, template, indirection, or portability abstraction was introduced.

External wallpaper dependency:
- path: `/home/asyraf/downloads/Telegram Desktop/Pure OLED Black.png`;
- known identity: `sha256:e5b74bb3a6778f3c54a4d5bb2b6304e9fddad426e0afd091c3c5cdce30fbbd04`;
- mode/size: `0644` / `309146`;
- remains external personal-data state;
- it is not copied into canonical config;
- it is not part of deployment receipt;
- it is not part of autostart rollback payload;
- future absence/failure is classified only if evidence appears then.

Bounded wrapper:
- path: `pilot/openbox-autostart.sh`;
- creation commit: `b43b8f8536cefd731883f9c46baf9b1c0b4cd1d2`;
- Git blob: `d7f89018b5a2cf8ccb1e0678270358d66e7f2f51`;
- managed target: `~/.config/openbox/autostart`;
- generated state root: `${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/openbox-autostart`;
- desired mode: `0755`;
- candidate validation: `bash -n`;
- reviewed canonical identity, reviewed live identity/mode, rollback artifact, post-apply proof, and receipt semantics reuse the already-proven bounded regular-file deployment class;
- no generic framework/tree-sync/daemon was introduced.

Fetch-back wrapper proof:
- canonical/target/state-root paths are correct;
- no stale `openbox-session-start` references remain;
- canonical binding and Bash syntax validation are present;
- staged/rollback temp names are slice-specific.

Epistemic state:
- FACT: exact canonical payload, desired mode, host scope, external dependency classification, and bounded deployment mechanism are defined;
- GAP: local checkout has not yet synchronized this promotion/wrapper and actual-machine wrapper syntax/validate/observe/preflight remain unproven;
- CONFLICT: none;
- UNKNOWN-GAP: none.


## STAGE 5 OPENBOX AUTOSTART ACTUAL-MACHINE PREFLIGHT CHECKPOINT

Status: PASS; LIVE TARGET UNCHANGED.

Actual-machine proof:
- local canonical checkout synchronized to `dcdb71d6cae1f4cb8349086d8ae5c9eeb0b6de88`;
- worktree remained clean;
- `bash -n pilot/openbox-autostart.sh`: PASS;
- canonical SHA-256: `7ee92596980848bccd0ef8dc77f5b8ba88bd4d9123f93077a8b78a6f5c26cf92`;
- canonical size: `685` bytes;
- desired mode: `0755`;
- candidate validation: PASS;
- receipt: `NO_RECEIPT`;
- live identity: same SHA-256 as canonical;
- `canonical_vs_live=MATCH`;
- reviewed live apply precondition SHA-256: `sha256:7ee92596980848bccd0ef8dc77f5b8ba88bd4d9123f93077a8b78a6f5c26cf92`;
- reviewed live apply precondition mode: `0755`;
- desired target mode: `0755`;
- expected content delta: empty.

Interpretation:
- first deployment proposes no content, behavior, or mode change;
- wallpaper remains an external personal-data dependency and is outside receipt/rollback payload;
- historical autostart behavior remains intentionally absent;
- no technical GAP/CONFLICT remains before concrete rollback preparation.


## STAGE 5 OPENBOX AUTOSTART CONCRETE ROLLBACK CHECKPOINT

Status: PASS; MUTATION GATE READY.

Actual-machine rollback preparation proof:
- rollback artifact: `/home/asyraf/.local/state/personal-arch-v2/openbox-autostart/rollback.pending.n7QtYM`;
- rollback content identity: `sha256:7ee92596980848bccd0ef8dc77f5b8ba88bd4d9123f93077a8b78a6f5c26cf92`;
- rollback mode: `0755`;
- live identity after capture: unchanged at the same SHA-256;
- live mode after capture: unchanged at `0755`.

The exact prepared artifact above is the artifact that apply must consume.

Proposed mutation semantics:
- target: `/home/asyraf/.config/openbox/autostart`;
- reviewed canonical identity: `sha256:7ee92596980848bccd0ef8dc77f5b8ba88bd4d9123f93077a8b78a6f5c26cf92`;
- reviewed live identity: same SHA-256;
- reviewed live mode: `0755`;
- desired target mode: `0755`;
- expected content/behavior/mode delta: none;
- apply remains a real filesystem replacement via same-directory staged file + `mv -fT`.

Apply safety:
- reviewed canonical identity is checked after validation and immediately before materialization;
- reviewed live identity/mode is checked before materialization;
- exact rollback artifact is validated before mutation;
- staged candidate must match reviewed canonical identity;
- successful target must match canonical hash, desired mode `0755`, and `bash -n` PASS;
- receipt advances only after post-apply proof PASS;
- post-apply proof or receipt failure triggers bounded rollback;
- rollback restores exact pre-apply content and mode if the candidate still matches the expected post-materialization state.

External wallpaper dependency remains outside:
- canonical asset ownership;
- rollback payload;
- deployment receipt.

Independent closure after successful apply must prove:
- canonical / receipt / live all MATCH;
- live mode remains `0755`, size `685`;
- live `bash -n` PASS;
- receipt contains only deployed SHA-256 plus newline;
- consumed rollback artifact is absent;
- wallpaper asset was not modified by this deployment.

Residual concurrency limit remains the already-approved optimistic-precondition model; no lock/daemon is introduced.


## STAGE 5 OPENBOX AUTOSTART APPLY EXECUTION REPORT

Operator executed the prepared Openbox autostart apply command.

Reported output:
- `apply=PASS`;
- `post_apply_proof=PASS`;
- `receipt=UPDATED`.

Internal success-path implications:
- reviewed canonical identity was accepted;
- reviewed live identity/mode precondition was accepted;
- prepared rollback artifact was accepted;
- staged candidate materialized successfully;
- post-apply hash/mode/`bash -n` proof passed;
- receipt update completed.

This slice is not yet CLOSED because independent post-apply closure proof remains required.

Required independent closure:
- canonical / receipt / live all MATCH;
- live mode remains `0755`;
- live size remains `685`;
- live `bash -n` PASS;
- receipt is regular non-symlink, mode `0600`, size `65`, and contains only deployed SHA-256 plus newline;
- consumed rollback artifact `rollback.pending.n7QtYM` is absent;
- external wallpaper asset remains present with the previously reviewed SHA-256/mode/size;
- historical dotfiles autostart remains untouched.

No further live mutation is required for closure.


## STAGE 5 OPENBOX AUTOSTART FINAL CLOSURE

Status: GREEN / CLOSED.

Independent actual-machine closure proof:
- canonical identity: `sha256:7ee92596980848bccd0ef8dc77f5b8ba88bd4d9123f93077a8b78a6f5c26cf92`;
- receipt identity: same SHA-256;
- live identity: same SHA-256;
- `canonical_vs_receipt=MATCH`;
- `receipt_vs_live=MATCH`;
- `canonical_vs_live=MATCH`;
- live target mode/size: `0755` / `685`;
- live `bash -n`: PASS;
- receipt type: regular non-symlink;
- receipt mode/size: `0600` / `65`;
- receipt content: only deployed SHA-256 plus newline;
- consumed rollback artifact `rollback.pending.n7QtYM`: ABSENT.

External wallpaper dependency closure proof:
- path: `/home/asyraf/downloads/Telegram Desktop/Pure OLED Black.png`;
- type: regular non-symlink;
- SHA-256 remains `e5b74bb3a6778f3c54a4d5bb2b6304e9fddad426e0afd091c3c5cdce30fbbd04`;
- mode/size remain `0644` / `309146`;
- deployment did not mutate the wallpaper asset.

Historical reference closure proof:
- `~/projects/arch/dotfiles/openbox/autostart` remains SHA-256 `c512494725b84f70ed6b29e94c256ef1cc694432c2e451a7ffdd138bf68c4333`;
- historical mode/size remain `0755` / `166`;
- historical tracked behavior was not restored or modified.

Conclusion:
- Openbox autostart is now canonical, deployed, and independently proven;
- exact host-scoped desired behavior is preserved;
- wallpaper remains external personal-data state;
- no portability abstraction, cleanup, mode normalization, or historical behavior restoration occurred.

### Next dependency position

Remaining behavior-bearing Openbox sibling:
- `~/.config/openbox/rc.xml`.

Known persisted evidence:
- live `rc.xml` is a regular local-only file;
- live differs from historical dotfiles state;
- live keybindings delegate Brave, Chromium, Steam, Telegram, WhatsApp, and ChatGPT through `~/.local/bin/secure-launch`;
- `secure-launch` is a local-only executable;
- `secure-launch` authenticates through custom `browser-auth` PAM service with Howdy sufficient and system-auth fallback;
- therefore rc.xml cannot be promoted responsibly by treating it as an isolated XML file;
- next discovery must stay dependency-aware and bounded to the direct rc.xml → secure-launch/auth boundary needed for an ownership/promotion decision.

Do not reopen broad Discovery.
Do not mutate rc.xml, secure-launch, PAM, Howdy, or historical dotfiles during the next read-only boundary pass.

## NEXT STEP

Start a fresh session for the next Stage 5 slice: live `~/.config/openbox/rc.xml`.

First read canonical source-of-truth files.
Then run only bounded read-only discovery sufficient to:
- refresh exact live rc.xml identity/metadata;
- capture its direct active keybinding command surface;
- identify which bindings directly depend on local-only `secure-launch`;
- reuse already-persisted secure-launch/PAM/Howdy facts instead of re-probing them blindly;
- determine the minimum dependency boundary required before an rc.xml promotion-intent decision.

Do not mutate rc.xml, secure-launch, PAM/auth, Howdy, historical dotfiles, or unrelated Openbox state.

## PROOF EXPECTED

The next session should reach one of:
- sufficient evidence for an rc.xml promotion-intent gate while preserving the secure-launch/auth boundary as an explicit external/dependent component;
- or a precise GAP showing which secure-launch/auth fact must be proven first.

Do not descend further than the minimum fact that can change that decision.
