use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use blueprint_domain::ai::{shortcut_label, AiApp, PcMode};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{AiPort, CommandRunner, FileSystem};

use super::posix::run_terminal_menu;

pub struct NativeAiSystem<R: CommandRunner, F: FileSystem> {
    runner: R,
    fs: F,
}

impl<R: CommandRunner, F: FileSystem> NativeAiSystem<R, F> {
    pub fn new(runner: R, fs: F) -> Self {
        Self { runner, fs }
    }

    fn pc_mode_path(&self) -> DomainResult<PathBuf> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| self.fs.home_dir().map(|h| h.join(".config")))
            .ok_or_else(|| DomainError::NotFound("HOME/XDG_CONFIG_HOME unset".into()))?;
        Ok(base.join("arch-blueprint/pc-mode"))
    }

    fn is_executable(path: &Path) -> bool {
        fs::metadata(path)
            .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
            .unwrap_or(false)
    }

    fn which(program: &str) -> Option<PathBuf> {
        let path_var = env::var_os("PATH")?;
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(program);
            if Self::is_executable(&candidate) {
                return Some(candidate);
            }
        }
        None
    }

    fn notify(&self, summary: &str, body: Option<&str>) {
        let mut args = vec![
            "-a",
            "zenbook-shortcut",
            "-t",
            "2200",
            "-h",
            "string:x-dunst-stack-tag:zenbook-feature",
            summary,
        ];
        if let Some(b) = body {
            args.push(b);
        }
        let _ = self.runner.run("notify-send", &args);
    }

    fn spawn_scoped(scope: &str, cmd: &[String]) -> DomainResult<i32> {
        if cmd.is_empty() {
            return Err(DomainError::InvalidArgument(
                "app-lifecycle: missing command".into(),
            ));
        }
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let clean_scope: String = scope
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
            .collect();
        let unit = format!("blueprint-app-{clean_scope}-{ts}.scope");
        let mut args = vec!["--user", "--scope", "--unit", &unit, "--"];
        for part in cmd {
            args.push(part.as_str());
        }
        let status = Command::new("systemd-run")
            .args(&args)
            .env("APP_LIFECYCLE_ACTIVE", "1")
            .status()
            .map_err(|e| DomainError::Io(format!("systemd-run failed: {e}")))?;
        Ok(status.code().unwrap_or(0))
    }

    fn apply_camera_udev_rule(&self, target: &str) -> DomainResult<()> {
        let Some(home) = self.fs.home_dir() else {
            return Ok(());
        };
        let rule_src = [
            home.join(format!("bin/.pc/camera-{target}.rules")),
            home.join(format!(
                "projects/arch-blueprint/desired/host/zenbook/pc/camera-{target}.rules"
            )),
        ]
        .into_iter()
        .find(|p| p.is_file());
        let Some(src) = rule_src else {
            return Ok(());
        };
        let dest = "/etc/udev/rules.d/71-zenbook-camera-ai.rules";
        let src_s = src.to_string_lossy().into_owned();
        let inst = self.runner.run(
            "sudo",
            &["-n", "install", "-o", "root", "-g", "root", "-m", "0644", &src_s, dest],
        )?;
        if !inst.success() {
            return Err(DomainError::CommandFailed {
                program: "sudo install camera udev rule".into(),
                code: inst.status_code,
                stderr: inst.stderr,
            });
        }
        let _ = self.runner.run("sudo", &["-n", "udevadm", "control", "--reload"]);
        let _ = self.runner.run(
            "sudo",
            &[
                "-n",
                "udevadm",
                "trigger",
                "--subsystem-match=video4linux",
                "--action=change",
            ],
        );
        let _ = self
            .runner
            .run("sudo", &["-n", "udevadm", "settle", "--timeout=5"]);
        Ok(())
    }

    fn transition_pc_mode(&self, mode: PcMode) -> DomainResult<String> {
        let mut out = String::new();
        match mode {
            PcMode::Ai => {
                let _ = self.apply_camera_udev_rule("ai");
                self.set_pc_mode(PcMode::Ai)?;
                let _ = self
                    .runner
                    .run("systemctl", &["--user", "start", "blueprint-media.service"]);
                let _ = super::media::run_media_command(&["auto".into()]);
                let cam_msg = super::camera::run_camera(&["start".into()])
                    .unwrap_or_else(|e| format!("CAMERA_BROKER=DEFERRED ({e})\n"));
                out.push_str("PC_MODE=AI\n");
                out.push_str(&cam_msg);
            }
            PcMode::Default => {
                let _ = super::captions::run_captions(&["off".into()]);
                let _ = super::media::control_ai_audio("off");
                let _ = super::camera::run_camera(&["stop".into()]);
                let _ = self.apply_camera_udev_rule("default");
                self.set_pc_mode(PcMode::Default)?;
                out.push_str("PC_MODE=DEFAULT (kamera RGB native; Mic/Speaker AI OFF)\n");
            }
        }
        Ok(out)
    }
}

