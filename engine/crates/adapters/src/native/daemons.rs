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

const RTLD_LAZY: c_int = 1;
const LOCK_EX: c_int = 2;
const LOCK_NB: c_int = 4;
const LOCK_UN: c_int = 8;
const F23_KEYCODE: u8 = 201;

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

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
    fn flock(fd: c_int, operation: c_int) -> c_int;
}

fn runtime_blueprint_dir() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", super::posix::current_uid())))
        .join("arch-blueprint")
}

fn try_lock_nonblocking(file: &fs::File) -> bool {
    unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) == 0 }
}

fn unlock_file(file: &fs::File) {
    unsafe {
        flock(file.as_raw_fd(), LOCK_UN);
    }
}

fn is_screen_locked() -> bool {
    let lock_path = runtime_blueprint_dir().join("screen-lock.active");
    if !lock_path.exists() {
        return false;
    }
    let Ok(f) = OpenOptions::new().read(true).write(true).open(&lock_path) else {
        return false;
    };
    if try_lock_nonblocking(&f) {
        unlock_file(&f);
        false
    } else {
        true
    }
}

struct X11CopilotHandle {
    lib: *mut c_void,
    dpy: *mut c_void,
    xkb_event: c_int,
    f23_keysym: c_ulong,
    x_query_keymap: unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int,
    x_get_keyboard_mapping:
        unsafe extern "C" fn(*mut c_void, u8, c_int, *mut c_int) -> *mut c_ulong,
    x_get_modifier_mapping: unsafe extern "C" fn(*mut c_void) -> *mut XModifierKeymap,
    x_free_modifiermap: unsafe extern "C" fn(*mut XModifierKeymap) -> c_int,
    x_free: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_pending: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_next_event: unsafe extern "C" fn(*mut c_void, *mut XEvent) -> c_int,
    x_close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
}

impl X11CopilotHandle {
    fn open() -> DomainResult<Self> {
        unsafe {
            let name = CString::new("libX11.so.6").unwrap();
            let lib = dlopen(name.as_ptr(), RTLD_LAZY);
            if lib.is_null() {
                return Err(DomainError::Unsupported("libX11.so.6 tidak tersedia".into()));
            }
            let sym = |s: &str| -> *mut c_void {
                let c = CString::new(s).unwrap();
                dlsym(lib, c.as_ptr())
            };
            type OpenFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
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

            let x_open: OpenFn = std::mem::transmute(sym("XOpenDisplay"));
            let x_keysym: KeysymFn = std::mem::transmute(sym("XStringToKeysym"));
            let xkb_query: XkbQueryFn = std::mem::transmute(sym("XkbQueryExtension"));
            let xkb_select: XkbSelectFn = std::mem::transmute(sym("XkbSelectEvents"));

            let dpy = x_open(std::ptr::null());
            if dpy.is_null() {
                dlclose(lib);
                return Err(DomainError::Unsupported("X11 display tidak ada".into()));
            }
            let (mut op, mut ev, mut err, mut maj, mut min) = (0, 0, 0, 1, 0);
            if xkb_query(dpy, &mut op, &mut ev, &mut err, &mut maj, &mut min) == 0 {
                let x_close: unsafe extern "C" fn(*mut c_void) -> c_int =
                    std::mem::transmute(sym("XCloseDisplay"));
                x_close(dpy);
                dlclose(lib);
                return Err(DomainError::Unsupported(
                    "XKB extension tidak tersedia".into(),
                ));
            }
            if xkb_select(dpy, 0x0100, 3, 3) == 0 {
                let x_close: unsafe extern "C" fn(*mut c_void) -> c_int =
                    std::mem::transmute(sym("XCloseDisplay"));
                x_close(dpy);
                dlclose(lib);
                return Err(DomainError::Unsupported(
                    "gagal mengikuti perubahan layout XKB".into(),
                ));
            }
            let f23_str = CString::new("F23").unwrap();
            let f23_keysym = x_keysym(f23_str.as_ptr());

            Ok(Self {
                lib,
                dpy,
                xkb_event: ev,
                f23_keysym,
                x_query_keymap: std::mem::transmute(sym("XQueryKeymap")),
                x_get_keyboard_mapping: std::mem::transmute(sym("XGetKeyboardMapping")),
                x_get_modifier_mapping: std::mem::transmute(sym("XGetModifierMapping")),
                x_free_modifiermap: std::mem::transmute(sym("XFreeModifiermap")),
                x_free: std::mem::transmute(sym("XFree")),
                x_pending: std::mem::transmute(sym("XPending")),
                x_next_event: std::mem::transmute(sym("XNextEvent")),
                x_close_display: std::mem::transmute(sym("XCloseDisplay")),
            })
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

    fn mapping_status(&self) -> (bool, Vec<u8>) {
        unsafe {
            let mut count: c_int = 0;
            let syms = (self.x_get_keyboard_mapping)(self.dpy, F23_KEYCODE, 1, &mut count);
            let sym_ok = if !syms.is_null() && count >= 2 {
                let s0 = *syms;
                let s1 = *syms.add(1);
                s0 == self.f23_keysym && s1 == self.f23_keysym
            } else {
                false
            };
            if !syms.is_null() {
                (self.x_free)(syms as *mut c_void);
            }

            let map = (self.x_get_modifier_mapping)(self.dpy);
            if map.is_null() {
                return (false, Vec::new());
            }
            let width = (*map).max_keypermod as usize;
            let total = width * 8;
            let slice = std::slice::from_raw_parts((*map).modifiermap, total);
            let mut mods = Vec::new();
            for &kc in slice {
                if kc != 0 && !mods.contains(&kc) {
                    mods.push(kc);
                }
            }
            let mod3_slice = &slice[5 * width..6 * width];
            let in_mod3 = mod3_slice.contains(&F23_KEYCODE);
            (self.x_free_modifiermap)(map);
            (sym_ok && in_mod3, mods)
        }
    }

    fn repair_mapping(&self) -> DomainResult<bool> {
        let (ready, mods) = self.mapping_status();
        if ready {
            return Ok(true);
        }
        let bits = self.down_keys();
        if Self::is_down(&bits, F23_KEYCODE) || mods.iter().any(|&m| Self::is_down(&bits, m)) {
            return Ok(false);
        }
        let out = Command::new("xmodmap")
            .args([
                "-e",
                "keycode 201 = F23 F23 F23 F23",
                "-e",
                "add mod3 = F23",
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
                "pemetaan Copilot belum sesuai setelah diperbaiki".into(),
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
            }
            if !self.lib.is_null() {
                dlclose(self.lib);
            }
        }
    }
}

pub fn run_copilot_mode_watch(args: &[String]) -> DomainResult<String> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => {
            return Ok(
                "copilot-mode-watch [--setup|--available|--verify]\n\
                 Pengendali internal Copilot (native Rust X11/XKB). Shortcut: helpme.\n"
                    .into(),
            );
        }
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
    if !try_lock_nonblocking(&lock_file) {
        return Ok("WATCHER=ALREADY_RUNNING\n".into());
    }

    let keys = X11CopilotHandle::open()?;
    let mut mapping_dirty = !keys.repair_mapping()?;
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("blueprint"));
    let (tx, rx) = mpsc::sync_channel::<&'static str>(8);

