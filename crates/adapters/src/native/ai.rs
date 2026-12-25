use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use blueprint_domain::ai::{
    decide_previous_action, known_gui_scope, media_pause_fade_steps, media_play_fade_steps,
    parse_playerctl_status_lines, rank_media_players, resolve_drun_command, shortcut_label, AiApp,
    LifecycleTarget, MediaPlaybackAction, PcMode, PlayerState, PreviousDecision,
    MEDIA_PAUSE_CONFIRM_MAX_POLLS, MEDIA_PAUSE_CONFIRM_POLL_MS, MEDIA_PAUSE_FADE_STEP_MS,
    MEDIA_PAUSE_RESTORE_SETTLE_MS, MEDIA_PLAY_FADE_STEP_MS,
};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{AiPort, CommandRunner, FileSystem};

use super::posix::{
    expand_tilde_path, run_terminal_menu, spawn_detached, spawn_scoped_detached,
    spawn_scoped_detached_env, stable_blueprint_exe,
};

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
        if super::posix::active_graphical_session().is_none() {
            return;
        }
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
        let _ = spawn_detached("notify-send", &args, &[]);
    }

    fn spawn_scoped(scope: &str, cmd: &[String]) -> DomainResult<i32> {
        if let Some(first) = cmd.first() {
            if let Some(tool) = blueprint_domain::ai_profiles::ManagedAiTool::from_desktop_executable(first) {
                let (profiled_cmd, extra_env) =
                    super::ai_profiles::apply_active_desktop_profile(tool, cmd)?;
                let env_refs: Vec<(&str, &str)> = extra_env
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                spawn_scoped_detached_env(scope, &profiled_cmd, &env_refs)?;
                return Ok(0);
            }
        }
        spawn_scoped_detached(scope, cmd)?;
        Ok(0)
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

    fn media_runtime_dir(&self) -> PathBuf {
        env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", super::posix::current_uid())))
            .join("arch-blueprint")
    }

    fn now_epoch_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn run_media_playback(&self, action: MediaPlaybackAction) -> DomainResult<String> {
        let status_out = self
            .runner
            .run("playerctl", &["-a", "--format", "{{playerInstance}}\t{{status}}", "status"])?;
        let players = parse_playerctl_status_lines(&status_out.stdout);
        if players.is_empty() {
            return Ok("MEDIA=NO_PLAYER\n".into());
        }

        let rt = self.media_runtime_dir();
        let last_player_path = rt.join("last-media-player");
        let last_restart_path = rt.join("last-media-restart");

        let last_player = self
            .fs
            .read_to_string(&last_player_path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let candidates = rank_media_players(&players, last_player.as_deref());
        if candidates.is_empty() {
            return Ok("MEDIA=NO_PLAYER\n".into());
        }

        let mut last_err: Option<DomainError> = None;
        for candidate in candidates {
            let player = candidate.to_string();
            let state = players
                .iter()
                .find(|p| p.instance == player)
                .map(|p| p.state)
                .unwrap_or(PlayerState::Other);
            match self.try_media_action_on_player(action, &player, state, &rt, &last_restart_path) {
                Ok(out) => {
                    // Only remember a player that actually accepted the command so stale/non-controllable
                    // browser MPRIS stubs never poison future Alt Gr + 8/9/0 presses.
                    let _ = self.fs.write_string(&last_player_path, &format!("{player}\n"));
                    return Ok(out);
                }
                Err(err) => {
                    last_err = Some(err);
                }
            }
        }
        Err(last_err.unwrap_or_else(|| DomainError::Unsupported("tidak ada player media aktif.".into())))
    }

    fn read_player_volume(&self, player: &str) -> Option<f64> {
        self.runner
            .run("playerctl", &["-p", player, "volume"])
            .ok()
            .filter(|o| o.success())
            .and_then(|o| o.stdout.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 2.0)
    }

    fn set_player_volume(&self, player: &str, vol: f64) -> bool {
        let formatted = format!("{:.3}", vol.clamp(0.0, 1.5));
        self.runner
            .run("playerctl", &["-p", player, "volume", &formatted])
            .map(|o| o.success())
            .unwrap_or(false)
    }

    fn read_single_player_state(&self, player: &str) -> Option<PlayerState> {
        let out = self
            .runner
            .run("playerctl", &["-p", player, "status"])
            .ok()?;
        if !out.success() {
            return None;
        }
        Some(match out.stdout.trim() {
            "Playing" => PlayerState::Playing,
            "Paused" => PlayerState::Paused,
            "Stopped" => PlayerState::Stopped,
            _ => PlayerState::Other,
        })
    }

    fn wait_until_player_paused<C: Fn() -> bool>(&self, player: &str, is_superseded: &C) -> bool {
        for _ in 0..MEDIA_PAUSE_CONFIRM_MAX_POLLS {
            if is_superseded() {
                return false;
            }
            if self.read_single_player_state(player) != Some(PlayerState::Playing) {
                return true;
            }
            thread::sleep(Duration::from_millis(MEDIA_PAUSE_CONFIRM_POLL_MS));
        }
        false
    }

    fn fade_volume_backup_path(rt: &Path, player: &str) -> PathBuf {
        let safe: String = player
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        rt.join(format!("media-fade-vol-{safe}"))
    }

    fn run_play_pause_with_fade(
        &self,
        player: &str,
        state: PlayerState,
        rt: &Path,
    ) -> DomainResult<String> {
        let seq_path = rt.join("media-fade-seq");
        let token = format!("{}:{}", Self::now_epoch_ms(), std::process::id());
        let _ = self.fs.write_string(&seq_path, &token);
        let is_superseded = || -> bool {
            self.fs
                .read_to_string(&seq_path)
                .ok()
                .map(|s| s.trim() != token)
                .unwrap_or(false)
        };
        let vol_backup_path = Self::fade_volume_backup_path(rt, player);

        match state {
            PlayerState::Playing => {
                if let Some(cur_vol) = self.read_player_volume(player) {
                    let steps = media_pause_fade_steps(cur_vol);
                    if !steps.is_empty() && self.set_player_volume(player, steps[0]) {
                        let _ = self
                            .fs
                            .write_string(&vol_backup_path, &format!("{cur_vol:.3}\n"));
                        let mut interrupted = false;
                        for &v in &steps[1..] {
                            thread::sleep(Duration::from_millis(MEDIA_PAUSE_FADE_STEP_MS));
                            if is_superseded() {
                                interrupted = true;
                                break;
                            }
                            if !self.set_player_volume(player, v) {
                                break;
                            }
                        }
                        if interrupted {
                            return Ok(format!("MEDIA=PLAY_PAUSE player={player}\n"));
                        }
                        let pause_res = self.runner.run("playerctl", &["-p", player, "pause"])?;
                        if !pause_res.success() {
                            let _ = self.set_player_volume(player, cur_vol);
                            return Err(DomainError::CommandFailed {
                                program: format!("playerctl -p {player} pause"),
                                code: pause_res.status_code,
                                stderr: pause_res.stderr,
                            });
                        }
                        // Confirm MPRIS actually transitioned out of Playing and allow
                        // the audio buffer to drain completely before restoring volume,
                        // avoiding a full-volume pop right before audio stops.
                        let _ = self.wait_until_player_paused(player, &is_superseded);
                        let mut settled_ms = 0u64;
                        while settled_ms < MEDIA_PAUSE_RESTORE_SETTLE_MS {
                            if is_superseded() {
                                return Ok(format!("MEDIA=PLAY_PAUSE player={player}\n"));
                            }
                            let slice = (MEDIA_PAUSE_RESTORE_SETTLE_MS - settled_ms)
                                .min(MEDIA_PAUSE_CONFIRM_POLL_MS);
                            thread::sleep(Duration::from_millis(slice));
                            settled_ms += slice;
                        }
                        if !is_superseded() {
                            let _ = self.set_player_volume(player, cur_vol);
                            let _ = self.fs.write_string(&vol_backup_path, "");
                        }
                        return Ok(format!("MEDIA=PLAY_PAUSE player={player}\n"));
                    }
                }
            }
            PlayerState::Paused | PlayerState::Stopped => {
                if let Some(cur_vol) = self.read_player_volume(player) {
                    let saved_vol = self
                        .fs
                        .read_to_string(&vol_backup_path)
                        .ok()
                        .and_then(|s| s.trim().parse::<f64>().ok())
                        .filter(|v| v.is_finite() && *v > 0.05 && *v <= 1.5);
                    let target_vol = if cur_vol <= 0.05 {
                        saved_vol.unwrap_or(1.0)
                    } else {
                        cur_vol
                    };
                    let (start_vol, ramp) = media_play_fade_steps(target_vol);
                    if target_vol > 0.02 && self.set_player_volume(player, start_vol) {
                        let play_res = self.runner.run("playerctl", &["-p", player, "play"])?;
                        if !play_res.success() {
                            let _ = self.set_player_volume(player, target_vol);
                            return Err(DomainError::CommandFailed {
                                program: format!("playerctl -p {player} play"),
                                code: play_res.status_code,
                                stderr: play_res.stderr,
                            });
                        }
                        for v in ramp {
                            thread::sleep(Duration::from_millis(MEDIA_PLAY_FADE_STEP_MS));
                            if is_superseded() {
                                break;
                            }
                            let _ = self.set_player_volume(player, v);
                        }
                        let _ = self.fs.write_string(&vol_backup_path, "");
                        return Ok(format!("MEDIA=PLAY_PAUSE player={player}\n"));
                    }
                }
            }
            PlayerState::Other => {}
        }

        // Fallback when MPRIS volume is unavailable/unsupported: direct instant play-pause.
        let res = self.runner.run("playerctl", &["-p", player, "play-pause"])?;
        if !res.success() {
            return Err(DomainError::CommandFailed {
                program: format!("playerctl -p {player} play-pause"),
                code: res.status_code,
                stderr: res.stderr,
            });
        }
        Ok(format!("MEDIA=PLAY_PAUSE player={player}\n"))
    }

    fn try_media_action_on_player(
        &self,
        action: MediaPlaybackAction,
        player: &str,
        state: PlayerState,
        rt: &Path,
        last_restart_path: &Path,
    ) -> DomainResult<String> {
        match action {
            MediaPlaybackAction::PlayPause => self.run_play_pause_with_fade(player, state, rt),
            MediaPlaybackAction::Next => {
                let res = self.runner.run("playerctl", &["-p", player, "next"])?;
                if !res.success() {
                    return Err(DomainError::CommandFailed {
                        program: format!("playerctl -p {player} next"),
                        code: res.status_code,
                        stderr: res.stderr,
                    });
                }
                let _ = self.fs.write_string(last_restart_path, "");
                Ok(format!("MEDIA=NEXT player={player}\n"))
            }
            MediaPlaybackAction::PreviousOrRestart => {
                let now_ms = Self::now_epoch_ms();
                let recent_restart_elapsed_ms = self
                    .fs
                    .read_to_string(last_restart_path)
                    .ok()
                    .and_then(|raw| {
                        let (ts_s, saved_player) = raw.trim().split_once('\t')?;
                        if saved_player != player {
                            return None;
                        }
                        let ts = ts_s.parse::<u64>().ok()?;
                        (now_ms >= ts).then_some(now_ms - ts)
                    });

                let position_secs = self
                    .runner
                    .run("playerctl", &["-p", player, "position"])
                    .ok()
                    .filter(|o| o.success())
                    .and_then(|o| o.stdout.trim().parse::<f64>().ok());

                match decide_previous_action(position_secs, recent_restart_elapsed_ms) {
                    PreviousDecision::RestartTrack => {
                        let seek = self
                            .runner
                            .run("playerctl", &["-p", player, "position", "0"])?;
                        if seek.success() {
                            let _ = self
                                .fs
                                .write_string(last_restart_path, &format!("{now_ms}\t{player}\n"));
                            return Ok(format!("MEDIA=RESTART player={player}\n"));
                        }
                        // Non-seekable stream/player fallback: jump directly to previous track.
                        let prev = self.runner.run("playerctl", &["-p", player, "previous"])?;
                        if !prev.success() {
                            return Err(DomainError::CommandFailed {
                                program: format!("playerctl -p {player} previous"),
                                code: prev.status_code,
                                stderr: prev.stderr,
                            });
                        }
                        let _ = self.fs.write_string(last_restart_path, "");
                        Ok(format!("MEDIA=PREVIOUS player={player}\n"))
                    }
                    PreviousDecision::PreviousTrack => {
                        let prev = self.runner.run("playerctl", &["-p", player, "previous"])?;
                        if !prev.success() {
                            return Err(DomainError::CommandFailed {
                                program: format!("playerctl -p {player} previous"),
                                code: prev.status_code,
                                stderr: prev.stderr,
                            });
                        }
                        let _ = self.fs.write_string(last_restart_path, "");
                        Ok(format!("MEDIA=PREVIOUS player={player}\n"))
                    }
                }
            }
        }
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
                let _ = super::captions::run_captions(&["dikte".into(), "off".into()]);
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
            AiApp::Claude => super::ai_profiles::resolve_real_tool_binary(
                blueprint_domain::ai_profiles::ManagedAiTool::ClaudeDesktop,
                &home,
            )
            .map(|p| vec![p.display().to_string()]),
            AiApp::Antigravity => super::ai_profiles::resolve_real_tool_binary(
                blueprint_domain::ai_profiles::ManagedAiTool::Antigravity,
                &home,
            )
            .map(|p| vec![p.display().to_string()]),
            AiApp::Traycer => super::ai_profiles::resolve_real_tool_binary(
                blueprint_domain::ai_profiles::ManagedAiTool::Traycer,
                &home,
            )
            .map(|p| vec![p.display().to_string()]),
            AiApp::Gpt => super::ai_profiles::resolve_real_tool_binary(
                blueprint_domain::ai_profiles::ManagedAiTool::Gpt,
                &home,
            )
            .map(|_| {
                let exe = stable_blueprint_exe().display().to_string();
                vec![exe, "secure-launch".to_string(), "chatgpt".to_string()]
            }),
            AiApp::AiLocal => {
                let root = home.join("projects/ai/ai-local");
                let launcher = root.join("scripts/05-launch-app.sh");
                let server = root.join("llama.cpp/build/bin/llama-server");
                if Self::is_executable(&launcher) && Self::is_executable(&server) {
                    Some(vec![launcher.display().to_string()])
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
        let Some(idx) = run_terminal_menu("Pilih AI", &items)? else {
            return Ok(0);
        };
        let app = AiApp::ALL[idx];
        let Some(cmd) = self.resolve_ai_app(app) else {
            return Err(DomainError::NotFound(format!(
                "{} belum terpasang. Install dari sumber resmi dahulu.",
                app.name()
            )));
        };
        // Detach into a fresh POSIX session (`setsid()`) and per-app systemd scope so closing
        // the Copilot fullscreen Alacritty (or exiting an interactive terminal) never sends
        // SIGHUP to the launched desktop app or `secure-launch chatgpt` handoff.
        match app {
            AiApp::Gpt => {
                let arg_refs: Vec<&str> = cmd[1..].iter().map(String::as_str).collect();
                spawn_detached(&cmd[0], &arg_refs, &[])
                    .map_err(|e| DomainError::Io(format!("failed to launch {}: {e}", app.name())))?;
            }
            AiApp::Claude | AiApp::Antigravity | AiApp::Traycer | AiApp::AiLocal => {
                Self::spawn_scoped(app.scope(), &cmd)
                    .map_err(|e| DomainError::Io(format!("failed to launch {}: {e}", app.name())))?;
            }
        }
        Ok(0)
    }

    fn run_app_lifecycle(&self, args: &[String]) -> DomainResult<i32> {
        if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
            println!("Usage: app-lifecycle <scope> <command> [args...]\n       app-lifecycle _drun <command> [args...]");
            return Ok(0);
        }
        if args[0] == "_drun" {
            match resolve_drun_command(&args[1..])? {
                LifecycleTarget::Direct(cmd) => {
                    let prog = expand_tilde_path(&cmd[0]);
                    let arg_refs: Vec<&str> = cmd[1..].iter().map(String::as_str).collect();
                    spawn_detached(&prog, &arg_refs, &[])?;
                    return Ok(0);
                }
                LifecycleTarget::Scoped { scope, command } => {
                    return Self::spawn_scoped(&scope, &command);
                }
            }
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
                        &["-n", "systemctl", "start", "vaultwarden-backup.path"],
                    )?;
                    Ok("VAULT_BACKUP=ON\n".into())
                }
                "off" => {
                    self.runner.run(
                        "sudo",
                        &["-n", "systemctl", "stop", "vaultwarden-backup.path"],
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
            let prog = expand_tilde_path(&args[1]);
            let rest = &args[2..];
            let head = Path::new(&prog)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(prog.as_str());
            if head == "secure-launch" {
                let arg_refs: Vec<&str> = rest.iter().map(String::as_str).collect();
                spawn_detached(&prog, &arg_refs, &[]).map_err(|e| {
                    self.notify("Shortcut gagal", Some("Cek ~/.os-logs/today.log"));
                    DomainError::Io(format!("shortcut _exec `{}` failed: {e}", args[1]))
                })?;
                return Ok(String::new());
            }
            if let Some(scope) = known_gui_scope(&prog, rest) {
                let mut full = Vec::with_capacity(args.len() - 1);
                full.push(prog);
                full.extend(rest.iter().cloned());
                Self::spawn_scoped(scope, &full).map_err(|e| {
                    self.notify("Shortcut gagal", Some("Cek ~/.os-logs/today.log"));
                    DomainError::Io(format!("shortcut _exec `{}` failed: {e}", args[1]))
                })?;
                return Ok(String::new());
            }
            let arg_refs: Vec<&str> = rest.iter().map(String::as_str).collect();
            spawn_detached(&prog, &arg_refs, &[]).map_err(|e| {
                self.notify("Shortcut gagal", Some("Cek ~/.os-logs/today.log"));
                DomainError::Io(format!("shortcut _exec `{}` failed: {e}", args[1]))
            })?;
            return Ok(String::new());
        }
        if first == "_super" {
            return Ok(String::new());
        }
        if first == "screenshot-full" {
            let home = self
                .fs
                .home_dir()
                .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
            let pics = home.join("media/pictures");
            let _ = fs::create_dir_all(&pics);
            if super::wayland::is_wayland_active() {
                let ts = Self::now_epoch_ms();
                let out_path = pics.join(format!("screenshot-{ts}.png"));
                let png = super::wayland::capture_wayland_screenshot_png(None)?;
                fs::write(&out_path, &png)
                    .map_err(|e| DomainError::Io(format!("tulis screenshot: {e}")))?;
                self.notify("Screenshot", Some(&format!("Disimpan ke {}", out_path.display())));
                return Ok(format!("SCREENSHOT={}\n", out_path.display()));
            }
            let pics_s = pics.to_string_lossy().into_owned();
            spawn_detached("flameshot", &["full", "--path", &pics_s], &[])?;
            return Ok(String::new());
        }
        if first == "screenshot-area" {
            let home = self
                .fs
                .home_dir()
                .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
            let pics = home.join("media/pictures");
            let _ = fs::create_dir_all(&pics);
            if super::wayland::is_wayland_active() {
                let slurp = Command::new("slurp")
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    .map_err(|e| DomainError::Io(format!("slurp gagal: {e}")))?;
                let geom = String::from_utf8_lossy(&slurp.stdout).trim().to_string();
                if !slurp.status.success() || geom.is_empty() {
                    return Ok("SCREENSHOT=CANCELLED\n".into());
                }
                let ts = Self::now_epoch_ms();
                let out_path = pics.join(format!("screenshot-{ts}.png"));
                let out_s = out_path.to_string_lossy().into_owned();
                let png = super::wayland::capture_wayland_screenshot_png(Some(&geom))?;
                if Self::which("satty").is_some() {
                    use std::io::Write;
                    let mut satty = Command::new("satty")
                        .args([
                            "--filename",
                            "-",
                            "--output-filename",
                            &out_s,
                            "--copy-command",
                            "wl-copy",
                        ])
                        .stdin(Stdio::piped())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|e| DomainError::Io(format!("satty gagal: {e}")))?;
                    if let Some(mut stdin) = satty.stdin.take() {
                        let _ = stdin.write_all(&png);
                    }
                    return Ok(String::new());
                }
                fs::write(&out_path, &png)
                    .map_err(|e| DomainError::Io(format!("tulis screenshot: {e}")))?;
                self.notify("Screenshot", Some(&format!("Disimpan ke {}", out_path.display())));
                return Ok(format!("SCREENSHOT={}\n", out_path.display()));
            }
            spawn_detached("flameshot", &["gui"], &[])?;
            return Ok(String::new());
        }
        if first == "notif-toggle" {
            let paused = Command::new("dunstctl")
                .arg("is-paused")
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
                .unwrap_or(false);
            if paused {
                let _ = Command::new("dunstctl")
                    .args(["set-paused", "false"])
                    .status();
                self.notify("Notifikasi aktif", Some("Notifikasi kembali ditampilkan"));
                return Ok("NOTIF=ACTIVE\n".into());
            }
            let _ = Command::new("notify-send")
                .args([
                    "-a",
                    "zenbook-shortcut",
                    "-t",
                    "1600",
                    "-h",
                    "string:x-dunst-stack-tag:zenbook-feature",
                    "Notifikasi dijeda",
                    "Tekan Super+Shift+N untuk aktifkan",
                ])
                .status();
            std::thread::sleep(std::time::Duration::from_millis(1400));
            let _ = Command::new("dunstctl")
                .args(["set-paused", "true"])
                .status();
            return Ok("NOTIF=PAUSED\n".into());
        }
        if first == "close-gtav" {
            return self.run_close_gtav();
        }
        if first == "sleep" {
            let out = self.runner.run("systemctl", &["suspend"])?;
            if !out.success() {
                let detail = if out.stderr.trim().is_empty() {
                    out.stdout.trim()
                } else {
                    out.stderr.trim()
                };
                let brief = detail.lines().next().unwrap_or("Sleep diblokir");
                self.notify("Sleep gagal", Some(&format!("{brief} (cek ~/.os-logs/today.log)")));
                return Err(DomainError::CommandFailed {
                    program: "systemctl suspend".into(),
                    code: out.status_code,
                    stderr: detail.to_string(),
                });
            }
            return Ok("SLEEP=OK\n".into());
        }
        if first == "clipboard" {
            match args.get(1).map(String::as_str) {
                Some("watch-start") => {
                    if super::wayland::is_wayland_active()
                        && Self::which("wl-paste").is_some()
                        && Self::which("cliphist").is_some()
                    {
                        let rep = super::wayland::ensure_clipboard_watchers()?;
                        return Ok(format!(
                            "CLIPBOARD_WATCH=OK (display={}, started_text={}, started_image={})\n",
                            rep.wayland_display, rep.started_text, rep.started_image
                        ));
                    }
                    return Ok("CLIPBOARD_WATCH=SKIPPED\n".into());
                }
                Some("watch-stop") => {
                    let stopped = super::wayland::stop_clipboard_watchers_for_current_display();
                    return Ok(format!("CLIPBOARD_WATCH=STOPPED ({stopped})\n"));
                }
                Some(other) => {
                    return Err(DomainError::InvalidArgument(format!(
                        "zenbook-shortcut clipboard: subperintah tidak dikenal `{other}`"
                    )));
                }
                None => {}
            }
            if super::wayland::is_wayland_active()
                && Self::which("cliphist").is_some()
                && Self::which("rofi").is_some()
            {
                if Self::which("wl-paste").is_some() {
                    if let Ok(rep) = super::wayland::ensure_clipboard_watchers() {
                        if rep.started_text || rep.started_image {
                            super::wayland::seed_current_clipboard_into_cliphist();
                        }
                    }
                }
                use std::io::Write;
                let list = Command::new("cliphist")
                    .arg("list")
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    .map_err(|e| DomainError::Io(format!("cliphist list gagal: {e}")))?;
                if list.stdout.is_empty() {
                    self.notify("Clipboard", Some("Riwayat clipboard kosong"));
                    return Ok("CLIPBOARD=EMPTY\n".into());
                }
                let mut rofi_args: Vec<String> = vec![
                    "-dmenu".into(),
                    "-i".into(),
                    "-p".into(),
                    "Cari".into(),
                    "-display-columns".into(),
                    "2".into(),
                ];
                if let Some(home) = self.fs.home_dir() {
                    let theme = [
                        home.join(".config/rofi/clipboard.rasi"),
                        home.join(
                            "projects/arch-blueprint/desired/host/zenbook/desktop/rofi/clipboard.rasi",
                        ),
                    ]
                    .into_iter()
                    .find(|p| p.is_file());
                    if let Some(t) = theme {
                        rofi_args.push("-theme".into());
                        rofi_args.push(t.to_string_lossy().into_owned());
                    }
                }
                let mut rofi = Command::new("rofi")
                    .args(&rofi_args)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| {
                        self.notify("Clipboard gagal", Some("Cek ~/.os-logs/today.log"));
                        DomainError::Io(format!("rofi clipboard gagal: {e}"))
                    })?;
                if let Some(mut stdin) = rofi.stdin.take() {
                    let _ = stdin.write_all(&list.stdout);
                }
                let picked = rofi
                    .wait_with_output()
                    .map_err(|e| DomainError::Io(format!("wait rofi clipboard: {e}")))?;
                if !picked.status.success() || picked.stdout.is_empty() {
                    return Ok("CLIPBOARD=CANCELLED\n".into());
                }
                let mut dec = Command::new("cliphist")
                    .arg("decode")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| DomainError::Io(format!("cliphist decode gagal: {e}")))?;
                if let Some(mut stdin) = dec.stdin.take() {
                    let _ = stdin.write_all(&picked.stdout);
                }
                let decoded = dec
                    .wait_with_output()
                    .map_err(|e| DomainError::Io(format!("wait cliphist decode: {e}")))?;
                if decoded.status.success() {
                    let mut wl = Command::new("wl-copy")
                        .stdin(Stdio::piped())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|e| DomainError::Io(format!("wl-copy gagal: {e}")))?;
                    if let Some(mut stdin) = wl.stdin.take() {
                        let _ = stdin.write_all(&decoded.stdout);
                    }
                    let _ = wl.wait();
                }
                return Ok("CLIPBOARD=SELECTED\n".into());
            }
            spawn_detached("copyq", &["toggle"], &[])?;
            return Ok(String::new());
        }
        if first == "osk" {
            if super::wayland::is_wayland_active() {
                if Self::which("wvkbd-mobintl").is_some() {
                    spawn_detached("wvkbd-mobintl", &[], &[])?;
                    return Ok(String::new());
                }
                if Self::which("onboard").is_some() {
                    spawn_detached("onboard", &[], &[("GDK_BACKEND", "x11")])?;
                    return Ok(String::new());
                }
                self.notify("Keyboard di layar", Some("Provider OSK Wayland belum terpasang"));
                return Ok(String::new());
            }
            spawn_detached("onboard", &[], &[])?;
            return Ok(String::new());
        }
        if let Some(media_action) = MediaPlaybackAction::parse_shortcut(first) {
            return self.run_media_playback(media_action);
        }
        if first == "_pc_event" || first == "pc" {
            let out = self.run_pc_subcommand(&["_toggle".into()])?;
            let is_ai = out.contains("PC_SHORTCUT_MODE=ai");
            let msg = if is_ai { "PC AI" } else { "PC non-AI" };
            self.notify("Mode PC", Some(msg));
            return Ok(out);
        }
        if first == "kamera" {
            let out = super::camera::toggle_camera_shortcut().inspect_err(|_| {
                self.notify("Kamera AI gagal", Some("Cek ~/.os-logs/today.log"));
            })?;
            let summary = out.lines().next().unwrap_or("Kamera AI");
            self.notify("Kamera AI", Some(summary));
            return Ok(out);
        }
        if first == "kamera-layar" {
            let out = super::camera::toggle_screen_shortcut().inspect_err(|_| {
                self.notify("Bagi layar gagal", Some("Cek ~/.os-logs/today.log"));
            })?;
            let summary = out.lines().next().unwrap_or("Bagi layar");
            self.notify("Kamera AI", Some(summary));
            return Ok(out);
        }
        if first == "dikte" {
            return match super::captions::run_captions(&["dikte".into(), "toggle".into()]) {
                Ok(out) => Ok(out),
                Err(err) => {
                    let msg = err.to_string();
                    let brief = msg.lines().next().unwrap_or("Dikte suara gagal");
                    self.notify("Dikte suara", Some(brief));
                    Err(err)
                }
            };
        }
        if matches!(first, "audio" | "tuning") {
            let out = super::media::toggle_tuning_shortcut().inspect_err(|_| {
                self.notify("Audio AI gagal", Some("Cek ~/.os-logs/today.log"));
            })?;
            let summary = out.lines().next().unwrap_or("Audio AI");
            self.notify("Audio AI", Some(summary));
            return Ok(out);
        }
        if first == "mic" {
            let out = super::media::toggle_voice_ai_shortcut().inspect_err(|_| {
                self.notify("Mic AI gagal", Some("Cek ~/.os-logs/today.log"));
            })?;
            let summary = out.lines().next().unwrap_or("Mic AI");
            self.notify("Mic AI", Some(summary));
            return Ok(out);
        }
        if first == "hp" {
            match super::hp::hp_wireless_toggle() {
                Ok(out) => {
                    if !out.starts_with("HP_AUTH=IN_PROGRESS") {
                        let summary = out.lines().next().unwrap_or("HP");
                        self.notify("HP (KDE + Wi-Fi)", Some(summary));
                    }
                    return Ok(out);
                }
                Err(err) => {
                    let msg = err.to_string();
                    if msg.contains("HP_AUTH=DENIED") {
                        self.notify("HP (KDE + Wi-Fi)", Some("Autentikasi dibatalkan"));
                    } else {
                        let brief = msg.lines().next().unwrap_or("HP gagal");
                        self.notify("HP (KDE + Wi-Fi)", Some(brief));
                    }
                    return Err(err);
                }
            }
        }
        let label = shortcut_label(first).ok_or_else(|| {
            DomainError::InvalidArgument(format!("zenbook-shortcut: unknown feature `{first}`"))
        })?;
        let exe = stable_blueprint_exe().to_string_lossy().into_owned();
        let run_checked = |cmd_args: &[&str]| -> DomainResult<String> {
            let out = self.runner.run(&exe, cmd_args)?;
            if !out.success() {
                let detail = if out.stderr.trim().is_empty() {
                    out.stdout.trim()
                } else {
                    out.stderr.trim()
                };
                let brief = detail.lines().next().unwrap_or("gagal");
                self.notify(label, Some(brief));
                return Err(DomainError::CommandFailed {
                    program: format!("blueprint {}", cmd_args.join(" ")),
                    code: out.status_code,
                    stderr: detail.to_string(),
                });
            }
            Ok(out.stdout)
        };

        let (stdout, summary): (String, String) = match first {
            "hdr" => {
                if super::wayland::is_wayland_active() {
                    let cur = super::wayland::labwc_hdr("status").inspect_err(|err| {
                        let msg = err.to_string();
                        self.notify(label, Some(msg.lines().next().unwrap_or("gagal")));
                    })?;
                    let cur_mode = cur
                        .get("hdr_mode")
                        .and_then(super::json::JsonVal::as_str)
                        .unwrap_or(
                            if cur
                                .get("hdr")
                                .and_then(super::json::JsonVal::as_bool)
                                .unwrap_or(false)
                            {
                                "on"
                            } else {
                                "off"
                            },
                        );
                    let next_mode = super::wayland::next_hdr_cycle_mode(cur_mode);
                    super::wayland::labwc_hdr_set_mode_and_confirm(next_mode).inspect_err(|err| {
                        let msg = err.to_string();
                        self.notify(label, Some(msg.lines().next().unwrap_or("gagal")));
                    })?;
                    let summary = match next_mode {
                        "on" => "ON (HDR10 400-nit + aman OLED)",
                        "auto" => "AUTO (peka film & game)",
                        _ => "OFF (SDR hemat OLED)",
                    };
                    (
                        format!("HDR_MODE={}\n", next_mode.to_ascii_uppercase()),
                        summary.to_string(),
                    )
                } else {
                    return Err(DomainError::Unsupported(
                        "HDR10 OLED hanya didukung di sesi Wayland (Labwc Vulkan).".into(),
                    ));
                }
            }
            "baca" => {
                if super::wayland::is_wayland_active() {
                    let cur = super::wayland::labwc_ctm("status").inspect_err(|err| {
                        let msg = err.to_string();
                        self.notify(label, Some(msg.lines().next().unwrap_or("gagal")));
                    })?;
                    let target_on = !super::wayland::labwc_ctm_is_gray(&cur);
                    let target = if target_on { "gray" } else { "identity" };
                    super::wayland::labwc_ctm_apply_and_confirm(target).inspect_err(|err| {
                        let msg = err.to_string();
                        self.notify(label, Some(msg.lines().next().unwrap_or("gagal")));
                    })?;
                    let state = if target_on { "ON" } else { "OFF" };
                    (format!("BACA={state}\n"), state.to_string())
                } else {
                    let cur = self.runner.run(&exe, &["baca", "status"])?;
                    let target_on = !cur.stdout.contains("BACA=ON");
                    let out = run_checked(&["baca", if target_on { "on" } else { "off" }])?;
                    (out, if target_on { "ON" } else { "OFF" }.to_string())
                }
            }
            "malam" => {
                let cur = self.runner.run(&exe, &["malam"])?;
                let currently_on =
                    cur.stdout.contains("MALAM=ON") || cur.stdout.contains("MALAM=AUTO");
                let out = run_checked(&["malam", if currently_on { "off" } else { "on" }])?;
                (out, if currently_on { "OFF" } else { "ON" }.to_string())
            }
            "fokus" => {
                if super::wayland::is_wayland_active() {
                    let cur = super::wayland::labwc_fokus("status")?;
                    let target_on = !cur
                        .get("fokus")
                        .and_then(super::json::JsonVal::as_bool)
                        .unwrap_or(false);
                    let _ = super::wayland::labwc_fokus(if target_on {
                        "on 0.85"
                    } else {
                        "off"
                    })?;
                    let state = if target_on { "ON" } else { "OFF" };
                    (format!("FOKUS={state}\n"), state.to_string())
                } else {
                    let cur = self.runner.run(&exe, &["fokus", "status"])?;
                    let target_on = !cur.stdout.contains("FOKUS=ON");
                    let out = run_checked(&["fokus", if target_on { "on" } else { "off" }])?;
                    (out, if target_on { "ON" } else { "OFF" }.to_string())
                }
            }
            "kbd" => {
                let cur = self.runner.run(&exe, &["kbd", "status"])?;
                let currently_auto = cur.stdout.contains("KBD=AUTO");
                let out = run_checked(&["kbd", if currently_auto { "off" } else { "on" }])?;
                let msg = if currently_auto {
                    "Auto OFF (manual)"
                } else {
                    "Auto ON"
                };
                (out, msg.to_string())
            }
            "bluetooth" => {
                let cur = self.runner.run(&exe, &["bt", "status"])?;
                let currently_on = cur.stdout.contains("Powered: yes");
                let out = run_checked(&["bt", if currently_on { "off" } else { "on" }])?;
                (out, if currently_on { "OFF" } else { "ON" }.to_string())
            }
            "sync" => {
                let cur = self
                    .runner
                    .run("systemctl", &["--user", "is-active", "drive-sync.timer"])?;
                let currently_on = cur.stdout.trim() == "active";
                let out = run_checked(&["ds", if currently_on { "off" } else { "on" }])?;
                (out, if currently_on { "OFF" } else { "ON" }.to_string())
            }
            "hotspot" => {
                let cur = self.runner.run(&exe, &["hotspot", "status"])?;
                let currently_on = cur.stdout.contains("HOTSPOT=ON");
                let out = run_checked(&["hotspot", if currently_on { "off" } else { "on" }])?;
                (out, if currently_on { "OFF" } else { "ON" }.to_string())
            }
            "server" => {
                let units = [
                    "mariadb.service",
                    "php-fpm.service",
                    "nginx.service",
                    "postgresql.service",
                ];
                let mut check_args = vec!["is-active"];
                check_args.extend_from_slice(&units);
                let cur = self.runner.run("systemctl", &check_args)?;
                let currently_on = cur.stdout.lines().any(|l| l.trim() == "active");
                let op = if currently_on { "stop" } else { "start" };
                let mut sudo_args = vec!["-n", "systemctl", op];
                if currently_on {
                    sudo_args.extend_from_slice(&[
                        "nginx.service",
                        "php-fpm.service",
                        "mariadb.service",
                        "postgresql.service",
                    ]);
                } else {
                    sudo_args.extend_from_slice(&units);
                }
                let res = self.runner.run("sudo", &sudo_args)?;
                if !res.success() {
                    let detail = res.stderr.trim();
                    let brief = detail.lines().next().unwrap_or("gagal");
                    self.notify(label, Some(brief));
                    return Err(DomainError::CommandFailed {
                        program: format!("sudo systemctl {op} dev-stack"),
                        code: res.status_code,
                        stderr: detail.to_string(),
                    });
                }
                let msg = if currently_on {
                    "OFF (Docker & Vaultwarden tetap aktif)"
                } else {
                    "ON (MariaDB/PHP/Nginx + PostgreSQL)"
                };
                (format!("DEV_STACK={}\n", if currently_on { "OFF" } else { "ON" }), msg.to_string())
            }
            "vpn" => {
                let out = run_checked(&["vpn", "toggle"])?;
                let msg = out.lines().next().unwrap_or("VPN").to_string();
                (out, msg)
            }
            "rotate" => {
                let out = run_checked(&["layar", "rotate"])?;
                let msg = out
                    .lines()
                    .next()
                    .and_then(|l| l.split_once('('))
                    .map(|(_, rest)| rest.trim_end_matches(')').to_string())
                    .unwrap_or_else(|| out.lines().next().unwrap_or("Putar layar").to_string());
                (out, msg)
            }
            "standby" => {
                let out = run_checked(&["bat", "standby", "toggle"])?;
                let msg = if out.contains("ALWAYS_STANDBY=ON") {
                    "ON — cegah tidur & lid-sleep (OLED tetap mati otomatis)".to_string()
                } else {
                    "OFF — tidur otomatis normal".to_string()
                };
                (out, msg)
            }
            "wallpaper" => {
                let out = run_checked(&["wp", "cycle"])?;
                let msg = if out.contains("WALLPAPER=NAKAL") {
                    "Nakal".to_string()
                } else if out.contains("WALLPAPER=ON") {
                    "Default".to_string()
                } else if out.contains("WALLPAPER=OFF") {
                    "Hitam".to_string()
                } else {
                    out.lines().next().unwrap_or(label).to_string()
                };
                (out, msg)
            }
            "live-wallpaper" => {
                let res = self.runner.run(&exe, &["wp", "live"])?;
                if !res.success() {
                    let detail = if res.stderr.trim().is_empty() {
                        res.stdout.trim()
                    } else {
                        res.stderr.trim()
                    };
                    let first_line = detail.lines().next().unwrap_or("gagal");
                    let brief = first_line
                        .strip_prefix("blueprint: not found: ")
                        .or_else(|| first_line.strip_prefix("blueprint: "))
                        .unwrap_or(first_line);
                    self.notify(label, Some(brief));
                    return Err(DomainError::CommandFailed {
                        program: "blueprint wp live".into(),
                        code: res.status_code,
                        stderr: detail.to_string(),
                    });
                }
                let out = res.stdout;
                let msg = if out.contains("WALLPAPER=OFF") {
                    "OFF (Hitam)".to_string()
                } else if let Some(rest) = out
                    .lines()
                    .next()
                    .and_then(|l| l.strip_prefix("WALLPAPER=LIVE ("))
                    .map(|s| s.trim_end_matches(')'))
                {
                    rest.to_string()
                } else {
                    out.lines().next().unwrap_or(label).to_string()
                };
                (out, msg)
            }
            _ => {
                let out = run_checked(&["ai", first])?;
                let msg = out.lines().next().unwrap_or(label).to_string();
                (out, msg)
            }
        };
        self.notify(label, Some(&summary));
        Ok(stdout)
    }

    fn run_ai_feature(&self, args: &[String]) -> DomainResult<String> {
        let sub = args.first().map(String::as_str).unwrap_or("status");
        match sub {
            "-h" | "--help" | "help" => Ok(concat!(
                "ai [status | auto | profile | launcher | mic|speaker|audio [on|off|auto|status] | kamera [on [1|2]|1|2|off|layar] | bingkai|mata [on|off] | dikte]\n",
                "Kontrol terpadu AI Zenbook (100% Rust):\n\n",
                "AKUN & APLIKASI AI:\n",
                "  <app> -user                                      Pilih akun & workspace (codex, claude, agy, qwen, gpt, chatgpt, claude-desktop, antigravity, traycer)\n",
                "  <app>                                            Jalankan langsung dengan akun & workspace terakhir aktif\n",
                "  ai profile [help|status|list|add|use|rename|rm]  Kelola profil & switcher akun AI (detail: ai profile help)\n",
                "  ai launcher [--check | help]                     Menu pilih aplikasi AI desktop (sama dengan tombol Copilot / ai-launcher)\n\n",
                "AUDIO, KAMERA & DIKTE AI:\n",
                "  ai mic [on|off|auto|preset <natural|strong|raw>] ANC mic sendiri (otomatis saat call)\n",
                "  ai speaker [on|off|auto]                         ANC suara lawan bicara (manual)\n",
                "  ai audio [on|off|auto]                           Gabungan ANC mic + suara lawan\n",
                "  ai auto                                          Reset semua override audio ke otomatis\n",
                "  ai kamera [on [1|2]|1|2|off|layar]               Blur latar & bagi layar Camera AI (1=halus, 2=brutal, layar=share screen)\n",
                "  ai bingkai [on|off] / ai mata [on|off]           Auto-framing & Eye contact CPU\n",
                "  ai dikte [toggle|off|on|verify]                  Dikte suara AI (Copilot+D, Whisper Large v3 Turbo)\n",
                "Monitor real-time: media watch | media status.\n",
            )
            .into()),
            "profile" | "user" => super::ai_profiles::run_ai_profile_command(&args[1..]),
            "launcher" => match blueprint_domain::ai::parse_ai_launcher_args(&args[1..])? {
                blueprint_domain::ai::AiLauncherAction::Help => {
                    Ok(blueprint_domain::ai::AI_LAUNCHER_HELP.to_string())
                }
                blueprint_domain::ai::AiLauncherAction::Check => {
                    let mut out = String::new();
                    for app in AiApp::ALL {
                        let state = if self.resolve_ai_app(app).is_some() {
                            "READY"
                        } else {
                            "MISSING"
                        };
                        out.push_str(&format!("{}={state}\n", app.name()));
                    }
                    Ok(out)
                }
                blueprint_domain::ai::AiLauncherAction::Interactive => {
                    self.launch_ai_menu()?;
                    Ok(String::new())
                }
            },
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
            "dikte" => super::captions::run_captions(args),
            "kamera" => super::camera::run_camera(&args[1..]),
            "mata" | "bingkai" => super::camera::run_camera(args),
            other => Err(DomainError::InvalidArgument(format!(
                "ai: fitur tidak dikenal `{other}` (gunakan status|auto|profile|launcher|mic|speaker|audio|dikte|kamera|mata|bingkai)"
            ))),
        }
    }

    fn run_ocr(&self, args: &[String]) -> DomainResult<String> {
        const OCR_USAGE: &str =
            "ocr layar  : pilih area layar, salin tulisan ke clipboard\n\
             ocr <file> : salin tulisan dari gambar; contoh ocr ~/Pictures/nota.png\n\
             Tanpa argumen: kesiapan dan petunjuk. Lokal, CPU, Indonesia/Inggris (PP-OCRv5 + Tesseract).\n";
        if matches!(
            args.first().map(String::as_str),
            Some("-h" | "--help" | "help")
        ) {
            return Ok(OCR_USAGE.into());
        }
        if args.len() > 1 {
            return Err(DomainError::InvalidArgument(OCR_USAGE.into()));
        }

        let home = self
            .fs
            .home_dir()
            .ok_or_else(|| DomainError::NotFound("HOME tidak diset".into()))?;
        let ocr_dir = home.join("bin/.ocr");
        let det_model = ocr_dir.join("text_detection_en_ppocrv3_2023may.onnx");
        let rec_model = ocr_dir.join("latin_PP-OCRv5_rec_mobile.onnx");
        let chars_json = ocr_dir.join("latin-characters.json");
        let has_onnx = det_model.is_file() && rec_model.is_file() && chars_json.is_file();

        if args.is_empty() {
            let langs = self.runner.run("tesseract", &["--list-langs"])?;
            if !langs.stdout.contains("eng") || !langs.stdout.contains("ind") {
                return Err(DomainError::Unsupported(
                    "data OCR Inggris/Indonesia belum tersedia di tesseract.".into(),
                ));
            }
            let required_bins: &[&str] = if super::wayland::is_wayland_active() {
                &["wl-copy", "grim", "slurp"]
            } else {
                &["xclip", "xfce4-screenshooter"]
            };
            for bin in required_bins {
                if Self::which(bin).is_none() {
                    return Err(DomainError::NotFound(format!(
                        "provider OCR belum tersedia: {bin}"
                    )));
                }
            }
            let engine = if has_onnx {
                "PP-OCRv5+Tesseract"
            } else {
                "Tesseract"
            };
            return Ok(format!(
                "OCR=READY (MANUAL; CPU; eng+ind; {engine})\n{OCR_USAGE}"
            ));
        }

        let arg = args[0].as_str();
        let is_wayland = super::wayland::is_wayland_active();
        let (img_path, cleanup_temp): (PathBuf, bool) = if arg == "layar" {
            if !is_wayland {
                let display = env::var("DISPLAY").unwrap_or_default();
                if !display.starts_with(':') {
                    return Err(DomainError::Unsupported(
                        "ocr layar memerlukan sesi Wayland atau X11 lokal.".into(),
                    ));
                }
            }
            let rt = env::var_os("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join("arch-blueprint");
            fs::create_dir_all(&rt).map_err(|e| DomainError::Io(e.to_string()))?;
            let _ = fs::set_permissions(&rt, fs::Permissions::from_mode(0o700));
            let tmp_img = rt.join(format!("ocr-region-{}.png", std::process::id()));
            let _ = fs::remove_file(&tmp_img);
            let tmp_s = tmp_img.to_string_lossy().into_owned();
            let shot_ok = if is_wayland {
                let slurp = Command::new("slurp")
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    .map_err(|e| DomainError::Io(format!("slurp gagal: {e}")))?;
                let geom = String::from_utf8_lossy(&slurp.stdout).trim().to_string();
                if !slurp.status.success() || geom.is_empty() {
                    false
                } else {
                    Command::new("grim")
                        .args(["-g", &geom, &tmp_s])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map_err(|e| DomainError::Io(format!("grim gagal: {e}")))?
                        .success()
                }
            } else {
                Command::new("xfce4-screenshooter")
                    .args(["--region", "--save", &tmp_s])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map_err(|e| DomainError::Io(format!("xfce4-screenshooter gagal: {e}")))?
                    .success()
            };
            if !shot_ok
                || !tmp_img.is_file()
                || fs::metadata(&tmp_img).map(|m| m.len()).unwrap_or(0) == 0
            {
                let _ = fs::remove_file(&tmp_img);
                return Ok("OCR=CANCELLED\n".into());
            }
            let _ = fs::set_permissions(&tmp_img, fs::Permissions::from_mode(0o600));
            (tmp_img, true)
        } else {
            let p = if let Some(rest) = arg.strip_prefix("~/") {
                home.join(rest)
            } else {
                PathBuf::from(arg)
            };
            let meta = fs::metadata(&p)
                .map_err(|_| DomainError::NotFound("gambar tidak dapat dibaca.".into()))?;
            if !meta.is_file() || meta.len() == 0 || meta.len() > 40 * 1024 * 1024 {
                return Err(DomainError::InvalidArgument(
                    "gambar kosong atau lebih dari 40 MiB.".into(),
                ));
            }
            (p, false)
        };

        let recognize_res = (|| -> DomainResult<String> {
            let mut text = if has_onnx {
                super::camera::native_ocr_recognize(&img_path, &det_model, &rec_model, &chars_json)
                    .unwrap_or_else(|err| {
                        eprintln!("OCR native: {err}. Mencoba Tesseract.");
                        String::new()
                    })
            } else {
                String::new()
            };
            text = text.replace('\x0c', "").trim().to_string();
            if text.is_empty() {
                let path_s = img_path.to_string_lossy().into_owned();
                let out = self.runner.run(
                    "tesseract",
                    &[&path_s, "stdout", "-l", "eng+ind", "--psm", "3"],
                )?;
                if !out.success() {
                    return Err(DomainError::CommandFailed {
                        program: "tesseract".into(),
                        code: out.status_code,
                        stderr: out.stderr,
                    });
                }
                text = out.stdout.replace('\x0c', "").trim().to_string();
            }
            if text.is_empty() {
                return Err(DomainError::Unsupported(
                    "tidak ada tulisan terbaca; clipboard tidak diubah.".into(),
                ));
            }
            Ok(text)
        })();

        if cleanup_temp {
            let _ = fs::remove_file(&img_path);
        }
        let text = recognize_res?;

        if is_wayland {
            super::wayland::wl_copy_text(&text)?;
            Ok(format!(
                "OCR=COPIED ({} karakter; Ctrl+V untuk menempel)\n",
                text.chars().count()
            ))
        } else if env::var("DISPLAY")
            .map(|d| d.starts_with(':'))
            .unwrap_or(false)
        {
            use std::io::Write;
            let mut child = Command::new("xclip")
                .args(["-selection", "clipboard", "-in", "-target", "UTF8_STRING"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| DomainError::Io(format!("xclip gagal: {e}")))?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(text.as_bytes())
                    .map_err(|e| DomainError::Io(format!("tulis clipboard OCR gagal: {e}")))?;
            }
            let st = child
                .wait()
                .map_err(|e| DomainError::Io(format!("wait xclip gagal: {e}")))?;
            if !st.success() {
                return Err(DomainError::Unsupported(
                    "clipboard tidak menerima hasil OCR.".into(),
                ));
            }
            Ok(format!(
                "OCR=COPIED ({} karakter; Ctrl+V untuk menempel)\n",
                text.chars().count()
            ))
        } else {
            Ok(format!("{text}\n"))
        }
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

    fn run_ai_tool(&self, command: &str, args: &[String]) -> DomainResult<i32> {
        super::ai_profiles::run_ai_tool_command(command, args)
    }

    fn run_ai_profile(&self, args: &[String]) -> DomainResult<String> {
        super::ai_profiles::run_ai_profile_command(args)
    }
}

impl<R: CommandRunner, F: FileSystem> NativeAiSystem<R, F> {
    fn run_close_gtav(&self) -> DomainResult<String> {
        use std::collections::BTreeSet;
        use std::os::unix::fs::MetadataExt;

        let self_pid = std::process::id() as i32;
        let uid = super::posix::current_uid();
        let mut pids = BTreeSet::new();

        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let Some(pid) = entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.parse::<i32>().ok())
                else {
                    continue;
                };
                if pid <= 1 || pid == self_pid {
                    continue;
                }
                let proc_dir = entry.path();
                let owned = fs::metadata(&proc_dir)
                    .map(|m| m.uid() == uid)
                    .unwrap_or(false);
                if !owned {
                    continue;
                }
                let cmdline = fs::read(proc_dir.join("cmdline")).unwrap_or_default();
                let comm = fs::read_to_string(proc_dir.join("comm")).unwrap_or_default();
                if is_gtav_process_match(&cmdline, &comm) {
                    pids.insert(pid);
                }
            }
        }

        if let Some(home) = self.fs.home_dir() {
            let prefix = home.join("projects/game/prefixes/gtav");
            if prefix.is_dir() && Self::which("wineserver").is_some() {
                let _ = Command::new("wineserver")
                    .arg("-k9")
                    .env("WINEPREFIX", &prefix)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }

        for &pid in &pids {
            let _ = super::posix::send_sigkill(pid);
        }

        Ok(format!("GTAV_KILLED={}\n", pids.len()))
    }
}

