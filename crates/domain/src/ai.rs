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
}

impl AiApp {
    pub const ALL: [AiApp; 4] = [
        AiApp::Claude,
        AiApp::Antigravity,
        AiApp::Gpt,
        AiApp::Traycer,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Antigravity => "Antigravity",
            Self::Gpt => "GPT",
            Self::Traycer => "Traycer",
        }
    }
}

pub fn shortcut_label(feature: &str) -> Option<&'static str> {
    match feature {
        "kamera" => Some("Kamera AI"),
        "audio" | "mic" => Some("Mic AI"),
        "tuning" => Some("Audio AI (tuning/spatial)"),
        "teks" => Some("Teks audio"),
        "wallpaper" => Some("Wallpaper"),
        "bluetooth" => Some("Bluetooth"),
        "baca" => Some("Baca"),
        "hp" => Some("HP (KDE + Wi-Fi)"),
        "hotspot" => Some("Hotspot"),
        "server" => Some("Dev stack"),
        "malam" => Some("Night Light"),
        "kbd" => Some("Keyboard AUTO"),
        "fokus" => Some("Fokus"),
        "sync" => Some("Drive Sync"),
        "vpn" => Some("VPN"),
        "pc" => Some("Mode PC"),
        _ => None,
    }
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

pub const AI_LAUNCHER_HELP: &str = "\
ai-launcher [--check]
Pilih aplikasi AI memakai panah dan Enter; Esc membatalkan. Tidak menyimpan kredensial.\n";

pub const SHORTCUT_HELP: &str = "\
zenbook-shortcut {kamera|audio|mic|tuning|teks|wallpaper|bluetooth|baca|hp|hotspot|server|malam|kbd|fokus|sync|vpn|pc}
Kamera AI (Copilot+C): toggle Blur ON/OFF (bawaan RAW).
Mic AI (Copilot+A): toggle ANC mic + lawan bicara. Audio AI: tuning/spatial PipeWire native.
Binding keyboard aktif: helpme shortcuts.\n";

pub const CAPTIONS_MODEL_SHA: &str =
    "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898";
pub const CAPTIONS_NODE: &str = "blueprint_live_captions";
pub const VOICE_NODE: &str = "blueprint_voice_typing";
pub const CAPTIONS_RATE: u32 = 16_000;
pub const CAPTIONS_WINDOW_SECS: usize = 6;
pub const CAPTIONS_FIRST_SECS: usize = 3;
pub const CAPTIONS_STEP_SECS: usize = 1;
pub const CAPTIONS_MAX_BYTES: usize = (CAPTIONS_RATE as usize) * 2 * CAPTIONS_WINDOW_SECS;

pub const CAPTIONS_HELP: &str = "\
ai teks on/off : teks lokal dari audio aplikasi, bukan mic
ai teks on en : terjemahkan ucapan ke bahasa Inggris
Tanpa argumen: keadaan dan petunjuk. Bawaan OFF, tanpa autostart.
Bahasa sumber otomatis. Jendela 6 detik terakhir dapat direvisi.
Tidak menyimpan audio/transkrip; CPU 4 thread, bukan NPU.\n";

pub const DICTATION_MANUAL_MSG: &str = "\
AI_DICTATION=MANUAL; Win+H / ai dikte toggle: ketik ucapan di aplikasi aktif. Esc / ai dikte off: batal. ai dikte on: 8 detik ke clipboard.\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptionsAction {
    Help,
    Status,
    On { translate: bool },
    Off,
    DictateStatus,
    DictateClipboard,
    DictateToggle,
    DictateOff,
    InternalWorker { root: String, token: String },
    InternalVoice { root: String, token: String },
}

