use blueprint_domain::{AdapterMode, DomainId, DomainResult, DomainStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandInvocation {
    pub command: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    pub fn ok(stdout: impl Into<String>) -> Self {
        Self {
            exit_code: 0,
            stdout: stdout.into(),
            stderr: String::new(),
        }
    }

    pub fn from_code(exit_code: i32) -> Self {
        Self {
            exit_code,
            stdout: String::new(),
            stderr: String::new(),
        }
    }
}

/// Uniform hexagonal adapter contract for every operational domain.
pub trait DomainAdapter: Send + Sync {
    fn domain(&self) -> DomainId;
    fn mode(&self) -> AdapterMode;
    fn status(&self) -> DomainResult<DomainStatus>;
    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput>;
}
