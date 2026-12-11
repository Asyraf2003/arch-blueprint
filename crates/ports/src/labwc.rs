use blueprint_domain::helpme::RawKeybind;
use blueprint_domain::DomainResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenboxSnapshot {
    pub home_dir: String,
    pub keybinds: Vec<RawKeybind>,
    pub copilot_watch_enabled: bool,
}

pub trait OpenboxConfigPort: Send + Sync {
    fn load_snapshot(&self) -> DomainResult<OpenboxSnapshot>;
}
