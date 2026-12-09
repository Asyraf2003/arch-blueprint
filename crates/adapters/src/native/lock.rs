use std::env;
use std::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_ushort, c_void, CStr, CString};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use blueprint_domain::security::is_howdy_disabled;
use blueprint_domain::{DomainError, DomainResult};

use super::posix::DlLib;

const HOWDY_COMPARE: &str = "/usr/lib/howdy/compare.py";
const HOWDY_CONFIG: &str = "/etc/howdy/config.ini";
const PROMPT_TEXT: &str = "Face not recognized. Enter password: ";
const SCAN_TEXT: &str = "Verifying face...";
const FACE_SCAN_TIMEOUT: Duration = Duration::from_secs(9);
const RESUME_CAMERA_SETTLE: Duration = Duration::from_millis(400);
const RESUME_CAMERA_WAIT: Duration = Duration::from_secs(2);

const LOCK_EX: c_int = 2;
const LOCK_NB: c_int = 4;
const LOCK_UN: c_int = 8;
const SIGUSR1: c_int = 10;
const SIGUSR2: c_int = 12;
const SIGTERM: c_int = 15;
const SIGKILL: c_int = 9;
const O_RDWR: c_int = 2;
const O_NONBLOCK: c_int = 0o4000;
const POLLIN: i16 = 0x0001;

// X11 constants (Linux x86_64)
const CW_BACK_PIXEL: c_ulong = 1 << 1;
const CW_OVERRIDE_REDIRECT: c_ulong = 1 << 9;
const CW_EVENT_MASK: c_ulong = 1 << 11;
const CW_CURSOR: c_ulong = 1 << 14;

const KEY_PRESS: c_int = 2;
const EXPOSE: c_int = 12;
const VISIBILITY_NOTIFY: c_int = 15;
const CREATE_NOTIFY: c_int = 16;
const MAP_NOTIFY: c_int = 19;
const CONFIGURE_NOTIFY: c_int = 22;

const KEY_PRESS_MASK: c_long = 1 << 0;
const EXPOSURE_MASK: c_long = 1 << 15;
const VISIBILITY_CHANGE_MASK: c_long = 1 << 16;
const STRUCTURE_NOTIFY_MASK: c_long = 1 << 17;
const SUBSTRUCTURE_NOTIFY_MASK: c_long = 1 << 19;

const GRAB_MODE_ASYNC: c_int = 1;
const GRAB_SUCCESS: c_int = 0;
const CURRENT_TIME: c_ulong = 0;
const CONTROL_MASK: c_uint = 1 << 2;
const DPMS_MODE_ON: c_ushort = 0;
const DPMS_MODE_OFF: c_ushort = 3;

const XK_BACKSPACE: c_ulong = 0xFF08;
const XK_TAB: c_ulong = 0xFF09;
const XK_RETURN: c_ulong = 0xFF0D;
const XK_ESCAPE: c_ulong = 0xFF1B;
const XK_KP_ENTER: c_ulong = 0xFF8D;

// D-Bus constants
const DBUS_BUS_SYSTEM: c_int = 1;
const DBUS_TYPE_BOOLEAN: c_int = b'b' as c_int;
const DBUS_TYPE_STRING: c_int = b's' as c_int;
const DBUS_TYPE_UNIX_FD: c_int = b'h' as c_int;

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XColor {
    pixel: c_ulong,
    red: c_ushort,
    green: c_ushort,
    blue: c_ushort,
    flags: c_char,
    pad: c_char,
}
const _: () = assert!(std::mem::size_of::<XColor>() == 16);

#[repr(C)]
#[derive(Clone, Copy)]
struct XSetWindowAttributes {
    background_pixmap: c_ulong,
    background_pixel: c_ulong,
    border_pixmap: c_ulong,
    border_pixel: c_ulong,
    bit_gravity: c_int,
    win_gravity: c_int,
    backing_store: c_int,
    _pad1: c_int,
    backing_planes: c_ulong,
    backing_pixel: c_ulong,
    save_under: c_int,
    _pad2: c_int,
    event_mask: c_long,
    do_not_propagate_mask: c_long,
    override_redirect: c_int,
    _pad3: c_int,
    colormap: c_ulong,
    cursor: c_ulong,
}
const _: () = assert!(std::mem::size_of::<XSetWindowAttributes>() == 112);

#[repr(C)]
#[derive(Clone, Copy)]
struct XEventRaw {
    event_type: c_int,
    _pad: [u8; 188],
}
const _: () = assert!(std::mem::size_of::<XEventRaw>() == 192);

#[repr(C)]
struct DBusError {
    name: *const c_char,
    message: *const c_char,
    dummy: c_uint,
    _pad: c_uint,
    padding1: *mut c_void,
}
const _: () = assert!(std::mem::size_of::<DBusError>() == 32);

#[repr(C)]
struct DBusMessageIter {
    _opaque: [u8; 72],
}
const _: () = assert!(std::mem::size_of::<DBusMessageIter>() == 72);

