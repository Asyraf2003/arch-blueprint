use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaintenanceRoute {
    Help(&'static str),
    UpdatePc(Vec<String>),
    InfoPc(Vec<String>),
    CleanPc(Vec<String>),
    RamAudit(Vec<String>),
    HardwareSnapshot(Vec<String>),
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
                .trim_end_matches(|c| matches!(c, ',' | '}' | ']' | ';'))
                .trim()
                .trim_matches(|c| matches!(c, '"' | '\'' | ';'));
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

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render_inline_md(line: &str) -> String {
    let escaped = escape_html(line);
    let mut out = String::with_capacity(escaped.len() + 16);
    let chars: Vec<char> = escaped.chars().collect();
    let mut i = 0;
    let mut in_code = false;
    let mut in_bold = false;

    while i < chars.len() {
        if chars[i] == '`' {
            in_code = !in_code;
            out.push_str(if in_code { "<code>" } else { "</code>" });
            i += 1;
        } else if !in_code && i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            in_bold = !in_bold;
            out.push_str(if in_bold { "<strong>" } else { "</strong>" });
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    if in_code {
        out.push_str("</code>");
    }
    if in_bold {
        out.push_str("</strong>");
    }
    out
}

/// Renders `infopc.md` into a standalone dark-mode HTML document (`infopc.html`)
/// requiring zero background web server (0 KB idle RAM).
pub fn render_infopc_html(md: &str, md_filename: &str) -> String {
    let mut body = String::new();
    let mut in_code_block = false;
    let mut in_list = false;
    let mut in_table = false;
    let mut table_header_done = false;

    let close_containers = |body: &mut String, in_list: &mut bool, in_table: &mut bool, th: &mut bool| {
        if *in_list {
            body.push_str("</ul>\n");
            *in_list = false;
        }
        if *in_table {
            body.push_str("</tbody></table>\n");
            *in_table = false;
            *th = false;
        }
    };

    for line in md.lines() {
        if line.starts_with("```") {
            close_containers(&mut body, &mut in_list, &mut in_table, &mut table_header_done);
            if in_code_block {
                body.push_str("</code></pre>\n");
                in_code_block = false;
            } else {
                body.push_str("<pre><code>");
                in_code_block = true;
            }
            continue;
        }
        if in_code_block {
            body.push_str(&escape_html(line));
            body.push('\n');
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            close_containers(&mut body, &mut in_list, &mut in_table, &mut table_header_done);
            continue;
        }

        if let Some(h1) = trimmed.strip_prefix("# ") {
            close_containers(&mut body, &mut in_list, &mut in_table, &mut table_header_done);
            body.push_str(&format!("<h1>{}</h1>\n", render_inline_md(h1)));
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            close_containers(&mut body, &mut in_list, &mut in_table, &mut table_header_done);
            body.push_str(&format!("<h2>{}</h2>\n", render_inline_md(h2)));
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            close_containers(&mut body, &mut in_list, &mut in_table, &mut table_header_done);
            body.push_str(&format!("<h3>{}</h3>\n", render_inline_md(h3)));
        } else if let Some(quote) = trimmed.strip_prefix("> ") {
            close_containers(&mut body, &mut in_list, &mut in_table, &mut table_header_done);
            body.push_str(&format!("<p class=\"meta\">{}</p>\n", render_inline_md(quote)));
        } else if trimmed.starts_with('|') && trimmed.ends_with('|') {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            let cells: Vec<&str> = trimmed
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            let is_sep = cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':')));
            if is_sep {
                continue;
            }
            if !in_table {
                body.push_str("<table><thead><tr>");
                for c in &cells {
                    body.push_str(&format!("<th>{}</th>", render_inline_md(c)));
                }
                body.push_str("</tr></thead><tbody>\n");
                in_table = true;
                table_header_done = true;
            } else {
                let _ = table_header_done;
                body.push_str("<tr>");
                for c in &cells {
                    let cls = match *c {
                        "OK" | "active" | "READY" | "ON" | "PRESENT" | "PASS" => " class=\"ok\"",
                        "WARN" | "OFF" | "inactive" | "ABSENT" => " class=\"muted\"",
                        "FAIL" | "failed" => " class=\"bad\"",
                        _ => "",
                    };
                    body.push_str(&format!("<td{cls}>{}</td>", render_inline_md(c)));
                }
                body.push_str("</tr>\n");
            }
        } else if let Some(item) = trimmed.strip_prefix("- ") {
            if in_table {
                body.push_str("</tbody></table>\n");
                in_table = false;
                table_header_done = false;
            }
            if !in_list {
                body.push_str("<ul>\n");
                in_list = true;
            }
            body.push_str(&format!("<li>{}</li>\n", render_inline_md(item)));
        } else {
            close_containers(&mut body, &mut in_list, &mut in_table, &mut table_header_done);
            body.push_str(&format!("<p>{}</p>\n", render_inline_md(trimmed)));
        }
    }
    close_containers(&mut body, &mut in_list, &mut in_table, &mut table_header_done);
    if in_code_block {
        body.push_str("</code></pre>\n");
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Info PC — Arch Blueprint Rust Engine</title>
<style>
  :root {{
    --bg: #0b0d10; --panel: #12161c; --border: #232a35;
    --fg: #e6edf3; --muted: #8b949e; --accent: #58a6ff;
    --ok: #3fb950; --bad: #f85149;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; padding: 32px 20px 64px;
    background: var(--bg); color: var(--fg);
    font: 14px/1.6 "DejaVu Sans Mono", ui-monospace, SFMono-Regular, monospace;
  }}
  main {{ max-width: 980px; margin: 0 auto; }}
  h1 {{ font-size: 22px; margin: 0 0 8px; letter-spacing: -0.02em; }}
  h2 {{
    font-size: 15px; margin: 28px 0 10px; padding-bottom: 6px;
    border-bottom: 1px solid var(--border); color: var(--accent);
    text-transform: uppercase; letter-spacing: 0.04em;
  }}
  h3 {{ font-size: 14px; margin: 18px 0 8px; color: var(--fg); }}
  p.meta {{ color: var(--muted); margin: 4px 0 18px; font-size: 13px; }}
  .topbar {{
    display: flex; justify-content: space-between; align-items: center;
    padding: 10px 14px; margin-bottom: 20px; background: var(--panel);
    border: 1px solid var(--border); border-radius: 6px; font-size: 12px;
  }}
  .topbar a {{ color: var(--accent); text-decoration: none; }}
  .topbar a:hover {{ text-decoration: underline; }}
  table {{
    width: 100%; border-collapse: collapse; margin: 8px 0 16px;
    background: var(--panel); border: 1px solid var(--border);
  }}
  th, td {{
    text-align: left; padding: 8px 12px; border-bottom: 1px solid var(--border);
    vertical-align: top;
  }}
  th {{ color: var(--muted); font-weight: 600; font-size: 12px; text-transform: uppercase; }}
  tr:last-child td {{ border-bottom: none; }}
  td.ok {{ color: var(--ok); font-weight: 600; }}
  td.muted {{ color: var(--muted); }}
  td.bad {{ color: var(--bad); font-weight: 600; }}
  code {{
    background: #1a2029; padding: 1px 5px; border-radius: 3px; font-size: 13px;
  }}
  pre {{
    background: var(--panel); border: 1px solid var(--border);
    padding: 12px 14px; overflow-x: auto; border-radius: 6px;
  }}
  pre code {{ background: none; padding: 0; }}
  ul {{ margin: 6px 0 14px 20px; padding: 0; }}
  li {{ margin: 3px 0; }}
</style>
</head>
<body>
<main>
  <div class="topbar">
    <span>Arch Blueprint · Pure-Rust Live System Report</span>
    <span>Sumber Markdown: <a href="{md_filename}">{md_filename}</a></span>
  </div>
  {body}
</main>
</body>
</html>
"#
    )
}
