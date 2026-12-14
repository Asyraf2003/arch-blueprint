use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use blueprint_domain::ai_profiles::{
    build_isolation_spec, codex_should_inject_projects_cd, parse_tool_invocation,
    profile_data_dir, AccountEntry, AiProfileRegistry, AppProfileState, LaunchIsolation,
    ManagedAiTool, ToolInvocation, WorkspaceEntry, ADD_ANOTHER_LABEL, AI_PROFILE_HELP,
    DEFAULT_WORKSPACE_NAME, PROFILE_APPLIED_ENV, SWITCH_USER_FLAG,
};
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::{
    active_graphical_session, atomic_write_private, ensure_private_dir, is_tty_stdin_stdout,
    read_minimal_line, run_minimal_picker, spawn_detached, spawn_scoped_detached_env,
    stable_blueprint_exe, FileLockGuard, PickerOutcome,
};

fn home_dir() -> DomainResult<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME environment variable unset".into()))
}

/// Resolves the real user config directory without being redirected by a profile's overridden
/// `XDG_CONFIG_HOME` (e.g. from an integrated terminal inside an isolated Antigravity window).
fn real_config_home(home: &Path) -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
        let p = PathBuf::from(xdg);
        if !p.to_string_lossy().contains("arch-blueprint/ai-profiles") {
            return p;
        }
    }
    home.join(".config")
}

fn real_data_home(home: &Path) -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_DATA_HOME") {
        let p = PathBuf::from(xdg);
        if !p.to_string_lossy().contains("arch-blueprint/ai-profiles") {
            return p;
        }
    }
    home.join(".local/share")
}

pub fn registry_path(home: &Path) -> PathBuf {
    real_config_home(home)
        .join("arch-blueprint")
        .join("ai-profiles.json")
}

fn registry_lock_path(home: &Path) -> PathBuf {
    real_config_home(home)
        .join("arch-blueprint")
        .join(".ai-profiles.lock")
}

pub fn parse_registry_json(raw: &str) -> DomainResult<AiProfileRegistry> {
    let val = JsonParser::parse(raw)
        .ok_or_else(|| DomainError::Unsupported("ai-profiles.json tidak valid".into()))?;
    let Some(root) = val.as_obj() else {
        return Err(DomainError::Unsupported(
            "ai-profiles.json harus berupa objek JSON".into(),
        ));
    };
    let version = root
        .get("version")
        .and_then(JsonVal::as_i64)
        .map(|n| n.max(1) as u32)
        .unwrap_or(1);

    let mut apps = BTreeMap::new();
    if let Some(apps_obj) = root.get("apps").and_then(JsonVal::as_obj) {
        for (app_key, app_val) in apps_obj {
            let Some(app_map) = app_val.as_obj() else {
                continue;
            };
            let active_account = app_map
                .get("active_account")
                .and_then(JsonVal::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty());
            let active_workspace = app_map
                .get("active_workspace")
                .and_then(JsonVal::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty());

            let mut accounts = Vec::new();
            if let Some(acc_arr) = app_map.get("accounts").and_then(JsonVal::as_arr) {
                for acc_val in acc_arr {
                    let Some(acc_map) = acc_val.as_obj() else {
                        continue;
                    };
                    let Some(id) = acc_map.get("id").and_then(JsonVal::as_str) else {
                        continue;
                    };
                    let name = acc_map
                        .get("name")
                        .and_then(JsonVal::as_str)
                        .unwrap_or(id)
                        .to_string();
                    let mut workspaces = Vec::new();
                    if let Some(ws_arr) = acc_map.get("workspaces").and_then(JsonVal::as_arr) {
                        for ws_val in ws_arr {
                            let Some(ws_map) = ws_val.as_obj() else {
                                continue;
                            };
                            let Some(ws_id) = ws_map.get("id").and_then(JsonVal::as_str) else {
                                continue;
                            };
                            let ws_name = ws_map
                                .get("name")
                                .and_then(JsonVal::as_str)
                                .unwrap_or(ws_id)
                                .to_string();
                            let native = ws_map
                                .get("native")
                                .and_then(JsonVal::as_bool)
                                .unwrap_or(false);
                            workspaces.push(WorkspaceEntry {
                                id: ws_id.to_string(),
                                name: ws_name,
                                native,
                            });
                        }
                    }
                    if workspaces.is_empty() {
                        workspaces.push(WorkspaceEntry {
                            id: DEFAULT_WORKSPACE_NAME.to_string(),
                            name: DEFAULT_WORKSPACE_NAME.to_string(),
                            native: false,
                        });
                    }
                    accounts.push(AccountEntry {
                        id: id.to_string(),
                        name,
                        workspaces,
                    });
                }
            }
            apps.insert(
                app_key.clone(),
                AppProfileState {
                    active_account,
                    active_workspace,
                    accounts,
                },
            );
        }
    }

    Ok(AiProfileRegistry { version, apps })
}

