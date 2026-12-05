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
    Pass(String),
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
            let profile = args
                .get(1)
                .cloned()
                .ok_or_else(|| DomainError::InvalidArgument("Usage: wifi pass \"PROFILE\"".into()))?;
            Ok(WifiAction::Pass(profile))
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
wifi pass \"PROFILE\"
Kontrol Wi-Fi melalui NetworkManager. Tanpa argumen: status.\n";

pub const HOTSPOT_HELP: &str = "\
hotspot [setup|status|on|off]
hotspot setup   simpan nama, password dan band 2.4/5 GHz tanpa menyalakan
hotspot on      nyalakan; Enter mempertahankan nama/password tersimpan
hotspot off     matikan hotspot dan lepas antarmuka miliknya
hotspot status  baca keadaan; tidak mengubah koneksi\n";
