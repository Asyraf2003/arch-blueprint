use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PcMode {
    Ai,
    Default,
}

impl PcMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "ai" => Some(Self::Ai),
            "off" | "default" => Some(Self::Default),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ai => "ai",
            Self::Default => "default",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiApp {
    Claude,
    Antigravity,
    Gpt,
    Traycer,
    AiLocal,
}

impl AiApp {
    pub const ALL: [AiApp; 5] = [
        AiApp::Claude,
        AiApp::Antigravity,
        AiApp::Gpt,
        AiApp::Traycer,
        AiApp::AiLocal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Antigravity => "Antigravity",
            Self::Gpt => "GPT",
            Self::Traycer => "Traycer",
            Self::AiLocal => "AI Local",
        }
    }

    pub fn scope(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Antigravity => "antigravity",
            Self::Gpt => "chatgpt",
            Self::Traycer => "traycer",
            Self::AiLocal => "ai-local",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LifecycleTarget {
    Direct(Vec<String>),
    Scoped { scope: String, command: Vec<String> },
}

/// Sanitizes an application scope name for systemd transient scope/slice unit naming.
pub fn sanitize_lifecycle_scope(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "app".to_string()
    } else {
        out
    }
}

/// Pure-Rust POSIX shell word splitter for `rofi` `{cmd}` strings passed to `app-lifecycle _drun`.
pub fn split_shell_words(input: &str) -> DomainResult<Vec<String>> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            continue;
        }
        if in_double {
            match ch {
                '"' => in_double = false,
                '\\' => {
                    if let Some(&next) = chars.peek() {
                        if matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                            let _ = chars.next();
                            if next != '\n' {
                                current.push(next);
                            }
                        } else {
                            current.push('\\');
                        }
                    } else {
                        return Err(DomainError::InvalidArgument(
                            "app-lifecycle: trailing backslash in quoted command".into(),
                        ));
                    }
                }
                _ => current.push(ch),
            }
            continue;
        }
        match ch {
            '\'' => {
                in_single = true;
                in_token = true;
            }
            '"' => {
                in_double = true;
                in_token = true;
            }
            '\\' => {
                in_token = true;
                if let Some(next) = chars.next() {
                    if next != '\n' {
                        current.push(next);
                    }
                } else {
                    return Err(DomainError::InvalidArgument(
                        "app-lifecycle: trailing backslash in command".into(),
                    ));
                }
            }
            c if c.is_ascii_whitespace() => {
                if in_token {
                    words.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            c => {
                current.push(c);
                in_token = true;
            }
        }
    }

    if in_single || in_double {
        return Err(DomainError::InvalidArgument(
            "app-lifecycle: unclosed quote in command".into(),
        ));
    }
    if in_token {
        words.push(current);
    }
    Ok(words)
}

fn path_basename(raw: &str) -> &str {
    raw.rsplit('/').next().unwrap_or(raw)
}

fn path_stem(raw: &str) -> &str {
    let base = path_basename(raw);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => base,
    }
}

/// Maps known desktop GUI executables to their canonical per-app systemd scope name.
pub fn known_gui_scope(program: &str, args: &[String]) -> Option<&'static str> {
    let head = path_basename(program);
    match head {
        "brave" => {
            let _ = args;
            Some("brave")
        }
        "chromium" => Some("chromium"),
        "firefox" => Some("firefox"),
        "spotify-launcher" | "spotify" => Some("spotify"),
        "Telegram" | "telegram-desktop" => Some("telegram"),
        "chatgpt" | "ChatGPT" | "codex-launcher" => Some("chatgpt"),
        "claude-desktop" => Some("claude"),
        "Antigravity" | "antigravity" => Some("antigravity"),
        "Traycer.AppImage" | "traycer" => Some("traycer"),
        "05-launch-app.sh" | "ai-local" => Some("ai-local"),
        "AppFlowy.AppImage" | "appflowy" => Some("appflowy"),
        "alacritty" | "Alacritty" => Some("alacritty"),
        "maia" => Some("maia"),
        "zapfast" => Some("zapfast"),
        "obs" => Some("obs"),
        "gimp" => Some("gimp"),
        "pavucontrol" => Some("pavucontrol"),
        "remmina" => Some("remmina"),
        "xfce4-settings-manager" => Some("xfce4-settings"),
        "xfce4-accessibility-settings" => Some("xfce4-a11y"),
        "onboard" => Some("onboard"),
        "kmag" => Some("kmag"),
        _ => None,
    }
}

