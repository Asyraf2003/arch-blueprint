# Arch Blueprint

**A Rust CLI and background services for Arch Linux on Wayland.**

I built Blueprint to run my ASUS Zenbook and keep its [configuration](desired/host/zenbook/) in Git. A single Rust binary starts my labwc session, selects Wi-Fi networks and routes audio. I use pacman for packages and systemd for services.

[Try the CLI](#try-the-cli-without-installing) · [Trace a Wi-Fi decision](#how-blueprint-chooses-wi-fi) · [Explore the code](#inside-the-workspace) · [Open goals](CURRENT_STATE.md)

## What it does

| On the laptop | Where to look |
| --- | --- |
| Choose a trusted Wi-Fi access point using signal strength, frequency band and repeated scans | [Wi-Fi selection](crates/adapters/src/native/wifi_smart.rs) |
| Identify speakers, headphones and microphones and route calls separately from media playback | [Audio routing](crates/domain/src/media.rs) |
| Start the Wayland session and read shortcuts from the labwc configuration | [Session code](crates/adapters/src/native/daemons.rs) · [Desktop configuration](desired/host/zenbook/wayland/labwc/) |
| Play video wallpapers with mpvpaper on Wayland | [Wallpaper controls](crates/adapters/src/native/display.rs) · [Session shutdown](desired/host/zenbook/wayland/labwc/shutdown) |
| Collect errors from Blueprint and the system journal in a daily log | [Logging](crates/adapters/src/native/logging.rs) |

## Try the CLI without installing

Use Linux with Git, the latest stable Rust toolchain, Cargo and a system linker. All [Cargo dependencies](Cargo.lock) are local workspace crates. Individual features use Linux tools and libraries such as NetworkManager and PipeWire. If `pkg-config` detects OpenCV 5, the [camera build](crates/adapters/build.rs) also requires `g++` and the OpenCV development libraries.

```sh
git clone https://github.com/Asyraf2003/arch-blueprint.git
cd arch-blueprint
cargo build --release --locked
./target/release/blueprint --help
./target/release/blueprint domains
./target/release/blueprint wifi --help
```

`domains` lists the commands available in each of 12 groups. The last command shows the Wi-Fi controls without changing your connection. Some command help is in Indonesian.

## How Blueprint chooses Wi-Fi

A stronger access point can appear for just one scan. Blueprint waits for confirmation before switching away from a healthy connection.

In the [regression test](crates/cli/tests/hexagonal_engine.rs), the laptop has a healthy 2.4 GHz connection and sees a stronger, trusted 5 GHz alternative. The first scan records the candidate. Reading that same scan again leaves the count at one. A second distinct scan confirms the candidate, and the selector picks it.

The [scoring function](crates/domain/src/network.rs) weighs signal strength and frequency. The [selector](crates/adapters/src/native/wifi_smart.rs) tracks confirmations. You can run the scenario with simulated scan results, even without a Wi-Fi adapter.

```sh
cargo test -p blueprint-cli --test hexagonal_engine wifi_smart_scoring_and_confirmation_scans_preserve_contract
```

## Inside the workspace

Follow `blueprint wifi status` through the five crates to see how the hexagonal architecture works.

| Crate | Responsibility |
| --- | --- |
| [cli](crates/cli/src/main.rs) | Accepts a subcommand or the name of a symlink pointing to the same binary. |
| [app](crates/app/src/network_service.rs) | Routes the request to the network service and formats the radio state and active connection. |
| [domain](crates/domain/src/network.rs) | Parses the arguments into a typed Wi-Fi action and defines network policy. |
| [ports](crates/ports/src/network.rs) | Defines the `NetworkPort` interface, including `wifi_status()`. |
| [adapters](crates/adapters/src/native/network.rs) | Calls NetworkManager through `nmcli` and returns the status to the service. |

Run the same lint and test checks as [Rust Engine CI](.github/workflows/rust.yml) with Clippy installed.

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Before adapting it to another machine

> [!IMPORTANT]
> The configuration targets one Zenbook. Review the hardware settings, paths and user services before applying anything. Test reconstruction in an isolated VM and supply your own credentials, keys and backups separately.

`blueprint install` copies the executable to `~/.local/bin/blueprint` and creates or replaces managed command links and can replace helper scripts in your home directory. Review the [installation targets](crates/cli/src/cutover.rs) first. After installation, `blueprint verify-cutover` checks the binary and links. A full rebuild also requires verifying the desktop, services and restored data on the target machine.

Use English for issue, pull request and commit titles. Keep account identifiers, private repository links, recovery records and machine-specific secrets out of public examples and logs.

[Workspace map](docs/BLUEPRINT.md) · [Maintenance rules](docs/MAINTENANCE.md) · [Design principles](PROJECT_DOCTRINE.md) · [AGPL-3.0 license](LICENSE)
