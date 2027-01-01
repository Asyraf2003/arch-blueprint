use blueprint_domain::network::{HotspotAction, PortalAction, WifiConnectTarget};
use blueprint_domain::DomainResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiStatusSnapshot {
    pub radio: String,
    pub active_connection: String,
}

pub trait NetworkPort: Send + Sync {
    fn is_guest_user(&self) -> bool;

    // VPN (WireGuard via NetworkManager)
    fn vpn_is_active(&self) -> DomainResult<bool>;
    fn vpn_set_active(&self, active: bool) -> DomainResult<bool>;

    // Bluetooth
    fn bt_status(&self) -> DomainResult<String>;
    fn bt_power_on(&self) -> DomainResult<()>;
    fn bt_power_off(&self) -> DomainResult<()>;
    fn bt_command(&self, args: &[&str]) -> DomainResult<String>;
    fn bt_scan(&self, seconds: u32) -> DomainResult<i32>;

    // Wi-Fi (100% pure Rust)
    fn wifi_status(&self) -> DomainResult<WifiStatusSnapshot>;
    fn wifi_set_radio(&self, enabled: bool) -> DomainResult<()>;
    fn wifi_list(&self) -> DomainResult<String>;
    fn wifi_saved(&self) -> DomainResult<Vec<(String, String)>>;
    fn wifi_disconnect(&self, requested_iface: Option<&str>) -> DomainResult<String>;
    fn wifi_connect(&self, target: &WifiConnectTarget) -> DomainResult<i32>;
    fn wifi_portal(&self, action: PortalAction) -> DomainResult<String>;
    fn wifi_forget(&self, profile: &str) -> DomainResult<String>;
    fn wifi_pass(&self, profile: Option<&str>) -> DomainResult<String>;
    fn wifi_qr(&self, image_path: Option<&str>) -> DomainResult<String>;

    // Hotspot (100% pure Rust)
    fn run_hotspot(&self, action: HotspotAction) -> DomainResult<String>;

    // Wi-Fi Smart, Portal Worker, Auto-Portal, Taskfirst QoS (100% pure Rust)
    fn run_wifi_smart(&self, args: &[String]) -> DomainResult<String>;
    fn run_wifi_portal_worker(&self, args: &[String]) -> DomainResult<String>;
    fn run_auto_portal(&self, args: &[String]) -> DomainResult<i32>;
    fn run_taskfirst(&self, args: &[String]) -> DomainResult<String>;
}
