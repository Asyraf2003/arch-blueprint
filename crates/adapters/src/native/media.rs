use std::collections::BTreeMap;
use std::env;
use std::ffi::{c_char, c_int, c_long, c_uchar, c_ulong, c_void, CStr, CString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use blueprint_domain::media::{
    build_mic_ai_filter_conf_with_backend, build_spatial_filter_conf,
    build_speaker_anc_filter_conf_with_backend, build_speaker_oem_filter_conf,
    classify_input_device, classify_output_device, is_virtual_blueprint_node, parse_media_args,
    plan_media_routing, AudioOverrideMode, CaptureStreamInfo, InputDeviceKind, InputTarget,
    MediaAction, MediaOverrides, MicPreset, OutputDeviceKind, OutputTarget, PlaybackStreamInfo,
    RoutingPlan, ToggleOverride, X11WindowInfo, AUDIO_HELP, DEEPFILTER_LADSPA_PATH, KEMAR_IR_SHA,
    LAPTOP_ALSA_SINK, LAPTOP_ALSA_SOURCE, MEDIA_HELP, MIC_AI_IDLE_SECS, MIC_AI_SOURCE, OEM_IR_SHA,
    OUTPUT_DSP_IDLE_SECS, SPATIAL_SINK, SPEAKER_ANC_SINK, SPEAKER_OEM_SINK,
};
use blueprint_domain::sync::escape_json_string;
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::{
    atomic_write_private, ensure_private_dir, install_stop_signals, read_proc_identity,
    send_sigterm, send_sigusr1, sha256_hex, wait_fd_readable, DlLib, FileLockGuard,
};

const PR_SET_PDEATHSIG: c_int = 1;
const SIGTERM: c_int = 15;
const SIGUSR1: c_int = 10;
const F_GETFL: c_int = 3;
const F_SETFL: c_int = 4;
const O_NONBLOCK: c_int = 0o4000;

static MEDIA_WAKEUP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_media_wakeup(_sig: c_int) {
    MEDIA_WAKEUP.store(true, Ordering::SeqCst);
}

extern "C" {
    fn prctl(option: c_int, arg2: c_ulong, arg3: c_ulong, arg4: c_ulong, arg5: c_ulong) -> c_int;
    fn getppid() -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
}

// --- Paths & Persistence ---

fn home_dir() -> DomainResult<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))
}

fn runtime_media_dir() -> DomainResult<PathBuf> {
    let runtime = env::var("XDG_RUNTIME_DIR")
        .map_err(|_| DomainError::Unsupported("XDG_RUNTIME_DIR tidak tersedia.".into()))?;
    let dir = PathBuf::from(runtime).join("arch-blueprint/media");
    ensure_private_dir(&dir)?;
    Ok(dir)
}

fn overrides_path() -> DomainResult<PathBuf> {
    Ok(runtime_media_dir()?.join("overrides.json"))
}

fn status_path() -> DomainResult<PathBuf> {
    Ok(runtime_media_dir()?.join("status.json"))
}

fn daemon_pid_path() -> DomainResult<PathBuf> {
    Ok(runtime_media_dir()?.join("daemon.pid"))
}

fn find_ir_asset(filename: &str, expected_sha: &str) -> DomainResult<PathBuf> {
    let home = home_dir()?;
    let candidates = [
        home.join(".local/share/easyeffects/irs").join(filename),
        home.join("projects/arch-blueprint/desired/host/zenbook/audio/irs")
            .join(filename),
    ];
    for cand in &candidates {
        if cand.is_file() {
            let bytes = fs::read(cand)
                .map_err(|e| DomainError::Io(format!("read {}: {e}", cand.display())))?;
            if sha256_hex(&bytes) == expected_sha {
                return Ok(cand.clone());
            }
        }
    }
    Err(DomainError::NotFound(format!(
        "aset IR `{filename}` tidak ditemukan atau checksum SHA-256 tidak cocok."
    )))
}

fn read_proc_rss_kib(pid: u32) -> Option<u64> {
    let text = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    None
}

fn format_mib(kib: u64) -> String {
    format!("{:.1} MiB", (kib as f64) / 1024.0)
}

// --- Overrides Read/Write ---

pub fn load_overrides() -> MediaOverrides {
    let Ok(path) = overrides_path() else {
        return MediaOverrides::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return MediaOverrides::default();
    };
    let Some(val) = JsonParser::parse(&raw) else {
        return MediaOverrides::default();
    };
    let mut ov = MediaOverrides::default();
    if let Some(s) = val.get("output").and_then(JsonVal::as_str) {
        if let Some(m) = AudioOverrideMode::parse(s) {
            ov.output = m;
        }
    }
    if let Some(s) = val.get("spatial").and_then(JsonVal::as_str) {
        if let Some(t) = ToggleOverride::parse(s) {
            ov.spatial = t;
        }
    }
    if let Some(s) = val.get("speaker_oem").and_then(JsonVal::as_str) {
        if let Some(t) = ToggleOverride::parse(s) {
            ov.speaker_oem = t;
        }
    }
    if let Some(s) = val.get("mic_ai").and_then(JsonVal::as_str) {
        if let Some(t) = ToggleOverride::parse(s) {
            ov.mic_ai = t;
        }
    }
    if let Some(s) = val.get("speaker_anc").and_then(JsonVal::as_str) {
        if let Some(t) = ToggleOverride::parse(s) {
            ov.speaker_anc = t;
        }
    }
    if let Some(s) = val.get("mic_preset").and_then(JsonVal::as_str) {
        if let Some(p) = MicPreset::parse(s) {
            ov.mic_preset = p;
        }
    }
    if let Some(b) = val.get("locked").and_then(JsonVal::as_bool) {
        ov.locked = b;
    }
    if let Some(b) = val.get("scoped_to_call").and_then(JsonVal::as_bool) {
        ov.scoped_to_call = b;
    }
    if let Some(b) = val.get("scoped_to_media").and_then(JsonVal::as_bool) {
        ov.scoped_to_media = b;
    }
    if let Some(b) = val.get("saw_call_active").and_then(JsonVal::as_bool) {
        ov.saw_call_active = b;
    }
    if let Some(b) = val.get("saw_media_active").and_then(JsonVal::as_bool) {
        ov.saw_media_active = b;
    }
    ov
}

pub fn save_overrides(ov: &MediaOverrides) -> DomainResult<()> {
    let path = overrides_path()?;
    atomic_write_private(&path, ov.to_json().as_bytes(), 0o600)
}

fn live_daemon_pid() -> Option<i32> {
    let path = daemon_pid_path().ok()?;
    let raw = fs::read_to_string(path).ok()?;
    let (pid_s, start_s) = raw.trim().split_once(':')?;
    let pid: i32 = pid_s.parse().ok()?;
    let info = read_proc_identity(pid)?;
    if info.start_time == start_s {
        Some(pid)
    } else {
        None
    }
}

