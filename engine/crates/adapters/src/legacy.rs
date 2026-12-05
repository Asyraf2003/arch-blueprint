use std::path::PathBuf;

use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{CommandInvocation, CommandOutput, CommandRunner, DomainAdapter, FileSystem};

/// Hexagonal bridge adapter: delegates a domain command to the existing
/// live/canonical script under `desired/host/zenbook/bin` (or `~/bin`) while
/// that domain is being migrated to native Rust.
pub struct LegacyScriptAdapter<R: CommandRunner, F: FileSystem> {
    domain: DomainId,
    runner: R,
    fs: F,
    bin_dirs: Vec<PathBuf>,
}

impl<R: CommandRunner, F: FileSystem> LegacyScriptAdapter<R, F> {
    pub fn new(domain: DomainId, runner: R, fs: F, bin_dirs: Vec<PathBuf>) -> Self {
        Self {
            domain,
            runner,
            fs,
            bin_dirs,
        }
    }

    fn resolve_script(&self, command: &str) -> Option<PathBuf> {
        for dir in &self.bin_dirs {
            let candidate = dir.join(command);
            if self.fs.exists(&candidate) {
                return Some(candidate);
            }
        }
        None
    }
}

impl<R: CommandRunner, F: FileSystem> DomainAdapter for LegacyScriptAdapter<R, F> {
    fn domain(&self) -> DomainId {
        self.domain
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Legacy
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        let total = self.domain.commands().len();
        let present = self
            .domain
            .commands()
            .iter()
            .filter(|cmd| self.resolve_script(cmd).is_some())
            .count();
        Ok(DomainStatus {
            domain: self.domain,
            mode: AdapterMode::Legacy,
            healthy: present > 0,
            summary: format!("legacy bridge ({present}/{total} scripts available)"),
        })
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        let Some(script) = self.resolve_script(&invocation.command) else {
            return Err(DomainError::NotFound(format!(
                "legacy script `{}` not found for domain `{}`",
                invocation.command, self.domain
            )));
        };
        let script_str = script.to_string_lossy().into_owned();
        let arg_refs: Vec<&str> = invocation.args.iter().map(String::as_str).collect();
        let code = self.runner.run_interactive(&script_str, &arg_refs)?;
        Ok(CommandOutput::from_code(code))
    }
}
