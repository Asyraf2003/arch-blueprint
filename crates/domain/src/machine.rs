use std::fmt;

/// Every operational boundary owned by the Arch Blueprint machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DomainId {
    Helpme,
    Maintenance,
    Power,
    Display,
    Audio,
    Network,
    Security,
    Ai,
    Phone,
    Sync,
    Dev,
    Guest,
}

impl DomainId {
    pub const ALL: &'static [DomainId] = &[
        DomainId::Helpme,
        DomainId::Maintenance,
        DomainId::Power,
        DomainId::Display,
        DomainId::Audio,
        DomainId::Network,
        DomainId::Security,
        DomainId::Ai,
        DomainId::Phone,
        DomainId::Sync,
        DomainId::Dev,
        DomainId::Guest,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Helpme => "helpme",
            Self::Maintenance => "maintenance",
            Self::Power => "power",
            Self::Display => "display",
            Self::Audio => "audio",
            Self::Network => "network",
            Self::Security => "security",
            Self::Ai => "ai",
            Self::Phone => "phone",
            Self::Sync => "sync",
            Self::Dev => "dev",
            Self::Guest => "guest",
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        match input {
            "helpme" => Some(Self::Helpme),
            "maintenance" | "update" | "update-pc" | "clean" | "clean-pc" | "info" | "info-pc"
            | "ram-audit" | "laptop-hardware-snapshot" | "hostname" => {
                Some(Self::Maintenance)
            }
            "power" | "bat" | "epp" | "vram" => Some(Self::Power),
            "display" | "oled" | "oled-shift" | "layar" | "light" | "malam" | "baca" | "fokus"
            | "kbd" | "wp" | "zenbook-kbd-osd-watch"
            | "wayland-session-start" => {
                Some(Self::Display)
            }
            "audio" | "media" | "vol" | "mic" | "zenbook-osd" | "zenbook-f10" => {
                Some(Self::Audio)
            }
            "network" | "wifi" | "wifi-smart" | "wifi-portal" | "auto-portal" | "taskfirst"
            | "bt" | "hotspot" | "vpn" => Some(Self::Network),
            "security" | "zenbook-lock" | "secure-launch" | "howdy" | "boot" => {
                Some(Self::Security)
            }
            "ai" | "pc" | "pc-health" | "ai-launcher" | "ai-profile" | "app-lifecycle" | "ocr"
            | "zenbook-shortcut" | "copilot-mode-watch" | "emoji-sticky" | "emoji-picker"
            | "zenbook-captions" | "zenbook-camera" | "codex" | "claude" | "agy" | "gpt"
            | "chatgpt" | "claude-desktop" | "antigravity" | "traycer" | "qwen" => {
                Some(Self::Ai)
            }
            "phone" | "hp" | "hp-kde" | "hp-wireless" | "cast" | "kirim" | "terima" => {
                Some(Self::Phone)
            }
            "sync" | "ds" | "mypc-watch" | "mypc-sync" | "vaultwarden-backup" | "domain4" => {
                Some(Self::Sync)
            }
            "dev" | "maria" | "sai" | "dev-db" => Some(Self::Dev),
            "guest" | "guest-session" => Some(Self::Guest),
            _ => None,
        }
    }

    pub fn commands(self) -> &'static [&'static str] {
        match self {
            Self::Helpme => &["helpme"],
            Self::Maintenance => &[
                "update",
                "info",
                "clean",
                "ram-audit",
                "laptop-hardware-snapshot",
                "hostname",
            ],
            Self::Power => &["bat", "epp", "vram"],
            Self::Display => &[
                "oled",
                "oled-shift",
                "layar",
                "light",
                "malam",
                "baca",
                "fokus",
                "kbd",
                "wp",
                "zenbook-kbd-osd-watch",
                "wayland-session-start",
            ],
            Self::Audio => &["audio", "media", "vol", "mic", "zenbook-osd", "zenbook-f10"],
            Self::Network => &[
                "wifi",
                "wifi-smart",
                "wifi-portal",
                "auto-portal",
                "taskfirst",
                "bt",
                "hotspot",
                "vpn",
            ],
            Self::Security => &["zenbook-lock", "secure-launch", "howdy"],
            Self::Ai => &[
                "pc",
                "pc-health",
                "ai",
                "ai-launcher",
                "ai-profile",
                "app-lifecycle",
                "ocr",
                "zenbook-shortcut",
                "copilot-mode-watch",
                "emoji-sticky",
                "emoji-picker",
                "zenbook-captions",
                "zenbook-camera",
                "codex",
                "claude",
                "agy",
                "gpt",
                "chatgpt",
                "claude-desktop",
                "antigravity",
                "traycer",
                "qwen",
            ],
            Self::Phone => &["hp", "hp-kde", "hp-wireless", "cast", "kirim", "terima"],
            Self::Sync => &[
                "ds",
                "mypc-watch",
                "mypc-sync",
                "vaultwarden-backup",
                "domain4",
            ],
            Self::Dev => &["maria", "sai", "dev-db"],
            Self::Guest => &["guest", "guest-session"],
        }
    }
}

impl fmt::Display for DomainId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Hexagonal switch mode per domain boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterMode {
    /// Pure Rust native Linux implementation.
    Native,
    /// Isolated experimental Rust implementation.
    Experimental,
}

impl AdapterMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Experimental => "experimental",
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        match input {
            "native" => Some(Self::Native),
            "experimental" => Some(Self::Experimental),
            _ => None,
        }
    }
}

impl fmt::Display for AdapterMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capability {
    pub domain: DomainId,
    pub mode: AdapterMode,
    pub native_ready: bool,
    pub commands: &'static [&'static str],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainStatus {
    pub domain: DomainId,
    pub mode: AdapterMode,
    pub healthy: bool,
    pub summary: String,
}
