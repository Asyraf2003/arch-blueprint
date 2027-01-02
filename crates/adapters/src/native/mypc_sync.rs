use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use blueprint_domain::sync::{
    canonical_bisync_path, codex_generated, escape_json_string, format_utc_stamp_from_unix,
    is_excluded_rel, is_safe_ai_history_rel, mypc_local_relative, parse_bisync_listing,
    parse_mypc_args, parse_rclone_ini_section, parse_rclone_rfc3339, plan_mypc_actions,
    should_restore_file, should_stage_file, should_stage_sqlite, upsert_rclone_mypc_oauth_ini,
    validate_oauth_client_pair, MypcAction, SyncEntry, AI_HISTORY_README, AI_HISTORY_SPECS,
    AI_HISTORY_SQLITE_COOLDOWN_SECS, AI_HISTORY_SUBDIR, MYPC_FOLDERS, MYPC_HELP, MYPC_MARKER,
    MYPC_ROOT_ID, MYPC_SNAPSHOT_VERSION,
};
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::{current_euid, current_uid, set_umask, FileLockGuard};

fn path_exists_or_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

pub fn local_path(home: &Path, name: &str) -> DomainResult<PathBuf> {
    let target = home.join(mypc_local_relative(name));
    let legacy = home.join(name);
    if target != legacy && path_exists_or_symlink(&legacy) {
        if path_exists_or_symlink(&target) {
            return Err(DomainError::Unsupported(format!(
                "{name}: lokasi lama dan baru sama-sama ada; perlu review."
            )));
        }
        return Ok(legacy);
    }
    Ok(target)
}

pub fn excluded_children(home: &Path, name: &str) -> DomainResult<Vec<String>> {
    let root = local_path(home, name)?;
    let mut out = Vec::new();
    for &child in MYPC_FOLDERS {
        if child == name {
            continue;
        }
        let path = local_path(home, child)?;
        if let Ok(rel) = path.strip_prefix(&root) {
            out.push(rel.to_string_lossy().into_owned());
        }
    }
    Ok(out)
}

pub fn watch_paths(home: &Path) -> DomainResult<Vec<PathBuf>> {
    let mut paths = Vec::with_capacity(MYPC_FOLDERS.len());
    for &name in MYPC_FOLDERS {
        paths.push(local_path(home, name)?);
    }
    let mut top = Vec::new();
    for p in &paths {
        if !paths.iter().any(|other| other != p && p.starts_with(other)) {
            top.push(p.clone());
        }
    }
    Ok(top)
}

fn pair_filters(home: &Path, name: &str) -> DomainResult<Vec<String>> {
    let mut filters = Vec::new();
    for child in excluded_children(home, name)? {
        filters.push("--exclude".to_string());
        filters.push(format!("/{child}/"));
    }
    if name == "documents" {
        filters.push("--exclude".to_string());
        filters.push("/Codex/*/*/work/".to_string());
    }
    Ok(filters)
}

fn private_dir(path: &Path) -> DomainResult<()> {
    if is_symlink(path) {
        return Err(DomainError::Unsupported(format!(
            "symlink refused: {}",
            path.display()
        )));
    }
    fs::create_dir_all(path)
        .map_err(|e| DomainError::Io(format!("create_dir {}: {e}", path.display())))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|e| DomainError::Io(format!("chmod 700 {}: {e}", path.display())))?;
    Ok(())
}

fn has_personal_oauth_client(config: &Path) -> bool {
    let Ok(text) = fs::read_to_string(config) else {
        return false;
    };
    let Ok(Some(sec)) = parse_rclone_ini_section(&text, "MYPC") else {
        return false;
    };
    let has_id = sec.get("client_id").is_some_and(|v| !v.trim().is_empty());
    let has_secret = sec
        .get("client_secret")
        .is_some_and(|v| !v.trim().is_empty());
    has_id && has_secret
}

/// Parses Google Cloud Console OAuth Desktop/Web client JSON (`client_secret_*.json`)
/// into `(client_id, client_secret)`.
pub fn parse_google_oauth_client_json(text: &str) -> DomainResult<(String, String)> {
    let val = JsonParser::parse(text.trim()).ok_or_else(|| {
        DomainError::InvalidArgument("File OAuth JSON tidak valid.".into())
    })?;
    let root = val.as_obj().ok_or_else(|| {
        DomainError::InvalidArgument("File OAuth JSON harus berupa objek JSON.".into())
    })?;
    let target = root
        .get("installed")
        .and_then(JsonVal::as_obj)
        .or_else(|| root.get("web").and_then(JsonVal::as_obj))
        .unwrap_or(root);
    let client_id = target.get("client_id").and_then(JsonVal::as_str);
    let client_secret = target.get("client_secret").and_then(JsonVal::as_str);
    validate_oauth_client_pair(client_id, client_secret)?.ok_or_else(|| {
        DomainError::InvalidArgument(
            "File OAuth JSON tidak memiliki field `client_id` dan `client_secret`.".into(),
        )
    })
}

fn load_oauth_client_from_file(path: &Path) -> DomainResult<(String, String)> {
    let meta = fs::symlink_metadata(path).map_err(|_| {
        DomainError::NotFound(format!("File OAuth JSON tidak ditemukan: {}", path.display()))
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(DomainError::Unsupported(format!(
            "File OAuth JSON harus berupa file biasa (bukan symlink): {}",
            path.display()
        )));
    }
    let text = fs::read_to_string(path)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))?;
    parse_google_oauth_client_json(&text)
}

fn prompt_oauth_client_interactive() -> DomainResult<Option<(String, String)>> {
    if !io::stdin().is_terminal() {
        return Ok(None);
    }
    let mut stderr = io::stderr();
    let _ = writeln!(
        stderr,
        "OAuth Google Drive pribadi (disarankan; tekan Enter kosong untuk lewati):"
    );
    let _ = write!(stderr, "client_id (atau path client_secret_*.json): ");
    let _ = stderr.flush();
    let mut first = String::new();
    io::stdin()
        .read_line(&mut first)
        .map_err(|e| DomainError::Io(format!("baca input client_id: {e}")))?;
    let first = first.trim();
    if first.is_empty() {
        return Ok(None);
    }
    let maybe_path = Path::new(first);
    if first.ends_with(".json") && maybe_path.exists() {
        return load_oauth_client_from_file(maybe_path).map(Some);
    }
    let _ = write!(stderr, "client_secret: ");
    let _ = stderr.flush();
    let mut secret = String::new();
    io::stdin()
        .read_line(&mut secret)
        .map_err(|e| DomainError::Io(format!("baca input client_secret: {e}")))?;
    validate_oauth_client_pair(Some(first), Some(secret.trim()))
}

fn write_private_rclone_conf(config: &Path, content: &str) -> DomainResult<()> {
    let parent = config
        .parent()
        .ok_or_else(|| DomainError::Io("invalid rclone.conf path".into()))?;
    private_dir(parent)?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!(".rclone.conf.tmp.{}.{nanos}", std::process::id()));
    let write_res = (|| -> io::Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, config)?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(DomainError::Io(format!("write rclone.conf: {err}")));
    }
    Ok(())
}

