use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightAction {
    Help,
    Status,
    SetPercent(u8),
}

pub fn parse_light_args(args: &[String]) -> DomainResult<LightAction> {
    if args.is_empty() {
        return Ok(LightAction::Status);
    }
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument(
            "light: too many arguments".into(),
        ));
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => Ok(LightAction::Help),
        "status" => Ok(LightAction::Status),
        other => {
            if other.is_empty() || other.len() > 3 || !other.chars().all(|c| c.is_ascii_digit()) {
                return Err(DomainError::InvalidArgument(format!(
                    "light: invalid `{other}`"
                )));
            }
            let val = other
                .parse::<u8>()
                .map_err(|_| DomainError::InvalidArgument(format!("light: invalid `{other}`")))?;
            if val <= 100 {
                Ok(LightAction::SetPercent(val))
            } else {
                Err(DomainError::InvalidArgument(format!(
                    "light: `{other}` exceeds 100"
                )))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayarMode {
    Laptop,
    Duplikat,
    Perluas,
    Eksternal,
}

impl LayarMode {
    pub const ORDER: [LayarMode; 4] = [
        LayarMode::Laptop,
        LayarMode::Duplikat,
        LayarMode::Perluas,
        LayarMode::Eksternal,
    ];

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "laptop" => Some(Self::Laptop),
            "duplikat" => Some(Self::Duplikat),
            "perluas" => Some(Self::Perluas),
            "eksternal" => Some(Self::Eksternal),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Laptop => "laptop",
            Self::Duplikat => "duplikat",
            Self::Perluas => "perluas",
            Self::Eksternal => "eksternal",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Laptop => "Laptop saja",
            Self::Duplikat => "Duplikat",
            Self::Perluas => "Perluas ke kanan",
            Self::Eksternal => "Eksternal saja",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Laptop => Self::Duplikat,
            Self::Duplikat => Self::Perluas,
            Self::Perluas => Self::Eksternal,
            Self::Eksternal => Self::Laptop,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdrAction {
    Help,
    Status,
    On,
    Off,
    Auto,
}

pub fn parse_hdr_args(args: &[String]) -> DomainResult<HdrAction> {
    if args.is_empty() {
        return Ok(HdrAction::Status);
    }
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument(
            "layar hdr: terlalu banyak argumen (gunakan layar hdr [status|on|off|auto])".into(),
        ));
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => Ok(HdrAction::Help),
        "status" => Ok(HdrAction::Status),
        "on" => Ok(HdrAction::On),
        "off" => Ok(HdrAction::Off),
        "auto" => Ok(HdrAction::Auto),
        other => Err(DomainError::InvalidArgument(format!(
            "layar hdr: argumen tidak valid `{other}` (gunakan status|on|off|auto)"
        ))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayarAction {
    Help,
    Status,
    Next,
    Rotate,
    Set(LayarMode),
    Hdr(HdrAction),
}

pub fn next_rotation_transform(current: &str) -> (&'static str, &'static str) {
    match current.trim().to_ascii_lowercase().as_str() {
        "normal" => ("90", "90° (Potret)"),
        "90" => ("180", "180° (Terbalik)"),
        "180" => ("270", "270° (Potret)"),
        _ => ("normal", "0° (Normal)"),
    }
}

pub fn parse_layar_args(args: &[String]) -> DomainResult<LayarAction> {
    if args.is_empty() {
        return Ok(LayarAction::Status);
    }
    if args[0] == "hdr" {
        let act = parse_hdr_args(&args[1..])?;
        return Ok(LayarAction::Hdr(act));
    }
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument(
            "layar: too many arguments".into(),
        ));
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => Ok(LayarAction::Help),
        "status" => Ok(LayarAction::Status),
        "next" => Ok(LayarAction::Next),
        "rotate" | "putar" => Ok(LayarAction::Rotate),
        other => LayarMode::parse(other)
            .map(LayarAction::Set)
            .ok_or_else(|| DomainError::InvalidArgument(format!("layar: invalid `{other}`"))),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandrGeometry {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandrOutput {
    pub name: String,
    pub connected: bool,
    pub primary: bool,
    pub geometry: Option<RandrGeometry>,
    pub current_mode: Option<String>,
    pub preferred_mode: Option<String>,
}

pub fn parse_xrandr_query(query: &str) -> Vec<RandrOutput> {
    let mut outputs: Vec<RandrOutput> = Vec::new();
    for line in query.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') {
            let mut tokens = line.split_whitespace();
            let Some(name) = tokens.next() else { continue };
            let Some(state) = tokens.next() else { continue };
            if state != "connected" && state != "disconnected" {
                continue;
            }
            let rest_tokens: Vec<&str> = tokens.collect();
            let primary = rest_tokens.contains(&"primary");
            let geometry = rest_tokens.iter().find_map(|t| parse_geometry(t));
            outputs.push(RandrOutput {
                name: name.to_string(),
                connected: state == "connected",
                primary,
                geometry,
                current_mode: None,
                preferred_mode: None,
            });
        } else if let Some(current) = outputs.last_mut() {
            let mut tokens = line.split_whitespace();
            let Some(mode_name) = tokens.next() else {
                continue;
            };
            if !mode_name.contains('x') {
                continue;
            }
            let rates: Vec<&str> = tokens.collect();
            if rates.iter().any(|r| r.contains('*')) {
                current.current_mode = Some(mode_name.to_string());
            }
            if rates.iter().any(|r| r.contains('+')) && current.preferred_mode.is_none() {
                current.preferred_mode = Some(mode_name.to_string());
            }
        }
    }
    outputs
}

fn parse_geometry(token: &str) -> Option<RandrGeometry> {
    let (dims, rest) = token.split_once('+')?;
    let (w_str, h_str) = dims.split_once('x')?;
    let (x_str, y_str) = rest.split_once('+')?;
    Some(RandrGeometry {
        width: w_str.parse().ok()?,
        height: h_str.parse().ok()?,
        x: x_str.parse().ok()?,
        y: y_str.parse().ok()?,
    })
}

pub fn detect_layout(panel: &RandrOutput, external: Option<&RandrOutput>) -> &'static str {
    let p = panel.geometry.as_ref();
    let e = external.and_then(|o| o.geometry.as_ref());
    match (p, e) {
        (Some(_), None) => "laptop",
        (None, Some(_)) => "eksternal",
        (Some(pg), Some(eg)) => {
            if pg == eg && panel.current_mode == external.and_then(|o| o.current_mode.clone()) {
                return "duplikat";
            }
            let px2 = pg.x + pg.width as i32;
            let py2 = pg.y + pg.height as i32;
            let ex2 = eg.x + eg.width as i32;
            let ey2 = eg.y + eg.height as i32;
            if eg.x >= px2 || pg.x >= ex2 || eg.y >= py2 || pg.y >= ey2 {
                "perluas"
            } else {
                "custom"
            }
        }
        (None, None) => "custom",
    }
}

pub const LIGHT_HELP: &str = "\
Usage: light [0..100 | status]
Kecerahan layar: light 50 mengatur 50%; light status hanya membaca.
Tanpa argumen: status. Angka mengikuti rentang driver layar; bukan pengukuran nits.
Tombol layar: F5/F6. Panduan fitur: helpme commands.\n";

pub const LAYAR_HELP: &str = "\
Usage: layar [status | laptop | duplikat | perluas | eksternal | next | hdr [status|on|off|auto]]
Atur tata letak layar laptop + eksternal (Wayland wlr-randr / X11 RandR) serta HDR10 OLED (Super+H).
Tanpa argumen: tampilkan mode layar aktif.\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WpAction {
    Help,
    On,
    Off,
    Nakal,
    Cycle,
    LiveCycle,
    LiveOff,
    LiveList,
    LiveNamed(String),
}

pub fn parse_wp_args(args: &[String]) -> DomainResult<WpAction> {
    if args.is_empty() {
        return Ok(WpAction::Help);
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            if args.len() > 1 {
                return Err(DomainError::InvalidArgument("wp: too many arguments".into()));
            }
            Ok(WpAction::Help)
        }
        "on" if args.len() == 1 => Ok(WpAction::On),
        "off" if args.len() == 1 => Ok(WpAction::Off),
        "nakal" if args.len() == 1 => Ok(WpAction::Nakal),
        "cycle" if args.len() == 1 => Ok(WpAction::Cycle),
        "live" => {
            if args.len() > 2 {
                return Err(DomainError::InvalidArgument(
                    "wp live: too many arguments (expected [cycle|next|off|list|<nama>])".into(),
                ));
            }
            match args.get(1).map(String::as_str) {
                None | Some("cycle" | "next") => Ok(WpAction::LiveCycle),
                Some("off") => Ok(WpAction::LiveOff),
                Some("list") => Ok(WpAction::LiveList),
                Some("-h" | "--help" | "help") => Ok(WpAction::Help),
                Some(name) => Ok(WpAction::LiveNamed(name.to_string())),
            }
        }
        other if args.len() == 1 => Err(DomainError::InvalidArgument(format!(
            "wp: invalid `{other}` (expected on|off|nakal|cycle|live)"
        ))),
        _ => Err(DomainError::InvalidArgument("wp: too many arguments".into())),
    }
}

pub fn next_wp_cycle(previous: &str) -> WpAction {
    match previous.to_ascii_lowercase().as_str() {
        "nakal" => WpAction::On,
        "on" => WpAction::Off,
        _ => WpAction::Nakal,
    }
}

/// Returns true when a filename inside `~/bin/.wp/live/` is a supported video wallpaper asset.
pub fn is_live_wallpaper_file(filename: &str) -> bool {
    if filename.is_empty() || filename.starts_with('.') {
        return false;
    }
    let Some((_, ext)) = filename.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4" | "mkv" | "webm" | "mov" | "m4v" | "avi" | "gif"
    )
}