pub fn parse_captions_args(args: &[String]) -> DomainResult<CaptionsAction> {
    let strs: Vec<&str> = args.iter().map(String::as_str).collect();
    match strs.as_slice() {
        [] => Ok(CaptionsAction::Status),
        ["-h"] | ["--help"] | ["help"] => Ok(CaptionsAction::Help),
        ["on"] => Ok(CaptionsAction::On { translate: false }),
        ["on", "en"] => Ok(CaptionsAction::On { translate: true }),
        ["off"] => Ok(CaptionsAction::Off),
        ["dikte"] => Ok(CaptionsAction::DictateStatus),
        ["dikte", "on"] => Ok(CaptionsAction::DictateClipboard),
        ["dikte", "toggle"] => Ok(CaptionsAction::DictateToggle),
        ["dikte", "off"] => Ok(CaptionsAction::DictateOff),
        ["dikte", ..] => Err(DomainError::InvalidArgument(
            "gunakan ai dikte on; Ctrl+C untuk membatalkan.".into(),
        )),
        ["_worker", root, token] => Ok(CaptionsAction::InternalWorker {
            root: (*root).to_string(),
            token: (*token).to_string(),
        }),
        ["_voice", root, token] => Ok(CaptionsAction::InternalVoice {
            root: (*root).to_string(),
            token: (*token).to_string(),
        }),
        _ => Err(DomainError::InvalidArgument(CAPTIONS_HELP.to_string())),
    }
}

pub fn whisper_cli_args(model_path: &str, translate: bool) -> Vec<String> {
    let mut args = vec![
        "-m".into(),
        model_path.into(),
        "-f".into(),
        "-".into(),
        "-ng".into(),
        "-t".into(),
        "4".into(),
        "-l".into(),
        "auto".into(),
        "-nt".into(),
        "-np".into(),
        "-nf".into(),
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
    if translate {
        args.push("-tr".into());
    }
    args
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

/// Returns true if 16-bit signed little-endian PCM meets the RMS audibility gate (`>= 0.002` FS).
pub fn pcm16_is_audible(pcm: &[u8]) -> bool {
    let (chunks, _) = pcm.as_chunks::<2>();
    if chunks.is_empty() {
        return false;
    }
    let mut sum = 0f64;
    for &[lo, hi] in chunks {
        let sample = i16::from_le_bytes([lo, hi]) as f64;
        sum += sample * sample;
    }
    let mean_sq = sum / (chunks.len() as f64);
    let threshold = (32768.0 * 0.002) * (32768.0 * 0.002);
    mean_sq >= threshold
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
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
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
ai kamera on   blur latar (CPU), satu kontrol untuk Camera AI
ai kamera off  gambar normal RAW di input Camera AI yang sama
Bawaan RAW (efek AI OFF) saat startx; nyalakan manual lewat Copilot+C atau perintah ini.
ai mata on/off : koreksi arah mata CPU; bawaan OFF, bukan NPU
ai bingkai on/off : ikuti wajah dengan crop/pan CPU; bawaan OFF
Saat RAW/idle, model ML tidak dimuat di RAM. Contoh: ai kamera on; ai bingkai on\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraTarget {
    Blur,
    Framing,
    Eye,
}

impl CameraTarget {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Blur => "AI_CAMERA",
            Self::Framing => "AI_FRAMING",
            Self::Eye => "AI_EYE",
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
    Set { target: CameraTarget, enabled: bool },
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
        ["on"] => Ok(CameraAction::Set {
            target: CameraTarget::Blur,
            enabled: true,
        }),
        ["off"] => Ok(CameraAction::Set {
            target: CameraTarget::Blur,
            enabled: false,
        }),
        ["start"] => Ok(CameraAction::Start),
        ["stop"] => Ok(CameraAction::Stop),
        ["bingkai"] => Ok(CameraAction::Status(CameraTarget::Framing)),
        ["bingkai", "on"] => Ok(CameraAction::Set {
            target: CameraTarget::Framing,
            enabled: true,
        }),
        ["bingkai", "off"] => Ok(CameraAction::Set {
            target: CameraTarget::Framing,
            enabled: false,
        }),
        ["mata"] => Ok(CameraAction::Status(CameraTarget::Eye)),
        ["mata", "on"] => Ok(CameraAction::Set {
            target: CameraTarget::Eye,
            enabled: true,
        }),
        ["mata", "off"] => Ok(CameraAction::Set {
            target: CameraTarget::Eye,
            enabled: false,
        }),
        _ => Err(DomainError::InvalidArgument(CAMERA_HELP.to_string())),
    }
}
