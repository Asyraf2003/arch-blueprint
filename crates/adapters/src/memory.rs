use std::collections::BTreeMap;
use std::sync::Mutex;

use blueprint_domain::{AdapterMode, DomainId, DomainResult, LogEvent};
use blueprint_ports::{LogPort, OpenboxConfigPort, OpenboxSnapshot, SwitchConfigPort, SwitchMap};

pub struct InMemoryOpenboxAdapter {
    snapshot: OpenboxSnapshot,
}

impl InMemoryOpenboxAdapter {
    pub fn new(snapshot: OpenboxSnapshot) -> Self {
        Self { snapshot }
    }
}

impl OpenboxConfigPort for InMemoryOpenboxAdapter {
    fn load_snapshot(&self) -> DomainResult<OpenboxSnapshot> {
        Ok(self.snapshot.clone())
    }
}

#[derive(Default)]
pub struct InMemorySwitchConfig {
    modes: Mutex<SwitchMap>,
}

impl InMemorySwitchConfig {
    pub fn with_modes(modes: BTreeMap<DomainId, AdapterMode>) -> Self {
        Self {
            modes: Mutex::new(modes),
        }
    }
}

impl SwitchConfigPort for InMemorySwitchConfig {
    fn load_modes(&self) -> DomainResult<SwitchMap> {
        Ok(self.modes.lock().expect("switch lock").clone())
    }

    fn save_mode(&self, domain: DomainId, mode: AdapterMode) -> DomainResult<()> {
        self.modes.lock().expect("switch lock").insert(domain, mode);
        Ok(())
    }
}

#[derive(Default)]
pub struct InMemoryLogAdapter {
    lines: Mutex<Vec<String>>,
}

impl LogPort for InMemoryLogAdapter {
    fn record(&self, event: &LogEvent) {
        self.lines
            .lock()
            .expect("log lock")
            .push(event.format_line());
    }

    fn tail(&self, max_lines: usize) -> DomainResult<Vec<String>> {
        let guard = self.lines.lock().expect("log lock");
        let start = guard.len().saturating_sub(max_lines);
        Ok(guard[start..].to_vec())
    }

    fn location(&self) -> String {
        "memory://engine.log".to_string()
    }
}
