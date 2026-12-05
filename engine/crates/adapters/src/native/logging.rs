use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use blueprint_domain::{DomainError, DomainResult, LogEvent};
use blueprint_ports::LogPort;

pub struct FileLogAdapter {
    path: PathBuf,
}

impl FileLogAdapter {
    pub fn default_user_path() -> Self {
        let base = env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        Self {
            path: base.join("arch-blueprint/engine.log"),
        }
    }

    pub fn with_path(path: PathBuf) -> Self {
        Self { path }
    }
}

impl LogPort for FileLogAdapter {
    fn record(&self, event: &LogEvent) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = writeln!(file, "{}", event.format_line());
        }
    }

    fn tail(&self, max_lines: usize) -> DomainResult<Vec<String>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let content = fs::read_to_string(&self.path)
            .map_err(|err| DomainError::Io(format!("read {}: {err}", self.path.display())))?;
        let lines: Vec<String> = content.lines().map(String::from).collect();
        let start = lines.len().saturating_sub(max_lines);
        Ok(lines[start..].to_vec())
    }

    fn location(&self) -> String {
        self.path.display().to_string()
    }
}
