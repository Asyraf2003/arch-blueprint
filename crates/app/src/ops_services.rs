use std::sync::Arc;

use blueprint_domain::dev::{
    infer_sai_commit_message, parse_maria_args, parse_sai_args, MariaAction, SaiAction, MARIA_HELP,
    MARIA_USAGE, SAI_HELP,
};
use blueprint_domain::maintenance::{parse_maintenance_args, MaintenanceRoute};
use blueprint_domain::sync::{parse_ds_args, DsAction, DS_HELP};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{
    CommandInvocation, CommandOutput, DevPort, DomainAdapter, GuestPort, MaintenancePort,
    PhonePort, SyncPort,
};

pub struct NativeDevAdapter {
    dev: Arc<dyn DevPort>,
}

impl NativeDevAdapter {
    pub fn new(dev: Arc<dyn DevPort>) -> Self {
        Self { dev }
    }

    fn format_unit(&self, unit: &str) -> DomainResult<String> {
        let state = self.dev.unit_active_state(unit)?;
        Ok(format!("{unit:<18} {state}\n"))
    }

    fn run_maria(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_maria_args(args) {
            MariaAction::Help => Ok(CommandOutput::ok(MARIA_HELP)),
            MariaAction::Usage => Ok(CommandOutput::ok(MARIA_USAGE)),
            MariaAction::Start => {
                self.dev.systemctl_sudo("start", &["mariadb"])?;
                self.dev.systemctl_sudo("start", &["php-fpm"])?;
                self.dev.systemctl_sudo("start", &["nginx"])?;
                Ok(CommandOutput::ok("STACK_START=PASS\n"))
            }
            MariaAction::Stop => {
                self.dev.systemctl_sudo("stop", &["nginx"])?;
                self.dev.systemctl_sudo("stop", &["php-fpm"])?;
                self.dev.systemctl_sudo("stop", &["mariadb"])?;
                Ok(CommandOutput::ok("STACK_STOP=PASS\n"))
            }
            MariaAction::Restart => {
                self.dev
                    .systemctl_sudo("restart", &["mariadb", "php-fpm", "nginx"])?;
                Ok(CommandOutput::ok("STACK_RESTART=PASS\n"))
            }
            MariaAction::StackStatus => {
                let mut out = String::new();
                for u in ["mariadb", "php-fpm", "nginx"] {
                    out.push_str(&self.format_unit(u)?);
                }
                Ok(CommandOutput::ok(out))
            }
            MariaAction::MariaStatus => Ok(CommandOutput::ok(self.format_unit("mariadb")?)),
            MariaAction::PhpStatus => Ok(CommandOutput::ok(self.format_unit("php-fpm")?)),
            MariaAction::NginxStatus => Ok(CommandOutput::ok(self.format_unit("nginx")?)),
        }
    }

    fn run_sai(&self, args: &[String]) -> DomainResult<CommandOutput> {
        let action = parse_sai_args(args)?;
        if matches!(action, SaiAction::Help) {
            return Ok(CommandOutput::ok(SAI_HELP));
        }
        if !self.dev.git_is_repo() {
            return Err(DomainError::Unsupported(
                "Error: folder ini bukan Git repository.".into(),
            ));
        }
        match action {
            SaiAction::Help => unreachable!(),
            SaiAction::Pull(extra) => Ok(CommandOutput::from_code(self.dev.git_pull(&extra)?)),
            SaiAction::Push { message } => {
                self.dev.git_add_all()?;
                let staged = self.dev.git_staged_files()?;
                if !staged.is_empty() {
                    let msg = match message {
                        Some(explicit) => explicit,
                        None => {
                            let refs: Vec<&str> = staged.iter().map(String::as_str).collect();
                            infer_sai_commit_message(&refs)
                        }
                    };
                    self.dev.git_commit(&msg)?;
                }
                Ok(CommandOutput::from_code(self.dev.git_push()?))
            }
        }
    }
}

