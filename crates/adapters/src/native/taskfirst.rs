use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use blueprint_domain::network::{TaskfirstFeedback, TaskfirstFeedbackAction};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::CommandRunner;

use super::json::{JsonParser, JsonVal};
use super::posix::{
    atomic_write_private, boottime_secs, ensure_private_dir, install_stop_signals, FileLockGuard,
};

const IFB: &str = "ifb_bp_tf0";
const STATE_DIR: &str = "/run/arch-blueprint-taskfirst";
const OWNER_FILE: &str = "/run/arch-blueprint-taskfirst/owner.json";
const LOCK_FILE: &str = "/run/arch-blueprint-taskfirst/lock";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Candidate {
    iface: String,
    kind: String,
    gateway: String,
    uuid: String,
}

fn run_cmd<R: CommandRunner>(runner: &R, program: &str, args: &[&str]) -> DomainResult<String> {
    let out = runner.run(program, args)?;
    if !out.success() {
        let detail = if out.stderr.trim().is_empty() {
            out.stdout.trim()
        } else {
            out.stderr.trim()
        };
        return Err(DomainError::CommandFailed {
            program: format!("{program} {}", args.join(" ")),
            code: out.status_code,
            stderr: detail.to_string(),
        });
    }
    Ok(out.stdout)
}

fn iface_exists(name: &str) -> bool {
    Path::new("/sys/class/net").join(name).exists()
}

fn qdiscs<R: CommandRunner>(runner: &R, iface: &str) -> Vec<JsonVal> {
    let Ok(out) = runner.run("tc", &["-j", "qdisc", "show", "dev", iface]) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    JsonParser::parse(&out.stdout)
        .and_then(|v| match v {
            JsonVal::Arr(a) => Some(a),
            _ => None,
        })
        .unwrap_or_default()
}

fn has_foreign_qdisc<R: CommandRunner>(runner: &R, iface: &str) -> bool {
    let allowed = ["noqueue", "mq", "fq_codel", "pfifo_fast", "clsact", "ingress"];
    for q in qdiscs(runner, iface) {
        let kind = q.get("kind").and_then(JsonVal::as_str).unwrap_or("");
        if !allowed.contains(&kind) {
            return true;
        }
    }
    false
}

fn discover_candidate<R: CommandRunner>(runner: &R) -> Option<Candidate> {
    let routes_raw = run_cmd(runner, "ip", &["-j", "-4", "route", "show", "default"]).ok()?;
    let routes = JsonParser::parse(&routes_raw)?;
    let arr = routes.as_arr()?;
    let mut best: Option<(i64, String, String)> = None;
    for r in arr {
        let dev = r.get("dev").and_then(JsonVal::as_str)?;
        let gw = r.get("gateway").and_then(JsonVal::as_str)?;
        let metric = r.get("metric").and_then(JsonVal::as_i64).unwrap_or(0);
        if dev.starts_with("wg")
            || dev.starts_with("tun")
            || dev.starts_with("tailscale")
            || dev == "bp-hotspot0"
            || dev == IFB
        {
            continue;
        }
        if best.as_ref().is_none_or(|(m, _, _)| metric < *m) {
            best = Some((metric, dev.to_string(), gw.to_string()));
        }
    }
    let (_, iface, gateway) = best?;

    let state = runner
        .run("nmcli", &["-g", "GENERAL.STATE,GENERAL.TYPE,GENERAL.CON-UUID", "device", "show", &iface])
        .ok()
        .filter(|o| o.success())?
        .stdout;
    let lines: Vec<&str> = state.lines().map(str::trim).collect();
    if lines.len() < 3 || !lines[0].starts_with("100") {
        return None;
    }
    let kind = lines[1];
    if kind != "wifi" && kind != "ethernet" {
        return None;
    }
    let uuid = lines[2];
    if uuid.is_empty() {
        return None;
    }
    Some(Candidate {
        iface,
        kind: kind.to_string(),
        gateway,
        uuid: uuid.to_string(),
    })
}

fn read_bytes(iface: &str) -> Option<(u64, u64)> {
    let root = Path::new("/sys/class/net").join(iface).join("statistics");
    let rx = fs::read_to_string(root.join("rx_bytes")).ok()?.trim().parse::<u64>().ok()?;
    let tx = fs::read_to_string(root.join("tx_bytes")).ok()?.trim().parse::<u64>().ok()?;
    Some((rx, tx))
}

