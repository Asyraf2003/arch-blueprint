mod cutover;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;

use blueprint_adapters::native::ai::NativeAiSystem;
use blueprint_adapters::native::audio::NativeWirePlumberAudio;
use blueprint_adapters::native::display::NativeDisplayHardware;
use blueprint_adapters::native::logging::FileLogAdapter;
use blueprint_adapters::native::network::NativeNetworkManager;
use blueprint_adapters::native::labwc::LabwcXmlAdapter;
use blueprint_adapters::native::ops::NativeOpsSystem;
use blueprint_adapters::native::power::NativePowerHardware;
use blueprint_adapters::native::security::NativeSecuritySystem;
use blueprint_adapters::native::switch::FileSwitchConfigAdapter;
use blueprint_adapters::native::system::{OsCommandRunner, OsFileSystem};
use blueprint_app::{
    BlueprintEngine, NativeAiAdapter, NativeAudioAdapter, NativeDevAdapter, NativeDisplayAdapter,
    NativeGuestAdapter, NativeHelpmeAdapter, NativeMaintenanceAdapter, NativeNetworkAdapter,
    NativePhoneAdapter, NativePowerAdapter, NativeSecurityAdapter, NativeSyncAdapter,
};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult};

fn build_engine() -> BlueprintEngine {
    let fs = OsFileSystem;
    let runner = OsCommandRunner::default();

    let switches = Arc::new(FileSwitchConfigAdapter::new(fs));
    let logger = Arc::new(FileLogAdapter::default_user_path());
    let mut engine = BlueprintEngine::new(switches, logger);

    let repo_root = discover_repo_root();

    // Pure-Rust hexagonal adapters across all 12 machine boundaries (zero legacy scripts).
    engine.register(Arc::new(NativeHelpmeAdapter::new(Arc::new(
        LabwcXmlAdapter::new(fs),
    ))));
    engine.register(Arc::new(NativePowerAdapter::new(Arc::new(
        NativePowerHardware,
    ))));
    engine.register(Arc::new(NativeAudioAdapter::new(Arc::new(
        NativeWirePlumberAudio::new(runner),
    ))));
    engine.register(Arc::new(NativeDisplayAdapter::new(Arc::new(
        NativeDisplayHardware::new(runner, fs),
    ))));
    engine.register(Arc::new(NativeNetworkAdapter::new(Arc::new(
        NativeNetworkManager::new(runner, fs),
    ))));
    engine.register(Arc::new(NativeAiAdapter::new(Arc::new(
        NativeAiSystem::new(runner, fs),
    ))));
    engine.register(Arc::new(NativeSecurityAdapter::new(Arc::new(
        NativeSecuritySystem::new(runner, fs),
    ))));

    let ops = Arc::new(NativeOpsSystem::new(runner, fs, repo_root));
    engine.register(Arc::new(NativeDevAdapter::new(ops.clone())));
    engine.register(Arc::new(NativeSyncAdapter::new(ops.clone())));
    engine.register(Arc::new(NativeMaintenanceAdapter::new(ops.clone())));
    engine.register(Arc::new(NativePhoneAdapter::new(ops.clone())));
    engine.register(Arc::new(NativeGuestAdapter::new(ops)));

    engine
}

fn is_repo_root(path: &Path) -> bool {
    path.join("Cargo.toml").is_file() && path.join("crates/cli/Cargo.toml").is_file()
}

