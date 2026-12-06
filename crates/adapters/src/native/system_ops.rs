use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::CommandRunner;

use super::json::{JsonParser, JsonVal};
use super::posix::{
    atomic_write_private, current_euid, current_uid, ensure_private_dir, parent_pid,
    random_hex_16, send_sigkill, send_sigterm, FileLockGuard,
};

/// Pure-Rust port of `scripts/set-zenbook-hostname.py`.
pub fn run_hostname<R: CommandRunner>(runner: &R, args: &[String]) -> DomainResult<String> {
    let current = fs::read_to_string("/etc/hostname")
        .unwrap_or_default()
        .trim()
        .to_string();
    match args.first().map(String::as_str) {
        None | Some("status") => Ok(format!("HOSTNAME={current}\n")),
        Some("-h" | "--help" | "help") => Ok(
            "hostname [status | apply]\n\
             Inspect or apply approved `zenbook` hostname while preserving X11 Xauthority cookies.\n"
                .into(),
        ),
        Some("apply") => {
            if current_euid() == 0 {
                return Err(DomainError::Unsupported(
                    "run as operator, without leading sudo".into(),
                ));
            }
            if current != "asyraf-zenbook" && current != "zenbook" {
                return Err(DomainError::Unsupported(format!(
                    "unreviewed hostname: {current}"
                )));
            }
            let home = env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
            let state = home.join(".local/state/arch-blueprint/hostname");
            ensure_private_dir(&state)?;
            let backup = state.join(format!("before-{}", &random_hex_16()?[..8]));
            ensure_private_dir(&backup)?;

            let auth = env::var_os("XAUTHORITY")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".Xauthority"));
            if fs::symlink_metadata(&auth)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false)
            {
                return Err(DomainError::Unsupported("Xauthority symlink refused".into()));
            }
            if auth.is_file() {
                fs::copy(&auth, backup.join("Xauthority"))
                    .map_err(|e| DomainError::Io(format!("backup Xauthority: {e}")))?;
                let nlist = runner.run("xauth", &["-f", &auth.to_string_lossy(), "nlist"])?;
                if nlist.success() {
                    let mut aliases = Vec::new();
                    let zenbook_hex = "7a656e626f6f6b"; // "zenbook" in hex
                    for line in nlist.stdout.lines() {
                        let mut parts: Vec<String> =
                            line.split_whitespace().map(String::from).collect();
                        if parts.len() == 9 && parts[0] == "0100" {
                            parts[1] = "0007".into();
                            parts[2] = zenbook_hex.into();
                            aliases.push(parts.join(" "));
                        }
                    }
                    if !aliases.is_empty() {
                        let mut child = Command::new("xauth")
                            .args(["-f", &auth.to_string_lossy(), "nmerge", "-"])
                            .stdin(Stdio::piped())
                            .stdout(Stdio::null())
                            .stderr(Stdio::piped())
                            .spawn()
                            .map_err(|e| DomainError::Io(format!("xauth nmerge: {e}")))?;
                        if let Some(mut stdin) = child.stdin.take() {
                            let _ = stdin.write_all(format!("{}\n", aliases.join("\n")).as_bytes());
                        }
                        let _ = child.wait();
                    }
                }
            }
            let code = runner.run_interactive("sudo", &["hostnamectl", "set-hostname", "zenbook"])?;
            if code != 0 {
                return Err(DomainError::CommandFailed {
                    program: "sudo hostnamectl set-hostname zenbook".into(),
                    code: Some(code),
                    stderr: String::new(),
                });
            }
            Ok(format!(
                "HOSTNAME=zenbook\nUSER_BACKUP={}\n",
                backup.display()
            ))
        }
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "hostname: unknown `{other}` (expected status|apply)"
        ))),
    }
}