pub fn serialize_registry_json(reg: &AiProfileRegistry) -> String {
    let mut apps_map = BTreeMap::new();
    for (app_key, state) in &reg.apps {
        let mut app_obj = BTreeMap::new();
        app_obj.insert(
            "active_account".to_string(),
            match &state.active_account {
                Some(v) => JsonVal::Str(v.clone()),
                None => JsonVal::Null,
            },
        );
        app_obj.insert(
            "active_workspace".to_string(),
            match &state.active_workspace {
                Some(v) => JsonVal::Str(v.clone()),
                None => JsonVal::Null,
            },
        );
        let acc_vals: Vec<JsonVal> = state
            .accounts
            .iter()
            .map(|acc| {
                let mut acc_obj = BTreeMap::new();
                acc_obj.insert("id".to_string(), JsonVal::Str(acc.id.clone()));
                acc_obj.insert("name".to_string(), JsonVal::Str(acc.name.clone()));
                let ws_vals: Vec<JsonVal> = acc
                    .workspaces
                    .iter()
                    .map(|ws| {
                        let mut ws_obj = BTreeMap::new();
                        ws_obj.insert("id".to_string(), JsonVal::Str(ws.id.clone()));
                        ws_obj.insert("name".to_string(), JsonVal::Str(ws.name.clone()));
                        ws_obj.insert("native".to_string(), JsonVal::Bool(ws.native));
                        JsonVal::Obj(ws_obj)
                    })
                    .collect();
                acc_obj.insert("workspaces".to_string(), JsonVal::Arr(ws_vals));
                JsonVal::Obj(acc_obj)
            })
            .collect();
        app_obj.insert("accounts".to_string(), JsonVal::Arr(acc_vals));
        apps_map.insert(app_key.clone(), JsonVal::Obj(app_obj));
    }
    let mut root = BTreeMap::new();
    root.insert("version".to_string(), JsonVal::Num(reg.version as f64));
    root.insert("apps".to_string(), JsonVal::Obj(apps_map));
    format!("{}\n", JsonVal::Obj(root).to_pretty_json())
}

pub fn load_registry(home: &Path) -> DomainResult<AiProfileRegistry> {
    let path = registry_path(home);
    if !path.exists() {
        return Ok(AiProfileRegistry::default());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))?;
    if raw.trim().is_empty() {
        return Ok(AiProfileRegistry::default());
    }
    parse_registry_json(&raw)
}

pub fn mutate_registry<T, F>(home: &Path, f: F) -> DomainResult<T>
where
    F: FnOnce(&mut AiProfileRegistry) -> DomainResult<T>,
{
    let lock_path = registry_lock_path(home);
    if let Some(parent) = lock_path.parent() {
        ensure_private_dir(parent)?;
    }
    let _lock = FileLockGuard::acquire_blocking(&lock_path)?;
    let mut reg = load_registry(home)?;
    let result = f(&mut reg)?;
    let body = serialize_registry_json(&reg);
    atomic_write_private(&registry_path(home), body.as_bytes(), 0o600)?;
    Ok(result)
}

pub fn has_native_state(home: &Path, tool: ManagedAiTool) -> bool {
    let cfg = real_config_home(home);
    match tool {
        ManagedAiTool::Codex => home.join(".codex").exists(),
        ManagedAiTool::Claude => home.join(".claude").exists() || home.join(".claude.json").exists(),
        ManagedAiTool::Agy => home.join(".gemini/antigravity-cli").exists(),
        ManagedAiTool::Qwen => home.join(".qwen").exists() || home.join("projects/.tools/qwen").exists(),
        ManagedAiTool::Gpt => cfg.join("Codex").exists(),
        ManagedAiTool::ClaudeDesktop => cfg.join("Claude").exists(),
        ManagedAiTool::Antigravity => cfg.join("Antigravity").exists(),
        ManagedAiTool::Traycer => cfg.join("Traycer").exists(),
    }
}

fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

fn own_blueprint_canonicals(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for candidate in [
        env::current_exe().ok(),
        Some(home.join(".local/bin/blueprint")),
        Some(PathBuf::from("/usr/local/bin/blueprint")),
    ]
    .into_iter()
    .flatten()
    {
        if let Ok(canon) = fs::canonicalize(&candidate) {
            if !out.contains(&canon) {
                out.push(canon);
            }
        }
    }
    out
}

fn is_real_external_binary(path: &Path, own_bins: &[PathBuf]) -> bool {
    if !is_executable_file(path) {
        return false;
    }
    if let Ok(canon) = fs::canonicalize(path) {
        if own_bins.iter().any(|own| own == &canon) {
            return false;
        }
        if canon.file_name().and_then(|s| s.to_str()) == Some("blueprint") {
            return false;
        }
    }
    true
}

fn find_in_path_excluding_blueprint(program: &str, own_bins: &[PathBuf]) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(program);
        if is_real_external_binary(&candidate, own_bins) {
            return Some(candidate);
        }
    }
    None
}

fn find_newest_nvm_bin(home: &Path, bin_name: &str, own_bins: &[PathBuf]) -> Option<PathBuf> {
    let versions_dir = home.join("projects/development/nvm/versions/node");
    let entries = fs::read_dir(&versions_dir).ok()?;
    let mut candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path().join("bin").join(bin_name))
        .filter(|p| is_real_external_binary(p, own_bins))
        .collect();
    candidates.sort();
    candidates.pop()
}

fn find_newest_claude_version(home: &Path, own_bins: &[PathBuf]) -> Option<PathBuf> {
    let versions_dir = home.join(".local/share/claude/versions");
    let entries = fs::read_dir(&versions_dir).ok()?;
    let mut candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_real_external_binary(p, own_bins))
        .collect();
    candidates.sort();
    candidates.pop()
}

/// Resolves the actual upstream executable for a managed AI tool, always skipping `blueprint`
/// multi-call symlinks so wrappers never recurse.
pub fn resolve_real_tool_binary(tool: ManagedAiTool, home: &Path) -> Option<PathBuf> {
    let own_bins = own_blueprint_canonicals(home);
    match tool {
        ManagedAiTool::Codex => find_in_path_excluding_blueprint("codex", &own_bins)
            .or_else(|| find_newest_nvm_bin(home, "codex", &own_bins)),
        ManagedAiTool::Claude => {
            let local = home.join(".local/bin/claude");
            if is_real_external_binary(&local, &own_bins) {
                return Some(local);
            }
            find_in_path_excluding_blueprint("claude", &own_bins)
                .or_else(|| find_newest_claude_version(home, &own_bins))
        }
        ManagedAiTool::Agy => find_in_path_excluding_blueprint("agy", &own_bins).or_else(|| {
            let fallback = PathBuf::from("/usr/bin/agy");
            is_real_external_binary(&fallback, &own_bins).then_some(fallback)
        }),
        ManagedAiTool::Qwen => find_in_path_excluding_blueprint("qwen", &own_bins)
            .or_else(|| find_newest_nvm_bin(home, "qwen", &own_bins)),
        ManagedAiTool::Gpt => find_in_path_excluding_blueprint("chatgpt", &own_bins).or_else(|| {
            let fallback = PathBuf::from("/usr/bin/chatgpt");
            is_real_external_binary(&fallback, &own_bins).then_some(fallback)
        }),
        ManagedAiTool::ClaudeDesktop => find_in_path_excluding_blueprint("claude-desktop", &own_bins)
            .or_else(|| {
                let fallback = PathBuf::from("/usr/bin/claude-desktop");
                is_real_external_binary(&fallback, &own_bins).then_some(fallback)
            }),
        ManagedAiTool::Antigravity => {
            for candidate in [
                home.join(".local/opt/antigravity/Antigravity"),
                home.join("apps/Antigravity/Antigravity"),
            ] {
                if is_real_external_binary(&candidate, &own_bins) {
                    return Some(candidate);
                }
            }
            find_in_path_excluding_blueprint("Antigravity", &own_bins)
                .or_else(|| find_in_path_excluding_blueprint("antigravity", &own_bins))
                .or_else(|| {
                    [
                        PathBuf::from("/usr/bin/antigravity"),
                        PathBuf::from("/opt/Antigravity/antigravity"),
                    ]
                    .into_iter()
                    .find(|p| is_real_external_binary(p, &own_bins))
                })
        }
        ManagedAiTool::Traycer => {
            let appimage = home.join("projects/ai/traycer/Traycer.AppImage");
            if is_real_external_binary(&appimage, &own_bins) {
                return Some(appimage);
            }
            find_in_path_excluding_blueprint("Traycer.AppImage", &own_bins)
                .or_else(|| find_in_path_excluding_blueprint("traycer", &own_bins))
        }
    }
}