impl DomainAdapter for NativeDevAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Dev
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        let db = self
            .dev
            .unit_active_state("mariadb")
            .unwrap_or_else(|_| "unknown".into());
        let php = self
            .dev
            .unit_active_state("php-fpm")
            .unwrap_or_else(|_| "unknown".into());
        let web = self
            .dev
            .unit_active_state("nginx")
            .unwrap_or_else(|_| "unknown".into());
        Ok(DomainStatus {
            domain: DomainId::Dev,
            mode: AdapterMode::Native,
            healthy: true,
            summary: format!("native Rust (mariadb={db}, php-fpm={php}, nginx={web})"),
        })
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        match invocation.command.as_str() {
            "maria" => self.run_maria(&invocation.args),
            "sai" => self.run_sai(&invocation.args),
            "dev-db" => Ok(CommandOutput::ok(self.dev.run_dev_db(&invocation.args)?)),
            other => Err(DomainError::NotFound(format!(
                "dev: unknown command `{other}`"
            ))),
        }
    }
}

pub struct NativeSyncAdapter {
    sync: Arc<dyn SyncPort>,
}

impl NativeSyncAdapter {
    pub fn new(sync: Arc<dyn SyncPort>) -> Self {
        Self { sync }
    }
}

impl DomainAdapter for NativeSyncAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Sync
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        match self.sync.drive_sync_status() {
            Ok(snap) => {
                let timer = if snap.timer_state.is_empty() {
                    "unavailable"
                } else {
                    snap.timer_state.as_str()
                };
                let job = if snap.job_state.is_empty() {
                    "unavailable"
                } else {
                    snap.job_state.as_str()
                };
                Ok(DomainStatus {
                    domain: DomainId::Sync,
                    mode: AdapterMode::Native,
                    healthy: timer != "failed" && job != "failed",
                    summary: format!("native Rust (drive-sync timer={timer}, job={job})"),
                })
            }
            Err(err) => Ok(DomainStatus {
                domain: DomainId::Sync,
                mode: AdapterMode::Native,
                healthy: false,
                summary: format!("native Rust (systemd user unavailable: {err})"),
            }),
        }
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        if invocation.command == "mypc-watch" {
            return Ok(CommandOutput::from_code(self.sync.run_mypc_watch()?));
        }
        if invocation.command == "mypc-sync" {
            return Ok(CommandOutput::ok(self.sync.run_mypc_sync(&invocation.args)?));
        }
        if invocation.command == "vaultwarden-backup" {
            return Ok(CommandOutput::ok(
                self.sync.run_vaultwarden_backup(&invocation.args)?,
            ));
        }
        if invocation.command == "domain4" {
            return Ok(CommandOutput::ok(self.sync.run_domain4(&invocation.args)?));
        }
        match parse_ds_args(&invocation.args)? {
            DsAction::Help => Ok(CommandOutput::ok(DS_HELP)),
            DsAction::On => {
                self.sync.drive_sync_on()?;
                Ok(CommandOutput::ok("Drive Sync: ON\n"))
            }
            DsAction::Off => {
                self.sync.drive_sync_off()?;
                Ok(CommandOutput::ok("Drive Sync: OFF\n"))
            }
            DsAction::Now => {
                self.sync.drive_sync_now()?;
                Ok(CommandOutput::ok("Drive Sync: triggered\n"))
            }
            DsAction::Status => {
                let snap = self.sync.drive_sync_status()?;
                Ok(CommandOutput::ok(format!(
                    "=== DRIVE SYNC TIMER ===\n{}\n\n{}\n=== CURRENT SYNC JOB ===\n{}\n",
                    snap.timer_state, snap.timer_details, snap.job_state
                )))
            }
        }
    }
}

pub struct NativeMaintenanceAdapter {
    maint: Arc<dyn MaintenancePort>,
}

impl NativeMaintenanceAdapter {
    pub fn new(maint: Arc<dyn MaintenancePort>) -> Self {
        Self { maint }
    }
}

