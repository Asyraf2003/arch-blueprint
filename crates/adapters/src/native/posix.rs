use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use blueprint_domain::{DomainError, DomainResult};

const SIGTERM: c_int = 15;
const RTLD_LAZY: c_int = 1;
const TCSANOW: c_int = 0;
const ISIG: c_uint = 0x0000_0001;
const ICANON: c_uint = 0x0000_0002;
const ECHO: c_uint = 0x0000_0008;
const VTIME_IDX: usize = 5;
const VMIN_IDX: usize = 6;
const POLLIN: i16 = 0x0001;

#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
    c_iflag: c_uint,
    c_oflag: c_uint,
    c_cflag: c_uint,
    c_lflag: c_uint,
    c_line: u8,
    c_cc: [u8; 32],
    c_ispeed: c_uint,
    c_ospeed: c_uint,
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

#[repr(C)]
struct Tm {
    tm_sec: c_int,
    tm_min: c_int,
    tm_hour: c_int,
    tm_mday: c_int,
    tm_mon: c_int,
    tm_year: c_int,
    tm_wday: c_int,
    tm_yday: c_int,
    tm_isdst: c_int,
    tm_gmtoff: c_long,
    tm_zone: *const c_char,
}

// Compile-time ABI sanity checks for Linux x86_64 glibc structs.
const _: () = assert!(std::mem::size_of::<Termios>() == 60);
const _: () = assert!(std::mem::size_of::<Tm>() == 56);

extern "C" {
    fn getuid() -> c_uint;
    fn geteuid() -> c_uint;
    fn umask(mask: c_uint) -> c_uint;
    fn flock(fd: c_int, operation: c_int) -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn localtime_r(timep: *const c_long, result: *mut Tm) -> *mut Tm;
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
    fn tcgetattr(fd: c_int, termios_p: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, optional_actions: c_int, termios_p: *const Termios) -> c_int;
    fn isatty(fd: c_int) -> c_int;
    fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
}

const LOCK_EX: c_int = 2;
const LOCK_NB: c_int = 4;
const LOCK_UN: c_int = 8;

/// RAII non-blocking exclusive `flock` guard.
pub struct FileLockGuard {
    file: std::fs::File,
}

impl FileLockGuard {
    pub fn try_acquire(path: &Path) -> Option<Self> {
        use std::os::unix::io::AsRawFd;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()?;
        let ok = unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) == 0 };
        if ok {
            Some(Self { file })
        } else {
            None
        }
    }

    pub fn acquire_blocking(path: &Path) -> DomainResult<Self> {
        use std::os::unix::io::AsRawFd;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| DomainError::Io(format!("open lock {}: {e}", path.display())))?;
        let ok = unsafe { flock(file.as_raw_fd(), LOCK_EX) == 0 };
        if ok {
            Ok(Self { file })
        } else {
            Err(DomainError::Io(format!("flock {}: {}", path.display(), io::Error::last_os_error())))
        }
    }
}

impl Drop for FileLockGuard {
    fn drop(&mut self) {
        use std::os::unix::io::AsRawFd;
        unsafe {
            flock(self.file.as_raw_fd(), LOCK_UN);
        }
    }
}

/// RAII dynamic library handle with null-checked symbol resolution and automatic `dlclose`.
pub struct DlLib {
    handle: *mut c_void,
    name: String,
}

impl DlLib {
    pub fn open(name: &str) -> DomainResult<Self> {
        let c_name = CString::new(name)
            .map_err(|_| DomainError::InvalidArgument(format!("invalid library name `{name}`")))?;
        let handle = unsafe { dlopen(c_name.as_ptr(), RTLD_LAZY) };
        if handle.is_null() {
            return Err(DomainError::Unsupported(format!(
                "{name} tidak tersedia."
            )));
        }
        Ok(Self {
            handle,
            name: name.to_string(),
        })
    }