fn check_loopback_listener<R: CommandRunner>(runner: &R, port: u16) -> DomainResult<()> {
    let sport = format!(":{port}");
    let out = runner.run("/usr/bin/ss", &["-lntH", "(", "sport", "=", &sport, ")"])?;
    if !out.success() {
        return Err(DomainError::Unsupported(format!("ss probe failed for port {port}")));
    }
    let addrs: Vec<&str> = out
        .stdout
        .lines()
        .filter_map(|l| l.split_whitespace().nth(3))
        .collect();
    let expected = format!("127.0.0.1:{port}");
    if addrs.is_empty() || addrs.iter().any(|a| *a != expected) {
        return Err(DomainError::Unsupported(format!(
            "port {port} is not exclusively on 127.0.0.1: {addrs:?}"
        )));
    }
    Ok(())
}

/// Pure-Rust port of `desired/portable/dev-db/reconcile.py`.
pub fn run_dev_db<R: CommandRunner>(
    runner: &R,
    repo_root: Option<&Path>,
    args: &[String],
) -> DomainResult<String> {
    let action = args.first().map(String::as_str).unwrap_or("verify");
    if matches!(action, "-h" | "--help" | "help") {
        return Ok(
            "dev-db [verify | apply]\n\
             Verify or apply local-only MariaDB + PHP-FPM + Nginx + phpMyAdmin stack (Rust native).\n"
                .into(),
        );
    }
    let verify_all = || -> DomainResult<String> {
        let required = [
            "/etc/nginx/nginx.conf",
            "/etc/nginx/arch-blueprint-phpmyadmin.conf",
            "/etc/my.cnf.d/99-local-only.cnf",
            "/etc/webapps/phpmyadmin/config.inc.php",
            "/etc/php/php.ini",
        ];
        for p in required {
            if !Path::new(p).is_file() {
                return Err(DomainError::NotFound(format!("missing configuration: {p}")));
            }
        }
        let maria = fs::read_to_string("/etc/my.cnf.d/99-local-only.cnf")
            .map_err(|e| DomainError::Io(e.to_string()))?;
        if maria != "[mysqld]\nbind-address=127.0.0.1\n" {
            return Err(DomainError::Unsupported("MariaDB bind config differs".into()));
        }
        let php_m = runner.run("php", &["-m"])?;
        if !php_m.success() {
            return Err(DomainError::Unsupported("php -m failed".into()));
        }
        let mods: BTreeSet<String> = php_m
            .stdout
            .lines()
            .map(|l| l.trim().to_ascii_lowercase())
            .collect();
        for ext in ["mysqli", "pdo_mysql", "iconv"] {
            if !mods.contains(ext) {
                return Err(DomainError::Unsupported(format!(
                    "required PHP module missing: {ext}"
                )));
            }
        }
        let defaults = runner.run("my_print_defaults", &["mysqld"])?;
        let last_bind = defaults
            .stdout
            .lines()
            .rfind(|l| l.starts_with("--bind-address="));
        if last_bind != Some("--bind-address=127.0.0.1") {
            return Err(DomainError::Unsupported(
                "effective MariaDB bind-address is not 127.0.0.1".into(),
            ));
        }
        check_loopback_listener(runner, 3306)?;
        check_loopback_listener(runner, 80)?;
        let db = runner.run(
            "mariadb",
            &[
                "--no-defaults",
                "-h",
                "127.0.0.1",
                "-u",
                "root",
                "-NBe",
                "SELECT CURRENT_USER()",
            ],
        )?;
        if !db.success() {
            return Err(DomainError::Unsupported("MariaDB localhost root query failed".into()));
        }
        let page = runner.run(
            "curl",
            &["-fsS", "--max-time", "8", "http://127.0.0.1/phpmyadmin/"],
        )?;
        let low = page.stdout.to_ascii_lowercase();
        if !page.success() || !low.contains("<!doctype html>") || !low.contains("phpmyadmin") {
            return Err(DomainError::Unsupported(
                "phpMyAdmin HTML login page proof failed".into(),
            ));
        }
        let resp = runner.run(
            "curl",
            &[
                "-sS",
                "-o",
                "/dev/null",
                "-w",
                "%{http_code}",
                "http://127.0.0.1/phpmyadmin/config.inc.php",
            ],
        )?;
        let code = resp.stdout.trim();
        if code != "403" && code != "404" {
            return Err(DomainError::Unsupported(format!(
                "phpMyAdmin sensitive config exposed: HTTP {code}"
            )));
        }
        Ok("LOCAL_DEV_DB_WEB=PASS\n".into())
    };

    match action {
        "verify" => verify_all(),
        "apply" => {
            if current_euid() != 0 {
                return Err(DomainError::Unsupported("apply requires sudo".into()));
            }
            let repo = repo_root
                .ok_or_else(|| DomainError::NotFound("blueprint repo root not found".into()))?;
            let snippet_src = repo.join("desired/portable/dev-db/phpmyadmin.nginx.conf");
            if !snippet_src.is_file() {
                return Err(DomainError::NotFound(format!(
                    "missing canonical snippet: {}",
                    snippet_src.display()
                )));
            }
            if !Path::new("/var/lib/mysql/mysql").is_dir() {
                let init = runner.run(
                    "mariadb-install-db",
                    &["--user=mysql", "--basedir=/usr", "--datadir=/var/lib/mysql"],
                )?;
                if !init.success() {
                    return Err(DomainError::Unsupported("mariadb-install-db failed".into()));
                }
            }
            fs::write("/etc/my.cnf.d/99-local-only.cnf", "[mysqld]\nbind-address=127.0.0.1\n")
                .map_err(|e| DomainError::Io(e.to_string()))?;
            let _ = runner.run("systemctl", &["restart", "mariadb"])?;
            check_loopback_listener(runner, 3306)?;
            fs::copy(&snippet_src, "/etc/nginx/arch-blueprint-phpmyadmin.conf")
                .map_err(|e| DomainError::Io(e.to_string()))?;
            let test = runner.run("nginx", &["-t"])?;
            if !test.success() {
                return Err(DomainError::Unsupported(format!(
                    "NGINX_TEST=FAIL: {}",
                    test.stderr
                )));
            }
            let _ = runner.run("systemctl", &["restart", "php-fpm"])?;
            let _ = runner.run("systemctl", &["restart", "nginx"])?;
            verify_all()
        }
        other => Err(DomainError::InvalidArgument(format!(
            "dev-db: unknown subcommand `{other}` (expected verify|apply)"
        ))),
    }
}

