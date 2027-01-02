use std::env;
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use blueprint_domain::{DomainError, DomainResult};

use super::posix::DlLib;

const LOCK_EX: c_int = 2;
const LOCK_NB: c_int = 4;
const LOCK_UN: c_int = 8;
const F23_KEYCODE: u8 = 201;
const ALTGR_KEYCODE: u8 = 108;

#[repr(C)]
struct XModifierKeymap {
    max_keypermod: c_int,
    modifiermap: *mut u8,
}

#[repr(C)]
struct XEvent {
    event_type: c_int,
    _pad: [isize; 24],
}

#[repr(C)]
struct SysfsPollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

extern "C" {
    fn flock(fd: c_int, operation: c_int) -> c_int;
    fn open(pathname: *const c_char, flags: c_int, ...) -> c_int;
    fn pread(fd: c_int, buf: *mut c_void, count: usize, offset: i64) -> isize;
    fn poll(fds: *mut SysfsPollFd, nfds: c_ulong, timeout: c_int) -> c_int;
}

/// RAII non-blocking advisory file lock guard.
struct FileLockGuard {
    file: fs::File,
}

impl FileLockGuard {
    fn try_acquire(file: fs::File) -> Option<Self> {
        let ok = unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) == 0 };
        if ok {
            Some(Self { file })
        } else {
            None
        }
    }
}

impl Drop for FileLockGuard {
    fn drop(&mut self) {
        unsafe {
            flock(self.file.as_raw_fd(), LOCK_UN);
        }
    }
}

fn runtime_blueprint_dir() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", super::posix::current_uid())))
        .join("arch-blueprint")
}

fn is_screen_locked() -> bool {
    let lock_path = runtime_blueprint_dir().join("screen-lock.active");
    if !lock_path.exists() {
        return false;
    }
    let Ok(f) = OpenOptions::new().read(true).write(true).open(&lock_path) else {
        return false;
    };
    FileLockGuard::try_acquire(f).is_none()
}

struct X11CopilotHandle {
    // Field drop order matters: `Drop::drop` closes `dpy` BEFORE `_lib` is dropped (`dlclose`).
    dpy: *mut c_void,
    xkb_event: c_int,
    f23_keysym: c_ulong,
    altgr_keysym: c_ulong,
    x_query_keymap: unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int,
    x_get_keyboard_mapping:
        unsafe extern "C" fn(*mut c_void, u8, c_int, *mut c_int) -> *mut c_ulong,
    x_get_modifier_mapping: unsafe extern "C" fn(*mut c_void) -> *mut XModifierKeymap,
    x_free_modifiermap: unsafe extern "C" fn(*mut XModifierKeymap) -> c_int,
    x_free: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_pending: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_next_event: unsafe extern "C" fn(*mut c_void, *mut XEvent) -> c_int,
    x_close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
    _lib: DlLib,
}

impl X11CopilotHandle {
    fn open() -> DomainResult<Self> {
        let lib = DlLib::open("libX11.so.6")?;
        type OpenFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type CloseFn = unsafe extern "C" fn(*mut c_void) -> c_int;
        type KeysymFn = unsafe extern "C" fn(*const c_char) -> c_ulong;
        type XkbQueryFn = unsafe extern "C" fn(
            *mut c_void,
            *mut c_int,
            *mut c_int,
            *mut c_int,
            *mut c_int,
            *mut c_int,
        ) -> c_int;
        type XkbSelectFn = unsafe extern "C" fn(*mut c_void, c_uint, c_uint, c_uint) -> c_int;

        unsafe {
            let x_open: OpenFn = lib.symbol("XOpenDisplay")?;
            let x_close_display: CloseFn = lib.symbol("XCloseDisplay")?;
            let x_keysym: KeysymFn = lib.symbol("XStringToKeysym")?;
            let xkb_query: XkbQueryFn = lib.symbol("XkbQueryExtension")?;
            let xkb_select: XkbSelectFn = lib.symbol("XkbSelectEvents")?;
            let x_query_keymap = lib.symbol("XQueryKeymap")?;
            let x_get_keyboard_mapping = lib.symbol("XGetKeyboardMapping")?;
            let x_get_modifier_mapping = lib.symbol("XGetModifierMapping")?;
            let x_free_modifiermap = lib.symbol("XFreeModifiermap")?;
            let x_free = lib.symbol("XFree")?;
            let x_pending = lib.symbol("XPending")?;
            let x_next_event = lib.symbol("XNextEvent")?;

            let dpy = x_open(std::ptr::null());
            if dpy.is_null() {
                return Err(DomainError::Unsupported("X11 display tidak ada".into()));
            }
            let mut handle = Self {
                dpy,
                xkb_event: 0,
                f23_keysym: 0,
                altgr_keysym: 0,
                x_query_keymap,
                x_get_keyboard_mapping,
                x_get_modifier_mapping,
                x_free_modifiermap,
                x_free,
                x_pending,
                x_next_event,
                x_close_display,
                _lib: lib,
            };

            let (mut op, mut ev, mut err, mut maj, mut min) = (0, 0, 0, 1, 0);
            if xkb_query(handle.dpy, &mut op, &mut ev, &mut err, &mut maj, &mut min) == 0 {
                return Err(DomainError::Unsupported(
                    "XKB extension tidak tersedia".into(),
                ));
            }
            if xkb_select(handle.dpy, 0x0100, 3, 3) == 0 {
                return Err(DomainError::Unsupported(
                    "gagal mengikuti perubahan layout XKB".into(),
                ));
            }
            let f23_str = CString::new("F23").map_err(|_| DomainError::Io("invalid F23".into()))?;
            let altgr_str =
                CString::new("Alt_R").map_err(|_| DomainError::Io("invalid Alt_R".into()))?;
            handle.xkb_event = ev;
            handle.f23_keysym = x_keysym(f23_str.as_ptr());
            handle.altgr_keysym = x_keysym(altgr_str.as_ptr());
            Ok(handle)
        }
    }

