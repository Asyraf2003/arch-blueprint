use std::collections::BTreeMap;
use std::env;
use std::ffi::{c_char, c_int, CString};
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use blueprint_domain::ai::{CAMERA_MODEL_ID, CAMERA_RGB_PATH, CAMERA_VENDOR_ID};
use blueprint_domain::network::{
    format_wifi_qr_payload, is_valid_mac, parse_active_wifi_connection,
    parse_saved_wifi_connections, parse_wifi_qr_payload, render_qr_halfblock,
    select_active_wifi_profile, select_wifi_disconnect_interface, validate_hotspot_credentials,
    HotspotAction, PortalAction, WifiConnectTarget, WifiQrConfig, VPN_PROFILE,
};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, FileSystem, NetworkPort, WifiStatusSnapshot};

use super::posix::{read_masked_password, DlLib};

const HOTSPOT_PROFILE: &str = "arch-blueprint-hotspot";

#[repr(C)]
struct LibQrCode {
    version: c_int,
    width: c_int,
    data: *mut u8,
}

type QrEncodeStringFn = unsafe extern "C" fn(*const c_char, c_int, c_int, c_int, c_int) -> *mut LibQrCode;
type QrFreeFn = unsafe extern "C" fn(*mut LibQrCode);

fn encode_qr_terminal(payload: &str) -> DomainResult<String> {
    if let Ok(lib) = DlLib::open("libqrencode.so.4") {
        let encode: QrEncodeStringFn = unsafe { lib.symbol("QRcode_encodeString")? };
        let free: QrFreeFn = unsafe { lib.symbol("QRcode_free")? };
        let c_payload = CString::new(payload)
            .map_err(|_| DomainError::InvalidArgument("payload QR mengandung byte NUL.".into()))?;
        // version=0 (auto), level=1 (QR_ECLEVEL_M), hint=2 (QR_MODE_8), casesensitive=1
        let ptr = unsafe { encode(c_payload.as_ptr(), 0, 1, 2, 1) };
        if !ptr.is_null() {
            let (width, bytes) = unsafe {
                let qr = &*ptr;
                let w = qr.width.max(0) as usize;
                let len = w.saturating_mul(w);
                let data = if len > 0 && !qr.data.is_null() {
                    std::slice::from_raw_parts(qr.data, len).to_vec()
                } else {
                    Vec::new()
                };
                (w, data)
            };
            unsafe { free(ptr) };
            return render_qr_halfblock(width, &bytes);
        }
    }

    let out = Command::new("qrencode")
        .args(["-t", "ANSIUTF8", "-m", "2", "-l", "M", "-o", "-", payload])
        .output()
        .map_err(|e| DomainError::Unsupported(format!("libqrencode/qrencode tidak tersedia: {e}")))?;
    if !out.status.success() {
        return Err(DomainError::CommandFailed {
            program: "qrencode".into(),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn video_device_accessible(dev: &Path) -> bool {
    let Ok(c_path) = CString::new(dev.to_string_lossy().as_bytes()) else {
        return false;
    };
    extern "C" {
        fn access(pathname: *const c_char, mode: c_int) -> c_int;
    }
    const R_OK: c_int = 4;
    const W_OK: c_int = 2;
    unsafe { access(c_path.as_ptr(), R_OK | W_OK) == 0 }
}

fn find_rgb_camera_device() -> DomainResult<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir("/sys/class/video4linux")
        .map_err(|e| DomainError::Io(format!("baca /sys/class/video4linux: {e}")))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("video"))
        })
        .collect();
    entries.sort();

    let mut camera_ai_dev: Option<PathBuf> = None;
    let mut zenbook_rgb_dev: Option<PathBuf> = None;
    let mut fallback: Option<PathBuf> = None;

    for path in entries {
        let Some(fname) = path.file_name() else {
            continue;
        };
        let dev_node = Path::new("/dev").join(fname);
        if !video_device_accessible(&dev_node) {
            continue;
        }

        let name_txt = fs::read_to_string(path.join("name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let low = name_txt.to_ascii_lowercase();
        if low.contains("camera ai") {
            camera_ai_dev = Some(dev_node);
            continue;
        }

        let idx = fs::read_to_string(path.join("index"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if idx != "0" || low.contains("v4l2loopback") || low.contains(" ir") {
            continue;
        }

        if let Ok(out) = Command::new("udevadm")
            .args([
                "info",
                "--query=property",
                &format!("--path={}", path.display()),
            ])
            .output()
        {
            if out.status.success() {
                let info = String::from_utf8_lossy(&out.stdout);
                let mut props = BTreeMap::new();
                for line in info.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        props.insert(k, v);
                    }
                }
                if props.get("ID_PATH").copied() == Some(CAMERA_RGB_PATH)
                    && props.get("ID_VENDOR_ID").copied() == Some(CAMERA_VENDOR_ID)
                    && props.get("ID_MODEL_ID").copied() == Some(CAMERA_MODEL_ID)
                {
                    zenbook_rgb_dev = Some(dev_node);
                    continue;
                }
            }
        }

        if fallback.is_none() {
            fallback = Some(dev_node);
        }
    }

    camera_ai_dev
        .or(zenbook_rgb_dev)
        .or(fallback)
        .ok_or_else(|| {
            DomainError::NotFound(
                "kamera RGB yang bisa diakses tidak ditemukan di /dev/video*; gunakan `wifi qr FILE` untuk gambar QR."
                    .into(),
            )
        })
}

fn scan_wifi_qr_from_camera(dev: &Path) -> DomainResult<WifiQrConfig> {
    let mut cmd = Command::new("zbarcam");
    cmd.args([
        "--raw",
        "--quiet",
        "--nodbus",
        "-Sdisable",
        "-Sqrcode.enable",
    ]);
    if env::var_os("DISPLAY").map(|v| v.is_empty()).unwrap_or(true) {
        cmd.arg("--nodisplay");
    }
    cmd.arg(dev);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    eprintln!(
        "Arahkan kode QR Wi-Fi ke kamera PC ({}) — tutup jendela kamera atau Ctrl+C untuk batal...",
        dev.display()
    );

    let mut child = cmd.spawn().map_err(|e| {
        DomainError::Unsupported(format!(
            "zbarcam tidak tersedia untuk pindai QR kamera ({e}); pastikan paket zbar terpasang."
        ))
    })?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| DomainError::Io("gagal membaca stdout zbarcam.".into()))?;
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let mut decoded: Option<WifiQrConfig> = None;

    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| DomainError::Io(format!("baca zbarcam: {e}")))?;
        if n == 0 {
            break;
        }
        let payload = line.trim();
        if payload.is_empty() {
            continue;
        }
        match parse_wifi_qr_payload(payload) {
            Ok(cfg) => {
                decoded = Some(cfg);
                break;
            }
            Err(_) => {
                eprintln!("QR terbaca bukan kode Wi-Fi; arahkan QR Wi-Fi ke kamera...");
            }
        }
    }

    if decoded.is_some() {
        let _ = child.kill();
        let _ = child.wait();
        return Ok(decoded.unwrap());
    }

    let output = child
        .wait_with_output()
        .map_err(|e| DomainError::Io(format!("wait zbarcam: {e}")))?;
    let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !err.is_empty() && !output.status.success() {
        return Err(DomainError::CommandFailed {
            program: "zbarcam".into(),
            code: output.status.code(),
            stderr: err,
        });
    }
    Err(DomainError::InvalidArgument(
        "pemindaian QR Wi-Fi dibatalkan.".into(),
    ))
}