/// Resolves a `rofi -show drun` command passed to `app-lifecycle _drun <cmd...>` into either
/// a direct detached launch (e.g. `secure-launch`) or a canonical per-app systemd scope.
pub fn resolve_drun_command(argv: &[String]) -> DomainResult<LifecycleTarget> {
    let mut args = if argv.len() == 1
        && argv[0]
            .chars()
            .any(|c| c.is_ascii_whitespace() || c == '\'' || c == '"')
    {
        split_shell_words(&argv[0])?
    } else {
        argv.to_vec()
    };

    loop {
        if args.is_empty() {
            return Err(DomainError::InvalidArgument(
                "Usage: app-lifecycle _drun <command> [args...]".into(),
            ));
        }

        // Locate the actual executable past leading `env` and `KEY=VALUE` assignments.
        let mut idx = 0usize;
        while idx < args.len() {
            let head = path_basename(&args[idx]);
            if head == "env" || (args[idx].contains('=') && !args[idx].starts_with('/')) {
                idx += 1;
            } else {
                break;
            }
        }
        if idx >= args.len() {
            return Err(DomainError::InvalidArgument(
                "Usage: app-lifecycle _drun <command> [args...]".into(),
            ));
        }

        if idx > 0 && path_basename(&args[0]) != "env" {
            args.insert(0, "env".to_string());
            idx += 1;
        }

        let cmd_head = path_basename(&args[idx]);
        let tail = &args[idx + 1..];

        // Unwrap nested `app-lifecycle <scope> <cmd...>` or `app-lifecycle _drun <cmd...>`
        // (e.g. desktop entries whose Exec already references ~/bin/app-lifecycle).
        if cmd_head == "app-lifecycle" && tail.len() >= 2 {
            if tail[0] == "_drun" {
                let mut next = args[..idx].to_vec();
                next.extend_from_slice(&tail[1..]);
                args = next;
                continue;
            }
            let scope = sanitize_lifecycle_scope(&tail[0]);
            let mut command = args[..idx].to_vec();
            command.extend_from_slice(&tail[1..]);
            return Ok(LifecycleTarget::Scoped { scope, command });
        }

        // Unwrap `zenbook-shortcut _exec <cmd...>`.
        if cmd_head == "zenbook-shortcut" && tail.len() >= 2 && tail[0] == "_exec" {
            let mut next = args[..idx].to_vec();
            next.extend_from_slice(&tail[1..]);
            args = next;
            continue;
        }

        if cmd_head == "secure-launch" && !tail.is_empty() {
            return Ok(LifecycleTarget::Direct(args));
        }

        if tail.iter().any(|a| a == "-quit" || a == "--quit") {
            return Ok(LifecycleTarget::Direct(args));
        }

        let scope = known_gui_scope(&args[idx], tail)
            .map(str::to_string)
            .unwrap_or_else(|| sanitize_lifecycle_scope(path_stem(cmd_head)));
        return Ok(LifecycleTarget::Scoped {
            scope,
            command: args,
        });
    }
}

