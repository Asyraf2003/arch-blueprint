use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use blueprint_domain::network::{
    is_valid_mac, parse_active_wifi_connection, parse_saved_wifi_connections,
    select_active_wifi_profile, select_wifi_disconnect_interface, validate_hotspot_credentials,
    HotspotAction, PortalAction, WifiConnectTarget, VPN_PROFILE,
};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, FileSystem, NetworkPort, WifiStatusSnapshot};

use super::posix::read_masked_password;

const HOTSPOT_PROFILE: &str = "arch-blueprint-hotspot";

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
        match profile {
            Some(name) => {
                let raw = self.nmcli(&[
                    "-s",
                    "-g",
                    "802-11-wireless-security.psk",
                    "connection",
                    "show",
                    name,
                ])?;
                let psk = raw.trim_end_matches(['\r', '\n']);
                if psk.is_empty() {
                    return Err(DomainError::NotFound(format!(
                        "profil Wi-Fi '{name}' tidak memiliki password PSK tersimpan (jaringan terbuka atau 802.1X)."
                    )));
                }
                Ok(format!("{psk}\n"))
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
                let psk = raw.trim_end_matches(['\r', '\n']);
                if psk.is_empty() {
                    return Ok(format!(
                        "CONNECTION={name}\nPASSWORD=(tidak ada / jaringan terbuka)\n"
                    ));
                }
                Ok(format!("CONNECTION={name}\nPASSWORD={psk}\n"))
            }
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
