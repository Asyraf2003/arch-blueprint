use std::collections::{BTreeMap, BTreeSet};

use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsAction {
    Help,
    Status,
    On,
    Off,
    Now,
}

pub fn parse_ds_args(args: &[String]) -> DomainResult<DsAction> {
    match args.first().map(String::as_str) {
        None | Some("status") => Ok(DsAction::Status),
        Some("-h" | "--help" | "help") => Ok(DsAction::Help),
        Some("on") => Ok(DsAction::On),
        Some("off") => Ok(DsAction::Off),
        Some("now") => Ok(DsAction::Now),
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "Usage: ds {{on|off|now|status}} (got `{other}`)"
        ))),
    }
}

pub const DS_HELP: &str = "\
ds [on|off|now|status]
on/off mengendalikan timer Drive Sync; now menjalankan sync saat ini; status hanya membaca.
Tanpa argumen: status. Data tetap memakai engine MYPC dan recovery yang sudah terinisialisasi.\n";

pub const MYPC_ROOT_ID: &str = "1b95ayLXQ00VqYEUof1VO0TElfQFQTTf0";
pub const MYPC_FOLDERS: &[&str] = &[
    "media",
    "music",
    "pictures",
    "documents",
    "videos",
    "downloads",
    "templates",
];
pub const MYPC_MARKER: &str = ".mypc-access";
pub const MYPC_MTIME_TOLERANCE: f64 = 2.0;
pub const MYPC_SNAPSHOT_VERSION: i64 = 1;

pub const MYPC_HELP: &str = "\
mypc-sync {connect [client_secret.json]|init|run|dry-run|status|paths|watch-paths|stage-ai|restore-ai [--force]|recover <folder>}
Sinkronisasi 7 folder Google Drive MYPC (media, music, pictures, documents, videos, downloads, templates).
Otomatis menyiapkan salinan riwayat AI (agy-cli, agy-desktop, codex, claude) ke ~/documents/ai-history tanpa kredensial/cache.
OAuth pribadi: jalankan `mypc-sync connect <file-client_secret.json>`, set env MYPC_CLIENT_ID/MYPC_CLIENT_SECRET, atau tempel saat prompt.
Kebijakan: baru di PC -> upload; baru di Drive -> download; hapus di PC -> tetap di Drive (0,5);
hapus di Drive -> arsip ke ~/.history/mypc lalu hapus di PC (0,0); konflik -> simpan salinan .conflictN.\n";

pub const AI_HISTORY_SUBDIR: &str = "ai-history";
pub const AI_HISTORY_SQLITE_COOLDOWN_SECS: f64 = 900.0;

pub const AI_HISTORY_README: &str = "\
AI HISTORY BACKUP (MYPC Drive Sync — Level 4 Clean Allowlist)
=============================================================
Folder ini disinkronkan otomatis bersama Drive Sync MYPC (`mypc-sync run` / `ds`).
Hanya riwayat chat, artefak, memori, dan indeks sesi yang disalin.
Kredensial login (`auth.json`, `antigravity-oauth-token`, `claude.json`) dan cache/log TIDAK pernah disalin.

Cara lanjut kerja di PC lain:
1. Install & login masing-masing tool AI dulu di PC baru (agy / Antigravity / codex / claude).
2. Jika memakai Arch Blueprint:
   - Jalankan `mypc-sync run` (atau pastikan folder `~/documents/ai-history` sudah turun dari Drive).
   - Tutup sesi CLI/app AI yang sedang berjalan, lalu jalankan:
       mypc-sync restore-ai
     (atau `mypc-sync restore-ai --force` untuk menimpa file lokal yang sudah ada).
3. Jika di PC lain tanpa Blueprint (Linux / macOS / Windows), salin isi tiap folder ke lokasi live:
   - agy-cli/     -> ~/.gemini/antigravity-cli/
   - agy-desktop/ -> ~/.gemini/antigravity/
   - codex/       -> ~/.codex/        (lanjut sesi: `codex resume --all`)
   - claude/      -> ~/.claude/       (lanjut sesi: `claude --resume`)
   Catatan: untuk SQLite (`conversation_summaries.db`, `state_5.sqlite`, `memories_1.sqlite`),
   hapus file `-wal`/`-shm` lama di tujuan sebelum menimpa agar tidak bentrok.
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiHistorySpec {
    pub id: &'static str,
    pub live_rel: &'static str,
    pub allow_dirs: &'static [&'static str],
    pub allow_files: &'static [&'static str],
    pub allow_sqlite: &'static [&'static str],
}

