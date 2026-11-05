# Current state

The baseline is Arch Linux on ASUS UM3406GA, using the canonical desired/ tree.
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