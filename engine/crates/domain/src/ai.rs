use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PcMode {
    Ai,
    Default,
}

impl PcMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "ai" => Some(Self::Ai),
            "off" | "default" => Some(Self::Default),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ai => "ai",
            Self::Default => "default",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiApp {
    Claude,
    Antigravity,
    Gpt,
    Traycer,
}

impl AiApp {
    pub const ALL: [AiApp; 4] = [
        AiApp::Claude,
        AiApp::Antigravity,
        AiApp::Gpt,
        AiApp::Traycer,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Antigravity => "Antigravity",
            Self::Gpt => "GPT",
            Self::Traycer => "Traycer",
        }
    }
}

pub fn shortcut_label(feature: &str) -> Option<&'static str> {
    match feature {
        "kamera" => Some("Kamera AI"),
        "audio" | "mic" => Some("Mic AI"),
        "tuning" => Some("Audio AI (tuning/spatial)"),
        "teks" => Some("Teks audio"),
        "wallpaper" => Some("Wallpaper"),
        "bluetooth" => Some("Bluetooth"),
        "baca" => Some("Baca"),
        "hp" => Some("HP (KDE + Wi-Fi)"),
        "hotspot" => Some("Hotspot"),
        "server" => Some("Dev stack"),
        "malam" => Some("Night Light"),
        "kbd" => Some("Keyboard AUTO"),
        "fokus" => Some("Fokus"),
        "sync" => Some("Drive Sync"),
        "vpn" => Some("VPN"),
        "pc" => Some("Mode PC"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiLauncherAction {
    Help,
    Check,
    Interactive,
}

pub fn parse_ai_launcher_args(args: &[String]) -> DomainResult<AiLauncherAction> {
    match args.first().map(String::as_str) {
        None => Ok(AiLauncherAction::Interactive),
        Some("-h" | "--help" | "help") => Ok(AiLauncherAction::Help),
        Some("--check") if args.len() == 1 => Ok(AiLauncherAction::Check),
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "ai-launcher: unknown argument `{other}` (use `--check` or run interactively)"
        ))),
    }
}

pub const PC_HELP: &str = "\
pc
pc ai
pc ai off
pc wifi {status|on|off}
pc sync {status|on|off}
pc vault {status|on|off}
Lihat atau pilih mode fitur. Perubahan mode mengendalikan owner native; tidak menghapus aplikasi, model, atau login.\n";

pub const AI_LAUNCHER_HELP: &str = "\
ai-launcher [--check]
Pilih aplikasi AI memakai panah dan Enter; Esc membatalkan. Tidak menyimpan kredensial.\n";

pub const SHORTCUT_HELP: &str = "\
zenbook-shortcut {kamera|audio|mic|tuning|teks|wallpaper|bluetooth|baca|hp|hotspot|server|malam|kbd|fokus|sync|vpn|pc}
Mic AI: ANC percakapan. Audio AI: tuning/spatial EasyEffects.
Binding keyboard aktif: helpme shortcuts.\n";