fn ensure_symlink_target(link_path: &Path, target: &Path) -> DomainResult<()> {
    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }
    if let Ok(existing) = fs::read_link(link_path) {
        if existing == target {
            return Ok(());
        }
    }
    let name = link_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("slot");
    let tmp = link_path.with_file_name(format!(".bp-slot-{name}-{}.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp);
    symlink(target, &tmp).map_err(|e| {
        DomainError::Io(format!(
            "symlink {} -> {}: {e}",
            tmp.display(),
            target.display()
        ))
    })?;
    fs::rename(&tmp, link_path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        DomainError::Io(format!(
            "rename {} -> {}: {e}",
            tmp.display(),
            link_path.display()
        ))
    })?;
    Ok(())
}

/// Materializes all required private profile directories and symlinks on disk before launch.
pub fn prepare_isolation_on_disk(
    home: &Path,
    profile_dir: &Path,
    spec: &LaunchIsolation,
) -> DomainResult<()> {
    for dir in &spec.required_dirs {
        ensure_private_dir(dir)?;
    }
    if let Some(rel) = &spec.agy_symlink_rel {
        let gemini_root = home.join(".gemini");
        fs::create_dir_all(&gemini_root)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", gemini_root.display())))?;
        let link_path = gemini_root.join(rel);
        ensure_symlink_target(&link_path, profile_dir)?;
    }
    if let Some(xdg_cfg) = &spec.antigravity_xdg_config {
        let real_cfg = real_config_home(home);
        for theme_dir in ["gtk-3.0", "gtk-4.0", "fontconfig"] {
            let src = real_cfg.join(theme_dir);
            let dst = xdg_cfg.join(theme_dir);
            if src.exists() && !dst.exists() {
                let _ = symlink(&src, &dst);
            }
        }
    }
    Ok(())
}

/// Computes `(prepend_args, extra_env)` for the currently active profile of `tool` (if any).
pub fn resolve_active_isolation(
    home: &Path,
    tool: ManagedAiTool,
    forwarded_args: &[String],
) -> DomainResult<Option<LaunchIsolation>> {
    let reg = load_registry(home)?;
    let Some((acc, ws)) = reg.active_profile(tool) else {
        return Ok(None);
    };
    let data_home = real_data_home(home);
    let profile_dir = profile_data_dir(&data_home, tool, &acc.id, &ws.id);
    let spec = build_isolation_spec(tool, &profile_dir, ws.native, &acc.id, &ws.id, forwarded_args);
    prepare_isolation_on_disk(home, &profile_dir, &spec)?;
    Ok(Some(spec))
}

/// Applies the active AI desktop profile (if configured and not already applied) to a desktop
/// command invoked via `ai-launcher`, `secure-launch`, or `app-lifecycle`.
pub fn apply_active_desktop_profile(
    tool: ManagedAiTool,
    base_cmd: &[String],
) -> DomainResult<(Vec<String>, Vec<(String, String)>)> {
    if base_cmd.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    if env::var(PROFILE_APPLIED_ENV).ok().as_deref() == Some(tool.id()) {
        return Ok((base_cmd.to_vec(), Vec::new()));
    }
    let home = home_dir()?;
    let tail = &base_cmd[1..];
    let Some(spec) = resolve_active_isolation(&home, tool, tail)? else {
        return Ok((base_cmd.to_vec(), Vec::new()));
    };
    let mut cmd = Vec::with_capacity(base_cmd.len() + spec.prepend_args.len());
    cmd.push(base_cmd[0].clone());
    cmd.extend(spec.prepend_args);
    cmd.extend_from_slice(tail);
    let mut env_pairs = spec.env;
    // Tag with exact tool id so child terminals inside the app never block switching other tools.
    if let Some(slot) = env_pairs.iter_mut().find(|(k, _)| k == PROFILE_APPLIED_ENV) {
        slot.1 = tool.id().to_string();
    }
    Ok((cmd, env_pairs))
}

