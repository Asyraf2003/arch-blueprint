use std::collections::BTreeMap;
use std::env;
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use blueprint_domain::display::{
    find_named_live_wallpaper, gammastep_config, is_live_wallpaper_file, kbd_target_level,
    next_wp_cycle, parse_xrandr_query, redshift_config, select_next_live_wallpaper, KbdAction,
    LayarMode, MalamAction, OledAction, RandrGeometry, RandrOutput, ToggleAction, WpAction,
    CTM_GRAY, CTM_IDENTITY,
};
use blueprint_domain::sync::escape_json_string;
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{CommandRunner, DisplayPort, FileSystem};

use super::json::{JsonParser, JsonVal};
use super::posix::{
    atomic_write_private, ensure_private_dir, randr_ctm_read_or_write, random_hex_16,
    read_proc_identity, send_sigkill, send_sigterm, send_sigusr1, sha256_hex, spawn_detached,
    stable_blueprint_exe, x11_server_identity, DlLib, FileLockGuard,
};

const BACKLIGHT_DEV: &str = "amdgpu_bl1";
const KBD_LED_DIR: &str = "/sys/class/leds/asus::kbd_backlight";
const IIO_DIR: &str = "/sys/bus/iio/devices";
const OLED_UNIT: &str = "blueprint-oled-shift.service";
const OLED_PROBE: &str = "blueprint-oled-shift-probe.service";
const KBD_TYPING_TIMEOUT_SECS: f64 = 30.0;

const O_RDONLY: c_int = 0;
const O_NONBLOCK: c_int = 0x0800;
const POLLPRI: i16 = 0x0002;
const POLLERR: i16 = 0x0008;
const SIGHUP: c_int = 1;
const SIGINT: c_int = 2;
const SIGUSR1: c_int = 10;
const SIGTERM: c_int = 15;

#[repr(C)]
struct KbdPollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

#[repr(C)]
struct XiEventMask {
    deviceid: c_int,
    mask_len: c_int,
    mask: *mut u8,
}

#[repr(C)]
struct XGenericEventCookieHeader {
    event_type: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    extension: c_int,
    evtype: c_int,
    cookie: c_uint,
    data: *mut c_void,
}

extern "C" {
    fn open(pathname: *const c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn poll(fds: *mut KbdPollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
}

static KBD_STOP: AtomicBool = AtomicBool::new(false);
static KBD_PRESERVE: AtomicBool = AtomicBool::new(false);

extern "C" fn kbd_on_signal(sig: c_int) {
    if sig == SIGUSR1 {
        KBD_PRESERVE.store(true, Ordering::SeqCst);
    }
    KBD_STOP.store(true, Ordering::SeqCst);
}

struct KbdHardwareEvents {
    fd: c_int,
}

impl KbdHardwareEvents {
    fn open() -> Option<Self> {
        let path = CString::new(format!("{KBD_LED_DIR}/brightness_hw_changed")).ok()?;
        let fd = unsafe { open(path.as_ptr(), O_RDONLY | O_NONBLOCK) };
        if fd < 0 {
            return None;
        }
        // Drain any stale prior event (ENODATA/EAGAIN are expected).
        let mut buf = [0u8; 64];
        let _ = unsafe { read(fd, buf.as_mut_ptr().cast::<c_void>(), buf.len()) };
        Some(Self { fd })
    }

    fn changed(&self) -> bool {
        let mut pfd = KbdPollFd {
            fd: self.fd,
            events: POLLPRI | POLLERR,
            revents: 0,
        };
        let rc = unsafe { poll(&mut pfd, 1, 0) };
        rc > 0 && (pfd.revents & (POLLPRI | POLLERR)) != 0
    }
}

impl Drop for KbdHardwareEvents {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe {
                close(self.fd);
            }
            self.fd = -1;
        }
    }
}

/// Keyboard activity monitor for 30s typing-idle timeout (Wayland evdev or X11 XI2).
enum KbdActivityMonitor {
    Wayland(super::wayland::EvdevKeyboardWatcher),
    X11(X11KbdActivityMonitor),
}

impl KbdActivityMonitor {
    fn open() -> DomainResult<Self> {
        if super::wayland::is_wayland_active() {
            return Ok(Self::Wayland(super::wayland::EvdevKeyboardWatcher::open()?));
        }
        Ok(Self::X11(X11KbdActivityMonitor::open()?))
    }

    fn idle_secs(&mut self) -> f64 {
        match self {
            Self::Wayland(w) => w.idle_secs(),
            Self::X11(x) => x.idle_secs(),
        }
    }
}

/// XI2 raw-key header monitor for 30s keyboard-idle detection (never fetches keycodes or text).
struct X11KbdActivityMonitor {
    dpy: *mut c_void,
    opcode: c_int,
    last_key: Instant,
    x_pending: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_next_event: unsafe extern "C" fn(*mut c_void, *mut c_long) -> c_int,
    x_close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
    _xi: DlLib,
    _x11: DlLib,
}

impl X11KbdActivityMonitor {
    fn open() -> DomainResult<Self> {
        let x11 = DlLib::open("libX11.so.6")?;
        let xi = DlLib::open("libXi.so.6")?;
        type XOpen = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type XDefRoot = unsafe extern "C" fn(*mut c_void) -> c_ulong;
        type XQueryExt = unsafe extern "C" fn(
            *mut c_void,
            *const c_char,
            *mut c_int,
            *mut c_int,
            *mut c_int,
        ) -> c_int;
        type XSync = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
        type XiQueryVer = unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> c_int;
        type XiSelect = unsafe extern "C" fn(*mut c_void, c_ulong, *mut XiEventMask, c_int) -> c_int;

        unsafe {
            let x_open: XOpen = x11.symbol("XOpenDisplay")?;
            let x_def_root: XDefRoot = x11.symbol("XDefaultRootWindow")?;
            let x_query_ext: XQueryExt = x11.symbol("XQueryExtension")?;
            let x_pending = x11.symbol("XPending")?;
            let x_next_event = x11.symbol("XNextEvent")?;
            let x_sync: XSync = x11.symbol("XSync")?;
            let x_close_display = x11.symbol("XCloseDisplay")?;
            let xi_query_ver: XiQueryVer = xi.symbol("XIQueryVersion")?;
            let xi_select: XiSelect = xi.symbol("XISelectEvents")?;

            let dpy = x_open(std::ptr::null());
            if dpy.is_null() {
                return Err(DomainError::Unsupported(
                    "X11 tidak dapat dibuka untuk timeout keyboard.".into(),
                ));
            }
            let mut handle = Self {
                dpy,
                opcode: 0,
                last_key: Instant::now(),
                x_pending,
                x_next_event,
                x_close_display,
                _xi: xi,
                _x11: x11,
            };

            let ext_name = CString::new("XInputExtension")
                .map_err(|_| DomainError::Io("invalid ext name".into()))?;
            let (mut opcode, mut ev, mut err) = (0, 0, 0);
            if x_query_ext(handle.dpy, ext_name.as_ptr(), &mut opcode, &mut ev, &mut err) == 0 {
                return Err(DomainError::Unsupported(
                    "XInput2 tidak tersedia untuk timeout keyboard.".into(),
                ));
            }
            let (mut major, mut minor) = (2, 0);
            if xi_query_ver(handle.dpy, &mut major, &mut minor) != 0 {
                return Err(DomainError::Unsupported(
                    "XInput2 >=2.0 diperlukan untuk timeout keyboard.".into(),
                ));
            }
            // XIAllMasterDevices = 1; XI_RawKeyPress = 13, XI_RawKeyRelease = 14.
            let mut bits = [0u8, (1 << 5) | (1 << 6)];
            let mut mask = XiEventMask {
                deviceid: 1,
                mask_len: 2,
                mask: bits.as_mut_ptr(),
            };
            if xi_select(handle.dpy, x_def_root(handle.dpy), &mut mask, 1) != 0 {
                return Err(DomainError::Unsupported(
                    "subscription aktivitas keyboard gagal.".into(),
                ));
            }
            x_sync(handle.dpy, 0);
            handle.opcode = opcode;
            Ok(handle)
        }
    }

