use crate::{DomainError, DomainResult};

pub const VPN_PROFILE: &str = "proton-wg";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpnAction {
    Help,
    Status,
    On,
    Off,
    Toggle,
}

pub fn parse_vpn_args(args: &[String]) -> DomainResult<VpnAction> {
    if args.len() != 1 {
        return Err(DomainError::InvalidArgument(
            "Usage: vpn on|off|status|toggle".into(),
        ));
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => Ok(VpnAction::Help),
        "status" => Ok(VpnAction::Status),
        "on" => Ok(VpnAction::On),
        "off" => Ok(VpnAction::Off),
        "toggle" => Ok(VpnAction::Toggle),
        other => Err(DomainError::InvalidArgument(format!(
            "vpn: invalid `{other}` (expected on|off|status|toggle)"
        ))),
    }
}

pub fn is_valid_mac(mac: &str) -> bool {
    let parts: Vec<&str> = mac.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtAction {
    Help,
    Status,
    On,
    Off,
    List,
    Paired,
    Scan(u32),
    Connect(String),
    Disconnect(String),
    Pair(String),
    Trust(String),
    Untrust(String),
    Remove(String),
    Info(String),
}

pub fn parse_bt_args(args: &[String], is_guest: bool) -> DomainResult<BtAction> {
    let cmd = args.first().map(String::as_str).unwrap_or("status");
    let arg = args.get(1).map(String::as_str);

    if is_guest && matches!(cmd, "pair" | "trust" | "untrust" | "remove") {
        return Err(DomainError::Unsupported(
            "Guest Bluetooth: pair/trust/remove are disabled; stored pairs remain owned by the system."
                .into(),
        ));
    }

    match cmd {
        "-h" | "--help" | "help" => Ok(BtAction::Help),
        "status" => Ok(BtAction::Status),
        "on" => Ok(BtAction::On),
        "off" => Ok(BtAction::Off),
        "list" => Ok(BtAction::List),
        "paired" => Ok(BtAction::Paired),
        "scan" => {
            let secs = match arg {
                Some(raw) => raw.parse::<u32>().map_err(|_| {
                    DomainError::InvalidArgument(format!("bt scan: invalid seconds `{raw}`"))
                })?,
                None => 10,
            };
            Ok(BtAction::Scan(secs))
        }
        "connect" | "disconnect" | "pair" | "trust" | "untrust" | "remove" | "info" => {
            let mac = arg.ok_or_else(|| {
                DomainError::InvalidArgument(format!("Usage: bt {cmd} <MAC>"))
            })?;
            if is_guest && !is_valid_mac(mac) {
                return Err(DomainError::InvalidArgument(format!(
                    "bt {cmd}: invalid MAC `{mac}`"
                )));
            }
            let mac = mac.to_string();
            Ok(match cmd {
                "connect" => BtAction::Connect(mac),
                "disconnect" => BtAction::Disconnect(mac),
                "pair" => BtAction::Pair(mac),
                "trust" => BtAction::Trust(mac),
                "untrust" => BtAction::Untrust(mac),
                "remove" => BtAction::Remove(mac),
                _ => BtAction::Info(mac),
            })
        }
        other => Err(DomainError::InvalidArgument(format!(
            "bt: unknown subcommand `{other}`"
        ))),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiConnectTarget {
    Uuid {
        uuid: String,
        bssid: Option<String>,
    },
    SsidOrBssid {
        target: String,
        password: Option<String>,
        bssid: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortalAction {
    Link,
    Open,
    Skip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiAction {
    Help,
    Status,
    On,
    Off,
    List,
    Saved,
    Disconnect(Option<String>),
    Connect(WifiConnectTarget),
    Portal(PortalAction),
    Forget(String),
    Pass(Option<String>),
    Qr(Option<String>),
}

pub fn parse_wifi_args(args: &[String]) -> DomainResult<WifiAction> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(WifiAction::Status);
    };
    match first {
        "-h" | "--help" | "help" => Ok(WifiAction::Help),
        "status" => Ok(WifiAction::Status),
        "on" => Ok(WifiAction::On),
        "off" => Ok(WifiAction::Off),
        "list" => Ok(WifiAction::List),
        "saved" => Ok(WifiAction::Saved),
        "disconnect" => {
            if args.len() > 2 {
                return Err(DomainError::InvalidArgument(
                    "Usage: wifi disconnect [INTERFACE]".into(),
                ));
            }
            Ok(WifiAction::Disconnect(args.get(1).cloned()))
        }
        "connect" => {
            if args.len() < 2 {
                return Err(DomainError::InvalidArgument(
                    "Usage: wifi connect SSID [PASSWORD] [--bssid MAC] | --uuid UUID [--bssid MAC]"
                        .into(),
                ));
            }
            if args[1] == "--uuid" {
                let uuid = args.get(2).cloned().ok_or_else(|| {
                    DomainError::InvalidArgument(
                        "Usage: wifi connect --uuid UUID [--bssid MAC]".into(),
                    )
                })?;
                let bssid = match args.len() {
                    3 => None,
                    5 if args[3] == "--bssid" && is_valid_mac(&args[4]) => Some(args[4].clone()),
                    _ => {
                        return Err(DomainError::InvalidArgument(
                            "Usage: wifi connect --uuid UUID [--bssid MAC]".into(),
                        ))
                    }
                };
                return Ok(WifiAction::Connect(WifiConnectTarget::Uuid { uuid, bssid }));
            }
            let target = args[1].clone();
            let mut password: Option<String> = None;
            let mut bssid: Option<String> = None;
            let mut i = 2usize;
            while i < args.len() {
                let tok = args[i].as_str();
                if tok == "--bssid" {
                    if bssid.is_some() || i + 1 >= args.len() {
                        return Err(DomainError::InvalidArgument(
                            "--bssid requires one MAC".into(),
                        ));
                    }
                    bssid = Some(args[i + 1].clone());
                    i += 2;
                } else if tok.starts_with("--") {
                    return Err(DomainError::InvalidArgument(format!(
                        "unknown option {tok}"
                    )));
                } else {
                    if password.is_some() {
                        return Err(DomainError::InvalidArgument("extra argument".into()));
                    }
                    password = Some(args[i].clone());
                    i += 1;
                }
            }
            if let Some(ref mac) = bssid {
                if !is_valid_mac(mac) {
                    return Err(DomainError::InvalidArgument("invalid BSSID".into()));
                }
                if is_valid_mac(&target) {
                    return Err(DomainError::InvalidArgument(
                        "choose either BSSID target or SSID --bssid".into(),
                    ));
                }
            }
            Ok(WifiAction::Connect(WifiConnectTarget::SsidOrBssid {
                target,
                password,
                bssid,
            }))
        }
        "portal" => match args.get(1).map(String::as_str).unwrap_or("link") {
            "link" => Ok(WifiAction::Portal(PortalAction::Link)),
            "open" => Ok(WifiAction::Portal(PortalAction::Open)),
            "skip" => Ok(WifiAction::Portal(PortalAction::Skip)),
            _ => Err(DomainError::InvalidArgument(
                "Usage: wifi portal [open|skip]".into(),
            )),
        },
        "forget" => {
            let profile = args
                .get(1)
                .cloned()
                .ok_or_else(|| DomainError::InvalidArgument("Usage: wifi forget \"PROFILE\"".into()))?;
            Ok(WifiAction::Forget(profile))
        }
        "pass" => {
            if args.len() > 2 {
                return Err(DomainError::InvalidArgument(
                    "Usage: wifi pass [\"PROFILE\"]".into(),
                ));
            }
            let profile = match args.get(1) {
                None => None,
                Some(raw) if raw.trim().is_empty() => {
                    return Err(DomainError::InvalidArgument(
                        "Usage: wifi pass [\"PROFILE\"]".into(),
                    ));
                }
                Some(raw) => Some(raw.clone()),
            };
            Ok(WifiAction::Pass(profile))
        }
        "qr" => {
            if args.len() > 2 {
                return Err(DomainError::InvalidArgument(
                    "Usage: wifi qr [IMAGE_FILE]".into(),
                ));
            }
            let image = match args.get(1) {
                None => None,
                Some(raw) if raw.trim().is_empty() => {
                    return Err(DomainError::InvalidArgument(
                        "Usage: wifi qr [IMAGE_FILE]".into(),
                    ));
                }
                Some(raw) => Some(raw.clone()),
            };
            Ok(WifiAction::Qr(image))
        }
        other => Err(DomainError::InvalidArgument(format!(
            "wifi: unknown subcommand `{other}`"
        ))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotspotAction {
    Help,
    Status,
    On,
    Off,
    Setup,
}

pub fn parse_hotspot_args(args: &[String]) -> DomainResult<HotspotAction> {
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument(
            "Usage: hotspot [setup|status|on|off]".into(),
        ));
    }
    match args.first().map(String::as_str) {
        None => Ok(HotspotAction::Status),
        Some("-h" | "--help" | "help") => Ok(HotspotAction::Help),
        Some("status") => Ok(HotspotAction::Status),
        Some("on") => Ok(HotspotAction::On),
        Some("off") => Ok(HotspotAction::Off),
        Some("setup") => Ok(HotspotAction::Setup),
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "hotspot: invalid `{other}` (expected setup|status|on|off)"
        ))),
    }
}

pub fn parse_active_wifi_connection(nmcli_active_lines: &str) -> String {
    for line in nmcli_active_lines.lines() {
        if let Some((name, kind)) = line.rsplit_once(':') {
            if kind == "802-11-wireless" || kind == "wifi" {
                return name.to_string();
            }
        }
    }
    "NONE".to_string()
}

pub fn select_active_wifi_profile(
    nmcli_active_lines: &str,
    hotspot_profile: &str,
) -> Option<(String, String)> {
    for line in nmcli_active_lines.lines() {
        let mut parts = line.splitn(3, ':');
        let Some(uuid) = parts.next() else {
            continue;
        };
        let Some(kind) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        if uuid.is_empty() || name.is_empty() {
            continue;
        }
        if kind != "802-11-wireless" && kind != "wifi" {
            continue;
        }
        if name == hotspot_profile {
            continue;
        }
        return Some((uuid.to_string(), name.to_string()));
    }
    None
}

pub fn parse_saved_wifi_connections(nmcli_saved_lines: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in nmcli_saved_lines.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 3 && (parts[1] == "802-11-wireless" || parts[1] == "wifi") {
            let dev = if parts[2].is_empty() { "-" } else { parts[2] };
            out.push((parts[0].to_string(), dev.to_string()));
        }
    }
    out
}

pub fn select_wifi_disconnect_interface(
    device_status_lines: &str,
    requested: Option<&str>,
) -> DomainResult<String> {
    let interfaces: Vec<String> = device_status_lines
        .lines()
        .filter_map(|line| {
            let (dev, kind) = line.split_once(':')?;
            if kind == "wifi" {
                Some(dev.to_string())
            } else {
                None
            }
        })
        .collect();

    match requested {
        None => {
            if interfaces.len() == 1 {
                Ok(interfaces[0].clone())
            } else {
                Err(DomainError::InvalidArgument(
                    "Wi-Fi interface absent or ambiguous; use wifi disconnect INTERFACE".into(),
                ))
            }
        }
        Some(target) => {
            if interfaces.iter().any(|i| i == target) {
                Ok(target.to_string())
            } else {
                Err(DomainError::InvalidArgument(
                    "selected interface is not a NetworkManager Wi-Fi device".into(),
                ))
            }
        }
    }
}

pub fn validate_hotspot_credentials(ssid: &str, password: &str) -> DomainResult<()> {
    if ssid.is_empty() || ssid.len() > 32 || ssid.bytes().any(|b| b < 32) {
        return Err(DomainError::InvalidArgument(
            "nama Wi-Fi perlu 1-32 byte tanpa karakter kontrol.".into(),
        ));
    }
    if !(8..=63).contains(&password.len())
        || !password.bytes().all(|b| (32..=126).contains(&b))
    {
        return Err(DomainError::InvalidArgument(
            "password perlu 8-63 karakter ASCII.".into(),
        ));
    }
    Ok(())
}

pub const VPN_HELP: &str = "\
vpn {on|off|status|toggle}
Mengendalikan tepat satu profil NetworkManager WireGuard bernama proton-wg.
Profil/kunci diurus NetworkManager; on/off/toggle mengubah koneksi, status hanya membaca.\n";

pub const BT_HELP: &str = "\
bt {on|off|status|list|paired}
bt scan [seconds]
bt {connect|disconnect|pair|trust|untrust|remove|info} MAC
Kontrol Bluetooth native; tanpa argumen membaca status. MAC adalah alamat dari bt list/paired.
Alur headset baru: bt on → bt scan 15 → bt pair MAC → bt trust MAC → bt connect MAC.\n";

pub const WIFI_HELP: &str = "\
wifi {status|on|off|list|saved|disconnect}
wifi connect \"SSID\" [PASSWORD] [--bssid MAC]
wifi connect --uuid UUID [--bssid MAC]
wifi portal [open|skip]
wifi forget \"PROFILE\"
wifi pass [\"PROFILE\"]
wifi qr [FILE]
Kontrol Wi-Fi melalui NetworkManager. Tanpa argumen: status.
wifi pass menampilkan password dan kode QR Wi-Fi yang sedang terhubung; beri \"PROFILE\" untuk profil tersimpan.
wifi qr memindai kode QR Wi-Fi lewat kamera PC (atau gambar FILE) lalu langsung menyambungkan.\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiQrSecurity {
    Wpa,
    Wep,
    NoPass,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiQrConfig {
    pub ssid: String,
    pub password: Option<String>,
    pub security: WifiQrSecurity,
    pub hidden: bool,
}

pub fn escape_wifi_qr_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub fn format_wifi_qr_payload(
    ssid: &str,
    password: Option<&str>,
    key_mgmt: &str,
    hidden: bool,
) -> String {
    let km = key_mgmt.trim().to_ascii_lowercase();
    let psk = password.filter(|p| !p.is_empty());
    let sec = if psk.is_none() || km == "open" || km == "owe" || km == "nopass" {
        "nopass"
    } else if km == "none" || km.contains("wep") {
        "WEP"
    } else {
        "WPA"
    };

    let mut out = format!("WIFI:T:{sec};S:{};", escape_wifi_qr_field(ssid));
    if let Some(pw) = psk {
        if sec != "nopass" {
            out.push_str(&format!("P:{};", escape_wifi_qr_field(pw)));
        }
    }
    if hidden {
        out.push_str("H:true;");
    }
    out.push(';');
    out
}

fn unescape_wifi_qr_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            } else {
                out.push('\\');
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn parse_wifi_qr_payload(raw: &str) -> DomainResult<WifiQrConfig> {
    let trimmed = raw.trim();
    let body = trimmed
        .strip_prefix("WIFI:")
        .or_else(|| trimmed.strip_prefix("wifi:"))
        .ok_or_else(|| {
            DomainError::InvalidArgument("QR bukan format Wi-Fi (harus diawali WIFI:).".into())
        })?;

    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut escaped = false;
    for ch in body.chars() {
        if escaped {
            cur.push('\\');
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == ';' {
            if !cur.is_empty() {
                fields.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if escaped {
        cur.push('\\');
    }
    if !cur.is_empty() {
        fields.push(cur);
    }

    let mut ssid: Option<String> = None;
    let mut password: Option<String> = None;
    let mut sec_raw: Option<String> = None;
    let mut hidden = false;

    for field in fields {
        let Some((k, v)) = field.split_once(':') else {
            continue;
        };
        let val = unescape_wifi_qr_field(v);
        match k.trim().to_ascii_uppercase().as_str() {
            "S" => ssid = Some(val),
            "P" => {
                if !val.is_empty() {
                    password = Some(val);
                }
            }
            "T" => sec_raw = Some(val.trim().to_ascii_uppercase()),
            "H" => {
                let low = val.trim().to_ascii_lowercase();
                hidden = matches!(low.as_str(), "true" | "1" | "yes");
            }
            _ => {}
        }
    }

    let ssid = ssid
        .filter(|s| !s.is_empty())
        .ok_or_else(|| DomainError::InvalidArgument("QR Wi-Fi tidak memiliki SSID (S:).".into()))?;

    let security = match sec_raw.as_deref() {
        Some("NOPASS" | "") => WifiQrSecurity::NoPass,
        Some("WEP") => WifiQrSecurity::Wep,
        Some("WPA" | "WPA2" | "WPA3" | "SAE" | "WPA2-EAP") => WifiQrSecurity::Wpa,
        None => {
            if password.is_some() {
                WifiQrSecurity::Wpa
            } else {
                WifiQrSecurity::NoPass
            }
        }
        Some(_) => WifiQrSecurity::Wpa,
    };

    Ok(WifiQrConfig {
        ssid,
        password: if security == WifiQrSecurity::NoPass {
            None
        } else {
            password
        },
        security,
        hidden,
    })
}

/// Render a QR matrix (`width x width`, LSB=1 is dark module) into compact, high-contrast
/// UTF-8 half-block lines with a 2-module white quiet zone for instant phone scanning on OLED.
pub fn render_qr_halfblock(width: usize, modules: &[u8]) -> DomainResult<String> {
    if width == 0 || modules.len() < width.saturating_mul(width) {
        return Err(DomainError::InvalidArgument("matriks QR tidak valid.".into()));
    }
    let margin = 2usize;
    let total = width + margin * 2;
    let is_dark = |x: usize, y: usize| -> bool {
        if x < margin || y < margin || x >= width + margin || y >= width + margin {
            return false;
        }
        let mx = x - margin;
        let my = y - margin;
        (modules[my * width + mx] & 1) == 1
    };

    let mut out = String::with_capacity((total / 2 + 1) * (total * 3 + 16));
    let mut y = 0usize;
    while y < total {
        out.push_str("\x1b[30;47m");
        for x in 0..total {
            let top = is_dark(x, y);
            let bot = if y + 1 < total {
                is_dark(x, y + 1)
            } else {
                false
            };
            let ch = match (top, bot) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            };
            out.push(ch);
        }
        out.push_str("\x1b[0m\n");
        y += 2;
    }
    Ok(out)
}

pub const HOTSPOT_HELP: &str = "\
hotspot [setup|status|on|off]
hotspot setup   simpan nama, password dan band 2.4/5 GHz tanpa menyalakan
hotspot on      nyalakan; Enter mempertahankan nama/password tersimpan
hotspot off     matikan hotspot dan lepas antarmuka miliknya
hotspot status  baca keadaan; tidak mengubah koneksi\n";

/// Band-aware Wi-Fi ranking heuristic (2.4 GHz, 5 GHz, 6 GHz).
/// Explicit host heuristic; never a direct Internet speed measurement.
pub fn wifi_band_score(signal: i32, frequency_mhz: i32) -> i32 {
    if (4900..5900).contains(&frequency_mhz) {
        if signal >= 55 {
            signal.min(75) + 25
        } else {
            signal - 10
        }
    } else if (2400..2500).contains(&frequency_mhz) {
        signal.min(75)
    } else if (5925..=7125).contains(&frequency_mhz) {
        if signal >= 55 {
            signal.min(75) + 20
        } else {
            signal - 10
        }
    } else {
        -1000
    }
}

/// Pure RTT-feedback controller for Taskfirst CAKE bandwidth pacing.
/// Direct Rust port of `desired/host/zenbook/taskfirst/feedback.py`.
#[derive(Debug, Clone)]
pub struct TaskfirstFeedback {
    pub baseline_ms: Option<f64>,
    pub probe_rate: Option<f64>,
    pub cap_rate: Option<f64>,
    pub last_adjust: f64,
    pub last_idle: Option<f64>,
    pub idle_since: Option<f64>,
    pub high_count: u32,
    pub low_count: u32,
    pub last_bytes: Option<(u64, u64)>,
    pub last_at: Option<f64>,
    pub loaded: bool,
    pub bad_probes: u32,
    pub step_up: f64,
    pub step_down: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskfirstFeedbackAction {
    Disabled,
    Unchanged,
    Changed,
}

impl Default for TaskfirstFeedback {
    fn default() -> Self {
        Self {
            baseline_ms: None,
            probe_rate: None,
            cap_rate: None,
            last_adjust: 0.0,
            last_idle: None,
            idle_since: None,
            high_count: 0,
            low_count: 0,
            last_bytes: None,
            last_at: None,
            loaded: false,
            bad_probes: 0,
            step_up: 0.05,
            step_down: 0.15,
        }
    }
}

impl TaskfirstFeedback {
    pub const MIN_MBPS: f64 = 10.0;
    pub const START_MBPS: f64 = 250.0;
    pub const CEILING_MBPS: f64 = 1000.0;
    pub const THRESHOLD_MS: f64 = 12.0;
    pub const LOAD_MBPS: f64 = 3.0;
    pub const ADJUST_SECS: f64 = 15.0;
    pub const IDLE_RELEASE_SECS: f64 = 45.0;
    pub const PROBE_FAIL_LIMIT: u32 = 3;

    pub fn observe(
        &mut self,
        now: f64,
        bytes_pair: Option<(u64, u64)>,
        phy_mbps: Option<f64>,
    ) -> f64 {
        let mut rate = 0.0;
        if let (Some((rx, tx)), Some((prev_rx, prev_tx)), Some(prev_at)) =
            (bytes_pair, self.last_bytes, self.last_at)
        {
            if now > prev_at && rx >= prev_rx && tx >= prev_tx {
                let delta = rx.saturating_sub(prev_rx).max(tx.saturating_sub(prev_tx));
                rate = (delta as f64) * 8.0 / ((now - prev_at) * 1_000_000.0);
            }
        }
        self.last_bytes = bytes_pair;
        self.last_at = Some(now);
        self.loaded = rate >= Self::LOAD_MBPS;
        if self.loaded {
            self.idle_since = None;
        } else if self.idle_since.is_none() {
            self.idle_since = Some(now);
        }
        if let Some(phy) = phy_mbps {
            if phy.is_finite() && phy > 0.0 {
                let ceiling = Self::CEILING_MBPS.min((phy * 0.90).max(Self::MIN_MBPS));
                if let Some(cap) = self.cap_rate {
                    self.cap_rate = Some(cap.min(ceiling));
                }
                if let Some(probe) = self.probe_rate {
                    self.probe_rate = Some(probe.min(ceiling));
                }
            }
        }
        rate
    }

    pub fn low_delay(&self, rtt_ms: f64) -> bool {
        self.baseline_ms
            .is_some_and(|base| rtt_ms - base <= Self::THRESHOLD_MS * 0.5)
    }

    pub fn rate(&self) -> Option<f64> {
        self.cap_rate.or(self.probe_rate)
    }

    pub fn step(&self, base: f64, factor: f64, phy_mbps: Option<f64>) -> f64 {
        let ceiling = match phy_mbps {
            Some(phy) if phy.is_finite() && phy > 0.0 => {
                Self::CEILING_MBPS.min((phy * 0.90).max(Self::MIN_MBPS))
            }
            _ => Self::CEILING_MBPS,
        };
        let target = (base * factor).clamp(Self::MIN_MBPS, ceiling);
        (target * 10.0).round() / 10.0
    }

    pub fn reset_idle(&mut self) {
        self.probe_rate = None;
        self.cap_rate = None;
        self.high_count = 0;
        self.low_count = 0;
        self.step_up = 0.05;
        self.step_down = 0.15;
    }

    pub fn update(
        &mut self,
        now: f64,
        rtt_ms: Option<f64>,
        traffic_mbps: f64,
        phy_mbps: Option<f64>,
    ) -> (TaskfirstFeedbackAction, String) {
        let Some(rtt) = rtt_ms else {
            self.bad_probes += 1;
            if self.bad_probes >= Self::PROBE_FAIL_LIMIT {
                self.reset_idle();
                return (TaskfirstFeedbackAction::Disabled, "probe_unavailable".into());
            }
            return (TaskfirstFeedbackAction::Unchanged, "probe_retry".into());
        };

        self.bad_probes = 0;
        if !self.loaded {
            self.high_count = 0;
            self.low_count = 0;
            self.baseline_ms = Some(match self.baseline_ms {
                None => rtt,
                Some(b) => b.min(rtt).max(b * 0.8 + rtt * 0.2),
            });
            self.last_idle = Some(now);
            if self.rate().is_some()
                && self
                    .idle_since
                    .is_some_and(|t| now - t >= Self::IDLE_RELEASE_SECS)
            {
                self.reset_idle();
                return (TaskfirstFeedbackAction::Changed, "idle_release".into());
            }
            return (TaskfirstFeedbackAction::Unchanged, "idle".into());
        }

        let Some(base) = self.baseline_ms else {
            return (TaskfirstFeedbackAction::Unchanged, "no_baseline".into());
        };
        if self.last_idle.is_none_or(|t| now - t > 1800.0) {
            return (TaskfirstFeedbackAction::Unchanged, "stale_baseline".into());
        }

        let excess = rtt - base;
        if excess > Self::THRESHOLD_MS {
            self.high_count += 1;
            self.low_count = 0;
        } else if self.low_delay(rtt) {
            self.low_count += 1;
            self.high_count = 0;
        } else {
            self.high_count = 0;
            self.low_count = 0;
        }

        if now - self.last_adjust < Self::ADJUST_SECS {
            return (TaskfirstFeedbackAction::Unchanged, "cooldown".into());
        }

        if self.high_count >= 2 {
            self.high_count = 0;
            self.step_up = 0.05;
            if self.rate().is_none() {
                let start = match phy_mbps {
                    Some(phy) if phy > 0.0 => Self::START_MBPS.min(phy * 0.90),
                    _ => Self::START_MBPS,
                };
                let seed = start.max(traffic_mbps * 1.10);
                self.probe_rate = Some(self.step(seed, 1.0, phy_mbps));
                self.last_adjust = now;
                return (TaskfirstFeedbackAction::Changed, "enter_probe".into());
            }
            let current = self.rate().unwrap();
            let basis = if traffic_mbps >= Self::MIN_MBPS {
                current.min(traffic_mbps * 1.15)
            } else {
                current
            };
            let next_rate = self.step(basis, 1.0 - self.step_down, phy_mbps);
            self.step_down = (self.step_down * 1.5).min(0.35);
            self.probe_rate = None;
            if Some(next_rate) != self.cap_rate {
                self.cap_rate = Some(next_rate);
                self.last_adjust = now;
                return (TaskfirstFeedbackAction::Changed, "reduce_delay".into());
            }
            return (TaskfirstFeedbackAction::Unchanged, "at_floor".into());
        }

        if self.low_count >= 4 && self.rate().is_some() {
            self.low_count = 0;
            self.step_down = 0.15;
            let current = self.rate().unwrap();
            let ceiling = match phy_mbps {
                Some(phy) if phy > 0.0 => Self::CEILING_MBPS.min((phy * 0.90).max(Self::MIN_MBPS)),
                _ => Self::CEILING_MBPS,
            };
            if current >= ceiling - 0.1 {
                self.reset_idle();
                self.last_adjust = now;
                return (TaskfirstFeedbackAction::Changed, "ceiling_release".into());
            }
            let next_rate = self.step(current, 1.0 + self.step_up, phy_mbps);
            self.step_up = (self.step_up * 1.5).min(0.25);
            if self.cap_rate.is_some() {
                self.cap_rate = Some(next_rate);
            } else {
                self.probe_rate = Some(next_rate);
            }
            self.last_adjust = now;
            return (TaskfirstFeedbackAction::Changed, "explore_capacity".into());
        }

        (TaskfirstFeedbackAction::Unchanged, "steady".into())
    }
}
