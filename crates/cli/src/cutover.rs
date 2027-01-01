use std::env;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use blueprint_adapters::native::camera::{verify_camera_ml_abi, BUNDLED_CAMERA_ML};
use blueprint_adapters::native::posix::FileLockGuard;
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
    "howdy",
    "ai-launcher",
    "ai-profile",
    "app-lifecycle",
    "codex",
    "claude",
    "agy",
    "gpt",
    "chatgpt",
    "claude-desktop",
    "antigravity",
    "traycer",
    "qwen",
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
    "jadwal",
    "start",
];

pub const LOCAL_BIN_LINKS: &[&str] = &[
    "ds",
    "secure-launch",
    "wayland-session-start",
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

pub fn install_cutover() -> DomainResult<String> {
    let home = home_dir()?;
    let source_exe = env::current_exe()
        .map_err(|e| DomainError::Io(format!("current_exe failed: {e}")))?;
    let dest_bin = installed_binary_path(&home);

    if let Some(parent) = dest_bin.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }

    let _lock = FileLockGuard::acquire_blocking(&dest_bin.with_file_name(".blueprint-install.lock"))?;

    let links = managed_link_paths(&home);
    for link in &links {
        match fs::symlink_metadata(link) {
            Ok(meta) if meta.file_type().is_symlink() => {}
            Ok(meta) if meta.file_type().is_file() && is_runtime_helper_path(&home, link) => {
                let head = fs::read(link).unwrap_or_default();
                if !head.starts_with(b"#!") {
                    return Err(DomainError::Unsupported(format!(
                        "refusing to overwrite non-script file: {}",
                        link.display()
                    )));
                }
            }
            Ok(_) => {
                return Err(DomainError::Unsupported(format!(
                    "refusing to overwrite regular non-symlink file: {}",
                    link.display()
                )));
            }
            Err(_) => {}
        }
    }

    let dest_so = home.join(".local/lib/blueprint/libbp_camera_ml.so");
    let src_so = source_exe.with_file_name("libbp_camera_ml.so");
    if BUNDLED_CAMERA_ML.is_some() || src_so.is_file() {
        fs::create_dir_all(dest_so.parent().unwrap())
            .map_err(|e| DomainError::Io(format!("create library directory: {e}")))?;
        let tmp = dest_so.with_extension("so.tmp");
        let install = || -> DomainResult<()> {
            if let Some(bytes) = BUNDLED_CAMERA_ML {
                fs::write(&tmp, bytes)
                    .map_err(|e| DomainError::Io(format!("stage {}: {e}", tmp.display())))?;
            } else {
                fs::copy(&src_so, &tmp)
                    .map_err(|e| DomainError::Io(format!("copy {}: {e}", src_so.display())))?;
            }
            verify_camera_ml_abi(&tmp)?;
            fs::rename(&tmp, &dest_so)
                .map_err(|e| DomainError::Io(format!("install {}: {e}", dest_so.display())))
        };
        if let Err(e) = install() {
            let _ = fs::remove_file(tmp);
            return Err(e);
        }
    } else if dest_so.exists() {
        verify_camera_ml_abi(&dest_so)?;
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

    for link in &links {
        atomic_symlink(&dest_bin, link)?;
    }

    Ok(format!(
        "BLUEPRINT_BINARY={}\nCUTOVER_LINKS={} (all pointing to Rust blueprint)\nCUTOVER_INSTALL=PASS\n",
        dest_bin.display(),
        links.len()
    ))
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
    let dest_so = home.join(".local/lib/blueprint/libbp_camera_ml.so");
    if BUNDLED_CAMERA_ML.is_some() || dest_so.exists() {
        verify_camera_ml_abi(&dest_so)?;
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
