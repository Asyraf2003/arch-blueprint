use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use blueprint_domain::ai_profiles::{
    build_isolation_spec_for_slot, codex_should_inject_projects_cd, decode_jwt_payload_str,
    parse_tool_invocation, profile_data_dir, profile_data_dir_for_workspace, AccountEntry,
    AiProfileRegistry, AppProfileState, DetectedIdentity, LaunchIsolation, ManagedAiTool,
    PendingProfile, ToolInvocation, WorkspaceEntry, ADD_ANOTHER_LABEL, AI_PROFILE_HELP,
    DEFAULT_WORKSPACE_NAME, PROFILE_APPLIED_ENV, SWITCH_USER_FLAG,
};
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::{
    active_graphical_session, atomic_write_private, ensure_private_dir, is_tty_stdin_stdout,
    random_hex_16, read_proc_identity, run_minimal_picker, spawn_detached,
    spawn_scoped_detached_env, stable_blueprint_exe, FileLockGuard, PickerOutcome,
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

fn app_profiles_root(home: &Path, tool: ManagedAiTool) -> PathBuf {
    real_data_home(home)
        .join("arch-blueprint")
        .join("ai-profiles")
        .join(tool.id())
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
                            let dir = ws_map
                                .get("dir")
                                .and_then(JsonVal::as_str)
                                .map(str::to_string)
                                .filter(|s| !s.is_empty());
                            let provider_key = ws_map
                                .get("provider_key")
                                .and_then(JsonVal::as_str)
                                .map(str::to_string)
                                .filter(|s| !s.is_empty());
                            workspaces.push(WorkspaceEntry {
                                id: ws_id.to_string(),
                                name: ws_name,
                                native,
                                dir,
                                provider_key,
                            });
                        }
                    }
                    if workspaces.is_empty() {
                        workspaces.push(WorkspaceEntry {
                            id: DEFAULT_WORKSPACE_NAME.to_string(),
                            name: DEFAULT_WORKSPACE_NAME.to_string(),
                            native: false,
                            dir: None,
                            provider_key: None,
                        });
                    }
                    accounts.push(AccountEntry {
                        id: id.to_string(),
                        name,
                        workspaces,
                    });
                }
            }

            let mut pending = Vec::new();
            if let Some(pend_arr) = app_map.get("pending").and_then(JsonVal::as_arr) {
                for p_val in pend_arr {
                    let Some(p_map) = p_val.as_obj() else {
                        continue;
                    };
                    let Some(dir) = p_map.get("dir").and_then(JsonVal::as_str) else {
                        continue;
                    };
                    if dir.is_empty() {
                        continue;
                    }
                    let hint_account_id = p_map
                        .get("hint_account_id")
                        .and_then(JsonVal::as_str)
                        .map(str::to_string)
                        .filter(|s| !s.is_empty());
                    let pid = p_map
                        .get("pid")
                        .and_then(JsonVal::as_i64)
                        .and_then(|v| u32::try_from(v).ok());
                    pending.push(PendingProfile {
                        dir: dir.to_string(),
                        hint_account_id,
                        pid,
                    });
                }
            }

            apps.insert(
                app_key.clone(),
                AppProfileState {
                    active_account,
                    active_workspace,
                    accounts,
                    pending,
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
                        if let Some(dir) = &ws.dir {
                            ws_obj.insert("dir".to_string(), JsonVal::Str(dir.clone()));
                        }
                        if let Some(pk) = &ws.provider_key {
                            ws_obj.insert("provider_key".to_string(), JsonVal::Str(pk.clone()));
                        }
                        JsonVal::Obj(ws_obj)
                    })
                    .collect();
                acc_obj.insert("workspaces".to_string(), JsonVal::Arr(ws_vals));
                JsonVal::Obj(acc_obj)
            })
            .collect();
        app_obj.insert("accounts".to_string(), JsonVal::Arr(acc_vals));
        if !state.pending.is_empty() {
            let pend_vals: Vec<JsonVal> = state
                .pending
                .iter()
                .map(|p| {
                    let mut p_obj = BTreeMap::new();
                    p_obj.insert("dir".to_string(), JsonVal::Str(p.dir.clone()));
                    if let Some(h) = &p.hint_account_id {
                        p_obj.insert("hint_account_id".to_string(), JsonVal::Str(h.clone()));
                    }
                    if let Some(pid) = p.pid {
                        p_obj.insert("pid".to_string(), JsonVal::Num(pid as f64));
                    }
                    JsonVal::Obj(p_obj)
                })
                .collect();
            app_obj.insert("pending".to_string(), JsonVal::Arr(pend_vals));
        }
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