impl<R: CommandRunner, F: FileSystem> AiPort for NativeAiSystem<R, F> {
    fn read_pc_mode(&self) -> DomainResult<PcMode> {
        let mode_path = self.pc_mode_path()?;
        if !self.fs.exists(&mode_path) {
            return Ok(PcMode::Ai);
        }
        let raw = self.fs.read_to_string(&mode_path)?;
        PcMode::parse(&raw).ok_or_else(|| {
            DomainError::Unsupported("pc-mode rusak; jalankan `pc ai off` untuk pemulihan.".into())
        })
    }

    fn set_pc_mode(&self, mode: PcMode) -> DomainResult<String> {
        let mode_path = self.pc_mode_path()?;
        let value = match mode {
            PcMode::Ai => "ai\n",
            PcMode::Default => "off\n",
        };
        self.fs.write_string(&mode_path, value)?;
        Ok(format!("PC_MODE={}\n", mode.as_str().to_uppercase()))
    }

    fn resolve_ai_app(&self, app: AiApp) -> Option<Vec<String>> {
        let home = self.fs.home_dir()?;
        match app {
            AiApp::Claude => Self::which("claude-desktop").map(|p| vec![p.display().to_string()]),
            AiApp::Antigravity => {
                for candidate in [
                    home.join(".local/opt/antigravity/Antigravity"),
                    home.join("apps/Antigravity/Antigravity"),
                ] {
                    if Self::is_executable(&candidate) {
                        return Some(vec![candidate.display().to_string()]);
                    }
                }
                Self::which("Antigravity")
                    .or_else(|| Self::which("antigravity"))
                    .map(|p| vec![p.display().to_string()])
            }
            AiApp::Traycer => {
                let candidate = home.join("projects/ai/traycer/Traycer.AppImage");
                if Self::is_executable(&candidate) {
                    Some(vec![candidate.display().to_string()])
                } else {
                    None
                }
            }
            AiApp::Gpt => {
                if Path::new("/usr/bin/chatgpt").is_file() {
                    let exe = env::current_exe()
                        .ok()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "blueprint".to_string());
                    Some(vec![exe, "secure-launch".to_string(), "chatgpt".to_string()])
                } else {
                    None
                }
            }
        }
    }

    fn launch_ai_menu(&self) -> DomainResult<i32> {
        let items: Vec<(String, bool)> = AiApp::ALL
            .iter()
            .map(|&app| (app.name().to_string(), self.resolve_ai_app(app).is_some()))
            .collect();
        let Some(idx) = run_terminal_menu("Select AI application:", &items)? else {
            return Ok(0);
        };
        let app = AiApp::ALL[idx];
        let Some(cmd) = self.resolve_ai_app(app) else {
            return Err(DomainError::NotFound(format!(
                "{} belum terpasang. Install dari sumber resmi dahulu.",
                app.name()
            )));
        };
        let _ = Command::new(&cmd[0])
            .args(&cmd[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| DomainError::Io(format!("failed to launch {}: {e}", app.name())))?;
        Ok(0)
    }

    fn run_app_lifecycle(&self, args: &[String]) -> DomainResult<i32> {
        if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
            println!("Usage: app-lifecycle <scope> <command> [args...]");
            return Ok(0);
        }
        if args.len() < 2 {
            return Err(DomainError::InvalidArgument(
                "Usage: app-lifecycle <scope> <command> [args...]".into(),
            ));
        }
        Self::spawn_scoped(&args[0], &args[1..])
    }

    fn run_pc_subcommand(&self, args: &[String]) -> DomainResult<String> {
        match args.first().map(String::as_str) {
            None | Some("status") => {
                let mode = self.read_pc_mode()?;
                let media_st = super::media::format_media_status().unwrap_or_default();
                Ok(format!(
                    "PC_MODE={}\n{media_st}",
                    mode.as_str().to_uppercase()
                ))
            }
            Some("_toggle") => {
                let next = match self.read_pc_mode().unwrap_or(PcMode::Ai) {
                    PcMode::Ai => PcMode::Default,
                    PcMode::Default => PcMode::Ai,
                };
                let mut res = self.transition_pc_mode(next)?;
                res.push_str(&format!(
                    "PC_SHORTCUT_MODE={}\n",
                    if next == PcMode::Ai { "ai" } else { "off" }
                ));
                Ok(res)
            }
            Some("ai") => match args.get(1).map(String::as_str) {
                None | Some("on") => self.transition_pc_mode(PcMode::Ai),
                Some("off") => self.transition_pc_mode(PcMode::Default),
                Some(other) => Err(DomainError::InvalidArgument(format!("pc ai: invalid `{other}`"))),
            },
            Some("wifi") => match args.get(1).map(String::as_str).unwrap_or("status") {
                "status" => Ok(self.runner.run("nmcli", &["-t", "-f", "WIFI", "general"])?.stdout),
                "on" => {
                    self.runner.run("nmcli", &["radio", "wifi", "on"])?;
                    Ok("WIFI=ON\n".into())
                }
                "off" => {
                    self.runner.run("nmcli", &["radio", "wifi", "off"])?;
                    Ok("WIFI=OFF\n".into())
                }
                other => Err(DomainError::InvalidArgument(format!("pc wifi: invalid `{other}`"))),
            },
            Some("sync") => match args.get(1).map(String::as_str).unwrap_or("status") {
                "status" => {
                    let st = self
                        .runner
                        .run("systemctl", &["--user", "is-active", "drive-sync.timer"])?
                        .stdout;
                    Ok(format!("SYNC_TIMER={}\n", st.trim()))
                }
                "on" => {
                    self.runner
                        .run("systemctl", &["--user", "start", "drive-sync.timer"])?;
                    Ok("SYNC_TIMER=ON\n".into())
                }
                "off" => {
                    self.runner
                        .run("systemctl", &["--user", "stop", "drive-sync.timer"])?;
                    Ok("SYNC_TIMER=OFF\n".into())
                }
                other => Err(DomainError::InvalidArgument(format!("pc sync: invalid `{other}`"))),
            },
            Some("vault") => match args.get(1).map(String::as_str).unwrap_or("status") {
                "status" => {
                    let st = self
                        .runner
                        .run("systemctl", &["is-active", "vaultwarden-backup.path"])?
                        .stdout;
                    Ok(format!("VAULT_BACKUP={}\n", st.trim()))
                }
                "on" => {
                    self.runner.run(
                        "sudo",
                        &["-n", "systemctl", "enable", "--now", "vaultwarden-backup.path"],
                    )?;
                    Ok("VAULT_BACKUP=ON\n".into())
                }
                "off" => {
                    self.runner.run(
                        "sudo",
                        &["-n", "systemctl", "disable", "--now", "vaultwarden-backup.path"],
                    )?;
                    Ok("VAULT_BACKUP=OFF\n".into())
                }
                other => Err(DomainError::InvalidArgument(format!("pc vault: invalid `{other}`"))),
            },
            Some(other) => Err(DomainError::InvalidArgument(format!("pc: unknown `{other}`"))),
        }
    }

    fn run_pc_health(&self) -> DomainResult<String> {
        let mode = self.read_pc_mode().map(|m| m.as_str()).unwrap_or("unknown");
        let unit = |scope: &[&str], name: &str| -> String {
            let mut a = scope.to_vec();
            a.extend(["is-active", name]);
            self.runner
                .run("systemctl", &a)
                .map(|o| o.stdout.trim().to_string())
                .unwrap_or_else(|_| "unknown".into())
        };
        let failed = self
            .runner
            .run("systemctl", &["--failed", "--no-legend", "--plain", "--no-pager"])
            .map(|o| o.stdout.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0);
        let lock = unit(&["--user"], "blueprint-lock.service");
        let oled = unit(&["--user"], "blueprint-oled-shift.service");
        let media_svc = unit(&["--user"], "blueprint-media.service");
        let sync = unit(&["--user"], "drive-sync.timer");
        let nm = unit(&[], "NetworkManager.service");
        let bt = unit(&[], "bluetooth.service");
        Ok(format!(
            "PC_MODE         : {mode}\n\
             SYSTEM_FAILED   : {failed}\n\
             MEDIA_DAEMON    : {media_svc}\n\
             LOCK_SERVICE    : {lock}\n\
             OLED_SHIFT      : {oled}\n\
             DRIVE_SYNC      : {sync}\n\
             NETWORK_MANAGER : {nm}\n\
             BLUETOOTH       : {bt}\n"
        ))
    }

    fn run_shortcut(&self, args: &[String]) -> DomainResult<String> {
        let first = args.first().map(String::as_str).unwrap_or("");
        if first == "_exec" && args.len() >= 2 {
            let _ = Command::new(&args[1])
                .args(&args[2..])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| DomainError::Io(format!("shortcut _exec `{}` failed: {e}", args[1])))?;
            return Ok(String::new());
        }
        if first == "_super" {
            return Ok(String::new());
        }
        if first == "_pc_event" || first == "pc" {
            let out = self.run_pc_subcommand(&["_toggle".into()])?;
            let is_ai = out.contains("PC_SHORTCUT_MODE=ai");
            let msg = if is_ai { "PC AI" } else { "PC non-AI" };
            self.notify("Mode PC", Some(msg));
            return Ok(out);
        }
        if first == "kamera" {
            let out = super::camera::toggle_camera_shortcut()?;
            let summary = out.lines().next().unwrap_or("Kamera AI");
            self.notify("Kamera AI", Some(summary));
            return Ok(out);
        }
        if matches!(first, "audio" | "mic") {
            let out = super::media::toggle_voice_ai_shortcut()?;
            let summary = out.lines().next().unwrap_or("Mic AI");
            self.notify("Mic AI", Some(summary));
            return Ok(out);
        }
        if first == "tuning" {
            let out = super::media::toggle_tuning_shortcut()?;
            let summary = out.lines().next().unwrap_or("Audio AI");
            self.notify("Audio AI", Some(summary));
            return Ok(out);
        }
        if first == "teks" {
            let msg = "Fitur ditunda";
            self.notify("Teks audio", Some(msg));
            return Ok(format!("{msg}\n"));
        }
        let label = shortcut_label(first).ok_or_else(|| {
            DomainError::InvalidArgument(format!("zenbook-shortcut: unknown feature `{first}`"))
        })?;
        let exe = env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "blueprint".into());
        let (target_cmd, target_args): (&str, Vec<&str>) = match first {
            "bluetooth" => ("bt", vec!["status"]),
            "vpn" => ("vpn", vec!["toggle"]),
            "sync" => ("ds", vec!["status"]),
            "server" => ("maria", vec!["stackstatus"]),
            "malam" => ("malam", vec![]),
            "baca" => ("baca", vec![]),
            "fokus" => ("fokus", vec![]),
            "kbd" => ("kbd", vec![]),
            "wallpaper" => ("wp", vec!["cycle"]),
            "hotspot" => ("hotspot", vec!["status"]),
            "pc" => ("pc", vec!["status"]),
            _ => ("ai", vec![first]),
        };
        let mut full = vec![target_cmd];
        full.extend(target_args);
        let out = self.runner.run(&exe, &full)?;
        let summary = out.stdout.lines().next().unwrap_or(label);
        self.notify(label, Some(summary));
        Ok(out.stdout)
    }

    fn run_ai_feature(&self, args: &[String]) -> DomainResult<String> {
        let sub = args.first().map(String::as_str).unwrap_or("status");
        match sub {
            "-h" | "--help" | "help" => Ok(
                "ai [status | auto | mic|speaker|audio [on|off|auto|status] | kamera|bingkai|mata [on|off] | teks|dikte]\n\
                 Kontrol terpadu AI lokal Zenbook (100% Rust):\n\
                   ai mic [on|off|auto|preset <natural|strong|raw>]  ANC mic sendiri (otomatis saat call)\n\
                   ai speaker [on|off|auto]                         ANC suara lawan bicara (manual)\n\
                   ai audio [on|off|auto]                           Gabungan ANC mic + suara lawan\n\
                   ai auto                                          Reset semua override ke otomatis\n\
                   ai kamera [on|off]                               Blur latar Camera AI (bawaan RAW)\n\
                   ai bingkai [on|off] / ai mata [on|off]           Auto-framing & Eye contact CPU\n\
                   ai teks / ai dikte                               Live captions & dikte lokal\n\
                 Monitor real-time: media watch | media status.\n"
                    .into(),
            ),
            "status" => {
                let mode = self.read_pc_mode().map(|m| m.as_str()).unwrap_or("unknown");
                let media_st = super::media::format_media_status().unwrap_or_default();
                Ok(format!("AI_PC_MODE={mode}\n{media_st}"))
            }
            "auto" => super::media::run_media_command(&["auto".into()]),
            "voice" | "mic" => {
                let act = args.get(1).map(String::as_str).unwrap_or("status");
                let preset = args.get(2).map(String::as_str);
                super::media::control_mic_ai(act, preset)
            }
            "speaker" => {
                let act = args.get(1).map(String::as_str).unwrap_or("status");
                super::media::control_speaker_anc(act)
            }
            "audio" => {
                let act = args.get(1).map(String::as_str).unwrap_or("status");
                super::media::control_ai_audio(act)
            }
            "teks" => super::captions::run_captions(&args[1..]),
            "dikte" => super::captions::run_captions(args),
            "kamera" => super::camera::run_camera(&args[1..]),
            "mata" | "bingkai" => super::camera::run_camera(args),
            other => Err(DomainError::InvalidArgument(format!(
                "ai: fitur tidak dikenal `{other}` (gunakan status|auto|mic|speaker|audio|teks|dikte|kamera|mata|bingkai)"
            ))),
        }
    }

    fn run_ocr(&self, args: &[String]) -> DomainResult<String> {
        if matches!(
            args.first().map(String::as_str),
            Some("-h" | "--help" | "help")
        ) {
            return Ok(
                "ocr [image_path]\n\
                 Ekstrak teks lokal memakai Tesseract (ind+eng). Tanpa argumen: baca info tesseract.\n"
                    .into(),
            );
        }
        let Some(image_path) = args.first() else {
            let ver = self.runner.run("tesseract", &["--version"])?;
            let first = ver.stdout.lines().next().unwrap_or("tesseract ready");
            return Ok(format!("OCR={first}\n"));
        };
        let out = self
            .runner
            .run("tesseract", &[image_path, "stdout", "-l", "ind+eng"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "tesseract".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(out.stdout)
    }

    fn run_copilot_watch(&self, args: &[String]) -> DomainResult<String> {
        super::daemons::run_copilot_mode_watch(args)
    }

    fn run_emoji(&self, args: &[String]) -> DomainResult<i32> {
        super::daemons::run_emoji(args)
    }

    fn run_captions(&self, args: &[String]) -> DomainResult<String> {
        super::captions::run_captions(args)
    }

    fn run_camera(&self, args: &[String]) -> DomainResult<String> {
        super::camera::run_camera(args)
    }
}