pub struct NativeNetworkManager<R: CommandRunner, F: FileSystem> {
    runner: R,
    fs: F,
}

impl<R: CommandRunner, F: FileSystem> NativeNetworkManager<R, F> {
    pub fn new(runner: R, fs: F) -> Self {
        Self { runner, fs }
    }

    fn nmcli(&self, args: &[&str]) -> DomainResult<String> {
        let out = self.runner.run("nmcli", args)?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "nmcli".into(),
                code: out.status_code,
                stderr: if out.stderr.trim().is_empty() {
                    out.stdout
                } else {
                    out.stderr
                },
            });
        }
        Ok(out.stdout)
    }

    fn require_visible_ap(&self, mac: &str) -> DomainResult<()> {
        let scan = self
            .nmcli(&["-t", "--escape", "no", "-f", "BSSID", "device", "wifi", "list", "--rescan", "yes"])
            .map_err(|_| {
                DomainError::Unsupported(
                    "WIFI_AP_CHECK=SCAN_FAILED; cannot verify selected BSSID without a Wi-Fi scan"
                        .into(),
                )
            })?;
        let target = mac.to_ascii_uppercase();
        if !scan.lines().any(|l| l.trim().to_ascii_uppercase() == target) {
            return Err(DomainError::NotFound(format!(
                "WIFI_AP_CHECK=NOT_VISIBLE BSSID={mac}; selected AP is not visible here"
            )));
        }
        Ok(())
    }

    fn hotspot_conf_path(&self) -> DomainResult<PathBuf> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| self.fs.home_dir().map(|h| h.join(".config")))
            .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
        Ok(base.join("arch-blueprint/hotspot.conf"))
    }
}

