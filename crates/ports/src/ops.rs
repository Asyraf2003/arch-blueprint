use blueprint_domain::DomainResult;

pub trait DevPort: Send + Sync {
    fn unit_active_state(&self, unit: &str) -> DomainResult<String>;
    fn systemctl_sudo(&self, action: &str, units: &[&str]) -> DomainResult<()>;
    fn git_is_repo(&self) -> bool;
    fn git_pull(&self, args: &[String]) -> DomainResult<i32>;
    fn git_add_all(&self) -> DomainResult<()>;
    fn git_staged_files(&self) -> DomainResult<Vec<String>>;
    fn git_commit(&self, message: &str) -> DomainResult<()>;
    fn git_push(&self) -> DomainResult<i32>;
    fn run_dev_db(&self, args: &[String]) -> DomainResult<String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveSyncSnapshot {
    pub timer_state: String,
    pub timer_details: String,
    pub job_state: String,
}

pub trait SyncPort: Send + Sync {
    fn drive_sync_status(&self) -> DomainResult<DriveSyncSnapshot>;
    fn drive_sync_on(&self) -> DomainResult<()>;
    fn drive_sync_off(&self) -> DomainResult<()>;
    fn drive_sync_now(&self) -> DomainResult<()>;
    fn run_mypc_watch(&self) -> DomainResult<i32>;
    fn run_mypc_sync(&self, args: &[String]) -> DomainResult<String>;
    fn run_vaultwarden_backup(&self, args: &[String]) -> DomainResult<String>;
    fn run_domain4(&self, args: &[String]) -> DomainResult<String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaintenanceSnapshot {
    pub installed_packages: usize,
    pub failed_system_units: usize,
    pub git_branch: String,
}

pub trait MaintenancePort: Send + Sync {
    fn snapshot(&self) -> DomainResult<MaintenanceSnapshot>;
    fn run_info_pc(&self, args: &[String]) -> DomainResult<String>;
    fn run_clean_pc(&self, args: &[String]) -> DomainResult<String>;
    fn run_update_pc(&self, args: &[String]) -> DomainResult<String>;
    fn run_ram_audit(&self, args: &[String]) -> DomainResult<String>;
    fn run_hardware_snapshot(&self, args: &[String]) -> DomainResult<String>;
    fn run_recovery(&self, args: &[String]) -> DomainResult<String>;
    fn run_hostname(&self, args: &[String]) -> DomainResult<String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneSnapshot {
    pub adb_available: bool,
    pub kdeconnect_available: bool,
    pub scrcpy_available: bool,
}

pub trait PhonePort: Send + Sync {
    fn phone_status(&self) -> DomainResult<PhoneSnapshot>;
    fn run_hp(&self, args: &[String]) -> DomainResult<String>;
    fn run_hp_kde(&self, args: &[String]) -> DomainResult<String>;
    fn run_hp_wireless(&self, args: &[String]) -> DomainResult<String>;
    fn run_cast(&self, args: &[String]) -> DomainResult<String>;
    fn run_kirim(&self, args: &[String]) -> DomainResult<String>;
    fn run_terima(&self, args: &[String]) -> DomainResult<String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestSnapshot {
    pub account_present: bool,
    pub session_helper_installed: bool,
    pub pam_gate_present: bool,
    pub policy_present: bool,
}

pub trait GuestPort: Send + Sync {
    fn guest_status(&self) -> DomainResult<GuestSnapshot>;
    fn verify_guest(&self) -> DomainResult<String>;
    fn run_guest_session(&self, args: &[String]) -> DomainResult<String>;
}
