use crate::media::MicPreset;
use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioEndpoint {
    Sink,
    Source,
}

impl AudioEndpoint {
    pub fn wpctl_node(self) -> &'static str {
        match self {
            Self::Sink => "@DEFAULT_AUDIO_SINK@",
            Self::Source => "@DEFAULT_AUDIO_SOURCE@",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelAction {
    Help,
    Status,
    Mute,
    Unmute,
    SetPercent(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicAiMode {
    Status,
    On,
    Off,
    Auto,
    Preset(MicPreset),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicAction {
    Level(LevelAction),
    Ai(MicAiMode),
}

pub fn parse_percent(raw: &str) -> Option<u8> {
    if raw.is_empty() || raw.len() > 3 || !raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let val = raw.parse::<u8>().ok()?;
    if val <= 100 {
        Some(val)
    } else {
        None
    }
}

pub fn parse_vol_args(args: &[String]) -> DomainResult<LevelAction> {
    if args.is_empty() {
        return Ok(LevelAction::Status);
    }
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument("vol: too many arguments".into()));
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => Ok(LevelAction::Help),
        "status" => Ok(LevelAction::Status),
        "mute" => Ok(LevelAction::Mute),
        "unmute" => Ok(LevelAction::Unmute),
        other => parse_percent(other)
            .map(LevelAction::SetPercent)
            .ok_or_else(|| DomainError::InvalidArgument(format!("vol: invalid `{other}`"))),
    }
}

pub fn parse_mic_args(args: &[String]) -> DomainResult<MicAction> {
    if args.is_empty() {
        return Ok(MicAction::Level(LevelAction::Status));
    }
    if args[0] == "ai" {
        if args.get(1).map(String::as_str) == Some("preset") {
            let Some(raw) = args.get(2) else {
                return Err(DomainError::InvalidArgument(
                    "mic ai preset: gunakan natural, strong, atau raw".into(),
                ));
            };
            let preset = MicPreset::parse(raw).ok_or_else(|| {
                DomainError::InvalidArgument(format!(
                    "mic ai preset: `{raw}` tidak dikenal (gunakan natural|strong|raw)"
                ))
            })?;
            return Ok(MicAction::Ai(MicAiMode::Preset(preset)));
        }
        if args.len() > 2 {
            return Err(DomainError::InvalidArgument(
                "mic ai: expected on, off, auto, status, atau preset <natural|strong|raw>".into(),
            ));
        }
        let mode = match args.get(1).map(String::as_str).unwrap_or("status") {
            "on" => MicAiMode::On,
            "off" => MicAiMode::Off,
            "auto" => MicAiMode::Auto,
            "status" => MicAiMode::Status,
            other => {
                return Err(DomainError::InvalidArgument(format!(
                    "mic ai: invalid `{other}`"
                )))
            }
        };
        return Ok(MicAction::Ai(mode));
    }
    if args.len() > 1 {
        return Err(DomainError::InvalidArgument("mic: too many arguments".into()));
    }
    let lvl = match args[0].as_str() {
        "-h" | "--help" | "help" => LevelAction::Help,
        "status" => LevelAction::Status,
        "mute" => LevelAction::Mute,
        "unmute" => LevelAction::Unmute,
        other => parse_percent(other)
            .map(LevelAction::SetPercent)
            .ok_or_else(|| DomainError::InvalidArgument(format!("mic: invalid `{other}`")))?,
    };
    Ok(MicAction::Level(lvl))
}

pub const VOL_HELP: &str = "\
Usage: vol [0..100 | mute | unmute | status]
Volume perangkat keluaran yang sedang dipilih: vol 50, vol mute, vol unmute.
Tanpa argumen: status. Mengubah angka volume mempertahankan status mute.
Tombol: F1 bisu/bunyi, F2 turun, F3 naik. Tuning/spatial: audio help.\n";

pub const MIC_HELP: &str = "\
Usage: mic [0..100 | mute | unmute | status]
       mic ai [on | off | auto | status | preset <natural|strong|raw>]
Mic AI: High-Pass 75Hz + DeepFilterNet3 (fallback RNNoise) + limiter (PipeWire native, hemat RAM saat idle).
Otomatis ON saat telepon/meeting (Zoom/Meet/WA/Discord/Telegram), RAW untuk OBS/rekaman.
F9=mute/unmute (toggle), F10=AI ANC on/off. Preset: natural (bawaan), strong (tempat ramai), raw.
Kontrol tuning/spatial & monitor: audio help, media watch.\n";
