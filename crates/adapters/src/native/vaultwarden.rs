use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::CommandRunner;

use super::json::{JsonParser, JsonVal};
use super::posix::{
    atomic_write_private, current_euid, current_uid, ensure_private_dir, is_tty_stdin_stdout,
    local_date_and_timestamp, random_hex_16, sha256_hex, unix_now_secs, FileLockGuard,
};

const SKIP_ENTRIES: &[&str] = &["icon_cache", "tmp", "db.sqlite3-shm"];
const DOMAIN4_ROOT_ID: &str = "1b95ayLXQ00VqYEUof1VO0TElfQFQTTf0";
const DOMAIN4_REMOTE_PREFIX: &str = "ArchBlueprintRecovery/v1";
const DOMAIN4_CLOUD_FILES: &[&str] = &[
    "vaultwarden-data.tar.gz.age",
    "recovery-bootstrap.json.age",
    "manifest.json",
    "HOW-TO-RECOVER.txt",
];

/// Compute deterministic SHA-256 fingerprint over Vaultwarden data dir, refusing symlinks,
/// skipping volatile caches (`icon_cache`, `tmp`, `db.sqlite3-shm`), and tolerating SQLite WAL
/// rotation (`NotFound` between directory scan and read).
pub fn vaultwarden_fingerprint(data_dir: &Path) -> DomainResult<String> {
    let mut rel_files: Vec<(String, PathBuf)> = Vec::new();
    collect_vault_files(data_dir, data_dir, &mut rel_files)?;
    rel_files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut acc = Vec::new();
    for (rel, path) in rel_files {
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(DomainError::Io(format!("stat {}: {e}", path.display()))),
        };
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(DomainError::Unsupported(format!(
                "refusing non-regular vault entry: {rel}"
            )));
        }
        let mtime_ns = meta.mtime() as i128 * 1_000_000_000 + meta.mtime_nsec() as i128;
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(DomainError::Io(format!("read {}: {e}", path.display()))),
        };
        let file_digest = sha256_hex(&bytes);
        acc.extend_from_slice(
            format!("{rel}\0{}\0{mtime_ns}\0{file_digest}\n", meta.len()).as_bytes(),
        );
    }
    Ok(sha256_hex(&acc))
}

fn collect_vault_files(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> DomainResult<()> {
    let entries = fs::read_dir(dir)
        .map_err(|e| DomainError::Io(format!("read_dir {}: {e}", dir.display())))?;
    for entry in entries {
        let entry = entry.map_err(|e| DomainError::Io(format!("dir entry: {e}")))?;
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if SKIP_ENTRIES.contains(&name_str.as_ref()) {
            continue;
        }
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(DomainError::Io(format!("lstat {}: {e}", path.display()))),
        };
        if meta.file_type().is_symlink() {
            return Err(DomainError::Unsupported(format!(
                "refusing symlink in vault data: {}",
                path.display()
            )));
        }
        if meta.file_type().is_dir() {
            collect_vault_files(root, &path, out)?;
        } else if meta.file_type().is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|_| DomainError::Io("strip_prefix failed".into()))?
                .to_string_lossy()
                .into_owned();
            out.push((rel, path));
        }
    }
    Ok(())
}

