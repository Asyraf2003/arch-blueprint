use blueprint_adapters::native::maintenance::run_update_pc_full;
use blueprint_domain::DomainResult;
use blueprint_ports::{CommandRunner, FileSystem, ProcessOutput};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Default)]
struct Host {
    calls: Mutex<Vec<String>>,
    broken: bool,
}

impl FileSystem for Host {
    fn home_dir(&self) -> Option<PathBuf> {
        None
    }
    fn read_to_string(&self, _: &Path) -> DomainResult<String> {
        unreachable!()
    }
    fn write_string(&self, _: &Path, _: &str) -> DomainResult<()> {
        unreachable!()
    }
    fn exists(&self, _: &Path) -> bool {
        false
    }
}

impl CommandRunner for Host {
    fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
        let mut calls = self.calls.lock().unwrap();
        let cmd = format!("{program} {}", args.join(" "));
        let upgraded = calls.iter().any(|c| {
            c == "npm install -g --fetch-timeout=600000 --fetch-retries=5 @openai/codex@1.10.0"
        });
        let synced = calls
            .iter()
            .any(|c| c == "codex app-server daemon update --from-cli --yes");
        let stdout = match (program, args) {
            ("npm", ["prefix", "-g"]) => "/nvm".into(),
            ("which", ["codex"]) => "/nvm/bin/codex".into(),
            ("node", ["--version"]) => "v24".into(),
            ("npm", ["ls", ..]) => {
                let installed = if upgraded { "1.10.0" } else { "1.9.0" };
                format!(r#"{{"dependencies":{{"@openai/codex":{{"version":"{installed}"}}}}}}"#)
            }
            ("npm", ["view", ..]) => "1.10.0".into(),
            ("codex", ["app-server", "daemon", "version"]) => {
                let active = if synced && !self.broken {
                    "1.10.0"
                } else {
                    "1.9.0"
                };
                format!(
                    r#"{{"status":"running","cliVersion":"1.10.0","managedCodexVersion":"{active}","appServerVersion":"{active}"}}"#
                )
            }
            ("git", ["-C", root, "status", ..]) if upgraded => {
                let file = "desired/host/zenbook/packages/toolchains.json";
                let captured = fs::read_to_string(Path::new(root).join(file)).unwrap();
                assert!(captured.contains("1.10.0") && captured.contains("preserved"));
                format!(" M {file}\n")
            }
            _ => String::new(),
        };
        calls.push(cmd);
        Ok(ProcessOutput {
            status_code: Some(if args.contains(&"diff") { 1 } else { 0 }),
            stdout,
            stderr: String::new(),
        })
    }
    fn run_interactive(&self, program: &str, args: &[&str]) -> DomainResult<i32> {
        self.run(program, args)?;
        Ok(0)
    }
}

