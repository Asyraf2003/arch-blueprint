use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::CommandRunner;

use super::json::{JsonParser, JsonVal};
use super::posix::{
    atomic_write_private, current_euid, current_uid, ensure_private_dir, local_date_and_timestamp,
    parent_pid, random_hex_16, send_sigkill, send_sigterm, sha256_hex, FileLockGuard,
};

const RECOVERY_BOOT_FILES: &[&str] = &[
    "boot/vmlinuz-linux",
    "boot/vmlinuz-linux-lts",
    "boot/initramfs-linux.img",
    "boot/initramfs-linux-lts.img",
    "boot/EFI/Linux/arch-linux.efi",
    "boot/EFI/Linux/arch-linux-lts.efi",
    "boot/loader/loader.conf",
    "etc/mkinitcpio.conf",
    "etc/kernel/uki.conf",
    "etc/kernel/cmdline",
    "proc/cmdline",
];

fn file_sha256(path: &Path) -> DomainResult<String> {
    let bytes = fs::read(path)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))?;
    Ok(sha256_hex(&bytes))
}

fn boot_files_map(root: &Path) -> BTreeMap<String, JsonVal> {
    let mut paths: BTreeSet<PathBuf> = RECOVERY_BOOT_FILES.iter().map(|p| root.join(p)).collect();
    let mut out = BTreeMap::new();
    for (dir, ext) in [
        ("boot/loader/entries", ".conf"),
        ("etc/mkinitcpio.d", ".preset"),
    ] {
        match fs::read_dir(root.join(dir)) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.ends_with(ext))
                    {
                        paths.insert(p);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                out.insert(dir.into(), JsonVal::Str("unreadable".into()));
            }
            Err(_) => {}
        }
    }

    for p in paths {
        let key = p
            .strip_prefix(root)
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_else(|_| p.to_string_lossy().into_owned());
        match fs::symlink_metadata(&p) {
            Ok(meta) if meta.file_type().is_symlink() => {
                out.insert(key, JsonVal::Str("symlink".into()));
            }
            Ok(meta) if meta.file_type().is_file() => match file_sha256(&p) {
                Ok(h) => {
                    out.insert(key, JsonVal::Str(h));
                }
                Err(_) => {
                    out.insert(key, JsonVal::Str("unreadable".into()));
                }
            },
            Ok(_) => {
                out.insert(key, JsonVal::Str("unsupported".into()));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                out.insert(key, JsonVal::Null);
            }
            Err(_) => {
                out.insert(key, JsonVal::Str("unreadable".into()));
            }
        }
    }
    out
}

fn pacman_packages<R: CommandRunner>(
    runner: &R,
    opt: Option<&str>,
) -> DomainResult<BTreeMap<String, String>> {
    let mut args = vec!["-Q"];
    if let Some(o) = opt {
        args.push(o);
    }
    let out = runner.run("pacman", &args)?;
    if !out.success() && !(opt.is_some() && out.status_code == Some(1)) {
        return Err(DomainError::Unsupported("pacman probe failed".into()));
    }
    let mut map = BTreeMap::new();
    for line in out.stdout.lines() {
        let mut parts = line.split_whitespace();
        let (Some(name), Some(ver), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(DomainError::Unsupported("invalid package listing".into()));
        };
        if map.contains_key(name) {
            return Err(DomainError::Unsupported("duplicate package listing".into()));
        }
        map.insert(name.to_string(), ver.to_string());
    }
    Ok(map)
}

