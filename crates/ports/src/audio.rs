use blueprint_domain::audio::{AudioEndpoint, MicAiMode};
use blueprint_domain::DomainResult;

pub trait AudioPort: Send + Sync {
    fn get_volume(&self, endpoint: AudioEndpoint) -> DomainResult<String>;
    fn set_mute(&self, endpoint: AudioEndpoint, muted: bool) -> DomainResult<()>;
    fn set_volume_percent(&self, endpoint: AudioEndpoint, percent: u8) -> DomainResult<()>;
    fn sync_ai_mic_mute(&self, muted: bool) -> DomainResult<()>;
    fn set_mic_ai(&self, mode: MicAiMode) -> DomainResult<String>;
    fn toggle_mic_ai(&self) -> DomainResult<String>;
    fn dsp_control(&self, args: &[String]) -> DomainResult<String>;
    fn media_control(&self, args: &[String]) -> DomainResult<String>;
    fn run_osd(&self, kind: &str, op: &str) -> DomainResult<String>;
}
