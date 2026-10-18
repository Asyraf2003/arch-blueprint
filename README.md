# Arch Blueprint — Personal Arch v2

Canonical project doctrine, desired-state, evidence, and bounded deployment repository.

## Fresh installation: one entrypoint (experimental)

**Installer candidate; physical end-to-end proof is still pending.** Do not erase the
working laptop. Use a disposable target and independently verified recovery media.
Installation changes belong to draft [PR #92](https://github.com/Asyraf2003/arch-blueprint/pull/92).

Boot the official Arch ISO through Ventoy in UEFI mode, connect to the network, and
put firmware Secure Boot into **Setup Mode**. Then obtain the private checkout:

```bash
pacman -Sy --needed git github-cli
gh auth login --hostname github.com --git-protocol https --web
gh auth setup-git
gh repo clone Asyraf2003/arch-blueprint
cd arch-blueprint
git switch feat/one-command-clean-installer
bash install
```

`bash install` checks the environment, refreshes ISO package databases, resolves the
canonical native manifest, and asks for a disk with **no default**. USB, small, busy,
mapped, swap-bearing and already labeled Blueprint disks are refused. Destruction
requires the exact `ERASE <selected-device>` response, followed by another busy check.
Preflight requires readable volatile `dbDefault` and `KEKDefault` firmware databases
for the accepted Microsoft/OEM key-retention policy. Missing or malformed defaults
stop before disk erasure; the installer does not fall back to a reduced trust set.
The selected entire disk becomes GPT + 2 GiB ESP + LUKS2/ext4. Keep the LUKS
passphrase in the approved off-machine recovery store; the installer never logs it.

Root/operator/guest passwords and firmware trust enrollment use explicit native prompts.
UKIs and their signing lifecycle use mkinitcpio/sbctl. The installer unmounts the target,
closes LUKS and requests a reboot into firmware setup. Enable Secure Boot, boot the
installed system using the LUKS password, and log in as `asyraf`. The first login
continues automatically, including Wi-Fi, native/AUR packages, canonical desktop and
host adapters, Howdy enrollment, Codex, editor tools, database and private recovery.
TPM enrollment retains the existing LUKS passphrase. Provisioning requests a second
reboot so TPM unlock and the package update can be independently tested. After the
next normal authenticated TTY login as `asyraf`, the one-time handoff starts the
canonical Openbox session and opens its verification terminal automatically. The
canonical Bash profile is restored as X starts; subsequent logins retain canonical
behavior. Failed X startup preserves the retry marker and `bash install resume`
retries the handoff. This does not configure autologin.

The checkout is a self-contained committed snapshot: ignored files, Git credentials
and linked-worktree pointers are never copied from the ISO. Canonical `~/bin` scripts
are discovered dynamically; `ds` and `secure-launch` retain their `~/.local/bin` targets.
No feature payload is redesigned. Only promoted canonical content in the selected
revision is installed; a separate clean `main` worktree supports native maintenance.

Modes:

| Command | Contract |
| --- | --- |
| `bash install check` | Read-only ISO/recorded-target prerequisites; no package refresh or disk writes. |
| `bash install plan` | Read-only ISO package-resolution/layout assessment using existing databases. |
| `bash install resume` | ISO: adopt matching mounted target or explicitly select existing journal ESP; never partition/format. Installed target: retry provisioning, or report after provisioning. |
| `bash install verify` | Recheck runtime and write evidence-only text/JSON reports; no provisioning. |
| `bash install verify --accept` | Record separately confirmed boot/auth/guest/workstation behaviors, then recheck. |

ISO resume after pacstrap/chroot failure keeps the original installer revision and
validates ESP, LUKS and filesystem identities. After restarting the ISO, clone and
check out that same revision, then run `bash install resume`. An interruption during
formatting before `ROOT_READY` is ambiguous and **requires manual storage recovery**;
resume refuses to infer success or format again. ROOT_READY is recorded after the
filesystem UUID/type proof and before mounting, so a later mount failure is resumable.
Missing/foreign journals fail closed. On error or interruption, cleanup releases only
the temporary ESP, root mount and cryptroot opened by that invocation; existing or
replaced resources are preserved and reported for inspection.
After a package-process crash, ISO or postboot retry can clear an abandoned empty target pacman
lock after checking its ownership, path and process state. Active package transactions
or ambiguous locks are preserved and stop the retry.

Private recovery remains interactive only where an external input is necessary:

- `Asyraf2003/vault` uses its official bootstrap with USB age key, passphrase and
  Tailscale. `RESTORE_VAULT` explicitly confirms the old server is off. A partial
  restore with existing data is preserved; the upstream bootstrap has no general
  resume path, so its remaining recovery must be completed before continuing.
- Three Bitwarden Secure Notes restore the distinct SSH/user-rclone/root-rclone
  artifacts through a local file or hidden terminal input. Modes, ownership,
  canonical initial rclone hashes and SSH fingerprint are checked without logging values.
- Project names and private file sources are requested explicitly and retained in
  `~/.config/arch-blueprint/projects.list` and `private-recovery.tsv`. Each TSV row is
  `owner/repo<TAB>committed/source/path<TAB>projects/project/.env`. Source repos must
  be private; destinations must be untracked and ignored by their selected project.
  Explicit `NONE` is bound to the current lists; editing them invalidates old receipts.
- Canonical references to `github-audit`, `emoji-grid.rasi` and the wallpaper currently
  have no in-repo payload. Supply their explicit recovery file when prompted. Missing
  files remain pending; the installer does not invent feature implementations.

After the second reboot, log in as `asyraf`; Openbox and the verification terminal
open automatically once. For a later retry from an existing Openbox terminal, run
`bash install verify --accept` in `~/projects/arch/arch-blueprint`.

Test LUKS recovery and automatic unlock, Howdy/password fallback, guest Brave/Thunar
and private-file access, accepted shortcuts/hardware behavior, developer tools and
projects before answering the acceptance prompts. Guest is a separate non-admin
account, **not a proven security sandbox**.

Reports are `~/.local/state/arch-blueprint-install/installation-report.{txt,json}`,
mode `0600`, with revision/tree, boot ID and package-set hash plus BOOT, SECURITY,
ACCOUNTS, PACKAGES, OPENBOX, FEATURES, VAULT,
PROJECTS, PRIVATE_ENV and UPDATE_COMPATIBILITY. Every required check must pass for
`FINAL: READY` and `Welcome asyraf to Arch Linux`. Signing proof parses both exact UKI records from sbctl JSON; its exit code alone
is insufficient. Direct boot proof matches the generated ESP UUID. Unknown physical proof remains
`UNVERIFIED`/`PARTIAL`; actual check failures produce `FAILED`. Provisioning failures
also write the failed stage to these reports without dumping the command or inputs.
Starting verification replaces an older READY with PARTIAL before acceptance prompts
and provider checks,
so interruption cannot retain an old success as the latest assessment. Acceptance is bound
to the revision, boot, package set and security artifacts. Compatibility proof covers
that tested package transaction and behavioral smoke only; it cannot certify future
`pacman -Syu` updates or 100% identity. Native package hooks and existing reconcilers
retain ownership. The root source snapshot, canonical checkout and recovery evidence
remain available after provisioning.

Safe tests: `python3 -m unittest discover -s tests -p test_installer_contract.py -v`.
They use temporary files/Git repositories and mocked disk, chroot, package and reboot
providers. They are **not** evidence of actual disk installation or firmware behavior.
Codex uses the official user-owned npm distribution and device login documented by
[OpenAI](https://developers.openai.com/codex/cli) and its
[authentication guide](https://developers.openai.com/codex/auth).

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
