# Arch Blueprint

Source, configuration and recovery instructions for a reconstructable personal
Arch Linux workstation.

Start with [the reconstruction runbook](docs/21-clean-reconstruction-runbook.md).
It covers foundation, packages, session payloads, host components and verification.
[Private recovery](docs/19-private-recovery.md) defines the Bitwarden inputs;
secrets and generated state do not belong in this repository.

Clone using an authenticated transport:

```sh
git clone git@github.com:Asyraf2003/arch-blueprint.git ~/projects/arch/arch-blueprint
cd ~/projects/arch/arch-blueprint
```

[System constraints](PROJECT_DOCTRINE.md), [agent instructions](AGENTS.md) and
[current limitations](CURRENT_STATE.md) are short entry points. Component
instructions live beside their source or in the runbook's linked documents.

Portable development database:

```sh
bash scripts/setup-local-dev-db.sh apply
bash scripts/setup-local-dev-db.sh verify
```

This opts into the localhost-only profile, including its blank MariaDB root
password; read [its constraints and recovery](docs/26-portable-local-dev-db.md).

Ephemeral guest desktop: `bash scripts/setup-guest.sh apply`.
Read [guest isolation and recovery](docs/29-ephemeral-guest.md) first.