fn ensure_daemon_running() -> DomainResult<Option<i32>> {
    if let Some(pid) = live_daemon_pid() {
        return Ok(Some(pid));
    }
    // Try starting the user service cleanly; if not installed yet, continue gracefully.
    let _ = Command::new("systemctl")
        .args(["--user", "start", "blueprint-media.service"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    for _ in 0..30 {
        if let Some(pid) = live_daemon_pid() {
            return Ok(Some(pid));
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(None)
}

fn wake_daemon_and_wait() {
    let before_gen = read_status_generation();
    if let Ok(Some(pid)) = ensure_daemon_running() {
        let _ = send_sigusr1(pid);
        for _ in 0..80 {
            if read_status_generation() != before_gen {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

fn read_status_generation() -> i64 {
    status_path()
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| JsonParser::parse(&raw))
        .and_then(|v| v.get("generation").and_then(JsonVal::as_i64))
        .unwrap_or(0)
}

// --- X11 Window Title Inspector (lazy dlopen libX11.so.6, zero subprocess) ---

struct X11Guard {
    dpy: *mut c_void,
    close_fn: unsafe extern "C" fn(*mut c_void) -> c_int,
}

impl Drop for X11Guard {
    fn drop(&mut self) {
        if !self.dpy.is_null() {
            unsafe { (self.close_fn)(self.dpy) };
        }
    }
}

fn list_x11_windows() -> Vec<X11WindowInfo> {
    if super::wayland::is_wayland_active() {
        return super::wayland::labwc_list_windows()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !w.title.is_empty())
            .map(|w| X11WindowInfo {
                pid: (w.pid > 0).then_some(w.pid),
                title: w.title,
            })
            .collect();
    }
    if env::var("DISPLAY").unwrap_or_default().is_empty() {
        return Vec::new();
    }
    let Ok(x11) = DlLib::open("libX11.so.6") else {
        return Vec::new();
    };
    type OpenDisplayFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type CloseDisplayFn = unsafe extern "C" fn(*mut c_void) -> c_int;
    type DefaultRootFn = unsafe extern "C" fn(*mut c_void) -> c_ulong;
    type InternAtomFn = unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong;
    type GetPropFn = unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_ulong,
        c_long,
        c_long,
        c_int,
        c_ulong,
        *mut c_ulong,
        *mut c_int,
        *mut c_ulong,
        *mut c_ulong,
        *mut *mut c_uchar,
    ) -> c_int;
    type FreeFn = unsafe extern "C" fn(*mut c_void) -> c_int;

    unsafe {
        let (Ok(x_open), Ok(x_close), Ok(x_root), Ok(x_atom), Ok(x_prop), Ok(x_free)) = (
            x11.symbol::<OpenDisplayFn>("XOpenDisplay"),
            x11.symbol::<CloseDisplayFn>("XCloseDisplay"),
            x11.symbol::<DefaultRootFn>("XDefaultRootWindow"),
            x11.symbol::<InternAtomFn>("XInternAtom"),
            x11.symbol::<GetPropFn>("XGetWindowProperty"),
            x11.symbol::<FreeFn>("XFree"),
        ) else {
            return Vec::new();
        };

        let raw_dpy = x_open(std::ptr::null());
        if raw_dpy.is_null() {
            return Vec::new();
        }
        let guard = X11Guard {
            dpy: raw_dpy,
            close_fn: x_close,
        };
        let root = x_root(guard.dpy);
        let intern = |name: &str| -> c_ulong {
            let Ok(c) = CString::new(name) else {
                return 0;
            };
            x_atom(guard.dpy, c.as_ptr(), 1)
        };
        let atom_list = intern("_NET_CLIENT_LIST");
        let atom_wm_name = intern("_NET_WM_NAME");
        let atom_utf8 = intern("UTF8_STRING");
        let atom_pid = intern("_NET_WM_PID");
        if atom_list == 0 {
            return Vec::new();
        }

        const ANY_PROP_TYPE: c_ulong = 0;
        const XA_CARDINAL: c_ulong = 6;
        const XA_STRING: c_ulong = 31;
        const XA_WM_NAME: c_ulong = 39;

        let mut actual_type: c_ulong = 0;
        let mut actual_fmt: c_int = 0;
        let mut nitems: c_ulong = 0;
        let mut bytes_after: c_ulong = 0;
        let mut data: *mut c_uchar = std::ptr::null_mut();

        let rc = x_prop(
            guard.dpy,
            root,
            atom_list,
            0,
            1024,
            0,
            ANY_PROP_TYPE,
            &mut actual_type,
            &mut actual_fmt,
            &mut nitems,
            &mut bytes_after,
            &mut data,
        );
        if rc != 0 || data.is_null() || actual_fmt != 32 || nitems == 0 {
            if !data.is_null() {
                x_free(data as *mut c_void);
            }
            return Vec::new();
        }

        let win_slice = std::slice::from_raw_parts(data as *const c_ulong, nitems as usize);
        let windows: Vec<c_ulong> = win_slice.to_vec();
        x_free(data as *mut c_void);

        let read_str_prop = |win: c_ulong, prop: c_ulong, req_type: c_ulong| -> Option<String> {
            if prop == 0 {
                return None;
            }
            let mut at: c_ulong = 0;
            let mut af: c_int = 0;
            let mut ni: c_ulong = 0;
            let mut ba: c_ulong = 0;
            let mut ptr: *mut c_uchar = std::ptr::null_mut();
            let r = x_prop(
                guard.dpy,
                win,
                prop,
                0,
                512,
                0,
                req_type,
                &mut at,
                &mut af,
                &mut ni,
                &mut ba,
                &mut ptr,
            );
            if r != 0 || ptr.is_null() || af != 8 || ni == 0 {
                if !ptr.is_null() {
                    x_free(ptr as *mut c_void);
                }
                return None;
            }
            let bytes = std::slice::from_raw_parts(ptr, ni as usize);
            let s = String::from_utf8_lossy(bytes)
                .trim_end_matches('\0')
                .to_string();
            x_free(ptr as *mut c_void);
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        };

        let read_pid_prop = |win: c_ulong| -> Option<i32> {
            if atom_pid == 0 {
                return None;
            }
            let mut at: c_ulong = 0;
            let mut af: c_int = 0;
            let mut ni: c_ulong = 0;
            let mut ba: c_ulong = 0;
            let mut ptr: *mut c_uchar = std::ptr::null_mut();
            let r = x_prop(
                guard.dpy,
                win,
                atom_pid,
                0,
                1,
                0,
                XA_CARDINAL,
                &mut at,
                &mut af,
                &mut ni,
                &mut ba,
                &mut ptr,
            );
            if r != 0 || ptr.is_null() || af != 32 || ni == 0 {
                if !ptr.is_null() {
                    x_free(ptr as *mut c_void);
                }
                return None;
            }
            let pid = *(ptr as *const c_ulong) as i32;
            x_free(ptr as *mut c_void);
            (pid > 0).then_some(pid)
        };

        let mut out = Vec::with_capacity(windows.len());
        for win in windows {
            let title = read_str_prop(win, atom_wm_name, atom_utf8)
                .or_else(|| read_str_prop(win, XA_WM_NAME, XA_STRING));
            if let Some(title) = title {
                out.push(X11WindowInfo {
                    pid: read_pid_prop(win),
                    title,
                });
            }
        }
        out
    }
}

// --- Pulse/PipeWire Live State Queries ---

#[derive(Debug, Clone)]
struct PulseEndpoint {
    index: u32,
    name: String,
    description: String,
    active_port: String,
    channels: usize,
    mute: bool,
    volume_pct: String,
    state: String,
    form_factor: String,
    profile_hint: String,
    device_api: String,
}

#[derive(Debug, Clone)]
struct LiveAudioGraph {
    hw_sink: PulseEndpoint,
    hw_source: PulseEndpoint,
    mic_ai_mute: Option<bool>,
    out_kind: OutputDeviceKind,
    in_kind: InputDeviceKind,
    playbacks: Vec<PlaybackStreamInfo>,
    captures: Vec<CaptureStreamInfo>,
}

fn run_pactl(args: &[&str]) -> DomainResult<String> {
    let out = Command::new("pactl")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| DomainError::Io(format!("pactl {}: {e}", args.join(" "))))?;
    if !out.status.success() {
        return Err(DomainError::CommandFailed {
            program: format!("pactl {}", args.join(" ")),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_volume_pct(ep: &JsonVal) -> String {
    let Some(vol) = ep.get("volume").and_then(JsonVal::as_obj) else {
        return "?".into();
    };
    for val in vol.values() {
        if let Some(pct) = val.get("value_percent").and_then(JsonVal::as_str) {
            return pct.to_string();
        }
    }
    "?".into()
}

fn parse_endpoints(raw_json: &str) -> Vec<PulseEndpoint> {
    let Some(JsonVal::Arr(arr)) = JsonParser::parse(raw_json) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let name = item
            .get("name")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string();
        if name.is_empty() {
            continue;
        }
        let index = item.get("index").and_then(JsonVal::as_i64).unwrap_or(0) as u32;
        let description = item
            .get("description")
            .and_then(JsonVal::as_str)
            .unwrap_or(&name)
            .to_string();
        let active_port = item
            .get("active_port")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string();
        let channel_map = item
            .get("channel_map")
            .and_then(JsonVal::as_str)
            .unwrap_or("");
        let channels = if channel_map.is_empty() {
            2
        } else {
            channel_map.split(',').count()
        };
        let mute = item.get("mute").and_then(JsonVal::as_bool).unwrap_or(false);
        let state = item
            .get("state")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string();
        let props = item.get("properties");
        let prop_s = |k: &str| -> String {
            props
                .and_then(|p| p.get(k))
                .and_then(JsonVal::as_str)
                .unwrap_or("")
                .to_string()
        };
        let form_factor = prop_s("device.form_factor");
        let profile_hint = {
            let p1 = prop_s("api.bluez5.profile");
            if !p1.is_empty() {
                p1
            } else {
                prop_s("bluez5.profile")
            }
        };
        let device_api = prop_s("device.api");
        out.push(PulseEndpoint {
            index,
            name,
            description,
            active_port,
            channels,
            mute,
            volume_pct: parse_volume_pct(&item),
            state,
            form_factor,
            profile_hint,
            device_api,
        });
    }
    out
}

fn pick_physical_endpoint(
    endpoints: &[PulseEndpoint],
    default_name: &str,
    fallback_name: &str,
) -> Option<PulseEndpoint> {
    let physicals: Vec<&PulseEndpoint> = endpoints
        .iter()
        .filter(|e| !e.name.ends_with(".monitor") && !is_virtual_blueprint_node(&e.name))
        .collect();
    if let Some(exact) = physicals.iter().find(|e| e.name == default_name) {
        return Some((*exact).clone());
    }
    if let Some(running) = physicals.iter().find(|e| e.state == "RUNNING") {
        return Some((*running).clone());
    }
    if let Some(fb) = physicals.iter().find(|e| e.name == fallback_name) {
        return Some((*fb).clone());
    }
    physicals
        .iter()
        .find(|e| matches!(e.device_api.as_str(), "alsa" | "bluez5"))
        .or_else(|| physicals.first())
        .map(|e| (*e).clone())
}

fn inspect_live_graph() -> DomainResult<LiveAudioGraph> {
    let default_sink = run_pactl(&["get-default-sink"])?.trim().to_string();
    let default_source = run_pactl(&["get-default-source"])?.trim().to_string();

    let sinks = parse_endpoints(&run_pactl(&["-f", "json", "list", "sinks"])?);
    let sources = parse_endpoints(&run_pactl(&["-f", "json", "list", "sources"])?);

    let hw_sink = pick_physical_endpoint(&sinks, &default_sink, LAPTOP_ALSA_SINK)
        .ok_or_else(|| DomainError::NotFound("tidak ada output fisik PipeWire.".into()))?;
    let hw_source = pick_physical_endpoint(&sources, &default_source, LAPTOP_ALSA_SOURCE)
        .ok_or_else(|| DomainError::NotFound("tidak ada input fisik PipeWire.".into()))?;

    let mut sink_idx_map = BTreeMap::new();
    for s in sinks {
        sink_idx_map.insert(s.index, s.name);
    }

    let mic_ai_mute = sources
        .iter()
        .find(|s| s.name == MIC_AI_SOURCE)
        .map(|s| s.mute);

    let mut source_idx_map = BTreeMap::new();
    for s in sources {
        source_idx_map.insert(s.index, s.name);
    }

    let mut playbacks = Vec::new();
    if let Ok(raw) = run_pactl(&["-f", "json", "list", "sink-inputs"]) {
        if let Some(JsonVal::Arr(arr)) = JsonParser::parse(&raw) {
            for item in arr {
                let index = item.get("index").and_then(JsonVal::as_i64).unwrap_or(-1);
                if index < 0 {
                    continue;
                }
                let sink_index = item.get("sink").and_then(JsonVal::as_i64).unwrap_or(0) as u32;
                let sink_name = sink_idx_map
                    .get(&sink_index)
                    .cloned()
                    .unwrap_or_default();
                let corked = item
                    .get("corked")
                    .and_then(JsonVal::as_bool)
                    .unwrap_or(false);
                let props = item.get("properties");
                let prop_s = |k: &str| -> String {
                    props
                        .and_then(|p| p.get(k))
                        .and_then(JsonVal::as_str)
                        .unwrap_or("")
                        .to_string()
                };
                let pid = prop_s("application.process.id").parse::<i32>().ok();
                playbacks.push(PlaybackStreamInfo {
                    index: index as u32,
                    sink_index,
                    sink_name,
                    app_name: prop_s("application.name"),
                    binary: prop_s("application.process.binary"),
                    media_name: prop_s("media.name"),
                    media_role: prop_s("media.role"),
                    node_name: prop_s("node.name"),
                    pid,
                    corked,
                });
            }
        }
    }

    let mut captures = Vec::new();
    if let Ok(raw) = run_pactl(&["-f", "json", "list", "source-outputs"]) {
        if let Some(JsonVal::Arr(arr)) = JsonParser::parse(&raw) {
            for item in arr {
                let index = item.get("index").and_then(JsonVal::as_i64).unwrap_or(-1);
                if index < 0 {
                    continue;
                }
                let source_index = item
                    .get("source")
                    .and_then(JsonVal::as_i64)
                    .unwrap_or(0) as u32;
                let source_name = source_idx_map
                    .get(&source_index)
                    .cloned()
                    .unwrap_or_default();
                let corked = item
                    .get("corked")
                    .and_then(JsonVal::as_bool)
                    .unwrap_or(false);
                let props = item.get("properties");
                let prop_s = |k: &str| -> String {
                    props
                        .and_then(|p| p.get(k))
                        .and_then(JsonVal::as_str)
                        .unwrap_or("")
                        .to_string()
                };
                let pid = prop_s("application.process.id").parse::<i32>().ok();
                captures.push(CaptureStreamInfo {
                    index: index as u32,
                    source_index,
                    source_name,
                    app_name: prop_s("application.name"),
                    binary: prop_s("application.process.binary"),
                    media_name: prop_s("media.name"),
                    media_role: prop_s("media.role"),
                    node_name: prop_s("node.name"),
                    pid,
                    corked,
                });
            }
        }
    }

    let out_kind = classify_output_device(
        &hw_sink.name,
        &hw_sink.active_port,
        hw_sink.channels,
        &hw_sink.form_factor,
        &hw_sink.profile_hint,
    );
    let in_kind = classify_input_device(&hw_source.name, &hw_source.active_port);

    Ok(LiveAudioGraph {
        hw_sink,
        hw_source,
        mic_ai_mute,
        out_kind,
        in_kind,
        playbacks,
        captures,
    })
}

// --- On-Demand PipeWire Filter-Chain Worker Pool (0 MiB RAM when idle!) ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum WorkerKind {
    Spatial,
    SpeakerOem,
    SpeakerAnc,
    MicAi,
}

impl WorkerKind {
    fn key(self) -> &'static str {
        match self {
            Self::Spatial => "spatial",
            Self::SpeakerOem => "speaker_oem",
            Self::SpeakerAnc => "speaker_anc",
            Self::MicAi => "mic_ai",
        }
    }

    fn node_name(self) -> &'static str {
        match self {
            Self::Spatial => SPATIAL_SINK,
            Self::SpeakerOem => SPEAKER_OEM_SINK,
            Self::SpeakerAnc => SPEAKER_ANC_SINK,
            Self::MicAi => MIC_AI_SOURCE,
        }
    }

    fn is_source(self) -> bool {
        matches!(self, Self::MicAi)
    }

    fn idle_timeout(self) -> Duration {
        match self {
            Self::MicAi => Duration::from_secs(MIC_AI_IDLE_SECS),
            _ => Duration::from_secs(OUTPUT_DSP_IDLE_SECS),
        }
    }
}

struct ManagedWorker {
    child: Child,
    target: String,
    preset: Option<MicPreset>,
    last_needed: Instant,
}

impl ManagedWorker {
    fn is_alive(&mut self) -> bool {
        self.child.try_wait().ok().flatten().is_none()
    }

    fn stop(&mut self) {
        if self.is_alive() {
            let _ = send_sigterm(self.child.id() as i32);
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                if self.child.try_wait().ok().flatten().is_some() {
                    return;
                }
                thread::sleep(Duration::from_millis(25));
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

struct WorkerPool {
    dir: PathBuf,
    workers: BTreeMap<WorkerKind, ManagedWorker>,
}

impl WorkerPool {
    fn new(dir: PathBuf) -> Self {
        Self { dir, workers: BTreeMap::new() }
    }

    fn node_ready(kind: WorkerKind) -> bool {
        let list_arg = if kind.is_source() { "sources" } else { "sinks" };
        run_pactl(&["list", "short", list_arg])
            .map(|out| out.lines().any(|l| l.contains(kind.node_name())))
            .unwrap_or(false)
    }

    fn ensure_worker(
        &mut self,
        kind: WorkerKind,
        target: &str,
        preset: Option<MicPreset>,
    ) -> DomainResult<bool> {
        if let Some(existing) = self.workers.get_mut(&kind) {
            if existing.is_alive()
                && existing.target == target
                && existing.preset == preset
                && Self::node_ready(kind)
            {
                existing.last_needed = Instant::now();
                return Ok(true);
            }
            existing.stop();
            self.workers.remove(&kind);
        }

        let conf_text = match kind {
            WorkerKind::Spatial => {
                let irs = find_ir_asset("Blueprint-KEMAR30.irs", KEMAR_IR_SHA)?;
                build_spatial_filter_conf(&irs.to_string_lossy(), target)
            }
            WorkerKind::SpeakerOem => {
                let irs =
                    find_ir_asset("BlueprintOEM-Dynamic-Balanced-90e204a0.irs", OEM_IR_SHA)?;
                build_speaker_oem_filter_conf(&irs.to_string_lossy(), target)
            }
            WorkerKind::SpeakerAnc => build_speaker_anc_filter_conf_with_backend(
                target,
                Path::new(DEEPFILTER_LADSPA_PATH).is_file(),
            ),
            WorkerKind::MicAi => build_mic_ai_filter_conf_with_backend(
                preset.unwrap_or(MicPreset::Natural),
                target,
                Path::new(DEEPFILTER_LADSPA_PATH).is_file(),
            ),
        };

        let conf_path = self.dir.join(format!("{}.conf", kind.key()));
        let log_path = self.dir.join(format!("{}.log", kind.key()));
        atomic_write_private(&conf_path, conf_text.as_bytes(), 0o600)?;
        let log_file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&log_path)
            .map_err(|e| DomainError::Io(format!("open {}: {e}", log_path.display())))?;
        let log_err = log_file
            .try_clone()
            .map_err(|e| DomainError::Io(format!("clone log: {e}")))?;

        let parent_pid = std::process::id() as c_int;
        let mut cmd = Command::new("/usr/bin/pipewire");
        cmd.args(["-c", &conf_path.to_string_lossy()])
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err));
        unsafe {
            cmd.pre_exec(move || {
                if prctl(PR_SET_PDEATHSIG, SIGTERM as c_ulong, 0, 0, 0) != 0
                    || getppid() != parent_pid
                {
                    return Err(io::Error::other("media daemon parent hilang"));
                }
                Ok(())
            });
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| DomainError::Io(format!("spawn pipewire filter {}: {e}", kind.key())))?;

        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(Some(status)) = child.try_wait() {
                let err_tail = fs::read_to_string(&log_path).unwrap_or_default();
                return Err(DomainError::Unsupported(format!(
                    "filter PipeWire `{}` gagal start (exit={status}): {}",
                    kind.key(),
                    err_tail.trim()
                )));
            }
            if Self::node_ready(kind) {
                self.workers.insert(
                    kind,
                    ManagedWorker {
                        child,
                        target: target.to_string(),
                        preset,
                        last_needed: Instant::now(),
                    },
                );
                return Ok(true);
            }
            thread::sleep(Duration::from_millis(40));
        }

        let _ = send_sigterm(child.id() as i32);
        let _ = child.wait();
        Err(DomainError::Unsupported(format!(
            "filter PipeWire `{}` tidak muncul dalam 3 detik.",
            kind.key()
        )))
    }

    fn retire_if_idle(
        &mut self,
        kind: WorkerKind,
        immediate: bool,
        hw_fallback: &str,
        graph: &LiveAudioGraph,
    ) {
        let should_stop = match self.workers.get_mut(&kind) {
            Some(w) => !w.is_alive() || immediate || w.last_needed.elapsed() >= kind.idle_timeout(),
            None => false,
        };
        if !should_stop {
            return;
        }
        // Evacuate any streams still pointing to this virtual node before tearing it down.
        let vnode = kind.node_name();
        if kind.is_source() {
            for c in &graph.captures {
                if c.source_name == vnode {
                    let _ = run_pactl(&[
                        "move-source-output",
                        &c.index.to_string(),
                        hw_fallback,
                    ]);
                }
            }
        } else {
            for s in &graph.playbacks {
                if s.sink_name == vnode {
                    let _ = run_pactl(&[
                        "move-sink-input",
                        &s.index.to_string(),
                        hw_fallback,
                    ]);
                }
            }
        }
        if let Some(mut w) = self.workers.remove(&kind) {
            w.stop();
        }
    }

    fn stop_all(&mut self) {
        let keys: Vec<WorkerKind> = self.workers.keys().copied().collect();
        for k in keys {
            if let Some(mut w) = self.workers.remove(&k) {
                w.stop();
            }
        }
    }

    fn worker_metrics_json(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        for (&kind, w) in &mut self.workers {
            if w.is_alive() {
                let pid = w.child.id();
                let rss_kib = read_proc_rss_kib(pid).unwrap_or(0);
                out.push(format!(
                    "{{\"kind\":{},\"node\":{},\"pid\":{},\"rss_kib\":{},\"target\":{}}}",
                    escape_json_string(kind.key()),
                    escape_json_string(kind.node_name()),
                    pid,
                    rss_kib,
                    escape_json_string(&w.target),
                ));
            }
        }
        out
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn send_media_notify(summary: &str, body: &str) {
    let Some(session) = super::posix::active_graphical_session() else {
        return;
    };
    let mut cmd = Command::new("notify-send");
    session.apply_env(&mut cmd);
    let _ = cmd
        .args([
            "-a",
            "zenbook-media",
            "-t",
            "2200",
            "-h",
            "string:x-dunst-stack-tag:zenbook-media",
            summary,
            body,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Sends a shortcut-triggered audio feature notification on the `zenbook-feature` stack tag
/// so daemon context toasts (`zenbook-media`) never overwrite explicit user key feedback.
fn send_feature_notify(summary: &str, body: &str) {
    let Some(session) = super::posix::active_graphical_session() else {
        return;
    };
    let mut cmd = Command::new("notify-send");
    session.apply_env(&mut cmd);
    let _ = cmd
        .args([
            "-a",
            "zenbook-shortcut",
            "-t",
            "2200",
            "-h",
            "string:x-dunst-stack-tag:zenbook-feature",
            summary,
            body,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn spawn_pactl_subscribe() -> DomainResult<Child> {
    let parent_pid = std::process::id() as c_int;
    let mut cmd = Command::new("pactl");
    cmd.arg("subscribe")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(move || {
            if prctl(PR_SET_PDEATHSIG, SIGTERM as c_ulong, 0, 0, 0) != 0
                || getppid() != parent_pid
            {
                return Err(io::Error::other("media daemon parent hilang"));
            }
            Ok(())
        });
    }
    let child = cmd
        .spawn()
        .map_err(|e| DomainError::Io(format!("spawn pactl subscribe: {e}")))?;
    if let Some(ref stdout) = child.stdout {
        let fd = stdout.as_raw_fd();
        unsafe {
            let flags = fcntl(fd, F_GETFL);
            if flags >= 0 {
                fcntl(fd, F_SETFL, flags | O_NONBLOCK);
            }
        }
    }
    Ok(child)
}

const AUDIO_ACTIVE_DMA_LATENCY_US: i32 = 50;
const DMA_LATENCY_IDLE_SECS: u64 = 2;

/// True when any hardware ALSA PCM substream currently has active DMA (`state: RUNNING`).
fn any_alsa_pcm_running() -> bool {
    let Ok(cards) = fs::read_dir("/proc/asound") else {
        return false;
    };
    for card in cards.flatten() {
        if !card.file_name().to_string_lossy().starts_with("card") {
            continue;
        }
        let Ok(pcms) = fs::read_dir(card.path()) else {
            continue;
        };
        for pcm in pcms.flatten() {
            if !pcm.file_name().to_string_lossy().starts_with("pcm") {
                continue;
            }
            let Ok(subs) = fs::read_dir(pcm.path()) else {
                continue;
            };
            for sub in subs.flatten() {
                if !sub.file_name().to_string_lossy().starts_with("sub") {
                    continue;
                }
                if let Ok(status) = fs::read_to_string(sub.path().join("status")) {
                    if status.starts_with("state: RUNNING") {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Holds Linux PM QoS `/dev/cpu_dma_latency` below AMD Krackan C3 (300 us) while audio is
/// active so `snd_hda_intel` (0000:63:00.6) never hits HDA DMA FIFO error 0x28, and closes
/// the fd automatically after idle so C3 battery savings remain intact.
struct DmaLatencyGuard {
    file: Option<fs::File>,
    last_active: Instant,
}

impl DmaLatencyGuard {
    fn new() -> Self {
        Self {
            file: None,
            last_active: Instant::now(),
        }
    }

    fn is_held(&self) -> bool {
        self.file.is_some()
    }

    fn update(&mut self, audio_active: bool) {
        if audio_active {
            self.last_active = Instant::now();
            if self.file.is_none() {
                if let Ok(mut f) = OpenOptions::new().write(true).open("/dev/cpu_dma_latency") {
                    if f.write_all(&AUDIO_ACTIVE_DMA_LATENCY_US.to_ne_bytes()).is_ok() {
                        self.file = Some(f);
                    }
                }
            }
        } else if self.file.is_some()
            && self.last_active.elapsed() >= Duration::from_secs(DMA_LATENCY_IDLE_SECS)
        {
            self.file = None;
        }
    }
}

fn write_live_status(
    path: &Path,
    generation: i64,
    graph: &LiveAudioGraph,
    plan: &RoutingPlan,
    overrides: &MediaOverrides,
    pool: &mut WorkerPool,
    dma_latency_guard: bool,
    last_error: Option<&str>,
) {
    let daemon_pid = std::process::id();
    let daemon_rss_kib = read_proc_rss_kib(daemon_pid).unwrap_or(0);
    let workers_json = pool.worker_metrics_json().join(",");

    let sink_routes_json: Vec<String> = plan
        .sink_routes
        .iter()
        .map(|r| {
            format!(
                "{{\"index\":{},\"app\":{},\"intent\":{},\"target\":{},\"reason\":{}}}",
                r.stream_index,
                escape_json_string(&r.app_label),
                escape_json_string(r.intent.as_str()),
                escape_json_string(r.target.as_str()),
                escape_json_string(&r.reason),
            )
        })
        .collect();

    let source_routes_json: Vec<String> = plan
        .source_routes
        .iter()
        .map(|r| {
            format!(
                "{{\"index\":{},\"app\":{},\"intent\":{},\"target\":{},\"reason\":{}}}",
                r.stream_index,
                escape_json_string(&r.app_label),
                escape_json_string(r.intent.as_str()),
                escape_json_string(r.target.as_str()),
                escape_json_string(&r.reason),
            )
        })
        .collect();

    let err_field = last_error
        .map(|e| format!(",\"last_error\":{}", escape_json_string(e)))
        .unwrap_or_default();

    let payload = format!(
        "{{\"generation\":{generation},\"daemon_pid\":{daemon_pid},\"daemon_rss_kib\":{daemon_rss_kib},\
          \"output_device_kind\":{},\"output_device_label\":{},\"output_sink\":{},\"output_port\":{},\"output_vol\":{},\"output_mute\":{},\
          \"input_device_kind\":{},\"input_device_label\":{},\"input_source\":{},\"input_vol\":{},\"input_mute\":{},\
          \"context\":{},\"has_call\":{},\"has_media\":{},\
          \"need_spatial\":{},\"need_speaker_oem\":{},\"need_speaker_anc\":{},\"need_mic_ai\":{},\
          \"override_output\":{},\"override_spatial\":{},\"override_speaker_oem\":{},\"override_mic_ai\":{},\"override_speaker_anc\":{},\"mic_preset\":{},\"override_locked\":{},\
          \"dma_latency_guard\":{},\
          \"workers\":[{workers_json}],\"sink_routes\":[{}],\"source_routes\":[{}]{err_field}}}\n",
        escape_json_string(graph.out_kind.as_str()),
        escape_json_string(graph.out_kind.human_label()),
        escape_json_string(&graph.hw_sink.name),
        escape_json_string(&graph.hw_sink.active_port),
        escape_json_string(&graph.hw_sink.volume_pct),
        graph.hw_sink.mute,
        escape_json_string(graph.in_kind.as_str()),
        escape_json_string(graph.in_kind.human_label()),
        escape_json_string(&graph.hw_source.name),
        escape_json_string(&graph.hw_source.volume_pct),
        graph.hw_source.mute,
        escape_json_string(&plan.primary_context),
        plan.has_active_call,
        plan.has_active_media,
        plan.need_spatial,
        plan.need_speaker_oem,
        plan.need_speaker_anc,
        plan.need_mic_ai,
        escape_json_string(overrides.output.as_str()),
        escape_json_string(overrides.spatial.as_str()),
        escape_json_string(overrides.speaker_oem.as_str()),
        escape_json_string(overrides.mic_ai.as_str()),
        escape_json_string(overrides.speaker_anc.as_str()),
        escape_json_string(overrides.mic_preset.as_str()),
        overrides.locked,
        dma_latency_guard,
        sink_routes_json.join(","),
        source_routes_json.join(","),
    );
    let _ = atomic_write_private(path, payload.as_bytes(), 0o600);
}

fn sync_once(
    pool: &mut WorkerPool,
    dma_guard: &mut DmaLatencyGuard,
    st_path: &Path,
    generation: &mut i64,
    prev_notify_key: &mut Option<String>,
) -> DomainResult<()> {
    let graph = inspect_live_graph()?;
    let audio_active = graph.hw_sink.state == "RUNNING"
        || graph.hw_sink.state == "IDLE"
        || graph.hw_source.state == "RUNNING"
        || graph.hw_source.state == "IDLE"
        || graph.playbacks.iter().any(|p| !p.corked)
        || graph.captures.iter().any(|c| !c.corked)
        || any_alsa_pcm_running();
    dma_guard.update(audio_active);
    let windows = list_x11_windows();
    let mut overrides = load_overrides();
    let plan = plan_media_routing(
        graph.out_kind,
        graph.in_kind,
        &graph.playbacks,
        &graph.captures,
        &windows,
        &overrides,
    );

    // Track active sessions and persist automatic expiration once a seen call/media session ends.
    let mut ov_changed = false;
    if overrides.scoped_to_call && plan.has_active_call && !overrides.saw_call_active {
        overrides.saw_call_active = true;
        ov_changed = true;
    }
    if overrides.scoped_to_media && plan.has_active_media && !overrides.saw_media_active {
        overrides.saw_media_active = true;
        ov_changed = true;
    }
    if plan.expired_call_overrides {
        overrides.mic_ai = ToggleOverride::Auto;
        overrides.speaker_anc = ToggleOverride::Auto;
        overrides.scoped_to_call = false;
        overrides.saw_call_active = false;
        ov_changed = true;
    }
    if plan.expired_media_overrides {
        overrides.output = AudioOverrideMode::Auto;
        overrides.spatial = ToggleOverride::Auto;
        overrides.speaker_oem = ToggleOverride::Auto;
        overrides.scoped_to_media = false;
        overrides.saw_media_active = false;
        ov_changed = true;
    }
    if ov_changed {
        let _ = save_overrides(&overrides);
    }

    let mut last_err: Option<String> = None;

    // 1. Ensure needed PipeWire filter-chain workers are active (0 MiB when unneeded!).
    let spatial_ok = if plan.need_spatial {
        match pool.ensure_worker(WorkerKind::Spatial, &graph.hw_sink.name, None) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(e.to_string());
                false
            }
        }
    } else {
        let immediate = overrides.output == AudioOverrideMode::ForceRaw
            || overrides.spatial == ToggleOverride::ForceOff;
        pool.retire_if_idle(WorkerKind::Spatial, immediate, &graph.hw_sink.name, &graph);
        false
    };

    let oem_ok = if plan.need_speaker_oem {
        match pool.ensure_worker(WorkerKind::SpeakerOem, &graph.hw_sink.name, None) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(e.to_string());
                false
            }
        }
    } else {
        let immediate = overrides.output == AudioOverrideMode::ForceRaw
            || overrides.speaker_oem == ToggleOverride::ForceOff;
        pool.retire_if_idle(
            WorkerKind::SpeakerOem,
            immediate,
            &graph.hw_sink.name,
            &graph,
        );
        false
    };

    let anc_ok = if plan.need_speaker_anc {
        match pool.ensure_worker(WorkerKind::SpeakerAnc, &graph.hw_sink.name, None) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(e.to_string());
                false
            }
        }
    } else {
        let immediate = overrides.speaker_anc == ToggleOverride::ForceOff;
        pool.retire_if_idle(
            WorkerKind::SpeakerAnc,
            immediate,
            &graph.hw_sink.name,
            &graph,
        );
        false
    };

    let mic_ok = if plan.need_mic_ai {
        match pool.ensure_worker(
            WorkerKind::MicAi,
            &graph.hw_source.name,
            Some(overrides.mic_preset),
        ) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(e.to_string());
                false
            }
        }
    } else {
        let immediate = overrides.mic_ai == ToggleOverride::ForceOff
            || overrides.mic_preset == MicPreset::Raw;
        pool.retire_if_idle(WorkerKind::MicAi, immediate, &graph.hw_source.name, &graph);
        false
    };

    // Keep physical mute synced two-way onto virtual Mic AI source so WirePlumber
    // saved state can never leave `blueprint_mic_ai` stuck muted when hardware mic is unmuted.
    if mic_ok && graph.mic_ai_mute != Some(graph.hw_source.mute) {
        let flag = if graph.hw_source.mute { "1" } else { "0" };
        let _ = run_pactl(&["set-source-mute", MIC_AI_SOURCE, flag]);
    }

    // 2. Apply per-stream output routing (idempotent: only move if current sink differs).
    for route in &plan.sink_routes {
        let desired_node = match route.target {
            OutputTarget::DirectHardware => graph.hw_sink.name.as_str(),
            OutputTarget::DspSpatial if spatial_ok => SPATIAL_SINK,
            OutputTarget::DspSpeakerOem if oem_ok => SPEAKER_OEM_SINK,
            OutputTarget::DspSpeakerAnc if anc_ok => SPEAKER_ANC_SINK,
            _ => graph.hw_sink.name.as_str(),
        };
        if let Some(stream) = graph
            .playbacks
            .iter()
            .find(|p| p.index == route.stream_index)
        {
            if stream.sink_name != desired_node {
                let _ = run_pactl(&[
                    "move-sink-input",
                    &route.stream_index.to_string(),
                    desired_node,
                ]);
            }
        }
    }

    // 3. Apply per-stream mic routing (idempotent).
    for route in &plan.source_routes {
        let desired_node = match route.target {
            InputTarget::DirectHardware => graph.hw_source.name.as_str(),
            InputTarget::MicAi if mic_ok => MIC_AI_SOURCE,
            _ => graph.hw_source.name.as_str(),
        };
        if let Some(cap) = graph
            .captures
            .iter()
            .find(|c| c.index == route.stream_index)
        {
            if cap.source_name != desired_node {
                let _ = run_pactl(&[
                    "move-source-output",
                    &route.stream_index.to_string(),
                    desired_node,
                ]);
            }
        }
    }

    // 4. Concise Dunst notification ONLY on major device or context transitions (A5).
    let dsp_tag = if plan.need_spatial {
        "Spatial AI"
    } else if plan.need_speaker_oem {
        "OEM Tuning"
    } else if plan.need_speaker_anc {
        "ANC Lawan"
    } else {
        "RAW"
    };
    let mic_tag = if plan.need_mic_ai { " + Mic AI" } else { "" };
    let notify_key = format!(
        "{}|{}|{}{}",
        graph.out_kind.as_str(),
        plan.primary_context,
        dsp_tag,
        mic_tag
    );
    match prev_notify_key.as_deref() {
        None => {
            // Suppress startup notification on initial daemon boot.
            *prev_notify_key = Some(notify_key);
        }
        Some(prev) if prev != notify_key => {
            // Only notify when switching major device or active Call/Media context (skip noisy idle ticks).
            let device_changed = prev.split('|').next() != Some(graph.out_kind.as_str());
            if device_changed || plan.primary_context != "IDLE" {
                let summary = format!("{} · {}{}", graph.out_kind.human_label(), dsp_tag, mic_tag);
                let body = if plan.primary_context == "IDLE" {
                    "Siap (hemat RAM saat idle)".to_string()
                } else {
                    format!("Konteks: {}", plan.primary_context)
                };
                send_media_notify(&summary, &body);
            }
            *prev_notify_key = Some(notify_key);
        }
        _ => {}
    }

    *generation += 1;
    write_live_status(
        st_path,
        *generation,
        &graph,
        &plan,
        &overrides,
        pool,
        dma_guard.is_held(),
        last_err.as_deref(),
    );
    Ok(())
}

/// Runs the resident pure-Rust smart media daemon (`blueprint-media.service`).
pub fn run_media_daemon() -> DomainResult<String> {
    let dir = runtime_media_dir()?;
    let _lock = FileLockGuard::try_acquire(&dir.join("daemon.lock")).ok_or_else(|| {
        DomainError::Unsupported("blueprint-media daemon sudah berjalan.".into())
    })?;

    let stop = install_stop_signals();
    MEDIA_WAKEUP.store(false, Ordering::SeqCst);
    unsafe {
        signal(SIGUSR1, on_media_wakeup);
    }

    let pid = std::process::id();
    let start = read_proc_identity(pid as i32)
        .map(|p| p.start_time)
        .unwrap_or_default();
    let pid_file = dir.join("daemon.pid");
    atomic_write_private(&pid_file, format!("{pid}:{start}\n").as_bytes(), 0o600)?;

    let st_path = dir.join("status.json");
    let mut pool = WorkerPool::new(dir.clone());
    let mut dma_guard = DmaLatencyGuard::new();
    let mut generation: i64 = 0;
    let mut prev_notify_key: Option<String> = None;

    let _ = sync_once(
        &mut pool,
        &mut dma_guard,
        &st_path,
        &mut generation,
        &mut prev_notify_key,
    );

    let mut sub_child = spawn_pactl_subscribe().ok();
    let mut sub_buf = Vec::<u8>::new();
    let mut read_chunk = [0u8; 4096];
    let mut last_sync = Instant::now();
    let mut dirty = false;

    while !stop.load(Ordering::SeqCst) {
        if MEDIA_WAKEUP.swap(false, Ordering::SeqCst) {
            dirty = true;
        }

        if let Some(ref mut child) = sub_child {
            if child.try_wait().ok().flatten().is_some() {
                sub_child = None;
                dirty = true;
            } else if let Some(ref stdout) = child.stdout {
                let fd = stdout.as_raw_fd();
                if wait_fd_readable(fd, 250) {
                    loop {
                        let n = unsafe {
                            read(fd, read_chunk.as_mut_ptr() as *mut c_void, read_chunk.len())
                        };
                        if n <= 0 {
                            break;
                        }
                        sub_buf.extend_from_slice(&read_chunk[..n as usize]);
                    }
                    while let Some(nl) = sub_buf.iter().position(|&b| b == b'\n') {
                        let line = String::from_utf8_lossy(&sub_buf[..nl]).into_owned();
                        sub_buf.drain(..=nl);
                        if line.contains(" on sink ")
                            || line.contains(" on source ")
                            || line.contains(" on sink-input ")
                            || line.contains(" on source-output ")
                            || line.contains(" on card ")
                            || line.contains(" on server ")
                        {
                            dirty = true;
                        }
                    }
                }
            } else {
                thread::sleep(Duration::from_millis(250));
            }
        } else {
            thread::sleep(Duration::from_millis(400));
            sub_child = spawn_pactl_subscribe().ok();
        }

        // Sync immediately on events (debounced 100ms) OR every 2s to reclaim idle DSP RAM.
        let due_event = dirty && last_sync.elapsed() >= Duration::from_millis(100);
        let due_periodic = last_sync.elapsed() >= Duration::from_secs(2);
        if due_event || due_periodic {
            dirty = false;
            last_sync = Instant::now();
            let _ = sync_once(
                &mut pool,
                &mut dma_guard,
                &st_path,
                &mut generation,
                &mut prev_notify_key,
            );
        }
    }

    if let Some(mut c) = sub_child {
        let _ = send_sigterm(c.id() as i32);
        let _ = c.wait();
    }
    pool.stop_all();
    let _ = fs::remove_file(&pid_file);
    Ok("MEDIA_DAEMON=STOPPED\n".into())
}

// --- Unified Status & Live Watch Formatting ---

fn read_camera_summary_line() -> String {
    let Ok(runtime) = env::var("XDG_RUNTIME_DIR") else {
        return "UNKNOWN (no XDG_RUNTIME_DIR)".into();
    };
    let owner_path = PathBuf::from(runtime).join("arch-blueprint/ai-camera/owner.json");
    let Ok(raw) = fs::read_to_string(&owner_path) else {
        return "STOPPED (RGB native)".into();
    };
    let Some(val) = JsonParser::parse(&raw) else {
        return "UNAVAILABLE".into();
    };
    let state = val
        .get("state")
        .and_then(JsonVal::as_str)
        .unwrap_or("UNKNOWN");
    let pid = val.get("pid").and_then(JsonVal::as_i64).unwrap_or(0) as u32;
    let alive = read_proc_identity(pid as i32)
        .map(|p| p.start_time == val.get("start").and_then(JsonVal::as_str).unwrap_or(""))
        .unwrap_or(false);
    if !alive || state != "READY" {
        let reason = val
            .get("reason")
            .and_then(JsonVal::as_str)
            .unwrap_or("tidak berjalan");
        return format!("{state} ({reason})");
    }
    let active = val
        .get("active")
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);
    let blur = val
        .get("enabled")
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);
    let blur_level = val
        .get("blur_level")
        .and_then(JsonVal::as_i64)
        .unwrap_or(1);
    let framing = val
        .get("framing")
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);
    let eye = val.get("eye").and_then(JsonVal::as_bool).unwrap_or(false);
    let client = val.get("client").and_then(JsonVal::as_str).unwrap_or("-");
    let rss = read_proc_rss_kib(pid)
        .map(format_mib)
        .unwrap_or_else(|| "?".into());
    let mode = if !blur && !framing && !eye {
        "RAW".to_string()
    } else {
        let mut fx = Vec::new();
        if blur {
            fx.push(if blur_level >= 2 { "Blur2" } else { "Blur1" });
        }
        if framing {
            fx.push("Framing");
        }
        if eye {
            fx.push("Eye");
        }
        fx.join("+")
    };
    format!(
        "READY ({}) | mode={mode} | client={client} | RAM={rss}",
        if active { "ACTIVE" } else { "IDLE" }
    )
}

pub fn format_media_status() -> DomainResult<String> {
    let daemon_pid = live_daemon_pid();
    let st_json = status_path()
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| JsonParser::parse(&raw));

    let live_graph = inspect_live_graph().ok();
    let ov = load_overrides();

    let mut out = String::new();
    match daemon_pid {
        Some(pid) => {
            let rss = read_proc_rss_kib(pid as u32)
                .map(format_mib)
                .unwrap_or_else(|| "?".into());
            out.push_str(&format!("MEDIA_DAEMON    : ACTIVE (PID {pid}, RAM {rss})\n"));
        }
        None => {
            out.push_str("MEDIA_DAEMON    : STOPPED (jalankan: systemctl --user start blueprint-media.service)\n");
        }
    }

    if let Some(ref g) = live_graph {
        out.push_str(&format!(
            "OUTPUT_DEVICE   : {} [{}] ({}) | port={} | vol={} {}\n",
            g.out_kind.human_label(),
            g.out_kind.as_str(),
            g.hw_sink.description,
            if g.hw_sink.active_port.is_empty() {
                "-"
            } else {
                &g.hw_sink.active_port
            },
            g.hw_sink.volume_pct,
            if g.hw_sink.mute { "[MUTED]" } else { "" },
        ));
        out.push_str(&format!(
            "INPUT_DEVICE    : {} [{}] ({}) | vol={} {}\n",
            g.in_kind.human_label(),
            g.in_kind.as_str(),
            g.hw_source.description,
            g.hw_source.volume_pct,
            if g.hw_source.mute { "[MUTED]" } else { "" },
        ));
    } else {
        out.push_str("OUTPUT_DEVICE   : UNAVAILABLE (PipeWire tidak terjangkau)\n");
    }

    let ctx = st_json
        .as_ref()
        .and_then(|v| v.get("context").and_then(JsonVal::as_str))
        .unwrap_or("UNKNOWN");
    out.push_str(&format!("CONTEXT         : {ctx}\n"));

    out.push_str(&format!(
        "OVERRIDES       : output={} spatial={} speaker_oem={} mic_ai={} speaker_anc={} mic_preset={}{}\n",
        ov.output.as_str(),
        ov.spatial.as_str(),
        ov.speaker_oem.as_str(),
        ov.mic_ai.as_str(),
        ov.speaker_anc.as_str(),
        ov.mic_preset.as_str(),
        if ov.locked { " [LOCKED]" } else { "" },
    ));

    // Active PipeWire DSP workers + RAM
    let workers = st_json
        .as_ref()
        .and_then(|v| v.get("workers"))
        .and_then(JsonVal::as_arr);
    match workers {
        Some(list) if !list.is_empty() => {
            let mut total_kib = 0u64;
            let mut parts = Vec::new();
            for w in list {
                let k = w.get("kind").and_then(JsonVal::as_str).unwrap_or("?");
                let kib = w.get("rss_kib").and_then(JsonVal::as_i64).unwrap_or(0) as u64;
                total_kib += kib;
                parts.push(format!("{k} ({})", format_mib(kib)));
            }
            out.push_str(&format!(
                "DSP_WORKERS     : {} [total {}]\n",
                parts.join(", "),
                format_mib(total_kib)
            ));
        }
        _ => {
            out.push_str("DSP_WORKERS     : IDLE (0.0 MiB DSP RAM)\n");
        }
    }

    // Active routed playback & capture streams
    if let Some(routes) = st_json
        .as_ref()
        .and_then(|v| v.get("sink_routes"))
        .and_then(JsonVal::as_arr)
    {
        if !routes.is_empty() {
            out.push_str("PLAYBACK_ROUTES :\n");
            for r in routes {
                let app = r.get("app").and_then(JsonVal::as_str).unwrap_or("?");
                let intent = r.get("intent").and_then(JsonVal::as_str).unwrap_or("?");
                let target = r.get("target").and_then(JsonVal::as_str).unwrap_or("?");
                let reason = r.get("reason").and_then(JsonVal::as_str).unwrap_or("");
                out.push_str(&format!("  • {app:<18} [{intent:<11}] → {target:<12} ({reason})\n"));
            }
        }
    }
    if let Some(routes) = st_json
        .as_ref()
        .and_then(|v| v.get("source_routes"))
        .and_then(JsonVal::as_arr)
    {
        if !routes.is_empty() {
            out.push_str("CAPTURE_ROUTES  :\n");
            for r in routes {
                let app = r.get("app").and_then(JsonVal::as_str).unwrap_or("?");
                let intent = r.get("intent").and_then(JsonVal::as_str).unwrap_or("?");
                let target = r.get("target").and_then(JsonVal::as_str).unwrap_or("?");
                let reason = r.get("reason").and_then(JsonVal::as_str).unwrap_or("");
                out.push_str(&format!("  • {app:<18} [{intent:<11}] → {target:<12} ({reason})\n"));
            }
        }
    }

    if let Some(err) = st_json
        .as_ref()
        .and_then(|v| v.get("last_error"))
        .and_then(JsonVal::as_str)
    {
        out.push_str(&format!("LAST_ERROR      : {err}\n"));
    }

    let dma_guard_on = st_json
        .as_ref()
        .and_then(|v| v.get("dma_latency_guard"))
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);
    out.push_str(&format!(
        "DMA_LATENCY_QOS : {}\n",
        if dma_guard_on {
            "ACTIVE (50us, anti-C3 DMA 0x28)"
        } else {
            "IDLE (C3 hemat daya aktif)"
        }
    ));

    out.push_str(&format!("CAMERA_AI       : {}\n", read_camera_summary_line()));
    Ok(out)
}

pub fn run_media_watch() -> DomainResult<String> {
    let stop = install_stop_signals();
    while !stop.load(Ordering::SeqCst) {
        let body = format_media_status()?;
        let mut stdout = io::stdout();
        let _ = write!(
            stdout,
            "\x1b[H\x1b[2J=== Arch Blueprint Smart Media Monitor (Ctrl+C keluar) ===\n\n{body}\n"
        );
        let _ = stdout.flush();
        for _ in 0..10 {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(String::new())
}

pub fn run_media_test_dsp() -> DomainResult<String> {
    let mut out = String::new();
    let kemar = find_ir_asset("Blueprint-KEMAR30.irs", KEMAR_IR_SHA)?;
    out.push_str(&format!("KEMAR_IR_SHA256 : PASS ({})\n", kemar.display()));

    let oem = find_ir_asset("BlueprintOEM-Dynamic-Balanced-90e204a0.irs", OEM_IR_SHA)?;
    out.push_str(&format!("OEM_IR_SHA256   : PASS ({})\n", oem.display()));

    let has_deepfilter = Path::new(DEEPFILTER_LADSPA_PATH).is_file();
    if has_deepfilter {
        out.push_str(&format!("DEEPFILTER_LADSPA: PASS ({DEEPFILTER_LADSPA_PATH})\n"));
    } else if !Path::new("/usr/lib/ladspa/librnnoise_ladspa.so").is_file() {
        return Err(DomainError::NotFound(
            "Plugin LADSPA DeepFilterNet maupun RNNoise tidak ditemukan.".into(),
        ));
    }
    if Path::new("/usr/lib/ladspa/librnnoise_ladspa.so").is_file() {
        out.push_str("RNNOISE_LADSPA  : PASS (fallback)\n");
    }

    if !Path::new("/usr/lib/lv2/lsp-plugins.lv2").is_dir() {
        return Err(DomainError::NotFound(
            "/usr/lib/lv2/lsp-plugins.lv2 tidak ditemukan.".into(),
        ));
    }
    out.push_str("LSP_LV2_PLUGINS : PASS\n");

    let configs = [
        build_spatial_filter_conf(&kemar.to_string_lossy(), LAPTOP_ALSA_SINK),
        build_speaker_oem_filter_conf(&oem.to_string_lossy(), LAPTOP_ALSA_SINK),
        build_mic_ai_filter_conf_with_backend(MicPreset::Natural, LAPTOP_ALSA_SOURCE, has_deepfilter),
        build_mic_ai_filter_conf_with_backend(MicPreset::Strong, LAPTOP_ALSA_SOURCE, has_deepfilter),
        build_speaker_anc_filter_conf_with_backend(LAPTOP_ALSA_SINK, has_deepfilter),
    ];
    let scratch = env::var_os("XDG_RUNTIME_DIR")
        .or_else(|| env::var_os("XDG_CACHE_HOME"))
        .map(PathBuf::from)
        .unwrap_or(home_dir()?.join(".cache"))
        .join("arch-blueprint/media");
    let config_path = scratch.join(format!("test-dsp-{}.conf", std::process::id()));
    for config in configs {
        atomic_write_private(&config_path, config.as_bytes(), 0o600)?;
        let check = Command::new("/usr/bin/pw-config")
            .arg("-n").arg(&config_path).args(["merge", "context.modules"]).output();
        let _ = fs::remove_file(&config_path);
        let check = check.map_err(|e| DomainError::Io(format!("pw-config: {e}")))?;
        if !check.status.success() || !String::from_utf8_lossy(&check.stdout).contains("libpipewire-module-filter-chain") {
            return Err(DomainError::Unsupported(format!(
                "pw-config: {}", String::from_utf8_lossy(&check.stderr).trim()
            )));
        }
    }
    out.push_str("FILTER_GRAPHS   : PASS (5/5 pw-config)\n");
    out.push_str("MEDIA_TEST_DSP  : PASS\n");
    Ok(out)
}

/// Dispatches `media [status|watch|auto|refresh|test-dsp|daemon|help]`.
pub fn run_media_command(args: &[String]) -> DomainResult<String> {
    match parse_media_args(args)? {
        MediaAction::Help => Ok(MEDIA_HELP.to_string()),
        MediaAction::Status => format_media_status(),
        MediaAction::Watch => run_media_watch(),
        MediaAction::Daemon => run_media_daemon(),
        MediaAction::Auto => {
            let mut ov = load_overrides();
            ov.reset_to_auto();
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!("MEDIA_MODE=AUTO\n{}", format_media_status()?))
        }
        MediaAction::Refresh => {
            wake_daemon_and_wait();
            format_media_status()
        }
        MediaAction::TestDsp => run_media_test_dsp(),
    }
}

/// High-level `audio` CLI entry point powered by Rust `blueprint-media`.
pub fn run_audio_command(args: &[String]) -> DomainResult<String> {
    let locked = args.iter().any(|a| a == "--lock");
    let clean: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--lock")
        .collect();

    match clean.as_slice() {
        ["-h"] | ["--help"] | ["help"] => Ok(AUDIO_HELP.to_string()),
        [] | ["status"] => format_media_status(),
        ["auto"] => {
            let mut ov = load_overrides();
            ov.output = AudioOverrideMode::Auto;
            ov.spatial = ToggleOverride::Auto;
            ov.speaker_oem = ToggleOverride::Auto;
            ov.locked = false;
            ov.scoped_to_media = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!("AUDIO=AUTO\n{}", format_media_status()?))
        }
        ["on"] | ["ai"] => {
            let mut ov = load_overrides();
            ov.output = AudioOverrideMode::ForceTuning;
            ov.spatial = ToggleOverride::Auto;
            ov.speaker_oem = ToggleOverride::Auto;
            ov.locked = locked;
            ov.scoped_to_media = !locked;
            ov.saw_media_active = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!("AUDIO=ON (tuning/spatial)\n{}", format_media_status()?))
        }
        ["off"] | ["flat"] | ["raw"] => {
            let mut ov = load_overrides();
            ov.output = AudioOverrideMode::ForceRaw;
            ov.locked = locked;
            ov.scoped_to_media = !locked;
            ov.saw_media_active = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!("AUDIO=RAW/FLAT\n{}", format_media_status()?))
        }
        ["spatial", mode] => {
            let t = ToggleOverride::parse(mode).ok_or_else(|| {
                DomainError::InvalidArgument(format!(
                    "audio spatial: gunakan on|off|auto (bukan `{mode}`)"
                ))
            })?;
            let mut ov = load_overrides();
            ov.spatial = t;
            if t == ToggleOverride::ForceOn && ov.output == AudioOverrideMode::ForceRaw {
                ov.output = AudioOverrideMode::Auto;
            }
            ov.locked = locked;
            ov.scoped_to_media = !locked && t != ToggleOverride::Auto;
            ov.saw_media_active = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!(
                "SPATIAL={}\n{}",
                t.as_str().to_uppercase(),
                format_media_status()?
            ))
        }
        ["speaker", mode] => {
            let t = ToggleOverride::parse(mode).ok_or_else(|| {
                DomainError::InvalidArgument(format!(
                    "audio speaker: gunakan on|off|auto (bukan `{mode}`)"
                ))
            })?;
            let mut ov = load_overrides();
            ov.speaker_oem = t;
            if t == ToggleOverride::ForceOn && ov.output == AudioOverrideMode::ForceRaw {
                ov.output = AudioOverrideMode::Auto;
            }
            ov.locked = locked;
            ov.scoped_to_media = !locked && t != ToggleOverride::Auto;
            ov.saw_media_active = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!(
                "SPEAKER_OEM={}\n{}",
                t.as_str().to_uppercase(),
                format_media_status()?
            ))
        }
        ["refresh"] | ["_session"] => {
            wake_daemon_and_wait();
            format_media_status()
        }
        ["gui"] => {
            let _ = Command::new("easyeffects")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| DomainError::Io(format!("gagal membuka EasyEffects GUI: {e}")))?;
            Ok("AUDIO_GUI=OPENED (EasyEffects manual; engine utama tetap Rust blueprint-media)\n"
                .into())
        }
        _ => Err(DomainError::InvalidArgument(format!(
            "audio: argumen tidak dikenal `{}` (lihat `audio help`)",
            args.join(" ")
        ))),
    }
}

