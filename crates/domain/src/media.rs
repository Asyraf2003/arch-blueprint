use crate::sync::escape_json_string;
use crate::{DomainError, DomainResult};

pub const LAPTOP_ALSA_SINK: &str = "alsa_output.pci-0000_63_00.6.analog-stereo";
pub const LAPTOP_ALSA_SOURCE: &str = "alsa_input.pci-0000_63_00.6.analog-stereo";

pub const SPATIAL_SINK: &str = "blueprint_spatial_ai";
pub const SPATIAL_PLAYBACK: &str = "blueprint_spatial_ai_out";
pub const SPEAKER_OEM_SINK: &str = "blueprint_speaker_oem";
pub const SPEAKER_OEM_PLAYBACK: &str = "blueprint_speaker_oem_out";
pub const SPEAKER_ANC_SINK: &str = "blueprint_speaker_ai";
pub const SPEAKER_ANC_PLAYBACK: &str = "blueprint_speaker_ai_out";
pub const MIC_AI_SOURCE: &str = "blueprint_mic_ai";
pub const MIC_AI_CAPTURE: &str = "blueprint_mic_ai_capture";

pub const KEMAR_IR_SHA: &str =
    "5cd4594719cc50f8966689015cb7f8d6131d7dd508da9003e300044fd97723f3";
pub const OEM_IR_SHA: &str =
    "bf3296e84e8d341b66faefa264cf1d043cc6f0345068b842d9a2b4ed323b7240";

pub const OUTPUT_DSP_IDLE_SECS: u64 = 15;
pub const MIC_AI_IDLE_SECS: u64 = 10;

/// Physical output endpoint classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputDeviceKind {
    LaptopSpeaker,
    WiredJack,
    BluetoothA2dp,
    BluetoothHfp,
    RawExternal,
}

impl OutputDeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LaptopSpeaker => "SPEAKER",
            Self::WiredJack => "JACK",
            Self::BluetoothA2dp => "BLUETOOTH_A2DP",
            Self::BluetoothHfp => "BLUETOOTH_HFP",
            Self::RawExternal => "RAW_EXTERNAL",
        }
    }

    pub fn human_label(self) -> &'static str {
        match self {
            Self::LaptopSpeaker => "Speaker Laptop (ALC294)",
            Self::WiredJack => "Kabel Jack 3.5mm",
            Self::BluetoothA2dp => "Bluetooth A2DP",
            Self::BluetoothHfp => "Bluetooth HFP (Call)",
            Self::RawExternal => "Perangkat RAW/Eksternal",
        }
    }

    pub fn supports_spatial(self) -> bool {
        matches!(self, Self::WiredJack | Self::BluetoothA2dp)
    }

    pub fn supports_speaker_oem(self) -> bool {
        matches!(self, Self::LaptopSpeaker)
    }
}

/// Physical input endpoint classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputDeviceKind {
    LaptopMic,
    BluetoothMic,
    ExternalMic,
}

impl InputDeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LaptopMic => "LAPTOP_MIC",
            Self::BluetoothMic => "BLUETOOTH_MIC",
            Self::ExternalMic => "EXTERNAL_MIC",
        }
    }

    pub fn human_label(self) -> &'static str {
        match self {
            Self::LaptopMic => "Mic Laptop (ALC294)",
            Self::BluetoothMic => "Mic Bluetooth",
            Self::ExternalMic => "Mic Eksternal",
        }
    }
}

/// Classifies a PipeWire/Pulse physical output sink by exact Zenbook UM3406GA topology.
pub fn classify_output_device(
    sink_name: &str,
    active_port: &str,
    channels: usize,
    form_factor: &str,
    profile_hint: &str,
) -> OutputDeviceKind {
    let lower_name = sink_name.to_ascii_lowercase();
    let lower_port = active_port.to_ascii_lowercase();
    let lower_form = form_factor.to_ascii_lowercase();
    let lower_prof = profile_hint.to_ascii_lowercase();

    if sink_name == LAPTOP_ALSA_SINK {
        if lower_port.contains("headphone") || lower_port.contains("headset") {
            return OutputDeviceKind::WiredJack;
        }
        return OutputDeviceKind::LaptopSpeaker;
    }

    if lower_name.starts_with("bluez_output.") || lower_name.contains("bluez") {
        let is_hfp = channels <= 1
            || lower_name.contains(".headset")
            || lower_name.contains("handsfree")
            || lower_prof.contains("headset-head-unit")
            || lower_prof.contains("hfp")
            || lower_prof.contains("hsp");
        return if is_hfp {
            OutputDeviceKind::BluetoothHfp
        } else {
            OutputDeviceKind::BluetoothA2dp
        };
    }

    if lower_port.contains("headphone")
        || lower_form == "headphone"
        || lower_form == "headset"
    {
        // USB/external headphones keep stereo RAW unless explicitly matched;
        // wired jack on the laptop codec was already handled above.
        if lower_name.contains("pci-0000_63_00.6") {
            return OutputDeviceKind::WiredJack;
        }
    }

    OutputDeviceKind::RawExternal
}

/// Classifies a PipeWire/Pulse physical input source.
pub fn classify_input_device(source_name: &str, active_port: &str) -> InputDeviceKind {
    let lower = source_name.to_ascii_lowercase();
    if lower.starts_with("bluez_input.") || lower.contains("bluez") {
        InputDeviceKind::BluetoothMic
    } else if source_name == LAPTOP_ALSA_SOURCE
        || lower.contains("pci-0000_63_00.6")
        || active_port.to_ascii_lowercase().contains("analog-input-mic")
    {
        InputDeviceKind::LaptopMic
    } else {
        InputDeviceKind::ExternalMic
    }
}

pub fn is_virtual_blueprint_node(name: &str) -> bool {
    name.starts_with("blueprint_") || name.starts_with("easyeffects")
}

/// Semantic intent for an individual playback or capture stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamIntent {
    Call,
    RawStudio,
    MusicMedia,
    SystemIgnore,
}

impl StreamIntent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Call => "CALL",
            Self::RawStudio => "RAW_STUDIO",
            Self::MusicMedia => "MUSIC_MEDIA",
            Self::SystemIgnore => "IGNORE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputTarget {
    DirectHardware,
    DspSpatial,
    DspSpeakerOem,
    DspSpeakerAnc,
}

