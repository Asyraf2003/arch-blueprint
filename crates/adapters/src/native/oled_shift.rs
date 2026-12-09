use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use blueprint_domain::display::{
    oled_is_neutral, oled_validate_baseline, parse_xrandr_verbose, OledPanel, OledView,
    OLED_INTERVAL_SECS, OLED_OUTPUT, OLED_POSITIONS,
};
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::CommandRunner;

use super::json::{JsonParser, JsonVal};
use super::posix::{
    atomic_write_private, boottime_nanos, boottime_secs, current_uid, ensure_private_dir,
    install_stop_signals, read_proc_identity, send_sigkill, send_sigterm, sha256_hex,
    x11_compositor_owner, x11_server_identity, FileLockGuard,
};

fn is_wayland_oled() -> bool {
    super::wayland::is_wayland_active()
}

fn backend_name() -> &'static str {
    if is_wayland_oled() {
        "LABWC_NATIVE"
    } else {
        "PICOM_XRENDER"
    }
}

fn display_number() -> DomainResult<String> {
    if is_wayland_oled() {
        let wd = super::wayland::wayland_display_var()?;
        let safe: String = wd
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
            .collect();
        return Ok(format!("wl-{safe}"));
    }
    if env::var("XDG_SESSION_TYPE").ok().as_deref() == Some("wayland") {
        return Err(DomainError::Unsupported(
            "perlu sesi Wayland aktif (WAYLAND_DISPLAY) atau Xorg lokal (DISPLAY=:N).".into(),
        ));
    }
    let disp = env::var("DISPLAY").unwrap_or_default();
    let stripped = disp.strip_prefix(':').ok_or_else(|| {
        DomainError::Unsupported("perlu sesi Xorg lokal pada DISPLAY=:N.".into())
    })?;
    let num = stripped.strip_suffix(".0").unwrap_or(stripped);
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DomainError::Unsupported(
            "perlu sesi Xorg lokal pada DISPLAY=:N.".into(),
        ));
    }
    Ok(num.to_string())
}

fn oled_session_id() -> DomainResult<String> {
    if is_wayland_oled() {
        let wd = super::wayland::wayland_display_var()?;
        let (_, pid, start) = super::wayland::wayland_session_identity()?;
        return Ok(format!("wl:{wd}:{pid}:{start}"));
    }
    let num = display_number()?;
    let (_, pid, start) = x11_server_identity(&format!(":{num}"))?;
    Ok(format!(":{num}:{pid}:{start}"))
}

fn runtime_dir() -> DomainResult<PathBuf> {
    let base = env::var("XDG_RUNTIME_DIR")
        .map_err(|_| DomainError::Unsupported("XDG_RUNTIME_DIR tidak tersedia.".into()))?;
    if !base.starts_with('/') {
        return Err(DomainError::Unsupported(
            "XDG_RUNTIME_DIR tidak valid.".into(),
        ));
    }
    Ok(PathBuf::from(base)
        .join("arch-blueprint")
        .join(format!("oled-shift-{}", display_number()?)))
}

fn home_dir() -> DomainResult<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))
}

fn proof_path() -> DomainResult<PathBuf> {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().unwrap_or_else(|_| PathBuf::from("/tmp")).join(".local/state"));
    Ok(state.join("arch-blueprint/oled-shift/native-probe.json"))
}

fn lease_path() -> DomainResult<PathBuf> {
    Ok(runtime_dir()?.join("lease.json"))
}

fn plugin_path() -> DomainResult<PathBuf> {
    Ok(home_dir()?.join(".local/libexec/arch-blueprint/oled-render.so"))
}

fn source_hash() -> DomainResult<String> {
    let exe = env::current_exe()
        .map_err(|e| DomainError::Io(format!("current_exe: {e}")))?;
    let mut data = fs::read(&exe)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", exe.display())))?;
    if !is_wayland_oled() {
        let plugin = plugin_path()?;
        let plug_bytes = fs::read(&plugin)
            .map_err(|e| DomainError::Unsupported(format!("plugin OLED tidak terbaca ({}): {e}", plugin.display())))?;
        data.extend_from_slice(&plug_bytes);
    } else {
        data.extend_from_slice(b":labwc-native-oled-v1");
    }
    Ok(sha256_hex(&data))
}

