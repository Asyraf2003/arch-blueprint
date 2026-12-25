use std::env;
use std::ffi::{c_char, c_int, c_ulong, c_void, CString};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};

// --- Linux evdev constants & ioctl numbers (x86_64) ---

const O_RDONLY: c_int = 0;
const O_NONBLOCK: c_int = 0x0800;
const O_CLOEXEC: c_int = 0x0008_0000;
const IN_NONBLOCK: c_int = 0x0800;
const IN_CLOEXEC: c_int = 0x0008_0000;
const IN_ATTRIB: u32 = 0x0000_0004;
const IN_MOVED_TO: u32 = 0x0000_0080;
const IN_CREATE: u32 = 0x0000_0100;
const POLLIN: i16 = 0x0001;
const POLLERR: i16 = 0x0008;
const POLLHUP: i16 = 0x0010;
const POLLNVAL: i16 = 0x0020;
const SOL_SOCKET: c_int = 1;
const SO_PEERCRED: c_int = 17;

const EV_KEY: u16 = 0x01;
pub const KEY_ESC: u16 = 1;
pub const KEY_ENTER: u16 = 28;
pub const KEY_LEFTSHIFT: u16 = 42;
pub const KEY_RIGHTSHIFT: u16 = 54;
pub const KEY_LEFTCTRL: u16 = 29;
pub const KEY_RIGHTCTRL: u16 = 97;
pub const KEY_LEFTALT: u16 = 56;
pub const KEY_RIGHTALT: u16 = 100;
pub const KEY_KPENTER: u16 = 96;
pub const KEY_LEFTMETA: u16 = 125;
pub const KEY_RIGHTMETA: u16 = 126;
pub const KEY_F23: u16 = 193;

const KEY_BITS_LEN: usize = 96; // 768 keys (KEY_MAX = 0x2ff)

#[repr(C)]
struct UCred {
    pid: i32,
    uid: u32,
    gid: u32,
}

#[repr(C)]
struct EvPollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct InputEvent {
    tv_sec: i64,
    tv_usec: i64,
    ev_type: u16,
    code: u16,
    value: i32,
}

extern "C" {
    fn open(pathname: *const c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn poll(fds: *mut EvPollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn inotify_init1(flags: c_int) -> c_int;
    fn inotify_add_watch(fd: c_int, pathname: *const c_char, mask: u32) -> c_int;
    fn getsockopt(
        sockfd: c_int,
        level: c_int,
        optname: c_int,
        optval: *mut c_void,
        optlen: *mut u32,
    ) -> c_int;
}

const fn ior_ev(nr: u32, len: usize) -> c_ulong {
    // _IOC(_IOC_READ=2, 'E'=0x45, nr, len)
    ((2u64 << 30) | ((len as u64) << 16) | ((b'E' as u64) << 8) | (nr as u64)) as c_ulong
}

// --- Session backend detection & config ---

pub const SESSION_BACKEND: &str = "wayland";

pub fn wayland_socket_path(display: &str) -> Option<PathBuf> {
    let trimmed = display.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('/') {
        let p = PathBuf::from(trimmed);
        return p.exists().then_some(p);
    }
    let rt = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", super::posix::current_uid())));
    let p = rt.join(trimmed);
    p.exists().then_some(p)
}

pub fn is_wayland_socket_live(display: &str) -> bool {
    wayland_socket_path(display).is_some_and(|p| UnixStream::connect(p).is_ok())
}

pub fn is_wayland_active() -> bool {
    if let Ok(wd) = env::var("WAYLAND_DISPLAY") {
        if wayland_socket_path(&wd).is_some() {
            return true;
        }
    }
    false
}

pub fn wayland_display_var() -> DomainResult<String> {
    let wd = env::var("WAYLAND_DISPLAY")
        .map_err(|_| DomainError::Unsupported("sesi Wayland tidak tersedia (WAYLAND_DISPLAY kosong).".into()))?;
    if wayland_socket_path(&wd).is_none() {
        return Err(DomainError::Unsupported(format!(
            "socket Wayland tidak aktif: {wd}"
        )));
    }
    Ok(wd)
}

pub fn wayland_session_identity() -> DomainResult<(String, i32, String)> {
    let wd = wayland_display_var()?;
    let sock = wayland_socket_path(&wd).ok_or_else(|| {
        DomainError::Unsupported("socket Wayland tidak ditemukan.".into())
    })?;
    let stream = UnixStream::connect(&sock)
        .map_err(|e| DomainError::Unsupported(format!("gagal terhubung ke Wayland {wd}: {e}")))?;
    let mut cred = UCred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of::<UCred>() as u32;
    let rc = unsafe {
        getsockopt(
            stream.as_raw_fd(),
            SOL_SOCKET,
            SO_PEERCRED,
            (&mut cred as *mut UCred).cast::<c_void>(),
            &mut len,
        )
    };
    if rc != 0 || cred.pid <= 0 {
        return Err(DomainError::Unsupported(
            "identitas proses compositor Wayland tidak terbaca.".into(),
        ));
    }
    let stat = fs::read_to_string(format!("/proc/{}/stat", cred.pid))
        .map_err(|_| DomainError::Unsupported("stat compositor Wayland tidak terbaca.".into()))?;
    let after = stat
        .rsplit_once(')')
        .map(|(_, r)| r)
        .ok_or_else(|| DomainError::Unsupported("stat compositor tidak valid.".into()))?;
    let fields: Vec<&str> = after.split_whitespace().collect();
    if fields.len() < 20 || fields[0] == "Z" {
        return Err(DomainError::Unsupported(
            "proses compositor Wayland tidak aktif.".into(),
        ));
    }
    let boot_id = fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_default()
        .trim()
        .to_string();
    Ok((
        format!("{boot_id}:{}:{}", cred.pid, fields[19]),
        cred.pid,
        fields[19].to_string(),
    ))
}

// --- Labwc blueprint-ctl UNIX IPC client ---

pub fn labwc_ctl_socket_path() -> DomainResult<PathBuf> {
    let wd = wayland_display_var()?;
    let rt = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::Unsupported("XDG_RUNTIME_DIR tidak tersedia.".into()))?;
    let safe_wd = Path::new(&wd)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&wd);
    Ok(rt
        .join("arch-blueprint")
        .join(format!("labwc-ctl-{safe_wd}.sock")))
}