pub fn shortcut_label(feature: &str) -> Option<&'static str> {
    match feature {
        "kamera" => Some("Kamera AI"),
        "kamera-layar" => Some("Bagi layar (Camera AI)"),
        "dikte" => Some("Dikte suara AI"),
        "audio" | "tuning" => Some("Audio AI (spatial & tuning)"),
        "mic" => Some("Mic AI"),
        "wallpaper" => Some("Wallpaper"),
        "live-wallpaper" => Some("Live Wallpaper"),
        "bluetooth" => Some("Bluetooth"),
        "baca" => Some("Baca"),
        "hdr" => Some("HDR"),
        "hp" => Some("HP (KDE + Wi-Fi)"),
        "hotspot" => Some("Hotspot"),
        "server" => Some("Dev stack"),
        "malam" => Some("Night Light"),
        "kbd" => Some("Keyboard AUTO"),
        "rotate" => Some("Putar layar"),
        "standby" => Some("Always Standby"),
        "fokus" => Some("Fokus"),
        "sync" => Some("Drive Sync"),
        "vpn" => Some("VPN"),
        "pc" => Some("Mode PC"),
        "media-prev" => Some("Media: awal lagu / sebelumnya"),
        "media-play-pause" => Some("Media: putar / jeda"),
        "media-next" => Some("Media: lagu berikutnya"),
        _ => None,
    }
}

pub const MEDIA_RESTART_THRESHOLD_SECS: f64 = 3.0;
pub const MEDIA_DOUBLE_TAP_WINDOW_MS: u64 = 3_000;
pub const MEDIA_PAUSE_FADE_STEP_MS: u64 = 25;
pub const MEDIA_PLAY_FADE_STEP_MS: u64 = 18;
pub const MEDIA_PAUSE_CONFIRM_POLL_MS: u64 = 25;
pub const MEDIA_PAUSE_CONFIRM_MAX_POLLS: usize = 24;
pub const MEDIA_PAUSE_RESTORE_SETTLE_MS: u64 = 220;

/// Computes smooth Pause fade-out volume steps from 90% down to 0% of `base_volume`
/// (100 -> 90 -> 80 -> ... -> 0).
pub fn media_pause_fade_steps(base_volume: f64) -> Vec<f64> {
    let base = base_volume.clamp(0.0, 1.5);
    if base <= 0.02 {
        return Vec::new();
    }
    [0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.1, 0.0]
        .iter()
        .map(|&frac| (base * frac * 1000.0).round() / 1000.0)
        .collect()
}

