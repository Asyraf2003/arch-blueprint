use std::sync::Arc;

use blueprint_domain::power::{
    is_critical_battery_locked, parse_bat_args, parse_epp_args, parse_vram_args, AutoBatAction,
    AutoBatState, BatAction, EppAction, EppLevel, IdlePolicy, StandbyAction, ThermalProfile,
    VramAction, BAT_HELP, EPP_HELP, VRAM_HELP,
};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{CommandInvocation, CommandOutput, DomainAdapter, PowerPort};

pub struct NativePowerAdapter {
    hw: Arc<dyn PowerPort>,
}

impl NativePowerAdapter {
    pub fn new(hw: Arc<dyn PowerPort>) -> Self {
        Self { hw }
    }

    fn ensure_not_critical_locked(
        &self,
        profile: Option<ThermalProfile>,
        epp: Option<EppLevel>,
    ) -> DomainResult<()> {
        let Ok(st) = self.hw.battery_status() else {
            return Ok(());
        };
        let on_ac = !st.state.eq_ignore_ascii_case("Discharging");
        if !is_critical_battery_locked(on_ac, st.capacity_percent) {
            return Ok(());
        }
        let allowed_profile = profile.map(|p| p == ThermalProfile::Quiet).unwrap_or(true);
        let allowed_epp = epp.map(|e| e == EppLevel::Power).unwrap_or(true);
        if allowed_profile && allowed_epp {
            return Ok(());
        }
        Err(DomainError::Unsupported(format!(
            "baterai {}% (<=5%, tidak dicas): terkunci di bat 1 (quiet) demi keamanan daya; colok charger untuk ganti mode.",
            st.capacity_percent
        )))
    }

