use std::sync::Arc;

use blueprint_domain::network::{
    parse_bt_args, parse_hotspot_args, parse_vpn_args, parse_wifi_args, BtAction, HotspotAction,
    VpnAction, WifiAction, BT_HELP, HOTSPOT_HELP, VPN_HELP, WIFI_HELP,
};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{CommandInvocation, CommandOutput, DomainAdapter, NetworkPort};

pub struct NativeNetworkAdapter {
    net: Arc<dyn NetworkPort>,
}

impl NativeNetworkAdapter {
    pub fn new(net: Arc<dyn NetworkPort>) -> Self {
        Self { net }
    }

    fn run_vpn(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_vpn_args(args)? {
            VpnAction::Help => Ok(CommandOutput::ok(VPN_HELP)),
            VpnAction::Status => {
                let on = self.net.vpn_is_active()?;
                Ok(CommandOutput::ok(if on { "VPN=ON\n" } else { "VPN=OFF\n" }))
            }
            VpnAction::On => {
                let on = self.net.vpn_set_active(true)?;
                Ok(CommandOutput::ok(if on { "VPN=ON\n" } else { "VPN=OFF\n" }))
            }
            VpnAction::Off => {
                let on = self.net.vpn_set_active(false)?;
                Ok(CommandOutput::ok(if on { "VPN=ON\n" } else { "VPN=OFF\n" }))
            }
            VpnAction::Toggle => {
                let current = self.net.vpn_is_active()?;
                let on = self.net.vpn_set_active(!current)?;
                Ok(CommandOutput::ok(if on { "VPN=ON\n" } else { "VPN=OFF\n" }))
            }
        }
    }

    fn run_bt(&self, args: &[String]) -> DomainResult<CommandOutput> {
        let is_guest = self.net.is_guest_user();
        match parse_bt_args(args, is_guest)? {
            BtAction::Help => Ok(CommandOutput::ok(BT_HELP)),
            BtAction::Status => Ok(CommandOutput::ok(self.net.bt_status()?)),
            BtAction::On => {
                self.net.bt_power_on()?;
                Ok(CommandOutput::ok("BLUETOOTH=ON\n"))
            }
            BtAction::Off => {
                self.net.bt_power_off()?;
                Ok(CommandOutput::ok("BLUETOOTH=OFF\n"))
            }
            BtAction::List => Ok(CommandOutput::ok(self.net.bt_command(&["devices"])?)),
            BtAction::Paired => Ok(CommandOutput::ok(
                self.net.bt_command(&["devices", "Paired"])?,
            )),
            BtAction::Scan(secs) => Ok(CommandOutput::from_code(self.net.bt_scan(secs)?)),
            BtAction::Connect(mac) => Ok(CommandOutput::ok(
                self.net.bt_command(&["connect", &mac])?,
            )),
            BtAction::Disconnect(mac) => Ok(CommandOutput::ok(
                self.net.bt_command(&["disconnect", &mac])?,
            )),
            BtAction::Pair(mac) => Ok(CommandOutput::ok(self.net.bt_command(&["pair", &mac])?)),
            BtAction::Trust(mac) => Ok(CommandOutput::ok(self.net.bt_command(&["trust", &mac])?)),
            BtAction::Untrust(mac) => Ok(CommandOutput::ok(
                self.net.bt_command(&["untrust", &mac])?,
            )),
            BtAction::Remove(mac) => Ok(CommandOutput::ok(
                self.net.bt_command(&["remove", &mac])?,
            )),
            BtAction::Info(mac) => Ok(CommandOutput::ok(self.net.bt_command(&["info", &mac])?)),
        }
    }

    fn run_wifi(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_wifi_args(args)? {
            WifiAction::Help => Ok(CommandOutput::ok(WIFI_HELP)),
            WifiAction::Status => {
                let st = self.net.wifi_status()?;
                Ok(CommandOutput::ok(format!(
                    "WIFI={}\nCONNECTION={}\n",
                    st.radio, st.active_connection
                )))
            }
            WifiAction::On => {
                self.net.wifi_set_radio(true)?;
                Ok(CommandOutput::ok("WIFI=ON\n"))
            }
            WifiAction::Off => {
                self.net.wifi_set_radio(false)?;
                Ok(CommandOutput::ok("WIFI=OFF\n"))
            }
            WifiAction::List => Ok(CommandOutput::ok(self.net.wifi_list()?)),
            WifiAction::Saved => {
                let rows = self.net.wifi_saved()?;
                let mut out = String::new();
                for (name, dev) in rows {
                    out.push_str(&format!("{name:<20} {:<8} {dev}\n", "wifi"));
                }
                Ok(CommandOutput::ok(out))
            }
            WifiAction::Disconnect(iface) => Ok(CommandOutput::ok(
                self.net.wifi_disconnect(iface.as_deref())?,
            )),
            WifiAction::Connect(target) => {
                Ok(CommandOutput::from_code(self.net.wifi_connect(&target)?))
            }
            WifiAction::Portal(act) => Ok(CommandOutput::ok(self.net.wifi_portal(act)?)),
            WifiAction::Forget(profile) => Ok(CommandOutput::ok(self.net.wifi_forget(&profile)?)),
            WifiAction::Pass(profile) => Ok(CommandOutput::ok(self.net.wifi_pass(profile.as_deref())?)),
            WifiAction::Qr(image) => Ok(CommandOutput::ok(self.net.wifi_qr(image.as_deref())?)),
        }
    }

    fn run_hotspot(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_hotspot_args(args)? {
            HotspotAction::Help => Ok(CommandOutput::ok(HOTSPOT_HELP)),
            act => Ok(CommandOutput::ok(self.net.run_hotspot(act)?)),
        }
    }
}

impl DomainAdapter for NativeNetworkAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Network
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        match self.net.wifi_status() {
            Ok(wifi) => {
                let vpn_txt = match self.net.vpn_is_active() {
                    Ok(true) => "VPN=ON",
                    Ok(false) => "VPN=OFF",
                    Err(_) => "VPN=n/a",
                };
                Ok(DomainStatus {
                    domain: DomainId::Network,
                    mode: AdapterMode::Native,
                    healthy: true,
                    summary: format!(
                        "native Rust (Wi-Fi {} / {}, {})",
                        wifi.radio, wifi.active_connection, vpn_txt
                    ),
                })
            }
            Err(err) => Ok(DomainStatus {
                domain: DomainId::Network,
                mode: AdapterMode::Native,
                healthy: false,
                summary: format!("native Rust (NetworkManager unavailable: {err})"),
            }),
        }
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        match invocation.command.as_str() {
            "vpn" => self.run_vpn(&invocation.args),
            "bt" => self.run_bt(&invocation.args),
            "wifi" => self.run_wifi(&invocation.args),
            "hotspot" => self.run_hotspot(&invocation.args),
            "wifi-smart" => Ok(CommandOutput::ok(
                self.net.run_wifi_smart(&invocation.args)?,
            )),
            "wifi-portal" => Ok(CommandOutput::ok(
                self.net.run_wifi_portal_worker(&invocation.args)?,
            )),
            "auto-portal" => Ok(CommandOutput::from_code(
                self.net.run_auto_portal(&invocation.args)?,
            )),
            "taskfirst" => Ok(CommandOutput::ok(
                self.net.run_taskfirst(&invocation.args)?,
            )),
            other => Err(DomainError::NotFound(format!(
                "network: unknown command `{other}`"
            ))),
        }
    }
}