/// Computes crisp Play/Resume fade-in volume steps: starting at 50% of `base_volume`,
/// then ramping 60% -> 70% -> 80% -> 90% -> 100%.
pub fn media_play_fade_steps(base_volume: f64) -> (f64, Vec<f64>) {
    let base = base_volume.clamp(0.0, 1.5);
    let start = (base * 0.5 * 1000.0).round() / 1000.0;
    let ramp = [0.6, 0.7, 0.8, 0.9, 1.0]
        .iter()
        .map(|&frac| (base * frac * 1000.0).round() / 1000.0)
        .collect();
    (start, ramp)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPlaybackAction {
    PreviousOrRestart,
    PlayPause,
    Next,
}

impl MediaPlaybackAction {
    pub fn parse_shortcut(name: &str) -> Option<Self> {
        match name {
            "media-prev" => Some(Self::PreviousOrRestart),
            "media-play-pause" => Some(Self::PlayPause),
            "media-next" => Some(Self::Next),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerState {
    Playing,
    Paused,
    Stopped,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaPlayerEntry {
    pub instance: String,
    pub state: PlayerState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviousDecision {
    RestartTrack,
    PreviousTrack,
}

/// Parses `playerctl -a --format '{{playerInstance}}\t{{status}}' status` output.
pub fn parse_playerctl_status_lines(raw: &str) -> Vec<MediaPlayerEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((instance_raw, state_raw)) = trimmed.split_once('\t') else {
            continue;
        };
        let instance = instance_raw.trim();
        if instance.is_empty() {
            continue;
        }
        let state = match state_raw.trim() {
            "Playing" => PlayerState::Playing,
            "Paused" => PlayerState::Paused,
            "Stopped" => PlayerState::Stopped,
            _ => PlayerState::Other,
        };
        out.push(MediaPlayerEntry {
            instance: instance.to_string(),
            state,
        });
    }
    out
}

fn is_dedicated_media_player(instance: &str) -> bool {
    let base = instance
        .split('.')
        .next()
        .unwrap_or(instance)
        .to_ascii_lowercase();
    matches!(
        base.as_str(),
        "spotify"
            | "mpv"
            | "vlc"
            | "rhythmbox"
            | "audacious"
            | "clementine"
            | "cmus"
            | "mpd"
            | "strawberry"
            | "elisa"
            | "amberol"
            | "lollypop"
    )
}

/// Ranks all available MPRIS players in descending priority so execution can fall back
/// seamlessly when a stale/non-controllable browser tab (e.g. `brave.instance*`) rejects
/// `playerctl` with `No player could handle this command`:
/// 1. Actively `Playing` (preferring `last_player`, then dedicated players, then browsers).
/// 2. `Paused` (preferring `last_player`, then dedicated players like `spotify`, then browsers).
/// 3. Remaining players (`Stopped`/`Other`, preferring `last_player`, then dedicated players).
pub fn rank_media_players<'a>(
    players: &'a [MediaPlayerEntry],
    last_player: Option<&str>,
) -> Vec<&'a str> {
    if players.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(u8, usize, &'a str)> = players
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let is_last = last_player == Some(p.instance.as_str());
            let dedicated = is_dedicated_media_player(&p.instance);
            let tier = match p.state {
                PlayerState::Playing => {
                    if is_last {
                        0
                    } else if dedicated {
                        1
                    } else {
                        2
                    }
                }
                PlayerState::Paused => {
                    if is_last {
                        3
                    } else if dedicated {
                        4
                    } else {
                        5
                    }
                }
                PlayerState::Stopped | PlayerState::Other => {
                    if is_last {
                        6
                    } else if dedicated {
                        7
                    } else {
                        8
                    }
                }
            };
            (tier, idx, p.instance.as_str())
        })
        .collect();
    ranked.sort_by_key(|&(tier, idx, _)| (tier, idx));
    let mut out = Vec::with_capacity(ranked.len());
    for (_, _, inst) in ranked {
        if !out.contains(&inst) {
            out.push(inst);
        }
    }
    out
}

/// Selects the top-ranked target MPRIS player instance.
pub fn select_media_player<'a>(
    players: &'a [MediaPlayerEntry],
    last_player: Option<&str>,
) -> Option<&'a str> {
    rank_media_players(players, last_player).into_iter().next()
}

/// Decides whether `Alt Gr + 8` restarts the current media at 0:00 or jumps to the previous track.
pub fn decide_previous_action(
    position_secs: Option<f64>,
    recent_restart_elapsed_ms: Option<u64>,
) -> PreviousDecision {
    if let Some(elapsed) = recent_restart_elapsed_ms {
        if elapsed <= MEDIA_DOUBLE_TAP_WINDOW_MS {
            return PreviousDecision::PreviousTrack;
        }
    }
    if let Some(pos) = position_secs {
        if pos.is_finite() && pos > MEDIA_RESTART_THRESHOLD_SECS {
            return PreviousDecision::RestartTrack;
        }
    }
    PreviousDecision::PreviousTrack
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiLauncherAction {
    Help,
    Check,
    Interactive,
}

pub fn parse_ai_launcher_args(args: &[String]) -> DomainResult<AiLauncherAction> {
    match args.first().map(String::as_str) {
        None => Ok(AiLauncherAction::Interactive),
        Some("-h" | "--help" | "help") => Ok(AiLauncherAction::Help),
        Some("--check") if args.len() == 1 => Ok(AiLauncherAction::Check),
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "ai-launcher: unknown argument `{other}` (use `--check` or run interactively)"
        ))),
    }
}

