use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{DomainError, DomainResult};

/// Universal non-colliding switcher flag across all installed AI CLIs and desktop apps.
/// Verified against `codex`, `claude`, `agy`, `qwen`, and Electron desktop apps (`chatgpt`,
/// `claude-desktop`, `antigravity`, `traycer`): none define `-user`.
pub const SWITCH_USER_FLAG: &str = "-user";
pub const ADD_ANOTHER_LABEL: &str = "add another";
pub const DEFAULT_ACCOUNT_NAME: &str = "default";
pub const DEFAULT_WORKSPACE_NAME: &str = "personal";
pub const PROFILE_APPLIED_ENV: &str = "BLUEPRINT_AI_PROFILE_APPLIED";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ManagedAiTool {
    Codex,
    Claude,
    Agy,
    Gpt,
    ClaudeDesktop,
    Antigravity,
    Traycer,
    Qwen,
}

impl ManagedAiTool {
    pub const ALL: [ManagedAiTool; 8] = [
        ManagedAiTool::Codex,
        ManagedAiTool::Claude,
        ManagedAiTool::Agy,
        ManagedAiTool::Gpt,
        ManagedAiTool::ClaudeDesktop,
        ManagedAiTool::Antigravity,
        ManagedAiTool::Traycer,
        ManagedAiTool::Qwen,
    ];