fn remote_ready(config: &Path) -> DomainResult<()> {
    let meta = fs::symlink_metadata(config).map_err(|_| {
        DomainError::NotFound(
            "Google belum tersambung. Jalankan mypc-sync connect di terminal host.".into(),
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(DomainError::NotFound(
            "Google belum tersambung. Jalankan mypc-sync connect di terminal host.".into(),
        ));
    }
    if (meta.mode() & 0o077) != 0 {
        return Err(DomainError::Unsupported(format!(
            "config harus privat (chmod 600 {})",
            config.display()
        )));
    }
    let text = fs::read_to_string(config)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", config.display())))?;
    let Some(sec) = parse_rclone_ini_section(&text, "MYPC")? else {
        return Err(DomainError::Unsupported(
            "Remote MYPC belum cocok/terautentikasi; jalankan mypc-sync connect.".into(),
        ));
    };
    let is_drive = sec.get("type").map(String::as_str) == Some("drive");
    let right_root = sec.get("root_folder_id").map(String::as_str) == Some(MYPC_ROOT_ID);
    let has_token = sec.get("token").is_some_and(|t| !t.trim().is_empty());
    if !is_drive || !right_root || !has_token {
        return Err(DomainError::Unsupported(
            "Remote MYPC belum cocok/terautentikasi; jalankan mypc-sync connect.".into(),
        ));
    }
    Ok(())
}

fn validate_local(home: &Path, name: &str) -> DomainResult<()> {
    let local = local_path(home, name)?;
    let meta = fs::symlink_metadata(&local).map_err(|_| {
        DomainError::NotFound(format!(
            "folder lokal hilang/symlink: {}; sinkronisasi ditahan.",
            local.display()
        ))
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(DomainError::Unsupported(format!(
            "folder lokal hilang/symlink: {}; sinkronisasi ditahan.",
            local.display()
        )));
    }
    let excluded = excluded_children(home, name)?;
    let mut stack = vec![local.clone()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|_| {
            DomainError::Io(format!(
                "{name}: listing lokal tidak terbaca; sinkronisasi ditahan."
            ))
        })?;
        for entry_res in entries {
            let entry = entry_res.map_err(|_| {
                DomainError::Io(format!(
                    "{name}: listing lokal tidak terbaca; sinkronisasi ditahan."
                ))
            })?;
            let path = entry.path();
            let rel = path
                .strip_prefix(&local)
                .map(|r| r.to_string_lossy().into_owned())
                .unwrap_or_default();
            let md = fs::symlink_metadata(&path).map_err(|_| {
                DomainError::Io(format!(
                    "{name}: listing lokal tidak terbaca; sinkronisasi ditahan."
                ))
            })?;
            if md.file_type().is_dir() && codex_generated(name, &rel) {
                continue;
            }
            if md.file_type().is_symlink() {
                return Err(DomainError::Unsupported(format!(
                    "{name}: symlink lokal ditolak; sinkronisasi ditahan."
                )));
            }
            if md.file_type().is_dir() {
                if dir == local && excluded.iter().any(|c| c == &rel) {
                    continue;
                }
                stack.push(path);
            }
        }
    }
    Ok(())
}

fn scan_local(home: &Path, name: &str) -> DomainResult<(BTreeMap<String, SyncEntry>, bool)> {
    let local = local_path(home, name)?;
    let excluded = excluded_children(home, name)?;
    let mut files = BTreeMap::new();
    let mut has_marker = false;
    let mut stack = vec![local.clone()];

    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir)
            .map_err(|e| DomainError::Io(format!("{name}: read_dir {}: {e}", dir.display())))?;
        for entry_res in entries {
            let entry = entry_res
                .map_err(|e| DomainError::Io(format!("{name}: dir entry: {e}")))?;
            let path = entry.path();
            let rel = path
                .strip_prefix(&local)
                .map(|r| r.to_string_lossy().into_owned())
                .unwrap_or_default();
            let md = fs::symlink_metadata(&path)
                .map_err(|e| DomainError::Io(format!("{name}: stat {}: {e}", path.display())))?;
            if md.file_type().is_dir() {
                if (dir == local && excluded.iter().any(|c| c == &rel))
                    || codex_generated(name, &rel)
                {
                    continue;
                }
                stack.push(path);
            } else if md.file_type().is_file() {
                if rel == MYPC_MARKER {
                    has_marker = true;
                    continue;
                }
                if is_excluded_rel(name, &rel, &excluded) {
                    continue;
                }
                let st = fs::metadata(&path).map_err(|e| {
                    DomainError::Io(format!("{name}: metadata {}: {e}", path.display()))
                })?;
                let mtime_secs = st
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| (d.as_secs_f64() * 1000.0).round() / 1000.0)
                    .unwrap_or(0.0);
                files.insert(
                    rel,
                    SyncEntry {
                        size: st.len() as i64,
                        mtime: mtime_secs,
                    },
                );
            }
        }
    }
    Ok((files, has_marker))
}

