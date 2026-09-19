# Storage Baseline (mounts, filesystems, layout)

Evidence captured:
- core/storage/00-baseline/lsblk-f.txt
- core/storage/00-baseline/findmnt-root.txt
- core/storage/00-baseline/df-Th.txt

Those files are point-in-time evidence. Fresh reconstruction must derive identifiers from the target disk.

## Current boot/storage relationship

Current boot evidence establishes:
- the ESP is mounted at `/boot` and is vfat;
- root is reached through the LUKS mapping `/dev/mapper/cryptroot`;
- `/etc/kernel/cmdline` contains the current LUKS UUID mapping;
- the active boot architecture is direct UKI, not GRUB.

See `docs/60-boot-baseline.md` for boot ownership.

## Rules for migration / fresh disk

- DO NOT reuse UUID/PARTUUID/LUKS UUID values from the old disk.
- Discover the fresh target:
  - `lsblk -f`;
  - mount and filesystem evidence appropriate to the new layout.
- Generate target-specific mount configuration rather than copying stale identifiers.
- Derive the fresh LUKS UUID for `/etc/kernel/cmdline`.
- Verify mounts before reboot:
  - `findmnt -a`;
  - `mount -a` when appropriate and reviewed.
- For ESP (`/boot`):
  - ensure it is vfat and mounted correctly;
  - reconstruct the direct-UKI/Secure-Boot path described in `docs/60-boot-baseline.md`;
  - do not reinstall GRUB merely because historical GRUB evidence remains in the repository.

## What must remain consistent unless explicitly redesigned

- intended mountpoints, including `/` and `/boot`;
- encrypted-root intent;
- ESP role and direct-UKI boot ownership;
- accepted filesystem expectations documented for the current baseline.

## What must be regenerated or adapted

- UUID/PARTUUID/LUKS UUID values;
- physical device paths such as `/dev/nvme...`;
- firmware boot entries;
- generated UKIs and signed EFI artifacts;
- TPM2 enrollment / machine-bound measured-boot state.

Storage evidence is not permission to copy machine-specific identifiers into a fresh installation.
