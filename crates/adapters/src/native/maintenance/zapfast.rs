//! Rolling-release-safe custom ZapFast overlay manager.
//!
//! Pacman/AUR owns `/usr/bin/zapfast` (`zapfast-bin`). Our locally patched binary
//! (adding 1:1 VC main/PiP view swap) lives outside pacman ownership under
//! `~/.local/lib/blueprint/zapfast/` with atomic symlinks:
//! - `~/.local/lib/blueprint/zapfast/current` -> `zapfast-<version>`
//! - `~/.local/bin/zapfast` -> `~/.local/lib/blueprint/zapfast/current`
//!
//! On `update pc`, whenever `zapfast-bin` rolls forward (or the canonical patch changes),
//! this module rebuilds the matching upstream release tag (`v<version>`) with the patch.
//! If an upstream refactor ever causes a patch conflict, `update pc` stays GREEN and
//! removes any stale version symlink so `secure-launch zapfast` transparently falls back
//! to stock `/usr/bin/zapfast`.
use super::{atomic_write, CommandRunner, FileSystem, Path};
use crate::native::posix::sha256_hex;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;

const REPO_URL: &str = "https://github.com/crmne/zapfast.git";
const PATCH_REL_PATH: &str = "desired/host/zenbook/zapfast-package/0001-blueprint-vc-swap-view.patch";

fn parse_upstream_version(pacman_q_stdout: &str) -> Option<String> {
    let ver_rel = pacman_q_stdout.split_whitespace().nth(1)?;
    let upstream = ver_rel.split('-').next()?.trim();
    if upstream.is_empty()
        || !upstream
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+'))
    {
        return None;
    }
    Some(upstream.to_string())
}

fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

