use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use blueprint_domain::maintenance::{
    detect_secret, infopc_semantically_equal, parse_clean_pc_args, parse_info_pc_args,
    render_infopc_system_guide_md, tilde_path, CleanPcMode, InfoPcOptions,
};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, FileSystem, LogPort};

use super::json::JsonVal;
use super::logging::{default_os_logs_dir, prune_past_os_logs, today_local_ymd, FileLogAdapter};
use super::posix::{is_tty_stdin_stdout, run_inline_menu};

const CO_AUTHOR_TRAILER: &str =
    "Co-authored-by: Enliani <349168006+enliani01@users.noreply.github.com>";

fn fmt_bytes(bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const KIB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.2} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            total = total.saturating_add(dir_size_bytes(&entry.path()));
        }
    }
    total
}

fn clear_dir_contents(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut freed = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        let size = dir_size_bytes(&p);
        let removed = if p.is_dir() && !p.is_symlink() {
            fs::remove_dir_all(&p).is_ok()
        } else {
            fs::remove_file(&p).is_ok()
        };
        if removed {
            freed = freed.saturating_add(size);
        }
    }
    freed
}

fn atomic_write(path: &Path, content: &str) -> DomainResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("tmp");
    let tmp = path.with_file_name(format!(".{name}.tmp"));
    fs::write(&tmp, content)
        .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
    fs::rename(&tmp, path)
        .map_err(|e| DomainError::Io(format!("rename {}: {e}", path.display())))?;
    Ok(())
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn root_avail_bytes<R: CommandRunner>(runner: &R) -> u64 {
    runner
        .run("df", &["--output=avail", "-B1", "/"])
        .ok()
        .filter(|o| o.success())
        .and_then(|o| o.stdout.lines().nth(1).and_then(|l| l.trim().parse().ok()))
        .unwrap_or(0)
}

fn program_in_path(program: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    for dir in env::split_paths(&path_var) {
        if dir.join(program).is_file() {
            return true;
        }
    }
    false
}

fn unit_active<R: CommandRunner>(runner: &R, user: bool, unit: &str) -> String {
    let args: Vec<&str> = if user {
        vec!["--user", "is-active", unit]
    } else {
        vec!["is-active", unit]
    };
    runner
        .run("systemctl", &args)
        .map(|o| {
            let s = o.stdout.trim();
            if s.is_empty() { "inactive" } else { s }.to_string()
        })
        .unwrap_or_else(|_| "unavailable".into())
}

