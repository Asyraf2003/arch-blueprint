use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{
    CommandRunner, DevPort, DriveSyncSnapshot, FileSystem, GuestPort, GuestSnapshot,
    MaintenancePort, MaintenanceSnapshot, PhonePort, PhoneSnapshot, SyncPort,
};

const CO_AUTHOR_TRAILER: &str =
    "Co-authored-by: Enliani <349168006+enliani01@users.noreply.github.com>";

pub struct NativeOpsSystem<R: CommandRunner, F: FileSystem> {
    runner: R,
    fs: F,
    repo_root: Option<PathBuf>,
}

impl<R: CommandRunner, F: FileSystem> NativeOpsSystem<R, F> {
    pub fn new(runner: R, fs: F, repo_root: Option<PathBuf>) -> Self {
        Self {
            runner,
            fs,
            repo_root,
        }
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
                total = total.saturating_add(Self::dir_size_bytes(&entry.path()));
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
            let size = Self::dir_size_bytes(&p);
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
}

impl<R: CommandRunner, F: FileSystem> DevPort for NativeOpsSystem<R, F> {
    fn unit_active_state(&self, unit: &str) -> DomainResult<String> {
        let out = self.runner.run("systemctl", &["is-active", unit])?;
        Ok(out.stdout.trim().to_string())
    }

    fn systemctl_sudo(&self, action: &str, units: &[&str]) -> DomainResult<()> {
        let mut args = vec!["systemctl", action];
        args.extend_from_slice(units);
        let code = self.runner.run_interactive("sudo", &args)?;
        if code != 0 {
            return Err(DomainError::CommandFailed {
                program: format!("sudo systemctl {action}"),
                code: Some(code),
                stderr: String::new(),
            });
        }
        Ok(())
    }

    fn git_is_repo(&self) -> bool {
        self.runner
            .run("git", &["rev-parse", "--is-inside-work-tree"])
            .map(|o| o.success())
            .unwrap_or(false)
    }

    fn git_pull(&self, args: &[String]) -> DomainResult<i32> {
        let mut cmd = vec!["pull"];
        for a in args {
            cmd.push(a.as_str());
        }
        self.runner.run_interactive("git", &cmd)
    }