pub const AI_HISTORY_SPECS: &[AiHistorySpec] = &[
    AiHistorySpec {
        id: "agy-cli",
        live_rel: ".gemini/antigravity-cli",
        allow_dirs: &["brain", "conversations", "annotations", "implicit"],
        allow_files: &[
            "history.jsonl",
            "jetbox_summaries_proto.pb",
            "jetski_state.pbtxt",
        ],
        allow_sqlite: &["conversation_summaries.db"],
    },
    AiHistorySpec {
        id: "agy-desktop",
        live_rel: ".gemini/antigravity",
        allow_dirs: &["brain", "conversations", "annotations"],
        allow_files: &["agyhub_summaries_proto.pb", "antigravity_state.pbtxt"],
        allow_sqlite: &["conversation_summaries.db"],
    },
    AiHistorySpec {
        id: "codex",
        live_rel: ".codex",
        allow_dirs: &["sessions", "archived_sessions", "attachments", "memories"],
        allow_files: &["history.jsonl", "session_index.jsonl"],
        allow_sqlite: &["state_5.sqlite", "memories_1.sqlite"],
    },
    AiHistorySpec {
        id: "claude",
        live_rel: ".claude",
        allow_dirs: &["projects", "sessions"],
        allow_files: &[],
        allow_sqlite: &[],
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MypcAction {
    Help,
    Connect { credentials_json: Option<String> },
    Init,
    Run,
    DryRun,
    Status,
    Paths,
    WatchPaths,
    StageAi,
    RestoreAi { force: bool },
    Recover(String),
}

pub fn parse_mypc_args(args: &[String]) -> DomainResult<MypcAction> {
    let Some(first) = args.first().map(String::as_str) else {
        return Err(DomainError::InvalidArgument(MYPC_HELP.to_string()));
    };
    if matches!(first, "-h" | "--help" | "help") {
        return Ok(MypcAction::Help);
    }
    if args.len() > 2 {
        return Err(DomainError::InvalidArgument(format!(
            "terlalu banyak argumen untuk `{first}`"
        )));
    }
    let second = args.get(1).map(String::as_str);
    if first == "recover" {
        let Some(name) = second else {
            return Err(DomainError::InvalidArgument(format!(
                "recover membutuhkan nama folder: {}",
                MYPC_FOLDERS.join(", ")
            )));
        };
        if !MYPC_FOLDERS.contains(&name) {
            return Err(DomainError::InvalidArgument(format!(
                "folder tidak dikenal `{name}`; pilih salah satu: {}",
                MYPC_FOLDERS.join(", ")
            )));
        }
        return Ok(MypcAction::Recover(name.to_string()));
    }
    if first == "connect" {
        return Ok(MypcAction::Connect {
            credentials_json: second.map(str::to_string),
        });
    }
    if first == "restore-ai" {
        return match second {
            None => Ok(MypcAction::RestoreAi { force: false }),
            Some("--force") => Ok(MypcAction::RestoreAi { force: true }),
            Some(other) => Err(DomainError::InvalidArgument(format!(
                "opsi tidak dikenal untuk restore-ai `{other}`; gunakan --force atau tanpa argumen"
            ))),
        };
    }
    if second.is_some() {
        return Err(DomainError::InvalidArgument(format!(
            "{first} tidak menerima argumen tambahan"
        )));
    }
    match first {
        "init" => Ok(MypcAction::Init),
        "run" => Ok(MypcAction::Run),
        "dry-run" => Ok(MypcAction::DryRun),
        "status" => Ok(MypcAction::Status),
        "paths" => Ok(MypcAction::Paths),
        "watch-paths" => Ok(MypcAction::WatchPaths),
        "stage-ai" => Ok(MypcAction::StageAi),
        other => Err(DomainError::InvalidArgument(format!(
            "aksi tidak dikenal `{other}`; gunakan connect|init|run|dry-run|status|paths|watch-paths|stage-ai|restore-ai|recover"
        ))),
    }
}

pub fn mypc_local_relative(name: &str) -> &str {
    match name {
        "music" => "media/music",
        "pictures" => "media/pictures",
        "videos" => "media/videos",
        "templates" => "documents/templates",
        other => other,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncEntry {
    pub size: i64,
    pub mtime: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncPlan {
    pub uploads: Vec<String>,
    pub downloads: Vec<String>,
    pub local_deletes: Vec<String>,
    pub archive_drive: Vec<String>,
    pub archive_local: Vec<String>,
    pub conflicts_local_loser: Vec<(String, String)>,
    pub conflicts_drive_loser: Vec<(String, String)>,
    pub new_deleted: BTreeMap<String, SyncEntry>,
}

impl SyncPlan {
    /// Returns `true` when at least one local or remote file operation is scheduled.
    pub fn has_mutations(&self) -> bool {
        !self.uploads.is_empty()
            || !self.downloads.is_empty()
            || !self.local_deletes.is_empty()
            || !self.archive_drive.is_empty()
            || !self.archive_local.is_empty()
            || !self.conflicts_local_loser.is_empty()
            || !self.conflicts_drive_loser.is_empty()
    }
}

pub fn same_sync_entry(a: Option<&SyncEntry>, b: Option<&SyncEntry>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => {
            x.size == y.size && (x.mtime - y.mtime).abs() <= MYPC_MTIME_TOLERANCE
        }
        _ => false,
    }
}

pub fn codex_generated(folder: &str, relative: &str) -> bool {
    if folder != "documents" {
        return false;
    }
    let parts: Vec<&str> = relative.split('/').filter(|p| !p.is_empty()).collect();
    parts.len() >= 4 && parts[0] == "Codex" && parts[3] == "work"
}

pub fn is_excluded_rel(folder: &str, relative: &str, excluded: &[String]) -> bool {
    if relative == MYPC_MARKER || codex_generated(folder, relative) {
        return true;
    }
    excluded
        .iter()
        .any(|child| relative == child || relative.starts_with(&format!("{child}/")))
}

pub fn canonical_bisync_path(local: &str) -> String {
    let trimmed = local.trim_matches(['\\', '/']);
    trimmed
        .chars()
        .map(|c| {
            if c.is_whitespace() || matches!(c, '\\' | '/' | ':' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

pub fn conflict_name(rel: &str, existing: &BTreeSet<String>) -> String {
    let (parent, filename) = match rel.rsplit_once('/') {
        Some((p, f)) => (Some(p), f),
        None => (None, rel),
    };
    let (stem, suffix) = match filename.rsplit_once('.') {
        Some((s, ext)) if !s.is_empty() => (s, format!(".{ext}")),
        _ => (filename, String::new()),
    };
    let mut index = 1usize;
    loop {
        let cand_name = format!("{stem}.conflict{index}{suffix}");
        let cand = match parent {
            Some(p) if !p.is_empty() => format!("{p}/{cand_name}"),
            _ => cand_name,
        };
        if !existing.contains(&cand) {
            return cand;
        }
        index += 1;
    }
}

pub fn plan_mypc_actions(
    local_files: &BTreeMap<String, SyncEntry>,
    drive_files: &BTreeMap<String, SyncEntry>,
    prev_local: &BTreeMap<String, SyncEntry>,
    prev_drive: &BTreeMap<String, SyncEntry>,
    prev_deleted: &BTreeMap<String, SyncEntry>,
) -> SyncPlan {
    let mut uploads = Vec::new();
    let mut downloads = Vec::new();
    let mut local_deletes = Vec::new();
    let mut archive_drive = Vec::new();
    let mut archive_local = Vec::new();
    let mut conflicts_local_loser = Vec::new();
    let mut conflicts_drive_loser = Vec::new();
    let mut new_deleted = BTreeMap::new();

    let mut all_paths = BTreeSet::new();
    for map in [local_files, drive_files, prev_local, prev_drive, prev_deleted] {
        for key in map.keys() {
            all_paths.insert(key.clone());
        }
    }
    let mut known_names: BTreeSet<String> = local_files
        .keys()
        .chain(drive_files.keys())
        .cloned()
        .collect();

    for rel in all_paths {
        let l_entry = local_files.get(&rel);
        let d_entry = drive_files.get(&rel);
        let was_l = prev_local.get(&rel);
        let was_d = prev_drive.get(&rel);
        let tomb = prev_deleted.get(&rel);

        if l_entry.is_some() && d_entry.is_none() {
            if was_d.is_some() {
                archive_local.push(rel.clone());
                local_deletes.push(rel);
            } else {
                uploads.push(rel);
            }
            continue;
        }

        if let (None, Some(d_val)) = (l_entry, d_entry) {
            if was_l.is_some() {
                new_deleted.insert(rel, *d_val);
            } else if tomb.is_some() && same_sync_entry(Some(d_val), tomb) {
                if let Some(t) = tomb {
                    new_deleted.insert(rel, *t);
                }
            } else {
                downloads.push(rel);
            }
            continue;
        }

        let (Some(l_val), Some(d_val)) = (l_entry, d_entry) else {
            continue;
        };

        if same_sync_entry(Some(l_val), Some(d_val)) {
            continue;
        }

        let l_changed = was_l.is_none() || !same_sync_entry(Some(l_val), was_l);
        let d_changed = was_d.is_none() || !same_sync_entry(Some(d_val), was_d);

        if l_changed && !d_changed {
            archive_drive.push(rel.clone());
            uploads.push(rel);
        } else if d_changed && !l_changed {
            archive_local.push(rel.clone());
            downloads.push(rel);
        } else {
            let loser = conflict_name(&rel, &known_names);
            known_names.insert(loser.clone());
            if l_val.mtime >= d_val.mtime {
                archive_drive.push(rel.clone());
                conflicts_drive_loser.push((rel.clone(), loser));
                uploads.push(rel);
            } else {
                archive_local.push(rel.clone());
                conflicts_local_loser.push((rel.clone(), loser));
                downloads.push(rel);
            }
        }
    }

    SyncPlan {
        uploads,
        downloads,
        local_deletes,
        archive_drive,
        archive_local,
        conflicts_local_loser,
        conflicts_drive_loser,
        new_deleted,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u32;
    let m = month;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u32, d as u32)
}

pub fn format_utc_stamp_from_unix(secs: i64, micros: u32) -> String {
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = sod / 3600;
    let min = (sod % 3600) / 60;
    let sec = sod % 60;
    format!("{year:04}{month:02}{day:02}T{hour:02}{min:02}{sec:02}.{micros:06}Z")
}

/// Parses rclone RFC3339 timestamps (e.g. `2026-12-05T07:12:34.123456789Z` or `+07:00`)
/// into Unix epoch seconds rounded to 3 decimal places.
pub fn parse_rclone_rfc3339(value: &str) -> Option<f64> {
    let text = value.trim();
    let sep = text.find(['T', 't', ' '])?;
    let date_part = &text[..sep];
    let rest = &text[sep + 1..];

    let mut d_iter = date_part.split('-');
    let year: i64 = d_iter.next()?.parse().ok()?;
    let month: u32 = d_iter.next()?.parse().ok()?;
    let day: u32 = d_iter.next()?.parse().ok()?;
    if d_iter.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let (time_part, tz_offset_secs): (&str, i64) = if let Some(stripped) = rest.strip_suffix(['Z', 'z']) {
        (stripped, 0)
    } else if let Some(idx) = rest.rfind(['+', '-']) {
        let sign = if &rest[idx..=idx] == "+" { 1i64 } else { -1i64 };
        let tz = &rest[idx + 1..];
        let (hh, mm) = tz.split_once(':')?;
        let th: i64 = hh.parse().ok()?;
        let tm: i64 = mm.parse().ok()?;
        (&rest[..idx], sign * (th * 3600 + tm * 60))
    } else {
        (rest, 0)
    };

    let (hms, frac) = match time_part.split_once('.') {
        Some((h, f)) => (h, f),
        None => (time_part, ""),
    };
    let mut t_iter = hms.split(':');
    let hour: i64 = t_iter.next()?.parse().ok()?;
    let min: i64 = t_iter.next()?.parse().ok()?;
    let sec: i64 = t_iter.next()?.parse().ok()?;
    if t_iter.next().is_some()
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&min)
        || !(0..=60).contains(&sec)
    {
        return None;
    }

    let frac_secs = if frac.is_empty() {
        0.0
    } else {
        let digits: String = frac.chars().take(9).collect();
        if !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let val: f64 = digits.parse().ok()?;
        val / 10f64.powi(digits.len() as i32)
    };

    let days = days_from_civil(year, month, day);
    let epoch_secs = days * 86_400 + hour * 3600 + min * 60 + sec - tz_offset_secs;
    let total = (epoch_secs as f64) + frac_secs;
    Some((total * 1000.0).round() / 1000.0)
}

/// Parses an INI file (rclone.conf style) and returns key-value pairs for the named section.
pub fn parse_rclone_ini_section(
    text: &str,
    target_section: &str,
) -> DomainResult<Option<BTreeMap<String, String>>> {
    let mut current: Option<String> = None;
    let mut found = false;
    let mut map = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let name = line[1..line.len() - 1].trim().to_string();
            if name == target_section {
                found = true;
            }
            current = Some(name);
            continue;
        }
        let Some(eq) = line.find('=') else {
            return Err(DomainError::InvalidArgument(
                "Format config rclone tidak terbaca; konten privat tidak ditampilkan.".into(),
            ));
        };
        if current.as_deref() == Some(target_section) {
            let key = line[..eq].trim().to_ascii_lowercase();
            let val = line[eq + 1..].trim().to_string();
            map.insert(key, val);
        }
    }
    Ok(if found { Some(map) } else { None })
}

/// Validates an optional Google OAuth `(client_id, client_secret)` pair.
pub fn validate_oauth_client_pair(
    client_id: Option<&str>,
    client_secret: Option<&str>,
) -> DomainResult<Option<(String, String)>> {
    let id = client_id.map(str::trim).filter(|s| !s.is_empty());
    let secret = client_secret.map(str::trim).filter(|s| !s.is_empty());
    match (id, secret) {
        (None, None) => Ok(None),
        (Some(_), None) | (None, Some(_)) => Err(DomainError::InvalidArgument(
            "client_id dan client_secret harus diisi berpasangan (atau kosongkan keduanya).".into(),
        )),
        (Some(id), Some(secret)) => {
            let valid = |v: &str| {
                !v.chars()
                    .any(|c| c.is_whitespace() || c.is_control() || c == '\0')
            };
            if !valid(id) || !valid(secret) {
                return Err(DomainError::InvalidArgument(
                    "client_id/client_secret tidak boleh mengandung spasi atau karakter kontrol."
                        .into(),
                ));
            }
            Ok(Some((id.to_string(), secret.to_string())))
        }
    }
}

/// Upserts personal `client_id` and `client_secret` into the `[MYPC]` section of `rclone.conf`
/// while preserving every other section verbatim. When `clear_token` is true, drops any stale
/// `token = ...` inside `[MYPC]` so `rclone config reconnect MYPC:` immediately mints a new token
/// under the new OAuth client.
pub fn upsert_rclone_mypc_oauth_ini(
    existing: &str,
    client_id: &str,
    client_secret: &str,
    clear_token: bool,
) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_mypc = false;
    let mut saw_mypc = false;
    let mut wrote_id = false;
    let mut wrote_secret = false;

    let flush_missing = |out: &mut Vec<String>, wrote_id: &mut bool, wrote_secret: &mut bool| {
        if !*wrote_id {
            out.push(format!("client_id = {client_id}"));
            *wrote_id = true;
        }
        if !*wrote_secret {
            out.push(format!("client_secret = {client_secret}"));
            *wrote_secret = true;
        }
    };

    for raw in existing.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_mypc {
                flush_missing(&mut out_lines, &mut wrote_id, &mut wrote_secret);
            }
            let sec_name = trimmed[1..trimmed.len() - 1].trim();
            in_mypc = sec_name == "MYPC";
            if in_mypc {
                saw_mypc = true;
            }
            out_lines.push(raw.to_string());
            continue;
        }
        if in_mypc {
            if let Some(eq) = trimmed.find('=') {
                let key = trimmed[..eq].trim().to_ascii_lowercase();
                if key == "client_id" {
                    if !wrote_id {
                        out_lines.push(format!("client_id = {client_id}"));
                        wrote_id = true;
                    }
                    continue;
                }
                if key == "client_secret" {
                    if !wrote_secret {
                        out_lines.push(format!("client_secret = {client_secret}"));
                        wrote_secret = true;
                    }
                    continue;
                }
                if clear_token && key == "token" {
                    continue;
                }
            }
        }
        out_lines.push(raw.to_string());
    }

    if in_mypc {
        flush_missing(&mut out_lines, &mut wrote_id, &mut wrote_secret);
    } else if !saw_mypc {
        if !out_lines.is_empty() && !out_lines.last().is_some_and(|l| l.trim().is_empty()) {
            out_lines.push(String::new());
        }
        out_lines.push("[MYPC]".to_string());
        out_lines.push("type = drive".to_string());
        out_lines.push("scope = drive".to_string());
        out_lines.push(format!("root_folder_id = {MYPC_ROOT_ID}"));
        out_lines.push(format!("client_id = {client_id}"));
        out_lines.push(format!("client_secret = {client_secret}"));
    }

    let mut result = out_lines.join("\n");
    if !result.ends_with('\n') {
        result.push('\n');
    }
    result
}

pub fn escape_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn unescape_json_string(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'"' || *bytes.last()? != b'"' {
        return None;
    }
    let mut out = String::new();
    let mut chars = raw[1..raw.len() - 1].chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            if c <= '\u{1f}' || c == '"' {
                return None;
            }
            out.push(c);
            continue;
        }
        let esc = chars.next()?;
        match esc {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            '/' => out.push('/'),
            'b' => out.push('\u{0008}'),
            'f' => out.push('\u{000C}'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'u' => {
                let read_quad = |chars: &mut std::str::Chars<'_>| {
                    (0..4).try_fold(0u32, |n, _| Some(n * 16 + chars.next()?.to_digit(16)?))
                };
                let code = read_quad(&mut chars)?;
                if (0xD800..=0xDBFF).contains(&code) {
                    if chars.next()? != '\\' || chars.next()? != 'u' {
                        return None;
                    }
                    let low = read_quad(&mut chars)?;
                    if !(0xDC00..=0xDFFF).contains(&low) {
                        return None;
                    }
                    let combined = 0x10000 + (((code - 0xD800) << 10) | (low - 0xDC00));
                    out.push(char::from_u32(combined)?);
                } else {
                    out.push(char::from_u32(code)?);
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Parses legacy rclone bisync listing v1 files (`.path1.lst` / `.path2.lst`).
pub fn parse_bisync_listing(text: &str) -> DomainResult<BTreeMap<String, SyncEntry>> {
    let mut lines = text.lines();
    let Some(header) = lines.next() else {
        return Err(DomainError::InvalidArgument(
            "format listing MYPC tidak dikenali; tidak direset.".into(),
        ));
    };
    if !header.starts_with("# bisync listing v1 ") {
        return Err(DomainError::InvalidArgument(
            "format listing MYPC tidak dikenali; tidak direset.".into(),
        ));
    }
    let mut result = BTreeMap::new();
    for line in lines {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(quote_idx) = line.find('"') else {
            return Err(DomainError::InvalidArgument(
                "listing MYPC tidak terbaca; tidak direset.".into(),
            ));
        };
        let Some(rel) = unescape_json_string(line[quote_idx..].trim()) else {
            return Err(DomainError::InvalidArgument(
                "listing MYPC tidak terbaca; tidak direset.".into(),
            ));
        };
        let fields: Vec<&str> = line[..quote_idx].split_whitespace().collect();
        let size: i64 = if fields.len() >= 2 {
            fields[1].parse().map_err(|_| {
                DomainError::InvalidArgument("listing MYPC tidak terbaca; tidak direset.".into())
            })?
        } else {
            -1
        };
        if size < 0 {
            continue;
        }
        let mtime = if fields.len() >= 5 && fields[4] != "-" {
            parse_rclone_rfc3339(fields[4]).ok_or_else(|| {
                DomainError::InvalidArgument("listing MYPC tidak terbaca; tidak direset.".into())
            })?
        } else {
            0.0
        };
        result.insert(rel, SyncEntry { size, mtime });
    }
    Ok(result)
}

/// Defense-in-depth path filter applied on top of `AI_HISTORY_SPECS` strict allowlist.
/// Blocks traversal segments, SQLite WAL/SHM/lock/temp sidecars, and credential filenames.
pub fn is_safe_ai_history_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.contains('\\') {
        return false;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    for &comp in &parts {
        if comp.is_empty() || comp == "." || comp == ".." {
            return false;
        }
    }
    // Skip ephemeral Antigravity scratch/temp/per-step/duplicate-chunk subtrees inside `brain/<id>/`.
    if parts.first() == Some(&"brain") && parts.len() >= 3 {
        let sub = parts[2];
        if matches!(sub, "scratch" | ".tempmediaStorage") {
            return false;
        }
        if sub == ".system_generated" {
            if let Some(&gen_sub) = parts.get(3) {
                if matches!(gen_sub, "steps" | "tasks" | "messages") {
                    return false;
                }
                if gen_sub == "logs" && parts.get(4) == Some(&"chunks") {
                    return false;
                }
            }
        }
    }
    let last_name = *parts.last().unwrap_or(&"");
    let lower = last_name.to_ascii_lowercase();
    if lower.ends_with(".lock")
        || lower.ends_with("-wal")
        || lower.ends_with("-shm")
        || lower.ends_with("-journal")
        || lower.ends_with(".tmp")
        || lower.ends_with(".part")
        || lower == ".ds_store"
        || lower.starts_with(".mypc-stage-tmp")
    {
        return false;
    }
    !matches!(
        lower.as_str(),
        "auth.json"
            | "antigravity-oauth-token"
            | "claude.json"
            | ".claude.json"
            | "oauth_account.json"
            | "credentials.json"
            | ".env"
            | ".env.local"
            | ".env.production"
    )
}

/// Returns `true` when `src` should be staged into `~/documents/ai-history/`.
/// Preserves newer files that may have arrived from another PC via Drive.
pub fn should_stage_file(src: SyncEntry, dst: Option<SyncEntry>) -> bool {
    let Some(d) = dst else {
        return true;
    };
    if same_sync_entry(Some(&src), Some(&d)) {
        return false;
    }
    if src.mtime + MYPC_MTIME_TOLERANCE < d.mtime {
        return false;
    }
    true
}

/// Returns `true` when a SQLite database snapshot should be refreshed into staging.
/// Enforces cooldown so periodic `drive-sync.timer` ticks do not churn DB uploads during active chats.
pub fn should_stage_sqlite(
    src_mtime: f64,
    dst_mtime: Option<f64>,
    now_unix: f64,
    cooldown_secs: f64,
) -> bool {
    let Some(d_mtime) = dst_mtime else {
        return true;
    };
    if src_mtime <= d_mtime + MYPC_MTIME_TOLERANCE {
        return false;
    }
    now_unix - d_mtime >= cooldown_secs
}

/// Returns `true` when a staged file should be restored into the live tool directory.
pub fn should_restore_file(staged: SyncEntry, live: Option<SyncEntry>, force: bool) -> bool {
    let Some(l) = live else {
        return true;
    };
    if same_sync_entry(Some(&staged), Some(&l)) {
        return false;
    }
    if force {
        return true;
    }
    staged.mtime > l.mtime + MYPC_MTIME_TOLERANCE
}
