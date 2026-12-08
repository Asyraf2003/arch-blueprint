use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::FileLockGuard;

const KDE_AUTOSTART_MASK: &str =
    "[Desktop Entry]\nType=Application\nName=KDE Connect (disabled by hp kde off)\nHidden=true\n";
const KDE_DBUS_MASK: &str = "[D-BUS Service]\nName=org.kde.kdeconnect\nExec=/usr/bin/false\n";
const WIRELESS_TITLE: &str = "HP Android (Wireless)";

#[derive(Debug, Clone, Default)]
struct HpWirelessConfig {
    endpoint: Option<String>,
    kde_device_id: Option<String>,
    adb_serial: Option<String>,
}

fn home_dir() -> DomainResult<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME tidak diset".into()))
}

fn config_path() -> DomainResult<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or(home_dir()?.join(".config"));
    Ok(base.join("arch-blueprint/hp-wireless.json"))
}

fn load_config() -> HpWirelessConfig {
    let Ok(path) = config_path() else {
        return HpWirelessConfig::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return HpWirelessConfig::default();
    };
    let Some(val) = JsonParser::parse(&raw) else {
        return HpWirelessConfig::default();
    };
    HpWirelessConfig {
        endpoint: val.get("endpoint").and_then(JsonVal::as_str).map(String::from),
        kde_device_id: val
            .get("kde_device_id")
            .and_then(JsonVal::as_str)
            .map(String::from),
        adb_serial: val
            .get("adb_serial")
            .and_then(JsonVal::as_str)
            .map(String::from),
    }
}

fn save_config(cfg: &HpWirelessConfig) -> DomainResult<()> {
    let path = config_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| DomainError::Io(e.to_string()))?;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    let mut map = BTreeMap::new();
    map.insert("version".into(), JsonVal::Num(2.0));
    if let Some(ref ep) = cfg.endpoint {
        map.insert("endpoint".into(), JsonVal::Str(ep.clone()));
    }
    if let Some(ref kid) = cfg.kde_device_id {
        map.insert("kde_device_id".into(), JsonVal::Str(kid.clone()));
    }
    if let Some(ref ser) = cfg.adb_serial {
        map.insert("adb_serial".into(), JsonVal::Str(ser.clone()));
    }
    let body = format!("{}\n", JsonVal::Obj(map).to_compact_json());
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, body).map_err(|e| DomainError::Io(e.to_string()))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        DomainError::Io(e.to_string())
    })
}

