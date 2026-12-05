use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, FileSystem, ProcessOutput, SystemdPort, UnitScope};

#[derive(Debug, Default, Clone, Copy)]
pub struct OsCommandRunner;

impl CommandRunner for OsCommandRunner {
    fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
        let output = Command::new(program)
            .args(args)
            .output()
            .map_err(|err| DomainError::Io(format!("failed to spawn `{program}`: {err}")))?;
        Ok(ProcessOutput {
            status_code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    fn run_interactive(&self, program: &str, args: &[&str]) -> DomainResult<i32> {
        let status = Command::new(program)
            .args(args)
            .status()
            .map_err(|err| DomainError::Io(format!("failed to run `{program}`: {err}")))?;
        Ok(status.code().unwrap_or(1))
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct OsFileSystem;

impl FileSystem for OsFileSystem {
    fn read_to_string(&self, path: &Path) -> DomainResult<String> {
        fs::read_to_string(path)
            .map_err(|err| DomainError::Io(format!("read {}: {err}", path.display())))
    }

    fn write_string(&self, path: &Path, content: &str) -> DomainResult<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| DomainError::Io(format!("mkdir {}: {err}", parent.display())))?;
        }
        fs::write(path, content)
            .map_err(|err| DomainError::Io(format!("write {}: {err}", path.display())))
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn home_dir(&self) -> Option<PathBuf> {
        env::var_os("HOME").map(PathBuf::from)
    }
}

pub struct SystemdCliAdapter<R: CommandRunner> {
    runner: R,
}

impl<R: CommandRunner> SystemdCliAdapter<R> {
    pub fn new(runner: R) -> Self {
        Self { runner }
    }

    fn query(&self, scope: UnitScope, verb: &str, unit: &str) -> DomainResult<bool> {
        let mut args = Vec::with_capacity(3);
        if scope == UnitScope::User {
            args.push("--user");
        }
        args.push(verb);
        args.push(unit);
        let out = self.runner.run("systemctl", &args)?;
        Ok(out.success())
    }
}

impl<R: CommandRunner> SystemdPort for SystemdCliAdapter<R> {
    fn is_active(&self, scope: UnitScope, unit: &str) -> DomainResult<bool> {
        self.query(scope, "is-active", unit)
    }

    fn is_enabled(&self, scope: UnitScope, unit: &str) -> DomainResult<bool> {
        self.query(scope, "is-enabled", unit)
    }
}