pub const PC_HELP: &str = "\
pc
pc ai
pc ai off
pc wifi {status|on|off}
pc sync {status|on|off}
pc vault {status|on|off}
Lihat atau pilih mode fitur. Perubahan mode mengendalikan owner native; tidak menghapus aplikasi, model, atau login.\n";

pub const PC_HEALTH_HELP: &str = "\
pc-health [help]
Ringkasan kesehatan PC: mode AI/Default, unit gagal systemd, lockscreen, sync, vault, dan kamera.\n";

pub const AI_LAUNCHER_HELP: &str = "\
ai-launcher [--check | help]
Pilih aplikasi AI desktop (Claude, Antigravity, GPT, Traycer, AI Local) dengan panah & Enter; Esc batal.
Peluncuran memakai profil aktif tiap aplikasi. Ganti akun: `<app> -user` atau `ai help`.\n";

pub const SHORTCUT_HELP: &str = "\
zenbook-shortcut {kamera|kamera-layar|dikte|audio|mic|tuning|wallpaper|live-wallpaper|bluetooth|baca|hp|hotspot|server|malam|kbd|fokus|sync|vpn|pc|media-prev|media-play-pause|media-next}
Kamera AI (Copilot+C): siklus Blur RAW -> 1 (Halus) -> 2 (Brutal) -> RAW.
Bagi layar Camera AI (Copilot+Ctrl+C): toggle kirim layar Wayland ke input Camera AI (ZapFast/Telegram/Meet).
Dikte suara AI (Copilot+D): mulai ucapan ke form aktif (Enter / Copilot+D / klik mic / 5 detik hening langsung proses).
Audio AI (Copilot+A): toggle Spatial & AI tuning ON/OFF. Mic AI ANC: F10.
Wallpaper (Copilot+W): statis. Live Wallpaper (Copilot+Ctrl+W): video dari ~/bin/.wp/live.
Media (Alt Gr+8/9/0): awal media atau sebelumnya, putar/jeda, selanjutnya.
Binding keyboard aktif: helpme shortcuts.\n";

pub const CAPTIONS_MODEL_FILE: &str = "ggml-large-v3-turbo-q8_0.bin";
pub const CAPTIONS_MODEL_SHA: &str =
    "317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1";
pub const CAPTIONS_MODEL_SIZE: u64 = 874_188_075;
pub const VOICE_NODE: &str = "blueprint_voice_typing";
pub const CAPTIONS_RATE: u32 = 16_000;
pub const VOICE_SILENCE_TIMEOUT_MS: u64 = 5_000;
pub const VOICE_MAX_RECORD_SECS: usize = 120;

pub const DICTATION_MANUAL_MSG: &str = "\
AI_DICTATION=MANUAL; Copilot+D / ai dikte toggle: mulai ucapan di form aktif (Enter / Copilot+D / klik mic / 5 detik hening langsung proses). Esc / ai dikte off: batal. ai dikte on: 8 detik ke clipboard. ai dikte verify: cek SHA-256 model Whisper.\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptionsAction {
    Help,
    DictateStatus,
    DictateClipboard,
    DictateToggle,
    DictateOff,
    DictateVerify,
    InternalVoice { root: String, token: String },
}

pub fn parse_captions_args(args: &[String]) -> DomainResult<CaptionsAction> {
    let strs: Vec<&str> = args.iter().map(String::as_str).collect();
    match strs.as_slice() {
        [] | ["-h"] | ["--help"] | ["help"] => Ok(CaptionsAction::Help),
        ["dikte"] => Ok(CaptionsAction::DictateStatus),
        ["dikte", "on"] => Ok(CaptionsAction::DictateClipboard),
        ["dikte", "toggle"] => Ok(CaptionsAction::DictateToggle),
        ["dikte", "off"] => Ok(CaptionsAction::DictateOff),
        ["dikte", "verify"] => Ok(CaptionsAction::DictateVerify),
        ["dikte", ..] => Err(DomainError::InvalidArgument(
            "gunakan ai dikte [toggle|off|on|verify]; Esc atau Ctrl+C untuk membatalkan.".into(),
        )),
        ["_voice", root, token] => Ok(CaptionsAction::InternalVoice {
            root: (*root).to_string(),
            token: (*token).to_string(),
        }),
        _ => Err(DomainError::InvalidArgument(
            DICTATION_MANUAL_MSG.to_string(),
        )),
    }
}

