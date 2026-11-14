# Arch Blueprint — Personal Arch v2

Canonical project doctrine, desired-state, evidence, and bounded deployment repository.

Ephemeral guest desktop: `bash scripts/setup-guest.sh apply`. Password memakai input private; lihat [arsitektur, tests, verify dan rollback](docs/29-ephemeral-guest.md). Aktivasi/proof host dibedakan dari status implementasi repository pada CURRENT_STATE.

## Start here

1. [PROJECT_DOCTRINE.md](PROJECT_DOCTRINE.md) — canonical goal, system philosophy, workflow, evidence authority, and collaboration rules.
2. [AGENTS.md](AGENTS.md) — mandatory execution workflow and anti-drift contract for AI agents and future sessions.
3. [CURRENT_STATE.md](CURRENT_STATE.md) — single current operational checkpoint: phase, active slice, facts, gaps, next step, and proof.
4. [docs/00-scope.md](docs/00-scope.md) — historical/previous scope material.
5. [docs/map.md](docs/map.md) — historical system map; references may be stale until Discovery revalidates them.
6. [adr/](adr/) — historical decisions; applicability must be revalidated against current live state and operator intent.

## Recover / bootstrap from zero

Use this path when the current Arch installation is gone, the disk has been replaced, or the laptop is temporarily running another OS such as Windows.

The recovery roots are intentionally independent of the old workstation:

- `Asyraf2003/arch-blueprint` owns canonical project intent (the repository remains private; publication is a separate decision);
- the independent Google Drive encrypted kit restores the old Vaultwarden data and account access as classified in [docs/19-private-recovery.md](docs/19-private-recovery.md);
- provider-managed/generated state is re-authenticated or regenerated according to its owning document.

A temporary Windows installation only needs the off-device Google login/2FA,
recovery passphrase and bundled restoration tool. Recover the old vault in an
isolated environment before using its private service credentials. GitHub access
is not a prerequisite for decrypting that kit. Never overwrite the live vault.

On the fresh Arch target:

1. establish native Arch network/package capability and complete the independent recovery chain above;
2. authenticate GitHub through HTTPS; the current legacy SSH passphrase is unrecovered and is not needed for this transport;
3. obtain the canonical repository:

   ```sh
   git clone https://github.com/Asyraf2003/arch-blueprint.git ~/projects/arch-blueprint
   cd ~/projects/arch-blueprint
   ```

   Another authenticated GitHub transport is acceptable when SSH is not yet available; the repository identity, not the transport mechanism, is canonical.

4. read, in order:

   ```text
   PROJECT_DOCTRINE.md
   → AGENTS.md
   → CURRENT_STATE.md
   → docs/21-clean-reconstruction-runbook.md
   ```

5. execute the clean-reconstruction runbook gate-by-gate and fail closed on contradictions.

Private-state rule:

- never copy SSH private keys, rclone secrets, OAuth/session state, Wi-Fi PSKs, biometric models, or arbitrary application secrets into this repository;
- root/user rclone configs and the preserved SSH identity retain their explicit private recovery owners; current Google-first restoration and the SSH blocker are documented in `docs/19-private-recovery.md`;
- provider sessions are re-authenticated and generated state is regenerated;
- project-specific `.env` files are **not** implicitly backed up by Personal Arch v2. Each project must have its own explicit recovery owner if its `.env` contains state that must survive a machine loss.

Do not depend on chat history or undocumented files from the previous installation to bootstrap this repository.

## Portable local development database

On a compatible personal Arch Linux PC, the MariaDB/PHP-FPM/Nginx/phpMyAdmin environment is **independent of the Zenbook hardware**. After cloning this repo with sudo and network access:

```bash
bash scripts/setup-local-dev-db.sh apply
bash scripts/setup-local-dev-db.sh verify
```

This explicitly opts in to an IPv4 localhost-only development profile with a blank MariaDB root password. It installs the required packages, manages PHP extensions, configures routing, preserves backups and stops on unknown existing web/database policies. For constraints and second-host proof requirements, see [docs/26-portable-local-dev-db.md](docs/26-portable-local-dev-db.md).

## Architecture at a glance

Personal Arch v2 has three conceptual foundations:

1. **Arch-native base** — Arch, pacman, systemd, and normal Linux ownership remain the real base. `pacman -Syu` must remain a normal lifecycle operation.
2. **Nix-inspired switch semantics** — borrow the ideas of stable/current/experiment/previous-GREEN, portability, promotion, and rollback. This does **not** imply installing Nix, writing flakes, or migrating to NixOS. Use the simplest Git/Linux primitive that fits the concrete boundary.
3. **Gentoo-inspired specialization** — when a concrete component deserves more performance or experimentation, allow a bounded optimized adapter using runtime flags, wrappers, patches, PKGBUILD/build options, or source-level tuning. Keep the stock/native path available as fallback whenever practical.

The switch between stock/stable/experimental/optimized implementations is **hexagonal in spirit**: stable intent stays at the center; replaceable implementations live at the edge.

Git is the backbone for canonical intent and history. Do not invent `v1/v2/final2` directories when Git history already solves version history.

Current project priority is simpler than the future experimentation model:

```text
map current Arch
→ canonicalize/repository owned intent
→ deploy safely
→ prove current machine GREEN
→ fresh Arch rebuild
→ prove GREEN again
→ only then expand optional experiment/specialization areas as needed
```

Nix/Gentoo names in this repository are design references, not planned runtime dependencies.

## Session start protocol

Any new Personal Arch v2 session should read, in order:

```text
PROJECT_DOCTRINE.md
→ AGENTS.md
→ CURRENT_STATE.md
→ current live evidence
```

Do not reconstruct project direction from chat memory alone.

## Current operational state

Mutable phase/task status is intentionally **not duplicated in this README**.

Read [CURRENT_STATE.md](CURRENT_STATE.md) for the single current operational checkpoint.
If README wording, old docs, historical dotfiles, or Git history disagree with `CURRENT_STATE.md`, classify the conflict and prefer current live evidence plus explicit operator decisions.

The current architecture direction is defined in `PROJECT_DOCTRINE.md`; do not infer it from stale phase text here.

Workstation commands, home ownership and capture/recovery limits: [maintenance and home](docs/75-maintenance-and-home.md).