    fn down_keys(&self) -> [u8; 32] {
        let mut bits = [0u8; 32];
        unsafe {
            (self.x_query_keymap)(self.dpy, bits.as_mut_ptr());
        }
        bits
    }

    fn is_down(bits: &[u8; 32], keycode: u8) -> bool {
        (bits[(keycode / 8) as usize] & (1 << (keycode % 8))) != 0
    }

    fn has_non_modifier_down(bits: &[u8; 32]) -> bool {
        for kc in 8u8..=255 {
            if matches!(kc, 50 | 62 | 133 | 134 | 201) {
                continue;
            }
            if Self::is_down(bits, kc) {
                return true;
            }
        }
        false
    }

    fn mapping_status(&self) -> (bool, bool, Vec<u8>) {
        unsafe {
            let mut count: c_int = 0;
            let syms = (self.x_get_keyboard_mapping)(self.dpy, F23_KEYCODE, 1, &mut count);
            let f23_sym_ok = if !syms.is_null() && count >= 2 {
                let s0 = *syms;
                let s1 = *syms.add(1);
                s0 == self.f23_keysym && s1 == self.f23_keysym
            } else {
                false
            };
            if !syms.is_null() {
                (self.x_free)(syms as *mut c_void);
            }

            let mut altgr_count: c_int = 0;
            let altgr_syms =
                (self.x_get_keyboard_mapping)(self.dpy, ALTGR_KEYCODE, 1, &mut altgr_count);
            let altgr_sym_ok = if !altgr_syms.is_null() && altgr_count >= 1 {
                *altgr_syms == self.altgr_keysym
            } else {
                false
            };
            if !altgr_syms.is_null() {
                (self.x_free)(altgr_syms as *mut c_void);
            }

            let map = (self.x_get_modifier_mapping)(self.dpy);
            if map.is_null() {
                return (false, altgr_sym_ok, Vec::new());
            }
            let raw_width = (*map).max_keypermod;
            let raw_ptr = (*map).modifiermap;
            if raw_width <= 0 || raw_ptr.is_null() {
                (self.x_free_modifiermap)(map);
                return (false, altgr_sym_ok, Vec::new());
            }
            let width = raw_width as usize;
            let total = width.saturating_mul(8);
            let slice = std::slice::from_raw_parts(raw_ptr, total);
            let mut mods = Vec::new();
            for &kc in slice {
                if kc != 0 && !mods.contains(&kc) {
                    mods.push(kc);
                }
            }
            let mod1_slice = &slice[3 * width..4 * width];
            let mod3_slice = &slice[5 * width..6 * width];
            let mod5_slice = &slice[7 * width..8 * width];
            let in_mod3 = mod3_slice.contains(&F23_KEYCODE);
            let altgr_ok = altgr_sym_ok
                && !mod1_slice.contains(&ALTGR_KEYCODE)
                && mod5_slice.contains(&ALTGR_KEYCODE);
            (self.x_free_modifiermap)(map);
            (f23_sym_ok && in_mod3 && altgr_ok, altgr_sym_ok, mods)
        }
    }