fn select_profile_interactive(
    home: &Path,
    tool: ManagedAiTool,
) -> DomainResult<Option<(String, String)>> {
    let native_exists = has_native_state(home, tool);

    loop {
        let mut reg = load_registry(home)?;
        reg.ensure_native_default(tool, native_exists);
        let state = reg.app_state(tool).cloned().unwrap_or_default();

        let mut account_labels: Vec<String> =
            state.accounts.iter().map(|a| a.name.clone()).collect();
        account_labels.push(ADD_ANOTHER_LABEL.to_string());

        let default_acc_idx = state
            .active_account
            .as_deref()
            .and_then(|aid| state.accounts.iter().position(|a| a.id == aid))
            .unwrap_or(0);

        let chosen_account_id =
            match run_minimal_picker(None, &account_labels, default_acc_idx, false)? {
                PickerOutcome::Cancelled | PickerOutcome::Back => return Ok(None),
                PickerOutcome::Selected(idx) if idx == state.accounts.len() => {
                    let Some(raw) = read_minimal_line("account: ")? else {
                        continue;
                    };
                    if raw.trim().is_empty() {
                        continue;
                    }
                    match mutate_registry(home, |r| {
                        r.ensure_native_default(tool, native_exists);
                        r.add_account(tool, &raw)
                    }) {
                        Ok(id) => id,
                        Err(_) => continue,
                    }
                }
                PickerOutcome::Selected(idx) => state.accounts[idx].id.clone(),
            };

        loop {
            let mut reg = load_registry(home)?;
            reg.ensure_native_default(tool, native_exists);
            let state = reg.app_state(tool).cloned().unwrap_or_default();
            let Some(acc) = state.accounts.iter().find(|a| a.id == chosen_account_id) else {
                break;
            };

            let mut ws_labels: Vec<String> = acc.workspaces.iter().map(|w| w.name.clone()).collect();
            ws_labels.push(ADD_ANOTHER_LABEL.to_string());

            let default_ws_idx = if state.active_account.as_deref() == Some(acc.id.as_str()) {
                state
                    .active_workspace
                    .as_deref()
                    .and_then(|wid| acc.workspaces.iter().position(|w| w.id == wid))
                    .unwrap_or(0)
            } else {
                0
            };

            match run_minimal_picker(Some(&acc.name), &ws_labels, default_ws_idx, true)? {
                PickerOutcome::Cancelled => return Ok(None),
                PickerOutcome::Back => break,
                PickerOutcome::Selected(idx) if idx == acc.workspaces.len() => {
                    let Some(raw) = read_minimal_line("workspace: ")? else {
                        continue;
                    };
                    if raw.trim().is_empty() {
                        continue;
                    }
                    match mutate_registry(home, |r| {
                        r.ensure_native_default(tool, native_exists);
                        let (aid, wid) = r.add_workspace(tool, &chosen_account_id, &raw)?;
                        r.set_active(tool, &aid, &wid)
                    }) {
                        Ok(pair) => return Ok(Some(pair)),
                        Err(_) => continue,
                    }
                }
                PickerOutcome::Selected(idx) => {
                    let ws_id = acc.workspaces[idx].id.clone();
                    let pair = mutate_registry(home, |r| {
                        r.ensure_native_default(tool, native_exists);
                        r.set_active(tool, &chosen_account_id, &ws_id)
                    })?;
                    return Ok(Some(pair));
                }
            }
        }
    }
}

