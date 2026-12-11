# /etc Snapshot Classification

Point-in-time snapshot:
- `core/etc-snapshots/00-baseline/`

## Authority

This directory is historical/reference evidence.

It is not a canonical desired-state tree and must not be restored blindly merely because a file exists there. Current operator-approved intent, current boundary documentation, and fresh target-specific discovery outrank stale snapshot content.

This matters especially for boot:
- snapshot `mkinitcpio.conf` predates the current `sd-encrypt` boot model;
- snapshot `default.grub` belongs to the historical GRUB architecture and is not a current boot reconstruction input.

See:
- `docs/42-etc-mkinitcpio.md`;
- `docs/60-boot-baseline.md`;
- `docs/62-storage-baseline.md`.

## Restore classification

### Machine-specific / derive fresh

Examples:
- `fstab` identifiers;
- boot/storage UUIDs;
- hostname or hosts customizations when the target identity changes.

Use the snapshot as comparison evidence, then derive the target-specific state.

### Operator configuration candidates

Examples include package-manager, locale, console, time-sync, host-identity, and other captured configuration.

Before reuse:
1. check the current dedicated boundary document;
2. confirm the snapshot still represents approved intent;
3. adapt host-specific fields where required;
4. validate using the native subsystem tool.

Retention in `core/etc-snapshots/` does not by itself promote a file to desired state.

## Boot-specific exclusions from blind restore

Do not treat these historical files as current restore inputs:
- `core/etc-snapshots/00-baseline/default.grub`;
- `core/etc-snapshots/00-baseline/mkinitcpio.conf` where it conflicts with the current documented UKI + `sd-encrypt` model.

Historical retention is allowed because it preserves provenance and decision context. Lifecycle ownership remains with the current native system and explicit reconstruction intent.

## Safety

- Never commit secret/token/password material merely to make a snapshot complete.
- Secrets belong in an approved recovery source such as Bitwarden or another explicitly chosen secure store.
- Validate permissions and subsystem syntax before any future live restore.
