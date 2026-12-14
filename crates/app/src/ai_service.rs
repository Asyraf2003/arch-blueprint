use std::sync::Arc;

use blueprint_domain::ai::{
    parse_ai_launcher_args, AiApp, AiLauncherAction, AI_LAUNCHER_HELP, PC_HEALTH_HELP, PC_HELP,
    SHORTCUT_HELP,
};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{AiPort, CommandInvocation, CommandOutput, DomainAdapter};

pub struct NativeAiAdapter {
    ai: Arc<dyn AiPort>,
}

impl NativeAiAdapter {
    pub fn new(ai: Arc<dyn AiPort>) -> Self {
        Self { ai }
    }

    fn run_ai_launcher(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_ai_launcher_args(args)? {
            AiLauncherAction::Help => Ok(CommandOutput::ok(AI_LAUNCHER_HELP)),
            AiLauncherAction::Check => {
                let mut out = String::new();
                for app in AiApp::ALL {
                    let state = if self.ai.resolve_ai_app(app).is_some() {
                        "READY"
                    } else {
                        "MISSING"
                    };
                    out.push_str(&format!("{}={state}\n", app.name()));
                }
                Ok(CommandOutput::ok(out))
            }
            AiLauncherAction::Interactive => {
                Ok(CommandOutput::from_code(self.ai.launch_ai_menu()?))
            }
        }
    }
}

impl DomainAdapter for NativeAiAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Ai
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        let ready_apps = AiApp::ALL
            .iter()
            .filter(|&&a| self.ai.resolve_ai_app(a).is_some())
            .count();
        match self.ai.read_pc_mode() {
            Ok(mode) => Ok(DomainStatus {
                domain: DomainId::Ai,
                mode: AdapterMode::Native,
                healthy: true,
                summary: format!(
                    "native Rust (PC_MODE={}, AI apps ready {ready_apps}/{})",
                    mode.as_str(),
                    AiApp::ALL.len()
                ),
            }),
            Err(err) => Ok(DomainStatus {
                domain: DomainId::Ai,
                mode: AdapterMode::Native,
                healthy: false,
                summary: format!("native Rust (pc-mode error: {err})"),
            }),
        }
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        match invocation.command.as_str() {
            "ai-launcher" => self.run_ai_launcher(&invocation.args),
            "app-lifecycle" => Ok(CommandOutput::from_code(
                self.ai.run_app_lifecycle(&invocation.args)?,
            )),
            "pc" => {
                if matches!(
                    invocation.args.first().map(String::as_str),
                    Some("-h" | "--help" | "help")
                ) {
                    return Ok(CommandOutput::ok(PC_HELP));
                }
                Ok(CommandOutput::ok(
                    self.ai.run_pc_subcommand(&invocation.args)?,
                ))
            }
            "pc-health" => {
                if matches!(
                    invocation.args.first().map(String::as_str),
                    Some("-h" | "--help" | "help")
                ) {
                    return Ok(CommandOutput::ok(PC_HEALTH_HELP));
                }
                Ok(CommandOutput::ok(self.ai.run_pc_health()?))
            }
            "zenbook-shortcut" => {
                if matches!(
                    invocation.args.first().map(String::as_str),
                    None | Some("-h" | "--help" | "help")
                ) {
                    return Ok(CommandOutput::ok(SHORTCUT_HELP));
                }
                Ok(CommandOutput::ok(self.ai.run_shortcut(&invocation.args)?))
            }
            "ai" => Ok(CommandOutput::ok(
                self.ai.run_ai_feature(&invocation.args)?,
            )),
            "ocr" => Ok(CommandOutput::ok(self.ai.run_ocr(&invocation.args)?)),
            "copilot-mode-watch" => Ok(CommandOutput::ok(
                self.ai.run_copilot_watch(&invocation.args)?,
            )),
            "emoji-sticky" | "emoji-picker" => Ok(CommandOutput::from_code(
                self.ai.run_emoji(&invocation.args)?,
            )),
            "zenbook-captions" => Ok(CommandOutput::ok(
                self.ai.run_captions(&invocation.args)?,
            )),
            "zenbook-camera" => Ok(CommandOutput::ok(
                self.ai.run_camera(&invocation.args)?,
            )),
            "ai-profile" => Ok(CommandOutput::ok(
                self.ai.run_ai_profile(&invocation.args)?,
            )),
            "codex" | "claude" | "agy" | "gpt" | "chatgpt" | "claude-desktop"
            | "antigravity" | "traycer" | "qwen" => Ok(CommandOutput::from_code(
                self.ai.run_ai_tool(&invocation.command, &invocation.args)?,
            )),
            other => Err(DomainError::NotFound(format!(
                "ai: unknown command `{other}`"
            ))),
        }
    }
}
