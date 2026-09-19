# Arch Blueprint — Personal Arch v2

Canonical project doctrine, desired-state, evidence, and bounded deployment repository.

## Start here

1. [PROJECT_DOCTRINE.md](PROJECT_DOCTRINE.md) — canonical goal, system philosophy, workflow, evidence authority, and collaboration rules.
2. [AGENTS.md](AGENTS.md) — mandatory execution workflow and anti-drift contract for AI agents and future sessions.
3. [CURRENT_STATE.md](CURRENT_STATE.md) — single current operational checkpoint: phase, active slice, facts, gaps, next step, and proof.
4. [docs/00-scope.md](docs/00-scope.md) — historical/previous scope material.
5. [docs/map.md](docs/map.md) — historical system map; references may be stale until Discovery revalidates them.
6. [adr/](adr/) — historical decisions; applicability must be revalidated against current live state and operator intent.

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
