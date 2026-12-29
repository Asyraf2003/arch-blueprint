use std::env;
use std::ffi::{c_char, c_int, c_ulong, c_void, CString};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[repr(C)]
struct IdlePollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

extern "C" {
    fn inotify_init1(flags: c_int) -> c_int;
    fn inotify_add_watch(fd: c_int, pathname: *const c_char, mask: u32) -> c_int;
    fn poll(fds: *mut IdlePollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn close(fd: c_int) -> c_int;
}

use std::time::{Duration, Instant};

use blueprint_domain::power::{
    compute_cpu_percent, is_critical_battery_locked, is_heavy_workload_process,
    parse_proc_stat_cpu_totals, validate_uma_options, AutoBatSample, AutoBatState, AutoBatTracker,
    EppLevel, FullChargeGuard, IdlePolicy, ThermalProfile, VramPreset,
};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{BatterySnapshot, EppSnapshot, PowerPort, VramSnapshot};

const AC_ONLINE_PATH: &str = "/sys/class/power_supply/AC0/online";
const BAT_DIR: &str = "/sys/class/power_supply/BAT0";
const PLATFORM_PROFILE: &str = "/sys/firmware/acpi/platform_profile";
const CPUFREQ_DIR: &str = "/sys/devices/system/cpu/cpufreq";
const DRM_DIR: &str = "/sys/class/drm";
const DMI_PRODUCT: &str = "/sys/class/dmi/id/product_name";

#[derive(Debug, Default, Clone, Copy)]
pub struct NativePowerHardware;

impl NativePowerHardware {
    fn idle_conf_path() -> DomainResult<PathBuf> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or_else(|| DomainError::NotFound("HOME/XDG_CONFIG_HOME unset".into()))?;
        Ok(base.join("arch-blueprint/power-idle.conf"))
    }

    fn standby_flag_path() -> DomainResult<PathBuf> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or_else(|| DomainError::NotFound("HOME/XDG_CONFIG_HOME unset".into()))?;
        Ok(base.join("arch-blueprint/always-standby"))
    }

    fn auto_bat_conf_path() -> DomainResult<PathBuf> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or_else(|| DomainError::NotFound("HOME/XDG_CONFIG_HOME unset".into()))?;
        Ok(base.join("arch-blueprint/power-auto.conf"))
    }

    fn auto_bat_manual_flag_path() -> PathBuf {
        let base = env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        base.join("arch-blueprint/bat-auto-manual")
    }

    fn read_on_ac() -> bool {
        if let Ok(raw) = Self::read_trimmed(Path::new(AC_ONLINE_PATH)) {
            if raw == "1" {
                return true;
            }
        }
        Self::read_trimmed(&Path::new(BAT_DIR).join("status"))
            .map(|s| !s.eq_ignore_ascii_case("Discharging"))
            .unwrap_or(true)
    }

    fn read_battery_percent() -> u8 {
        Self::read_trimmed(&Path::new(BAT_DIR).join("capacity"))
            .ok()
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or(100)
    }

    fn read_charge_limit_percent() -> Option<u8> {
        Self::read_trimmed(&Path::new(BAT_DIR).join("charge_control_end_threshold"))
            .ok()
            .and_then(|s| s.parse::<u8>().ok())
    }

    fn read_cpu_totals() -> Option<(u64, u64)> {
        let raw = fs::read_to_string("/proc/stat").ok()?;
        let first = raw.lines().next()?;
        parse_proc_stat_cpu_totals(first)
    }

    fn read_gpu_busy_percent() -> u8 {
        let Ok(entries) = fs::read_dir(DRM_DIR) else {
            return 0;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let busy_path = entry.path().join("device/gpu_busy_percent");
            if let Ok(raw) = Self::read_trimmed(&busy_path) {
                if let Ok(pct) = raw.parse::<u8>() {
                    return pct.min(100);
                }
            }
        }
        0
    }

    fn detect_heavy_app_active() -> bool {
        let Ok(entries) = fs::read_dir("/proc") else {
            return false;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid_str) = name.to_str() else {
                continue;
            };
            if !pid_str.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let proc_dir = entry.path();
            let Ok(comm_raw) = fs::read_to_string(proc_dir.join("comm")) else {
                continue;
            };
            let comm = comm_raw.trim();
            let comm_l = comm.to_ascii_lowercase();
            // Fast path: skip reading cmdline for unrelated processes.
            let candidate = matches!(
                comm_l.as_str(),
                "gta5.exe" | "playgtav.exe" | "gta5_be.exe" | "llama-server" | "obs"
            ) || comm_l.starts_with("wine");
            if !candidate {
                continue;
            }
            let cmdline: Vec<String> = fs::read(proc_dir.join("cmdline"))
                .map(|bytes| {
                    bytes
                        .split(|&b| b == 0)
                        .filter(|s| !s.is_empty())
                        .map(|s| String::from_utf8_lossy(s).into_owned())
                        .collect()
                })
                .unwrap_or_default();
            if is_heavy_workload_process(comm, &cmdline) {
                return true;
            }
        }
        false
    }

    fn apply_auto_bat_decision(&self, profile: ThermalProfile, epp: EppLevel) {
        let cur_profile = Self::read_trimmed(Path::new(PLATFORM_PROFILE))
            .ok()
            .and_then(|s| ThermalProfile::from_sysfs(&s));
        if cur_profile != Some(profile) {
            if let Err(err) = self.set_thermal_profile(profile) {
                eprintln!("bat idle-daemon: auto profile ({profile}) failed: {err}");
            }
        }
        let cur_epp = self.epp_status().ok().map(|s| s.summary_value);
        if cur_epp.as_deref() != Some(epp.as_sysfs()) {
            if let Err(err) = self.set_epp(epp) {
                eprintln!("bat idle-daemon: auto EPP ({}) failed: {err}", epp.as_sysfs());
            }
        }
    }

    fn read_trimmed(path: &Path) -> DomainResult<String> {
        fs::read_to_string(path)
            .map(|s| s.trim().to_string())
            .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))
    }

    fn sudo_write(path: &Path, value: &str) -> DomainResult<()> {
        let mut child = Command::new("sudo")
            .args(["-n", "tee", "--"])
            .arg(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| DomainError::Io(format!("spawn sudo tee: {e}")))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(format!("{value}\n").as_bytes())
                .map_err(|e| DomainError::Io(format!("write stdin: {e}")))?;
        }
        let out = child
            .wait_with_output()
            .map_err(|e| DomainError::Io(format!("wait sudo tee: {e}")))?;
        if !out.status.success() {
            return Err(DomainError::CommandFailed {
                program: "sudo -n tee".into(),
                code: out.status.code(),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        Ok(())
    }

    fn list_epp_policies() -> DomainResult<Vec<PathBuf>> {
        let mut policies = Vec::new();
        let entries = fs::read_dir(CPUFREQ_DIR)
            .map_err(|e| DomainError::Io(format!("read {CPUFREQ_DIR}: {e}")))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(num) = name.strip_prefix("policy") {
                if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                    policies.push(entry.path());
                }
            }
        }
        policies.sort();
        if policies.is_empty() {
            return Err(DomainError::Unsupported(
                "tidak ada CPU policy yang mengekspos EPP.".into(),
            ));
        }
        Ok(policies)
    }

    fn discover_um3406_uma_device() -> DomainResult<PathBuf> {
        let product = Self::read_trimmed(Path::new(DMI_PRODUCT))?;
        if product != "Zenbook 14 UM3406GA" {
            return Err(DomainError::Unsupported(
                "preset ini hanya diverifikasi untuk Zenbook 14 UM3406GA.".into(),
            ));
        }
        let mut matches = Vec::new();
        let entries = fs::read_dir(DRM_DIR)
            .map_err(|e| DomainError::Io(format!("read {DRM_DIR}: {e}")))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(num) = name.strip_prefix("card") else {
                continue;
            };
            if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let Ok(dev) = fs::canonicalize(entry.path().join("device")) else {
                continue;
            };
            if !dev.join("uma/carveout").is_file() {
                continue;
            }
            let vendor = Self::read_trimmed(&dev.join("vendor")).unwrap_or_default();
            let device = Self::read_trimmed(&dev.join("device")).unwrap_or_default();
            let sub_vendor = Self::read_trimmed(&dev.join("subsystem_vendor")).unwrap_or_default();
            let driver = fs::canonicalize(dev.join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_default();
            if vendor == "0x1002"
                && device == "0x1902"
                && sub_vendor == "0x1043"
                && driver == "amdgpu"
                && !matches.contains(&dev)
            {
                matches.push(dev);
            }
        }
        if matches.len() != 1 {
            return Err(DomainError::Unsupported(
                "perlu tepat 1 iGPU amdgpu 1902/ASUS dengan interface UMA; tidak tersedia/ambigu."
                    .into(),
            ));
        }
        Ok(matches.remove(0))
    }
}