fn observe_recovery_snapshot<R: CommandRunner>(runner: &R, repo: &Path) -> DomainResult<JsonVal> {
    if Path::new("/var/lib/pacman/db.lck").exists() {
        return Err(DomainError::Unsupported(
            "pacman transaction active; capture later".into(),
        ));
    }
    let repo_s = repo.to_string_lossy().into_owned();
    let head = runner.run("git", &["-C", &repo_s, "rev-parse", "HEAD"])?;
    let tree = runner.run("git", &["-C", &repo_s, "rev-parse", "HEAD:desired"])?;
    let dirty = runner.run("git", &["-C", &repo_s, "status", "--porcelain=v1"])?;
    if !head.success() || !tree.success() || !dirty.success() {
        return Err(DomainError::Unsupported("git identity probe failed".into()));
    }
    let mut bp = BTreeMap::new();
    bp.insert("commit".into(), JsonVal::Str(head.stdout.trim().into()));
    bp.insert(
        "desired_tree".into(),
        JsonVal::Str(tree.stdout.trim().into()),
    );
    bp.insert("dirty".into(), JsonVal::Bool(!dirty.stdout.trim().is_empty()));

    let installed = pacman_packages(runner, None)?;
    let native = pacman_packages(runner, Some("-n"))?;
    let explicit = pacman_packages(runner, Some("-e"))?;
    let aur_file = repo.join("desired/host/zenbook/packages/foreign.txt");
    let aur_intent: BTreeSet<String> = fs::read_to_string(&aur_file)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect();

    let mut pkg_map = BTreeMap::new();
    let mut src_map = BTreeMap::new();
    for (name, ver) in &installed {
        pkg_map.insert(name.clone(), JsonVal::Str(ver.clone()));
        let src = if native.contains_key(name) {
            "native"
        } else if aur_intent.contains(name) {
            "aur-intent"
        } else {
            "foreign-unclassified"
        };
        src_map.insert(name.clone(), JsonVal::Str(src.into()));
    }
    let exp_arr: Vec<JsonVal> = explicit.keys().cloned().map(JsonVal::Str).collect();

    let files = boot_files_map(Path::new("/"));
    let kernel = runner
        .run("uname", &["-r"])
        .ok()
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_default();
    let fstype = runner
        .run("findmnt", &["-n", "-o", "FSTYPE", "/"])
        .ok()
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_default();
    let mut boot = BTreeMap::new();
    boot.insert("running_kernel".into(), JsonVal::Str(kernel));
    boot.insert("root_fstype".into(), JsonVal::Str(fstype));
    boot.insert("files".into(), JsonVal::Obj(files));

    let mut snap = BTreeMap::new();
    snap.insert("blueprint".into(), JsonVal::Obj(bp));
    snap.insert("packages".into(), JsonVal::Obj(pkg_map));
    snap.insert("sources".into(), JsonVal::Obj(src_map));
    snap.insert("explicit".into(), JsonVal::Arr(exp_arr));
    snap.insert("boot".into(), JsonVal::Obj(boot));
    Ok(JsonVal::Obj(snap))
}