fn exe_basename_lower(arg: &str) -> String {
    arg.rsplit(['/', '\\'])
        .next()
        .unwrap_or(arg)
        .trim()
        .to_ascii_lowercase()
}

fn is_gtav_exe_name(name_lower: &str) -> bool {
    matches!(
        name_lower,
        "gta5.exe" | "playgtav.exe" | "gta5_be.exe" | "gtavlauncher.exe"
    )
}

fn is_gtav_process_match(cmdline_bytes: &[u8], comm: &str) -> bool {
    let comm_lower = comm.trim().to_ascii_lowercase();
    if is_gtav_exe_name(&comm_lower) {
        return true;
    }
    let mut parts = cmdline_bytes
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s));
    let Some(argv0) = parts.next() else {
        return false;
    };
    let head = exe_basename_lower(&argv0);
    if is_gtav_exe_name(&head) {
        return true;
    }
    if head == "wine"
        || head == "wine64"
        || head == "wine-preloader"
        || head == "wine64-preloader"
    {
        if let Some(argv1) = parts.next() {
            return is_gtav_exe_name(&exe_basename_lower(&argv1));
        }
    }
    false
}

#[cfg(test)]
mod gtav_close_tests {
    use super::is_gtav_process_match;

    #[test]
    fn matches_gtav_wine_and_windows_cmdlines_without_false_positives() {
        assert!(is_gtav_process_match(
            b"Z:\\home\\asyraf\\projects\\game\\Grand Theft Auto V Legacy\\GTA5.exe\0-nobattleye\0",
            "GTA5.exe\n"
        ));
        assert!(is_gtav_process_match(
            b"/usr/bin/wine\0./PlayGTAV.exe\0-nobattleye\0",
            "wine\n"
        ));
        assert!(is_gtav_process_match(
            b"C:\\Program Files\\GTA5\\GTA5_BE.exe\0",
            "wine64-preloade\n"
        ));
        assert!(!is_gtav_process_match(
            b"rg\0GTA5.exe\0crates/\0",
            "rg\n"
        ));
        assert!(!is_gtav_process_match(
            b"/usr/local/bin/blueprint\0zenbook-shortcut\0close-gtav\0",
            "blueprint\n"
        ));
    }
}