fn check_trusted_root_path(path: &Path) -> DomainResult<()> {
    for part in path.ancestors() {
        if part.as_os_str().is_empty() {
            continue;
        }
        let meta = fs::symlink_metadata(part)
            .map_err(|e| DomainError::Io(format!("lstat {}: {e}", part.display())))?;
        if meta.file_type().is_symlink() || meta.uid() != 0 || (meta.mode() & 0o022) != 0 {
            return Err(DomainError::Unsupported(format!(
                "untrusted root path: {}",
                part.display()
            )));
        }
    }
    Ok(())
}

fn lookup_user_ids(name: &str) -> DomainResult<(u32, u32, String, String)> {
    let raw = fs::read_to_string("/etc/passwd")
        .map_err(|e| DomainError::Io(format!("read /etc/passwd: {e}")))?;
    for line in raw.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 7 && parts[0] == name {
            let uid = parts[2]
                .parse::<u32>()
                .map_err(|_| DomainError::Unsupported("invalid uid".into()))?;
            let gid = parts[3]
                .parse::<u32>()
                .map_err(|_| DomainError::Unsupported("invalid gid".into()))?;
            return Ok((uid, gid, parts[5].to_string(), parts[6].to_string()));
        }
    }
    Err(DomainError::NotFound(format!("user `{name}` not found")))
}

fn guest_home_mounted<R: CommandRunner>(runner: &R) -> DomainResult<bool> {
    let out = runner.run(
        "/usr/bin/findmnt",
        &[
            "--json",
            "--mountpoint",
            "/home/guest",
            "--output",
            "TARGET,SOURCE,FSTYPE,OPTIONS",
        ],
    )?;
    if out.status_code == Some(1) && out.stdout.trim().is_empty() {
        return Ok(false);
    }
    if !out.success() {
        return Err(DomainError::Unsupported(
            "cannot establish HOME mount identity".into(),
        ));
    }
    let val = JsonParser::parse(&out.stdout)
        .ok_or_else(|| DomainError::Unsupported("findmnt JSON invalid".into()))?;
    let mounts = val
        .get("filesystems")
        .and_then(JsonVal::as_arr)
        .ok_or_else(|| DomainError::Unsupported("findmnt missing filesystems".into()))?;
    if mounts.len() != 1
        || mounts[0].get("source").and_then(JsonVal::as_str) != Some("arch-guest")
        || mounts[0].get("fstype").and_then(JsonVal::as_str) != Some("tmpfs")
    {
        return Err(DomainError::Unsupported(
            "refusing foreign mount on guest HOME".into(),
        ));
    }
    Ok(true)
}

