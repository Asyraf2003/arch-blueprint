# Current state

## Current delivery goal

First complete and verify the [Frankenstein MVP](https://github.com/Asyraf2003/frankenstein):
one public clean engine, private state repositories owned by each user, Android/PC
enrollment and adaptive sync, encrypted backup/recovery, existing Vaultwarden
provisioning, installation, and selected stable engine update/rollback. Publish
focused tested PRs and retain authentic authorship. Asyraf owns the repository;
Liya is the active developer for subsequent implementation, corrections and
integration into that same engine. Preserve prior attribution; joint changes use
the contributors' verified Co-authored-by identities.

Google Drive authorization and basic two-way sync are part of the MVP, tracked in
[Frankenstein #32](https://github.com/Asyraf2003/frankenstein/issues/32). Initial setup
automatically creates `~/downloads`, `~/media` and `~/documents`, connected to the
matching directories in Drive `mypc`. Reuse existing remote data; a fresh empty PC
must not delete cloud files. Preserve unrelated folders. Detailed status/content
views and additional tuning follow later.

The phone owns account enrollment. Reuse its stored email and transfer authorized
credentials through encrypted device pairing; do not ask for duplicate Google or
GitHub login on the PC. Missing Google authorization may require owner consent,
login or 2FA on the phone. GitHub private state remains the primary provider.

After the MVP and Drive workflows pass their acceptance tests, the next goal is
to map Windows 11 features, including AI, Dolby and ASUS-specific behavior, gather
the necessary evidence, and implement as much supported functionality as possible
in the clean engine. Only after that work is tested should this PC transition
from Windows 11 to Arch. Do not begin the OS transition merely because the MVP
passes, and do not count Windows feature parity as already verified.

Windows 11 remains the primary OS and development/test host now. For this MVP,
install persistent Arch into a VM disk stored on the USB drive and run it from
Windows, preserving Ventoy and existing files. Do not require this PC to reboot
into Arch as the MVP gate. A USB-hosted VM is distinct from native USB boot;
hardware acceptance belongs to the later authorized transition.

The existing
production Vault is the only currently linked live service; preserve its data,
identity and working address. PR/main merges, stable releases and physical device
formatting still require the operator's specific authorization. Test evidence and
implementation progress live in their Issues/PRs, not a duplicate status framework.

## Existing reconstruction baseline

The historical baseline is Arch Linux on ASUS UM3406GA, using the canonical desired/ tree.
Reconstruct through [docs/21](docs/21-clean-reconstruction-runbook.md); feature
policy and recovery exceptions are in [docs/32](docs/32-zenbook-feature-checklist.md).

The current inspection environment is Windows after motherboard service.
Earlier Arch acceptance is historical: revalidate target-specific paths and
behavior before claiming this hardware is verified. Useful OEM evidence remains
in [pc](https://github.com/Asyraf2003/pc/tree/main/pc/zenbook-um3406ga) and its
open evidence PRs #2, #4, #6, #8, #10, #12, #14 and #16.

Pending implementation: [PR342](https://github.com/Asyraf2003/arch-blueprint/pull/342)
adds the native XRT NPU plugin. Package installation/model execution needs Arch.
Other feature branches remain separate review candidates; their existence does
not mean they are deployed or part of main.

On the next Arch reconstruction, verify boot/recovery and TPM credential
enrollment, hardware-specific audio/camera/I2C paths, then component behavior.
Physical audio/camera quality, sleep drain, radio/dock interoperability and NPU
workloads cannot be proven from Windows enumeration. Do not change firmware,
TPM keys, swap/resume or radio policy merely to match Windows.