/// Pure-Rust port of `desired/host/zenbook/recovery/generations.py`.
pub fn run_recovery<R: CommandRunner>(
    runner: &R,
    repo_root: Option<&Path>,
    args: &[String],
) -> DomainResult<String> {
    let cmd = args.first().map(String::as_str).unwrap_or("status");
    if matches!(cmd, "-h" | "--help" | "help") {
        return Ok(
            "recovery [status | capture [--before-update] | mark-green --id ID --proof FILE | _boot-files]\n\
             Two-slot ext4 recovery manifests (CURRENT / PREVIOUS-GREEN; observe/plan only).\n"
                .into(),
        );
    }
    if cmd == "_boot-files" {
        if current_euid() != 0 {
            return Err(DomainError::Unsupported(
                "root is required for the fixed read-only boot probe".into(),
            ));
        }
        return Ok(format!(
            "{}\n",
            JsonVal::Obj(boot_files_map(Path::new("/"))).to_compact_json()
        ));
    }

    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let state_dir = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/state"))
        .join("arch-blueprint/recovery");
    ensure_private_dir(&state_dir)?;
    let _lock = FileLockGuard::acquire_blocking(&state_dir.join("lock"))?;

    let state_path = state_dir.join("state.json");
    let mut state: BTreeMap<String, JsonVal> = if state_path.exists() {
        let raw = fs::read_to_string(&state_path)
            .map_err(|e| DomainError::Io(format!("read recovery state: {e}")))?;
        match JsonParser::parse(&raw) {
            Some(JsonVal::Obj(m)) => m,
            _ => return Err(DomainError::Unsupported("invalid recovery state JSON".into())),
        }
    } else {
        let mut m = BTreeMap::new();
        m.insert("schema".into(), JsonVal::Num(1.0));
        m.insert("CURRENT".into(), JsonVal::Null);
        m.insert("PREVIOUS-GREEN".into(), JsonVal::Null);
        m
    };

    match cmd {
        "status" => {}
        "capture" => {
            let repo = repo_root
                .ok_or_else(|| DomainError::NotFound("blueprint repo root not found".into()))?;
            let before_update = args.iter().any(|a| a == "--before-update");
            let snap = observe_recovery_snapshot(runner, repo)?;
            let id = sha256_hex(snap.to_compact_json().as_bytes());
            let cur_same = state
                .get("CURRENT")
                .and_then(|c| c.get("id"))
                .and_then(JsonVal::as_str)
                == Some(id.as_str());
            if !cur_same || before_update {
                let prev = if state
                    .get("CURRENT")
                    .and_then(|c| c.get("green"))
                    .and_then(JsonVal::as_bool)
                    == Some(true)
                {
                    state.get("CURRENT").cloned().unwrap_or(JsonVal::Null)
                } else {
                    state
                        .get("PREVIOUS-GREEN")
                        .cloned()
                        .unwrap_or(JsonVal::Null)
                };
                let now_unix = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                let (_, ts) = local_date_and_timestamp(now_unix);
                let mut cur = BTreeMap::new();
                cur.insert("id".into(), JsonVal::Str(id));
                cur.insert("snapshot".into(), snap);
                cur.insert("green".into(), JsonVal::Bool(false));
                cur.insert("captured_at".into(), JsonVal::Str(ts));
                state.insert("PREVIOUS-GREEN".into(), prev);
                state.insert("CURRENT".into(), JsonVal::Obj(cur));
                atomic_write_private(
                    &state_path,
                    format!("{}\n", JsonVal::Obj(state.clone()).to_pretty_json()).as_bytes(),
                    0o600,
                )?;
            }
        }
        "mark-green" => {
            let repo = repo_root
                .ok_or_else(|| DomainError::NotFound("blueprint repo root not found".into()))?;
            let mut id_arg: Option<String> = None;
            let mut proof_arg: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--id" if i + 1 < args.len() => {
                        id_arg = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--proof" if i + 1 < args.len() => {
                        proof_arg = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let id = id_arg.ok_or_else(|| {
                DomainError::InvalidArgument("mark-green requires --id <ID> --proof <FILE>".into())
            })?;
            let proof = proof_arg.ok_or_else(|| {
                DomainError::InvalidArgument("mark-green requires --id <ID> --proof <FILE>".into())
            })?;
            let snap = observe_recovery_snapshot(runner, repo)?;
            if sha256_hex(snap.to_compact_json().as_bytes()) != id {
                return Err(DomainError::Unsupported(
                    "CURRENT changed; capture and verify again".into(),
                ));
            }
            if snap
                .get("blueprint")
                .and_then(|b| b.get("dirty"))
                .and_then(JsonVal::as_bool)
                == Some(true)
            {
                return Err(DomainError::Unsupported(
                    "uncommitted Blueprint cannot be GREEN".into(),
                ));
            }
            if snap
                .get("boot")
                .and_then(|b| b.get("root_fstype"))
                .and_then(JsonVal::as_str)
                != Some("ext4")
            {
                return Err(DomainError::Unsupported(
                    "this recovery contract requires ext4".into(),
                ));
            }
            let proof_meta = fs::symlink_metadata(&proof).map_err(|_| {
                DomainError::Unsupported("regular operator proof file required".into())
            })?;
            if proof_meta.file_type().is_symlink() || !proof_meta.file_type().is_file() {
                return Err(DomainError::Unsupported(
                    "regular operator proof file required".into(),
                ));
            }
            let proof_sha = file_sha256(&proof)?;
            let proof_abs = fs::canonicalize(&proof)
                .unwrap_or(proof)
                .to_string_lossy()
                .into_owned();
            let cur_obj = state
                .get_mut("CURRENT")
                .and_then(|v| match v {
                    JsonVal::Obj(m) => Some(m),
                    _ => None,
                })
                .ok_or_else(|| DomainError::Unsupported("CURRENT generation missing".into()))?;
            if cur_obj.get("id").and_then(JsonVal::as_str) != Some(id.as_str()) {
                return Err(DomainError::Unsupported(
                    "CURRENT id mismatch; capture again".into(),
                ));
            }
            let mut proof_obj = BTreeMap::new();
            proof_obj.insert("path".into(), JsonVal::Str(proof_abs));
            proof_obj.insert("sha256".into(), JsonVal::Str(proof_sha));
            cur_obj.insert("proof".into(), JsonVal::Obj(proof_obj));
            cur_obj.insert("green".into(), JsonVal::Bool(true));
            atomic_write_private(
                &state_path,
                format!("{}\n", JsonVal::Obj(state.clone()).to_pretty_json()).as_bytes(),
                0o600,
            )?;
        }
        other => {
            return Err(DomainError::InvalidArgument(format!(
                "recovery: unknown subcommand `{other}` (expected status|capture|mark-green|_boot-files)"
            )));
        }
    }

    let mut out = String::new();
    for slot in ["CURRENT", "PREVIOUS-GREEN"] {
        match state.get(slot).and_then(JsonVal::as_obj) {
            Some(item) => {
                let id = item.get("id").and_then(JsonVal::as_str).unwrap_or("NONE");
                let green = usize::from(item.get("green").and_then(JsonVal::as_bool) == Some(true));
                out.push_str(&format!("{slot}={id}\n{slot}_GREEN={green}\n"));
            }
            None => out.push_str(&format!("{slot}=NONE\n")),
        }
    }
    Ok(out)
}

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