fn read_private_json(path: &Path) -> DomainResult<JsonVal> {
    let meta = fs::symlink_metadata(path).map_err(|_| {
        DomainError::Unsupported(format!(
            "file status bukan file biasa milik pengguna: {}",
            path.display()
        ))
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() || meta.uid() != current_uid() {
        return Err(DomainError::Unsupported(format!(
            "file status bukan file biasa milik pengguna: {}",
            path.display()
        )));
    }
    if meta.len() > 16_384 {
        return Err(DomainError::Unsupported("file status terlalu besar.".into()));
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| DomainError::Io(format!("read {}: {e}", path.display())))?;
    JsonParser::parse(&raw)
        .ok_or_else(|| DomainError::Unsupported(format!("JSON status tidak valid: {}", path.display())))
}

fn kernel_edid(name: &str) -> DomainResult<Vec<u8>> {
    if name != OLED_OUTPUT {
        return Err(DomainError::Unsupported(
            "EDID kernel hanya untuk panel internal yang dimiliki.".into(),
        ));
    }
    let entries = fs::read_dir("/sys/class/drm")
        .map_err(|e| DomainError::Io(format!("read /sys/class/drm: {e}")))?;
    let suffix = format!("-{name}");
    let mut matches = Vec::new();
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(fname_str) = fname.to_str() else {
            continue;
        };
        let Some(card) = fname_str.strip_prefix("card").and_then(|s| s.strip_suffix(&suffix)) else {
            continue;
        };
        if card.is_empty() || !card.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let path = entry.path();
        if fs::read_to_string(path.join("status"))
            .map(|s| s.trim() == "connected")
            .unwrap_or(false)
        {
            matches.push(path);
        }
    }
    if matches.len() != 1 {
        return Err(DomainError::Unsupported(
            "konektor panel kernel tidak tunggal/aktif.".into(),
        ));
    }
    let raw = fs::read(matches[0].join("edid"))
        .map_err(|e| DomainError::Io(format!("read kernel edid: {e}")))?;
    let header = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];
    if raw.len() < 128
        || !raw.starts_with(&header)
        || raw.len() != 128 * (1 + raw[126] as usize)
        || raw.chunks(128).any(|blk| blk.iter().fold(0u8, |a, &b| a.wrapping_add(b)) != 0)
    {
        return Err(DomainError::Unsupported(
            "EDID panel kernel tidak lengkap/valid.".into(),
        ));
    }
    Ok(raw)
}

fn run_c_cmd<R: CommandRunner>(runner: &R, program: &str, args: &[&str]) -> DomainResult<String> {
    let out = runner.run(program, args)?;
    if !out.success() {
        let detail = if out.stderr.trim().is_empty() {
            out.stdout.trim()
        } else {
            out.stderr.trim()
        };
        return Err(DomainError::Unsupported(format!("{program}: {detail}")));
    }
    Ok(out.stdout)
}

