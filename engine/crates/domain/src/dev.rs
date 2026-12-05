use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MariaAction {
    Help,
    Start,
    Stop,
    Restart,
    StackStatus,
    MariaStatus,
    PhpStatus,
    NginxStatus,
    Usage,
}

pub fn parse_maria_args(args: &[String]) -> MariaAction {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => MariaAction::Help,
        Some("start") => MariaAction::Start,
        Some("stop") => MariaAction::Stop,
        Some("restart") => MariaAction::Restart,
        Some("stackstatus") => MariaAction::StackStatus,
        Some("status" | "mariadbstatus") => MariaAction::MariaStatus,
        Some("phpstatus") => MariaAction::PhpStatus,
        Some("nginxstatus") => MariaAction::NginxStatus,
        _ => MariaAction::Usage,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaiAction {
    Help,
    Pull(Vec<String>),
    Push { message: Option<String> },
}

pub fn parse_sai_args(args: &[String]) -> DomainResult<SaiAction> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => Ok(SaiAction::Help),
        Some("pull") => Ok(SaiAction::Pull(args[1..].to_vec())),
        Some("push") => {
            let msg = if args.len() > 1 {
                Some(args[1..].join(" "))
            } else {
                None
            };
            Ok(SaiAction::Push { message: msg })
        }
        _ => Err(DomainError::InvalidArgument(
            "Usage:\n  sai pull\n  sai push\n  sai push <optional commit message>".into(),
        )),
    }
}

/// Exact smart commit message heuristic from `desired/host/zenbook/bin/sai`.
pub fn infer_sai_commit_message(changed_files: &[&str]) -> String {
    let non_empty: Vec<&str> = changed_files
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if non_empty.is_empty() {
        return "Update project".to_string();
    }
    if non_empty
        .iter()
        .all(|f| matches!(*f, "composer.lock" | "package-lock.json" | "package.json"))
    {
        return "Update dependencies".to_string();
    }
    if non_empty.iter().all(|f| f.starts_with("tests/")) {
        return "Update tests".to_string();
    }
    if non_empty.len() == 1 {
        let base = non_empty[0].rsplit('/').next().unwrap_or(non_empty[0]);
        return format!("Update {base}");
    }
    "Update project".to_string()
}

pub const MARIA_HELP: &str = "\
maria {start|stop|restart|stackstatus|status|phpstatus|nginxstatus}
Mengendalikan stack MariaDB/PHP-FPM/Nginx native lewat systemd. start/stop/restart membutuhkan sudo.\n";

pub const MARIA_USAGE: &str = "\
maria start
maria stop
maria restart
maria stackstatus
maria status
maria phpstatus
maria nginxstatus\n";

pub const SAI_HELP: &str = "\
sai pull
sai push [pesan commit]
Jalankan di dalam repo. push melakukan git add -A, membuat satu commit lalu git push.
Untuk Blueprint gunakan update pc agar commit dipisah per file.\n";
