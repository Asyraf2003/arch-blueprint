use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

pub const OS_LOGS_DIR_NAME: &str = ".os-logs";
pub const OS_LOGS_TODAY_LINK: &str = "today.log";

pub const OS_LOGS_HELP: &str = "\
blueprint logs [N | sync | --path | --help]
Menampilkan dan menyinkronkan log error harian di ~/.os-logs/YYYY-MM-DD.log
(tautan hari ini: ~/.os-logs/today.log).
Isi log:
  [RUST/*]   : error & event mesin kontrol Rust Arch Blueprint
  [ARCH-C/*] : error pondasi Arch Linux / kernel / systemd (journalctl -p err..emerg)
Retensi clean pc:
  `clean pc` (setelah dikonfirmasi, atau `clean pc --yes`) menghapus log kemarin ke belakang dan mempertahankan log hari ini.\n";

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
            "[{}] [RUST/{}] [{}/{}] {}",
            self.timestamp_secs, self.level, self.domain, self.command, self.message
        )
    }

    pub fn format_line_with_stamp(&self, local_stamp: &str) -> String {
        format!(
            "[{local_stamp}] [RUST/{}] [{}/{}] {}",
            self.level, self.domain, self.command, self.message
        )
    }
}

/// Validates strict `YYYY-MM-DD.log` daily filename and returns the `YYYY-MM-DD` date slice.
pub fn parse_daily_log_date(filename: &str) -> Option<&str> {
    let date = filename.strip_suffix(".log")?;
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    if !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    Some(date)
}

/// Returns true iff `filename` is a daily log file strictly older than `today_ymd`
/// (yesterday and earlier — safe to prune on confirmed `clean pc` while keeping today).
pub fn is_past_daily_log(filename: &str, today_ymd: &str) -> bool {
    match parse_daily_log_date(filename) {
        Some(date) => date < today_ymd,
        None => false,
    }
}