fn snapshot<R: CommandRunner>(runner: &R) -> DomainResult<OledView> {
    if is_wayland_oled() {
        let val = super::wayland::labwc_outputs()?;
        let arr = val
            .get("outputs")
            .and_then(JsonVal::as_arr)
            .ok_or_else(|| DomainError::Unsupported("output Wayland tidak terbaca.".into()))?;
        let mut active = Vec::new();
        let mut panel_obj = None;
        for out in arr {
            let enabled = out.get("enabled").and_then(JsonVal::as_bool).unwrap_or(false);
            let name = out.get("name").and_then(JsonVal::as_str).unwrap_or("");
            if enabled && !name.is_empty() {
                active.push(name.to_string());
                if name == OLED_OUTPUT {
                    panel_obj = Some(out);
                }
            }
        }
        let Some(p) = panel_obj else {
            return Err(DomainError::Unsupported(
                "panel eDP-1 tidak aktif pada compositor Wayland.".into(),
            ));
        };
        let w = p.get("width").and_then(JsonVal::as_i64).unwrap_or(0) as i32;
        let h = p.get("height").and_then(JsonVal::as_i64).unwrap_or(0) as i32;
        if w <= 0 || h <= 0 {
            return Err(DomainError::Unsupported(
                "resolusi eDP-1 tidak valid pada compositor Wayland.".into(),
            ));
        }
        let edid = kernel_edid(OLED_OUTPUT)?;
        let edid_sha256 = sha256_hex(&edid);
        return Ok(OledView {
            active,
            frame: [w, h],
            panel: OledPanel {
                name: OLED_OUTPUT.to_string(),
                crtc: 0,
                edid_sha256,
                geometry: [w, h, 0, 0],
                orientation: "normal".to_string(),
                panning: false,
                filter: "bilinear".to_string(),
                matrix: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
        });
    }
    let text = run_c_cmd(runner, "xrandr", &["--current", "--verbose"])?;
    parse_xrandr_verbose(&text, Some(kernel_edid), sha256_hex)
}

fn initial_snapshot<R: CommandRunner>(runner: &R) -> DomainResult<OledView> {
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        match snapshot(runner) {
            Ok(v) => return Ok(v),
            Err(err) => {
                if !err.to_string().contains("identitas/transform/filter")
                    || Instant::now() >= deadline
                {
                    return Err(err);
                }
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
}

fn screen_on<R: CommandRunner>(runner: &R) -> DomainResult<bool> {
    if is_wayland_oled() {
        let val = super::wayland::labwc_dpms("status")?;
        return Ok(val.get("dpms").and_then(JsonVal::as_str) != Some("off"));
    }
    let out = run_c_cmd(runner, "xset", &["q"])?;
    Ok(out.lines().any(|l| l.trim() == "Monitor is On"))
}

fn panel_identity_json(p: &OledPanel) -> JsonVal {
    let mut m = BTreeMap::new();
    m.insert("crtc".into(), JsonVal::Num(p.crtc as f64));
    m.insert("edid".into(), JsonVal::Str(p.edid_sha256.clone()));
    m.insert(
        "geometry".into(),
        JsonVal::Arr(p.geometry.iter().map(|&v| JsonVal::Num(v as f64)).collect()),
    );
    m.insert("name".into(), JsonVal::Str(p.name.clone()));
    m.insert("orientation".into(), JsonVal::Str(p.orientation.clone()));
    m.insert("panning".into(), JsonVal::Bool(p.panning));
    JsonVal::Obj(m)
}

fn view_json(v: &OledView) -> JsonVal {
    let mut panel = match panel_identity_json(&v.panel) {
        JsonVal::Obj(m) => m,
        _ => unreachable!(),
    };
    panel.insert("filter".into(), JsonVal::Str(v.panel.filter.clone()));
    panel.insert(
        "matrix".into(),
        JsonVal::Arr(v.panel.matrix.iter().map(|&x| JsonVal::Num(x)).collect()),
    );
    let mut m = BTreeMap::new();
    m.insert(
        "active".into(),
        JsonVal::Arr(v.active.iter().cloned().map(JsonVal::Str).collect()),
    );
    m.insert(
        "frame".into(),
        JsonVal::Arr(v.frame.iter().map(|&x| JsonVal::Num(x as f64)).collect()),
    );
    m.insert("panel".into(), JsonVal::Obj(panel));
    JsonVal::Obj(m)
}

fn frame_json(frame: [i32; 2]) -> JsonVal {
    JsonVal::Arr(vec![JsonVal::Num(frame[0] as f64), JsonVal::Num(frame[1] as f64)])
}

fn renderer_alive(lease: &JsonVal) -> bool {
    let Some(r) = lease.get("renderer").and_then(JsonVal::as_obj) else {
        return false;
    };
    let Some(pid) = r.get("pid").and_then(JsonVal::as_i64) else {
        return false;
    };
    let Some(start) = r.get("start").and_then(JsonVal::as_str) else {
        return false;
    };
    read_proc_identity(pid as i32).is_some_and(|p| p.start_time == start)
}

fn render_status(lease: &JsonVal) -> DomainResult<JsonVal> {
    if is_wayland_oled() {
        let st = super::wayland::labwc_oled("status")?;
        let mut ack = BTreeMap::new();
        if let Some(pid) = lease
            .get("renderer")
            .and_then(|r| r.get("pid"))
            .cloned()
        {
            ack.insert("pid".into(), pid);
        }
        if let Some(s) = st.get("committed_serial").cloned() {
            ack.insert("serial".into(), s);
        }
        if let Some(off) = st.get("committed_offset").cloned() {
            ack.insert("offset".into(), off);
        }
        return Ok(JsonVal::Obj(ack));
    }
    if !renderer_alive(lease) {
        return Err(DomainError::Unsupported(
            "renderer OLED tidak lagi berjalan.".into(),
        ));
    }
    let ack = read_private_json(&runtime_dir()?.join("render-ack.json"))?;
    let expected_pid = lease
        .get("renderer")
        .and_then(|r| r.get("pid"))
        .and_then(JsonVal::as_i64);
    if ack.get("pid").and_then(JsonVal::as_i64) != expected_pid {
        return Err(DomainError::Unsupported(
            "ack bukan dari renderer milik worker ini.".into(),
        ));
    }
    Ok(ack)
}

fn repaint<R: CommandRunner>(runner: &R) -> DomainResult<()> {
    let disp = env::var("DISPLAY").unwrap_or_default();
    let suffix: String = disp
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let dest = format!("com.github.chjj.compton.{suffix}");
    let _ = run_c_cmd(
        runner,
        "busctl",
        &[
            "--user",
            "call",
            &dest,
            "/com/github/chjj/compton",
            "com.github.chjj.compton",
            "repaint",
        ],
    )?;
    Ok(())
}

fn render_offset<R: CommandRunner>(runner: &R, lease: &JsonVal, offset: (i32, i32)) -> DomainResult<()> {
    let serial = boottime_nanos();
    if is_wayland_oled() {
        let _ = super::wayland::labwc_oled(&format!("shift {} {} {serial}", offset.0, offset.1))?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(st) = super::wayland::labwc_oled("status") {
                let ack_serial = st
                    .get("committed_serial")
                    .and_then(JsonVal::as_f64)
                    .map(|v| v as u64);
                let ack_off = st
                    .get("committed_offset")
                    .and_then(JsonVal::as_arr)
                    .and_then(|arr| {
                        if arr.len() == 2 {
                            Some((arr[0].as_i64()? as i32, arr[1].as_i64()? as i32))
                        } else {
                            None
                        }
                    });
                if ack_serial == Some(serial) && ack_off == Some(offset) {
                    return Ok(());
                }
            }
            thread::sleep(Duration::from_millis(25));
        }
        return Err(DomainError::Unsupported(
            "Labwc tidak mengonfirmasi commit pixel-shift yang diminta.".into(),
        ));
    }
    let line = format!("{serial} {} {}\n", offset.0, offset.1);
    atomic_write_private(&runtime_dir()?.join("render-offset"), line.as_bytes(), 0o600)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if !renderer_alive(lease) {
            return Err(DomainError::Unsupported(
                "renderer OLED berhenti sebelum present.".into(),
            ));
        }
        if repaint(runner).is_ok() {
            if let Ok(ack) = render_status(lease) {
                let ack_serial = ack.get("serial").and_then(JsonVal::as_f64).map(|v| v as u64);
                let ack_off = ack.get("offset").and_then(JsonVal::as_arr).and_then(|arr| {
                    if arr.len() == 2 {
                        Some((arr[0].as_i64()? as i32, arr[1].as_i64()? as i32))
                    } else {
                        None
                    }
                });
                if ack_serial == Some(serial) && ack_off == Some(offset) {
                    return Ok(());
                }
            }
        }
        thread::sleep(Duration::from_millis(40));
    }
    Err(DomainError::Unsupported(
        "renderer tidak mengonfirmasi gambar yang diminta.".into(),
    ))
}

fn write_json_atomic(path: &Path, val: &JsonVal) -> DomainResult<()> {
    let text = format!("{}\n", val.to_pretty_json());
    atomic_write_private(path, text.as_bytes(), 0o600)
}

fn start_renderer<R: CommandRunner>(runner: &R, lease: &mut BTreeMap<String, JsonVal>) -> DomainResult<()> {
    if is_wayland_oled() {
        let (_, pid, start) = super::wayland::wayland_session_identity()?;
        let mut r_obj = BTreeMap::new();
        r_obj.insert("pid".into(), JsonVal::Num(pid as f64));
        r_obj.insert("start".into(), JsonVal::Str(start));
        r_obj.insert("backend".into(), JsonVal::Str("LABWC_NATIVE".into()));
        lease.insert("renderer".into(), JsonVal::Obj(r_obj));
        write_json_atomic(&lease_path()?, &JsonVal::Obj(lease.clone()))?;
        return render_offset(runner, &JsonVal::Obj(lease.clone()), (0, 0));
    }
    if x11_compositor_owner()? != 0 {
        return Err(DomainError::Unsupported(
            "compositor lain sudah aktif; tidak menggantikannya.".into(),
        ));
    }
    let plugin = plugin_path()?;
    let meta = fs::symlink_metadata(&plugin)
        .map_err(|_| DomainError::Unsupported("plugin OLED belum terpasang.".into()))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(DomainError::Unsupported("plugin OLED belum terpasang.".into()));
    }
    let rt = runtime_dir()?;
    let mut child = Command::new("/usr/bin/picom")
        .args([
            "--config=/dev/null",
            "--backend=xrender",
            "--vsync",
            "--no-use-damage",
            "--dbus",
            &format!("--plugins={}", plugin.display()),
        ])
        .env("BP_OLED_OFFSET_FILE", rt.join("render-offset"))
        .env("BP_OLED_ACK_FILE", rt.join("render-ack.json"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| DomainError::Io(format!("spawn picom: {e}")))?;

    let pid = child.id() as i32;
    let start = read_proc_identity(pid).map(|p| p.start_time);
    let mut r_obj = BTreeMap::new();
    r_obj.insert("pid".into(), JsonVal::Num(pid as f64));
    r_obj.insert(
        "start".into(),
        start
            .as_ref()
            .map(|s| JsonVal::Str(s.clone()))
            .unwrap_or(JsonVal::Null),
    );
    lease.insert("renderer".into(), JsonVal::Obj(r_obj));
    write_json_atomic(&lease_path()?, &JsonVal::Obj(lease.clone()))?;

    if start.is_none() {
        let _ = child.wait();
        return Err(DomainError::Unsupported("Picom gagal dimulai.".into()));
    }
    render_offset(runner, &JsonVal::Obj(lease.clone()), (0, 0))
}

fn stop_renderer(lease: &JsonVal) -> DomainResult<()> {
    if is_wayland_oled() {
        let _ = super::wayland::labwc_oled("reset");
        return Ok(());
    }
    if !renderer_alive(lease) {
        return Ok(());
    }
    let pid = lease
        .get("renderer")
        .and_then(|r| r.get("pid"))
        .and_then(JsonVal::as_i64)
        .ok_or_else(|| DomainError::Unsupported("PID renderer hilang.".into()))? as i32;
    let proc = read_proc_identity(pid).ok_or_else(|| {
        DomainError::Unsupported("identitas proses renderer tidak terbaca.".into())
    })?;
    let expected_plugin_arg = format!("--plugins={}", plugin_path()?.display());
    if !proc.cmdline.iter().any(|a| a == "/usr/bin/picom")
        || !proc.cmdline.iter().any(|a| a == &expected_plugin_arg)
    {
        return Err(DomainError::Unsupported(
            "identitas proses renderer berubah; tidak mengirim sinyal.".into(),
        ));
    }
    let _ = send_sigterm(pid);
    let deadline = Instant::now() + Duration::from_secs(5);
    while renderer_alive(lease) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(40));
    }
    if renderer_alive(lease) {
        let _ = send_sigkill(pid);
        thread::sleep(Duration::from_millis(120));
    }
    if renderer_alive(lease) {
        return Err(DomainError::Unsupported(
            "renderer belum berhenti; lease dipertahankan.".into(),
        ));
    }
    Ok(())
}