fn run_capture(prog: &str, args: &[&str]) -> DomainResult<String> {
    let out = Command::new(prog)
        .args(args)
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_SERIAL")
        .output()
        .map_err(|e| DomainError::Io(format!("{prog} gagal: {e}")))?;
    if !out.status.success() {
        return Err(DomainError::CommandFailed {
            program: prog.into(),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn is_private_ipv4(s: &str) -> bool {
    let Ok(ip) = s.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    ip.is_private() && !ip.is_loopback() && !ip.is_unspecified()
}

fn is_ip_port(s: &str) -> bool {
    let Some((ip, port)) = s.rsplit_once(':') else {
        return false;
    };
    is_private_ipv4(ip) && port.parse::<u16>().map(|p| p > 0).unwrap_or(false)
}

// --- KDE Connect daemon control (exact parity with legacy hp-kde) ---

fn kde_mask_paths() -> DomainResult<(PathBuf, PathBuf)> {
    let home = home_dir()?;
    let cfg = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    Ok((
        cfg.join("autostart/org.kde.kdeconnect.daemon.desktop"),
        data.join("dbus-1/services/org.kde.kdeconnect.service"),
    ))
}

fn kde_daemon_running() -> bool {
    Command::new("pgrep")
        .args(["-u", &super::posix::current_uid().to_string(), "-x", "kdeconnectd"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn reload_user_dbus() {
    let _ = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "ReloadConfig",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

pub fn kde_on() -> DomainResult<String> {
    let (auto_p, dbus_p) = kde_mask_paths()?;
    for p in [&auto_p, &dbus_p] {
        if p.is_file() {
            let _ = fs::remove_file(p);
        }
    }
    reload_user_dbus();
    if !kde_daemon_running() {
        let _ = Command::new("/usr/bin/kdeconnectd")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        for _ in 0..20 {
            if kde_daemon_running() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    let _ = Command::new("kdeconnect-cli")
        .arg("--refresh")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let list = run_capture("kdeconnect-cli", &["-l"]).unwrap_or_default();
    Ok(format!("HP_KDE=ON\n{list}"))
}

pub fn kde_off() -> DomainResult<String> {
    let (auto_p, dbus_p) = kde_mask_paths()?;
    for (p, body) in [(&auto_p, KDE_AUTOSTART_MASK), (&dbus_p, KDE_DBUS_MASK)] {
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(p, body);
    }
    reload_user_dbus();
    let _ = Command::new("pkill")
        .args(["-u", &super::posix::current_uid().to_string(), "-x", "kdeconnectd"])
        .status();
    Ok("HP_KDE=OFF\n".into())
}

fn kde_reachable_ip(device_id: Option<&str>) -> Option<String> {
    if let Ok(out) = run_capture("kdeconnect-cli", &["--list-available"]) {
        for line in out.lines() {
            if let Some(id) = device_id {
                if !line.contains(id) {
                    continue;
                }
            }
            for tok in line.split_whitespace() {
                let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
                if is_private_ipv4(clean) {
                    return Some(clean.to_string());
                }
            }
        }
    }
    // Fallback: Avahi _kdeconnect._udp record matching bound device_id
    if let Some(id) = device_id {
        if let Ok(out) = run_capture("avahi-browse", &["-r", "-p", "-t", "_kdeconnect._udp"]) {
            for line in out.lines() {
                let parts: Vec<&str> = line.split(';').collect();
                if parts.len() >= 9
                    && parts[0] == "="
                    && parts[2] == "IPv4"
                    && parts[4] == "_kdeconnect._udp"
                    && parts[3] == id
                    && is_private_ipv4(parts[7])
                {
                    return Some(parts[7].to_string());
                }
            }
        }
    }
    None
}

// --- ADB discovery + automatic 2-way KDE Connect clipboard & HyperOS background heal ---

fn parse_adb_devices(listing: &str) -> (Vec<String>, Vec<String>) {
    let mut usb = Vec::new();
    let mut wireless = Vec::new();
    for line in listing.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 || parts[1] != "device" {
            continue;
        }
        let serial = parts[0].to_string();
        if serial.starts_with("emulator-") {
            continue;
        }
        if is_ip_port(&serial) || serial.contains("_adb-tls-connect._tcp") {
            if !wireless.contains(&serial) {
                wireless.push(serial);
            }
        } else if !usb.contains(&serial) {
            usb.push(serial);
        }
    }
    (usb, wireless)
}

fn adb_device_ready(serial: &str) -> bool {
    run_capture("adb", &["-s", serial, "get-state"])
        .map(|s| s.trim() == "device")
        .unwrap_or(false)
}

fn adb_try_connect(endpoint: &str) -> bool {
    let _ = Command::new("adb")
        .args(["connect", endpoint])
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_SERIAL")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    adb_device_ready(endpoint)
}

fn discover_avahi_adb_endpoints(bound_serial: Option<&str>) -> Vec<String> {
    let Ok(out) = run_capture("avahi-browse", &["-r", "-p", "-t", "_adb-tls-connect._tcp"]) else {
        return Vec::new();
    };
    let mut matched = Vec::new();
    let mut others = Vec::new();
    for line in out.lines() {
        let parts: Vec<&str> = line.split(';').collect();
        if parts.len() < 9
            || parts[0] != "="
            || parts[2] != "IPv4"
            || parts[4] != "_adb-tls-connect._tcp"
        {
            continue;
        }
        let candidate = format!("{}:{}", parts[7], parts[8]);
        if !is_ip_port(&candidate) {
            continue;
        }
        let is_bound = bound_serial
            .map(|tok| parts[3].starts_with(&format!("adb-{tok}-")))
            .unwrap_or(false);
        if is_bound {
            if !matched.contains(&candidate) {
                matched.push(candidate);
            }
        } else if !others.contains(&candidate) {
            others.push(candidate);
        }
    }
    matched.extend(others);
    matched
}

fn adb_phone_wifi_ip(serial: &str) -> Option<String> {
    for args in [
        &["-s", serial, "shell", "ip", "-4", "-o", "addr", "show", "wlan0"][..],
        &["-s", serial, "shell", "ip", "-4", "route", "get", "1.1.1.1"][..],
    ] {
        if let Ok(out) = run_capture("adb", args) {
            for tok in out.split_whitespace() {
                let clean = tok.split('/').next().unwrap_or("");
                if is_private_ipv4(clean) {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

/// Checks whether Android KDE Connect already holds READ_LOGS + READ_CLIPBOARD + SYSTEM_ALERT_WINDOW.
fn kde_android_clip_already_granted(serial: &str) -> bool {
    let check_cmd = "dumpsys package org.kde.kdeconnect_tp 2>/dev/null | grep -q 'android.permission.READ_LOGS: granted=true' && \
                     appops get org.kde.kdeconnect_tp READ_CLIPBOARD 2>/dev/null | grep -q 'allow' && \
                     appops get org.kde.kdeconnect_tp SYSTEM_ALERT_WINDOW 2>/dev/null | grep -q 'allow'";
    Command::new("adb")
        .args(["-s", serial, "shell", check_cmd])
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_SERIAL")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Idempotent Android 10+ & Xiaomi HyperOS KDE Connect 2-way clipboard and background heal.
/// Automatically grants READ_LOGS, SYSTEM_ALERT_WINDOW, READ_CLIPBOARD, HyperOS autostart/bg
/// (10008/10021), Doze whitelist, and disables ADB auth timeout. Restarts KDE Connect on phone
/// only when `force_wake` is true or permissions were previously missing so ClipboardListener activates!
pub fn heal_kde_android(serial: &str, force_wake: bool) -> bool {
    let needs_wake = force_wake || !kde_android_clip_already_granted(serial);
    let mut script = String::from(
        "settings put global adb_allowed_connection_time 0 2>/dev/null || true; \
         pm grant org.kde.kdeconnect_tp android.permission.READ_LOGS 2>/dev/null || true; \
         appops set org.kde.kdeconnect_tp SYSTEM_ALERT_WINDOW allow 2>/dev/null || true; \
         appops set org.kde.kdeconnect_tp READ_CLIPBOARD allow 2>/dev/null || true; \
         appops set --uid org.kde.kdeconnect_tp READ_CLIPBOARD allow 2>/dev/null || true; \
         appops set org.kde.kdeconnect_tp 10008 allow 2>/dev/null || true; \
         appops set org.kde.kdeconnect_tp 10021 allow 2>/dev/null || true; \
         dumpsys deviceidle whitelist +org.kde.kdeconnect_tp >/dev/null 2>&1 || true",
    );
    if needs_wake {
        script.push_str(
            "; am force-stop org.kde.kdeconnect_tp 2>/dev/null || true; \
             sleep 1; \
             monkey -p org.kde.kdeconnect_tp -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1 || true",
        );
    }
    Command::new("adb")
        .args(["-s", serial, "shell", &script])
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_SERIAL")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Finds or connects an authorized ADB transport (wireless first, then saved/KDE IP:5555, then USB).
fn resolve_adb_transport(cfg: &mut HpWirelessConfig) -> Option<String> {
    let listing = run_capture("adb", &["devices", "-l"]).unwrap_or_default();
    let (usb_list, wireless_list) = parse_adb_devices(&listing);

    // 1. Existing active wireless transport
    if let Some(serial) = wireless_list.first() {
        if adb_device_ready(serial) {
            if is_ip_port(serial) && cfg.endpoint.as_deref() != Some(serial.as_str()) {
                cfg.endpoint = Some(serial.clone());
                let _ = save_config(cfg);
            }
            return Some(serial.clone());
        }
    }

    // 2. Avahi mDNS Wireless Debugging (`_adb-tls-connect._tcp`)
    for ep in discover_avahi_adb_endpoints(cfg.adb_serial.as_deref()) {
        if adb_try_connect(&ep) {
            cfg.endpoint = Some(ep.clone());
            let _ = save_config(cfg);
            return Some(ep);
        }
    }

    // 3. Current KDE Connect LAN IP on port 5555 (e.g. after Wi-Fi switch!)
    if let Some(ip) = kde_reachable_ip(cfg.kde_device_id.as_deref()) {
        let ep5555 = format!("{ip}:5555");
        if adb_try_connect(&ep5555) {
            cfg.endpoint = Some(ep5555.clone());
            let _ = save_config(cfg);
            return Some(ep5555);
        }
    }

    // 4. Saved endpoint in hp-wireless.json
    if let Some(saved) = cfg.endpoint.clone() {
        if is_ip_port(&saved) && adb_try_connect(&saved) {
            return Some(saved);
        }
    }

    // 5. Connected USB phone (auto-promote to tcpip 5555 if on Wi-Fi so future calls are wireless!)
    if let Some(usb) = usb_list.first() {
        if adb_device_ready(usb) {
            return Some(usb.clone());
        }
    }

    None
}

fn scrcpy_running() -> bool {
    Command::new("pgrep")
        .args(["-u", &super::posix::current_uid().to_string(), "-x", "scrcpy"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn start_scrcpy(serial: &str, title: &str) -> DomainResult<()> {
    Command::new("scrcpy")
        .args(["-s", serial, "--window-title", title])
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_SERIAL")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| DomainError::Io(format!("scrcpy gagal dijalankan: {e}")))?;
    Ok(())
}

fn stop_scrcpy() {
    let _ = Command::new("pkill")
        .args(["-u", &super::posix::current_uid().to_string(), "-x", "scrcpy"])
        .status();
}

pub fn hp_recover() -> DomainResult<String> {
    let mut cfg = load_config();
    let _ = kde_on();
    let listing = run_capture("adb", &["devices", "-l"])?;
    let (usb_list, wireless_list) = parse_adb_devices(&listing);

    if let Some(usb) = usb_list.first() {
        if cfg.adb_serial.is_none() {
            cfg.adb_serial = Some(usb.clone());
        }
        let ip = adb_phone_wifi_ip(usb)
            .or_else(|| kde_reachable_ip(cfg.kde_device_id.as_deref()))
            .ok_or_else(|| {
                DomainError::Unsupported(
                    "HP belum tersambung ke Wi-Fi (IPv4 wlan0 tidak ditemukan). Sambungkan HP ke Wi-Fi yang sama lalu ulangi: hp recover".into(),
                )
            })?;
        let healed = heal_kde_android(usb, true);
        let _ = run_capture("adb", &["-s", usb, "tcpip", "5555"]);
        let target = format!("{ip}:5555");
        let mut ok = false;
        for _ in 0..8 {
            thread::sleep(Duration::from_millis(600));
            if adb_try_connect(&target) {
                ok = true;
                break;
            }
        }
        if !ok {
            return Err(DomainError::Unsupported(format!(
                "adb tcpip 5555 aktif tetapi koneksi Wi-Fi ke {target} gagal."
            )));
        }
        cfg.endpoint = Some(target.clone());
        save_config(&cfg)?;
        return Ok(format!(
            "HP_RECOVER=READY\nMODE=TCP_5555\nENDPOINT={target}\nKDE_CLIPBOARD={}\nNEXT=Kabel USB boleh dicabut; gunakan Copilot + H.\n",
            if healed { "HEALED (2-arah + HyperOS bg)" } else { "WARN" }
        ));
    }

    if let Some(w) = wireless_list.first().cloned().or_else(|| resolve_adb_transport(&mut cfg)) {
        let healed = heal_kde_android(&w, true);
        if is_ip_port(&w) {
            cfg.endpoint = Some(w.clone());
            let _ = save_config(&cfg);
        }
        return Ok(format!(
            "HP_RECOVER=READY\nMODE=WIRELESS\nENDPOINT={w}\nKDE_CLIPBOARD={}\nNEXT=Tekan Copilot + H untuk sync + layar Wi-Fi.\n",
            if healed { "HEALED (2-arah + HyperOS bg)" } else { "WARN" }
        ));
    }

    Err(DomainError::Unsupported(
        "HP belum tersambung ke ADB.\n\
         1) Setelah HP reboot: colok kabel USB sekali lalu jalankan `hp recover` (aktifkan tcpip 5555 + pulihkan izin clipboard KDE otomatis).\n\
         2) Tanpa kabel: aktifkan Wireless Debugging di HP lalu tekan Copilot + H."
            .into(),
    ))
}

fn hp_auth_lock_path() -> PathBuf {
    if let Some(runtime) = env::var_os("XDG_RUNTIME_DIR") {
        let dir = PathBuf::from(runtime).join("arch-blueprint");
        let _ = fs::create_dir_all(&dir);
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
        return dir.join("hp-auth.lock");
    }
    PathBuf::from(format!(
        "/tmp/arch-blueprint-hp-auth-{}.lock",
        super::posix::current_uid()
    ))
}

/// Core HP toggle gate decision: turning OFF when `scrcpy` is active skips auth,
/// while entering/activating HP requires operator face or PAM password authentication.
pub fn run_hp_toggle_gated<FAuth, FOff, FOn>(
    scrcpy_active: bool,
    auth: FAuth,
    turn_off: FOff,
    turn_on: FOn,
) -> DomainResult<String>
where
    FAuth: FnOnce() -> DomainResult<bool>,
    FOff: FnOnce() -> DomainResult<String>,
    FOn: FnOnce() -> DomainResult<String>,
{
    if scrcpy_active {
        return turn_off();
    }
    if !auth()? {
        return Err(DomainError::Unsupported(
            "HP_AUTH=DENIED (autentikasi wajah/password dibatalkan)".into(),
        ));
    }
    turn_on()
}

fn require_hp_auth() -> DomainResult<Option<FileLockGuard>> {
    let lock_path = hp_auth_lock_path();
    let Some(lock) = FileLockGuard::try_acquire(&lock_path) else {
        return Ok(None);
    };
    if !super::security::authenticate_operator()? {
        return Err(DomainError::Unsupported(
            "HP_AUTH=DENIED (autentikasi wajah/password dibatalkan)".into(),
        ));
    }
    Ok(Some(lock))
}

pub fn hp_wireless_on() -> DomainResult<String> {
    let Some(_lock) = require_hp_auth()? else {
        return Ok("HP_AUTH=IN_PROGRESS\n".into());
    };
    let mut cfg = load_config();
    let _ = kde_on();
    if let Some(serial) = resolve_adb_transport(&mut cfg) {
        let healed = heal_kde_android(&serial, false);
        if !scrcpy_running() {
            start_scrcpy(&serial, WIRELESS_TITLE)?;
        }
        Ok(format!(
            "HP=ON (KDE + Wireless {serial}; clipboard 2-arah {})\n",
            if healed { "HEALED" } else { "checked" }
        ))
    } else {
        Ok(
            "HP=KDE_ON (ADB Wi-Fi belum tersambung; nyalakan Wireless Debugging atau colok kabel sekali lalu `hp recover`)\n"
                .into(),
        )
    }
}

pub fn hp_wireless_off() -> DomainResult<String> {
    stop_scrcpy();
    let _ = kde_off();
    Ok("HP=OFF (KDE Connect & mirroring berhenti)\n".into())
}

pub fn hp_wireless_toggle() -> DomainResult<String> {
    if scrcpy_running() {
        return hp_wireless_off();
    }
    let lock_path = hp_auth_lock_path();
    let Some(_lock) = FileLockGuard::try_acquire(&lock_path) else {
        return Ok("HP_AUTH=IN_PROGRESS\n".into());
    };
    run_hp_toggle_gated(
        false,
        super::security::authenticate_operator,
        hp_wireless_off,
        || {
            let mut cfg = load_config();
            let kde_was_on = kde_daemon_running();
            let _ = kde_on();
            if let Some(serial) = resolve_adb_transport(&mut cfg) {
                let healed = heal_kde_android(&serial, false);
                start_scrcpy(&serial, WIRELESS_TITLE)?;
                return Ok(format!(
                    "HP=ON (KDE + Wireless {serial}; clipboard 2-arah {})\n",
                    if healed { "HEALED" } else { "OK" }
                ));
            }
            if kde_was_on {
                // KDE was already ON and no wireless ADB is reachable -> toggle cleanly OFF on second tap.
                hp_wireless_off()
            } else {
                Ok(
                    "HP=KDE_ON (ADB Wi-Fi belum aktif; nyalakan Wireless Debugging atau colok kabel sekali lalu `hp recover`)\n"
                        .into(),
                )
            }
        },
    )
}

pub fn run_hp(args: &[String]) -> DomainResult<String> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => Ok(
            "hp [status|on|off|toggle|recover|kde ...|wireless ...]\n\
             Kontrol terpadu HP Android (KDE Connect + clipboard 2-arah + scrcpy USB/Wi-Fi).\n\
               hp on / off       mirroring USB/Wi-Fi (on butuh wajah/password) + auto-heal clipboard KDE Connect\n\
               hp toggle         (Copilot+H) nyalakan KDE + Wi-Fi mirroring (wajah/password), atau matikan langsung\n\
               hp recover        pemulihan 1 langkah pasca-reboot (tcpip 5555 + izin clipboard HyperOS)\n\
               hp kde <cmd>      kontrol KDE Connect (status|on|off|refresh|ping|clip)\n\
               hp wireless <cmd> kontrol wireless ADB (status|on|off|toggle|recover|scan|connect)\n"
                .into(),
        ),
        None | Some("status") => {
            let cfg = load_config();
            let kde_st = if kde_daemon_running() { "ON" } else { "OFF" };
            let scr_st = if scrcpy_running() { "ON" } else { "OFF" };
            let devs = run_capture("adb", &["devices", "-l"]).unwrap_or_default();
            let kde_list = run_capture("kdeconnect-cli", &["-l"]).unwrap_or_default();
            Ok(format!(
                "HP_KDE={kde_st} SCRCPY={scr_st} ENDPOINT={}\n{kde_list}{devs}",
                cfg.endpoint.as_deref().unwrap_or("-")
            ))
        }
        Some("on") => {
            let Some(_lock) = require_hp_auth()? else {
                return Ok("HP_AUTH=IN_PROGRESS\n".into());
            };
            let mut cfg = load_config();
            let _ = kde_on();
            let Some(serial) = resolve_adb_transport(&mut cfg) else {
                return Err(DomainError::NotFound(
                    "HP belum tersambung via USB maupun Wi-Fi ADB; jalankan `hp recover` atau nyalakan Wireless Debugging.".into(),
                ));
            };
            let healed = heal_kde_android(&serial, false);
            if !scrcpy_running() {
                start_scrcpy(&serial, "HP Android")?;
            }
            Ok(format!(
                "HP=ON ({serial}; KDE clipboard {})\n",
                if healed { "HEALED" } else { "checked" }
            ))
        }
        Some("off") => hp_wireless_off(),
        Some("toggle") => hp_wireless_toggle(),
        Some("recover") => hp_recover(),
        Some("kde") => run_hp_kde(&args[1..]),
        Some("wireless") => run_hp_wireless(&args[1..]),
        Some(other) => Err(DomainError::InvalidArgument(format!("hp: invalid `{other}`"))),
    }
}

pub fn run_hp_kde(args: &[String]) -> DomainResult<String> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => Ok(
            "hp-kde [status|on|off|refresh|ping|clip|heal]\n\
             Kontrol KDE Connect native + perbaikan izin clipboard Android 2-arah (on butuh wajah/password).\n"
                .into(),
        ),
        None | Some("status") => {
            let st = if kde_daemon_running() { "ON" } else { "OFF" };
            let list = run_capture("kdeconnect-cli", &["-l"]).unwrap_or_default();
            Ok(format!("HP_KDE={st}\n{list}"))
        }
        Some("on") => {
            let Some(_lock) = require_hp_auth()? else {
                return Ok("HP_AUTH=IN_PROGRESS\n".into());
            };
            kde_on()
        }
        Some("off") => kde_off(),
        Some("refresh") => run_capture("kdeconnect-cli", &["--refresh"]),
        Some("heal") => {
            let mut cfg = load_config();
            let Some(serial) = resolve_adb_transport(&mut cfg) else {
                return Err(DomainError::NotFound(
                    "ADB belum tersambung ke HP; aktifkan Wireless Debugging atau colok kabel lalu `hp recover`.".into(),
                ));
            };
            let ok = heal_kde_android(&serial, true);
            Ok(format!(
                "KDE_CLIPBOARD={} ({serial})\n",
                if ok { "HEALED" } else { "FAILED" }
            ))
        }
        Some("ping") => {
            let id = run_capture("kdeconnect-cli", &["-a", "--id-only"])?
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if id.is_empty() {
                return Err(DomainError::NotFound(
                    "tidak ada perangkat KDE Connect yang aktif.".into(),
                ));
            }
            run_capture("kdeconnect-cli", &["-d", &id, "--ping"])
        }
        Some("clip") => {
            let id = run_capture("kdeconnect-cli", &["-a", "--id-only"])?
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if id.is_empty() {
                return Err(DomainError::NotFound(
                    "tidak ada perangkat KDE Connect yang aktif.".into(),
                ));
            }
            run_capture("kdeconnect-cli", &["-d", &id, "--send-clipboard"])
        }
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "hp-kde: invalid `{other}`"
        ))),
    }
}

pub fn run_hp_wireless(args: &[String]) -> DomainResult<String> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => Ok(
            "hp-wireless [status|on|off|toggle|recover|scan|connect <host:port>]\n\
             Mirroring Android Wi-Fi + KDE Connect + auto-heal clipboard 2-arah (Copilot+H; on butuh wajah/password).\n"
                .into(),
        ),
        None | Some("status") => {
            let cfg = load_config();
            let kde_st = if kde_daemon_running() { "ON" } else { "OFF" };
            let scr_st = if scrcpy_running() { "ON" } else { "OFF" };
            let avahi = discover_avahi_adb_endpoints(cfg.adb_serial.as_deref());
            Ok(format!(
                "HP_WIRELESS: KDE={kde_st} SCRCPY={scr_st} SAVED={} AVAHI={}\n",
                cfg.endpoint.as_deref().unwrap_or("-"),
                if avahi.is_empty() {
                    "-".to_string()
                } else {
                    avahi.join(",")
                }
            ))
        }
        Some("scan") => {
            let out = run_capture("avahi-browse", &["-prt", "_adb-tls-connect._tcp"])?;
            if out.trim().is_empty() {
                Ok("HP_WIRELESS=NO_ADB_TLS_ADVERTISEMENT\n".into())
            } else {
                Ok(out)
            }
        }
        Some("on") => hp_wireless_on(),
        Some("off") => hp_wireless_off(),
        Some("toggle") => hp_wireless_toggle(),
        Some("recover") => hp_recover(),
        Some("connect") => {
            let ep = args.get(1).ok_or_else(|| {
                DomainError::InvalidArgument("Usage: hp-wireless connect <host:port>".into())
            })?;
            let out = run_capture("adb", &["connect", ep])?;
            if adb_device_ready(ep) {
                let mut cfg = load_config();
                cfg.endpoint = Some(ep.clone());
                let _ = save_config(&cfg);
                let _ = heal_kde_android(ep, false);
            }
            Ok(out)
        }
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "hp-wireless: invalid `{other}`"
        ))),
    }
}

/// Interactive terminal handler for Thunar clicks on symlinks, CLI executables (`~/bin/*`),
/// and unknown binary files so clicking ANY file in Thunar always gives clear visual feedback.
pub fn run_open_file(args: &[String]) -> DomainResult<i32> {
    let Some(raw_path) = args.first() else {
        println!("Usage: blueprint open-file <path>");
        return Ok(0);
    };
    let path = PathBuf::from(raw_path);
    let meta = fs::symlink_metadata(&path);
    let is_symlink = meta
        .as_ref()
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false);
    let link_target = if is_symlink {
        fs::read_link(&path).ok()
    } else {
        None
    };
    let canonical = fs::canonicalize(&path).ok();
    let real_meta = fs::metadata(&path).ok();
    let is_exec = real_meta
        .as_ref()
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false);
    let size = real_meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mime = run_capture("file", &["--mime-type", "-b", "-L", raw_path])
        .unwrap_or_else(|_| "unknown".into());
    let desc = run_capture("file", &["-b", "-L", raw_path]).unwrap_or_else(|_| "-".into());

    println!("============================================================");
    println!("File   : {}", path.display());
    if let Some(ref tgt) = link_target {
        println!("Symlink: -> {}", tgt.display());
    }
    if let Some(ref canon) = canonical {
        if canon != &path {
            println!("Target : {}", canon.display());
        }
    }
    println!("Tipe   : {} ({} bytes)", mime.trim(), size);
    println!("Info   : {}", desc.trim());
    println!("============================================================");

    if real_meta.is_none() {
        println!("\n[GAGAL TERBUKA] Target file atau symlink tidak ditemukan (broken symlink).");
    } else if is_exec {
        println!("\nIni adalah perintah CLI / executable (bukan dokumen GUI).");
        println!("--- Pratinjau `--help` ---");
        let help_out = Command::new(&path)
            .arg("--help")
            .stdin(Stdio::null())
            .output();
        match help_out {
            Ok(o) => {
                let txt = String::from_utf8_lossy(&o.stdout);
                let err = String::from_utf8_lossy(&o.stderr);
                if !txt.trim().is_empty() {
                    print!("{txt}");
                } else if !err.trim().is_empty() {
                    print!("{err}");
                } else {
                    println!("(tidak ada output --help)");
                }
            }
            Err(e) => println!("(gagal membaca --help: {e})"),
        }
    } else if mime.trim().starts_with("text/") {
        let _ = Command::new("nvim").arg(&path).status();
        return Ok(0);
    } else {
        println!(
            "\n[INFO] File bertipe `{}` tidak memiliki aplikasi GUI default untuk dibuka langsung.",
            mime.trim()
        );
    }

    println!("\nPilihan:");
    if is_exec {
        println!("  [r] Jalankan perintah ini di terminal");
    }
    if let Some(ref canon) = canonical {
        if canon.parent().is_some() && is_symlink {
            println!("  [f] Buka folder target symlink di Thunar");
        }
    }
    println!("  [Enter / q] Tutup");
    print!("\nPilih: ");
    let _ = std::io::Write::flush(&mut std::io::stdout());

    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    match line.trim().to_ascii_lowercase().as_str() {
        "r" if is_exec => {
            println!("\n--- Menjalankan {} ---", path.display());
            let _ = Command::new(&path).status();
            print!("\n[Selesai — tekan Enter untuk tutup]");
            let _ = std::io::Write::flush(&mut std::io::stdout());
            let mut end = String::new();
            let _ = std::io::stdin().read_line(&mut end);
        }
        "f" => {
            if let Some(parent) = canonical.as_deref().and_then(Path::parent) {
                let _ = Command::new("thunar")
                    .arg(parent)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
        }
        _ => {}
    }
    Ok(0)
}