impl<R: CommandRunner, F: FileSystem> NetworkPort for NativeNetworkManager<R, F> {
    fn is_guest_user(&self) -> bool {
        self.runner
            .run("id", &["-un"])
            .ok()
            .map(|o| o.stdout.trim() == "guest")
            .unwrap_or(false)
    }

    fn vpn_is_active(&self) -> DomainResult<bool> {
        let expected = format!("{VPN_PROFILE}:wireguard");
        let profiles = self.nmcli(&["-t", "-f", "NAME,TYPE", "connection", "show"])?;
        let matches = profiles.lines().filter(|l| *l == expected).count();
        if matches != 1 {
            return Err(DomainError::NotFound(
                "profil WireGuard proton-wg tidak ditemukan atau ambigu.".into(),
            ));
        }
        let active = self.nmcli(&["-t", "-f", "NAME,TYPE", "connection", "show", "--active"])?;
        Ok(active.lines().any(|l| l == expected))
    }

    fn vpn_set_active(&self, active: bool) -> DomainResult<bool> {
        let current = self.vpn_is_active()?;
        if current == active {
            return Ok(active);
        }
        let op = if active { "up" } else { "down" };
        let res = self.runner.run(
            "nmcli",
            &["--wait", "60", "connection", op, "id", VPN_PROFILE],
        )?;
        let actual = self.vpn_is_active()?;
        if actual != active {
            return Err(DomainError::CommandFailed {
                program: format!("nmcli connection {op}"),
                code: res.status_code,
                stderr: format!("{} {}", res.stderr.trim(), res.stdout.trim()),
            });
        }
        Ok(actual)
    }