    fn git_add_all(&self) -> DomainResult<()> {
        let out = self.runner.run("git", &["add", "-A"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "git add -A".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(())
    }

    fn git_staged_files(&self) -> DomainResult<Vec<String>> {
        let out = self.runner.run("git", &["diff", "--cached", "--name-only"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "git diff --cached --name-only".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(out
            .stdout
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect())
    }

    fn git_commit(&self, message: &str) -> DomainResult<()> {
        let code = self.runner.run_interactive("git", &["commit", "-m", message])?;
        if code != 0 {
            return Err(DomainError::CommandFailed {
                program: "git commit".into(),
                code: Some(code),
                stderr: String::new(),
            });
        }
        Ok(())
    }

    fn git_push(&self) -> DomainResult<i32> {
        self.runner.run_interactive("git", &["push"])
    }
}

impl<R: CommandRunner, F: FileSystem> SyncPort for NativeOpsSystem<R, F> {
    fn drive_sync_status(&self) -> DomainResult<DriveSyncSnapshot> {
        let timer = self
            .runner
            .run("systemctl", &["--user", "is-active", "drive-sync.timer"])?;
        let details = self.runner.run(
            "systemctl",
            &["--user", "status", "drive-sync.timer", "--no-pager", "-l"],
        )?;
        let job = self
            .runner
            .run("systemctl", &["--user", "is-active", "drive-sync.service"])?;
        Ok(DriveSyncSnapshot {
            timer_state: timer.stdout.trim().to_string(),
            timer_details: details.stdout,
            job_state: job.stdout.trim().to_string(),
        })
    }

    fn drive_sync_on(&self) -> DomainResult<()> {
        let out = self
            .runner
            .run("systemctl", &["--user", "start", "drive-sync.timer"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "systemctl --user start drive-sync.timer".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(())
    }

    fn drive_sync_off(&self) -> DomainResult<()> {
        let out = self
            .runner
            .run("systemctl", &["--user", "stop", "drive-sync.timer"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "systemctl --user stop drive-sync.timer".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        let _ = self
            .runner
            .run("systemctl", &["--user", "stop", "drive-sync.service"]);
        let _ = self
            .runner
            .run("systemctl", &["--user", "reset-failed", "drive-sync.service"]);
        Ok(())
    }

    fn drive_sync_now(&self) -> DomainResult<()> {
        let out = self
            .runner
            .run("systemctl", &["--user", "start", "drive-sync.service"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "systemctl --user start drive-sync.service".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(())
    }

    fn run_mypc_watch(&self) -> DomainResult<i32> {
        super::daemons::run_mypc_watch()
    }
}

impl<R: CommandRunner, F: FileSystem> MaintenancePort for NativeOpsSystem<R, F> {
    fn snapshot(&self) -> DomainResult<MaintenanceSnapshot> {
        let installed_packages = self
            .runner
            .run("pacman", &["-Qq"])
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0);

        let failed_system_units = self
            .runner
            .run(
                "systemctl",
                &["--failed", "--no-legend", "--plain", "--no-pager"],
            )
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0);

        let git_branch = self
            .repo_root
            .as_ref()
            .and_then(|r| {
                let s = r.to_string_lossy().into_owned();
                self.runner
                    .run("git", &["-C", &s, "rev-parse", "--abbrev-ref", "HEAD"])
                    .ok()
            })
            .or_else(|| {
                self.runner
                    .run("git", &["rev-parse", "--abbrev-ref", "HEAD"])
                    .ok()
            })
            .filter(|o| o.success())
            .map(|o| o.stdout.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "unknown".into());

        Ok(MaintenanceSnapshot {
            installed_packages,
            failed_system_units,
            git_branch,
        })
    }

    fn run_info_pc(&self, args: &[String]) -> DomainResult<String> {
        if matches!(
            args.first().map(String::as_str),
            Some("-h" | "--help" | "help")
        ) {
            return Ok(
                "info pc\nMenampilkan ringkasan kernel, memori, disk, paket pacman, failed units, dan status git.\n"
                    .into(),
            );
        }
        let snap = self.snapshot()?;
        let kernel = self
            .runner
            .run("uname", &["-r"])
            .map(|o| o.stdout.trim().to_string())
            .unwrap_or_else(|_| "unknown".into());
        let foreign = self
            .runner
            .run("pacman", &["-Qm"])
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0);
        let root_disk = self
            .runner
            .run("df", &["-h", "/"])
            .ok()
            .and_then(|o| o.stdout.lines().nth(1).map(String::from))
            .unwrap_or_else(|| "unavailable".into());
        let mem_avail = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|txt| {
                txt.lines()
                    .find(|l| l.starts_with("MemAvailable:"))
                    .map(|l| l.trim().to_string())
            })
            .unwrap_or_else(|| "MemAvailable: n/a".into());
        Ok(format!(
            "KERNEL          : {kernel}\n\
             PACKAGES        : {} total ({foreign} foreign/AUR)\n\
             FAILED_UNITS    : {}\n\
             GIT_BRANCH      : {}\n\
             MEMORY          : {mem_avail}\n\
             DISK_ROOT       : {root_disk}\n",
            snap.installed_packages, snap.failed_system_units, snap.git_branch
        ))
    }

    fn run_clean_pc(&self, args: &[String]) -> DomainResult<String> {
        if matches!(
            args.first().map(String::as_str),
            Some("-h" | "--help" | "help")
        ) {
            return Ok(
                "clean pc [--preview | --apply]\n\
                 Membersihkan cache disposable yang aman (thumbnails, pip, fontconfig, shader cache, paccache).\n\
                 Mempertahankan cookies/login browser, runtime/model terpasang, dan arsip recovery.\n"
                    .into(),
            );
        }
        let apply = args.iter().any(|a| a == "--apply" || a == "--yes");
        let home = self
            .fs
            .home_dir()
            .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
        let cache = home.join(".cache");
        // Strictly allowlisted disposable caches; never touches browser login/cookies/sessions or models.
        let targets = [
            cache.join("thumbnails"),
            cache.join("pip"),
            cache.join("fontconfig"),
            cache.join("mesa_shader_cache"),
            cache.join("mesa_shader_cache_db"),
        ];

        let mut total_bytes = 0u64;
        let mut out = String::new();
        out.push_str(if apply {
            "CLEAN_MODE=APPLY\n"
        } else {
            "CLEAN_MODE=PREVIEW (jalankan `clean pc --apply` untuk eksekusi)\n"
        });
        for dir in &targets {
            if !dir.is_dir() {
                continue;
            }
            let bytes = if apply {
                Self::clear_dir_contents(dir)
            } else {
                Self::dir_size_bytes(dir)
            };
            total_bytes = total_bytes.saturating_add(bytes);
            out.push_str(&format!(
                "  {:<45} {:.2} MiB\n",
                dir.display(),
                bytes as f64 / (1024.0 * 1024.0)
            ));
        }
        if apply && Self::program_in_path("paccache") {
            let _ = self.runner.run_interactive("sudo", &["paccache", "-rk2"]);
        }
        out.push_str(&format!(
            "CLEAN_TOTAL={:.2} MiB\nBROWSER_AND_RECOVERY=PRESERVED\n",
            total_bytes as f64 / (1024.0 * 1024.0)
        ));
        Ok(out)
    }

    fn run_update_pc(&self, args: &[String]) -> DomainResult<String> {
        if matches!(
            args.first().map(String::as_str),
            Some("-h" | "--help" | "help")
        ) {
            return Ok(
                "update pc [--git-only | --packages-only | --dry-run]\n\
                 1) Publish perubahan repo satu file per commit (dengan Co-authored-by Enliani).\n\
                 2) Jalankan native package update (yay -Syu, lewati python-dlib/cuda).\n"
                    .into(),
            );
        }
        let git_only = args.iter().any(|a| a == "--git-only");
        let packages_only = args.iter().any(|a| a == "--packages-only");
        let dry_run = args.iter().any(|a| a == "--dry-run");
        let mut out = String::new();

        if !packages_only {
            let repo = self
                .repo_root
                .as_ref()
                .ok_or_else(|| DomainError::NotFound("arch-blueprint repo root not found".into()))?;
            let repo_str = repo.to_string_lossy().into_owned();
            let status = self
                .runner
                .run("git", &["-C", &repo_str, "status", "--porcelain", "-uall"])?;
            let changed: Vec<String> = status
                .stdout
                .lines()
                .filter(|l| l.len() > 3)
                .map(|l| l[3..].trim().trim_matches('"').to_string())
                .filter(|p| !p.is_empty() && !p.ends_with(".lock"))
                .collect();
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
                    let add = self
                        .runner
                        .run("git", &["-C", &repo_str, "add", "-A", "--", file])?;
                    if !add.success() {
                        return Err(DomainError::CommandFailed {
                            program: format!("git add {file}"),
                            code: add.status_code,
                            stderr: format!("{} {}", add.stderr.trim(), add.stdout.trim())
                                .trim()
                                .to_string(),
                        });
                    }
                    // Skip cleanly if file has no staged diff against HEAD.
                    let has_no_diff = self
                        .runner
                        .run("git", &["-C", &repo_str, "diff", "--cached", "--quiet", "--", file])?
                        .success();
                    if has_no_diff {
                        continue;
                    }
                    let msg = format!("Update {file}\n\n{CO_AUTHOR_TRAILER}");
                    let commit = self.runner.run(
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
                let has_upstream = self
                    .runner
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
                    self.runner
                        .run_interactive("git", &["-C", &repo_str, "push"])?
                } else {
                    self.runner
                        .run_interactive("git", &["-C", &repo_str, "push", "-u", "origin", "HEAD"])?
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
                let code = self.runner.run_interactive(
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
            }
        }

        out.push_str("UPDATE_PC=PASS\n");
        Ok(out)
    }

    fn run_ram_audit(&self, args: &[String]) -> DomainResult<String> {
        if matches!(
            args.first().map(String::as_str),
            Some("-h" | "--help" | "help")
        ) {
            return Ok(
                "ram-audit\nAudit konsumsi RAM berbasis PSS (MB/GB desimal) per cgroup app slice dan total sistem.\n"
                    .into(),
            );
        }
        let uid = super::posix::current_uid();
        let app_slice = PathBuf::from(format!(
            "/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice"
        ));
        let fmt_dec = |bytes: u64| -> String {
            let mb = bytes as f64 / 1_000_000.0;
            if mb >= 1000.0 {
                format!("{:.2} GB ({:.1} MB)", bytes as f64 / 1_000_000_000.0, mb)
            } else {
                format!("{mb:.1} MB")
            }
        };
        let pss_bytes = |pid: u32| -> u64 {
            let Ok(text) = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) else {
                return 0;
            };
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("Pss:") {
                    if let Some(kb_str) = rest.split_whitespace().next() {
                        if let Ok(kb) = kb_str.parse::<u64>() {
                            return kb * 1024;
                        }
                    }
                }
            }
            0
        };
        let mut slices: Vec<(String, usize, u64)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&app_slice) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let Ok(procs) = fs::read_to_string(p.join("cgroup.procs")) else {
                    continue;
                };
                let mut total = 0u64;
                let mut count = 0usize;
                for line in procs.lines() {
                    if let Ok(pid) = line.trim().parse::<u32>() {
                        count += 1;
                        total = total.saturating_add(pss_bytes(pid));
                    }
                }
                if count > 0 {
                    slices.push((name, count, total));
                }
            }
        }
        slices.sort_by(|a, b| b.2.cmp(&a.2));
        let mut out = String::from("RAM AUDIT (PSS decimal)\n");
        for (name, count, bytes) in slices.iter().take(20) {
            out.push_str(&format!(
                "  {:<42} {:>3} proc  {}\n",
                name,
                count,
                fmt_dec(*bytes)
            ));
        }
        if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
            let mut total_kb = 0u64;
            let mut avail_kb = 0u64;
            for line in meminfo.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    total_kb = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                    avail_kb = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                }
            }
            let used_bytes = total_kb.saturating_sub(avail_kb) * 1024;
            let total_bytes = total_kb * 1024;
            out.push_str(&format!(
                "SYSTEM_USED={} / {}\n",
                fmt_dec(used_bytes),
                fmt_dec(total_bytes)
            ));
        }
        Ok(out)
    }

