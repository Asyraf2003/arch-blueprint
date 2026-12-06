use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use blueprint_domain::network::{wifi_band_score, PortalAction};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::CommandRunner;

use super::json::{JsonParser, JsonVal};
use super::posix::{
    active_x11_session, atomic_write_private, boottime_secs, current_uid, ensure_private_dir,
    install_stop_signals, random_hex_16, sha256_hex, unix_now_secs, FileLockGuard,
};

const TIMER_UNIT: &str = "blueprint-wifi-smart.timer";
const WORKER_UNIT: &str = "blueprint-wifi-smart.service";
const GATE_UNIT: &str = "blueprint-wifi-smart-gate.service";
const PORTAL_UNIT: &str = "blueprint-wifi-portal.service";
const HOTSPOT_PROFILE: &str = "arch-blueprint-hotspot";
const PORTAL_URL: &str = "http://neverssl.com/";
const PORTAL_PROBE_URL: &str = "http://connectivitycheck.gstatic.com/generate_204";

#[derive(Debug, Clone)]
pub struct WifiSmartPolicy {
    pub version: i64,
    pub groups: BTreeMap<String, Vec<String>>,
    pub scan_max_age_seconds: f64,
    pub scan_min_interval_seconds: f64,
    pub confirmation_scans: i64,
    pub switch_cooldown_seconds: f64,
    pub failure_backoff_seconds: f64,
    pub minimum_signal: i32,
    pub advantage: i32,
    pub allow_metered_healthy: bool,
    pub allow_metered_failover: bool,
    pub busy_packets_per_second: f64,
    pub blocked_ssids: Vec<String>,
    pub open_bssids: Vec<(String, String)>,
    pub download_weight: f64,
    pub minimum_gain_ratio: f64,
    pub minimum_gain_mbps: f64,
    pub history_max_age_seconds: f64,
    pub max_history_entries: usize,
    pub healthy_interval_seconds: f64,
    pub degraded_interval_seconds: f64,
    pub signal_change: i32,
    pub connectivity_ttl_seconds: f64,
}

impl Default for WifiSmartPolicy {
    fn default() -> Self {
        Self {
            version: 2,
            groups: BTreeMap::new(),
            scan_max_age_seconds: 90.0,
            scan_min_interval_seconds: 120.0,
            confirmation_scans: 2,
            switch_cooldown_seconds: 300.0,
            failure_backoff_seconds: 900.0,
            minimum_signal: 35,
            advantage: 15,
            allow_metered_healthy: false,
            allow_metered_failover: true,
            busy_packets_per_second: 16.0,
            blocked_ssids: Vec::new(),
            open_bssids: Vec::new(),
            download_weight: 0.65,
            minimum_gain_ratio: 0.20,
            minimum_gain_mbps: 3.0,
            history_max_age_seconds: 604_800.0,
            max_history_entries: 128,
            healthy_interval_seconds: 300.0,
            degraded_interval_seconds: 60.0,
            signal_change: 10,
            connectivity_ttl_seconds: 300.0,
        }
    }
}

impl WifiSmartPolicy {
    pub fn from_json(v: &JsonVal) -> Self {
        let mut p = Self::default();
        if let Some(n) = v.get("version").and_then(JsonVal::as_i64) {
            p.version = n;
        }
        if let Some(obj) = v.get("groups").and_then(JsonVal::as_obj) {
            for (g, arr) in obj {
                if let Some(items) = arr.as_arr() {
                    let names = items
                        .iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect();
                    p.groups.insert(g.clone(), names);
                }
            }
        }
        if let Some(n) = v.get("scan_max_age_seconds").and_then(JsonVal::as_f64) {
            p.scan_max_age_seconds = n;
        }
        if let Some(n) = v.get("scan_min_interval_seconds").and_then(JsonVal::as_f64) {
            p.scan_min_interval_seconds = n;
        }
        if let Some(n) = v.get("confirmation_scans").and_then(JsonVal::as_i64) {
            p.confirmation_scans = n;
        }
        if let Some(n) = v.get("switch_cooldown_seconds").and_then(JsonVal::as_f64) {
            p.switch_cooldown_seconds = n;
        }
        if let Some(n) = v.get("failure_backoff_seconds").and_then(JsonVal::as_f64) {
            p.failure_backoff_seconds = n;
        }
        if let Some(n) = v.get("minimum_signal").and_then(JsonVal::as_i64) {
            p.minimum_signal = n as i32;
        }
        if let Some(n) = v.get("advantage").and_then(JsonVal::as_i64) {
            p.advantage = n as i32;
        }
        if let Some(c) = v.get("cost") {
            if let Some(b) = c.get("allow_metered_healthy").and_then(JsonVal::as_bool) {
                p.allow_metered_healthy = b;
            }
            if let Some(b) = c.get("allow_metered_failover").and_then(JsonVal::as_bool) {
                p.allow_metered_failover = b;
            }
        }
        if let Some(n) = v
            .get("activity")
            .and_then(|a| a.get("busy_packets_per_second"))
            .and_then(JsonVal::as_f64)
        {
            p.busy_packets_per_second = n;
        }
        if let Some(t) = v.get("trust") {
            if let Some(arr) = t.get("blocked_ssids").and_then(JsonVal::as_arr) {
                p.blocked_ssids = arr
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect();
            }
            if let Some(arr) = t.get("open_bssids").and_then(JsonVal::as_arr) {
                for item in arr {
                    if let (Some(ssid), Some(bssid)) = (
                        item.get("ssid").and_then(JsonVal::as_str),
                        item.get("bssid").and_then(JsonVal::as_str),
                    ) {
                        p.open_bssids
                            .push((ssid.to_string(), bssid.to_ascii_lowercase()));
                    }
                }
            }
        }
        if let Some(pf) = v.get("performance") {
            if let Some(n) = pf.get("download_weight").and_then(JsonVal::as_f64) {
                p.download_weight = n;
            }
            if let Some(n) = pf.get("minimum_gain_ratio").and_then(JsonVal::as_f64) {
                p.minimum_gain_ratio = n;
            }
            if let Some(n) = pf.get("minimum_gain_mbps").and_then(JsonVal::as_f64) {
                p.minimum_gain_mbps = n;
            }
            if let Some(n) = pf.get("history_max_age_seconds").and_then(JsonVal::as_f64) {
                p.history_max_age_seconds = n;
            }
            if let Some(n) = pf.get("max_history_entries").and_then(JsonVal::as_i64) {
                p.max_history_entries = n.max(1) as usize;
            }
        }
        if let Some(ev) = v.get("evaluation") {
            if let Some(n) = ev.get("healthy_interval_seconds").and_then(JsonVal::as_f64) {
                p.healthy_interval_seconds = n;
            }
            if let Some(n) = ev.get("degraded_interval_seconds").and_then(JsonVal::as_f64) {
                p.degraded_interval_seconds = n;
            }
            if let Some(n) = ev.get("signal_change").and_then(JsonVal::as_i64) {
                p.signal_change = n as i32;
            }
            if let Some(n) = ev.get("connectivity_ttl_seconds").and_then(JsonVal::as_f64) {
                p.connectivity_ttl_seconds = n;
            }
        }
        p
    }
}

#[derive(Debug, Clone)]
pub struct ApEvidence {
    pub uuid: String,
    pub ssid: String,
    pub bssid: String,
    pub signal: i32,
    pub frequency: i32,
    pub security: String,
    pub profile_hash: String,
    pub trusted: bool,
    pub advertised_link_mbps: f64,
    pub metered: Option<bool>,
    pub active_path: String,
    pub group: Option<String>,
    pub device: String,
}

#[derive(Debug, Clone)]
pub struct PerfScore {
    pub value: f64,
    pub source: &'static str,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub estimated_link_mbps: f64,
}

pub fn evidence_key(ap: &ApEvidence) -> String {
    let payload = format!(
        "{}|{}|{}|{}",
        ap.uuid,
        ap.bssid.to_ascii_lowercase(),
        ap.security,
        ap.profile_hash
    );
    sha256_hex(payload.as_bytes())
}

fn wifi_smart_dir() -> DomainResult<PathBuf> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    Ok(home.join("bin/.wifi-smart"))
}

fn state_dir() -> DomainResult<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    Ok(base.join("arch-blueprint/wifi-smart"))
}

fn portal_runtime_dir() -> DomainResult<PathBuf> {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", current_uid())));
    Ok(base.join("arch-blueprint/wifi-portal"))
}

fn portal_state_dir() -> DomainResult<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    Ok(base.join("arch-blueprint/wifi-portal"))
}

