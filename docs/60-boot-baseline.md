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

**Secure Boot is currently disabled.** This is inherited from the fresh install;
no existing firmware trust keys were replaced. PCR policy signatures are not
Secure Boot signatures. The earlier desired Secure Boot design has not been
restored: the firmware is not in Setup Mode and this installation has no sbctl
signing keys. Do not claim the old signed Secure Boot chain is GREEN. Enabling
it later requires the firmware enrollment step and a corresponding PCR7 policy
update, with password recovery retained.

Both UKIs passed software content/signature checks, but the operator's next
boot still requested the SSD passphrase. Read-only native evidence confirmed
the owned direct UKI was both BootCurrent and first in firmware order. Actual
TPM tests on temporary LUKS images then proved RSA3072 fails with 0x000002c4,
RSA2048 with current PCR7+12 unseals, and forcing PCR12 to zero does not unseal.
Tampered signatures were rejected and password recovery remained valid.
The former RSA2048-only fixture did not validate the deployed RSA3072 signer.

The repair source has twelve ownership/recovery tests, including failure before
and after header mutation. The expanded native fixture now proves automatic
token selection with the former failed token retained, tamper rejection and
password recovery. The specifically approved repair is deployed: independent
native readback confirms ACTIVE/RSA2048, matching signer/token/enrollment and
deployment receipts, owner verification, and unchanged former slots/tokens.
The original runner exited with failure after enrollment; its exception was not
retained. These claims rely on independent final readback, not that exit status.
Do not retry signer rotation when final readback is already consistent.
The next real boot still requested the SSD passphrase. Direct native testing
then isolated the remaining failure: the owned RSA2048 token unseals, but
automatic selection stops on the retained RSA3072 token with 0x000002c4.
The earlier retained-token fixture covered a retryable policy failure rather
than this fatal key-import error. That fixture was insufficient for this case.

The expanded fixture now reproduces the fatal error on a temporary volume and
proves that preferring the new token's keyslot restores automatic selection.
This priority fix is also deployed and its automatic SSD unseal test passes;
old tokens and password slots remain unchanged. Sixteen ownership/rollback
tests pass. Actual no-passphrase boot remains pending; never force a reboot.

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