    /// Parses any user-facing command name or alias into its canonical managed AI tool.
    pub fn parse_command(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "codex" => Some(Self::Codex),
            "claude" => Some(Self::Claude),
            "agy" => Some(Self::Agy),
            "gpt" | "chatgpt" => Some(Self::Gpt),
            "claude-desktop" => Some(Self::ClaudeDesktop),
            "antigravity" => Some(Self::Antigravity),
            "traycer" => Some(Self::Traycer),
            "qwen" => Some(Self::Qwen),
            _ => None,
        }
    }

    /// Maps desktop executable basenames (from `.desktop`, `rofi`, or `app-lifecycle`) to a
    /// managed desktop AI tool.
    pub fn from_desktop_executable(program: &str) -> Option<Self> {
        let base = program.rsplit('/').next().unwrap_or(program);
        match base {
            "gpt" | "chatgpt" | "ChatGPT" | "codex-launcher" => Some(Self::Gpt),
            "claude-desktop" => Some(Self::ClaudeDesktop),
            "antigravity" | "Antigravity" => Some(Self::Antigravity),
            "traycer" | "Traycer.AppImage" => Some(Self::Traycer),
            _ => None,
        }
    }

    /// Canonical storage key used inside `ai-profiles.json` and profile directory paths.
    pub fn id(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Agy => "agy",
            Self::Gpt => "gpt",
            Self::ClaudeDesktop => "claude-desktop",
            Self::Antigravity => "antigravity",
            Self::Traycer => "traycer",
            Self::Qwen => "qwen",
        }
    }

    pub fn is_desktop(self) -> bool {
        matches!(
            self,
            Self::Gpt | Self::ClaudeDesktop | Self::Antigravity | Self::Traycer
        )
    }

    /// Returns true for CLIs verified to operate cleanly via Auth-Only Swap inside a single
    /// shared native working environment (config, history, sessions, skills, MCPs all shared).
    pub fn uses_auth_only_swap(self) -> bool {
        !self.is_desktop()
    }

    pub fn lifecycle_scope(self) -> Option<&'static str> {
        match self {
            Self::Gpt => Some("chatgpt"),
            Self::ClaudeDesktop => Some("claude"),
            Self::Antigravity => Some("antigravity"),
            Self::Traycer => Some("traycer"),
            Self::Codex | Self::Claude | Self::Agy | Self::Qwen => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolInvocation {
    SelectThenLaunch { forwarded_args: Vec<String> },
    LaunchActive { forwarded_args: Vec<String> },
}

/// Detects `<tool> -user [args...]` without interfering with normal commands or subcommand args.
pub fn parse_tool_invocation(args: &[String]) -> ToolInvocation {
    if args.first().map(String::as_str) == Some(SWITCH_USER_FLAG) {
        ToolInvocation::SelectThenLaunch {
            forwarded_args: args[1..].to_vec(),
        }
    } else {
        ToolInvocation::LaunchActive {
            forwarded_args: args.to_vec(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceEntry {
    pub id: String,
    pub name: String,
    pub native: bool,
    /// Optional stable relative directory under `ai-profiles/<tool>/` (e.g. `s-<hex8>`).
    /// Keeps active profile directories immovable even while apps/daemons are running.
    pub dir: Option<String>,
    /// Optional upstream workspace/org/account identifier used to deduplicate re-logins.
    pub provider_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountEntry {
    pub id: String,
    pub name: String,
    pub workspaces: Vec<WorkspaceEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingProfile {
    pub dir: String,
    pub hint_account_id: Option<String>,
    pub pid: Option<u32>,
    /// For CLI Auth-Only Swap `add another`, records the previously active `(account, workspace)`
    /// so exiting without signing in (or recovering after a crash) restores it automatically.
    pub prev_account: Option<String>,
    pub prev_workspace: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppProfileState {
    pub active_account: Option<String>,
    pub active_workspace: Option<String>,
    pub accounts: Vec<AccountEntry>,
    pub pending: Vec<PendingProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedIdentity {
    pub account_name: String,
    pub workspace_name: Option<String>,
    pub provider_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiProfileRegistry {
    pub version: u32,
    pub apps: BTreeMap<String, AppProfileState>,
}

impl Default for AiProfileRegistry {
    fn default() -> Self {
        Self {
            version: 1,
            apps: BTreeMap::new(),
        }
    }
}

/// Validates a user-entered display name for an account or workspace.
pub fn validate_display_name(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::InvalidArgument("nama tidak boleh kosong".into()));
    }
    if trimmed.chars().count() > 80 {
        return Err(DomainError::InvalidArgument(
            "nama terlalu panjang (maksimal 80 karakter)".into(),
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(DomainError::InvalidArgument(
            "nama tidak boleh berisi karakter kontrol".into(),
        ));
    }
    if trimmed.eq_ignore_ascii_case(ADD_ANOTHER_LABEL) {
        return Err(DomainError::InvalidArgument(format!(
            "`{ADD_ANOTHER_LABEL}` dicadangkan untuk tombol tambah baru"
        )));
    }
    Ok(trimmed.to_string())
}

/// Converts any display name into a deterministic filesystem-safe ASCII slug.
pub fn slugify_segment(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "profile".to_string()
    } else {
        out
    }
}

/// Ensures a slug is unique among `existing` by appending `-2`, `-3`, ... as needed (no limit).
pub fn unique_slug(base: &str, existing: &[&str]) -> String {
    if !existing.contains(&base) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}-{n}");
        if !existing.iter().any(|&e| e == candidate) {
            return candidate;
        }
        n += 1;
    }
}

impl AiProfileRegistry {
    pub fn app_state(&self, tool: ManagedAiTool) -> Option<&AppProfileState> {
        self.apps.get(tool.id())
    }

    pub fn app_state_mut(&mut self, tool: ManagedAiTool) -> &mut AppProfileState {
        self.apps.entry(tool.id().to_string()).or_default()
    }

    /// Seeds a native profile entry only when pre-existing signed-in state is detected on disk,
    /// using the real detected account/workspace identity when available.
    pub fn ensure_native_default(
        &mut self,
        tool: ManagedAiTool,
        native_identity: Option<DetectedIdentity>,
    ) -> bool {
        let Some(identity) = native_identity else {
            return false;
        };
        let state = self.app_state_mut(tool);
        if state
            .accounts
            .iter()
            .any(|a| a.workspaces.iter().any(|w| w.native))
        {
            return false;
        }
        let acc_name = validate_display_name(&identity.account_name)
            .unwrap_or_else(|_| DEFAULT_ACCOUNT_NAME.to_string());
        let ws_name = identity
            .workspace_name
            .as_deref()
            .and_then(|s| validate_display_name(s).ok())
            .unwrap_or_else(|| DEFAULT_WORKSPACE_NAME.to_string());

        if let Some(acc) = state
            .accounts
            .iter_mut()
            .find(|a| a.name.eq_ignore_ascii_case(&acc_name))
        {
            let existing_ws_ids: Vec<&str> = acc.workspaces.iter().map(|w| w.id.as_str()).collect();
            let ws_id = unique_slug(&slugify_segment(&ws_name), &existing_ws_ids);
            acc.workspaces.push(WorkspaceEntry {
                id: ws_id.clone(),
                name: ws_name,
                native: true,
                dir: None,
                provider_key: identity.provider_key,
            });
            if state.active_account.is_none() {
                state.active_account = Some(acc.id.clone());
                state.active_workspace = Some(ws_id);
            }
            return true;
        }

        let existing_ids: Vec<&str> = state.accounts.iter().map(|a| a.id.as_str()).collect();
        let acc_id = unique_slug(&slugify_segment(&acc_name), &existing_ids);
        let ws_id = slugify_segment(&ws_name);
        state.accounts.push(AccountEntry {
            id: acc_id.clone(),
            name: acc_name,
            workspaces: vec![WorkspaceEntry {
                id: ws_id.clone(),
                name: ws_name,
                native: true,
                dir: None,
                provider_key: identity.provider_key,
            }],
        });
        if state.active_account.is_none() {
            state.active_account = Some(acc_id);
            state.active_workspace = Some(ws_id);
        }
        true
    }

    /// Finds the exact `(account_id, workspace_id)` matching a detected identity without ever
    /// misattributing credentials across accounts or workspaces.
    pub fn find_workspace_for_identity(
        &self,
        tool: ManagedAiTool,
        identity: &DetectedIdentity,
    ) -> Option<(String, String)> {
        let state = self.app_state(tool)?;

        // 1. Exact upstream provider_key match (unambiguous across personal & team workspaces).
        if let Some(ref key) = identity.provider_key {
            for acc in &state.accounts {
                if let Some(ws) = acc
                    .workspaces
                    .iter()
                    .find(|w| w.provider_key.as_deref() == Some(key.as_str()))
                {
                    return Some((acc.id.clone(), ws.id.clone()));
                }
            }
        }

        // 2. Legacy backfill match: only match a workspace that has NO conflicting provider_key
        //    under the same account email/name.
        let acc = state
            .accounts
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&identity.account_name))?;

        if let Some(ref ws_name) = identity.workspace_name {
            if let Some(ws) = acc.workspaces.iter().find(|w| {
                w.provider_key.is_none()
                    && (w.name.eq_ignore_ascii_case(ws_name) || w.id.eq_ignore_ascii_case(ws_name))
            }) {
                return Some((acc.id.clone(), ws.id.clone()));
            }
        } else {
            let unkeyed: Vec<&WorkspaceEntry> = acc
                .workspaces
                .iter()
                .filter(|w| w.provider_key.is_none())
                .collect();
            if unkeyed.len() == 1 {
                return Some((acc.id.clone(), unkeyed[0].id.clone()));
            }
        }
        None
    }

    /// Registers a freshly logged-in staging profile directory using its auto-detected account
    /// and workspace identity (zero manual user typing required).
    pub fn register_detected_profile(
        &mut self,
        tool: ManagedAiTool,
        dir: String,
        identity: DetectedIdentity,
        hint_account_id: Option<&str>,
        set_as_active: bool,
    ) -> DomainResult<(String, String)> {
        let state = self.app_state_mut(tool);

        // Locate existing account by detected name, matching provider_key, or hint_account_id
        // when the detected account name is generic.
        let clean_acc_name = validate_display_name(&identity.account_name)?;
        let is_generic_name = clean_acc_name.to_ascii_lowercase().starts_with("account ");

        let acc_idx = state
            .accounts
            .iter()
            .position(|a| a.name.eq_ignore_ascii_case(&clean_acc_name))
            .or_else(|| {
                if is_generic_name {
                    hint_account_id
                        .and_then(|hid| state.accounts.iter().position(|a| a.id == hid))
                } else {
                    None
                }
            });

        let acc_idx = match acc_idx {
            Some(idx) => idx,
            None => {
                let existing_ids: Vec<&str> =
                    state.accounts.iter().map(|a| a.id.as_str()).collect();
                let acc_id = unique_slug(&slugify_segment(&clean_acc_name), &existing_ids);
                state.accounts.push(AccountEntry {
                    id: acc_id,
                    name: clean_acc_name,
                    workspaces: Vec::new(),
                });
                state.accounts.len() - 1
            }
        };

        let acc = &mut state.accounts[acc_idx];

        // Deduplicate if this exact staging directory or upstream provider_key is already registered.
        if let Some(existing_ws) = acc
            .workspaces
            .iter_mut()
            .find(|w| w.dir.as_deref() == Some(dir.as_str()))
        {
            if let Some(ref key) = identity.provider_key {
                existing_ws.provider_key = Some(key.clone());
            }
            let pair = (acc.id.clone(), existing_ws.id.clone());
            if set_as_active {
                state.active_account = Some(pair.0.clone());
                state.active_workspace = Some(pair.1.clone());
            }
            return Ok(pair);
        }

        if let Some(ref key) = identity.provider_key {
            if let Some(existing_ws) = acc.workspaces.iter_mut().find(|w| {
                (tool.uses_auth_only_swap() || !w.native)
                    && w.provider_key.as_deref() == Some(key.as_str())
            }) {
                if existing_ws.dir.is_none() || !tool.uses_auth_only_swap() {
                    existing_ws.dir = Some(dir);
                }
                if tool.uses_auth_only_swap() {
                    existing_ws.native = false;
                }
                if let Some(ref ws_name) = identity.workspace_name {
                    if let Ok(clean) = validate_display_name(ws_name) {
                        existing_ws.name = clean;
                    }
                }
                let pair = (acc.id.clone(), existing_ws.id.clone());
                if set_as_active {
                    state.active_account = Some(pair.0.clone());
                    state.active_workspace = Some(pair.1.clone());
                }
                return Ok(pair);
            }
        }

        // Choose a clean, unique workspace display name.
        let desired_ws_name = match identity
            .workspace_name
            .as_deref()
            .and_then(|s| validate_display_name(s).ok())
        {
            Some(name)
                if !acc
                    .workspaces
                    .iter()
                    .any(|w| w.name.eq_ignore_ascii_case(&name)) =>
            {
                name
            }
            _ => {
                if !acc
                    .workspaces
                    .iter()
                    .any(|w| w.name.eq_ignore_ascii_case(DEFAULT_WORKSPACE_NAME))
                {
                    DEFAULT_WORKSPACE_NAME.to_string()
                } else {
                    let mut n = 1usize;
                    loop {
                        let cand = format!("workspace {n}");
                        if !acc
                            .workspaces
                            .iter()
                            .any(|w| w.name.eq_ignore_ascii_case(&cand))
                        {
                            break cand;
                        }
                        n += 1;
                    }
                }
            }
        };

        let existing_ws_ids: Vec<&str> = acc.workspaces.iter().map(|w| w.id.as_str()).collect();
        let ws_id = unique_slug(&slugify_segment(&desired_ws_name), &existing_ws_ids);
        acc.workspaces.push(WorkspaceEntry {
            id: ws_id.clone(),
            name: desired_ws_name,
            native: false,
            dir: Some(dir),
            provider_key: identity.provider_key,
        });
        let pair = (acc.id.clone(), ws_id);
        if set_as_active {
            state.active_account = Some(pair.0.clone());
            state.active_workspace = Some(pair.1.clone());
        }
        Ok(pair)
    }

    /// Generates the next unused generic fallback account name (`account 1`, `account 2`, ...).
    pub fn next_fallback_account_name(&self, tool: ManagedAiTool) -> String {
        let accounts = self
            .app_state(tool)
            .map(|s| s.accounts.as_slice())
            .unwrap_or(&[]);
        let mut n = 1usize;
        loop {
            let cand = format!("account {n}");
            if !accounts.iter().any(|a| a.name.eq_ignore_ascii_case(&cand)) {
                return cand;
            }
            n += 1;
        }
    }

    /// Adds an account with an initial `personal` workspace (or returns an existing match).
    /// Zero hardcoded limit on account count.
    pub fn add_account(&mut self, tool: ManagedAiTool, raw_name: &str) -> DomainResult<String> {
        let name = validate_display_name(raw_name)?;
        let state = self.app_state_mut(tool);
        if let Some(existing) = state
            .accounts
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&name) || a.id.eq_ignore_ascii_case(&name))
        {
            return Ok(existing.id.clone());
        }
        let existing_ids: Vec<&str> = state.accounts.iter().map(|a| a.id.as_str()).collect();
        let id = unique_slug(&slugify_segment(&name), &existing_ids);
        state.accounts.push(AccountEntry {
            id: id.clone(),
            name,
            workspaces: vec![WorkspaceEntry {
                id: DEFAULT_WORKSPACE_NAME.to_string(),
                name: DEFAULT_WORKSPACE_NAME.to_string(),
                native: false,
                dir: None,
                provider_key: None,
            }],
        });
        Ok(id)
    }

    /// Adds a workspace under an existing account (or returns an existing match).
    /// Zero hardcoded limit on workspace count.
    pub fn add_workspace(
        &mut self,
        tool: ManagedAiTool,
        account_query: &str,
        raw_workspace_name: &str,
    ) -> DomainResult<(String, String)> {
        let ws_name = validate_display_name(raw_workspace_name)?;
        let state = self.app_state_mut(tool);
        let acc = state
            .accounts
            .iter_mut()
            .find(|a| {
                a.id.eq_ignore_ascii_case(account_query)
                    || a.name.eq_ignore_ascii_case(account_query)
            })
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "{}: akun `{account_query}` tidak ditemukan",
                    tool.id()
                ))
            })?;
        if let Some(existing) = acc.workspaces.iter().find(|w| {
            w.name.eq_ignore_ascii_case(&ws_name) || w.id.eq_ignore_ascii_case(&ws_name)
        }) {
            return Ok((acc.id.clone(), existing.id.clone()));
        }
        let existing_ids: Vec<&str> = acc.workspaces.iter().map(|w| w.id.as_str()).collect();
        let ws_id = unique_slug(&slugify_segment(&ws_name), &existing_ids);
        acc.workspaces.push(WorkspaceEntry {
            id: ws_id.clone(),
            name: ws_name,
            native: false,
            dir: None,
            provider_key: None,
        });
        Ok((acc.id.clone(), ws_id))
    }

    /// Resolves `(account_query, workspace_query)` by exact ID or case-insensitive display name
    /// and marks it as the active profile for `tool`.
    pub fn set_active(
        &mut self,
        tool: ManagedAiTool,
        account_query: &str,
        workspace_query: &str,
    ) -> DomainResult<(String, String)> {
        let state = self.app_state_mut(tool);
        let acc = state
            .accounts
            .iter()
            .find(|a| {
                a.id.eq_ignore_ascii_case(account_query)
                    || a.name.eq_ignore_ascii_case(account_query)
            })
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "{}: akun `{account_query}` tidak ditemukan",
                    tool.id()
                ))
            })?;
        let ws = acc
            .workspaces
            .iter()
            .find(|w| {
                w.id.eq_ignore_ascii_case(workspace_query)
                    || w.name.eq_ignore_ascii_case(workspace_query)
            })
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "{}: workspace `{workspace_query}` tidak ditemukan di akun `{}`",
                    tool.id(),
                    acc.name
                ))
            })?;
        let acc_id = acc.id.clone();
        let ws_id = ws.id.clone();
        state.active_account = Some(acc_id.clone());
        state.active_workspace = Some(ws_id.clone());
        Ok((acc_id, ws_id))
    }

    /// Returns the currently active `(AccountEntry, WorkspaceEntry)` for `tool`, if valid.
    pub fn active_profile(&self, tool: ManagedAiTool) -> Option<(&AccountEntry, &WorkspaceEntry)> {
        let state = self.app_state(tool)?;
        let acc_id = state.active_account.as_deref()?;
        let ws_id = state.active_workspace.as_deref()?;
        let acc = state.accounts.iter().find(|a| a.id == acc_id)?;
        let ws = acc.workspaces.iter().find(|w| w.id == ws_id)?;
        Some((acc, ws))
    }

    /// Removes an account (all its workspaces) or a single workspace from `tool`.
    /// Returns the removed `(account_id, Option<workspace_id>)` for optional disk cleanup.
    pub fn remove_entry(
        &mut self,
        tool: ManagedAiTool,
        account_query: &str,
        workspace_query: Option<&str>,
    ) -> DomainResult<(String, Option<String>)> {
        let state = self.app_state_mut(tool);
        let acc_idx = state
            .accounts
            .iter()
            .position(|a| {
                a.id.eq_ignore_ascii_case(account_query)
                    || a.name.eq_ignore_ascii_case(account_query)
            })
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "{}: akun `{account_query}` tidak ditemukan",
                    tool.id()
                ))
            })?;
        let acc_id = state.accounts[acc_idx].id.clone();
        if let Some(ws_q) = workspace_query {
            let acc = &mut state.accounts[acc_idx];
            let ws_idx = acc
                .workspaces
                .iter()
                .position(|w| w.id.eq_ignore_ascii_case(ws_q) || w.name.eq_ignore_ascii_case(ws_q))
                .ok_or_else(|| {
                    DomainError::NotFound(format!(
                        "{}: workspace `{ws_q}` tidak ditemukan di akun `{}`",
                        tool.id(),
                        acc.name
                    ))
                })?;
            let ws_id = acc.workspaces.remove(ws_idx).id;
            if state.active_account.as_deref() == Some(acc_id.as_str())
                && state.active_workspace.as_deref() == Some(ws_id.as_str())
            {
                state.active_workspace = state.accounts[acc_idx]
                    .workspaces
                    .first()
                    .map(|w| w.id.clone());
                if state.active_workspace.is_none() {
                    state.active_account = None;
                }
            }
            if state.accounts[acc_idx].workspaces.is_empty() {
                state.accounts.remove(acc_idx);
            }
            Ok((acc_id, Some(ws_id)))
        } else {
            state.accounts.remove(acc_idx);
            if state.active_account.as_deref() == Some(acc_id.as_str()) {
                state.active_account = None;
                state.active_workspace = None;
            }
            Ok((acc_id, None))
        }
    }

    /// Renames an account or workspace display label while preserving its directory `id`.
    pub fn rename_entry(
        &mut self,
        tool: ManagedAiTool,
        account_query: &str,
        workspace_query: Option<&str>,
        new_name_raw: &str,
    ) -> DomainResult<()> {
        let new_name = validate_display_name(new_name_raw)?;
        let state = self.app_state_mut(tool);
        let acc = state
            .accounts
            .iter_mut()
            .find(|a| {
                a.id.eq_ignore_ascii_case(account_query)
                    || a.name.eq_ignore_ascii_case(account_query)
            })
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "{}: akun `{account_query}` tidak ditemukan",
                    tool.id()
                ))
            })?;
        if let Some(ws_q) = workspace_query {
            let ws = acc
                .workspaces
                .iter_mut()
                .find(|w| w.id.eq_ignore_ascii_case(ws_q) || w.name.eq_ignore_ascii_case(ws_q))
                .ok_or_else(|| {
                    DomainError::NotFound(format!(
                        "{}: workspace `{ws_q}` tidak ditemukan di akun `{}`",
                        tool.id(),
                        acc.name
                    ))
                })?;
            ws.name = new_name;
        } else {
            acc.name = new_name;
        }
        Ok(())
    }

    pub fn profile_count(&self, tool: ManagedAiTool) -> usize {
        self.app_state(tool)
            .map(|s| s.accounts.iter().map(|a| a.workspaces.len()).sum())
            .unwrap_or(0)
    }
}