impl DomainAdapter for NativeMaintenanceAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Maintenance
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        let snap = self.maint.snapshot()?;
        Ok(DomainStatus {
            domain: DomainId::Maintenance,
            mode: AdapterMode::Native,
            healthy: snap.failed_system_units == 0,
            summary: format!(
                "native Rust (pkgs={}, failed_units={}, branch={})",
                snap.installed_packages, snap.failed_system_units, snap.git_branch
            ),
        })
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        match parse_maintenance_args(&invocation.command, &invocation.args)? {
            MaintenanceRoute::Help(txt) => Ok(CommandOutput::ok(txt)),
            MaintenanceRoute::UpdatePc(args) => {
                Ok(CommandOutput::ok(self.maint.run_update_pc(&args)?))
            }
            MaintenanceRoute::InfoPc(args) => {
                Ok(CommandOutput::ok(self.maint.run_info_pc(&args)?))
            }
            MaintenanceRoute::CleanPc(args) => {
                Ok(CommandOutput::ok(self.maint.run_clean_pc(&args)?))
            }
            MaintenanceRoute::RamAudit(args) => {
                Ok(CommandOutput::ok(self.maint.run_ram_audit(&args)?))
            }
            MaintenanceRoute::HardwareSnapshot(args) => Ok(CommandOutput::ok(
                self.maint.run_hardware_snapshot(&args)?,
            )),
            MaintenanceRoute::Recovery(args) => {
                Ok(CommandOutput::ok(self.maint.run_recovery(&args)?))
            }
            MaintenanceRoute::Hostname(args) => {
                Ok(CommandOutput::ok(self.maint.run_hostname(&args)?))
            }
        }
    }
}

pub struct NativePhoneAdapter {
    phone: Arc<dyn PhonePort>,
}

impl NativePhoneAdapter {
    pub fn new(phone: Arc<dyn PhonePort>) -> Self {
        Self { phone }
    }
}

impl DomainAdapter for NativePhoneAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Phone
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        let snap = self.phone.phone_status()?;
        Ok(DomainStatus {
            domain: DomainId::Phone,
            mode: AdapterMode::Native,
            healthy: snap.adb_available && snap.kdeconnect_available && snap.scrcpy_available,
            summary: format!(
                "native Rust (adb={}, kdeconnect={}, scrcpy={})",
                if snap.adb_available { "ok" } else { "missing" },
                if snap.kdeconnect_available { "ok" } else { "missing" },
                if snap.scrcpy_available { "ok" } else { "missing" }
            ),
        })
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        let out = match invocation.command.as_str() {
            "hp" => self.phone.run_hp(&invocation.args)?,
            "hp-kde" => self.phone.run_hp_kde(&invocation.args)?,
            "hp-wireless" => self.phone.run_hp_wireless(&invocation.args)?,
            "cast" => self.phone.run_cast(&invocation.args)?,
            "kirim" => self.phone.run_kirim(&invocation.args)?,
            "terima" => self.phone.run_terima(&invocation.args)?,
            other => {
                return Err(DomainError::NotFound(format!(
                    "phone: unknown command `{other}`"
                )))
            }
        };
        Ok(CommandOutput::ok(out))
    }
}

pub struct NativeGuestAdapter {
    guest: Arc<dyn GuestPort>,
}

impl NativeGuestAdapter {
    pub fn new(guest: Arc<dyn GuestPort>) -> Self {
        Self { guest }
    }
}

impl DomainAdapter for NativeGuestAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Guest
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        let snap = self.guest.guest_status()?;
        Ok(DomainStatus {
            domain: DomainId::Guest,
            mode: AdapterMode::Native,
            healthy: snap.policy_present,
            summary: format!(
                "native Rust (account={}, helper={}, pam={}, policy={})",
                if snap.account_present { "present" } else { "absent" },
                if snap.session_helper_installed { "installed" } else { "absent" },
                if snap.pam_gate_present { "ok" } else { "absent" },
                if snap.policy_present { "ready" } else { "missing" }
            ),
        })
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        if invocation.command == "guest-session" {
            return Ok(CommandOutput::ok(
                self.guest.run_guest_session(&invocation.args)?,
            ));
        }
        match invocation.args.first().map(String::as_str) {
            Some("-h" | "--help" | "help") => Ok(CommandOutput::ok(
                "guest [status|verify]\nVerifikasi akun guest ephemeral, helper PAM, dan kebijakan fitur.\n",
            )),
            None | Some("status" | "verify") => Ok(CommandOutput::ok(self.guest.verify_guest()?)),
            Some(other) => Err(DomainError::InvalidArgument(format!(
                "guest: unknown subcommand `{other}` (expected status|verify)"
            ))),
        }
    }
}
