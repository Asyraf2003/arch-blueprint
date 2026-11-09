# Boot baseline — Arch Blueprint

The 10 November 2026 operator instruction authorizes restoring boot/TPM and
explicitly rejects i3lock. Earlier pre-reinstall boot proof is historical.

## Deployed native implementation

- UEFI primary entry: **Arch Blueprint**, directly loading
  `/EFI/Linux/arch-linux.efi` from the existing ESP at `/boot`.
- `linux` and `linux-lts` keep their native initramfs images and also produce UKIs.
  mkinitcpio and ukify own generation; no custom boot daemon or update hook.
- The encrypted root device/UUID and existing mapper name are discovered from
  the running root. Never copy an old machine's UUID or rename its active mapper.
- Kernel command line requests `tpm2-device=auto` for that LUKS root.
- TPM enrollment adds a slot and preserves the existing password recovery slot.
- The policy binds PCR7 to the enrolled firmware security state, PCR12 to zero
  (direct UKI with no external command line/credentials), and PCR11 to policies
  signed for the actual kernel/initramfs/embedded command line. Native ukify
  signs four boot phases with a private key on the encrypted root. Kernel
  updates can use the same policy key without enrolling a password every time.
- Firmware and fallback systemd-boot timeouts are zero. The fallback loader has
  Blueprint and LTS UKI entries; original kernel/initramfs entries remain intact.
  Holding Space while entering systemd-boot reveals its recovery menu. The
  firmware boot picker can still select the retained UEFI OS loader.

## Security state and proof limits

**Secure Boot is currently disabled.** This is inherited from the fresh install;
no existing firmware trust keys were replaced. PCR policy signatures are not
Secure Boot signatures. The earlier desired Secure Boot design has not been
restored: the firmware is not in Setup Mode and this installation has no sbctl
signing keys. Do not claim the old signed Secure Boot chain is GREEN. Enabling
it later requires the firmware enrollment step and a corresponding PCR7 policy
update, with password recovery retained.

Both UKIs pass actual kernel/initramfs content, encrypted-root dependencies,
PCR policy digest recomputation and RSA signature verification. The native TPM
fixture proves signed-policy enrollment/unseal, tampered-signature refusal and
retained password recovery on a temporary regular-file volume. Five recovery/
ownership regression tests pass. This is not a substitute for the next actual
boot: direct firmware selection and automatic root unlock remain pending until
that boot is observed. Do not force a reboot only to complete proof.

## Canonical inputs and recovery

`desired/host/zenbook/boot/` contains the native configuration templates and the
bounded maintenance reconciler. First reconstruction is explicit:

```sh
sudo python3 desired/host/zenbook/boot/reconcile.py stage
sudo env DISPLAY=:0 python3 desired/host/zenbook/boot/reconcile.py enroll
sudo python3 desired/host/zenbook/boot/reconcile.py activate
sudo python3 desired/host/zenbook/boot/reconcile.py verify
```

Enrollment uses a masked local dialog and an anonymous memory file, never a
chat message, command argument, repository file or plaintext key on the ESP.
The host reconciler reuses an existing owned boot deployment; it does not
silently enroll a fresh volume. Its `reconstruct` path verifies unchanged inputs
without rewriting UKIs and rebuilds changed canonical native inputs explicitly.

Generated/machine-private state stays outside Git:

- `/etc/kernel/pcr-private-key.pem` (root0600) and public policy key;
- UKIs, native initramfs images and firmware entry identifiers;
- `/var/lib/arch-blueprint/boot/current.json` and its private before snapshot;
- encrypted LUKS header backup (root0600), password and TPM token state.

The current before snapshot is `/var/lib/arch-blueprint/boot/before-1r0wrk3d`.
Boot rollback refuses changed inputs/firmware order, restores the previous native
files and firmware selection, and never overwrites a LUKS header or removes the
password slot:

```sh
sudo python3 desired/host/zenbook/boot/reconcile.py rollback
```

This is boot rollback. It retains the newly added TPM slot explicitly; removing
that owned token is a separate credential operation. A retained password slot
and off-machine recovery copy remain essential. Do not publish a header backup,
private signing key, password, or raw private recovery evidence.

The implementation follows native
[systemd-cryptenroll](https://www.freedesktop.org/software/systemd/man/latest/systemd-cryptenroll.html)
and [systemd-measure](https://www.freedesktop.org/software/systemd/man/latest/systemd-measure.html)
semantics; upstream documentation does not prove the machine actually booted.