/// Controls Mic AI (`mic ai` / `ai mic`) through Rust `blueprint-media`.
pub fn control_mic_ai(action: &str, preset_arg: Option<&str>) -> DomainResult<String> {
    let mut ov = load_overrides();
    match action {
        "status" | "" => {
            let active = WorkerPool::node_ready(WorkerKind::MicAi);
            Ok(format!(
                "AI_MIC={} (override={}, preset={}; PipeWire HPF 80Hz + RNNoise)\n",
                if active { "ON" } else { "OFF" },
                ov.mic_ai.as_str(),
                ov.mic_preset.as_str(),
            ))
        }
        "on" => {
            ov.mic_ai = ToggleOverride::ForceOn;
            if ov.mic_preset == MicPreset::Raw {
                ov.mic_preset = MicPreset::Natural;
            }
            ov.scoped_to_call = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!(
                "AI_MIC=ON (preset={}; HPF 80Hz + RNNoise)\n",
                ov.mic_preset.as_str()
            ))
        }
        "off" => {
            ov.mic_ai = ToggleOverride::ForceOff;
            ov.scoped_to_call = true;
            ov.saw_call_active = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok("AI_MIC=OFF (RAW mic)\n".into())
        }
        "auto" => {
            ov.mic_ai = ToggleOverride::Auto;
            ov.scoped_to_call = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!(
                "AI_MIC=AUTO (otomatis saat call; preset={})\n",
                ov.mic_preset.as_str()
            ))
        }
        "preset" => {
            let raw = preset_arg.ok_or_else(|| {
                DomainError::InvalidArgument(
                    "preset mic: gunakan natural, strong, atau raw".into(),
                )
            })?;
            let preset = MicPreset::parse(raw).ok_or_else(|| {
                DomainError::InvalidArgument(format!(
                    "preset mic `{raw}` tidak dikenal (gunakan natural|strong|raw)"
                ))
            })?;
            ov.mic_preset = preset;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok(format!("AI_MIC_PRESET={}\n", preset.as_str().to_uppercase()))
        }
        other => Err(DomainError::InvalidArgument(format!(
            "ai mic: tidak dikenal `{other}` (gunakan on|off|auto|status|preset <natural|strong|raw>)"
        ))),
    }
}

