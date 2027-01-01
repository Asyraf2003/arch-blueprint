use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpmeArea {
    All,
    Shortcuts,
    Commands,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutGroup {
    FunctionKeys,
    Super,
    SuperShift,
    SuperCtrl,
    Copilot,
    AltGr,
    Alt,
    CtrlAlt,
    ShiftAlt,
    Other,
}

impl ShortcutGroup {
    pub const ALL: &'static [ShortcutGroup] = &[
        ShortcutGroup::FunctionKeys,
        ShortcutGroup::Super,
        ShortcutGroup::SuperShift,
        ShortcutGroup::SuperCtrl,
        ShortcutGroup::Copilot,
        ShortcutGroup::AltGr,
        ShortcutGroup::Alt,
        ShortcutGroup::CtrlAlt,
        ShortcutGroup::ShiftAlt,
        ShortcutGroup::Other,
    ];

    pub fn heading(self) -> &'static str {
        match self {
            Self::FunctionKeys => "FUNCTION KEYS (F1–F12)",
            Self::Super => "SUPER",
            Self::SuperShift => "SUPER + SHIFT",
            Self::SuperCtrl => "SUPER + CTRL",
            Self::Copilot => "COPILOT",
            Self::AltGr => "ALT GR",
            Self::Alt => "ALT",
            Self::CtrlAlt => "CTRL + ALT",
            Self::ShiftAlt => "SHIFT + ALT",
            Self::Other => "LAINNYA",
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
        heading: "KEAMANAN",
        commands: &[
            "howdy [on|off|status]",
            "howdy help",
            "zenbook-lock help",
            "secure-launch help",
        ],
    },
    GuideGroup {
        heading: "AUDIO DAN MIC",
        commands: &["media help", "audio help", "mic help", "vol help", "ai help"],
    },
    GuideGroup {
        heading: "KAMERA AI",
        commands: &[
            "ai kamera [on [1|2]|1|2|off|layar]",
            "ai bingkai [on|off]",
            "ai mata [on|off]",
            "ai help",
        ],
    },
    GuideGroup {
        heading: "JARINGAN",
        commands: &[
            "wifi pass [PROFILE]",
            "wifi qr",
            "wifi help",
            "bt help",
            "hotspot help",
            "vpn help",
        ],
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
        ],
    },
    GuideGroup {
        heading: "HP DAN FILE",
        commands: &["hp help", "cast help", "kirim help", "terima help", "ocr help"],
    },
    GuideGroup {
        heading: "HARIAN",
        commands: &["jadwal sholat"],
    },
    GuideGroup {
        heading: "DEVELOPER DAN APLIKASI",
        commands: &[
            "audit git --help",
            "maria help",
            "sai help",
            "ai help",
            "app-lifecycle help",
            "nvim-help",
        ],
    },
];

fn laptop_key_label(part: &str) -> Option<&'static str> {
    // UM3406GA E26502 p40 physical legends + operator F9/F10 override.
    // Media next/previous/play-pause keys are absent on UM3406 and omitted.
    match part {
        "F21" | "XF86AudioMute" => Some("F1"),
        "XF86AudioLowerVolume" => Some("F2"),
        "XF86AudioRaiseVolume" => Some("F3"),
        "XF86KbdBrightnessUp" | "XF86KbdBrightnessDown" => Some("F4"),
        "XF86MonBrightnessDown" => Some("F5"),
        "XF86MonBrightnessUp" => Some("F6"),
        "XF86Display" => Some("F7"),
        "XF86AudioMicMute" => Some("F9"),
        "F14" | "XF86Launch5" => Some("F10"),
        "XF86Launch1" => Some("F12"),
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
        "minus" => Some("-"),
        "equal" => Some("="),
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
        "kamera-layar" => "Bagi layar (Camera AI)",
        "dikte" => "Dikte suara AI",
        "audio" | "tuning" => "Audio: spatial & AI tuning on / off",
        "mic" => "Mic AI: saya + lawan bicara",
        "wallpaper" => "Wallpaper",
        "live-wallpaper" => "Live wallpaper",
        "bluetooth" => "Bluetooth",
        "baca" => "Mode baca",
        "hdr" => "Mode HDR (SDR / auto / HDR)",
        "sync" => "Drive Sync",
        "hp" => "Integrasi HP + layar Wi-Fi",
        "hotspot" => "Hotspot",
        "malam" => "Warna malam",
        "server" => "Dev stack lokal",
        "kbd" => "Lampu keyboard otomatis",
        "fokus" => "Fokus",
        "vpn" => "VPN",
        "media-prev" => "Media: awal lagu / sebelumnya",
        "media-play-pause" => "Media: putar / jeda",
        "media-next" => "Media: lagu berikutnya",
        "screenshot-full" => "Screenshot layar penuh",
        "screenshot-area" => "Screenshot area",
        "clipboard" => "Riwayat clipboard",
        "osk" => "Keyboard di layar",
        "rotate" => "Putar layar 90°",
        "standby" => "Always Standby (cegah tidur)",
        "notif-toggle" => "Jeda / lanjutkan notifikasi",
        "sleep" => "Tidurkan PC",
        "close-gtav" => "Tutup paksa GTA V",
        _ => "Kontrol fitur",
    }
}