fn read_phy_mbps<R: CommandRunner>(runner: &R, iface: &str, kind: &str) -> Option<f64> {
    if kind == "ethernet" {
        let speed = fs::read_to_string(format!("/sys/class/net/{iface}/speed"))
            .ok()?
            .trim()
            .parse::<f64>()
            .ok()?;
        return (speed > 0.0).then_some(speed);
    }
    let out = runner.run("iw", &["dev", iface, "link"]).ok()?;
    if !out.success() {
        return None;
    }
    let mut best: Option<f64> = None;
    for line in out.stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("tx bitrate:")
            .or_else(|| trimmed.strip_prefix("rx bitrate:"))
        {
            if let Some(num_str) = rest.split_whitespace().next() {
                if let Ok(v) = num_str.parse::<f64>() {
                    if v.is_finite() && v > 0.0 {
                        best = Some(best.map_or(v, |prev| prev.min(v)));
                    }
                }
            }
        }
    }
    best
}

fn ping_gateway_ms<R: CommandRunner>(runner: &R, iface: &str, gateway: &str) -> Option<f64> {
    let out = runner
        .run("ping", &["-n", "-q", "-I", iface, "-c", "1", "-W", "1", gateway])
        .ok()?;
    if !out.success() {
        return None;
    }
    for line in out.stdout.lines() {
        if let Some((_, rhs)) = line.split_once("rtt min/avg/max/mdev = ") {
            let parts: Vec<&str> = rhs.split('/').collect();
            if parts.len() >= 2 {
                if let Ok(avg) = parts[1].parse::<f64>() {
                    if avg.is_finite() && avg >= 0.0 {
                        return Some(avg);
                    }
                }
            }
        }
    }
    None
}

fn remove_owned<R: CommandRunner>(runner: &R, iface: Option<&str>) -> DomainResult<()> {
    if let Some(dev) = iface {
        if iface_exists(dev) {
            let _ = runner.run("tc", &["qdisc", "del", "dev", dev, "root"]);
            let _ = runner.run("tc", &["qdisc", "del", "dev", dev, "ingress"]);
        }
    }
    if iface_exists(IFB) {
        let _ = runner.run("tc", &["qdisc", "del", "dev", IFB, "root"]);
        let _ = runner.run("ip", &["link", "del", "dev", IFB]);
    }
    let _ = fs::remove_file(OWNER_FILE);
    Ok(())
}

fn write_owner(cand: &Candidate, rate: Option<f64>) -> DomainResult<()> {
    let mut m = BTreeMap::new();
    m.insert("iface".into(), JsonVal::Str(cand.iface.clone()));
    m.insert("kind".into(), JsonVal::Str(cand.kind.clone()));
    m.insert("gateway".into(), JsonVal::Str(cand.gateway.clone()));
    m.insert("uuid".into(), JsonVal::Str(cand.uuid.clone()));
    m.insert("ifb".into(), JsonVal::Str(IFB.into()));
    m.insert(
        "rate_mbps".into(),
        rate.map(JsonVal::Num).unwrap_or(JsonVal::Null),
    );
    let text = format!("{}\n", JsonVal::Obj(m).to_pretty_json());
    atomic_write_private(Path::new(OWNER_FILE), text.as_bytes(), 0o600)
}

fn apply_cake<R: CommandRunner>(runner: &R, cand: &Candidate, rate_mbps: Option<f64>) -> DomainResult<()> {
    let bw_arg = rate_mbps.map(|r| format!("{}mbit", (r * 1000.0).round() as u64 / 1000));
    let mut egress: Vec<&str> = vec!["qdisc", "replace", "dev", &cand.iface, "root", "cake", "diffserv4", "triple-isolate", "nat", "wash"];
    if let Some(ref bw) = bw_arg {
        egress.push("bandwidth");
        egress.push(bw.as_str());
    } else {
        egress.push("unlimited");
    }
    run_cmd(runner, "tc", &egress)?;

    if !iface_exists(IFB) {
        run_cmd(runner, "ip", &["link", "add", "name", IFB, "type", "ifb"])?;
    }
    run_cmd(runner, "ip", &["link", "set", "dev", IFB, "up"])?;

    let mut ingress: Vec<&str> = vec!["qdisc", "replace", "dev", IFB, "root", "cake", "diffserv4", "triple-isolate", "nat", "ingress", "wash"];
    if let Some(ref bw) = bw_arg {
        ingress.push("bandwidth");
        ingress.push(bw.as_str());
    } else {
        ingress.push("unlimited");
    }
    run_cmd(runner, "tc", &ingress)?;

    let _ = runner.run("tc", &["qdisc", "replace", "dev", &cand.iface, "handle", "ffff:", "ingress"]);
    let _ = runner.run("tc", &["filter", "del", "dev", &cand.iface, "parent", "ffff:"]);
    run_cmd(
        runner,
        "tc",
        &[
            "filter",
            "add",
            "dev",
            &cand.iface,
            "parent",
            "ffff:",
            "protocol",
            "all",
            "u32",
            "match",
            "u32",
            "0",
            "0",
            "action",
            "mirred",
            "egress",
            "redirect",
            "dev",
            IFB,
        ],
    )?;
    write_owner(cand, rate_mbps)?;
    Ok(())
}

