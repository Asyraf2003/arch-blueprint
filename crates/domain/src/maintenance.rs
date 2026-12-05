use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaintenanceRoute {
    Help(&'static str),
    UpdatePc(Vec<String>),
    InfoPc(Vec<String>),
    CleanPc(Vec<String>),
    RamAudit(Vec<String>),
    HardwareSnapshot(Vec<String>),
    Recovery(Vec<String>),
    Hostname(Vec<String>),
}

pub fn parse_maintenance_args(command: &str, args: &[String]) -> DomainResult<MaintenanceRoute> {
    match command {
        "update" => match args.first().map(String::as_str) {
            Some("pc") => Ok(MaintenanceRoute::UpdatePc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: update pc [--git-only | --packages-only | --dry-run]\nDetails: update-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: update pc [options]".into())),
        },
        "update-pc" => Ok(MaintenanceRoute::UpdatePc(args.to_vec())),
        "info" => match args.first().map(String::as_str) {
            Some("pc") => Ok(MaintenanceRoute::InfoPc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: info pc [--full | --open]\nDetails: info-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: info pc [options]".into())),
        },
        "info-pc" => Ok(MaintenanceRoute::InfoPc(args.to_vec())),
        "clean" => match args.first().map(String::as_str) {
            None => Ok(MaintenanceRoute::CleanPc(vec!["--preview".to_string()])),
            Some("pc" | "system") => Ok(MaintenanceRoute::CleanPc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: clean pc [--preview | --apply]\nDetails: clean-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: clean pc [options]".into())),
        },
        "clean-pc" => Ok(MaintenanceRoute::CleanPc(args.to_vec())),
        "ram-audit" => Ok(MaintenanceRoute::RamAudit(args.to_vec())),
        "laptop-hardware-snapshot" => Ok(MaintenanceRoute::HardwareSnapshot(args.to_vec())),
        "recovery" => Ok(MaintenanceRoute::Recovery(args.to_vec())),
        "hostname" => Ok(MaintenanceRoute::Hostname(args.to_vec())),
        other => Err(DomainError::NotFound(format!(
            "maintenance: unknown command `{other}`"
        ))),
    }
}

/// Returns a reason string if `path` or `content` looks like private/secret material
/// that must never be published to Git.
pub fn detect_secret(path: &str, content: &str) -> Option<&'static str> {
    let lower_path = path.to_ascii_lowercase();
    let file_name = lower_path.rsplit('/').next().unwrap_or(&lower_path);

    if file_name.starts_with(".env")
        || file_name.ends_with(".key")
        || file_name.ends_with(".pem")
        || file_name.ends_with(".p12")
        || file_name.ends_with(".kdbx")
        || file_name.contains("privatekey")
        || file_name.contains("presharedkey")
    {
        return Some("private/credential filename blocked from Git publication");
    }

    // PEM private keys & known token prefixes (constructed via concat! so this file never self-triggers)
    for needle in [
        concat!("-----BEGIN ", "PRIVATE KEY-----"),
        concat!("-----BEGIN RSA ", "PRIVATE KEY-----"),
        concat!("-----BEGIN OPENSSH ", "PRIVATE KEY-----"),
        concat!("-----BEGIN EC ", "PRIVATE KEY-----"),
        concat!("-----BEGIN PGP ", "PRIVATE KEY BLOCK-----"),
        concat!("AGE-SECRET-", "KEY-1"),
        concat!("gh", "p_"),
        concat!("gh", "o_"),
        concat!("github_", "pat_"),
        concat!("sk-", "ant-"),
    ] {
        if content.contains(needle) {
            return Some("literal private key or API token detected");
        }
    }

    // Embedded basic-auth credentials in URLs: http(s)://user:pass@host
    for scheme in ["http://", "https://"] {
        let mut rest = content;
        while let Some(idx) = rest.find(scheme) {
            let after = &rest[idx + scheme.len()..];
            let end = after
                .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | '>' | '/'))
                .unwrap_or(after.len());
            let authority = &after[..end];
            if let Some((userinfo, host)) = authority.split_once('@') {
                let is_doc_host = host.eq_ignore_ascii_case("example.com")
                    || host.eq_ignore_ascii_case("example.org")
                    || host.eq_ignore_ascii_case("example.net");
                if !is_doc_host {
                    if let Some((u, p)) = userinfo.split_once(':') {
                        if !u.is_empty() && !p.is_empty() {
                            return Some("embedded URL credentials detected");
                        }
                    }
                }
            }
            rest = &after[end..];
        }
    }

    // Key=value / JSON secret fields with literal non-template values.
    // Skip Rust/Python/Shell source code files where field names appear in parser logic.
    let is_code = lower_path.ends_with(".rs")
        || lower_path.ends_with(".py")
        || lower_path.ends_with(".sh")
        || lower_path.ends_with(".md");
    if !is_code {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            let sep = trimmed.find('=').or_else(|| trimmed.find(':'));
            let Some(pos) = sep else { continue };
            let key = trimmed[..pos]
                .trim()
                .trim_matches(|c| matches!(c, '"' | '\'' | '{' | '[' | ' '))
                .to_ascii_lowercase();
            let is_secret_key = matches!(
                key.as_str(),
                "password"
                    | "passwd"
                    | "secret"
                    | "api_key"
                    | "access_token"
                    | "refresh_token"
                    | "oauth_token"
                    | "client_secret"
                    | "private_key"
                    | "privatekey"
                    | "presharedkey"
            ) || key.ends_with("_password")
                || key.ends_with("_secret")
                || key.ends_with("_token")
                || key.ends_with("_private_key");
            if !is_secret_key {
                continue;
            }
            let val = trimmed[pos + 1..]
                .trim()
                .trim_end_matches([',', '}', ']', ';'])
                .trim()
                .trim_matches(['"', '\'', ';']);
            let is_placeholder = val.is_empty()
                || val.starts_with('$')
                || val.starts_with('%')
                || val.starts_with('<')
                || val.starts_with('{')
                || matches!(val, "null" | "None" | "false" | "true" | "basic");
            if !is_placeholder {
                return Some("literal secret/password field value detected");
            }
        }
    }

    None
}

/// Compare two `infopc.md` documents ignoring volatile per-second ticks
/// (`Diperbarui`, `Uptime / Load`, `RAM Terpakai`, `Swap`) so files are rewritten
/// only when actual machine state/config/packages/services change.
pub fn infopc_semantically_equal(existing: &str, candidate: &str) -> bool {
    fn normalize(text: &str) -> Vec<&str> {
        text.lines()
            .filter(|l| {
                !l.starts_with("> Diperbarui:")
                    && !l.starts_with("<!-- updated:")
                    && !l.starts_with("| Uptime / Load |")
                    && !l.starts_with("| RAM Terpakai / Total |")
                    && !l.starts_with("| Swap |")
            })
            .collect()
    }
    normalize(existing) == normalize(candidate)
}