impl PowerPort for NativePowerHardware {
    fn battery_status(&self) -> DomainResult<BatterySnapshot> {
        let bat = Path::new(BAT_DIR);
        let capacity = Self::read_trimmed(&bat.join("capacity"))?
            .parse::<u8>()
            .map_err(|_| DomainError::Io("invalid BAT0 capacity".into()))?;
        let state = Self::read_trimmed(&bat.join("status"))?;
        let charge_limit = Self::read_trimmed(&bat.join("charge_control_end_threshold"))?
            .parse::<u8>()
            .map_err(|_| DomainError::Io("invalid BAT0 charge_control_end_threshold".into()))?;
        let profile_path = Path::new(PLATFORM_PROFILE);
        let thermal_profile = if profile_path.is_file() {
            Some(Self::read_trimmed(profile_path)?)
        } else {
            None
        };
        let idle = self.load_idle_policy()?;
        Ok(BatterySnapshot {
            capacity_percent: capacity,
            state,
            charge_limit_percent: charge_limit,
            thermal_profile,
            idle,
        })
    }

    fn set_charge_limit(&self, limit: u8) -> DomainResult<u8> {
        let path = Path::new(BAT_DIR).join("charge_control_end_threshold");
        Self::sudo_write(&path, &limit.to_string())?;
        let readback = Self::read_trimmed(&path)?
            .parse::<u8>()
            .map_err(|_| DomainError::Io("invalid charge_limit readback".into()))?;
        Ok(readback)
    }

