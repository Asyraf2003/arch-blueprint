use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectedApp {
    Brave,
    Chromium,
    Spotify,
    Telegram,
    WhatsApp,
    ChatGpt,
}

impl ProtectedApp {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "brave" => Some(Self::Brave),
            "chromium" => Some(Self::Chromium),
            "spotify" => Some(Self::Spotify),
            "telegram" => Some(Self::Telegram),
            "whatsapp" => Some(Self::WhatsApp),
            "chatgpt" => Some(Self::ChatGpt),
            _ => None,
        }
    }

    pub fn lifecycle_scope(self) -> &'static str {
        match self {
            Self::Brave | Self::WhatsApp => "brave",
            Self::Chromium => "chromium",
            Self::Spotify => "spotify",
            Self::Telegram => "telegram",
            Self::ChatGpt => "chatgpt",
        }
    }

    pub fn command(self) -> &'static [&'static str] {
        match self {
            Self::Brave => &["/usr/bin/brave", "--password-store=basic", "--use-angle=vulkan"],
            Self::Chromium => &["/usr/bin/chromium", "--password-store=basic"],
            Self::Spotify => &["/usr/bin/spotify-launcher"],
            Self::Telegram => &["/usr/bin/Telegram"],
            Self::WhatsApp => &[
                "/usr/bin/brave",
                "--password-store=basic",
                "--app=https://web.whatsapp.com/",
            ],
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
            "Usage: secure-launch {brave|chromium|spotify|telegram|whatsapp|chatgpt}".into(),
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

pub const SECURE_LAUNCH_HELP: &str = "\
secure-launch {brave|chromium|spotify|telegram|whatsapp|chatgpt}
Launcher aplikasi dengan autentikasi native. Guest memakai profil sendiri; operator memakai PAM/IR dengan fallback password.
Jalankan hanya nama aplikasi yang tersedia pada PC.\n";

pub const LOCK_HELP: &str = "\
zenbook-lock [status|lock|daemon]
Kunci layar native (systemd-logind sleep inhibitor, X11 DPMS idle lock, Howdy IR face scan, fallback password Alacritty).\n";