fn read_json_obj(path: &Path) -> BTreeMap<String, JsonVal> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| JsonParser::parse(&s))
        .and_then(|v| match v {
            JsonVal::Obj(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone)]
pub struct VaultwardenBackupConfig {
    pub data_dir: PathBuf,
    pub state_dir: PathBuf,
    pub vault_repo: PathBuf,
    pub batch_secs: i64,
    pub push_user: Option<String>,
    pub now_override: Option<i64>,
}

fn write_pending_state(
    path: &Path,
    fingerprint: &str,
    first_seen: i64,
    archived: bool,
) -> DomainResult<()> {
    let mut p = BTreeMap::new();
    p.insert("fingerprint".into(), JsonVal::Str(fingerprint.to_string()));
    p.insert("first_seen".into(), JsonVal::Num(first_seen as f64));
    p.insert("archived".into(), JsonVal::Bool(archived));
    atomic_write_private(
        path,
        format!("{}\n", JsonVal::Obj(p).to_compact_json()).as_bytes(),
        0o600,
    )
}

fn run_push_script<R: CommandRunner>(
    runner: &R,
    push_sh: &Path,
    push_user: Option<&str>,
) -> DomainResult<()> {
    let push_path = push_sh.to_string_lossy();
    let p_out = match push_user {
        Some(user) => runner.run("runuser", &["-u", user, "--", "/usr/bin/bash", &push_path])?,
        None => runner.run("/usr/bin/bash", &[&push_path])?,
    };
    if !p_out.success() {
        return Err(DomainError::CommandFailed {
            program: "push-backup.sh".into(),
            code: p_out.status_code,
            stderr: p_out.stderr,
        });
    }
    Ok(())
}

pub fn run_vaultwarden_backup_with_config<R: CommandRunner>(
    runner: &R,
    cfg: &VaultwardenBackupConfig,
    status_only: bool,
) -> DomainResult<String> {
    if !cfg.data_dir.join("db.sqlite3").is_file() {
        return Err(DomainError::NotFound(format!(
            "existing vault database required: {}",
            cfg.data_dir.join("db.sqlite3").display()
        )));
    }

    let published_path = cfg.state_dir.join("published.json");
    let pending_path = cfg.state_dir.join("pending.json");
    let published = read_json_obj(&published_path);
    let pending = read_json_obj(&pending_path);

    if status_only {
        let fp = vaultwarden_fingerprint(&cfg.data_dir)?;
        let pub_fp = published
            .get("fingerprint")
            .and_then(JsonVal::as_str)
            .unwrap_or("NONE");
        let archived = pending
            .get("archived")
            .and_then(JsonVal::as_bool)
            .unwrap_or(false);
        return Ok(format!(
            "VAULT_DATA_DIR={}\nCURRENT_FINGERPRINT={fp}\nPUBLISHED_FINGERPRINT={pub_fp}\nPENDING_ARCHIVED={archived}\nSTATE={}\n",
            cfg.data_dir.display(),
            if pub_fp == fp && !archived {
                "UP_TO_DATE"
            } else {
                "PENDING"
            }
        ));
    }

    ensure_private_dir(&cfg.state_dir)?;
    let _lock = match FileLockGuard::try_acquire(&cfg.state_dir.join("watcher.lock")) {
        Some(guard) => guard,
        None => return Ok("VAULTWARDEN_BACKUP=LOCKED_BUSY\n".into()),
    };

    // Re-read state after acquiring lock so concurrent triggers never see stale markers.
    let published = read_json_obj(&published_path);
    let pending = read_json_obj(&pending_path);
    let now = cfg.now_override.unwrap_or_else(|| unix_now_secs() as i64);
    let backup_sh = cfg.vault_repo.join("scripts/backup.sh");
    let push_sh = cfg.vault_repo.join("scripts/push-backup.sh");

    let pending_archived = pending
        .get("archived")
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);

    if pending_archived {
        // Outage retry: ciphertext was already created and verified by backup.sh; reuse it
        // instead of creating duplicate archives on repeated network failures.
        let before_fp = pending
            .get("fingerprint")
            .and_then(JsonVal::as_str)
            .map(String::from)
            .unwrap_or_else(|| vaultwarden_fingerprint(&cfg.data_dir).unwrap_or_default());
        run_push_script(runner, &push_sh, cfg.push_user.as_deref())?;
        let pub_ts = cfg.now_override.unwrap_or_else(|| unix_now_secs() as i64);
        let mut pub_obj = BTreeMap::new();
        pub_obj.insert("fingerprint".into(), JsonVal::Str(before_fp.clone()));
        pub_obj.insert("published_at".into(), JsonVal::Num(pub_ts as f64));
        atomic_write_private(
            &published_path,
            format!("{}\n", JsonVal::Obj(pub_obj).to_compact_json()).as_bytes(),
            0o600,
        )?;
        let after_fp = vaultwarden_fingerprint(&cfg.data_dir)?;
        if after_fp == before_fp {
            let _ = fs::remove_file(&pending_path);
            return Ok("VAULTWARDEN_BACKUP=PUBLISHED\n".into());
        }
        write_pending_state(&pending_path, &after_fp, pub_ts, false)?;
        return Ok("VAULTWARDEN_BACKUP=PUBLISHED_AND_QUEUED\n".into());
    }

    let fp = vaultwarden_fingerprint(&cfg.data_dir)?;
    if published.get("fingerprint").and_then(JsonVal::as_str) == Some(fp.as_str()) {
        let _ = fs::remove_file(&pending_path);
        return Ok("VAULTWARDEN_BACKUP=UP_TO_DATE\n".into());
    }

    // Preserve first_seen across edits within the same batch window so rapid bursts are coalesced
    // without starving backup execution indefinitely.
    let first_seen = match pending.get("first_seen").and_then(JsonVal::as_i64) {
        Some(ts) if ts <= now => {
            if pending.get("fingerprint").and_then(JsonVal::as_str) != Some(fp.as_str()) {
                write_pending_state(&pending_path, &fp, ts, false)?;
            }
            ts
        }
        _ => {
            write_pending_state(&pending_path, &fp, now, false)?;
            now
        }
    };

    let elapsed = now.saturating_sub(first_seen);
    if elapsed < cfg.batch_secs {
        let remaining = cfg.batch_secs - elapsed;
        if cfg.now_override.is_none() && cfg.batch_secs > 5 && remaining <= 5 {
            // Absorb systemd timer AccuracySec=5s jitter instead of waiting another full cycle.
            thread::sleep(Duration::from_secs(remaining as u64));
        } else {
            return Ok(format!(
                "VAULTWARDEN_BACKUP=BATCH_WAITING ({remaining}s remaining)\n"
            ));
        }
    }

    // Re-fingerprint right before snapshot so all edits during the 120s window are accounted for.
    let before_fp = vaultwarden_fingerprint(&cfg.data_dir)?;
    let b_out = runner.run("/usr/bin/bash", &[&backup_sh.to_string_lossy()])?;
    if !b_out.success() {
        return Err(DomainError::CommandFailed {
            program: "backup.sh".into(),
            code: b_out.status_code,
            stderr: b_out.stderr,
        });
    }
    // Persist archived=true BEFORE pushing so a network/push failure reuses this ciphertext.
    write_pending_state(&pending_path, &before_fp, first_seen, true)?;

    run_push_script(runner, &push_sh, cfg.push_user.as_deref())?;

    let pub_ts = cfg.now_override.unwrap_or_else(|| unix_now_secs() as i64);
    let mut pub_obj = BTreeMap::new();
    pub_obj.insert("fingerprint".into(), JsonVal::Str(before_fp.clone()));
    pub_obj.insert("published_at".into(), JsonVal::Num(pub_ts as f64));
    atomic_write_private(
        &published_path,
        format!("{}\n", JsonVal::Obj(pub_obj).to_compact_json()).as_bytes(),
        0o600,
    )?;

    let after_fp = vaultwarden_fingerprint(&cfg.data_dir)?;
    if after_fp == before_fp {
        let _ = fs::remove_file(&pending_path);
        Ok("VAULTWARDEN_BACKUP=PUBLISHED\n".into())
    } else {
        write_pending_state(&pending_path, &after_fp, pub_ts, false)?;
        Ok("VAULTWARDEN_BACKUP=PUBLISHED_AND_QUEUED\n".into())
    }
}