fn run_rclone_capture(config: &Path, args: &[String]) -> DomainResult<String> {
    let out = Command::new("rclone")
        .args(args)
        .env("RCLONE_CONFIG", config)
        .output()
        .map_err(|e| DomainError::Io(format!("rclone failed: {e}")))?;
    if !out.status.success() {
        return Err(DomainError::CommandFailed {
            program: format!("rclone {}", args.first().map(String::as_str).unwrap_or("")),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn run_rclone_inherit(config: &Path, args: &[String]) -> DomainResult<()> {
    let status = Command::new("rclone")
        .args(args)
        .env("RCLONE_CONFIG", config)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| DomainError::Io(format!("rclone failed: {e}")))?;
    if !status.success() {
        return Err(DomainError::CommandFailed {
            program: format!("rclone {}", args.first().map(String::as_str).unwrap_or("")),
            code: status.code(),
            stderr: String::new(),
        });
    }
    Ok(())
}

fn scan_remote(
    config: &Path,
    home: &Path,
    name: &str,
) -> DomainResult<(BTreeMap<String, SyncEntry>, bool)> {
    let mut args = vec![
        "lsjson".into(),
        format!("MYPC:{name}"),
        "-R".into(),
        "--fast-list".into(),
        "--files-only".into(),
        "--no-mimetype".into(),
        "--drive-skip-gdocs".into(),
    ];
    args.extend(pair_filters(home, name)?);
    let stdout = run_rclone_capture(config, &args)?;
    let trimmed = stdout.trim();
    let val = if trimmed.is_empty() {
        JsonVal::Arr(Vec::new())
    } else {
        JsonParser::parse(trimmed)
            .ok_or_else(|| DomainError::Io(format!("{name}: rclone lsjson tidak valid")))?
    };
    let rows = val
        .as_arr()
        .ok_or_else(|| DomainError::Io(format!("{name}: rclone lsjson bukan array")))?;
    let excluded = excluded_children(home, name)?;
    let mut files = BTreeMap::new();
    let mut has_marker = false;
    for row in rows {
        let Some(obj) = row.as_obj() else {
            continue;
        };
        if obj.get("IsDir").and_then(JsonVal::as_bool) == Some(true) {
            continue;
        }
        let rel = obj
            .get("Path")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .trim_start_matches('/')
            .to_string();
        if rel.is_empty() {
            continue;
        }
        if rel == MYPC_MARKER {
            has_marker = true;
            continue;
        }
        if is_excluded_rel(name, &rel, &excluded) {
            continue;
        }
        let size = obj.get("Size").and_then(JsonVal::as_i64).unwrap_or(0);
        let mod_str = obj
            .get("ModTime")
            .and_then(JsonVal::as_str)
            .unwrap_or("1970-01-01T00:00:00Z");
        let mtime = parse_rclone_rfc3339(mod_str).unwrap_or(0.0);
        files.insert(rel, SyncEntry { size, mtime });
    }
    Ok((files, has_marker))
}

/// Partitions a single root-level `rclone lsjson MYPC: -R --fast-list` output into
/// per-folder `(EntryMap, has_marker)` maps using the exact same exclusion rules as `scan_remote`.
pub fn parse_bulk_remote_lsjson(
    stdout: &str,
    folders: &[&str],
    excluded_by_folder: &BTreeMap<String, Vec<String>>,
) -> DomainResult<BTreeMap<String, (EntryMap, bool)>> {
    let trimmed = stdout.trim();
    let val = if trimmed.is_empty() {
        JsonVal::Arr(Vec::new())
    } else {
        JsonParser::parse(trimmed)
            .ok_or_else(|| DomainError::Io("MYPC: rclone lsjson tidak valid".into()))?
    };
    let rows = val
        .as_arr()
        .ok_or_else(|| DomainError::Io("MYPC: rclone lsjson bukan array".into()))?;
    let mut out: BTreeMap<String, (EntryMap, bool)> = folders
        .iter()
        .map(|&name| (name.to_string(), (BTreeMap::new(), false)))
        .collect();
    for row in rows {
        let Some(obj) = row.as_obj() else {
            continue;
        };
        if obj.get("IsDir").and_then(JsonVal::as_bool) == Some(true) {
            continue;
        }
        let full_path = obj
            .get("Path")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .trim_start_matches('/');
        let Some((top, rel)) = full_path.split_once('/') else {
            continue;
        };
        if rel.is_empty() {
            continue;
        }
        let Some((files, has_marker)) = out.get_mut(top) else {
            continue;
        };
        if rel == MYPC_MARKER {
            *has_marker = true;
            continue;
        }
        let excluded = excluded_by_folder
            .get(top)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if is_excluded_rel(top, rel, excluded) {
            continue;
        }
        let size = obj.get("Size").and_then(JsonVal::as_i64).unwrap_or(0);
        let mod_str = obj
            .get("ModTime")
            .and_then(JsonVal::as_str)
            .unwrap_or("1970-01-01T00:00:00Z");
        let mtime = parse_rclone_rfc3339(mod_str).unwrap_or(0.0);
        files.insert(rel.to_string(), SyncEntry { size, mtime });
    }
    Ok(out)
}

fn scan_remote_all(
    config: &Path,
    home: &Path,
    folders: &[&str],
) -> DomainResult<BTreeMap<String, (EntryMap, bool)>> {
    let mut excluded_by_folder = BTreeMap::new();
    for &name in folders {
        excluded_by_folder.insert(name.to_string(), excluded_children(home, name)?);
    }
    let args = vec![
        "lsjson".into(),
        "MYPC:".into(),
        "-R".into(),
        "--fast-list".into(),
        "--files-only".into(),
        "--no-mimetype".into(),
        "--drive-skip-gdocs".into(),
        "--exclude".into(),
        "/documents/Codex/*/*/work/".into(),
    ];
    let stdout = run_rclone_capture(config, &args)?;
    parse_bulk_remote_lsjson(&stdout, folders, &excluded_by_folder)
}

pub type EntryMap = BTreeMap<String, SyncEntry>;

pub struct SnapshotData {
    pub local: EntryMap,
    pub drive: EntryMap,
    pub local_deleted: EntryMap,
}

#[derive(Clone, Copy)]
struct SyncOpts {
    initial: bool,
    dry: bool,
    recover: bool,
}

fn parse_entry_map(val: &JsonVal) -> Option<BTreeMap<String, SyncEntry>> {
    let obj = val.as_obj()?;
    let mut out = BTreeMap::new();
    for (k, v) in obj {
        let entry_obj = v.as_obj()?;
        let size = entry_obj.get("size")?.as_i64()?;
        let mtime = entry_obj.get("mtime")?.as_f64()?;
        out.insert(k.clone(), SyncEntry { size, mtime });
    }
    Some(out)
}

pub fn load_snapshot(pair_state: &Path, name: &str) -> DomainResult<Option<SnapshotData>> {
    let snap_path = pair_state.join("snapshot.json");
    if !path_exists_or_symlink(&snap_path) {
        return Ok(None);
    }
    let meta = fs::symlink_metadata(&snap_path).map_err(|_| {
        DomainError::Unsupported(format!(
            "{name}: snapshot MYPC tidak valid/tidak dimiliki; tidak direset."
        ))
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.uid() != current_uid() {
        return Err(DomainError::Unsupported(format!(
            "{name}: snapshot MYPC tidak valid/tidak dimiliki; tidak direset."
        )));
    }
    let text = fs::read_to_string(&snap_path).map_err(|_| {
        DomainError::Unsupported(format!("{name}: snapshot MYPC rusak; tidak direset."))
    })?;
    let val = JsonParser::parse(&text).ok_or_else(|| {
        DomainError::Unsupported(format!("{name}: snapshot MYPC rusak; tidak direset."))
    })?;
    let obj = val.as_obj().ok_or_else(|| {
        DomainError::Unsupported(format!(
            "{name}: format snapshot MYPC tidak dikenali; tidak direset."
        ))
    })?;
    let version_ok = obj.get("version").and_then(JsonVal::as_i64) == Some(MYPC_SNAPSHOT_VERSION);
    let root_ok = obj.get("root_id").and_then(JsonVal::as_str) == Some(MYPC_ROOT_ID);
    let folder_ok = obj.get("folder").and_then(JsonVal::as_str) == Some(name);
    let (Some(local), Some(drive), Some(local_deleted)) = (
        obj.get("local").and_then(parse_entry_map),
        obj.get("drive").and_then(parse_entry_map),
        obj.get("local_deleted").and_then(parse_entry_map),
    ) else {
        return Err(DomainError::Unsupported(format!(
            "{name}: format snapshot MYPC tidak dikenali; tidak direset."
        )));
    };
    if !version_ok || !root_ok || !folder_ok {
        return Err(DomainError::Unsupported(format!(
            "{name}: format snapshot MYPC tidak dikenali; tidak direset."
        )));
    }
    Ok(Some(SnapshotData {
        local,
        drive,
        local_deleted,
    }))
}

fn serialize_entry_map(map: &BTreeMap<String, SyncEntry>, out: &mut String) {
    if map.is_empty() {
        out.push_str("{}");
        return;
    }
    out.push_str("{\n");
    for (idx, (k, v)) in map.iter().enumerate() {
        out.push_str("    ");
        out.push_str(&escape_json_string(k));
        out.push_str(": {\n      \"mtime\": ");
        out.push_str(&format!("{:.3}", v.mtime));
        out.push_str(",\n      \"size\": ");
        out.push_str(&v.size.to_string());
        out.push_str("\n    }");
        if idx + 1 < map.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  }");
}

pub fn save_snapshot(
    pair_state: &Path,
    name: &str,
    local_files: &BTreeMap<String, SyncEntry>,
    drive_files: &BTreeMap<String, SyncEntry>,
    local_deleted: &BTreeMap<String, SyncEntry>,
) -> DomainResult<()> {
    let snap_path = pair_state.join("snapshot.json");
    if is_symlink(&snap_path) {
        return Err(DomainError::Unsupported(format!(
            "{name}: snapshot symlink ditolak."
        )));
    }
    let mut payload = String::from("{\n  \"drive\": ");
    serialize_entry_map(drive_files, &mut payload);
    payload.push_str(",\n  \"folder\": ");
    payload.push_str(&escape_json_string(name));
    payload.push_str(",\n  \"local\": ");
    serialize_entry_map(local_files, &mut payload);
    payload.push_str(",\n  \"local_deleted\": ");
    serialize_entry_map(local_deleted, &mut payload);
    payload.push_str(",\n  \"root_id\": ");
    payload.push_str(&escape_json_string(MYPC_ROOT_ID));
    payload.push_str(",\n  \"version\": ");
    payload.push_str(&MYPC_SNAPSHOT_VERSION.to_string());
    payload.push_str("\n}\n");

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = pair_state.join(format!(".snapshot.{}.{nanos}", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
        f.write_all(payload.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, &snap_path)?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(DomainError::Io(format!("{name}: save snapshot: {err}")));
    }
    Ok(())
}

fn accepted_prefix(state: &Path, local: &Path) -> DomainResult<Option<String>> {
    let start = format!("{}..", canonical_bisync_path(&local.to_string_lossy()));
    let mut found = Vec::new();
    if let Ok(rd) = fs::read_dir(state) {
        for entry in rd.flatten() {
            let fname = entry.file_name().to_string_lossy().into_owned();
            if fname.starts_with(&start) && fname.ends_with(".path1.lst") {
                if let Some(prefix) = fname.strip_suffix(".path1.lst") {
                    found.push(prefix.to_string());
                }
            }
        }
    }
    if found.len() > 1 {
        return Err(DomainError::Unsupported(
            "lebih dari satu history MYPC untuk lokasi yang sama; perlu review.".into(),
        ));
    }
    Ok(found.into_iter().next())
}

fn legacy_listing_entries(
    home: &Path,
    state: &Path,
    name: &str,
) -> DomainResult<Option<(EntryMap, EntryMap)>> {
    let local = local_path(home, name)?;
    let mut prefix = accepted_prefix(state, &local)?;
    if prefix.is_none() && local != home.join(name) {
        prefix = accepted_prefix(state, &home.join(name))?;
    }
    let Some(prefix) = prefix else {
        return Ok(None);
    };
    if let Ok(rd) = fs::read_dir(state) {
        for entry in rd.flatten() {
            if entry.file_name().to_string_lossy().ends_with(".lck") {
                return Err(DomainError::Unsupported(format!(
                    "{name}: lock bisync ada; migrasi listing ditahan."
                )));
            }
        }
    }
    let excluded = excluded_children(home, name)?;
    let mut sides = Vec::with_capacity(2);
    for side in [1, 2] {
        let lst = state.join(format!("{prefix}.path{side}.lst"));
        let meta = fs::symlink_metadata(&lst).map_err(|_| {
            DomainError::Unsupported("listing MYPC hilang/tidak dimiliki; tidak direset.".into())
        })?;
        if meta.file_type().is_symlink() || !meta.is_file() || meta.uid() != current_uid() {
            return Err(DomainError::Unsupported(
                "listing MYPC hilang/tidak dimiliki; tidak direset.".into(),
            ));
        }
        let text = fs::read_to_string(&lst).map_err(|_| {
            DomainError::Unsupported("listing MYPC tidak terbaca; tidak direset.".into())
        })?;
        let mut entries = parse_bisync_listing(&text)?;
        if entries.keys().any(|v| codex_generated(name, v)) {
            return Err(DomainError::Unsupported(format!(
                "{name}: excluded Codex data exists in baseline."
            )));
        }
        if entries.keys().any(|v| {
            excluded
                .iter()
                .any(|c| v == c || v.starts_with(&format!("{c}/")))
        }) {
            return Err(DomainError::Unsupported(format!(
                "{name}: folder anak pernah dimiliki pair induk; perlu review, bukan resync."
            )));
        }
        entries.remove(MYPC_MARKER);
        sides.push(entries);
    }
    let side2 = sides.pop().unwrap_or_default();
    let side1 = sides.pop().unwrap_or_default();
    Ok(Some((side1, side2)))
}

fn copy_preserving_mtime(src: &Path, dst: &Path) -> DomainResult<()> {
    let meta = fs::metadata(src)
        .map_err(|e| DomainError::Io(format!("stat {}: {e}", src.display())))?;
    fs::copy(src, dst)
        .map_err(|e| DomainError::Io(format!("copy {} -> {}: {e}", src.display(), dst.display())))?;
    let _ = fs::set_permissions(dst, meta.permissions());
    if let Ok(mtime) = meta.modified() {
        if let Ok(f) = OpenOptions::new().write(true).open(dst) {
            let _ = f.set_modified(mtime);
        }
    }
    Ok(())
}

fn archive_local_file(local_root: &Path, backups: &Path, stamp: &str, rel: &str) -> DomainResult<()> {
    let src = local_root.join(rel);
    let dst = backups.join(stamp).join("local").join(rel);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    copy_preserving_mtime(&src, &dst)
}

fn prune_empty_parents(local_root: &Path, rel: &str, excluded: &[String]) {
    let mut current = local_root.join(rel).parent().map(Path::to_path_buf);
    while let Some(dir) = current {
        if dir == local_root || !dir.starts_with(local_root) {
            break;
        }
        let rel_dir = dir
            .strip_prefix(local_root)
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_default();
        if excluded.iter().any(|e| e == &rel_dir) {
            break;
        }
        if fs::remove_dir(&dir).is_err() {
            break;
        }
        current = dir.parent().map(Path::to_path_buf);
    }
}

fn rclone_copy_files(
    config: &Path,
    src: &str,
    dst: &str,
    rel_paths: &[String],
    extra_args: &[&str],
    dry: bool,
) -> DomainResult<()> {
    if rel_paths.is_empty() {
        return Ok(());
    }
    let unique: BTreeSet<&String> = rel_paths.iter().collect();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let list_path = env::temp_dir().join(format!("mypc-files-{}-{nanos}.txt", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&list_path)
        .map_err(|e| DomainError::Io(format!("create temp list: {e}")))?;
    let _ = fs::set_permissions(&list_path, fs::Permissions::from_mode(0o600));
    for rel in unique {
        writeln!(file, "{rel}").map_err(|e| DomainError::Io(format!("write temp list: {e}")))?;
    }
    drop(file);

    let mut args = vec![
        "copy".into(),
        src.into(),
        dst.into(),
        "--files-from-raw".into(),
        list_path.to_string_lossy().into_owned(),
        "--no-traverse".into(),
        "--log-level".into(),
        "NOTICE".into(),
    ];
    for &extra in extra_args {
        args.push(extra.into());
    }
    if dry {
        args.push("--dry-run".into());
    }
    let res = run_rclone_inherit(config, &args);
    let _ = fs::remove_file(&list_path);
    res
}

fn synchronize_pair(
    config: &Path,
    home: &Path,
    state: &Path,
    name: &str,
    opts: SyncOpts,
    prefetched_remote: Option<(EntryMap, bool)>,
    out: &mut String,
) -> DomainResult<()> {
    let SyncOpts {
        initial,
        dry,
        recover,
    } = opts;
    let local = local_path(home, name)?;
    let pair_state = state.join(name);
    private_dir(&pair_state)?;
    let initialized = pair_state.join("initialized.json");
    if path_exists_or_symlink(&initialized) {
        let text = fs::read_to_string(&initialized).map_err(|_| {
            DomainError::Unsupported(format!(
                "{name}: receipt rusak; perlu review, bukan resync otomatis."
            ))
        })?;
        let val = JsonParser::parse(&text).ok_or_else(|| {
            DomainError::Unsupported(format!(
                "{name}: receipt rusak; perlu review, bukan resync otomatis."
            ))
        })?;
        let obj = val.as_obj().ok_or_else(|| {
            DomainError::Unsupported(format!(
                "{name}: identitas state berbeda; tidak digunakan ulang."
            ))
        })?;
        let ok = obj.len() == 2
            && obj.get("root_id").and_then(JsonVal::as_str) == Some(MYPC_ROOT_ID)
            && obj.get("folder").and_then(JsonVal::as_str) == Some(name);
        if !ok {
            return Err(DomainError::Unsupported(format!(
                "{name}: identitas state berbeda; tidak digunakan ulang."
            )));
        }
    }
    if initial && initialized.is_file() {
        out.push_str(&format!("MYPC_{name}=ALREADY_INITIALIZED\n"));
        return Ok(());
    }
    if !initial && !initialized.is_file() {
        return Err(DomainError::NotFound(format!(
            "{name} belum diinisialisasi; jalankan mypc-sync init."
        )));
    }

    let marker = local.join(MYPC_MARKER);
    if initial {
        if is_symlink(&marker) {
            return Err(DomainError::Unsupported(format!(
                "symlink refused: {}",
                marker.display()
            )));
        }
        if !dry {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&marker)
                .map_err(|e| DomainError::Io(format!("touch marker: {e}")))?;
            run_rclone_inherit(
                config,
                &[
                    "copyto".into(),
                    marker.to_string_lossy().into_owned(),
                    format!("MYPC:{name}/{MYPC_MARKER}"),
                ],
            )?;
        }
    } else if !marker.is_file() || is_symlink(&marker) {
        return Err(DomainError::Unsupported(format!(
            "access marker hilang: {}; tidak dibuat ulang otomatis.",
            local.display()
        )));
    }

    let (local_files, has_local_marker) = scan_local(home, name)?;
    let (remote_files, has_remote_marker) = match prefetched_remote {
        Some((files, true)) => (files, true),
        _ => scan_remote(config, home, name)?,
    };

    if !initial {
        if !has_local_marker {
            return Err(DomainError::Unsupported(format!(
                "access marker hilang: {}; tidak dibuat ulang otomatis.",
                local.display()
            )));
        }
        if !has_remote_marker {
            return Err(DomainError::Unsupported(format!(
                "{name}: access marker Drive hilang; sinkronisasi ditahan."
            )));
        }
    }

    let snap = if initial {
        None
    } else {
        load_snapshot(&pair_state, name)?
    };
    let had_snapshot = snap.is_some();
    let (prev_local, prev_drive, prev_deleted) = if initial {
        (BTreeMap::new(), BTreeMap::new(), BTreeMap::new())
    } else if let Some(s) = snap {
        (s.local, s.drive, s.local_deleted)
    } else if recover {
        let mut pl = BTreeMap::new();
        let mut pd = BTreeMap::new();
        for (k, lv) in &local_files {
            if let Some(dv) = remote_files.get(k) {
                pl.insert(k.clone(), *lv);
                pd.insert(k.clone(), *dv);
            }
        }
        (pl, pd, BTreeMap::new())
    } else {
        let Some((leg_l, leg_d)) = legacy_listing_entries(home, &pair_state, name)? else {
            return Err(DomainError::Unsupported(format!(
                "{name}: history MYPC hilang; tidak direset."
            )));
        };
        if local != home.join(name) && accepted_prefix(&pair_state, &local)?.is_none() {
            out.push_str(&format!("MYPC_{name}=LAYOUT_HISTORY_PRESERVED\n"));
        }
        (leg_l, leg_d, BTreeMap::new())
    };

    let plan = plan_mypc_actions(
        &local_files,
        &remote_files,
        &prev_local,
        &prev_drive,
        &prev_deleted,
    );

    let backups = home.join(".history/mypc").join(name);
    private_dir(&backups)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let stamp = format_utc_stamp_from_unix(now.as_secs() as i64, now.subsec_micros());
    let excluded = excluded_children(home, name)?;

    if dry {
        out.push_str(&format!(
            "MYPC_{name}=DRY_RUN_PASS up={} down={} local_del={} drive_kept={}\n",
            plan.uploads.len(),
            plan.downloads.len(),
            plan.local_deletes.len(),
            plan.new_deleted.len()
        ));
        return Ok(());
    }

    // 1. Archive remote versions before any remote overwrite.
    if !plan.archive_drive.is_empty() {
        let dst = backups.join(&stamp).join("drive");
        rclone_copy_files(
            config,
            &format!("MYPC:{name}"),
            &dst.to_string_lossy(),
            &plan.archive_drive,
            &["--no-update-dir-modtime", "--drive-skip-gdocs"],
            false,
        )?;
    }

    // 2. Archive local versions before local overwrite or Drive-driven local delete.
    for rel in &plan.archive_local {
        archive_local_file(&local, &backups, &stamp, rel)?;
    }

    // 3. Preserve conflict losers before overwriting either side.
    let mut conflict_uploads = Vec::new();
    for (rel, loser) in &plan.conflicts_local_loser {
        let dst = local.join(loser);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
        }
        copy_preserving_mtime(&local.join(rel), &dst)?;
        conflict_uploads.push(loser.clone());
    }
    for (rel, loser) in &plan.conflicts_drive_loser {
        let dst = local.join(loser);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
        }
        run_rclone_inherit(
            config,
            &[
                "copyto".into(),
                format!("MYPC:{name}/{rel}"),
                dst.to_string_lossy().into_owned(),
                "--drive-skip-gdocs".into(),
            ],
        )?;
        conflict_uploads.push(loser.clone());
    }

    // 4. Upload PC -> Drive (never deletes on Drive; uses Drive Trash on overwrite).
    let mut all_uploads = plan.uploads.clone();
    all_uploads.extend(conflict_uploads);
    rclone_copy_files(
        config,
        &local.to_string_lossy(),
        &format!("MYPC:{name}"),
        &all_uploads,
        &["--drive-use-trash=true"],
        false,
    )?;

    // 5. Download Drive -> PC.
    rclone_copy_files(
        config,
        &format!("MYPC:{name}"),
        &local.to_string_lossy(),
        &plan.downloads,
        &["--drive-skip-gdocs"],
        false,
    )?;

    // 6. Apply Drive-driven deletions locally (already archived in step 2).
    for rel in &plan.local_deletes {
        let target = local.join(rel);
        if target.exists() && !is_symlink(&target) {
            fs::remove_file(&target)
                .map_err(|e| DomainError::Io(format!("unlink {}: {e}", target.display())))?;
        }
        prune_empty_parents(&local, rel, &excluded);
    }

    // 7. Rescan final state only when mutations occurred (or during initial baseline);
    // on clean no-op ticks reuse the already-scanned maps and skip redundant disk writes.
    if plan.has_mutations() || initial {
        let (final_local, _) = scan_local(home, name)?;
        let (final_remote, _) = scan_remote(config, home, name)?;
        save_snapshot(
            &pair_state,
            name,
            &final_local,
            &final_remote,
            &plan.new_deleted,
        )?;
    } else if !had_snapshot
        || local_files != prev_local
        || remote_files != prev_drive
        || plan.new_deleted != prev_deleted
    {
        save_snapshot(
            &pair_state,
            name,
            &local_files,
            &remote_files,
            &plan.new_deleted,
        )?;
    }

    if initial {
        let receipt = format!(
            "{{\"folder\": {}, \"root_id\": {}}}\n",
            escape_json_string(name),
            escape_json_string(MYPC_ROOT_ID)
        );
        fs::write(&initialized, receipt)
            .map_err(|e| DomainError::Io(format!("write initialized.json: {e}")))?;
        fs::set_permissions(&initialized, fs::Permissions::from_mode(0o600))
            .map_err(|e| DomainError::Io(format!("chmod initialized.json: {e}")))?;
    }
    out.push_str(&format!("MYPC_{name}=PASS\n"));
    Ok(())
}

fn synchronize(
    config: &Path,
    home: &Path,
    state: &Path,
    folders: &[&str],
    opts: SyncOpts,
) -> DomainResult<String> {
    if opts.initial {
        for &name in folders {
            validate_local(home, name)?;
        }
    }
    private_dir(&home.join(".history"))?;
    private_dir(&home.join(".history/mypc"))?;

    let mut prefetched_remote = if folders.len() > 1 && !opts.initial {
        scan_remote_all(config, home, folders).ok()
    } else {
        None
    };

    let mut out = String::new();
    let mut failures = Vec::new();
    for &name in folders {
        let remote_prefetched = prefetched_remote
            .as_mut()
            .and_then(|map| map.remove(name));
        let step = (|| -> DomainResult<()> {
            if name == "documents" && !opts.dry && !opts.recover {
                let stats = stage_ai_history(home, None)?;
                out.push_str(&format!(
                    "MYPC_ai_history=PASS copied={} sqlite={} skipped={} warnings={}\n",
                    stats.files_copied, stats.sqlite_copied, stats.skipped, stats.warnings
                ));
            }
            if !opts.initial {
                validate_local(home, name)?;
            }
            synchronize_pair(config, home, state, name, opts, remote_prefetched, &mut out)
        })();
        if let Err(err) = step {
            if opts.initial {
                return Err(err);
            }
            failures.push(name.to_string());
            eprintln!("MYPC_{name}=BLOCKED: {err}");
        }
    }
    if !failures.is_empty() {
        return Err(DomainError::Unsupported(format!(
            "pair(s) blocked: {}",
            failures.join(", ")
        )));
    }
    Ok(out)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AiHistoryStats {
    pub files_copied: usize,
    pub sqlite_copied: usize,
    pub skipped: usize,
    pub warnings: usize,
}

static STAGE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_stage_tmp_path(dst: &Path) -> PathBuf {
    let seq = STAGE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!(".mypc-stage-tmp-{}-{seq}", std::process::id());
    dst.parent()
        .map(|p| p.join(&name))
        .unwrap_or_else(|| PathBuf::from(name))
}

fn metadata_mtime_secs(meta: &fs::Metadata) -> f64 {
    meta.mtime() as f64 + (meta.mtime_nsec() as f64 / 1_000_000_000.0)
}

fn regular_file_entry(path: &Path) -> Option<SyncEntry> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    Some(SyncEntry {
        size: meta.len() as i64,
        mtime: metadata_mtime_secs(&meta),
    })
}

fn append_os_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = OsString::from(path.as_os_str());
    os.push(suffix);
    PathBuf::from(os)
}

fn set_file_mtime_secs(path: &Path, mtime_secs: f64) {
    if mtime_secs.is_finite() && mtime_secs >= 0.0 {
        let dur = Duration::from_secs_f64(mtime_secs);
        if let Some(ts) = UNIX_EPOCH.checked_add(dur) {
            if let Ok(f) = OpenOptions::new().write(true).open(path) {
                let _ = f.set_modified(ts);
            }
        }
    }
}

fn copy_atomic_private_preserving_mtime(src: &Path, dst: &Path) -> DomainResult<bool> {
    let meta = match fs::symlink_metadata(src) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(DomainError::Io(format!("stat {}: {e}", src.display()))),
    };
    if !meta.file_type().is_file() {
        return Ok(false);
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }
    let tmp = next_stage_tmp_path(dst);
    let copy_res = fs::copy(src, &tmp);
    match copy_res {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let _ = fs::remove_file(&tmp);
            return Ok(false);
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            return Err(DomainError::Io(format!(
                "copy {} -> {}: {e}",
                src.display(),
                dst.display()
            )));
        }
    }
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    if let Ok(mtime) = meta.modified() {
        if let Ok(f) = OpenOptions::new().write(true).open(&tmp) {
            let _ = f.set_modified(mtime);
        }
    }
    if let Err(e) = fs::rename(&tmp, dst) {
        let _ = fs::remove_file(&tmp);
        return Err(DomainError::Io(format!(
            "rename {} -> {}: {e}",
            tmp.display(),
            dst.display()
        )));
    }
    Ok(true)
}

fn snapshot_sqlite_atomic(src: &Path, dst: &Path, stamp_mtime: f64) -> DomainResult<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }
    let tmp = next_stage_tmp_path(dst);
    let tmp_str = tmp.to_string_lossy();
    if tmp_str.contains('\n') || tmp_str.contains('\r') || tmp_str.contains('\0') {
        return Err(DomainError::InvalidArgument(
            "invalid sqlite snapshot path".into(),
        ));
    }
    let escaped = tmp_str.replace('\'', "''");
    let backup_cmd = format!(".backup '{escaped}'");
    let output = Command::new("sqlite3")
        .arg(src)
        .arg(".timeout 5000")
        .arg(&backup_cmd)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| DomainError::Io(format!("spawn sqlite3 for {}: {e}", src.display())))?;
    if !output.status.success() {
        let _ = fs::remove_file(&tmp);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(DomainError::CommandFailed {
            program: "sqlite3".into(),
            code: output.status.code(),
            stderr,
        });
    }
    let ok_size = fs::symlink_metadata(&tmp)
        .map(|m| m.file_type().is_file() && m.len() > 0)
        .unwrap_or(false);
    if !ok_size {
        let _ = fs::remove_file(&tmp);
        return Err(DomainError::Io(format!(
            "sqlite3 backup kosong untuk {}",
            src.display()
        )));
    }
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    set_file_mtime_secs(&tmp, stamp_mtime);
    if let Err(e) = fs::rename(&tmp, dst) {
        let _ = fs::remove_file(&tmp);
        return Err(DomainError::Io(format!(
            "rename sqlite snapshot {} -> {}: {e}",
            tmp.display(),
            dst.display()
        )));
    }
    Ok(())
}