impl OutputTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DirectHardware => "RAW",
            Self::DspSpatial => "SPATIAL_AI",
            Self::DspSpeakerOem => "OEM_SPEAKER",
            Self::DspSpeakerAnc => "SPEAKER_ANC",
        }
    }

    pub fn node_name(self, hw_sink: &str) -> &str {
        match self {
            Self::DirectHardware => hw_sink,
            Self::DspSpatial => SPATIAL_SINK,
            Self::DspSpeakerOem => SPEAKER_OEM_SINK,
            Self::DspSpeakerAnc => SPEAKER_ANC_SINK,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputTarget {
    DirectHardware,
    MicAi,
}

impl InputTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DirectHardware => "RAW",
            Self::MicAi => "MIC_AI",
        }
    }

    pub fn node_name(self, hw_source: &str) -> &str {
        match self {
            Self::DirectHardware => hw_source,
            Self::MicAi => MIC_AI_SOURCE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicPreset {
    Natural,
    Strong,
    Raw,
}

impl MicPreset {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "natural" | "default" | "normal" => Some(Self::Natural),
            "strong" | "kuat" | "cafe" => Some(Self::Strong),
            "raw" | "off" | "flat" => Some(Self::Raw),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Natural => "natural",
            Self::Strong => "strong",
            Self::Raw => "raw",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioOverrideMode {
    Auto,
    ForceTuning,
    ForceRaw,
}

impl AudioOverrideMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::ForceTuning => "tuning",
            Self::ForceRaw => "raw",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "tuning" | "on" | "ai" => Some(Self::ForceTuning),
            "raw" | "flat" | "off" => Some(Self::ForceRaw),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleOverride {
    Auto,
    ForceOn,
    ForceOff,
}

impl ToggleOverride {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::ForceOn => "on",
            Self::ForceOff => "off",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "on" => Some(Self::ForceOn),
            "off" => Some(Self::ForceOff),
            _ => None,
        }
    }
}

/// Persistent or session-scoped manual overrides (override wins until active call/media ends or `auto`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaOverrides {
    pub output: AudioOverrideMode,
    pub spatial: ToggleOverride,
    pub speaker_oem: ToggleOverride,
    pub mic_ai: ToggleOverride,
    pub speaker_anc: ToggleOverride,
    pub mic_preset: MicPreset,
    pub locked: bool,
    pub scoped_to_call: bool,
    pub scoped_to_media: bool,
    pub saw_call_active: bool,
    pub saw_media_active: bool,
}

impl Default for MediaOverrides {
    fn default() -> Self {
        Self {
            output: AudioOverrideMode::Auto,
            spatial: ToggleOverride::Auto,
            speaker_oem: ToggleOverride::Auto,
            mic_ai: ToggleOverride::Auto,
            speaker_anc: ToggleOverride::Auto,
            mic_preset: MicPreset::Natural,
            locked: false,
            scoped_to_call: false,
            scoped_to_media: false,
            saw_call_active: false,
            saw_media_active: false,
        }
    }
}

impl MediaOverrides {
    pub fn has_any_manual(&self) -> bool {
        self.output != AudioOverrideMode::Auto
            || self.spatial != ToggleOverride::Auto
            || self.speaker_oem != ToggleOverride::Auto
            || self.mic_ai != ToggleOverride::Auto
            || self.speaker_anc != ToggleOverride::Auto
    }