pub fn run_vaultwarden_backup<R: CommandRunner>(runner: &R, args: &[String]) -> DomainResult<String> {
    if matches!(args.first().map(String::as_str), Some("-h" | "--help" | "help")) {
        return Ok(
            "vaultwarden-backup [status|run]\n\
             Non-blocking batching encrypted Vaultwarden backup watcher (120s window, SHA-256 fingerprint).\n"
                .into(),
        );
    }
    let status_only = matches!(args.first().map(String::as_str), Some("status"));

    let data_dir = PathBuf::from(
        env::var("VAULT_DATA_DIR")
            .unwrap_or_else(|_| "/home/asyraf/projects/infrastructure/vaultwarden/data".into()),
    );
    let state_dir = PathBuf::from(
        env::var("VAULT_BACKUP_STATE")
            .unwrap_or_else(|_| "/var/lib/arch-blueprint/vaultwarden-backup".into()),
    );
    let vault_repo = PathBuf::from(
        env::var("VAULT_REPO").unwrap_or_else(|_| "/home/asyraf/projects/vault".into()),
    );
    let batch_secs: i64 = env::var("VAULT_BACKUP_BATCH_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    let push_user = match env::var("VAULT_PUSH_USER") {
        Ok(u) if u.trim().is_empty() => None,
        Ok(u) => Some(u),
        Err(_) => (current_euid() == 0).then(|| "asyraf".to_string()),
    };

    let cfg = VaultwardenBackupConfig {
        data_dir,
        state_dir,
        vault_repo,
        batch_secs,
        push_user,
        now_override: None,
    };
    run_vaultwarden_backup_with_config(runner, &cfg, status_only)
}