fn spawn_terminal_popup_for_desktop_switch(
    command: &str,
    forwarded_args: &[String],
) -> DomainResult<i32> {
    let exe = stable_blueprint_exe().to_string_lossy().into_owned();
    let mut alacritty_args: Vec<String> = vec![
        "--class".into(),
        "blueprint-ai-launcher".into(),
        "--title".into(),
        "blueprint-ai-launcher".into(),
        "-o".into(),
        "window.dimensions.columns=42".into(),
        "-o".into(),
        "window.dimensions.lines=14".into(),
        "-o".into(),
        "window.padding.x=10".into(),
        "-o".into(),
        "window.padding.y=8".into(),
        "-e".into(),
        exe,
        command.to_string(),
        SWITCH_USER_FLAG.to_string(),
    ];
    alacritty_args.extend(forwarded_args.iter().cloned());
    let arg_refs: Vec<&str> = alacritty_args.iter().map(String::as_str).collect();
    spawn_detached("alacritty", &arg_refs, &[])?;
    Ok(0)
}

/// Main entrypoint for `codex`, `claude`, `agy`, `qwen`, `gpt`/`chatgpt`, `claude-desktop`,
/// `antigravity`, and `traycer`.
pub fn run_ai_tool_command(command: &str, args: &[String]) -> DomainResult<i32> {
    let tool = ManagedAiTool::parse_command(command)
        .ok_or_else(|| DomainError::NotFound(format!("aplikasi AI tidak dikenal: `{command}`")))?;
    let home = home_dir()?;

    let forwarded_args = match parse_tool_invocation(args) {
        ToolInvocation::SelectThenLaunch { forwarded_args } => {
            if !is_tty_stdin_stdout() {
                if tool.is_desktop() && active_graphical_session().is_some() {
                    return spawn_terminal_popup_for_desktop_switch(command, &forwarded_args);
                }
                return Err(DomainError::Unsupported(
                    "Menu -user memerlukan terminal interaktif (TTY).".into(),
                ));
            }
            if select_profile_interactive(&home, tool)?.is_none() {
                return Ok(0);
            }
            forwarded_args
        }
        ToolInvocation::LaunchActive { forwarded_args } => forwarded_args,
    };

    let binary = resolve_real_tool_binary(tool, &home).ok_or_else(|| {
        DomainError::NotFound(format!(
            "{} belum terpasang pada sistem ini.",
            tool.id()
        ))
    })?;

    let mut final_args: Vec<String> = Vec::new();
    let mut extra_env: Vec<(String, String)> = Vec::new();

    if let Some(spec) = resolve_active_isolation(&home, tool, &forwarded_args)? {
        final_args.extend(spec.prepend_args);
        for (k, v) in spec.env {
            if k == PROFILE_APPLIED_ENV {
                extra_env.push((k, tool.id().to_string()));
            } else {
                extra_env.push((k, v));
            }
        }
    }

    // Preserve home-launched Codex working root rule (`~/projects`) from `bash-init.bash`.
    if tool == ManagedAiTool::Codex {
        if let Ok(cwd) = env::current_dir() {
            let projects_dir = home.join("projects");
            if projects_dir.is_dir()
                && codex_should_inject_projects_cd(&cwd, &home, &forwarded_args)
            {
                final_args.push("--sandbox".to_string());
                final_args.push("workspace-write".to_string());
                final_args.push("--cd".to_string());
                final_args.push(projects_dir.to_string_lossy().into_owned());
            }
        }
    }

    final_args.extend(forwarded_args);

    if tool.is_desktop() {
        let scope = tool.lifecycle_scope().unwrap_or(tool.id());
        let mut full_cmd = Vec::with_capacity(final_args.len() + 1);
        full_cmd.push(binary.to_string_lossy().into_owned());
        full_cmd.extend(final_args);
        let env_refs: Vec<(&str, &str)> = extra_env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        spawn_scoped_detached_env(scope, &full_cmd, &env_refs)?;
        return Ok(0);
    }

    // Replace process directly (`execve`) for CLI tools so TTY, signals, and exit codes are native.
    let mut cmd = Command::new(&binary);
    cmd.args(&final_args);
    for (k, v) in &extra_env {
        cmd.env(k, v);
    }
    let err = cmd.exec();
    Err(DomainError::Io(format!(
        "gagal menjalankan {}: {err}",
        binary.display()
    )))
}