    let worker_exe = exe.clone();
    thread::spawn(move || {
        while let Ok(job) = rx.recv() {
            if job == "launcher" {
                let _ = Command::new("alacritty")
                    .args([
                        "--class",
                        "Alacritty,blueprint-ai-launcher",
                        "--title",
                        "blueprint-ai-launcher",
                        "-o",
                        "window.startup_mode=\"Fullscreen\"",
                        "-e",
                        &worker_exe.to_string_lossy(),
                        "ai-launcher",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
                println!("AI_PICKER=STARTED");
            } else {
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
                let msg = if ok { label } else { "PC gagal berganti" };
                let _ = Command::new("notify-send")
                    .args(["-a", "PC mode", "-t", "2000", msg])
                    .status();
                println!("TOGGLE={} {label}", if ok { "PASS" } else { "FAIL" });
            }
        }
    });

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

pub fn run_kbd_osd_watch(args: &[String]) -> DomainResult<String> {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        return Ok(
            "zenbook-kbd-osd-watch\n\
             Watcher internal perubahan LED keyboard firmware untuk OSD (native Rust).\n"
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
    if !try_lock_nonblocking(&lock_file) {
        return Ok(String::new());
    }

    let mut previous = fs::read_to_string(&led_path)
        .map_err(|e| DomainError::Io(format!("unreadable keyboard LED {led_path}: {e}")))?
        .trim()
        .to_string();
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("blueprint"));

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

pub fn run_openbox_session_start() -> DomainResult<i32> {
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("blueprint"));
    let _ = Command::new(&exe).args(["ds", "on"]).status();
    let status = Command::new("/usr/bin/openbox-session")
        .status()
        .map_err(|e| DomainError::Io(format!("openbox-session failed: {e}")))?;
    let _ = Command::new(&exe).args(["ds", "off"]).status();
    Ok(status.code().unwrap_or(0))
}

pub fn run_mypc_watch() -> DomainResult<i32> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let sync_bin = home.join(".local/bin/mypc-sync");
    let out = Command::new(&sync_bin)
        .arg("watch-paths")
        .output()
        .map_err(|e| DomainError::Io(format!("mypc-sync watch-paths: {e}")))?;
    if !out.status.success() {
        return Err(DomainError::CommandFailed {
            program: "mypc-sync watch-paths".into(),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    let paths: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    if paths.is_empty() {
        return Err(DomainError::NotFound("mypc-sync watch-paths empty".into()));
    }
    let mut cmd = Command::new("inotifywait");
    cmd.args([
        "--monitor",
        "--recursive",
        "--quiet",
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
        last_trigger = Instant::now();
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
    }
    let _ = child.wait();
    Ok(0)
}

pub fn run_emoji(args: &[String]) -> DomainResult<i32> {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        println!(
            "emoji-sticky / emoji-picker\n\
             Pilih emoji dengan rofimoji (panah + Enter; Esc menutup).\n"
        );
        return Ok(0);
    }
    let status = Command::new("rofimoji")
        .args([
            "--selector",
            "rofi",
            "--action",
            "type",
            "copy",
            "--clipboarder",
            "xclip",
            "--typer",
            "xdotool",
        ])
        .status()
        .map_err(|e| DomainError::Io(format!("rofimoji failed: {e}")))?;
    Ok(status.code().unwrap_or(0))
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