extern "C" {
    fn flock(fd: c_int, operation: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn pipe(fds: *mut c_int) -> c_int;
    fn open(path: *const c_char, oflag: c_int, ...) -> c_int;
    fn mkfifo(path: *const c_char, mode: c_uint) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn setsid() -> c_int;
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
}

const F_GETFD: c_int = 1;
const F_SETFD: c_int = 2;
const F_GETFL: c_int = 3;
const F_SETFL: c_int = 4;

static WAKE_PIPE_W: AtomicI32 = AtomicI32::new(-1);
static DAEMON_STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_lock_sigusr1(_sig: c_int) {
    let fd = WAKE_PIPE_W.load(Ordering::Relaxed);
    if fd >= 0 {
        let b = b'R';
        unsafe {
            let _ = write(fd, &b as *const u8 as *const c_void, 1);
        }
    }
}

extern "C" fn on_lock_sigusr2(_sig: c_int) {
    let fd = WAKE_PIPE_W.load(Ordering::Relaxed);
    if fd >= 0 {
        let b = b'S';
        unsafe {
            let _ = write(fd, &b as *const u8 as *const c_void, 1);
        }
    }
}

extern "C" fn on_daemon_stop(_sig: c_int) {
    DAEMON_STOP.store(true, Ordering::SeqCst);
}

extern "C" fn silent_x11_err(_dpy: *mut c_void, _err: *mut c_void) -> c_int {
    0
}

fn stable_blueprint_exe() -> PathBuf {
    if let Some(home) = env::var_os("HOME") {
        let installed = PathBuf::from(&home).join(".local/bin/blueprint");
        if installed.is_file() {
            return installed;
        }
        let bin_link = PathBuf::from(&home).join("bin/zenbook-lock");
        if bin_link.is_file() {
            return bin_link;
        }
    }
    env::current_exe().unwrap_or_else(|_| PathBuf::from("/usr/local/bin/blueprint"))
}

fn runtime_dir() -> PathBuf {
    let dir = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", super::posix::current_uid())))
        .join("arch-blueprint");
    let _ = fs::create_dir_all(&dir);
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    dir
}

fn active_lock_path() -> PathBuf {
    runtime_dir().join("screen-lock.active")
}

fn daemon_lock_path() -> PathBuf {
    runtime_dir().join("screen-lock-daemon.lock")
}

fn is_flock_held(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    let Ok(f) = OpenOptions::new().read(true).write(true).open(path) else {
        return false;
    };
    let ok = unsafe { flock(f.as_raw_fd(), LOCK_EX | LOCK_NB) == 0 };
    if ok {
        unsafe {
            flock(f.as_raw_fd(), LOCK_UN);
        }
        false
    } else {
        true
    }
}

fn current_user() -> String {
    env::var("USER").unwrap_or_else(|_| "asyraf".into())
}

fn lid_closed() -> bool {
    let Ok(entries) = fs::read_dir("/proc/acpi/button/lid") else {
        return false;
    };
    for entry in entries.flatten() {
        let state = entry.path().join("state");
        if let Ok(raw) = fs::read_to_string(state) {
            if raw.to_ascii_lowercase().contains("closed") {
                return true;
            }
        }
    }
    false
}

fn howdy_device_path() -> Option<String> {
    let raw = fs::read_to_string(HOWDY_CONFIG).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("device_path") {
            if let Some((_, val)) = rest.split_once('=') {
                let v = val.trim().trim_matches('"').trim_matches('\'');
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

fn howdy_can_scan() -> bool {
    if !Path::new(HOWDY_COMPARE).is_file() {
        return false;
    }
    if let Ok(cfg) = fs::read_to_string(HOWDY_CONFIG) {
        if is_howdy_disabled(&cfg) {
            return false;
        }
    }
    if lid_closed() {
        return false;
    }
    if let Some(dev) = howdy_device_path() {
        if !Path::new(&dev).exists() {
            return false;
        }
    }
    true
}

fn start_howdy_scan(user: &str) -> Option<Child> {
    let mut cmd = Command::new("/usr/bin/sudo");
    cmd.args([
        "-n",
        "/usr/bin/env",
        "-u",
        "DISPLAY",
        "-u",
        "WAYLAND_DISPLAY",
        "-u",
        "XAUTHORITY",
        "PATH=/nonexistent",
        "/usr/bin/python3",
        HOWDY_COMPARE,
        user,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            setsid();
            Ok(())
        });
    }
    cmd.spawn().ok()
}

fn terminate_child_pg(proc_opt: &mut Option<Child>) {
    let Some(mut child) = proc_opt.take() else {
        return;
    };
    let pid = child.id() as c_int;
    if child.try_wait().ok().flatten().is_none() {
        unsafe {
            kill(-pid, SIGTERM);
            kill(pid, SIGTERM);
        }
        let deadline = Instant::now() + Duration::from_millis(400);
        while Instant::now() < deadline {
            if child.try_wait().ok().flatten().is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        unsafe {
            kill(-pid, SIGKILL);
            kill(pid, SIGKILL);
        }
        let _ = child.wait();
    }
}

fn verify_pam_password(user: &str, password: &str) -> bool {
    let Ok(mut child) = Command::new("/usr/bin/pamtester")
        .args(["system-auth", user, "authenticate"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("{password}\n").as_bytes());
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

fn pause_dunst() -> bool {
    let was_paused = Command::new("dunstctl")
        .arg("is-paused")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let _ = Command::new("dunstctl").args(["set-paused", "true"]).status();
    was_paused
}

fn restore_dunst(was_paused: bool) {
    if !was_paused {
        let _ = Command::new("dunstctl").args(["set-paused", "false"]).status();
    }
}

// --- Xorg DPMS via libXext ---

struct DpmsClient {
    dpy: *mut c_void,
    owned_dpy: bool,
    available: bool,
    dpms_info: unsafe extern "C" fn(*mut c_void, *mut c_ushort, *mut c_uchar) -> c_int,
    dpms_force_level: unsafe extern "C" fn(*mut c_void, c_ushort) -> c_int,
    x_flush: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
    _xext: DlLib,
    _x11: DlLib,
}

impl DpmsClient {
    fn open(existing_dpy: Option<*mut c_void>) -> Option<Self> {
        let x11 = DlLib::open("libX11.so.6").ok()?;
        let xext = DlLib::open("libXext.so.6").ok()?;
        type OpenFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type QueryExtFn = unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> c_int;
        type CapableFn = unsafe extern "C" fn(*mut c_void) -> c_int;

        unsafe {
            let x_open: OpenFn = x11.symbol("XOpenDisplay").ok()?;
            let x_flush = x11.symbol("XFlush").ok()?;
            let x_close_display = x11.symbol("XCloseDisplay").ok()?;
            let dpms_query: QueryExtFn = xext.symbol("DPMSQueryExtension").ok()?;
            let dpms_capable: CapableFn = xext.symbol("DPMSCapable").ok()?;
            let dpms_info = xext.symbol("DPMSInfo").ok()?;
            let dpms_force_level = xext.symbol("DPMSForceLevel").ok()?;

            let (dpy, owned_dpy) = match existing_dpy {
                Some(d) if !d.is_null() => (d, false),
                _ => {
                    let d = x_open(std::ptr::null());
                    if d.is_null() {
                        return None;
                    }
                    (d, true)
                }
            };
            let (mut ev, mut err) = (0, 0);
            let available = dpms_query(dpy, &mut ev, &mut err) != 0 && dpms_capable(dpy) != 0;
            Some(Self {
                dpy,
                owned_dpy,
                available,
                dpms_info,
                dpms_force_level,
                x_flush,
                x_close_display,
                _xext: xext,
                _x11: x11,
            })
        }
    }

    fn is_screen_off(&self) -> bool {
        if !self.available || self.dpy.is_null() {
            return false;
        }
        let mut level: c_ushort = 0;
        let mut enabled: c_uchar = 0;
        let ok = unsafe { (self.dpms_info)(self.dpy, &mut level, &mut enabled) != 0 };
        ok && enabled != 0 && level != DPMS_MODE_ON
    }

    fn force_off(&self) {
        if !self.available || self.dpy.is_null() {
            return;
        }
        unsafe {
            (self.dpms_force_level)(self.dpy, DPMS_MODE_OFF);
            (self.x_flush)(self.dpy);
        }
    }
}

impl Drop for DpmsClient {
    fn drop(&mut self) {
        if self.owned_dpy && !self.dpy.is_null() {
            unsafe {
                (self.x_close_display)(self.dpy);
            }
            self.dpy = std::ptr::null_mut();
        }
    }
}

// --- Fullscreen override-redirect X11 lock window with keyboard & pointer grabs ---

struct X11LockWindow {
    dpy: *mut c_void,
    root: c_ulong,
    win: c_ulong,
    gc: *mut c_void,
    blank_cursor: c_ulong,
    width: c_uint,
    height: c_uint,
    kbd_grabbed: bool,
    ptr_grabbed: bool,

    x_grab_keyboard:
        unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_int, c_int, c_ulong) -> c_int,
    x_grab_pointer: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_int,
        c_uint,
        c_int,
        c_int,
        c_ulong,
        c_ulong,
        c_ulong,
    ) -> c_int,
    x_ungrab_keyboard: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
    x_ungrab_pointer: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
    x_raise_window: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
    x_move_resize_window:
        unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_int, c_uint, c_uint) -> c_int,
    x_destroy_window: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
    x_free_cursor: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
    x_sync: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    x_flush: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_pending: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_next_event: unsafe extern "C" fn(*mut c_void, *mut XEventRaw) -> c_int,
    x_connection_number: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_lookup_string: unsafe extern "C" fn(
        *mut c_void,
        *mut c_char,
        c_int,
        *mut c_ulong,
        *mut c_void,
    ) -> c_int,
    x_query_tree: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        *mut c_ulong,
        *mut c_ulong,
        *mut *mut c_ulong,
        *mut c_uint,
    ) -> c_int,
    x_free: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_clear_window: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
    x_draw_string: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        *mut c_void,
        c_int,
        c_int,
        *const c_char,
        c_int,
    ) -> c_int,
    x_close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
    _x11: DlLib,
}

impl X11LockWindow {
    fn open() -> DomainResult<Self> {
        let x11 = DlLib::open("libX11.so.6")?;
        type OpenFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type ErrFn =
            unsafe extern "C" fn(extern "C" fn(*mut c_void, *mut c_void) -> c_int) -> *mut c_void;
        type ScreenFn = unsafe extern "C" fn(*mut c_void) -> c_int;
        type RootFn = unsafe extern "C" fn(*mut c_void, c_int) -> c_ulong;
        type DimFn = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
        type VisualFn = unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_void;
        type CreateWinFn = unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            c_int,
            c_int,
            c_uint,
            c_uint,
            c_uint,
            c_int,
            c_uint,
            *mut c_void,
            c_ulong,
            *mut XSetWindowAttributes,
        ) -> c_ulong;
        type SelectInputFn = unsafe extern "C" fn(*mut c_void, c_ulong, c_long) -> c_int;
        type MapRaisedFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int;
        type DefaultGcFn = unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_void;
        type SetColorFn = unsafe extern "C" fn(*mut c_void, *mut c_void, c_ulong) -> c_int;
        type CreateBitmapFn =
            unsafe extern "C" fn(*mut c_void, c_ulong, *const c_char, c_uint, c_uint) -> c_ulong;
        type CreateCursorFn = unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            c_ulong,
            *mut XColor,
            *mut XColor,
            c_uint,
            c_uint,
        ) -> c_ulong;
        type FreePixmapFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int;

        unsafe {
            let x_open: OpenFn = x11.symbol("XOpenDisplay")?;
            let x_set_err: ErrFn = x11.symbol("XSetErrorHandler")?;
            let x_default_screen: ScreenFn = x11.symbol("XDefaultScreen")?;
            let x_root_window: RootFn = x11.symbol("XRootWindow")?;
            let x_black_pixel: RootFn = x11.symbol("XBlackPixel")?;
            let x_white_pixel: RootFn = x11.symbol("XWhitePixel")?;
            let x_display_width: DimFn = x11.symbol("XDisplayWidth")?;
            let x_display_height: DimFn = x11.symbol("XDisplayHeight")?;
            let x_default_depth: DimFn = x11.symbol("XDefaultDepth")?;
            let x_default_visual: VisualFn = x11.symbol("XDefaultVisual")?;
            let x_create_window: CreateWinFn = x11.symbol("XCreateWindow")?;
            let x_select_input: SelectInputFn = x11.symbol("XSelectInput")?;
            let x_map_raised: MapRaisedFn = x11.symbol("XMapRaised")?;
            let x_default_gc: DefaultGcFn = x11.symbol("XDefaultGC")?;
            let x_set_fg: SetColorFn = x11.symbol("XSetForeground")?;
            let x_set_bg: SetColorFn = x11.symbol("XSetBackground")?;
            let x_create_bitmap: CreateBitmapFn = x11.symbol("XCreateBitmapFromData")?;
            let x_create_cursor: CreateCursorFn = x11.symbol("XCreatePixmapCursor")?;
            let x_free_pixmap: FreePixmapFn = x11.symbol("XFreePixmap")?;

            let x_grab_keyboard = x11.symbol("XGrabKeyboard")?;
            let x_grab_pointer = x11.symbol("XGrabPointer")?;
            let x_ungrab_keyboard = x11.symbol("XUngrabKeyboard")?;
            let x_ungrab_pointer = x11.symbol("XUngrabPointer")?;
            let x_raise_window = x11.symbol("XRaiseWindow")?;
            let x_move_resize_window = x11.symbol("XMoveResizeWindow")?;
            let x_destroy_window = x11.symbol("XDestroyWindow")?;
            let x_free_cursor = x11.symbol("XFreeCursor")?;
            let x_sync: unsafe extern "C" fn(*mut c_void, c_int) -> c_int = x11.symbol("XSync")?;
            let x_flush = x11.symbol("XFlush")?;
            let x_pending = x11.symbol("XPending")?;
            let x_next_event = x11.symbol("XNextEvent")?;
            let x_connection_number = x11.symbol("XConnectionNumber")?;
            let x_lookup_string = x11.symbol("XLookupString")?;
            let x_query_tree = x11.symbol("XQueryTree")?;
            let x_free = x11.symbol("XFree")?;
            let x_clear_window = x11.symbol("XClearWindow")?;
            let x_draw_string = x11.symbol("XDrawString")?;
            let x_close_display = x11.symbol("XCloseDisplay")?;

            x_set_err(silent_x11_err);
            let dpy = x_open(std::ptr::null());
            if dpy.is_null() {
                return Err(DomainError::Unsupported(
                    "X11 display tidak dapat dihubungi".into(),
                ));
            }
            let screen = x_default_screen(dpy);
            let root = x_root_window(dpy, screen);
            let black = x_black_pixel(dpy, screen);
            let white = x_white_pixel(dpy, screen);
            let width = x_display_width(dpy, screen).max(1) as c_uint;
            let height = x_display_height(dpy, screen).max(1) as c_uint;
            let gc = x_default_gc(dpy, screen);
            x_set_fg(dpy, gc, white);
            x_set_bg(dpy, gc, black);

            let zero: c_char = 0;
            let pixmap = x_create_bitmap(dpy, root, &zero, 1, 1);
            let mut dummy = XColor::default();
            let blank_cursor = x_create_cursor(dpy, pixmap, pixmap, &mut dummy, &mut dummy, 0, 0);
            x_free_pixmap(dpy, pixmap);

            let mut attrs: XSetWindowAttributes = std::mem::zeroed();
            attrs.background_pixel = black;
            attrs.override_redirect = 1;
            attrs.cursor = blank_cursor;
            attrs.event_mask = KEY_PRESS_MASK
                | EXPOSURE_MASK
                | VISIBILITY_CHANGE_MASK
                | STRUCTURE_NOTIFY_MASK
                | SUBSTRUCTURE_NOTIFY_MASK;

            let win = x_create_window(
                dpy,
                root,
                0,
                0,
                width,
                height,
                0,
                x_default_depth(dpy, screen),
                1, // InputOutput
                x_default_visual(dpy, screen),
                CW_BACK_PIXEL | CW_OVERRIDE_REDIRECT | CW_EVENT_MASK | CW_CURSOR,
                &mut attrs,
            );
            x_select_input(dpy, root, STRUCTURE_NOTIFY_MASK | SUBSTRUCTURE_NOTIFY_MASK);
            x_map_raised(dpy, win);
            x_sync(dpy, 0);

            let mut xw = Self {
                dpy,
                root,
                win,
                gc,
                blank_cursor,
                width,
                height,
                kbd_grabbed: false,
                ptr_grabbed: false,
                x_grab_keyboard,
                x_grab_pointer,
                x_ungrab_keyboard,
                x_ungrab_pointer,
                x_raise_window,
                x_move_resize_window,
                x_destroy_window,
                x_free_cursor,
                x_sync,
                x_flush,
                x_pending,
                x_next_event,
                x_connection_number,
                x_lookup_string,
                x_query_tree,
                x_free,
                x_clear_window,
                x_draw_string,
                x_close_display,
                _x11: x11,
            };
            xw.acquire_grabs(Duration::from_millis(1500));
            Ok(xw)
        }
    }

    fn acquire_grabs(&mut self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        loop {
            unsafe {
                if !self.kbd_grabbed {
                    let rc = (self.x_grab_keyboard)(
                        self.dpy,
                        self.win,
                        0,
                        GRAB_MODE_ASYNC,
                        GRAB_MODE_ASYNC,
                        CURRENT_TIME,
                    );
                    self.kbd_grabbed = rc == GRAB_SUCCESS;
                }
                if !self.ptr_grabbed {
                    let rc = (self.x_grab_pointer)(
                        self.dpy,
                        self.win,
                        0,
                        0,
                        GRAB_MODE_ASYNC,
                        GRAB_MODE_ASYNC,
                        self.win,
                        self.blank_cursor,
                        CURRENT_TIME,
                    );
                    self.ptr_grabbed = rc == GRAB_SUCCESS;
                }
                (self.x_sync)(self.dpy, 0);
            }
            if (self.kbd_grabbed && self.ptr_grabbed) || Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    fn fd(&self) -> c_int {
        unsafe { (self.x_connection_number)(self.dpy) }
    }

    fn raise_top(&self) {
        unsafe {
            (self.x_raise_window)(self.dpy, self.win);
            (self.x_flush)(self.dpy);
        }
    }

    fn resize_children(&self) -> u32 {
        let mut root_ret: c_ulong = 0;
        let mut parent_ret: c_ulong = 0;
        let mut children: *mut c_ulong = std::ptr::null_mut();
        let mut nchildren: c_uint = 0;
        unsafe {
            if (self.x_query_tree)(
                self.dpy,
                self.win,
                &mut root_ret,
                &mut parent_ret,
                &mut children,
                &mut nchildren,
            ) != 0
                && !children.is_null()
            {
                for i in 0..(nchildren as usize) {
                    let child_win = *children.add(i);
                    (self.x_move_resize_window)(
                        self.dpy,
                        child_win,
                        0,
                        0,
                        self.width,
                        self.height,
                    );
                }
                (self.x_free)(children as *mut c_void);
            }
            (self.x_flush)(self.dpy);
        }
        nchildren
    }

    fn resize_to_root(&mut self, w: c_int, h: c_int) {
        let nw = w.max(1) as c_uint;
        let nh = h.max(1) as c_uint;
        if nw == self.width && nh == self.height {
            return;
        }
        self.width = nw;
        self.height = nh;
        unsafe {
            (self.x_move_resize_window)(self.dpy, self.win, 0, 0, self.width, self.height);
        }
        let _ = self.resize_children();
        self.raise_top();
    }

    fn draw_fallback(&self, text: &str) {
        unsafe {
            (self.x_clear_window)(self.dpy, self.win);
            let mut y = 24;
            for line in text.lines() {
                let ascii: Vec<u8> = line
                    .bytes()
                    .map(|b| if (0x20..0x7f).contains(&b) { b } else { b'?' })
                    .collect();
                (self.x_draw_string)(
                    self.dpy,
                    self.win,
                    self.gc,
                    14,
                    y,
                    ascii.as_ptr() as *const c_char,
                    ascii.len() as c_int,
                );
                y += 18;
            }
            (self.x_flush)(self.dpy);
        }
    }

    fn lookup_key(&self, ev: &mut XEventRaw) -> (c_ulong, String) {
        let mut buf = [0 as c_char; 32];
        let mut sym: c_ulong = 0;
        let count = unsafe {
            (self.x_lookup_string)(
                ev as *mut XEventRaw as *mut c_void,
                buf.as_mut_ptr(),
                buf.len() as c_int,
                &mut sym,
                std::ptr::null_mut(),
            )
        };
        let text = if count > 0 {
            let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, count as usize) };
            String::from_utf8_lossy(bytes).into_owned()
        } else {
            String::new()
        };
        (sym, text)
    }

    fn event_read_u64(ev: &XEventRaw, offset: usize) -> u64 {
        let base = ev as *const XEventRaw as *const u8;
        unsafe { *(base.add(offset) as *const u64) }
    }

    fn event_read_u32(ev: &XEventRaw, offset: usize) -> u32 {
        let base = ev as *const XEventRaw as *const u8;
        unsafe { *(base.add(offset) as *const u32) }
    }

    fn event_read_i32(ev: &XEventRaw, offset: usize) -> i32 {
        let base = ev as *const XEventRaw as *const u8;
        unsafe { *(base.add(offset) as *const i32) }
    }
}

