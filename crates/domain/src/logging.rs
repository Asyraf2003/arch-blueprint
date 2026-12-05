use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEvent {
    pub timestamp_secs: u64,
    pub level: LogLevel,
    pub domain: String,
    pub command: String,
    pub message: String,
}

impl LogEvent {
    pub fn now(
        level: LogLevel,
        domain: impl Into<String>,
        command: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        let timestamp_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            timestamp_secs,
            level,
            domain: domain.into(),
            command: command.into(),
            message: message.into().replace('\n', " "),
        }
    }

    pub fn format_line(&self) -> String {
        format!(
            "[{}] [{}] [{}/{}] {}",
            self.timestamp_secs, self.level, self.domain, self.command, self.message
        )
    }
}
