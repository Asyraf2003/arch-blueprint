use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectedApp {
    Brave,
    Chromium,
    Firefox,
    Spotify,
    Telegram,
    ZapFast,
    ChatGpt,
}

impl ProtectedApp {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "brave" => Some(Self::Brave),
            "chromium" => Some(Self::Chromium),
            "firefox" => Some(Self::Firefox),
            "spotify" => Some(Self::Spotify),
            "telegram" => Some(Self::Telegram),
            "zapfast" => Some(Self::ZapFast),
            "chatgpt" => Some(Self::ChatGpt),
            _ => None,
        }
    }

    pub fn lifecycle_scope(self) -> &'static str {
        match self {
            Self::Brave => "brave",
            Self::ZapFast => "zapfast",
            Self::Chromium => "chromium",
            Self::Firefox => "firefox",
            Self::Spotify => "spotify",
            Self::Telegram => "telegram",
            Self::ChatGpt => "chatgpt",
        }
    }

    pub fn command(self) -> &'static [&'static str] {
        match self {
            Self::Brave => &["/usr/bin/brave", "--password-store=basic"],
            Self::Chromium => &["/usr/bin/chromium", "--password-store=basic"],
            Self::Firefox => &["/usr/bin/firefox"],
            Self::Spotify => &["/usr/bin/spotify-launcher"],
            Self::Telegram => &["/usr/bin/Telegram"],
            Self::ZapFast => &["/usr/bin/zapfast"],
            Self::ChatGpt => &["/usr/bin/chatgpt"],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecureLaunchAction {
    Help,
    Launch(ProtectedApp),
    PromptDelegate(Vec<String>),
}

pub fn parse_secure_launch_args(args: &[String]) -> DomainResult<SecureLaunchAction> {
    let Some(first) = args.first().map(String::as_str) else {
        return Err(DomainError::InvalidArgument(
            "Usage: secure-launch {brave|chromium|firefox|spotify|telegram|zapfast|chatgpt}".into(),
        ));
    };
    match first {
        "-h" | "--help" | "help" => Ok(SecureLaunchAction::Help),
        "_prompt" => Ok(SecureLaunchAction::PromptDelegate(args.to_vec())),
        other => ProtectedApp::parse(other)
            .map(SecureLaunchAction::Launch)
            .ok_or_else(|| {
                DomainError::InvalidArgument(format!("secure-launch: unknown app `{other}`"))
            }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HowdyAction {
    Help,
    Status,
    On,
    Off,
    SetDisabledInternal(bool),
    Passthrough(Vec<String>),
}

pub fn parse_howdy_args(args: &[String]) -> HowdyAction {
    match args.first().map(String::as_str) {
        None | Some("status") if args.len() <= 1 => HowdyAction::Status,
        Some("-h" | "--help" | "help") if args.len() == 1 => HowdyAction::Help,
        Some("on" | "enable") if args.len() == 1 => HowdyAction::On,
        Some("off" | "disable") if args.len() == 1 => HowdyAction::Off,
        Some("_set-disabled") if args.len() == 2 => match args[1].as_str() {
            "true" => HowdyAction::SetDisabledInternal(true),
            "false" => HowdyAction::SetDisabledInternal(false),
            _ => HowdyAction::Passthrough(args.to_vec()),
        },
        _ => HowdyAction::Passthrough(args.to_vec()),
    }
}

pub fn is_howdy_disabled(config_ini: &str) -> bool {
    for line in config_ini.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim().eq_ignore_ascii_case("disabled")
                && v.trim().eq_ignore_ascii_case("true")
            {
                return true;
            }
        }
    }
    false
}

/// Update `disabled = true|false` in Howdy's INI config while preserving comments and formatting.
pub fn set_howdy_disabled_in_ini(config_ini: &str, disabled: bool) -> String {
    let val = if disabled { "true" } else { "false" };
    let replacement_line = format!("disabled = {val}");
    let mut out_lines: Vec<String> = Vec::new();
    let mut replaced = false;
    let mut core_insert_idx: Option<usize> = None;

    for line in config_ini.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let section = trimmed[1..trimmed.len() - 1].trim();
            out_lines.push(line.to_string());
            if section.eq_ignore_ascii_case("core") && core_insert_idx.is_none() {
                core_insert_idx = Some(out_lines.len());
            }
            continue;
        }
        if !trimmed.starts_with('#') && !trimmed.starts_with(';') {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("disabled") {
                    if !replaced {
                        out_lines.push(replacement_line.clone());
                        replaced = true;
                    }
                    continue;
                }
            }
        }
        out_lines.push(line.to_string());
    }

    if !replaced {
        if let Some(idx) = core_insert_idx {
            out_lines.insert(idx, replacement_line);
        } else {
            if !out_lines.is_empty() && !out_lines.last().map(|s| s.is_empty()).unwrap_or(true) {
                out_lines.push(String::new());
            }
            out_lines.push("[core]".to_string());
            out_lines.push(replacement_line);
        }
    }

    let mut out = out_lines.join("\n");
    out.push('\n');
    out
}

pub const FACE_FAIL_ROOT_PROMPT: &str = "Face not recognized. Enter root password: ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthPromptContext {
    /// Triggered while the desktop is awake (e.g. `secure-launch`, `hp`).
    /// Fullscreen CLI covers the screen, keeps audio/background running,
    /// and can be dismissed with Esc or Alt+F4.
    AwakeAppTrigger,
    /// Compositor-enforced lock from sleep/idle/manual lock (`zenbook-lock`).
    /// Blocks all shortcuts; Esc only clears typed characters and cannot dismiss.
    SleepOrScreenLock,
}

impl AuthPromptContext {
    pub fn allows_dismiss_shortcuts(self) -> bool {
        matches!(self, Self::AwakeAppTrigger)
    }

    pub fn blocks_all_shortcuts(self) -> bool {
        matches!(self, Self::SleepOrScreenLock)
    }
}

pub const HOWDY_HELP: &str = "\
howdy [status|on|off|help|<subcommand>]
Kontrol cepat Howdy IR face scan pada PAM (/etc/howdy/config.ini):
  howdy [status]   Tampilkan status Howdy (ON/OFF)
  howdy off        Matikan face scan seketika (semua autentikasi fallback ke password root)
  howdy on         Aktifkan kembali face scan (wajib verifikasi password root)
  howdy <lainnya>  Diteruskan ke /usr/bin/howdy (mis. list, test, add, config)\n";

pub const SECURE_LAUNCH_HELP: &str = "\
secure-launch {brave|chromium|firefox|spotify|telegram|zapfast|chatgpt}
Launcher aplikasi dengan autentikasi native. Guest memakai profil sendiri; operator memakai Howdy IR dengan fallback CLI layar penuh password root (audio tetap berjalan, dapat dibatalkan dengan Esc atau Alt+F4).
Jalankan hanya nama aplikasi yang tersedia pada PC.\n";

pub const LOCK_HELP: &str = "\
zenbook-lock [status|lock|daemon]
Kunci layar native (systemd-logind sleep inhibitor, Wayland ext-session-lock-v1 / X11 DPMS lock, blokir semua shortcut, Howdy IR face scan, fallback password root tanpa Esc/Alt+F4).\n";
