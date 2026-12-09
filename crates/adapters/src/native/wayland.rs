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
use super::posix::atomic_write_private;

// --- Linux evdev constants & ioctl numbers (x86_64) ---

const O_RDONLY: c_int = 0;
const O_NONBLOCK: c_int = 0x0800;
const POLLIN: i16 = 0x0001;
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

pub fn session_backend_config_path() -> DomainResult<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or_else(|| DomainError::NotFound("HOME/XDG_CONFIG_HOME unset".into()))?;
    Ok(base.join("arch-blueprint/session-backend"))
}

pub fn read_configured_backend() -> &'static str {
    let Ok(path) = session_backend_config_path() else {
        return "wayland";
    };
    match fs::read_to_string(&path)
        .ok()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("x11") => "x11",
        _ => "wayland",
    }
}

pub fn write_configured_backend(backend: &str) -> DomainResult<()> {
    let normalized = match backend.trim().to_ascii_lowercase().as_str() {
        "x11" | "openbox" => "x11",
        "wayland" | "labwc" => "wayland",
        other => {
            return Err(DomainError::InvalidArgument(format!(
                "session backend tidak dikenal `{other}` (gunakan x11 atau wayland)"
            )));
        }
    };
    let path = session_backend_config_path()?;
    atomic_write_private(&path, format!("{normalized}\n").as_bytes(), 0o600)
}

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

pub fn wl_send_paste(is_terminal: bool) -> DomainResult<()> {
    let args: &[&str] = if is_terminal {
        &["-M", "ctrl", "-M", "shift", "-k", "v", "-m", "shift", "-m", "ctrl"]
    } else {
        &["-M", "ctrl", "-k", "v", "-m", "ctrl"]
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

pub struct EvdevKeyboardWatcher {
    fds: Vec<c_int>,
    down_bits: [u8; KEY_BITS_LEN],
    last_key: Instant,
}

impl EvdevKeyboardWatcher {
    pub fn open() -> DomainResult<Self> {
        let entries = fs::read_dir("/dev/input")
            .map_err(|e| DomainError::Io(format!("read /dev/input: {e}")))?;
        let mut fds = Vec::new();
        let mut down_bits = [0u8; KEY_BITS_LEN];

        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if !name_str.starts_with("event") {
                continue;
            }
            let path = format!("/dev/input/{name_str}");
            let Ok(cpath) = CString::new(path) else {
                continue;
            };
            let fd = unsafe { open(cpath.as_ptr(), O_RDONLY | O_NONBLOCK) };
            if fd < 0 {
                continue;
            }

            let mut ev_bits = [0u8; 4];
            let mut key_bits = [0u8; KEY_BITS_LEN];
            let ok_ev = unsafe { ioctl(fd, ior_ev(0x20, ev_bits.len()), ev_bits.as_mut_ptr()) } >= 0;
            let has_ev_key = ok_ev && (ev_bits[0] & (1 << EV_KEY)) != 0;
            let ok_key = has_ev_key
                && unsafe { ioctl(fd, ior_ev(0x20 + EV_KEY as u32, key_bits.len()), key_bits.as_mut_ptr()) } >= 0;
            // Accept real keyboards (has KEY_A / KEY_ENTER / KEY_ESC / KEY_F23 / KEY_LEFTMETA).
            let is_kbd = ok_key
                && (bit_is_set(&key_bits, KEY_ENTER)
                    || bit_is_set(&key_bits, KEY_ESC)
                    || bit_is_set(&key_bits, KEY_F23)
                    || bit_is_set(&key_bits, KEY_LEFTMETA));
            if !is_kbd {
                unsafe {
                    close(fd);
                }
                continue;
            }

            // Seed currently depressed keys (EVIOCGKEY = 0x18).
            let mut cur_keys = [0u8; KEY_BITS_LEN];
            if unsafe { ioctl(fd, ior_ev(0x18, cur_keys.len()), cur_keys.as_mut_ptr()) } >= 0 {
                for (dst, src) in down_bits.iter_mut().zip(cur_keys.iter()) {
                    *dst |= *src;
                }
            }
            fds.push(fd);
        }

        if fds.is_empty() {
            return Err(DomainError::Unsupported(
                "tidak ada perangkat keyboard evdev yang terbaca (pastikan grup `input` aktif).".into(),
            ));
        }

        Ok(Self {
            fds,
            down_bits,
            last_key: Instant::now(),
        })
    }

    pub fn poll_events(&mut self, timeout_ms: i32) -> Vec<(u16, i32)> {
        let mut pfds: Vec<EvPollFd> = self
            .fds
            .iter()
            .map(|&fd| EvPollFd {
                fd,
                events: POLLIN,
                revents: 0,
            })
            .collect();
        let rc = unsafe { poll(pfds.as_mut_ptr(), pfds.len() as c_ulong, timeout_ms) };
        let mut events = Vec::new();
        if rc <= 0 {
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

        for pfd in &pfds {
            if (pfd.revents & POLLIN) == 0 {
                continue;
            }
            loop {
                let n = unsafe {
                    read(
                        pfd.fd,
                        buf.as_mut_ptr().cast::<c_void>(),
                        buf.len() * ev_size,
                    )
                };
                if n < ev_size as isize {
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
        for &fd in &self.fds {
            unsafe {
                close(fd);
            }
        }
        self.fds.clear();
    }
}

fn bit_is_set(bits: &[u8], code: u16) -> bool {
    let idx = (code / 8) as usize;
    idx < bits.len() && (bits[idx] & (1u8 << (code % 8))) != 0
}