    fn run_bat(&self, args: &[String]) -> DomainResult<CommandOutput> {
        let actions = parse_bat_args(args)?;
        let mut out = String::new();
        for action in actions {
            match action {
                BatAction::Help => return Ok(CommandOutput::ok(BAT_HELP)),
                BatAction::IdleDaemon => {
                    self.hw.run_idle_daemon()?;
                    return Ok(CommandOutput::ok(""));
                }
                BatAction::Standby(act) => {
                    let enabled = match act {
                        StandbyAction::Status => self.hw.standby_status()?,
                        StandbyAction::On => self.hw.set_standby(true)?,
                        StandbyAction::Off => self.hw.set_standby(false)?,
                        StandbyAction::Toggle => {
                            let cur = self.hw.standby_status()?;
                            self.hw.set_standby(!cur)?
                        }
                    };
                    if enabled {
                        out.push_str(
                            "ALWAYS_STANDBY=ON (cegah tidur & lid-sleep; layar OLED tetap mati otomatis)\n",
                        );
                    } else {
                        out.push_str("ALWAYS_STANDBY=OFF (tidur otomatis normal)\n");
                    }
                }
                BatAction::Auto(act) => {
                    let state = match act {
                        AutoBatAction::Status => self.hw.auto_bat_state()?,
                        AutoBatAction::On => self.hw.set_auto_bat(true)?,
                        AutoBatAction::Off => self.hw.set_auto_bat(false)?,
                    };
                    match state {
                        AutoBatState::On => out.push_str(
                            "AUTO_BAT=ON (baterai <=10% -> quiet, <=5% kunci quiet, charger bebas/kembali balanced, cas 100% 5 mnt -> batas 80%; GTA V/AI lokal/OBS & beban tinggi AC -> performance; normal -> balanced)\n",
                        ),
                        AutoBatState::Off => out.push_str(
                            "AUTO_BAT=OFF (mode manual permanen; aktifkan lagi dengan 'bat auto on')\n",
                        ),
                        AutoBatState::PausedManual => out.push_str(
                            "AUTO_BAT=PAUSED (override manual sesi ini; aktifkan lagi dengan 'bat auto on')\n",
                        ),
                    }
                }
                BatAction::Status => {
                    let st = self.hw.battery_status()?;
                    let standby = self.hw.standby_status().unwrap_or(false);
                    let auto_state = self.hw.auto_bat_state().unwrap_or(AutoBatState::On);
                    let on_ac = !st.state.eq_ignore_ascii_case("Discharging");
                    out.push_str(&format!("BATTERY={}%\n", st.capacity_percent));
                    out.push_str(&format!("STATE={}\n", st.state));
                    out.push_str(&format!("CHARGE_LIMIT={}%\n", st.charge_limit_percent));
                    if let Some(prof) = st.thermal_profile {
                        out.push_str(&format!("PROFILE={prof}\n"));
                    }
                    out.push_str(&format!("AUTO_BAT={}\n", auto_state.as_label()));
                    if is_critical_battery_locked(on_ac, st.capacity_percent) {
                        out.push_str("BATTERY_LOCK=ACTIVE (<=5%, quiet only)\n");
                    }
                    out.push_str(&format!("DISPLAY_OFF={}min\n", st.idle.off_minutes));
                    out.push_str(&format!("SUSPEND_IDLE={}min\n", st.idle.suspend_minutes));
                    out.push_str(&format!(
                        "ALWAYS_STANDBY={}\n",
                        if standby { "ON" } else { "OFF" }
                    ));
                }
                BatAction::SetChargeLimit(limit) => {
                    let actual = self.hw.set_charge_limit(limit)?;
                    out.push_str(&format!("CHARGE_LIMIT={actual}%\n"));
                }
                BatAction::SetProfile(profile) => {
                    self.ensure_not_critical_locked(Some(profile), None)?;
                    let actual = self.hw.set_thermal_profile(profile)?;
                    let _ = self.hw.pause_auto_bat_manual();
                    out.push_str(&format!("PROFILE={actual}\n"));
                }
                BatAction::SetPowerMode(profile, epp) => {
                    self.ensure_not_critical_locked(Some(profile), Some(epp))?;
                    let prev_prof = self
                        .hw
                        .battery_status()
                        .ok()
                        .and_then(|s| s.thermal_profile)
                        .and_then(|s| ThermalProfile::from_sysfs(&s));
                    let actual_prof = self.hw.set_thermal_profile(profile)?;
                    match self.hw.set_epp(epp) {
                        Ok(epp_snap) => {
                            let _ = self.hw.pause_auto_bat_manual();
                            out.push_str(&format!("PROFILE={actual_prof}\n"));
                            out.push_str(&format!(
                                "EPP={} ({}, policy={})\n",
                                epp.index(),
                                epp.as_sysfs(),
                                epp_snap.policies.len()
                            ));
                            out.push_str(&format!(
                                "POWER_MODE={} (thermal + CPU EPP)\n",
                                epp.index()
                            ));
                        }
                        Err(err) => {
                            if let Some(prev) = prev_prof {
                                match self.hw.set_thermal_profile(prev) {
                                    Ok(restored) if restored == prev => {
                                        return Err(DomainError::Unsupported(format!(
                                            "{err} (thermal rollback verified -> {restored})"
                                        )));
                                    }
                                    Ok(other) => {
                                        return Err(DomainError::Unsupported(format!(
                                            "{err} (thermal rollback mismatch: got {other}, expected {prev})"
                                        )));
                                    }
                                    Err(rb_err) => {
                                        return Err(DomainError::Unsupported(format!(
                                            "{err} (thermal rollback failed: {rb_err})"
                                        )));
                                    }
                                }
                            }
                            return Err(err);
                        }
                    }
                }
                BatAction::SetIdle {
                    off_minutes,
                    suspend_minutes,
                } => {
                    let current = self.hw.load_idle_policy()?;
                    let raw_off = off_minutes.unwrap_or(current.off_minutes);
                    let raw_suspend = suspend_minutes.unwrap_or(current.suspend_minutes);
                    let (normalized, swapped) = IdlePolicy::normalize(raw_off, raw_suspend)?;
                    if swapped {
                        out.push_str(&format!(
                            "IDLE_ORDER_NORMALIZED=off:{} suspend:{}\n",
                            normalized.off_minutes, normalized.suspend_minutes
                        ));
                    }
                    self.hw.save_idle_policy(normalized)?;
                    self.hw.apply_display_idle(normalized.off_minutes)?;
                    out.push_str(&format!(
                        "DISPLAY_OFF={}min\nSUSPEND_IDLE={}min\n",
                        normalized.off_minutes, normalized.suspend_minutes
                    ));
                }
            }
        }
        Ok(CommandOutput::ok(out))
    }

