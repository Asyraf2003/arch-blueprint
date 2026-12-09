use std::sync::Arc;

use blueprint_domain::security::{
    parse_secure_launch_args, SecureLaunchAction, LOCK_HELP, SECURE_LAUNCH_HELP,
};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{CommandInvocation, CommandOutput, DomainAdapter, SecurityPort};

pub struct NativeSecurityAdapter {
    sec: Arc<dyn SecurityPort>,
}

impl NativeSecurityAdapter {
    pub fn new(sec: Arc<dyn SecurityPort>) -> Self {
        Self { sec }
    }

    fn run_secure_launch(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_secure_launch_args(args)? {
            SecureLaunchAction::Help => Ok(CommandOutput::ok(SECURE_LAUNCH_HELP)),
            SecureLaunchAction::PromptDelegate(_) => Ok(CommandOutput::from_code(
                self.sec.run_inline_password_prompt()?,
            )),
            SecureLaunchAction::Launch(app) => {
                if self.sec.is_guest_user()
                    || self.sec.face_authenticate().unwrap_or(false)
                    || self.sec.password_prompt_fullscreen()?
                {
                    return Ok(CommandOutput::from_code(self.sec.launch_protected_app(app)?));
                }
                Ok(CommandOutput::from_code(1))
            }
        }
    }

    fn run_lock(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match args.first().map(String::as_str) {
            Some("-h" | "--help" | "help") => Ok(CommandOutput::ok(LOCK_HELP)),
            Some("--available") => {
                self.sec.lock_available()?;
                Ok(CommandOutput::ok(""))
            }
            None | Some("status") => {
                let snap = self.sec.security_status()?;
                Ok(CommandOutput::ok(format!(
                    "LOCK_SERVICE={}\nFACE_AUTH={}\n",
                    if snap.lock_service_active { "ACTIVE" } else { "INACTIVE" },
                    if snap.face_auth_ready { "READY" } else { "OFF" }
                )))
            }
            Some("lock" | "now") => Ok(CommandOutput::ok(self.sec.lock_now()?)),
            Some("daemon") => {
                self.sec.lock_daemon()?;
                Ok(CommandOutput::ok(""))
            }
            Some("_lock" | "_render" | "_wayland_self_test") => Ok(CommandOutput::from_code(
                self.sec.lock_internal(args)?,
            )),
            Some(other) => Err(DomainError::InvalidArgument(format!(
                "zenbook-lock: unknown `{other}` (expected status|now|lock|daemon|--available|help)"
            ))),
        }
    }
}

impl DomainAdapter for NativeSecurityAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Security
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        let snap = self.sec.security_status()?;
        Ok(DomainStatus {
            domain: DomainId::Security,
            mode: AdapterMode::Native,
            healthy: true,
            summary: format!(
                "native Rust (FACE_AUTH={}, LOCK_SERVICE={})",
                if snap.face_auth_ready { "READY" } else { "OFF" },
                if snap.lock_service_active { "ACTIVE" } else { "INACTIVE" }
            ),
        })
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        match invocation.command.as_str() {
            "secure-launch" => self.run_secure_launch(&invocation.args),
            "zenbook-lock" => self.run_lock(&invocation.args),
            other => Err(DomainError::NotFound(format!(
                "security: unknown command `{other}`"
            ))),
        }
    }
}