/// Returns the isolated data directory for a non-native `(tool, account_id, workspace_id)` profile.
pub fn profile_data_dir(
    data_home: &Path,
    tool: ManagedAiTool,
    account_id: &str,
    workspace_id: &str,
) -> PathBuf {
    data_home
        .join("arch-blueprint")
        .join("ai-profiles")
        .join(tool.id())
        .join(account_id)
        .join(workspace_id)
}

/// Resolves the actual on-disk directory for a workspace entry (respecting stable `dir` slots).
pub fn profile_data_dir_for_workspace(
    data_home: &Path,
    tool: ManagedAiTool,
    account_id: &str,
    ws: &WorkspaceEntry,
) -> PathBuf {
    if let Some(rel) = &ws.dir {
        data_home
            .join("arch-blueprint")
            .join("ai-profiles")
            .join(tool.id())
            .join(rel)
    } else {
        profile_data_dir(data_home, tool, account_id, &ws.id)
    }
}

/// Pure-Rust RFC 4648 base64url decoder (with or without `=` padding) for JWT payload inspection.
pub fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            b'=' => continue,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// Decodes the UTF-8 JSON payload segment of a `header.payload.signature` JWT without touching
/// or logging any secret signature bytes.
pub fn decode_jwt_payload_str(jwt: &str) -> Option<String> {
    let mut parts = jwt.split('.');
    let _header = parts.next()?;
    let payload_b64 = parts.next()?;
    let _sig = parts.next()?;
    let bytes = base64url_decode(payload_b64)?;
    String::from_utf8(bytes).ok()
}

