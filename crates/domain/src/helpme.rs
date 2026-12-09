use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpmeArea {
    All,
    Shortcuts,
    Commands,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutGroup {
    Copilot,
    LaptopKeys,
    AppsAndFeatures,
    WindowsAndDesktop,
}

impl ShortcutGroup {
    pub const ALL: &'static [ShortcutGroup] = &[
        ShortcutGroup::Copilot,
        ShortcutGroup::LaptopKeys,
        ShortcutGroup::AppsAndFeatures,
        ShortcutGroup::WindowsAndDesktop,
    ];

    pub fn heading(self) -> &'static str {
        match self {
            Self::Copilot => "COPILOT",
            Self::LaptopKeys => "TOMBOL LAPTOP",
            Self::AppsAndFeatures => "APLIKASI DAN FITUR",
            Self::WindowsAndDesktop => "JENDELA DAN DESKTOP",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawKeybind {
    pub key: String,
    pub actions: Vec<RawAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawAction {
    Execute {
        command: String,
    },
    GoToDesktop {
        to: String,
    },
    SendToDesktop {
        to: String,
    },
    MoveResizeTo {
        x: String,
        y: String,
        width: String,
        height: String,
    },
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutEntry {
    pub group: ShortcutGroup,
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideGroup {
    pub heading: &'static str,
    pub commands: &'static [&'static str],
}

pub const GUIDES: &[GuideGroup] = &[
    GuideGroup {
        heading: "PERAWATAN PC",
        commands: &[
            "update pc --help",
            "info pc --help",
            "clean pc --help",
            "blueprint logs --help",
            "pc help",
            "pc-health help",
        ],
    },
    GuideGroup {
        heading: "AUDIO DAN MIC",
        commands: &["media help", "audio help", "mic help", "vol help", "ai help"],
    },
    GuideGroup {
        heading: "KAMERA AI",
        commands: &[
            "ai kamera [on|off]",
            "ai bingkai [on|off]",
            "ai mata [on|off]",
            "ai help",
        ],
    },
    GuideGroup {
        heading: "JARINGAN",
        commands: &["wifi help", "bt help", "hotspot help", "vpn help"],
    },
    GuideGroup {
        heading: "SINKRONISASI DAN BACKUP",
        commands: &["ds help", "pc vault status", "pc help"],
    },
    GuideGroup {
        heading: "LAYAR DAN DAYA",
        commands: &[
            "bat help",
            "epp help",
            "vram help",
            "light help",
            "layar help",
            "oled help",
            "baca help",
            "fokus help",
            "kbd help",
            "malam help",
            "wp help",
            "zenbook-lock help",
        ],
    },
    GuideGroup {
        heading: "HP DAN FILE",
        commands: &["hp help", "cast help", "kirim help", "terima help", "ocr help"],
    },
    GuideGroup {
        heading: "DEVELOPER DAN APLIKASI",
        commands: &[
            "maria help",
            "sai help",
            "secure-launch help",
            "ai-launcher help",
            "app-lifecycle help",
            "nvim-help",
        ],
    },
];

fn laptop_key_label(part: &str) -> Option<&'static str> {
    // UM3406GA E26502 p40 physical legends + operator F9/F10 override.
    // Media next/previous/play-pause keys are absent on UM3406 and omitted.
    match part {
        "F21" | "XF86AudioMute" => Some("F1 (speaker bisu)"),
        "XF86AudioLowerVolume" => Some("F2 (volume −)"),
        "XF86AudioRaiseVolume" => Some("F3 (volume +)"),
        "XF86KbdBrightnessUp" | "XF86KbdBrightnessDown" => Some("F4 (lampu keyboard)"),
        "XF86MonBrightnessDown" => Some("F5 (kecerahan −)"),
        "XF86MonBrightnessUp" => Some("F6 (kecerahan +)"),
        "XF86Display" => Some("F7"),
        "XF86AudioMicMute" => Some("F9"),
        _ => None,
    }
}

fn modifier_or_key_name(part: &str) -> Option<&'static str> {
    match part {
        "W" => Some("Super"),
        "C" => Some("Ctrl"),
        "A" => Some("Alt"),
        "Mod5" => Some("Alt Gr"),
        "S" => Some("Shift"),
        "Return" => Some("Enter"),
        "space" => Some("Space"),
        "period" => Some("."),
        "plus" => Some("+"),
        "Left" => Some("←"),
        "Right" => Some("→"),
        "Up" => Some("↑"),
        "Down" => Some("↓"),
        "Escape" => Some("Esc"),
        "Print" => Some("PrtSc"),
        _ => None,
    }
}

pub fn format_key_label(alias: &str) -> String {
    let raw_parts: Vec<&str> = alias.split('-').collect();
    let has_mod3 = raw_parts.contains(&"Mod3");

    let parts: Vec<String> = if has_mod3 {
        // Copilot firmware supplies Super+Shift; operator presses Copilot only.
        let mut out = vec!["Copilot".to_string()];
        for part in raw_parts {
            if matches!(part, "W" | "S" | "Mod3") {
                continue;
            }
            out.push(format_single_part(part));
        }
        out
    } else {
        raw_parts.into_iter().map(format_single_part).collect()
    };

    parts.join(" + ")
}

fn format_single_part(part: &str) -> String {
    if let Some(label) = laptop_key_label(part) {
        return label.to_string();
    }
    if let Some(name) = modifier_or_key_name(part) {
        return name.to_string();
    }
    if part.len() == 1 {
        return part.to_uppercase();
    }
    part.to_string()
}

fn feature_label(name: &str) -> &'static str {
    match name {
        "kamera" => "Kamera AI",
        "audio" | "mic" => "Mic AI: saya + lawan bicara",
        "tuning" => "Audio AI (tuning/spatial)",
        "wallpaper" => "Wallpaper",
        "bluetooth" => "Bluetooth",
        "baca" => "Mode baca",
        "sync" => "Drive Sync",
        "hp" => "HP: KDE Connect (clipboard, notif, media, kontrol) + layar Wi-Fi",
        "hotspot" => "Hotspot",
        "malam" => "Warna malam",
        "server" => "Dev stack lokal (MariaDB, PostgreSQL, project dev)",
        "kbd" => "Lampu keyboard otomatis",
        "fokus" => "Fokus",
        "vpn" => "VPN",
        "media-prev" => "Media: awal lagu / sebelumnya",
        "media-play-pause" => "Media: putar / jeda",
        "media-next" => "Media: lagu berikutnya",
        _ => "Kontrol fitur",
    }
}

fn exact_command_label(cmd: &str) -> Option<&'static str> {
    match cmd {
        "alacritty" => Some("Terminal"),
        "thunar" => Some("File manager"),
        "obs" => Some("OBS"),
        "zenbook-f10" => Some("Mic: nyalakan/unmute"),
        "zenbook-osd mic mute" => Some("Mic: matikan/mute"),
        "zenbook-osd volume toggle" => Some("Speaker: bisukan / bunyikan"),
        "zenbook-osd volume down" => Some("Volume turun"),
        "zenbook-osd volume up" => Some("Volume naik"),
        "zenbook-osd screen down" => Some("Kecerahan turun"),
        "zenbook-osd screen up" => Some("Kecerahan naik"),
        "zenbook-osd keyboard up" | "zenbook-osd keyboard down" => Some("Atur lampu keyboard"),
        "emoji-sticky" => Some("Pemilih emoji"),
        "layar next" => Some("Ganti mode layar"),
        "ai dikte toggle" => Some("Dikte: mulai / berhenti"),
        "cast on" => Some("Layar nirkabel"),
        "rofi -show drun" => Some("Buka aplikasi"),
        "copyq toggle" => Some("Riwayat clipboard"),
        "flameshot full --path ~/media/pictures" => Some("Screenshot layar penuh"),
        "flameshot gui" => Some("Screenshot area"),
        "dunstctl history-pop" => Some("Notifikasi terakhir"),
        "dunstctl set-paused toggle" => Some("Jeda / lanjutkan notifikasi"),
        "playerctl next" => Some("Lagu berikutnya"),
        "playerctl previous" => Some("Lagu sebelumnya"),
        "playerctl play-pause" => Some("Putar / jeda"),
        "systemctl reboot" => Some("Restart PC"),
        "systemctl poweroff" => Some("Matikan PC"),
        "systemctl suspend" => Some("Tidurkan PC"),
        "xfce4-accessibility-settings" => Some("Pengaturan aksesibilitas"),
        "onboard" => Some("Keyboard di layar"),
        "kmag" => Some("Kaca pembesar"),
        "alacritty -e htop" => Some("Monitor proses"),
        _ => None,
    }
}

