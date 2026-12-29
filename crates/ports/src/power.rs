use blueprint_domain::power::{AutoBatState, EppLevel, IdlePolicy, ThermalProfile, VramPreset};
use blueprint_domain::DomainResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatterySnapshot {
    pub capacity_percent: u8,
    pub state: String,
    pub charge_limit_percent: u8,
    pub thermal_profile: Option<String>,
    pub idle: IdlePolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EppSnapshot {
    pub summary_value: String,
    pub policies: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VramSnapshot {
    pub setting: VramPreset,
    pub actual_mib: u64,
    pub used_mib: Option<u64>,
    pub gtt_total_mib: Option<u64>,
    pub dpm_level: Option<String>,
    pub matches_effective: bool,
}

pub trait PowerPort: Send + Sync {
    fn battery_status(&self) -> DomainResult<BatterySnapshot>;
    fn set_charge_limit(&self, limit: u8) -> DomainResult<u8>;
    fn set_thermal_profile(&self, profile: ThermalProfile) -> DomainResult<ThermalProfile>;
    fn load_idle_policy(&self) -> DomainResult<IdlePolicy>;
    fn save_idle_policy(&self, policy: IdlePolicy) -> DomainResult<()>;
    fn apply_display_idle(&self, off_minutes: u32) -> DomainResult<()>;
    fn run_idle_daemon(&self) -> DomainResult<()>;
    fn standby_status(&self) -> DomainResult<bool> {
        Ok(false)
    }
    fn set_standby(&self, enabled: bool) -> DomainResult<bool> {
        Ok(enabled)
    }
    fn auto_bat_state(&self) -> DomainResult<AutoBatState> {
        Ok(AutoBatState::On)
    }
    fn set_auto_bat(&self, enabled: bool) -> DomainResult<AutoBatState> {
        Ok(if enabled {
            AutoBatState::On
        } else {
            AutoBatState::Off
        })
    }
    fn pause_auto_bat_manual(&self) -> DomainResult<()> {
        Ok(())
    }

    fn epp_status(&self) -> DomainResult<EppSnapshot>;
    fn set_epp(&self, level: EppLevel) -> DomainResult<EppSnapshot>;

    fn vram_status(&self) -> DomainResult<VramSnapshot>;
    fn set_vram(&self, preset: VramPreset) -> DomainResult<VramSnapshot>;
}
