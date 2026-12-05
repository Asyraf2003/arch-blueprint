# Arch Blueprint — Rust-native Linux System Management Engine

**Rust-first · Hexagonal · Lightweight · Declarative · Reconstructable · Recoverable**

Arch Blueprint is a single-binary, zero-external-dependency Rust control plane for Personal Arch v2. All CLI commands, hardware policy, resident daemons, maintenance, security orchestration, and cutover management live in the root Cargo workspace (`Cargo.toml` + `crates/`), while declarative Linux configs/assets remain under `desired/`.

## Build & Cutover

```sh
# Run full test suite and strict Clippy lints (offline, 0 external Cargo crates)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build and install multi-call binary (~3.2 MiB, 0 external crates) + atomic symlinks (64 links)
cargo build --release
./target/release/blueprint install
blueprint verify-cutover
```

## Workspace Architecture (`crates/`)

Hexagonal architecture enforced at the Cargo crate boundary (`0%` Python, `0` external Cargo dependencies):

| Crate | Role |
| --- | --- |
| `crates/domain` | Pure Rust domain types, state machines (`media` device/context/split-routing intelligence & PipeWire filter-chain builders, `TaskfirstFeedback`, OLED xrandr/baseline, Wi-Fi scoring, daily `~/.os-logs`), secret guards, and policy across all 12 machine boundaries (`helpme`, `power`, `audio`, `display`, `network`, `ai`, `security`, `dev`, `sync`, `maintenance`, `phone`, `guest`). |
| `crates/ports` | Dependency-inverted port traits (`PowerPort`, `AudioPort`, `DisplayPort`, `NetworkPort`, `AiPort`, `SecurityPort`, `DevPort`, `SyncPort`, `MaintenancePort`, `PhonePort`, `GuestPort`, `CommandRunner`, `FileSystem`, `LogPort`). |
| `crates/adapters` | Native Linux adapters, resident daemons (`blueprint-media`, `blueprint-copilot`, `blueprint-lock`, `mypc-watch`, `oled-shift`, `wifi-smart`, `wifi-portal`, `auto-portal`, `taskfirst`), on-demand native PipeWire DSP workers & C++ ML kernel (`libbp_camera_ml.so`), Vaultwarden/Domain 4 & ext4 recovery tooling, RAII POSIX/X11/dlopen/termios FFI, bounded subprocess timeouts, and in-memory test adapters. |
| `crates/app` | `BlueprintEngine` hexagonal router (per-domain `native`/`experimental` switch, structured daily error logging to `~/.os-logs/YYYY-MM-DD.log`) and domain application services. |
| `crates/cli` | Multi-call `blueprint` binary (`argv[0]` symlink dispatch + transactional cutover/rollback) and integration test suite. |

Shell initialization (`bash-init.bash`), native Arch packages/applications, and static reference manuals remain owned by their native Linux layers.

## Start here

1. [PROJECT_DOCTRINE.md](PROJECT_DOCTRINE.md) — canonical goal, system philosophy, workflow, evidence authority, and collaboration rules.
2. [AGENTS.md](AGENTS.md) — mandatory execution workflow and anti-drift contract for AI agents and future sessions.
3. [CURRENT_STATE.md](CURRENT_STATE.md) — single current operational checkpoint: phase, active slice, facts, gaps, next step, and proof.
4. [docs/21-clean-reconstruction-runbook.md](docs/21-clean-reconstruction-runbook.md) — clean reconstruction runbook.

## Recover / bootstrap from zero

Use this path when the current Arch installation is gone, the disk has been replaced, or the laptop is temporarily running another OS such as Windows.

The recovery roots are intentionally independent of the old workstation:

- `Asyraf2003/arch-blueprint` owns canonical project intent and the Rust engine;
- the independent Google Drive encrypted kit restores Vaultwarden data and account access as classified in [docs/19-private-recovery.md](docs/19-private-recovery.md);
- provider-managed/generated state is re-authenticated or regenerated according to its owning document.

On the fresh Arch target:

1. establish native Arch network/package capability (`rust`, `git`, `base-devel`) and complete the independent recovery chain above;
2. authenticate GitHub through HTTPS and clone:

   ```sh
   git clone https://github.com/Asyraf2003/arch-blueprint.git ~/projects/arch-blueprint
   cd ~/projects/arch-blueprint
   cargo build --release
   ./target/release/blueprint install
   ```

3. read in order: `PROJECT_DOCTRINE.md` → `AGENTS.md` → `CURRENT_STATE.md` → `docs/21-clean-reconstruction-runbook.md`;
4. execute the clean-reconstruction runbook gate-by-gate and fail closed on contradictions.

Private-state rule:

- never commit SSH private keys, rclone secrets, OAuth/session state, Wi-Fi PSKs, biometric models, or application secrets into this repository;
- root/user rclone configs and preserved SSH identities retain their explicit private recovery owners (`docs/19-private-recovery.md`);
- project-specific `.env` files are **not** implicitly backed up by Personal Arch v2.

## Current operational state

Mutable phase/task status is intentionally **not duplicated in this README**.
Read [CURRENT_STATE.md](CURRENT_STATE.md) for the single current operational checkpoint.
