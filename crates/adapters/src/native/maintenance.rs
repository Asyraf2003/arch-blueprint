use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use blueprint_domain::maintenance::{detect_secret, infopc_semantically_equal};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, FileSystem, LogPort};

use super::logging::{default_os_logs_dir, prune_past_os_logs, today_local_ymd, FileLogAdapter};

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

fn format_uptime() -> String {
    let Ok(raw) = fs::read_to_string("/proc/uptime") else {
        return "n/a".into();
    };
    let secs = raw
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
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
    (
        format!("{} / {}", fmt_bytes(used), fmt_bytes(total)),
        fmt_bytes(avail),
        if swap_total > 0 {
            format!("{} / {}", fmt_bytes(swap_used), fmt_bytes(swap_total))
        } else {
            "none".into()
        },
    )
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

pub fn run_info_pc_full<R: CommandRunner, F: FileSystem>(
    runner: &R,
    fs_port: &F,
    repo_root: Option<&Path>,
    args: &[String],
) -> DomainResult<String> {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        return Ok(
            "info pc [--full | --open]\n\
             Menampilkan ringkasan inti PC di terminal dan memperbarui laporan lengkap di:\n\
               ~/documents/infopc.md (Markdown murni; hanya ditulis ulang bila ada perubahan data)\n\
             Klik link INFO_MD atau INFO_FOLDER untuk membuka file/foldernya (bebas ke nvim, file manager, atau browser).\n\
             --open : buka folder ~/documents lewat xdg-open\n\
             --full : cetak seluruh isi infopc.md di terminal\n"
                .into(),
        );
    }

    let show_full = args.iter().any(|a| a == "--full");
    let open_browser = args.iter().any(|a| a == "--open");
    let home = fs_port
        .home_dir()
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;

    let hostname = read_trimmed(Path::new("/proc/sys/kernel/hostname")).unwrap_or_else(|| "unknown".into());
    let kernel = runner
        .run("uname", &["-r"])
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|_| "unknown".into());
    let arch = runner
        .run("uname", &["-m"])
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|_| "unknown".into());
    let uptime = format_uptime();
    let loadavg = read_trimmed(Path::new("/proc/loadavg"))
        .map(|s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| "n/a".into());
    let (cpu_model, cpu_cores) = cpu_model_and_cores();
    let epp = read_epp_summary();
    let thermal = read_trimmed(Path::new("/sys/firmware/acpi/platform_profile"))
        .unwrap_or_else(|| "n/a".into());

    let bat_dir = Path::new("/sys/class/power_supply/BAT0");
    let bat_cap = read_trimmed(&bat_dir.join("capacity")).unwrap_or_else(|| "n/a".into());
    let bat_state = read_trimmed(&bat_dir.join("status")).unwrap_or_else(|| "n/a".into());
    let bat_limit =
        read_trimmed(&bat_dir.join("charge_control_end_threshold")).unwrap_or_else(|| "n/a".into());
    let bat_cycles = read_trimmed(&bat_dir.join("cycle_count")).unwrap_or_else(|| "n/a".into());
    let (idle_off, idle_suspend) = read_idle_conf(&home);

    let (mem_used_total, mem_avail, swap_str) = memory_summary();
    let root_df = runner
        .run("df", &["-h", "--output=source,size,used,avail,pcent", "/"])
        .ok()
        .and_then(|o| o.stdout.lines().nth(1).map(|l| l.trim().to_string()))
        .unwrap_or_else(|| "n/a".into());
    let boot_df = runner
        .run("df", &["-h", "--output=source,size,used,avail,pcent", "/boot"])
        .ok()
        .and_then(|o| o.stdout.lines().nth(1).map(|l| l.trim().to_string()))
        .unwrap_or_else(|| "n/a".into());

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
    let wifi_conn = runner
        .run("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show", "--active"])
        .ok()
        .filter(|o| o.success())
        .map(|o| {
            blueprint_domain::network::parse_active_wifi_connection(&o.stdout)
        })
        .unwrap_or_else(|| "n/a".into());
    let vpn_state = runner
        .run("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show", "--active"])
        .ok()
        .filter(|o| o.success())
        .map(|o| {
            if o.stdout.lines().any(|l| l == "proton-wg:wireguard") {
                "ON"
            } else {
                "OFF"
            }
        })
        .unwrap_or("n/a");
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
    let ip_brief = runner
        .run("ip", &["-br", "addr"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|| "n/a".into());

    let count_lines = |prog: &str, a: &[&str]| -> usize {
        runner
            .run(prog, a)
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0)
    };
    let pkgs_total = count_lines("pacman", &["-Qq"]);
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

    let failed_sys_lines: Vec<String> = runner
        .run("systemctl", &["--failed", "--no-legend", "--plain", "--no-pager"])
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
    let failed_user_lines: Vec<String> = runner
        .run(
            "systemctl",
            &["--user", "--failed", "--no-legend", "--plain", "--no-pager"],
        )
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

    let pc_mode = read_trimmed(
        &env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("arch-blueprint/pc-mode"),
    )
    .unwrap_or_else(|| "ai".into());

    let dlib_ver = runner
        .run("pacman", &["-Q", "python-dlib"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_else(|| "absent".into());
    let cuda_absent = runner
        .run("pacman", &["-Q", "python-dlib-cuda"])
        .map(|o| !o.success())
        .unwrap_or(true);

    let (git_branch, git_head, git_dirty) = if let Some(root) = repo_root {
        let s = root.to_string_lossy().into_owned();
        let br = runner
            .run("git", &["-C", &s, "rev-parse", "--abbrev-ref", "HEAD"])
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.trim().to_string())
            .unwrap_or_else(|| "unknown".into());
        let head = runner
            .run("git", &["-C", &s, "rev-parse", "--short", "HEAD"])
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.trim().to_string())
            .unwrap_or_else(|| "unknown".into());
        let dirty = runner
            .run("git", &["-C", &s, "status", "--porcelain"])
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0);
        (br, head, dirty)
    } else {
        ("unknown".into(), "unknown".into(), 0)
    };

    let services = [
        ("blueprint-copilot.service", true),
        ("blueprint-lock.service", true),
        ("blueprint-oled-shift.service", true),
        ("drive-sync.timer", true),
        ("drive-sync-watch.service", true),
        ("blueprint-media.service", true),
        ("NetworkManager.service", false),
        ("bluetooth.service", false),
        ("vaultwarden-backup.path", false),
        ("mariadb.service", false),
        ("nginx.service", false),
        ("php-fpm.service", false),
    ];
    let mut svc_rows = String::new();
    for (unit, is_user) in services {
        let scope = if is_user { "user" } else { "system" };
        let st = unit_active(runner, is_user, unit);
        svc_rows.push_str(&format!("| `{unit}` | {scope} | {st} |\n"));
    }

    let ts = timestamp_human(runner);
    let orphans_str = if orphan_list.is_empty() {
        "0 (bersih)".to_string()
    } else {
        format!("{} (`{}`)", orphan_list.len(), orphan_list.join("`, `"))
    };
    let failed_sys_str = if failed_sys_lines.is_empty() {
        "0".to_string()
    } else {
        format!("{} ({})", failed_sys_lines.len(), failed_sys_lines.join("; "))
    };
    let failed_user_str = if failed_user_lines.is_empty() {
        "0".to_string()
    } else {
        format!("{} ({})", failed_user_lines.len(), failed_user_lines.join("; "))
    };

    let md = format!(
        "# Info PC — {hostname}\n\n\
> Diperbarui: {ts} · Mesin: **Arch Blueprint Rust Engine** (`/home/asyraf/.local/bin/blueprint`)\n\n\
## Sistem & Hardware\n\n\
| Komponen | Nilai |\n\
| --- | --- |\n\
| Hostname | `{hostname}` |\n\
| Kernel | `{kernel}` ({arch}) |\n\
| CPU | {cpu_model} ({cpu_cores} thread) |\n\
| CPU EPP | `{epp}` |\n\
| Thermal Profile | `{thermal}` |\n\
| Uptime / Load | {uptime} (load `{loadavg}`) |\n\
| PC Mode | `{pc_mode}` |\n\n\
## Baterai & Daya\n\n\
| Parameter | Nilai |\n\
| --- | --- |\n\
| Kapasitas / Status | **{bat_cap}%** ({bat_state}) |\n\
| Charge Limit | `{bat_limit}%` |\n\
| Cycle Count | `{bat_cycles}` |\n\
| Idle Display Off / Suspend | `{idle_off}m` / `{idle_suspend}m` |\n\n\
## Memori & Penyimpanan\n\n\
| Resource | Nilai |\n\
| --- | --- |\n\
| RAM Terpakai / Total | **{mem_used_total}** (tersedia `{mem_avail}`) |\n\
| Swap | `{swap_str}` |\n\
| Root `/` | `{root_df}` |\n\
| Boot `/boot` | `{boot_df}` |\n\n\
## Layar, Audio & Jaringan\n\n\
| Subsistem | Nilai |\n\
| --- | --- |\n\
| Backlight | `{backlight}` |\n\
| Output Audio | `{volume}` |\n\
| Input Mic | `{mic_vol}` |\n\
| Wi-Fi | `{wifi_radio}` · SSID `{wifi_conn}` |\n\
| VPN (`proton-wg`) | {vpn_state} |\n\
| Bluetooth | `{bt_powered}` |\n\n\
### Antarmuka Jaringan\n\n\
```text\n{ip_brief}\n```\n\n\
## Paket & Integritas Sistem\n\n\
| Item | Nilai |\n\
| --- | --- |\n\
| Total Paket (`pacman -Qq`) | **{pkgs_total}** |\n\
| Explicit (`pacman -Qe`) | `{pkgs_explicit}` |\n\
| Foreign / AUR (`pacman -Qm`) | `{pkgs_foreign}` |\n\
| Orphan (`pacman -Qdtq`) | {orphans_str} |\n\
| `python-dlib` (CPU-only) | `{dlib_ver}` (CUDA absent: `{cuda_absent}`) |\n\
| Failed System Units | {failed_sys_str} |\n\
| Failed User Units | {failed_user_str} |\n\
| Git Blueprint | `{git_branch}` @ `{git_head}` (dirty: `{git_dirty}`) |\n\n\
## Status Layanan Inti\n\n\
| Unit | Scope | Status |\n\
| --- | --- | --- |\n\
{svc_rows}"
    );

    let docs_dir = home.join("documents");
    let md_path = docs_dir.join("infopc.md");

    let existing_md = fs::read_to_string(&md_path).ok();
    let needs_write = match &existing_md {
        Some(prev) => !infopc_semantically_equal(prev, &md),
        None => true,
    };

    let report_status = if needs_write {
        atomic_write(&md_path, &md)?;
        "UPDATED"
    } else {
        "UP_TO_DATE"
    };

    let os_logs_dir = default_os_logs_dir(&home);
    let _ = FileLogAdapter::with_dir(os_logs_dir.clone()).sync_system_errors();
    let os_logs_url = format!("file://{}", os_logs_dir.join("today.log").display());

    let md_url = format!("file://{}", md_path.display());
    let folder_url = format!("file://{}", docs_dir.display());

    if open_browser {
        let _ = Command::new("xdg-open")
            .arg(&docs_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    if show_full {
        return Ok(format!(
            "{md}\nINFO_MD         : {md_url}\nINFO_FOLDER     : {folder_url}\nOS_LOGS         : {os_logs_url}\nREPORT_SYNC     : {report_status}\n"
        ));
    }

    Ok(format!(
        "HOST / KERNEL   : {hostname} · {kernel} ({uptime})\n\
         CPU / POWER     : {cpu_cores}T · EPP={epp} · PROFILE={thermal}\n\
         BATTERY         : {bat_cap}% ({bat_state}, limit {bat_limit}%, idle {idle_off}m/{idle_suspend}m)\n\
         MEMORY          : {mem_used_total} (avail {mem_avail})\n\
         DISK_ROOT       : {root_df}\n\
         NETWORK         : Wi-Fi={wifi_radio} ({wifi_conn}) · VPN={vpn_state}\n\
         PACKAGES        : {pkgs_total} total ({pkgs_foreign} AUR, {} orphans) · {dlib_ver}\n\
         SYSTEM_HEALTH   : failed_sys={} · failed_user={} · PC_MODE={pc_mode}\n\
         GIT_BLUEPRINT   : {git_branch}@{git_head} (dirty={git_dirty})\n\
         REPORT_SYNC     : {report_status}\n\
         INFO_MD         : {md_url}\n\
         INFO_FOLDER     : {folder_url}\n\
         OS_LOGS         : {os_logs_url}\n",
        orphan_list.len(),
        failed_sys_lines.len(),
        failed_user_lines.len(),
    ))
}

pub fn run_clean_pc_full<R: CommandRunner, F: FileSystem>(
    runner: &R,
    fs_port: &F,
    args: &[String],
) -> DomainResult<String> {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        return Ok(
            "clean pc [--preview | --apply]\n\
             Membersihkan cache disposable secara menyeluruh dan log error ~/.os-logs kemarin ke belakang\n\
             sambil menjaga log hari ini (~/.os-logs/YYYY-MM-DD.log), cookies/login/site-storage\n\
             browser, runtime/model terpasang, dan arsip recovery.\n\
             Tanpa argumen: mode preview (read-only).\n"
                .into(),
        );
    }

    let apply = args.iter().any(|a| a == "--apply" || a == "--yes");
    let home = fs_port
        .home_dir()
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let cache = home.join(".cache");

    // Strictly allowlisted disposable caches; NEVER touches browser Cookies/Login Data/Local Storage/Sessions.
    let mut targets: Vec<(String, PathBuf)> = vec![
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

    // Add yay temporary build dirs (src/ and pkg/) without touching saved packages/PKGBUILDs
    if let Ok(entries) = fs::read_dir(cache.join("yay")) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            for sub in ["src", "pkg"] {
                let target = p.join(sub);
                if target.is_dir() {
                    let label = format!("yay/{}/{sub}", entry.file_name().to_string_lossy());
                    targets.push((label, target));
                }
            }
        }
    }

    // Add Firefox profile cache2 dirs only
    if let Ok(entries) = fs::read_dir(cache.join("mozilla/firefox")) {
        for entry in entries.flatten() {
            let c2 = entry.path().join("cache2");
            if c2.is_dir() {
                targets.push(("Firefox cache2".into(), c2));
            }
        }
    }

    let free_before = root_avail_bytes(runner);
    let mut user_total = 0u64;
    let mut out = String::new();
    out.push_str(if apply {
        "CLEAN_MODE=APPLY\n"
    } else {
        "CLEAN_MODE=PREVIEW (jalankan `clean pc --apply` untuk eksekusi)\n"
    });

    for (label, dir) in &targets {
        if !dir.is_dir() {
            continue;
        }
        let bytes = if apply {
            clear_dir_contents(dir)
        } else {
            dir_size_bytes(dir)
        };
        if bytes == 0 {
            continue;
        }
        user_total = user_total.saturating_add(bytes);
        out.push_str(&format!("  {:<32} {:>10}\n", label, fmt_bytes(bytes)));
    }

    let today_ymd = today_local_ymd();
    let os_logs_dir = default_os_logs_dir(&home);
    let (old_logs_count, old_logs_bytes) = prune_past_os_logs(&os_logs_dir, &today_ymd, apply);
    if old_logs_count > 0 {
        user_total = user_total.saturating_add(old_logs_bytes);
        let lbl = format!("os-logs (< {today_ymd}, {old_logs_count} file)");
        out.push_str(&format!("  {:<32} {:>10}\n", lbl, fmt_bytes(old_logs_bytes)));
    }

    if apply {
        if program_in_path("paccache") {
            let _ = runner.run_interactive("sudo", &["paccache", "-rk2"]);
        }
        let _ = runner.run_interactive("sudo", &["journalctl", "--vacuum-time=14d"]);
    } else if program_in_path("paccache") {
        if let Ok(p) = runner.run("paccache", &["-dk2"]) {
            if let Some(line) = p.stdout.lines().find(|l| l.contains("finished:")) {
                out.push_str(&format!("  {:<32} {}\n", "pacman cache (paccache -rk2)", line.trim()));
            }
        }
    }

    let orphans = runner
        .run("pacman", &["-Qdtq"])
        .ok()
        .filter(|o| o.success())
        .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);

    let free_after = root_avail_bytes(runner);
    let disk_delta = free_after.saturating_sub(free_before);

    out.push_str(&format!(
        "USER_CACHE_TOTAL={}\n",
        fmt_bytes(user_total)
    ));
    if apply {
        out.push_str(&format!(
            "DISK_FREE_BEFORE={} -> AFTER={} (delta +{})\n",
            fmt_bytes(free_before),
            fmt_bytes(free_after),
            fmt_bytes(disk_delta)
        ));
    } else {
        out.push_str(&format!("DISK_FREE_NOW={}\n", fmt_bytes(free_before)));
    }
    out.push_str(&format!(
        "ORPHAN_PACKAGES={orphans} (read-only; tidak dihapus otomatis)\n\
         OS_LOGS_TODAY=PRESERVED (~/.os-logs/{today_ymd}.log)\n\
         BROWSER_LOGINS_AND_RECOVERY=PRESERVED\n"
    ));
    Ok(out)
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