    fn run_epp(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_epp_args(args)? {
            EppAction::Help => Ok(CommandOutput::ok(EPP_HELP)),
            EppAction::Status => {
                let snap = self.hw.epp_status()?;
                let mut out = format!(
                    "EPP={} (policy={})\n",
                    snap.summary_value,
                    snap.policies.len()
                );
                if snap.summary_value == "MIXED" {
                    for (name, val) in &snap.policies {
                        out.push_str(&format!("  {name}={val}\n"));
                    }
                }
                out.push_str(EPP_HELP);
                Ok(CommandOutput::ok(out))
            }
            EppAction::Set(level) => {
                self.ensure_not_critical_locked(None, Some(level))?;
                let snap = self.hw.set_epp(level)?;
                Ok(CommandOutput::ok(format!(
                    "EPP={} ({}, policy={})\n",
                    level.index(),
                    level.as_sysfs(),
                    snap.policies.len()
                )))
            }
        }
    }

    fn run_vram(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_vram_args(args)? {
            VramAction::Help => Ok(CommandOutput::ok(VRAM_HELP)),
            VramAction::Status => {
                let snap = self.hw.vram_status()?;
                let eff = if snap.matches_effective {
                    "MATCH"
                } else {
                    "PENDING_REBOOT"
                };
                let mut out = format!(
                    "VRAM_SETTING={} ({} MiB)\nVRAM_ACTIVE={} MiB\n",
                    snap.setting.user_num(),
                    snap.setting.size_mib(),
                    snap.actual_mib
                );
                if let Some(used) = snap.used_mib {
                    out.push_str(&format!("VRAM_USED={used} MiB\n"));
                }
                if let Some(gtt) = snap.gtt_total_mib {
                    out.push_str(&format!("GPU_GTT={gtt} MiB\n"));
                }
                out.push_str(&format!("VRAM_EFFECTIVE={eff}\n"));
                out.push_str(
                    "vram 1   512 MB\nvram 2   1 GB\nvram 3   2 GB\nvram 4   4 GB\nvram 5   6 GB\n",
                );
                Ok(CommandOutput::ok(out))
            }
            VramAction::Set(preset) => {
                let snap = self.hw.set_vram(preset)?;
                let req_state = if snap.matches_effective {
                    "ALREADY_ACTIVE"
                } else {
                    "ACCEPTED_REBOOT_REQUIRED"
                };
                Ok(CommandOutput::ok(format!(
                    "VRAM_SETTING={} ({} MiB)\nVRAM_ACTIVE={} MiB\nVRAM_REQUEST={req_state}\n",
                    snap.setting.user_num(),
                    snap.setting.size_mib(),
                    snap.actual_mib
                )))
            }
        }
    }
}

impl DomainAdapter for NativePowerAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Power
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        match self.hw.battery_status() {
            Ok(bat) => Ok(DomainStatus {
                domain: DomainId::Power,
                mode: AdapterMode::Native,
                healthy: true,
                summary: format!(
                    "native Rust (BAT0 {}% {}, limit {}%, profile {})",
                    bat.capacity_percent,
                    bat.state,
                    bat.charge_limit_percent,
                    bat.thermal_profile.as_deref().unwrap_or("n/a")
                ),
            }),
            Err(err) => Ok(DomainStatus {
                domain: DomainId::Power,
                mode: AdapterMode::Native,
                healthy: false,
                summary: format!("native Rust (sysfs unavailable: {err})"),
            }),
        }
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        match invocation.command.as_str() {
            "bat" => self.run_bat(&invocation.args),
            "epp" => self.run_epp(&invocation.args),
            "vram" => self.run_vram(&invocation.args),
            other => Err(DomainError::NotFound(format!(
                "power: unknown command `{other}`"
            ))),
        }
    }
}