fn app_label(name: &str) -> Option<&'static str> {
    match name {
        "brave" => Some("Brave"),
        "chromium" => Some("Chromium"),
        "spotify" => Some("Spotify"),
        "telegram" => Some("Telegram"),
        "whatsapp" => Some("WhatsApp"),
        "chatgpt" => Some("ChatGPT"),
        _ => None,
    }
}

fn direction_label(dir: &str) -> Option<&'static str> {
    match dir {
        "left" => Some("kiri"),
        "right" => Some("kanan"),
        "up" => Some("atas"),
        "down" => Some("bawah"),
        _ => None,
    }
}

fn named_action_label(name: &str) -> &'static str {
    match name {
        "Close" => "Tutup jendela",
        "ToggleMaximize" => "Maksimalkan / pulihkan jendela",
        "NextWindow" => "Jendela berikutnya",
        "PreviousWindow" => "Jendela sebelumnya",
        "ToggleShowDesktop" => "Tampilkan / sembunyikan desktop",
        "Lower" => "Jendela ke belakang",
        "FocusToBottom" => "Fokus ke jendela belakang",
        "Unfocus" => "Lepas fokus",
        "ShowMenu" => "Menu jendela",
        _ => "Atur jendela",
    }
}

pub fn format_command_label(raw_command: &str, home_dir: &str) -> Option<String> {
    let mut cmd = raw_command.trim().to_string();
    if !home_dir.is_empty() {
        let prefix = format!("{home_dir}/bin/");
        cmd = cmd.replace(&prefix, "");
    }
    cmd = cmd.replace("~/bin/", "");
    if let Some(stripped) = cmd.strip_prefix("zenbook-shortcut _exec ") {
        cmd = stripped.to_string();
    }
    if cmd == "zenbook-shortcut _super" {
        return None;
    }
    if let Some(rest) = cmd.strip_prefix("zenbook-shortcut ") {
        let last = rest.split_whitespace().last().unwrap_or("");
        return Some(feature_label(last).to_string());
    }
    if let Some(label) = exact_command_label(&cmd) {
        return Some(label.to_string());
    }

    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    if tokens.is_empty() {
        return Some("Buka aplikasi".to_string());
    }
    let bin = tokens[0].rsplit('/').next().unwrap_or(tokens[0]);
    if bin == "secure-launch" && tokens.len() > 1 {
        let target = tokens[1];
        return Some(app_label(target).unwrap_or(target).to_string());
    }
    let stem = bin.split('.').next().unwrap_or(bin);
    Some(format!("Buka {stem}"))
}