pub fn whisper_cli_args_with_gpu(model_path: &str, translate: bool, use_gpu: bool) -> Vec<String> {
    let mut args = vec![
        "-m".into(),
        model_path.into(),
        "-f".into(),
        "-".into(),
        "-t".into(),
        "4".into(),
        "-l".into(),
        "auto".into(),
        "-nt".into(),
        "-np".into(),
        "-bo".into(),
        "1".into(),
        "-bs".into(),
        "1".into(),
        "-mc".into(),
        "0".into(),
        "-sns".into(),
        "-ac".into(),
        "0".into(),
        "-otxt".into(),
        "-of".into(),
        "-".into(),
    ];
    if !use_gpu {
        args.push("-ng".into());
    }
    if translate {
        args.push("-tr".into());
    }
    args
}

pub fn whisper_cli_args(model_path: &str, translate: bool) -> Vec<String> {
    whisper_cli_args_with_gpu(model_path, translate, true)
}

/// Encodes 16-bit signed little-endian mono PCM audio as an in-memory RIFF/WAVE payload.
pub fn build_wav_pcm16_mono(rate: u32, pcm: &[u8]) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let riff_len = 36u32.saturating_add(data_len);
    let byte_rate = rate.saturating_mul(2);
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// Computes normalized root-mean-square amplitude in `[0.0, 1.0]` for 16-bit signed little-endian PCM.
pub fn pcm16_rms(pcm: &[u8]) -> f64 {
    let (chunks, _) = pcm.as_chunks::<2>();
    if chunks.is_empty() {
        return 0.0;
    }
    let mut sum = 0f64;
    for &[lo, hi] in chunks {
        let sample = i16::from_le_bytes([lo, hi]) as f64 / 32768.0;
        sum += sample * sample;
    }
    (sum / (chunks.len() as f64)).sqrt()
}

/// Returns true if 16-bit signed little-endian PCM meets the RMS audibility gate (`>= 0.002` FS).
pub fn pcm16_is_audible(pcm: &[u8]) -> bool {
    pcm16_rms(pcm) >= 0.002
}

/// Returns normalized 0..=100 voice level for live mic HUD feedback.
pub fn pcm16_level_percent(pcm: &[u8]) -> u8 {
    let rms = pcm16_rms(pcm);
    let norm = ((rms - 0.006) / 0.16).clamp(0.0, 1.0);
    (norm * 100.0).round() as u8
}

/// Trims trailing silence from 16kHz s16le mono PCM while keeping a short tail so Whisper
/// never hallucinates on multi-second trailing silence (e.g. after 5s auto-finish).
pub fn trim_trailing_silence_pcm16(pcm: &[u8], keep_tail_bytes: usize) -> &[u8] {
    const WINDOW_BYTES: usize = 1600; // 50ms at 16kHz s16le mono
    if pcm.len() <= WINDOW_BYTES {
        return pcm;
    }
    let mut end = pcm.len() - (pcm.len() % 2);
    let mut last_audible_end = 0usize;
    let mut pos = end;
    while pos > 0 {
        let start = pos.saturating_sub(WINDOW_BYTES);
        if pcm16_is_audible(&pcm[start..pos]) {
            last_audible_end = pos;
            break;
        }
        pos = start;
    }
    if last_audible_end == 0 {
        return &pcm[..0];
    }
    end = last_audible_end
        .saturating_add(keep_tail_bytes)
        .min(pcm.len() - (pcm.len() % 2));
    &pcm[..end]
}

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn is_blocked_dictation_wm_class(wm_class_lower: &str) -> bool {
    [
        "zenity",
        "polkit",
        "gcr-prompter",
        "keepass",
        "seahorse",
        "i3lock",
    ]
    .iter()
    .any(|k| wm_class_lower.contains(k))
}