    fn run_hardware_snapshot(&self, args: &[String]) -> DomainResult<String> {
        super::daemons::run_hardware_snapshot(args)
    }
}

impl<R: CommandRunner, F: FileSystem> PhonePort for NativeOpsSystem<R, F> {
    fn phone_status(&self) -> DomainResult<PhoneSnapshot> {
        Ok(PhoneSnapshot {
            adb_available: Self::program_in_path("adb"),
            kdeconnect_available: Self::program_in_path("kdeconnect-cli"),
            scrcpy_available: Self::program_in_path("scrcpy"),
        })
    }

    fn run_hp(&self, args: &[String]) -> DomainResult<String> {
        match args.first().map(String::as_str) {
            Some("-h" | "--help" | "help") => {
                Ok("hp [status|on|off]\nKontrol mirroring HP Android via adb + scrcpy.\n".into())
            }
            None | Some("status") => {
                let devs = self.runner.run("adb", &["devices", "-l"])?;
                Ok(devs.stdout)
            }
            Some("on") => {
                let _ = Command::new("scrcpy")
                    .args(["--window-title", "HP Android"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| DomainError::Io(format!("spawn scrcpy failed: {e}")))?;
                Ok("HP=ON (scrcpy started)\n".into())
            }
            Some("off") => {
                let _ = self.runner.run("pkill", &["-x", "scrcpy"]);
                Ok("HP=OFF\n".into())
            }
            Some(other) => Err(DomainError::InvalidArgument(format!("hp: invalid `{other}`"))),
        }
    }

    fn run_hp_kde(&self, args: &[String]) -> DomainResult<String> {
        match args.first().map(String::as_str) {
            Some("-h" | "--help" | "help") => {
                Ok("hp-kde [status|refresh|ping|clip]\nKontrol KDE Connect native.\n".into())
            }
            None | Some("status") => Ok(self.runner.run("kdeconnect-cli", &["-l"])?.stdout),
            Some("refresh") => Ok(self.runner.run("kdeconnect-cli", &["--refresh"])?.stdout),
            Some("ping") => {
                let id = self
                    .runner
                    .run("kdeconnect-cli", &["-a", "--id-only"])?
                    .stdout
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if id.is_empty() {
                    return Err(DomainError::NotFound(
                        "tidak ada perangkat KDE Connect yang aktif.".into(),
                    ));
                }
                Ok(self
                    .runner
                    .run("kdeconnect-cli", &["-d", &id, "--ping"])?
                    .stdout)
            }
            Some("clip") => {
                let id = self
                    .runner
                    .run("kdeconnect-cli", &["-a", "--id-only"])?
                    .stdout
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if id.is_empty() {
                    return Err(DomainError::NotFound(
                        "tidak ada perangkat KDE Connect yang aktif.".into(),
                    ));
                }
                Ok(self
                    .runner
                    .run("kdeconnect-cli", &["-d", &id, "--send-clipboard"])?
                    .stdout)
            }
            Some(other) => Err(DomainError::InvalidArgument(format!(
                "hp-kde: invalid `{other}`"
            ))),
        }
    }

    fn run_hp_wireless(&self, args: &[String]) -> DomainResult<String> {
        match args.first().map(String::as_str) {
            Some("-h" | "--help" | "help") => Ok(
                "hp-wireless [status|scan|connect <host:port>]\nDiscovery Avahi ADB TLS + koneksi nirkabel.\n"
                    .into(),
            ),
            None | Some("status" | "scan") => {
                let out = self
                    .runner
                    .run("avahi-browse", &["-prt", "_adb-tls-connect._tcp"])?;
                if out.stdout.trim().is_empty() {
                    Ok("HP_WIRELESS=NO_ADB_TLS_ADVERTISEMENT\n".into())
                } else {
                    Ok(out.stdout)
                }
            }
            Some("connect") => {
                let endpoint = args.get(1).ok_or_else(|| {
                    DomainError::InvalidArgument("Usage: hp-wireless connect <host:port>".into())
                })?;
                Ok(self.runner.run("adb", &["connect", endpoint])?.stdout)
            }
            Some(other) => Err(DomainError::InvalidArgument(format!(
                "hp-wireless: invalid `{other}`"
            ))),
        }
    }

    fn run_cast(&self, args: &[String]) -> DomainResult<String> {
        match args.first().map(String::as_str) {
            Some("-h" | "--help" | "help") => {
                Ok("cast [status|on]\nLayar nirkabel (Miracast / gnome-network-displays).\n".into())
            }
            None | Some("status") => Ok(format!(
                "CAST_PROVIDER={}\n",
                if Self::program_in_path("gnome-network-displays") {
                    "READY"
                } else {
                    "MISSING"
                }
            )),
            Some("on") => {
                let _ = Command::new("gnome-network-displays")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| DomainError::Io(format!("gnome-network-displays: {e}")))?;
                Ok("CAST=LAUNCHED\n".into())
            }
            Some(other) => Err(DomainError::InvalidArgument(format!("cast: invalid `{other}`"))),
        }
    }

