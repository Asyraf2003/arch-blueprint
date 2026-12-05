use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, FileSystem, ProcessOutput, SystemdPort, UnitScope};

const DEFAULT_COMMAND_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, Copy)]
pub struct OsCommandRunner {
    timeout: Duration,
}

impl Default for OsCommandRunner {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_COMMAND_TIMEOUT,
        }
    }
}

impl OsCommandRunner {
    pub fn with_timeout(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl CommandRunner for OsCommandRunner {
    fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
        let mut child = Command::new(program)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| DomainError::Io(format!("failed to spawn `{program}`: {err}")))?;

        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();

        let stdout_handle = thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut pipe) = stdout_pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        });
        let stderr_handle = thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut pipe) = stderr_pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        });

        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = stdout_handle.join();
                        let _ = stderr_handle.join();
                        return Err(DomainError::CommandFailed {
                            program: program.into(),
                            code: None,
                            stderr: format!(
                                "command timed out after {}ms",
                                self.timeout.as_millis()
                            ),
                        });
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_handle.join();
                    let _ = stderr_handle.join();
                    return Err(DomainError::Io(format!("failed waiting on `{program}`: {err}")));
                }
            }
        };

        let stdout = stdout_handle.join().unwrap_or_default();
        let stderr = stderr_handle.join().unwrap_or_default();
        Ok(ProcessOutput {
            status_code: status.code(),
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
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
