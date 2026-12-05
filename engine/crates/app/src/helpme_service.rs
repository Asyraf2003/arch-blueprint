use std::sync::Arc;

use blueprint_domain::helpme::{build_shortcuts, render_guides, render_shortcuts, HelpmeArea};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{CommandInvocation, CommandOutput, DomainAdapter, OpenboxConfigPort};

pub struct NativeHelpmeAdapter {
    openbox: Arc<dyn OpenboxConfigPort>,
}

impl NativeHelpmeAdapter {
    pub fn new(openbox: Arc<dyn OpenboxConfigPort>) -> Self {
        Self { openbox }
    }

    pub fn render(&self, area: HelpmeArea) -> DomainResult<String> {
        if area == HelpmeArea::Commands {
            return Ok(render_guides());
        }
        let snapshot = self.openbox.load_snapshot()?;
        let entries = build_shortcuts(
            &snapshot.keybinds,
            snapshot.copilot_watch_enabled,
            &snapshot.home_dir,
        );
        let mut out = render_shortcuts(&entries);
        if area == HelpmeArea::All {
            out.push_str(&render_guides());
        }
        Ok(out)
    }
}

impl DomainAdapter for NativeHelpmeAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Helpme
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        match self.openbox.load_snapshot() {
            Ok(snapshot) => {
                let count = build_shortcuts(
                    &snapshot.keybinds,
                    snapshot.copilot_watch_enabled,
                    &snapshot.home_dir,
                )
                .len();
                Ok(DomainStatus {
                    domain: DomainId::Helpme,
                    mode: AdapterMode::Native,
                    healthy: true,
                    summary: format!("native Rust (parsed {count} active shortcuts)"),
                })
            }
            Err(err) => Ok(DomainStatus {
                domain: DomainId::Helpme,
                mode: AdapterMode::Native,
                healthy: false,
                summary: format!("native Rust (openbox config unavailable: {err})"),
            }),
        }
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        let area = match invocation.args.first().map(String::as_str) {
            None => HelpmeArea::All,
            Some("shortcuts") => HelpmeArea::Shortcuts,
            Some("commands") => HelpmeArea::Commands,
            Some("-h" | "--help" | "help") => {
                return Ok(CommandOutput::ok(
                    "usage: helpme [shortcuts|commands]\n\n\
                     Arah ke shortcut aktif dan bantuan tiap perintah. \
                     Penjelasan ada di perintah help masing-masing.\n",
                ));
            }
            Some(other) => {
                return Err(DomainError::InvalidArgument(format!(
                    "helpme: unknown area `{other}` (expected `shortcuts` or `commands`)"
                )));
            }
        };
        Ok(CommandOutput::ok(self.render(area)?))
    }
}