fn ensure_ai_history_readme(staging_root: &Path) -> DomainResult<()> {
    let readme_path = staging_root.join("README.txt");
    if is_symlink(&readme_path) {
        return Err(DomainError::Unsupported(format!(
            "symlink refused: {}",
            readme_path.display()
        )));
    }
    if let Ok(existing) = fs::read_to_string(&readme_path) {
        if existing == AI_HISTORY_README {
            return Ok(());
        }
    }
    let tmp = next_stage_tmp_path(&readme_path);
    fs::write(&tmp, AI_HISTORY_README.as_bytes())
        .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    if let Err(e) = fs::rename(&tmp, &readme_path) {
        let _ = fs::remove_file(&tmp);
        return Err(DomainError::Io(format!(
            "rename {}: {e}",
            readme_path.display()
        )));
    }
    Ok(())
}

/// Incrementally stages allowlisted AI history files from live tool homes into
/// `~/documents/ai-history/{agy-cli,agy-desktop,codex,claude}` (Level 4 clean allowlist:
/// excludes credentials, caches, logs, locks, and all symlinks).
pub fn stage_ai_history(home: &Path, now_override: Option<f64>) -> DomainResult<AiHistoryStats> {
    let docs_dir = local_path(home, "documents")?;
    let docs_meta = fs::symlink_metadata(&docs_dir).map_err(|_| {
        DomainError::NotFound(format!(
            "folder lokal hilang/symlink: {}; staging ai-history ditahan.",
            docs_dir.display()
        ))
    })?;
    if docs_meta.file_type().is_symlink() || !docs_meta.is_dir() {
        return Err(DomainError::Unsupported(format!(
            "folder lokal hilang/symlink: {}; staging ai-history ditahan.",
            docs_dir.display()
        )));
    }

    let staging_root = docs_dir.join(AI_HISTORY_SUBDIR);
    private_dir(&staging_root)?;
    ensure_ai_history_readme(&staging_root)?;

    let now_unix = now_override.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
    });

    let mut stats = AiHistoryStats::default();

    for spec in AI_HISTORY_SPECS {
        let live_root = home.join(spec.live_rel);
        // Live tool roots (`~/.codex`, `~/.claude`, `~/.gemini`) may be symlinks to `~/projects/.tools/...`.
        let Ok(root_meta) = fs::metadata(&live_root) else {
            continue;
        };
        if !root_meta.is_dir() {
            continue;
        }
        let dst_tool = staging_root.join(spec.id);
        private_dir(&dst_tool)?;

        // 1. Allowlisted top-level files.
        for &rel in spec.allow_files {
            if !is_safe_ai_history_rel(rel) {
                stats.skipped += 1;
                continue;
            }
            let src = live_root.join(rel);
            let Some(src_entry) = regular_file_entry(&src) else {
                continue;
            };
            let dst = dst_tool.join(rel);
            if is_symlink(&dst) {
                return Err(DomainError::Unsupported(format!(
                    "symlink refused: {}",
                    dst.display()
                )));
            }
            let dst_entry = regular_file_entry(&dst);
            if should_stage_file(src_entry, dst_entry) {
                if copy_atomic_private_preserving_mtime(&src, &dst)? {
                    stats.files_copied += 1;
                }
            } else {
                stats.skipped += 1;
            }
        }

        // 2. Allowlisted directory trees (never following or creating symlinks inside).
        for &dir_rel in spec.allow_dirs {
            if !is_safe_ai_history_rel(dir_rel) {
                continue;
            }
            let root_dir = live_root.join(dir_rel);
            let Ok(dir_meta) = fs::symlink_metadata(&root_dir) else {
                continue;
            };
            if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
                continue;
            }
            let mut stack = vec![root_dir];
            while let Some(cur) = stack.pop() {
                let entries = match fs::read_dir(&cur) {
                    Ok(rd) => rd,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => {
                        eprintln!("MYPC_ai_history warn read_dir {}: {e}", cur.display());
                        stats.warnings += 1;
                        continue;
                    }
                };
                for entry_res in entries {
                    let Ok(entry) = entry_res else {
                        stats.warnings += 1;
                        continue;
                    };
                    let path = entry.path();
                    let rel_path = match path.strip_prefix(&live_root) {
                        Ok(r) => r,
                        Err(_) => continue,
                    };
                    let Some(rel) = rel_path.to_str() else {
                        stats.skipped += 1;
                        continue;
                    };
                    if !is_safe_ai_history_rel(rel) {
                        stats.skipped += 1;
                        continue;
                    }
                    let md = match fs::symlink_metadata(&path) {
                        Ok(m) => m,
                        Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                        Err(_) => {
                            stats.warnings += 1;
                            continue;
                        }
                    };
                    if md.file_type().is_symlink() {
                        stats.skipped += 1;
                        continue;
                    }
                    if md.file_type().is_dir() {
                        stack.push(path);
                        continue;
                    }
                    if !md.file_type().is_file() {
                        stats.skipped += 1;
                        continue;
                    }
                    let src_entry = SyncEntry {
                        size: md.len() as i64,
                        mtime: metadata_mtime_secs(&md),
                    };
                    let dst = dst_tool.join(rel);
                    if is_symlink(&dst) {
                        return Err(DomainError::Unsupported(format!(
                            "symlink refused: {}",
                            dst.display()
                        )));
                    }
                    let dst_entry = regular_file_entry(&dst);
                    if should_stage_file(src_entry, dst_entry) {
                        if copy_atomic_private_preserving_mtime(&path, &dst)? {
                            stats.files_copied += 1;
                        }
                    } else {
                        stats.skipped += 1;
                    }
                }
            }
        }

        // 3. Allowlisted SQLite databases via safe online `.backup` with cooldown.
        for &db_rel in spec.allow_sqlite {
            if !is_safe_ai_history_rel(db_rel) {
                stats.skipped += 1;
                continue;
            }
            let src_db = live_root.join(db_rel);
            let Some(db_entry) = regular_file_entry(&src_db) else {
                continue;
            };
            let wal_path = append_os_suffix(&src_db, "-wal");
            let wal_mtime = regular_file_entry(&wal_path).map(|e| e.mtime);
            let effective_src_mtime = wal_mtime
                .map(|w| w.max(db_entry.mtime))
                .unwrap_or(db_entry.mtime);
            let dst_db = dst_tool.join(db_rel);
            if is_symlink(&dst_db) {
                return Err(DomainError::Unsupported(format!(
                    "symlink refused: {}",
                    dst_db.display()
                )));
            }
            let dst_mtime = regular_file_entry(&dst_db).map(|e| e.mtime);
            if should_stage_sqlite(
                effective_src_mtime,
                dst_mtime,
                now_unix,
                AI_HISTORY_SQLITE_COOLDOWN_SECS,
            ) {
                let stamp = now_unix.max(effective_src_mtime);
                match snapshot_sqlite_atomic(&src_db, &dst_db, stamp) {
                    Ok(()) => stats.sqlite_copied += 1,
                    Err(e) => {
                        eprintln!("MYPC_ai_history warn sqlite {}: {e}", src_db.display());
                        stats.warnings += 1;
                    }
                }
            } else {
                stats.skipped += 1;
            }
        }
    }

    Ok(stats)
}