pub fn run_update_pc_full<R: CommandRunner, F: FileSystem>(
    runner: &R,
    fs_port: &F,
    repo_root: Option<&Path>,
    args: &[String],
) -> DomainResult<String> {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        return Ok(
            "update pc [--git-only | --packages-only | --dry-run]\n\
             1) Capture inventaris paket & systemd unit native ke Blueprint.\n\
             2) Secret-guard scan setiap file yang berubah sebelum commit.\n\
             3) Publish 1 file per commit (Asyraf + Co-authored-by Enliani) + git push.\n\
             4) Upgrade paket native (yay -Syu, skip python-dlib/cuda) + cek python-dlib CPU-only.\n\
             5) Verifikasi layanan pasca-update & sinkronkan ~/documents/infopc.md.\n"
                .into(),
        );
    }

    let git_only = args.iter().any(|a| a == "--git-only");
    let packages_only = args.iter().any(|a| a == "--packages-only");
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let mut out = String::new();

    if !packages_only {
        let repo = repo_root
            .ok_or_else(|| DomainError::NotFound("arch-blueprint repo root not found".into()))?;
        let repo_str = repo.to_string_lossy().into_owned();

        if !dry_run {
            let captured = capture_native_inventory(runner, repo)?;
            out.push_str(&format!("NATIVE_CAPTURE=PASS (updated={captured})\n"));
        }

        let status = runner.run("git", &["-C", &repo_str, "status", "--porcelain", "-uall"])?;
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

    if !git_only {
        if dry_run {
            out.push_str("PACKAGE_UPDATE=DRY_RUN (yay -Syu --ignore python-dlib,python-dlib-cuda)\n");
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

            // Refresh ~/documents/infopc.md + infopc.html if system state changed.
            if let Ok(info_out) = run_info_pc_full(runner, fs_port, repo_root, &[]) {
                if let Some(sync_line) = info_out.lines().find(|l| l.starts_with("REPORT_SYNC")) {
                    out.push_str(&format!("INFOPC_{}\n", sync_line.replace(' ', "")));
                }
            }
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