    fn set_thermal_profile(&self, profile: ThermalProfile) -> DomainResult<ThermalProfile> {
        let path = Path::new(PLATFORM_PROFILE);
        if !path.is_file() {
            return Err(DomainError::Unsupported(
                "platform_profile tidak didukung di mesin ini.".into(),
            ));
        }
        Self::sudo_write(path, profile.as_sysfs())?;
        let readback = Self::read_trimmed(path)?;
        if readback != profile.as_sysfs() {
            return Err(DomainError::Unsupported(
                "platform profile readback tidak cocok.".into(),
            ));
        }
        // Mode hemat (`quiet` / `bat 1`) forces SDR to save OLED/GPU HDR power;
        // normal/performance (`balanced`/`performance` / `bat 2..3`) restores `auto`
        // (SDR daily + KWin 400-nit HDR10 automatically when hardware video decoder is active).
        if super::wayland::is_wayland_active() {
            if let Ok(st) = super::wayland::labwc_hdr("status") {
                let supported = st
                    .get("supported")
                    .and_then(super::json::JsonVal::as_bool)
                    .unwrap_or(false);
                let current_hdr = st
                    .get("hdr")
                    .and_then(super::json::JsonVal::as_bool)
                    .unwrap_or(false);
                let current_mode = st
                    .get("hdr_mode")
                    .and_then(super::json::JsonVal::as_str)
                    .unwrap_or("");
                if supported {
                    let res = if profile == ThermalProfile::Quiet {
                        if current_hdr || current_mode != "off" {
                            super::wayland::labwc_hdr_apply_and_confirm(false).map(|_| ())
                        } else {
                            Ok(())
                        }
                    } else if current_mode == "off" {
                        super::wayland::labwc_hdr_set_mode_and_confirm("auto").map(|_| ())
                    } else {
                        Ok(())
                    };
                    if let Err(err) = res {
                        use blueprint_domain::logging::{LogEvent, LogLevel};
                        use blueprint_ports::LogPort;
                        super::logging::FileLogAdapter::default_user_path().record(
                            &LogEvent::now(LogLevel::Error, "power", "bat-hdr", err.to_string()),
                        );
                    }
                }
            }
        }
        Ok(profile)
    }