impl Drop for X11LockWindow {
    fn drop(&mut self) {
        if !self.dpy.is_null() {
            unsafe {
                (self.x_ungrab_keyboard)(self.dpy, CURRENT_TIME);
                (self.x_ungrab_pointer)(self.dpy, CURRENT_TIME);
                if self.blank_cursor != 0 {
                    (self.x_free_cursor)(self.dpy, self.blank_cursor);
                    self.blank_cursor = 0;
                }
                (self.x_destroy_window)(self.dpy, self.win);
                (self.x_sync)(self.dpy, 0);
                (self.x_close_display)(self.dpy);
            }
            self.dpy = std::ptr::null_mut();
        }
    }
}

// --- Lazy embedded fullscreen Alacritty password renderer ---

struct EmbeddedAlacrittyUi {
    win_id: c_ulong,
    fifo_path: PathBuf,
    fifo_fd: c_int,
    proc: Option<Child>,
    active: bool,
    embedded_ready: bool,
    lines: Vec<String>,
    current_line: String,
}

impl EmbeddedAlacrittyUi {
    fn new(win_id: c_ulong) -> Self {
        Self {
            win_id,
            fifo_path: runtime_dir().join(format!("lock-ui-{}.fifo", std::process::id())),
            fifo_fd: -1,
            proc: None,
            active: false,
            embedded_ready: false,
            lines: Vec::new(),
            current_line: String::new(),
        }
    }

