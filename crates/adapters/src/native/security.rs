use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use blueprint_domain::security::{is_howdy_disabled, ProtectedApp};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, FileSystem, SecurityPort, SecuritySnapshot};

use super::posix::{
    read_masked_password, sha256_hex, spawn_scoped_detached, stable_blueprint_exe,
};

const HOWDY_COMPARE: &str = "/usr/lib/howdy/compare.py";
const HOWDY_CONFIG: &str = "/etc/howdy/config.ini";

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
        let cmd: Vec<String> = app.command().iter().map(|s| (*s).to_string()).collect();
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
}