/// Non-reversible 64-bit FNV-1a hex fingerprint used to distinguish opaque credentials
/// (such as multiple OpenAI API keys) without storing any secret bytes in `ai-profiles.json`.
pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchIsolation {
    pub prepend_args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub required_dirs: Vec<PathBuf>,
}

fn has_flag(args: &[String], flag: &str) -> bool {
    let prefix = format!("{flag}=");
    args.iter().any(|a| a == flag || a.starts_with(&prefix))
}

/// Computes exact per-tool launch arguments and environment variables for a selected profile.
///
/// Architectural principle: **Shared by default, isolated only when required.**
/// - CLIs (`codex`, `claude`, `agy`, `qwen`) use Auth-Only Swap inside their single shared native
///   working directory, so no home-directory override flags/env vars are emitted.
/// - Desktop apps (`gpt`, `claude-desktop`, `antigravity`, `traycer`) isolate only the minimal
///   Electron/runtime account-bound paths required by their native single-instance/cookie stores,
///   while adapters symlink non-account-bound config/skills/MCPs back to the shared native paths.
pub fn build_isolation_spec(
    tool: ManagedAiTool,
    profile_dir: &Path,
    native: bool,
    account_id: &str,
    workspace_id: &str,
    forwarded_args: &[String],
) -> LaunchIsolation {
    let slot_name = format!("{account_id}--{workspace_id}");
    build_isolation_spec_for_slot(tool, profile_dir, native, &slot_name, forwarded_args)
}