    /// Resolve a C function symbol with mandatory null-pointer validation before casting.
    ///
    /// # Safety
    /// Caller must supply the exact C ABI function pointer type `T` for `symbol`.
    pub unsafe fn symbol<T: Copy>(&self, symbol: &str) -> DomainResult<T> {
        if std::mem::size_of::<T>() != std::mem::size_of::<*mut c_void>() {
            return Err(DomainError::Unsupported(format!(
                "ukuran tipe simbol `{symbol}` tidak sesuai pointer FFI"
            )));
        }
        let c_sym = CString::new(symbol).map_err(|_| {
            DomainError::InvalidArgument(format!("invalid symbol name `{symbol}`"))
        })?;
        let ptr = dlsym(self.handle, c_sym.as_ptr());
        if ptr.is_null() {
            return Err(DomainError::Unsupported(format!(
                "simbol `{symbol}` tidak ditemukan di {}",
                self.name
            )));
        }
        Ok(std::mem::transmute_copy::<*mut c_void, T>(&ptr))
    }
}

impl Drop for DlLib {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                dlclose(self.handle);
            }
        }
    }
}

/// RAII raw-terminal guard that disables `ICANON | ECHO | ISIG` and guarantees restoration
/// both on normal completion (with error checking) and on early return / panic unwind.
struct RawTerminalGuard {
    fd: c_int,
    original: Termios,
    hide_cursor: bool,
    restored: bool,
}

impl RawTerminalGuard {
    fn enter(fd: c_int, hide_cursor: bool) -> DomainResult<Self> {
        let mut original = Termios {
            c_iflag: 0,
            c_oflag: 0,
            c_cflag: 0,
            c_lflag: 0,
            c_line: 0,
            c_cc: [0; 32],
            c_ispeed: 0,
            c_ospeed: 0,
        };
        if unsafe { tcgetattr(fd, &mut original) } != 0 {
            return Err(DomainError::Io(format!(
                "tcgetattr failed on fd {fd}: {}",
                io::Error::last_os_error()
            )));
        }
        let mut raw = original;
        raw.c_lflag &= !(ICANON | ECHO | ISIG);
        raw.c_cc[VMIN_IDX] = 1;
        raw.c_cc[VTIME_IDX] = 0;
        if unsafe { tcsetattr(fd, TCSANOW, &raw) } != 0 {
            return Err(DomainError::Io(format!(
                "tcsetattr failed on fd {fd}: {}",
                io::Error::last_os_error()
            )));
        }
        if hide_cursor {
            let mut stdout = io::stdout();
            let _ = write!(stdout, "\x1b[?25l");
            let _ = stdout.flush();
        }
        Ok(Self {
            fd,
            original,
            hide_cursor,
            restored: false,
        })
    }

    fn restore(mut self) -> DomainResult<()> {
        if self.hide_cursor {
            let mut stdout = io::stdout();
            let _ = write!(stdout, "\x1b[?25h\x1b[H\x1b[2J");
            let _ = stdout.flush();
        }
        self.restored = true;
        if unsafe { tcsetattr(self.fd, TCSANOW, &self.original) } != 0 {
            return Err(DomainError::Io(format!(
                "tcsetattr restore failed on fd {}: {}",
                self.fd,
                io::Error::last_os_error()
            )));
        }
        Ok(())
    }
}

impl Drop for RawTerminalGuard {
    fn drop(&mut self) {
        if self.restored {
            return;
        }
        if self.hide_cursor {
            let mut stdout = io::stdout();
            let _ = write!(stdout, "\x1b[?25h\x1b[H\x1b[2J");
            let _ = stdout.flush();
        }
        unsafe {
            tcsetattr(self.fd, TCSANOW, &self.original);
        }
        self.restored = true;
    }
}

pub(crate) fn wait_fd_readable(fd: c_int, timeout_ms: c_int) -> bool {
    let mut pfd = PollFd {
        fd,
        events: POLLIN,
        revents: 0,
    };
    let rc = unsafe { poll(&mut pfd, 1, timeout_ms) };
    rc > 0 && (pfd.revents & POLLIN) != 0
}

pub fn current_uid() -> u32 {
    unsafe { getuid() }
}

pub fn current_euid() -> u32 {
    unsafe { geteuid() }
}

pub fn set_umask(mask: u32) -> u32 {
    unsafe { umask(mask) }
}

/// Returns local calendar date (`YYYY-MM-DD`) and local timestamp (`YYYY-MM-DD HH:MM:SS`)
/// using glibc `localtime_r` (no external subprocess).
pub fn local_date_and_timestamp(unix_secs: i64) -> (String, String) {
    let t = unix_secs as c_long;
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 70,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    let ptr = unsafe { localtime_r(&t, &mut tm) };
    if ptr.is_null() {
        return ("1970-01-01".into(), "1970-01-01 00:00:00".into());
    }
    let y = tm.tm_year + 1900;
    let mo = tm.tm_mon + 1;
    let d = tm.tm_mday;
    let h = tm.tm_hour;
    let mi = tm.tm_min;
    let s = tm.tm_sec;
    (
        format!("{y:04}-{mo:02}-{d:02}"),
        format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}"),
    )
}

