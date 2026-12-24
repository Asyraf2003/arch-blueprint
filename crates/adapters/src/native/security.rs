use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use blueprint_domain::security::{
    is_howdy_disabled, set_howdy_disabled_in_ini, ProtectedApp,
};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, FileSystem, SecurityPort, SecuritySnapshot};

use super::posix::{
    read_masked_password, sha256_hex, spawn_scoped_detached, spawn_scoped_detached_env,
    stable_blueprint_exe,
};

const HOWDY_COMPARE: &str = "/usr/lib/howdy/compare.py";
const HOWDY_CONFIG: &str = "/etc/howdy/config.ini";
const HOWDY_BIN: &str = "/usr/bin/howdy";
const SYSTEM_BLUEPRINT_BIN: &str = "/usr/local/bin/blueprint";

fn is_effective_root() -> bool {
    extern "C" {
        fn geteuid() -> u32;
    }
    unsafe { geteuid() == 0 }
}

fn pam_verify_root_password(password: &str) -> bool {
    let mut cmd = if is_effective_root() {
        let mut c = Command::new("/usr/bin/pamtester");
        c.args(["system-auth", "root", "authenticate"]);
        c
    } else {
        let mut c = Command::new("/usr/bin/sudo");
        c.args(["-n", "/usr/bin/pamtester", "system-auth", "root", "authenticate"]);
        c
    };
    let Ok(mut child) = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("{password}\n").as_bytes());
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

fn verify_root_password_tty() -> DomainResult<bool> {
    extern "C" {
        fn isatty(fd: std::ffi::c_int) -> std::ffi::c_int;
    }
    if unsafe { isatty(0) } == 0 {
        return Ok(false);
    }
    for _ in 0..3 {
        let Some(password) = read_masked_password("Password root: ")? else {
            return Ok(false);
        };
        if pam_verify_root_password(&password) {
            return Ok(true);
        }
        eprintln!("Password root salah.");
    }
    Ok(false)
}

/// Core policy for `howdy on|off`:
/// - Guest is always denied (fail-closed).
/// - `off` (tightening security -> password fallback) runs immediately without a password prompt.
/// - `on` (enabling face scan) strictly requires root password verification when currently OFF.
pub fn howdy_toggle_with<V, W>(
    is_guest: bool,
    currently_enabled: bool,
    target_enabled: bool,
    verify_root_password: V,
    write_disabled: W,
) -> DomainResult<String>
where
    V: FnOnce() -> DomainResult<bool>,
    W: FnOnce(bool) -> DomainResult<()>,
{
    if is_guest {
        return Err(DomainError::Unsupported(
            "HOWDY_AUTH=DENIED (akun guest tidak diizinkan mengubah Howdy)".into(),
        ));
    }
    if !target_enabled {
        write_disabled(true)?;
        return Ok(
            "HOWDY=OFF (disabled = true; semua autentikasi memakai password)\n".into(),
        );
    }
    if currently_enabled {
        return Ok("HOWDY=ON (sudah aktif)\n".into());
    }
    if !verify_root_password()? {
        return Err(DomainError::Unsupported(
            "HOWDY_AUTH=DENIED (password root diperlukan untuk mengaktifkan Howdy)".into(),
        ));
    }
    write_disabled(false)?;
    Ok("HOWDY=ON (disabled = false; face scan aktif)\n".into())
}

fn write_howdy_disabled_direct(path: &Path, disabled: bool) -> DomainResult<()> {
    let raw = fs::read_to_string(path)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))?;
    let updated = set_howdy_disabled_in_ini(&raw, disabled);
    let tmp = path.with_file_name(".config.ini.blueprint.tmp");
    fs::write(&tmp, &updated)
        .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644));
    fs::rename(&tmp, path)
        .map_err(|e| DomainError::Io(format!("rename {} -> {}: {e}", tmp.display(), path.display())))?;
    Ok(())
}