/// Restores staged allowlisted AI history from `~/documents/ai-history/` back into
/// live tool homes on this or another PC without ever touching credentials.
pub fn restore_ai_history(home: &Path, force: bool) -> DomainResult<AiHistoryStats> {
    let docs_dir = local_path(home, "documents")?;
    let staging_root = docs_dir.join(AI_HISTORY_SUBDIR);
    let stage_meta = fs::symlink_metadata(&staging_root).map_err(|_| {
        DomainError::NotFound(format!(
            "Folder {} belum ada; jalankan `mypc-sync run` dulu untuk mengunduh dari Drive.",
            staging_root.display()
        ))
    })?;
    if stage_meta.file_type().is_symlink() || !stage_meta.is_dir() {
        return Err(DomainError::Unsupported(format!(
            "symlink/non-dir refused: {}",
            staging_root.display()
        )));
    }

    let mut stats = AiHistoryStats::default();

    for spec in AI_HISTORY_SPECS {
        let src_tool = staging_root.join(spec.id);
        let Ok(src_tool_meta) = fs::symlink_metadata(&src_tool) else {
            continue;
        };
        if src_tool_meta.file_type().is_symlink() || !src_tool_meta.is_dir() {
            continue;
        }

        let live_root = home.join(spec.live_rel);
        if !live_root.exists() {
            fs::create_dir_all(&live_root)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", live_root.display())))?;
        }

        // 1. Allowlisted top-level files.
        for &rel in spec.allow_files {
            if !is_safe_ai_history_rel(rel) {
                continue;
            }
            let src = src_tool.join(rel);
            let Some(staged_entry) = regular_file_entry(&src) else {
                continue;
            };
            let dst = live_root.join(rel);
            if is_symlink(&dst) {
                stats.skipped += 1;
                continue;
            }
            let live_entry = regular_file_entry(&dst);
            if should_restore_file(staged_entry, live_entry, force) {
                if copy_atomic_private_preserving_mtime(&src, &dst)? {
                    stats.files_copied += 1;
                }
            } else {
                stats.skipped += 1;
            }
        }

        // 2. Allowlisted directory trees.
        for &dir_rel in spec.allow_dirs {
            if !is_safe_ai_history_rel(dir_rel) {
                continue;
            }
            let src_dir = src_tool.join(dir_rel);
            let Ok(dir_meta) = fs::symlink_metadata(&src_dir) else {
                continue;
            };
            if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
                continue;
            }
            let mut stack = vec![src_dir];
            while let Some(cur) = stack.pop() {
                let Ok(entries) = fs::read_dir(&cur) else {
                    stats.warnings += 1;
                    continue;
                };
                for entry_res in entries {
                    let Ok(entry) = entry_res else {
                        stats.warnings += 1;
                        continue;
                    };
                    let path = entry.path();
                    let Ok(rel_path) = path.strip_prefix(&src_tool) else {
                        continue;
                    };
                    let Some(rel) = rel_path.to_str() else {
                        stats.skipped += 1;
                        continue;
                    };
                    if !is_safe_ai_history_rel(rel) {
                        stats.skipped += 1;
                        continue;
                    }
                    let Ok(md) = fs::symlink_metadata(&path) else {
                        stats.warnings += 1;
                        continue;
                    };
                    if md.file_type().is_symlink() {
                        stats.skipped += 1;
                        continue;
                    }
                    if md.file_type().is_dir() {
                        stack.push(path);
                        continue;
                    }
                    if !md.file_type().is_file() {
                        stats.skipped += 1;
                        continue;
                    }
                    let staged_entry = SyncEntry {
                        size: md.len() as i64,
                        mtime: metadata_mtime_secs(&md),
                    };
                    let dst = live_root.join(rel);
                    if is_symlink(&dst) {
                        stats.skipped += 1;
                        continue;
                    }
                    let live_entry = regular_file_entry(&dst);
                    if should_restore_file(staged_entry, live_entry, force) {
                        if copy_atomic_private_preserving_mtime(&path, &dst)? {
                            stats.files_copied += 1;
                        }
                    } else {
                        stats.skipped += 1;
                    }
                }
            }
        }

        // 3. Allowlisted SQLite databases (clear stale WAL/SHM before atomic replace).
        for &db_rel in spec.allow_sqlite {
            if !is_safe_ai_history_rel(db_rel) {
                continue;
            }
            let src_db = src_tool.join(db_rel);
            let Some(staged_entry) = regular_file_entry(&src_db) else {
                continue;
            };
            let dst_db = live_root.join(db_rel);
            if is_symlink(&dst_db) {
                stats.skipped += 1;
                continue;
            }
            let live_entry = regular_file_entry(&dst_db);
            if should_restore_file(staged_entry, live_entry, force) {
                for suffix in ["-wal", "-shm"] {
                    let sidecar = append_os_suffix(&dst_db, suffix);
                    if fs::symlink_metadata(&sidecar)
                        .map(|m| m.file_type().is_file())
                        .unwrap_or(false)
                    {
                        let _ = fs::remove_file(&sidecar);
                    }
                }
                if copy_atomic_private_preserving_mtime(&src_db, &dst_db)? {
                    stats.sqlite_copied += 1;
                }
            } else {
                stats.skipped += 1;
            }
        }
    }

    Ok(stats)
}

