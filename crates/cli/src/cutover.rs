use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use blueprint_domain::{DomainError, DomainResult};

/// All CLI, Openbox shortcut, sync, captions, camera, and daemon entrypoints cut over to the
/// multi-call Rust binary. Only Bash shell init (`bash-init.bash`) and static manual (`nvim-help`)
/// remain outside the Rust engine.
pub const HOME_BIN_LINKS: &[&str] = &[
    "blueprint",
    "helpme",
    "bat",
    "epp",
    "vram",
    "vol",
    "mic",
    "audio",
    "media",
    "zenbook-osd",
    "zenbook-f10",
    "light",
    "layar",
    "wp",
    "oled",
    "malam",
    "baca",
    "fokus",
    "kbd",
    "zenbook-kbd-osd-watch",
    "wifi",
    "bt",
    "vpn",
    "hotspot",
    "secure-launch",
    "zenbook-lock",
    "ai-launcher",
    "app-lifecycle",
    "pc",
    "pc-health",
    "ai",
    "ocr",
    "zenbook-camera",
    "zenbook-captions",
    "zenbook-shortcut",
    "copilot-mode-watch",
    "emoji-sticky",
    "emoji-picker",
    "maria",
    "sai",
    "ds",
    "update",
    "update-pc",
    "info",
    "info-pc",
    "clean",
    "clean-pc",
    "ram-audit",
    "laptop-hardware-snapshot",
    "hp",
    "hp-kde",
    "hp-wireless",
    "cast",
    "kirim",
    "terima",
];

pub const LOCAL_BIN_LINKS: &[&str] = &[
    "ds",
    "secure-launch",
    "openbox-session-start",
    "mypc-watch",
    "mypc-sync",
];

/// Relative paths under `$HOME` for legacy runtime workers migrated into the Rust multi-call binary.
pub const USER_RUNTIME_HELPER_LINKS: &[&str] = &[
    ".local/libexec/arch-blueprint/oled-shift",
    "bin/.wifi-smart/helper",
    "bin/.wifi-smart/portal",
    "bin/.wifi-smart/auto-portal",
];

fn home_dir() -> DomainResult<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME environment variable unset".into()))
}

fn backup_file_path(home: &Path) -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/state"))
        .join("arch-blueprint/cutover-backup.tsv")
}

fn installed_binary_path(home: &Path) -> PathBuf {
    home.join(".local/bin/blueprint")
}

fn managed_link_paths(home: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::with_capacity(
        HOME_BIN_LINKS.len() + LOCAL_BIN_LINKS.len() + USER_RUNTIME_HELPER_LINKS.len(),
    );
    let home_bin = home.join("bin");
    for name in HOME_BIN_LINKS {
        paths.push(home_bin.join(name));
    }
    let local_bin = home.join(".local/bin");
    for name in LOCAL_BIN_LINKS {
        paths.push(local_bin.join(name));
    }
    for rel in USER_RUNTIME_HELPER_LINKS {
        paths.push(home.join(rel));
    }
    paths
}

fn is_runtime_helper_path(home: &Path, path: &Path) -> bool {
    USER_RUNTIME_HELPER_LINKS
        .iter()
        .any(|rel| home.join(rel) == path)
}

fn backup_legacy_dir(home: &Path) -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/state"))
        .join("arch-blueprint/cutover-legacy-files")
}

fn atomic_symlink(target: &Path, link_path: &Path) -> DomainResult<()> {
    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }
    let name = link_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("link");
    let tmp = link_path.with_file_name(format!(".bp-link-{name}.tmp"));
    let _ = fs::remove_file(&tmp);
    symlink(target, &tmp)
        .map_err(|e| DomainError::Io(format!("symlink {} -> {}: {e}", tmp.display(), target.display())))?;
    fs::rename(&tmp, link_path)
        .map_err(|e| DomainError::Io(format!("rename {} -> {}: {e}", tmp.display(), link_path.display())))?;
    Ok(())
}

fn load_backup(path: &Path) -> BTreeMap<PathBuf, (String, String)> {
    let mut map = BTreeMap::new();
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    for line in raw.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 2 {
            let kind = parts[0].to_string();
            let link = PathBuf::from(parts[1]);
            let orig = parts.get(2).copied().unwrap_or("").to_string();
            map.insert(link, (kind, orig));
        }
    }
    map
}

fn save_backup(path: &Path, map: &BTreeMap<PathBuf, (String, String)>) -> DomainResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }
    let mut text = String::new();
    for (link, (kind, orig)) in map {
        text.push_str(&format!("{kind}\t{}\t{orig}\n", link.display()));
    }
    let tmp = path.with_extension("tsv.tmp");
    fs::write(&tmp, text)
        .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
    fs::rename(&tmp, path)
        .map_err(|e| DomainError::Io(format!("rename {}: {e}", path.display())))?;
    Ok(())
}