fn require_owner_file(path: &Path, enforce_private: bool) -> DomainResult<()> {
    let meta = fs::symlink_metadata(path).map_err(|_| {
        DomainError::NotFound(format!("required local file missing: {}", path.display()))
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() || meta.uid() != current_uid() {
        return Err(DomainError::Unsupported(format!(
            "required local file missing, symlinked, or wrong owner: {}",
            path.display()
        )));
    }
    if enforce_private && (meta.mode() & 0o077) != 0 {
        return Err(DomainError::Unsupported(format!(
            "required private file permissions too broad: {}",
            path.display()
        )));
    }
    Ok(())
}

fn file_sha256(path: &Path) -> DomainResult<String> {
    let bytes = fs::read(path)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))?;
    Ok(sha256_hex(&bytes))
}

fn verify_domain4_manifest(folder: &Path) -> DomainResult<JsonVal> {
    let mf_path = folder.join("manifest.json");
    require_owner_file(&mf_path, false)?;
    let raw = fs::read_to_string(&mf_path)
        .map_err(|e| DomainError::Io(format!("read manifest: {e}")))?;
    let manifest = JsonParser::parse(&raw)
        .ok_or_else(|| DomainError::Unsupported("invalid manifest JSON".into()))?;
    if manifest.get("schema").and_then(JsonVal::as_i64) != Some(1) {
        return Err(DomainError::Unsupported("unsupported recovery manifest schema".into()));
    }
    let files = manifest
        .get("files")
        .and_then(JsonVal::as_obj)
        .ok_or_else(|| DomainError::Unsupported("recovery manifest missing files map".into()))?;
    for &name in &["vaultwarden-data.tar.gz.age", "recovery-bootstrap.json.age", "HOW-TO-RECOVER.txt"] {
        let item = files
            .get(name)
            .ok_or_else(|| DomainError::Unsupported(format!("manifest missing entry `{name}`")))?;
        let p = folder.join(name);
        require_owner_file(&p, false)?;
        let expected_size = item.get("size").and_then(JsonVal::as_i64).unwrap_or(-1);
        let expected_sha = item.get("sha256").and_then(JsonVal::as_str).unwrap_or("");
        let actual_size = fs::metadata(&p)
            .map_err(|e| DomainError::Io(e.to_string()))?
            .len() as i64;
        if actual_size != expected_size || file_sha256(&p)? != expected_sha {
            return Err(DomainError::Unsupported(format!(
                "recovery file digest/size mismatch: {name}"
            )));
        }
    }
    Ok(manifest)
}

fn write_exclusive_0600(path: &Path, content: &[u8]) -> DomainResult<()> {
    if path.exists() || fs::symlink_metadata(path).is_ok() {
        return Err(DomainError::Unsupported(format!(
            "existing output preserved: {}",
            path.display()
        )));
    }
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| DomainError::Io(format!("create {}: {e}", path.display())))?;
    f.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|e| DomainError::Io(format!("chmod {}: {e}", path.display())))?;
    f.write_all(content)
        .map_err(|e| DomainError::Io(format!("write {}: {e}", path.display())))?;
    f.sync_all()
        .map_err(|e| DomainError::Io(format!("fsync {}: {e}", path.display())))?;
    Ok(())
}