fn recover_existing<R: CommandRunner>(runner: &R) -> DomainResult<String> {
    let prev_iface = fs::read_to_string(OWNER_FILE)
        .ok()
        .and_then(|raw| JsonParser::parse(&raw))
        .and_then(|v| v.get("iface").and_then(JsonVal::as_str).map(String::from));
    remove_owned(runner, prev_iface.as_deref())?;
    Ok(format!(
        "TASKFIRST_RECOVER=PASS (iface={})\n",
        prev_iface.as_deref().unwrap_or("none")
    ))
}

pub fn run_taskfirst<R: CommandRunner>(runner: &R, args: &[String]) -> DomainResult<String> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => Ok(
            "taskfirst [status|recover|run]\n\
             CAKE + IFB adaptive QoS controller (Rust native).\n"
                .into(),
        ),
        None | Some("status") => {
            if let Ok(raw) = fs::read_to_string(OWNER_FILE) {
                Ok(format!("TASKFIRST=ACTIVE\n{raw}"))
            } else if let Some(cand) = discover_candidate(runner) {
                Ok(format!(
                    "TASKFIRST=IDLE\nCANDIDATE_IFACE={}\nCANDIDATE_KIND={}\nCANDIDATE_GW={}\n",
                    cand.iface, cand.kind, cand.gateway
                ))
            } else {
                Ok("TASKFIRST=IDLE\nCANDIDATE=NONE\n".into())
            }
        }
        Some("recover") => {
            ensure_private_dir(Path::new(STATE_DIR))?;
            let _lock = FileLockGuard::acquire_blocking(Path::new(LOCK_FILE))?;
            recover_existing(runner)
        }
        Some("run") => {
            let stopped = install_stop_signals();
            ensure_private_dir(Path::new(STATE_DIR))?;
            let _lock = FileLockGuard::acquire_blocking(Path::new(LOCK_FILE))?;
            let _ = recover_existing(runner)?;

            let mut owned: Option<Candidate> = None;
            let mut feedback = TaskfirstFeedback::default();

            while !stopped.load(Ordering::SeqCst) {
                let cand = discover_candidate(runner);
                if owned != cand {
                    if let Some(prev) = owned.take() {
                        let _ = remove_owned(runner, Some(&prev.iface));
                    }
                    feedback = TaskfirstFeedback::default();
                    if let Some(ref c) = cand {
                        if !has_foreign_qdisc(runner, &c.iface) {
                            if let Err(err) = apply_cake(runner, c, None) {
                                eprintln!("taskfirst attach failed: {err}");
                                let _ = remove_owned(runner, Some(&c.iface));
                            } else {
                                println!("TASKFIRST=ATTACHED iface={} kind={}", c.iface, c.kind);
                                owned = Some(c.clone());
                            }
                        }
                    }
                } else if let Some(ref c) = owned {
                    let now = boottime_secs();
                    let phy = read_phy_mbps(runner, &c.iface, &c.kind);
                    let traffic = feedback.observe(now, read_bytes(&c.iface), phy);
                    let rtt = ping_gateway_ms(runner, &c.iface, &c.gateway);
                    let (action, reason) = feedback.update(now, rtt, traffic, phy);
                    if action == TaskfirstFeedbackAction::Changed {
                        if let Err(err) = apply_cake(runner, c, feedback.rate()) {
                            eprintln!("taskfirst adjust ({reason}) failed: {err}");
                            let _ = remove_owned(runner, Some(&c.iface));
                            owned = None;
                            feedback = TaskfirstFeedback::default();
                        }
                    }
                }

                for _ in 0..20 {
                    if stopped.load(Ordering::SeqCst) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }

            if let Some(prev) = owned {
                let _ = remove_owned(runner, Some(&prev.iface));
            }
            Ok("TASKFIRST=STOPPED\n".into())
        }
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "taskfirst: unknown subcommand `{other}` (expected status|recover|run)"
        ))),
    }
}