pub fn is_terminal_wm_class(wm_class_lower: &str) -> bool {
    [
        "alacritty",
        "kitty",
        "foot",
        "wezterm",
        "ghostty",
        "xterm",
        "urxvt",
        "konsole",
        "xfce4-terminal",
        "gnome-terminal",
    ]
    .iter()
    .any(|k| wm_class_lower.contains(k))
}

pub fn normalize_whisper_text(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '[' || ch == '(' {
            let close = if ch == '[' { ']' } else { ')' };
            if let Some(rel) = chars[i + 1..].iter().position(|&c| c == close) {
                let inner: String = chars[i + 1..i + 1 + rel].iter().collect();
                let lower = inner.trim().to_ascii_lowercase();
                let is_artifact = matches!(
                    lower.as_str(),
                    "blank_audio"
                        | "blank audio"
                        | "music"
                        | "musik"
                        | "applause"
                        | "laughter"
                        | "silence"
                        | "inaudible"
                        | "no speech"
                        | "sound"
                ) || lower.contains("blank_audio");
                if is_artifact {
                    cleaned.push(' ');
                    i += rel + 2;
                    continue;
                }
            }
        }
        cleaned.push(ch);
        i += 1;
    }
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub const CAMERA_GROUP: &str = "blueprint-camera";
pub const CAMERA_LABEL: &str = "Camera AI";
pub const CAMERA_RGB_PATH: &str = "pci-0000:63:00.4-usb-0:1:1.0";
pub const CAMERA_VENDOR_ID: &str = "3277";
pub const CAMERA_MODEL_ID: &str = "0055";
pub const CAMERA_WIDTH: usize = 1920;
pub const CAMERA_HEIGHT: usize = 1080;
pub const CAMERA_FPS: u32 = 30;
pub const CAMERA_MODEL_SHA: &str =
    "490e9ea734313e0de10fa0cd9e3c6133e36ea4db2b7a49bde9ef019f72796b8e";
pub const CAMERA_FACE_SHA: &str =
    "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4";
pub const CAMERA_EYE_MODEL_SHA: &str =
    "64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff";

pub const CAMERA_HELP: &str = "\
ai kamera on [1|2]  blur latar CPU: 1=halus (bawaan on), 2=brutal (alias: ai kamera 1|2)
ai kamera off       gambar normal RAW di input Camera AI yang sama
ai kamera layar [on|off|status]  bagi layar Wayland lewat input Camera AI (hot-switch saat VC; Copilot+Ctrl+C)
Bawaan RAW (efek AI OFF) saat startx; Copilot+C siklus RAW -> Blur 1 -> Blur 2 -> RAW.
ai mata on/off : koreksi arah mata CPU; bawaan OFF, bukan NPU
ai bingkai on/off : ikuti wajah dengan crop/pan CPU; bawaan OFF
Saat RAW/idle, model ML tidak dimuat di RAM. Contoh: ai kamera 1; ai kamera 2; ai kamera layar; ai kamera off\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraBlurLevel {
    Soft = 1,
    Strong = 2,
}