pub fn labwc_ctl_raw(cmd: &str) -> DomainResult<String> {
    let path = labwc_ctl_socket_path()?;
    let mut stream = UnixStream::connect(&path).map_err(|e| {
        DomainError::Unsupported(format!(
            "labwc-blueprint IPC tidak tersedia ({}): {e}",
            path.display()
        ))
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    stream
        .write_all(format!("{cmd}\n").as_bytes())
        .map_err(|e| DomainError::Io(format!("labwc-ctl write: {e}")))?;
    let mut line = String::new();
    let mut reader = BufReader::new(stream);
    reader
        .read_line(&mut line)
        .map_err(|e| DomainError::Io(format!("labwc-ctl read: {e}")))?;
    if line.trim().is_empty() {
        return Err(DomainError::Unsupported(
            "labwc-ctl mengembalikan respons kosong.".into(),
        ));
    }
    Ok(line)
}

pub fn labwc_ctl_json(cmd: &str) -> DomainResult<JsonVal> {
    let raw = labwc_ctl_raw(cmd)?;
    let val = JsonParser::parse(&raw).ok_or_else(|| {
        DomainError::Unsupported(format!("respons JSON labwc-ctl tidak valid: {raw}"))
    })?;
    if val.get("ok").and_then(JsonVal::as_bool) != Some(true) {
        let err = val
            .get("error")
            .and_then(JsonVal::as_str)
            .unwrap_or("labwc-ctl menolak perintah");
        return Err(DomainError::Unsupported(err.to_string()));
    }
    Ok(val)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaylandWindowInfo {
    pub id: u64,
    pub app_id: String,
    pub title: String,
    pub pid: i32,
    pub xwayland: bool,
    pub focused: bool,
}

fn parse_window_obj(val: &JsonVal) -> Option<WaylandWindowInfo> {
    let id = val.get("id").and_then(JsonVal::as_i64)? as u64;
    if id == 0 {
        return None;
    }
    let app_id = val
        .get("app_id")
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .to_string();
    let title = val
        .get("title")
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .to_string();
    let pid = val.get("pid").and_then(JsonVal::as_i64).unwrap_or(-1) as i32;
    let xwayland = val
        .get("xwayland")
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);
    let focused = val
        .get("active")
        .or_else(|| val.get("focused"))
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);
    Some(WaylandWindowInfo {
        id,
        app_id,
        title,
        pid,
        xwayland,
        focused,
    })
}

pub fn labwc_active_window() -> DomainResult<Option<WaylandWindowInfo>> {
    let val = labwc_ctl_json("active-window")?;
    let Some(win) = val.get("window") else {
        return Ok(None);
    };
    if matches!(win, JsonVal::Null) {
        return Ok(None);
    }
    Ok(parse_window_obj(win))
}

pub fn labwc_list_windows() -> DomainResult<Vec<WaylandWindowInfo>> {
    let val = labwc_ctl_json("list-windows")?;
    let mut out = Vec::new();
    if let Some(arr) = val.get("windows").and_then(JsonVal::as_arr) {
        for item in arr {
            if let Some(w) = parse_window_obj(item) {
                out.push(w);
            }
        }
    }
    Ok(out)
}

pub fn labwc_focus_view(id: u64) -> DomainResult<()> {
    let _ = labwc_ctl_json(&format!("focus-view {id}"))?;
    Ok(())
}

pub fn labwc_ctm(arg: &str) -> DomainResult<JsonVal> {
    labwc_ctl_json(&format!("ctm {arg}"))
}

pub fn labwc_hdr(arg: &str) -> DomainResult<JsonVal> {
    labwc_ctl_json(&format!("hdr {arg}"))
}

fn json_u64(val: &JsonVal, key: &str) -> Option<u64> {
    val.get(key)
        .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
        .and_then(|n| u64::try_from(n).ok())
}

pub fn labwc_ctm_is_gray(st: &JsonVal) -> bool {
    st.get("committed_ctm")
        .or_else(|| st.get("ctm"))
        .and_then(JsonVal::as_str)
        == Some("gray")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitPollState {
    Pending,
    Confirmed,
    Failed(String),
}

pub fn eval_ctm_commit_status(st: &JsonVal, target: &str, target_serial: u64) -> CommitPollState {
    if st.get("commit_failed").and_then(JsonVal::as_bool) == Some(true) {
        let msg = st
            .get("error")
            .and_then(JsonVal::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("commit DRM CTM gagal pada Labwc");
        return CommitPollState::Failed(msg.to_string());
    }
    let Some(committed_serial) = json_u64(st, "committed_serial") else {
        // Older labwc-blueprint without serial ACK: fall back to requested ctm readback.
        return if st.get("ctm").and_then(JsonVal::as_str) == Some(target) {
            CommitPollState::Confirmed
        } else {
            CommitPollState::Failed(format!("readback CTM Wayland `{target}` tidak cocok."))
        };
    };
    if target_serial > 0 && committed_serial < target_serial {
        return CommitPollState::Pending;
    }
    let committed_ctm = st
        .get("committed_ctm")
        .or_else(|| st.get("ctm"))
        .and_then(JsonVal::as_str);
    if committed_ctm == Some(target) {
        CommitPollState::Confirmed
    } else {
        let msg = st
            .get("error")
            .and_then(JsonVal::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("readback commit CTM Wayland `{target}` tidak cocok."));
        CommitPollState::Failed(msg)
    }
}

pub fn eval_hdr_commit_status(st: &JsonVal, target_on: bool, target_serial: u64) -> CommitPollState {
    if st.get("commit_failed").and_then(JsonVal::as_bool) == Some(true) {
        let msg = st
            .get("error")
            .and_then(JsonVal::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("commit DRM HDR gagal pada Labwc");
        return CommitPollState::Failed(msg.to_string());
    }
    let Some(committed_serial) = json_u64(st, "committed_serial") else {
        return CommitPollState::Confirmed;
    };
    let pending = st.get("pending").and_then(JsonVal::as_bool).unwrap_or(false);
    if pending || (target_serial > 0 && committed_serial < target_serial) {
        return CommitPollState::Pending;
    }
    let active = st.get("hdr").and_then(JsonVal::as_bool).unwrap_or(false);
    if active == target_on {
        CommitPollState::Confirmed
    } else {
        CommitPollState::Failed(format!(
            "transisi HDR10 Wayland ke {} tidak terkonfirmasi oleh DRM.",
            if target_on { "ON" } else { "OFF" }
        ))
    }
}

pub fn labwc_ctm_apply_and_confirm(target: &str) -> DomainResult<JsonVal> {
    let initial = labwc_ctm(target)?;
    let Some(target_serial) = json_u64(&initial, "serial") else {
        return match eval_ctm_commit_status(&initial, target, 0) {
            CommitPollState::Confirmed => Ok(initial),
            CommitPollState::Failed(msg) => Err(DomainError::Unsupported(msg)),
            CommitPollState::Pending => Ok(initial),
        };
    };
    match eval_ctm_commit_status(&initial, target, target_serial) {
        CommitPollState::Confirmed => return Ok(initial),
        CommitPollState::Failed(msg) => return Err(DomainError::Unsupported(msg)),
        CommitPollState::Pending => {}
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        let st = labwc_ctm("status")?;
        match eval_ctm_commit_status(&st, target, target_serial) {
            CommitPollState::Confirmed => return Ok(st),
            CommitPollState::Failed(msg) => return Err(DomainError::Unsupported(msg)),
            CommitPollState::Pending => {}
        }
    }
    Err(DomainError::Unsupported(format!(
        "Labwc tidak mengonfirmasi commit Mode baca (`ctm {target}`) dalam 3 detik."
    )))
}

pub fn next_hdr_cycle_mode(current_mode: &str) -> &'static str {
    match current_mode.trim().to_ascii_lowercase().as_str() {
        "off" => "auto",
        "auto" => "on",
        _ => "off",
    }
}

pub fn labwc_hdr_set_mode_and_confirm(mode: &str) -> DomainResult<JsonVal> {
    match mode {
        "on" => return labwc_hdr_apply_and_confirm(true),
        "off" => return labwc_hdr_apply_and_confirm(false),
        "auto" => {}
        other => {
            return Err(DomainError::InvalidArgument(format!(
                "mode HDR tidak valid: `{other}`"
            )));
        }
    }
    let initial = labwc_hdr("auto")?;
    let Some(target_serial) = json_u64(&initial, "serial") else {
        return Ok(initial);
    };
    let pending = initial
        .get("pending")
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);
    if !pending && json_u64(&initial, "committed_serial").unwrap_or(0) >= target_serial {
        return Ok(initial);
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        let st = labwc_hdr("status")?;
        if st
            .get("commit_failed")
            .and_then(JsonVal::as_bool)
            .unwrap_or(false)
        {
            let err = st
                .get("error")
                .and_then(JsonVal::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("commit HDR auto gagal");
            return Err(DomainError::Unsupported(err.to_string()));
        }
        let still_pending = st
            .get("pending")
            .and_then(JsonVal::as_bool)
            .unwrap_or(false);
        let committed = json_u64(&st, "committed_serial").unwrap_or(0);
        if !still_pending && committed >= target_serial {
            return Ok(st);
        }
    }
    Err(DomainError::Unsupported(
        "Labwc tidak mengonfirmasi commit HDR (`hdr auto`) dalam 3 detik.".into(),
    ))
}

pub fn labwc_hdr_apply_and_confirm(enable: bool) -> DomainResult<JsonVal> {
    let cmd = if enable { "on" } else { "off" };
    let initial = labwc_hdr(cmd)?;
    let Some(target_serial) = json_u64(&initial, "serial") else {
        return Ok(initial);
    };
    match eval_hdr_commit_status(&initial, enable, target_serial) {
        CommitPollState::Confirmed => return Ok(initial),
        CommitPollState::Failed(msg) => return Err(DomainError::Unsupported(msg)),
        CommitPollState::Pending => {}
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        let st = labwc_hdr("status")?;
        match eval_hdr_commit_status(&st, enable, target_serial) {
            CommitPollState::Confirmed => return Ok(st),
            CommitPollState::Failed(msg) => return Err(DomainError::Unsupported(msg)),
            CommitPollState::Pending => {}
        }
    }
    Err(DomainError::Unsupported(format!(
        "Labwc tidak mengonfirmasi commit HDR (`hdr {cmd}`) dalam 3 detik."
    )))
}

pub fn labwc_fokus(arg: &str) -> DomainResult<JsonVal> {
    labwc_ctl_json(&format!("fokus {arg}"))
}

pub fn labwc_oled(arg: &str) -> DomainResult<JsonVal> {
    labwc_ctl_json(&format!("oled {arg}"))
}

pub fn labwc_dpms(arg: &str) -> DomainResult<JsonVal> {
    labwc_ctl_json(&format!("dpms {arg}"))
}

pub fn labwc_outputs() -> DomainResult<JsonVal> {
    labwc_ctl_json("outputs")
}

// --- Wayland clipboard & virtual-keyboard helpers ---

pub fn wl_copy_text(text: &str) -> DomainResult<()> {
    // Nullify stdout/stderr so wl-copy's forked clipboard holder never blocks parent pipes.
    let mut child = Command::new("wl-copy")
        .args(["--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| DomainError::Io(format!("wl-copy gagal: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| DomainError::Io(format!("tulis wl-copy gagal: {e}")))?;
    }
    let st = child
        .wait()
        .map_err(|e| DomainError::Io(format!("wait wl-copy gagal: {e}")))?;
    if !st.success() {
        return Err(DomainError::Unsupported(
            "wl-copy gagal menyalin ke clipboard Wayland.".into(),
        ));
    }
    Ok(())
}

pub fn wl_paste_text() -> Option<String> {
    let out = Command::new("wl-paste")
        .args(["--no-newline", "--type", "text/plain"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

// --- Per-WAYLAND_DISPLAY clipboard history watchers (wl-paste + cliphist) ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardWatchKind {
    Text,
    Image,
}

impl ClipboardWatchKind {
    pub fn as_type_arg(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Image => "image",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardWatcherEnsureReport {
    pub wayland_display: String,
    pub started_text: bool,
    pub started_image: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClipboardWatcherProc {
    pid: i32,
    kind: ClipboardWatchKind,
    wayland_display: Option<String>,
}

fn parse_clipboard_watch_kind(cmdline: &[u8]) -> Option<ClipboardWatchKind> {
    let args: Vec<&str> = cmdline
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .filter_map(|s| std::str::from_utf8(s).ok())
        .collect();
    let prog = Path::new(args.first()?)
        .file_name()
        .and_then(|s| s.to_str())?;
    if prog != "wl-paste" {
        return None;
    }
    let mut watch_idx = None;
    let mut kind = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i] {
            "-w" | "--watch" => {
                watch_idx = Some(i);
                break;
            }
            "-t" | "--type" => {
                if let Some(val) = args.get(i + 1) {
                    kind = match *val {
                        "text" => Some(ClipboardWatchKind::Text),
                        "image" => Some(ClipboardWatchKind::Image),
                        _ => None,
                    };
                }
                i += 2;
                continue;
            }
            other if other.starts_with("--type=") => {
                let val = &other["--type=".len()..];
                kind = match val {
                    "text" => Some(ClipboardWatchKind::Text),
                    "image" => Some(ClipboardWatchKind::Image),
                    _ => None,
                };
            }
            _ => {}
        }
        i += 1;
    }
    let wi = watch_idx?;
    let watch_cmd = args.get(wi + 1)?;
    let watch_prog = Path::new(watch_cmd)
        .file_name()
        .and_then(|s| s.to_str())?;
    let watch_sub = args.get(wi + 2).copied().unwrap_or("");
    if watch_prog != "cliphist" || watch_sub != "store" {
        return None;
    }
    kind
}

fn parse_proc_env_var(environ: &[u8], key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    for entry in environ.split(|&b| b == 0) {
        if let Ok(s) = std::str::from_utf8(entry) {
            if let Some(val) = s.strip_prefix(&prefix) {
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn is_proc_stat_dead(stat: &str) -> bool {
    stat.rsplit_once(')')
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .is_some_and(|state| matches!(state, "Z" | "X" | "x"))
}

fn select_clipboard_seed_kind(list_types_stdout: &str) -> Option<ClipboardWatchKind> {
    let mut has_image = false;
    for raw in list_types_stdout.lines() {
        let mime = raw.trim();
        if mime.is_empty() {
            continue;
        }
        if mime.starts_with("text/") || matches!(mime, "UTF8_STRING" | "STRING" | "TEXT") {
            return Some(ClipboardWatchKind::Text);
        }
        if mime.starts_with("image/") {
            has_image = true;
        }
    }
    has_image.then_some(ClipboardWatchKind::Image)
}

fn list_clipboard_watchers() -> Vec<ClipboardWatcherProc> {
    let uid = super::posix::current_uid();
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<i32>() else {
            continue;
        };
        let proc_dir = entry.path();
        if fs::metadata(&proc_dir).map(|m| m.uid()).ok() != Some(uid) {
            continue;
        }
        let Ok(cmdline) = fs::read(proc_dir.join("cmdline")) else {
            continue;
        };
        let Some(kind) = parse_clipboard_watch_kind(&cmdline) else {
            continue;
        };
        if let Ok(stat) = fs::read_to_string(proc_dir.join("stat")) {
            if is_proc_stat_dead(&stat) {
                continue;
            }
        }
        let wayland_display = fs::read(proc_dir.join("environ"))
            .ok()
            .and_then(|buf| parse_proc_env_var(&buf, "WAYLAND_DISPLAY"));
        out.push(ClipboardWatcherProc {
            pid,
            kind,
            wayland_display,
        });
    }
    out
}

/// Ensures exactly one `text` and one `image` `wl-paste --watch cliphist store` watcher is alive
/// for the current `WAYLAND_DISPLAY`, without touching watchers belonging to other Wayland
/// sessions (e.g. a second `labwc` running on another VT).
pub fn ensure_clipboard_watchers() -> DomainResult<ClipboardWatcherEnsureReport> {
    let wd = wayland_display_var()?;
    let existing = list_clipboard_watchers();
    let mut text_pids = Vec::new();
    let mut image_pids = Vec::new();
    for proc in existing {
        if proc.wayland_display.as_deref() != Some(wd.as_str()) {
            continue;
        }
        match proc.kind {
            ClipboardWatchKind::Text => text_pids.push(proc.pid),
            ClipboardWatchKind::Image => image_pids.push(proc.pid),
        }
    }
    for dup in text_pids.iter().skip(1).chain(image_pids.iter().skip(1)) {
        let _ = super::posix::send_sigterm(*dup);
    }

    let mut started_text = false;
    let mut started_image = false;
    if text_pids.is_empty() {
        super::posix::spawn_detached(
            "wl-paste",
            &["--type", "text", "--watch", "cliphist", "store"],
            &[("WAYLAND_DISPLAY", wd.as_str())],
        )?;
        started_text = true;
    }
    if image_pids.is_empty() {
        super::posix::spawn_detached(
            "wl-paste",
            &["--type", "image", "--watch", "cliphist", "store"],
            &[("WAYLAND_DISPLAY", wd.as_str())],
        )?;
        started_image = true;
    }
    Ok(ClipboardWatcherEnsureReport {
        wayland_display: wd,
        started_text,
        started_image,
    })
}

/// Stops only `wl-paste --watch cliphist store` watchers attached to the current `WAYLAND_DISPLAY`.
pub fn stop_clipboard_watchers_for_current_display() -> usize {
    let Ok(wd) = env::var("WAYLAND_DISPLAY") else {
        return 0;
    };
    let wd = wd.trim();
    if wd.is_empty() {
        return 0;
    }
    let mut stopped = 0usize;
    for proc in list_clipboard_watchers() {
        if proc.wayland_display.as_deref() == Some(wd)
            && super::posix::send_sigterm(proc.pid).is_ok()
        {
            stopped += 1;
        }
    }
    stopped
}

/// Stops only orphaned `wl-paste --watch cliphist store` watchers whose `WAYLAND_DISPLAY` socket
/// is no longer live, preserving watchers attached to any other running Labwc session.
pub fn stop_stale_clipboard_watchers() -> usize {
    let mut stopped = 0usize;
    for proc in list_clipboard_watchers() {
        let live = proc
            .wayland_display
            .as_deref()
            .is_some_and(is_wayland_socket_live);
        if !live && super::posix::send_sigterm(proc.pid).is_ok() {
            stopped += 1;
        }
    }
    stopped
}

fn wait_child_bounded(child: &mut std::process::Child, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => return false,
        }
    }
}

/// Best-effort synchronous snapshot of the current Wayland clipboard into `cliphist store` after
/// self-healing a missing watcher so newly copied content appears immediately in `Super + V`.
pub fn seed_current_clipboard_into_cliphist() {
    let Ok(types_out) = Command::new("wl-paste")
        .arg("--list-types")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return;
    };
    if !types_out.status.success() {
        return;
    }
    let Some(kind) = select_clipboard_seed_kind(&String::from_utf8_lossy(&types_out.stdout)) else {
        return;
    };
    let Ok(mut paste) = Command::new("wl-paste")
        .args(["--no-newline", "--type", kind.as_type_arg()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let Some(paste_stdout) = paste.stdout.take() else {
        let _ = paste.kill();
        let _ = paste.wait();
        return;
    };
    let Ok(mut store) = Command::new("cliphist")
        .arg("store")
        .stdin(Stdio::from(paste_stdout))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        let _ = paste.kill();
        let _ = paste.wait();
        return;
    };
    let budget = Duration::from_millis(1500);
    let _ = wait_child_bounded(&mut store, budget);
    let _ = wait_child_bounded(&mut paste, Duration::from_millis(300));
}

pub fn wl_type_text(text: &str) -> DomainResult<()> {
    let st = Command::new("wtype")
        .args(["-d", "4", "--", text])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| DomainError::Io(format!("wtype gagal: {e}")))?;
    if !st.success() {
        return Err(DomainError::Unsupported(
            "wtype gagal mengetik hasil dikte ke form aktif.".into(),
        ));
    }
    Ok(())
}

pub fn wl_send_paste(is_terminal: bool) -> DomainResult<()> {
    let args: &[&str] = if is_terminal {
        &[
            "-M", "ctrl", "-M", "shift", "-s", "30", "-k", "v", "-s", "30", "-m", "shift", "-m",
            "ctrl",
        ]
    } else {
        &["-M", "ctrl", "-s", "30", "-k", "v", "-s", "30", "-m", "ctrl"]
    };
    let st = Command::new("wtype")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| DomainError::Io(format!("wtype gagal: {e}")))?;
    if !st.success() {
        return Err(DomainError::Unsupported(
            "wtype gagal mengirim pintasan tempel.".into(),
        ));
    }
    Ok(())
}

// --- Pure-Rust Read-Only Evdev Keyboard Monitor (0% idle CPU, zero keylogging) ---

struct EvdevDevice {
    fd: c_int,
    name: String,
}

pub struct EvdevKeyboardWatcher {
    devices: Vec<EvdevDevice>,
    inotify_fd: Option<c_int>,
    down_bits: [u8; KEY_BITS_LEN],
    last_key: Instant,
    last_rescan: Instant,
}

impl EvdevKeyboardWatcher {
    fn open_inotify_input_dir() -> Option<c_int> {
        let fd = unsafe { inotify_init1(IN_NONBLOCK | IN_CLOEXEC) };
        if fd < 0 {
            return None;
        }
        let Ok(cdir) = CString::new("/dev/input") else {
            unsafe {
                close(fd);
            }
            return None;
        };
        let wd = unsafe { inotify_add_watch(fd, cdir.as_ptr(), IN_CREATE | IN_MOVED_TO | IN_ATTRIB) };
        if wd < 0 {
            unsafe {
                close(fd);
            }
            return None;
        }
        Some(fd)
    }

    fn try_open_keyboard(name_str: &str) -> Option<c_int> {
        let path = format!("/dev/input/{name_str}");
        let cpath = CString::new(path).ok()?;
        let fd = unsafe { open(cpath.as_ptr(), O_RDONLY | O_NONBLOCK | O_CLOEXEC) };
        if fd < 0 {
            return None;
        }

        let mut ev_bits = [0u8; 4];
        let mut key_bits = [0u8; KEY_BITS_LEN];
        let ok_ev = unsafe { ioctl(fd, ior_ev(0x20, ev_bits.len()), ev_bits.as_mut_ptr()) } >= 0;
        let has_ev_key = ok_ev && (ev_bits[0] & (1 << EV_KEY)) != 0;
        let ok_key = has_ev_key
            && unsafe {
                ioctl(
                    fd,
                    ior_ev(0x20 + EV_KEY as u32, key_bits.len()),
                    key_bits.as_mut_ptr(),
                )
            } >= 0;
        // Accept real keyboards (has KEY_ENTER / KEY_ESC / KEY_F23 / KEY_LEFTMETA).
        let is_kbd = ok_key
            && (bit_is_set(&key_bits, KEY_ENTER)
                || bit_is_set(&key_bits, KEY_ESC)
                || bit_is_set(&key_bits, KEY_F23)
                || bit_is_set(&key_bits, KEY_LEFTMETA));
        if !is_kbd {
            unsafe {
                close(fd);
            }
            return None;
        }
        Some(fd)
    }

    fn resync_down_bits(&mut self) {
        self.down_bits = [0u8; KEY_BITS_LEN];
        for dev in &self.devices {
            let mut cur_keys = [0u8; KEY_BITS_LEN];
            if unsafe { ioctl(dev.fd, ior_ev(0x18, cur_keys.len()), cur_keys.as_mut_ptr()) } >= 0 {
                for (dst, src) in self.down_bits.iter_mut().zip(cur_keys.iter()) {
                    *dst |= *src;
                }
            }
        }
    }

    fn rescan_input_dir(&mut self) -> bool {
        self.last_rescan = Instant::now();
        let Ok(entries) = fs::read_dir("/dev/input") else {
            return false;
        };
        let mut added = false;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if !name_str.starts_with("event") {
                continue;
            }
            if self.devices.iter().any(|d| d.name == name_str) {
                continue;
            }
            if let Some(fd) = Self::try_open_keyboard(name_str) {
                self.devices.push(EvdevDevice {
                    fd,
                    name: name_str.to_string(),
                });
                added = true;
            }
        }
        if added {
            self.resync_down_bits();
        }
        added
    }

    pub fn open() -> DomainResult<Self> {
        let entries = fs::read_dir("/dev/input")
            .map_err(|e| DomainError::Io(format!("read /dev/input: {e}")))?;
        let inotify_fd = Self::open_inotify_input_dir();
        let mut devices = Vec::new();

        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if !name_str.starts_with("event") {
                continue;
            }
            if let Some(fd) = Self::try_open_keyboard(name_str) {
                devices.push(EvdevDevice {
                    fd,
                    name: name_str.to_string(),
                });
            }
        }

        if devices.is_empty() {
            if let Some(fd) = inotify_fd {
                unsafe {
                    close(fd);
                }
            }
            return Err(DomainError::Unsupported(
                "tidak ada perangkat keyboard evdev yang terbaca (pastikan grup `input` aktif)."
                    .into(),
            ));
        }

        let now = Instant::now();
        let mut watcher = Self {
            devices,
            inotify_fd,
            down_bits: [0u8; KEY_BITS_LEN],
            last_key: now,
            last_rescan: now,
        };
        watcher.resync_down_bits();
        Ok(watcher)
    }

    pub fn poll_events(&mut self, timeout_ms: i32) -> Vec<(u16, i32)> {
        if self.devices.is_empty() && self.inotify_fd.is_none() {
            if timeout_ms != 0 {
                let wait_ms = if timeout_ms < 0 {
                    1000
                } else {
                    timeout_ms.min(1000) as u64
                };
                std::thread::sleep(Duration::from_millis(wait_ms));
            }
            if self.last_rescan.elapsed() >= Duration::from_secs(1) {
                self.rescan_input_dir();
            }
            return Vec::new();
        }

        let dev_count = self.devices.len();
        let mut pfds: Vec<EvPollFd> = self
            .devices
            .iter()
            .map(|dev| EvPollFd {
                fd: dev.fd,
                events: POLLIN,
                revents: 0,
            })
            .collect();
        if let Some(ifd) = self.inotify_fd {
            pfds.push(EvPollFd {
                fd: ifd,
                events: POLLIN,
                revents: 0,
            });
        }

        let effective_timeout = if dev_count == 0 {
            if timeout_ms < 0 {
                1000
            } else {
                timeout_ms.min(1000)
            }
        } else {
            timeout_ms
        };

        let rc = unsafe { poll(pfds.as_mut_ptr(), pfds.len() as c_ulong, effective_timeout) };
        let mut events = Vec::new();
        if rc <= 0 {
            if dev_count == 0 && self.last_rescan.elapsed() >= Duration::from_secs(1) {
                self.rescan_input_dir();
            }
            return events;
        }

        let mut buf = [InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            ev_type: 0,
            code: 0,
            value: 0,
        }; 32];
        let ev_size = std::mem::size_of::<InputEvent>();
        let mut dead_fds: Vec<(c_int, bool)> = Vec::new();

        for pfd in &pfds[..dev_count] {
            let has_err = (pfd.revents & (POLLERR | POLLHUP | POLLNVAL)) != 0;
            let invalid = (pfd.revents & POLLNVAL) != 0;
            let mut read_dead = false;

            if (pfd.revents & POLLIN) != 0 && !invalid {
                loop {
                    let n = unsafe {
                        read(
                            pfd.fd,
                            buf.as_mut_ptr().cast::<c_void>(),
                            buf.len() * ev_size,
                        )
                    };
                    if n == 0 {
                        read_dead = true;
                        break;
                    }
                    if n < 0 {
                        let kind = std::io::Error::last_os_error().kind();
                        if kind == std::io::ErrorKind::Interrupted {
                            continue;
                        }
                        if kind != std::io::ErrorKind::WouldBlock {
                            read_dead = true;
                        }
                        break;
                    }
                    let count = (n as usize) / ev_size;
                    for ev in &buf[..count] {
                        if ev.ev_type == EV_KEY {
                            self.last_key = Instant::now();
                            let idx = (ev.code / 8) as usize;
                            let mask = 1u8 << (ev.code % 8);
                            if idx < self.down_bits.len() {
                                if ev.value == 0 {
                                    self.down_bits[idx] &= !mask;
                                } else {
                                    self.down_bits[idx] |= mask;
                                }
                            }
                            events.push((ev.code, ev.value));
                        }
                    }
                    if (n as usize) < buf.len() * ev_size {
                        break;
                    }
                }
            }

            if has_err || read_dead {
                dead_fds.push((pfd.fd, invalid));
            }
        }

        if !dead_fds.is_empty() {
            for &(fd, invalid) in &dead_fds {
                if !invalid {
                    unsafe {
                        close(fd);
                    }
                }
            }
            self.devices
                .retain(|dev| !dead_fds.iter().any(|&(fd, _)| fd == dev.fd));
            self.resync_down_bits();
        }

        if let Some(ifd) = self.inotify_fd {
            if let Some(ipfd) = pfds.get(dev_count) {
                let err = (ipfd.revents & (POLLERR | POLLHUP | POLLNVAL)) != 0;
                if err {
                    if (ipfd.revents & POLLNVAL) == 0 {
                        unsafe {
                            close(ifd);
                        }
                    }
                    self.inotify_fd = None;
                } else if (ipfd.revents & POLLIN) != 0 {
                    let mut ibuf = [0u8; 512];
                    let mut inotify_dead = false;
                    loop {
                        let n = unsafe { read(ifd, ibuf.as_mut_ptr().cast::<c_void>(), ibuf.len()) };
                        if n == 0 {
                            inotify_dead = true;
                            break;
                        }
                        if n < 0 {
                            let kind = std::io::Error::last_os_error().kind();
                            if kind == std::io::ErrorKind::Interrupted {
                                continue;
                            }
                            if kind != std::io::ErrorKind::WouldBlock {
                                inotify_dead = true;
                            }
                            break;
                        }
                    }
                    if inotify_dead {
                        unsafe {
                            close(ifd);
                        }
                        self.inotify_fd = None;
                    } else {
                        self.rescan_input_dir();
                    }
                }
            }
        }

        events
    }

    pub fn is_key_down(&self, code: u16) -> bool {
        bit_is_set(&self.down_bits, code)
    }

    pub fn has_non_copilot_key_down(&self) -> bool {
        for code in 1u16..248 {
            if matches!(
                code,
                KEY_LEFTSHIFT | KEY_RIGHTSHIFT | KEY_LEFTMETA | KEY_RIGHTMETA | KEY_F23
            ) {
                continue;
            }
            if self.is_key_down(code) {
                return true;
            }
        }
        false
    }

    pub fn idle_secs(&mut self) -> f64 {
        let _ = self.poll_events(0);
        self.last_key.elapsed().as_secs_f64()
    }
}

impl Drop for EvdevKeyboardWatcher {
    fn drop(&mut self) {
        for dev in &self.devices {
            unsafe {
                close(dev.fd);
            }
        }
        self.devices.clear();
        if let Some(fd) = self.inotify_fd.take() {
            unsafe {
                close(fd);
            }
        }
    }
}

fn bit_is_set(bits: &[u8], code: u16) -> bool {
    let idx = (code / 8) as usize;
    idx < bits.len() && (bits[idx] & (1u8 << (code % 8))) != 0
}

// --- Native Rust HDR10 (BT.2020 + ST.2084 PQ) -> sRGB screenshot conversion ---

pub const BT2020_TO_SRGB_MATRIX: [f64; 9] = [
    1.6604910, -0.5876411, -0.0728499,
    -0.1245505, 1.1328999, -0.0083494,
    -0.0181508, -0.1005789, 1.1187297,
];

fn st2084_eotf_table(sdr_nits: f64) -> [f64; 256] {
    const M1: f64 = 2610.0 / 16384.0;
    const M2: f64 = 2523.0 / 4096.0 * 128.0;
    const C1: f64 = 3424.0 / 4096.0;
    const C2: f64 = 2413.0 / 4096.0 * 32.0;
    const C3: f64 = 2392.0 / 4096.0 * 32.0;
    let scale = 10000.0 / sdr_nits.clamp(50.0, 2000.0);
    let mut lut = [0.0f64; 256];
    for (i, slot) in lut.iter_mut().enumerate().skip(1) {
        let e = (i as f64) / 255.0;
        let p = e.powf(1.0 / M2);
        let num = (p - C1).max(0.0);
        let den = (C2 - C3 * p).max(1e-12);
        *slot = (num / den).powf(1.0 / M1) * scale;
    }
    lut
}

fn linear_to_srgb_u8(x: f64) -> u8 {
    let c = x.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

pub fn pq_bt2020_rgb_to_srgb(r: u8, g: u8, b: u8) -> [u8; 3] {
    let lut = st2084_eotf_table(203.0);
    pq_bt2020_rgb_to_srgb_with_lut(r, g, b, &lut, &BT2020_TO_SRGB_MATRIX)
}

fn pq_bt2020_rgb_to_srgb_with_lut(
    r: u8,
    g: u8,
    b: u8,
    lut: &[f64; 256],
    inv_mat: &[f64; 9],
) -> [u8; 3] {
    let lr = lut[r as usize];
    let lg = lut[g as usize];
    let lb = lut[b as usize];
    let sr = inv_mat[0] * lr + inv_mat[1] * lg + inv_mat[2] * lb;
    let sg = inv_mat[3] * lr + inv_mat[4] * lg + inv_mat[5] * lb;
    let sb = inv_mat[6] * lr + inv_mat[7] * lg + inv_mat[8] * lb;
    [
        linear_to_srgb_u8(sr),
        linear_to_srgb_u8(sg),
        linear_to_srgb_u8(sb),
    ]
}

fn parse_hdr_inv_matrix(val: &JsonVal) -> Option<[f64; 9]> {
    let arr = val.get("hdr_inv_matrix").and_then(JsonVal::as_arr)?;
    if arr.len() != 9 {
        return None;
    }
    let mut m = [0.0f64; 9];
    for (dst, item) in m.iter_mut().zip(arr.iter()) {
        let n = item.as_f64()?;
        if !n.is_finite() {
            return None;
        }
        *dst = n;
    }
    Some(m)
}

fn parse_ppm_p6(bytes: &[u8]) -> DomainResult<(u32, u32, &[u8])> {
    let mut pos = 0usize;
    let mut tokens: Vec<&[u8]> = Vec::with_capacity(4);
    while tokens.len() < 4 && pos < bytes.len() {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < bytes.len() && bytes[pos] == b'#' {
            while pos < bytes.len() && bytes[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }
        let start = pos;
        while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'#' {
            pos += 1;
        }
        if pos > start {
            tokens.push(&bytes[start..pos]);
        }
    }
    if tokens.len() != 4 || tokens[0] != b"P6" || pos >= bytes.len() {
        return Err(DomainError::Unsupported(
            "format PPM P6 dari grim tidak valid.".into(),
        ));
    }
    // Exactly one whitespace byte separates maxval from raw binary pixel data.
    pos += 1;
    let parse_u32 = |t: &[u8]| -> DomainResult<u32> {
        std::str::from_utf8(t)
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| DomainError::Unsupported("dimensi PPM tidak valid.".into()))
    };
    let width = parse_u32(tokens[1])?;
    let height = parse_u32(tokens[2])?;
    let maxval = parse_u32(tokens[3])?;
    if width == 0 || height == 0 || maxval != 255 {
        return Err(DomainError::Unsupported(
            "header PPM tidak didukung (butuh 8-bit RGB maxval=255).".into(),
        ));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(3))
        .ok_or_else(|| DomainError::Unsupported("ukuran gambar PPM overflow.".into()))?;
    let pixels = bytes.get(pos..pos + expected).ok_or_else(|| {
        DomainError::Unsupported("data piksel PPM dari grim terpotong.".into())
    })?;
    Ok((width, height, pixels))
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320u32 & mask);
        }
    }
    !crc
}

