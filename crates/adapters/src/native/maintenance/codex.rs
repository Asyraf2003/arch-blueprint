//! npm owns the CLI. Codex installs the selected CLI package into its own daemon store.
use super::{atomic_write, CommandRunner, DomainError, DomainResult, JsonVal, Path};
use crate::native::json::JsonParser;
use std::fs;
use std::path::PathBuf;

const PACKAGE: &str = "@openai/codex";

fn checked(runner: &impl CommandRunner, program: &str, args: &[&str]) -> DomainResult<String> {
    let result = runner.run(program, args)?;
    if !result.success() {
        return Err(DomainError::CommandFailed {
            program: format!("{program} {}", args.join(" ")),
            code: result.status_code,
            stderr: result.stderr,
        });
    }
    Ok(result.stdout.trim().to_owned())
}

fn invalid(reason: &str) -> DomainError {
    DomainError::Unsupported(format!("CODEX_UPDATE: {reason}"))
}

// Only stable npm releases are selected. Never turn unexpected registry text into a spec.
fn stable(version: &str) -> DomainResult<[u64; 3]> {
    let mut parts = version.split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        *number = parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| invalid("expected stable major.minor.patch"))?;
    }
    let [major, minor, patch] = numbers;
    if version != format!("{major}.{minor}.{patch}") {
        return Err(invalid("unexpected version format"));
    }
    Ok(numbers)
}

fn installed(runner: &impl CommandRunner) -> DomainResult<String> {
    let raw = checked(runner, "npm", &["ls", "-g", "--json", "--depth=0", PACKAGE])?;
    let json = JsonParser::parse(&raw).ok_or_else(|| invalid("invalid npm inventory"))?;
    let version = json
        .get("dependencies")
        .and_then(|v| v.get(PACKAGE))
        .and_then(|v| v.get("version"))
        .and_then(JsonVal::as_str)
        .ok_or_else(|| invalid("missing global @openai/codex"))?;
    stable(version)?;
    Ok(version.to_owned())
}

struct Daemon {
    running: bool,
    managed_matches: bool,
    server_matches: bool,
}

fn probe(runner: &impl CommandRunner, codex_bin: &str, version: &str) -> DomainResult<Daemon> {
    // The official version command probes the live app-server control socket.
    let raw = checked(runner, codex_bin, &["app-server", "daemon", "version"])?;
    let report = JsonParser::parse(&raw).ok_or_else(|| invalid("invalid daemon response"))?;
    let field = |name| report.get(name).and_then(JsonVal::as_str);
    if field("cliVersion") != Some(version) {
        return Err(invalid("CLI differs from global npm package"));
    }
    let running = match field("status") {
        Some("running") => true,
        Some("notRunning") => false,
        _ => return Err(invalid("unknown daemon state")),
    };
    Ok(Daemon {
        running,
        managed_matches: field("managedCodexVersion") == Some(version),
        server_matches: field("appServerVersion") == Some(version),
    })
}

fn is_blueprint_wrapper(path: &Path) -> bool {
    fs::read_link(path)
        .ok()
        .and_then(|target| target.file_name().map(|name| name == "blueprint"))
        .unwrap_or(false)
}

fn stale_npm_temp_entries(prefix: &Path) -> Vec<PathBuf> {
    let mut entries = Vec::new();
    for dir in [prefix.join("bin"), prefix.join("lib/node_modules/@openai")] {
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in read_dir.flatten() {
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(".codex-"))
            {
                entries.push(entry.path());
            }
        }
    }
    entries
}

fn cleanup_stale_npm_temp_entries(prefix: &Path) -> DomainResult<()> {
    for path in stale_npm_temp_entries(prefix) {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let res = if meta.file_type().is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        res.map_err(|e| DomainError::Io(format!("cleanup {}: {e}", path.display())))?;
    }
    Ok(())
}

fn install_global(
    runner: &impl CommandRunner,
    prefix: &Path,
    version: &str,
    force: bool,
) -> DomainResult<()> {
    cleanup_stale_npm_temp_entries(prefix)?;
    if force {
        // Clear partial/orphaned `_cacache/tmp` entries left behind by a killed npm process.
        let _ = runner.run("npm", &["cache", "verify"]);
    }
    let spec = format!("{PACKAGE}@{version}");
    let args: Vec<&str> = if force {
        vec![
            "install",
            "-g",
            "--force",
            "--fetch-timeout=600000",
            "--fetch-retries=5",
            &spec,
        ]
    } else {
        vec![
            "install",
            "-g",
            "--fetch-timeout=600000",
            "--fetch-retries=5",
            &spec,
        ]
    };
    // Run interactively without the 90s CommandRunner kill timer so slow downloads of
    // the native codex binary cannot be SIGKILLed mid-reify and corrupt global bin/codex.
    let code = runner.run_interactive("npm", &args)?;
    if code != 0 {
        return Err(DomainError::CommandFailed {
            program: format!("npm {}", args.join(" ")),
            code: Some(code),
            stderr: "npm global install failed".into(),
        });
    }
    if installed(runner)? != version {
        return Err(invalid("npm did not install the selected release"));
    }
    Ok(())
}