/// Controls Received-Voice ANC (`ai speaker on|off|auto|status`) through Rust `blueprint-media`.
pub fn control_speaker_anc(action: &str) -> DomainResult<String> {
    let mut ov = load_overrides();
    match action {
        "status" | "" => {
            let active = WorkerPool::node_ready(WorkerKind::SpeakerAnc);
            Ok(format!(
                "AI_SPEAKER={} (override={}; RNNoise suara lawan bicara, bawaan manual)\n",
                if active { "ON" } else { "OFF" },
                ov.speaker_anc.as_str(),
            ))
        }
        "on" => {
            ov.speaker_anc = ToggleOverride::ForceOn;
            ov.scoped_to_call = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok("AI_SPEAKER=ON (RNNoise suara lawan bicara)\n".into())
        }
        "off" => {
            ov.speaker_anc = ToggleOverride::ForceOff;
            ov.scoped_to_call = true;
            ov.saw_call_active = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok("AI_SPEAKER=OFF (suara lawan RAW)\n".into())
        }
        "auto" => {
            ov.speaker_anc = ToggleOverride::Auto;
            ov.scoped_to_call = false;
            save_overrides(&ov)?;
            wake_daemon_and_wait();
            Ok("AI_SPEAKER=AUTO (suara lawan RAW kecuali dinyalakan manual)\n".into())
        }
        other => Err(DomainError::InvalidArgument(format!(
            "ai speaker: tidak dikenal `{other}` (gunakan on|off|auto|status)"
        ))),
    }
}