fn load_policy() -> DomainResult<WifiSmartPolicy> {
    let p = wifi_smart_dir()?.join("policy.json");
    if p.is_file() {
        let raw = fs::read_to_string(&p)
            .map_err(|e| DomainError::Io(format!("read {}: {e}", p.display())))?;
        let val = JsonParser::parse(&raw)
            .ok_or_else(|| DomainError::Unsupported("invalid wifi-smart policy.json".into()))?;
        Ok(WifiSmartPolicy::from_json(&val))
    } else {
        Ok(WifiSmartPolicy::default())
    }
}

fn boot_id() -> String {
    fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn load_state(root: &Path) -> DomainResult<BTreeMap<String, JsonVal>> {
    let path = root.join("state.json");
    let current_boot = boot_id();
    if !path.exists() {
        let mut m = BTreeMap::new();
        m.insert("boot".into(), JsonVal::Str(current_boot));
        return Ok(m);
    }
    let meta = fs::symlink_metadata(&path)
        .map_err(|e| DomainError::Io(format!("stat {}: {e}", path.display())))?;
    if meta.file_type().is_symlink() {
        return Err(DomainError::Unsupported("state symlink refused".into()));
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))?;
    let mut map = JsonParser::parse(&raw)
        .and_then(|v| match v {
            JsonVal::Obj(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();
    if map.get("boot").and_then(JsonVal::as_str) != Some(current_boot.as_str()) {
        let history = map
            .remove("history")
            .unwrap_or_else(|| JsonVal::Obj(BTreeMap::new()));
        let mut fresh = BTreeMap::new();
        fresh.insert("boot".into(), JsonVal::Str(current_boot));
        fresh.insert("history".into(), history);
        return Ok(fresh);
    }
    Ok(map)
}

fn save_state(root: &Path, state: &BTreeMap<String, JsonVal>) -> DomainResult<()> {
    let text = format!("{}\n", JsonVal::Obj(state.clone()).to_compact_json());
    atomic_write_private(&root.join("state.json"), text.as_bytes(), 0o600)
}

fn find_mt7922_iface() -> DomainResult<String> {
    let mut matches = Vec::new();
    let entries = fs::read_dir("/sys/class/net")
        .map_err(|e| DomainError::Io(format!("read /sys/class/net: {e}")))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "bp-hotspot0" {
            continue;
        }
        let dev_dir = entry.path().join("device");
        let is_wireless = entry.path().join("wireless").is_dir() || entry.path().join("phy80211").exists();
        if !is_wireless {
            continue;
        }
        let vendor = fs::read_to_string(dev_dir.join("vendor"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let device = fs::read_to_string(dev_dir.join("device"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if vendor == "0x14c3" && device == "0x0616" {
            matches.push(name);
        }
    }
    if matches.len() != 1 {
        return Err(DomainError::Unsupported(
            "need exactly one onboard MT7922".into(),
        ));
    }
    Ok(matches.remove(0))
}

fn parse_metered(raw: &str) -> Option<bool> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.starts_with("yes") || lower == "1" || lower == "3" {
        Some(true)
    } else if lower.starts_with("no") || lower == "2" || lower == "4" {
        Some(false)
    } else {
        None
    }
}

fn parse_freq_mhz(raw: &str) -> i32 {
    raw.split_whitespace()
        .next()
        .and_then(|t| t.parse::<i32>().ok())
        .unwrap_or(0)
}

fn parse_rate_mbps(raw: &str) -> f64 {
    raw.split_whitespace()
        .next()
        .and_then(|t| t.parse::<f64>().ok())
        .unwrap_or(0.0)
}

fn nmcli_ok<R: CommandRunner>(runner: &R, args: &[&str]) -> DomainResult<String> {
    let out = runner.run("nmcli", args)?;
    if !out.success() {
        return Err(DomainError::Unsupported(format!(
            "nmcli failed: {}",
            if out.stderr.trim().is_empty() {
                out.stdout.trim()
            } else {
                out.stderr.trim()
            }
        )));
    }
    Ok(out.stdout)
}

#[derive(Debug, Clone)]
struct SavedProfile {
    uuid: String,
    ssid: String,
    key_mgmt: String,
    protos: String,
    metered: Option<bool>,
    eap_methods: String,
    eap_ca_ok: bool,
    eap_domain_ok: bool,
    profile_hash: String,
}

fn load_saved_profiles<R: CommandRunner>(runner: &R) -> DomainResult<Vec<SavedProfile>> {
    let list = nmcli_ok(
        runner,
        &["-t", "--escape", "no", "-f", "UUID,TYPE,AUTOCONNECT", "connection", "show"],
    )?;
    let mut out = Vec::new();
    for line in list.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() < 3 {
            continue;
        }
        let (uuid, kind, auto) = (parts[0].trim(), parts[1].trim(), parts[2].trim());
        if (kind != "802-11-wireless" && kind != "wifi") || auto != "yes" {
            continue;
        }
        let Ok(details) = nmcli_ok(
            runner,
            &[
                "-g",
                "802-11-wireless.ssid,802-11-wireless.mode,802-11-wireless-security.key-mgmt,802-11-wireless-security.proto,connection.metered,802-1x.eap,802-1x.ca-cert,802-1x.system-ca-certs,802-1x.ca-path,802-1x.domain-suffix-match,802-1x.domain-match",
                "connection",
                "show",
                "uuid",
                uuid,
            ],
        ) else {
            continue;
        };
        let f: Vec<&str> = details.lines().map(str::trim).collect();
        if f.len() < 11 {
            continue;
        }
        let ssid = f[0];
        let mode = f[1];
        if ssid.is_empty() || (!mode.is_empty() && mode != "infrastructure") {
            continue;
        }
        let key_mgmt = if f[2].is_empty() { "open" } else { f[2] };
        let eap_ca_ok = !f[6].is_empty() || f[7] == "yes" || !f[8].is_empty();
        let eap_domain_ok = !f[9].is_empty() || !f[10].is_empty();
        let profile_hash = sha256_hex(details.as_bytes());
        out.push(SavedProfile {
            uuid: uuid.to_string(),
            ssid: ssid.to_string(),
            key_mgmt: key_mgmt.to_string(),
            protos: f[3].to_string(),
            metered: parse_metered(f[4]),
            eap_methods: f[5].to_string(),
            eap_ca_ok,
            eap_domain_ok,
            profile_hash,
        });
    }
    Ok(out)
}

fn is_profile_ap_trusted(prof: &SavedProfile, bssid: &str, ap_sec: &str, policy: &WifiSmartPolicy) -> bool {
    if policy.blocked_ssids.iter().any(|s| s == &prof.ssid) {
        return false;
    }
    let key = prof.key_mgmt.as_str();
    if key == "open" || key == "owe" {
        let lower = bssid.to_ascii_lowercase();
        return policy
            .open_bssids
            .iter()
            .any(|(s, b)| s == &prof.ssid && b == &lower);
    }
    if !matches!(key, "wpa-psk" | "sae" | "wpa-eap" | "wpa-eap-suite-b-192") {
        return false;
    }
    // Require WPA2 or WPA3 (RSN); reject WPA1-only and WEP APs.
    let sec_u = ap_sec.to_ascii_uppercase();
    if !sec_u.contains("WPA2") && !sec_u.contains("WPA3") && !sec_u.contains("SAE") {
        return false;
    }
    if !prof.protos.is_empty() && !prof.protos.to_ascii_lowercase().contains("rsn") {
        return false;
    }
    if matches!(key, "wpa-eap" | "wpa-eap-suite-b-192") {
        let methods: Vec<&str> = prof
            .eap_methods
            .split([',', ';', ' '])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if methods.is_empty() || !methods.iter().all(|m| matches!(*m, "tls" | "peap" | "ttls")) {
            return false;
        }
        if key == "wpa-eap-suite-b-192" && methods != ["tls"] {
            return false;
        }
        if !prof.eap_ca_ok || !prof.eap_domain_ok {
            return false;
        }
    }
    true
}

fn group_for_ssid(policy: &WifiSmartPolicy, ssid: &str) -> Option<String> {
    for (group, names) in &policy.groups {
        if names.iter().any(|n| n == ssid) {
            return Some(group.clone());
        }
    }
    None
}

#[derive(Debug, Clone)]
struct VisibleAp {
    in_use: bool,
    ssid: String,
    bssid: String,
    freq_mhz: i32,
    rate_mbps: f64,
    signal: i32,
    security: String,
}

fn list_visible_aps<R: CommandRunner>(
    runner: &R,
    iface: &str,
    rescan: bool,
) -> DomainResult<Vec<VisibleAp>> {
    let flag = if rescan { "yes" } else { "no" };
    let raw = nmcli_ok(
        runner,
        &[
            "-t",
            "--escape",
            "no",
            "-f",
            "IN-USE,SSID,BSSID,FREQ,RATE,SIGNAL,SECURITY",
            "device",
            "wifi",
            "list",
            "ifname",
            iface,
            "--rescan",
            flag,
        ],
    )?;
    let mut aps = Vec::new();
    for line in raw.lines() {
        // Parse from right because SSID may contain colons while BSSID has 5 colons (6 hex pairs).
        // Format: IN-USE:SSID:AA:BB:CC:DD:EE:FF:FREQ:RATE:SIGNAL:SECURITY
        let mut rparts = line.rsplitn(5, ':');
        let Some(security) = rparts.next() else { continue };
        let Some(signal_s) = rparts.next() else { continue };
        let Some(rate_s) = rparts.next() else { continue };
        let Some(freq_s) = rparts.next() else { continue };
        let Some(prefix) = rparts.next() else { continue };

        let Some((in_use_s, ssid_and_bssid)) = prefix.split_once(':') else {
            continue;
        };
        if ssid_and_bssid.len() < 18 {
            continue;
        }
        let bssid_start = ssid_and_bssid.len() - 17;
        let bssid = &ssid_and_bssid[bssid_start..];
        let ssid = ssid_and_bssid[..bssid_start].strip_suffix(':').unwrap_or("");
        aps.push(VisibleAp {
            in_use: in_use_s.trim() == "*",
            ssid: ssid.to_string(),
            bssid: bssid.to_string(),
            freq_mhz: parse_freq_mhz(freq_s),
            rate_mbps: parse_rate_mbps(rate_s),
            signal: signal_s.trim().parse::<i32>().unwrap_or(0),
            security: security.trim().to_string(),
        });
    }
    Ok(aps)
}

#[derive(Debug, Clone)]
struct DeviceState {
    iface: String,
    activated: bool,
    uuid: String,
    active_path: String,
    metered: Option<bool>,
    connectivity: String,
}

fn query_device_state<R: CommandRunner>(runner: &R, iface: &str) -> DomainResult<DeviceState> {
    let radio = nmcli_ok(runner, &["-t", "-f", "WIFI", "general"])?;
    if radio.trim() != "enabled" {
        return Ok(DeviceState {
            iface: iface.to_string(),
            activated: false,
            uuid: String::new(),
            active_path: String::new(),
            metered: None,
            connectivity: "unknown".into(),
        });
    }
    let out = nmcli_ok(
        runner,
        &[
            "-g",
            "GENERAL.STATE,GENERAL.CON-UUID,GENERAL.CON-PATH,GENERAL.METERED",
            "device",
            "show",
            iface,
        ],
    )?;
    let f: Vec<&str> = out.lines().map(str::trim).collect();
    if f.len() < 4 {
        return Err(DomainError::Unsupported("nmcli device show incomplete".into()));
    }
    let activated = f[0].starts_with("100");
    let conn_raw = runner
        .run("nmcli", &["networking", "connectivity"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "unknown".into());
    let connectivity = match conn_raw.as_str() {
        "full" => "full".to_string(),
        "portal" => "portal".to_string(),
        _ => "unknown".to_string(),
    };
    Ok(DeviceState {
        iface: iface.to_string(),
        activated,
        uuid: f[1].to_string(),
        active_path: f[2].to_string(),
        metered: parse_metered(f[3]),
        connectivity,
    })
}

fn current_ap<R: CommandRunner>(
    runner: &R,
    iface: &str,
    policy: &WifiSmartPolicy,
) -> DomainResult<Option<(ApEvidence, DeviceState)>> {
    let dev = query_device_state(runner, iface)?;
    if !dev.activated || dev.uuid.is_empty() {
        return Ok(None);
    }
    let profiles = load_saved_profiles(runner)?;
    let Some(prof) = profiles.into_iter().find(|p| p.uuid == dev.uuid) else {
        return Ok(None);
    };
    let aps = list_visible_aps(runner, iface, false)?;
    let Some(ap) = aps.into_iter().find(|a| a.in_use) else {
        return Ok(None);
    };
    let trusted = is_profile_ap_trusted(&prof, &ap.bssid, &ap.security, policy);
    let ev = ApEvidence {
        uuid: prof.uuid,
        ssid: prof.ssid.clone(),
        bssid: ap.bssid,
        signal: ap.signal,
        frequency: ap.freq_mhz,
        security: format!("{}|{}", prof.key_mgmt, ap.security),
        profile_hash: prof.profile_hash,
        trusted,
        advertised_link_mbps: ap.rate_mbps,
        metered: dev.metered.or(prof.metered),
        active_path: dev.active_path.clone(),
        group: group_for_ssid(policy, &prof.ssid),
        device: iface.to_string(),
    };
    Ok(Some((ev, dev)))
}

fn candidate_aps<R: CommandRunner>(
    runner: &R,
    iface: &str,
    policy: &WifiSmartPolicy,
    rescan: bool,
) -> DomainResult<Vec<ApEvidence>> {
    let profiles = load_saved_profiles(runner)?;
    let aps = list_visible_aps(runner, iface, rescan)?;
    let mut out = Vec::new();
    for ap in aps {
        let matches: Vec<&SavedProfile> = profiles
            .iter()
            .filter(|p| p.ssid == ap.ssid)
            .collect();
        // Refuse ambiguous SSID profiles.
        if matches.len() != 1 {
            continue;
        }
        let prof = matches[0];
        let trusted = is_profile_ap_trusted(prof, &ap.bssid, &ap.security, policy);
        if policy.version >= 2 && !trusted {
            continue;
        }
        out.push(ApEvidence {
            uuid: prof.uuid.clone(),
            ssid: prof.ssid.clone(),
            bssid: ap.bssid,
            signal: ap.signal,
            frequency: ap.freq_mhz,
            security: format!("{}|{}", prof.key_mgmt, ap.security),
            profile_hash: prof.profile_hash.clone(),
            trusted,
            advertised_link_mbps: ap.rate_mbps,
            metered: prof.metered,
            active_path: String::new(),
            group: group_for_ssid(policy, &prof.ssid),
            device: iface.to_string(),
        });
    }
    Ok(out)
}

pub fn evaluate_performance(
    ap: &ApEvidence,
    state: &BTreeMap<String, JsonVal>,
    policy: &WifiSmartPolicy,
    wall: f64,
) -> PerfScore {
    let capacity = if ap.advertised_link_mbps > 0.0 {
        ap.advertised_link_mbps
    } else if ap.frequency < 2500 {
        72.0
    } else {
        150.0
    };
    let sat = (ap.signal.clamp(0, 75) as f64) / 75.0;
    let estimate = capacity * 0.4 * sat * sat;

    let key = evidence_key(ap);
    let item = state
        .get("history")
        .and_then(JsonVal::as_obj)
        .and_then(|h| h.get(&key))
        .filter(|it| {
            let upd = it.get("updated").and_then(JsonVal::as_f64).unwrap_or(-1.0);
            let age = wall - upd;
            (0.0..=policy.history_max_age_seconds).contains(&age)
        });

    let (observed, down, up) = item
        .and_then(|it| it.get("internet"))
        .and_then(|net| {
            let at = net.get("at").and_then(JsonVal::as_f64)?;
            let age = wall - at;
            if !(0.0..=policy.history_max_age_seconds).contains(&age) {
                return None;
            }
            let d = net.get("download_mbps").and_then(JsonVal::as_f64)?;
            let u = net.get("upload_mbps").and_then(JsonVal::as_f64)?;
            if d.is_finite() && u.is_finite() && d > 0.0 && d <= 100_000.0 && u > 0.0 && u <= 100_000.0 {
                Some((true, d, u))
            } else {
                None
            }
        })
        .unwrap_or((false, estimate, estimate));

    let w = policy.download_weight;
    let value = (w * down.ln_1p() + (1.0 - w) * up.ln_1p()).exp_m1();
    let outcomes = item
        .and_then(|it| it.get("outcomes"))
        .and_then(JsonVal::as_arr);
    let reliability = match outcomes {
        Some(arr) => {
            let ok = arr.iter().filter(|x| x.as_bool() == Some(true)).count() as f64;
            (2.0 + ok) / (2.0 + arr.len() as f64)
        }
        None => 1.0,
    };
    let swing = state
        .get("radio")
        .and_then(JsonVal::as_obj)
        .and_then(|r| r.get(&key))
        .and_then(|x| x.get("swing"))
        .and_then(JsonVal::as_f64)
        .unwrap_or(0.0);
    let stability = (1.0 - swing / 40.0).max(0.5);

    PerfScore {
        value: value * reliability * stability,
        source: if observed { "observed_internet" } else { "link_estimate" },
        download_mbps: down,
        upload_mbps: up,
        estimated_link_mbps: estimate,
    }
}

fn cost_eligible(
    ap: &ApEvidence,
    state: &BTreeMap<String, JsonVal>,
    policy: &WifiSmartPolicy,
    healthy: bool,
    wall: f64,
) -> bool {
    if policy.version < 2 {
        return true;
    }
    if if healthy {
        policy.allow_metered_healthy
    } else {
        policy.allow_metered_failover
    } {
        return true;
    }
    let metered = ap.metered.or_else(|| {
        let item = state
            .get("history")
            .and_then(JsonVal::as_obj)?
            .get(&evidence_key(ap))?;
        let at = item.get("metered_at").and_then(JsonVal::as_f64)?;
        if (0.0..=policy.history_max_age_seconds).contains(&(wall - at)) {
            item.get("metered").and_then(JsonVal::as_bool)
        } else {
            None
        }
    });
    metered != Some(true)
}

fn history_entry_mut<'a>(
    state: &'a mut BTreeMap<String, JsonVal>,
    ap: &ApEvidence,
    policy: &WifiSmartPolicy,
    wall: f64,
) -> &'a mut BTreeMap<String, JsonVal> {
    let history = state
        .entry("history".into())
        .or_insert_with(|| JsonVal::Obj(BTreeMap::new()));
    if !matches!(history, JsonVal::Obj(_)) {
        *history = JsonVal::Obj(BTreeMap::new());
    }
    let map = match history {
        JsonVal::Obj(m) => m,
        _ => unreachable!(),
    };
    let ttl = policy.history_max_age_seconds;
    map.retain(|_, v| {
        let upd = v.get("updated").and_then(JsonVal::as_f64).unwrap_or(-1.0);
        (0.0..=ttl).contains(&(wall - upd))
    });
    let key = evidence_key(ap);
    if !map.contains_key(&key) {
        while map.len() >= policy.max_history_entries {
            let oldest = map
                .iter()
                .min_by(|a, b| {
                    let ua = a.1.get("updated").and_then(JsonVal::as_f64).unwrap_or(0.0);
                    let ub = b.1.get("updated").and_then(JsonVal::as_f64).unwrap_or(0.0);
                    ua.total_cmp(&ub)
                })
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                map.remove(&k);
            } else {
                break;
            }
        }
        map.insert(key.clone(), JsonVal::Obj(BTreeMap::new()));
    }
    let entry = map.get_mut(&key).unwrap();
    if !matches!(entry, JsonVal::Obj(_)) {
        *entry = JsonVal::Obj(BTreeMap::new());
    }
    let obj = match entry {
        JsonVal::Obj(m) => m,
        _ => unreachable!(),
    };
    obj.insert("updated".into(), JsonVal::Num(wall));
    obj
}

fn record_result(
    state: &mut BTreeMap<String, JsonVal>,
    ap: &ApEvidence,
    ok: bool,
    policy: &WifiSmartPolicy,
) {
    if policy.version < 2 {
        return;
    }
    let wall = unix_now_secs();
    let item = history_entry_mut(state, ap, policy, wall);
    let mut outcomes: Vec<JsonVal> = item
        .get("outcomes")
        .and_then(JsonVal::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    outcomes.push(JsonVal::Bool(ok));
    if outcomes.len() > 12 {
        let drain = outcomes.len() - 12;
        outcomes.drain(0..drain);
    }
    item.insert("outcomes".into(), JsonVal::Arr(outcomes));
    if let Some(m) = ap.metered {
        item.insert("metered".into(), JsonVal::Bool(m));
        item.insert("metered_at".into(), JsonVal::Num(wall));
    }
}

fn record_throughput(
    state: &mut BTreeMap<String, JsonVal>,
    ap: &ApEvidence,
    download: f64,
    upload: f64,
    policy: &WifiSmartPolicy,
) -> DomainResult<()> {
    if !download.is_finite()
        || !upload.is_finite()
        || download <= 0.0
        || download > 100_000.0
        || upload <= 0.0
        || upload > 100_000.0
    {
        return Err(DomainError::InvalidArgument(
            "throughput must be finite Internet Mbps in (0, 100000]".into(),
        ));
    }
    let wall = unix_now_secs();
    let item = history_entry_mut(state, ap, policy, wall);
    let (new_d, new_u) = item
        .get("internet")
        .and_then(|old| {
            let at = old.get("at").and_then(JsonVal::as_f64)?;
            if (0.0..=policy.history_max_age_seconds).contains(&(wall - at)) {
                let od = old.get("download_mbps").and_then(JsonVal::as_f64)?;
                let ou = old.get("upload_mbps").and_then(JsonVal::as_f64)?;
                Some(((download + od) / 2.0, (upload + ou) / 2.0))
            } else {
                None
            }
        })
        .unwrap_or((download, upload));
    let mut net = BTreeMap::new();
    net.insert("download_mbps".into(), JsonVal::Num(new_d));
    net.insert("upload_mbps".into(), JsonVal::Num(new_u));
    net.insert("at".into(), JsonVal::Num(wall));
    item.insert("internet".into(), JsonVal::Obj(net));
    Ok(())
}

fn read_packet_counts(iface: &str) -> Option<(u64, u64)> {
    let root = Path::new("/sys/class/net").join(iface).join("statistics");
    let rx = fs::read_to_string(root.join("rx_packets")).ok()?.trim().parse::<u64>().ok()?;
    let tx = fs::read_to_string(root.join("tx_packets")).ok()?.trim().parse::<u64>().ok()?;
    Some((rx, tx))
}

fn traffic_busy(
    state: &mut BTreeMap<String, JsonVal>,
    current: &ApEvidence,
    counts: Option<(u64, u64)>,
    now: f64,
    policy: &WifiSmartPolicy,
) -> bool {
    let Some((rx, tx)) = counts else {
        state.remove("activity");
        return false;
    };
    let key = format!("{}|{}", evidence_key(current), current.active_path);
    let old = state.get("activity").cloned();
    let (same, elapsed, prev_rx, prev_tx, prev_busy) = match old {
        Some(ref o) => {
            let ok_key = o.get("key").and_then(JsonVal::as_str) == Some(key.as_str());
            let prx = o.get("rx").and_then(JsonVal::as_f64).unwrap_or(rx as f64) as u64;
            let ptx = o.get("tx").and_then(JsonVal::as_f64).unwrap_or(tx as f64) as u64;
            let at = o.get("at").and_then(JsonVal::as_f64).unwrap_or(now);
            let pb = o.get("busy").and_then(JsonVal::as_bool).unwrap_or(false);
            (ok_key && rx >= prx && tx >= ptx, now - at, prx, ptx, pb)
        }
        None => (false, 0.0, rx, tx, false),
    };
    if same && (0.0..5.0).contains(&elapsed) {
        return prev_busy;
    }
    let busy = same
        && (5.0..=180.0).contains(&elapsed)
        && ((rx.saturating_sub(prev_rx) + tx.saturating_sub(prev_tx)) as f64 / elapsed)
            >= policy.busy_packets_per_second;
    let mut act = BTreeMap::new();
    act.insert("key".into(), JsonVal::Str(key));
    act.insert("at".into(), JsonVal::Num(now));
    act.insert("rx".into(), JsonVal::Num(rx as f64));
    act.insert("tx".into(), JsonVal::Num(tx as f64));
    act.insert("busy".into(), JsonVal::Bool(busy));
    state.insert("activity".into(), JsonVal::Obj(act));
    busy
}

#[derive(Debug, Clone, Copy)]
pub struct ChooseContext {
    pub now: f64,
    pub scan: i64,
    pub healthy: bool,
    pub wall: f64,
}

pub fn choose_candidate(
    current: &ApEvidence,
    candidates: &[ApEvidence],
    state: &mut BTreeMap<String, JsonVal>,
    policy: &WifiSmartPolicy,
    ctx: ChooseContext,
) -> Option<ApEvidence> {
    let ChooseContext {
        now,
        scan,
        healthy,
        wall,
    } = ctx;
    let last_switch = state
        .get("last_switch")
        .and_then(JsonVal::as_f64)
        .unwrap_or(-100_000.0);
    if now - last_switch < policy.switch_cooldown_seconds {
        return None;
    }
    let floor = if healthy { policy.minimum_signal } else { 20 };
    let mut ranked: Vec<&ApEvidence> = candidates
        .iter()
        .filter(|a| {
            let fail_at = state
                .get("failed")
                .and_then(JsonVal::as_obj)
                .and_then(|f| f.get(&a.uuid))
                .and_then(JsonVal::as_f64)
                .unwrap_or(-100_000.0);
            a.uuid != current.uuid
                && (policy.version < 2 || a.trusted)
                && cost_eligible(a, state, policy, healthy, wall)
                && a.signal >= floor
                && fail_at + policy.failure_backoff_seconds <= now
                && wifi_band_score(a.signal, a.frequency) > -1000
        })
        .collect();

    let (best, better) = if policy.version >= 2 {
        let cur_perf = evaluate_performance(current, state, policy, wall);
        if healthy && cur_perf.source == "observed_internet" {
            ranked.retain(|a| evaluate_performance(a, state, policy, wall).source == "observed_internet");
        }
        let best = ranked.into_iter().max_by(|a, b| {
            let pa = evaluate_performance(a, state, policy, wall).value;
            let pb = evaluate_performance(b, state, policy, wall).value;
            pa.total_cmp(&pb)
                .then_with(|| wifi_band_score(a.signal, a.frequency).cmp(&wifi_band_score(b.signal, b.frequency)))
                .then_with(|| a.uuid.cmp(&b.uuid))
                .then_with(|| a.bssid.cmp(&b.bssid))
        });
        let gain = policy
            .minimum_gain_mbps
            .max(cur_perf.value * policy.minimum_gain_ratio);
        let better = best.is_some_and(|b| {
            evaluate_performance(b, state, policy, wall).value >= cur_perf.value + gain
        });
        (best.cloned(), better)
    } else {
        let best = ranked.into_iter().max_by(|a, b| {
            wifi_band_score(a.signal, a.frequency)
                .cmp(&wifi_band_score(b.signal, b.frequency))
                .then_with(|| a.uuid.cmp(&b.uuid))
        });
        let cur_score = wifi_band_score(current.signal, current.frequency);
        let better = best.is_some_and(|b| {
            wifi_band_score(b.signal, b.frequency) >= cur_score + policy.advantage
        });
        (best.cloned(), better)
    };

    let Some(best_ap) = best else {
        state.remove("candidate");
        return None;
    };
    if healthy && !better {
        state.remove("candidate");
        return None;
    }

    let key = evidence_key(&best_ap);
    let old = state.get("candidate");
    let window = policy.scan_max_age_seconds + 2.0 * policy.scan_min_interval_seconds;
    let same = old.is_some_and(|o| {
        let ok_key = o.get("key").and_then(JsonVal::as_str) == Some(key.as_str());
        let at = o.get("at").and_then(JsonVal::as_f64).unwrap_or(now);
        ok_key && (0.0..=window).contains(&(now - at))
    });
    let mut count = if same {
        old.and_then(|o| o.get("count")).and_then(JsonVal::as_i64).unwrap_or(0)
    } else {
        0
    };
    let old_scan = old.and_then(|o| o.get("scan")).and_then(JsonVal::as_i64).unwrap_or(-1);
    if !same || old_scan != scan {
        count += 1;
    }
    let mut cand_obj = BTreeMap::new();
    cand_obj.insert("uuid".into(), JsonVal::Str(best_ap.uuid.clone()));
    cand_obj.insert("key".into(), JsonVal::Str(key));
    cand_obj.insert("scan".into(), JsonVal::Num(scan as f64));
    cand_obj.insert("count".into(), JsonVal::Num(count as f64));
    cand_obj.insert("at".into(), JsonVal::Num(now));
    state.insert("candidate".into(), JsonVal::Obj(cand_obj));

    if count >= policy.confirmation_scans {
        Some(best_ap)
    } else {
        None
    }
}

fn portal_skipped(uuid: &str, active_path: &str) -> bool {
    let Ok(rt) = portal_runtime_dir() else {
        return false;
    };
    let marker = rt.join("skip.json");
    if fs::symlink_metadata(&marker)
        .map(|m| m.file_type().is_symlink() || !m.file_type().is_file())
        .unwrap_or(true)
    {
        return false;
    }
    let expected = format!("{uuid}|{active_path}");
    fs::read_to_string(&marker)
        .ok()
        .and_then(|s| JsonParser::parse(&s))
        .and_then(|v| v.get("key").and_then(JsonVal::as_str).map(|k| k == expected))
        .unwrap_or(false)
}

fn hold_automation<R: CommandRunner>(runner: &R) -> DomainResult<()> {
    let dir = wifi_smart_dir()?;
    let flag = dir.join("disabled");
    if let Ok(meta) = fs::symlink_metadata(&flag) {
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(DomainError::Unsupported(
                "unsafe recovery inhibition flag".into(),
            ));
        }
    } else {
        atomic_write_private(
            &flag,
            b"Interrupted handover; inspect before enabling automatic Wi-Fi.\n",
            0o600,
        )?;
    }
    let _ = runner.run("systemctl", &["--user", "--no-block", "stop", TIMER_UNIT]);
    Ok(())
}

fn hotspot_active<R: CommandRunner>(runner: &R) -> bool {
    runner
        .run("nmcli", &["-t", "-f", "NAME", "connection", "show", "--active"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.lines().any(|l| l.trim() == HOTSPOT_PROFILE))
        .unwrap_or(false)
}

fn activate_pinned<R: CommandRunner>(runner: &R, iface: &str, uuid: &str, bssid: &str) -> DomainResult<()> {
    let out = runner.run(
        "nmcli",
        &[
            "--wait",
            "25",
            "connection",
            "up",
            "uuid",
            uuid,
            "ifname",
            iface,
            "ap",
            bssid,
        ],
    )?;
    if !out.success() {
        return Err(DomainError::Unsupported(format!(
            "Wi-Fi activation failed: {}",
            out.stderr.trim()
        )));
    }
    Ok(())
}

fn verify_internet<R: CommandRunner>(runner: &R, iface: &str, uuid: &str) -> bool {
    for _ in 0..2 {
        let _ = runner.run("nmcli", &["networking", "connectivity", "check"]);
        if let Ok(dev) = query_device_state(runner, iface) {
            if dev.uuid != uuid {
                return false;
            }
            if dev.connectivity == "full" {
                return true;
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
    false
}

pub fn run_wifi_smart<R: CommandRunner>(runner: &R, args: &[String]) -> DomainResult<String> {
    let policy = load_policy()?;
    let disabled = wifi_smart_dir()?.join("disabled").exists();

    match args.first().map(String::as_str) {
        None | Some("-h" | "--help" | "help") => Ok(
            "wifi-smart [gate | tick | inspect | recover | record-throughput <down> <up>]\n\
             Trust-gated bounded Wi-Fi selector (Rust native; uses nmcli).\n"
                .into(),
        ),
        Some("recover") if args.len() == 1 => {
            let root = state_dir()?;
            ensure_private_dir(&root)?;
            let _lock = FileLockGuard::try_acquire(&root.join("lock"))
                .ok_or_else(|| DomainError::Unsupported("another handover owns the lock".into()))?;
            let mut state = load_state(&root)?;
            let phase = state
                .get("handover")
                .and_then(|h| h.get("phase"))
                .and_then(JsonVal::as_str)
                .unwrap_or("VERIFIED")
                .to_string();
            if matches!(phase.as_str(), "VERIFIED" | "RESTORED") {
                return Ok(String::new());
            }
            hold_automation(runner)?;
            let iface = find_mt7922_iface()?;
            let old_uuid = state
                .get("handover")
                .and_then(|h| h.get("old_uuid"))
                .and_then(JsonVal::as_str)
                .map(String::from);
            let old_bssid = state
                .get("handover")
                .and_then(|h| h.get("old_bssid"))
                .and_then(JsonVal::as_str)
                .map(String::from);
            if let (Some(u), Some(b)) = (old_uuid, old_bssid) {
                if let Err(err) = activate_pinned(runner, &iface, &u, &b) {
                    if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                        h.insert("phase".into(), JsonVal::Str("RESCUE_FAILED".into()));
                    }
                    save_state(&root, &state)?;
                    return Err(err);
                }
                if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                    h.insert("phase".into(), JsonVal::Str("RESTORED".into()));
                }
                state.insert("last_switch".into(), JsonVal::Num(boottime_secs()));
                state.remove("candidate");
                save_state(&root, &state)?;
                return Ok("WIFI_SMART=RESCUED; original connection restored; automatic Wi-Fi held for inspection\n".into());
            }
            Err(DomainError::Unsupported(
                "interrupted handover; recovery ownership not proven; automation held".into(),
            ))
        }
        Some("gate") if args.len() == 1 => {
            let iface = find_mt7922_iface()?;
            let cur = current_ap(runner, &iface, &policy)?;
            let enabled = !disabled && cur.is_some();
            let action = if enabled { "start" } else { "stop" };
            let out = runner.run("systemctl", &["--user", action, TIMER_UNIT])?;
            if !out.success() {
                return Err(DomainError::CommandFailed {
                    program: format!("systemctl --user {action} {TIMER_UNIT}"),
                    code: out.status_code,
                    stderr: out.stderr,
                });
            }
            if enabled && policy.version >= 2 {
                let _ = runner.run("systemctl", &["--user", "--no-block", "start", WORKER_UNIT]);
            }
            Ok(format!(
                "WIFI_SMART_TIMER={}\n",
                if enabled { "ACTIVE_WIFI" } else { "OFF_NATIVE_ONLY" }
            ))
        }
        Some("inspect") if args.len() == 1 => {
            let iface = find_mt7922_iface()?;
            let cur = current_ap(runner, &iface, &policy)?;
            let mut out = String::new();
            match cur {
                Some((ap, _)) => {
                    out.push_str(&format!(
                        "WIFI_SMART={}\n",
                        if ap.trusted { "SAVED_TRUST_ELIGIBLE" } else { "NATIVE_ONLY" }
                    ));
                    let peers = candidate_aps(runner, &iface, &policy, false)?;
                    let unique_uuids: std::collections::BTreeSet<&str> =
                        peers.iter().map(|p| p.uuid.as_str()).collect();
                    out.push_str(&format!(
                        "CURRENT_BAND_MHZ={}; SIGNAL={}\nELIGIBLE_PEER_COUNT={}\n",
                        ap.frequency,
                        ap.signal,
                        unique_uuids.len()
                    ));
                    if policy.version >= 2 {
                        let root = state_dir()?;
                        let state = load_state(&root).unwrap_or_default();
                        let metric = evaluate_performance(&ap, &state, &policy, unix_now_secs());
                        out.push_str(&format!(
                            "PERFORMANCE_SOURCE={}\nESTIMATED_LINK_MBPS={:.2}\n",
                            metric.source, metric.estimated_link_mbps
                        ));
                        if metric.source == "observed_internet" {
                            out.push_str(&format!(
                                "OBSERVED_INTERNET_DOWNLOAD_MBPS={}\nOBSERVED_INTERNET_UPLOAD_MBPS={}\n",
                                metric.download_mbps, metric.upload_mbps
                            ));
                        }
                    }
                }
                None => out.push_str("WIFI_SMART=NATIVE_ONLY\n"),
            }
            Ok(out)
        }
        Some("record-throughput") if args.len() == 3 => {
            if policy.version < 2 {
                return Err(DomainError::Unsupported(
                    "throughput history requires V2 policy".into(),
                ));
            }
            let down: f64 = args[1]
                .parse()
                .map_err(|_| DomainError::InvalidArgument("invalid download Mbps".into()))?;
            let up: f64 = args[2]
                .parse()
                .map_err(|_| DomainError::InvalidArgument("invalid upload Mbps".into()))?;
            let iface = find_mt7922_iface()?;
            let root = state_dir()?;
            ensure_private_dir(&root)?;
            let _lock = FileLockGuard::try_acquire(&root.join("lock"))
                .ok_or_else(|| DomainError::Unsupported("another handover owns the lock".into()))?;
            let mut state = load_state(&root)?;
            let (cur, _) = current_ap(runner, &iface, &policy)?
                .filter(|(ap, _)| ap.trusted)
                .ok_or_else(|| {
                    DomainError::Unsupported("need a trusted active saved connection".into())
                })?;
            let _ = runner.run("nmcli", &["networking", "connectivity", "check"]);
            let dev = query_device_state(runner, &iface)?;
            if dev.uuid != cur.uuid || dev.connectivity != "full" {
                return Err(DomainError::Unsupported(
                    "connection changed or Internet not validated".into(),
                ));
            }
            record_throughput(&mut state, &cur, down, up, &policy)?;
            save_state(&root, &state)?;
            Ok("WIFI_SMART=INTERNET_THROUGHPUT_RECORDED; no benchmark started\n".into())
        }
        Some("tick") if args.len() == 1 => {
            if disabled {
                return Ok("WIFI_SMART=DISABLED\n".into());
            }
            let iface = find_mt7922_iface()?;
            let root = state_dir()?;
            ensure_private_dir(&root)?;
            let _lock = FileLockGuard::try_acquire(&root.join("lock"))
                .ok_or_else(|| DomainError::Unsupported("another handover owns the lock".into()))?;
            let mut state = load_state(&root)?;
            let Some((cur, mut dev)) = current_ap(runner, &iface, &policy)? else {
                return Ok("WIFI_SMART=NATIVE_ONLY\n".into());
            };
            let phase = state
                .get("handover")
                .and_then(|h| h.get("phase"))
                .and_then(JsonVal::as_str);
            if !matches!(phase, None | Some("VERIFIED" | "RESTORED")) {
                return Err(DomainError::Unsupported(
                    "unfinished handover; automatic changes stopped for recovery".into(),
                ));
            }
            if policy.version >= 2 && !cur.trusted {
                state.remove("candidate");
                save_state(&root, &state)?;
                return Ok("WIFI_SMART=TRUST_INELIGIBLE\n".into());
            }
            if dev.connectivity == "portal" && !portal_skipped(&cur.uuid, &cur.active_path) {
                state.remove("candidate");
                state.remove("validation");
                state.remove("evaluation");
                save_state(&root, &state)?;
                return Ok("WIFI_SMART=PORTAL_LOCK\n".into());
            }

            let now = boottime_secs();
            let val_key = format!("{}|{}", evidence_key(&cur), cur.active_path);
            let prev_val = state.get("validation");
            let ttl = if policy.version >= 2 && dev.connectivity == "full" {
                policy.connectivity_ttl_seconds
            } else {
                policy.degraded_interval_seconds
            };
            let due = prev_val.is_none_or(|v| {
                v.get("key").and_then(JsonVal::as_str) != Some(val_key.as_str())
                    || v.get("status").and_then(JsonVal::as_str) != Some(dev.connectivity.as_str())
                    || !(0.0..ttl).contains(&(now - v.get("at").and_then(JsonVal::as_f64).unwrap_or(-100_000.0)))
            });
            if due {
                let _ = runner.run("nmcli", &["networking", "connectivity", "check"]);
                dev = query_device_state(runner, &iface)?;
                if dev.uuid != cur.uuid {
                    return Err(DomainError::Unsupported(
                        "connection changed during connectivity check".into(),
                    ));
                }
                let mut vobj = BTreeMap::new();
                vobj.insert("key".into(), JsonVal::Str(val_key));
                vobj.insert("at".into(), JsonVal::Num(boottime_secs()));
                vobj.insert("status".into(), JsonVal::Str(dev.connectivity.clone()));
                state.insert("validation".into(), JsonVal::Obj(vobj));
                record_result(&mut state, &cur, dev.connectivity == "full", &policy);
                save_state(&root, &state)?;
                if dev.connectivity == "portal" && !portal_skipped(&cur.uuid, &cur.active_path) {
                    state.remove("candidate");
                    state.remove("validation");
                    state.remove("evaluation");
                    save_state(&root, &state)?;
                    return Ok("WIFI_SMART=PORTAL_LOCK\n".into());
                }
            }

            let now = boottime_secs();
            let obs_same = state.get("observed_uuid").and_then(JsonVal::as_str) == Some(cur.uuid.as_str())
                && state.get("observed_active_path").and_then(JsonVal::as_str) == Some(cur.active_path.as_str());
            if !obs_same {
                state.insert("observed_uuid".into(), JsonVal::Str(cur.uuid.clone()));
                state.insert("observed_active_path".into(), JsonVal::Str(cur.active_path.clone()));
                state.insert("settle_until".into(), JsonVal::Num(now + 120.0));
                state.remove("candidate");
                save_state(&root, &state)?;
            }

            let healthy = dev.connectivity == "full";
            let busy = if policy.version >= 2 {
                let b = traffic_busy(&mut state, &cur, read_packet_counts(&iface), now, &policy);
                save_state(&root, &state)?;
                b
            } else {
                false
            };
            if healthy && state.remove("no_internet_notified").is_some() {
                save_state(&root, &state)?;
            }
            if now < state.get("settle_until").and_then(JsonVal::as_f64).unwrap_or(0.0) {
                return Ok("WIFI_SMART=SETTLING\n".into());
            }
            if now - state.get("last_switch").and_then(JsonVal::as_f64).unwrap_or(-100_000.0)
                < policy.switch_cooldown_seconds
            {
                return Ok("WIFI_SMART=COOLDOWN\n".into());
            }
            if healthy && busy {
                state.remove("candidate");
                state.remove("evaluation");
                save_state(&root, &state)?;
                return Ok("WIFI_SMART=BUSY_HEALTHY; discretionary handover deferred\n".into());
            }
            if policy.version >= 2 {
                let prev = state.get("evaluation");
                let changed = prev.is_none_or(|e| {
                    e.get("healthy").and_then(JsonVal::as_bool) != Some(healthy)
                        || (cur.signal - e.get("signal").and_then(JsonVal::as_i64).unwrap_or(cur.signal as i64) as i32).abs()
                            >= policy.signal_change
                });
                let next_at = prev.and_then(|e| e.get("next")).and_then(JsonVal::as_f64).unwrap_or(0.0);
                if !changed && !state.contains_key("candidate") && now < next_at {
                    return Ok("WIFI_SMART=ADAPTIVE_WAIT\n".into());
                }
            }

            let last_scan = state
                .get("last_scan_request")
                .and_then(JsonVal::as_f64)
                .unwrap_or(-100_000.0);
            let do_rescan = now - last_scan >= policy.scan_min_interval_seconds;
            if do_rescan {
                state.insert("last_scan_request".into(), JsonVal::Num(now));
                save_state(&root, &state)?;
            }
            let candidates = candidate_aps(runner, &iface, &policy, do_rescan)?;
            let scan_id = boottime_secs() as i64;
            let best = choose_candidate(
                &cur,
                &candidates,
                &mut state,
                &policy,
                ChooseContext {
                    now: boottime_secs(),
                    scan: scan_id,
                    healthy,
                    wall: unix_now_secs(),
                },
            );
            let interval = if !healthy || state.contains_key("candidate") {
                policy.degraded_interval_seconds
            } else {
                policy.healthy_interval_seconds
            };
            let mut eval = BTreeMap::new();
            eval.insert("next".into(), JsonVal::Num(boottime_secs() + interval));
            eval.insert("signal".into(), JsonVal::Num(cur.signal as f64));
            eval.insert("healthy".into(), JsonVal::Bool(healthy));
            state.insert("evaluation".into(), JsonVal::Obj(eval));
            save_state(&root, &state)?;

            let Some(target) = best else {
                if !healthy {
                    let has_usable = candidates.iter().any(|p| {
                        p.uuid != cur.uuid
                            && p.trusted
                            && p.signal >= 20
                            && wifi_band_score(p.signal, p.frequency) > -1000
                    });
                    if !has_usable {
                        let key = format!("{}|{}", cur.uuid, cur.active_path);
                        if state.get("no_internet_notified").and_then(JsonVal::as_str) != Some(key.as_str())
                            && active_x11_session().is_some()
                        {
                            state.insert("no_internet_notified".into(), JsonVal::Str(key));
                            save_state(&root, &state)?;
                            let _ = runner.run(
                                "dunstify",
                                &[
                                    "-u",
                                    "normal",
                                    "WiFi no internet",
                                    "Tidak ada WiFi tersimpan yang dapat digunakan sebagai cadangan.",
                                ],
                            );
                        }
                        return Ok("WIFI_SMART=NO_USABLE_BACKUP\n".into());
                    }
                }
                return Ok("WIFI_SMART=KEEP; no stable better eligible peer\n".into());
            };

            // Transactional handover with hotspot pause/resume and bounded rollback.
            let was_hotspot = hotspot_active(runner);
            let mut journal = BTreeMap::new();
            journal.insert("phase".into(), JsonVal::Str("PREPARED".into()));
            journal.insert("old_uuid".into(), JsonVal::Str(cur.uuid.clone()));
            journal.insert("old_bssid".into(), JsonVal::Str(cur.bssid.clone()));
            journal.insert("target_uuid".into(), JsonVal::Str(target.uuid.clone()));
            journal.insert("old_healthy".into(), JsonVal::Bool(healthy));
            journal.insert("hotspot_was_on".into(), JsonVal::Bool(was_hotspot));
            journal.insert("started".into(), JsonVal::Num(boottime_secs()));
            state.insert("handover".into(), JsonVal::Obj(journal));
            save_state(&root, &state)?;

            let handover_res = (|| -> DomainResult<bool> {
                if was_hotspot {
                    if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                        h.insert("phase".into(), JsonVal::Str("PAUSING".into()));
                    }
                    save_state(&root, &state)?;
                    let _ = nmcli_ok(runner, &["connection", "down", HOTSPOT_PROFILE])?;
                }
                if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                    h.insert("phase".into(), JsonVal::Str("ACTIVATING".into()));
                }
                save_state(&root, &state)?;
                activate_pinned(runner, &iface, &target.uuid, &target.bssid)?;
                let verified = verify_internet(runner, &iface, &target.uuid);
                let after_dev = query_device_state(runner, &iface)?;
                let login_required = !verified && after_dev.connectivity == "portal";
                if !verified && (!login_required || healthy) {
                    return Err(DomainError::Unsupported(
                        "candidate Internet not verified".into(),
                    ));
                }
                if was_hotspot {
                    if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                        h.insert("phase".into(), JsonVal::Str("RESUMING".into()));
                    }
                    save_state(&root, &state)?;
                    let _ = nmcli_ok(runner, &["connection", "up", HOTSPOT_PROFILE])?;
                }
                Ok(login_required)
            })();

            match handover_res {
                Ok(login_required) => {
                    record_result(&mut state, &target, !login_required, &policy);
                    if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                        h.insert("phase".into(), JsonVal::Str("VERIFIED".into()));
                    }
                    state.insert("last_switch".into(), JsonVal::Num(boottime_secs()));
                    state.remove("candidate");
                    save_state(&root, &state)?;
                    if login_required {
                        let _ = runner.run("systemctl", &["--user", "--no-block", "start", PORTAL_UNIT]);
                        Ok("WIFI_SMART=SWITCHED_TO_PORTAL; login required\n".into())
                    } else {
                        Ok("WIFI_SMART=SWITCHED; Internet verified; cooldown 300s\n".into())
                    }
                }
                Err(_) => {
                    if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                        h.insert("phase".into(), JsonVal::Str("RECOVERING".into()));
                    }
                    save_state(&root, &state)?;
                    if let Err(rb_err) = activate_pinned(runner, &iface, &cur.uuid, &cur.bssid) {
                        if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                            h.insert("phase".into(), JsonVal::Str("RECOVERY_FAILED".into()));
                        }
                        save_state(&root, &state)?;
                        let _ = runner.run("systemctl", &["--user", "--no-block", "stop", TIMER_UNIT]);
                        return Err(DomainError::Unsupported(format!(
                            "RECOVERY_FAILED; stop automatic handover and inspect journal ({rb_err})"
                        )));
                    }
                    if was_hotspot {
                        let _ = runner.run("nmcli", &["connection", "up", HOTSPOT_PROFILE]);
                    }
                    record_result(&mut state, &target, false, &policy);
                    let failed = state
                        .entry("failed".into())
                        .or_insert_with(|| JsonVal::Obj(BTreeMap::new()));
                    if let JsonVal::Obj(fmap) = failed {
                        fmap.insert(target.uuid.clone(), JsonVal::Num(boottime_secs()));
                    }
                    state.insert("last_switch".into(), JsonVal::Num(boottime_secs()));
                    state.remove("candidate");
                    if let Some(JsonVal::Obj(h)) = state.get_mut("handover") {
                        h.insert("phase".into(), JsonVal::Str("RESTORED".into()));
                    }
                    save_state(&root, &state)?;
                    Ok("WIFI_SMART=RESTORED; candidate failed, previous connection restored\n".into())
                }
            }
        }
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "wifi-smart: invalid `{other}` (expected gate|tick|inspect|recover|record-throughput)"
        ))),
    }
}

