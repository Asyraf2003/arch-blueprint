use std::collections::HashSet;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use blueprint_domain::logging::{
    is_past_daily_log, parse_daily_log_date, OS_LOGS_DIR_NAME, OS_LOGS_TODAY_LINK,
};
use blueprint_domain::{DomainError, DomainResult, LogEvent};
use blueprint_ports::LogPort;

use super::posix::local_date_and_timestamp;

pub fn default_os_logs_dir(home: &Path) -> PathBuf {
    home.join(OS_LOGS_DIR_NAME)
}

pub fn today_local_ymd() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    local_date_and_timestamp(secs).0
}

/// Inspects or prunes daily log files (`YYYY-MM-DD.log`) strictly older than `today_ymd`.
/// Today's log file and the `today.log` symlink are always preserved.
pub fn prune_past_os_logs(dir: &Path, today_ymd: &str, apply: bool) -> (usize, u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_past_daily_log(&name, today_ymd) {
            continue;
        }
        let size = meta.len();
        if apply {
            if fs::remove_file(&path).is_ok() {
                count += 1;
                bytes = bytes.saturating_add(size);
            }
        } else {
            count += 1;
            bytes = bytes.saturating_add(size);
        }
    }
    (count, bytes)
}

pub struct FileLogAdapter {
    root: PathBuf,
    single_file: bool,
}

impl FileLogAdapter {
    /// Default operator daily OS error-log directory at `~/.os-logs/`.
    pub fn default_user_path() -> Self {
        let dir = env::var_os("HOME")
            .map(|h| default_os_logs_dir(&PathBuf::from(h)))
            .unwrap_or_else(|| PathBuf::from("/tmp/os-logs"));
        Self {
            root: dir,
            single_file: false,
        }
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        Self {
            root: dir,
            single_file: false,
        }
    }

    /// Backwards-compatible constructor: `.log` path uses single-file mode; directory uses daily logs.
    pub fn with_path(path: PathBuf) -> Self {
        let is_file = path.extension().and_then(|e| e.to_str()) == Some("log");
        Self {
            root: path,
            single_file: is_file,
        }
    }

    fn ensure_dir(&self) -> DomainResult<()> {
        let dir = if self.single_file {
            self.root.parent().unwrap_or_else(|| Path::new("/tmp"))
        } else {
            self.root.as_path()
        };
        fs::create_dir_all(dir)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", dir.display())))?;
        if !self.single_file {
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        }
        Ok(())
    }

    fn active_file_for_ymd(&self, ymd: &str) -> PathBuf {
        if self.single_file {
            self.root.clone()
        } else {
            self.root.join(format!("{ymd}.log"))
        }
    }

    fn update_today_symlink(&self, ymd: &str) {
        if self.single_file {
            return;
        }
        let link = self.root.join(OS_LOGS_TODAY_LINK);
        let tmp = self.root.join(".today.log.tmp");
        let target = PathBuf::from(format!("{ymd}.log"));
        let _ = fs::remove_file(&tmp);
        if symlink(&target, &tmp).is_ok() {
            let _ = fs::rename(&tmp, &link);
        }
    }