/// Variant of `build_isolation_spec` accepting a stable directory slot key (used for both
/// registered workspaces and fresh `add another` staging profiles).
pub fn build_isolation_spec_for_slot(
    tool: ManagedAiTool,
    profile_dir: &Path,
    native: bool,
    _slot_name: &str,
    forwarded_args: &[String],
) -> LaunchIsolation {
    let mut env = vec![(PROFILE_APPLIED_ENV.to_string(), "1".to_string())];

    // CLIs run in their single shared native working directory; only auth files are swapped.
    if tool.uses_auth_only_swap() {
        if tool == ManagedAiTool::Agy {
            env.push((
                "AGY_CLI_FORCE_FILE_TOKEN_STORAGE".to_string(),
                "1".to_string(),
            ));
        }
        return LaunchIsolation {
            prepend_args: Vec::new(),
            env,
            required_dirs: Vec::new(),
        };
    }

    if native {
        return LaunchIsolation {
            prepend_args: Vec::new(),
            env,
            required_dirs: Vec::new(),
        };
    }

    let mut prepend_args = Vec::new();
    let mut required_dirs = vec![profile_dir.to_path_buf()];

    match tool {
        ManagedAiTool::Gpt => {
            let user_data = profile_dir.join("user-data");
            let codex_home = profile_dir.join("codex-home");
            required_dirs.push(user_data.clone());
            required_dirs.push(codex_home.clone());
            let ud_s = user_data.to_string_lossy().into_owned();
            if !has_flag(forwarded_args, "--user-data-dir") {
                prepend_args.push(format!("--user-data-dir={ud_s}"));
            }
            env.push(("CODEX_ELECTRON_USER_DATA_PATH".to_string(), ud_s));
            env.push((
                "CODEX_HOME".to_string(),
                codex_home.to_string_lossy().into_owned(),
            ));
        }
        ManagedAiTool::ClaudeDesktop => {
            let user_data = profile_dir.join("user-data");
            let claude_cfg = profile_dir.join("claude-config");
            required_dirs.push(user_data.clone());
            required_dirs.push(claude_cfg.clone());
            if !has_flag(forwarded_args, "--user-data-dir") {
                prepend_args.push(format!("--user-data-dir={}", user_data.display()));
            }
            env.push((
                "CLAUDE_CONFIG_DIR".to_string(),
                claude_cfg.to_string_lossy().into_owned(),
            ));
        }
        ManagedAiTool::Antigravity => {
            let user_data = profile_dir.join("user-data");
            let xdg_cfg = profile_dir.join("xdg-config");
            let gemini_dir = profile_dir.join("gemini-dir");
            required_dirs.push(user_data.clone());
            required_dirs.push(xdg_cfg.clone());
            required_dirs.push(gemini_dir.clone());
            if !has_flag(forwarded_args, "--user-data-dir") {
                prepend_args.push(format!("--user-data-dir={}", user_data.display()));
            }
            env.push((
                "XDG_CONFIG_HOME".to_string(),
                xdg_cfg.to_string_lossy().into_owned(),
            ));
            env.push((
                "ANTIGRAVITY_GEMINI_DIR".to_string(),
                gemini_dir.to_string_lossy().into_owned(),
            ));
            env.push((
                "AGY_CLI_FORCE_FILE_TOKEN_STORAGE".to_string(),
                "1".to_string(),
            ));
        }
        ManagedAiTool::Traycer => {
            let user_data = profile_dir.join("user-data");
            required_dirs.push(user_data.clone());
            if !has_flag(forwarded_args, "--user-data-dir") {
                prepend_args.push(format!("--user-data-dir={}", user_data.display()));
            }
        }
        ManagedAiTool::Codex
        | ManagedAiTool::Claude
        | ManagedAiTool::Agy
        | ManagedAiTool::Qwen => unreachable!("handled by uses_auth_only_swap"),
    }

    LaunchIsolation {
        prepend_args,
        env,
        required_dirs,
    }
}

