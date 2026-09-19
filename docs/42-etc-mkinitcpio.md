# /etc/mkinitcpio.conf and UKI Generation

Authority:
- current live evidence from the boot reconstruction audit;
- `core/etc-snapshots/00-baseline/mkinitcpio.conf` is historical point-in-time evidence and is not the current restore source.

## Current configuration

```text
MODULES=()
HOOKS=(base systemd autodetect microcode modconf kms keyboard sd-vconsole block sd-encrypt filesystems fsck)
```

Relevant behavior:
- `systemd`: systemd-based initramfs;
- `autodetect`: current-host module selection;
- `microcode`: early CPU microcode;
- `modconf`: include modprobe configuration;
- `kms`: early kernel mode setting;
- `keyboard` / `sd-vconsole`: early input/console support;
- `block`: storage stack;
- `sd-encrypt`: systemd-based encrypted-root handling;
- `filesystems`: filesystem support;
- `fsck`: filesystem check support.

The old snapshot/documentation that described an unencrypted root is superseded.

## Current presets

### linux

`/etc/mkinitcpio.d/linux.preset`:
- active preset: `default`;
- UKI output: `/boot/EFI/Linux/arch-linux.efi`.

### linux-lts

`/etc/mkinitcpio.d/linux-lts.preset`:
- active preset: `default`;
- UKI output: `/boot/EFI/Linux/arch-linux-lts.efi`.

mkinitcpio automatic preset discovery uses `/etc/mkinitcpio.d/*.preset`.

`/etc/mkinitcpio.d/linux-lts.preset.pre-uki-ab` does not match that discovery pattern, has no discovered references, and is classified as historical residue rather than an active reconstruction input.

## Kernel command line

Current boot intent is supplied through `/etc/kernel/cmdline`.

Its semantics are:
- map the current LUKS root device to `cryptroot`;
- boot from `/dev/mapper/cryptroot`;
- mount root read-write;
- request TPM2 auto-unlock for the current LUKS device.

The concrete LUKS UUID is machine/disk state. A fresh reconstruction must derive the new target UUID instead of copying the old UUID blindly.

## Signing after generation

sbctl is integrated with the native lifecycle:
- `/usr/lib/initcpio/post/sbctl` signs the generated UKI when present;
- kernel install/postinst integrations sign applicable kernel/UKI artifacts;
- `/usr/share/libalpm/hooks/zz-sbctl.hook` runs `sbctl sign-all -g` after relevant package transactions.

Therefore UKI generation and Secure Boot signing remain native mkinitcpio/sbctl responsibilities.

## Current absent overrides

Current evidence found:
- no files under `/etc/mkinitcpio.conf.d`;
- no `/etc/kernel/install.conf`;
- no `/etc/kernel/uki.conf`.

Do not invent additional configuration layers unless a future requirement makes them necessary.

## Reconstruction rule

For a fresh target:
1. establish the target storage/LUKS identity;
2. materialize the approved mkinitcpio hook intent;
3. derive the target-specific `/etc/kernel/cmdline`;
4. materialize the linux/linux-lts UKI preset intent;
5. generate UKIs using native mkinitcpio;
6. let native sbctl integration sign the resulting artifacts after Secure Boot keys are created/enrolled;
7. independently verify the resulting boot path.

Do not use the historical `core/etc-snapshots/00-baseline/mkinitcpio.conf` as a blind copy source.
