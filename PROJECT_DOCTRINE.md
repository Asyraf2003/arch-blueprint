# Arch Blueprint

Build a personal Arch Linux system that can be reconstructed from this repository
and explicitly owned private recovery inputs, then operated and recovered using
normal Linux tools.

## Ownership

- Git owns approved desired state and implementation.
- pacman, systemd, kernel interfaces and applications retain native lifecycle
  ownership. Normal package upgrades must remain possible.
- Materialization is explicit and one-way: canonical files to the target.
  No continuous reconciliation or automatic live-to-Git sync.
- Bitwarden/private providers own secrets and recovery material as specified in
  [private recovery](docs/19-private-recovery.md). Generated state is regenerated.
- OEM Windows evidence belongs in the pc repository. It informs hardware-specific
  choices but does not prove Linux behavior or define desired Linux policy.

## Design constraints

Keep permanent machinery small. Prefer stock packages and configuration before
custom services or builds. Use Git revisions and bounded rollback for experiments;
keep the working path when possible. Nix/Gentoo are historical design references,
not runtime dependencies or permission to change the base distribution.

Operator decisions determine intent; current machine evidence determines actual
state; upstream documentation determines supported interfaces. Do not conflate
these. A reconstruction succeeds only after boot, recovery and required user
workflows are proven on the target, not merely because files were copied.

Start reconstruction with [the runbook](docs/21-clean-reconstruction-runbook.md).