/// Selects the next live wallpaper index and filename for `wp live`.
/// - When currently playing static wallpaper (`current_live == None`), starts at index 0.
/// - When only 1 video exists and it is already playing, returns `None` to signal toggling OFF.
/// - Otherwise advances cleanly to `(idx + 1) % videos.len()`.
pub fn select_next_live_wallpaper<'a>(
    videos: &'a [String],
    current_live: Option<&str>,
) -> Option<(usize, &'a str)> {
    if videos.is_empty() {
        return None;
    }
    match current_live {
        Some(active) => {
            if let Some(pos) = videos.iter().position(|v| v == active) {
                if videos.len() == 1 {
                    return None;
                }
                let next = (pos + 1) % videos.len();
                Some((next, videos[next].as_str()))
            } else {
                Some((0, videos[0].as_str()))
            }
        }
        None => Some((0, videos[0].as_str())),
    }
}

/// Matches a requested live wallpaper by exact filename or file stem (case-insensitive).
pub fn find_named_live_wallpaper<'a>(
    videos: &'a [String],
    query: &str,
) -> Option<(usize, &'a str)> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    if let Some((i, v)) = videos
        .iter()
        .enumerate()
        .find(|(_, v)| v.eq_ignore_ascii_case(q))
    {
        return Some((i, v.as_str()));
    }
    videos.iter().enumerate().find_map(|(i, v)| {
        let stem = v.rsplit_once('.').map(|(s, _)| s).unwrap_or(v.as_str());
        if stem.eq_ignore_ascii_case(q) {
            Some((i, v.as_str()))
        } else {
            None
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OledAction {
    Help,
    Status,
    On,
    Off,
    Test,
    Session,
}

pub fn parse_oled_args(args: &[String]) -> DomainResult<OledAction> {
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument("oled: too many arguments".into()));
    }
    match args.first().map(String::as_str) {
        None | Some("status") => Ok(OledAction::Status),
        Some("-h" | "--help" | "help") => Ok(OledAction::Help),
        Some("on") => Ok(OledAction::On),
        Some("off") => Ok(OledAction::Off),
        Some("test") => Ok(OledAction::Test),
        Some("_session") => Ok(OledAction::Session),
        Some(other) => Err(DomainError::InvalidArgument(format!("oled: invalid `{other}`"))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MalamAction {
    Help,
    Status,
    On,
    Off,
    Auto,
}

pub fn parse_malam_args(args: &[String]) -> DomainResult<MalamAction> {
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument("malam: too many arguments".into()));
    }
    match args.first().map(String::as_str) {
        None => Ok(MalamAction::Status),
        Some("-h" | "--help" | "help") => Ok(MalamAction::Help),
        Some("on") => Ok(MalamAction::On),
        Some("off") => Ok(MalamAction::Off),
        Some("auto") => Ok(MalamAction::Auto),
        Some(other) => Err(DomainError::InvalidArgument(format!("malam: invalid `{other}`"))),
    }
}

pub fn redshift_config(mode: &str) -> String {
    let day = if mode == "on" { 4500 } else { 6500 };
    format!(
        "[redshift]\ntemp-day={day}\ntemp-night=4500\nbrightness=1.0\ngamma=1.0\nfade=0\ndawn-time=05:00\ndusk-time=19:00\nadjustment-method=randr\n"
    )
}

pub fn gammastep_config(mode: &str) -> String {
    let day = if mode == "on" { 4500 } else { 6500 };
    format!(
        "[general]\ntemp-day={day}\ntemp-night=4500\nbrightness-day=1.0\nbrightness-night=1.0\ngamma=1.0\nfade=0\ndawn-time=05:00\ndusk-time=19:00\nadjustment-method=wayland\n"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleAction {
    Help,
    Status,
    On,
    Off,
}

pub fn parse_toggle_args(tool: &str, args: &[String]) -> DomainResult<ToggleAction> {
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument(format!(
            "{tool}: too many arguments"
        )));
    }
    match args.first().map(String::as_str) {
        None | Some("status") => Ok(ToggleAction::Status),
        Some("-h" | "--help" | "help") => Ok(ToggleAction::Help),
        Some("on") => Ok(ToggleAction::On),
        Some("off") => Ok(ToggleAction::Off),
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "{tool}: invalid `{other}` (expected on|off)"
        ))),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KbdAction {
    Help,
    Status,
    On,
    Off,
    Watch(String),
}

pub fn parse_kbd_args(args: &[String]) -> DomainResult<KbdAction> {
    let strs: Vec<&str> = args.iter().map(String::as_str).collect();
    match strs.as_slice() {
        [] | ["status"] => Ok(KbdAction::Status),
        ["-h"] | ["--help"] | ["help"] => Ok(KbdAction::Help),
        ["on"] => Ok(KbdAction::On),
        ["off"] => Ok(KbdAction::Off),
        ["_watch", token] if !token.is_empty() => Ok(KbdAction::Watch((*token).to_string())),
        _ => Err(DomainError::InvalidArgument(
            "kbd: argumen tidak valid (gunakan on|off|status)".into(),
        )),
    }
}

/// Exact Rec.709 grayscale 3x3 fixed-point CTM (18 u32 words) matching `baca`.
pub const CTM_IDENTITY: [u32; 18] = [0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1];
pub const CTM_GRAY: [u32; 18] = {
    const A: u32 = 913_109_972; // round(0.2126 * 2^32)
    const B: u32 = 3_071_760_466; // round(0.7152 * 2^32)
    const D: u32 = 310_096_858; // 2^32 - A - B
    [A, 0, B, 0, D, 0, A, 0, B, 0, D, 0, A, 0, B, 0, D, 0]
};

/// ALS keyboard backlight hysteresis (<=10 lux -> level 3, >=30 lux -> level 0).
pub fn kbd_target_level(lux: f64, previous: u8) -> u8 {
    if lux <= 10.0 {
        3
    } else if lux >= 30.0 {
        0
    } else {
        previous
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KbdCycleStep {
    /// Manual keyboard backlight level (`0` = off/`×`, `1..=3`).
    Manual(u8),
    /// Automatic ALS + 30s typing-idle mode (`kbd on`).
    Auto,
}

impl KbdCycleStep {
    pub fn osd_label(self) -> &'static str {
        match self {
            Self::Manual(0) => "×",
            Self::Manual(1) => "1",
            Self::Manual(2) => "2",
            Self::Manual(3) => "3",
            Self::Manual(_) => "3",
            Self::Auto => "auto",
        }
    }
}

/// Maps an ASUS EC hardware `F4` step (`brightness_hw_changed` reporting `0..=3`)
/// onto the 5-state operator cycle: `× -> 1 -> 2 -> 3 -> auto -> ×`.
///
/// The EC itself cycles `0 -> 1 -> 2 -> 3 -> 0` on every `F4`:
/// - When `AUTO` was active, pressing `F4` always leaves `AUTO` into `×` (`Manual(0)`),
///   resetting LED brightness back to `0` even if the EC stepped `0 -> 1` in a bright/idle room.
/// - When manual mode was at level `3`, the EC wraps `3 -> 0`, which enters `Auto`.
/// - Manual levels `0 -> 1 -> 2 -> 3` map directly to `Manual(1)`, `Manual(2)`, `Manual(3)`.
pub fn next_kbd_hw_cycle(was_auto: bool, hw_level: u8) -> KbdCycleStep {
    if was_auto {
        KbdCycleStep::Manual(0)
    } else if hw_level == 0 {
        KbdCycleStep::Auto
    } else {
        KbdCycleStep::Manual(hw_level.min(3))
    }
}

pub const WP_HELP: &str = "\
Wallpaper Zenbook — statis (swaybg) & live video (mpvpaper).
  wp on                 wallpaper gunung (default / mode AI)
  wp nakal              graffiti MAD SCIENTIST
  wp off                background hitam (mode kerja)
  wp cycle              Nakal -> Default -> Hitam -> Nakal (Copilot+W)
  wp live               ganti/aktifkan live wallpaper dari ~/bin/.wp/live (Copilot+Ctrl+W)
  wp live list          daftar video live wallpaper di ~/bin/.wp/live
  wp live off           hentikan live wallpaper dan kembali ke hitam
  wp live <nama>        putar video tertentu dari ~/bin/.wp/live
  wp                    tampilkan petunjuk ini\n";

pub const OLED_HELP: &str = "\
OLED PIXEL SHIFT — eDP-1, ±1 piksel / 60 detik (pola ASUS; interval operator)
  oled status   status API/panel; tidak mengubah pengaturan
  oled test     uji sembilan posisi sekitar 9 detik; otomatis pulih ke awal
  oled on       aktifkan kembali untuk sesi ini setelah uji native lulus
  oled off      hentikan sementara dan pulihkan posisi awal\n";

pub const MALAM_HELP: &str = "\
malam on    hangat manual (4500 K)
malam off   hentikan efek, pulihkan warna awal
malam auto  hangat 19.00–05.00; normal di luar jam itu
Tanpa argumen: mode saat ini dan pilihan.\n";

pub const BACA_HELP: &str = "\
baca on    mode hitam-putih pada layar laptop
baca off   pulihkan matriks warna sebelum baca on
Tanpa argumen: keadaan dan petunjuk. Tidak autostart.\n";

pub const FOKUS_HELP: &str = "\
fokus on    jendela aktif normal; area lain di layar utama diredupkan
fokus off   lepas efek dan compositor yang dimulai fitur ini
Tanpa argumen: keadaan dan petunjuk. Default OFF, tanpa autostart.\n";

pub const KBD_HELP: &str = "\
kbd on   aktifkan lampu otomatis: gelap level 3, terang mati
kbd off  hentikan otomatis, pertahankan level lampu saat ini
F4: siklus × -> 1 -> 2 -> 3 -> auto.
Auto mati setelah 30 detik tidak mengetik; mengetik lagi mengikuti cahaya.
Setiap sesi baru memulai auto lagi.\n";

pub const OLED_OUTPUT: &str = "eDP-1";
pub const OLED_INTERVAL_SECS: u64 = 60;
pub const OLED_IDENTITY: [f64; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
pub const OLED_POSITIONS: [(i32, i32); 9] = [
    (0, 0),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

#[derive(Debug, Clone, PartialEq)]
pub struct OledPanel {
    pub name: String,
    pub geometry: [i32; 4],
    pub crtc: i32,
    pub edid_sha256: String,
    pub matrix: [f64; 9],
    pub filter: String,
    pub panning: bool,
    pub orientation: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OledView {
    pub frame: [i32; 2],
    pub panel: OledPanel,
    pub active: Vec<String>,
}

pub fn oled_offset_matrix(offset: (i32, i32)) -> [f64; 9] {
    [
        1.0,
        0.0,
        offset.0 as f64,
        0.0,
        1.0,
        offset.1 as f64,
        0.0,
        0.0,
        1.0,
    ]
}

pub fn oled_is_neutral(view: &OledView) -> bool {
    view.panel
        .matrix
        .iter()
        .zip(OLED_IDENTITY.iter())
        .all(|(a, b)| (*a - *b).abs() < 1e-9)
        && view.panel.filter.is_empty()
}

pub fn oled_validate_baseline(view: &OledView) -> DomainResult<()> {
    let p = &view.panel;
    if view.active != [OLED_OUTPUT] || p.geometry[2] != 0 || p.geometry[3] != 0 {
        return Err(DomainError::Unsupported(
            "pilot memerlukan satu output aktif eDP-1 di 0,0; layar eksternal tidak diuji.".into(),
        ));
    }
    if p.geometry[0] != view.frame[0] || p.geometry[1] != view.frame[1] || p.panning {
        return Err(DomainError::Unsupported(
            "framebuffer/panning bukan konfigurasi native satu panel.".into(),
        ));
    }
    if !matches!(p.orientation.as_str(), "" | "normal") {
        return Err(DomainError::Unsupported(
            "rotasi/refleksi aktif belum didukung.".into(),
        ));
    }
    if !oled_is_neutral(view) {
        return Err(DomainError::Unsupported(
            "transform/filter yang sudah ada tidak akan ditimpa; jalankan oled off bila milik pilot."
                .into(),
        ));
    }
    Ok(())
}

fn parse_signed_geometry(header: &str) -> Option<([i32; 4], usize)> {
    let bytes = header.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'x' {
            continue;
        }
        let w: i32 = header[start..i].parse().ok()?;
        i += 1;
        let h_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if h_start == i || i >= bytes.len() || !matches!(bytes[i], b'+' | b'-') {
            continue;
        }
        let h: i32 = header[h_start..i].parse().ok()?;
        let x_start = i;
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i <= x_start + 1 || i >= bytes.len() || !matches!(bytes[i], b'+' | b'-') {
            continue;
        }
        let x: i32 = header[x_start..i].parse().ok()?;
        let y_start = i;
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i <= y_start + 1 {
            continue;
        }
        let y: i32 = header[y_start..i].parse().ok()?;
        let after_ok = i == bytes.len() || !bytes[i].is_ascii_alphanumeric();
        if after_ok {
            return Some(([w, h, x, y], i));
        }
    }
    None
}

fn decode_hex_bytes(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    for pair in bytes.as_chunks::<2>().0 {
        let s = std::str::from_utf8(pair).ok()?;
        out.push(u8::from_str_radix(s, 16).ok()?);
    }
    Some(out)
}

/// Pure parser for `xrandr --current --verbose` used by OLED pixel-shift validation.
pub fn parse_xrandr_verbose<R, H>(
    text: &str,
    edid_reader: Option<R>,
    sha256_fn: H,
) -> DomainResult<OledView>
where
    R: Fn(&str) -> DomainResult<Vec<u8>>,
    H: Fn(&[u8]) -> String,
{
    let mut frame: Option<[i32; 2]> = None;
    for line in text.lines() {
        if line.starts_with("Screen ") {
            if let Some(after) = line.split_once("current ").map(|(_, r)| r) {
                let seg = after.split(',').next().unwrap_or("");
                let parts: Vec<&str> = seg.split_whitespace().collect();
                if parts.len() >= 3 && parts[1] == "x" {
                    if let (Ok(w), Ok(h)) = (parts[0].parse::<i32>(), parts[2].parse::<i32>()) {
                        frame = Some([w, h]);
                        break;
                    }
                }
            }
        }
    }
    let frame = frame
        .ok_or_else(|| DomainError::Unsupported("ukuran framebuffer tidak terbaca.".into()))?;

    // Split text into top-level sections starting at column 0.
    let lines: Vec<&str> = text.lines().collect();
    let mut outputs: Vec<OledPanel> = Vec::new();
    let mut idx = 0usize;
    while idx < lines.len() {
        let line = lines[idx];
        if line.starts_with(' ') || line.starts_with('\t') {
            idx += 1;
            continue;
        }
        let Some((name, after_name)) = line.split_once(' ') else {
            idx += 1;
            continue;
        };
        let Some(header) = after_name.strip_prefix("connected") else {
            idx += 1;
            continue;
        };
        let body_start = idx + 1;
        let mut body_end = body_start;
        while body_end < lines.len()
            && (lines[body_end].starts_with(' ')
                || lines[body_end].starts_with('\t')
                || lines[body_end].is_empty())
        {
            body_end += 1;
        }
        idx = body_end;

        let Some((geometry, geom_end)) = parse_signed_geometry(header) else {
            continue;
        };

        let body = &lines[body_start..body_end];
        let mut crtc: Option<i32> = None;
        let mut matrix: Option<[f64; 9]> = None;
        let mut filter: Option<String> = None;
        let mut panning = false;
        let mut edid_seen = false;
        let mut edid_hex = String::new();

        let mut bi = 0usize;
        while bi < body.len() {
            let bl = body[bi].trim();
            if let Some(rest) = bl.strip_prefix("CRTC:") {
                if let Ok(v) = rest.trim().parse::<i32>() {
                    crtc = Some(v);
                }
            } else if let Some(rest) = bl.strip_prefix("Transform:") {
                if bi + 2 < body.len() {
                    let combined = format!(
                        "{} {} {}",
                        rest.trim(),
                        body[bi + 1].trim(),
                        body[bi + 2].trim()
                    );
                    let nums: Result<Vec<f64>, _> =
                        combined.split_whitespace().map(str::parse::<f64>).collect();
                    if let Ok(v) = nums {
                        if v.len() == 9 {
                            let mut arr = [0.0f64; 9];
                            arr.copy_from_slice(&v);
                            matrix = Some(arr);
                        }
                    }
                    bi += 2;
                }
            } else if let Some(rest) = bl.strip_prefix("filter:") {
                filter = Some(rest.trim().to_string());
            } else if bl.starts_with("Panning:") {
                panning = true;
            } else if bl == "EDID:" || bl.starts_with("EDID:") {
                edid_seen = true;
                let mut ei = bi + 1;
                while ei < body.len() {
                    let h = body[ei].trim();
                    if h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
                        edid_hex.push_str(h);
                        ei += 1;
                    } else {
                        break;
                    }
                }
                bi = ei - 1;
            }
            bi += 1;
        }

        let (Some(crtc_val), Some(mat_val), Some(flt_val)) = (crtc, matrix, filter) else {
            return Err(DomainError::Unsupported(format!(
                "identitas/transform/filter {name} tidak lengkap."
            )));
        };

        let raw_edid = if !edid_hex.is_empty() {
            decode_hex_bytes(&edid_hex)
                .ok_or_else(|| DomainError::Unsupported("EDID hex tidak valid.".into()))?
        } else {
            if edid_seen || edid_reader.is_none() {
                return Err(DomainError::Unsupported(format!(
                    "identitas/transform/filter {name} tidak lengkap: EDID."
                )));
            }
            match edid_reader.as_ref().unwrap()(name) {
                Ok(raw) => raw,
                Err(exc) => {
                    return Err(DomainError::Unsupported(format!(
                        "identitas/transform/filter {name} tidak lengkap: EDID: {exc}"
                    )));
                }
            }
        };
        if raw_edid.len() < 128 {
            return Err(DomainError::Unsupported("EDID tidak lengkap.".into()));
        }

        let mut tail = header[geom_end..].trim_start();
        if let Some(after_lp) = tail.strip_prefix("(0x") {
            if let Some((_, rest)) = after_lp.split_once(')') {
                tail = rest.trim_start();
            }
        }
        let orientation = tail
            .split('(')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        outputs.push(OledPanel {
            name: name.to_string(),
            geometry,
            crtc: crtc_val,
            edid_sha256: sha256_fn(&raw_edid),
            matrix: mat_val,
            filter: flt_val,
            panning,
            orientation,
        });
    }

    let active: Vec<String> = outputs.iter().map(|o| o.name.clone()).collect();
    let panel = outputs
        .into_iter()
        .find(|o| o.name == OLED_OUTPUT)
        .ok_or_else(|| DomainError::Unsupported("panel eDP-1 tidak aktif.".into()))?;

    Ok(OledView {
        frame,
        panel,
        active,
    })
}