fn format_status(home: &Path, reg: &AiProfileRegistry) -> String {
    let mut out = String::new();
    for tool in ManagedAiTool::ALL {
        let installed = resolve_real_tool_binary(tool, home).is_some();
        let active = reg
            .active_profile(tool)
            .map(|(a, w)| format!("{} / {}", a.name, w.name))
            .unwrap_or_else(|| "default (native)".to_string());
        let count = reg.profile_count(tool);
        let state = if installed { "READY" } else { "MISSING" };
        out.push_str(&format!(
            "{:<15} {:<8} {:<28} profiles={count}\n",
            tool.id(),
            state,
            active
        ));
    }
    out
}

fn format_list(reg: &AiProfileRegistry, filter: Option<ManagedAiTool>) -> String {
    let tools: Vec<ManagedAiTool> = match filter {
        Some(t) => vec![t],
        None => ManagedAiTool::ALL.to_vec(),
    };
    let mut out = String::new();
    for tool in tools {
        let Some(state) = reg.app_state(tool) else {
            if filter.is_some() {
                out.push_str(&format!("{}: (belum ada profil terdaftar)\n", tool.id()));
            }
            continue;
        };
        if state.accounts.is_empty() {
            if filter.is_some() {
                out.push_str(&format!("{}: (belum ada profil terdaftar)\n", tool.id()));
            }
            continue;
        }
        out.push_str(&format!(
            "{} (profiles={}):\n",
            tool.id(),
            reg.profile_count(tool)
        ));
        for acc in &state.accounts {
            out.push_str(&format!("  {} [{}]\n", acc.name, acc.id));
            for ws in &acc.workspaces {
                let active_mark = if state.active_account.as_deref() == Some(acc.id.as_str())
                    && state.active_workspace.as_deref() == Some(ws.id.as_str())
                {
                    " *"
                } else {
                    ""
                };
                let native_mark = if ws.native { " (native)" } else { "" };
                out.push_str(&format!(
                    "    - {} [{}]{native_mark}{active_mark}\n",
                    ws.name, ws.id
                ));
            }
        }
    }
    if out.is_empty() {
        out.push_str("(belum ada profil terdaftar; jalankan `<app> -user` untuk menambah)\n");
    }
    out
}

fn parse_tool_arg(raw: &str) -> DomainResult<ManagedAiTool> {
    ManagedAiTool::parse_command(raw).ok_or_else(|| {
        DomainError::InvalidArgument(format!(
            "aplikasi AI tidak dikenal `{raw}` (tersedia: codex, claude, agy, qwen, gpt, claude-desktop, antigravity, traycer)"
        ))
    })
}

