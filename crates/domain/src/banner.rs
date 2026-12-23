/// Pure-domain formatting and parsing for the interactive terminal startup banner.
///
/// Format:
/// `HH.MM • hari/DD/MM/YYYY • BAT • RAM • WIFI • BT`
/// Example:
/// `19.25 • rabu/23/12/2026 • 93% • 4.5gb/13.3gb • IDN School (58Mbps) • off`

const WIB_OFFSET_SECS: i64 = 7 * 3600;
const SECS_PER_DAY: i64 = 86_400;
const BYTES_PER_GIB: f64 = 1024.0 * 1024.0 * 1024.0;

const INDONESIAN_DAYS: [&str; 7] = [
    "minggu", "senin", "selasa", "rabu", "kamis", "jumat", "sabtu",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryBannerState {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RamBannerState {
    pub used_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WifiBannerState {
    Connected {
        ssid: String,
        bitrate_mbps: Option<f64>,
    },
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BluetoothBannerState {
    Connected(Vec<String>),
    On,
    Off,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TerminalBannerData {
    pub unix_secs: i64,
    pub battery: Option<BatteryBannerState>,
    pub ram: Option<RamBannerState>,
    pub wifi: WifiBannerState,
    pub bluetooth: BluetoothBannerState,
}

/// Converts days since 1970-01-01 into proleptic Gregorian `(year, month, day)`.
/// Howard Hinnant's civil-from-days algorithm (exact, allocation-free, TZ-independent).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

/// Returns `(HH.MM, hari/DD/MM/YYYY)` in 24-hour WIB (`UTC+7`) with lowercase Indonesian weekday.
pub fn format_wib_time_and_date(unix_secs: i64) -> (String, String) {
    let wib_secs = unix_secs.saturating_add(WIB_OFFSET_SECS);
    let days = wib_secs.div_euclid(SECS_PER_DAY);
    let secs_of_day = wib_secs.rem_euclid(SECS_PER_DAY);

    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;

    // 1970-01-01 was Thursday (index 4 in Sunday=0..Saturday=6).
    let wday = (days + 4).rem_euclid(7) as usize;
    let (year, month, day) = civil_from_days(days);

    let time_str = format!("{hour:02}.{minute:02}");
    let date_str = format!(
        "{}/{day:02}/{month:02}/{year:04}",
        INDONESIAN_DAYS[wday]
    );
    (time_str, date_str)
}

fn format_gb_value(bytes: u64) -> String {
    let tenths = ((bytes as f64 / BYTES_PER_GIB) * 10.0).round() as u64;
    let whole = tenths / 10;
    let frac = tenths % 10;
    if frac == 0 {
        format!("{whole}gb")
    } else {
        format!("{whole}.{frac}gb")
    }
}

/// Formats RAM as `used/total` in compact GiB (e.g. `4gb/16gb` or `4.5gb/13.3gb`).
pub fn format_ram_gb(used_bytes: u64, total_bytes: u64) -> String {
    format!(
        "{}/{}",
        format_gb_value(used_bytes),
        format_gb_value(total_bytes)
    )
}

/// Formats instant kernel Wi-Fi link bitrate compactly (e.g. `58Mbps`, `6.5Mbps`).
pub fn format_bitrate_mbps(mbps: f64) -> String {
    if !mbps.is_finite() || mbps <= 0.0 {
        return String::new();
    }
    if mbps >= 10.0 {
        format!("{}Mbps", mbps.round() as u64)
    } else {
        let tenths = (mbps * 10.0).round() as u64;
        let whole = tenths / 10;
        let frac = tenths % 10;
        if frac == 0 {
            format!("{whole}Mbps")
        } else {
            format!("{whole}.{frac}Mbps")
        }
    }
}

/// Decodes `\xHH` byte escapes emitted by `iw` for non-ASCII SSIDs.
pub fn unescape_iw_ssid(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 3 < bytes.len() && bytes[i] == b'\\' && bytes[i + 1] == b'x' {
            let hi = (bytes[i + 2] as char).to_digit(16);
            let lo = (bytes[i + 3] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_iw_bitrate_value(rhs: &str) -> Option<f64> {
    let mut parts = rhs.split_whitespace();
    let val = parts.next()?.parse::<f64>().ok()?;
    if !val.is_finite() || val <= 0.0 {
        return None;
    }
    let unit = parts.next().unwrap_or("MBit/s").to_ascii_lowercase();
    if unit.starts_with("gbit") || unit.starts_with("gbps") {
        Some(val * 1000.0)
    } else if unit.starts_with("kbit") || unit.starts_with("kbps") {
        Some(val / 1000.0)
    } else {
        Some(val)
    }
}

/// Parses `iw dev <iface> link` output (pure kernel `nl80211` state, zero network probes).
pub fn parse_iw_link_output(raw: &str) -> WifiBannerState {
    let mut ssid: Option<String> = None;
    let mut rx_mbps: Option<f64> = None;
    let mut tx_mbps: Option<f64> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Not connected") {
            return WifiBannerState::Off;
        }
        if let Some(rest) = trimmed.strip_prefix("SSID:") {
            let decoded = unescape_iw_ssid(rest.trim());
            if !decoded.is_empty() {
                ssid = Some(decoded);
            }
        } else if let Some(rest) = trimmed.strip_prefix("rx bitrate:") {
            rx_mbps = parse_iw_bitrate_value(rest.trim());
        } else if let Some(rest) = trimmed.strip_prefix("tx bitrate:") {
            tx_mbps = parse_iw_bitrate_value(rest.trim());
        }
    }

    match ssid {
        Some(ssid) => WifiBannerState::Connected {
            ssid,
            bitrate_mbps: rx_mbps.or(tx_mbps),
        },
        None => WifiBannerState::Off,
    }
}

/// Renders the single-line interactive terminal status banner.
/// Uses ` • ` separator and restrained OLED-friendly ANSI colors when `color` is true.
pub fn render_terminal_banner(data: &TerminalBannerData, color: bool) -> String {
    let (time_str, date_str) = format_wib_time_and_date(data.unix_secs);

    let sep = if color { "\x1b[90m • \x1b[0m" } else { " • " };

    let time_part = if color {
        format!("\x1b[1;97m{time_str}\x1b[0m")
    } else {
        time_str
    };

    let date_part = if color {
        format!("\x1b[37m{date_str}\x1b[0m")
    } else {
        date_str
    };

    let bat_part = match &data.battery {
        Some(bat) => {
            let label = if bat.charging {
                format!("{}%+", bat.percent)
            } else {
                format!("{}%", bat.percent)
            };
            if color {
                let code = if bat.charging || bat.percent >= 50 {
                    "32"
                } else if bat.percent >= 20 {
                    "33"
                } else {
                    "1;31"
                };
                format!("\x1b[{code}m{label}\x1b[0m")
            } else {
                label
            }
        }
        None => {
            if color {
                "\x1b[90m-\x1b[0m".into()
            } else {
                "-".into()
            }
        }
    };

    let ram_part = match &data.ram {
        Some(ram) if ram.total_bytes > 0 => {
            let label = format_ram_gb(ram.used_bytes, ram.total_bytes);
            if color {
                let pct = (ram.used_bytes as f64 / ram.total_bytes as f64) * 100.0;
                let code = if pct >= 90.0 {
                    "1;31"
                } else if pct >= 75.0 {
                    "33"
                } else {
                    "36"
                };
                format!("\x1b[{code}m{label}\x1b[0m")
            } else {
                label
            }
        }
        _ => {
            if color {
                "\x1b[90m-\x1b[0m".into()
            } else {
                "-".into()
            }
        }
    };

    let wifi_part = match &data.wifi {
        WifiBannerState::Connected { ssid, bitrate_mbps } => {
            let speed = bitrate_mbps
                .map(format_bitrate_mbps)
                .filter(|s| !s.is_empty());
            match (color, speed) {
                (true, Some(sp)) => format!("\x1b[97m{ssid}\x1b[0m \x1b[90m({sp})\x1b[0m"),
                (true, None) => format!("\x1b[97m{ssid}\x1b[0m"),
                (false, Some(sp)) => format!("{ssid} ({sp})"),
                (false, None) => ssid.clone(),
            }
        }
        WifiBannerState::Off => {
            if color {
                "\x1b[90moff\x1b[0m".into()
            } else {
                "off".into()
            }
        }
    };

    let bt_part = match &data.bluetooth {
        BluetoothBannerState::Connected(devices) if !devices.is_empty() => {
            let names = devices.join(", ");
            if color {
                format!("\x1b[94m{names}\x1b[0m")
            } else {
                names
            }
        }
        BluetoothBannerState::On => {
            if color {
                "\x1b[94mon\x1b[0m".into()
            } else {
                "on".into()
            }
        }
        BluetoothBannerState::Off | BluetoothBannerState::Connected(_) => {
            if color {
                "\x1b[90moff\x1b[0m".into()
            } else {
                "off".into()
            }
        }
    };

    format!("{time_part}{sep}{date_part}{sep}{bat_part}{sep}{ram_part}{sep}{wifi_part}{sep}{bt_part}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wib_time_and_date_crosses_utc_midnight_correctly() {
        // 2026-12-23 18:00:00 UTC == 2026-12-24 01:00:00 WIB (Thursday = kamis)
        // Compute epoch for 2026-12-23 12:17:00 UTC == 2026-12-23 19:17:00 WIB (Wednesday = rabu)
        // Days from 1970-01-01 to 2026-12-23:
        // 1970..2026 = 56 years, leap years: 1972..2024 => (2024-1972)/4 + 1 = 14 leap years
        // 56*365 + 14 = 20454 days to 2026-01-01; Dec 23 is day 357 (index 356) -> 20810 days
        let day_2026_12_23_utc = 20_810 * SECS_PER_DAY;
        let (t, d) = format_wib_time_and_date(day_2026_12_23_utc + 12 * 3600 + 17 * 60);
        assert_eq!(t, "19.17");
        assert_eq!(d, "rabu/23/12/2026");

        // 18:00 UTC on Dec 23 -> 01:00 WIB on Dec 24 (kamis)
        let (t2, d2) = format_wib_time_and_date(day_2026_12_23_utc + 18 * 3600);
        assert_eq!(t2, "01.00");
        assert_eq!(d2, "kamis/24/12/2026");
    }

    #[test]
    fn ram_formatting_drops_trailing_zero_and_keeps_tenths() {
        let gib = 1024u64 * 1024 * 1024;
        assert_eq!(format_ram_gb(4 * gib, 16 * gib), "4gb/16gb");
        assert_eq!(
            format_ram_gb((4.51 * gib as f64) as u64, (13.29 * gib as f64) as u64),
            "4.5gb/13.3gb"
        );
    }

    #[test]
    fn iw_link_parser_extracts_ssid_and_instant_bitrate() {
        let sample = "\
Connected to 4c:d6:29:12:31:70 (on wlp98s0)
\tSSID: IDN School
\tfreq: 2462.0
\tsignal: -77 dBm
\trx bitrate: 57.8 MBit/s VHT-MCS 5 short GI VHT-NSS 1
\ttx bitrate: 52.0 MBit/s MCS 5
";
        assert_eq!(
            parse_iw_link_output(sample),
            WifiBannerState::Connected {
                ssid: "IDN School".into(),
                bitrate_mbps: Some(57.8),
            }
        );

        let tx_only = "\
Connected to aa:bb:cc:dd:ee:ff (on wlp98s0)
\tSSID: Cafe\\xe2\\x80\\x99s WiFi
\ttx bitrate: 6.5 MBit/s
";
        assert_eq!(
            parse_iw_link_output(tx_only),
            WifiBannerState::Connected {
                ssid: "Cafe\u{2019}s WiFi".into(),
                bitrate_mbps: Some(6.5),
            }
        );

        assert_eq!(parse_iw_link_output("Not connected.\n"), WifiBannerState::Off);
    }

    #[test]
    fn render_plain_and_colored_banner() {
        let gib = 1024u64 * 1024 * 1024;
        let data = TerminalBannerData {
            unix_secs: 20_810 * SECS_PER_DAY + 12 * 3600 + 17 * 60,
            battery: Some(BatteryBannerState {
                percent: 93,
                charging: false,
            }),
            ram: Some(RamBannerState {
                used_bytes: 4 * gib,
                total_bytes: 16 * gib,
            }),
            wifi: WifiBannerState::Connected {
                ssid: "IDN School".into(),
                bitrate_mbps: Some(57.8),
            },
            bluetooth: BluetoothBannerState::Off,
        };
        assert_eq!(
            render_terminal_banner(&data, false),
            "19.17 • rabu/23/12/2026 • 93% • 4gb/16gb • IDN School (58Mbps) • off\n"
        );
        let colored = render_terminal_banner(&data, true);
        assert!(colored.contains("\x1b[1;97m19.17\x1b[0m"));
        assert!(colored.contains("\x1b[90m • \x1b[0m"));
        assert!(colored.contains("IDN School"));
        assert!(colored.contains("(58Mbps)"));
    }
}