    fn bt_status(&self) -> DomainResult<String> {
        let out = self.runner.run("bluetoothctl", &["show"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "bluetoothctl show".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        let filtered: Vec<&str> = out
            .stdout
            .lines()
            .filter(|l| {
                l.contains("Powered:") || l.contains("PowerState:") || l.contains("Discovering:")
            })
            .collect();
        Ok(format!("{}\n", filtered.join("\n")))
    }

    fn bt_power_on(&self) -> DomainResult<()> {
        if self.is_guest_user() {
            let _ = self.runner.run("rfkill", &["unblock", "bluetooth"]);
        } else {
            let _ = self.runner.run("sudo", &["rfkill", "unblock", "bluetooth"]);
        }
        for _ in 0..20 {
            let ok = if self.is_guest_user() {
                self.runner
                    .run(
                        "pkexec",
                        &["/usr/local/libexec/arch-guest-bluetooth-device", "on"],
                    )
                    .map(|o| o.success())
                    .unwrap_or(false)
            } else {
                self.runner
                    .run("bluetoothctl", &["power", "on"])
                    .map(|o| o.success())
                    .unwrap_or(false)
            };
            if ok {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(200));
        }
        Err(DomainError::CommandFailed {
            program: "bluetoothctl power on".into(),
            code: Some(1),
            stderr: "BLUETOOTH=FAIL".into(),
        })
    }

    fn bt_power_off(&self) -> DomainResult<()> {
        if self.is_guest_user() {
            let dev = self.runner.run(
                "pkexec",
                &["/usr/local/libexec/arch-guest-bluetooth-device", "off"],
            )?;
            let rfk = self.runner.run("rfkill", &["block", "bluetooth"])?;
            if !dev.success() && !rfk.success() {
                return Err(DomainError::CommandFailed {
                    program: "arch-guest-bluetooth-device off".into(),
                    code: dev.status_code.or(rfk.status_code),
                    stderr: format!("{} {}", dev.stderr.trim(), rfk.stderr.trim())
                        .trim()
                        .to_string(),
                });
            }
        } else {
            let bt = self.runner.run("bluetoothctl", &["power", "off"])?;
            let rfk = self.runner.run("sudo", &["rfkill", "block", "bluetooth"])?;
            if !bt.success() && !rfk.success() {
                return Err(DomainError::CommandFailed {
                    program: "bluetoothctl power off".into(),
                    code: bt.status_code.or(rfk.status_code),
                    stderr: format!("{} {}", bt.stderr.trim(), rfk.stderr.trim())
                        .trim()
                        .to_string(),
                });
            }
        }
        Ok(())
    }

    fn bt_command(&self, args: &[&str]) -> DomainResult<String> {
        if self.is_guest_user()
            && args.len() == 2
            && matches!(args[0], "connect" | "disconnect")
        {
            let out = self.runner.run(
                "pkexec",
                &["/usr/local/libexec/arch-guest-bluetooth-device", args[0], args[1]],
            )?;
            if !out.success() {
                return Err(DomainError::CommandFailed {
                    program: "arch-guest-bluetooth-device".into(),
                    code: out.status_code,
                    stderr: out.stderr,
                });
            }
            return Ok(out.stdout);
        }
        let out = self.runner.run("bluetoothctl", args)?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "bluetoothctl".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(out.stdout)
    }

    fn bt_scan(&self, seconds: u32) -> DomainResult<i32> {
        let secs = seconds.to_string();
        self.runner
            .run_interactive("bluetoothctl", &["--timeout", &secs, "scan", "on"])
    }

    fn wifi_status(&self) -> DomainResult<WifiStatusSnapshot> {
        let radio = self
            .nmcli(&["-t", "-f", "WIFI", "general"])?
            .trim()
            .to_string();
        let active_raw = self.nmcli(&["-t", "-f", "NAME,TYPE", "connection", "show", "--active"])?;
        let active_connection = parse_active_wifi_connection(&active_raw);
        Ok(WifiStatusSnapshot {
            radio,
            active_connection,
        })
    }

    fn wifi_set_radio(&self, enabled: bool) -> DomainResult<()> {
        let state = if enabled { "on" } else { "off" };
        self.nmcli(&["radio", "wifi", state])?;
        Ok(())
    }

    fn wifi_list(&self) -> DomainResult<String> {
        self.nmcli(&["device", "wifi", "list"])
    }

    fn wifi_saved(&self) -> DomainResult<Vec<(String, String)>> {
        let raw = self.nmcli(&["-t", "-f", "NAME,TYPE,DEVICE", "connection", "show"])?;
        Ok(parse_saved_wifi_connections(&raw))
    }

    fn wifi_disconnect(&self, requested_iface: Option<&str>) -> DomainResult<String> {
        let raw = self.nmcli(&["-t", "--escape", "no", "-f", "DEVICE,TYPE", "device", "status"])?;
        let iface = select_wifi_disconnect_interface(&raw, requested_iface)?;
        self.nmcli(&["device", "disconnect", &iface])
    }

    fn wifi_connect(&self, target: &WifiConnectTarget) -> DomainResult<i32> {
        match target {
            WifiConnectTarget::Uuid { uuid, bssid } => {
                if let Some(mac) = bssid {
                    self.require_visible_ap(mac)?;
                    return self.runner.run_interactive(
                        "nmcli",
                        &["--ask", "connection", "up", "uuid", uuid, "ap", mac],
                    );
                }
                self.runner
                    .run_interactive("nmcli", &["--ask", "connection", "up", "uuid", uuid])
            }
            WifiConnectTarget::SsidOrBssid {
                target,
                password,
                bssid,
            } => {
                if let Some(mac) = bssid {
                    self.require_visible_ap(mac)?;
                } else if is_valid_mac(target) {
                    self.require_visible_ap(target)?;
                }

                if self.is_guest_user() {
                    let mut args = Vec::new();
                    if password.is_none() {
                        args.push("--ask");
                    }
                    args.extend(["device", "wifi", "connect", target.as_str()]);
                    if let Some(pw) = password {
                        args.extend(["password", pw.as_str()]);
                    }
                    if let Some(mac) = bssid {
                        args.extend(["bssid", mac.as_str()]);
                    }
                    args.extend(["private", "yes"]);
                    return self.runner.run_interactive("nmcli", &args);
                }

                if let Some(pw) = password {
                    let mut args = vec!["device", "wifi", "connect", target.as_str(), "password", pw.as_str()];
                    if let Some(mac) = bssid {
                        args.extend(["bssid", mac.as_str()]);
                    }
                    return self.runner.run_interactive("nmcli", &args);
                }

                if is_valid_mac(target) {
                    return self.runner.run_interactive(
                        "nmcli",
                        &["--ask", "device", "wifi", "connect", target.as_str()],
                    );
                }

                // Match saved profiles by exact SSID and optional BSSID binding.
                let profiles = self.nmcli(&["-t", "-f", "UUID,TYPE", "connection", "show"])?;
                let mut exact = Vec::new();
                let mut unbound = Vec::new();
                let mut all_matches = Vec::new();
                for line in profiles.lines() {
                    let Some((uuid, kind)) = line.split_once(':') else {
                        continue;
                    };
                    if kind != "wifi" && kind != "802-11-wireless" {
                        continue;
                    }
                    let Ok(ssid) = self.nmcli(&["-g", "802-11-wireless.ssid", "connection", "show", "uuid", uuid]) else {
                        continue;
                    };
                    if ssid.trim() != target {
                        continue;
                    }
                    if let Some(req_bssid) = bssid {
                        let prof_bssid = self
                            .nmcli(&["-g", "802-11-wireless.bssid", "connection", "show", "uuid", uuid])
                            .unwrap_or_default();
                        let pb = prof_bssid.trim();
                        if pb.is_empty() {
                            unbound.push(uuid.to_string());
                        } else if pb.eq_ignore_ascii_case(req_bssid) {
                            exact.push(uuid.to_string());
                        }
                    } else {
                        all_matches.push(uuid.to_string());
                    }
                }
                let chosen = if bssid.is_some() {
                    if !exact.is_empty() { exact } else { unbound }
                } else {
                    all_matches
                };
                if chosen.len() > 1 {
                    let list = chosen
                        .iter()
                        .map(|u| format!("PROFILE_UUID={u}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    return Err(DomainError::InvalidArgument(format!(
                        "multiple credential profiles match '{target}'; select wifi connect --uuid UUID [--bssid MAC]\n{list}"
                    )));
                }
                if chosen.len() == 1 {
                    if let Some(mac) = bssid {
                        return self.runner.run_interactive(
                            "nmcli",
                            &["--ask", "connection", "up", "uuid", &chosen[0], "ap", mac],
                        );
                    }
                    return self.runner.run_interactive(
                        "nmcli",
                        &["--ask", "connection", "up", "uuid", &chosen[0]],
                    );
                }
                if let Some(mac) = bssid {
                    self.runner.run_interactive(
                        "nmcli",
                        &["--ask", "device", "wifi", "connect", target.as_str(), "bssid", mac],
                    )
                } else {
                    self.runner.run_interactive(
                        "nmcli",
                        &["--ask", "device", "wifi", "connect", target.as_str()],
                    )
                }
            }
        }
    }

    fn wifi_portal(&self, action: PortalAction) -> DomainResult<String> {
        super::wifi_smart::run_wifi_portal_action(&self.runner, action)
    }

    fn wifi_forget(&self, profile: &str) -> DomainResult<String> {
        self.nmcli(&["connection", "delete", profile])
    }

    fn wifi_pass(&self, profile: Option<&str>) -> DomainResult<String> {
        let (display_name, ssid, psk, key_mgmt, hidden) = match profile {
            Some(name) => {
                let raw = self.nmcli(&[
                    "-s",
                    "-g",
                    "802-11-wireless-security.psk",
                    "connection",
                    "show",
                    name,
                ])?;
                let psk = raw.trim_end_matches(['\r', '\n']).to_string();
                if psk.is_empty() {
                    return Err(DomainError::NotFound(format!(
                        "profil Wi-Fi '{name}' tidak memiliki password PSK tersimpan (jaringan terbuka atau 802.1X)."
                    )));
                }
                let ssid = self
                    .nmcli(&["-g", "802-11-wireless.ssid", "connection", "show", name])
                    .ok()
                    .map(|s| s.trim_end_matches(['\r', '\n']).to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| name.to_string());
                let key_mgmt = self
                    .nmcli(&[
                        "-g",
                        "802-11-wireless-security.key-mgmt",
                        "connection",
                        "show",
                        name,
                    ])
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "wpa-psk".to_string());
                let hidden = self
                    .nmcli(&["-g", "802-11-wireless.hidden", "connection", "show", name])
                    .ok()
                    .map(|s| s.trim().eq_ignore_ascii_case("yes"))
                    .unwrap_or(false);
                (name.to_string(), ssid, Some(psk), key_mgmt, hidden)
            }
            None => {
                let active_raw = self.nmcli(&[
                    "-t",
                    "--escape",
                    "no",
                    "-f",
                    "UUID,TYPE,NAME",
                    "connection",
                    "show",
                    "--active",
                ])?;
                let Some((uuid, name)) =
                    select_active_wifi_profile(&active_raw, HOTSPOT_PROFILE)
                else {
                    return Err(DomainError::NotFound(
                        "tidak ada Wi-Fi yang sedang terhubung; gunakan wifi pass \"PROFILE\" untuk profil tersimpan."
                            .into(),
                    ));
                };
                let raw = self.nmcli(&[
                    "-s",
                    "-g",
                    "802-11-wireless-security.psk",
                    "connection",
                    "show",
                    "uuid",
                    &uuid,
                ])?;
                let psk_raw = raw.trim_end_matches(['\r', '\n']).to_string();
                let psk = if psk_raw.is_empty() { None } else { Some(psk_raw) };
                let ssid = self
                    .nmcli(&[
                        "-g",
                        "802-11-wireless.ssid",
                        "connection",
                        "show",
                        "uuid",
                        &uuid,
                    ])
                    .ok()
                    .map(|s| s.trim_end_matches(['\r', '\n']).to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| name.clone());
                let key_mgmt = self
                    .nmcli(&[
                        "-g",
                        "802-11-wireless-security.key-mgmt",
                        "connection",
                        "show",
                        "uuid",
                        &uuid,
                    ])
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        if psk.is_some() {
                            "wpa-psk".to_string()
                        } else {
                            "open".to_string()
                        }
                    });
                let hidden = self
                    .nmcli(&[
                        "-g",
                        "802-11-wireless.hidden",
                        "connection",
                        "show",
                        "uuid",
                        &uuid,
                    ])
                    .ok()
                    .map(|s| s.trim().eq_ignore_ascii_case("yes"))
                    .unwrap_or(false);
                (name, ssid, psk, key_mgmt, hidden)
            }
        };

        let payload = format_wifi_qr_payload(&ssid, psk.as_deref(), &key_mgmt, hidden);
        let qr = encode_qr_terminal(&payload)?;
        let pass_line = match psk {
            Some(ref p) => format!("PASSWORD={p}"),
            None => "PASSWORD=(tidak ada / jaringan terbuka)".to_string(),
        };
        Ok(format!("CONNECTION={display_name}\n{pass_line}\n\n{qr}"))
    }

    fn wifi_qr(&self, image_path: Option<&str>) -> DomainResult<String> {
        let cfg = match image_path {
            Some(path) => {
                let out = self.runner.run(
                    "zbarimg",
                    &["--raw", "--quiet", "-Sdisable", "-Sqrcode.enable", path],
                )?;
                if !out.success() {
                    return Err(DomainError::CommandFailed {
                        program: "zbarimg".into(),
                        code: out.status_code,
                        stderr: if out.stderr.trim().is_empty() {
                            format!("tidak ada kode QR terbaca di `{path}`")
                        } else {
                            out.stderr.trim().to_string()
                        },
                    });
                }
                let mut found = None;
                for line in out.stdout.lines() {
                    if let Ok(parsed) = parse_wifi_qr_payload(line) {
                        found = Some(parsed);
                        break;
                    }
                }
                found.ok_or_else(|| {
                    DomainError::InvalidArgument(format!(
                        "QR di `{path}` bukan kode Wi-Fi (harus format WIFI:...)."
                    ))
                })?
            }
            None => {
                let dev = find_rgb_camera_device()?;
                scan_wifi_qr_from_camera(&dev)?
            }
        };

        // Trigger a quick scan so newly visible/hidden SSIDs are known to NetworkManager.
        let _ = self.runner.run("nmcli", &["device", "wifi", "rescan"]);

        let mut args: Vec<&str> = vec!["device", "wifi", "connect", cfg.ssid.as_str()];
        if let Some(ref pw) = cfg.password {
            args.extend(["password", pw.as_str()]);
        }
        if cfg.hidden {
            args.extend(["hidden", "yes"]);
        }
        if self.is_guest_user() {
            args.extend(["private", "yes"]);
        }

        let res = self.nmcli(&args)?;
        let detail = res.trim();
        if detail.is_empty() {
            Ok(format!("WIFI_QR_SSID={}\nWIFI_QR_CONNECT=PASS\n", cfg.ssid))
        } else {
            Ok(format!(
                "WIFI_QR_SSID={}\n{}\nWIFI_QR_CONNECT=PASS\n",
                cfg.ssid, detail
            ))
        }
    }

    fn run_hotspot(&self, action: HotspotAction) -> DomainResult<String> {
        let active_raw = self.nmcli(&["-t", "-f", "NAME,DEVICE", "connection", "show", "--active"])?;
        let active_dev = active_raw.lines().find_map(|l| {
            let (name, dev) = l.split_once(':')?;
            if name == HOTSPOT_PROFILE {
                Some(dev.to_string())
            } else {
                None
            }
        });

        match action {
            HotspotAction::Help => Ok(String::new()),
            HotspotAction::Status => {
                if let Some(dev) = active_dev {
                    Ok(format!("HOTSPOT=ON (profile={HOTSPOT_PROFILE}, dev={dev})\n"))
                } else {
                    Ok(format!("HOTSPOT=OFF (profile={HOTSPOT_PROFILE})\n"))
                }
            }
            HotspotAction::Off => {
                if active_dev.is_some() {
                    self.nmcli(&["connection", "down", HOTSPOT_PROFILE])?;
                }
                Ok("HOTSPOT=OFF\n".into())
            }
            HotspotAction::Setup => {
                let mut ssid = String::new();
                print!("Nama Wi-Fi [Zenbook-Hotspot]: ");
                let _ = io::stdout().flush();
                io::stdin()
                    .read_line(&mut ssid)
                    .map_err(|e| DomainError::Io(e.to_string()))?;
                let ssid = if ssid.trim().is_empty() {
                    "Zenbook-Hotspot".to_string()
                } else {
                    ssid.trim().to_string()
                };
                let password = read_masked_password("Password hotspot (8-63 ASCII): ")?
                    .ok_or_else(|| DomainError::InvalidArgument("dibatalkan.".into()))?;
                validate_hotspot_credentials(&ssid, &password)?;
                // Apply credentials to NetworkManager first so local config is never saved on NM failure.
                self.nmcli(&[
                    "connection",
                    "modify",
                    HOTSPOT_PROFILE,
                    "802-11-wireless.ssid",
                    &ssid,
                    "802-11-wireless-security.psk",
                    &password,
                ])?;
                let conf = self.hotspot_conf_path()?;
                self.fs
                    .write_string(&conf, &format!("SSID={ssid}\nBAND=bg\n"))?;
                Ok(format!("HOTSPOT_SETUP=SAVED (ssid={ssid})\n"))
            }
            HotspotAction::On => {
                if active_dev.is_some() {
                    return Ok(format!("HOTSPOT=ON (already active: {HOTSPOT_PROFILE})\n"));
                }
                self.nmcli(&["connection", "up", HOTSPOT_PROFILE])?;
                Ok(format!("HOTSPOT=ON (profile={HOTSPOT_PROFILE})\n"))
            }
        }
    }

    fn run_wifi_smart(&self, args: &[String]) -> DomainResult<String> {
        super::wifi_smart::run_wifi_smart(&self.runner, args)
    }

    fn run_wifi_portal_worker(&self, args: &[String]) -> DomainResult<String> {
        super::wifi_smart::run_wifi_portal_worker(&self.runner, args)
    }

    fn run_auto_portal(&self, args: &[String]) -> DomainResult<i32> {
        super::wifi_smart::run_auto_portal(&self.runner, args)
    }

    fn run_taskfirst(&self, args: &[String]) -> DomainResult<String> {
        super::taskfirst::run_taskfirst(&self.runner, args)
    }
}
