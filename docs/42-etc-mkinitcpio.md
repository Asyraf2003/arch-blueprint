# /etc/mkinitcpio.conf and UKI Generation

Current deployment: 10 November 2026; actual reboot proof remains pending.
Native templates: `desired/host/zenbook/etc/{mkinitcpio.conf,mkinitcpio.d/,kernel/uki.conf}`. See docs/60 for TPM policy and
current Secure Boot limitations.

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
- native initramfs output: `/boot/initramfs-linux.img`;
- UKI output: `/boot/EFI/Linux/arch-linux.efi`.

### linux-lts

`/etc/mkinitcpio.d/linux-lts.preset`:
- active preset: `default`;
- native initramfs output: `/boot/initramfs-linux-lts.img`;
- UKI output: `/boot/EFI/Linux/arch-linux-lts.efi`.

mkinitcpio automatic preset discovery uses `/etc/mkinitcpio.d/*.preset`.

`/etc/mkinitcpio.d/linux-lts.preset.pre-uki-ab` does not match that discovery pattern, has no discovered references, and is classified as historical residue rather than an active reconstruction input.

## Kernel command line

Current boot intent is supplied through `/etc/kernel/cmdline`.

Its semantics are:
- discover the current LUKS root device and preserve its existing mapper name;
- boot from that existing `/dev/mapper/<name>`;
- mount root read-write;
- request TPM2 auto-unlock for the current LUKS device.

The concrete LUKS UUID is machine/disk state. A fresh reconstruction must derive the new target UUID instead of copying the old UUID blindly.

## PCR signing and Secure Boot

Native ukify reads `/etc/kernel/uki.conf` and signs PCR11 policies for the
actual UKI payload using `/etc/kernel/pcr-private-key.pem` (root0600). The public
key and policy signatures are embedded; the private key is never put on the ESP
or in the initramfs. `/etc/kernel/uki.conf` is now an intentional native override.

Secure Boot is currently disabled and the fresh installation has no sbctl keys.
The native sbctl hook is installed but cannot authenticate these UKIs for Secure
Boot yet. Do not confuse signed TPM PCR policies with a signed Secure Boot chain.
The earlier pre-reinstall signing proof is historical. See docs/60 for the
specific firmware boundary and recovery behavior.

## Reconstruction rule

For a fresh target:
1. establish the target storage/LUKS identity;
2. materialize the approved mkinitcpio hook intent;
3. derive the target-specific `/etc/kernel/cmdline`;
4. materialize the linux/linux-lts UKI preset intent;
5. generate UKIs using native mkinitcpio;
6. configure the signed PCR policy; restore Secure Boot signing only after its firmware key enrollment is actually completed;
7. independently verify the resulting boot path.

Do not use the historical `core/etc-snapshots/00-baseline/mkinitcpio.conf` as a blind copy source.
