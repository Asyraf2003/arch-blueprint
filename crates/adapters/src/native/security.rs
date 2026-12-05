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

use super::posix::{read_masked_password, sha256_hex};

const HOWDY_COMPARE: &str = "/usr/lib/howdy/compare.py";
const HOWDY_CONFIG: &str = "/etc/howdy/config.ini";

pub struct NativeSecuritySystem<R: CommandRunner, F: FileSystem> {
    runner: R,
    fs: F,
}

impl<R: CommandRunner, F: FileSystem> NativeSecuritySystem<R, F> {
    pub fn new(runner: R, fs: F) -> Self {
        Self { runner, fs }
    }

    fn howdy_ready(&self) -> bool {
        if !Path::new(HOWDY_COMPARE).is_file() {
            return false;
        }
        if let Ok(cfg) = self.fs.read_to_string(Path::new(HOWDY_CONFIG)) {
            if is_howdy_disabled(&cfg) {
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
            .unwrap_or(false);
        Ok(SecuritySnapshot {
            lock_service_active,
            face_auth_ready: self.howdy_ready(),
        })
    }

    fn face_authenticate(&self) -> DomainResult<bool> {
        let user = env::var("USER")
            .map_err(|_| DomainError::NotFound("USER environment variable unset".into()))?;
        if self.howdy_ready() {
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

    fn password_prompt_fullscreen(&self) -> DomainResult<bool> {
        let exe = env::current_exe()
            .map_err(|e| DomainError::Io(format!("current_exe failed: {e}")))?;
        let runtime = env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let auth_dir = runtime.join("arch-blueprint");
        fs::create_dir_all(&auth_dir)
            .map_err(|e| DomainError::Io(format!("mkdir auth dir: {e}")))?;
        let token = Self::make_nonce();
        let token_file = auth_dir.join(format!(".auth-{}", &token[..16]));
        fs::write(&token_file, "")
            .map_err(|e| DomainError::Io(format!("create nonce file: {e}")))?;
        let _ = fs::set_permissions(&token_file, fs::Permissions::from_mode(0o600));

        let _ = Command::new("alacritty")
            .args([
                "--option",
                "window.startup_mode=\"Fullscreen\"",
                "-e",
                &exe.to_string_lossy(),
                "secure-launch",
                "_prompt",
            ])
            .env("BLUEPRINT_AUTH_FILE", &token_file)
            .env("BLUEPRINT_AUTH_TOKEN", &token)
            .status();

        let written = fs::read_to_string(&token_file).unwrap_or_default();
        let _ = fs::remove_file(&token_file);
        Ok(!token.is_empty() && written.trim() == token)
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
            let Some(password) = read_masked_password("Face not recognized. Enter password: ")?
            else {
                return Ok(1);
            };
            if Self::pam_verify_password(&user, &password) {
                fs::write(&token_file, format!("{token}\n"))
                    .map_err(|e| DomainError::Io(format!("write auth nonce: {e}")))?;
                return Ok(0);
            }
            eprintln!("Authentication failed.");
        }
    }

    fn launch_protected_app(&self, app: ProtectedApp) -> DomainResult<i32> {
        let cmd = app.command();
        if env::var("APP_LIFECYCLE_ACTIVE").is_err() {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let unit = format!("blueprint-app-{}-{ts}.scope", app.lifecycle_scope());
            let mut args = vec!["--user", "--scope", "--unit", &unit, "--"];
            args.extend_from_slice(cmd);
            let status = Command::new("systemd-run")
                .args(&args)
                .env("APP_LIFECYCLE_ACTIVE", "1")
                .status();
            if let Ok(st) = status {
                return Ok(st.code().unwrap_or(0));
            }
        }
        self.runner.run_interactive(cmd[0], &cmd[1..])
    }

    fn lock_available(&self) -> DomainResult<()> {
        let display = env::var("DISPLAY").unwrap_or_default();
        if !display.starts_with(':') {
            return Err(DomainError::Unsupported("DISPLAY X11 tidak tersedia".into()));
        }
        Ok(())
    }

    fn lock_now(&self) -> DomainResult<String> {
        let rt = env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("arch-blueprint");
        let _ = fs::create_dir_all(&rt);
        let lock_file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(rt.join("screen-lock.active"))
            .ok();
        let _ = self.runner.run("dunstctl", &["set-paused", "true"]);
        let unlocked = if self.face_authenticate().unwrap_or(false) {
            true
        } else {
            self.password_prompt_fullscreen()?
        };
        let _ = self.runner.run("dunstctl", &["set-paused", "false"]);
        drop(lock_file);
        if unlocked {
            Ok("LOCK=UNLOCKED\n".into())
        } else {
            Err(DomainError::Unsupported("LOCK=CANCELLED".into()))
        }
    }

    fn lock_daemon(&self) -> DomainResult<()> {
        self.lock_available()?;
        println!("LOCK_DAEMON=READY (native Rust logind PrepareForSleep watcher)");
        let mut child = Command::new("dbus-monitor")
            .args([
                "--system",
                "type='signal',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| DomainError::Io(format!("dbus-monitor failed: {e}")))?;
        let Some(stdout) = child.stdout.take() else {
            return Err(DomainError::Io("dbus-monitor stdout unavailable".into()));
        };
        use std::io::{BufRead, BufReader};
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            // PrepareForSleep emits `boolean false` on resume from suspend.
            if line.trim() == "boolean false" {
                let _ = self.lock_now();
            }
        }
        let _ = child.wait();
        Ok(())
    }
}