pub fn is_tty_stdin_stdout() -> bool {
    unsafe { isatty(0) == 1 && isatty(1) == 1 }
}

pub fn send_sigterm(pid: i32) -> DomainResult<()> {
    let rc = unsafe { kill(pid, SIGTERM) };
    if rc == 0 {
        Ok(())
    } else {
        Err(DomainError::Io(format!("SIGTERM to pid {pid} failed")))
    }
}

pub fn send_sigusr1(pid: i32) -> DomainResult<()> {
    const SIGUSR1: c_int = 10;
    let rc = unsafe { kill(pid, SIGUSR1) };
    if rc == 0 {
        Ok(())
    } else {
        Err(DomainError::Io(format!("SIGUSR1 to pid {pid} failed")))
    }
}

pub fn random_hex_16() -> DomainResult<String> {
    let mut f = fs::File::open("/dev/urandom")
        .map_err(|e| DomainError::Io(format!("open /dev/urandom: {e}")))?;
    let mut buf = [0u8; 16];
    f.read_exact(&mut buf)
        .map_err(|e| DomainError::Io(format!("read /dev/urandom: {e}")))?;
    let mut out = String::with_capacity(32);
    for b in buf {
        out.push_str(&format!("{b:02x}"));
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcIdentity {
    pub pid: i32,
    pub start_time: String,
    pub cmdline: Vec<String>,
}

pub fn read_proc_identity(pid: i32) -> Option<ProcIdentity> {
    if pid <= 0 {
        return None;
    }
    let root = Path::new("/proc").join(pid.to_string());
    let meta = fs::metadata(&root).ok()?;
    if meta.uid() != current_uid() {
        return None;
    }
    let stat = fs::read_to_string(root.join("stat")).ok()?;
    let after_comm = stat.rsplit_once(')')?.1;
    let fields: Vec<&str> = after_comm.split_whitespace().collect();
    if fields.len() < 20 || fields[0] == "Z" {
        return None;
    }
    let cmd_bytes = fs::read(root.join("cmdline")).ok()?;
    let cmdline: Vec<String> = cmd_bytes
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect();
    Some(ProcIdentity {
        pid,
        start_time: fields[19].to_string(),
        cmdline,
    })
}

pub fn x11_server_identity(display: &str) -> DomainResult<(String, i32, String)> {
    let stripped = display.strip_prefix(':').ok_or_else(|| {
        DomainError::Unsupported("perlu sesi X11 lokal yang aktif (DISPLAY=:N).".into())
    })?;
    let num_str = stripped.split('.').next().unwrap_or("");
    if num_str.is_empty() || !num_str.chars().all(|c| c.is_ascii_digit()) {
        return Err(DomainError::Unsupported(
            "perlu sesi X11 lokal yang aktif (DISPLAY=:N).".into(),
        ));
    }
    let lock_path = format!("/tmp/.X{num_str}-lock");
    let pid_str = fs::read_to_string(&lock_path)
        .map_err(|_| DomainError::Unsupported("identitas server X11 tidak terbaca.".into()))?;
    let pid = pid_str
        .trim()
        .parse::<i32>()
        .map_err(|_| DomainError::Unsupported("PID X11 tidak valid.".into()))?;
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"))
        .map_err(|_| DomainError::Unsupported("proses X11 tidak terbaca.".into()))?;
    let after = stat
        .rsplit_once(')')
        .map(|(_, r)| r)
        .ok_or_else(|| DomainError::Unsupported("stat X11 tidak valid.".into()))?;
    let fields: Vec<&str> = after.split_whitespace().collect();
    if fields.len() < 20 || fields[0] == "Z" {
        return Err(DomainError::Unsupported("proses X11 tidak aktif.".into()));
    }
    let boot_id = fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_default()
        .trim()
        .to_string();
    Ok((format!("{boot_id}:{pid}:{}", fields[19]), pid, fields[19].to_string()))
}

/// Pure-Rust SHA-256 (FIPS 180-4) with zero external crate dependencies.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

/// Raw-terminal masked password reader (`*` echo, backspace, Ctrl-C/Esc cancel).
pub fn read_masked_password(prompt: &str) -> DomainResult<Option<String>> {
    let mut stderr = io::stderr();
    write!(stderr, "{prompt}").map_err(|e| DomainError::Io(e.to_string()))?;
    let _ = stderr.flush();

    let guard = RawTerminalGuard::enter(0, false)?;

    let mut stdin = io::stdin();
    let mut buf = String::new();
    let mut byte = [0u8; 1];
    let result = loop {
        match stdin.read(&mut byte) {
            Ok(0) => break Ok(None),
            Ok(_) => match byte[0] {
                b'\r' | b'\n' => {
                    let _ = writeln!(stderr);
                    break Ok(Some(buf));
                }
                3 | 4 | 27 => {
                    let _ = writeln!(stderr);
                    break Ok(None);
                }
                8 | 127 => {
                    if buf.pop().is_some() {
                        let _ = write!(stderr, "\x08 \x08");
                        let _ = stderr.flush();
                    }
                }
                c if (32..=126).contains(&c) => {
                    buf.push(c as char);
                    let _ = write!(stderr, "*");
                    let _ = stderr.flush();
                }
                _ => {}
            },
            Err(e) => break Err(DomainError::Io(e.to_string())),
        }
    };

    let restore_res = guard.restore();
    match (result, restore_res) {
        (Ok(val), Ok(())) => Ok(val),
        (Err(err), _) => Err(err),
        (Ok(_), Err(rb_err)) => Err(rb_err),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuiKey {
    Up,
    Down,
    Enter,
    Escape,
    Other,
}

/// Interactive raw-terminal single-list selector (arrows/j/k + Enter, Esc cancels).
pub fn run_terminal_menu(title: &str, items: &[(String, bool)]) -> DomainResult<Option<usize>> {
    if !is_tty_stdin_stdout() {
        return Err(DomainError::Unsupported(
            "Gunakan menu lewat terminal atau --check".into(),
        ));
    }
    let guard = RawTerminalGuard::enter(0, true)?;

    let mut stdout = io::stdout();
    let mut idx = 0usize;
    let mut stdin = io::stdin();

    let selection = loop {
        let _ = write!(stdout, "\x1b[H\x1b[2J{title}\r\n\r\n");
        for (i, (label, ready)) in items.iter().enumerate() {
            let suffix = if *ready { "" } else { " [not installed]" };
            if i == idx {
                let _ = write!(stdout, "\x1b[7m> {label}{suffix}\x1b[0m\r\n");
            } else {
                let _ = write!(stdout, "  {label}{suffix}\r\n");
            }
        }
        let _ = stdout.flush();

        let key = read_tui_key(&mut stdin);
        match key {
            TuiKey::Up => {
                idx = if idx == 0 {
                    items.len().saturating_sub(1)
                } else {
                    idx - 1
                };
            }
            TuiKey::Down => {
                if !items.is_empty() {
                    idx = (idx + 1) % items.len();
                }
            }
            TuiKey::Enter => break Some(idx),
            TuiKey::Escape => break None,
            TuiKey::Other => {}
        }
    };

    guard.restore()?;
    Ok(selection)
}

fn read_tui_key(stdin: &mut io::Stdin) -> TuiKey {
    let mut b = [0u8; 1];
    if stdin.read(&mut b).unwrap_or(0) == 0 {
        return TuiKey::Escape;
    }
    match b[0] {
        b'k' | b'K' => TuiKey::Up,
        b'j' | b'J' => TuiKey::Down,
        b'\r' | b'\n' => TuiKey::Enter,
        3 | 4 => TuiKey::Escape,
        27 => {
            // Standalone Escape produces no follow-up bytes; poll briefly to distinguish CSI arrows.
            if !wait_fd_readable(0, 25) {
                return TuiKey::Escape;
            }
            let mut seq = [0u8; 2];
            if stdin.read(&mut seq[0..1]).unwrap_or(0) == 1
                && seq[0] == b'['
                && wait_fd_readable(0, 25)
                && stdin.read(&mut seq[1..2]).unwrap_or(0) == 1
            {
                return match seq[1] {
                    b'A' => TuiKey::Up,
                    b'B' => TuiKey::Down,
                    _ => TuiKey::Other,
                };
            }
            TuiKey::Escape
        }
        _ => TuiKey::Other,
    }
}

struct X11DisplayGuard {
    dpy: *mut c_void,
    close_fn: unsafe extern "C" fn(*mut c_void) -> c_int,
}

impl Drop for X11DisplayGuard {
    fn drop(&mut self) {
        if !self.dpy.is_null() {
            unsafe {
                (self.close_fn)(self.dpy);
            }
        }
    }
}

/// Pure-Rust runtime `dlopen` wrapper for RandR CTM property (`baca` grayscale mode).
pub fn randr_ctm_read_or_write(output_xid: u64, write_words: Option<[u32; 18]>) -> DomainResult<[u32; 18]> {
    let x11 = DlLib::open("libX11.so.6")?;
    let xrr = DlLib::open("libXrandr.so.2")?;

    type OpenDisplayFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type CloseDisplayFn = unsafe extern "C" fn(*mut c_void) -> c_int;
    type InternAtomFn = unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong;
    type SyncFn = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type FreeFn = unsafe extern "C" fn(*mut c_void) -> c_int;
    type GetPropFn = unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_ulong,
        i64,
        i64,
        c_int,
        c_int,
        c_ulong,
        *mut c_ulong,
        *mut c_int,
        *mut c_ulong,
        *mut c_ulong,
        *mut *mut c_void,
    ) -> c_int;
    type ChangePropFn = unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_ulong,
        c_ulong,
        c_int,
        c_int,
        *const u8,
        c_int,
    );

    unsafe {
        let x_open: OpenDisplayFn = x11.symbol("XOpenDisplay")?;
        let x_close: CloseDisplayFn = x11.symbol("XCloseDisplay")?;
        let x_atom: InternAtomFn = x11.symbol("XInternAtom")?;
        let x_sync: SyncFn = x11.symbol("XSync")?;
        let x_free: FreeFn = x11.symbol("XFree")?;
        let xrr_get: GetPropFn = xrr.symbol("XRRGetOutputProperty")?;
        let xrr_set: ChangePropFn = xrr.symbol("XRRChangeOutputProperty")?;

        let raw_dpy = x_open(std::ptr::null());
        if raw_dpy.is_null() {
            return Err(DomainError::Unsupported("X11 tidak dapat dibuka.".into()));
        }
        // Dropped before `x11` and `xrr` (reverse declaration order).
        let dpy_guard = X11DisplayGuard {
            dpy: raw_dpy,
            close_fn: x_close,
        };

        let ctm_name = CString::new("CTM").map_err(|_| DomainError::Io("invalid CTM string".into()))?;
        let atom = x_atom(dpy_guard.dpy, ctm_name.as_ptr(), 1);
        if atom == 0 {
            return Err(DomainError::Unsupported(
                "property CTM tidak tersedia.".into(),
            ));
        }

        if let Some(words) = write_words {
            let mut raw = [0 as c_ulong; 18];
            for (i, w) in words.iter().enumerate() {
                raw[i] = *w as c_ulong;
            }
            xrr_set(
                dpy_guard.dpy,
                output_xid as c_ulong,
                atom,
                19, // XA_INTEGER
                32,
                0, // PropModeReplace
                raw.as_ptr() as *const u8,
                18,
            );
            x_sync(dpy_guard.dpy, 0);
        }

        let mut actual: c_ulong = 0;
        let mut fmt: c_int = 0;
        let mut count: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut data: *mut c_void = std::ptr::null_mut();

        let rc = xrr_get(
            dpy_guard.dpy,
            output_xid as c_ulong,
            atom,
            0,
            64,
            0,
            0,
            0,
            &mut actual,
            &mut fmt,
            &mut count,
            &mut after,
            &mut data,
        );
        x_sync(dpy_guard.dpy, 0);

        let result = if rc != 0 || actual != 19 || fmt != 32 || count != 18 || after != 0 || data.is_null() {
            Err(DomainError::Unsupported(
                "CTM perlu INTEGER32/18 word; interface tidak cocok atau tidak tersedia.".into(),
            ))
        } else {
            let slice = std::slice::from_raw_parts(data as *const c_ulong, 18);
            let mut out = [0u32; 18];
            for (i, v) in slice.iter().enumerate() {
                out[i] = (*v & 0xffff_ffff) as u32;
            }
            Ok(out)
        };

        if !data.is_null() {
            x_free(data);
        }
        result
    }
}