fn timestamp_human<R: CommandRunner>(runner: &R) -> String {
    runner
        .run("date", &["+%Y-%m-%d %H:%M:%S %Z"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

fn format_uptime_id() -> (String, String) {
    let Ok(raw) = fs::read_to_string("/proc/uptime") else {
        return ("n/a".into(), "0".into());
    };
    let raw_secs = raw.split_whitespace().next().unwrap_or("0").to_string();
    let total_mins = (raw_secs.parse::<f64>().unwrap_or(0.0) / 60.0) as u64;
    let days = total_mins / 1440;
    let hours = (total_mins / 60) % 24;
    let mins = total_mins % 60;
    let human = if days > 0 {
        format!("{days} hari {hours} jam {mins} menit")
    } else if hours > 0 {
        format!("{hours} jam {mins} menit")
    } else {
        format!("{mins} menit")
    };
    (human, raw_secs)
}

fn fmt_id_dec1(val: f64) -> String {
    format!("{val:.1}").replace('.', ",")
}

fn fmt_id_dec2(val: f64) -> String {
    format!("{val:.2}").replace('.', ",")
}

fn kv_row(label: &str, value: &str) -> String {
    format!("  {label:<30} → {value}\n")
}

fn indented_block(raw: &str) -> String {
    let mut out = String::new();
    let trimmed = raw.trim_end();
    if trimmed.is_empty() {
        out.push_str("  (kosong)\n");
        return out;
    }
    for line in trimmed.lines() {
        out.push_str("  ");
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn probe_raw<R: CommandRunner>(runner: &R, program: &str, args: &[&str]) -> String {
    match runner.run(program, args) {
        Ok(o) => {
            if program == "pacman"
                && args == ["-Qu"]
                && o.status_code == Some(1)
                && o.stdout.trim().is_empty()
                && o.stderr.trim().is_empty()
            {
                return "0 update (database lokal terakhir)".to_string();
            }
            let stdout = o.stdout.trim().to_string();
            if o.success() {
                if stdout.is_empty() {
                    "(kosong)".to_string()
                } else {
                    stdout
                }
            } else {
                let err_snip: String = o.stderr.trim().chars().take(250).collect();
                if stdout.is_empty() {
                    format!("PARTIAL/UNAVAILABLE: {err_snip}")
                } else {
                    format!("{stdout}\nPARTIAL/UNAVAILABLE: {err_snip}")
                }
            }
        }
        Err(e) => {
            let snip: String = e.to_string().chars().take(200).collect();
            format!("UNAVAILABLE: {snip}")
        }
    }
}

#[derive(Debug, Clone)]
struct BatteryInfo {
    name: String,
    percent: Option<u64>,
    status: String,
    ac_connected: Option<bool>,
    energy_wh: Option<f64>,
    full_wh: Option<f64>,
    design_wh: Option<f64>,
    health_percent: Option<f64>,
    watts: Option<f64>,
    hours_remaining: Option<f64>,
    charge_limit_percent: Option<u64>,
    cycles: Option<u64>,
}

fn read_u64_file(path: &Path) -> Option<u64> {
    read_trimmed(path)?.parse::<u64>().ok()
}

fn read_battery_info() -> Option<BatteryInfo> {
    let base = Path::new("/sys/class/power_supply");
    let entries = fs::read_dir(base).ok()?;
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();

    let mut battery_dir: Option<PathBuf> = None;
    let mut online_vals: Vec<u64> = Vec::new();
    for dir in &dirs {
        let kind = read_trimmed(&dir.join("type")).unwrap_or_default();
        if kind == "Battery" {
            if battery_dir.is_none() {
                battery_dir = Some(dir.clone());
            }
        } else if let Some(val) = read_u64_file(&dir.join("online")) {
            online_vals.push(val);
        }
    }
    let path = battery_dir?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("BAT0")
        .to_string();

    let voltage_uv = read_u64_file(&path.join("voltage_now"));
    let read_energy_uwh = |energy_file: &str, charge_file: &str| -> Option<f64> {
        if let Some(uwh) = read_u64_file(&path.join(energy_file)) {
            Some(uwh as f64 / 1_000_000.0)
        } else if let (Some(uah), Some(uv)) = (read_u64_file(&path.join(charge_file)), voltage_uv) {
            Some((uah as f64 * uv as f64) / 1_000_000_000_000.0)
        } else {
            None
        }
    };

    let energy_wh = read_energy_uwh("energy_now", "charge_now");
    let full_wh = read_energy_uwh("energy_full", "charge_full");
    let design_wh = read_energy_uwh("energy_full_design", "charge_full_design");
    let health_percent = match (full_wh, design_wh) {
        (Some(f), Some(d)) if d > 0.0 => Some(f / d * 100.0),
        _ => None,
    };

    let watts = if let Some(uw) = read_u64_file(&path.join("power_now")) {
        Some(uw as f64 / 1_000_000.0)
    } else if let (Some(ua), Some(uv)) = (read_u64_file(&path.join("current_now")), voltage_uv) {
        Some((ua as f64 * uv as f64) / 1_000_000_000_000.0)
    } else {
        None
    };

    let status = read_trimmed(&path.join("status")).unwrap_or_else(|| "Unknown".into());
    let hours_remaining = match (energy_wh, watts) {
        (Some(e), Some(w)) if status == "Discharging" && w > 0.1 => Some(e / w),
        _ => None,
    };

    Some(BatteryInfo {
        name,
        percent: read_u64_file(&path.join("capacity")),
        status,
        ac_connected: if online_vals.is_empty() {
            None
        } else {
            Some(online_vals.iter().any(|&v| v > 0))
        },
        energy_wh,
        full_wh,
        design_wh,
        health_percent,
        watts,
        hours_remaining,
        charge_limit_percent: read_u64_file(&path.join("charge_control_end_threshold")),
        cycles: read_u64_file(&path.join("cycle_count")),
    })
}

fn format_battery_human(bat: Option<&BatteryInfo>) -> (String, Option<String>, Option<String>) {
    let Some(b) = bat else {
        return ("belum dapat dibaca".into(), None, None);
    };
    let mut main = match b.percent {
        Some(p) => format!("{p}%"),
        None => "persentase belum terbaca".into(),
    };
    let mut limit_noted = false;
    match b.status.as_str() {
        "Charging" => main.push_str(" · sedang mengisi daya"),
        "Discharging" => main.push_str(" · memakai baterai"),
        _ if b.ac_connected == Some(true) => {
            if b.status == "Not charging"
                && b.charge_limit_percent
                    .zip(b.percent)
                    .map(|(lim, pct)| pct >= lim)
                    .unwrap_or(false)
            {
                main.push_str(&format!(
                    " · listrik tersambung, berhenti pada batas {}%",
                    b.charge_limit_percent.unwrap_or(100)
                ));
                limit_noted = true;
            } else {
                main.push_str(" · listrik tersambung, tidak sedang mengisi");
            }
        }
        "Full" => main.push_str(" · penuh"),
        "Not charging" => main.push_str(" · tidak sedang mengisi"),
        other => main.push_str(&format!(" · {other}")),
    }
    if !limit_noted {
        if let Some(lim) = b.charge_limit_percent {
            main.push_str(&format!(" · batas isi {lim}%"));
        }
    }
    if let Some(cyc) = b.cycles {
        main.push_str(&format!(" · siklus {cyc}"));
    }

    let health = match (b.health_percent, b.full_wh, b.design_wh) {
        (Some(hp), Some(fw), Some(dw)) => Some(format!(
            "{}% dari desain · {} / {} Wh",
            fmt_id_dec1(hp),
            fmt_id_dec1(fw),
            fmt_id_dec1(dw)
        )),
        _ => None,
    };

    let duration = b.hours_remaining.map(|hrs| {
        let mins = (hrs * 60.0).round() as u64;
        let w_note = b
            .watts
            .map(|w| format!(" ({} W)", fmt_id_dec1(w)))
            .unwrap_or_default();
        format!(
            "{} jam {} menit pada pemakaian saat ini{w_note}",
            mins / 60,
            mins % 60
        )
    });

    (main, health, duration)
}

fn root_disk_human<R: CommandRunner>(runner: &R) -> String {
    let Ok(o) = runner.run("df", &["-B1", "--output=size,used,avail,pcent", "/"]) else {
        return "n/a".into();
    };
    if !o.success() {
        return "n/a".into();
    }
    let Some(line) = o.stdout.lines().nth(1) else {
        return "n/a".into();
    };
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 4 {
        return line.trim().to_string();
    }
    match (
        cols[0].parse::<u64>(),
        cols[1].parse::<u64>(),
        cols[2].parse::<u64>(),
    ) {
        (Ok(total), Ok(used), Ok(avail)) => format!(
            "{} terpakai dari {} · ruang kosong {} ({})",
            fmt_bytes(used),
            fmt_bytes(total),
            fmt_bytes(avail),
            cols[3]
        ),
        _ => line.trim().to_string(),
    }
}

fn cpu_model_and_cores() -> (String, usize) {
    let Ok(raw) = fs::read_to_string("/proc/cpuinfo") else {
        return ("unknown".into(), 0);
    };
    let mut model = String::from("unknown");
    let mut cores = 0usize;
    for line in raw.lines() {
        if line.starts_with("processor") {
            cores += 1;
        } else if model == "unknown" && line.starts_with("model name") {
            if let Some((_, rhs)) = line.split_once(':') {
                model = rhs.trim().to_string();
            }
        }
    }
    (model, cores)
}

fn read_epp_summary() -> String {
    let dir = Path::new("/sys/devices/system/cpu/cpufreq");
    let Ok(entries) = fs::read_dir(dir) else {
        return "n/a".into();
    };
    let mut vals = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("policy") {
            if let Some(v) = read_trimmed(&entry.path().join("energy_performance_preference")) {
                vals.push(v);
            }
        }
    }
    if vals.is_empty() {
        return "n/a".into();
    }
    let first = &vals[0];
    if vals.iter().all(|v| v == first) {
        format!("{first} ({} policies)", vals.len())
    } else {
        format!("MIXED ({} policies)", vals.len())
    }
}

fn memory_summary() -> (String, String, String) {
    let Ok(raw) = fs::read_to_string("/proc/meminfo") else {
        return ("n/a".into(), "n/a".into(), "n/a".into());
    };
    let grab = |prefix: &str| -> u64 {
        raw.lines()
            .find_map(|l| l.strip_prefix(prefix))
            .and_then(|r| r.split_whitespace().next())
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(0)
            * 1024
    };
    let total = grab("MemTotal:");
    let avail = grab("MemAvailable:");
    let used = total.saturating_sub(avail);
    let swap_total = grab("SwapTotal:");
    let swap_free = grab("SwapFree:");
    let swap_used = swap_total.saturating_sub(swap_free);
    let zram_tag = read_zram_tag();
    let swap_str = if swap_total > 0 {
        match zram_tag {
            Some(ref tag) => format!("{} / {} ({tag})", fmt_bytes(swap_used), fmt_bytes(swap_total)),
            None => format!("{} / {}", fmt_bytes(swap_used), fmt_bytes(swap_total)),
        }
    } else {
        "none".into()
    };
    (
        format!("{} / {}", fmt_bytes(used), fmt_bytes(total)),
        fmt_bytes(avail),
        swap_str,
    )
}

fn read_zram_tag() -> Option<String> {
    let disksize = fs::read_to_string("/sys/block/zram0/disksize")
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    if disksize == 0 {
        return None;
    }
    let algo = fs::read_to_string("/sys/block/zram0/comp_algorithm")
        .ok()
        .and_then(|s| {
            s.split_whitespace()
                .find(|t| t.starts_with('[') && t.ends_with(']'))
                .map(|t| t.trim_matches(['[', ']']).to_string())
        })
        .unwrap_or_else(|| "zram".into());
    Some(format!("zram0 {algo}"))
}

fn read_gpu_vram_summary() -> String {
    let Ok(entries) = fs::read_dir("/sys/class/drm") else {
        return "n/a".into();
    };
    let mut cards: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("card") && !name.contains('-')
        })
        .collect();
    cards.sort();
    for card in cards {
        let dev = card.join("device");
        let Ok(total_raw) = fs::read_to_string(dev.join("mem_info_vram_total")) else {
            continue;
        };
        let Ok(total_bytes) = total_raw.trim().parse::<u64>() else {
            continue;
        };
        let total_mib = total_bytes / (1024 * 1024);
        let used_mib = fs::read_to_string(dev.join("mem_info_vram_used"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .map(|b| b / (1024 * 1024));
        let gtt_bytes = fs::read_to_string(dev.join("mem_info_gtt_total"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        let uma_idx = fs::read_to_string(dev.join("uma/carveout"))
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok());

        let mut parts = vec![format!("{total_mib} MiB aktif")];
        if let Some(used) = used_mib {
            parts.push(format!("terpakai {used} MiB"));
        }
        if let Some(idx) = uma_idx {
            if let Some(preset) = blueprint_domain::power::VramPreset::from_kernel_index(idx) {
                let state = if u64::from(preset.size_mib()) == total_mib {
                    "MATCH"
                } else {
                    "PENDING REBOOT"
                };
                parts.push(format!(
                    "firmware preset {}/{} MiB ({state})",
                    preset.user_num(),
                    preset.size_mib()
                ));
            }
        }
        if let Some(gtt) = gtt_bytes {
            parts.push(format!("GTT {}", fmt_bytes(gtt)));
        }
        parts.push("manual via vram".into());
        return parts.join(" · ");
    }
    "n/a".into()
}

struct SecuritySummary {
    disk_crypt: String,
    secure_boot: String,
    firewall: String,
    ssh: String,
    howdy: String,
}

fn read_security_summary<R: CommandRunner>(runner: &R) -> SecuritySummary {
    let root_src = runner
        .run("findmnt", &["-no", "SOURCE", "/"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_default();
    let disk_crypt = if root_src.starts_with("/dev/mapper/") {
        format!("LUKS aktif ({root_src})")
    } else if !root_src.is_empty() {
        format!("non-LUKS ({root_src})")
    } else {
        "n/a".into()
    };

    let secure_boot =
        fs::read("/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c")
            .ok()
            .and_then(|bytes| bytes.last().copied())
            .map(|b| {
                if b == 1 {
                    "ON".to_string()
                } else {
                    "OFF (nonaktif di BIOS)".to_string()
                }
            })
            .unwrap_or_else(|| "n/a".into());

    let unit_active = |unit: &str| -> bool {
        runner
            .run("systemctl", &["is-active", "--quiet", unit])
            .map(|o| o.success())
            .unwrap_or(false)
    };
    let host_fw = if unit_active("arch-host-firewall.service") {
        "aktif (nft arch_host)"
    } else if unit_active("nftables.service") {
        "aktif (nftables)"
    } else if unit_active("ufw.service") {
        "aktif (ufw)"
    } else if unit_active("firewalld.service") {
        "aktif (firewalld)"
    } else {
        "nonaktif"
    };
    let guest_fw = if unit_active("arch-guest-firewall.service") {
        "aktif (nft arch_guest)"
    } else {
        "nonaktif"
    };
    let firewall = format!("host: {host_fw} · guest: {guest_fw}");

    let ssh = if unit_active("sshd.service") {
        let mut listen: Option<String> = None;
        let mut no_pass = false;
        let mut pubkey_only = false;
        if let Ok(entries) = fs::read_dir("/etc/ssh/sshd_config.d") {
            let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            files.sort();
            for p in files {
                if let Ok(txt) = fs::read_to_string(p) {
                    for line in txt.lines() {
                        let t = line.trim();
                        if t.is_empty() || t.starts_with('#') {
                            continue;
                        }
                        if let Some(addr) = t.strip_prefix("ListenAddress ") {
                            if listen.is_none() {
                                listen = Some(addr.trim().to_string());
                            }
                        } else if t.eq_ignore_ascii_case("PasswordAuthentication no") {
                            no_pass = true;
                        } else if t.eq_ignore_ascii_case("AuthenticationMethods publickey") {
                            pubkey_only = true;
                        }
                    }
                }
            }
        }
        let mut detail = Vec::new();
        if let Some(addr) = listen {
            detail.push(addr);
        }
        if pubkey_only || no_pass {
            detail.push("pubkey-only".into());
        }
        if detail.is_empty() {
            "aktif".into()
        } else {
            format!("aktif ({})", detail.join(" · "))
        }
    } else {
        "nonaktif".into()
    };

    let howdy = match fs::read_to_string("/etc/howdy/config.ini") {
        Ok(cfg) => {
            if blueprint_domain::security::is_howdy_disabled(&cfg) {
                "OFF (disabled · password-only)".into()
            } else {
                "ON (IR face scan · login/sudo/browser-auth)".into()
            }
        }
        Err(_) => "n/a".into(),
    };

    SecuritySummary {
        disk_crypt,
        secure_boot,
        firewall,
        ssh,
        howdy,
    }
}

fn read_idle_conf(home: &Path) -> (u32, u32) {
    let path = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("arch-blueprint/power-idle.conf");
    let mut off = 3u32;
    let mut suspend = 30u32;
    if let Ok(raw) = fs::read_to_string(path) {
        for line in raw.lines() {
            if let Some((k, v)) = line.trim().split_once('=') {
                if k == "OFF_MINUTES" {
                    if let Ok(n) = v.parse() {
                        off = n;
                    }
                } else if k == "SUSPEND_MINUTES" {
                    if let Ok(n) = v.parse() {
                        suspend = n;
                    }
                }
            }
        }
    }
    (off, suspend)
}

struct InfoPcExecution {
    rendered: String,
    report_status: String,
}

fn run_info_pc_internal<R: CommandRunner, F: FileSystem>(
    runner: &R,
    fs_port: &F,
    repo_root: Option<&Path>,
    opts: InfoPcOptions,
) -> DomainResult<InfoPcExecution> {
    let home = fs_port
        .home_dir()
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let home_str = home.to_string_lossy().into_owned();

    let hostname =
        read_trimmed(Path::new("/proc/sys/kernel/hostname")).unwrap_or_else(|| "unknown".into());
    let kernel = runner
        .run("uname", &["-r"])
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|_| "unknown".into());
    let arch = runner
        .run("uname", &["-m"])
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|_| "unknown".into());
    let (uptime_human, uptime_secs) = format_uptime_id();
    let loadavg = read_trimmed(Path::new("/proc/loadavg"))
        .map(|s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| "n/a".into());
    let (cpu_model, cpu_cores) = cpu_model_and_cores();
    let epp = read_epp_summary();
    let thermal = read_trimmed(Path::new("/sys/firmware/acpi/platform_profile"))
        .unwrap_or_else(|| "n/a".into());

    let battery = read_battery_info();
    let (bat_summary, bat_health, bat_duration) = format_battery_human(battery.as_ref());
    let (idle_off, idle_suspend) = read_idle_conf(&home);

    let (mem_used_total, mem_avail, swap_str) = memory_summary();
    let vram_summary = read_gpu_vram_summary();
    let security = read_security_summary(runner);
    let root_disk_summary = root_disk_human(runner);
    let boot_df = runner
        .run("df", &["-h", "--output=source,size,used,avail,pcent", "/boot"])
        .ok()
        .and_then(|o| o.stdout.lines().nth(1).map(|l| l.trim().to_string()))
        .unwrap_or_else(|| "n/a".into());

    // Raw hardware & subsystem probes (full parity with original info pc).
    let lscpu_raw = probe_raw(runner, "lscpu", &[]);
    let free_raw = probe_raw(runner, "free", &["-h"]);
    let lsblk_raw = probe_raw(
        runner,
        "lsblk",
        &["-o", "NAME,TYPE,SIZE,FSTYPE,MOUNTPOINTS,MODEL"],
    );
    let df_raw = probe_raw(runner, "df", &["-hT", &home_str, "/boot"]);
    let lspci_raw = probe_raw(runner, "lspci", &[]);
    let lsusb_raw = probe_raw(runner, "lsusb", &[]);
    let nmcli_dev_raw = probe_raw(runner, "nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "device"]);
    let ip_brief = probe_raw(runner, "ip", &["-br", "addr"]);
    let wpctl_status_raw = probe_raw(runner, "wpctl", &["status"]);
    let sensors_raw = probe_raw(runner, "sensors", &[]);

    let backlight = runner
        .run("brightnessctl", &["-d", "amdgpu_bl1", "info"])
        .ok()
        .and_then(|o| {
            o.stdout
                .lines()
                .find(|l| l.contains("Current brightness"))
                .map(|l| l.trim().to_string())
        })
        .unwrap_or_else(|| "n/a".into());
    let volume = runner
        .run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|| "n/a".into());
    let mic_vol = runner
        .run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|| "n/a".into());

    let wifi_radio = runner
        .run("nmcli", &["-t", "-f", "WIFI", "general"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|| "n/a".into());
    let active_conns_raw = runner
        .run("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show", "--active"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout)
        .unwrap_or_default();
    let wifi_conn = if active_conns_raw.is_empty() {
        "n/a".to_string()
    } else {
        blueprint_domain::network::parse_active_wifi_connection(&active_conns_raw)
    };
    let vpn_state = if active_conns_raw.is_empty() {
        "n/a"
    } else if active_conns_raw
        .lines()
        .any(|l| l == "proton-wg:wireguard")
    {
        "ON"
    } else {
        "OFF"
    };
    let bt_powered = runner
        .run("bluetoothctl", &["show"])
        .ok()
        .and_then(|o| {
            o.stdout
                .lines()
                .find(|l| l.contains("Powered:"))
                .map(|l| l.trim().to_string())
        })
        .unwrap_or_else(|| "n/a".into());

    // Single `pacman -Q` call supplies total count, kernel versions, and python-dlib.
    let installed_pkgs_raw = probe_raw(runner, "pacman", &["-Q"]);
    let mut installed_pkg_map: BTreeMap<String, String> = BTreeMap::new();
    for line in installed_pkgs_raw.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(name), Some(ver), None) = (parts.next(), parts.next(), parts.next()) {
            installed_pkg_map.insert(name.to_string(), ver.to_string());
        }
    }
    let pkgs_total = installed_pkg_map.len();
    let count_lines = |prog: &str, a: &[&str]| -> usize {
        runner
            .run(prog, a)
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0)
    };
    let pkgs_explicit = count_lines("pacman", &["-Qe"]);
    let pkgs_foreign = count_lines("pacman", &["-Qm"]);
    let orphan_list: Vec<String> = runner
        .run("pacman", &["-Qdtq"])
        .ok()
        .filter(|o| o.success())
        .map(|o| {
            o.stdout
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let updates_local_raw = probe_raw(runner, "pacman", &["-Qu"]);
    let updates_summary = if updates_local_raw.starts_with("0 update")
        || updates_local_raw.starts_with("PARTIAL/")
        || updates_local_raw.starts_with("UNAVAILABLE:")
    {
        updates_local_raw.clone()
    } else {
        let n = updates_local_raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .count();
        format!("{n} paket tersedia (database lokal terakhir)")
    };

    let kernel_installed = match (
        installed_pkg_map.get("linux"),
        installed_pkg_map.get("linux-lts"),
    ) {
        (Some(main_k), Some(lts_k)) => format!("{main_k} (utama) · {lts_k} (LTS)"),
        (Some(main_k), None) => format!("{main_k} (utama)"),
        (None, Some(lts_k)) => format!("{lts_k} (LTS)"),
        (None, None) => "n/a".into(),
    };
    let dlib_ver = installed_pkg_map
        .get("python-dlib")
        .map(|v| format!("python-dlib {v}"))
        .unwrap_or_else(|| "absent".into());
    let cuda_absent = !installed_pkg_map.contains_key("python-dlib-cuda");

    let failed_sys_raw = probe_raw(runner, "systemctl", &["--failed", "--no-pager"]);
    let failed_user_raw = probe_raw(runner, "systemctl", &["--user", "--failed", "--no-pager"]);
    let failed_sys_count = runner
        .run("systemctl", &["--failed", "--no-legend", "--plain", "--no-pager"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    let failed_user_count = runner
        .run(
            "systemctl",
            &["--user", "--failed", "--no-legend", "--plain", "--no-pager"],
        )
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);

    let pc_mode = read_trimmed(
        &env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("arch-blueprint/pc-mode"),
    )
    .unwrap_or_else(|| "ai".into());

    let (git_branch, git_head_short, git_status_raw, git_dirty) =
        if let Some(root) = repo_root {
            let s = root.to_string_lossy().into_owned();
            let br = runner
                .run("git", &["-C", &s, "rev-parse", "--abbrev-ref", "HEAD"])
                .ok()
                .filter(|o| o.success())
                .map(|o| o.stdout.trim().to_string())
                .unwrap_or_else(|| "unknown".into());
            let short = runner
                .run("git", &["-C", &s, "rev-parse", "--short", "HEAD"])
                .ok()
                .filter(|o| o.success())
                .map(|o| o.stdout.trim().to_string())
                .unwrap_or_else(|| "unknown".into());
            let st_raw = probe_raw(runner, "git", &["-C", &s, "status", "--short", "--branch"]);
            let dirty = runner
                .run("git", &["-C", &s, "status", "--porcelain"])
                .ok()
                .filter(|o| o.success())
                .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
                .unwrap_or(0);
            (br, short, st_raw, dirty)
        } else {
            (
                "unknown".into(),
                "unknown".into(),
                "UNAVAILABLE: repo root tidak ditemukan".into(),
                0,
            )
        };

    let services_spec = [
        ("blueprint-copilot.service", true),
        ("blueprint-lock.service", true),
        ("blueprint-oled-shift.service", true),
        ("blueprint-media.service", true),
        ("drive-sync.timer", true),
        ("drive-sync-watch.service", true),
        ("NetworkManager.service", false),
        ("bluetooth.service", false),
        ("vaultwarden-backup.path", false),
        ("mariadb.service", false),
        ("nginx.service", false),
        ("php-fpm.service", false),
    ];
    let mut service_states: Vec<(&'static str, &'static str, String)> =
        Vec::with_capacity(services_spec.len());
    for (unit, is_user) in services_spec {
        let scope = if is_user { "user" } else { "system" };
        let st = unit_active(runner, is_user, unit);
        service_states.push((unit, scope, st));
    }
    let copilot_active = service_states
        .iter()
        .find(|(u, _, _)| *u == "blueprint-copilot.service")
        .map(|(_, _, st)| st == "active")
        .unwrap_or(false);

    let features_raw = if opts.features || opts.full {
        let pc_health = probe_raw(runner, "pc-health", &[]);
        let media_st = probe_raw(runner, "media", &["status"]);
        let cam_st = probe_raw(runner, "zenbook-camera", &["status"]);
        Some(format!(
            "[pc-health]\n{pc_health}\n\n[media status]\n{media_st}\n\n[zenbook-camera status]\n{cam_st}"
        ))
    } else {
        None
    };

    let ts = timestamp_human(runner);
    let orphans_str = if orphan_list.is_empty() {
        "0 (bersih)".to_string()
    } else {
        format!("{} ({})", orphan_list.len(), orphan_list.join(", "))
    };
    let git_dirty_desc = if git_dirty == 0 {
        "bersih (dirty=0)".to_string()
    } else {
        format!("dirty={git_dirty} perubahan lokal")
    };

    let os_logs_dir = default_os_logs_dir(&home);
    let _ = FileLogAdapter::with_dir(os_logs_dir.clone()).sync_system_errors();
    let os_logs_tilde = tilde_path(&os_logs_dir.join("today.log").to_string_lossy(), &home_str);

    let docs_dir = home.join("documents");
    let md_path = docs_dir.join("infopc.md");
    let md_tilde = tilde_path(&md_path.to_string_lossy(), &home_str);
    let guide_md_path = docs_dir.join("infopc-sistem.md");
    let guide_md_tilde = tilde_path(&guide_md_path.to_string_lossy(), &home_str);
    let bin_tilde = tilde_path(&home.join(".local/bin/blueprint").to_string_lossy(), &home_str);

    // Replace raw `/home/<user>` occurrences with `~` for clean tilde paths inside `.md` & output.
    let tilde_scrub = |s: &str| -> String {
        let trimmed = home_str.trim_end_matches('/');
        if trimmed.is_empty() {
            s.to_string()
        } else {
            s.replace(trimmed, "~")
        }
    };

    let bat_raw_text = match &battery {
        Some(b) => {
            let ac_txt = match b.ac_connected {
                Some(true) => "tersambung",
                Some(false) => "tidak tersambung",
                None => "n/a",
            };
            let energy_txt = match (b.energy_wh, b.full_wh, b.design_wh, b.health_percent) {
                (Some(e), Some(f), Some(d), Some(h)) => format!(
                    "{} Wh sekarang · {} Wh penuh · {} Wh desain ({}%)",
                    fmt_id_dec1(e),
                    fmt_id_dec1(f),
                    fmt_id_dec1(d),
                    fmt_id_dec1(h)
                ),
                _ => "n/a".into(),
            };
            let watts_txt = b
                .watts
                .map(|w| format!("{} W", fmt_id_dec2(w)))
                .unwrap_or_else(|| "n/a".into());
            let pct_txt = b
                .percent
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "n/a".into());
            let lim_txt = b
                .charge_limit_percent
                .map(|l| format!("{l}%"))
                .unwrap_or_else(|| "n/a".into());
            let cyc_txt = b
                .cycles
                .map(|c| c.to_string())
                .unwrap_or_else(|| "n/a".into());
            format!(
                "Device      : {}\nStatus / AC : {} · AC={ac_txt}\nKapasitas   : {pct_txt} · limit {lim_txt} · siklus {cyc_txt}\nEnergi      : {energy_txt}\nDaya        : {watts_txt}",
                b.name, b.status
            )
        }
        None => "Baterai belum terdeteksi di /sys/class/power_supply".into(),
    };

    let mut svc_md_rows = String::new();
    for (unit, scope, st) in &service_states {
        svc_md_rows.push_str(&format!("| `{unit}` | {scope} | `{st}` |\n"));
    }

    let durasi_md_row = bat_duration
        .as_deref()
        .map(|d| format!("| Perkiraan Durasi | {d} |\n"))
        .unwrap_or_default();
    let health_md_row = bat_health
        .as_deref()
        .map(|h| format!("| Kapasitas Baterai | {h} |\n"))
        .unwrap_or_default();
    let features_md_block = features_raw
        .as_deref()
        .map(|f| format!("\n### Fitur Aktif\n\n```text\n{}\n```\n", tilde_scrub(f)))
        .unwrap_or_default();

    let md = format!(
        "# Info PC — {hostname}\n\n\
> Diperbarui: {ts} · Mesin: **Arch Blueprint Rust Engine** (`{bin_tilde}`) · Log: `{os_logs_tilde}`\n\n\
## Ringkasan PC\n\n\
| Komponen | Nilai |\n\
| --- | --- |\n\
| Hostname | `{hostname}` |\n\
| Kernel Aktif | `{kernel}` ({arch}) |\n\
| Kernel Terpasang | `{kernel_installed}` |\n\
| Prosesor | {cpu_model} ({cpu_cores} thread) |\n\
| CPU EPP | `{epp}` |\n\
| Thermal Profile | `{thermal}` |\n\
| Lama Menyala / Load | {uptime_human} (load `{loadavg}`) |\n\
| Mode PC / Copilot | `{pc_mode}` · Copilot: {} |\n\
| Baterai | {bat_summary} |\n\
{health_md_row}\
{durasi_md_row}\
| Idle Layar / Suspend | `{idle_off}m` / `{idle_suspend}m` |\n\
| RAM | **{mem_used_total}** (tersedia `{mem_avail}`) |\n\
| Swap | `{swap_str}` |\n\
| VRAM GPU | `{vram_summary}` |\n\
| Penyimpanan `/` | {root_disk_summary} |\n\
| Partisi `/boot` | `{boot_df}` |\n\
| Backlight | `{backlight}` |\n\
| Output Audio / Mic | `{volume}` · `{mic_vol}` |\n\
| Wi-Fi / VPN | `{wifi_radio}` (`{wifi_conn}`) · VPN `{vpn_state}` |\n\
| Bluetooth | `{bt_powered}` |\n\
| Enkripsi Disk | `{}` |\n\
| Secure Boot | `{}` |\n\
| Firewall | `{}` |\n\
| SSH | `{}` |\n\
| Howdy (Face) | `{}` |\n\
| Paket Terpasang | **{pkgs_total}** total (`{pkgs_explicit}` explicit · `{pkgs_foreign}` AUR · `{}` orphan) |\n\
| Update Lokal | {updates_summary} |\n\
| `python-dlib` (CPU-only) | `{dlib_ver}` (tanpa CUDA: `{cuda_absent}`) |\n\
| Layanan Bermasalah | sistem `{failed_sys_count}`, pengguna `{failed_user_count}` |\n\
| Blueprint Git | `{git_branch}` @ `{git_head_short}` ({git_dirty_desc}) |\n\n\
## Status Layanan Inti\n\n\
| Unit | Scope | Status |\n\
| --- | --- | --- |\n\
{svc_md_rows}\n\
## Data Teknis (Mentah)\n\n\
### Baterai (sysfs)\n\n\
```text\n{bat_raw_text}\n```\n\n\
### CPU (lscpu)\n\n\
```text\n{}\n```\n\n\
### Memori (free -h)\n\n\
```text\n{}\n```\n\n\
### Penyimpanan (lsblk)\n\n\
```text\n{}\n```\n\n\
### Filesystem (df -hT)\n\n\
```text\n{}\n```\n\n\
### GPU & Perangkat PCI (lspci)\n\n\
```text\n{}\n```\n\n\
### Perangkat USB (lsusb)\n\n\
```text\n{}\n```\n\n\
### Jaringan (nmcli & ip)\n\n\
```text\n{}\n\n{}\n```\n\n\
### Audio (wpctl status)\n\n\
```text\n{}\n```\n\n\
### Sensor (sensors)\n\n\
```text\n{}\n```\n\n\
### Layanan Bermasalah (systemd)\n\n\
```text\n[system]\n{}\n\n[user]\n{}\n```\n\n\
### Paket & Update Lokal\n\n\
```text\nTotal paket   : {pkgs_total} (explicit {pkgs_explicit}, AUR {pkgs_foreign})\nOrphan        : {orphans_str}\nUpdate lokal  :\n{}\n```\n\n\
### Blueprint (Git)\n\n\
```text\nBranch / Commit : {git_branch} @ {git_head_short}\n{}\n```\n\
{features_md_block}",
        if copilot_active { "aktif" } else { "tidak aktif" },
        security.disk_crypt,
        security.secure_boot,
        security.firewall,
        security.ssh,
        security.howdy,
        orphan_list.len(),
        tilde_scrub(&lscpu_raw),
        tilde_scrub(&free_raw),
        tilde_scrub(&lsblk_raw),
        tilde_scrub(&df_raw),
        tilde_scrub(&lspci_raw),
        tilde_scrub(&lsusb_raw),
        tilde_scrub(&nmcli_dev_raw),
        tilde_scrub(&ip_brief),
        tilde_scrub(&wpctl_status_raw),
        tilde_scrub(&sensors_raw),
        tilde_scrub(&failed_sys_raw),
        tilde_scrub(&failed_user_raw),
        tilde_scrub(&updates_local_raw),
        tilde_scrub(&git_status_raw),
    );

    let existing_md = fs::read_to_string(&md_path).ok();
    let needs_write = match &existing_md {
        Some(prev) => !infopc_semantically_equal(prev, &md),
        None => true,
    };
    let report_status = if needs_write {
        match atomic_write(&md_path, &md) {
            Ok(()) => "UPDATED".to_string(),
            Err(e) => format!("SKIPPED ({})", tilde_scrub(&e.to_string())),
        }
    } else {
        "UP_TO_DATE".to_string()
    };

    let guide_md = render_infopc_system_guide_md(
        &hostname,
        &ts,
        &bin_tilde,
        &os_logs_tilde,
        &md_tilde,
    );
    let existing_guide = fs::read_to_string(&guide_md_path).ok();
    let guide_needs_write = match &existing_guide {
        Some(prev) => !infopc_semantically_equal(prev, &guide_md),
        None => true,
    };
    let guide_status = if guide_needs_write {
        match atomic_write(&guide_md_path, &guide_md) {
            Ok(()) => "UPDATED".to_string(),
            Err(e) => format!("SKIPPED ({})", tilde_scrub(&e.to_string())),
        }
    } else {
        "UP_TO_DATE".to_string()
    };

    if opts.open {
        let _ = Command::new("xdg-open")
            .arg(&md_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    if opts.json {
        let mut root = BTreeMap::new();
        root.insert("time".into(), JsonVal::Str(ts));
        root.insert("hostname".into(), JsonVal::Str(hostname));
        root.insert("kernel".into(), JsonVal::Str(kernel));
        root.insert("kernel_installed".into(), JsonVal::Str(kernel_installed));
        root.insert("arch".into(), JsonVal::Str(arch));
        root.insert("uptime".into(), JsonVal::Str(uptime_human));
        root.insert("uptime_seconds".into(), JsonVal::Str(uptime_secs));
        root.insert("loadavg".into(), JsonVal::Str(loadavg));
        root.insert("pc_mode".into(), JsonVal::Str(pc_mode));
        root.insert("battery_summary".into(), JsonVal::Str(bat_summary));
        if let Some(h) = bat_health {
            root.insert("battery_health".into(), JsonVal::Str(h));
        }
        if let Some(d) = bat_duration {
            root.insert("battery_duration".into(), JsonVal::Str(d));
        }
        root.insert("battery_raw".into(), JsonVal::Str(bat_raw_text));
        root.insert("cpu_model".into(), JsonVal::Str(cpu_model));
        root.insert("cpu_cores".into(), JsonVal::Num(cpu_cores as f64));
        root.insert("cpu_epp".into(), JsonVal::Str(epp));
        root.insert("thermal_profile".into(), JsonVal::Str(thermal));
        root.insert("cpu".into(), JsonVal::Str(lscpu_raw));
        root.insert("memory".into(), JsonVal::Str(free_raw));
        root.insert("swap".into(), JsonVal::Str(swap_str.clone()));
        root.insert("vram_gpu".into(), JsonVal::Str(vram_summary.clone()));
        root.insert(
            "security_disk".into(),
            JsonVal::Str(security.disk_crypt.clone()),
        );
        root.insert(
            "security_secure_boot".into(),
            JsonVal::Str(security.secure_boot.clone()),
        );
        root.insert(
            "security_firewall".into(),
            JsonVal::Str(security.firewall.clone()),
        );
        root.insert("security_ssh".into(), JsonVal::Str(security.ssh.clone()));
        root.insert(
            "security_howdy".into(),
            JsonVal::Str(security.howdy.clone()),
        );
        root.insert("storage".into(), JsonVal::Str(tilde_scrub(&lsblk_raw)));
        root.insert("filesystems".into(), JsonVal::Str(tilde_scrub(&df_raw)));
        root.insert("gpu_devices".into(), JsonVal::Str(lspci_raw));
        root.insert("usb_devices".into(), JsonVal::Str(lsusb_raw));
        root.insert("network".into(), JsonVal::Str(nmcli_dev_raw));
        root.insert("ip_addr".into(), JsonVal::Str(ip_brief));
        root.insert("audio".into(), JsonVal::Str(wpctl_status_raw));
        root.insert("sensors".into(), JsonVal::Str(sensors_raw));
        root.insert("system_failed_units".into(), JsonVal::Str(failed_sys_raw));
        root.insert("user_failed_units".into(), JsonVal::Str(failed_user_raw));
        root.insert(
            "installed_packages_count".into(),
            JsonVal::Num(pkgs_total as f64),
        );
        root.insert(
            "updates_from_local_database".into(),
            JsonVal::Str(updates_local_raw),
        );
        root.insert(
            "orphan_packages".into(),
            JsonVal::Arr(orphan_list.into_iter().map(JsonVal::Str).collect()),
        );
        root.insert("blueprint_branch".into(), JsonVal::Str(git_branch));
        root.insert("blueprint_head".into(), JsonVal::Str(git_head_short));
        root.insert("blueprint_status".into(), JsonVal::Str(git_status_raw));
        root.insert("report_md".into(), JsonVal::Str(md_tilde));
        root.insert("report_sync".into(), JsonVal::Str(report_status.clone()));
        root.insert("system_guide_md".into(), JsonVal::Str(guide_md_tilde));
        root.insert("system_guide_sync".into(), JsonVal::Str(guide_status));
        root.insert("os_logs".into(), JsonVal::Str(os_logs_tilde));
        if let Some(feat) = features_raw {
            root.insert("features".into(), JsonVal::Str(feat));
        }
        if opts.full {
            root.insert(
                "installed_packages".into(),
                JsonVal::Str(installed_pkgs_raw),
            );
        }
        let mut rendered = JsonVal::Obj(root).to_pretty_json();
        rendered.push('\n');
        return Ok(InfoPcExecution {
            rendered,
            report_status,
        });
    }

    // Terminal output formatted in `helpme`'s clean, scannable style:
    // RINGKASAN PC (Indonesian human summary) + DATA TEKNIS (complete raw diagnostic blocks).
    let mut out = format!("RINGKASAN PC — {hostname}\n");

    out.push_str("\nSISTEM & HARDWARE\n");
    out.push_str(&kv_row("Host / Kernel", &format!("{hostname} · {kernel} ({arch})")));
    out.push_str(&kv_row("Kernel terpasang", &kernel_installed));
    out.push_str(&kv_row("Prosesor", &format!("{cpu_model} ({cpu_cores} thread)")));
    out.push_str(&kv_row("Daya CPU / Profil", &format!("{epp} · {thermal}")));
    out.push_str(&kv_row(
        "Lama menyala",
        &format!("{uptime_human} · load {loadavg}"),
    ));
    out.push_str(&kv_row(
        "Mode PC / Copilot",
        &format!(
            "{pc_mode} · Copilot: {}",
            if copilot_active {
                "pengendali shortcut aktif"
            } else {
                "belum aktif"
            }
        ),
    ));

    out.push_str("\nBATERAI & DAYA\n");
    out.push_str(&kv_row("Baterai", &bat_summary));
    if let Some(ref h) = bat_health {
        out.push_str(&kv_row("Kapasitas baterai", h));
    }
    if let Some(ref d) = bat_duration {
        out.push_str(&kv_row("Perkiraan durasi", d));
    }
    out.push_str(&kv_row(
        "Idle layar / suspend",
        &format!("{idle_off}m / {idle_suspend}m"),
    ));

    out.push_str("\nMEMORI & PENYIMPANAN\n");
    out.push_str(&kv_row(
        "RAM",
        &format!("{mem_used_total} · tersedia {mem_avail}"),
    ));
    out.push_str(&kv_row("Swap", &swap_str));
    out.push_str(&kv_row("VRAM GPU", &vram_summary));
    out.push_str(&kv_row("Penyimpanan (/)", &root_disk_summary));
    out.push_str(&kv_row("Partisi /boot", &boot_df));

    out.push_str("\nLAYAR, AUDIO & JARINGAN\n");
    out.push_str(&kv_row("Backlight", &backlight));
    out.push_str(&kv_row("Audio / Mic", &format!("{volume} · {mic_vol}")));
    out.push_str(&kv_row(
        "Wi-Fi / VPN",
        &format!("{wifi_radio} ({wifi_conn}) · VPN {vpn_state}"),
    ));
    out.push_str(&kv_row("Bluetooth", &bt_powered));

    out.push_str("\nKEAMANAN\n");
    out.push_str(&kv_row("Enkripsi disk", &security.disk_crypt));
    out.push_str(&kv_row("Secure Boot", &security.secure_boot));
    out.push_str(&kv_row("Firewall", &security.firewall));
    out.push_str(&kv_row("SSH", &security.ssh));
    out.push_str(&kv_row("Howdy (Face)", &security.howdy));

    out.push_str("\nPAKET, LAYANAN & BLUEPRINT\n");
    out.push_str(&kv_row(
        "Paket terpasang",
        &format!(
            "{pkgs_total} total · {pkgs_explicit} explicit · {pkgs_foreign} AUR · {} orphan",
            orphan_list.len()
        ),
    ));
    out.push_str(&kv_row("Update lokal", &updates_summary));
    out.push_str(&kv_row(
        "python-dlib (CPU-only)",
        &format!(
            "{dlib_ver} · {}",
            if cuda_absent {
                "tanpa CUDA"
            } else {
                "PERINGATAN: CUDA terpasang"
            }
        ),
    ));
    out.push_str(&kv_row(
        "Layanan bermasalah",
        &format!("sistem {failed_sys_count}, pengguna {failed_user_count}"),
    ));
    out.push_str(&kv_row(
        "Blueprint Git",
        &format!("{git_branch} @ {git_head_short} · {git_dirty_desc}"),
    ));

    out.push_str("\nLAPORAN & LOG\n");
    out.push_str(&kv_row(
        "Info teknis mesin (MD)",
        &format!("{md_tilde} ({report_status})"),
    ));
    out.push_str(&kv_row(
        "Info sistem & fitur (MD)",
        &format!("{guide_md_tilde} ({guide_status})"),
    ));
    out.push_str(&kv_row("Log OS hari ini", &os_logs_tilde));

    if opts.full {
        out.push_str("\nDATA TEKNIS — rincian mentah untuk pemeriksaan\n");

        out.push_str("\nBATERAI (SYSFS)\n");
        if let Some(ref b) = battery {
            let ac_txt = match b.ac_connected {
                Some(true) => "tersambung",
                Some(false) => "tidak tersambung",
                None => "n/a",
            };
            let energy_txt = match (b.energy_wh, b.full_wh, b.design_wh, b.health_percent) {
                (Some(e), Some(f), Some(d), Some(h)) => format!(
                    "{} Wh sekarang · {} Wh penuh · {} Wh desain ({}%)",
                    fmt_id_dec1(e),
                    fmt_id_dec1(f),
                    fmt_id_dec1(d),
                    fmt_id_dec1(h)
                ),
                _ => "n/a".into(),
            };
            let watts_txt = b
                .watts
                .map(|w| format!("{} W", fmt_id_dec2(w)))
                .unwrap_or_else(|| "n/a".into());
            let pct_txt = b
                .percent
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "n/a".into());
            let lim_txt = b
                .charge_limit_percent
                .map(|l| format!("{l}%"))
                .unwrap_or_else(|| "n/a".into());
            let cyc_txt = b
                .cycles
                .map(|c| c.to_string())
                .unwrap_or_else(|| "n/a".into());
            out.push_str(&kv_row("Device", &b.name));
            out.push_str(&kv_row("Status / AC", &format!("{} · AC={ac_txt}", b.status)));
            out.push_str(&kv_row(
                "Kapasitas / Batas / Siklus",
                &format!("{pct_txt} · limit {lim_txt} · siklus {cyc_txt}"),
            ));
            out.push_str(&kv_row("Energi", &energy_txt));
            out.push_str(&kv_row("Daya saat ini", &watts_txt));
        } else {
            out.push_str(&indented_block(&bat_raw_text));
        }

        out.push_str("\nCPU (LSCPU)\n");
        out.push_str(&indented_block(&tilde_scrub(&lscpu_raw)));

        out.push_str("\nMEMORI (FREE -H)\n");
        out.push_str(&indented_block(&free_raw));

        out.push_str("\nPENYIMPANAN (LSBLK)\n");
        out.push_str(&indented_block(&tilde_scrub(&lsblk_raw)));

        out.push_str("\nFILESYSTEM (DF -HT)\n");
        out.push_str(&indented_block(&tilde_scrub(&df_raw)));

        out.push_str("\nGPU & PERANGKAT PCI (LSPCI)\n");
        out.push_str(&indented_block(&lspci_raw));

        out.push_str("\nPERANGKAT USB (LSUSB)\n");
        out.push_str(&indented_block(&lsusb_raw));

        out.push_str("\nJARINGAN (NMCLI & IP)\n");
        out.push_str(&indented_block(&nmcli_dev_raw));
        out.push('\n');
        out.push_str(&indented_block(&ip_brief));

        out.push_str("\nAUDIO (WPCTL STATUS)\n");
        out.push_str(&indented_block(&wpctl_status_raw));

        out.push_str("\nSENSOR (SENSORS)\n");
        out.push_str(&indented_block(&sensors_raw));

        out.push_str("\nLAYANAN INTI\n");
        for (unit, scope, st) in &service_states {
            out.push_str(&kv_row(unit, &format!("{st} ({scope})")));
        }

        out.push_str("\nLAYANAN BERMASALAH (SYSTEMD)\n");
        out.push_str("  Sistem:\n");
        out.push_str(&indented_block(&failed_sys_raw));
        out.push_str("  Pengguna:\n");
        out.push_str(&indented_block(&failed_user_raw));

        out.push_str("\nPAKET & UPDATE LOKAL\n");
        out.push_str(&kv_row("Total paket (pacman -Q)", &pkgs_total.to_string()));
        out.push_str(&kv_row("Paket orphan (pacman -Qdtq)", &orphans_str));
        if updates_local_raw.starts_with("0 update") {
            out.push_str(&kv_row("Update lokal (pacman -Qu)", &updates_local_raw));
        } else {
            out.push_str("  Update lokal (pacman -Qu):\n");
            out.push_str(&indented_block(&updates_local_raw));
        }

        out.push_str("\nBLUEPRINT (GIT)\n");
        out.push_str(&kv_row(
            "Branch / Commit",
            &format!("{git_branch} @ {git_head_short} ({git_dirty_desc})"),
        ));
        out.push_str("  Git status:\n");
        out.push_str(&indented_block(&git_status_raw));
    }

    if let Some(ref feat) = features_raw {
        out.push_str("\nFITUR AKTIF\n");
        out.push_str(&indented_block(&tilde_scrub(feat)));
    }

    if opts.full {
        out.push_str("\nDAFTAR PAKET TERPASANG (PACMAN -Q)\n");
        out.push_str(&indented_block(&installed_pkgs_raw));
    }

    out.push_str(&format!(
        "\nINFO_PC=READ_ONLY · baca detail: cat {md_tilde} · panduan sistem: cat {guide_md_tilde}\n"
    ));

    Ok(InfoPcExecution {
        rendered: out,
        report_status,
    })
}

pub fn run_info_pc_full<R: CommandRunner, F: FileSystem>(
    runner: &R,
    fs_port: &F,
    repo_root: Option<&Path>,
    args: &[String],
) -> DomainResult<String> {
    let opts = parse_info_pc_args(args)?;
    if opts.help {
        return Ok(
            "info pc [--features | --full | --json | --open]\n\
             Menampilkan ringkasan PC bergaya `helpme` di terminal, sambil menyimpan detail lengkap ke 2 file Markdown:\n\
               ~/documents/infopc.md         (teknis mesin & data mentah lengkap; baca dengan `cat ~/documents/infopc.md`)\n\
               ~/documents/infopc-sistem.md  (penjelasan sistem, tujuan, fitur, auto & keamanan; baca dengan `cat ~/documents/infopc-sistem.md`)\n\
               ~/.os-logs/today.log          (log error OS hari ini)\n\
             Opsi:\n\
               --features  sertakan status fitur aktif (pc-health, media, kamera)\n\
               --full      tampilkan juga data teknis mentah, fitur aktif, dan seluruh daftar paket terpasang\n\
               --json      keluarkan laporan terstruktur dalam format JSON\n\
               --open      buka ~/documents/infopc.md dengan aplikasi default\n"
                .into(),
        );
    }

    Ok(run_info_pc_internal(runner, fs_port, repo_root, opts)?.rendered)
}

fn collect_clean_targets(home: &Path) -> Vec<(String, PathBuf)> {
    let cache = home.join(".cache");

    // Strictly allowlisted disposable caches; NEVER touches browser Cookies/Login Data/Local Storage/Sessions.
    let mut targets: Vec<(String, PathBuf)> = vec![
        ("Trash (files)".into(), home.join(".local/share/Trash/files")),
        ("Trash (info)".into(), home.join(".local/share/Trash/info")),
        ("Spotify cache".into(), cache.join("spotify")),
        ("yay build cache".into(), cache.join("yay")),
        ("Puppeteer cache".into(), cache.join("puppeteer")),
        ("thumbnails".into(), cache.join("thumbnails")),
        ("pip cache".into(), cache.join("pip")),
        ("fontconfig".into(), cache.join("fontconfig")),
        ("mesa shader cache".into(), cache.join("mesa_shader_cache")),
        ("mesa shader db".into(), cache.join("mesa_shader_cache_db")),
        ("go-build cache".into(), cache.join("go-build")),
        ("npm cacache".into(), home.join(".npm/_cacache")),
        (
            "Brave HTTP Cache".into(),
            cache.join("BraveSoftware/Brave-Browser/Default/Cache"),
        ),
        (
            "Brave Code Cache".into(),
            cache.join("BraveSoftware/Brave-Browser/Default/Code Cache"),
        ),
        (
            "Chromium HTTP Cache".into(),
            cache.join("chromium/Default/Cache"),
        ),
        (
            "Chromium Code Cache".into(),
            cache.join("chromium/Default/Code Cache"),
        ),
    ];

    // Add Firefox profile cache2 dirs only
    if let Ok(entries) = fs::read_dir(cache.join("mozilla/firefox")) {
        for entry in entries.flatten() {
            let c2 = entry.path().join("cache2");
            if c2.is_dir() {
                targets.push(("Firefox cache2".into(), c2));
            }
        }
    }

    targets
}

fn count_orphan_packages<R: CommandRunner>(runner: &R) -> usize {
    runner
        .run("pacman", &["-Qdtq"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0)
}

fn build_clean_preview<R: CommandRunner>(
    runner: &R,
    targets: &[(String, PathBuf)],
    os_logs_dir: &Path,
    today_ymd: &str,
) -> String {
    let free_before = root_avail_bytes(runner);
    let mut user_total = 0u64;
    let mut out = String::new();

    for (label, dir) in targets {
        if !dir.is_dir() {
            continue;
        }
        let bytes = dir_size_bytes(dir);
        if bytes == 0 {
            continue;
        }
        user_total = user_total.saturating_add(bytes);
        out.push_str(&format!("  {:<32} {:>10}\n", label, fmt_bytes(bytes)));
    }

    let (old_logs_count, old_logs_bytes) = prune_past_os_logs(os_logs_dir, today_ymd, false);
    if old_logs_count > 0 {
        user_total = user_total.saturating_add(old_logs_bytes);
        let lbl = format!("os-logs (< {today_ymd}, {old_logs_count} file)");
        out.push_str(&format!("  {:<32} {:>10}\n", lbl, fmt_bytes(old_logs_bytes)));
    }

    if user_total == 0 {
        out.push_str("  (tidak ada cache user disposable)\n");
    }

    if program_in_path("paccache") {
        if let Ok(p) = runner.run("paccache", &["-dk2"]) {
            if let Some(line) = p.stdout.lines().find(|l| l.contains("finished:")) {
                out.push_str(&format!(
                    "  {:<32} {}\n",
                    "pacman cache (paccache -rk2)",
                    line.trim()
                ));
            } else if p.stdout.lines().any(|l| l.contains("no candidate")) {
                out.push_str(&format!(
                    "  {:<32} tidak ada paket lama\n",
                    "pacman cache (paccache -rk2)"
                ));
            }
        }
    }

    if let Ok(j) = runner.run("journalctl", &["--disk-usage"]) {
        if j.success() {
            if let Some(line) = j.stdout.lines().map(str::trim).find(|l| !l.is_empty()) {
                out.push_str(&format!(
                    "  {:<32} {}\n",
                    "systemd journal (vacuum > 14d)", line
                ));
            }
        }
    }

    let orphans = count_orphan_packages(runner);
    out.push_str(&format!(
        "USER_CACHE_TOTAL={}\n\
         DISK_FREE_NOW={}\n\
         ORPHAN_PACKAGES={orphans} (read-only; tidak dihapus otomatis)\n\
         OS_LOGS_TODAY=PRESERVED (~/.os-logs/{today_ymd}.log)\n\
         BROWSER_LOGINS_AND_RUNTIMES=PRESERVED\n",
        fmt_bytes(user_total),
        fmt_bytes(free_before),
    ));
    out
}

fn execute_clean_pc<R: CommandRunner>(
    runner: &R,
    targets: &[(String, PathBuf)],
    os_logs_dir: &Path,
    today_ymd: &str,
) -> String {
    let free_before = root_avail_bytes(runner);
    let mut user_total = 0u64;
    let mut out = String::from("CLEAN_MODE=APPLY\n");

    for (label, dir) in targets {
        if !dir.is_dir() {
            continue;
        }
        let bytes = clear_dir_contents(dir);
        if bytes == 0 {
            continue;
        }
        user_total = user_total.saturating_add(bytes);
        out.push_str(&format!("  {:<32} {:>10}\n", label, fmt_bytes(bytes)));
    }

    let (old_logs_count, old_logs_bytes) = prune_past_os_logs(os_logs_dir, today_ymd, true);
    if old_logs_count > 0 {
        user_total = user_total.saturating_add(old_logs_bytes);
        let lbl = format!("os-logs (< {today_ymd}, {old_logs_count} file)");
        out.push_str(&format!("  {:<32} {:>10}\n", lbl, fmt_bytes(old_logs_bytes)));
    }

    if user_total == 0 {
        out.push_str("  (tidak ada cache user disposable)\n");
    }

    let mut sys_notes = Vec::new();
    if program_in_path("paccache") {
        match runner.run_interactive("sudo", &["paccache", "-rk2"]) {
            Ok(0) => sys_notes.push("paccache=OK"),
            Ok(_) | Err(_) => sys_notes.push("paccache=SKIPPED"),
        }
    }
    match runner.run_interactive("sudo", &["journalctl", "--vacuum-time=14d"]) {
        Ok(0) => sys_notes.push("journalctl=OK"),
        Ok(_) | Err(_) => sys_notes.push("journalctl=SKIPPED"),
    }

    let orphans = count_orphan_packages(runner);
    let free_after = root_avail_bytes(runner);
    let disk_delta = free_after.saturating_sub(free_before);

    out.push_str(&format!(
        "USER_CACHE_TOTAL={}\n\
         SYSTEM_CLEAN={}\n\
         DISK_FREE_BEFORE={} -> AFTER={} (delta +{})\n\
         ORPHAN_PACKAGES={orphans} (read-only; tidak dihapus otomatis)\n\
         OS_LOGS_TODAY=PRESERVED (~/.os-logs/{today_ymd}.log)\n\
         BROWSER_LOGINS_AND_RUNTIMES=PRESERVED\n",
        fmt_bytes(user_total),
        sys_notes.join(", "),
        fmt_bytes(free_before),
        fmt_bytes(free_after),
        fmt_bytes(disk_delta),
    ));
    out
}

pub fn run_clean_pc_full<R: CommandRunner, F: FileSystem>(
    runner: &R,
    fs_port: &F,
    args: &[String],
) -> DomainResult<String> {
    let mode = parse_clean_pc_args(args)?;
    if mode == CleanPcMode::Help {
        return Ok(
            "clean pc [--preview | --yes]\n\
             Menampilkan ringkasan cache disposable & log error ~/.os-logs lama yang akan dibersihkan,\n\
             lalu meminta konfirmasi interaktif di bawahnya (panah ↑/↓ pilih OK / Cancel, Enter konfirmasi).\n\
             Menjaga log hari ini (~/.os-logs/YYYY-MM-DD.log), cookies/login/site-storage\n\
             browser, serta runtime/model terpasang.\n\
             Opsi:\n\
               --preview  hanya lihat cakupan (read-only, tanpa menghapus)\n\
               --yes      langsung bersihkan tanpa konfirmasi interaktif\n"
                .into(),
        );
    }

    let home = fs_port
        .home_dir()
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let targets = collect_clean_targets(&home);
    let today_ymd = today_local_ymd();
    let os_logs_dir = default_os_logs_dir(&home);

    match mode {
        CleanPcMode::Help => unreachable!(),
        CleanPcMode::Preview => {
            let preview = build_clean_preview(runner, &targets, &os_logs_dir, &today_ymd);
            Ok(format!(
                "CLEAN_MODE=PREVIEW (read-only; jalankan `clean pc` untuk konfirmasi interaktif)\n{preview}"
            ))
        }
        CleanPcMode::Interactive => {
            let preview = build_clean_preview(runner, &targets, &os_logs_dir, &today_ymd);
            if !is_tty_stdin_stdout() {
                return Ok(format!(
                    "CLEAN_MODE=PREVIEW (bukan terminal interaktif; jalankan `clean pc` langsung di terminal untuk pilih OK/Cancel, atau `clean pc --yes`)\n{preview}"
                ));
            }

            let mut stdout = io::stdout();
            let _ = write!(stdout, "Rencana pembersihan (clean pc):\n{preview}");
            let _ = stdout.flush();

            let choice = run_inline_menu(
                "Lanjutkan pembersihan? (panah ↑/↓ pilih, Enter konfirmasi, Esc batal)",
                &["OK, bersihkan sekarang", "Cancel"],
                0,
            )?;
            if choice != Some(0) {
                return Ok("CLEAN_MODE=CANCELLED (tidak ada file yang dihapus)\n".into());
            }

            let _ = writeln!(stdout);
            let _ = stdout.flush();
            Ok(execute_clean_pc(runner, &targets, &os_logs_dir, &today_ymd))
        }
        CleanPcMode::Apply => Ok(execute_clean_pc(runner, &targets, &os_logs_dir, &today_ymd)),
    }
}

fn capture_native_inventory<R: CommandRunner>(runner: &R, repo: &Path) -> DomainResult<usize> {
    let mut updated = 0usize;

    let write_if_changed = |path: PathBuf, content: String, count: &mut usize| -> DomainResult<()> {
        if fs::read_to_string(&path).ok().as_deref() != Some(content.as_str()) {
            atomic_write(&path, &content)?;
            *count += 1;
        }
        Ok(())
    };

    for (args, rel) in [
        (&["-Qeq"][..], "core/packages/pacman.explicit.txt"),
        (&["-Qmq"][..], "core/packages/pacman.foreign.txt"),
        (&["-Qdtq"][..], "core/packages/orphans.txt"),
    ] {
        let target = repo.join(rel);
        if target.parent().map(|p| p.is_dir()).unwrap_or(false) {
            if let Ok(o) = runner.run("pacman", args) {
                if o.success() || args == ["-Qdtq"] {
                    let mut lines: Vec<&str> = o
                        .stdout
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .collect();
                    lines.sort_unstable();
                    let body = if lines.is_empty() {
                        String::new()
                    } else {
                        format!("{}\n", lines.join("\n"))
                    };
                    write_if_changed(target, body, &mut updated)?;
                }
            }
        }
    }

    for (user, rel) in [
        (false, "desired/host/zenbook/maintenance/system-enabled-units.json"),
        (true, "desired/host/zenbook/maintenance/user-enabled-units.json"),
    ] {
        let target = repo.join(rel);
        if !target.parent().map(|p| p.is_dir()).unwrap_or(false) {
            continue;
        }
        let args: Vec<&str> = if user {
            vec![
                "--user",
                "list-unit-files",
                "--state=enabled",
                "--no-legend",
                "--no-pager",
            ]
        } else {
            vec![
                "list-unit-files",
                "--state=enabled",
                "--no-legend",
                "--no-pager",
            ]
        };
        if let Ok(o) = runner.run("systemctl", &args) {
            if o.success() {
                let mut units: Vec<String> = o
                    .stdout
                    .lines()
                    .filter_map(|l| l.split_whitespace().next())
                    .map(|u| format!("  \"{u}\""))
                    .collect();
                units.sort();
                units.dedup();
                let json = format!("[\n{}\n]\n", units.join(",\n"));
                write_if_changed(target, json, &mut updated)?;
            }
        }
    }

    Ok(updated)
}

mod codex;
pub mod zapfast;

pub fn run_update_pc_full<R: CommandRunner, F: FileSystem>(
    runner: &R,
    fs_port: &F,
    repo_root: Option<&Path>,
    args: &[String],
) -> DomainResult<String> {
    if args.iter().any(|a| matches!(a.as_str(), "-h" | "--help" | "help")) {
        return Ok(
            "update pc [--git-only | --packages-only] [--dry-run]\n\
             1) Upgrade yay -Syu (kecuali python-dlib/cuda), cek CPU-only dan update Codex via npm.\n\
             2) Sinkronkan daemon dari CLI hanya jika perlu, lalu perbarui infopc.md.\n\
             3) Catat inventaris terbaru, periksa rahasia, commit per file dan push.\n\
             --git-only       Hanya inventaris dan Git, tanpa upgrade atau akses daemon.\n\
             --packages-only  Hanya paket dan verifikasi, tanpa capture atau Git.\n\
             --dry-run        Pratinjau tanpa upgrade, penulisan atau publikasi.\n".into(),
        );
    }

    let git_only = args.iter().any(|a| a == "--git-only");
    let packages_only = args.iter().any(|a| a == "--packages-only");
    let dry_run = args.iter().any(|a| a == "--dry-run");
    if git_only && packages_only || args.iter().any(|arg| {
        !matches!(arg.as_str(), "--git-only" | "--packages-only" | "--dry-run")
    }) {
        return Err(DomainError::InvalidArgument(
            "update pc [--git-only | --packages-only] [--dry-run]".into(),
        ));
    }
    if !packages_only && repo_root.is_none() {
        return Err(DomainError::NotFound("arch-blueprint repo root not found".into()));
    }
    let mut out = String::new();
    let mut verified = None;

    if !git_only {
        if dry_run {
            out.push_str("PACKAGE_UPDATE=DRY_RUN (yay -Syu --ignore python-dlib,python-dlib-cuda)\n");
            out.push_str("CODEX_UPDATE=DRY_RUN (npm latest, sync managed daemon if needed)\n");
        } else {
            let code = runner.run_interactive(
                "yay",
                &["-Syu", "--ignore", "python-dlib,python-dlib-cuda"],
            )?;
            if code != 0 {
                return Err(DomainError::CommandFailed {
                    program: "yay -Syu".into(),
                    code: Some(code),
                    stderr: "package update failed".into(),
                });
            }
            out.push_str("PACKAGE_UPDATE=PASS\n");

            // Verify CPU-only python-dlib contract (no CUDA/cuDNN pulled in).
            let dlib = runner
                .run("pacman", &["-Q", "python-dlib"])
                .ok()
                .filter(|o| o.success())
                .map(|o| o.stdout.trim().to_string())
                .unwrap_or_else(|| "absent".into());
            let has_cuda = ["python-dlib-cuda", "cuda", "cudnn"]
                .iter()
                .any(|pkg| runner.run("pacman", &["-Q", pkg]).map(|o| o.success()).unwrap_or(false));
            if has_cuda {
                out.push_str("PYTHON_DLIB_CPU=WARN (unexpected CUDA/cuDNN package present)\n");
            } else {
                out.push_str(&format!("PYTHON_DLIB_CPU=OK ({dlib}, no CUDA)\n"));
            }

            verified = Some(codex::update(runner, &mut out)?);
            zapfast::sync_custom_build(runner, fs_port, repo_root, &mut out);

            // Refresh ~/documents/infopc.md if system state changed.
            if let Ok(info_res) =
                run_info_pc_internal(runner, fs_port, repo_root, InfoPcOptions::default())
            {
                out.push_str(&format!("INFOPC_REPORT_SYNC={}\n", info_res.report_status));
            }
        }
    }

    if !packages_only {
        let repo = repo_root
            .ok_or_else(|| DomainError::NotFound("arch-blueprint repo root not found".into()))?;
        let repo_str = repo.to_string_lossy().into_owned();

        if !dry_run {
            let captured = codex::capture(runner, repo, verified.as_deref())?
                + capture_native_inventory(runner, repo)?;
            out.push_str(&format!("NATIVE_CAPTURE=PASS (updated={captured})\n"));
        }

        let status = runner.run("git", &["-C", &repo_str, "status", "--porcelain", "-uall"])?;
        if !status.success() {
            return Err(DomainError::CommandFailed {
                program: "git status".into(),
                code: status.status_code,
                stderr: status.stderr,
            });
        }
        let changed: Vec<String> = status
            .stdout
            .lines()
            .filter(|l| l.len() > 3)
            .map(|l| l[3..].trim().trim_matches('"').to_string())
            .filter(|p| !p.is_empty() && !p.ends_with(".lock"))
            .collect();

        // Secret-guard review across all changed files before staging anything.
        for file in &changed {
            let full = repo.join(file);
            if full.is_file() {
                if let Ok(content) = fs::read_to_string(&full) {
                    if let Some(reason) = detect_secret(file, &content) {
                        return Err(DomainError::Unsupported(format!(
                            "SECRET_GUARD=BLOCKED `{file}`: {reason}"
                        )));
                    }
                }
            }
        }
        out.push_str("SECRET_GUARD=PASS\n");

        if changed.is_empty() {
            out.push_str("GIT_PUBLISH=CLEAN (0 pending files)\n");
        } else if dry_run {
            out.push_str(&format!(
                "GIT_PUBLISH=DRY_RUN ({} files pending one-file-per-commit)\n",
                changed.len()
            ));
        } else {
            let mut committed = 0usize;
            for file in &changed {
                let add = runner.run("git", &["-C", &repo_str, "add", "-A", "--", file])?;
                if !add.success() {
                    return Err(DomainError::CommandFailed {
                        program: format!("git add {file}"),
                        code: add.status_code,
                        stderr: format!("{} {}", add.stderr.trim(), add.stdout.trim())
                            .trim()
                            .to_string(),
                    });
                }
                let has_no_diff = runner
                    .run(
                        "git",
                        &["-C", &repo_str, "diff", "--cached", "--quiet", "--", file],
                    )?
                    .success();
                if has_no_diff {
                    continue;
                }
                let msg = format!("Update {file}\n\n{CO_AUTHOR_TRAILER}");
                let commit = runner.run(
                    "git",
                    &[
                        "-C",
                        &repo_str,
                        "commit",
                        "--only",
                        "-m",
                        &msg,
                        "--",
                        file,
                    ],
                )?;
                if !commit.success() {
                    return Err(DomainError::CommandFailed {
                        program: format!("git commit {file}"),
                        code: commit.status_code,
                        stderr: format!("{} {}", commit.stderr.trim(), commit.stdout.trim())
                            .trim()
                            .to_string(),
                    });
                }
                committed += 1;
            }
            let has_upstream = runner
                .run(
                    "git",
                    &[
                        "-C",
                        &repo_str,
                        "rev-parse",
                        "--abbrev-ref",
                        "--symbolic-full-name",
                        "@{u}",
                    ],
                )
                .map(|o| o.success())
                .unwrap_or(false);
            let push_code = if has_upstream {
                runner.run_interactive("git", &["-C", &repo_str, "push"])?
            } else {
                runner.run_interactive("git", &["-C", &repo_str, "push", "-u", "origin", "HEAD"])?
            };
            if push_code != 0 {
                return Err(DomainError::CommandFailed {
                    program: "git push".into(),
                    code: Some(push_code),
                    stderr: "git push failed".into(),
                });
            }
            out.push_str(&format!(
                "GIT_PUBLISH=PASS ({committed} one-file commits pushed)\n"
            ));
        }
    }

    let failed = runner
        .run("systemctl", &["--failed", "--no-legend", "--plain", "--no-pager"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    out.push_str(&format!("POST_UPDATE_FAILED_UNITS={failed}\nUPDATE_PC=PASS\n"));
    Ok(out)
}