    fn repair_mapping(&self) -> DomainResult<bool> {
        let (ready, altgr_sym_ok, mods) = self.mapping_status();
        if ready {
            return Ok(true);
        }
        let bits = self.down_keys();
        if Self::is_down(&bits, F23_KEYCODE)
            || Self::is_down(&bits, ALTGR_KEYCODE)
            || mods.iter().any(|&m| Self::is_down(&bits, m))
        {
            return Ok(false);
        }
        if !altgr_sym_ok {
            let pre = Command::new("xmodmap")
                .args(["-e", "keycode 108 = Alt_R NoSymbol Alt_R"])
                .output()
                .map_err(|e| DomainError::Io(format!("xmodmap failed: {e}")))?;
            if !pre.status.success() {
                return Err(DomainError::CommandFailed {
                    program: "xmodmap".into(),
                    code: pre.status.code(),
                    stderr: String::from_utf8_lossy(&pre.stderr).into_owned(),
                });
            }
        }
        let out = Command::new("xmodmap")
            .args([
                "-e",
                "keycode 201 = F23 F23 F23 F23",
                "-e",
                "add mod3 = F23",
                "-e",
                "remove mod1 = Alt_R",
                "-e",
                "keycode 108 = Alt_R NoSymbol Alt_R",
                "-e",
                "add mod5 = Alt_R",
            ])
            .output()
            .map_err(|e| DomainError::Io(format!("xmodmap failed: {e}")))?;
        if !out.status.success() {
            return Err(DomainError::CommandFailed {
                program: "xmodmap".into(),
                code: out.status.code(),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        if !self.mapping_status().0 {
            return Err(DomainError::Unsupported(
                "pemetaan Copilot / Alt Gr belum sesuai setelah diperbaiki".into(),
            ));
        }
        println!("COPILOT_KEYS=RESTORED");
        Ok(true)
    }

    fn mapping_changed(&self) -> bool {
        let mut changed = false;
        let mut ev = XEvent {
            event_type: 0,
            _pad: [0; 24],
        };
        unsafe {
            while (self.x_pending)(self.dpy) > 0 {
                (self.x_next_event)(self.dpy, &mut ev);
                if ev.event_type == 34 || ev.event_type == self.xkb_event {
                    changed = true;
                }
            }
        }
        changed
    }
}

impl Drop for X11CopilotHandle {
    fn drop(&mut self) {
        unsafe {
            if !self.dpy.is_null() {
                (self.x_close_display)(self.dpy);
                self.dpy = std::ptr::null_mut();
            }
        }
        // `_lib` is dropped automatically after `Drop::drop` completes.
    }
}

fn spawn_copilot_worker(exe: PathBuf) -> mpsc::SyncSender<&'static str> {
    let (tx, rx) = mpsc::sync_channel::<&'static str>(8);
    let worker_exe = exe;
    thread::spawn(move || {
        while let Ok(job) = rx.recv() {
            if job == "launcher" {
                let exe_str = super::posix::stable_blueprint_exe()
                    .to_string_lossy()
                    .into_owned();
                match super::posix::spawn_detached_child(
                    "alacritty",
                    &[
                        "--class",
                        "blueprint-ai-launcher",
                        "--title",
                        "blueprint-ai-launcher",
                        "-o",
                        "window.dimensions.columns=34",
                        "-o",
                        "window.dimensions.lines=8",
                        "-o",
                        "window.padding.x=8",
                        "-o",
                        "window.padding.y=6",
                        "-e",
                        &exe_str,
                        "ai-launcher",
                    ],
                    &[],
                ) {
                    Ok(mut child) => {
                        thread::spawn(move || {
                            let _ = child.wait();
                        });
                        println!("AI_PICKER=STARTED");
                    }
                    Err(err) => {
                        eprintln!("AI_PICKER=FAIL {err}");
                    }
                }
            } else {
                let _ = Command::new("notify-send")
                    .args([
                        "-a",
                        "PC mode",
                        "-t",
                        "2000",
                        "-h",
                        "string:x-dunst-stack-tag:zenbook-feature",
                        "Mode PC",
                        "Mengganti mode...",
                    ])
                    .status();
                let mode_now = Command::new(&worker_exe)
                    .args(["pc", "status"])
                    .output()
                    .ok()
                    .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                    .unwrap_or_default();
                let target_args: &[&str] = if mode_now.contains("PC_MODE=AI") {
                    &["pc", "ai", "off"]
                } else {
                    &["pc", "ai"]
                };
                let ok = Command::new(&worker_exe)
                    .args(target_args)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                let label = if target_args.len() == 3 {
                    "PC non-AI"
                } else {
                    "PC AI"
                };
                let msg = if ok {
                    label
                } else {
                    "Gagal ganti mode — cek ~/.os-logs/today.log"
                };
                let _ = Command::new("notify-send")
                    .args([
                        "-a",
                        "PC mode",
                        "-t",
                        "2200",
                        "-h",
                        "string:x-dunst-stack-tag:zenbook-feature",
                        "Mode PC",
                        msg,
                    ])
                    .status();
                println!("TOGGLE={} {label}", if ok { "PASS" } else { "FAIL" });
            }
        }
    });
    tx
}

fn run_copilot_mode_watch_wayland(args: &[String]) -> DomainResult<String> {
    use super::wayland::{
        EvdevKeyboardWatcher, KEY_F23, KEY_LEFTMETA, KEY_LEFTSHIFT, KEY_RIGHTMETA, KEY_RIGHTSHIFT,
    };
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let xkb_sym = home.join(".config/xkb/symbols/zenbook");

    match args.first().map(String::as_str) {
        Some("--available") => {
            let _ = EvdevKeyboardWatcher::open()?;
            return Ok(String::new());
        }
        Some("--setup") => {
            // Native XKB (zenbook:um3406) owns Mod3/Mod5 on Wayland; no xmodmap needed.
            return Ok(String::new());
        }
        Some("--verify") => {
            let _ = EvdevKeyboardWatcher::open()?;
            if !xkb_sym.is_file() {
                return Err(DomainError::Unsupported(format!(
                    "pemetaan XKB Copilot Wayland belum dimaterialisasi: {}",
                    xkb_sym.display()
                )));
            }
            return Ok("COPILOT_KEYS=VERIFIED\n".into());
        }
        _ => {}
    }

    let rt = runtime_blueprint_dir();
    fs::create_dir_all(&rt).map_err(|e| DomainError::Io(e.to_string()))?;
    let lock_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(rt.join("copilot-mode-watch.lock"))
        .map_err(|e| DomainError::Io(e.to_string()))?;
    let Some(_lock_guard) = FileLockGuard::try_acquire(lock_file) else {
        return Ok("WATCHER=ALREADY_RUNNING\n".into());
    };

    let mut evdev = EvdevKeyboardWatcher::open()?;
    let tx = spawn_copilot_worker(super::posix::stable_blueprint_exe());

    let mut super_active = evdev.is_key_down(KEY_LEFTMETA) || evdev.is_key_down(KEY_RIGHTMETA);
    let mut super_since = if super_active {
        Some(Instant::now() - Duration::from_secs(1))
    } else {
        None
    };
    let mut shift_first = evdev.is_key_down(KEY_LEFTSHIFT) || evdev.is_key_down(KEY_RIGHTSHIFT);
    let mut chord = evdev.is_key_down(KEY_F23);
    let mut tainted = false;
    let mut genuine_super = false;
    let mut fallback_at: Option<Instant> = None;

    println!(
        "WATCHER=READY pid={} backend=wayland-evdev",
        std::process::id()
    );
    let _ = std::io::stdout().flush();

    loop {
        // Sleep completely (0 wakeups/sec) unless waiting for the 30ms release fallback window.
        let timeout_ms = if let Some(dl) = fallback_at {
            dl.saturating_duration_since(Instant::now())
                .as_millis()
                .clamp(1, 20) as i32
        } else {
            -1
        };
        let _ = evdev.poll_events(timeout_ms);
        if !super::wayland::is_wayland_active() {
            return Ok(String::new());
        }
        let now = Instant::now();
        let super_down = evdev.is_key_down(KEY_LEFTMETA) || evdev.is_key_down(KEY_RIGHTMETA);
        let f23_down = evdev.is_key_down(KEY_F23);
        let shift_down = evdev.is_key_down(KEY_LEFTSHIFT) || evdev.is_key_down(KEY_RIGHTSHIFT);

        if super_down && !super_active {
            super_since = Some(now);
            shift_first = shift_down;
        }
        if !super_down {
            super_since = None;
        }
        if f23_down && !chord {
            chord = true;
            tainted = evdev.has_non_copilot_key_down();
            fallback_at = None;
            genuine_super = super_since
                .map(|t| !shift_first && now.duration_since(t) >= Duration::from_millis(50))
                .unwrap_or(false);
        } else if chord && f23_down {
            if evdev.has_non_copilot_key_down() {
                tainted = true;
            }
        } else if chord && !f23_down {
            chord = false;
            if !tainted {
                if genuine_super {
                    if !is_screen_locked() {
                        let _ = tx.try_send("pc");
                    }
                } else {
                    fallback_at = Some(now + Duration::from_millis(30));
                }
            }
        }

        if let Some(deadline) = fallback_at {
            if now >= deadline {
                if shift_down || f23_down {
                    fallback_at = Some(now + Duration::from_millis(8));
                } else {
                    if !is_screen_locked() {
                        let _ = tx.try_send(if super_down { "pc" } else { "launcher" });
                    }
                    fallback_at = None;
                }
            }
        }
        super_active = super_down;
    }
}

pub fn run_copilot_mode_watch(args: &[String]) -> DomainResult<String> {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        return Ok(
            "copilot-mode-watch [--setup|--available|--verify]\n\
             Pengendali internal Copilot (native Rust Wayland-evdev / X11-XKB). Shortcut: helpme.\n"
                .into(),
        );
    }
    if super::wayland::is_wayland_active() {
        return run_copilot_mode_watch_wayland(args);
    }
    match args.first().map(String::as_str) {
        Some("--available") => {
            let _h = X11CopilotHandle::open()?;
            return Ok(String::new());
        }
        Some("--setup") => {
            let h = X11CopilotHandle::open()?;
            if !h.repair_mapping()? {
                return Err(DomainError::Unsupported(
                    "lepaskan tombol modifier, lalu ulangi".into(),
                ));
            }
            return Ok(String::new());
        }
        Some("--verify") => {
            let h = X11CopilotHandle::open()?;
            if !h.mapping_status().0 {
                return Err(DomainError::Unsupported(
                    "pemetaan shortcut Copilot belum benar".into(),
                ));
            }
            return Ok("COPILOT_KEYS=VERIFIED\n".into());
        }
        None => {}
        Some(other) => {
            return Err(DomainError::InvalidArgument(format!(
                "copilot-mode-watch: unknown `{other}`"
            )));
        }
    }

    let display = env::var("DISPLAY").unwrap_or_default();
    if !display.starts_with(':') {
        return Err(DomainError::Unsupported("hanya sesi X11 lokal".into()));
    }
    let rt = runtime_blueprint_dir();
    fs::create_dir_all(&rt).map_err(|e| DomainError::Io(e.to_string()))?;
    let lock_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(rt.join("copilot-mode-watch.lock"))
        .map_err(|e| DomainError::Io(e.to_string()))?;
    let Some(_lock_guard) = FileLockGuard::try_acquire(lock_file) else {
        return Ok("WATCHER=ALREADY_RUNNING\n".into());
    };

    let keys = X11CopilotHandle::open()?;
    let mut mapping_dirty = !keys.repair_mapping()?;
    let tx = spawn_copilot_worker(super::posix::stable_blueprint_exe());

    let prior = keys.down_keys();
    let mut super_active =
        X11CopilotHandle::is_down(&prior, 133) || X11CopilotHandle::is_down(&prior, 134);
    let mut super_since = if super_active {
        Some(Instant::now() - Duration::from_secs(1))
    } else {
        None
    };
    let mut shift_first =
        X11CopilotHandle::is_down(&prior, 50) || X11CopilotHandle::is_down(&prior, 62);
    let mut chord = X11CopilotHandle::is_down(&prior, F23_KEYCODE);
    let mut tainted = false;
    let mut genuine_super = false;
    let mut fallback_at: Option<Instant> = None;

    println!("WATCHER=READY pid={}", std::process::id());
    let _ = std::io::stdout().flush();

    loop {
        let now = Instant::now();
        if keys.mapping_changed() {
            mapping_dirty = true;
        }
        if mapping_dirty {
            if let Ok(done) = keys.repair_mapping() {
                mapping_dirty = !done;
            }
        }
        let down = keys.down_keys();
        let super_down =
            X11CopilotHandle::is_down(&down, 133) || X11CopilotHandle::is_down(&down, 134);
        let f23_down = X11CopilotHandle::is_down(&down, F23_KEYCODE);
        let shift_down =
            X11CopilotHandle::is_down(&down, 50) || X11CopilotHandle::is_down(&down, 62);

        if super_down && !super_active {
            super_since = Some(now);
            shift_first = shift_down;
        }
        if !super_down {
            super_since = None;
        }
        if f23_down && !chord {
            chord = true;
            tainted = X11CopilotHandle::has_non_modifier_down(&down);
            fallback_at = None;
            genuine_super = super_since
                .map(|t| !shift_first && now.duration_since(t) >= Duration::from_millis(50))
                .unwrap_or(false);
        } else if chord && f23_down {
            if X11CopilotHandle::has_non_modifier_down(&down) {
                tainted = true;
            }
        } else if chord && !f23_down {
            chord = false;
            if !tainted {
                if genuine_super {
                    if !is_screen_locked() {
                        let _ = tx.try_send("pc");
                    }
                } else {
                    fallback_at = Some(now + Duration::from_millis(30));
                }
            }
        }

        if let Some(deadline) = fallback_at {
            if now >= deadline {
                if shift_down || f23_down {
                    fallback_at = Some(now + Duration::from_millis(8));
                } else {
                    if !is_screen_locked() {
                        let _ = tx.try_send(if super_down { "pc" } else { "launcher" });
                    }
                    fallback_at = None;
                }
            }
        }

        super_active = super_down;
        thread::sleep(Duration::from_millis(8));
    }
}

/// Returns true when `kbd` auto mode is currently active (or just exited on this
/// hardware F4 event within the last 2 seconds before the OSD watcher woke up).
pub fn kbd_auto_was_active_in(runtime_dir: &Path) -> bool {
    let owner_path = runtime_dir.join("arch-blueprint/kbd/owner.json");
    let Ok(raw) = fs::read_to_string(&owner_path) else {
        return false;
    };
    let Some(super::json::JsonVal::Obj(map)) = super::json::JsonParser::parse(&raw) else {
        return false;
    };
    let state = map
        .get("state")
        .and_then(super::json::JsonVal::as_str)
        .unwrap_or("OFF");
    match state {
        "AUTO" => {
            let Some(pid) = map.get("pid").and_then(super::json::JsonVal::as_i64) else {
                return false;
            };
            let Some(start) = map.get("start").and_then(super::json::JsonVal::as_str) else {
                return false;
            };
            let Some(token) = map.get("token").and_then(super::json::JsonVal::as_str) else {
                return false;
            };
            if token.is_empty() {
                return false;
            }
            super::posix::read_proc_identity(pid as i32)
                .map(|p| {
                    p.start_time == start
                        && p.cmdline.iter().any(|a| a == "_watch")
                        && p.cmdline.iter().any(|a| a == token)
                })
                .unwrap_or(false)
        }
        "MANUAL" | "STARTING" => {
            let window_secs = if state == "STARTING" { 5 } else { 2 };
            fs::metadata(&owner_path)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.elapsed().ok())
                .map(|age| age <= Duration::from_secs(window_secs))
                .unwrap_or(false)
        }
        _ => false,
    }
}

