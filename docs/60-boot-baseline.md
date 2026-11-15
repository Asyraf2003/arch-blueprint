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
- The intended policy binds PCR7 and PCR12 to the observed, accepted boot,
  and PCR11 to policies
  signed for the actual kernel/initramfs/embedded command line. Native ukify
  signs four boot phases with a private key on the encrypted root. Kernel
  updates can use the same policy key without enrolling a password every time.
  Do not infer that direct firmware loading makes PCR12 zero.
- Firmware and fallback systemd-boot timeouts are zero. The fallback loader has
  Blueprint and LTS UKI entries; original kernel/initramfs entries remain intact.
  Holding Space while entering systemd-boot reveals its recovery menu. The
  firmware boot picker can still select the retained UEFI OS loader.

## Security state and proof limits

PCR policy signatures and Secure Boot signatures have separate owners. The
deployed physical host's signing/enrollment state and actual boot acceptance
belong in [CURRENT_STATE.md](../CURRENT_STATE.md). A successful signed VM boot
does not certify the physical firmware. Physical key creation, signing,
enrollment and reboot require the operator's specific approval and recovery plan;
retain existing firmware trust, password recovery and historical TPM tokens.

The retained incompatible RSA3072 token caused a fatal 0x000002c4 import
failure during automatic token selection. The accepted repair uses RSA2048,
current PCR7+12 and signed PCR11, with the owned LUKS keyslot preferred. Original
tokens and password recovery slots are retained. Native temporary-volume proof
covers the fatal retained-token case, tamper refusal and recovery preservation.

Actual boot acceptance and kernel-specific proof belong in
[CURRENT_STATE.md](../CURRENT_STATE.md). Do not repeat enrollment, signer repair
or slot-priority changes when the existing owner verification already passes.
A PCR policy signature alone never establishes Secure Boot acceptance.

## Canonical inputs and recovery

`desired/host/zenbook/boot/` contains the native configuration templates and the
bounded maintenance reconciler. Staging and enrollment are separate:

```sh
sudo python3 desired/host/zenbook/boot/reconcile.py stage
```

Enrollment now requires a signature for the current boot and policy key; it
refuses an untested future-PCR assumption. On first reconstruction, boot the
staged UKI using the retained recovery/firmware path before enrolling. Do not
treat the following as an unattended sequence from an unrelated boot:

```sh
sudo env DISPLAY=:0 python3 desired/host/zenbook/boot/reconcile.py enroll
sudo python3 desired/host/zenbook/boot/reconcile.py activate
sudo python3 desired/host/zenbook/boot/reconcile.py verify
```

Enrollment uses a masked local dialog and an anonymous memory file, never a
chat message, command argument, repository file or plaintext key on the ESP.
The host reconciler reuses an existing owned boot deployment; it does not
silently enroll a fresh volume. Its `reconstruct` path verifies unchanged inputs
without rewriting UKIs and rebuilds changed canonical native inputs explicitly.

## Native Secure Boot signing