fn portal_active_key<R: CommandRunner>(runner: &R) -> Option<(String, String, bool)> {
    let iface = find_mt7922_iface().ok()?;
    let dev = query_device_state(runner, &iface).ok()?;
    if !dev.activated || dev.uuid.is_empty() {
        return None;
    }
    let key = format!("{}|{}", dev.uuid, dev.active_path);
    let is_portal = dev.connectivity == "portal";
    Some((key, dev.iface, is_portal))
}

fn open_portal_browser<R: CommandRunner>(runner: &R) -> DomainResult<()> {
    let Some((disp, xauth)) = active_x11_session() else {
        return Err(DomainError::Unsupported(
            "tidak ada sesi X11 aktif untuk membuka browser portal.".into(),
        ));
    };
    let profile = portal_state_dir()?.join("profile");
    ensure_private_dir(&profile)?;
    let unit = format!("blueprint-portal-browser-{}", &random_hex_16()?[..8]);
    let unit_arg = format!("--unit={unit}");
    let disp_env = format!("DISPLAY={disp}");
    let xauth_env = xauth.as_ref().map(|x| format!("XAUTHORITY={x}"));
    let prof_arg = format!("--user-data-dir={}", profile.display());
    let mut sd_args = vec![
        "--user",
        "--quiet",
        "--no-block",
        "--collect",
        &unit_arg,
        "--setenv",
        &disp_env,
    ];
    if let Some(ref xa) = xauth_env {
        sd_args.push("--setenv");
        sd_args.push(xa);
    }
    sd_args.extend_from_slice(&[
        "--",
        "/usr/bin/brave",
        &prof_arg,
        "--no-first-run",
        "--no-default-browser-check",
        "--new-window",
        PORTAL_URL,
    ]);
    let run = runner.run("systemd-run", &sd_args);
    if run.map(|o| o.success()).unwrap_or(false) {
        return Ok(());
    }
    let mut cmd = Command::new("/usr/bin/brave");
    cmd.env("DISPLAY", &disp);
    if let Some(ref xa) = xauth {
        cmd.env("XAUTHORITY", xa);
    }
    cmd.args([
        &prof_arg,
        "--no-first-run",
        "--no-default-browser-check",
        "--new-window",
        PORTAL_URL,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    .map_err(|e| DomainError::Io(format!("spawn brave portal: {e}")))?;
    Ok(())
}

fn write_portal_skip(key: &str) -> DomainResult<()> {
    let rt = portal_runtime_dir()?;
    ensure_private_dir(&rt)?;
    let mut obj = BTreeMap::new();
    obj.insert("key".into(), JsonVal::Str(key.into()));
    obj.insert("at".into(), JsonVal::Num(unix_now_secs()));
    atomic_write_private(
        &rt.join("skip.json"),
        format!("{}\n", JsonVal::Obj(obj).to_compact_json()).as_bytes(),
        0o600,
    )
}

pub fn run_wifi_portal_action<R: CommandRunner>(
    runner: &R,
    action: PortalAction,
) -> DomainResult<String> {
    let arg = match action {
        PortalAction::Link => "link",
        PortalAction::Open => "open",
        PortalAction::Skip => "skip",
    };
    run_wifi_portal_worker(runner, &[arg.to_string()])
}

pub fn run_wifi_portal_worker<R: CommandRunner>(
    runner: &R,
    args: &[String],
) -> DomainResult<String> {
    match args.first().map(String::as_str) {
        None | Some("link") => Ok(format!("PORTAL_URL={PORTAL_URL}\n")),
        Some("-h" | "--help" | "help") => Ok(
            "wifi-portal [link | open | skip | event]\n\
             Captive-portal browser & skip-marker controller (Rust native).\n"
                .into(),
        ),
        Some("open") => {
            open_portal_browser(runner)?;
            Ok(format!("WIFI_PORTAL=OPENED ({PORTAL_URL})\n"))
        }
        Some("skip") => {
            if let Some((key, _, _)) = portal_active_key(runner) {
                write_portal_skip(&key)?;
                let _ = runner.run("systemctl", &["--user", "--no-block", "start", GATE_UNIT]);
                let _ = runner.run("systemctl", &["--user", "--no-block", "start", WORKER_UNIT]);
                Ok(format!("WIFI_PORTAL=SKIPPED ({key})\n"))
            } else {
                Ok("WIFI_PORTAL=NO_ACTIVE_WIFI\n".into())
            }
        }
        Some("event") => {
            let rt = portal_runtime_dir()?;
            ensure_private_dir(&rt)?;
            let Some(_lock) = FileLockGuard::try_acquire(&rt.join("lock")) else {
                return Ok("WIFI_PORTAL=BUSY\n".into());
            };
            let Some((key, _, is_portal)) = portal_active_key(runner) else {
                return Ok("WIFI_PORTAL=NONE\n".into());
            };
            if !is_portal {
                return Ok("WIFI_PORTAL=NONE\n".into());
            }
            if let Ok(raw) = fs::read_to_string(rt.join("skip.json")) {
                if JsonParser::parse(&raw)
                    .and_then(|v| v.get("key").and_then(JsonVal::as_str).map(|k| k == key))
                    .unwrap_or(false)
                {
                    return Ok("WIFI_PORTAL=SKIPPED\n".into());
                }
            }
            if active_x11_session().is_none() {
                return Ok("WIFI_PORTAL=DEFERRED_NO_GUI\n".into());
            }
            let notif = runner.run(
                "dunstify",
                &[
                    "-u",
                    "normal",
                    "-t",
                    "30000",
                    "-h",
                    "string:x-dunst-stack-tag:blueprint-wifi-portal",
                    "-A",
                    "open,Buka login",
                    "-A",
                    "skip,Lewati",
                    "WiFi perlu login",
                    PORTAL_URL,
                ],
            );
            let choice = notif.ok().map(|o| o.stdout.trim().to_string()).unwrap_or_default();
            if choice == "open" {
                open_portal_browser(runner)?;
                return Ok("WIFI_PORTAL=OPENED\n".into());
            }
            if choice == "skip" {
                write_portal_skip(&key)?;
                let _ = runner.run("systemctl", &["--user", "--no-block", "start", GATE_UNIT]);
                return Ok("WIFI_PORTAL=SKIPPED\n".into());
            }
            Ok("WIFI_PORTAL=NOTIFIED\n".into())
        }
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "wifi-portal: invalid `{other}` (expected link|open|skip|event)"
        ))),
    }
}