fn kbd_auto_was_active() -> bool {
    env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .map(|dir| kbd_auto_was_active_in(&dir))
        .unwrap_or(false)
}

pub fn run_kbd_osd_watch(args: &[String]) -> DomainResult<String> {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        return Ok(
            "zenbook-kbd-osd-watch\n\
             Watcher internal perubahan LED keyboard firmware F4 (siklus × -> 1 -> 2 -> 3 -> auto) dan OSD (native Rust).\n"
                .into(),
        );
    }
    let led_path = env::var("ZENBOOK_KBD_LED_PATH")
        .unwrap_or_else(|_| "/sys/class/leds/asus::kbd_backlight/brightness".to_string());
    let lock_root = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    fs::create_dir_all(&lock_root).map_err(|e| DomainError::Io(e.to_string()))?;
    let lock_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(lock_root.join("zenbook-kbd-osd-watch.lock"))
        .map_err(|e| DomainError::Io(e.to_string()))?;
    let Some(_lock_guard) = FileLockGuard::try_acquire(lock_file) else {
        return Ok(String::new());
    };

    let mut previous = fs::read_to_string(&led_path)
        .map_err(|e| DomainError::Io(format!("unreadable keyboard LED {led_path}: {e}")))?
        .trim()
        .to_string();
    let exe = super::posix::stable_blueprint_exe();
    let allow_auto = !super::security::is_guest_user_native();

    // Event-driven POLLPRI on `brightness_hw_changed` -> 0 wakeups/sec at idle.
    let hw_changed_path = Path::new(&led_path)
        .parent()
        .map(|p| p.join("brightness_hw_changed"));
    let hw_fd = hw_changed_path
        .as_ref()
        .and_then(|p| CString::new(p.to_string_lossy().as_bytes()).ok())
        .map(|c| unsafe { open(c.as_ptr(), 0x0800) }) // O_RDONLY | O_NONBLOCK
        .filter(|&fd| fd >= 0);

    if let Some(fd) = hw_fd {
        let mut drain = [0u8; 32];
        unsafe {
            let _ = pread(fd, drain.as_mut_ptr().cast::<c_void>(), drain.len(), 0);
        }
        loop {
            let mut pfd = SysfsPollFd {
                fd,
                events: 0x0002 | 0x0008, // POLLPRI | POLLERR
                revents: 0,
            };
            let rc = unsafe { poll(&mut pfd, 1, -1) };
            if rc <= 0 {
                continue;
            }
            let n = unsafe { pread(fd, drain.as_mut_ptr().cast::<c_void>(), drain.len(), 0) };
            let current = if n > 0 {
                String::from_utf8_lossy(&drain[..n as usize]).trim().to_string()
            } else {
                fs::read_to_string(&led_path)
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            };
            let Ok(hw_level) = current.parse::<u8>() else {
                continue;
            };
            if hw_level > 3 {
                continue;
            }
            if !allow_auto {
                let _ = Command::new(&exe)
                    .args(["zenbook-osd", "keyboard", "status"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                continue;
            }
            let was_auto = kbd_auto_was_active();
            match blueprint_domain::display::next_kbd_hw_cycle(was_auto, hw_level) {
                blueprint_domain::display::KbdCycleStep::Auto => {
                    let auto_ok = Command::new(&exe)
                        .args(["kbd", "on"])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    let osd_op = if auto_ok { "auto" } else { "status" };
                    let _ = Command::new(&exe)
                        .args(["zenbook-osd", "keyboard", osd_op])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
                blueprint_domain::display::KbdCycleStep::Manual(0) => {
                    if was_auto {
                        let _ = Command::new(&exe)
                            .args(["kbd", "off"])
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    }
                    let _ = Command::new(&exe)
                        .args(["zenbook-osd", "keyboard", "off"])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
                blueprint_domain::display::KbdCycleStep::Manual(_) => {
                    let _ = Command::new(&exe)
                        .args(["zenbook-osd", "keyboard", "status"])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            }
        }
    }

    loop {
        thread::sleep(Duration::from_millis(100));
        let Ok(raw) = fs::read_to_string(&led_path) else {
            continue;
        };
        let current = raw.trim().to_string();
        if matches!(current.as_str(), "0" | "1" | "2" | "3") && current != previous {
            previous = current;
            let _ = Command::new(&exe)
                .args(["zenbook-osd", "keyboard", "status"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

pub fn run_wayland_session_start() -> DomainResult<i32> {
    let exe = super::posix::stable_blueprint_exe();
    let _ = Command::new(&exe).args(["ds", "on"]).status();
    let _ = Command::new("sudo")
        .args([
            "-n",
            "systemctl",
            "start",
            "--no-block",
            "tailscaled.service",
            "docker.service",
            "vaultwarden-backup.path",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let status = Command::new("/usr/bin/labwc")
        .env("XDG_SESSION_TYPE", "wayland")
        .env("XDG_CURRENT_DESKTOP", "labwc:wlroots")
        .env("WLR_RENDERER", "vulkan")
        .env("AMD_VULKAN_ICD", "RADV")
        .env("LIBVA_DRIVER_NAME", "radeonsi")
        .env("VDPAU_DRIVER", "radeonsi")
        .status()
        .map_err(|e| DomainError::Io(format!("labwc failed: {e}")))?;

    let uid_str = super::posix::current_uid().to_string();
    let _ = Command::new(&exe)
        .args(["zenbook-camera", "stop"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("systemctl")
        .args([
            "--user",
            "stop",
            "dunst.service",
            "blueprint-media.service",
            "blueprint-copilot.service",
            "blueprint-lock.service",
            "blueprint-oled-shift.service",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    for proc_name in ["kdeconnectd", "swaybg", "mpvpaper", "swayidle", "gammastep", "wl-mirror"] {
        let _ = Command::new("pkill")
            .args(["-u", &uid_str, "-x", proc_name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = super::wayland::stop_stale_clipboard_watchers();
    let _ = Command::new("pkill")
        .args(["-u", &uid_str, "-f", "asus-numberpad-driver/numberpad.py"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("systemctl")
        .args([
            "--user",
            "unset-environment",
            "WAYLAND_DISPLAY",
            "DISPLAY",
            "XAUTHORITY",
            "XDG_CURRENT_DESKTOP",
            "XDG_SESSION_TYPE",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new(&exe).args(["ds", "off"]).status();
    let _ = Command::new("sudo")
        .args([
            "-n",
            "systemctl",
            "stop",
            "--no-block",
            "vaultwarden-backup.path",
            "vaultwarden-backup-check.timer",
            "vaultwarden-backup.service",
            "docker.service",
            "docker.socket",
            "tailscaled.service",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    Ok(status.code().unwrap_or(0))
}

fn copy_managed_file(src: &Path, dst: &Path, mode: u32) -> DomainResult<()> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
    }
    let tmp = dst.with_file_name(format!(
        ".bp-cfg-{}.tmp",
        dst.file_name().and_then(|s| s.to_str()).unwrap_or("file")
    ));
    fs::copy(src, &tmp).map_err(|e| {
        DomainError::Io(format!("copy {} -> {}: {e}", src.display(), tmp.display()))
    })?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))
        .map_err(|e| DomainError::Io(format!("chmod {}: {e}", tmp.display())))?;
    fs::rename(&tmp, dst)
        .map_err(|e| DomainError::Io(format!("rename {} -> {}: {e}", tmp.display(), dst.display())))?;
    Ok(())
}

pub fn materialize_wayland_configs(repo_root: &Path) -> DomainResult<String> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let src_base = repo_root.join("desired/host/zenbook/wayland");
    if !src_base.is_dir() {
        return Err(DomainError::NotFound(format!(
            "direktori kanonik Wayland tidak ditemukan: {}",
            src_base.display()
        )));
    }
    let cfg = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));

    let files: &[(&str, &str, u32)] = &[
        ("labwc/rc.xml", "labwc/rc.xml", 0o644),
        ("labwc/environment", "labwc/environment", 0o644),
        ("labwc/themerc-override", "labwc/themerc-override", 0o644),
        ("labwc/autostart", "labwc/autostart", 0o755),
        ("labwc/shutdown", "labwc/shutdown", 0o755),
        ("xkb/rules/evdev", "xkb/rules/evdev", 0o644),
        ("xkb/symbols/zenbook", "xkb/symbols/zenbook", 0o644),
        (
            "portals/labwc-portals.conf",
            "xdg-desktop-portal/labwc-portals.conf",
            0o644,
        ),
        ("flags/chromium-flags.conf", "chromium-flags.conf", 0o644),
        ("flags/brave-flags.conf", "brave-flags.conf", 0o644),
        ("mpv/mpv.conf", "mpv/mpv.conf", 0o644),
    ];

    for (rel_src, rel_dst, mode) in files {
        copy_managed_file(&src_base.join(rel_src), &cfg.join(rel_dst), *mode)?;
    }
    Ok(format!(
        "WAYLAND_CONFIGS=APPLIED ({} files -> {})\nDEFAULT_BACKEND={}\n",
        files.len(),
        cfg.display(),
        super::wayland::SESSION_BACKEND
    ))
}

pub fn run_session_command(args: &[String], repo_root: Option<&Path>) -> DomainResult<String> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => Ok(
            "blueprint session [status | backend <wayland> | apply-configs | doctor]\n\
             Kelola sesi grafis Wayland (Labwc Vulkan) dengan launcher `start`.\n\
               status                   Status sesi aktif dan kapabilitas hardware\n\
               backend <wayland>        Tampilkan backend launcher start\n\
               apply-configs            Materialisasi konfigurasi Wayland/Labwc/XKB/Portal\n\
               doctor                   Verifikasi paket Wayland, XKB, IPC, dan launcher `start`\n"
                .into(),
        ),
        None | Some("status") => {
            let configured = super::wayland::SESSION_BACKEND;
            let active = if super::wayland::is_wayland_active() {
                "wayland (labwc-blueprint)"
            } else {
                "tty (headless)"
            };
            let mut out = format!(
                "SESSION_ACTIVE     : {active}\n\
                 SESSION_DEFAULT    : {configured}\n\
                 SESSION_LAUNCHER   : start (labwc-blueprint)\n"
            );
            if super::wayland::is_wayland_active() {
                if let Ok(ping) = super::wayland::labwc_ctl_json("ping") {
                    let ctm_ok = ping
                        .get("renderer_ctm")
                        .and_then(super::json::JsonVal::as_bool)
                        .unwrap_or(false);
                    out.push_str(&format!("LABWC_IPC          : OK (renderer_ctm={ctm_ok})\n"));
                } else {
                    out.push_str("LABWC_IPC          : UNAVAILABLE\n");
                }
                if let Ok(hdr) = super::wayland::labwc_hdr("status") {
                    let en = hdr
                        .get("hdr")
                        .and_then(super::json::JsonVal::as_bool)
                        .unwrap_or(false);
                    let cap = hdr
                        .get("supported")
                        .and_then(super::json::JsonVal::as_bool)
                        .unwrap_or(false);
                    out.push_str(&format!(
                        "OLED_HDR10         : {} (capable={})\n",
                        if en { "ON" } else { "OFF" },
                        if cap { "YES" } else { "NO" }
                    ));
                }
            }
            Ok(out)
        }
        Some("backend") => {
            if let Some(value) = args.get(1) {
                if !matches!(value.trim().to_ascii_lowercase().as_str(), "wayland" | "labwc") {
                    return Err(DomainError::InvalidArgument(format!(
                        "backend `{value}` tidak tersedia. Launcher start menggunakan labwc."
                    )));
                }
            }
            Ok(format!("SESSION_DEFAULT={}\n", super::wayland::SESSION_BACKEND))
        }
        Some("apply-configs") => {
            let root = repo_root.ok_or_else(|| {
                DomainError::NotFound("repository arch-blueprint tidak ditemukan.".into())
            })?;
            materialize_wayland_configs(root)
        }
        Some("doctor") => {
            let mut checks: Vec<(&str, bool, String)> = Vec::new();
            let which = |bin: &str| -> bool {
                env::var_os("PATH")
                    .map(|p| env::split_paths(&p).any(|d| d.join(bin).is_file()))
                    .unwrap_or(false)
            };
            for bin in [
                "labwc",
                "wlr-randr",
                "wl-copy",
                "cliphist",
                "grim",
                "slurp",
                "satty",
                "swaybg",
                "gammastep",
                "wtype",
                "wlopm",
                "swayidle",
                "Xwayland",
                "start",
            ] {
                let ok = which(bin);
                checks.push((bin, ok, if ok { "OK".into() } else { "MISSING".into() }));
            }
            let portal_wlr = Path::new("/usr/lib/xdg-desktop-portal-wlr").is_file();
            checks.push((
                "xdg-desktop-portal-wlr",
                portal_wlr,
                if portal_wlr { "OK".into() } else { "MISSING".into() },
            ));
            let drm_render = Path::new("/dev/dri/renderD128").exists();
            checks.push((
                "drm-render-node",
                drm_render,
                if drm_render {
                    "/dev/dri/renderD128".into()
                } else {
                    "MISSING".into()
                },
            ));
            let home = env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"));
            let labwc_rc = home.join(".config/labwc/rc.xml").is_file();
            checks.push((
                "labwc-rc.xml",
                labwc_rc,
                if labwc_rc { "MATERIALIZED".into() } else { "NOT_APPLIED".into() },
            ));
            let xkb_sym = home.join(".config/xkb/symbols/zenbook").is_file();
            checks.push((
                "xkb-zenbook",
                xkb_sym,
                if xkb_sym { "MATERIALIZED".into() } else { "NOT_APPLIED".into() },
            ));

            let mut out = String::new();
            let mut all_ok = true;
            for (name, ok, detail) in checks {
                if !ok {
                    all_ok = false;
                }
                out.push_str(&format!(
                    "{:<24} {:<6} {}\n",
                    name,
                    if ok { "PASS" } else { "WARN" },
                    detail
                ));
            }
            out.push_str(&format!(
                "SESSION_DOCTOR={}\nDEFAULT_BACKEND={}\n",
                if all_ok { "PASS" } else { "WARN" },
                super::wayland::SESSION_BACKEND
            ));
            Ok(out)
        }
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "session: subcommand tidak dikenal `{other}` (gunakan status|backend|apply-configs|doctor)"
        ))),
    }
}

pub fn run_mypc_watch() -> DomainResult<i32> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let paths: Vec<String> = super::mypc_sync::watch_paths(&home)?
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    if paths.is_empty() {
        return Err(DomainError::NotFound("mypc-sync watch-paths empty".into()));
    }
    let mut cmd = Command::new("inotifywait");
    cmd.args([
        "--monitor",
        "--recursive",
        "--quiet",
        "--exclude",
        r"/documents/ai-history(/|$)",
        "--format",
        "%e",
        "--event",
        "close_write,create,delete,moved_to,moved_from",
        "--",
    ]);
    cmd.args(&paths);
    cmd.stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| DomainError::Io(format!("inotifywait failed: {e}")))?;
    let Some(stdout) = child.stdout.take() else {
        return Ok(1);
    };
    use std::io::{BufRead, BufReader};
    let reader = BufReader::new(stdout);
    let mut last_trigger = Instant::now() - Duration::from_secs(10);
    for line in reader.lines() {
        if line.is_err() {
            break;
        }
        if last_trigger.elapsed() < Duration::from_secs(5) {
            continue;
        }
        loop {
            let st = Command::new("systemctl")
                .args([
                    "--user",
                    "show",
                    "drive-sync.service",
                    "--property=ActiveState",
                    "--value",
                ])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default();
            if matches!(st.as_str(), "active" | "activating" | "deactivating") {
                thread::sleep(Duration::from_secs(1));
            } else {
                break;
            }
        }
        let _ = Command::new("systemctl")
            .args(["--user", "--no-block", "start", "drive-sync.service"])
            .status();
        last_trigger = Instant::now();
    }
    let _ = child.wait();
    Ok(0)
}

pub fn run_emoji(args: &[String]) -> DomainResult<i32> {
    super::emoji::run_emoji(args)
}

pub fn run_hardware_snapshot(args: &[String]) -> DomainResult<String> {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        return Ok(
            "laptop-hardware-snapshot\n\
             Cetak inventaris hardware saat ini ke terminal; tidak mengubah perangkat.\n"
                .into(),
        );
    }
    let host = fs::read_to_string("/proc/sys/kernel/hostname")
        .unwrap_or_else(|_| "unknown".into())
        .trim()
        .to_string();
    let run_cap = |prog: &str, a: &[&str]| -> String {
        Command::new(prog)
            .args(a)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let mut out = format!("LAPTOP HARDWARE BASELINE\nHostname: {host}\nKernel: {}\n", run_cap("uname", &["-srmo"]).trim());
    out.push_str("\n=== CPU ===\n");
    out.push_str(&run_cap("lscpu", &[]));
    out.push_str("\n=== PCI ===\n");
    out.push_str(&run_cap("lspci", &["-nnk"]));
    out.push_str("\n=== USB ===\n");
    out.push_str(&run_cap("lsusb", &[]));
    out.push_str("\n=== BLOCK ===\n");
    out.push_str(&run_cap(
        "lsblk",
        &["-d", "-o", "NAME,PATH,TRAN,SIZE,MODEL,SERIAL,REV"],
    ));
    out.push_str("\n=== NETWORK ===\n");
    out.push_str(&run_cap("ip", &["-br", "link"]));
    let bat = Path::new("/sys/class/power_supply/BAT0");
    if bat.is_dir() {
        out.push_str("\n=== BATTERY ===\n");
        for f in ["manufacturer", "model_name", "technology", "cycle_count", "capacity"] {
            if let Ok(v) = fs::read_to_string(bat.join(f)) {
                out.push_str(&format!("{f:<16}: {}\n", v.trim()));
            }
        }
    }
    Ok(out)
}