fn apply_howdy_disabled_native(disabled: bool) -> DomainResult<()> {
    if is_effective_root() {
        return write_howdy_disabled_direct(Path::new(HOWDY_CONFIG), disabled);
    }
    let helper = if Path::new(SYSTEM_BLUEPRINT_BIN).is_file() {
        PathBuf::from(SYSTEM_BLUEPRINT_BIN)
    } else {
        stable_blueprint_exe()
    };
    let flag = if disabled { "true" } else { "false" };
    let out = Command::new("/usr/bin/sudo")
        .args([
            "-n",
            &helper.to_string_lossy(),
            "howdy",
            "_set-disabled",
            flag,
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| DomainError::Io(format!("sudo howdy _set-disabled failed: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(DomainError::Io(format!(
            "gagal mengubah /etc/howdy/config.ini (exit {:?}): {stderr}",
            out.status.code()
        )));
    }
    Ok(())
}

fn howdy_ready_from_str(cfg: Option<&str>) -> bool {
    if !Path::new(HOWDY_COMPARE).is_file() {
        return false;
    }
    if let Some(cfg) = cfg {
        if is_howdy_disabled(cfg) {
            return false;
        }
    }
    true
}

fn pam_verify_password(user: &str, password: &str) -> bool {
    let Ok(mut child) = Command::new("/usr/bin/pamtester")
        .args(["system-auth", user, "authenticate"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("{password}\n").as_bytes());
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

fn make_nonce() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    sha256_hex(format!("{nanos}:{pid}:arch-blueprint-auth").as_bytes())
}

pub fn is_guest_user_native() -> bool {
    Command::new("id")
        .arg("-un")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "guest")
        .unwrap_or(false)
}