    fn load_idle_policy(&self) -> DomainResult<IdlePolicy> {
        let path = Self::idle_conf_path()?;
        let mut policy = IdlePolicy::default();
        if !path.is_file() {
            return Ok(policy);
        }
        let raw = fs::read_to_string(&path)
            .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))?;
        for line in raw.lines() {
            if let Some((k, v)) = line.trim().split_once('=') {
                match k.trim() {
                    "OFF_MINUTES" => {
                        if let Ok(n) = v.trim().parse::<u32>() {
                            policy.off_minutes = n;
                        }
                    }
                    "SUSPEND_MINUTES" => {
                        if let Ok(n) = v.trim().parse::<u32>() {
                            policy.suspend_minutes = n;
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(policy)
    }

    fn save_idle_policy(&self, policy: IdlePolicy) -> DomainResult<()> {
        let path = Self::idle_conf_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
        }
        let tmp = path.with_extension("conf.tmp");
        let content = format!(
            "OFF_MINUTES={}\nSUSPEND_MINUTES={}\n",
            policy.off_minutes, policy.suspend_minutes
        );
        fs::write(&tmp, content)
            .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
        fs::rename(&tmp, &path)
            .map_err(|e| DomainError::Io(format!("rename {}: {e}", path.display())))?;
        Ok(())
    }

    fn apply_display_idle(&self, off_minutes: u32) -> DomainResult<()> {
        if super::wayland::is_wayland_active() {
            // Wayland idle timeout is applied natively by the swayidle supervisor in `bat idle-daemon`
            // (which watches power-idle.conf and reloads immediately when OFF_MINUTES changes).
            return Ok(());
        }
        let seconds = (off_minutes * 60).to_string();
        for args in [
            vec!["s", "off"],
            vec!["+dpms"],
            vec!["dpms", "0", "0", &seconds],
        ] {
            let status = Command::new("xset")
                .args(&args)
                .status()
                .map_err(|e| DomainError::Io(format!("xset failed: {e}")))?;
            if !status.success() {
                return Err(DomainError::CommandFailed {
                    program: "xset".into(),
                    code: status.code(),
                    stderr: "xset dpms update failed".into(),
                });
            }
        }
        Ok(())
    }

    fn standby_status(&self) -> DomainResult<bool> {
        let path = Self::standby_flag_path()?;
        if !path.is_file() {
            return Ok(false);
        }
        let raw = fs::read_to_string(&path).unwrap_or_default();
        Ok(matches!(raw.trim(), "1" | "on" | "true" | "ON"))
    }

    fn set_standby(&self, enabled: bool) -> DomainResult<bool> {
        let path = Self::standby_flag_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
        }
        let tmp = path.with_extension("tmp");
        let content = if enabled { "1\n" } else { "0\n" };
        fs::write(&tmp, content)
            .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
        fs::rename(&tmp, &path)
            .map_err(|e| DomainError::Io(format!("rename {}: {e}", path.display())))?;
        Ok(enabled)
    }

    fn auto_bat_state(&self) -> DomainResult<AutoBatState> {
        let conf_path = Self::auto_bat_conf_path()?;
        let enabled = if conf_path.is_file() {
            let raw = fs::read_to_string(&conf_path).unwrap_or_default();
            let mut val = true;
            for line in raw.lines() {
                if let Some((k, v)) = line.trim().split_once('=') {
                    if k.trim() == "AUTO" {
                        val = matches!(v.trim(), "1" | "on" | "true" | "ON");
                    }
                }
            }
            val
        } else {
            true
        };
        if !enabled {
            return Ok(AutoBatState::Off);
        }
        if Self::auto_bat_manual_flag_path().is_file() {
            return Ok(AutoBatState::PausedManual);
        }
        Ok(AutoBatState::On)
    }

    fn set_auto_bat(&self, enabled: bool) -> DomainResult<AutoBatState> {
        let conf_path = Self::auto_bat_conf_path()?;
        if let Some(parent) = conf_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
        }
        let tmp = conf_path.with_extension("conf.tmp");
        let content = if enabled { "AUTO=1\n" } else { "AUTO=0\n" };
        fs::write(&tmp, content)
            .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
        fs::rename(&tmp, &conf_path)
            .map_err(|e| DomainError::Io(format!("rename {}: {e}", conf_path.display())))?;
        if enabled {
            let _ = fs::remove_file(Self::auto_bat_manual_flag_path());
            Ok(AutoBatState::On)
        } else {
            Ok(AutoBatState::Off)
        }
    }

    fn pause_auto_bat_manual(&self) -> DomainResult<()> {
        let flag = Self::auto_bat_manual_flag_path();
        if let Some(parent) = flag.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&flag, "1\n");
        Ok(())
    }

    fn run_idle_daemon(&self) -> DomainResult<()> {
        if super::wayland::is_wayland_active() {
            let mut policy = self.load_idle_policy()?;
            let mut standby = self.standby_status().unwrap_or(false);
            let spawn_swayidle = |p: IdlePolicy, keep_awake: bool| -> Option<std::process::Child> {
                let off_secs = (p.off_minutes.max(1) * 60).to_string();
                let suspend_secs = (p.suspend_minutes.max(1) * 60).to_string();
                let mut args: Vec<&str> = vec![
                    "-w",
                    "timeout",
                    &off_secs,
                    "wlopm --off '*'",
                    "resume",
                    "wlopm --on '*'",
                ];
                if !keep_awake {
                    args.extend_from_slice(&["timeout", &suspend_secs, "systemctl suspend"]);
                }
                Command::new("swayidle")
                    .args(&args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .ok()
            };
            let spawn_inhibitor = |keep_awake: bool| -> Option<std::process::Child> {
                if !keep_awake {
                    return None;
                }
                Command::new("systemd-inhibit")
                    .args([
                        "--what=sleep:handle-lid-switch",
                        "--mode=block",
                        "--why=Always Standby (Blueprint)",
                        "/usr/bin/sleep",
                        "infinity",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .ok()
            };
            let mut child = spawn_swayidle(policy, standby);
            let mut inhibitor = spawn_inhibitor(standby);

            // Event-driven inotify on ~/.config/arch-blueprint -> 0 idle wakeups/sec.
            let conf_dir = Self::idle_conf_path()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf));
            let inotify_fd = conf_dir.and_then(|dir| {
                let _ = fs::create_dir_all(&dir);
                let cdir = CString::new(dir.to_string_lossy().as_bytes()).ok()?;
                // IN_NONBLOCK (0x800) | IN_CLOEXEC (0x80000)
                let fd = unsafe { inotify_init1(0x0008_0800) };
                if fd < 0 {
                    return None;
                }
                // IN_CLOSE_WRITE (0x08) | IN_MOVED_TO (0x80) | IN_CREATE (0x100) | IN_DELETE (0x200)
                let wd = unsafe { inotify_add_watch(fd, cdir.as_ptr(), 0x0388) };
                if wd < 0 {
                    unsafe {
                        close(fd);
                    }
                    return None;
                }
                Some(fd)
            });

            let allow_auto_bat = !super::security::is_guest_user_native();
            let mut auto_tracker = AutoBatTracker::default();
            let mut full_charge_guard = FullChargeGuard::default();
            let mut prev_cpu = Self::read_cpu_totals();
            let mut prev_auto_on = false;
            let mut critical_lock_enforced = false;
            let mut last_auto_tick = Instant::now() - Duration::from_secs(5);
            let mut last_charge_tick = Instant::now();

            loop {
                let auto_state = if allow_auto_bat {
                    self.auto_bat_state().unwrap_or(AutoBatState::On)
                } else {
                    AutoBatState::Off
                };
                let auto_on = auto_state == AutoBatState::On;
                let mut watch_fast = auto_on;
                if allow_auto_bat {
                    let on_ac = Self::read_on_ac();
                    let bat_pct = Self::read_battery_percent();
                    let critical_locked = is_critical_battery_locked(on_ac, bat_pct);
                    if !on_ac && bat_pct <= AutoBatTracker::LOW_BATTERY_EXIT_PCT {
                        watch_fast = true;
                    }

                    // Full-charge 100% -> 80% guard after 5 continuous minutes plugged in (active unless `bat auto off`).
                    let charge_dt = last_charge_tick.elapsed().as_secs().min(300) as u16;
                    last_charge_tick = Instant::now();
                    if auto_state != AutoBatState::Off {
                        if let Some(limit_pct) = Self::read_charge_limit_percent() {
                            if on_ac && bat_pct >= 100 && limit_pct > FullChargeGuard::TARGET_LIMIT_PCT {
                                watch_fast = true;
                            }
                            if let Some(target_limit) =
                                full_charge_guard.step(on_ac, bat_pct, limit_pct, charge_dt)
                            {
                                if let Err(err) = self.set_charge_limit(target_limit) {
                                    eprintln!(
                                        "bat idle-daemon: auto charge limit ({target_limit}%) failed: {err}"
                                    );
                                }
                            }
                        }
                    } else {
                        full_charge_guard = FullChargeGuard::default();
                    }

                    if critical_locked {
                        // <= 5% unplugged hard lock: always enforce bat 1 (quiet + power) regardless of manual override.
                        self.apply_auto_bat_decision(ThermalProfile::Quiet, EppLevel::Power);
                        critical_lock_enforced = true;
                        auto_tracker.low_battery_quiet = true;
                    } else if critical_lock_enforced {
                        // Exiting <= 5% lock (charger plugged in or > 5%): restore balanced cleanly on charger.
                        critical_lock_enforced = false;
                        if on_ac {
                            self.apply_auto_bat_decision(
                                ThermalProfile::Balanced,
                                EppLevel::BalancePerformance,
                            );
                        }
                    }

                    if auto_on {
                        if !prev_auto_on {
                            auto_tracker = AutoBatTracker::default();
                            prev_cpu = Self::read_cpu_totals();
                        }
                        let elapsed = last_auto_tick.elapsed();
                        if !prev_auto_on || elapsed >= Duration::from_secs(5) {
                            let cur_cpu = Self::read_cpu_totals();
                            let cpu_pct = match (prev_cpu, cur_cpu) {
                                (Some(p), Some(c)) => compute_cpu_percent(p, c),
                                _ => 0,
                            };
                            prev_cpu = cur_cpu;
                            let sample = AutoBatSample {
                                on_ac,
                                battery_percent: bat_pct,
                                heavy_app_active: Self::detect_heavy_app_active(),
                                cpu_percent: cpu_pct,
                                gpu_percent: Self::read_gpu_busy_percent(),
                            };
                            let dt_secs = if !prev_auto_on {
                                0
                            } else {
                                elapsed.as_secs().clamp(1, 60) as u16
                            };
                            let decision = auto_tracker.step(sample, dt_secs);
                            self.apply_auto_bat_decision(decision.profile, decision.epp);
                            last_auto_tick = Instant::now();
                        }
                    } else if on_ac
                        && bat_pct <= AutoBatTracker::LOW_BATTERY_EXIT_PCT
                        && auto_tracker.low_battery_quiet
                    {
                        // Charger plugged in after low-battery quiet (5-15%): return to balanced and stay free for manual control.
                        auto_tracker.low_battery_quiet = false;
                        self.apply_auto_bat_decision(
                            ThermalProfile::Balanced,
                            EppLevel::BalancePerformance,
                        );
                    }
                }
                prev_auto_on = auto_on;

                let poll_ms: c_int = if watch_fast { 5_000 } else { 60_000 };
                if let Some(fd) = inotify_fd {
                    let mut pfd = IdlePollFd {
                        fd,
                        events: 0x0001, // POLLIN
                        revents: 0,
                    };
                    let rc = unsafe { poll(&mut pfd, 1, poll_ms) };
                    if rc > 0 && (pfd.revents & 0x0001) != 0 {
                        let mut buf = [0u8; 512];
                        while unsafe { read(fd, buf.as_mut_ptr().cast::<c_void>(), buf.len()) } > 0 {}
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(poll_ms as u64));
                }

                if !super::wayland::is_wayland_active() {
                    if let Some(mut c) = child.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                    if let Some(mut inh) = inhibitor.take() {
                        let _ = inh.kill();
                        let _ = inh.wait();
                    }
                    if let Some(fd) = inotify_fd {
                        unsafe {
                            close(fd);
                        }
                    }
                    return Ok(());
                }
                let latest = self.load_idle_policy().unwrap_or(policy);
                let latest_standby = self.standby_status().unwrap_or(false);
                let child_exited = child
                    .as_mut()
                    .map(|c| c.try_wait().ok().flatten().is_some())
                    .unwrap_or(true);
                let inh_exited = latest_standby
                    && inhibitor
                        .as_mut()
                        .map(|c| c.try_wait().ok().flatten().is_some())
                        .unwrap_or(true);
                if latest != policy || latest_standby != standby || child_exited {
                    if let Some(mut c) = child.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                    policy = latest;
                    child = spawn_swayidle(policy, latest_standby);
                }
                if latest_standby != standby || inh_exited {
                    if let Some(mut inh) = inhibitor.take() {
                        let _ = inh.kill();
                        let _ = inh.wait();
                    }
                    standby = latest_standby;
                    inhibitor = spawn_inhibitor(standby);
                }
            }
        }

        let mut policy = self.load_idle_policy()?;
        if let Err(err) = self.apply_display_idle(policy.off_minutes) {
            eprintln!("bat idle-daemon: initial display idle apply failed: {err}");
        }
        let mut applied_off = policy.off_minutes;
        let mut suspended_for_idle = false;
        loop {
            if let Ok(latest) = self.load_idle_policy() {
                policy = latest;
                if policy.off_minutes != applied_off {
                    match self.apply_display_idle(policy.off_minutes) {
                        Ok(()) => applied_off = policy.off_minutes,
                        Err(err) => {
                            eprintln!("bat idle-daemon: display idle update failed: {err}");
                        }
                    }
                }
            }
            if let Ok(out) = Command::new("xprintidle").output() {
                if out.status.success() {
                    if let Ok(idle_ms) = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>() {
                        let suspend_ms = u64::from(policy.suspend_minutes) * 60_000;
                        if idle_ms >= suspend_ms {
                            if !suspended_for_idle {
                                match Command::new("systemctl").arg("suspend").status() {
                                    Ok(st) if st.success() => {
                                        suspended_for_idle = true;
                                    }
                                    Ok(st) => {
                                        eprintln!(
                                            "bat idle-daemon: systemctl suspend exited with {:?}",
                                            st.code()
                                        );
                                    }
                                    Err(err) => {
                                        eprintln!(
                                            "bat idle-daemon: failed to invoke systemctl suspend: {err}"
                                        );
                                    }
                                }
                            }
                        } else {
                            suspended_for_idle = false;
                        }
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    }

    fn epp_status(&self) -> DomainResult<EppSnapshot> {
        let policies = Self::list_epp_policies()?;
        let mut results = Vec::with_capacity(policies.len());
        for policy in &policies {
            let name = policy
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let driver = Self::read_trimmed(&policy.join("scaling_driver"))?;
            if driver != "amd-pstate-epp" {
                return Err(DomainError::Unsupported(format!(
                    "{name}: driver {driver}, perlu amd-pstate-epp."
                )));
            }
            let val = Self::read_trimmed(&policy.join("energy_performance_preference"))?;
            results.push((name, val));
        }
        let first = results[0].1.clone();
        let all_same = results.iter().all(|(_, v)| v == &first);
        Ok(EppSnapshot {
            summary_value: if all_same { first } else { "MIXED".into() },
            policies: results,
        })
    }

    fn set_epp(&self, level: EppLevel) -> DomainResult<EppSnapshot> {
        let policies = Self::list_epp_policies()?;
        let target = level.as_sysfs();
        let mut previous = Vec::with_capacity(policies.len());

        for policy in &policies {
            let name = policy
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let driver = Self::read_trimmed(&policy.join("scaling_driver"))?;
            if driver != "amd-pstate-epp" {
                return Err(DomainError::Unsupported(format!(
                    "{name}: driver {driver}, perlu amd-pstate-epp."
                )));
            }
            let choices =
                Self::read_trimmed(&policy.join("energy_performance_available_preferences"))?;
            if !choices.split_whitespace().any(|c| c == target) {
                return Err(DomainError::Unsupported(format!(
                    "{name}: {target} tidak didukung ({choices})."
                )));
            }
            let governor = Self::read_trimmed(&policy.join("scaling_governor"))?;
            if !(governor == "powersave"
                || (governor == "performance" && target == "performance"))
            {
                return Err(DomainError::Unsupported(format!(
                    "{name}: governor {governor} membatasi EPP; governor tidak diubah."
                )));
            }
            let prev = Self::read_trimmed(&policy.join("energy_performance_preference"))?;
            previous.push((policy.clone(), prev));
        }

        let mut attempted = 0usize;
        let write_result: DomainResult<()> = (|| {
            for (policy, _) in &previous {
                attempted += 1;
                Self::sudo_write(&policy.join("energy_performance_preference"), target)?;
            }
            for (policy, _) in &previous {
                let readback = Self::read_trimmed(&policy.join("energy_performance_preference"))?;
                if readback != target {
                    return Err(DomainError::Unsupported(format!(
                        "{}: readback `{readback}` tidak cocok dengan `{target}`.",
                        policy.display()
                    )));
                }
            }
            Ok(())
        })();

        if let Err(err) = write_result {
            let mut rollback_failures = Vec::new();
            for (policy, prev) in previous.iter().take(attempted) {
                let epp_path = policy.join("energy_performance_preference");
                if let Err(rb_err) = Self::sudo_write(&epp_path, prev) {
                    rollback_failures.push(format!("{}: write failed ({rb_err})", policy.display()));
                    continue;
                }
                match Self::read_trimmed(&epp_path) {
                    Ok(actual) if actual == *prev => {}
                    Ok(actual) => rollback_failures.push(format!(
                        "{}: readback `{actual}` != expected `{prev}`",
                        policy.display()
                    )),
                    Err(rb_err) => rollback_failures.push(format!(
                        "{}: readback error ({rb_err})",
                        policy.display()
                    )),
                }
            }
            if rollback_failures.is_empty() {
                return Err(DomainError::Unsupported(format!(
                    "{err} (ROLLBACK=VERIFIED)"
                )));
            }
            return Err(DomainError::Unsupported(format!(
                "{err} (ROLLBACK=FAILED: {})",
                rollback_failures.join("; ")
            )));
        }

        self.epp_status()
    }

    fn vram_status(&self) -> DomainResult<VramSnapshot> {
        let dev = Self::discover_um3406_uma_device()?;
        let raw_opts = fs::read_to_string(dev.join("uma/carveout_options"))
            .map_err(|e| DomainError::Io(format!("read carveout_options: {e}")))?;
        validate_uma_options(&raw_opts)?;
        let idx = Self::read_trimmed(&dev.join("uma/carveout"))?
            .parse::<usize>()
            .map_err(|_| DomainError::Io("invalid uma/carveout".into()))?;
        let preset = VramPreset::from_kernel_index(idx)
            .ok_or_else(|| DomainError::Unsupported("nilai setting VRAM kernel tidak valid.".into()))?;
        let actual_bytes = Self::read_trimmed(&dev.join("mem_info_vram_total"))?
            .parse::<u64>()
            .map_err(|_| DomainError::Io("invalid mem_info_vram_total".into()))?;
        let actual_mib = actual_bytes / (1024 * 1024);
        let used_mib = Self::read_trimmed(&dev.join("mem_info_vram_used"))
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .map(|b| b / (1024 * 1024));
        let gtt_total_mib = Self::read_trimmed(&dev.join("mem_info_gtt_total"))
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .map(|b| b / (1024 * 1024));
        let dpm_level = Self::read_trimmed(&dev.join("power_dpm_force_performance_level")).ok();
        let matches_effective = actual_bytes == u64::from(preset.size_mib()) * 1024 * 1024;
        Ok(VramSnapshot {
            setting: preset,
            actual_mib,
            used_mib,
            gtt_total_mib,
            dpm_level,
            matches_effective,
        })
    }

    fn set_vram(&self, preset: VramPreset) -> DomainResult<VramSnapshot> {
        let dev = Self::discover_um3406_uma_device()?;
        let before = self.vram_status()?;
        if before.setting == preset {
            return Ok(before);
        }
        let path = dev.join("uma/carveout");
        let target_idx = preset.kernel_index().to_string();
        let before_idx = before.setting.kernel_index().to_string();

        let apply_result: DomainResult<VramSnapshot> = (|| {
            Self::sudo_write(&path, &target_idx)?;
            let after = self.vram_status()?;
            if after.setting != preset {
                return Err(DomainError::Unsupported(format!(
                    "readback firmware UMA request {} MiB tidak cocok dengan target {} MiB",
                    after.setting.size_mib(),
                    preset.size_mib()
                )));
            }
            Ok(after)
        })();

        match apply_result {
            Ok(after) => Ok(after),
            Err(err) => {
                let rb_write = Self::sudo_write(&path, &before_idx);
                let rb_status = rb_write.and_then(|()| {
                    let verified = self.vram_status()?;
                    if verified.setting != before.setting {
                        Err(DomainError::Unsupported(format!(
                            "readback rollback {} MiB != {} MiB",
                            verified.setting.size_mib(),
                            before.setting.size_mib()
                        )))
                    } else {
                        Ok(())
                    }
                });
                match rb_status {
                    Ok(()) => Err(DomainError::Unsupported(format!(
                        "{err} (ROLLBACK=VERIFIED -> {} MiB)",
                        before.setting.size_mib()
                    ))),
                    Err(rb_err) => Err(DomainError::Unsupported(format!(
                        "{err} (ROLLBACK=FAILED: {rb_err})"
                    ))),
                }
            }
        }
    }
}
