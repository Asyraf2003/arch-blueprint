use std::path::{Path, PathBuf};

use blueprint_domain::DomainResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl ProcessOutput {
    pub fn success(&self) -> bool {
        self.status_code == Some(0)
    }
}

pub trait CommandRunner: Send + Sync {
    fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput>;
    fn run_interactive(&self, program: &str, args: &[&str]) -> DomainResult<i32>;
}

pub trait FileSystem: Send + Sync {
    fn read_to_string(&self, path: &Path) -> DomainResult<String>;
    fn write_string(&self, path: &Path, content: &str) -> DomainResult<()>;
    fn exists(&self, path: &Path) -> bool;
    fn home_dir(&self) -> Option<PathBuf>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitScope {
    User,
    System,
}

pub trait SystemdPort: Send + Sync {
    fn is_active(&self, scope: UnitScope, unit: &str) -> DomainResult<bool>;
    fn is_enabled(&self, scope: UnitScope, unit: &str) -> DomainResult<bool>;
}