fn atomic_symlink(target: &Path, link_path: &Path) -> std::io::Result<()> {
    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = link_path.with_extension(format!("tmp-{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    symlink(target, &tmp)?;
    fs::rename(&tmp, link_path)
}

fn prune_old_binaries(store_dir: &Path, keep_name: &str) {
    let Ok(entries) = fs::read_dir(store_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if name_s.starts_with("zapfast-") && name_s != keep_name {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Ensures `~/.local/lib/blueprint/zapfast/current` matches the installed `zapfast-bin`
/// version and canonical VC-swap patch. Never fails `update pc` on upstream patch drift.
pub fn sync_custom_build<R: CommandRunner, F: FileSystem>(
    runner: &R,
    fs_port: &F,
    repo_root: Option<&Path>,
    out: &mut String,
) {
    let Some(home) = fs_port.home_dir() else {
        return;
    };
    let Some(repo) = repo_root else {
        return;
    };
    let patch_path = repo.join(PATCH_REL_PATH);
    if !patch_path.is_file() {
        return;
    }
    let Ok(q_out) = runner.run("pacman", &["-Q", "zapfast-bin"]) else {
        return;
    };
    if !q_out.success() {
        return;
    }
    let Some(version) = parse_upstream_version(&q_out.stdout) else {
        return;
    };
    let Ok(patch_bytes) = fs::read(&patch_path) else {
        return;
    };
    let patch_sha = sha256_hex(&patch_bytes);

    let store_dir = home.join(".local/lib/blueprint/zapfast");
    let current_link = store_dir.join("current");
    let user_bin_link = home.join(".local/bin/zapfast");
    let version_file = store_dir.join("version.txt");
    let sha_file = store_dir.join("patch.sha256");

    let recorded_ver = fs::read_to_string(&version_file)
        .ok()
        .map(|s| s.trim().to_string());
    let recorded_sha = fs::read_to_string(&sha_file)
        .ok()
        .map(|s| s.trim().to_string());

    if recorded_ver.as_deref() == Some(version.as_str())
        && recorded_sha.as_deref() == Some(patch_sha.as_str())
        && is_executable_file(&current_link)
    {
        let _ = atomic_symlink(&current_link, &user_bin_link);
        out.push_str(&format!("ZAPFAST_CUSTOM=OK ({version}, patched)\n"));
        return;
    }

    let build_dir = std::env::temp_dir().join(format!("blueprint-zapfast-build-{version}"));
    let _ = fs::remove_dir_all(&build_dir);
    let tag = format!("v{version}");
    let build_dir_s = build_dir.to_string_lossy().into_owned();
    let patch_s = patch_path.to_string_lossy().into_owned();

    let clone_ok = runner
        .run(
            "git",
            &[
                "clone",
                "--depth",
                "1",
                "--branch",
                &tag,
                REPO_URL,
                &build_dir_s,
            ],
        )
        .map(|o| o.success())
        .unwrap_or(false);
    if !clone_ok {
        out.push_str(&format!(
            "ZAPFAST_CUSTOM=FALLBACK_STOCK (gagal clone {tag}; stock /usr/bin/zapfast aktif)\n"
        ));
        let _ = fs::remove_file(&current_link);
        return;
    }

    let patch_ok = runner
        .run("git", &["-C", &build_dir_s, "apply", "--check", &patch_s])
        .map(|o| o.success())
        .unwrap_or(false)
        && runner
            .run("git", &["-C", &build_dir_s, "apply", &patch_s])
            .map(|o| o.success())
            .unwrap_or(false);
    if !patch_ok {
        let _ = fs::remove_dir_all(&build_dir);
        let _ = fs::remove_file(&current_link);
        out.push_str(&format!(
            "ZAPFAST_CUSTOM=FALLBACK_STOCK (patch konflik pada {tag}; perlu rebase, stock /usr/bin/zapfast aktif)\n"
        ));
        return;
    }

    let manifest = build_dir.join("Cargo.toml").to_string_lossy().into_owned();
    let build_code = runner
        .run_interactive(
            "cargo",
            &[
                "build",
                "--release",
                "--manifest-path",
                &manifest,
                "--bin",
                "zapfast",
            ],
        )
        .unwrap_or(1);
    let built_bin = build_dir.join("target/release/zapfast");
    if build_code != 0 || !is_executable_file(&built_bin) {
        let _ = fs::remove_dir_all(&build_dir);
        let _ = fs::remove_file(&current_link);
        out.push_str(&format!(
            "ZAPFAST_CUSTOM=FALLBACK_STOCK (cargo build gagal pada {tag}; stock /usr/bin/zapfast aktif)\n"
        ));
        return;
    }

    let bin_name = format!("zapfast-{version}");
    let dest_bin = store_dir.join(&bin_name);
    let tmp_bin = store_dir.join(format!(".{bin_name}.tmp-{}", std::process::id()));
    let installed_ok = (|| -> std::io::Result<()> {
        fs::create_dir_all(&store_dir)?;
        fs::copy(&built_bin, &tmp_bin)?;
        fs::set_permissions(&tmp_bin, fs::Permissions::from_mode(0o755))?;
        fs::rename(&tmp_bin, &dest_bin)?;
        atomic_symlink(Path::new(&bin_name), &current_link)?;
        atomic_symlink(&current_link, &user_bin_link)?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&build_dir);

    if installed_ok.is_ok()
        && atomic_write(&version_file, &format!("{version}\n")).is_ok()
        && atomic_write(&sha_file, &format!("{patch_sha}\n")).is_ok()
    {
        prune_old_binaries(&store_dir, &bin_name);
        out.push_str(&format!("ZAPFAST_CUSTOM=REBUILT ({version}, patched)\n"));
    } else {
        let _ = fs::remove_file(&tmp_bin);
        out.push_str(&format!(
            "ZAPFAST_CUSTOM=FALLBACK_STOCK (gagal pasang biner {version}; stock /usr/bin/zapfast aktif)\n"
        ));
    }
}

/// Resolves the active ZapFast binary path: prefers our rolling-release-safe patched symlink
/// `~/.local/lib/blueprint/zapfast/current` and transparently falls back to stock `/usr/bin/zapfast`.
pub fn resolve_binary(home: &Path) -> PathBuf {
    let custom = home.join(".local/lib/blueprint/zapfast/current");
    if is_executable_file(&custom) {
        custom
    } else {
        PathBuf::from("/usr/bin/zapfast")
    }
}
