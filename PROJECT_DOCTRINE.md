# Arch Blueprint

Use this repository for Arch experiments, reconstruction knowledge and the
operator's delivery goals. Proven reusable implementation belongs in the clean
[Frankenstein engine](https://github.com/Asyraf2003/frankenstein); experiments here
must not become a permanently divergent production engine.

Keep the personal Arch system reconstructable from approved source and explicitly
owned private recovery inputs, using normal Linux tools for operation and recovery.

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
