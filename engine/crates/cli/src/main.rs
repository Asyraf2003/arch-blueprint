mod cutover;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use blueprint_adapters::legacy::LegacyScriptAdapter;
use blueprint_adapters::native::ai::NativeAiSystem;
use blueprint_adapters::native::audio::NativeWirePlumberAudio;
use blueprint_adapters::native::display::NativeDisplayHardware;
use blueprint_adapters::native::logging::FileLogAdapter;
use blueprint_adapters::native::network::NativeNetworkManager;
use blueprint_adapters::native::openbox::OpenboxXmlAdapter;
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
    let runner = OsCommandRunner;

    let switches = Arc::new(FileSwitchConfigAdapter::new(fs));
    let logger = Arc::new(FileLogAdapter::default_user_path());
    let mut engine = BlueprintEngine::new(switches, logger);

    let repo_root = discover_repo_root();
    let bin_dirs = discover_legacy_bin_dirs(repo_root.as_deref());

    // Keep legacy adapters registered on every slot for instant hexagonal rollback.
    for &domain in DomainId::ALL {
        engine.register(Arc::new(LegacyScriptAdapter::new(
            domain,
            runner,
            fs,
            bin_dirs.clone(),
        )));
    }

    // Native Rust adapters across all 12 machine boundaries (zero Python/Bash delegation).
    engine.register(Arc::new(NativeHelpmeAdapter::new(Arc::new(
        OpenboxXmlAdapter::new(fs),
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

fn discover_repo_root() -> Option<PathBuf> {
    if let Ok(exe) = env::current_exe() {
        for ancestor in exe.ancestors().skip(1) {
            if ancestor.join("desired/host/zenbook/bin").is_dir() {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        for ancestor in cwd.ancestors() {
            if ancestor.join("desired/host/zenbook/bin").is_dir() {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    if let Some(home) = env::var_os("HOME") {
        let canonical = PathBuf::from(home).join("projects/arch-blueprint");
        if canonical.join("desired/host/zenbook/bin").is_dir() {
            return Some(canonical);
        }
    }
    None
}

fn discover_legacy_bin_dirs(repo_root: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(custom) = env::var("ARCH_BLUEPRINT_LEGACY_BIN") {
        dirs.push(PathBuf::from(custom));
    }
    if let Some(root) = repo_root {
        let candidate = root.join("desired/host/zenbook/bin");
        if candidate.is_dir() && !dirs.contains(&candidate) {
            dirs.push(candidate);
        }
    }
    if let Some(home) = env::var_os("HOME") {
        let user_bin = PathBuf::from(home).join("bin");
        if user_bin.is_dir() && !dirs.contains(&user_bin) {
            dirs.push(user_bin);
        }
    }
    dirs
}

fn usage() -> &'static str {
    "Arch Blueprint Rust Engine (Hexagonal Control Center)\n\n\
     USAGE:\n\
       blueprint status                          Show live status of all domains\n\
       blueprint domains                         List domains, active mode, and commands\n\
       blueprint switch <domain> <mode>          Switch adapter (native|legacy|experimental)\n\
       blueprint logs [N|--path]                 Show recent engine error/diagnostic logs\n\
       blueprint install                         Install Rust binary & cut over ~/bin symlinks (with backup)\n\
       blueprint verify-cutover                  Verify all managed ~/bin symlinks point to Rust blueprint\n\
       blueprint rollback                        Restore original pre-Rust symlinks from backup\n\
       blueprint helpme [shortcuts|commands]     Show active shortcuts and command guides\n\
       blueprint <command> [args...]             Dispatch command via hexagonal router\n"
}

fn run(engine: &BlueprintEngine, argv0: &str, args: Vec<String>) -> DomainResult<i32> {
    let invoked_name = Path::new(argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("blueprint");

    // Multi-call symlink dispatch (e.g. symlink `helpme` -> `blueprint`)
    if invoked_name != "blueprint" && DomainId::parse(invoked_name).is_some() {
        let out = engine.dispatch(invoked_name, args)?;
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
            if args.get(1).map(String::as_str) == Some("--path") {
                println!("{}", engine.log_location());
                return Ok(0);
            }
            let max_lines = match args.get(1) {
                Some(raw) => raw.parse::<usize>().map_err(|_| {
                    DomainError::InvalidArgument(format!(
                        "logs: expected line count or `--path`, got `{raw}`"
                    ))
                })?,
                None => 40,
            };
            let lines = engine.read_logs(max_lines)?;
            if lines.is_empty() {
                println!("(no engine logs yet at {})", engine.log_location());
            } else {
                for line in lines {
                    println!("{line}");
                }
            }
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
        "rollback" => {
            print!("{}", cutover::rollback_cutover()?);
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
                    "unknown mode `{mode_raw}` (expected native, legacy, or experimental)"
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
            eprintln!("blueprint: {err}");
            ExitCode::from(1)
        }
    }
}
