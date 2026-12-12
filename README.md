# Arch Blueprint — Rust-native Linux System Management Engine

**Rust-first · Hexagonal · Lightweight · Declarative · Reconstructable · Recoverable**

Arch Blueprint is a single-binary, zero-external-dependency Rust control plane for Personal Arch v2. All CLI commands, hardware policy, resident daemons, maintenance, security orchestration, and cutover management live in the root Cargo workspace (`Cargo.toml` + `crates/`), while declarative Linux configs/assets remain under `desired/`.

## Build & Cutover

```sh
# Run full test suite and strict Clippy lints (offline, 0 external Cargo crates)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build and install multi-call binary and atomic symlinks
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
| `crates/adapters` | Native Linux adapters, resident daemons (`blueprint-media`, `blueprint-copilot`, `blueprint-lock`, `mypc-watch`, `oled-shift`, `wifi-smart`, `wifi-portal`, `auto-portal`, `taskfirst`), on-demand native PipeWire DSP workers & C++ ML kernel (`libbp_camera_ml.so`), Vaultwarden/Domain 4 encrypted backup tooling, RAII POSIX/X11/dlopen/termios FFI, bounded subprocess timeouts, and in-memory test adapters. |
| `crates/app` | `BlueprintEngine` hexagonal router (per-domain `native`/`experimental` switch, structured daily error logging to `~/.os-logs/YYYY-MM-DD.log`) and domain application services. |
| `crates/cli` | Multi-call `blueprint` binary (`argv[0]` symlink dispatch + atomic install/verify) and integration test suite. |

Shell initialization (`bash-init.bash`), native Arch packages/applications, and static reference manuals remain owned by their native Linux layers.

## Maintenance

Read [the workspace map](docs/BLUEPRINT.md) and [operating rules](docs/MAINTENANCE.md).
[Project doctrine](PROJECT_DOCTRINE.md) defines ownership and [agent instructions](AGENTS.md) govern changes.
Keep only open goals in [CURRENT_STATE.md](CURRENT_STATE.md).

For a fresh host, establish native Arch networking and package management, then restore account access using the independent encrypted recovery kit. Review the target hardware and host-specific configuration before installation. Restore private inputs separately and verify the session, services and data before relying on the new host.