#[test]
fn upgrade_then_capture_and_publish_once() {
    let host = Host::default();
    let root = std::env::temp_dir().join(format!("bp-update-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = root.join("desired/host/zenbook/packages/toolchains.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(
        &file,
        r#"{"node":"v24","npm_global":{"other":"preserved"}}"#,
    )
    .unwrap();
    run_update_pc_full(&host, &host, Some(&root), &["--git-only".into()]).unwrap();
    assert!(fs::read_to_string(&file).unwrap().contains("1.9.0"));
    let calls = std::mem::take(&mut *host.calls.lock().unwrap());
    assert!(calls
        .iter()
        .all(|c| !c.starts_with("codex ") && !c.starts_with("yay ") && !c.starts_with("npm view")));
    run_update_pc_full(&host, &host, Some(&root), &[]).unwrap();
    let calls = host.calls.lock().unwrap();
    assert!(calls[0].starts_with("yay -Syu --ignore python-dlib,python-dlib-cuda"));
    assert!(calls.iter().any(|c| c.ends_with(" push")));
    assert_eq!(
        calls
            .iter()
            .filter(|c| c.contains(" commit --only "))
            .count(),
        1
    );
    assert!(!calls.iter().any(|c| c.ends_with(" stop")));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn previews_and_invalid_options_do_not_mutate() {
    let host = Host::default();
    for flag in ["--git-only", "--packages-only", ""] {
        let mut args = vec!["--dry-run".into()];
        if !flag.is_empty() {
            args.push(flag.into());
        }
        let out = run_update_pc_full(&host, &host, Some(Path::new(".")), &args).unwrap();
        assert_eq!(out.contains("CODEX_UPDATE=DRY_RUN"), flag != "--git-only");
        assert_eq!(out.contains("GIT_PUBLISH"), flag != "--packages-only");
    }
    for args in [
        vec!["--typo".into()],
        vec!["--git-only".into(), "--packages-only".into()],
    ] {
        assert!(run_update_pc_full(&host, &host, None, &args).is_err());
    }
    assert!(host
        .calls
        .lock()
        .unwrap()
        .iter()
        .all(|c| c.contains(" status ") || c.starts_with("systemctl --failed")));
}

#[test]
fn packages_only_rechecks_daemon_and_skips_git() {
    for broken in [false, true] {
        let host = Host {
            broken,
            ..Host::default()
        };
        let result = run_update_pc_full(&host, &host, None, &["--packages-only".into()]);
        assert_eq!(result.is_err(), broken);
        let calls = host.calls.lock().unwrap();
        assert_eq!(
            calls
                .iter()
                .filter(|c| c.ends_with("daemon version"))
                .count(),
            2
        );
        assert!(!calls.iter().any(|c| c.starts_with("git ")));
    }
}

#[test]
fn codex_update_accepts_blueprint_symlink_wrapper() {
    use std::os::unix::fs::symlink;

    struct WrapperHost {
        prefix: PathBuf,
        wrapper: PathBuf,
        calls: Mutex<Vec<String>>,
    }

    impl FileSystem for WrapperHost {
        fn home_dir(&self) -> Option<PathBuf> {
            None
        }
        fn read_to_string(&self, _: &Path) -> DomainResult<String> {
            unreachable!()
        }
        fn write_string(&self, _: &Path, _: &str) -> DomainResult<()> {
            unreachable!()
        }
        fn exists(&self, _: &Path) -> bool {
            false
        }
    }

    impl CommandRunner for WrapperHost {
        fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
            let mut calls = self.calls.lock().unwrap();
            calls.push(format!("{program} {}", args.join(" ")));
            let expected = self.prefix.join("bin/codex").to_string_lossy().into_owned();
            let stdout = match (program, args) {
                ("npm", ["prefix", "-g"]) => self.prefix.to_string_lossy().into_owned(),
                ("which", ["codex"]) => self.wrapper.to_string_lossy().into_owned(),
                ("npm", ["ls", ..]) => {
                    r#"{"dependencies":{"@openai/codex":{"version":"1.10.0"}}}"#.into()
                }
                ("npm", ["view", ..]) => "1.10.0".into(),
                (p, ["app-server", "daemon", "version"]) if p == expected => {
                    r#"{"status":"running","cliVersion":"1.10.0","managedCodexVersion":"1.10.0","appServerVersion":"1.10.0"}"#.into()
                }
                _ => String::new(),
            };
            Ok(ProcessOutput {
                status_code: Some(0),
                stdout,
                stderr: String::new(),
            })
        }
        fn run_interactive(&self, program: &str, args: &[&str]) -> DomainResult<i32> {
            self.run(program, args)?;
            Ok(0)
        }
    }

    let root = std::env::temp_dir().join(format!("bp-codex-wrap-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let prefix = root.join("nvm");
    let npm_codex = prefix.join("bin/codex");
    let fake_bp = root.join("blueprint");
    let wrapper = root.join("home-bin/codex");
    fs::create_dir_all(npm_codex.parent().unwrap()).unwrap();
    fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
    fs::write(&npm_codex, "#!/bin/sh\n").unwrap();
    fs::write(&fake_bp, "#!/bin/sh\n").unwrap();
    symlink(&fake_bp, &wrapper).unwrap();

    let host = WrapperHost {
        prefix: prefix.clone(),
        wrapper,
        calls: Mutex::new(Vec::new()),
    };
    let out = run_update_pc_full(&host, &host, None, &["--packages-only".into()]).unwrap();
    assert!(out.contains("CODEX_DAEMON=UNCHANGED (1.10.0)"));
    assert!(host
        .calls
        .lock()
        .unwrap()
        .iter()
        .any(|c| c.starts_with(&format!("{} app-server daemon version", npm_codex.display()))));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn codex_update_repairs_interrupted_npm_install_and_runs_interactive() {
    use std::os::unix::fs::symlink;

    struct RepairHost {
        prefix: PathBuf,
        wrapper: PathBuf,
        interactive_calls: Mutex<Vec<String>>,
        run_calls: Mutex<Vec<String>>,
    }

    impl FileSystem for RepairHost {
        fn home_dir(&self) -> Option<PathBuf> {
            None
        }
        fn read_to_string(&self, _: &Path) -> DomainResult<String> {
            unreachable!()
        }
        fn write_string(&self, _: &Path, _: &str) -> DomainResult<()> {
            unreachable!()
        }
        fn exists(&self, _: &Path) -> bool {
            false
        }
    }

    impl CommandRunner for RepairHost {
        fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
            self.run_calls
                .lock()
                .unwrap()
                .push(format!("{program} {}", args.join(" ")));
            let expected = self.prefix.join("bin/codex").to_string_lossy().into_owned();
            let stdout = match (program, args) {
                ("npm", ["prefix", "-g"]) => self.prefix.to_string_lossy().into_owned(),
                ("which", ["codex"]) => self.wrapper.to_string_lossy().into_owned(),
                ("npm", ["ls", ..]) => {
                    r#"{"dependencies":{"@openai/codex":{"version":"0.180.0"}}}"#.into()
                }
                ("npm", ["view", ..]) => "0.180.0".into(),
                (p, ["app-server", "daemon", "version"]) if p == expected => {
                    r#"{"status":"running","cliVersion":"0.180.0","managedCodexVersion":"0.180.0","appServerVersion":"0.180.0"}"#.into()
                }
                _ => String::new(),
            };
            Ok(ProcessOutput {
                status_code: Some(0),
                stdout,
                stderr: String::new(),
            })
        }

        fn run_interactive(&self, program: &str, args: &[&str]) -> DomainResult<i32> {
            let cmd = format!("{program} {}", args.join(" "));
            self.interactive_calls.lock().unwrap().push(cmd.clone());
            if program == "npm" && args.first() == Some(&"install") {
                // Stale temp artifacts must already be removed before npm install starts.
                assert!(!self.prefix.join("bin/.codex-XMmcLarE").exists());
                assert!(!self
                    .prefix
                    .join("lib/node_modules/@openai/.codex-wDb6iBIF")
                    .exists());
                let npm_codex = self.prefix.join("bin/codex");
                fs::create_dir_all(npm_codex.parent().unwrap()).unwrap();
                fs::write(&npm_codex, "#!/bin/sh\n").unwrap();
            }
            Ok(0)
        }
    }

    let root = std::env::temp_dir().join(format!("bp-codex-repair-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let prefix = root.join("nvm");
    let fake_bp = root.join("blueprint");
    let wrapper = root.join("home-bin/codex");
    let stale_bin = prefix.join("bin/.codex-XMmcLarE");
    let stale_pkg = prefix.join("lib/node_modules/@openai/.codex-wDb6iBIF");
    fs::create_dir_all(stale_bin.parent().unwrap()).unwrap();
    fs::create_dir_all(&stale_pkg).unwrap();
    fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
    fs::write(&fake_bp, "#!/bin/sh\n").unwrap();
    symlink(&fake_bp, &wrapper).unwrap();
    symlink("../lib/node_modules/@openai/codex/bin/codex.js", &stale_bin).unwrap();

    let host = RepairHost {
        prefix: prefix.clone(),
        wrapper,
        interactive_calls: Mutex::new(Vec::new()),
        run_calls: Mutex::new(Vec::new()),
    };
    let out = run_update_pc_full(&host, &host, None, &["--packages-only".into()]).unwrap();
    assert!(out.contains("CODEX_CLI=0.180.0 -> 0.180.0 (repaired)"));
    assert!(out.contains("CODEX_DAEMON=UNCHANGED (0.180.0)"));
    let interactive = host.interactive_calls.lock().unwrap();
    assert!(interactive.iter().any(|c| {
        c == "npm install -g --force --fetch-timeout=600000 --fetch-retries=5 @openai/codex@0.180.0"
    }));
    let run_calls = host.run_calls.lock().unwrap();
    assert!(run_calls.iter().any(|c| c == "npm cache verify"));
    assert!(run_calls.iter().all(|c| !c.starts_with("npm install ")));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn codex_update_repairs_missing_optional_native_binary_on_probe() {
    use std::os::unix::fs::symlink;

    struct BrokenBinHost {
        prefix: PathBuf,
        wrapper: PathBuf,
        reinstalled: Mutex<bool>,
    }

    impl FileSystem for BrokenBinHost {
        fn home_dir(&self) -> Option<PathBuf> {
            None
        }
        fn read_to_string(&self, _: &Path) -> DomainResult<String> {
            unreachable!()
        }
        fn write_string(&self, _: &Path, _: &str) -> DomainResult<()> {
            unreachable!()
        }
        fn exists(&self, _: &Path) -> bool {
            false
        }
    }

    impl CommandRunner for BrokenBinHost {
        fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
            let expected = self.prefix.join("bin/codex").to_string_lossy().into_owned();
            if program == expected && args == ["app-server", "daemon", "version"] {
                if !*self.reinstalled.lock().unwrap() {
                    return Ok(ProcessOutput {
                        status_code: Some(1),
                        stdout: String::new(),
                        stderr: "Error: Missing optional dependency @openai/codex-linux-x64. Reinstall Codex: npm install -g @openai/codex@latest".into(),
                    });
                }
                return Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: r#"{"status":"running","cliVersion":"0.180.0","managedCodexVersion":"0.180.0","appServerVersion":"0.180.0"}"#.into(),
                    stderr: String::new(),
                });
            }
            let stdout = match (program, args) {
                ("npm", ["prefix", "-g"]) => self.prefix.to_string_lossy().into_owned(),
                ("which", ["codex"]) => self.wrapper.to_string_lossy().into_owned(),
                ("npm", ["ls", ..]) => {
                    r#"{"dependencies":{"@openai/codex":{"version":"0.180.0"}}}"#.into()
                }
                ("npm", ["view", ..]) => "0.180.0".into(),
                _ => String::new(),
            };
            Ok(ProcessOutput {
                status_code: Some(0),
                stdout,
                stderr: String::new(),
            })
        }

        fn run_interactive(&self, program: &str, args: &[&str]) -> DomainResult<i32> {
            if program == "npm"
                && args
                    == [
                        "install",
                        "-g",
                        "--force",
                        "--fetch-timeout=600000",
                        "--fetch-retries=5",
                        "@openai/codex@0.180.0",
                    ]
            {
                *self.reinstalled.lock().unwrap() = true;
            }
            Ok(0)
        }
    }

    let root = std::env::temp_dir().join(format!("bp-codex-optdep-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let prefix = root.join("nvm");
    let npm_codex = prefix.join("bin/codex");
    let fake_bp = root.join("blueprint");
    let wrapper = root.join("home-bin/codex");
    fs::create_dir_all(npm_codex.parent().unwrap()).unwrap();
    fs::create_dir_all(wrapper.parent().unwrap()).unwrap();
    fs::write(&npm_codex, "#!/bin/sh\n").unwrap();
    fs::write(&fake_bp, "#!/bin/sh\n").unwrap();
    symlink(&fake_bp, &wrapper).unwrap();

    let host = BrokenBinHost {
        prefix,
        wrapper,
        reinstalled: Mutex::new(false),
    };
    let out = run_update_pc_full(&host, &host, None, &["--packages-only".into()]).unwrap();
    assert!(*host.reinstalled.lock().unwrap());
    assert!(out.contains("CODEX_CLI=0.180.0 -> 0.180.0 (repaired)"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn codex_update_still_rejects_non_wrapper_outside_global_prefix() {
    struct OutsideHost;

    impl FileSystem for OutsideHost {
        fn home_dir(&self) -> Option<PathBuf> {
            None
        }
        fn read_to_string(&self, _: &Path) -> DomainResult<String> {
            unreachable!()
        }
        fn write_string(&self, _: &Path, _: &str) -> DomainResult<()> {
            unreachable!()
        }
        fn exists(&self, _: &Path) -> bool {
            false
        }
    }

    impl CommandRunner for OutsideHost {
        fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
            let stdout = match (program, args) {
                ("npm", ["prefix", "-g"]) => "/nvm".into(),
                ("which", ["codex"]) => "/usr/bin/codex".into(),
                _ => String::new(),
            };
            Ok(ProcessOutput {
                status_code: Some(0),
                stdout,
                stderr: String::new(),
            })
        }

        fn run_interactive(&self, _: &str, _: &[&str]) -> DomainResult<i32> {
            Ok(0)
        }
    }

    let err = run_update_pc_full(&OutsideHost, &OutsideHost, None, &["--packages-only".into()])
        .unwrap_err()
        .to_string();
    assert!(err.contains("active codex is outside the global npm prefix"));
}