pub fn install_cutover() -> DomainResult<String> {
    let home = home_dir()?;
    let source_exe = env::current_exe()
        .map_err(|e| DomainError::Io(format!("current_exe failed: {e}")))?;
    let dest_bin = installed_binary_path(&home);

    if let Some(parent) = dest_bin.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }

    // Install binary atomically unless already executing from the installed destination.
    let same_file = fs::canonicalize(&source_exe).ok() == fs::canonicalize(&dest_bin).ok();
    if !same_file {
        let tmp_bin = dest_bin.with_file_name(".blueprint.bin.tmp");
        fs::copy(&source_exe, &tmp_bin)
            .map_err(|e| DomainError::Io(format!("copy {} -> {}: {e}", source_exe.display(), tmp_bin.display())))?;
        fs::set_permissions(&tmp_bin, fs::Permissions::from_mode(0o755))
            .map_err(|e| DomainError::Io(format!("chmod {}: {e}", tmp_bin.display())))?;
        fs::rename(&tmp_bin, &dest_bin)
            .map_err(|e| DomainError::Io(format!("install {}: {e}", dest_bin.display())))?;
    }

    // Install on-demand camera ML shared library if built alongside or embedded from build.rs.
    let src_so = source_exe
        .parent()
        .map(|p| p.join("libbp_camera_ml.so"))
        .filter(|p| p.is_file())
        .or_else(blueprint_adapters::native::camera::camera_ml_build_path);
    if let Some(src_so) = src_so {
        let dest_so = home.join(".local/lib/blueprint/libbp_camera_ml.so");
        if let Some(parent) = dest_so.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
        }
        let tmp_so = dest_so.with_file_name(".libbp_camera_ml.so.tmp");
        fs::copy(&src_so, &tmp_so)
            .map_err(|e| DomainError::Io(format!("copy {} -> {}: {e}", src_so.display(), tmp_so.display())))?;
        fs::set_permissions(&tmp_so, fs::Permissions::from_mode(0o755))
            .map_err(|e| DomainError::Io(format!("chmod {}: {e}", tmp_so.display())))?;
        fs::rename(&tmp_so, &dest_so)
            .map_err(|e| DomainError::Io(format!("install {}: {e}", dest_so.display())))?;
    }

    let backup_path = backup_file_path(&home);
    let mut backup = load_backup(&backup_path);
    let links = managed_link_paths(&home);

    for link in &links {
        if !backup.contains_key(link) {
            match fs::symlink_metadata(link) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    let target = fs::read_link(link)
                        .map_err(|e| DomainError::Io(format!("readlink {}: {e}", link.display())))?;
                    if target != dest_bin {
                        backup.insert(
                            link.clone(),
                            ("SYMLINK".to_string(), target.display().to_string()),
                        );
                    }
                }
                Ok(meta) if meta.file_type().is_file() && is_runtime_helper_path(&home, link) => {
                    let head = fs::read(link).unwrap_or_default();
                    if !head.starts_with(b"#!") {
                        return Err(DomainError::Unsupported(format!(
                            "refusing to overwrite non-script file: {}",
                            link.display()
                        )));
                    }
                    let legacy_dir = backup_legacy_dir(&home);
                    fs::create_dir_all(&legacy_dir)
                        .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", legacy_dir.display())))?;
                    let flat_name = link
                        .strip_prefix(&home)
                        .unwrap_or(link)
                        .to_string_lossy()
                        .replace('/', "_");
                    let saved = legacy_dir.join(flat_name);
                    fs::copy(link, &saved)
                        .map_err(|e| DomainError::Io(format!("backup {}: {e}", link.display())))?;
                    backup.insert(
                        link.clone(),
                        ("FILE".to_string(), saved.display().to_string()),
                    );
                }
                Ok(_) => {
                    return Err(DomainError::Unsupported(format!(
                        "refusing to overwrite regular non-symlink file: {}",
                        link.display()
                    )));
                }
                Err(_) => {
                    backup.insert(link.clone(), ("ABSENT".to_string(), String::new()));
                }
            }
        }
    }
    save_backup(&backup_path, &backup)?;

    let mut applied: Vec<PathBuf> = Vec::with_capacity(links.len());
    for link in &links {
        if let Err(err) = atomic_symlink(&dest_bin, link) {
            let mut rb_errors = Vec::new();
            for prev_link in applied.iter().rev() {
                if let Some((kind, orig)) = backup.get(prev_link) {
                    if let Err(rb_err) = restore_link_entry(prev_link, kind, orig) {
                        rb_errors.push(format!("{}: {rb_err}", prev_link.display()));
                    }
                }
            }
            if rb_errors.is_empty() {
                return Err(DomainError::Io(format!(
                    "{err} (CUTOVER_ROLLBACK=VERIFIED, restored {} links)",
                    applied.len()
                )));
            }
            return Err(DomainError::Io(format!(
                "{err} (CUTOVER_ROLLBACK=FAILED: {})",
                rb_errors.join("; ")
            )));
        }
        applied.push(link.clone());
    }

    Ok(format!(
        "BLUEPRINT_BINARY={}\nCUTOVER_BACKUP={}\nCUTOVER_LINKS={} (all pointing to Rust blueprint)\nCUTOVER_INSTALL=PASS\n",
        dest_bin.display(),
        backup_path.display(),
        links.len()
    ))
}