/// Controls combined conversation ANC (`ai audio on|off|auto|status`).
pub fn control_ai_audio(action: &str) -> DomainResult<String> {
    match action {
        "status" | "" => {
            let mic = control_mic_ai("status", None)?;
            let spk = control_speaker_anc("status")?;
            Ok(format!("{mic}{spk}"))
        }
        "on" => {
            let mic = control_mic_ai("on", None)?;
            let spk = control_speaker_anc("on")?;
            Ok(format!("MIC_AI=ON (mic + suara lawan)\n{mic}{spk}"))
        }
        "off" => {
            let spk = control_speaker_anc("off")?;
            let mic = control_mic_ai("off", None)?;
            Ok(format!("MIC_AI=OFF (RAW)\n{mic}{spk}"))
        }
        "auto" => {
            let mic = control_mic_ai("auto", None)?;
            let spk = control_speaker_anc("auto")?;
            Ok(format!("MIC_AI=AUTO\n{mic}{spk}"))
        }
        other => Err(DomainError::InvalidArgument(format!(
            "ai audio: tidak dikenal `{other}` (gunakan on|off|auto|status)"
        ))),
    }
}

/// Helper used by `zenbook-f10` (`F10`) to toggle Mic AI ANC on/off cleanly.
pub fn toggle_mic_ai_shortcut() -> DomainResult<String> {
    let ov = load_overrides();
    let mic_active = ov.mic_ai == ToggleOverride::ForceOn
        || (ov.mic_ai == ToggleOverride::Auto && WorkerPool::node_ready(WorkerKind::MicAi));
    if mic_active {
        let mut next = ov;
        next.mic_ai = ToggleOverride::ForceOff;
        next.scoped_to_call = true;
        next.saw_call_active = false;
        save_overrides(&next)?;
        wake_daemon_and_wait();
        send_feature_notify("Mic AI ANC", "OFF");
        Ok("AI_MIC=OFF (RAW)\n".into())
    } else {
        let mut next = ov;
        next.mic_ai = ToggleOverride::ForceOn;
        if next.mic_preset == MicPreset::Raw {
            next.mic_preset = MicPreset::Natural;
        }
        next.scoped_to_call = false;
        save_overrides(&next)?;
        wake_daemon_and_wait();
        let preset = next.mic_preset.as_str();
        if !WorkerPool::node_ready(WorkerKind::MicAi) {
            send_feature_notify("Mic AI ANC", "Gagal aktif — cek media status");
            return Err(DomainError::Unsupported(
                "AI_MIC=FAILED (blueprint_mic_ai tidak aktif; cek `media status`)".into(),
            ));
        }
        send_feature_notify("Mic AI ANC", "ON");
        Ok(format!("AI_MIC=ON (preset={preset})\n"))
    }
}