    fn is_alive(&mut self) -> bool {
        if let Some(child) = self.proc.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                return true;
            }
            self.proc = None;
            self.embedded_ready = false;
        }
        false
    }

    fn start(&mut self) {
        let _ = fs::remove_file(&self.fifo_path);
        let Ok(cs) = CString::new(self.fifo_path.to_string_lossy().as_bytes()) else {
            return;
        };
        if unsafe { mkfifo(cs.as_ptr(), 0o600) } != 0 {
            return;
        }
        let fd = unsafe { open(cs.as_ptr(), O_RDWR | O_NONBLOCK) };
        if fd < 0 {
            return;
        }
        self.fifo_fd = fd;
        let exe = stable_blueprint_exe();
        let mut cmd = Command::new("alacritty");
        cmd.args([
            "--embed",
            &self.win_id.to_string(),
            "-e",
            &exe.to_string_lossy(),
            "zenbook-lock",
            "_render",
            &self.fifo_path.to_string_lossy(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        unsafe {
            cmd.pre_exec(|| {
                setsid();
                Ok(())
            });
        }
        self.proc = cmd.spawn().ok();
    }

    fn ensure_started(&mut self) {
        self.active = true;
        if !self.is_alive() {
            self.embedded_ready = false;
            self.start();
        }
    }

    fn write_fifo(&mut self, text: &str) -> bool {
        if self.is_alive() && self.fifo_fd >= 0 {
            let b = text.as_bytes();
            let rc = unsafe { write(self.fifo_fd, b.as_ptr() as *const c_void, b.len()) };
            return rc >= 0;
        }
        false
    }

    fn full_text(&self) -> String {
        if self.lines.is_empty() {
            self.current_line.clone()
        } else {
            format!("{}\n{}", self.lines.join("\n"), self.current_line)
        }
    }

    fn redraw_all(&mut self, xwin: &X11LockWindow) {
        if !self.active {
            xwin.draw_fallback("");
            return;
        }
        let full = self.full_text();
        if !self.write_fifo(&format!("\x1b[H\x1b[2J{full}")) {
            xwin.draw_fallback(&full);
        }
    }

    fn start_prompt(&mut self, prompt: &str, xwin: &X11LockWindow) {
        self.lines.clear();
        self.current_line = prompt.to_string();
        self.ensure_started();
        self.redraw_all(xwin);
    }

    fn append_lines(&mut self, committed: &[&str], next_line: &str, xwin: &X11LockWindow) {
        if !self.current_line.is_empty() {
            self.lines.push(self.current_line.clone());
        }
        for c in committed {
            self.lines.push((*c).to_string());
        }
        if self.lines.len() > 40 {
            let drain = self.lines.len() - 40;
            self.lines.drain(0..drain);
        }
        self.current_line = next_line.to_string();
        self.ensure_started();
        let delta = if committed.is_empty() {
            format!("\n{next_line}")
        } else {
            format!("\n{}\n{next_line}", committed.join("\n"))
        };
        if !self.write_fifo(&delta) {
            xwin.draw_fallback(&self.full_text());
        }
    }

    fn render_line(&mut self, line: &str, xwin: &X11LockWindow) {
        self.current_line = line.to_string();
        if !self.active {
            return;
        }
        if !self.write_fifo(&format!("\r\x1b[2K{line}")) {
            xwin.draw_fallback(&self.full_text());
        }
    }

    fn hide(&mut self, xwin: &X11LockWindow) {
        self.active = false;
        self.lines.clear();
        self.current_line.clear();
        self.embedded_ready = false;
        self.close();
        xwin.draw_fallback("");
    }

    fn close(&mut self) {
        terminate_child_pg(&mut self.proc);
        if self.fifo_fd >= 0 {
            unsafe {
                close(self.fifo_fd);
            }
            self.fifo_fd = -1;
        }
        let _ = fs::remove_file(&self.fifo_path);
    }
}

impl Drop for EmbeddedAlacrittyUi {
    fn drop(&mut self) {
        self.close();
    }
}

pub fn run_renderer(fifo_path: &str) -> DomainResult<i32> {
    let p = Path::new(fifo_path);
    let meta = fs::symlink_metadata(p).map_err(|e| DomainError::Io(e.to_string()))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_fifo() {
        return Ok(1);
    }
    let mut out = std::io::stdout();
    let _ = out.write_all(b"\x1b[H\x1b[2J");
    let _ = out.flush();
    let mut f = File::open(p).map_err(|e| DomainError::Io(e.to_string()))?;
    let mut buf = [0u8; 4096];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.write_all(&buf[..n]).is_err() {
                    break;
                }
                let _ = out.flush();
            }
            Err(_) => break,
        }
    }
    Ok(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LockPhase {
    Sleeping,
    IdleOff,
    WaitResume,
    ManualIdle,
    Scanning,
    Password,
}

fn signal_ready_fd(ready_fd: &mut Option<c_int>) {
    if let Some(fd) = ready_fd.take() {
        let msg = b"READY\n";
        unsafe {
            let _ = write(fd, msg.as_ptr() as *const c_void, msg.len());
            close(fd);
        }
    }
}

pub fn run_lock(mode: &str, mut ready_fd: Option<c_int>) -> DomainResult<i32> {
    if super::wayland::is_wayland_active() {
        return super::wayland_lock::run_wayland_lock(mode, ready_fd, None);
    }
    let user = current_user();
    if user == "guest" {
        signal_ready_fd(&mut ready_fd);
        return Ok(0);
    }

    let lock_path = active_lock_path();
    let lock_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&lock_path)
        .map_err(|e| DomainError::Io(format!("open screen-lock.active: {e}")))?;
    if unsafe { flock(lock_file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
        signal_ready_fd(&mut ready_fd);
        return Ok(0);
    }

    let mut pfds = [-1 as c_int; 2];
    if unsafe { pipe(pfds.as_mut_ptr()) } != 0 {
        return Err(DomainError::Io("pipe wake gagal".into()));
    }
    let (wake_r, wake_w) = (pfds[0], pfds[1]);
    unsafe {
        let fl_r = fcntl(wake_r, F_GETFL, 0);
        fcntl(wake_r, F_SETFL, fl_r | O_NONBLOCK);
        let fl_w = fcntl(wake_w, F_GETFL, 0);
        fcntl(wake_w, F_SETFL, fl_w | O_NONBLOCK);
        WAKE_PIPE_W.store(wake_w, Ordering::SeqCst);
        signal(SIGUSR1, on_lock_sigusr1);
        signal(SIGUSR2, on_lock_sigusr2);
    }

    let mut xwin = X11LockWindow::open()?;
    let dpms = DpmsClient::open(Some(xwin.dpy));
    if mode == "idle" {
        if let Some(ref d) = dpms {
            d.force_off();
        }
    }
    let was_paused = pause_dunst();
    let mut ui = EmbeddedAlacrittyUi::new(xwin.win);

    // Signal daemon AFTER cover window & keyboard/pointer grabs are active so
    // suspend delay inhibitor is only released once the screen is truly locked.
    signal_ready_fd(&mut ready_fd);

    let mut phase = match mode {
        "sleep" => LockPhase::Sleeping,
        "idle" => LockPhase::IdleOff,
        "resume" => LockPhase::WaitResume,
        _ => LockPhase::ManualIdle,
    };
    let mut scan_proc: Option<Child> = None;
    let mut scan_started = Instant::now();
    let mut resume_ready_at = Instant::now() + RESUME_CAMERA_SETTLE;
    let mut resume_deadline = Instant::now() + RESUME_CAMERA_WAIT;
    let mut idle_arm_at = Instant::now() + Duration::from_millis(500);
    let mut buf = String::new();

    let enter_password = |wrong: bool,
                              note: Option<&str>,
                              phase: &mut LockPhase,
                              scan_proc: &mut Option<Child>,
                              buf: &mut String,
                              ui: &mut EmbeddedAlacrittyUi,
                              xwin: &X11LockWindow| {
        terminate_child_pg(scan_proc);
        buf.clear();
        *phase = LockPhase::Password;
        if wrong && ui.active {
            let msg = note.unwrap_or("Authentication failed.");
            ui.append_lines(&[msg], PROMPT_TEXT, xwin);
        } else if ui.active {
            ui.append_lines(&[], PROMPT_TEXT, xwin);
        } else {
            ui.start_prompt(PROMPT_TEXT, xwin);
        }
    };

    let enter_scan = |silent: bool,
                      phase: &mut LockPhase,
                      scan_proc: &mut Option<Child>,
                      scan_started: &mut Instant,
                      buf: &mut String,
                      ui: &mut EmbeddedAlacrittyUi,
                      xwin: &X11LockWindow|
     -> bool {
        terminate_child_pg(scan_proc);
        buf.clear();
        if !howdy_can_scan() {
            return false;
        }
        *phase = LockPhase::Scanning;
        if silent {
            if ui.active {
                ui.hide(xwin);
            }
        } else {
            ui.append_lines(&[], SCAN_TEXT, xwin);
        }
        *scan_started = Instant::now();
        *scan_proc = start_howdy_scan(&user);
        scan_proc.is_some()
    };

    let mut ev: XEventRaw = unsafe { std::mem::zeroed() };
    let mut unlocked = false;

    while !unlocked {
        if !xwin.kbd_grabbed || !xwin.ptr_grabbed {
            xwin.acquire_grabs(Duration::from_millis(20));
        }
        if ui.active && !ui.embedded_ready && ui.is_alive() && xwin.resize_children() > 0 {
            ui.embedded_ready = true;
            ui.redraw_all(&xwin);
        }

        // Drain SIGUSR1 (resume/wake) and SIGUSR2 (entering sleep).
        let mut last_sig = 0u8;
        let mut rbuf = [0u8; 64];
        loop {
            let n = unsafe { read(wake_r, rbuf.as_mut_ptr() as *mut c_void, rbuf.len()) };
            if n <= 0 {
                break;
            }
            last_sig = rbuf[(n as usize) - 1];
        }
        if last_sig == b'S' {
            terminate_child_pg(&mut scan_proc);
            buf.clear();
            phase = LockPhase::Sleeping;
            if ui.active {
                ui.hide(&xwin);
            }
        } else if last_sig == b'R' {
            if phase == LockPhase::IdleOff {
                if !enter_scan(
                    true,
                    &mut phase,
                    &mut scan_proc,
                    &mut scan_started,
                    &mut buf,
                    &mut ui,
                    &xwin,
                ) {
                    enter_password(false, None, &mut phase, &mut scan_proc, &mut buf, &mut ui, &xwin);
                }
            } else {
                terminate_child_pg(&mut scan_proc);
                phase = LockPhase::WaitResume;
                resume_ready_at = Instant::now() + RESUME_CAMERA_SETTLE;
                resume_deadline = Instant::now() + RESUME_CAMERA_WAIT;
                if ui.active {
                    ui.hide(&xwin);
                }
            }
        }

        let now = Instant::now();
        let screen_off = dpms.as_ref().map(DpmsClient::is_screen_off).unwrap_or(false);
        if phase == LockPhase::IdleOff && now >= idle_arm_at && !screen_off {
            if !enter_scan(
                true,
                &mut phase,
                &mut scan_proc,
                &mut scan_started,
                &mut buf,
                &mut ui,
                &xwin,
            ) {
                enter_password(false, None, &mut phase, &mut scan_proc, &mut buf, &mut ui, &xwin);
            }
        } else if matches!(phase, LockPhase::Password | LockPhase::ManualIdle) && screen_off {
            terminate_child_pg(&mut scan_proc);
            buf.clear();
            phase = LockPhase::IdleOff;
            idle_arm_at = now + Duration::from_millis(500);
            if ui.active {
                ui.hide(&xwin);
            }
        }

        if phase == LockPhase::WaitResume {
            if lid_closed() {
                resume_ready_at = now + RESUME_CAMERA_SETTLE;
                resume_deadline = now + RESUME_CAMERA_WAIT;
            } else if (now >= resume_ready_at || now >= resume_deadline)
                && !enter_scan(
                    true,
                    &mut phase,
                    &mut scan_proc,
                    &mut scan_started,
                    &mut buf,
                    &mut ui,
                    &xwin,
                )
            {
                enter_password(false, None, &mut phase, &mut scan_proc, &mut buf, &mut ui, &xwin);
            }
        }

        if phase == LockPhase::Scanning {
            let mut finished_rc = None;
            if let Some(child) = scan_proc.as_mut() {
                if let Ok(Some(st)) = child.try_wait() {
                    finished_rc = Some(st.code().unwrap_or(1));
                }
            }
            if let Some(rc) = finished_rc {
                scan_proc = None;
                if rc == 0 {
                    eprintln!("LOCK_UNLOCK=FACE");
                    break;
                }
                enter_password(false, None, &mut phase, &mut scan_proc, &mut buf, &mut ui, &xwin);
            } else if scan_started.elapsed() >= FACE_SCAN_TIMEOUT {
                enter_password(false, None, &mut phase, &mut scan_proc, &mut buf, &mut ui, &xwin);
            }
        }

        while unsafe { (xwin.x_pending)(xwin.dpy) } > 0 {
            unsafe {
                (xwin.x_next_event)(xwin.dpy, &mut ev);
            }
            match ev.event_type {
                EXPOSE => {
                    if ui.active && !ui.is_alive() {
                        xwin.draw_fallback(&ui.full_text());
                    } else if !ui.active {
                        xwin.draw_fallback("");
                    }
                }
                VISIBILITY_NOTIFY => xwin.raise_top(),
                CREATE_NOTIFY | MAP_NOTIFY => {
                    let parent = X11LockWindow::event_read_u64(&ev, 32) as c_ulong;
                    if parent == xwin.win {
                        if xwin.resize_children() > 0 {
                            ui.embedded_ready = true;
                            ui.redraw_all(&xwin);
                        }
                    } else {
                        xwin.raise_top();
                    }
                }
                CONFIGURE_NOTIFY => {
                    let cwin = X11LockWindow::event_read_u64(&ev, 40) as c_ulong;
                    let cw = X11LockWindow::event_read_i32(&ev, 56);
                    let ch = X11LockWindow::event_read_i32(&ev, 60);
                    if cwin == xwin.root {
                        xwin.resize_to_root(cw, ch);
                    } else if cwin != xwin.win {
                        xwin.raise_top();
                    }
                }
                KEY_PRESS => {
                    let state_mask = X11LockWindow::event_read_u32(&ev, 80);
                    let ctrl = (state_mask & CONTROL_MASK) != 0;
                    let (sym, text) = xwin.lookup_key(&mut ev);

                    match phase {
                        LockPhase::Sleeping
                        | LockPhase::IdleOff
                        | LockPhase::ManualIdle
                        | LockPhase::WaitResume => {
                            let skip_to_password = sym == XK_ESCAPE || sym == XK_TAB;
                            if skip_to_password
                                || !enter_scan(
                                    true,
                                    &mut phase,
                                    &mut scan_proc,
                                    &mut scan_started,
                                    &mut buf,
                                    &mut ui,
                                    &xwin,
                                )
                            {
                                enter_password(
                                    false,
                                    None,
                                    &mut phase,
                                    &mut scan_proc,
                                    &mut buf,
                                    &mut ui,
                                    &xwin,
                                );
                            }
                        }
                        LockPhase::Scanning => {
                            if matches!(sym, XK_ESCAPE | XK_TAB | XK_RETURN | XK_KP_ENTER) {
                                enter_password(
                                    false,
                                    None,
                                    &mut phase,
                                    &mut scan_proc,
                                    &mut buf,
                                    &mut ui,
                                    &xwin,
                                );
                            }
                        }
                        LockPhase::Password => {
                            if sym == XK_RETURN || sym == XK_KP_ENTER {
                                if buf.is_empty() {
                                    if !enter_scan(
                                        false,
                                        &mut phase,
                                        &mut scan_proc,
                                        &mut scan_started,
                                        &mut buf,
                                        &mut ui,
                                        &xwin,
                                    ) {
                                        enter_password(
                                            false,
                                            None,
                                            &mut phase,
                                            &mut scan_proc,
                                            &mut buf,
                                            &mut ui,
                                            &xwin,
                                        );
                                    }
                                } else {
                                    let entered = std::mem::take(&mut buf);
                                    let ok = verify_pam_password(&user, &entered);
                                    if ok {
                                        eprintln!("LOCK_UNLOCK=PASSWORD");
                                        unlocked = true;
                                        break;
                                    }
                                    enter_password(
                                        true,
                                        Some("Authentication failed."),
                                        &mut phase,
                                        &mut scan_proc,
                                        &mut buf,
                                        &mut ui,
                                        &xwin,
                                    );
                                }
                            } else if sym == XK_BACKSPACE {
                                if !buf.is_empty() {
                                    buf.pop();
                                    let mask = format!("{PROMPT_TEXT}{}", "*".repeat(buf.len()));
                                    ui.render_line(&mask, &xwin);
                                }
                            } else if sym == XK_ESCAPE
                                || (ctrl
                                    && matches!(
                                        text.to_ascii_lowercase().as_str(),
                                        "u" | "c" | "\x15" | "\x03"
                                    ))
                            {
                                if !buf.is_empty() {
                                    buf.clear();
                                    ui.render_line(PROMPT_TEXT, &xwin);
                                }
                            } else if !ctrl && !text.is_empty() {
                                let mut added = false;
                                for ch in text.chars() {
                                    if ch as u32 >= 32 && ch != '\x7f' {
                                        buf.push(ch);
                                        added = true;
                                    }
                                }
                                if added {
                                    let mask = format!("{PROMPT_TEXT}{}", "*".repeat(buf.len()));
                                    ui.render_line(&mask, &xwin);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        if unlocked {
            break;
        }
        let timeout_ms = if matches!(phase, LockPhase::Scanning | LockPhase::WaitResume) {
            50
        } else {
            200
        };
        let mut fds = [
            PollFd {
                fd: xwin.fd(),
                events: POLLIN,
                revents: 0,
            },
            PollFd {
                fd: wake_r,
                events: POLLIN,
                revents: 0,
            },
        ];
        unsafe {
            poll(fds.as_mut_ptr(), 2, timeout_ms);
        }
    }

    WAKE_PIPE_W.store(-1, Ordering::SeqCst);
    terminate_child_pg(&mut scan_proc);
    ui.close();
    restore_dunst(was_paused);
    drop(dpms);
    drop(xwin);
    unsafe {
        close(wake_r);
        close(wake_w);
        flock(lock_file.as_raw_fd(), LOCK_UN);
    }
    Ok(0)
}

// --- Native System D-Bus logind delay inhibitor + PrepareForSleep + DPMS daemon ---

struct DbusLogindClient {
    conn: *mut c_void,
    dbus_error_init: unsafe extern "C" fn(*mut DBusError),
    dbus_error_free: unsafe extern "C" fn(*mut DBusError),
    dbus_bus_add_match: unsafe extern "C" fn(*mut c_void, *const c_char, *mut DBusError),
    dbus_connection_flush: unsafe extern "C" fn(*mut c_void),
    dbus_connection_read_write: unsafe extern "C" fn(*mut c_void, c_int) -> c_uint,
    dbus_connection_pop_message: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    dbus_connection_send_with_reply_and_block:
        unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, *mut DBusError) -> *mut c_void,
    dbus_message_new_method_call: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const c_char,
        *const c_char,
    ) -> *mut c_void,
    dbus_message_iter_init_append: unsafe extern "C" fn(*mut c_void, *mut DBusMessageIter),
    dbus_message_iter_append_basic:
        unsafe extern "C" fn(*mut DBusMessageIter, c_int, *const c_void) -> c_uint,
    dbus_message_iter_init: unsafe extern "C" fn(*mut c_void, *mut DBusMessageIter) -> c_uint,
    dbus_message_iter_get_arg_type: unsafe extern "C" fn(*mut DBusMessageIter) -> c_int,
    dbus_message_iter_get_basic: unsafe extern "C" fn(*mut DBusMessageIter, *mut c_void),
    dbus_message_is_signal:
        unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_uint,
    dbus_message_unref: unsafe extern "C" fn(*mut c_void),
    _lib: DlLib,
}

enum LogindEvent {
    SleepStart,
    SleepResume,
    SessionLock,
}

impl DbusLogindClient {
    fn connect() -> DomainResult<Self> {
        let lib = DlLib::open("libdbus-1.so.3")?;
        type BusGetFn = unsafe extern "C" fn(c_int, *mut DBusError) -> *mut c_void;
        unsafe {
            let dbus_error_init: unsafe extern "C" fn(*mut DBusError) =
                lib.symbol("dbus_error_init")?;
            let dbus_error_free: unsafe extern "C" fn(*mut DBusError) =
                lib.symbol("dbus_error_free")?;
            let dbus_bus_get: BusGetFn = lib.symbol("dbus_bus_get")?;
            let dbus_bus_add_match = lib.symbol("dbus_bus_add_match")?;
            let dbus_connection_flush = lib.symbol("dbus_connection_flush")?;
            let dbus_connection_read_write = lib.symbol("dbus_connection_read_write")?;
            let dbus_connection_pop_message = lib.symbol("dbus_connection_pop_message")?;
            let dbus_connection_send_with_reply_and_block =
                lib.symbol("dbus_connection_send_with_reply_and_block")?;
            let dbus_message_new_method_call = lib.symbol("dbus_message_new_method_call")?;
            let dbus_message_iter_init_append = lib.symbol("dbus_message_iter_init_append")?;
            let dbus_message_iter_append_basic = lib.symbol("dbus_message_iter_append_basic")?;
            let dbus_message_iter_init = lib.symbol("dbus_message_iter_init")?;
            let dbus_message_iter_get_arg_type = lib.symbol("dbus_message_iter_get_arg_type")?;
            let dbus_message_iter_get_basic = lib.symbol("dbus_message_iter_get_basic")?;
            let dbus_message_is_signal = lib.symbol("dbus_message_is_signal")?;
            let dbus_message_unref = lib.symbol("dbus_message_unref")?;

            let mut err: DBusError = std::mem::zeroed();
            dbus_error_init(&mut err);
            let conn = dbus_bus_get(DBUS_BUS_SYSTEM, &mut err);
            if conn.is_null() {
                let msg = if !err.message.is_null() {
                    CStr::from_ptr(err.message).to_string_lossy().into_owned()
                } else {
                    "gagal terhubung ke System D-Bus".into()
                };
                dbus_error_free(&mut err);
                return Err(DomainError::Unsupported(msg));
            }
            dbus_error_free(&mut err);

            let client = Self {
                conn,
                dbus_error_init,
                dbus_error_free,
                dbus_bus_add_match,
                dbus_connection_flush,
                dbus_connection_read_write,
                dbus_connection_pop_message,
                dbus_connection_send_with_reply_and_block,
                dbus_message_new_method_call,
                dbus_message_iter_init_append,
                dbus_message_iter_append_basic,
                dbus_message_iter_init,
                dbus_message_iter_get_arg_type,
                dbus_message_iter_get_basic,
                dbus_message_is_signal,
                dbus_message_unref,
                _lib: lib,
            };
            client.add_match(
                "type='signal',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'",
            );
            client.add_match(
                "type='signal',interface='org.freedesktop.login1.Session',member='Lock'",
            );
            Ok(client)
        }
    }

    fn add_match(&self, rule: &str) {
        let Ok(cs) = CString::new(rule) else {
            return;
        };
        unsafe {
            let mut err: DBusError = std::mem::zeroed();
            (self.dbus_error_init)(&mut err);
            (self.dbus_bus_add_match)(self.conn, cs.as_ptr(), &mut err);
            (self.dbus_connection_flush)(self.conn);
            (self.dbus_error_free)(&mut err);
        }
    }

    fn acquire_sleep_inhibitor(&self) -> Option<c_int> {
        let dest = CString::new("org.freedesktop.login1").ok()?;
        let path = CString::new("/org/freedesktop/login1").ok()?;
        let iface = CString::new("org.freedesktop.login1.Manager").ok()?;
        let method = CString::new("Inhibit").ok()?;
        let what = CString::new("sleep").ok()?;
        let who = CString::new("zenbook-lock").ok()?;
        let why = CString::new("Lock screen before sleep").ok()?;
        let mode = CString::new("delay").ok()?;

        unsafe {
            let msg = (self.dbus_message_new_method_call)(
                dest.as_ptr(),
                path.as_ptr(),
                iface.as_ptr(),
                method.as_ptr(),
            );
            if msg.is_null() {
                return None;
            }
            let mut iter: DBusMessageIter = std::mem::zeroed();
            (self.dbus_message_iter_init_append)(msg, &mut iter);
            for s in [&what, &who, &why, &mode] {
                let p = s.as_ptr();
                (self.dbus_message_iter_append_basic)(
                    &mut iter,
                    DBUS_TYPE_STRING,
                    &p as *const *const c_char as *const c_void,
                );
            }
            let mut err: DBusError = std::mem::zeroed();
            (self.dbus_error_init)(&mut err);
            let reply = (self.dbus_connection_send_with_reply_and_block)(
                self.conn,
                msg,
                3000,
                &mut err,
            );
            (self.dbus_message_unref)(msg);
            (self.dbus_error_free)(&mut err);
            if reply.is_null() {
                return None;
            }
            let mut riter: DBusMessageIter = std::mem::zeroed();
            let mut fd: c_int = -1;
            if (self.dbus_message_iter_init)(reply, &mut riter) != 0
                && (self.dbus_message_iter_get_arg_type)(&mut riter) == DBUS_TYPE_UNIX_FD
            {
                (self.dbus_message_iter_get_basic)(&mut riter, &mut fd as *mut c_int as *mut c_void);
            }
            (self.dbus_message_unref)(reply);
            if fd >= 0 {
                Some(fd)
            } else {
                None
            }
        }
    }

    fn poll_events(&self, timeout_ms: c_int) -> Vec<LogindEvent> {
        let mut events = Vec::new();
        let mgr_if = CString::new("org.freedesktop.login1.Manager").unwrap();
        let prep_sig = CString::new("PrepareForSleep").unwrap();
        let sess_if = CString::new("org.freedesktop.login1.Session").unwrap();
        let lock_sig = CString::new("Lock").unwrap();

        unsafe {
            (self.dbus_connection_read_write)(self.conn, timeout_ms);
            loop {
                let msg = (self.dbus_connection_pop_message)(self.conn);
                if msg.is_null() {
                    break;
                }
                if (self.dbus_message_is_signal)(msg, mgr_if.as_ptr(), prep_sig.as_ptr()) != 0 {
                    let mut iter: DBusMessageIter = std::mem::zeroed();
                    let mut active: c_uint = 0;
                    if (self.dbus_message_iter_init)(msg, &mut iter) != 0
                        && (self.dbus_message_iter_get_arg_type)(&mut iter) == DBUS_TYPE_BOOLEAN
                    {
                        (self.dbus_message_iter_get_basic)(
                            &mut iter,
                            &mut active as *mut c_uint as *mut c_void,
                        );
                    }
                    events.push(if active != 0 {
                        LogindEvent::SleepStart
                    } else {
                        LogindEvent::SleepResume
                    });
                } else if (self.dbus_message_is_signal)(msg, sess_if.as_ptr(), lock_sig.as_ptr())
                    != 0
                {
                    events.push(LogindEvent::SessionLock);
                }
                (self.dbus_message_unref)(msg);
            }
        }
        events
    }
}

fn spawn_locker(locker_slot: &mut Option<Child>, mode: &str, wait_ready: bool) {
    if let Some(child) = locker_slot.as_mut() {
        if child.try_wait().ok().flatten().is_none() {
            return;
        }
        *locker_slot = None;
    }

    let exe = stable_blueprint_exe();
    let mut r_fd: c_int = -1;
    let mut w_fd: c_int = -1;
    let mut args = vec![
        "zenbook-lock".to_string(),
        "_lock".to_string(),
        format!("--{mode}"),
    ];
    if wait_ready {
        let mut pfds = [-1 as c_int; 2];
        if unsafe { pipe(pfds.as_mut_ptr()) } == 0 {
            r_fd = pfds[0];
            w_fd = pfds[1];
            // Clear FD_CLOEXEC on write end so child inherits `--ready-fd`.
            unsafe {
                let flags = fcntl(w_fd, F_GETFD, 0);
                if flags >= 0 {
                    fcntl(w_fd, F_SETFD, flags & !1);
                }
            }
            args.push("--ready-fd".to_string());
            args.push(w_fd.to_string());
        }
    }

    let spawned = Command::new(&exe)
        .args(&args)
        .stdin(Stdio::null())
        .spawn();
    if w_fd >= 0 {
        unsafe {
            close(w_fd);
        }
    }
    if let Ok(child) = spawned {
        *locker_slot = Some(child);
    }
    if r_fd >= 0 {
        let mut pfd = PollFd {
            fd: r_fd,
            events: POLLIN,
            revents: 0,
        };
        if unsafe { poll(&mut pfd, 1, 3000) } > 0 {
            let mut tmp = [0u8; 32];
            unsafe {
                let _ = read(r_fd, tmp.as_mut_ptr() as *mut c_void, tmp.len());
            }
        }
        unsafe {
            close(r_fd);
        }
    }
}

pub fn run_lock_daemon() -> DomainResult<()> {
    if current_user() == "guest" {
        return Ok(());
    }
    let is_wayland = super::wayland::is_wayland_active();
    if !is_wayland {
        let display = env::var("DISPLAY").unwrap_or_default();
        if !display.starts_with(':') {
            return Err(DomainError::Unsupported(
                "sesi grafis Wayland/X11 tidak tersedia".into(),
            ));
        }
    }

    let dlock_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(daemon_lock_path())
        .map_err(|e| DomainError::Io(e.to_string()))?;
    if unsafe { flock(dlock_file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
        println!("LOCK_DAEMON=ALREADY_RUNNING");
        return Ok(());
    }

    DAEMON_STOP.store(false, Ordering::SeqCst);
    unsafe {
        signal(SIGTERM, on_daemon_stop);
    }

    let dbus = DbusLogindClient::connect()?;
    let dpms = if is_wayland {
        None
    } else {
        DpmsClient::open(None)
    };
    let wayland_screen_off = || -> Option<bool> {
        super::wayland::labwc_dpms("status")
            .ok()
            .and_then(|v| v.get("dpms").and_then(super::json::JsonVal::as_str).map(|s| s == "off"))
    };
    let mut prev_dpms_off = if is_wayland {
        wayland_screen_off().unwrap_or(false)
    } else {
        dpms.as_ref().map(DpmsClient::is_screen_off).unwrap_or(false)
    };
    let mut inhibit_fd: Option<c_int> = dbus.acquire_sleep_inhibitor();
    if inhibit_fd.is_some() {
        println!("LOCK_INHIBITOR=HELD");
    } else {
        eprintln!("LOCK_INHIBITOR=WARN (tidak mendapat sleep delay fd)");
    }
    println!(
        "LOCK_DAEMON=READY pid={} (native Rust logind delay-inhibitor + {} DPMS)",
        std::process::id(),
        if is_wayland { "Wayland" } else { "X11" }
    );
    let _ = std::io::stdout().flush();

    let mut locker: Option<Child> = None;

    while !DAEMON_STOP.load(Ordering::Relaxed) {
        if let Some(child) = locker.as_mut() {
            if child.try_wait().ok().flatten().is_some() {
                locker = None;
            }
        }

        for ev in dbus.poll_events(200) {
            match ev {
                LogindEvent::SleepStart => {
                    println!("LOCK_EVENT=SLEEP_START");
                    let _ = std::io::stdout().flush();
                    let alive_pid = if let Some(c) = locker.as_mut() {
                        if c.try_wait().ok().flatten().is_none() {
                            Some(c.id() as c_int)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(pid) = alive_pid {
                        unsafe {
                            kill(pid, SIGUSR2);
                        }
                    } else {
                        spawn_locker(&mut locker, "sleep", true);
                    }
                    if let Some(fd) = inhibit_fd.take() {
                        unsafe {
                            close(fd);
                        }
                    }
                }
                LogindEvent::SleepResume => {
                    println!("LOCK_EVENT=SLEEP_RESUME");
                    let _ = std::io::stdout().flush();
                    if let Some(fd) = inhibit_fd.take() {
                        unsafe {
                            close(fd);
                        }
                    }
                    inhibit_fd = dbus.acquire_sleep_inhibitor();
                    let alive_pid = if let Some(c) = locker.as_mut() {
                        if c.try_wait().ok().flatten().is_none() {
                            Some(c.id() as c_int)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(pid) = alive_pid {
                        unsafe {
                            kill(pid, SIGUSR1);
                        }
                    } else {
                        spawn_locker(&mut locker, "resume", false);
                    }
                }
                LogindEvent::SessionLock => {
                    println!("LOCK_EVENT=SESSION_LOCK");
                    let _ = std::io::stdout().flush();
                    spawn_locker(&mut locker, "manual", false);
                }
            }
        }

        let now_off_opt = if is_wayland {
            wayland_screen_off()
        } else {
            dpms.as_ref()
                .filter(|d| d.available)
                .map(DpmsClient::is_screen_off)
        };
        if let Some(now_off) = now_off_opt {
            if now_off && !prev_dpms_off {
                println!("LOCK_EVENT=DISPLAY_OFF");
                let _ = std::io::stdout().flush();
                spawn_locker(&mut locker, "idle", false);
            } else if !now_off && prev_dpms_off {
                println!("LOCK_EVENT=DISPLAY_WAKE");
                let _ = std::io::stdout().flush();
                if let Some(child) = locker.as_mut() {
                    if child.try_wait().ok().flatten().is_none() {
                        unsafe {
                            kill(child.id() as c_int, SIGUSR1);
                        }
                    }
                }
            }
            prev_dpms_off = now_off;
        }
    }

    if let Some(fd) = inhibit_fd.take() {
        unsafe {
            close(fd);
        }
    }
    unsafe {
        flock(dlock_file.as_raw_fd(), LOCK_UN);
    }
    Ok(())
}

pub fn run_lock_internal(args: &[String]) -> DomainResult<i32> {
    match args.first().map(String::as_str) {
        Some("_render") => {
            let fifo = args.get(1).ok_or_else(|| {
                DomainError::InvalidArgument("zenbook-lock _render: missing fifo".into())
            })?;
            run_renderer(fifo)
        }
        Some("_lock") => {
            let mut mode = "manual";
            let mut ready_fd = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--sleep" => mode = "sleep",
                    "--idle" => mode = "idle",
                    "--resume" => mode = "resume",
                    "--manual" => mode = "manual",
                    "--ready-fd" => {
                        if let Some(v) = args.get(i + 1) {
                            ready_fd = v.parse::<c_int>().ok();
                            i += 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            run_lock(mode, ready_fd)
        }
        Some("_wayland_self_test") => {
            let ms = args
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(150);
            super::wayland_lock::run_wayland_lock("manual", None, Some(ms))
        }
        _ => Ok(2),
    }
}

pub fn is_lock_daemon_active() -> bool {
    is_flock_held(&daemon_lock_path())
}