fn discover_repo_root() -> Option<PathBuf> {
    if let Ok(exe) = env::current_exe() {
        for ancestor in exe.ancestors().skip(1) {
            if is_repo_root(ancestor) {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        for ancestor in cwd.ancestors() {
            if is_repo_root(ancestor) {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    if let Some(home) = env::var_os("HOME") {
        let canonical = PathBuf::from(home).join("projects/arch-blueprint");
        if is_repo_root(&canonical) {
            return Some(canonical);
        }
    }
    None
}

fn usage() -> &'static str {
    "Arch Blueprint Rust Engine (Hexagonal Control Center)\n\n\
     USAGE:\n\
       blueprint status                          Show live status of all domains\n\
       blueprint domains                         List domains, active mode, and commands\n\
       blueprint session [status|backend|apply-configs|doctor]  Manage the Wayland desktop session\n\
       blueprint switch <domain> <mode>          Switch adapter (native|experimental)\n\
       blueprint logs [N|sync|--path|--help]     Show/sync daily Rust + Arch/C error logs (~/.os-logs)\n\
       blueprint banner [--plain|--color]        Show instant one-line terminal status banner\n\
       blueprint jadwal sholat [sync|kota]       Show today's Kemenag prayer schedule (30-day cache)\n\
       blueprint install                         Install Rust binary & update ~/bin symlinks\n\
       blueprint verify-cutover                  Verify all managed ~/bin symlinks point to Rust blueprint\n\
       blueprint helpme [shortcuts|commands]     Show active shortcuts and command guides\n\
       blueprint <command> [args...]             Dispatch command via hexagonal router\n"
}

fn launched_directly_from_maia() -> bool {
    extern "C" {
        fn isatty(fd: std::ffi::c_int) -> std::ffi::c_int;
        fn getppid() -> std::ffi::c_int;
    }
    if unsafe { isatty(1) } != 0 {
        return false;
    }
    let ppid = unsafe { getppid() };
    if ppid <= 1 {
        return false;
    }
    fs::read_to_string(format!("/proc/{ppid}/comm"))
        .map(|s| s.trim().eq_ignore_ascii_case("maia"))
        .unwrap_or(false)
}

fn run(engine: &BlueprintEngine, argv0: &str, args: Vec<String>) -> DomainResult<i32> {
    // A CLI launched directly from Maia needs a terminal to display its output.
    if args.is_empty() && launched_directly_from_maia() {
        let exe = env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".local/bin/blueprint"))
            .filter(|p| p.is_file())
            .or_else(|| env::current_exe().ok())
            .unwrap_or_else(|| PathBuf::from("blueprint"));
        let _ = Command::new("alacritty")
            .args(["-e", &exe.to_string_lossy(), "open-file", argv0])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return Ok(0);
    }

    let invoked_name = Path::new(argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("blueprint");

    if invoked_name == "start" {
        return blueprint_adapters::native::daemons::run_wayland_session_start();
    }

    if invoked_name == "jadwal" {
        print!(
            "{}",
            blueprint_adapters::native::sholat::run_jadwal_command(&args)?
        );
        return Ok(0);
    }

    // Multi-call symlink dispatch (e.g. symlink `helpme` -> `blueprint`,
    // `~/bin/.wifi-smart/helper` -> `wifi-smart`, `~/.local/libexec/arch-blueprint/oled-shift` -> `oled-shift`)
    let canonical_invoked = match invoked_name {
        "helper" => "wifi-smart",
        "portal" => "wifi-portal",
        "arch-blueprint-vaultwarden-backup" => "vaultwarden-backup",
        "arch-guest-session" => "guest-session",
        "arch-blueprint-taskfirst" => "taskfirst",
        other => other,
    };
    if canonical_invoked != "blueprint" && DomainId::parse(canonical_invoked).is_some() {
        let out = engine.dispatch(canonical_invoked, args)?;
        if !out.stdout.is_empty() {
            print!("{}", out.stdout);
        }
        if !out.stderr.is_empty() {
            eprint!("{}", out.stderr);
        }
        return Ok(out.exit_code);
    }

    let Some(first) = args.first().map(String::as_str) else {
        print!("{}", usage());
        return Ok(0);
    };

    match first {
        "-h" | "--help" | "help" => {
            print!("{}", usage());
            Ok(0)
        }
        "open-file" => blueprint_adapters::native::hp::run_open_file(&args[1..]),
        "banner" => {
            print!(
                "{}",
                blueprint_adapters::native::banner::run_terminal_banner(&args[1..])?
            );
            Ok(0)
        }
        "jadwal" => {
            print!(
                "{}",
                blueprint_adapters::native::sholat::run_jadwal_command(&args[1..])?
            );
            Ok(0)
        }
        "sholat" => {
            print!(
                "{}",
                blueprint_adapters::native::sholat::run_jadwal_command(&args)?
            );
            Ok(0)
        }
        "session" => {
            let repo_root = discover_repo_root();
            print!(
                "{}",
                blueprint_adapters::native::daemons::run_session_command(
                    &args[1..],
                    repo_root.as_deref()
                )?
            );
            Ok(0)
        }
        "domains" => {
            println!("{:<14} {:<12} {:<12} COMMANDS", "DOMAIN", "MODE", "NATIVE");
            for cap in engine.capabilities()? {
                println!(
                    "{:<14} {:<12} {:<12} {}",
                    cap.domain.as_str(),
                    cap.mode.as_str(),
                    if cap.native_ready { "ready" } else { "pending" },
                    cap.commands.join(", ")
                );
            }
            Ok(0)
        }
        "status" => {
            println!("{:<14} {:<12} {:<8} SUMMARY", "DOMAIN", "MODE", "HEALTH");
            for st in engine.status_all()? {
                println!(
                    "{:<14} {:<12} {:<8} {}",
                    st.domain.as_str(),
                    st.mode.as_str(),
                    if st.healthy { "OK" } else { "WARN" },
                    st.summary
                );
            }
            Ok(0)
        }
        "logs" => {
            match args.get(1).map(String::as_str) {
                Some("-h" | "--help" | "help") => {
                    print!("{}", blueprint_domain::logging::OS_LOGS_HELP);
                    return Ok(0);
                }
                Some("--path") => {
                    println!("{}", engine.log_location());
                    return Ok(0);
                }
                Some("sync") => {
                    let added = engine.sync_logs()?;
                    let home = env::var("HOME").unwrap_or_default();
                    let loc = blueprint_domain::maintenance::tilde_path(&engine.log_location(), &home);
                    println!("OS_LOGS_SYNC=PASS (new_arch_c={added})");
                    println!("LOG_TODAY : {loc}");
                    return Ok(0);
                }
                _ => {}
            }
            let max_lines = match args.get(1) {
                Some(raw) => raw.parse::<usize>().map_err(|_| {
                    DomainError::InvalidArgument(format!(
                        "logs: expected line count, `sync`, `--path`, or `--help`, got `{raw}`"
                    ))
                })?,
                None => 50,
            };
            let _ = engine.sync_logs();
            let lines = engine.read_logs(max_lines)?;
            let home = env::var("HOME").unwrap_or_default();
            let loc = blueprint_domain::maintenance::tilde_path(&engine.log_location(), &home);
            if lines.is_empty() {
                println!("(tidak ada error log hari ini)");
            } else {
                for line in lines {
                    println!("{line}");
                }
            }
            println!("LOG_TODAY : {loc}");
            Ok(0)
        }
        "install" | "cutover" => {
            print!("{}", cutover::install_cutover()?);
            Ok(0)
        }
        "verify-cutover" => {
            print!("{}", cutover::verify_cutover()?);
            Ok(0)
        }
        "switch" => {
            let domain_raw = args.get(1).ok_or_else(|| {
                DomainError::InvalidArgument("usage: blueprint switch <domain> <mode>".into())
            })?;
            let mode_raw = args.get(2).ok_or_else(|| {
                DomainError::InvalidArgument("usage: blueprint switch <domain> <mode>".into())
            })?;
            let domain = DomainId::parse(domain_raw).ok_or_else(|| {
                DomainError::InvalidArgument(format!("unknown domain `{domain_raw}`"))
            })?;
            let mode = AdapterMode::parse(mode_raw).ok_or_else(|| {
                DomainError::InvalidArgument(format!(
                    "unknown mode `{mode_raw}` (expected native or experimental)"
                ))
            })?;
            engine.switch_mode(domain, mode)?;
            println!("switched domain `{domain}` -> `{mode}`");
            Ok(0)
        }
        cmd => {
            let cmd = cmd.to_string();
            let rest = args.into_iter().skip(1).collect();
            let out = engine.dispatch(&cmd, rest)?;
            if !out.stdout.is_empty() {
                print!("{}", out.stdout);
            }
            if !out.stderr.is_empty() {
                eprint!("{}", out.stderr);
            }
            Ok(out.exit_code)
        }
    }
}

fn main() -> ExitCode {
    let mut raw_args = env::args();
    let argv0 = raw_args.next().unwrap_or_else(|| "blueprint".to_string());
    let args: Vec<String> = raw_args.collect();

    let engine = build_engine();
    match run(&engine, &argv0, args) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(err) => {
            let _ = engine.sync_logs();
            eprintln!("blueprint: {err}");
            ExitCode::from(1)
        }
    }
}