pub fn face_authenticate_native_with_ready(howdy_ready: bool) -> DomainResult<bool> {
    let user = env::var("USER")
        .map_err(|_| DomainError::NotFound("USER environment variable unset".into()))?;
    if howdy_ready {
        let status = Command::new("/usr/bin/sudo")
            .args([
                "-n",
                "/usr/bin/env",
                "-u",
                "DISPLAY",
                "-u",
                "WAYLAND_DISPLAY",
                "-u",
                "XAUTHORITY",
                "PATH=/nonexistent",
                "/usr/bin/python3",
                HOWDY_COMPARE,
                &user,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| DomainError::Io(format!("howdy compare.py failed: {e}")))?;
        return Ok(status.success());
    }
    let status = Command::new("/usr/bin/sudo")
        .args([
            "-n",
            "/usr/bin/pamtester",
            "browser-auth",
            &user,
            "authenticate",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| DomainError::Io(format!("pamtester failed: {e}")))?;
    Ok(status.success())
}

pub fn password_prompt_fullscreen_native() -> DomainResult<bool> {
    let exe = stable_blueprint_exe();
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let auth_dir = runtime.join("arch-blueprint");
    fs::create_dir_all(&auth_dir)
        .map_err(|e| DomainError::Io(format!("mkdir auth dir: {e}")))?;
    let token = make_nonce();
    let token_file = auth_dir.join(format!(".auth-{}", &token[..16]));
    fs::write(&token_file, "")
        .map_err(|e| DomainError::Io(format!("create nonce file: {e}")))?;
    let _ = fs::set_permissions(&token_file, fs::Permissions::from_mode(0o600));

    let _ = Command::new("alacritty")
        .args([
            "--class",
            "blueprint-auth",
            "--title",
            "blueprint-auth",
            "-o",
            "window.dimensions.columns=42",
            "-o",
            "window.dimensions.lines=4",
            "-o",
            "window.padding.x=10",
            "-o",
            "window.padding.y=8",
            "-e",
            &exe.to_string_lossy(),
            "secure-launch",
            "_prompt",
        ])
        .env("BLUEPRINT_AUTH_FILE", &token_file)
        .env("BLUEPRINT_AUTH_TOKEN", &token)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let written = fs::read_to_string(&token_file).unwrap_or_default();
    let _ = fs::remove_file(&token_file);
    Ok(!token.is_empty() && written.trim() == token)
}

fn password_prompt_tty_native() -> DomainResult<bool> {
    extern "C" {
        fn isatty(fd: std::ffi::c_int) -> std::ffi::c_int;
    }
    if unsafe { isatty(0) } == 0 {
        return Ok(false);
    }
    let user = env::var("USER")
        .map_err(|_| DomainError::NotFound("USER environment variable unset".into()))?;
    loop {
        let Some(password) = read_masked_password("Face not recognized. Enter password: ")?
        else {
            return Ok(false);
        };
        if pam_verify_password(&user, &password) {
            return Ok(true);
        }
        eprintln!("Authentication failed.");
    }
}

/// Core operator authentication gate policy (never bypassed for guest).
pub fn authenticate_operator_with<F, P>(
    is_guest: bool,
    face_auth: F,
    password_prompt: P,
) -> DomainResult<bool>
where
    F: FnOnce() -> DomainResult<bool>,
    P: FnOnce() -> DomainResult<bool>,
{
    if is_guest {
        return Ok(false);
    }
    if face_auth().unwrap_or(false) {
        return Ok(true);
    }
    password_prompt()
}

/// Native operator authentication: silent Howdy IR face scan with PAM password fallback
/// (fullscreen `blueprint-auth` Alacritty under Wayland/X11, or masked TTY prompt headless).
pub fn authenticate_operator() -> DomainResult<bool> {
    let howdy_cfg = fs::read_to_string(HOWDY_CONFIG).ok();
    let howdy_ready = howdy_ready_from_str(howdy_cfg.as_deref());
    let has_graphical = super::wayland::is_wayland_active()
        || env::var("DISPLAY")
            .map(|d| d.starts_with(':'))
            .unwrap_or(false);
    authenticate_operator_with(
        is_guest_user_native(),
        || face_authenticate_native_with_ready(howdy_ready),
        || {
            if has_graphical {
                password_prompt_fullscreen_native()
            } else {
                password_prompt_tty_native()
            }
        },
    )
}

pub struct NativeSecuritySystem<R: CommandRunner, F: FileSystem> {
    runner: R,
    fs: F,
}

impl<R: CommandRunner, F: FileSystem> NativeSecuritySystem<R, F> {
    pub fn new(runner: R, fs: F) -> Self {
        Self { runner, fs }
    }

    fn howdy_ready(&self) -> bool {
        let cfg = self.fs.read_to_string(Path::new(HOWDY_CONFIG)).ok();
        howdy_ready_from_str(cfg.as_deref())
    }
}

impl<R: CommandRunner, F: FileSystem> SecurityPort for NativeSecuritySystem<R, F> {
    fn is_guest_user(&self) -> bool {
        self.runner
            .run("id", &["-un"])
            .ok()
            .map(|o| o.stdout.trim() == "guest")
            .unwrap_or(false)
    }

    fn security_status(&self) -> DomainResult<SecuritySnapshot> {
        let lock_service_active = self
            .runner
            .run("systemctl", &["--user", "is-active", "blueprint-lock.service"])
            .map(|o| o.success())
            .unwrap_or(false)
            || super::lock::is_lock_daemon_active();
        Ok(SecuritySnapshot {
            lock_service_active,
            face_auth_ready: self.howdy_ready(),
        })
    }

    fn face_authenticate(&self) -> DomainResult<bool> {
        face_authenticate_native_with_ready(self.howdy_ready())
    }

    fn password_prompt_fullscreen(&self) -> DomainResult<bool> {
        password_prompt_fullscreen_native()
    }

    fn run_inline_password_prompt(&self) -> DomainResult<i32> {
        let user = env::var("USER")
            .map_err(|_| DomainError::NotFound("USER unset".into()))?;
        let token_file = env::var("BLUEPRINT_AUTH_FILE")
            .map_err(|_| DomainError::InvalidArgument("BLUEPRINT_AUTH_FILE unset".into()))?;
        let token = env::var("BLUEPRINT_AUTH_TOKEN")
            .map_err(|_| DomainError::InvalidArgument("BLUEPRINT_AUTH_TOKEN unset".into()))?;
        if token.is_empty() || !Path::new(&token_file).is_file() {
            return Ok(1);
        }

        print!("\x1b[H\x1b[2J");
        loop {
            let Some(password) = read_masked_password("Password: ")? else {
                return Ok(1);
            };
            if pam_verify_password(&user, &password) {
                fs::write(&token_file, format!("{token}\n"))
                    .map_err(|e| DomainError::Io(format!("write auth nonce: {e}")))?;
                return Ok(0);
            }
            eprintln!("Password salah.");
        }
    }

    fn launch_protected_app(&self, app: ProtectedApp) -> DomainResult<i32> {
        let mut cmd: Vec<String> = app.command().iter().map(|s| (*s).to_string()).collect();
        if app == ProtectedApp::ZapFast {
            if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
                let resolved = super::maintenance::zapfast::resolve_binary(&home);
                if let Some(first) = cmd.first_mut() {
                    *first = resolved.to_string_lossy().into_owned();
                }
            }
        }
        if app == ProtectedApp::ChatGpt {
            let (profiled_cmd, extra_env) = super::ai_profiles::apply_active_desktop_profile(
                blueprint_domain::ai_profiles::ManagedAiTool::Gpt,
                &cmd,
            )?;
            let env_refs: Vec<(&str, &str)> = extra_env
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            spawn_scoped_detached_env(app.lifecycle_scope(), &profiled_cmd, &env_refs)?;
            return Ok(0);
        }
        spawn_scoped_detached(app.lifecycle_scope(), &cmd)?;
        Ok(0)
    }

    fn lock_available(&self) -> DomainResult<()> {
        if super::wayland::is_wayland_active() {
            return Ok(());
        }
        let display = env::var("DISPLAY").unwrap_or_default();
        if !display.starts_with(':') {
            return Err(DomainError::Unsupported(
                "sesi grafis Wayland/X11 tidak tersedia".into(),
            ));
        }
        Ok(())
    }

    fn lock_now(&self) -> DomainResult<String> {
        let code = super::lock::run_lock("manual", None)?;
        if code == 0 {
            Ok("LOCK=UNLOCKED\n".into())
        } else {
            Err(DomainError::Unsupported("LOCK=CANCELLED".into()))
        }
    }

    fn lock_daemon(&self) -> DomainResult<()> {
        super::lock::run_lock_daemon()
    }

    fn lock_internal(&self, args: &[String]) -> DomainResult<i32> {
        super::lock::run_lock_internal(args)
    }

    fn howdy_status(&self) -> DomainResult<bool> {
        Ok(self.howdy_ready())
    }

    fn howdy_set_enabled(&self, enabled: bool) -> DomainResult<String> {
        howdy_toggle_with(
            self.is_guest_user(),
            self.howdy_ready(),
            enabled,
            verify_root_password_tty,
            apply_howdy_disabled_native,
        )
    }

    fn howdy_set_disabled_internal(&self, disabled: bool) -> DomainResult<String> {
        if !is_effective_root() {
            return Err(DomainError::Unsupported(
                "howdy _set-disabled memerlukan hak root".into(),
            ));
        }
        write_howdy_disabled_direct(Path::new(HOWDY_CONFIG), disabled)?;
        Ok(format!(
            "HOWDY_DISABLED={}\n",
            if disabled { "true" } else { "false" }
        ))
    }

    fn howdy_passthrough(&self, args: &[String]) -> DomainResult<i32> {
        let status = Command::new(HOWDY_BIN)
            .args(args)
            .status()
            .map_err(|e| DomainError::Io(format!("exec {HOWDY_BIN} failed: {e}")))?;
        Ok(status.code().unwrap_or(1))
    }
}
