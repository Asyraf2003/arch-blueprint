use std::fmt;

use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThermalProfile {
    Quiet,
    Balanced,
    Performance,
}

impl ThermalProfile {
    pub fn as_sysfs(self) -> &'static str {
        match self {
            Self::Quiet => "quiet",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    pub fn from_num(n: &str) -> Option<Self> {
        match n {
            "1" => Some(Self::Quiet),
            "2" => Some(Self::Balanced),
            "3" => Some(Self::Performance),
            _ => None,
        }
    }

    pub fn from_sysfs(s: &str) -> Option<Self> {
        match s.trim() {
            "quiet" => Some(Self::Quiet),
            "balanced" => Some(Self::Balanced),
            "performance" => Some(Self::Performance),
            _ => None,
        }
    }
}

impl fmt::Display for ThermalProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_sysfs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EppLevel {
    Power,
    BalancePerformance,
    Performance,
}

impl EppLevel {
    pub fn as_sysfs(self) -> &'static str {
        match self {
            Self::Power => "power",
            Self::BalancePerformance => "balance_performance",
            Self::Performance => "performance",
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Self::Power => 1,
            Self::BalancePerformance => 2,
            Self::Performance => 3,
        }
    }

    pub fn from_num(n: &str) -> Option<Self> {
        match n {
            "1" => Some(Self::Power),
            "2" => Some(Self::BalancePerformance),
            "3" => Some(Self::Performance),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VramPreset {
    Mb512 = 0,
    Gb1 = 1,
    Gb2 = 2,
    Gb4 = 3,
    Gb6 = 4,
}

impl VramPreset {
    pub const SIZES_MIB: [u32; 5] = [512, 1024, 2048, 4096, 6144];

    pub fn from_user_num(n: &str) -> Option<Self> {
        match n {
            "1" => Some(Self::Mb512),
            "2" => Some(Self::Gb1),
            "3" => Some(Self::Gb2),
            "4" => Some(Self::Gb4),
            "5" => Some(Self::Gb6),
            _ => None,
        }
    }

    pub fn from_kernel_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Mb512),
            1 => Some(Self::Gb1),
            2 => Some(Self::Gb2),
            3 => Some(Self::Gb4),
            4 => Some(Self::Gb6),
            _ => None,
        }
    }

    pub fn kernel_index(self) -> usize {
        self as usize
    }

    pub fn user_num(self) -> usize {
        self.kernel_index() + 1
    }