fn recover_inner() -> DomainResult<&'static str> {
    let lp = lease_path()?;
    if !lp.exists() {
        return Ok("NO_LEASE");
    }
    let lease = read_private_json(&lp)?;
    if lease.get("schema").and_then(JsonVal::as_i64) != Some(2) {
        return Err(DomainError::Unsupported(
            "lease RandR lama perlu dipulihkan helper versi sebelumnya sebelum upgrade.".into(),
        ));
    }
    stop_renderer(&lease)?;
    fs::remove_file(&lp).map_err(|e| DomainError::Io(format!("unlink lease: {e}")))?;
    Ok("RESTORED_RENDERER_STOPPED")
}

fn require_proof(view: &OledView) -> DomainResult<()> {
    let proof = read_private_json(&proof_path()?)?;
    let expected_hash = source_hash()?;
    let ok = proof.get("api_pass").and_then(JsonVal::as_bool) == Some(true)
        && proof.get("source_sha256").and_then(JsonVal::as_str) == Some(expected_hash.as_str())
        && proof.get("backend").and_then(JsonVal::as_str) == Some(backend_name())
        && proof.get("panel") == Some(&panel_identity_json(&view.panel))
        && proof.get("frame") == Some(&frame_json(view.frame));
    if !ok {
        return Err(DomainError::Unsupported(
            "jalankan oled test untuk helper/plugin dan panel ini terlebih dahulu.".into(),
        ));
    }
    Ok(())
}