fn zlib_compress_dlopen(raw: &[u8]) -> DomainResult<Vec<u8>> {
    const RTLD_LAZY: c_int = 1;
    const RTLD_LOCAL: c_int = 0;
    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
    }
    type CompressBoundFn = unsafe extern "C" fn(c_ulong) -> c_ulong;
    type Compress2Fn =
        unsafe extern "C" fn(*mut u8, *mut c_ulong, *const u8, c_ulong, c_int) -> c_int;

    let lib = CString::new("libz.so.1").unwrap();
    let handle = unsafe { dlopen(lib.as_ptr(), RTLD_LAZY | RTLD_LOCAL) };
    if handle.is_null() {
        return Err(DomainError::Unsupported(
            "libz.so.1 tidak tersedia untuk encode PNG HDR.".into(),
        ));
    }
    let res = (|| {
        let sym_bound = CString::new("compressBound").unwrap();
        let sym_comp = CString::new("compress2").unwrap();
        let p_bound = unsafe { dlsym(handle, sym_bound.as_ptr()) };
        let p_comp = unsafe { dlsym(handle, sym_comp.as_ptr()) };
        if p_bound.is_null() || p_comp.is_null() {
            return Err(DomainError::Unsupported(
                "simbol compress2/compressBound tidak ditemukan di libz.so.1.".into(),
            ));
        }
        let compress_bound: CompressBoundFn = unsafe { std::mem::transmute(p_bound) };
        let compress2: Compress2Fn = unsafe { std::mem::transmute(p_comp) };
        let mut dest_len = unsafe { compress_bound(raw.len() as c_ulong) };
        let mut out = vec![0u8; dest_len as usize];
        let rc = unsafe {
            compress2(
                out.as_mut_ptr(),
                &mut dest_len,
                raw.as_ptr(),
                raw.len() as c_ulong,
                6,
            )
        };
        if rc != 0 {
            return Err(DomainError::Io(format!("libz compress2 gagal (rc={rc})")));
        }
        out.truncate(dest_len as usize);
        Ok(out)
    })();
    unsafe {
        dlclose(handle);
    }
    res
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_ieee(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

pub fn convert_hdr_pq_ppm_to_srgb_png(ppm: &[u8]) -> DomainResult<Vec<u8>> {
    convert_hdr_pq_ppm_to_srgb_png_calibrated(ppm, 203.0, &BT2020_TO_SRGB_MATRIX)
}

pub fn convert_hdr_pq_ppm_to_srgb_png_calibrated(
    ppm: &[u8],
    sdr_nits: f64,
    inv_mat: &[f64; 9],
) -> DomainResult<Vec<u8>> {
    let (width, height, pixels) = parse_ppm_p6(ppm)?;
    let lut = st2084_eotf_table(sdr_nits);
    let row_bytes = (width as usize) * 3;
    let mut scanlines = Vec::with_capacity((height as usize) * (row_bytes + 1));
    for y in 0..(height as usize) {
        scanlines.push(0u8); // PNG filter type 0 (None)
        let row = &pixels[y * row_bytes..(y + 1) * row_bytes];
        for px in row.chunks_exact(3) {
            let srgb = pq_bt2020_rgb_to_srgb_with_lut(px[0], px[1], px[2], &lut, inv_mat);
            scanlines.extend_from_slice(&srgb);
        }
    }
    let compressed = zlib_compress_dlopen(&scanlines)?;
    let mut png = Vec::with_capacity(64 + compressed.len());
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // 8-bit depth
    ihdr[9] = 2; // RGB color type
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &compressed);
    push_png_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

pub fn capture_wayland_screenshot_png(geom: Option<&str>) -> DomainResult<Vec<u8>> {
    let hdr_info = labwc_hdr("status").ok();
    let hdr_active = hdr_info
        .as_ref()
        .and_then(|v| {
            v.get("hdr_signal")
                .or_else(|| v.get("hdr"))
                .and_then(JsonVal::as_bool)
        })
        .unwrap_or(false);
    let sdr_nits = hdr_info
        .as_ref()
        .and_then(|v| v.get("sdr_nits").and_then(JsonVal::as_f64))
        .filter(|n| n.is_finite() && (50.0..=2000.0).contains(n))
        .unwrap_or(203.0);
    let inv_mat = hdr_info
        .as_ref()
        .and_then(parse_hdr_inv_matrix)
        .unwrap_or(BT2020_TO_SRGB_MATRIX);
    let mut cmd = Command::new("grim");
    if hdr_active {
        cmd.args(["-t", "ppm"]);
    }
    if let Some(g) = geom {
        cmd.args(["-g", g]);
    }
    cmd.arg("-");
    let out = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| DomainError::Io(format!("grim gagal: {e}")))?;
    if !out.status.success() || out.stdout.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(DomainError::Unsupported(if err.is_empty() {
            "grim gagal menangkap layar.".into()
        } else {
            format!("grim gagal: {err}")
        }));
    }
    if hdr_active {
        convert_hdr_pq_ppm_to_srgb_png_calibrated(&out.stdout, sdr_nits, &inv_mat)
    } else {
        Ok(out.stdout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" {
        fn pipe2(pipefd: *mut c_int, flags: c_int) -> c_int;
    }

    fn make_pipe() -> (c_int, c_int) {
        let mut fds = [-1; 2];
        let rc = unsafe { pipe2(fds.as_mut_ptr(), O_NONBLOCK | O_CLOEXEC) };
        assert_eq!(rc, 0, "pipe2 failed");
        (fds[0], fds[1])
    }

    #[test]
    fn poll_events_drops_hup_fd_and_stops_busy_spinning() {
        let (r_live, w_live) = make_pipe();
        let (r_dead, w_dead) = make_pipe();

        // Simulate a disconnected /dev/input/eventN node: closing write end raises POLLHUP.
        unsafe {
            close(w_dead);
        }

        let now = Instant::now();
        let mut watcher = EvdevKeyboardWatcher {
            devices: vec![
                EvdevDevice {
                    fd: r_live,
                    name: "event_live".into(),
                },
                EvdevDevice {
                    fd: r_dead,
                    name: "event_dead".into(),
                },
            ],
            inotify_fd: None,
            down_bits: [0u8; KEY_BITS_LEN],
            last_key: now,
            last_rescan: now,
        };
        // Mark a key down to ensure dead-fd cleanup clears stale down_bits.
        watcher.down_bits[(KEY_LEFTMETA / 8) as usize] |= 1u8 << (KEY_LEFTMETA % 8);

        let _ = watcher.poll_events(50);
        assert_eq!(
            watcher.devices.len(),
            1,
            "disconnected POLLHUP fd must be closed and removed"
        );
        assert_eq!(watcher.devices[0].fd, r_live);
        assert!(
            !watcher.is_key_down(KEY_LEFTMETA),
            "stale key state must be resynced after device disconnect"
        );

        // Next poll must genuinely sleep instead of busy-spinning at 0ms.
        let t0 = Instant::now();
        let _ = watcher.poll_events(35);
        assert!(
            t0.elapsed() >= Duration::from_millis(20),
            "poll_events returned too fast ({:?}); busy-spin regression!",
            t0.elapsed()
        );

        unsafe {
            close(w_live);
        }
    }

    #[test]
    fn poll_events_does_not_spin_when_all_fds_disconnect() {
        let (r_dead, w_dead) = make_pipe();
        unsafe {
            close(w_dead);
        }

        let now = Instant::now();
        let mut watcher = EvdevKeyboardWatcher {
            devices: vec![EvdevDevice {
                fd: r_dead,
                name: "event_only".into(),
            }],
            inotify_fd: None,
            down_bits: [0u8; KEY_BITS_LEN],
            last_key: now,
            last_rescan: now,
        };

        let _ = watcher.poll_events(25);
        assert!(watcher.devices.is_empty());

        let t0 = Instant::now();
        let _ = watcher.poll_events(30);
        assert!(
            t0.elapsed() >= Duration::from_millis(20),
            "empty watcher must sleep instead of spinning ({:?})",
            t0.elapsed()
        );
    }

    #[test]
    fn ctm_and_hdr_commit_ack_evaluates_pending_confirmed_and_rollback() {
        let pending = JsonParser::parse(
            r#"{"ok":true,"ctm":"gray","committed_ctm":"identity","serial":1,"committed_serial":0,"commit_failed":false,"error":""}"#,
        )
        .unwrap();
        assert!(!labwc_ctm_is_gray(&pending));
        assert_eq!(
            eval_ctm_commit_status(&pending, "gray", 1),
            CommitPollState::Pending
        );

        let confirmed = JsonParser::parse(
            r#"{"ok":true,"ctm":"gray","committed_ctm":"gray","serial":1,"committed_serial":1,"commit_failed":false,"error":""}"#,
        )
        .unwrap();
        assert!(labwc_ctm_is_gray(&confirmed));
        assert_eq!(
            eval_ctm_commit_status(&confirmed, "gray", 1),
            CommitPollState::Confirmed
        );

        let rolled_back = JsonParser::parse(
            r#"{"ok":true,"ctm":"identity","committed_ctm":"identity","serial":1,"committed_serial":1,"commit_failed":true,"error":"commit DRM output eDP-1 gagal saat transisi CTM/HDR (rolled back)"}"#,
        )
        .unwrap();
        assert_eq!(
            eval_ctm_commit_status(&rolled_back, "gray", 1),
            CommitPollState::Failed(
                "commit DRM output eDP-1 gagal saat transisi CTM/HDR (rolled back)".into()
            )
        );

        let legacy_ok = JsonParser::parse(
            r#"{"ok":true,"ctm":"gray","renderer_ctm":true,"output":"eDP-1"}"#,
        )
        .unwrap();
        assert!(labwc_ctm_is_gray(&legacy_ok));
        assert_eq!(
            eval_ctm_commit_status(&legacy_ok, "gray", 0),
            CommitPollState::Confirmed
        );

        let hdr_pending = JsonParser::parse(
            r#"{"ok":true,"hdr":true,"supported":true,"pending":true,"serial":2,"committed_serial":1,"commit_failed":false,"error":""}"#,
        )
        .unwrap();
        assert_eq!(
            eval_hdr_commit_status(&hdr_pending, false, 2),
            CommitPollState::Pending
        );

        let hdr_done = JsonParser::parse(
            r#"{"ok":true,"hdr":false,"supported":true,"pending":false,"serial":2,"committed_serial":2,"commit_failed":false,"error":""}"#,
        )
        .unwrap();
        assert_eq!(
            eval_hdr_commit_status(&hdr_done, false, 2),
            CommitPollState::Confirmed
        );
    }

    #[test]
    fn hdr_pq_bt2020_screenshot_converts_to_exact_srgb_png() {
        // 203-nit SDR white in ST.2084 PQ (148/255) recovers full sRGB white [255,255,255].
        assert_eq!(pq_bt2020_rgb_to_srgb(148, 148, 148), [255, 255, 255]);
        assert_eq!(pq_bt2020_rgb_to_srgb(0, 0, 0), [0, 0, 0]);
        // Live YouTube magenta-red captured in PQ BT.2020 ([136,83,73]) recovers [255,0,47].
        let yt_red = pq_bt2020_rgb_to_srgb(136, 83, 73);
        assert!(yt_red[0] >= 253 && yt_red[1] <= 3 && (44..=50).contains(&yt_red[2]));

        // 400-nit KWin-calibrated SDR white in ST.2084 PQ (0.6526 * 255 = 166.4 -> 166..167) recovers sRGB white.
        let lut400 = st2084_eotf_table(400.0);
        assert_eq!(
            pq_bt2020_rgb_to_srgb_with_lut(167, 167, 167, &lut400, &BT2020_TO_SRGB_MATRIX),
            [255, 255, 255]
        );
        let parsed = JsonParser::parse(
            r#"{"hdr":true,"sdr_nits":400.0,"hdr_inv_matrix":[1,0,0,0,1,0,0,0,1]}"#,
        )
        .unwrap();
        assert_eq!(
            parse_hdr_inv_matrix(&parsed),
            Some([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0])
        );

        let mut ppm = b"P6\n2 1\n255\n".to_vec();
        ppm.extend_from_slice(&[148, 148, 148, 136, 83, 73]);
        let png = convert_hdr_pq_ppm_to_srgb_png(&ppm).expect("valid PNG");
        assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert!(png.windows(4).any(|w| w == b"IDAT"));
        assert!(png.windows(4).any(|w| w == b"IEND"));
    }

    #[test]
    fn clipboard_watcher_proc_parsers_distinguish_kind_display_and_liveness() {
        assert_eq!(
            parse_clipboard_watch_kind(b"wl-paste\0--type\0text\0--watch\0cliphist\0store\0"),
            Some(ClipboardWatchKind::Text)
        );
        assert_eq!(
            parse_clipboard_watch_kind(
                b"/usr/bin/wl-paste\0--type=image\0-w\0/usr/bin/cliphist\0store\0"
            ),
            Some(ClipboardWatchKind::Image)
        );
        assert_eq!(
            parse_clipboard_watch_kind(b"wl-paste\0-t\0text\0--watch\0cat\0"),
            None
        );
        assert_eq!(
            parse_clipboard_watch_kind(b"wl-paste\0--no-newline\0--type\0text/plain\0"),
            None
        );
        assert_eq!(
            parse_clipboard_watch_kind(b"bash\0-c\0wl-paste --type text --watch cliphist store\0"),
            None
        );

        let env_buf = b"MY_WAYLAND_DISPLAY=fake\0WAYLAND_DISPLAY=wayland-0\0DISPLAY=:0\0";
        assert_eq!(
            parse_proc_env_var(env_buf, "WAYLAND_DISPLAY").as_deref(),
            Some("wayland-0")
        );
        assert_eq!(parse_proc_env_var(b"WAYLAND_DISPLAY=\0", "WAYLAND_DISPLAY"), None);

        assert!(!is_proc_stat_dead("38531 (wl-paste) S 1 38531 38531 0 -1"));
        assert!(is_proc_stat_dead("38531 (wl-paste (defunct)) Z 1 38531"));

        assert_eq!(
            select_clipboard_seed_kind("text/plain;charset=utf-8\nUTF8_STRING\ntext/plain\n"),
            Some(ClipboardWatchKind::Text)
        );
        assert_eq!(
            select_clipboard_seed_kind("image/png\nimage/jpeg\n"),
            Some(ClipboardWatchKind::Image)
        );
        assert_eq!(select_clipboard_seed_kind(""), None);
    }
}