/// Preserves the existing Arch Blueprint rule (`bash-init.bash`): a home-launched interactive
/// Codex session defaults to `--sandbox workspace-write --cd $HOME/projects`, while explicit
/// working directories and non-session utility subcommands stay untouched.
pub fn codex_should_inject_projects_cd(cwd: &Path, home: &Path, args: &[String]) -> bool {
    if cwd != home {
        return false;
    }
    if args.iter().any(|a| {
        matches!(a.as_str(), "-C" | "--cd" | "-s" | "--sandbox")
            || a.starts_with("--cd=")
            || a.starts_with("--sandbox=")
    }) {
        return false;
    }
    if let Some(first) = args.first().map(String::as_str) {
        if matches!(
            first,
            "-h" | "--help"
                | "-V"
                | "--version"
                | "help"
                | "login"
                | "logout"
                | "mcp"
                | "plugin"
                | "app-server"
                | "remote-control"
                | "completion"
                | "update"
                | "doctor"
                | "sandbox"
                | "debug"
                | "features"
                | "exec-server"
                | "migrate-rollouts"
                | "migrate-nfs-db"
        ) {
            return false;
        }
    }
    true
}

pub fn format_desktop_tool_help(command: &str, tool: ManagedAiTool) -> String {
    format!(
        "{command} [args...]        Jalankan {} dengan akun & workspace terakhir aktif\n\
         {command} -user [args...]  Pilih akun & workspace (atau `add another`), lalu jalankan\n\
         Panduan lengkap: ai help | ai profile help\n",
        tool.id()
    )
}

pub const AI_PROFILE_HELP: &str = "\
AI Account & Workspace Switcher (Arch Blueprint)

CARA PAKAI:
  <app> -user     Pilih akun & workspace interaktif (`add another` langsung login & deteksi otomatis)
  <app>           Jalankan aplikasi dengan akun & workspace terakhir aktif

APLIKASI:
  CLI (1 shared environment, hanya tukar kredensial akun):
    codex, claude, agy, qwen
  Desktop (isolasi sesi login minimal, config/skill/MCP tetap shared):
    gpt, chatgpt, claude-desktop, antigravity, traycer

KELOLA PROFIL (OPSIONAL):
  ai profile [status]                          Lihat profil aktif tiap aplikasi AI
  ai profile list [app]                        Daftar akun, workspace, dan total profil
  ai profile add <app> <account> [workspace]   Tambah slot profil manual
  ai profile use <app> <account> [workspace]   Aktifkan profil tanpa membuka aplikasi
  ai profile rename <app> <acc> [ws] <nama>    Ubah nama tampilan akun/workspace
  ai profile rm <app> <acc> [ws] [--purge]     Hapus profil (--purge hapus vault kredensial/sesi profil; config bersama tetap utuh)\n";
