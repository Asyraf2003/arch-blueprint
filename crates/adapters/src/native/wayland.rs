use std::env;
use std::ffi::{c_char, c_int, c_ulong, c_void, CString};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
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
}