fn shift_to<R: CommandRunner>(
    runner: &R,
    lease: &mut BTreeMap<String, JsonVal>,
    offset: (i32, i32),
) -> DomainResult<()> {
    let current = snapshot(runner)?;
    if lease.get("panel") != Some(&panel_identity_json(&current.panel))
        || lease.get("frame") != Some(&frame_json(current.frame))
        || current.active != [OLED_OUTPUT]
        || !oled_is_neutral(&current)
    {
        return Err(DomainError::Unsupported(
            "topologi/mode/transform berubah; worker berhenti tanpa menimpanya.".into(),
        ));
    }
    if lease.get("renderer").is_none_or(|v| matches!(v, JsonVal::Null)) {
        start_renderer(runner, lease)?;
    }
    let prev = lease
        .get("allowed_offsets")
        .and_then(JsonVal::as_arr)
        .and_then(|a| a.last())
        .cloned()
        .unwrap_or_else(|| JsonVal::Arr(vec![JsonVal::Num(0.0), JsonVal::Num(0.0)]));
    let lease_val = JsonVal::Obj(lease.clone());
    let ack = render_status(&lease_val)?;
    if ack.get("offset") != Some(&prev) {
        return Err(DomainError::Unsupported(
            "offset renderer diubah pihak lain; worker berhenti.".into(),
        ));
    }
    let next_val = JsonVal::Arr(vec![JsonVal::Num(offset.0 as f64), JsonVal::Num(offset.1 as f64)]);
    lease.insert("allowed_offsets".into(), JsonVal::Arr(vec![prev, next_val.clone()]));
    write_json_atomic(&lease_path()?, &JsonVal::Obj(lease.clone()))?;
    render_offset(runner, &JsonVal::Obj(lease.clone()), offset)?;
    lease.insert("allowed_offsets".into(), JsonVal::Arr(vec![next_val]));
    write_json_atomic(&lease_path()?, &JsonVal::Obj(lease.clone()))?;
    Ok(())
}