fn probe_or_start(
    runner: &impl CommandRunner,
    codex_bin: &str,
    version: &str,
    action: &mut &'static str,
) -> DomainResult<Daemon> {
    match probe(runner, codex_bin, version) {
        // A stopped pid backend can report a missing/refused socket instead of JSON.
        Err(DomainError::CommandFailed { stderr, .. })
            if stderr.contains("failed to connect to")
                && (stderr.contains("(os error 2)") || stderr.contains("(os error 111)")) =>
        {
            checked(runner, codex_bin, &["app-server", "daemon", "start"])?;
            *action = "STARTED";
            probe(runner, codex_bin, version)
        }
        result => result,
    }
}

pub(super) fn update(runner: &impl CommandRunner, out: &mut String) -> DomainResult<String> {
    let prefix_str = checked(runner, "npm", &["prefix", "-g"])?;
    let prefix = Path::new(&prefix_str);
    let expected_cli = prefix.join("bin/codex");
    let cli = checked(runner, "which", &["codex"])?;
    let uses_wrapper = is_blueprint_wrapper(Path::new(&cli));
    let codex_bin = if expected_cli == Path::new(&cli) {
        "codex".to_string()
    } else if uses_wrapper {
        expected_cli.to_string_lossy().into_owned()
    } else {
        return Err(invalid("active codex is outside the global npm prefix"));
    };
    let has_stale_temps = !stale_npm_temp_entries(prefix).is_empty();
    let missing_expected_cli = uses_wrapper && !expected_cli.is_file();
    let before = match installed(runner) {
        Ok(ver) => Some(ver),
        Err(_) if missing_expected_cli || has_stale_temps => None,
        Err(err) => return Err(err),
    };
    let latest = checked(runner, "npm", &["view", PACKAGE, "dist-tags.latest"])?;
    let latest_semver = stable(&latest)?;
    let needs_repair = before.is_none() || missing_expected_cli || has_stale_temps;
    let needs_upgrade = before
        .as_deref()
        .map(|ver| stable(ver).map(|cur| latest_semver > cur))
        .transpose()?
        .unwrap_or(true);
    let mut repaired = false;
    let version = if needs_repair || needs_upgrade {
        install_global(runner, prefix, &latest, needs_repair)?;
        if uses_wrapper && !expected_cli.is_file() {
            return Err(invalid("npm install did not create global bin/codex"));
        }
        repaired = needs_repair;
        latest.clone()
    } else {
        before.clone().unwrap()
    };

    let mut action = "UNCHANGED";
    let mut daemon = match probe_or_start(runner, &codex_bin, &version, &mut action) {
        Err(DomainError::CommandFailed { stderr, .. })
            if !repaired && stderr.contains("Missing optional dependency @openai/codex-") =>
        {
            install_global(runner, prefix, &version, true)?;
            if uses_wrapper && !expected_cli.is_file() {
                return Err(invalid("npm install did not create global bin/codex"));
            }
            repaired = true;
            probe_or_start(runner, &codex_bin, &version, &mut action)?
        }
        result => result?,
    };
    if !daemon.managed_matches || (daemon.running && !daemon.server_matches) {
        // --from-cli performs the replacement and handles a running server itself.
        // Never stop it preemptively or invoke the separate network updater.
        checked(
            runner,
            &codex_bin,
            &["app-server", "daemon", "update", "--from-cli", "--yes"],
        )?;
        daemon = probe(runner, &codex_bin, &version)?;
        action = "SYNCED";
    }
    if !daemon.running && daemon.managed_matches {
        checked(runner, &codex_bin, &["app-server", "daemon", "start"])?;
        daemon = probe(runner, &codex_bin, &version)?;
        action = "STARTED";
    }
    if !(daemon.running && daemon.managed_matches && daemon.server_matches) {
        return Err(invalid(
            "managed package or running server still differs from CLI",
        ));
    }
    let before_label = before.as_deref().unwrap_or("missing");
    let repair_note = if repaired { " (repaired)" } else { "" };
    out.push_str(&format!(
        "CODEX_CLI={before_label} -> {version}{repair_note}\nCODEX_DAEMON={action} ({version})\n"
    ));
    Ok(version)
}

pub(super) fn capture(
    runner: &impl CommandRunner,
    repo: &Path,
    verified: Option<&str>,
) -> DomainResult<usize> {
    let path = repo.join("desired/host/zenbook/packages/toolchains.json");
    let raw = fs::read_to_string(&path)
        .map_err(|e| DomainError::Io(format!("{}: {e}", path.display())))?;
    let Some(JsonVal::Obj(mut inventory)) = JsonParser::parse(&raw) else {
        return Err(invalid("invalid toolchains.json"));
    };
    let node = checked(runner, "node", &["--version"])?;
    if inventory.get("node").and_then(JsonVal::as_str) != Some(&node) {
        return Err(invalid(
            "active Node differs from toolchains.json, check nvm default",
        ));
    }
    let Some(JsonVal::Obj(packages)) = inventory.get_mut("npm_global") else {
        return Err(invalid("missing npm_global in toolchains.json"));
    };
    let version = match verified {
        Some(version) => version.to_owned(),
        None => installed(runner)?,
    };
    if packages.get(PACKAGE).and_then(JsonVal::as_str) == Some(&version) {
        return Ok(0);
    }
    packages.insert(PACKAGE.into(), JsonVal::Str(version));
    atomic_write(
        &path,
        &format!("{}\n", JsonVal::Obj(inventory).to_pretty_json()),
    )?;
    Ok(1)
}