pub fn format_action_label(action: &RawAction, home_dir: &str) -> Option<String> {
    match action {
        RawAction::Execute { command } => format_command_label(command, home_dir),
        RawAction::GoToDesktop { to } => {
            let where_str = match direction_label(to) {
                Some(d) => format!("sebelah {d}"),
                None => to.clone(),
            };
            Some(format!("Pindah desktop {where_str}"))
        }
        RawAction::SendToDesktop { to } => {
            let where_str = match direction_label(to) {
                Some(d) => format!("sebelah {d}"),
                None => to.clone(),
            };
            Some(format!("Kirim jendela ke desktop {where_str}"))
        }
        RawAction::MoveResizeTo {
            x,
            y,
            width,
            height,
        } => {
            if width == "50%" && height == "50%" {
                let horiz = if x == "-0" { "kanan" } else { "kiri" };
                let vert = if y == "-0" { " bawah" } else { " atas" };
                Some(format!("Jendela seperempat {horiz}{vert}"))
            } else {
                let side = if width == "50%" {
                    if x == "-0" {
                        "kanan"
                    } else {
                        "kiri"
                    }
                } else if y == "-0" {
                    "bawah"
                } else {
                    "atas"
                };
                Some(format!("Jendela setengah {side}"))
            }
        }
        RawAction::Named(name) => Some(named_action_label(name).to_string()),
    }
}