fn guest_firewall_ready<R: CommandRunner>(runner: &R, uid: u32) -> DomainResult<()> {
    let out = runner.run(
        "/usr/bin/nft",
        &["-n", "-j", "list", "chain", "inet", "arch_guest", "output"],
    )?;
    if !out.success() {
        return Err(DomainError::Unsupported(
            "guest local-service firewall absent".into(),
        ));
    }
    if !out.stdout.contains(&format!("\"right\": {uid}"))
        && !out.stdout.contains(&format!("\"right\":{uid}"))
    {
        return Err(DomainError::Unsupported(
            "guest local-service firewall UID rule missing".into(),
        ));
    }
    if !out.stdout.contains("\"reject\"") {
        return Err(DomainError::Unsupported(
            "guest local-service firewall reject rule missing".into(),
        ));
    }
    Ok(())
}

fn guest_private_sockets<R: CommandRunner>(runner: &R, uid: u32) -> DomainResult<()> {
    let raw = fs::read_to_string("/etc/arch-blueprint/guest-features.json")
        .map_err(|e| DomainError::Io(format!("read guest-features.json: {e}")))?;
    let val = JsonParser::parse(&raw)
        .ok_or_else(|| DomainError::Unsupported("guest-features.json invalid".into()))?;
    let Some(dirs) = val
        .get("private_socket_directories")
        .and_then(JsonVal::as_obj)
    else {
        return Ok(());
    };
    let expected = format!("user:{uid}:---");
    for path_v in dirs.values() {
        let Some(p_str) = path_v.as_str() else {
            continue;
        };
        let p = Path::new(p_str);
        if p.exists() {
            let meta = fs::symlink_metadata(p)
                .map_err(|e| DomainError::Io(format!("stat {p_str}: {e}")))?;
            if meta.file_type().is_symlink() || meta.uid() == uid {
                return Err(DomainError::Unsupported(
                    "unsafe administrative socket directory".into(),
                ));
            }
            let acl = runner.run("/usr/bin/getfacl", &["-cpn", "--", p_str])?;
            if !acl.success() || !acl.stdout.lines().any(|l| l.trim() == expected) {
                return Err(DomainError::Unsupported(format!(
                    "guest socket denial missing: {p_str}"
                )));
            }
        }
    }
    Ok(())
}