struct RecoverGuard;
impl Drop for RecoverGuard {
    fn drop(&mut self) {
        let _ = recover_inner();
    }
}

fn execute_worker<R: CommandRunner>(runner: &R, probe: bool) -> DomainResult<String> {
    let stopped = install_stop_signals();
    let rt = runtime_dir()?;
    ensure_private_dir(&rt)?;
    let _lock = FileLockGuard::try_acquire(&rt.join("lock"))
        .ok_or_else(|| DomainError::Unsupported("worker/uji OLED lain masih berjalan.".into()))?;

    if lease_path()?.exists() {
        let _ = recover_inner()?;
    }
    let view = initial_snapshot(runner)?;
    oled_validate_baseline(&view)?;
    if probe && !screen_on(runner)? {
        return Err(DomainError::Unsupported(
            "layar harus menyala untuk memulai uji.".into(),
        ));
    }
    let src_hash = source_hash()?;
    if !probe {
        require_proof(&view)?;
    } else {
        let mut p = BTreeMap::new();
        p.insert("api_pass".into(), JsonVal::Bool(false));
        p.insert("source_sha256".into(), JsonVal::Str(src_hash.clone()));
        write_json_atomic(&proof_path()?, &JsonVal::Obj(p))?;
    }

    let sess = oled_session_id()?;
    let mut lease = BTreeMap::new();
    lease.insert("schema".into(), JsonVal::Num(2.0));
    lease.insert("session".into(), JsonVal::Str(sess.clone()));
    lease.insert("panel".into(), panel_identity_json(&view.panel));
    lease.insert("frame".into(), frame_json(view.frame));
    lease.insert("source_sha256".into(), JsonVal::Str(src_hash.clone()));
    lease.insert("interval_seconds".into(), JsonVal::Num(OLED_INTERVAL_SECS as f64));
    lease.insert(
        "allowed_offsets".into(),
        JsonVal::Arr(vec![JsonVal::Arr(vec![JsonVal::Num(0.0), JsonVal::Num(0.0)])]),
    );
    lease.insert("renderer".into(), JsonVal::Null);
    write_json_atomic(&lease_path()?, &JsonVal::Obj(lease.clone()))?;

    let mut completed: Vec<JsonVal> = Vec::new();
    let mut out = String::new();
    {
        let _recover_guard = RecoverGuard;
        if screen_on(runner)? {
            start_renderer(runner, &mut lease)?;
        }
        if probe {
            let mut seq: Vec<(i32, i32)> = OLED_POSITIONS[1..].to_vec();
            seq.push(OLED_POSITIONS[0]);
            for offset in seq {
                if stopped.load(Ordering::SeqCst) || !screen_on(runner)? {
                    return Err(DomainError::Unsupported(
                        "uji dihentikan atau layar tidak lagi menyala.".into(),
                    ));
                }
                shift_to(runner, &mut lease, offset)?;
                completed.push(JsonVal::Arr(vec![
                    JsonVal::Num(offset.0 as f64),
                    JsonVal::Num(offset.1 as f64),
                ]));
                println!("PROBE_OFFSET={},{}", offset.0, offset.1);
                for _ in 0..20 {
                    if stopped.load(Ordering::SeqCst) {
                        return Err(DomainError::Unsupported(
                            "uji dihentikan; memulihkan posisi awal.".into(),
                        ));
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            }
        } else {
            let mut index = 0usize;
            let mut last = boottime_secs();
            while !stopped.load(Ordering::SeqCst) {
                for _ in 0..(OLED_INTERVAL_SECS * 10) {
                    if stopped.load(Ordering::SeqCst) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                if oled_session_id()? != sess {
                    return Err(DomainError::Unsupported(
                        "server X11 berubah; menunggu startup sesi baru.".into(),
                    ));
                }
                let now = boottime_secs();
                let elapsed = now - last;
                last = now;
                if !screen_on(runner)? {
                    continue;
                }
                index = if elapsed > (OLED_INTERVAL_SECS as f64) * 1.5 {
                    0
                } else {
                    (index + 1) % OLED_POSITIONS.len()
                };
                let off = OLED_POSITIONS[index];
                shift_to(runner, &mut lease, off)?;
                println!("OLED_OFFSET={},{}", off.0, off.1);
            }
        }
    }

    if probe {
        let after = snapshot(runner)?;
        if after != view {
            return Err(DomainError::Unsupported(
                "konfigurasi panel berubah selama uji; tidak membuat proof PASS.".into(),
            ));
        }
        let mut proof = BTreeMap::new();
        proof.insert("schema".into(), JsonVal::Num(2.0));
        proof.insert("api_pass".into(), JsonVal::Bool(true));
        proof.insert("source_sha256".into(), JsonVal::Str(src_hash));
        proof.insert("backend".into(), JsonVal::Str(backend_name().into()));
        proof.insert("panel".into(), panel_identity_json(&view.panel));
        proof.insert("frame".into(), frame_json(view.frame));
        proof.insert("offsets".into(), JsonVal::Arr(completed));
        proof.insert("interval_seconds".into(), JsonVal::Num(OLED_INTERVAL_SECS as f64));
        proof.insert("restored".into(), JsonVal::Bool(true));
        proof.insert("physical_pixels_verified".into(), JsonVal::Bool(false));
        proof.insert("burn_in_benefit_measured".into(), JsonVal::Bool(false));
        write_json_atomic(&proof_path()?, &JsonVal::Obj(proof))?;
        out.push_str("OLED_NATIVE_API=PASS\nOLED_SHIFT=OFF\nVISUAL_ACCEPTANCE=PENDING\n");
    }
    Ok(out)
}

pub fn run_oled_shift<R: CommandRunner>(runner: &R, args: &[String]) -> DomainResult<String> {
    match args.first().map(String::as_str) {
        Some("status") if args.len() == 1 => {
            let cfg = env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home_dir().unwrap_or_else(|_| PathBuf::from("/tmp")).join(".config"));
            let autostart = if is_wayland_oled() {
                cfg.join("labwc/autostart")
            } else {
                cfg.join("openbox/autostart")
            };
            let installed = fs::read_to_string(&autostart)
                .map(|t| t.contains("oled") && t.contains("_session"))
                .unwrap_or(false);
            let mut result = BTreeMap::new();
            result.insert("interval_seconds".into(), JsonVal::Num(OLED_INTERVAL_SECS as f64));
            result.insert("radius_px".into(), JsonVal::Num(1.0));
            result.insert("backend".into(), JsonVal::Str(backend_name().into()));
            result.insert(
                "startup".into(),
                JsonVal::Str(if installed {
                    if is_wayland_oled() {
                        "LABWC_EVERY_SESSION".into()
                    } else {
                        "OPENBOX_EVERY_SESSION".into()
                    }
                } else {
                    "NOT_INSTALLED".into()
                }),
            );
            result.insert("pc_modes".into(), JsonVal::Str("INDEPENDENT".into()));
            result.insert("panel_health".into(), JsonVal::Str("UNMEASURED".into()));
            result.insert("native_api".into(), JsonVal::Str("UNVERIFIED".into()));

            match snapshot(runner).and_then(|view| {
                result.insert("display".into(), view_json(&view));
                require_proof(&view)?;
                result.insert(
                    "native_api".into(),
                    JsonVal::Str("PASS_FOR_THIS_SOURCE_AND_PANEL".into()),
                );
                let lp = lease_path()?;
                if lp.exists() {
                    let lease = read_private_json(&lp)?;
                    if lease.get("renderer").is_some_and(|v| !matches!(v, JsonVal::Null)) {
                        result.insert("render".into(), render_status(&lease)?);
                    } else {
                        result.insert("render".into(), JsonVal::Str("WAIT_FOR_SCREEN".into()));
                    }
                }
                Ok(())
            }) {
                Ok(()) => {}
                Err(err) => {
                    result.insert("reason".into(), JsonVal::Str(err.to_string()));
                }
            }
            Ok(format!("{}\n", JsonVal::Obj(result).to_pretty_json()))
        }
        Some("ready") if args.len() == 1 => {
            let _ = oled_session_id()?;
            let view = snapshot(runner)?;
            oled_validate_baseline(&view)?;
            require_proof(&view)?;
            Ok("OLED_READY=YES\n".into())
        }
        Some("probe") if args.len() == 1 => execute_worker(runner, true),
        Some("run") if args.len() == 1 => execute_worker(runner, false),
        Some("active-session") if args.len() == 1 => {
            let lease = read_private_json(&lease_path()?)?;
            let view = snapshot(runner)?;
            require_proof(&view)?;
            let src_hash = source_hash()?;
            if lease.get("session").and_then(JsonVal::as_str) != Some(oled_session_id()?.as_str())
                || lease.get("source_sha256").and_then(JsonVal::as_str) != Some(src_hash.as_str())
                || lease.get("panel") != Some(&panel_identity_json(&view.panel))
                || lease.get("frame") != Some(&frame_json(view.frame))
                || view.active != [OLED_OUTPUT]
                || !oled_is_neutral(&view)
            {
                return Err(DomainError::Unsupported(
                    "worker bukan pemilik sesi/panel ini.".into(),
                ));
            }
            if lease.get("renderer").is_some_and(|v| !matches!(v, JsonVal::Null)) {
                let ack = render_status(&lease)?;
                let allowed = lease
                    .get("allowed_offsets")
                    .and_then(JsonVal::as_arr)
                    .unwrap_or(&[]);
                if !ack.get("offset").is_some_and(|o| allowed.contains(o)) {
                    return Err(DomainError::Unsupported(
                        "offset renderer tidak cocok dengan lease.".into(),
                    ));
                }
            } else if screen_on(runner)? {
                return Err(DomainError::Unsupported(
                    "renderer belum siap untuk layar yang menyala.".into(),
                ));
            }
            Ok("OLED_SESSION=ACTIVE\n".into())
        }
        Some("recover") if args.len() == 1 => {
            let rt = runtime_dir()?;
            ensure_private_dir(&rt)?;
            let _lock = FileLockGuard::try_acquire(&rt.join("lock")).ok_or_else(|| {
                DomainError::Unsupported("worker/uji OLED lain masih berjalan.".into())
            })?;
            let state = recover_inner()?;
            Ok(format!("OLED_RECOVERY={state}\n"))
        }
        _ => Err(DomainError::InvalidArgument(
            "oled-shift: status|ready|probe|run|active-session|recover".into(),
        )),
    }
}