pub fn run_auto_portal<R: CommandRunner>(runner: &R, args: &[String]) -> DomainResult<i32> {
    if matches!(args.first().map(String::as_str), Some("-h" | "--help" | "help")) {
        println!("auto-portal\nMonitor nmcli untuk captive portal dan buka halaman login otomatis (Rust native).");
        return Ok(0);
    }
    let stopped = install_stop_signals();
    let mut last_conn = String::new();
    let mut notified = String::new();

    let check_portal = |last_conn: &mut String, notified: &mut String| {
        let Ok(st) = runner.run(
            "nmcli",
            &["-t", "--escape", "no", "-f", "DEVICE,TYPE,STATE", "device", "status"],
        ) else {
            return;
        };
        let iface = st.stdout.lines().find_map(|l| {
            let mut p = l.split(':');
            let dev = p.next()?;
            let kind = p.next()?;
            let state = p.next()?;
            (kind == "wifi" && state.starts_with("connected")).then(|| dev.to_string())
        });
        let Some(iface) = iface else {
            last_conn.clear();
            notified.clear();
            return;
        };
        let uuid = runner
            .run("nmcli", &["-g", "GENERAL.CON-UUID", "device", "show", &iface])
            .ok()
            .map(|o| o.stdout.trim().to_string())
            .unwrap_or_default();
        if uuid.is_empty() {
            return;
        }
        let conn = format!("{iface}/{uuid}");
        let status = if conn != *last_conn {
            *last_conn = conn.clone();
            notified.clear();
            thread::sleep(Duration::from_secs(2));
            runner
                .run("nmcli", &["networking", "connectivity", "check"])
                .ok()
                .map(|o| o.stdout.trim().to_string())
                .unwrap_or_default()
        } else {
            runner
                .run("nmcli", &["networking", "connectivity"])
                .ok()
                .map(|o| o.stdout.trim().to_string())
                .unwrap_or_default()
        };
        match status.as_str() {
            "full" => {
                notified.clear();
                return;
            }
            "portal" => {}
            "limited" | "unknown" => {
                let code = runner
                    .run(
                        "curl",
                        &[
                            "--noproxy",
                            "*",
                            "--interface",
                            &iface,
                            "--connect-timeout",
                            "3",
                            "--max-time",
                            "7",
                            "-s",
                            "-o",
                            "/dev/null",
                            "-w",
                            "%{http_code}",
                            PORTAL_PROBE_URL,
                        ],
                    )
                    .ok()
                    .map(|o| o.stdout.trim().to_string())
                    .unwrap_or_default();
                if code == "204" {
                    notified.clear();
                    return;
                }
                if !matches!(code.as_str(), "200" | "301" | "302" | "303" | "307" | "308") {
                    return;
                }
            }
            _ => return,
        }
        if *notified == conn {
            return;
        }
        if active_x11_session().is_none() {
            // No GUI session yet: defer notification/browser launch without
            // triggering headless D-Bus activation of dunst.service.
            return;
        }
        *notified = conn.clone();
        println!("CAPTIVE_PORTAL={conn}");
        let _ = runner.run(
            "dunstify",
            &[
                "-t",
                "10000",
                "-h",
                "string:x-dunst-stack-tag:blueprint-wifi-portal",
                "WiFi perlu login",
                "<a href=\"http://neverssl.com/\">Klik untuk buka halaman login</a>",
            ],
        );
        let _ = open_portal_browser(runner);
    };

    check_portal(&mut last_conn, &mut notified);

    while !stopped.load(Ordering::SeqCst) {
        let Ok(mut child) = Command::new("nmcli")
            .arg("monitor")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            thread::sleep(Duration::from_secs(2));
            continue;
        };
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                if stopped.load(Ordering::SeqCst) || line.is_err() {
                    break;
                }
                check_portal(&mut last_conn, &mut notified);
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        let wait_until = Instant::now() + Duration::from_secs(2);
        while !stopped.load(Ordering::SeqCst) && Instant::now() < wait_until {
            thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(0)
}