pub fn build_shortcuts(
    keybinds: &[RawKeybind],
    copilot_watch_enabled: bool,
    home_dir: &str,
) -> Vec<ShortcutEntry> {
    let mut entries = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();

    if copilot_watch_enabled {
        for (key, label) in [
            ("Copilot", "Pilih aplikasi AI"),
            ("Super + Copilot", "Ganti mode PC: AI / Default"),
        ] {
            seen.insert((key.to_string(), label.to_string()));
            entries.push(ShortcutEntry {
                group: ShortcutGroup::Copilot,
                key: key.to_string(),
                label: label.to_string(),
            });
        }
    }

    for binding in keybinds {
        let mut labels = Vec::new();
        for action in &binding.actions {
            if let Some(label) = format_action_label(action, home_dir) {
                if !labels.contains(&label) {
                    labels.push(label);
                }
            }
        }
        if labels.is_empty() {
            continue;
        }
        let combined = labels.join("; ");
        let has_non_execute = binding
            .actions
            .iter()
            .any(|a| !matches!(a, RawAction::Execute { .. }));

        for alias in binding.key.split_whitespace() {
            if alias == "W-period" {
                // Firmware F8 hotkey alias on UM3406GA; F8 is already listed under TOMBOL LAPTOP.
                continue;
            }
            if alias.starts_with("XF86") && laptop_key_label(alias).is_none() {
                continue;
            }
            let key = format_key_label(alias);
            if !seen.insert((key.clone(), combined.clone())) {
                continue;
            }
            let group = if alias.contains("Mod3") {
                ShortcutGroup::Copilot
            } else if laptop_key_label(alias).is_some() || alias.starts_with('F') {
                ShortcutGroup::LaptopKeys
            } else if has_non_execute {
                ShortcutGroup::WindowsAndDesktop
            } else {
                ShortcutGroup::AppsAndFeatures
            };
            entries.push(ShortcutEntry {
                group,
                key,
                label: combined.clone(),
            });
        }
    }

    entries
}

pub fn render_shortcuts(entries: &[ShortcutEntry]) -> String {
    let mut out = String::from("SHORTCUT AKTIF\n");
    for group in ShortcutGroup::ALL {
        let group_entries: Vec<&ShortcutEntry> =
            entries.iter().filter(|e| e.group == *group).collect();
        if group_entries.is_empty() {
            continue;
        }
        out.push('\n');
        out.push_str(group.heading());
        out.push('\n');
        for entry in group_entries {
            out.push_str(&format!("  {:<30} → {}\n", entry.key, entry.label));
        }
    }
    out
}

pub fn render_guides() -> String {
    let mut out = String::from("\nBUKA PANDUAN — ketik perintah berikut\n");
    for group in GUIDES {
        out.push_str("  ");
        out.push_str(group.heading);
        out.push('\n');
        out.push_str("    ");
        out.push_str(&group.commands.join(" · "));
        out.push('\n');
    }
    out
}