    pub fn size_mib(self) -> u32 {
        Self::SIZES_MIB[self.kernel_index()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdlePolicy {
    pub off_minutes: u32,
    pub suspend_minutes: u32,
}

impl Default for IdlePolicy {
    fn default() -> Self {
        Self {
            off_minutes: 3,
            suspend_minutes: 30,
        }
    }
}

impl IdlePolicy {
    pub fn normalize(off: u32, suspend: u32) -> DomainResult<(Self, bool)> {
        if off < 1 || suspend < 1 {
            return Err(DomainError::InvalidArgument(
                "idle minutes must be >= 1".into(),
            ));
        }
        if off == suspend {
            return Err(DomainError::InvalidArgument(
                "display-off and suspend timers cannot be equal".into(),
            ));
        }
        if off > suspend {
            Ok((
                Self {
                    off_minutes: suspend,
                    suspend_minutes: off,
                },
                true,
            ))
        } else {
            Ok((
                Self {
                    off_minutes: off,
                    suspend_minutes: suspend,
                },
                false,
            ))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandbyAction {
    Status,
    On,
    Off,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoBatAction {
    Status,
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoBatState {
    On,
    Off,
    PausedManual,
}

impl AutoBatState {
    pub fn as_label(self) -> &'static str {
        match self {
            Self::On => "ON",
            Self::Off => "OFF",
            Self::PausedManual => "PAUSED (manual override)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoBatSample {
    pub on_ac: bool,
    pub battery_percent: u8,
    pub heavy_app_active: bool,
    pub cpu_percent: u8,
    pub gpu_percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoBatDecision {
    pub profile: ThermalProfile,
    pub epp: EppLevel,
    pub reason: &'static str,
}

/// Pure hysteresis state machine for automatic thermal + CPU EPP policy:
/// - On battery <= 5%: hard-locked to `quiet` + `power` (`bat 1`) to protect Li-Ion cells from voltage sag
/// - On battery <= 10% (exit >= 15% or AC): `quiet` + `power` (`bat 1`)
/// - Heavy app active (`GTA V`, `llama-server`, `obs`) when not in low-battery quiet: `performance` (`bat 3`)
/// - Sustained compute load on AC (CPU >= 70% or GPU >= 70% for >= 15s; exit < 45% for >= 20s): `performance` (`bat 3`)
/// - Everyday / idle default: `balanced` + `balance_performance` (`bat 2`) — never downgrades on idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutoBatTracker {
    pub sustained_load_secs: u16,
    pub cooldown_secs: u16,
    pub load_boost_active: bool,
    pub low_battery_quiet: bool,
}

pub fn is_critical_battery_locked(on_ac: bool, battery_percent: u8) -> bool {
    !on_ac && battery_percent <= AutoBatTracker::CRITICAL_LOCK_PCT
}

/// Lowers `charge_control_end_threshold` from `> 80%` to `80%` once the battery
/// has stayed plugged in at `100%` continuously for 5 minutes (300 seconds).
/// Limits `<= 80%` (e.g. `60%` desk or `80%` mobile) are never modified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FullChargeGuard {
    pub full_plugged_secs: u16,
}

impl FullChargeGuard {
    pub const TARGET_LIMIT_PCT: u8 = 80;
    pub const TRIGGER_SECS: u16 = 300;

    pub fn step(
        &mut self,
        on_ac: bool,
        battery_percent: u8,
        charge_limit_percent: u8,
        elapsed_secs: u16,
    ) -> Option<u8> {
        if on_ac && battery_percent >= 100 && charge_limit_percent > Self::TARGET_LIMIT_PCT {
            self.full_plugged_secs = self.full_plugged_secs.saturating_add(elapsed_secs);
            if self.full_plugged_secs >= Self::TRIGGER_SECS {
                self.full_plugged_secs = 0;
                return Some(Self::TARGET_LIMIT_PCT);
            }
        } else {
            self.full_plugged_secs = 0;
        }
        None
    }
}

impl AutoBatTracker {
    pub const CRITICAL_LOCK_PCT: u8 = 5;
    pub const LOW_BATTERY_ENTER_PCT: u8 = 10;
    pub const LOW_BATTERY_EXIT_PCT: u8 = 15;
    pub const LOAD_ENTER_PCT: u8 = 70;
    pub const LOAD_EXIT_PCT: u8 = 45;
    pub const LOAD_ENTER_SECS: u16 = 15;
    pub const LOAD_EXIT_SECS: u16 = 20;

    pub fn step(&mut self, sample: AutoBatSample, elapsed_secs: u16) -> AutoBatDecision {
        let critical_locked = is_critical_battery_locked(sample.on_ac, sample.battery_percent);

        // 1. Low-battery protection with hysteresis (unplugged only; charger immediately clears).
        if sample.on_ac {
            self.low_battery_quiet = false;
        } else if sample.battery_percent <= Self::LOW_BATTERY_ENTER_PCT {
            self.low_battery_quiet = true;
        } else if sample.battery_percent >= Self::LOW_BATTERY_EXIT_PCT {
            self.low_battery_quiet = false;
        }

        // 2. Sustained compute load boost (AC-only to prevent draining battery on background bursts).
        if !sample.on_ac {
            self.sustained_load_secs = 0;
            self.cooldown_secs = 0;
            self.load_boost_active = false;
        } else {
            let high_load = sample.cpu_percent >= Self::LOAD_ENTER_PCT
                || sample.gpu_percent >= Self::LOAD_ENTER_PCT;
            let low_load = sample.cpu_percent < Self::LOAD_EXIT_PCT
                && sample.gpu_percent < Self::LOAD_EXIT_PCT;

            if self.load_boost_active {
                if low_load {
                    self.cooldown_secs = self.cooldown_secs.saturating_add(elapsed_secs);
                    if self.cooldown_secs >= Self::LOAD_EXIT_SECS {
                        self.load_boost_active = false;
                        self.sustained_load_secs = 0;
                        self.cooldown_secs = 0;
                    }
                } else {
                    self.cooldown_secs = 0;
                }
            } else if high_load {
                self.sustained_load_secs = self.sustained_load_secs.saturating_add(elapsed_secs);
                if self.sustained_load_secs >= Self::LOAD_ENTER_SECS {
                    self.load_boost_active = true;
                    self.cooldown_secs = 0;
                }
            } else {
                self.sustained_load_secs = 0;
            }
        }

        // 3. Final priority resolution.
        if critical_locked {
            return AutoBatDecision {
                profile: ThermalProfile::Quiet,
                epp: EppLevel::Power,
                reason: "critical-battery-lock",
            };
        }
        if self.low_battery_quiet {
            return AutoBatDecision {
                profile: ThermalProfile::Quiet,
                epp: EppLevel::Power,
                reason: "low-battery",
            };
        }
        if sample.heavy_app_active {
            return AutoBatDecision {
                profile: ThermalProfile::Performance,
                epp: EppLevel::Performance,
                reason: "heavy-app",
            };
        }
        if self.load_boost_active {
            return AutoBatDecision {
                profile: ThermalProfile::Performance,
                epp: EppLevel::Performance,
                reason: "ac-sustained-load",
            };
        }
        AutoBatDecision {
            profile: ThermalProfile::Balanced,
            epp: EppLevel::BalancePerformance,
            reason: "balanced",
        }
    }
}

/// Identifies heavy interactive/compute applications that merit automatic `bat 3`
/// (`GTA V`, local AI `llama-server`, and `obs`), rejecting shells/search tools.
pub fn is_heavy_workload_process(comm: &str, cmdline: &[String]) -> bool {
    let comm_l = comm.trim().to_ascii_lowercase();
    if matches!(
        comm_l.as_str(),
        "gta5.exe" | "playgtav.exe" | "gta5_be.exe" | "llama-server" | "obs"
    ) {
        return true;
    }
    let Some(argv0) = cmdline.first() else {
        return false;
    };
    let bin = argv0
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(argv0)
        .to_ascii_lowercase();
    if matches!(
        bin.as_str(),
        "gta5.exe" | "playgtav.exe" | "gta5_be.exe" | "llama-server" | "obs"
    ) {
        return true;
    }
    // Wine/Proton launches Windows executables via wine64-preloader / wine-preloader with the .exe in argv.
    if bin.starts_with("wine") || comm_l.starts_with("wine") {
        return cmdline.iter().skip(1).any(|arg| {
            let name = arg
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(arg)
                .to_ascii_lowercase();
            matches!(name.as_str(), "gta5.exe" | "playgtav.exe" | "gta5_be.exe")
        });
    }
    false
}

/// Parses the aggregate `cpu ...` line from `/proc/stat` into `(idle_ticks, total_ticks)`.
pub fn parse_proc_stat_cpu_totals(line: &str) -> Option<(u64, u64)> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let vals: Vec<u64> = parts.filter_map(|s| s.parse::<u64>().ok()).collect();
    if vals.len() < 4 {
        return None;
    }
    let idle = vals[3].saturating_add(vals.get(4).copied().unwrap_or(0));
    let total: u64 = vals.iter().copied().sum();
    Some((idle, total))
}

/// Computes whole-system CPU utilization (`0..=100`) between two `/proc/stat` snapshots.
pub fn compute_cpu_percent(prev: (u64, u64), cur: (u64, u64)) -> u8 {
    let total_delta = cur.1.saturating_sub(prev.1);
    if total_delta == 0 {
        return 0;
    }
    let idle_delta = cur.0.saturating_sub(prev.0);
    let busy = total_delta.saturating_sub(idle_delta);
    ((busy.saturating_mul(100) + total_delta / 2) / total_delta).min(100) as u8
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatAction {
    Help,
    Status,
    IdleDaemon,
    Standby(StandbyAction),
    Auto(AutoBatAction),
    SetProfile(ThermalProfile),
    SetPowerMode(ThermalProfile, EppLevel),
    SetChargeLimit(u8),
    SetIdle {
        off_minutes: Option<u32>,
        suspend_minutes: Option<u32>,
    },
}

pub fn parse_bat_args(args: &[String]) -> DomainResult<Vec<BatAction>> {
    if args.is_empty() || (args.len() == 1 && args[0] == "status") {
        return Ok(vec![BatAction::Status]);
    }
    if matches!(args[0].as_str(), "-h" | "--help" | "help") {
        return Ok(vec![BatAction::Help]);
    }
    if args.len() == 1 && args[0] == "idle-daemon" {
        return Ok(vec![BatAction::IdleDaemon]);
    }
    if args[0] == "standby" {
        if args.len() > 2 {
            return Err(DomainError::InvalidArgument(
                "bat standby: terlalu banyak argumen (gunakan on|off|toggle|status)".into(),
            ));
        }
        let act = match args.get(1).map(String::as_str) {
            None | Some("status") => StandbyAction::Status,
            Some("on") => StandbyAction::On,
            Some("off") => StandbyAction::Off,
            Some("toggle") => StandbyAction::Toggle,
            Some(other) => {
                return Err(DomainError::InvalidArgument(format!(
                    "bat standby: argumen tidak valid `{other}` (gunakan on|off|toggle|status)"
                )));
            }
        };
        return Ok(vec![BatAction::Standby(act)]);
    }
    if args[0] == "auto" {
        if args.len() > 2 {
            return Err(DomainError::InvalidArgument(
                "bat auto: terlalu banyak argumen (gunakan on|off|status)".into(),
            ));
        }
        let act = match args.get(1).map(String::as_str) {
            None | Some("status") => AutoBatAction::Status,
            Some("on") => AutoBatAction::On,
            Some("off") => AutoBatAction::Off,
            Some(other) => {
                return Err(DomainError::InvalidArgument(format!(
                    "bat auto: argumen tidak valid `{other}` (gunakan on|off|status)"
                )));
            }
        };
        return Ok(vec![BatAction::Auto(act)]);
    }

    let mut actions = Vec::new();
    let mut req_off: Option<u32> = None;
    let mut req_suspend: Option<u32> = None;

    for raw in args {
        let s = raw.as_str();
        if let Some(num) = s.strip_prefix("power") {
            let Some(profile) = ThermalProfile::from_num(num) else {
                return Err(DomainError::InvalidArgument(format!("bat: invalid `{s}`")));
            };
            let epp = EppLevel::from_num(num).expect("power1..3 maps to epp1..3");
            actions.push(BatAction::SetPowerMode(profile, epp));
            continue;
        }
        if let Some(profile) = ThermalProfile::from_num(s) {
            actions.push(BatAction::SetProfile(profile));
            continue;
        }
        match s {
            "desk" => {
                actions.push(BatAction::SetChargeLimit(60));
                continue;
            }
            "mobile" => {
                actions.push(BatAction::SetChargeLimit(80));
                continue;
            }
            "full" => {
                actions.push(BatAction::SetChargeLimit(100));
                continue;
            }
            _ => {}
        }

        if let Some(n) = s.strip_prefix("..").or_else(|| s.strip_suffix("..")) {
            let mins = n
                .parse::<u32>()
                .map_err(|_| DomainError::InvalidArgument(format!("bat: invalid `{s}`")))?;
            req_suspend = Some(mins);
            continue;
        }
        if let Some(n) = s.strip_prefix('.').or_else(|| s.strip_suffix('.')) {
            if n.contains('.') {
                return Err(DomainError::InvalidArgument(format!("bat: invalid `{s}`")));
            }
            let mins = n
                .parse::<u32>()
                .map_err(|_| DomainError::InvalidArgument(format!("bat: invalid `{s}`")))?;
            req_off = Some(mins);
            continue;
        }

        if let Ok(limit) = s.parse::<u8>() {
            if (40..=100).contains(&limit) {
                actions.push(BatAction::SetChargeLimit(limit));
                continue;
            }
        }
        return Err(DomainError::InvalidArgument(format!(
            "bat: Argumen tidak valid: {s}"
        )));
    }

    if req_off.is_some() || req_suspend.is_some() {
        actions.push(BatAction::SetIdle {
            off_minutes: req_off,
            suspend_minutes: req_suspend,
        });
    }
    Ok(actions)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EppAction {
    Help,
    Status,
    Set(EppLevel),
}

pub fn parse_epp_args(args: &[String]) -> DomainResult<EppAction> {
    if args.is_empty() {
        return Ok(EppAction::Status);
    }
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument("epp: too many arguments".into()));
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => Ok(EppAction::Help),
        other => EppLevel::from_num(other)
            .map(EppAction::Set)
            .ok_or_else(|| DomainError::InvalidArgument(format!("epp: invalid `{other}`"))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VramAction {
    Help,
    Status,
    Set(VramPreset),
}

pub fn parse_vram_args(args: &[String]) -> DomainResult<VramAction> {
    if args.is_empty() {
        return Ok(VramAction::Status);
    }
    if args.len() == 1 {
        return match args[0].as_str() {
            "-h" | "--help" | "help" => Ok(VramAction::Help),
            "status" => Ok(VramAction::Status),
            other => VramPreset::from_user_num(other)
                .map(VramAction::Set)
                .ok_or_else(|| DomainError::InvalidArgument(format!("vram: invalid `{other}`"))),
        };
    }
    if args.len() == 2 && matches!(args[0].as_str(), "set" | "ubah") {
        let target = args[1].as_str();
        return VramPreset::from_user_num(target)
            .map(VramAction::Set)
            .ok_or_else(|| DomainError::InvalidArgument(format!("vram: invalid `{target}`")));
    }
    Err(DomainError::InvalidArgument(
        "vram: argumen tidak valid (pakai: vram [status|1..5|ubah 1..5|help])".into(),
    ))
}

/// Validates Zenbook 14 UM3406GA UMA carveout_options format:
/// `0: ... (512 MB)`, `1: ... (1 GB)`, `2: ... (2 GB)`, `3: ... (4 GB)`, `4: ... (6 GB)`.
pub fn validate_uma_options(raw: &str) -> DomainResult<()> {
    let mut found = [None; 5];
    let mut count = 0usize;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((idx_str, rest)) = trimmed.split_once(':') else {
            return Err(DomainError::Unsupported(
                "format carveout_options berubah; perlu review kernel/firmware.".into(),
            ));
        };
        let idx = idx_str.trim().parse::<usize>().map_err(|_| {
            DomainError::Unsupported(
                "format carveout_options berubah; indeks tidak valid.".into(),
            )
        })?;
        let Some(open) = rest.rfind('(') else {
            return Err(DomainError::Unsupported(
                "format carveout_options tidak memiliki ukuran.".into(),
            ));
        };
        let Some(close) = rest[open + 1..].find(')') else {
            return Err(DomainError::Unsupported(
                "format carveout_options tidak memiliki tutup kurung.".into(),
            ));
        };
        let size_tokens: Vec<&str> = rest[open + 1..open + 1 + close].split_whitespace().collect();
        if size_tokens.len() != 2 {
            return Err(DomainError::Unsupported(
                "format ukuran carveout_options berubah.".into(),
            ));
        }
        let amount = size_tokens[0].parse::<u32>().map_err(|_| {
            DomainError::Unsupported("angka ukuran carveout_options tidak valid.".into())
        })?;
        let mib = match size_tokens[1] {
            "MB" => amount,
            "GB" => amount * 1024,
            _ => {
                return Err(DomainError::Unsupported(
                    "satuan ukuran carveout_options tidak dikenali.".into(),
                ))
            }
        };
        if idx >= 5 || found[idx].is_some() {
            return Err(DomainError::Unsupported("indeks UMA ambigu.".into()));
        }
        found[idx] = Some(mib);
        count += 1;
    }
    if count != 5 {
        return Err(DomainError::Unsupported(
            "opsi UMA berbeda dari 512MB/1/2/4/6GB; tidak memaksakan preset host ini.".into(),
        ));
    }
    for (i, expected) in VramPreset::SIZES_MIB.iter().enumerate() {
        if found[i] != Some(*expected) {
            return Err(DomainError::Unsupported(
                "opsi UMA berbeda dari 512MB/1/2/4/6GB; tidak memaksakan preset host ini.".into(),
            ));
        }
    }
    Ok(())
}

pub const BAT_HELP: &str = "\
bat
bat {1|2|3}              profil quiet/balanced/performance (jeda auto sementara; <=5% tanpa charger terkunci di 1)
bat power{1|2|3}         profil + CPU EPP (jeda auto sementara; <=5% tanpa charger terkunci di 1)
bat auto [on|off|status] profil otomatis (baterai <=10% -> 1, <=5% kunci 1, colok charger bebas/kembali 2, cas penuh 100% 5 mnt -> batas 80%; GTA V/AI lokal/OBS & beban tinggi AC -> 3; normal -> 2)
bat {40..100|desk|mobile|full}  batas pengisian baterai
bat .N | N.             matikan layar setelah N menit idle
bat ..N | N..           suspend setelah N menit idle
bat standby [on|off|toggle|status]  cegah tidur & lid-sleep (OLED tetap mati otomatis)
Tanpa argumen: status baterai dan pengaturan idle.\n";

pub const EPP_HELP: &str = "\
epp 1  hemat      (power)
epp 2  seimbang   (balance_performance)
epp 3  performa   (performance)
Tanpa argumen: nilai saat ini dan pilihan.
Berlaku runtime; tidak menyimpan pilihan untuk boot berikutnya.
Contoh: epp 1; epp 2\n";

pub const VRAM_HELP: &str = "\
vram [status]
vram 1   512 MB
vram 2   1 GB
vram 3   2 GB
vram 4   4 GB
vram 5   6 GB\n";