    fn idle_secs(&mut self) -> f64 {
        let mut buf = [0 as c_long; 24];
        unsafe {
            while (self.x_pending)(self.dpy) > 0 {
                (self.x_next_event)(self.dpy, buf.as_mut_ptr());
                let header = &*(buf.as_ptr() as *const XGenericEventCookieHeader);
                if header.event_type == 35
                    && header.extension == self.opcode
                    && (header.evtype == 13 || header.evtype == 14)
                {
                    self.last_key = Instant::now();
                }
            }
        }
        self.last_key.elapsed().as_secs_f64()
    }
}

impl Drop for X11KbdActivityMonitor {
    fn drop(&mut self) {
        if !self.dpy.is_null() {
            unsafe {
                (self.x_close_display)(self.dpy);
            }
            self.dpy = std::ptr::null_mut();
        }
    }
}

struct KbdOwnerRecord<'a> {
    state: &'a str,
    pid: Option<u32>,
    start: Option<&'a str>,
    token: Option<&'a str>,
    session: Option<&'a str>,
    lux: Option<f64>,
    level: Option<u8>,
    typing_idle: bool,
    reason: Option<&'a str>,
}

fn read_kbd_record(root: &Path) -> BTreeMap<String, JsonVal> {
    fs::read_to_string(root.join("owner.json"))
        .ok()
        .and_then(|s| JsonParser::parse(&s))
        .and_then(|v| match v {
            JsonVal::Obj(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

fn save_kbd_record(root: &Path, rec: &KbdOwnerRecord<'_>) -> DomainResult<()> {
    let mut fields = vec![format!("\"state\":{}", escape_json_string(rec.state))];
    if let Some(p) = rec.pid {
        fields.push(format!("\"pid\":{p}"));
    }
    if let Some(s) = rec.start {
        fields.push(format!("\"start\":{}", escape_json_string(s)));
    }
    if let Some(t) = rec.token {
        fields.push(format!("\"token\":{}", escape_json_string(t)));
    }
    if let Some(s) = rec.session {
        fields.push(format!("\"session\":{}", escape_json_string(s)));
    }
    if let Some(l) = rec.lux {
        fields.push(format!("\"lux\":{l:.2}"));
    }
    if let Some(lvl) = rec.level {
        fields.push(format!("\"level\":{lvl}"));
    }
    fields.push(format!(
        "\"typing_idle\":{}",
        if rec.typing_idle { "true" } else { "false" }
    ));
    if let Some(r) = rec.reason {
        fields.push(format!("\"reason\":{}", escape_json_string(r)));
    }
    let payload = format!("{{{}}}\n", fields.join(","));
    atomic_write_private(&root.join("owner.json"), payload.as_bytes(), 0o600)
}

fn kbd_worker_alive(rec: &BTreeMap<String, JsonVal>) -> Option<i32> {
    let pid = rec.get("pid").and_then(JsonVal::as_i64)? as i32;
    let start = rec.get("start").and_then(JsonVal::as_str)?;
    let token = rec.get("token").and_then(JsonVal::as_str)?;
    if token.is_empty() {
        return None;
    }
    let proc_id = read_proc_identity(pid)?;
    if proc_id.start_time == start
        && proc_id.cmdline.iter().any(|a| a == "_watch")
        && proc_id.cmdline.iter().any(|a| a == token)
    {
        Some(pid)
    } else {
        None
    }
}

fn kbd_trigger_idle() -> bool {
    fs::read_to_string(Path::new(KBD_LED_DIR).join("trigger"))
        .map(|s| s.contains("[none]"))
        .unwrap_or(true)
}

pub fn parse_wlr_randr_json(raw: &str) -> Vec<RandrOutput> {
    let Some(JsonVal::Arr(arr)) = JsonParser::parse(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(name) = item.get("name").and_then(JsonVal::as_str) else {
            continue;
        };
        let enabled = item
            .get("enabled")
            .and_then(JsonVal::as_bool)
            .unwrap_or(false);
        let pos_x = item
            .get("position")
            .and_then(|p| p.get("x"))
            .and_then(JsonVal::as_i64)
            .unwrap_or(0) as i32;
        let pos_y = item
            .get("position")
            .and_then(|p| p.get("y"))
            .and_then(JsonVal::as_i64)
            .unwrap_or(0) as i32;

        let mut current_mode = None;
        let mut preferred_mode = None;
        let mut cur_dims: Option<(u32, u32)> = None;

        if let Some(modes) = item.get("modes").and_then(JsonVal::as_arr) {
            for m in modes {
                let w = m.get("width").and_then(JsonVal::as_i64).unwrap_or(0) as u32;
                let h = m.get("height").and_then(JsonVal::as_i64).unwrap_or(0) as u32;
                if w == 0 || h == 0 {
                    continue;
                }
                let mode_str = format!("{w}x{h}");
                if m.get("current").and_then(JsonVal::as_bool) == Some(true) {
                    current_mode = Some(mode_str.clone());
                    cur_dims = Some((w, h));
                }
                if m.get("preferred").and_then(JsonVal::as_bool) == Some(true)
                    && preferred_mode.is_none()
                {
                    preferred_mode = Some(mode_str);
                }
            }
        }

        let geometry = if enabled {
            cur_dims.map(|(width, height)| RandrGeometry {
                width,
                height,
                x: pos_x,
                y: pos_y,
            })
        } else {
            None
        };

        out.push(RandrOutput {
            name: name.to_string(),
            connected: true,
            primary: name.starts_with("eDP") && enabled,
            geometry,
            current_mode: if enabled { current_mode } else { None },
            preferred_mode,
        });
    }
    out
}

pub struct NativeDisplayHardware<R: CommandRunner, F: FileSystem> {
    runner: R,
    fs: F,
}

impl<R: CommandRunner, F: FileSystem> NativeDisplayHardware<R, F> {
    pub fn new(runner: R, fs: F) -> Self {
        Self { runner, fs }
    }

    fn runtime_dir() -> DomainResult<PathBuf> {
        let dir = env::var("XDG_RUNTIME_DIR")
            .map_err(|_| DomainError::Unsupported("XDG_RUNTIME_DIR tidak tersedia.".into()))?;
        if !dir.starts_with('/') {
            return Err(DomainError::Unsupported(
                "XDG_RUNTIME_DIR tidak valid.".into(),
            ));
        }
        Ok(PathBuf::from(dir))
    }

    fn display_var() -> DomainResult<String> {
        env::var("DISPLAY").map_err(|_| {
            DomainError::Unsupported("sesi X11 tidak tersedia; jalankan dari terminal Openbox".into())
        })
    }

    fn read_xprop_pixmaps(&self) -> DomainResult<(String, String)> {
        let out = self
            .runner
            .run("xprop", &["-root", "_XROOTPMAP_ID", "ESETROOT_PMAP_ID"])?;
        if !out.success() {
            return Err(DomainError::Unsupported("xprop gagal membaca pixmap.".into()));
        }
        let mut ids = Vec::new();
        for line in out.stdout.lines() {
            if let Some((_, rhs)) = line.split_once("pixmap id # ") {
                let id = rhs.trim();
                if id.starts_with("0x") {
                    ids.push(id.to_string());
                }
            }
        }
        if ids.len() != 2 || ids[0] != ids[1] {
            return Err(DomainError::Unsupported(
                "properti pixmap X11 tidak cocok.".into(),
            ));
        }
        Ok((ids[0].clone(), ids[1].clone()))
    }

    fn parse_edp1_xid(&self) -> DomainResult<u64> {
        let out = self.runner.run("xrandr", &["--verbose"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "xrandr --verbose".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        let mut in_edp = false;
        for line in out.stdout.lines() {
            if !line.starts_with(' ') && !line.starts_with('\t') {
                in_edp = line.starts_with("eDP-1 connected");
                continue;
            }
            if in_edp {
                if let Some((_, hex)) = line.split_once("Identifier:") {
                    let trimmed = hex.trim().trim_start_matches("0x");
                    return u64::from_str_radix(trimmed, 16).map_err(|_| {
                        DomainError::Unsupported("Identifier RandR eDP-1 tidak valid.".into())
                    });
                }
            }
        }
        Err(DomainError::Unsupported(
            "layar laptop eDP-1 tidak terhubung atau Identifier tidak terbaca.".into(),
        ))
    }

    fn read_als_lux() -> DomainResult<f64> {
        let entries = fs::read_dir(IIO_DIR)
            .map_err(|e| DomainError::Io(format!("read {IIO_DIR}: {e}")))?;
        let mut sensors = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            let name = fs::read_to_string(p.join("name"))
                .unwrap_or_default()
                .trim()
                .to_string();
            if name == "als" && p.join("in_illuminance_raw").is_file() {
                sensors.push(p);
            }
        }
        if sensors.len() != 1 {
            return Err(DomainError::Unsupported(
                "perlu tepat satu IIO ALS yang mengekspos illuminance.".into(),
            ));
        }
        let s = &sensors[0];
        let read_f = |name: &str| -> DomainResult<f64> {
            let v = fs::read_to_string(s.join(name))
                .map_err(|e| DomainError::Io(format!("read {name}: {e}")))?
                .trim()
                .parse::<f64>()
                .map_err(|_| DomainError::Unsupported(format!("nilai {name} tidak valid")))?;
            if !v.is_finite() {
                return Err(DomainError::Unsupported(format!("{name} tidak finite")));
            }
            Ok(v)
        };
        let raw = read_f("in_illuminance_raw")?;
        let offset = read_f("in_illuminance_offset").unwrap_or(0.0);
        let scale = read_f("in_illuminance_scale")?;
        let lux = (raw + offset) * scale;
        if scale <= 0.0 || !lux.is_finite() || lux < 0.0 {
            return Err(DomainError::Unsupported(
                "illuminance/scale di luar rentang valid.".into(),
            ));
        }
        Ok(lux)
    }

    fn read_kbd_level() -> DomainResult<u8> {
        let raw = fs::read_to_string(Path::new(KBD_LED_DIR).join("brightness"))
            .map_err(|e| DomainError::Io(format!("read kbd brightness: {e}")))?;
        let lvl = raw
            .trim()
            .parse::<u8>()
            .map_err(|_| DomainError::Unsupported("level keyboard tidak valid.".into()))?;
        if lvl > 3 {
            return Err(DomainError::Unsupported(
                "level keyboard bukan 0..3.".into(),
            ));
        }
        Ok(lvl)
    }

    fn write_kbd_level(level: u8) -> DomainResult<()> {
        let path = Path::new(KBD_LED_DIR).join("brightness");
        let mut child = Command::new("sudo")
            .args(["-n", "tee", "--"])
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| DomainError::Io(format!("spawn sudo tee: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(format!("{level}\n").as_bytes());
        }
        let out = child
            .wait_with_output()
            .map_err(|e| DomainError::Io(format!("wait sudo tee: {e}")))?;
        if !out.status.success() {
            return Err(DomainError::CommandFailed {
                program: "sudo -n tee kbd_backlight".into(),
                code: out.status.code(),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        if Self::read_kbd_level()? != level {
            return Err(DomainError::Unsupported(
                "readback LED keyboard tidak cocok.".into(),
            ));
        }
        Ok(())
    }

    fn run_kbd_watch(root: &Path, token: &str) -> DomainResult<String> {
        let Some(_run_lock) = FileLockGuard::try_acquire(&root.join("run.lock")) else {
            return Err(DomainError::Unsupported(
                "worker lampu keyboard lain sedang aktif.".into(),
            ));
        };
        let record = read_kbd_record(root);
        if record.get("token").and_then(JsonVal::as_str) != Some(token) {
            return Err(DomainError::Unsupported(
                "permintaan worker lampu keyboard tidak cocok.".into(),
            ));
        }
        let session_id = record
            .get("session")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string();
        let is_wayland = super::wayland::is_wayland_active();
        let display = if is_wayland {
            super::wayland::wayland_display_var()?
        } else {
            Self::display_var()?
        };
        let pid = std::process::id();
        let start = read_proc_identity(pid as i32)
            .map(|p| p.start_time)
            .unwrap_or_default();

        KBD_STOP.store(false, Ordering::SeqCst);
        KBD_PRESERVE.store(false, Ordering::SeqCst);
        unsafe {
            signal(SIGTERM, kbd_on_signal);
            signal(SIGINT, kbd_on_signal);
            signal(SIGHUP, kbd_on_signal);
            signal(SIGUSR1, kbd_on_signal);
        }

        let mut keys = match KbdActivityMonitor::open() {
            Ok(k) => k,
            Err(e) => {
                let msg = e.to_string();
                let _ = save_kbd_record(
                    root,
                    &KbdOwnerRecord {
                        state: "UNAVAILABLE",
                        pid: None,
                        start: None,
                        token: Some(token),
                        session: Some(&session_id),
                        lux: None,
                        level: None,
                        typing_idle: false,
                        reason: Some(&msg),
                    },
                );
                return Err(e);
            }
        };
        let hw_events = KbdHardwareEvents::open();
        let mut last = Self::read_kbd_level()?;
        let mut ambient = last;
        let mut prev_timed_out = false;
        let mut manual = false;
        let mut next_sample = Instant::now();

        let loop_res: DomainResult<()> = (|| {
            while !KBD_STOP.load(Ordering::SeqCst) {
                let cur_sess = if is_wayland {
                    super::wayland::wayland_session_identity()
                        .ok()
                        .map(|(s, _, _)| s)
                } else {
                    x11_server_identity(&display).ok().map(|(s, _, _)| s)
                };
                if cur_sess.as_deref() != Some(session_id.as_str()) {
                    let _ = save_kbd_record(
                        root,
                        &KbdOwnerRecord {
                            state: "OFF",
                            pid: None,
                            start: None,
                            token: None,
                            session: None,
                            lux: None,
                            level: Some(last),
                            typing_idle: false,
                            reason: Some(if is_wayland {
                                "Sesi Wayland berubah; LED tidak ditimpa."
                            } else {
                                "Sesi X11 berubah; LED tidak ditimpa."
                            }),
                        },
                    );
                    return Ok(());
                }
                if hw_events.as_ref().is_some_and(KbdHardwareEvents::changed)
                    || Self::read_kbd_level()? != last
                    || !kbd_trigger_idle()
                {
                    manual = true;
                    break;
                }
                let idle = keys.idle_secs();
                let timed_out = idle >= KBD_TYPING_TIMEOUT_SECS;
                if timed_out != prev_timed_out {
                    prev_timed_out = timed_out;
                    next_sample = Instant::now();
                }
                if Instant::now() >= next_sample {
                    let lux = Self::read_als_lux()?;
                    ambient = kbd_target_level(lux, ambient);
                    let wanted = if timed_out { 0 } else { ambient };
                    if wanted != last {
                        if hw_events.as_ref().is_some_and(KbdHardwareEvents::changed)
                            || Self::read_kbd_level()? != last
                            || !kbd_trigger_idle()
                        {
                            manual = true;
                            break;
                        }
                        Self::write_kbd_level(wanted)?;
                        last = wanted;
                    }
                    save_kbd_record(
                        root,
                        &KbdOwnerRecord {
                            state: "AUTO",
                            pid: Some(pid),
                            start: Some(&start),
                            token: Some(token),
                            session: Some(&session_id),
                            lux: Some(lux),
                            level: Some(last),
                            typing_idle: timed_out,
                            reason: None,
                        },
                    )?;
                    next_sample = Instant::now() + Duration::from_secs(1);
                }
                thread::sleep(Duration::from_millis(100));
            }
            Ok(())
        })();

        let final_level = Self::read_kbd_level().ok();
        let hw_changed_late = hw_events.as_ref().is_some_and(KbdHardwareEvents::changed)
            || final_level.is_some_and(|l| l != last)
            || !kbd_trigger_idle();
        if let Err(err) = loop_res {
            let msg = err.to_string();
            let _ = save_kbd_record(
                root,
                &KbdOwnerRecord {
                    state: "UNAVAILABLE",
                    pid: None,
                    start: None,
                    token: None,
                    session: None,
                    lux: None,
                    level: final_level,
                    typing_idle: false,
                    reason: Some(&msg),
                },
            );
            return Err(err);
        }
        if manual || hw_changed_late {
            let _ = save_kbd_record(
                root,
                &KbdOwnerRecord {
                    state: "MANUAL",
                    pid: None,
                    start: None,
                    token: None,
                    session: None,
                    lux: None,
                    level: final_level,
                    typing_idle: false,
                    reason: Some("Perubahan manual/F4; auto berhenti."),
                },
            );
        } else {
            let _ = save_kbd_record(
                root,
                &KbdOwnerRecord {
                    state: "OFF",
                    pid: None,
                    start: None,
                    token: None,
                    session: None,
                    lux: None,
                    level: final_level,
                    typing_idle: false,
                    reason: Some("Auto OFF; level lampu dipertahankan."),
                },
            );
        }
        Ok(String::new())
    }

    fn list_live_wallpapers(live_dir: &Path) -> Vec<String> {
        let Ok(entries) = fs::read_dir(live_dir) else {
            return Vec::new();
        };
        let mut videos: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                if !path.is_file() {
                    return None;
                }
                let name = e.file_name().to_string_lossy().into_owned();
                if is_live_wallpaper_file(&name) {
                    Some(name)
                } else {
                    None
                }
            })
            .collect();
        videos.sort();
        videos
    }

    fn proc_matches_name(pid: i32, expected: &str) -> bool {
        let Some(id) = read_proc_identity(pid) else {
            return false;
        };
        if let Some(exe) = id
            .cmdline
            .first()
            .and_then(|s| Path::new(s).file_name())
            .and_then(|s| s.to_str())
        {
            if exe == expected {
                return true;
            }
        }
        fs::read_to_string(format!("/proc/{pid}/comm"))
            .map(|c| c.trim() == expected)
            .unwrap_or(false)
    }

    fn stop_user_wallpaper_procs(name: &str, pid_path: &Path, keep_pid: Option<i32>) {
        let mut killed: Vec<i32> = Vec::new();
        if let Some(tracked) = fs::read_to_string(pid_path)
            .ok()
            .and_then(|s| s.trim().parse::<i32>().ok())
        {
            if Some(tracked) != keep_pid && Self::proc_matches_name(tracked, name) {
                let _ = send_sigterm(tracked);
                killed.push(tracked);
            }
        }
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() else {
                    continue;
                };
                if Some(pid) == keep_pid || killed.contains(&pid) {
                    continue;
                }
                if Self::proc_matches_name(pid, name) {
                    let _ = send_sigterm(pid);
                    killed.push(pid);
                }
            }
        }
        if !killed.is_empty() {
            for _ in 0..10 {
                killed.retain(|&pid| Self::proc_matches_name(pid, name));
                if killed.is_empty() {
                    break;
                }
                thread::sleep(Duration::from_millis(40));
            }
            for pid in killed {
                let _ = send_sigkill(pid);
            }
        }
        if keep_pid.is_none() {
            let _ = fs::remove_file(pid_path);
        }
    }

    fn which_in_path(program: &str) -> bool {
        let path_var = env::var("PATH").unwrap_or_default();
        for dir in env::split_paths(&path_var) {
            let cand = dir.join(program);
            if cand.is_file() {
                return true;
            }
        }
        false
    }
}

impl<R: CommandRunner, F: FileSystem> DisplayPort for NativeDisplayHardware<R, F> {
    fn backlight_status(&self) -> DomainResult<String> {
        let out = self
            .runner
            .run("brightnessctl", &["-d", BACKLIGHT_DEV, "info"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "brightnessctl".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        if super::wayland::is_wayland_active() {
            let _ = super::wayland::labwc_hdr("sync-backlight");
        }
        Ok(out.stdout)
    }

    fn set_backlight_percent(&self, percent: u8) -> DomainResult<String> {
        let pct = format!("{percent}%");
        let out = self.runner.run(
            "brightnessctl",
            &["-d", BACKLIGHT_DEV, "--min-value=0", "set", &pct],
        )?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "brightnessctl".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        if super::wayland::is_wayland_active() {
            let _ = super::wayland::labwc_hdr("sync-backlight");
        }
        Ok(out.stdout)
    }

    fn query_randr(&self) -> DomainResult<Vec<RandrOutput>> {
        if super::wayland::is_wayland_active() {
            let out = self.runner.run("wlr-randr", &["--json"])?;
            if !out.success() {
                return Err(DomainError::CommandFailed {
                    program: "wlr-randr --json".into(),
                    code: out.status_code,
                    stderr: out.stderr,
                });
            }
            let parsed = parse_wlr_randr_json(&out.stdout);
            if parsed.is_empty() {
                return Err(DomainError::Unsupported(
                    "output Wayland (wlr-randr) tidak terbaca.".into(),
                ));
            }
            return Ok(parsed);
        }
        let out = self.runner.run("xrandr", &["--query"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "xrandr".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        let parsed = parse_xrandr_query(&out.stdout);
        if parsed.is_empty() {
            return Err(DomainError::Unsupported(
                "output RandR tidak terbaca.".into(),
            ));
        }
        Ok(parsed)
    }

    fn apply_layar_mode(
        &self,
        mode: LayarMode,
        panel: &RandrOutput,
        external: Option<&RandrOutput>,
    ) -> DomainResult<()> {
        if super::wayland::is_wayland_active() {
            let _ = self.runner.run("pkill", &["-x", "wl-mirror"]);
            let panel_w = panel
                .geometry
                .as_ref()
                .map(|g| g.width)
                .or_else(|| {
                    panel
                        .preferred_mode
                        .as_deref()
                        .and_then(|m| m.split_once('x'))
                        .and_then(|(w, _)| w.parse::<u32>().ok())
                })
                .unwrap_or(1920);
            let right_pos = format!("{panel_w},0");
            let mut args: Vec<&str> = Vec::new();
            match mode {
                LayarMode::Laptop => {
                    args.extend(["--output", &panel.name, "--on", "--pos", "0,0"]);
                    if let Some(ext) = external {
                        args.extend(["--output", &ext.name, "--off"]);
                    }
                }
                LayarMode::Duplikat => {
                    let ext = external.ok_or_else(|| {
                        DomainError::Unsupported(
                            "tidak ada layar eksternal untuk duplikat.".into(),
                        )
                    })?;
                    args.extend([
                        "--output",
                        &panel.name,
                        "--on",
                        "--pos",
                        "0,0",
                        "--output",
                        &ext.name,
                        "--on",
                        "--pos",
                        "0,0",
                    ]);
                }
                LayarMode::Perluas => {
                    let ext = external.ok_or_else(|| {
                        DomainError::Unsupported("tidak ada layar eksternal untuk perluas.".into())
                    })?;
                    args.extend([
                        "--output",
                        &panel.name,
                        "--on",
                        "--pos",
                        "0,0",
                        "--output",
                        &ext.name,
                        "--on",
                        "--pos",
                        &right_pos,
                    ]);
                }
                LayarMode::Eksternal => {
                    let ext = external.ok_or_else(|| {
                        DomainError::Unsupported(
                            "tidak ada layar eksternal untuk eksternal saja.".into(),
                        )
                    })?;
                    args.extend([
                        "--output",
                        &ext.name,
                        "--on",
                        "--pos",
                        "0,0",
                        "--output",
                        &panel.name,
                        "--off",
                    ]);
                }
            }
            let out = self.runner.run("wlr-randr", &args)?;
            if !out.success() {
                return Err(DomainError::CommandFailed {
                    program: "wlr-randr".into(),
                    code: out.status_code,
                    stderr: out.stderr,
                });
            }
            return Ok(());
        }
        let mut args: Vec<&str> = Vec::new();
        match mode {
            LayarMode::Laptop => {
                args.extend(["--output", &panel.name, "--auto", "--primary"]);
                if let Some(ext) = external {
                    args.extend(["--output", &ext.name, "--off"]);
                }
            }
            LayarMode::Duplikat => {
                let ext = external.ok_or_else(|| {
                    DomainError::Unsupported("tidak ada layar eksternal untuk duplikat.".into())
                })?;
                args.extend([
                    "--output",
                    &panel.name,
                    "--auto",
                    "--primary",
                    "--output",
                    &ext.name,
                    "--auto",
                    "--same-as",
                    &panel.name,
                ]);
            }
            LayarMode::Perluas => {
                let ext = external.ok_or_else(|| {
                    DomainError::Unsupported("tidak ada layar eksternal untuk perluas.".into())
                })?;
                args.extend([
                    "--output",
                    &panel.name,
                    "--auto",
                    "--primary",
                    "--output",
                    &ext.name,
                    "--auto",
                    "--right-of",
                    &panel.name,
                ]);
            }
            LayarMode::Eksternal => {
                let ext = external.ok_or_else(|| {
                    DomainError::Unsupported("tidak ada layar eksternal.".into())
                })?;
                args.extend([
                    "--output",
                    &ext.name,
                    "--auto",
                    "--primary",
                    "--output",
                    &panel.name,
                    "--off",
                ]);
            }
        }
        let out = self.runner.run("xrandr", &args)?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "xrandr".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(())
    }

    fn run_wp(&self, action: WpAction) -> DomainResult<String> {
        let home = self
            .fs
            .home_dir()
            .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
        let media = home.join("bin/.wp");
        let live_dir = media.join("live");

        if action == WpAction::LiveList {
            let videos = Self::list_live_wallpapers(&live_dir);
            if videos.is_empty() {
                return Ok(
                    "LIVE_WALLPAPER=EMPTY (video tidak tersedia di ~/bin/.wp/live)\n".into(),
                );
            }
            let mut out = format!("LIVE_WALLPAPER_COUNT={}\n", videos.len());
            for (i, v) in videos.iter().enumerate() {
                out.push_str(&format!("  {}. {v}\n", i + 1));
            }
            return Ok(out);
        }

        let is_wayland = super::wayland::is_wayland_active();
        let (display, server) = if is_wayland {
            let wd = super::wayland::wayland_display_var()?;
            let (sess, _, _) = super::wayland::wayland_session_identity()?;
            (wd, sess)
        } else {
            let d = Self::display_var()?;
            let (s, _, _) = x11_server_identity(&d)?;
            (d, s)
        };
        let state_root = Self::runtime_dir()?.join("arch-blueprint/wp");
        fs::create_dir_all(&state_root)
            .map_err(|e| DomainError::Io(format!("mkdir wp state: {e}")))?;

        if matches!(action, WpAction::LiveCycle | WpAction::LiveNamed(_)) {
            if !is_wayland {
                return Err(DomainError::Unsupported(
                    "live wallpaper memerlukan sesi Wayland (mpvpaper)".into(),
                ));
            }
            let videos = Self::list_live_wallpapers(&live_dir);
            if videos.is_empty() {
                return Err(DomainError::NotFound(
                    "video tidak tersedia di ~/bin/.wp/live".into(),
                ));
            }
            if !Self::which_in_path("mpvpaper") {
                return Err(DomainError::NotFound(
                    "mpvpaper belum terpasang (pasang mpvpaper untuk live wallpaper)".into(),
                ));
            }
            let mpv_pid_path = state_root.join("mpvpaper.pid");
            let swaybg_pid_path = state_root.join("swaybg.pid");
            let live_state_path = state_root.join("live.state");
            let choice_path = state_root.join("choice.tsv");

            let live_running = fs::read_to_string(&mpv_pid_path)
                .ok()
                .and_then(|s| s.trim().parse::<i32>().ok())
                .map(|pid| Self::proc_matches_name(pid, "mpvpaper"))
                .unwrap_or(false);
            let choice_is_live = fs::read_to_string(&choice_path)
                .ok()
                .and_then(|s| s.split('\t').nth(1).map(|v| v.eq_ignore_ascii_case("live")))
                .unwrap_or(false);
            let current_live_name = if live_running && choice_is_live {
                fs::read_to_string(&live_state_path)
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            } else {
                None
            };

            let (idx, filename) = match &action {
                WpAction::LiveNamed(query) => find_named_live_wallpaper(&videos, query)
                    .ok_or_else(|| {
                        DomainError::NotFound(format!(
                            "video `{query}` tidak tersedia di ~/bin/.wp/live"
                        ))
                    })?,
                WpAction::LiveCycle => match select_next_live_wallpaper(
                    &videos,
                    current_live_name.as_deref(),
                ) {
                    Some(sel) => sel,
                    None => {
                        // Only 1 video exists and it is already playing: toggle cleanly to black.
                        return self.run_wp(WpAction::Off);
                    }
                },
                _ => unreachable!(),
            };

            let video_path = live_dir.join(filename);
            let video_str = video_path.to_string_lossy().into_owned();
            let mpv_opts = "no-audio loop hwdec=auto-safe panscan=1.0";
            let new_pid = spawn_detached(
                "mpvpaper",
                &["-p", "-o", mpv_opts, "ALL", &video_str],
                &[],
            )? as i32;
            // Allow mpvpaper to attach its Wayland background layer before replacing prior wallpaper.
            thread::sleep(Duration::from_millis(300));
            if !Self::proc_matches_name(new_pid, "mpvpaper") {
                return Err(DomainError::Unsupported(format!(
                    "mpvpaper gagal memutar `{filename}`"
                )));
            }
            Self::stop_user_wallpaper_procs("mpvpaper", &mpv_pid_path, Some(new_pid));
            Self::stop_user_wallpaper_procs("swaybg", &swaybg_pid_path, None);
            self.fs.write_string(&mpv_pid_path, &format!("{new_pid}\n"))?;
            self.fs.write_string(&live_state_path, &format!("{filename}\n"))?;
            let token = format!("mpvpaper:{new_pid}:{filename}");
            let last_line = format!("1\tON\t{display}\t{server}\t{token}\n");
            let choice_line = format!("1\tLIVE\t{display}\t{server}\t{token}\n");
            self.fs.write_string(&choice_path, &choice_line)?;
            self.fs.write_string(&state_root.join("last.tsv"), &last_line)?;
            return Ok(format!(
                "WALLPAPER=LIVE ({}/{} · {filename})\n",
                idx + 1,
                videos.len()
            ));
        }

        let resolved = match action {
            WpAction::Cycle => {
                let choice_path = state_root.join("choice.tsv");
                let prev = if choice_path.is_file() {
                    fs::read_to_string(&choice_path)
                        .ok()
                        .and_then(|s| s.split('\t').nth(1).map(String::from))
                        .unwrap_or_else(|| "off".to_string())
                } else {
                    "off".to_string()
                };
                next_wp_cycle(&prev)
            }
            WpAction::LiveOff => WpAction::Off,
            other => other,
        };

        let (file, layout, receipt_mode, label) = match resolved {
            WpAction::On => ("mountain.jpg", "--bg-max", "ON", "ON"),
            WpAction::Nakal => ("nakal.png", "--bg-max", "ON", "NAKAL"),
            WpAction::Off => ("black.ppm", "--bg-fill", "OFF", "OFF"),
            _ => return Err(DomainError::InvalidArgument("wp: invalid mode".into())),
        };

        if is_wayland {
            let pid_path = state_root.join("swaybg.pid");
            let mpv_pid_path = state_root.join("mpvpaper.pid");
            let mut args: Vec<String> = vec!["-c".into(), "#000000".into()];
            if resolved != WpAction::Off {
                let image = media.join(file);
                if !image.is_file() {
                    return Err(DomainError::NotFound(format!(
                        "media tidak tersedia: {}",
                        image.display()
                    )));
                }
                args.push("-m".into());
                args.push("fit".into());
                args.push("-i".into());
                args.push(image.to_string_lossy().into_owned());
            }
            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let new_pid = spawn_detached("swaybg", &arg_refs, &[])? as i32;
            // Let the new swaybg surface commit before terminating prior wallpaper processes.
            thread::sleep(Duration::from_millis(120));
            Self::stop_user_wallpaper_procs("swaybg", &pid_path, Some(new_pid));
            Self::stop_user_wallpaper_procs("mpvpaper", &mpv_pid_path, None);
            self.fs.write_string(&pid_path, &format!("{new_pid}\n"))?;
            let token = format!("swaybg:{new_pid}");
            let last_line = format!("1\t{receipt_mode}\t{display}\t{server}\t{token}\n");
            let choice_line = format!("1\t{label}\t{display}\t{server}\t{token}\n");
            self.fs.write_string(&state_root.join("choice.tsv"), &choice_line)?;
            self.fs.write_string(&state_root.join("last.tsv"), &last_line)?;
            return Ok(format!("WALLPAPER={label}\n"));
        }

        let image = media.join(file);
        if !image.is_file() {
            return Err(DomainError::NotFound(format!(
                "media tidak tersedia: {}",
                image.display()
            )));
        }
        let img_str = image.to_string_lossy().into_owned();
        let out = self
            .runner
            .run("feh", &["--no-fehbg", "--image-bg", "black", layout, &img_str])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "feh".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        let (pix, _) = self.read_xprop_pixmaps()?;
        let last_line = format!("1\t{receipt_mode}\t{display}\t{server}\t{pix}\n");
        let choice_line = format!("1\t{label}\t{display}\t{server}\t{pix}\n");
        self.fs.write_string(&state_root.join("choice.tsv"), &choice_line)?;
        self.fs.write_string(&state_root.join("last.tsv"), &last_line)?;
        Ok(format!("WALLPAPER={label}\n"))
    }

    fn run_oled(&self, action: OledAction) -> DomainResult<String> {
        let shift = |arg: &str| super::oled_shift::run_oled_shift(&self.runner, &[arg.to_string()]);
        match action {
            OledAction::Help => Ok(String::new()),
            OledAction::Status => shift("status"),
            OledAction::Off => {
                let _ = self
                    .runner
                    .run("systemctl", &["--user", "stop", OLED_UNIT, OLED_PROBE]);
                let _ = shift("recover");
                Ok("OLED_SHIFT=OFF\n".into())
            }
            OledAction::Test => {
                let active = self
                    .runner
                    .run("systemctl", &["--user", "is-active", "--quiet", OLED_UNIT])?
                    .success();
                if active {
                    return Err(DomainError::Unsupported(
                        "jalankan oled off sebelum menguji.".into(),
                    ));
                }
                if super::wayland::is_wayland_active() {
                    let _ = super::wayland::wayland_display_var()?;
                    let _ = self.runner.run(
                        "systemctl",
                        &[
                            "--user",
                            "import-environment",
                            "WAYLAND_DISPLAY",
                            "XDG_SESSION_TYPE",
                            "DISPLAY",
                            "XAUTHORITY",
                        ],
                    );
                } else {
                    let _ = Self::display_var()?;
                    let _ = self
                        .runner
                        .run("systemctl", &["--user", "import-environment", "DISPLAY", "XAUTHORITY"]);
                }
                let _ = self.runner.run("systemctl", &["--user", "daemon-reload"]);
                let out = self
                    .runner
                    .run("systemctl", &["--user", "start", OLED_PROBE])?;
                if !out.success() {
                    return Err(DomainError::CommandFailed {
                        program: "systemctl start oled probe".into(),
                        code: out.status_code,
                        stderr: out.stderr,
                    });
                }
                let _ = shift("ready")?;
                Ok("OLED_NATIVE_API=PASS; OLED_SHIFT=OFF; uji visual masih perlu diperiksa.\n".into())
            }
            OledAction::On | OledAction::Session => {
                let is_wl = super::wayland::is_wayland_active();
                if is_wl {
                    let _ = super::wayland::wayland_display_var()?;
                    let _ = self.runner.run(
                        "systemctl",
                        &[
                            "--user",
                            "import-environment",
                            "WAYLAND_DISPLAY",
                            "XDG_SESSION_TYPE",
                            "DISPLAY",
                            "XAUTHORITY",
                        ],
                    );
                } else {
                    let _ = Self::display_var()?;
                    let _ = self
                        .runner
                        .run("systemctl", &["--user", "import-environment", "DISPLAY", "XAUTHORITY"]);
                }
                let _ = self.runner.run("systemctl", &["--user", "daemon-reload"]);
                if action == OledAction::Session {
                    let active = self
                        .runner
                        .run("systemctl", &["--user", "is-active", "--quiet", OLED_UNIT])?
                        .success();
                    if active && shift("active-session").is_ok() {
                        return Ok(String::new());
                    }
                    let _ = self
                        .runner
                        .run("systemctl", &["--user", "stop", OLED_UNIT, OLED_PROBE]);
                    let _ = shift("recover");
                    let _ = self
                        .runner
                        .run("systemctl", &["--user", "reset-failed", OLED_UNIT, OLED_PROBE]);
                    if shift("ready").is_err() {
                        let _ = self
                            .runner
                            .run("systemctl", &["--user", "start", OLED_PROBE]);
                        let _ = shift("ready")?;
                    }
                }
                let start = self
                    .runner
                    .run("systemctl", &["--user", "start", OLED_UNIT])?;
                if !start.success() {
                    return Err(DomainError::CommandFailed {
                        program: "systemctl start oled".into(),
                        code: start.status_code,
                        stderr: start.stderr,
                    });
                }
                let backend = if is_wl { "LABWC_NATIVE" } else { "PICOM_XRENDER" };
                Ok(format!(
                    "OLED_SHIFT=ACTIVE; INTERVAL=60s; RADIUS=1px; BACKEND={backend}\n"
                ))
            }
        }
    }

    fn run_malam(&self, action: MalamAction) -> DomainResult<String> {
        let is_wayland = super::wayland::is_wayland_active();
        let (display, session_id) = if is_wayland {
            let wd = super::wayland::wayland_display_var()?;
            let (sess, _, _) = super::wayland::wayland_session_identity()?;
            (format!("wl:{wd}"), sess)
        } else {
            let d = Self::display_var()?;
            let (s, _, _) = x11_server_identity(&d)?;
            (d, s)
        };
        let key = &sha256_hex(display.trim_end_matches(".0").as_bytes())[..12];
        let root = Self::runtime_dir()?
            .join("arch-blueprint")
            .join(format!("malam-{key}"));
        let state_path = root.join("owner.tsv");

        let read_owner = || -> Option<(String, String, i32, String)> {
            let raw = fs::read_to_string(&state_path).ok()?;
            let parts: Vec<&str> = raw.trim().split('\t').collect();
            if parts.len() != 4 {
                return None;
            }
            let pid = parts[2].parse::<i32>().ok()?;
            Some((
                parts[0].to_string(),
                parts[1].to_string(),
                pid,
                parts[3].to_string(),
            ))
        };

        let existing = read_owner().filter(|(sess, _, _, _)| sess == &session_id);
        let alive_owner = existing.as_ref().and_then(|(_, mode, pid, start)| {
            let proc_id = read_proc_identity(*pid)?;
            if &proc_id.start_time == start {
                Some((mode.clone(), *pid))
            } else {
                None
            }
        });

        match action {
            MalamAction::Help => Ok(String::new()),
            MalamAction::Status => {
                if let Some((mode, _)) = alive_owner {
                    Ok(format!("MALAM={}\n", mode.to_uppercase()))
                } else {
                    Ok("MALAM=OFF\n".into())
                }
            }
            MalamAction::Off => {
                if let Some((_, pid)) = alive_owner {
                    send_sigterm(pid)?;
                    for _ in 0..80 {
                        if read_proc_identity(pid).is_none() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(25));
                    }
                    let _ = fs::remove_file(&state_path);
                    Ok("MALAM=OFF (warna awal dipulihkan; jadwal berhenti)\n".into())
                } else {
                    let _ = fs::remove_file(&state_path);
                    Ok("MALAM=OFF (efek controller tidak aktif)\n".into())
                }
            }
            MalamAction::On | MalamAction::Auto => {
                let mode = if action == MalamAction::On {
                    "on"
                } else {
                    "auto"
                };
                if let Some((cur_mode, _)) = &alive_owner {
                    if cur_mode == mode {
                        return Ok(format!(
                            "MALAM={} (sudah aktif, tidak menduplikasi proses)\n",
                            mode.to_uppercase()
                        ));
                    }
                }
                if let Some((_, pid)) = alive_owner {
                    let _ = send_sigterm(pid);
                    for _ in 0..60 {
                        if read_proc_identity(pid).is_none() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(25));
                    }
                    let _ = fs::remove_file(&state_path);
                }
                fs::create_dir_all(&root)
                    .map_err(|e| DomainError::Io(format!("mkdir malam: {e}")))?;
                let child = if is_wayland {
                    let cfg_path = root.join("gammastep.conf");
                    self.fs.write_string(&cfg_path, &gammastep_config(mode))?;
                    Command::new("gammastep")
                        .args(["-v", "-r", "-m", "wayland", "-c"])
                        .arg(&cfg_path)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|e| DomainError::Io(format!("spawn gammastep: {e}")))?
                } else {
                    let cfg_path = root.join("redshift.conf");
                    self.fs.write_string(&cfg_path, &redshift_config(mode))?;
                    Command::new("redshift")
                        .args(["-v", "-r", "-m", "randr", "-c"])
                        .arg(&cfg_path)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|e| DomainError::Io(format!("spawn redshift: {e}")))?
                };
                let pid = child.id() as i32;
                let start = read_proc_identity(pid)
                    .map(|p| p.start_time)
                    .unwrap_or_default();
                self.fs.write_string(
                    &state_path,
                    &format!("{session_id}\t{mode}\t{pid}\t{start}\n"),
                )?;
                Ok(format!("MALAM={}\n", mode.to_uppercase()))
            }
        }
    }

    fn run_baca(&self, action: ToggleAction) -> DomainResult<String> {
        if super::wayland::is_wayland_active() {
            return match action {
                ToggleAction::Help => Ok(String::new()),
                ToggleAction::Status => {
                    let st = super::wayland::labwc_ctm("status")?;
                    let is_gray = super::wayland::labwc_ctm_is_gray(&st);
                    Ok(if is_gray { "BACA=ON\n" } else { "BACA=OFF\n" }.into())
                }
                ToggleAction::On => {
                    let _ = super::wayland::labwc_ctm_apply_and_confirm("gray")?;
                    Ok("BACA=ON\n".into())
                }
                ToggleAction::Off => {
                    let _ = super::wayland::labwc_ctm_apply_and_confirm("identity")?;
                    Ok("BACA=OFF\n".into())
                }
            };
        }
        let _ = Self::display_var()?;
        let xid = self.parse_edp1_xid()?;
        match action {
            ToggleAction::Help => Ok(String::new()),
            ToggleAction::Status => {
                let current = randr_ctm_read_or_write(xid, None)?;
                if current == CTM_GRAY {
                    Ok("BACA=ON\n".into())
                } else {
                    Ok("BACA=OFF\n".into())
                }
            }
            ToggleAction::On => {
                let after = randr_ctm_read_or_write(xid, Some(CTM_GRAY))?;
                if after != CTM_GRAY {
                    return Err(DomainError::Unsupported(
                        "readback CTM baca on tidak cocok.".into(),
                    ));
                }
                Ok("BACA=ON\n".into())
            }
            ToggleAction::Off => {
                let after = randr_ctm_read_or_write(xid, Some(CTM_IDENTITY))?;
                if after != CTM_IDENTITY {
                    return Err(DomainError::Unsupported(
                        "readback CTM baca off tidak cocok.".into(),
                    ));
                }
                Ok("BACA=OFF\n".into())
            }
        }
    }

    fn run_fokus(&self, action: ToggleAction) -> DomainResult<String> {
        if super::wayland::is_wayland_active() {
            return match action {
                ToggleAction::Help => Ok(String::new()),
                ToggleAction::Status => {
                    let st = super::wayland::labwc_fokus("status")?;
                    let active = st.get("fokus").and_then(JsonVal::as_bool).unwrap_or(false);
                    Ok(if active { "FOKUS=ON\n" } else { "FOKUS=OFF\n" }.into())
                }
                ToggleAction::On => {
                    let _ = super::wayland::labwc_fokus("on 0.85")?;
                    Ok("FOKUS=ON\n".into())
                }
                ToggleAction::Off => {
                    let _ = super::wayland::labwc_fokus("off")?;
                    Ok("FOKUS=OFF\n".into())
                }
            };
        }
        let display = Self::display_var()?;
        let (session_id, _, _) = x11_server_identity(&display)?;
        let key = &sha256_hex(display.trim_end_matches(".0").as_bytes())[..12];
        let root = Self::runtime_dir()?
            .join("arch-blueprint")
            .join(format!("fokus-{key}"));
        let owner = root.join("owner.tsv");

        let current_pid = fs::read_to_string(&owner).ok().and_then(|s| {
            let parts: Vec<&str> = s.trim().split('\t').collect();
            if parts.len() == 3 && parts[0] == session_id {
                let pid = parts[1].parse::<i32>().ok()?;
                let p = read_proc_identity(pid)?;
                if p.start_time == parts[2] {
                    return Some(pid);
                }
            }
            None
        });

        match action {
            ToggleAction::Help => Ok(String::new()),
            ToggleAction::Status => Ok(if current_pid.is_some() {
                "FOKUS=ON\n".into()
            } else {
                "FOKUS=OFF\n".into()
            }),
            ToggleAction::Off => {
                if let Some(pid) = current_pid {
                    let _ = send_sigterm(pid);
                }
                let _ = fs::remove_file(&owner);
                Ok("FOKUS=OFF\n".into())
            }
            ToggleAction::On => {
                if current_pid.is_some() {
                    return Ok("FOKUS=ON\n".into());
                }
                let home = self
                    .fs
                    .home_dir()
                    .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
                let overlay = home.join("bin/.fokus/overlay");
                if !overlay.is_file() {
                    return Err(DomainError::NotFound(
                        "helper overlay fokus belum dimaterialisasi.".into(),
                    ));
                }
                fs::create_dir_all(&root)
                    .map_err(|e| DomainError::Io(format!("mkdir fokus: {e}")))?;
                let picom_cfg = root.join("picom.conf");
                self.fs.write_string(
                    &picom_cfg,
                    "backend = \"xrender\";\nvsync = false;\nshadow = false;\nfading = false;\nunredir-if-possible = false;\ndetect-client-opacity = true;\n",
                )?;
                let token = &sha256_hex(format!("{session_id}:{key}").as_bytes())[..32];
                let child = Command::new(&overlay)
                    .args([
                        &display,
                        token,
                        &root.join("status.json").to_string_lossy(),
                        &picom_cfg.to_string_lossy(),
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| DomainError::Io(format!("spawn fokus overlay: {e}")))?;
                let pid = child.id() as i32;
                let start = read_proc_identity(pid)
                    .map(|p| p.start_time)
                    .unwrap_or_default();
                self.fs
                    .write_string(&owner, &format!("{session_id}\t{pid}\t{start}\n"))?;
                Ok("FOKUS=ON\n".into())
            }
        }
    }

    fn run_kbd(&self, action: KbdAction) -> DomainResult<String> {
        let root = Self::runtime_dir()?.join("arch-blueprint/kbd");
        ensure_private_dir(&root)?;

        if let KbdAction::Watch(token) = action {
            return Self::run_kbd_watch(&root, &token);
        }

        let _api_lock = FileLockGuard::acquire_blocking(&root.join("api.lock"))?;
        let record = read_kbd_record(&root);
        let alive_pid = kbd_worker_alive(&record);

        match action {
            KbdAction::Help => Ok(String::new()),
            KbdAction::Watch(_) => unreachable!(),
            KbdAction::Status => {
                let lvl = Self::read_kbd_level()?;
                let lux = Self::read_als_lux()?;
                let rec_state = record.get("state").and_then(JsonVal::as_str).unwrap_or("OFF");
                let state = if alive_pid.is_some() && rec_state == "AUTO" {
                    "AUTO"
                } else if rec_state == "MANUAL" {
                    "MANUAL"
                } else {
                    "OFF"
                };
                let idle = if state == "AUTO"
                    && record
                        .get("typing_idle")
                        .and_then(JsonVal::as_bool)
                        .unwrap_or(false)
                {
                    " IDLE (30 detik tidak mengetik)"
                } else {
                    ""
                };
                Ok(format!(
                    "KBD={state} level={lvl} cahaya={lux:.1} lux{idle}\n"
                ))
            }
            KbdAction::Off => {
                if let Some(pid) = alive_pid {
                    let _ = send_sigusr1(pid);
                    for _ in 0..80 {
                        if kbd_worker_alive(&read_kbd_record(&root)).is_none()
                            && read_proc_identity(pid).is_none()
                        {
                            break;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                } else {
                    let lvl = Self::read_kbd_level().ok();
                    let _ = save_kbd_record(
                        &root,
                        &KbdOwnerRecord {
                            state: "OFF",
                            pid: None,
                            start: None,
                            token: None,
                            session: None,
                            lux: None,
                            level: lvl,
                            typing_idle: false,
                            reason: Some("Auto OFF; level lampu dipertahankan."),
                        },
                    );
                }
                let lvl = Self::read_kbd_level()?;
                Ok(format!(
                    "KBD=AUTO OFF level={lvl} (level dipertahankan; F4 manual; startx berikutnya auto)\n"
                ))
            }
            KbdAction::On => {
                let session_id = if super::wayland::is_wayland_active() {
                    let (sess, _, _) = super::wayland::wayland_session_identity()?;
                    sess
                } else {
                    let display = Self::display_var()?;
                    let (sess, _, _) = x11_server_identity(&display)?;
                    sess
                };
                let _ = Self::read_als_lux()?;
                let _ = Self::read_kbd_level()?;
                if !kbd_trigger_idle() {
                    return Err(DomainError::Unsupported(
                        "LED keyboard dimiliki trigger lain; tidak diubah.".into(),
                    ));
                }
                if let Some(pid) = alive_pid {
                    let same_session = record
                        .get("session")
                        .and_then(JsonVal::as_str)
                        == Some(session_id.as_str());
                    let is_auto =
                        record.get("state").and_then(JsonVal::as_str) == Some("AUTO");
                    if same_session && is_auto {
                        let lvl = Self::read_kbd_level()?;
                        return Ok(format!("KBD=AUTO ON level={lvl} (sudah aktif)\n"));
                    }
                    let _ = send_sigusr1(pid);
                    for _ in 0..60 {
                        if read_proc_identity(pid).is_none() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }

                let token = random_hex_16()?;
                save_kbd_record(
                    &root,
                    &KbdOwnerRecord {
                        state: "STARTING",
                        pid: None,
                        start: None,
                        token: Some(&token),
                        session: Some(&session_id),
                        lux: None,
                        level: None,
                        typing_idle: false,
                        reason: None,
                    },
                )?;
                let exe = stable_blueprint_exe().to_string_lossy().into_owned();
                let child_pid = spawn_detached(&exe, &["kbd", "_watch", &token], &[])? as i32;

                for _ in 0..50 {
                    thread::sleep(Duration::from_millis(100));
                    let cur = read_kbd_record(&root);
                    if cur.get("token").and_then(JsonVal::as_str) == Some(token.as_str())
                        && cur.get("state").and_then(JsonVal::as_str) == Some("AUTO")
                        && kbd_worker_alive(&cur).is_some()
                    {
                        let lvl = Self::read_kbd_level()?;
                        let lux = cur
                            .get("lux")
                            .and_then(JsonVal::as_f64)
                            .unwrap_or_else(|| Self::read_als_lux().unwrap_or(0.0));
                        return Ok(format!(
                            "KBD=AUTO ON level={lvl} cahaya={lux:.1} lux\n"
                        ));
                    }
                    if read_proc_identity(child_pid).is_none() {
                        let reason = cur
                            .get("reason")
                            .and_then(JsonVal::as_str)
                            .unwrap_or("worker lampu keyboard gagal mulai.");
                        return Err(DomainError::Unsupported(reason.to_string()));
                    }
                }
                let _ = send_sigterm(child_pid);
                Err(DomainError::Unsupported(
                    "worker lampu keyboard belum siap; auto dibatalkan.".into(),
                ))
            }
        }
    }

    fn run_kbd_osd_watch(&self, args: &[String]) -> DomainResult<String> {
        super::daemons::run_kbd_osd_watch(args)
    }

    fn run_wayland_session(&self) -> DomainResult<i32> {
        super::daemons::run_wayland_session_start()
    }

    fn run_hdr(&self, action: blueprint_domain::display::HdrAction) -> DomainResult<String> {
        use blueprint_domain::display::HdrAction;
        if !super::wayland::is_wayland_active() {
            return Err(DomainError::Unsupported(
                "HDR10 OLED hanya didukung di sesi Wayland (Labwc Vulkan).".into(),
            ));
        }
        match action {
            HdrAction::Help => Ok(String::new()),
            HdrAction::Status => {
                let st = super::wayland::labwc_hdr("status")?;
                let enabled = st.get("hdr").and_then(JsonVal::as_bool).unwrap_or(false);
                let capable = st.get("supported").and_then(JsonVal::as_bool).unwrap_or(false);
                let signal_on = st
                    .get("hdr_signal")
                    .and_then(JsonVal::as_bool)
                    .unwrap_or(enabled);
                let dimmed = st
                    .get("oled_dimmed")
                    .and_then(JsonVal::as_bool)
                    .unwrap_or(false);
                let reason = st
                    .get("hdr_reason")
                    .and_then(JsonVal::as_str)
                    .unwrap_or(if enabled { "forced" } else { "idle" });
                let mode = st
                    .get("hdr_mode")
                    .and_then(JsonVal::as_str)
                    .unwrap_or(if enabled { "on" } else { "off" })
                    .to_ascii_uppercase();
                let oled_guard = if dimmed {
                    "DIMMED"
                } else if mode == "ON" {
                    "ARMED"
                } else {
                    "STANDBY"
                };
                let nits = st
                    .get("sdr_nits")
                    .and_then(JsonVal::as_f64)
                    .filter(|n| n.is_finite());
                let bl_pct = st
                    .get("backlight_pct")
                    .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)));
                let mut out = format!(
                    "HDR={}\nHDR_MODE={}\nHDR_CAPABLE={}\nHDR_SIGNAL={}\nHDR_REASON={}\nOLED_GUARD={}\n",
                    if enabled { "ON" } else { "OFF" },
                    mode,
                    if capable { "YES" } else { "NO" },
                    if signal_on { "HDR10" } else { "SDR" },
                    reason,
                    oled_guard
                );
                if let Some(n) = nits {
                    out.push_str(&format!("HDR_NITS={n:.1}\n"));
                }
                if let Some(p) = bl_pct {
                    out.push_str(&format!("BACKLIGHT_PCT={p}%\n"));
                }
                Ok(out)
            }
            HdrAction::On => {
                let st = super::wayland::labwc_hdr_apply_and_confirm(true)?;
                let enabled = st.get("hdr").and_then(JsonVal::as_bool).unwrap_or(false);
                Ok(format!(
                    "HDR={}\nHDR_MODE=ON\n",
                    if enabled { "ON" } else { "OFF" }
                ))
            }
            HdrAction::Off => {
                let _ = super::wayland::labwc_hdr_apply_and_confirm(false)?;
                Ok("HDR=OFF\nHDR_MODE=OFF\n".into())
            }
            HdrAction::Auto => {
                let st = super::wayland::labwc_hdr_set_mode_and_confirm("auto")?;
                let enabled = st.get("hdr").and_then(JsonVal::as_bool).unwrap_or(false);
                Ok(format!(
                    "HDR={}\nHDR_MODE=AUTO\n",
                    if enabled { "ON" } else { "OFF" }
                ))
            }
        }
    }

    fn rotate_layar(&self) -> DomainResult<String> {
        if !super::wayland::is_wayland_active() {
            return Err(DomainError::Unsupported(
                "Rotasi layar hanya didukung pada sesi Wayland (wlr-randr).".into(),
            ));
        }
        let out = self.runner.run("wlr-randr", &["--json"])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "wlr-randr --json".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        let parsed = JsonParser::parse(&out.stdout).ok_or_else(|| {
            DomainError::Unsupported("output wlr-randr --json tidak valid.".into())
        })?;
        let arr = parsed.as_arr().ok_or_else(|| {
            DomainError::Unsupported("output wlr-randr --json bukan array.".into())
        })?;
        let target = arr
            .iter()
            .find(|o| {
                o.get("enabled").and_then(JsonVal::as_bool).unwrap_or(false)
                    && o.get("name")
                        .and_then(JsonVal::as_str)
                        .is_some_and(|n| n.starts_with("eDP"))
            })
            .or_else(|| {
                arr.iter()
                    .find(|o| o.get("enabled").and_then(JsonVal::as_bool).unwrap_or(false))
            })
            .ok_or_else(|| DomainError::Unsupported("tidak ada layar aktif untuk diputar.".into()))?;
        let name = target
            .get("name")
            .and_then(JsonVal::as_str)
            .unwrap_or("eDP-1");
        let cur = target
            .get("transform")
            .and_then(JsonVal::as_str)
            .unwrap_or("normal");
        let (next, desc) = blueprint_domain::display::next_rotation_transform(cur);
        let apply = self
            .runner
            .run("wlr-randr", &["--output", name, "--transform", next])?;
        if !apply.success() {
            return Err(DomainError::CommandFailed {
                program: format!("wlr-randr --output {name} --transform {next}"),
                code: apply.status_code,
                stderr: apply.stderr,
            });
        }
        Ok(format!("ROTATE={next} ({desc})\n"))
    }

    fn run_oled_shift(&self, args: &[String]) -> DomainResult<String> {
        super::oled_shift::run_oled_shift(&self.runner, args)
    }
}