`sbctl` owns the local Secure Boot keys and saved-file registry. Register the
intended UKIs and actual fallback EFI applications with native `sbctl sign --save`
after approved local key creation. Its installed mkinitcpio post hook signs each
rebuilt UKI; the package/kernel-install hooks retain their native lifecycle.
No custom signing daemon or parallel UKI generator is required. Verify both the
resulting signatures and actual trusted boot after rebuilding. See the
[Arch signing documentation](https://wiki.archlinux.org/title/Unified_kernel_image#Signing_the_UKIs_for_Secure_Boot).
Private signing keys and machine-specific firmware state stay outside Git.

For retained factory trust with legacy negative certificate serials, an installed
Go-based sbctl can omit those certificates from its default export. First compare
native output with the complete saved EFI signature lists. When that observed
compatibility issue applies, use the upstream Go setting
`GODEBUG=x509negativeserial=1` only for the explicit sbctl trust export/enrollment
command, and require equal certificate fingerprints before proceeding. Preserve
all original KEK/db certificates and exact dbx; keep the original PK backup for
the approved ownership transition. Do not set this globally. See the
[upstream compatibility setting](https://go.dev/doc/godebug).

## Explicit PCR rebind with the existing signer

After an approved firmware/security transition, boot the owned signed UKI using
the retained password recovery path, then explicitly bind the observed PCR7+12:

```sh
sudo python3 desired/host/zenbook/boot/reconcile.py rebind-policy
```

The owner verifies the deployment and current token first. A working current
policy returns without another password prompt or slot. Otherwise the existing
masked dialog/memory-file enrollment adds a token using the same PCR signer,
retains every old token/password slot, and applies/tests the new owned slot's
preference. Receipt-owned historical tokens are supported; unknown TPM ownership
blocks new enrollment before prompting. Native cryptenroll's unchanged-policy
no-op is accepted only if the current owned token actually unseals.

This action is explicit and never called by `reconstruct` or package updates.
It records the new token/history without carrying the old slot's preference
onto the new slot. Actual subsequent reboot/unlock remains a separate proof;
failure does not remove old tokens or restore a LUKS header automatically.

## Explicit repair of the incompatible deployed policy

`repair-policy` is a separate operator-approved action, never an update hook or
part of `reconstruct`. It accepts only the active owned RSA3072 deployment while
booted through its owned firmware entry, and refuses foreign TPM enrollments.
It backs up the existing keys, receipt, UKIs, initramfs images and LUKS header
under a new root-only `/var/lib/arch-blueprint/boot/policy-repair-*` directory.
The existing password slot and former TPM token remain unchanged.

After specific approval it generates an RSA2048 PCR policy signer, rebuilds the
two UKIs with native mkinitcpio/ukify, and adds a TPM token bound to current
PCR7+12 and signed PCR11. An explicit current-session signature lets native
cryptenroll test the new policy before writing its slot; future UKI signatures
are generated separately by ukify. The temporary-image fixture must pass first:

```sh
sudo python3 -B tests/native-boot-tpm.py --temporary-image-only
# Only after the specific policy-key repair approval and a passing fixture:
sudo env DISPLAY=:0 python3 desired/host/zenbook/boot/reconcile.py repair-policy
```

This replaces a policy signing key, not the SSD volume key or password. It does
not change partitions, boot order, Secure Boot, or clear the TPM. If preparation
fails and LUKS metadata is unchanged, backed-up files are restored. If metadata
has changed, all repair artifacts are retained and execution stops; no LUKS
header is restored automatically. The existing explicit boot rollback below
still selects the retained original boot path and preserves password recovery.

## Retained fatal token and slot priority

systemd/cryptsetup can stop token iteration on a fatal error instead of trying
the next token. A retained incompatible RSA3072 token therefore blocked this
machine's working RSA2048 token. This differs from a retryable PCR mismatch.

The explicit action below first verifies the existing owned deployment and
tests that its token can unseal. It backs up the header and receipt privately,
then changes only that owned keyslot's priority from normal to prefer. It
checks the complete metadata against that single allowed change and tests
automatic token selection without an explicit token ID. Failure restores only
the former priority, never a LUKS header. An ignored slot or a password slot is
refused. Repeating an already preferred setup only tests unseal.

```sh
sudo python3 desired/host/zenbook/boot/reconcile.py prefer-owned-token
sudo python3 desired/host/zenbook/boot/reconcile.py verify
```

The successful receipt records the preferred slot and private backup under
`/var/lib/arch-blueprint/boot/token-priority-*`; subsequent verification detects
preference drift. No token deletion, enrollment, signer rotation, UKI rebuild,
firmware change or partition operation is part of this action. Prefer is a
native LUKS2 keyslot setting; both the old token and password fallback remain.

See the installed-version [systemd selection logic](https://github.com/systemd/systemd/blob/v262.1/src/cryptsetup/cryptsetup.c)
and [cryptsetup priority iteration](https://gitlab.com/cryptsetup/cryptsetup/-/blob/v2.8.8/lib/luks2/luks2_token.c).

Generated/machine-private state stays outside Git:

- `/etc/kernel/pcr-private-key.pem` (root0600) and public policy key;
- UKIs, native initramfs images and firmware entry identifiers;
- `/var/lib/arch-blueprint/boot/current.json` and its private before snapshot;
- encrypted LUKS header backup (root0600), password and TPM token state.

The private current receipt selects its exact before snapshot.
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
