use std::collections::BTreeMap;
use std::sync::Arc;

use blueprint_domain::{
    AdapterMode, Capability, DomainError, DomainId, DomainResult, DomainStatus, LogEvent, LogLevel,
};
use blueprint_ports::{CommandInvocation, CommandOutput, DomainAdapter, LogPort, SwitchConfigPort};

struct DomainSlot {
    native: Option<Arc<dyn DomainAdapter>>,
    legacy: Option<Arc<dyn DomainAdapter>>,
    experimental: Option<Arc<dyn DomainAdapter>>,
}

impl DomainSlot {
    fn new() -> Self {
        Self {
            native: None,
            legacy: None,
            experimental: None,
        }
    }

    fn get(&self, mode: AdapterMode) -> Option<&Arc<dyn DomainAdapter>> {
        match mode {
            AdapterMode::Native => self.native.as_ref(),
            AdapterMode::Legacy => self.legacy.as_ref(),
            AdapterMode::Experimental => self.experimental.as_ref(),
        }
    }
}

pub struct BlueprintEngine {
    slots: BTreeMap<DomainId, DomainSlot>,
    switches: Arc<dyn SwitchConfigPort>,
    logger: Arc<dyn LogPort>,
}

impl BlueprintEngine {
    pub fn new(switches: Arc<dyn SwitchConfigPort>, logger: Arc<dyn LogPort>) -> Self {
        let mut slots = BTreeMap::new();
        for &domain in DomainId::ALL {
            slots.insert(domain, DomainSlot::new());
        }
        Self {
            slots,
            switches,
            logger,
        }
    }

    pub fn log_location(&self) -> String {
        self.logger.location()
    }

    pub fn read_logs(&self, max_lines: usize) -> DomainResult<Vec<String>> {
        self.logger.tail(max_lines)
    }

    pub fn register(&mut self, adapter: Arc<dyn DomainAdapter>) {
        let domain = adapter.domain();
        let mode = adapter.mode();
        let slot = self.slots.entry(domain).or_insert_with(DomainSlot::new);
        match mode {
            AdapterMode::Native => slot.native = Some(adapter),
            AdapterMode::Legacy => slot.legacy = Some(adapter),
            AdapterMode::Experimental => slot.experimental = Some(adapter),
        }
    }

    pub fn active_mode(&self, domain: DomainId) -> DomainResult<AdapterMode> {
        let configured = self.switches.load_modes()?;
        if let Some(&mode) = configured.get(&domain) {
            return Ok(mode);
        }
        let slot = self.slots.get(&domain);
        if slot.and_then(|s| s.native.as_ref()).is_some() {
            Ok(AdapterMode::Native)
        } else {
            Ok(AdapterMode::Legacy)
        }
    }

    pub fn switch_mode(&self, domain: DomainId, mode: AdapterMode) -> DomainResult<()> {
        let slot = self
            .slots
            .get(&domain)
            .ok_or_else(|| DomainError::NotFound(format!("unknown domain `{domain}`")))?;
        if slot.get(mode).is_none() {
            let err = DomainError::Unsupported(format!(
                "domain `{domain}` does not have a `{mode}` adapter registered yet"
            ));
            self.logger.record(&LogEvent::now(
                LogLevel::Warn,
                domain.as_str(),
                "switch",
                err.to_string(),
            ));
            return Err(err);
        }
        self.switches.save_mode(domain, mode)?;
        self.logger.record(&LogEvent::now(
            LogLevel::Info,
            domain.as_str(),
            "switch",
            format!("switched adapter mode to {mode}"),
        ));
        Ok(())
    }

    pub fn capabilities(&self) -> DomainResult<Vec<Capability>> {
        let mut out = Vec::with_capacity(DomainId::ALL.len());
        for &domain in DomainId::ALL {
            let mode = self.active_mode(domain)?;
            let native_ready = self
                .slots
                .get(&domain)
                .and_then(|s| s.native.as_ref())
                .is_some();
            out.push(Capability {
                domain,
                mode,
                native_ready,
                commands: domain.commands(),
            });
        }
        Ok(out)
    }

    pub fn status_all(&self) -> DomainResult<Vec<DomainStatus>> {
        let mut out = Vec::with_capacity(DomainId::ALL.len());
        for &domain in DomainId::ALL {
            let mode = self.active_mode(domain)?;
            let adapter = self.resolve_adapter(domain, mode)?;
            out.push(adapter.status()?);
        }
        Ok(out)
    }

    pub fn dispatch(&self, command: &str, args: Vec<String>) -> DomainResult<CommandOutput> {
        let Some(domain) = DomainId::parse(command) else {
            let err = DomainError::NotFound(format!("unknown blueprint command `{command}`"));
            self.logger.record(&LogEvent::now(
                LogLevel::Error,
                "router",
                command,
                err.to_string(),
            ));
            return Err(err);
        };
        let mode = self.active_mode(domain)?;
        let adapter = self.resolve_adapter(domain, mode)?;
        match adapter.execute(&CommandInvocation {
            command: command.to_string(),
            args,
        }) {
            Ok(out) => {
                if out.exit_code != 0 {
                    self.logger.record(&LogEvent::now(
                        LogLevel::Error,
                        domain.as_str(),
                        command,
                        format!(
                            "exit={} stderr={}",
                            out.exit_code,
                            out.stderr.trim()
                        ),
                    ));
                }
                Ok(out)
            }
            Err(err) => {
                self.logger.record(&LogEvent::now(
                    LogLevel::Error,
                    domain.as_str(),
                    command,
                    err.to_string(),
                ));
                Err(err)
            }
        }
    }

    fn resolve_adapter(
        &self,
        domain: DomainId,
        mode: AdapterMode,
    ) -> DomainResult<&Arc<dyn DomainAdapter>> {
        let slot = self
            .slots
            .get(&domain)
            .ok_or_else(|| DomainError::NotFound(format!("unknown domain `{domain}`")))?;
        slot.get(mode).ok_or_else(|| {
            DomainError::Unsupported(format!(
                "domain `{domain}` is set to `{mode}` but no `{mode}` adapter is registered"
            ))
        })
    }
}