    fn run_kirim(&self, args: &[String]) -> DomainResult<String> {
        if matches!(
            args.first().map(String::as_str),
            None | Some("-h" | "--help" | "help")
        ) {
            return Ok("kirim <file>\nKirim file ke HP via KDE Connect (fallback adb push).\n".into());
        }
        let file = &args[0];
        let id = self
            .runner
            .run("kdeconnect-cli", &["-a", "--id-only"])
            .ok()
            .and_then(|o| o.stdout.lines().next().map(|s| s.trim().to_string()))
            .unwrap_or_default();
        if !id.is_empty() {
            let out = self
                .runner
                .run("kdeconnect-cli", &["-d", &id, "--share", file])?;
            if out.success() {
                return Ok(format!("KIRIM=OK (kdeconnect -> {id})\n"));
            }
        }
        let out = self
            .runner
            .run("adb", &["push", file, "/sdcard/Download/"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "adb push".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(out.stdout)
    }

    fn run_terima(&self, args: &[String]) -> DomainResult<String> {
        if matches!(
            args.first().map(String::as_str),
            Some("-h" | "--help" | "help")
        ) {
            return Ok("terima [remote_path [local_dir]]\nAmbil file dari HP via adb pull.\n".into());
        }
        let remote = args
            .first()
            .map(String::as_str)
            .unwrap_or("/sdcard/Download/");
        let local = args.get(1).map(String::as_str).unwrap_or(".");
        let out = self.runner.run("adb", &["pull", remote, local])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "adb pull".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(out.stdout)
    }
}

impl<R: CommandRunner, F: FileSystem> GuestPort for NativeOpsSystem<R, F> {
    fn guest_status(&self) -> DomainResult<GuestSnapshot> {
        let account_present = self
            .fs
            .read_to_string(Path::new("/etc/passwd"))
            .map(|text| text.lines().any(|l| l.starts_with("guest:")))
            .unwrap_or(false);
        let session_helper_installed = Path::new("/usr/local/libexec/arch-guest-session").is_file();
        let pam_gate_present = self
            .fs
            .read_to_string(Path::new("/etc/pam.d/login"))
            .map(|text| text.contains("arch-guest-session"))
            .unwrap_or(false);
        let policy_present = self
            .repo_root
            .as_ref()
            .map(|r| r.join("desired/host/zenbook/guest/features.json").is_file())
            .unwrap_or(false);
        Ok(GuestSnapshot {
            account_present,
            session_helper_installed,
            pam_gate_present,
            policy_present,
        })
    }

    fn verify_guest(&self) -> DomainResult<String> {
        let snap = self.guest_status()?;
        Ok(format!(
            "GUEST_ACCOUNT={}\nGUEST_HELPER={}\nGUEST_PAM_GATE={}\nGUEST_POLICY={}\n",
            if snap.account_present { "PRESENT" } else { "ABSENT" },
            if snap.session_helper_installed { "INSTALLED" } else { "ABSENT" },
            if snap.pam_gate_present { "CONFIGURED" } else { "ABSENT" },
            if snap.policy_present { "READY" } else { "MISSING" }
        ))
    }
}