/// Optional non-interactive profile management (`ai profile ...` / `blueprint ai-profile ...`).
pub fn run_ai_profile_command(args: &[String]) -> DomainResult<String> {
    let sub = args.first().map(String::as_str).unwrap_or("status");
    if matches!(sub, "-h" | "--help" | "help") {
        return Ok(AI_PROFILE_HELP.to_string());
    }
    let home = home_dir()?;
    match sub {
        "status" => {
            let reg = load_registry(&home)?;
            Ok(format_status(&home, &reg))
        }
        "list" => {
            let filter = match args.get(1) {
                Some(raw) => Some(parse_tool_arg(raw)?),
                None => None,
            };
            let reg = load_registry(&home)?;
            Ok(format_list(&reg, filter))
        }
        "add" => {
            let tool = parse_tool_arg(args.get(1).map(String::as_str).ok_or_else(|| {
                DomainError::InvalidArgument(
                    "usage: ai profile add <app> <account> [workspace]".into(),
                )
            })?)?;
            let account_name = args.get(2).map(String::as_str).ok_or_else(|| {
                DomainError::InvalidArgument(
                    "usage: ai profile add <app> <account> [workspace]".into(),
                )
            })?;
            let ws_name = args.get(3).map(String::as_str);
            let native_exists = has_native_state(&home, tool);
            let (acc_id, ws_id) = mutate_registry(&home, |reg| {
                reg.ensure_native_default(tool, native_exists);
                let aid = reg.add_account(tool, account_name)?;
                if let Some(ws) = ws_name {
                    reg.add_workspace(tool, &aid, ws)
                } else {
                    Ok((aid, DEFAULT_WORKSPACE_NAME.to_string()))
                }
            })?;
            let data_home = real_data_home(&home);
            let dir = profile_data_dir(&data_home, tool, &acc_id, &ws_id);
            let spec = build_isolation_spec(tool, &dir, false, &acc_id, &ws_id, &[]);
            prepare_isolation_on_disk(&home, &dir, &spec)?;
            Ok(format!("AI_PROFILE_ADDED={} {acc_id}/{ws_id}\n", tool.id()))
        }
        "use" => {
            let tool = parse_tool_arg(args.get(1).map(String::as_str).ok_or_else(|| {
                DomainError::InvalidArgument(
                    "usage: ai profile use <app> <account> [workspace]".into(),
                )
            })?)?;
            let account = args.get(2).map(String::as_str).ok_or_else(|| {
                DomainError::InvalidArgument(
                    "usage: ai profile use <app> <account> [workspace]".into(),
                )
            })?;
            let workspace = args
                .get(3)
                .map(String::as_str)
                .unwrap_or(DEFAULT_WORKSPACE_NAME);
            let native_exists = has_native_state(&home, tool);
            let (acc_id, ws_id) = mutate_registry(&home, |reg| {
                reg.ensure_native_default(tool, native_exists);
                reg.set_active(tool, account, workspace)
            })?;
            Ok(format!("AI_PROFILE_ACTIVE={} {acc_id}/{ws_id}\n", tool.id()))
        }
        "rename" => {
            if args.len() < 4 || args.len() > 5 {
                return Err(DomainError::InvalidArgument(
                    "usage: ai profile rename <app> <account> [workspace] <new-name>".into(),
                ));
            }
            let tool = parse_tool_arg(&args[1])?;
            let account = args[2].as_str();
            let (workspace, new_name) = if args.len() == 5 {
                (Some(args[3].as_str()), args[4].as_str())
            } else {
                (None, args[3].as_str())
            };
            mutate_registry(&home, |reg| reg.rename_entry(tool, account, workspace, new_name))?;
            Ok(format!("AI_PROFILE_RENAMED={} -> {new_name}\n", tool.id()))
        }
        "rm" => {
            let purge = args.iter().any(|a| a == "--purge");
            let positional: Vec<&str> = args
                .iter()
                .skip(1)
                .filter(|a| a.as_str() != "--purge")
                .map(String::as_str)
                .collect();
            if positional.len() < 2 || positional.len() > 3 {
                return Err(DomainError::InvalidArgument(
                    "usage: ai profile rm <app> <account> [workspace] [--purge]".into(),
                ));
            }
            let tool = parse_tool_arg(positional[0])?;
            let account = positional[1];
            let workspace = positional.get(2).copied();
            let (acc_id, ws_id) =
                mutate_registry(&home, |reg| reg.remove_entry(tool, account, workspace))?;
            if purge {
                let data_home = real_data_home(&home);
                let target = match &ws_id {
                    Some(wid) => profile_data_dir(&data_home, tool, &acc_id, wid),
                    None => data_home
                        .join("arch-blueprint")
                        .join("ai-profiles")
                        .join(tool.id())
                        .join(&acc_id),
                };
                if target.is_dir() && !target.is_symlink() {
                    let _ = fs::remove_dir_all(&target);
                }
                if tool == ManagedAiTool::Agy {
                    let bp_slots = home.join(".gemini/.bp-profiles");
                    if let Some(wid) = &ws_id {
                        let _ = fs::remove_file(bp_slots.join(format!("{acc_id}--{wid}")));
                    } else if let Ok(entries) = fs::read_dir(&bp_slots) {
                        let prefix = format!("{acc_id}--");
                        for entry in entries.flatten() {
                            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                                let _ = fs::remove_file(entry.path());
                            }
                        }
                    }
                }
            }
            match ws_id {
                Some(wid) => Ok(format!("AI_PROFILE_REMOVED={} {acc_id}/{wid}\n", tool.id())),
                None => Ok(format!("AI_PROFILE_REMOVED={} {acc_id}\n", tool.id())),
            }
        }
        other => Err(DomainError::InvalidArgument(format!(
            "ai profile: subcommand tidak dikenal `{other}` (gunakan status|list|add|use|rename|rm|help)"
        ))),
    }
}