/// Helper used by `zenbook-shortcut mic` to toggle conversation AI (mic + speaker ANC) cleanly.
pub fn toggle_voice_ai_shortcut() -> DomainResult<String> {
    let ov = load_overrides();
    let mic_active = WorkerPool::node_ready(WorkerKind::MicAi) || ov.mic_ai == ToggleOverride::ForceOn;
    let spk_active =
        WorkerPool::node_ready(WorkerKind::SpeakerAnc) || ov.speaker_anc == ToggleOverride::ForceOn;
    if mic_active || spk_active {
        let mut next = ov;
        next.mic_ai = ToggleOverride::ForceOff;
        next.speaker_anc = ToggleOverride::ForceOff;
        next.scoped_to_call = true;
        save_overrides(&next)?;
        wake_daemon_and_wait();
        Ok("Mic AI OFF (RAW)\n".into())
    } else {
        let mut next = ov;
        next.mic_ai = ToggleOverride::ForceOn;
        next.speaker_anc = ToggleOverride::ForceOn;
        if next.mic_preset == MicPreset::Raw {
            next.mic_preset = MicPreset::Natural;
        }
        next.scoped_to_call = false;
        save_overrides(&next)?;
        wake_daemon_and_wait();
        Ok("Mic AI ON (mic + suara lawan)\n".into())
    }
}

