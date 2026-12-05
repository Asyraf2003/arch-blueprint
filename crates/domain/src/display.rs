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
pub enum LayarAction {
    Help,
    Status,
    Next,
    Set(LayarMode),
}

pub fn parse_layar_args(args: &[String]) -> DomainResult<LayarAction> {
    if args.is_empty() {
        return Ok(LayarAction::Status);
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
Usage: layar [status | laptop | duplikat | perluas | eksternal | next]
Atur tata letak layar laptop + eksternal via RandR.
Tanpa argumen: tampilkan mode layar aktif.\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WpAction {
    Help,
    On,
    Off,
    Nakal,
    Cycle,
}

pub fn parse_wp_args(args: &[String]) -> DomainResult<WpAction> {
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument("wp: too many arguments".into()));
    }
    match args.first().map(String::as_str) {
        None | Some("-h" | "--help" | "help") => Ok(WpAction::Help),
        Some("on") => Ok(WpAction::On),
        Some("off") => Ok(WpAction::Off),
        Some("nakal") => Ok(WpAction::Nakal),
        Some("cycle") => Ok(WpAction::Cycle),
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "wp: invalid `{other}` (expected on|off|nakal|cycle)"
        ))),
    }
}

pub fn next_wp_cycle(previous: &str) -> WpAction {
    match previous.to_ascii_lowercase().as_str() {
        "nakal" => WpAction::On,
        "on" => WpAction::Off,
        _ => WpAction::Nakal,
    }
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

pub const WP_HELP: &str = "\
Wallpaper Zenbook — tiga tampilan, seluruh gambar tanpa crop.
  wp on     wallpaper gunung (default / mode AI)
  wp nakal  graffiti MAD SCIENTIST
  wp off    background hitam (mode kerja)
  wp cycle  Nakal -> Default -> Hitam -> Nakal
  wp        tampilkan petunjuk ini\n";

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
F4: hentikan auto dan pertahankan level manual.\n";