impl CameraBlurLevel {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Soft => 1,
            Self::Strong => 2,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        if v >= 2 {
            Self::Strong
        } else {
            Self::Soft
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Soft => "Halus",
            Self::Strong => "Brutal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraTarget {
    Blur,
    Framing,
    Eye,
    Screen,
}

impl CameraTarget {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Blur => "AI_CAMERA",
            Self::Framing => "AI_FRAMING",
            Self::Eye => "AI_EYE",
            Self::Screen => "AI_SCREEN",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraAction {
    Help,
    VerifyModel,
    InternalCapture { parent: i32, source: String },
    InternalWatch { token: String },
    Status(CameraTarget),
    Set {
        target: CameraTarget,
        enabled: bool,
        blur_level: Option<CameraBlurLevel>,
    },
    Start,
    Stop,
}

pub fn parse_camera_args(args: &[String]) -> DomainResult<CameraAction> {
    let strs: Vec<&str> = args.iter().map(String::as_str).collect();
    match strs.as_slice() {
        ["-h"] | ["--help"] | ["help"] => Ok(CameraAction::Help),
        ["_verify-model"] => Ok(CameraAction::VerifyModel),
        ["_capture", parent, source] => {
            let pid: i32 = parent
                .parse()
                .map_err(|_| DomainError::InvalidArgument("invalid parent pid".into()))?;
            Ok(CameraAction::InternalCapture {
                parent: pid,
                source: (*source).to_string(),
            })
        }
        ["_watch", token] => Ok(CameraAction::InternalWatch {
            token: (*token).to_string(),
        }),
        [] => Ok(CameraAction::Status(CameraTarget::Blur)),
        ["on"] | ["on", "1"] | ["1"] => Ok(CameraAction::Set {
            target: CameraTarget::Blur,
            enabled: true,
            blur_level: Some(CameraBlurLevel::Soft),
        }),
        ["on", "2"] | ["2"] => Ok(CameraAction::Set {
            target: CameraTarget::Blur,
            enabled: true,
            blur_level: Some(CameraBlurLevel::Strong),
        }),
        ["off"] | ["0"] => Ok(CameraAction::Set {
            target: CameraTarget::Blur,
            enabled: false,
            blur_level: None,
        }),
        ["start"] => Ok(CameraAction::Start),
        ["stop"] => Ok(CameraAction::Stop),
        ["bingkai"] => Ok(CameraAction::Status(CameraTarget::Framing)),
        ["bingkai", "on"] => Ok(CameraAction::Set {
            target: CameraTarget::Framing,
            enabled: true,
            blur_level: None,
        }),
        ["bingkai", "off"] => Ok(CameraAction::Set {
            target: CameraTarget::Framing,
            enabled: false,
            blur_level: None,
        }),
        ["mata"] => Ok(CameraAction::Status(CameraTarget::Eye)),
        ["mata", "on"] => Ok(CameraAction::Set {
            target: CameraTarget::Eye,
            enabled: true,
            blur_level: None,
        }),
        ["mata", "off"] => Ok(CameraAction::Set {
            target: CameraTarget::Eye,
            enabled: false,
            blur_level: None,
        }),
        ["layar"] | ["layar", "on"] | ["screen"] | ["screen", "on"] => Ok(CameraAction::Set {
            target: CameraTarget::Screen,
            enabled: true,
            blur_level: None,
        }),
        ["layar", "off"] | ["screen", "off"] => Ok(CameraAction::Set {
            target: CameraTarget::Screen,
            enabled: false,
            blur_level: None,
        }),
        ["layar", "status"] | ["screen", "status"] => Ok(CameraAction::Status(CameraTarget::Screen)),
        _ => Err(DomainError::InvalidArgument(CAMERA_HELP.to_string())),
    }
}

/// Computes the next `Copilot+C` camera shortcut state:
/// `RAW (OFF) -> Blur 1 (Halus) -> Blur 2 (Brutal) -> RAW (OFF)`.
pub fn next_camera_shortcut_level(
    blur_on: bool,
    blur_level: CameraBlurLevel,
    other_effects_on: bool,
) -> Option<CameraBlurLevel> {
    if !blur_on && !other_effects_on {
        Some(CameraBlurLevel::Soft)
    } else if blur_on && blur_level == CameraBlurLevel::Soft {
        Some(CameraBlurLevel::Strong)
    } else {
        None
    }
}