/// Helper used by `zenbook-shortcut audio` (`Copilot+A`) and `zenbook-shortcut tuning`
/// to toggle Output Spatial & AI Tuning ON/OFF without altering Mic AI ANC (`F10`).
pub fn toggle_tuning_shortcut() -> DomainResult<String> {
    let mut ov = load_overrides();
    let currently_off = ov.output == AudioOverrideMode::ForceRaw
        || (ov.spatial == ToggleOverride::ForceOff && ov.speaker_oem == ToggleOverride::ForceOff);
    if currently_off {
        ov.output = AudioOverrideMode::Auto;
        ov.spatial = ToggleOverride::Auto;
        ov.speaker_oem = ToggleOverride::Auto;
        ov.scoped_to_media = false;
        ov.saw_media_active = false;
        save_overrides(&ov)?;
        wake_daemon_and_wait();
        Ok("Audio AI ON (Spatial / Speaker OEM)\n".into())
    } else {
        ov.output = AudioOverrideMode::ForceRaw;
        ov.spatial = ToggleOverride::ForceOff;
        ov.speaker_oem = ToggleOverride::ForceOff;
        ov.scoped_to_media = false;
        ov.saw_media_active = false;
        save_overrides(&ov)?;
        wake_daemon_and_wait();
        Ok("Audio AI OFF (RAW / Flat)\n".into())
    }
}

/// Helper to read `CStr` safely when inspecting process names elsewhere if needed.
#[allow(dead_code)]
fn _cstr_lossy(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}
