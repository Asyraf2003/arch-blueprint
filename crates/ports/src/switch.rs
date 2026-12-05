use std::collections::BTreeMap;

use blueprint_domain::{AdapterMode, DomainId, DomainResult};

pub type SwitchMap = BTreeMap<DomainId, AdapterMode>;

/// Persists operator-selected hexagonal adapter modes per domain.
pub trait SwitchConfigPort: Send + Sync {
    fn load_modes(&self) -> DomainResult<SwitchMap>;
    fn save_mode(&self, domain: DomainId, mode: AdapterMode) -> DomainResult<()>;
}
