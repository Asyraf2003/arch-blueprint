# Arch Blueprint — Personal Arch v2

Canonical project doctrine, desired-state, evidence, and bounded deployment repository.

## Fresh installation: one entrypoint (experimental)

**Status:** Candidate only. CI currently checks Bash syntax and refusal on a non-Arch machine.
**No disposable-disk, real-UEFI, fresh-UM3406GA or complete desktop reconstruction proof yet.**
Do not erase your working laptop until independent backups and the recovery medium are verified.

Boot an official Arch Linux ISO via Ventoy in UEFI mode and connect to the internet.
The installer requires firmware Secure Boot **Setup Mode** and checks this before disk erasure.
Changing firmware trust keys carries real risk. Keep Microsoft/OEM certificates and recovery media.

```bash
pacman -Sy --needed git github-cli
gh auth login --hostname github.com --git-protocol https --web
gh auth setup-git
gh repo clone Asyraf2003/arch-blueprint
cd arch-blueprint
git switch feat/one-command-clean-installer
bash install check
bash install plan   # see the scheme; read-only
bash install
```

After a device-specific ERASE confirmation, the installer partitions the selected entire disk,
creates a 2 GiB ESP and LUKS2/ext4 root, installs native packages, creates root/asyraf/guest,
configures direct signed UKIs, then creates the first-login continuation.
The process will **destroy every existing partition** on the selected disk.
After successful target configuration, unmount /mnt and close cryptroot. Enable Secure Boot
in the Zenbook UEFI firmware after successful sbctl key enrollment, then boot the new Arch.
At the TTY log in as asyraf; the initial Bash profile runs postboot setup automatically.
The first-login flow prompts for Wi-Fi if no connection is active.
Failures remain resumable by running `bash install resume` in the checkout.

Postboot applies accepted Openbox payloads and host reconcilers, installs AUR/development
packages and Codex CLI, restores the private `Asyraf2003/vault` service after explicit
old-server-off/USB-recovery confirmation, and requests SSH/rclone recovery from Bitwarden. It does not guess private projects.
List desired projects in `~/.config/arch-blueprint/projects.list` (one owner/repo per line).
Private environment files must be explicitly mapped in
`~/.config/arch-blueprint/private-recovery.tsv` as three tab-separated values:
`owner/repo`, `path/in/private/repo`, and `projects/target/.env`.
Do not commit these private mappings or `.env` values to this Git repository.

After postboot finishes, reboot once more to validate TPM2 automatic root unlock,
then run `startx` and open a terminal inside Openbox:

```bash
cd ~/projects/arch/arch-blueprint
bash install verify
# After personally checking the accepted hardware and UX:
bash install verify --accept
```

The final acceptance step asks you to confirm that the second boot unlocked LUKS automatically.
Never discard the external LUKS recovery passphrase or the Vaultwarden recovery USB.

The final assessment is retained at `~/.local/state/arch-blueprint-install/installation-report.txt` (mode `0600`).

The final Welcome message appears only after implemented tests and operator acceptance.
Passing these checks is **not yet proof of 100% identity**; unmerged Codex features,
unspecified private repos, keyring/provider sessions, and missing behavioral tests remain gaps.
Guest has no sudo and has Brave/Thunar GUI launchers, but this is **not a security sandbox**.

Only temporary installer staging is deleted; the canonical checkout/scripts are retained for
maintenance. `pacman -Syu` keeps normal package ownership. The existing `update-pc` script
reconciles specific host capabilities but **does not yet guard every feature against upstream
breakage**. No unconditional update-immunity claim is warranted.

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

- GitHub repository `Asyraf2003/arch-blueprint` owns the canonical public/project reconstruction state;
- Bitwarden owns the exact private recovery artifacts classified in [docs/19-private-recovery.md](docs/19-private-recovery.md);
- provider-managed/generated state is re-authenticated or regenerated according to its owning document.

A temporary Windows installation does not need to reproduce the Arch environment. It only needs to preserve independent access to GitHub, Bitwarden, and any required account/2FA recovery paths.

On the fresh Arch target:

1. establish enough network/package capability to obtain Git and access GitHub;
2. if GitHub access requires the existing SSH identity, restore `~/.ssh/id_ed25519` from its Bitwarden Secure Note and set mode `0600`;
3. obtain the canonical repository:

   ```sh
   git clone git@github.com:Asyraf2003/arch-blueprint.git ~/projects/arch/arch-blueprint
   cd ~/projects/arch/arch-blueprint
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
- the exact root/user rclone configs and SSH private key are recovered from Bitwarden as documented in `docs/19-private-recovery.md`;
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