pub fn run_domain4<R: CommandRunner>(runner: &R, args: &[String]) -> DomainResult<String> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let state_root = home.join(".local/state/arch-blueprint/domain4-recovery");

    match args.first().map(String::as_str) {
        None | Some("-h" | "--help" | "help") => Ok(
            "domain4 [status | enroll | recover <download-dir>]\n\
             Off-GitHub encrypted Vaultwarden recovery kit (Rust native; uses age + rclone + tar + sqlite3).\n"
                .into(),
        ),
        Some("status") => {
            let receipt = state_root.join("latest-enrollment.json");
            if receipt.is_file() {
                let raw = fs::read_to_string(&receipt)
                    .map_err(|e| DomainError::Io(format!("read receipt: {e}")))?;
                Ok(format!("DOMAIN4_RECEIPT={}\n{raw}", receipt.display()))
            } else {
                Ok("DOMAIN4_RECEIPT=NONE\n".into())
            }
        }
        Some("recover") => {
            if current_euid() == 0 {
                return Err(DomainError::Unsupported(
                    "run as operator, no leading sudo".into(),
                ));
            }
            let folder_arg = args.get(1).ok_or_else(|| {
                DomainError::InvalidArgument("Usage: blueprint domain4 recover <download-dir>".into())
            })?;
            let folder = fs::canonicalize(folder_arg)
                .map_err(|e| DomainError::NotFound(format!("folder {folder_arg}: {e}")))?;
            let complete = folder.join("COMPLETE.txt");
            if fs::read(&complete).ok().as_deref() != Some(b"ARCH_BLUEPRINT_DOMAIN4=COMPLETE\n") {
                return Err(DomainError::Unsupported("cloud kit incomplete".into()));
            }
            let _ = verify_domain4_manifest(&folder)?;
            if !is_tty_stdin_stdout() {
                return Err(DomainError::Unsupported(
                    "interactive terminal required for recovery passphrase".into(),
                ));
            }
            let boot_age = folder.join("recovery-bootstrap.json.age");
            let dec = Command::new("age")
                .args(["-d"])
                .arg(&boot_age)
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .output()
                .map_err(|e| DomainError::Io(format!("age -d: {e}")))?;
            if !dec.status.success() {
                return Err(DomainError::Unsupported("age passphrase decrypt failed".into()));
            }
            let secret_str = String::from_utf8(dec.stdout)
                .map_err(|_| DomainError::Unsupported("bootstrap not UTF-8".into()))?;
            let secret = JsonParser::parse(&secret_str)
                .ok_or_else(|| DomainError::Unsupported("bootstrap JSON invalid".into()))?;
            let identity = secret
                .get("identity")
                .and_then(JsonVal::as_str)
                .filter(|s| s.contains(concat!("AGE-SECRET-", "KEY-1")))
                .ok_or_else(|| DomainError::Unsupported("invalid recovery identity".into()))?;
            let email = secret
                .get("vault_email")
                .and_then(JsonVal::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| DomainError::Unsupported("missing vault_email".into()))?;
            let master_pw = secret
                .get("vault_master_password")
                .and_then(JsonVal::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| DomainError::Unsupported("missing vault_master_password".into()))?;

            let target = home.join("vaultwarden-recovered-domain4");
            if target.exists() || fs::symlink_metadata(&target).is_ok() {
                return Err(DomainError::Unsupported(
                    "isolated restore destination exists; preserved".into(),
                ));
            }
            ensure_private_dir(&state_root)?;
            let access = state_root.join("recovered-vault-login.json");
            if access.exists() || fs::symlink_metadata(&access).is_ok() {
                return Err(DomainError::Unsupported(
                    "recovered vault credential file exists; preserved".into(),
                ));
            }

            let suffix = random_hex_16()?;
            let temp = home.join(format!(".domain4-restore-{suffix}"));
            ensure_private_dir(&temp)?;
            let res = (|| -> DomainResult<()> {
                let id_path = temp.join("identity.txt");
                write_exclusive_0600(&id_path, identity.as_bytes())?;
                let archive = temp.join("restored.tar.gz");
                let out = runner.run(
                    "age",
                    &[
                        "-d",
                        "-i",
                        &id_path.to_string_lossy(),
                        "-o",
                        &archive.to_string_lossy(),
                        &folder.join("vaultwarden-data.tar.gz.age").to_string_lossy(),
                    ],
                )?;
                if !out.success() {
                    return Err(DomainError::Unsupported("age decrypt snapshot failed".into()));
                }
                // Validate tar member paths strictly stay inside `data/` with no `..` or absolute paths.
                let list = runner.run("tar", &["-tzf", &archive.to_string_lossy()])?;
                if !list.success() {
                    return Err(DomainError::Unsupported("tar listing failed".into()));
                }
                for entry in list.stdout.lines() {
                    let p = Path::new(entry);
                    let mut comps = p.components();
                    let first_ok = matches!(comps.next(), Some(Component::Normal(c)) if c == "data");
                    let rest_ok = comps.all(|c| matches!(c, Component::Normal(_)));
                    if !first_ok || !rest_ok {
                        return Err(DomainError::Unsupported(format!(
                            "unsafe archive path rejected: {entry}"
                        )));
                    }
                }
                let ext = runner.run(
                    "tar",
                    &[
                        "-xzf",
                        &archive.to_string_lossy(),
                        "--no-same-owner",
                        "-C",
                        &temp.to_string_lossy(),
                    ],
                )?;
                if !ext.success() {
                    return Err(DomainError::Unsupported("tar extract failed".into()));
                }
                let db = temp.join("data/db.sqlite3");
                if !db.is_file() {
                    return Err(DomainError::Unsupported("recovered database missing".into()));
                }
                let check = runner.run(
                    "sqlite3",
                    &[
                        "-readonly",
                        &db.to_string_lossy(),
                        "PRAGMA integrity_check; SELECT count(*) FROM users; SELECT count(*) FROM ciphers;",
                    ],
                )?;
                let lines: Vec<&str> = check.stdout.lines().map(str::trim).collect();
                if !check.success()
                    || lines.len() < 3
                    || lines[0] != "ok"
                    || lines[1].parse::<u64>().unwrap_or(0) < 1
                    || lines[2].parse::<u64>().unwrap_or(0) < 1
                {
                    return Err(DomainError::Unsupported(
                        "recovered database integrity or account check failed".into(),
                    ));
                }
                let mut login = BTreeMap::new();
                login.insert("email".into(), JsonVal::Str(email.into()));
                login.insert("master_password".into(), JsonVal::Str(master_pw.into()));
                write_exclusive_0600(
                    &access,
                    format!("{}\n", JsonVal::Obj(login).to_compact_json()).as_bytes(),
                )?;
                if let Err(e) = fs::rename(temp.join("data"), &target) {
                    let _ = fs::remove_file(&access);
                    return Err(DomainError::Io(format!("rename restored data: {e}")));
                }
                Ok(())
            })();
            let _ = fs::remove_dir_all(&temp);
            res?;
            Ok(format!(
                "DOMAIN4_OFF_GITHUB_RESTORE=PASS\nRESTORED_DATA={}\nPRIVATE_VAULT_LOGIN={}\nLIVE_VAULT_AND_GITHUB=UNCHANGED\n",
                target.display(),
                access.display()
            ))
        }
        Some("enroll") => {
            if current_euid() == 0 {
                return Err(DomainError::Unsupported(
                    "run as operator, no leading sudo".into(),
                ));
            }
            if !is_tty_stdin_stdout() {
                return Err(DomainError::Unsupported(
                    "interactive terminal required for recovery passphrase".into(),
                ));
            }
            let rclone_conf = home.join(".config/rclone/rclone.conf");
            require_owner_file(&rclone_conf, true)?;
            let rclone_text = fs::read_to_string(&rclone_conf)
                .map_err(|e| DomainError::Io(e.to_string()))?;
            if !rclone_text.contains("[MYPC]") || !rclone_text.contains(DOMAIN4_ROOT_ID) {
                return Err(DomainError::Unsupported(
                    "existing MYPC remote identity/token unavailable".into(),
                ));
            }
            let identity_path = home.join("projects/arch-credentials/inputs/vault/identity.txt");
            let creds_path = home.join("projects/arch-credentials/inputs/credentials.json");
            require_owner_file(&identity_path, true)?;
            require_owner_file(&creds_path, true)?;
            let id_text = fs::read_to_string(&identity_path)
                .map_err(|e| DomainError::Io(e.to_string()))?;
            let creds_raw = fs::read_to_string(&creds_path)
                .map_err(|e| DomainError::Io(e.to_string()))?;
            let creds = JsonParser::parse(&creds_raw)
                .ok_or_else(|| DomainError::Unsupported("credentials.json invalid".into()))?;
            let vault_login = creds
                .get("vault")
                .ok_or_else(|| DomainError::Unsupported("credentials missing vault block".into()))?;
            let email = vault_login
                .get("email")
                .and_then(JsonVal::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| DomainError::Unsupported("missing vault email".into()))?;
            let master_pw = vault_login
                .get("master_password")
                .and_then(JsonVal::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| DomainError::Unsupported("missing vault master_password".into()))?;

            let mut boot = BTreeMap::new();
            boot.insert("schema".into(), JsonVal::Num(1.0));
            boot.insert("identity".into(), JsonVal::Str(id_text));
            boot.insert("vault_email".into(), JsonVal::Str(email.into()));
            boot.insert("vault_master_password".into(), JsonVal::Str(master_pw.into()));
            let boot_bytes = JsonVal::Obj(boot).to_compact_json().into_bytes();

            ensure_private_dir(&state_root)?;
            let suffix = random_hex_16()?;
            let session_dir = state_root.join(format!("session-{suffix}"));
            ensure_private_dir(&session_dir)?;

            let result = (|| -> DomainResult<String> {
                // Build isolated rclone config without MYPC root_folder_id
                let mut rec_conf = String::from("[RECOVERY]\n");
                let mut in_mypc = false;
                for line in rclone_text.lines() {
                    let t = line.trim();
                    if t.starts_with('[') && t.ends_with(']') {
                        in_mypc = t == "[MYPC]";
                        continue;
                    }
                    if in_mypc {
                        if t.starts_with("root_folder_id") {
                            rec_conf.push_str("root_folder_id =\n");
                        } else if !t.is_empty() {
                            rec_conf.push_str(line);
                            rec_conf.push('\n');
                        }
                    }
                }
                let rconf_path = session_dir.join(".rclone-recovery.conf");
                write_exclusive_0600(&rconf_path, rec_conf.as_bytes())?;
                let rconf_str = rconf_path.to_string_lossy().into_owned();
                let lsd = runner.run("rclone", &["--config", &rconf_str, "lsd", "RECOVERY:"])?;
                if !lsd.success() {
                    return Err(DomainError::Unsupported("Google Drive RECOVERY root probe failed".into()));
                }

                // Fresh native encrypted backup
                let vault_repo = home.join("projects/vault");
                let backup_sh = vault_repo.join("scripts/backup.sh");
                let snap_out = runner.run(
                    "sudo",
                    &[
                        "-n",
                        "env",
                        &format!("VAULT_REPO={}", vault_repo.display()),
                        &format!("VAULT_DATA_DIR={}", home.join("vaultwarden-data").display()),
                        &format!("VAULT_BACKUPS_DIR={}", session_dir.display()),
                        "bash",
                        &backup_sh.to_string_lossy(),
                    ],
                )?;
                if !snap_out.success() {
                    return Err(DomainError::Unsupported("native backup.sh failed".into()));
                }
                let snap_file = fs::read_dir(&session_dir)
                    .map_err(|e| DomainError::Io(e.to_string()))?
                    .flatten()
                    .map(|e| e.path())
                    .find(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.starts_with("vaultwarden-") && n.ends_with(".tar.gz.age"))
                    })
                    .ok_or_else(|| DomainError::Unsupported("encrypted snapshot missing".into()))?;
                let snap_dest = session_dir.join("vaultwarden-data.tar.gz.age");
                fs::rename(&snap_file, &snap_dest)
                    .map_err(|e| DomainError::Io(e.to_string()))?;

                // Passphrase-seal bootstrap with age -p
                let boot_dest = session_dir.join("recovery-bootstrap.json.age");
                let mut child = Command::new("age")
                    .args(["-p", "-o"])
                    .arg(&boot_dest)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::inherit())
                    .spawn()
                    .map_err(|e| DomainError::Io(format!("spawn age -p: {e}")))?;
                if let Some(mut stdin) = child.stdin.take() {
                    stdin
                        .write_all(&boot_bytes)
                        .map_err(|e| DomainError::Io(e.to_string()))?;
                }
                if !child.wait().map_err(|e| DomainError::Io(e.to_string()))?.success() {
                    return Err(DomainError::Unsupported("age passphrase encryption failed".into()));
                }

                write_exclusive_0600(
                    &session_dir.join("HOW-TO-RECOVER.txt"),
                    b"ARCH BLUEPRINT V2 RECOVERY\nDownload folder and run: blueprint domain4 recover .\n",
                )?;

                let now_unix = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                let (ymd, ts) = local_date_and_timestamp(now_unix);
                let mut files_map = BTreeMap::new();
                for &name in &["vaultwarden-data.tar.gz.age", "recovery-bootstrap.json.age", "HOW-TO-RECOVER.txt"] {
                    let p = session_dir.join(name);
                    let mut entry = BTreeMap::new();
                    entry.insert("sha256".into(), JsonVal::Str(file_sha256(&p)?));
                    entry.insert(
                        "size".into(),
                        JsonVal::Num(fs::metadata(&p).map_err(|e| DomainError::Io(e.to_string()))?.len() as f64),
                    );
                    files_map.insert(name.into(), JsonVal::Obj(entry));
                }
                let mut mf = BTreeMap::new();
                mf.insert("schema".into(), JsonVal::Num(1.0));
                mf.insert("created_local".into(), JsonVal::Str(ts));
                mf.insert("files".into(), JsonVal::Obj(files_map));
                write_exclusive_0600(
                    &session_dir.join("manifest.json"),
                    format!("{}\n", JsonVal::Obj(mf).to_pretty_json()).as_bytes(),
                )?;
                let _ = verify_domain4_manifest(&session_dir)?;

                let tag = format!("{}-{}", ymd.replace('-', ""), &suffix[..12]);
                let remote = format!("RECOVERY:{DOMAIN4_REMOTE_PREFIX}/{tag}");
                let _ = runner.run("rclone", &["--config", &rconf_str, "mkdir", &remote])?;
                for &name in DOMAIN4_CLOUD_FILES {
                    let src = session_dir.join(name);
                    let dst = format!("{remote}/{name}");
                    let up = runner.run(
                        "rclone",
                        &["--config", &rconf_str, "copyto", &src.to_string_lossy(), &dst],
                    )?;
                    if !up.success() {
                        return Err(DomainError::Unsupported(format!("rclone upload failed: {name}")));
                    }
                }
                let complete = session_dir.join("COMPLETE.txt");
                write_exclusive_0600(&complete, b"ARCH_BLUEPRINT_DOMAIN4=COMPLETE\n")?;
                let up_c = runner.run(
                    "rclone",
                    &[
                        "--config",
                        &rconf_str,
                        "copyto",
                        &complete.to_string_lossy(),
                        &format!("{remote}/COMPLETE.txt"),
                    ],
                )?;
                if !up_c.success() {
                    return Err(DomainError::Unsupported("COMPLETE.txt upload failed".into()));
                }

                let mut receipt = BTreeMap::new();
                receipt.insert("schema".into(), JsonVal::Num(1.0));
                receipt.insert("result".into(), JsonVal::Str("PASS".into()));
                receipt.insert(
                    "drive_folder".into(),
                    JsonVal::Str(format!("{DOMAIN4_REMOTE_PREFIX}/{tag}")),
                );
                atomic_write_private(
                    &state_root.join("latest-enrollment.json"),
                    format!("{}\n", JsonVal::Obj(receipt).to_pretty_json()).as_bytes(),
                    0o600,
                )?;
                Ok(format!(
                    "DOMAIN4_CLOUD_KIT=PASS\nDRIVE_LOCATION=My Drive/{DOMAIN4_REMOTE_PREFIX}/{tag}\n"
                ))
            })();
            let _ = fs::remove_dir_all(&session_dir);
            result
        }
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "domain4: unknown subcommand `{other}` (expected status|enroll|recover)"
        ))),
    }
}