fn exact_command_label(cmd: &str) -> Option<&'static str> {
    match cmd {
        "alacritty" => Some("Terminal"),
        "maia" => Some("Maia (file manager)"),
        "~/projects/game/GTA5" => Some("GTA V"),
        "firefox" => Some("Firefox"),
        "obs" => Some("OBS"),
        "zenbook-f10" => Some("Mic: AI ANC on / off"),
        "zenbook-osd mic toggle" => Some("Mic: bisukan / bunyikan"),
        "zenbook-osd mic mute" => Some("Mic: matikan/mute"),
        "zenbook-osd volume toggle" => Some("Speaker: bisukan / bunyikan"),
        "zenbook-osd volume down" => Some("Volume turun"),
        "zenbook-osd volume up" => Some("Volume naik"),
        "zenbook-osd screen down" => Some("Kecerahan turun"),
        "zenbook-osd screen up" => Some("Kecerahan naik"),
        "zenbook-osd keyboard up" | "zenbook-osd keyboard down" => {
            Some("Atur lampu keyboard (× / 1–3 / auto)")
        }
        "emoji-sticky" => Some("Pemilih emoji"),
        "layar next" => Some("Ganti mode layar"),
        "ai dikte toggle" => Some("Dikte suara AI"),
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
        "firefox" => Some("Firefox"),
        "spotify" => Some("Spotify"),
        "telegram" => Some("Telegram"),
        "zapfast" => Some("ZapFast"),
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
        "Kill" => "Tutup paksa jendela",
        "ToggleMaximize" => "Maksimalkan / pulihkan jendela",
        "NextWindow" => "Jendela berikutnya",
        "PreviousWindow" => "Jendela sebelumnya",
        "ToggleShowDesktop" => "Tampilkan / sembunyikan desktop",
        "Lower" => "Jendela ke belakang",
        "FocusToBottom" => "Fokus ke jendela belakang",
        "Unfocus" => "Lepas fokus",
        "ShowMenu" => "Menu jendela",
        "ToggleMagnify" => "Kaca pembesar",
        "ZoomIn" => "Perbesar kaca pembesar",
        "ZoomOut" => "Perkecil kaca pembesar",
        "SnapToEdgeLeft" => "Tempel jendela ke kiri (dinamis)",
        "SnapToEdgeRight" => "Tempel jendela ke kanan (dinamis)",
        "SnapToEdgeUp" => "Maksimalkan / naikkan jendela (dinamis)",
        "SnapToEdgeDown" => "Pulihkan / turunkan / minimalkan jendela (dinamis)",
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
                Some(d) => format!("ke {d}"),
                None => to.clone(),
            };
            Some(format!("Pindah desktop {where_str}"))
        }
        RawAction::SendToDesktop { to } => {
            let where_str = match direction_label(to) {
                Some(d) => d.to_string(),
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

fn is_function_key(key: &str) -> Option<u32> {
    let rest = key.strip_prefix('F')?;
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse::<u32>().ok()
}

fn classify_shortcut_group(key: &str) -> ShortcutGroup {
    if is_function_key(key).is_some() {
        ShortcutGroup::FunctionKeys
    } else if key.starts_with("Super + Shift + ") {
        ShortcutGroup::SuperShift
    } else if key.starts_with("Super + Ctrl + ") {
        ShortcutGroup::SuperCtrl
    } else if key.starts_with("Super + ") {
        ShortcutGroup::Super
    } else if key == "Copilot" || key.starts_with("Copilot + ") {
        ShortcutGroup::Copilot
    } else if key.starts_with("Alt Gr + ") {
        ShortcutGroup::AltGr
    } else if key.starts_with("Alt + ") {
        ShortcutGroup::Alt
    } else if key.starts_with("Ctrl + Alt + ") {
        ShortcutGroup::CtrlAlt
    } else if key.starts_with("Shift + Alt + ") {
        ShortcutGroup::ShiftAlt
    } else {
        ShortcutGroup::Other
    }
}

fn group_key_prefix(group: ShortcutGroup) -> &'static str {
    match group {
        ShortcutGroup::Super => "Super + ",
        ShortcutGroup::SuperShift => "Super + Shift + ",
        ShortcutGroup::SuperCtrl => "Super + Ctrl + ",
        ShortcutGroup::Copilot => "Copilot + ",
        ShortcutGroup::AltGr => "Alt Gr + ",
        ShortcutGroup::Alt => "Alt + ",
        ShortcutGroup::CtrlAlt => "Ctrl + Alt + ",
        ShortcutGroup::ShiftAlt => "Shift + Alt + ",
        ShortcutGroup::FunctionKeys | ShortcutGroup::Other => "",
    }
}

fn parse_desktop_shortcut(entry: &ShortcutEntry) -> Option<(String, &'static str, &'static str, u32)> {
    let (label_prefix, label_num) = if let Some(n) = entry.label.strip_prefix("Pindah desktop ") {
        ("Pindah desktop", n.parse::<u32>().ok()?)
    } else {
        let n = entry.label.strip_prefix("Kirim jendela ke desktop ")?;
        ("Kirim jendela ke desktop", n.parse::<u32>().ok()?)
    };

    let (prefix, last) = match entry.key.rsplit_once(" + ") {
        Some((p, tail)) => (format!("{p} + "), tail),
        None => (String::new(), entry.key.as_str()),
    };

    if let Some(fnum) = is_function_key(last) {
        if fnum == label_num {
            return Some((prefix, "F", label_prefix, fnum));
        }
    } else if let Ok(num) = last.parse::<u32>() {
        if num == label_num {
            return Some((prefix, "", label_prefix, num));
        }
    }
    None
}

fn collapse_desktop_ranges(entries: Vec<ShortcutEntry>) -> Vec<ShortcutEntry> {
    use std::collections::BTreeMap;

    let mut desktop_groups: BTreeMap<(usize, String, &'static str, &'static str), Vec<u32>> =
        BTreeMap::new();
    let mut out = Vec::with_capacity(entries.len());

    for entry in entries {
        if let Some((key_prefix, num_prefix, label_prefix, num)) = parse_desktop_shortcut(&entry) {
            let group_idx = ShortcutGroup::ALL
                .iter()
                .position(|g| *g == entry.group)
                .unwrap_or(ShortcutGroup::ALL.len());
            desktop_groups
                .entry((group_idx, key_prefix, num_prefix, label_prefix))
                .or_default()
                .push(num);
        } else {
            out.push(entry);
        }
    }

    for ((group_idx, key_prefix, num_prefix, label_prefix), mut nums) in desktop_groups {
        let group = ShortcutGroup::ALL[group_idx];
        nums.sort_unstable();
        nums.dedup();

        let mut i = 0;
        while i < nums.len() {
            let start = nums[i];
            let mut end = start;
            while i + 1 < nums.len() && nums[i + 1] == end + 1 {
                i += 1;
                end = nums[i];
            }
            if end > start {
                out.push(ShortcutEntry {
                    group,
                    key: format!("{key_prefix}{num_prefix}{start}–{num_prefix}{end}"),
                    label: format!("{label_prefix} {start}–{end}"),
                });
            } else {
                out.push(ShortcutEntry {
                    group,
                    key: format!("{key_prefix}{num_prefix}{start}"),
                    label: format!("{label_prefix} {start}"),
                });
            }
            i += 1;
        }
    }

    out
}

fn number_row_rank(n: u32) -> u32 {
    if n == 0 {
        10
    } else {
        n
    }
}

fn key_sort_rank(entry: &ShortcutEntry) -> (u8, u32, String) {
    if entry.group == ShortcutGroup::Other {
        let mod_count = entry.key.matches(" + ").count() as u8;
        return (mod_count, 0, entry.key.clone());
    }

    let prefix = group_key_prefix(entry.group);
    let rest = if !prefix.is_empty() {
        if let Some(stripped) = entry.key.strip_prefix(prefix) {
            stripped
        } else {
            // Bare key for the group (e.g. standalone "Copilot" under COPILOT).
            return (0, 0, entry.key.clone());
        }
    } else {
        entry.key.as_str()
    };

    if rest.contains(" + ") {
        return (9, 0, rest.to_string());
    }

    match rest {
        "Esc" => return (1, 0, String::new()),
        "Enter" => return (1, 1, String::new()),
        "Space" => return (1, 2, String::new()),
        "Tab" => return (1, 3, String::new()),
        "Copilot" => return (1, 4, String::new()),
        _ => {}
    }

    if let Some(fnum) = is_function_key(rest) {
        return (2, fnum, String::new());
    }

    if rest.len() == 1 {
        let ch = rest.chars().next().unwrap();
        if ch.is_ascii_alphabetic() {
            return (3, ch.to_ascii_uppercase() as u32, String::new());
        }
        if let Some(digit) = ch.to_digit(10) {
            return (5, number_row_rank(digit), String::new());
        }
        return (4, ch as u32, String::new());
    }

    if let Some((start_str, _)) = rest.split_once('–') {
        if let Ok(num) = start_str.parse::<u32>() {
            return (5, number_row_rank(num), rest.to_string());
        }
        if let Some(fnum) = is_function_key(start_str) {
            return (6, fnum, rest.to_string());
        }
    }

    match rest {
        "←" => return (7, 0, String::new()),
        "→" => return (7, 1, String::new()),
        "↑" => return (7, 2, String::new()),
        "↓" => return (7, 3, String::new()),
        _ => {}
    }

    (8, 0, rest.to_string())
}

fn format_binding_label(actions: &[RawAction], home_dir: &str) -> Option<String> {
    let has_lower = actions
        .iter()
        .any(|a| matches!(a, RawAction::Named(n) if n == "Lower"));
    let has_focus_bottom = actions
        .iter()
        .any(|a| matches!(a, RawAction::Named(n) if matches!(n.as_str(), "FocusToBottom" | "Unfocus")));
    if has_lower && has_focus_bottom {
        return Some("Jendela ke belakang / fokus".to_string());
    }

    let has_close = actions
        .iter()
        .any(|a| matches!(a, RawAction::Named(n) if n == "Close"));
    let has_kill = actions
        .iter()
        .any(|a| matches!(a, RawAction::Named(n) if n == "Kill"));
    if has_close && has_kill {
        return Some("Tutup jendela".to_string());
    }

    let mut labels = Vec::new();
    for action in actions {
        if let Some(label) = format_action_label(action, home_dir) {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    if labels.is_empty() {
        None
    } else {
        Some(labels.join("; "))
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
        for (group, key, label) in [
            (ShortcutGroup::Copilot, "Copilot", "Pilih aplikasi AI"),
            (
                ShortcutGroup::Super,
                "Super + Copilot",
                "Ganti mode PC: AI / Default",
            ),
        ] {
            seen.insert((key.to_string(), label.to_string()));
            entries.push(ShortcutEntry {
                group,
                key: key.to_string(),
                label: label.to_string(),
            });
        }
    }

    for binding in keybinds {
        let Some(combined) = format_binding_label(&binding.actions, home_dir) else {
            continue;
        };

        for alias in binding.key.split_whitespace() {
            if alias == "W-period" {
                // Firmware F8 hotkey alias on UM3406GA; F8 is already listed under FUNCTION KEYS.
                continue;
            }
            if alias.starts_with("XF86") && laptop_key_label(alias).is_none() {
                continue;
            }
            let key = format_key_label(alias);
            if !seen.insert((key.clone(), combined.clone())) {
                continue;
            }
            let group = classify_shortcut_group(&key);
            entries.push(ShortcutEntry {
                group,
                key,
                label: combined.clone(),
            });
        }
    }

    let mut entries = collapse_desktop_ranges(entries);
    entries.sort_by(|a, b| {
        let ga = ShortcutGroup::ALL
            .iter()
            .position(|g| *g == a.group)
            .unwrap_or(ShortcutGroup::ALL.len());
        let gb = ShortcutGroup::ALL
            .iter()
            .position(|g| *g == b.group)
            .unwrap_or(ShortcutGroup::ALL.len());
        ga.cmp(&gb)
            .then_with(|| key_sort_rank(a).cmp(&key_sort_rank(b)))
            .then_with(|| a.key.cmp(&b.key))
    });
    entries
}

pub fn render_shortcuts(entries: &[ShortcutEntry]) -> String {
    let key_width = entries
        .iter()
        .map(|e| e.key.chars().count())
        .max()
        .unwrap_or(0)
        .saturating_add(2)
        .max(21);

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
            let pad = key_width.saturating_sub(entry.key.chars().count());
            out.push_str("  ");
            out.push_str(&entry.key);
            for _ in 0..pad {
                out.push(' ');
            }
            out.push_str(" → ");
            out.push_str(&entry.label);
            out.push('\n');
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