fn restore_link_entry(link: &Path, kind: &str, orig: &str) -> DomainResult<bool> {
    match kind {
        "SYMLINK" if !orig.is_empty() => {
            atomic_symlink(Path::new(orig), link)?;
            Ok(true)
        }
        "FILE" if !orig.is_empty() => {
            let tmp = link.with_file_name(format!(
                ".bp-restore-{}.tmp",
                link.file_name().and_then(|s| s.to_str()).unwrap_or("file")
            ));
            fs::copy(orig, &tmp)
                .map_err(|e| DomainError::Io(format!("restore copy {orig}: {e}")))?;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
                .map_err(|e| DomainError::Io(format!("chmod {}: {e}", tmp.display())))?;
            fs::rename(&tmp, link)
                .map_err(|e| DomainError::Io(format!("restore rename {}: {e}", link.display())))?;
            Ok(true)
        }
        "ABSENT" => match fs::remove_file(link) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(DomainError::Io(format!(
                "remove {}: {e}",
                link.display()
            ))),
        },
        _ => Ok(false),
    }
}

pub fn verify_cutover() -> DomainResult<String> {
    let home = home_dir()?;
    let dest_bin = installed_binary_path(&home);
    if !dest_bin.is_file() {
        return Err(DomainError::NotFound(format!(
            "installed binary missing: {}",
            dest_bin.display()
        )));
    }
    let links = managed_link_paths(&home);
    let mut mismatches = Vec::new();
    for link in &links {
        match fs::read_link(link) {
            Ok(target) if target == dest_bin => {}
            Ok(other) => mismatches.push(format!("{} -> {} (expected {})", link.display(), other.display(), dest_bin.display())),
            Err(_) => mismatches.push(format!("{} (missing or not symlink)", link.display())),
        }
    }
    if !mismatches.is_empty() {
        return Err(DomainError::Unsupported(format!(
            "CUTOVER_VERIFY=FAIL ({} mismatches):\n{}",
            mismatches.len(),
            mismatches.join("\n")
        )));
    }
    Ok(format!(
        "CUTOVER_BINARY={} (OK)\nCUTOVER_VERIFY=PASS ({}/{} links -> Rust blueprint)\n",
        dest_bin.display(),
        links.len(),
        links.len()
    ))
}

pub fn rollback_cutover() -> DomainResult<String> {
    let home = home_dir()?;
    let backup_path = backup_file_path(&home);
    if !backup_path.is_file() {
        return Err(DomainError::NotFound(format!(
            "no cutover backup found at {}",
            backup_path.display()
        )));
    }
    let backup = load_backup(&backup_path);
    let mut restored = 0usize;
    let mut removed = 0usize;
    for (link, (kind, orig)) in &backup {
        match kind.as_str() {
            "SYMLINK" | "FILE" if !orig.is_empty() && restore_link_entry(link, kind, orig)? => {
                restored += 1;
            }
            "ABSENT" if restore_link_entry(link, kind, orig)? => {
                removed += 1;
            }
            _ => {}
        }
    }
    Ok(format!(
        "CUTOVER_ROLLBACK=PASS (restored={restored} symlinks, removed={removed} new links)\n"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn restore_link_entry_reports_real_removal_and_errors_instead_of_false_success() {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("bp-cutover-test-{uniq}"));
        fs::create_dir_all(&root).unwrap();

        // Missing ABSENT entry returns Ok(false) (not falsely counted as removed).
        let missing = root.join("never-existed");
        assert!(!restore_link_entry(&missing, "ABSENT", "").unwrap());

        // Existing file returns Ok(true) and is actually deleted.
        let present = root.join("link-present");
        fs::write(&present, b"x").unwrap();
        assert!(restore_link_entry(&present, "ABSENT", "").unwrap());
        assert!(!present.exists());

        // Non-empty directory cannot be removed by remove_file -> must return Err, not false success.
        let non_empty_dir = root.join("dir-not-link");
        fs::create_dir_all(&non_empty_dir).unwrap();
        fs::write(non_empty_dir.join("child"), b"x").unwrap();
        assert!(restore_link_entry(&non_empty_dir, "ABSENT", "").is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