    pub fn reset_to_auto(&mut self) {
        let preset = self.mic_preset;
        *self = Self {
            mic_preset: preset,
            ..Self::default()
        };
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"output\":{},\"spatial\":{},\"speaker_oem\":{},\"mic_ai\":{},\"speaker_anc\":{},\"mic_preset\":{},\"locked\":{},\"scoped_to_call\":{},\"scoped_to_media\":{},\"saw_call_active\":{},\"saw_media_active\":{}}}\n",
            escape_json_string(self.output.as_str()),
            escape_json_string(self.spatial.as_str()),
            escape_json_string(self.speaker_oem.as_str()),
            escape_json_string(self.mic_ai.as_str()),
            escape_json_string(self.speaker_anc.as_str()),
            escape_json_string(self.mic_preset.as_str()),
            self.locked,
            self.scoped_to_call,
            self.scoped_to_media,
            self.saw_call_active,
            self.saw_media_active,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackStreamInfo {
    pub index: u32,
    pub sink_index: u32,
    pub sink_name: String,
    pub app_name: String,
    pub binary: String,
    pub media_name: String,
    pub media_role: String,
    pub node_name: String,
    pub pid: Option<i32>,
    pub corked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureStreamInfo {
    pub index: u32,
    pub source_index: u32,
    pub source_name: String,
    pub app_name: String,
    pub binary: String,
    pub media_name: String,
    pub media_role: String,
    pub node_name: String,
    pub pid: Option<i32>,
    pub corked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11WindowInfo {
    pub pid: Option<i32>,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedSinkRoute {
    pub stream_index: u32,
    pub app_label: String,
    pub intent: StreamIntent,
    pub target: OutputTarget,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedSourceRoute {
    pub stream_index: u32,
    pub app_label: String,
    pub intent: StreamIntent,
    pub target: InputTarget,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingPlan {
    pub primary_context: String,
    pub has_active_call: bool,
    pub has_active_media: bool,
    pub sink_routes: Vec<PlannedSinkRoute>,
    pub source_routes: Vec<PlannedSourceRoute>,
    pub need_spatial: bool,
    pub need_speaker_oem: bool,
    pub need_speaker_anc: bool,
    pub need_mic_ai: bool,
    pub expired_call_overrides: bool,
    pub expired_media_overrides: bool,
}

fn is_browser_identity(app_lower: &str, bin_lower: &str) -> bool {
    [
        "brave",
        "chromium",
        "chrome",
        "firefox",
        "librewolf",
        "vivaldi",
        "zen-browser",
    ]
    .iter()
    .any(|k| app_lower.contains(k) || bin_lower.contains(k))
}

fn is_native_call_app(app_lower: &str, bin_lower: &str) -> bool {
    [
        "zoom",
        "discord",
        "vesktop",
        "teams",
        "slack",
        "signal",
        "element",
        "skype",
        "webex",
        "linphone",
        "jitsi",
    ]
    .iter()
    .any(|k| app_lower.contains(k) || bin_lower.contains(k))
}

fn is_telegram(app_lower: &str, bin_lower: &str) -> bool {
    app_lower.contains("telegram") || bin_lower.contains("telegram")
}

fn is_raw_studio_app(app_lower: &str, bin_lower: &str) -> bool {
    [
        "obs",
        "gnome-sound-recorder",
        "sound-recorder",
        "audacity",
        "ardour",
        "pw-record",
        "arecord",
        "sox",
        "cheese",
        "guvcview",
        "simplescreenrecorder",
    ]
    .iter()
    .any(|k| app_lower.contains(k) || bin_lower.contains(k))
}

fn is_music_media_app(app_lower: &str, bin_lower: &str) -> bool {
    [
        "spotify",
        "mpv",
        "vlc",
        "celluloid",
        "rhythmbox",
        "audacious",
        "clementine",
        "strawberry",
        "amberol",
        "lollypop",
        "elisa",
        "freetube",
    ]
    .iter()
    .any(|k| app_lower.contains(k) || bin_lower.contains(k))
}

fn is_system_ignore_stream(app_lower: &str, bin_lower: &str, node_lower: &str, role_lower: &str) -> bool {
    if is_virtual_blueprint_node(node_lower)
        || node_lower.contains("blueprint_")
        || app_lower.contains("easyeffects")
        || app_lower.contains("blueprint")
        || bin_lower == "pipewire"
        || bin_lower == "blueprint"
        || bin_lower.contains("pavucontrol")
        || app_lower.contains("pavucontrol")
        || app_lower.contains("volume control")
        || app_lower.contains("speech-dispatcher")
        || app_lower.contains("espeak")
        || app_lower.contains("orca")
        || app_lower.contains("canberra")
        || app_lower.contains("dunst")
    {
        return true;
    }
    matches!(role_lower, "event" | "notification" | "test")
}

fn title_indicates_active_meeting(title_lower: &str) -> bool {
    [
        "google meet",
        "meet - ",
        "meet.google.com",
        "zoom meeting",
        "zoom workplace",
        "zoom web",
        "jitsi meet",
        "webex",
        "huddle",
    ]
    .iter()
    .any(|k| title_lower.contains(k))
}

fn title_indicates_call(title_lower: &str) -> bool {
    title_indicates_active_meeting(title_lower)
        || [
            "microsoft teams",
            "whatsapp",
            "discord",
            "voice call",
            "video call",
            "panggilan",
        ]
        .iter()
        .any(|k| title_lower.contains(k))
}

fn stream_meta_indicates_webrtc_call(media_lower: &str, role_lower: &str, node_lower: &str) -> bool {
    matches!(role_lower, "phone" | "communication")
        || media_lower.contains("webrtc")
        || media_lower.contains("voiceengine")
        || media_lower.contains("meet")
        || media_lower.contains("zoom")
        || media_lower.contains("whatsapp")
        || media_lower.contains("teams")
        || media_lower.contains("discord")
        || media_lower.contains("call")
        || node_lower.contains("webrtc")
}

pub fn has_call_browser_window(windows: &[X11WindowInfo]) -> bool {
    windows
        .iter()
        .any(|w| title_indicates_call(&w.title.to_ascii_lowercase()))
}

pub fn classify_capture_stream(
    s: &CaptureStreamInfo,
    windows: &[X11WindowInfo],
) -> StreamIntent {
    let app = s.app_name.to_ascii_lowercase();
    let bin = s.binary.to_ascii_lowercase();
    let node = s.node_name.to_ascii_lowercase();
    let role = s.media_role.to_ascii_lowercase();
    let media = s.media_name.to_ascii_lowercase();

    if s.corked || is_system_ignore_stream(&app, &bin, &node, &role) {
        return StreamIntent::SystemIgnore;
    }
    if is_raw_studio_app(&app, &bin) {
        return StreamIntent::RawStudio;
    }
    if is_native_call_app(&app, &bin) || is_telegram(&app, &bin) {
        return StreamIntent::Call;
    }
    if is_browser_identity(&app, &bin) {
        // Any browser opening the microphone during a meeting/call (or WebRTC capture) is a Call.
        if stream_meta_indicates_webrtc_call(&media, &role, &node)
            || has_call_browser_window(windows)
            || media.contains("audio")
            || media.contains("input")
            || media.is_empty()
        {
            return StreamIntent::Call;
        }
    }
    if matches!(role.as_str(), "phone" | "communication") {
        return StreamIntent::Call;
    }
    StreamIntent::RawStudio
}

pub fn classify_playback_stream(
    s: &PlaybackStreamInfo,
    active_captures: &[CaptureStreamInfo],
    windows: &[X11WindowInfo],
) -> StreamIntent {
    let app = s.app_name.to_ascii_lowercase();
    let bin = s.binary.to_ascii_lowercase();
    let node = s.node_name.to_ascii_lowercase();
    let role = s.media_role.to_ascii_lowercase();
    let media = s.media_name.to_ascii_lowercase();

    if s.corked || is_system_ignore_stream(&app, &bin, &node, &role) {
        return StreamIntent::SystemIgnore;
    }
    if is_raw_studio_app(&app, &bin) {
        return StreamIntent::RawStudio;
    }
    if matches!(role.as_str(), "phone" | "communication") {
        return StreamIntent::Call;
    }
    if is_music_media_app(&app, &bin) {
        return StreamIntent::MusicMedia;
    }
    if is_native_call_app(&app, &bin) {
        return StreamIntent::Call;
    }
    if is_telegram(&app, &bin) {
        let tg_capturing = active_captures.iter().any(|c| {
            !c.corked && is_telegram(&c.app_name.to_ascii_lowercase(), &c.binary.to_ascii_lowercase())
        });
        return if tg_capturing || stream_meta_indicates_webrtc_call(&media, &role, &node) {
            StreamIntent::Call
        } else {
            // Telegram Desktop playing normal audio/voice message stays RAW per A6 ("tele, obs itu raw saja")
            StreamIntent::RawStudio
        };
    }
    if is_browser_identity(&app, &bin) {
        if stream_meta_indicates_webrtc_call(&media, &role, &node) {
            return StreamIntent::Call;
        }
        let browser_capturing = active_captures.iter().any(|c| {
            !c.corked
                && is_browser_identity(
                    &c.app_name.to_ascii_lowercase(),
                    &c.binary.to_ascii_lowercase(),
                )
        });
        // If browser is actively capturing mic (call in progress) OR has an active meeting window
        // (e.g. Google Meet / Zoom even while muted), collision rule: RAW wins for browser!
        let active_meeting_win = windows
            .iter()
            .any(|w| title_indicates_active_meeting(&w.title.to_ascii_lowercase()));
        if browser_capturing || active_meeting_win {
            return StreamIntent::Call;
        }
        return StreamIntent::MusicMedia;
    }

    StreamIntent::MusicMedia
}

/// Computes exact per-stream audio output & mic routing plan (pure, deterministic).
///
/// Key operator contracts:
/// - Spotify / YouTube / mpv get Spatial AI on Jack/BT A2DP, OEM Tuning on Laptop Speaker, RAW on External/BT HFP.
/// - Calls (Zoom/Meet/WhatsApp/Telegram/Discord) get RAW playback + automatic Mic AI ANC (HPF 80Hz + RNNoise natural).
/// - Simultaneous Spotify + Call splits cleanly per-stream: Spotify stays Spatial/OEM while Call stays RAW!
/// - OBS & recording tools default to RAW unless overridden manually via Copilot shortcut / CLI.
/// - Manual overrides win until active call/media ends (unless `locked`), and unused DSP workers spin down to 0 MiB RAM.
pub fn plan_media_routing(
    out_dev: OutputDeviceKind,
    _in_dev: InputDeviceKind,
    sinks: &[PlaybackStreamInfo],
    captures: &[CaptureStreamInfo],
    windows: &[X11WindowInfo],
    overrides: &MediaOverrides,
) -> RoutingPlan {
    let classified_captures: Vec<(&CaptureStreamInfo, StreamIntent)> = captures
        .iter()
        .map(|c| (c, classify_capture_stream(c, windows)))
        .filter(|(_, intent)| *intent != StreamIntent::SystemIgnore)
        .collect();

    let classified_playbacks: Vec<(&PlaybackStreamInfo, StreamIntent)> = sinks
        .iter()
        .map(|s| (s, classify_playback_stream(s, captures, windows)))
        .filter(|(_, intent)| *intent != StreamIntent::SystemIgnore)
        .collect();

    let has_active_call = classified_captures
        .iter()
        .any(|(_, i)| *i == StreamIntent::Call)
        || classified_playbacks
            .iter()
            .any(|(_, i)| *i == StreamIntent::Call);
    let has_active_media = classified_playbacks
        .iter()
        .any(|(_, i)| *i == StreamIntent::MusicMedia);

    // Determine if scoped manual overrides have expired now that a previously-active call/media session ended.
    let expired_call_overrides =
        !overrides.locked && overrides.scoped_to_call && overrides.saw_call_active && !has_active_call;
    let expired_media_overrides =
        !overrides.locked && overrides.scoped_to_media && overrides.saw_media_active && !has_active_media;

    let effective_output_ov = if expired_media_overrides {
        AudioOverrideMode::Auto
    } else {
        overrides.output
    };
    let effective_spatial_ov = if expired_media_overrides {
        ToggleOverride::Auto
    } else {
        overrides.spatial
    };
    let effective_speaker_ov = if expired_media_overrides {
        ToggleOverride::Auto
    } else {
        overrides.speaker_oem
    };
    let effective_mic_ov = if expired_call_overrides {
        ToggleOverride::Auto
    } else {
        overrides.mic_ai
    };
    let effective_spkr_anc_ov = if expired_call_overrides {
        ToggleOverride::Auto
    } else {
        overrides.speaker_anc
    };

    let mut need_spatial = false;
    let mut need_speaker_oem = false;
    let mut need_speaker_anc = effective_spkr_anc_ov == ToggleOverride::ForceOn;
    let mut need_mic_ai =
        effective_mic_ov == ToggleOverride::ForceOn && overrides.mic_preset != MicPreset::Raw;

    // Resolve default music/media target for the current physical output device + overrides.
    let music_target_for_device = |dev: OutputDeviceKind| -> (OutputTarget, &'static str) {
        if effective_output_ov == AudioOverrideMode::ForceRaw {
            return (OutputTarget::DirectHardware, "override RAW/Flat");
        }
        match dev {
            OutputDeviceKind::WiredJack | OutputDeviceKind::BluetoothA2dp => {
                match effective_spatial_ov {
                    ToggleOverride::ForceOff => {
                        (OutputTarget::DirectHardware, "Spatial override OFF")
                    }
                    ToggleOverride::Auto | ToggleOverride::ForceOn => {
                        (OutputTarget::DspSpatial, "Spatial AI KEMAR")
                    }
                }
            }
            OutputDeviceKind::LaptopSpeaker => {
                if effective_spatial_ov == ToggleOverride::ForceOn {
                    (OutputTarget::DspSpatial, "override Spatial AI")
                } else {
                    match effective_speaker_ov {
                        ToggleOverride::ForceOff => {
                            (OutputTarget::DirectHardware, "OEM Speaker override OFF")
                        }
                        ToggleOverride::Auto | ToggleOverride::ForceOn => {
                            (OutputTarget::DspSpeakerOem, "OEM Speaker Tuning")
                        }
                    }
                }
            }
            OutputDeviceKind::BluetoothHfp => {
                (OutputTarget::DirectHardware, "Bluetooth HFP (RAW)")
            }
            OutputDeviceKind::RawExternal => {
                if effective_spatial_ov == ToggleOverride::ForceOn
                    || effective_output_ov == AudioOverrideMode::ForceTuning
                {
                    (OutputTarget::DspSpatial, "override Spatial pada eksternal")
                } else {
                    (OutputTarget::DirectHardware, "Perangkat RAW/eksternal")
                }
            }
        }
    };

    let mut sink_routes = Vec::with_capacity(classified_playbacks.len());
    for (s, intent) in &classified_playbacks {
        let label = if !s.app_name.is_empty() {
            s.app_name.clone()
        } else if !s.binary.is_empty() {
            s.binary.clone()
        } else {
            format!("stream#{}", s.index)
        };

        let (target, reason) = match intent {
            StreamIntent::Call => {
                if effective_spkr_anc_ov == ToggleOverride::ForceOn {
                    (OutputTarget::DspSpeakerAnc, "Call + ANC suara lawan (manual)")
                } else {
                    (OutputTarget::DirectHardware, "Call → suara mentah (RAW)")
                }
            }
            StreamIntent::RawStudio => {
                if effective_spkr_anc_ov == ToggleOverride::ForceOn {
                    (OutputTarget::DspSpeakerAnc, "override ANC suara lawan")
                } else if effective_output_ov == AudioOverrideMode::ForceTuning {
                    music_target_for_device(out_dev)
                } else {
                    (OutputTarget::DirectHardware, "Studio/OBS/Tele → RAW")
                }
            }
            StreamIntent::MusicMedia => {
                if effective_spkr_anc_ov == ToggleOverride::ForceOn && !has_active_call {
                    (OutputTarget::DspSpeakerAnc, "override ANC suara lawan")
                } else {
                    music_target_for_device(out_dev)
                }
            }
            StreamIntent::SystemIgnore => (OutputTarget::DirectHardware, "ignore"),
        };

        match target {
            OutputTarget::DspSpatial => need_spatial = true,
            OutputTarget::DspSpeakerOem => need_speaker_oem = true,
            OutputTarget::DspSpeakerAnc => need_speaker_anc = true,
            OutputTarget::DirectHardware => {}
        }

        sink_routes.push(PlannedSinkRoute {
            stream_index: s.index,
            app_label: label,
            intent: *intent,
            target,
            reason: reason.to_string(),
        });
    }

    let mut source_routes = Vec::with_capacity(classified_captures.len());
    for (c, intent) in &classified_captures {
        let label = if !c.app_name.is_empty() {
            c.app_name.clone()
        } else if !c.binary.is_empty() {
            c.binary.clone()
        } else {
            format!("capture#{}", c.index)
        };

        let (target, reason) = if overrides.mic_preset == MicPreset::Raw {
            (InputTarget::DirectHardware, "Mic preset RAW")
        } else {
            match effective_mic_ov {
                ToggleOverride::ForceOff => (InputTarget::DirectHardware, "Mic AI override OFF"),
                ToggleOverride::ForceOn => (InputTarget::MicAi, "Mic AI override ON"),
                ToggleOverride::Auto => match intent {
                    StreamIntent::Call => (InputTarget::MicAi, "Call → Mic AI otomatis"),
                    StreamIntent::RawStudio => {
                        (InputTarget::DirectHardware, "OBS/Rekaman → Mic RAW")
                    }
                    StreamIntent::MusicMedia | StreamIntent::SystemIgnore => {
                        (InputTarget::DirectHardware, "Mic RAW")
                    }
                },
            }
        };

        if target == InputTarget::MicAi {
            need_mic_ai = true;
        }

        source_routes.push(PlannedSourceRoute {
            stream_index: c.index,
            app_label: label,
            intent: *intent,
            target,
            reason: reason.to_string(),
        });
    }

    let primary_context = match (has_active_call, has_active_media) {
        (true, true) => "CALL+MEDIA (Split: Call RAW + Media DSP)".to_string(),
        (true, false) => "CALL".to_string(),
        (false, true) => "MEDIA".to_string(),
        (false, false) => {
            if !classified_playbacks.is_empty() || !classified_captures.is_empty() {
                "RAW_STUDIO".to_string()
            } else {
                "IDLE".to_string()
            }
        }
    };

    RoutingPlan {
        primary_context,
        has_active_call,
        has_active_media,
        sink_routes,
        source_routes,
        need_spatial,
        need_speaker_oem,
        need_speaker_anc,
        need_mic_ai,
        expired_call_overrides,
        expired_media_overrides,
    }
}

/// Injects a PipeWire `libpipewire-module-filter-chain` block into `/usr/share/pipewire/filter-chain.conf`.
fn inject_filter_chain_module(base_conf: &str, module_block: &str) -> DomainResult<String> {
    let mut patched = String::with_capacity(base_conf.len() + module_block.len() + 64);
    for line in base_conf.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("log.level") && trimmed.ends_with('0') {
            patched.push_str("    log.level        = 1\n");
        } else {
            patched.push_str(line);
            patched.push('\n');
        }
    }
    let Some(pos) = patched.rfind("\n]") else {
        return Err(DomainError::Unsupported(
            "struktur /usr/share/pipewire/filter-chain.conf tidak dikenali.".into(),
        ));
    };
    let insert_at = pos + 1;
    let mut out = String::with_capacity(patched.len() + module_block.len() + 4);
    out.push_str(&patched[..insert_at]);
    out.push_str(module_block);
    out.push('\n');
    out.push_str(&patched[insert_at..]);
    Ok(out)
}

/// Generates native PipeWire true-stereo 4-channel MIT KEMAR ±30° Spatial AI filter-chain config.
/// Gain `0.6055` normalizes the measured KEMAR IR energy (`sqrt(E_LL + E_RL) = 1.6514`) to 0.0 dB
/// loudness parity with RAW audio, followed by an LSP true-peak limiter at -1 dBFS.
pub fn build_spatial_filter_conf(
    base_conf: &str,
    kemar_irs_path: &str,
    target_sink: &str,
) -> DomainResult<String> {
    let irs = escape_json_string(kemar_irs_path);
    let target = escape_json_string(target_sink);
    let module = format!(
        r#"
    {{ name = libpipewire-module-filter-chain
      args = {{
        node.description = "Blueprint Spatial AI (KEMAR ±30°)"
        media.name       = "Blueprint Spatial AI"
        audio.rate       = 48000
        audio.channels   = 2
        audio.position   = [ FL FR ]
        filter.graph = {{
          nodes = [
            {{ type = builtin label = copy name = copy_l }}
            {{ type = builtin label = copy name = copy_r }}
            {{ type = builtin label = convolver name = conv_ll config = {{ filename = {irs} channel = 0 gain = 0.6055 }} }}
            {{ type = builtin label = convolver name = conv_lr config = {{ filename = {irs} channel = 1 gain = 0.6055 }} }}
            {{ type = builtin label = convolver name = conv_rl config = {{ filename = {irs} channel = 2 gain = 0.6055 }} }}
            {{ type = builtin label = convolver name = conv_rr config = {{ filename = {irs} channel = 3 gain = 0.6055 }} }}
            {{ type = builtin label = mixer name = mix_l control = {{ "Gain 1" = 1.0 "Gain 2" = 1.0 }} }}
            {{ type = builtin label = mixer name = mix_r control = {{ "Gain 1" = 1.0 "Gain 2" = 1.0 }} }}
            {{ type = lv2 name = limiter plugin = "http://lsp-plug.in/plugins/lv2/limiter_stereo"
               control = {{ mode = 0 g_in = 1.0 g_out = 1.0 th = 0.8912509381 lk = 1.0 at = 1.0 rt = 5.0 slink = 100.0 alr = 1 boost = 0 }} }}
          ]
          links = [
            {{ output = "copy_l:Out"  input = "conv_ll:In" }}
            {{ output = "copy_l:Out"  input = "conv_lr:In" }}
            {{ output = "copy_r:Out"  input = "conv_rl:In" }}
            {{ output = "copy_r:Out"  input = "conv_rr:In" }}
            {{ output = "conv_ll:Out" input = "mix_l:In 1" }}
            {{ output = "conv_rl:Out" input = "mix_l:In 2" }}
            {{ output = "conv_lr:Out" input = "mix_r:In 1" }}
            {{ output = "conv_rr:Out" input = "mix_r:In 2" }}
            {{ output = "mix_l:Out"   input = "limiter:in_l" }}
            {{ output = "mix_r:Out"   input = "limiter:in_r" }}
          ]
          inputs  = [ "copy_l:In" "copy_r:In" ]
          outputs = [ "limiter:out_l" "limiter:out_r" ]
        }}
        capture.props = {{
          node.name        = "{SPATIAL_SINK}"
          node.description = "Blueprint Spatial AI (KEMAR)"
          media.class      = Audio/Sink
          node.virtual     = true
          priority.session = 0
          audio.position   = [ FL FR ]
        }}
        playback.props = {{
          node.name      = "{SPATIAL_PLAYBACK}"
          target.object  = {target}
          node.passive   = true
          audio.position = [ FL FR ]
        }}
      }}
    }}"#
    );
    inject_filter_chain_module(base_conf, &module)
}

/// Generates native PipeWire UM3406GA OEM Speaker tuning filter-chain config
/// (OEM FIR convolver + ALC294 corrective PEQ + 2.5 kHz vocal clarity + 8-band speaker excursion regulator + loudness-balanced limiter).
pub fn build_speaker_oem_filter_conf(
    base_conf: &str,
    oem_irs_path: &str,
    target_sink: &str,
) -> DomainResult<String> {
    let irs = escape_json_string(oem_irs_path);
    let target = escape_json_string(target_sink);
    let module = format!(
        r#"
    {{ name = libpipewire-module-filter-chain
      args = {{
        node.description = "Blueprint Speaker OEM (UM3406GA)"
        media.name       = "Blueprint Speaker OEM"
        audio.rate       = 48000
        audio.channels   = 2
        audio.position   = [ FL FR ]
        filter.graph = {{
          nodes = [
            {{ type = builtin label = convolver name = conv_l config = {{ filename = {irs} channel = 0 gain = 1.0 }} }}
            {{ type = builtin label = convolver name = conv_r config = {{ filename = {irs} channel = 1 gain = 1.0 }} }}
            {{ type = lv2 name = peq plugin = "http://lsp-plug.in/plugins/lv2/para_equalizer_x16_lr"
               control = {{
                 mode = 0 g_in = 1.0 g_out = 0.70794578
                 ftl_0 = 2 fml_0 = 0 sl_0 = 0 fl_0 = 70 gl_0 = 1 ql_0 = 0.707 wl_0 = 4 xml_0 = 0 xsl_0 = 0
                 ftr_0 = 2 fmr_0 = 0 sr_0 = 0 fr_0 = 70 gr_0 = 1 qr_0 = 0.707 wr_0 = 4 xmr_0 = 0 xsr_0 = 0
                 ftl_1 = 5 fml_1 = 0 sl_1 = 0 fl_1 = 430 gl_1 = 1.584893192 ql_1 = 0.5893 wl_1 = 4 xml_1 = 0 xsl_1 = 0
                 ftr_1 = 5 fmr_1 = 0 sr_1 = 0 fr_1 = 430 gr_1 = 1.584893192 qr_1 = 0.5893 wr_1 = 4 xmr_1 = 0 xsr_1 = 0
                 ftl_2 = 3 fml_2 = 0 sl_2 = 0 fl_2 = 10000 gl_2 = 1.584893192 ql_2 = 0.7071 wl_2 = 4 xml_2 = 0 xsl_2 = 0
                 ftr_2 = 3 fmr_2 = 0 sr_2 = 0 fr_2 = 10000 gr_2 = 1.258925412 qr_2 = 0.7071 wr_2 = 4 xmr_2 = 0 xsr_2 = 0
                 ftl_3 = 1 fml_3 = 0 sl_3 = 0 fl_3 = 534 gl_3 = 0.446683592 ql_3 = 1.9 wl_3 = 4 xml_3 = 0 xsl_3 = 0
                 ftr_3 = 1 fmr_3 = 0 sr_3 = 0 fr_3 = 534 gr_3 = 0.446683592 qr_3 = 1.9 wr_3 = 4 xmr_3 = 0 xsr_3 = 0
               }} }}
            {{ type = lv2 name = dialog plugin = "http://lsp-plug.in/plugins/lv2/para_equalizer_x16_lr"
               control = {{
                 mode = 0 g_in = 1.0 g_out = 1.0
                 ftl_0 = 1 fml_0 = 0 sl_0 = 0 fl_0 = 2500 gl_0 = 1.258925412 ql_0 = 0.7 wl_0 = 4 xml_0 = 0 xsl_0 = 0
                 ftr_0 = 1 fmr_0 = 0 sr_0 = 0 fr_0 = 2500 gr_0 = 1.258925412 qr_0 = 0.7 wr_0 = 4 xmr_0 = 0 xsr_0 = 0
               }} }}
            {{ type = lv2 name = reg plugin = "http://lsp-plug.in/plugins/lv2/mb_compressor_stereo"
               control = {{
                 mode = 1 g_in = 1.479108388 g_out = 1.15 g_dry = 9.988493699e-05 g_wet = 1 envb = 0
                 ce_0 = 0 al_0 = 1 at_0 = 1 rrl_0 = 9.988493699e-05 rt_0 = 50 cr_0 = 100 kn_0 = 0.5956621435 mk_0 = 1
                 cbe_1 = 1 sf_1 = 81.4 ce_1 = 1 al_1 = 0.2718785844 at_1 = 1 rrl_1 = 9.988493699e-05 rt_1 = 50 cr_1 = 100 kn_1 = 0.5956621435 mk_1 = 1
                 cbe_2 = 1 sf_2 = 181.6 ce_2 = 1 al_2 = 0.143301257 at_2 = 1 rrl_2 = 9.988493699e-05 rt_2 = 50 cr_2 = 100 kn_2 = 0.5956621435 mk_2 = 1
                 cbe_3 = 1 sf_3 = 277 ce_3 = 1 al_3 = 0.045 at_3 = 1 rrl_3 = 9.988493699e-05 rt_3 = 50 cr_3 = 100 kn_3 = 0.5956621435 mk_3 = 1
                 cbe_4 = 1 sf_4 = 392.2 ce_4 = 1 al_4 = 0.040 at_4 = 1 rrl_4 = 9.988493699e-05 rt_4 = 50 cr_4 = 100 kn_4 = 0.5956621435 mk_4 = 1
                 cbe_5 = 1 sf_5 = 554.7 ce_5 = 1 al_5 = 0.085 at_5 = 1 rrl_5 = 9.988493699e-05 rt_5 = 50 cr_5 = 100 kn_5 = 0.5956621435 mk_5 = 1
                 cbe_6 = 1 sf_6 = 744.1 ce_6 = 1 al_6 = 0.6683439176 at_6 = 1 rrl_6 = 9.988493699e-05 rt_6 = 50 cr_6 = 100 kn_6 = 0.5956621435 mk_6 = 1
                 cbe_7 = 1 sf_7 = 932.8 ce_7 = 0 al_7 = 1 at_7 = 1 rrl_7 = 9.988493699e-05 rt_7 = 50 cr_7 = 100 kn_7 = 0.5956621435 mk_7 = 1
               }} }}
            {{ type = lv2 name = limiter plugin = "http://lsp-plug.in/plugins/lv2/limiter_stereo"
               control = {{ mode = 0 g_in = 1.15 g_out = 1.0 th = 0.8912509381 lk = 1.0 at = 1.0 rt = 5.0 slink = 100.0 alr = 1 boost = 0 }} }}
          ]
          links = [
            {{ output = "conv_l:Out"  input = "peq:in_l" }}
            {{ output = "conv_r:Out"  input = "peq:in_r" }}
            {{ output = "peq:out_l"   input = "dialog:in_l" }}
            {{ output = "peq:out_r"   input = "dialog:in_r" }}
            {{ output = "dialog:out_l" input = "reg:in_l" }}
            {{ output = "dialog:out_r" input = "reg:in_r" }}
            {{ output = "reg:out_l"   input = "limiter:in_l" }}
            {{ output = "reg:out_r"   input = "limiter:in_r" }}
          ]
          inputs  = [ "conv_l:In" "conv_r:In" ]
          outputs = [ "limiter:out_l" "limiter:out_r" ]
        }}
        capture.props = {{
          node.name        = "{SPEAKER_OEM_SINK}"
          node.description = "Blueprint Speaker OEM (UM3406GA)"
          media.class      = Audio/Sink
          node.virtual     = true
          priority.session = 0
          audio.position   = [ FL FR ]
        }}
        playback.props = {{
          node.name      = "{SPEAKER_OEM_PLAYBACK}"
          target.object  = {target}
          node.passive   = true
          audio.position = [ FL FR ]
        }}
      }}
    }}"#
    );
    inject_filter_chain_module(base_conf, &module)
}

pub const DEEPFILTER_LADSPA_PATH: &str = "/usr/lib/ladspa/libdeep_filter_ladspa.so";

/// Generates native PipeWire Mic AI noise-cancellation filter-chain config.
/// Prefers DeepFilterNet3 (`libdeep_filter_ladspa.so`, full-band 48 kHz complex deep filtering)
/// when installed, with RNNoise stereo fallback if absent.
pub fn build_mic_ai_filter_conf(
    base_conf: &str,
    preset: MicPreset,
    target_source: &str,
) -> DomainResult<String> {
    build_mic_ai_filter_conf_with_backend(base_conf, preset, target_source, true)
}

pub fn build_mic_ai_filter_conf_with_backend(
    base_conf: &str,
    preset: MicPreset,
    target_source: &str,
    use_deepfilter: bool,
) -> DomainResult<String> {
    let target = escape_json_string(target_source);
    let module = if use_deepfilter {
        let (pre_gain, atten_limit, post_beta) = match preset {
            MicPreset::Natural | MicPreset::Raw => (1.60, 45.0, 0.02),
            MicPreset::Strong => (1.45, 100.0, 0.03),
        };
        format!(
            r#"
    {{ name = libpipewire-module-filter-chain
      args = {{
        node.description = "Blueprint Mic AI (DeepFilterNet3 {preset_name})"
        media.name       = "Blueprint Mic AI"
        audio.rate       = 48000
        audio.channels   = 2
        audio.position   = [ FL FR ]
        filter.graph = {{
          nodes = [
            {{ type = builtin label = bq_highpass name = hpf_l control = {{ "Freq" = 75.0 "Q" = 0.707 "Gain" = 0.0 }} }}
            {{ type = builtin label = bq_highpass name = hpf_r control = {{ "Freq" = 75.0 "Q" = 0.707 "Gain" = 0.0 }} }}
            {{ type = builtin label = mixer name = pre_l control = {{ "Gain 1" = {pre_gain:.2} }} }}
            {{ type = builtin label = mixer name = pre_r control = {{ "Gain 1" = {pre_gain:.2} }} }}
            {{ type = ladspa name = deepfilter plugin = "{DEEPFILTER_LADSPA_PATH}" label = deep_filter_stereo
               control = {{
                 "Attenuation Limit (dB)" = {atten_limit:.1}
                 "Post Filter Beta" = {post_beta:.2}
               }} }}
            {{ type = lv2 name = limiter plugin = "http://lsp-plug.in/plugins/lv2/limiter_stereo"
               control = {{ mode = 0 g_in = 1.0 g_out = 1.0 th = 0.8912509381 lk = 1.0 at = 1.0 rt = 10.0 slink = 100.0 alr = 1 boost = 0 }} }}
          ]
          links = [
            {{ output = "hpf_l:Out"              input = "pre_l:In 1" }}
            {{ output = "hpf_r:Out"              input = "pre_r:In 1" }}
            {{ output = "pre_l:Out"              input = "deepfilter:Audio In L" }}
            {{ output = "pre_r:Out"              input = "deepfilter:Audio In R" }}
            {{ output = "deepfilter:Audio Out L" input = "limiter:in_l" }}
            {{ output = "deepfilter:Audio Out R" input = "limiter:in_r" }}
          ]
          inputs  = [ "hpf_l:In" "hpf_r:In" ]
          outputs = [ "limiter:out_l" "limiter:out_r" ]
        }}
        capture.props = {{
          node.name      = "{MIC_AI_CAPTURE}"
          target.object  = {target}
          node.passive   = true
          audio.position = [ FL FR ]
        }}
        playback.props = {{
          node.name        = "{MIC_AI_SOURCE}"
          node.description = "Blueprint Mic AI (DeepFilterNet3 {preset_name})"
          media.class      = Audio/Source
          node.virtual     = true
          priority.session = 0
          audio.position   = [ FL FR ]
        }}
      }}
    }}"#,
            preset_name = preset.as_str(),
        )
    } else {
        let (pre_gain, vad_thres, vad_grace, retro_grace, dry_mix) = match preset {
            MicPreset::Natural | MicPreset::Raw => (1.50, 0.0, 200.0, 20.0, 0.25),
            MicPreset::Strong => (1.40, 35.0, 250.0, 30.0, 0.08),
        };
        format!(
            r#"
    {{ name = libpipewire-module-filter-chain
      args = {{
        node.description = "Blueprint Mic AI (HPF 80Hz + RNNoise {preset_name})"
        media.name       = "Blueprint Mic AI"
        audio.rate       = 48000
        audio.channels   = 2
        audio.position   = [ FL FR ]
        filter.graph = {{
          nodes = [
            {{ type = builtin label = bq_highpass name = hpf_l control = {{ "Freq" = 80.0 "Q" = 0.707 "Gain" = 0.0 }} }}
            {{ type = builtin label = bq_highpass name = hpf_r control = {{ "Freq" = 80.0 "Q" = 0.707 "Gain" = 0.0 }} }}
            {{ type = builtin label = mixer name = pre_l control = {{ "Gain 1" = {pre_gain:.2} }} }}
            {{ type = builtin label = mixer name = pre_r control = {{ "Gain 1" = {pre_gain:.2} }} }}
            {{ type = ladspa name = rnnoise plugin = "librnnoise_ladspa" label = noise_suppressor_stereo
               control = {{
                 "VAD Threshold (%)" = {vad_thres:.1}
                 "VAD Grace Period (ms)" = {vad_grace:.1}
                 "Retroactive VAD Grace (ms)" = {retro_grace:.1}
                 "Dry Mix" = {dry_mix:.2}
               }} }}
            {{ type = builtin label = bq_peaking name = voice_l control = {{ "Freq" = 3000.0 "Q" = 1.0 "Gain" = 1.5 }} }}
            {{ type = builtin label = bq_peaking name = voice_r control = {{ "Freq" = 3000.0 "Q" = 1.0 "Gain" = 1.5 }} }}
            {{ type = lv2 name = limiter plugin = "http://lsp-plug.in/plugins/lv2/limiter_stereo"
               control = {{ mode = 0 g_in = 1.0 g_out = 1.0 th = 0.8912509381 lk = 1.0 at = 1.0 rt = 10.0 slink = 100.0 alr = 1 boost = 0 }} }}
          ]
          links = [
            {{ output = "hpf_l:Out"          input = "pre_l:In 1" }}
            {{ output = "hpf_r:Out"          input = "pre_r:In 1" }}
            {{ output = "pre_l:Out"          input = "rnnoise:Input (L)" }}
            {{ output = "pre_r:Out"          input = "rnnoise:Input (R)" }}
            {{ output = "rnnoise:Output (L)" input = "voice_l:In" }}
            {{ output = "rnnoise:Output (R)" input = "voice_r:In" }}
            {{ output = "voice_l:Out"        input = "limiter:in_l" }}
            {{ output = "voice_r:Out"        input = "limiter:in_r" }}
          ]
          inputs  = [ "hpf_l:In" "hpf_r:In" ]
          outputs = [ "limiter:out_l" "limiter:out_r" ]
        }}
        capture.props = {{
          node.name      = "{MIC_AI_CAPTURE}"
          target.object  = {target}
          node.passive   = true
          audio.position = [ FL FR ]
        }}
        playback.props = {{
          node.name        = "{MIC_AI_SOURCE}"
          node.description = "Blueprint Mic AI (RNNoise {preset_name})"
          media.class      = Audio/Source
          node.virtual     = true
          priority.session = 0
          audio.position   = [ FL FR ]
        }}
      }}
    }}"#,
            preset_name = preset.as_str(),
        )
    };
    inject_filter_chain_module(base_conf, &module)
}

/// Generates native PipeWire received-voice ANC (`ai speaker on`) filter-chain config.
/// Prefers DeepFilterNet3 (`deep_filter_stereo`, 48 kHz) when installed, with RNNoise fallback.
pub fn build_speaker_anc_filter_conf(
    base_conf: &str,
    target_sink: &str,
) -> DomainResult<String> {
    build_speaker_anc_filter_conf_with_backend(base_conf, target_sink, true)
}

pub fn build_speaker_anc_filter_conf_with_backend(
    base_conf: &str,
    target_sink: &str,
    use_deepfilter: bool,
) -> DomainResult<String> {
    let target = escape_json_string(target_sink);
    let module = if use_deepfilter {
        format!(
            r#"
    {{ name = libpipewire-module-filter-chain
      args = {{
        node.description = "Blueprint Speaker ANC (DeepFilterNet3)"
        media.name       = "Blueprint Speaker ANC"
        audio.rate       = 48000
        audio.channels   = 2
        audio.position   = [ FL FR ]
        filter.graph = {{
          nodes = [
            {{ type = ladspa name = deepfilter plugin = "{DEEPFILTER_LADSPA_PATH}" label = deep_filter_stereo
               control = {{
                 "Attenuation Limit (dB)" = 60.0
                 "Post Filter Beta" = 0.02
               }} }}
            {{ type = lv2 name = limiter plugin = "http://lsp-plug.in/plugins/lv2/limiter_stereo"
               control = {{ mode = 0 g_in = 1.0 g_out = 1.0 th = 0.8912509381 lk = 1.0 at = 1.0 rt = 5.0 slink = 100.0 alr = 1 boost = 0 }} }}
          ]
          links = [
            {{ output = "deepfilter:Audio Out L" input = "limiter:in_l" }}
            {{ output = "deepfilter:Audio Out R" input = "limiter:in_r" }}
          ]
          inputs  = [ "deepfilter:Audio In L" "deepfilter:Audio In R" ]
          outputs = [ "limiter:out_l" "limiter:out_r" ]
        }}
        capture.props = {{
          node.name        = "{SPEAKER_ANC_SINK}"
          node.description = "Blueprint Speaker ANC (DeepFilterNet3)"
          media.class      = Audio/Sink
          node.virtual     = true
          priority.session = 0
          audio.position   = [ FL FR ]
        }}
        playback.props = {{
          node.name      = "{SPEAKER_ANC_PLAYBACK}"
          target.object  = {target}
          node.passive   = true
          audio.position = [ FL FR ]
        }}
      }}
    }}"#
        )
    } else {
        format!(
            r#"
    {{ name = libpipewire-module-filter-chain
      args = {{
        node.description = "Blueprint Speaker ANC (Suara Lawan)"
        media.name       = "Blueprint Speaker ANC"
        audio.rate       = 48000
        audio.channels   = 2
        audio.position   = [ FL FR ]
        filter.graph = {{
          nodes = [
            {{ type = ladspa name = rnnoise plugin = "librnnoise_ladspa" label = noise_suppressor_stereo
               control = {{
                 "VAD Threshold (%)" = 0.0
                 "VAD Grace Period (ms)" = 150.0
                 "Retroactive VAD Grace (ms)" = 0.0
                 "Dry Mix" = 0.25
               }} }}
            {{ type = lv2 name = limiter plugin = "http://lsp-plug.in/plugins/lv2/limiter_stereo"
               control = {{ mode = 0 g_in = 1.0 g_out = 1.0 th = 0.8912509381 lk = 1.0 at = 1.0 rt = 5.0 slink = 100.0 alr = 1 boost = 0 }} }}
          ]
          links = [
            {{ output = "rnnoise:Output (L)" input = "limiter:in_l" }}
            {{ output = "rnnoise:Output (R)" input = "limiter:in_r" }}
          ]
          inputs  = [ "rnnoise:Input (L)" "rnnoise:Input (R)" ]
          outputs = [ "limiter:out_l" "limiter:out_r" ]
        }}
        capture.props = {{
          node.name        = "{SPEAKER_ANC_SINK}"
          node.description = "Blueprint Speaker ANC (Suara Lawan)"
          media.class      = Audio/Sink
          node.virtual     = true
          priority.session = 0
          audio.position   = [ FL FR ]
        }}
        playback.props = {{
          node.name      = "{SPEAKER_ANC_PLAYBACK}"
          target.object  = {target}
          node.passive   = true
          audio.position = [ FL FR ]
        }}
      }}
    }}"#
        )
    };
    inject_filter_chain_module(base_conf, &module)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaAction {
    Help,
    Status,
    Watch,
    Daemon,
    Auto,
    Refresh,
    TestDsp,
}

pub fn parse_media_args(args: &[String]) -> DomainResult<MediaAction> {
    let strs: Vec<&str> = args.iter().map(String::as_str).collect();
    match strs.as_slice() {
        [] | ["status"] => Ok(MediaAction::Status),
        ["-h"] | ["--help"] | ["help"] => Ok(MediaAction::Help),
        ["watch"] => Ok(MediaAction::Watch),
        ["daemon"] => Ok(MediaAction::Daemon),
        ["auto"] => Ok(MediaAction::Auto),
        ["refresh"] => Ok(MediaAction::Refresh),
        ["test-dsp"] | ["verify"] => Ok(MediaAction::TestDsp),
        _ => Err(DomainError::InvalidArgument(format!(
            "media: subcommand tidak dikenal `{}` (gunakan status|watch|auto|refresh|test-dsp|daemon|help)",
            args.join(" ")
        ))),
    }
}

pub const MEDIA_HELP: &str = "\
Usage: media [status | watch | auto | refresh | test-dsp | daemon]
Otak media cerdas 100% Rust (Audio + Mic + Kamera):
  media status    Tampilkan perangkat aktif (Speaker/Jack/Bluetooth/RAW), konteks app,
                  routing per-stream, status DSP & RAM, dan status Kamera AI.
  media watch     Monitor real-time tiap 1 detik (ideal untuk uji 1-per-1; Ctrl+C keluar).
  media auto      Reset semua override manual kembali ke mode otomatis cerdas.
  media refresh   Pindai ulang perangkat/stream PipeWire sekarang juga.
  media test-dsp  Validasi hash IR KEMAR/OEM, plugin RNNoise/LSP, dan config PipeWire.

Aturan otomatis:
  • Musik/Video (Spotify, YouTube, mpv):
      Jack 3.5mm & Bluetooth A2DP → Spatial AI (MIT KEMAR ±30°, loudness seimbang)
      Speaker laptop UM3406GA     → OEM Tuning (Dynamic/Balanced, loudness seimbang)
      HDMI / USB / device asing   → RAW (netral, tanpa EQ speaker)
  • Telepon/Meeting (Zoom/Meet/WA/Discord/Telegram):
      Output suara lawan → RAW (Spatial otomatis dilepas)
      Mic sendiri        → Mic AI ON (HPF 80Hz + RNNoise natural)
  • Tabrakan Spotify + Telepon bersamaan:
      Dipisah per-stream (Spotify tetap Spatial/OEM, Telepon tetap RAW)!
  • OBS & aplikasi rekaman → RAW default (bisa override manual lewat shortcut Copilot).
  • Kamera AI → RAW default; Blur/Framing/Eye Contact aktif hanya lewat toggle manual.
  • Hemat RAM: saat idle, worker PipeWire DSP berhenti otomatis (0 MiB DSP RAM).\n";

pub const AUDIO_HELP: &str = "\
Usage: audio [status | auto | on | ai | flat | raw | off]
       audio spatial [on | off | auto]
       audio speaker [on | off | auto]
       audio refresh | gui | help

Engine DSP utama: Rust blueprint-media + PipeWire filter-chain native (hemat RAM saat idle).
  audio status          Lihat perangkat (Speaker/Jack/BT/RAW), konteks, dan routing aktif
  audio auto            Kembali ke mode otomatis cerdas (hapus override manual)
  audio on / ai         Paksa tuning/Spatial aktif untuk perangkat sekarang (--lock untuk permanen)
  audio flat / raw      Paksa suara mentah RAW (--lock untuk permanen)
  audio spatial on|off  Override Spatial AI KEMAR (auto untuk otomatis lagi)
  audio speaker on|off  Override OEM Tuning speaker laptop (auto untuk otomatis lagi)
  audio refresh         Pindai ulang endpoint & stream aktif
  audio gui             Buka EasyEffects GUI manual (opsional, bukan daemon utama)
Kontrol mic/ANC percakapan: mic help / ai help. Monitor live: media watch.\n";