/// Parses Codex `auth.json` (JWT `id_token` / `access_token` or API key mode) into a detected
/// account email and workspace name without exposing any raw tokens.
pub fn parse_codex_auth_json_identity(raw: &str) -> Option<DetectedIdentity> {
    let val = JsonParser::parse(raw)?;
    let tokens = val.get("tokens");
    let token_account_id = tokens
        .and_then(|t| t.get("account_id"))
        .and_then(JsonVal::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    for key in ["id_token", "access_token"] {
        let Some(jwt) = tokens.and_then(|t| t.get(key)).and_then(JsonVal::as_str) else {
            continue;
        };
        let Some(payload_str) = decode_jwt_payload_str(jwt) else {
            continue;
        };
        let Some(payload) = JsonParser::parse(&payload_str) else {
            continue;
        };
        let email = payload
            .get("email")
            .and_then(JsonVal::as_str)
            .or_else(|| {
                payload
                    .get("https://api.openai.com/profile")
                    .and_then(|p| p.get("email"))
                    .and_then(JsonVal::as_str)
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let auth_claim = payload.get("https://api.openai.com/auth");
        let plan_type = auth_claim
            .and_then(|a| a.get("chatgpt_plan_type"))
            .and_then(JsonVal::as_str)
            .map(|s| s.trim().to_ascii_lowercase());
        let claim_account_id = auth_claim
            .and_then(|a| a.get("chatgpt_account_id"))
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let org_id = auth_claim
            .and_then(|a| a.get("organization_id"))
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let user_id = auth_claim
            .and_then(|a| a.get("chatgpt_user_id"))
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        // Only use an org title when `organization_id` explicitly matches an entry in
        // `organizations`; otherwise `organizations` reflects unrelated OpenAI API orgs
        // (e.g. default API org), while ChatGPT Team workspaces are keyed by `chatgpt_account_id`.
        let org_title = org_id.as_deref().and_then(|oid| {
            auth_claim
                .and_then(|a| a.get("organizations"))
                .and_then(JsonVal::as_arr)
                .and_then(|orgs| {
                    orgs.iter()
                        .find(|o| o.get("id").and_then(JsonVal::as_str) == Some(oid))
                })
                .and_then(|o| o.get("title"))
                .and_then(JsonVal::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });

        let is_team_plan = matches!(
            plan_type.as_deref(),
            Some("team" | "business" | "enterprise" | "edu")
        );
        let is_personal_plan = matches!(plan_type.as_deref(), Some("free" | "plus" | "pro"));

        let workspace_name = if is_personal_plan {
            Some(DEFAULT_WORKSPACE_NAME.to_string())
        } else if is_team_plan {
            match org_title {
                Some(t) if !t.eq_ignore_ascii_case(DEFAULT_WORKSPACE_NAME) => Some(t),
                _ => None, // Let registry assign unique `workspace 1`, `workspace 2`, ...
            }
        } else {
            org_title.map(|t| {
                if t.eq_ignore_ascii_case(DEFAULT_WORKSPACE_NAME) {
                    DEFAULT_WORKSPACE_NAME.to_string()
                } else {
                    t
                }
            })
        };

        let provider_key = token_account_id
            .clone()
            .or(claim_account_id)
            .or(org_id);
        let account_name = email.or(user_id).or_else(|| {
            provider_key
                .as_deref()
                .map(|k| format!("codex-{}", &k[..k.len().min(8)]))
        });

        if let Some(account_name) = account_name {
            return Some(DetectedIdentity {
                account_name,
                workspace_name,
                provider_key,
            });
        }
    }

    // API key authentication fallback (`OPENAI_API_KEY` stored in auth.json).
    let has_api_key = val
        .get("OPENAI_API_KEY")
        .and_then(JsonVal::as_str)
        .is_some_and(|s| !s.trim().is_empty());
    if has_api_key {
        return Some(DetectedIdentity {
            account_name: "api-key".to_string(),
            workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
            provider_key: Some("openai-api-key".to_string()),
        });
    }
    None
}

/// Parses Claude Code `.claude.json` (`oauthAccount`) or `claude auth status` JSON output.
pub fn parse_claude_config_json_identity(raw: &str) -> Option<DetectedIdentity> {
    let val = JsonParser::parse(raw)?;
    if let Some(oauth) = val.get("oauthAccount") {
        let email = oauth
            .get("emailAddress")
            .and_then(JsonVal::as_str)
            .or_else(|| oauth.get("email").and_then(JsonVal::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let org_name = oauth
            .get("organizationName")
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let org_uuid = oauth
            .get("organizationUuid")
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let account_uuid = oauth
            .get("accountUuid")
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(account_name) = email.or(account_uuid) {
            let workspace_name = org_name.map(|n| {
                if n.to_ascii_lowercase().contains("personal")
                    || n.to_ascii_lowercase().ends_with("'s organization")
                {
                    DEFAULT_WORKSPACE_NAME.to_string()
                } else {
                    n
                }
            });
            return Some(DetectedIdentity {
                account_name,
                workspace_name,
                provider_key: org_uuid,
            });
        }
    }

    // `claude auth status` JSON schema (`{"loggedIn": true, "email": "...", "orgName": "..."}`).
    if val.get("loggedIn").and_then(JsonVal::as_bool) == Some(true) {
        let email = val
            .get("email")
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let org_name = val
            .get("orgName")
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let org_id = val
            .get("orgId")
            .and_then(JsonVal::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let account_name = email.unwrap_or_else(|| "claude".to_string());
        return Some(DetectedIdentity {
            account_name,
            workspace_name: org_name,
            provider_key: org_id,
        });
    }
    None
}

/// Parses `agy login --status` output (`Signed in as user@example.com (Google OAuth).`).
pub fn parse_agy_login_status_identity(raw: &str) -> Option<DetectedIdentity> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Signed in as ") {
            let email = rest
                .split_whitespace()
                .next()
                .map(|s| s.trim_end_matches('.'))
                .filter(|s| !s.is_empty())?;
            return Some(DetectedIdentity {
                account_name: email.to_string(),
                workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
                provider_key: Some(email.to_ascii_lowercase()),
            });
        }
    }
    None
}

/// Parses Antigravity Desktop `app_storage.json` (`agy.onboarding.lastLoginUsername`).
pub fn parse_antigravity_app_storage_identity(raw: &str) -> Option<DetectedIdentity> {
    let val = JsonParser::parse(raw)?;
    let user = val
        .get("agy.onboarding.lastLoginUsername")
        .and_then(JsonVal::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    Some(DetectedIdentity {
        account_name: user.to_string(),
        workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
        provider_key: Some(user.to_ascii_lowercase()),
    })
}

fn parse_chromium_preferences_email(raw: &str) -> Option<String> {
    let val = JsonParser::parse(raw)?;
    if let Some(arr) = val.get("account_info").and_then(JsonVal::as_arr) {
        for item in arr {
            if let Some(email) = item
                .get("email")
                .and_then(JsonVal::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(email.to_string());
            }
        }
    }
    if let Some(cache) = val
        .get("profile")
        .and_then(|p| p.get("info_cache"))
        .and_then(JsonVal::as_obj)
    {
        for entry in cache.values() {
            if let Some(user_name) = entry
                .get("user_name")
                .and_then(JsonVal::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(user_name.to_string());
            }
        }
    }
    None
}

fn non_empty_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

fn detect_codex_dir(dir: &Path) -> Option<DetectedIdentity> {
    let raw = fs::read_to_string(dir.join("auth.json")).ok()?;
    parse_codex_auth_json_identity(&raw)
}

fn detect_claude_dir(home: &Path, dir: &Path, native: bool) -> Option<DetectedIdentity> {
    let cfg_path = if native {
        home.join(".claude.json")
    } else {
        dir.join(".claude.json")
    };
    if let Ok(raw) = fs::read_to_string(&cfg_path) {
        if let Some(id) = parse_claude_config_json_identity(&raw) {
            return Some(id);
        }
    }
    if non_empty_file(&dir.join(".credentials.json")) {
        if let Some(bin) = resolve_real_tool_binary(ManagedAiTool::Claude, home) {
            let mut cmd = Command::new(bin);
            cmd.args(["auth", "status"])
                .stdin(Stdio::null())
                .stderr(Stdio::null());
            if !native {
                cmd.env("CLAUDE_CONFIG_DIR", dir);
            }
            if let Ok(out) = cmd.output() {
                if let Some(id) =
                    parse_claude_config_json_identity(&String::from_utf8_lossy(&out.stdout))
                {
                    return Some(id);
                }
            }
        }
    }
    None
}

fn detect_agy_dir(home: &Path, dir: &Path, slot_rel: &str) -> Option<DetectedIdentity> {
    if !non_empty_file(&dir.join("antigravity-oauth-token")) {
        return None;
    }
    let bin = resolve_real_tool_binary(ManagedAiTool::Agy, home)?;
    let out = Command::new(bin)
        .args([format!("--app_data_dir={slot_rel}"), "login".into(), "--status".into()])
        .env("AGY_CLI_FORCE_FILE_TOKEN_STORAGE", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    parse_agy_login_status_identity(&String::from_utf8_lossy(&out.stdout))
}

fn detect_qwen_dir(dir: &Path, fallback_name: &str) -> Option<DetectedIdentity> {
    for candidate in ["oauth_creds.json", "google_accounts.json", "settings.json"] {
        let p = dir.join(candidate);
        if let Ok(raw) = fs::read_to_string(&p) {
            if let Some(val) = JsonParser::parse(&raw) {
                for key in ["email", "active", "account"] {
                    if let Some(s) = val
                        .get(key)
                        .and_then(JsonVal::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        return Some(DetectedIdentity {
                            account_name: s.to_string(),
                            workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
                            provider_key: Some(s.to_ascii_lowercase()),
                        });
                    }
                }
                if let Some(jwt) = val.get("id_token").and_then(JsonVal::as_str) {
                    if let Some(payload) = decode_jwt_payload_str(jwt).and_then(|s| JsonParser::parse(&s)) {
                        if let Some(email) = payload.get("email").and_then(JsonVal::as_str) {
                            return Some(DetectedIdentity {
                                account_name: email.to_string(),
                                workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
                                provider_key: Some(email.to_ascii_lowercase()),
                            });
                        }
                    }
                }
            }
            if candidate != "settings.json" && non_empty_file(&p) {
                return Some(DetectedIdentity {
                    account_name: fallback_name.to_string(),
                    workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
                    provider_key: None,
                });
            }
        }
    }
    None
}

fn detect_desktop_gpt_dir(
    home: &Path,
    dir: &Path,
    native: bool,
    fallback_name: &str,
) -> Option<DetectedIdentity> {
    let (user_data, codex_home) = if native {
        (real_config_home(home).join("Codex"), home.join(".codex"))
    } else {
        (dir.join("user-data"), dir.join("codex-home"))
    };
    if let Some(id) = detect_codex_dir(&codex_home) {
        return Some(id);
    }
    for pref in [
        user_data.join("Default/Preferences"),
        user_data.join("Local State"),
    ] {
        if let Ok(raw) = fs::read_to_string(&pref) {
            if let Some(email) = parse_chromium_preferences_email(&raw) {
                return Some(DetectedIdentity {
                    account_name: email.clone(),
                    workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
                    provider_key: Some(email.to_ascii_lowercase()),
                });
            }
        }
    }
    if !native && non_empty_file(&user_data.join("Default/Cookies")) {
        return Some(DetectedIdentity {
            account_name: fallback_name.to_string(),
            workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
            provider_key: None,
        });
    }
    None
}

fn detect_desktop_claude_dir(
    home: &Path,
    dir: &Path,
    native: bool,
    fallback_name: &str,
) -> Option<DetectedIdentity> {
    let (user_data, claude_cfg) = if native {
        (real_config_home(home).join("Claude"), home.join(".claude"))
    } else {
        (dir.join("user-data"), dir.join("claude-config"))
    };
    if let Some(id) = detect_claude_dir(home, &claude_cfg, native) {
        return Some(id);
    }
    if let Ok(raw) = fs::read_to_string(user_data.join("config.json")) {
        if let Some(val) = JsonParser::parse(&raw) {
            let signed_in = val
                .get("windowSizeWasSignedIn")
                .and_then(JsonVal::as_bool)
                .unwrap_or(false);
            let account_uuid = val
                .get("lastKnownAccountUuid")
                .and_then(JsonVal::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let org_uuid = val
                .get("sshTransportFlagLastAnswer")
                .and_then(|s| s.get("orgUuid"))
                .and_then(JsonVal::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            if signed_in || account_uuid.is_some() {
                return Some(DetectedIdentity {
                    account_name: fallback_name.to_string(),
                    workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
                    provider_key: org_uuid.or(account_uuid),
                });
            }
        }
    }
    None
}

fn detect_desktop_antigravity_dir(
    home: &Path,
    dir: &Path,
    native: bool,
    fallback_name: &str,
) -> Option<DetectedIdentity> {
    let user_data = if native {
        real_config_home(home).join("Antigravity")
    } else {
        dir.join("user-data")
    };
    if let Ok(raw) = fs::read_to_string(user_data.join("app_storage.json")) {
        if let Some(id) = parse_antigravity_app_storage_identity(&raw) {
            return Some(id);
        }
    }
    if !native && non_empty_file(&user_data.join("Cookies")) {
        return Some(DetectedIdentity {
            account_name: fallback_name.to_string(),
            workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
            provider_key: None,
        });
    }
    None
}

fn detect_desktop_traycer_dir(
    home: &Path,
    dir: &Path,
    native: bool,
    fallback_name: &str,
) -> Option<DetectedIdentity> {
    let user_data = if native {
        real_config_home(home).join("Traycer")
    } else {
        dir.join("user-data")
    };
    for pref in [
        user_data.join("Preferences"),
        user_data.join("Local State"),
        user_data.join("browser-desktop-identity.json"),
    ] {
        if let Ok(raw) = fs::read_to_string(&pref) {
            if let Some(email) = parse_chromium_preferences_email(&raw) {
                return Some(DetectedIdentity {
                    account_name: email.clone(),
                    workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
                    provider_key: Some(email.to_ascii_lowercase()),
                });
            }
        }
    }
    if !native && non_empty_file(&user_data.join("Cookies")) {
        return Some(DetectedIdentity {
            account_name: fallback_name.to_string(),
            workspace_name: Some(DEFAULT_WORKSPACE_NAME.to_string()),
            provider_key: None,
        });
    }
    None
}

fn detect_profile_identity(
    home: &Path,
    tool: ManagedAiTool,
    dir: &Path,
    native: bool,
    agy_slot_rel: Option<&str>,
    fallback_name: &str,
) -> Option<DetectedIdentity> {
    match tool {
        ManagedAiTool::Codex => detect_codex_dir(dir),
        ManagedAiTool::Claude => detect_claude_dir(home, dir, native),
        ManagedAiTool::Agy => {
            let rel = agy_slot_rel.unwrap_or("antigravity-cli");
            detect_agy_dir(home, dir, rel)
        }
        ManagedAiTool::Qwen => detect_qwen_dir(dir, fallback_name),
        ManagedAiTool::Gpt => detect_desktop_gpt_dir(home, dir, native, fallback_name),
        ManagedAiTool::ClaudeDesktop => detect_desktop_claude_dir(home, dir, native, fallback_name),
        ManagedAiTool::Antigravity => {
            detect_desktop_antigravity_dir(home, dir, native, fallback_name)
        }
        ManagedAiTool::Traycer => detect_desktop_traycer_dir(home, dir, native, fallback_name),
    }
}

fn native_dir_for(home: &Path, tool: ManagedAiTool) -> PathBuf {
    let cfg = real_config_home(home);
    match tool {
        ManagedAiTool::Codex => home.join(".codex"),
        ManagedAiTool::Claude => home.join(".claude"),
        ManagedAiTool::Agy => home.join(".gemini/antigravity-cli"),
        ManagedAiTool::Qwen => {
            let dot = home.join(".qwen");
            if dot.exists() {
                dot
            } else {
                home.join("projects/.tools/qwen")
            }
        }
        ManagedAiTool::Gpt => cfg.join("Codex"),
        ManagedAiTool::ClaudeDesktop => cfg.join("Claude"),
        ManagedAiTool::Antigravity => cfg.join("Antigravity"),
        ManagedAiTool::Traycer => cfg.join("Traycer"),
    }
}

fn desktop_user_data_is_running(profile_dir: &Path) -> bool {
    let lock = profile_dir.join("user-data/SingletonLock");
    let Ok(target) = fs::read_link(&lock) else {
        return false;
    };
    let s = target.to_string_lossy();
    let Some((_, pid_str)) = s.rsplit_once('-') else {
        return false;
    };
    let Ok(pid) = pid_str.parse::<i32>() else {
        return false;
    };
    read_proc_identity(pid).is_some()
}

fn pending_is_still_running(tool: ManagedAiTool, profile_dir: &Path, pid: Option<u32>) -> bool {
    if tool.is_desktop() {
        if desktop_user_data_is_running(profile_dir) {
            return true;
        }
    }
    if let Some(p) = pid {
        if let Ok(ip) = i32::try_from(p) {
            if ip != std::process::id() as i32 && read_proc_identity(ip).is_some() {
                return true;
            }
        }
    }
    false
}

/// Reconciles pending fresh-login staging profiles and detects any signed-in native profile
/// for `tool`. Never moves directories so running apps/daemons stay intact.
pub fn reconcile_tool_profiles(home: &Path, tool: ManagedAiTool) -> DomainResult<AiProfileRegistry> {
    let reg = load_registry(home)?;
    let has_pending = reg
        .app_state(tool)
        .is_some_and(|s| !s.pending.is_empty());
    let has_native_entry = reg
        .app_state(tool)
        .is_some_and(|s| s.accounts.iter().any(|a| a.workspaces.iter().any(|w| w.native)));

    let native_identity = if !has_native_entry {
        let native_dir = native_dir_for(home, tool);
        if native_dir.exists() {
            let fallback = "default";
            detect_profile_identity(home, tool, &native_dir, true, None, fallback)
        } else {
            None
        }
    } else {
        None
    };

    if !has_pending && native_identity.is_none() {
        return Ok(reg);
    }

    let root = app_profiles_root(home, tool);
    mutate_registry(home, |r| {
        if let Some(nat) = native_identity {
            r.ensure_native_default(tool, Some(nat));
        }

        let pending_list = r
            .app_state(tool)
            .map(|s| s.pending.clone())
            .unwrap_or_default();
        if pending_list.is_empty() {
            return Ok(());
        }

        let mut remaining = Vec::new();
        for pend in pending_list {
            let dir_path = root.join(&pend.dir);
            let agy_rel = format!(".bp-profiles/{}", pend.dir);
            let fallback = r.next_fallback_account_name(tool);
            let detected = if dir_path.is_dir() {
                detect_profile_identity(
                    home,
                    tool,
                    &dir_path,
                    false,
                    Some(&agy_rel),
                    &fallback,
                )
            } else {
                None
            };

            if let Some(identity) = detected {
                let _ = r.register_detected_profile(
                    tool,
                    pend.dir,
                    identity,
                    pend.hint_account_id.as_deref(),
                    true,
                );
            } else if pending_is_still_running(tool, &dir_path, pend.pid) {
                remaining.push(pend);
            } else {
                // User exited without logging in: clean up empty staging dir.
                if dir_path.is_dir() && !dir_path.is_symlink() {
                    let _ = fs::remove_dir_all(&dir_path);
                }
                if tool == ManagedAiTool::Agy {
                    let _ = fs::remove_file(home.join(".gemini/.bp-profiles").join(&pend.dir));
                }
            }
        }
        r.app_state_mut(tool).pending = remaining;
        Ok(())
    })?;

    load_registry(home)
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
    let reg = reconcile_tool_profiles(home, tool)?;
    let Some((acc, ws)) = reg.active_profile(tool) else {
        return Ok(None);
    };
    let data_home = real_data_home(home);
    let profile_dir = profile_data_dir_for_workspace(&data_home, tool, &acc.id, ws);
    let slot_name = ws
        .dir
        .clone()
        .unwrap_or_else(|| format!("{}--{}", acc.id, ws.id));
    let spec = build_isolation_spec_for_slot(
        tool,
        &profile_dir,
        ws.native,
        &slot_name,
        forwarded_args,
    );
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
    if let Some(slot) = env_pairs.iter_mut().find(|(k, _)| k == PROFILE_APPLIED_ENV) {
        slot.1 = tool.id().to_string();
    }
    Ok((cmd, env_pairs))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum InteractiveChoice {
    UseExisting,
    LaunchFresh { hint_account_id: Option<String> },
    Cancelled,
}

fn select_profile_interactive(
    home: &Path,
    tool: ManagedAiTool,
) -> DomainResult<InteractiveChoice> {
    let reg = reconcile_tool_profiles(home, tool)?;
    let state = reg.app_state(tool).cloned().unwrap_or_default();

    loop {
        let mut account_labels: Vec<String> =
            state.accounts.iter().map(|a| a.name.clone()).collect();
        account_labels.push(ADD_ANOTHER_LABEL.to_string());

        let default_acc_idx = state
            .active_account
            .as_deref()
            .and_then(|aid| state.accounts.iter().position(|a| a.id == aid))
            .unwrap_or(0);

        let chosen_account =
            match run_minimal_picker(None, &account_labels, default_acc_idx, false)? {
                PickerOutcome::Cancelled | PickerOutcome::Back => {
                    return Ok(InteractiveChoice::Cancelled)
                }
                PickerOutcome::Selected(idx) if idx == state.accounts.len() => {
                    // Fresh launch with zero auth token — no manual email/name prompt.
                    return Ok(InteractiveChoice::LaunchFresh {
                        hint_account_id: None,
                    });
                }
                PickerOutcome::Selected(idx) => &state.accounts[idx],
            };

        let mut ws_labels: Vec<String> = chosen_account
            .workspaces
            .iter()
            .map(|w| w.name.clone())
            .collect();
        ws_labels.push(ADD_ANOTHER_LABEL.to_string());

        let default_ws_idx = if state.active_account.as_deref() == Some(chosen_account.id.as_str())
        {
            state
                .active_workspace
                .as_deref()
                .and_then(|wid| chosen_account.workspaces.iter().position(|w| w.id == wid))
                .unwrap_or(0)
        } else {
            0
        };

        match run_minimal_picker(Some(&chosen_account.name), &ws_labels, default_ws_idx, true)? {
            PickerOutcome::Cancelled => return Ok(InteractiveChoice::Cancelled),
            PickerOutcome::Back => continue,
            PickerOutcome::Selected(idx) if idx == chosen_account.workspaces.len() => {
                // Fresh launch with zero auth token for a new workspace under this account.
                return Ok(InteractiveChoice::LaunchFresh {
                    hint_account_id: Some(chosen_account.id.clone()),
                });
            }
            PickerOutcome::Selected(idx) => {
                let acc_id = chosen_account.id.clone();
                let ws_id = chosen_account.workspaces[idx].id.clone();
                mutate_registry(home, |r| r.set_active(tool, &acc_id, &ws_id))?;
                return Ok(InteractiveChoice::UseExisting);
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

fn apply_codex_home_projects_rule(
    tool: ManagedAiTool,
    home: &Path,
    forwarded_args: &[String],
    final_args: &mut Vec<String>,
) {
    if tool != ManagedAiTool::Codex {
        return;
    }
    if let Ok(cwd) = env::current_dir() {
        let projects_dir = home.join("projects");
        if projects_dir.is_dir() && codex_should_inject_projects_cd(&cwd, home, forwarded_args) {
            final_args.push("--sandbox".to_string());
            final_args.push("workspace-write".to_string());
            final_args.push("--cd".to_string());
            final_args.push(projects_dir.to_string_lossy().into_owned());
        }
    }
}

extern "C" fn ignore_sigint(_: std::ffi::c_int) {}

/// Runs a foreground CLI child while catching SIGINT harmlessly in the parent wrapper
/// (POSIX `execve` resets caught handlers to `SIG_DFL` in the child), so Ctrl-C behaves
/// natively inside the AI CLI and post-exit profile reconciliation always runs.
fn run_foreground_cli_and_wait(
    binary: &Path,
    args: &[String],
    extra_env: &[(String, String)],
) -> DomainResult<i32> {
    const SIGINT: std::ffi::c_int = 2;
    extern "C" {
        fn signal(sig: std::ffi::c_int, handler: extern "C" fn(std::ffi::c_int)) -> usize;
    }

    unsafe {
        signal(SIGINT, ignore_sigint);
    }
    let mut cmd = Command::new(binary);
    cmd.args(args);
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let status = cmd
        .status()
        .map_err(|e| DomainError::Io(format!("gagal menjalankan {}: {e}", binary.display())))?;
    Ok(status.code().unwrap_or(1))
}

fn launch_fresh_staging(
    home: &Path,
    tool: ManagedAiTool,
    binary: &Path,
    hint_account_id: Option<String>,
    forwarded_args: Vec<String>,
) -> DomainResult<i32> {
    let hex = random_hex_16().unwrap_or_else(|_| format!("{:08x}", std::process::id()));
    let slot = format!("s-{}", &hex[..8.min(hex.len())]);
    let profile_dir = app_profiles_root(home, tool).join(&slot);
    let spec = build_isolation_spec_for_slot(tool, &profile_dir, false, &slot, &forwarded_args);
    prepare_isolation_on_disk(home, &profile_dir, &spec)?;

    let mut final_args = spec.prepend_args;
    let mut extra_env: Vec<(String, String)> = Vec::new();
    for (k, v) in spec.env {
        if k == PROFILE_APPLIED_ENV {
            extra_env.push((k, tool.id().to_string()));
        } else {
            extra_env.push((k, v));
        }
    }
    apply_codex_home_projects_rule(tool, home, &forwarded_args, &mut final_args);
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
        let pid = spawn_scoped_detached_env(scope, &full_cmd, &env_refs)?;
        mutate_registry(home, |r| {
            r.app_state_mut(tool).pending.push(PendingProfile {
                dir: slot.clone(),
                hint_account_id: hint_account_id.clone(),
                pid: Some(pid),
            });
            Ok(())
        })?;
        return Ok(0);
    }

    mutate_registry(home, |r| {
        r.app_state_mut(tool).pending.push(PendingProfile {
            dir: slot.clone(),
            hint_account_id: hint_account_id.clone(),
            pid: Some(std::process::id()),
        });
        Ok(())
    })?;

    let exit_code = run_foreground_cli_and_wait(binary, &final_args, &extra_env)?;
    let _ = reconcile_tool_profiles(home, tool);
    Ok(exit_code)
}

/// Main entrypoint for `codex`, `claude`, `agy`, `qwen`, `gpt`/`chatgpt`, `claude-desktop`,
/// `antigravity`, and `traycer`.
pub fn run_ai_tool_command(command: &str, args: &[String]) -> DomainResult<i32> {
    let tool = ManagedAiTool::parse_command(command)
        .ok_or_else(|| DomainError::NotFound(format!("aplikasi AI tidak dikenal: `{command}`")))?;
    let home = home_dir()?;

    let (launch_fresh_hint, forwarded_args) = match parse_tool_invocation(args) {
        ToolInvocation::SelectThenLaunch { forwarded_args } => {
            if !is_tty_stdin_stdout() {
                if tool.is_desktop() && active_graphical_session().is_some() {
                    return spawn_terminal_popup_for_desktop_switch(command, &forwarded_args);
                }
                return Err(DomainError::Unsupported(
                    "Menu -user memerlukan terminal interaktif (TTY).".into(),
                ));
            }
            match select_profile_interactive(&home, tool)? {
                InteractiveChoice::Cancelled => return Ok(0),
                InteractiveChoice::UseExisting => (None, forwarded_args),
                InteractiveChoice::LaunchFresh { hint_account_id } => {
                    (Some(hint_account_id), forwarded_args)
                }
            }
        }
        ToolInvocation::LaunchActive { forwarded_args } => (None, forwarded_args),
    };

    let binary = resolve_real_tool_binary(tool, &home).ok_or_else(|| {
        DomainError::NotFound(format!(
            "{} belum terpasang pada sistem ini.",
            tool.id()
        ))
    })?;

    if let Some(hint_account_id) = launch_fresh_hint {
        return launch_fresh_staging(&home, tool, &binary, hint_account_id, forwarded_args);
    }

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

    apply_codex_home_projects_rule(tool, &home, &forwarded_args, &mut final_args);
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

    // Replace process directly (`execve`) for normal CLI launches so TTY, signals, and exit codes are native.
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
            for tool in ManagedAiTool::ALL {
                let _ = reconcile_tool_profiles(&home, tool);
            }
            let reg = load_registry(&home)?;
            Ok(format_status(&home, &reg))
        }
        "list" => {
            let filter = match args.get(1) {
                Some(raw) => Some(parse_tool_arg(raw)?),
                None => None,
            };
            match filter {
                Some(t) => {
                    let _ = reconcile_tool_profiles(&home, t);
                }
                None => {
                    for t in ManagedAiTool::ALL {
                        let _ = reconcile_tool_profiles(&home, t);
                    }
                }
            }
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
            let (acc_id, ws_id) = mutate_registry(&home, |reg| {
                let aid = reg.add_account(tool, account_name)?;
                if let Some(ws) = ws_name {
                    reg.add_workspace(tool, &aid, ws)
                } else {
                    Ok((aid, DEFAULT_WORKSPACE_NAME.to_string()))
                }
            })?;
            let data_home = real_data_home(&home);
            let dir = profile_data_dir(&data_home, tool, &acc_id, &ws_id);
            let slot_name = format!("{acc_id}--{ws_id}");
            let spec = build_isolation_spec_for_slot(tool, &dir, false, &slot_name, &[]);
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
            let (acc_id, ws_id) =
                mutate_registry(&home, |reg| reg.set_active(tool, account, workspace))?;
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

            // Collect on-disk profile dirs before removing metadata so `--purge` cleans stable `s-*` slots too.
            let pre_reg = load_registry(&home)?;
            let data_home = real_data_home(&home);
            let mut purge_dirs: Vec<(PathBuf, Option<String>)> = Vec::new();
            if purge {
                if let Some(state) = pre_reg.app_state(tool) {
                    if let Some(acc) = state.accounts.iter().find(|a| {
                        a.id.eq_ignore_ascii_case(account) || a.name.eq_ignore_ascii_case(account)
                    }) {
                        for ws in &acc.workspaces {
                            if ws.native {
                                continue;
                            }
                            let matches_ws = match workspace {
                                Some(wq) => {
                                    ws.id.eq_ignore_ascii_case(wq)
                                        || ws.name.eq_ignore_ascii_case(wq)
                                }
                                None => true,
                            };
                            if matches_ws {
                                let p =
                                    profile_data_dir_for_workspace(&data_home, tool, &acc.id, ws);
                                let slot = ws
                                    .dir
                                    .clone()
                                    .unwrap_or_else(|| format!("{}--{}", acc.id, ws.id));
                                purge_dirs.push((p, Some(slot)));
                            }
                        }
                    }
                }
            }

            let (acc_id, ws_id) =
                mutate_registry(&home, |reg| reg.remove_entry(tool, account, workspace))?;
            if purge {
                for (target, slot) in purge_dirs {
                    if target.is_dir() && !target.is_symlink() {
                        let _ = fs::remove_dir_all(&target);
                    }
                    if tool == ManagedAiTool::Agy {
                        if let Some(s) = slot {
                            let _ = fs::remove_file(home.join(".gemini/.bp-profiles").join(s));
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