    fn append_lines(&self, ymd: &str, lines: &[String]) -> DomainResult<()> {
        if lines.is_empty() {
            return Ok(());
        }
        self.ensure_dir()?;
        let path = self.active_file_for_ymd(ymd);
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| DomainError::Io(format!("open {}: {e}", path.display())))?;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        for line in lines {
            writeln!(file, "{line}")
                .map_err(|e| DomainError::Io(format!("write {}: {e}", path.display())))?;
        }
        self.update_today_symlink(ymd);
        Ok(())
    }

    fn collect_arch_c_errors_today() -> Vec<String> {
        let mut collected = Vec::new();
        let probes: &[(&str, &[&str], &str)] = &[
            (
                "journalctl",
                &[
                    "-p",
                    "err..emerg",
                    "--since",
                    "today",
                    "--no-pager",
                    "-n",
                    "80",
                    "-o",
                    "short-iso",
                ],
                "ARCH-C/SYS",
            ),
            (
                "journalctl",
                &[
                    "--user",
                    "-p",
                    "err..emerg",
                    "--since",
                    "today",
                    "--no-pager",
                    "-n",
                    "80",
                    "-o",
                    "short-iso",
                ],
                "ARCH-C/USER",
            ),
            (
                "systemctl",
                &["--failed", "--no-legend", "--plain", "--no-pager"],
                "ARCH-C/UNIT-SYS",
            ),
            (
                "systemctl",
                &["--user", "--failed", "--no-legend", "--plain", "--no-pager"],
                "ARCH-C/UNIT-USER",
            ),
        ];
        for &(prog, args, tag) in probes {
            let Ok(out) = Command::new(prog).args(args).output() else {
                continue;
            };
            if !out.status.success() {
                continue;
            }
            for raw in String::from_utf8_lossy(&out.stdout).lines() {
                let line = raw.trim();
                if line.is_empty()
                    || line.starts_with("-- No entries --")
                    || line.starts_with("-- Boot ")
                {
                    continue;
                }
                collected.push(format!("[{tag}] {line}"));
            }
        }
        collected
    }
}

impl LogPort for FileLogAdapter {
    fn record(&self, event: &LogEvent) {
        let (ymd, stamp) = local_date_and_timestamp(event.timestamp_secs as i64);
        let line = event.format_line_with_stamp(&stamp);
        let _ = self.append_lines(&ymd, &[line]);
    }

    fn sync_system_errors(&self) -> DomainResult<usize> {
        self.ensure_dir()?;
        let ymd = today_local_ymd();
        let path = self.active_file_for_ymd(&ymd);
        let existing: HashSet<String> = fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect();
        let fresh: Vec<String> = Self::collect_arch_c_errors_today()
            .into_iter()
            .filter(|line| !existing.contains(line))
            .collect();
        let added = fresh.len();
        if !fresh.is_empty() {
            self.append_lines(&ymd, &fresh)?;
        } else {
            // Ensure today's file and symlink exist so ~/.os-logs/today.log is always clickable.
            if !path.exists() {
                let _ = OpenOptions::new().create(true).append(true).open(&path);
                let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
            }
            self.update_today_symlink(&ymd);
        }
        Ok(added)
    }

    fn tail(&self, max_lines: usize) -> DomainResult<Vec<String>> {
        if self.single_file {
            if !self.root.exists() {
                return Ok(Vec::new());
            }
            let content = fs::read_to_string(&self.root)
                .map_err(|err| DomainError::Io(format!("read {}: {err}", self.root.display())))?;
            let lines: Vec<String> = content.lines().map(String::from).collect();
            let start = lines.len().saturating_sub(max_lines);
            return Ok(lines[start..].to_vec());
        }

        if !self.root.is_dir() {
            return Ok(Vec::new());
        }
        let mut dated_files: Vec<(String, PathBuf)> = Vec::new();
        if let Ok(rd) = fs::read_dir(&self.root) {
            for entry in rd.flatten() {
                let p = entry.path();
                let Ok(meta) = fs::symlink_metadata(&p) else {
                    continue;
                };
                if meta.file_type().is_symlink() || !meta.is_file() {
                    continue;
                }
                let fname = entry.file_name().to_string_lossy().into_owned();
                if let Some(date) = parse_daily_log_date(&fname) {
                    dated_files.push((date.to_string(), p));
                }
            }
        }
        dated_files.sort_by(|a, b| a.0.cmp(&b.0));

        let mut all_lines = Vec::new();
        for (_, path) in dated_files {
            if let Ok(content) = fs::read_to_string(&path) {
                for line in content.lines() {
                    all_lines.push(line.to_string());
                }
            }
        }
        let start = all_lines.len().saturating_sub(max_lines);
        Ok(all_lines[start..].to_vec())
    }

    fn location(&self) -> String {
        let ymd = today_local_ymd();
        self.active_file_for_ymd(&ymd).display().to_string()
    }
}