pub fn run_mypc_sync(args: &[String]) -> DomainResult<String> {
    let action = parse_mypc_args(args)?;
    if matches!(action, MypcAction::Help) {
        return Ok(MYPC_HELP.to_string());
    }
    if current_euid() == 0 {
        return Err(DomainError::Unsupported(
            "Jalankan sebagai asyraf, tanpa sudo (OAuth milik user).".into(),
        ));
    }
    set_umask(0o077);

    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;

    match action {
        MypcAction::Help => unreachable!(),
        MypcAction::Paths => {
            let mut out = String::new();
            for &name in MYPC_FOLDERS {
                out.push_str(&local_path(&home, name)?.to_string_lossy());
                out.push('\n');
            }
            return Ok(out);
        }
        MypcAction::WatchPaths => {
            let mut out = String::new();
            for path in watch_paths(&home)? {
                out.push_str(&path.to_string_lossy());
                out.push('\n');
            }
            return Ok(out);
        }
        _ => {}
    }

    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/state"))
        .join("arch-blueprint/mypc-sync");
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("rclone/rclone.conf");

    private_dir(&state)?;
    let _lock = FileLockGuard::try_acquire(&state.join("operation.lock")).ok_or_else(|| {
        DomainError::Unsupported(
            "MYPC sedang berjalan; tidak menjalankan dua proses bersamaan.".into(),
        )
    })?;

    match action {
        MypcAction::Connect { credentials_json } => {
            if let Some(parent) = config.parent() {
                private_dir(parent)?;
            }
            if is_symlink(&config) {
                return Err(DomainError::Unsupported(
                    "symlink config rclone ditolak".into(),
                ));
            }
            let existing_text = if config.exists() {
                fs::read_to_string(&config).map_err(|_| {
                    DomainError::Unsupported(
                        "Format config rclone tidak terbaca; tidak ditimpa.".into(),
                    )
                })?
            } else {
                String::new()
            };
            let existing_sec = if existing_text.is_empty() {
                None
            } else {
                parse_rclone_ini_section(&existing_text, "MYPC")?
            };
            let reconnect = if let Some(sec) = &existing_sec {
                let is_drive = sec.get("type").map(String::as_str) == Some("drive");
                let right_root =
                    sec.get("root_folder_id").map(String::as_str) == Some(MYPC_ROOT_ID);
                if !is_drive || !right_root {
                    return Err(DomainError::Unsupported(
                        "Nama remote MYPC sudah dipakai konfigurasi lain; tidak ditimpa.".into(),
                    ));
                }
                true
            } else {
                false
            };

            let env_id = env::var("MYPC_CLIENT_ID").ok();
            let env_secret = env::var("MYPC_CLIENT_SECRET").ok();
            let existing_id = existing_sec
                .as_ref()
                .and_then(|s| s.get("client_id"))
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty());
            let existing_secret = existing_sec
                .as_ref()
                .and_then(|s| s.get("client_secret"))
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty());

            let requested_oauth = if let Some(path_str) = credentials_json {
                Some(load_oauth_client_from_file(Path::new(&path_str))?)
            } else if let Some(pair) =
                validate_oauth_client_pair(env_id.as_deref(), env_secret.as_deref())?
            {
                Some(pair)
            } else if existing_id.is_some() && existing_secret.is_some() {
                None
            } else {
                prompt_oauth_client_interactive()?
            };

            if let Some((client_id, client_secret)) = requested_oauth {
                let client_changed = existing_id != Some(client_id.as_str())
                    || existing_secret != Some(client_secret.as_str());
                let updated = upsert_rclone_mypc_oauth_ini(
                    &existing_text,
                    &client_id,
                    &client_secret,
                    client_changed,
                );
                write_private_rclone_conf(&config, &updated)?;
                run_rclone_inherit(&config, &["config".into(), "reconnect".into(), "MYPC:".into()])?;
            } else if reconnect {
                run_rclone_inherit(&config, &["config".into(), "reconnect".into(), "MYPC:".into()])?;
            } else {
                run_rclone_inherit(
                    &config,
                    &[
                        "config".into(),
                        "create".into(),
                        "MYPC".into(),
                        "drive".into(),
                        "scope".into(),
                        "drive".into(),
                        "root_folder_id".into(),
                        MYPC_ROOT_ID.into(),
                        "--no-output".into(),
                    ],
                )?;
            }
            fs::set_permissions(&config, fs::Permissions::from_mode(0o600))
                .map_err(|e| DomainError::Io(format!("chmod 600 rclone.conf: {e}")))?;
            remote_ready(&config)?;
            let oauth_label = if has_personal_oauth_client(&config) {
                "PERSONAL_CLIENT"
            } else {
                "SHARED_DEFAULT"
            };
            Ok(format!("MYPC_OAUTH=PASS ({oauth_label})\n"))
        }
        MypcAction::Status => {
            let mut out = format!(
                "MYPC_ROOT=https://drive.google.com/drive/folders/{MYPC_ROOT_ID}\n"
            );
            remote_ready(&config)?;
            out.push_str(&format!(
                "oauth_client={}\n",
                if has_personal_oauth_client(&config) {
                    "PERSONAL"
                } else {
                    "SHARED_DEFAULT (buat client_id pribadi sebelum 1 Apr 2027)"
                }
            ));
            for &name in MYPC_FOLDERS {
                let init_ok = state.join(name).join("initialized.json").is_file();
                out.push_str(&format!(
                    "{name}={}\n",
                    if init_ok { "INITIALIZED" } else { "PENDING_INIT" }
                ));
            }
            if let Ok(docs) = local_path(&home, "documents") {
                let ai_dir = docs.join(AI_HISTORY_SUBDIR);
                out.push_str(&format!(
                    "ai_history={}\n",
                    if ai_dir.is_dir() && !is_symlink(&ai_dir) {
                        "READY"
                    } else {
                        "NOT_STAGED"
                    }
                ));
            }
            Ok(out)
        }
        MypcAction::StageAi => {
            let stats = stage_ai_history(&home, None)?;
            Ok(format!(
                "MYPC_AI_STAGE=PASS copied={} sqlite={} skipped={} warnings={}\n",
                stats.files_copied, stats.sqlite_copied, stats.skipped, stats.warnings
            ))
        }
        MypcAction::RestoreAi { force } => {
            let stats = restore_ai_history(&home, force)?;
            let mut out = format!(
                "MYPC_AI_RESTORE=PASS restored={} sqlite={} skipped={} warnings={} force={force}\n",
                stats.files_copied, stats.sqlite_copied, stats.skipped, stats.warnings
            );
            if stats.files_copied > 0 || stats.sqlite_copied > 0 {
                out.push_str(
                    "Catatan: tutup/restart agy, Antigravity, codex, atau claude yang sedang berjalan agar memuat riwayat terbaru.\n",
                );
            }
            Ok(out)
        }
        MypcAction::Recover(folder) => {
            remote_ready(&config)?;
            synchronize(
                &config,
                &home,
                &state,
                &[folder.as_str()],
                SyncOpts {
                    initial: false,
                    dry: false,
                    recover: true,
                },
            )
        }
        MypcAction::Init => {
            remote_ready(&config)?;
            synchronize(
                &config,
                &home,
                &state,
                MYPC_FOLDERS,
                SyncOpts {
                    initial: true,
                    dry: false,
                    recover: false,
                },
            )
        }
        MypcAction::DryRun => {
            remote_ready(&config)?;
            synchronize(
                &config,
                &home,
                &state,
                MYPC_FOLDERS,
                SyncOpts {
                    initial: false,
                    dry: true,
                    recover: false,
                },
            )
        }
        MypcAction::Run => {
            remote_ready(&config)?;
            synchronize(
                &config,
                &home,
                &state,
                MYPC_FOLDERS,
                SyncOpts {
                    initial: false,
                    dry: false,
                    recover: false,
                },
            )
        }
        MypcAction::Help | MypcAction::Paths | MypcAction::WatchPaths => unreachable!(),
    }
}