fn guest_active_sessions<R: CommandRunner>(runner: &R, uid: u32) -> DomainResult<bool> {
    let out = runner.run(
        "/usr/bin/loginctl",
        &["list-sessions", "--no-legend", "--no-pager"],
    )?;
    if !out.success() {
        return Err(DomainError::Unsupported("loginctl list-sessions failed".into()));
    }
    let uid_str = uid.to_string();
    for line in out.stdout.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() >= 3 && fields[1] == uid_str {
            let sid = fields[0];
            let state = runner
                .run("/usr/bin/loginctl", &["show-session", sid, "-p", "State", "--value"])?
                .stdout;
            if state.trim() != "closing" {
                let kind = runner
                    .run("/usr/bin/loginctl", &["show-session", sid, "-p", "Class", "--value"])?
                    .stdout;
                if !matches!(kind.trim(), "manager" | "manager-early") {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

fn guest_pids(uid: u32) -> Vec<i32> {
    let uid_str = uid.to_string();
    let mut pids = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return pids;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(ns) = name.to_str() else { continue };
        let Ok(pid) = ns.parse::<i32>() else { continue };
        let Ok(status) = fs::read_to_string(entry.path().join("status")) else {
            continue;
        };
        if status.lines().any(|l| {
            l.strip_prefix("Uid:")
                .is_some_and(|r| r.split_whitespace().any(|u| u == uid_str))
        }) {
            pids.push(pid);
        }
    }
    pids
}

fn guest_reset<R: CommandRunner>(runner: &R, uid: u32) -> DomainResult<()> {
    if guest_active_sessions(runner, uid)? {
        return Err(DomainError::Unsupported(
            "guest session active/opening; reset refused".into(),
        ));
    }
    let _ = runner.run("/usr/bin/systemctl", &["stop", &format!("user@{uid}.service")]);
    for use_kill in [false, true] {
        for pid in guest_pids(uid) {
            if use_kill {
                let _ = send_sigkill(pid);
            } else {
                let _ = send_sigterm(pid);
            }
        }
        for _ in 0..20 {
            if guest_pids(uid).is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    if !guest_pids(uid).is_empty() || guest_active_sessions(runner, uid)? {
        return Err(DomainError::Unsupported(
            "guest still busy; HOME retained".into(),
        ));
    }
    if guest_home_mounted(runner)? {
        let um = runner.run("/usr/bin/umount", &["--", "/home/guest"])?;
        if !um.success() {
            return Err(DomainError::Unsupported("umount /home/guest failed".into()));
        }
    }
    let home = Path::new("/home/guest");
    check_trusted_root_path(home)?;
    if fs::read_dir(home)
        .map_err(|e| DomainError::Io(e.to_string()))?
        .next()
        .is_some()
    {
        return Err(DomainError::Unsupported(
            "unexpected files in disk HOME; refusing to delete".into(),
        ));
    }
    fs::set_permissions(home, fs::Permissions::from_mode(0o000))
        .map_err(|e| DomainError::Io(format!("chmod 000 /home/guest: {e}")))?;

    for tmp_dir in ["/tmp", "/var/tmp", "/dev/shm", "/run/lock"] {
        if Path::new(tmp_dir).is_dir() {
            let _ = runner.run(
                "/usr/bin/find",
                &[
                    "-P",
                    tmp_dir,
                    "-xdev",
                    "-depth",
                    "-uid",
                    &uid.to_string(),
                    "-delete",
                ],
            );
        }
    }
    if let Ok(conns) = runner.run("/usr/bin/nmcli", &["-g", "UUID", "connection", "show"]) {
        for uuid in conns.stdout.lines().map(str::trim).filter(|s| !s.is_empty()) {
            let perms = runner
                .run(
                    "/usr/bin/nmcli",
                    &["--escape", "no", "-g", "connection.permissions", "connection", "show", uuid],
                )
                .ok()
                .map(|o| o.stdout.trim().to_string())
                .unwrap_or_default();
            if perms == "user:guest" {
                let _ = runner.run("/usr/bin/nmcli", &["connection", "delete", "uuid", uuid]);
            }
        }
    }
    let _ = fs::remove_file("/run/arch-guest/session.json");
    Ok(())
}

/// Pure-Rust port of `desired/host/zenbook/guest/session.py` (PAM & CLI lifecycle).
pub fn run_guest_session<R: CommandRunner>(runner: &R, args: &[String]) -> DomainResult<String> {
    let pam = args.is_empty() && env::var("PAM_TYPE").is_ok();
    if pam && env::var("PAM_USER").ok().as_deref() != Some("guest") {
        return Ok(String::new());
    }
    let kind = if pam {
        env::var("PAM_TYPE").unwrap_or_default()
    } else {
        args.first().cloned().unwrap_or_else(|| "verify".into())
    };
    if matches!(kind.as_str(), "-h" | "--help" | "help") {
        return Ok(
            "guest-session [verify | reset | open_session | close_session]\n\
             Root-only ephemeral tmpfs guest PAM lifecycle controller (Rust native).\n"
                .into(),
        );
    }
    if current_euid() != 0 {
        return Err(DomainError::Unsupported("root required".into()));
    }
    if kind == "password" {
        if current_uid() != 0 {
            return Err(DomainError::Unsupported(
                "only root may rotate the guest account password".into(),
            ));
        }
        return Ok(String::new());
    }
    if kind == "account" {
        let svc = env::var("PAM_SERVICE").unwrap_or_default();
        let rhost = env::var("PAM_RHOST").unwrap_or_default();
        if !matches!(svc.as_str(), "login" | "systemd-user") || !rhost.is_empty() {
            return Err(DomainError::Unsupported(
                "guest supports local TTY login only".into(),
            ));
        }
        return Ok(String::new());
    }
    if !matches!(
        kind.as_str(),
        "open_session" | "close_session" | "reset" | "verify"
    ) {
        return Err(DomainError::InvalidArgument(
            "usage: guest-session [reset|verify|open_session|close_session]".into(),
        ));
    }

    let (guest_uid, guest_gid, guest_dir, guest_shell) = lookup_user_ids("guest")?;
    let (op_uid, _, _, _) = lookup_user_ids("asyraf")?;
    if guest_uid < 1000 || guest_uid == op_uid || guest_dir != "/home/guest" || guest_shell != "/bin/bash" {
        return Err(DomainError::Unsupported("guest identity conflict".into()));
    }
    check_trusted_root_path(Path::new("/home"))?;
    let runtime = Path::new("/run/arch-guest");
    ensure_private_dir(runtime)?;
    check_trusted_root_path(runtime)?;
    let _lock = FileLockGuard::acquire_blocking(&runtime.join("lock"))?;

    match kind.as_str() {
        "verify" => {
            guest_firewall_ready(runner, guest_uid)?;
            guest_private_sockets(runner, guest_uid)?;
            if !guest_home_mounted(runner)? {
                let home = Path::new("/home/guest");
                check_trusted_root_path(home)?;
                let mode = fs::metadata(home).map_err(|e| DomainError::Io(e.to_string()))?.mode() & 0o7777;
                if mode != 0 || fs::read_dir(home).map_err(|e| DomainError::Io(e.to_string()))?.next().is_some() {
                    return Err(DomainError::Unsupported(
                        "disk HOME fallback is not sealed/empty".into(),
                    ));
                }
            }
            Ok("GUEST_RUNTIME=PASS\n".into())
        }
        "reset" => {
            guest_reset(runner, guest_uid)?;
            Ok("GUEST_RESET=PASS\n".into())
        }
        "open_session" => {
            guest_firewall_ready(runner, guest_uid)?;
            guest_private_sockets(runner, guest_uid)?;
            guest_reset(runner, guest_uid)?;
            let baseline = Path::new("/usr/local/share/arch-blueprint/guest-home");
            check_trusted_root_path(baseline)?;
            let m = runner.run(
                "/usr/bin/mount",
                &[
                    "-t",
                    "tmpfs",
                    "-o",
                    "nosuid,nodev,noswap,mode=0700,size=50%,nr_inodes=256k",
                    "arch-guest",
                    "/home/guest",
                ],
            )?;
            if !m.success() || !guest_home_mounted(runner)? {
                return Err(DomainError::Unsupported("tmpfs did not mount".into()));
            }
            let cp = runner.run(
                "/usr/bin/cp",
                &["-a", &format!("{}/.", baseline.display()), "/home/guest/"],
            )?;
            let ch = runner.run(
                "/usr/bin/chown",
                &["-R", &format!("{guest_uid}:{guest_gid}"), "/home/guest"],
            )?;
            if !cp.success() || !ch.success() {
                let _ = runner.run("/usr/bin/umount", &["--", "/home/guest"]);
                let _ = fs::set_permissions("/home/guest", fs::Permissions::from_mode(0o000));
                return Err(DomainError::Unsupported("guest HOME seeding failed".into()));
            }
            let mut marker = BTreeMap::new();
            marker.insert("phase".into(), JsonVal::Str("open".into()));
            marker.insert("pid".into(), JsonVal::Num(parent_pid() as f64));
            atomic_write_private(
                &runtime.join("session.json"),
                format!("{}\n", JsonVal::Obj(marker).to_compact_json()).as_bytes(),
                0o600,
            )?;
            Ok(String::new())
        }
        "close_session" => {
            if !guest_active_sessions(runner, guest_uid)? {
                let _ = guest_reset(runner, guest_uid);
            }
            Ok(String::new())
        }
        _ => unreachable!(),
    }
}
