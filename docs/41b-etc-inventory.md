# /etc Inventory (Safe Baseline)

Sumber bukti:
- core/evidence/02-etc/etc.ls-la.txt
- core/evidence/02-etc/etc.focus.txt

## Scope

Dokumen ini memetakan area konfigurasi sistem di `/etc` untuk:
- restore/migrasi;
- audit perubahan;
- memahami ownership dan fungsi.

Inventory/evidence tidak otomatis menjadi desired state.

## Exclusions (Secrets / Sensitive)

Jangan capture/commit secret-bearing state seperti:
- `/etc/NetworkManager/system-connections`;
- `/etc/wireguard`;
- `/etc/ssh`;
- `/etc/ssl/private`;
- `/etc/pacman.d/gnupg`.

Konfigurasi yang mengandung credential/key hanya boleh direpresentasikan sebagai template tanpa secret atau dipulihkan dari recovery source yang memang disetujui.

## Struktur pembacaan /etc

- Network: `/etc/NetworkManager`, `/etc/resolv.conf` bila pinned.
- Boot/initramfs current model:
  - `/etc/mkinitcpio.conf`;
  - `/etc/mkinitcpio.d/*.preset`;
  - `/etc/kernel/cmdline`.
- `/etc/default/grub` is historical GRUB state, not a current boot reconstruction input.
- Package manager: `/etc/pacman.conf`, `/etc/pacman.d/mirrorlist`.
- Locale/input: `/etc/locale.conf`, `/etc/locale.gen`, `/etc/vconsole.conf`.
- Time sync: `/etc/systemd/timesyncd.conf` plus applicable drop-ins.
- Host identity: `/etc/hostname`, `/etc/hosts`.

## Restore notes

- Do not restore machine-specific identifiers blindly.
- For boot/storage, use `docs/42-etc-mkinitcpio.md`, `docs/60-boot-baseline.md`, and `docs/62-storage-baseline.md` rather than historical GRUB or old mkinitcpio snapshots.
- Restore files with security-sensitive modes using the correct owner/mode and native validation.

## Post-restore verification examples

- Filesystem/mount sanity: `findmnt -a`.
- Failed units: `systemctl --failed`.
- Sudo policy: `visudo -c`, `sudo -l`.
- Network: `nmcli general status` and inspect the intended resolver state.
- Boot: use the proof targets in `docs/60-boot-baseline.md`.

## DoD

- Evidence is retained without secret paths.
- Important areas have an explicit current restore owner.
- Historical evidence is not mistaken for canonical intent.
