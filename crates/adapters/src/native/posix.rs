use std::env;
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use blueprint_domain::{DomainError, DomainResult};

const SIGHUP: c_int = 1;
const SIGINT: c_int = 2;
const SIGKILL: c_int = 9;
const SIGTERM: c_int = 15;
const CLOCK_BOOTTIME: c_int = 7;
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

#[repr(C)]
struct Timespec {
    tv_sec: c_long,
    tv_nsec: c_long,
}

// Compile-time ABI sanity checks for Linux x86_64 glibc structs.
const _: () = assert!(std::mem::size_of::<Termios>() == 60);
const _: () = assert!(std::mem::size_of::<Tm>() == 56);
const _: () = assert!(std::mem::size_of::<Timespec>() == 16);

extern "C" {
    fn getuid() -> c_uint;
    fn geteuid() -> c_uint;
    fn getppid() -> c_int;
    fn setsid() -> c_int;
    fn umask(mask: c_uint) -> c_uint;
    fn flock(fd: c_int, operation: c_int) -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn clock_gettime(clk_id: c_int, tp: *mut Timespec) -> c_int;
    fn localtime_r(timep: *const c_long, result: *mut Tm) -> *mut Tm;
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
    fn tcgetattr(fd: c_int, termios_p: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, optional_actions: c_int, termios_p: *const Termios) -> c_int;
    fn isatty(fd: c_int) -> c_int;
    fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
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
    clear_on_exit: bool,
    restored: bool,
}

impl RawTerminalGuard {
    fn enter(fd: c_int, hide_cursor: bool, clear_on_exit: bool) -> DomainResult<Self> {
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
            clear_on_exit,
            restored: false,
        })
    }

    fn emit_exit_sequences(&self) {
        if self.hide_cursor || self.clear_on_exit {
            let mut stdout = io::stdout();
            if self.hide_cursor {
                let _ = write!(stdout, "\x1b[?25h");
            }
            if self.clear_on_exit {
                let _ = write!(stdout, "\x1b[H\x1b[2J");
            }
            let _ = stdout.flush();
        }
    }

    fn restore(mut self) -> DomainResult<()> {
        self.emit_exit_sequences();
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
        self.emit_exit_sequences();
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

pub fn send_sigkill(pid: i32) -> DomainResult<()> {
    let rc = unsafe { kill(pid, SIGKILL) };
    if rc == 0 {
        Ok(())
    } else {
        Err(DomainError::Io(format!("SIGKILL to pid {pid} failed")))
    }
}

pub fn parent_pid() -> i32 {
    unsafe { getppid() }
}

/// Returns the canonical installed `~/.local/bin/blueprint` binary when present, falling back
/// to `env::current_exe()`. Long-lived daemons (such as `blueprint-copilot.service`) must use
/// this so an atomic `blueprint install` update never turns their exec target into `(deleted)`.
pub fn stable_blueprint_exe() -> PathBuf {
    env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local/bin/blueprint"))
        .filter(|p| p.is_file())
        .or_else(|| env::current_exe().ok())
        .unwrap_or_else(|| PathBuf::from("blueprint"))
}

/// Expands a leading `~/` against `$HOME` when present.
pub fn expand_tilde_path(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("~/") {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home).join(rest).to_string_lossy().into_owned();
        }
    }
    raw.to_string()
}

/// Spawns a child process in a brand-new POSIX session (`setsid()`) with `/dev/null` stdio so
/// closing the parent terminal/PTY never sends `SIGHUP` to the launched application.
pub fn spawn_detached_child(
    program: &str,
    args: &[&str],
    extra_env: &[(&str, &str)],
) -> DomainResult<Child> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    // SAFETY: `setsid()` is async-signal-safe (POSIX.1-2008) and creates a new session with no
    // controlling terminal immediately after `fork()` and before `execve()`.
    unsafe {
        cmd.pre_exec(|| {
            if setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    cmd.spawn()
        .map_err(|e| DomainError::Io(format!("failed to spawn detached `{program}`: {e}")))
}

/// Spawns a detached (`setsid()`, `/dev/null` stdio) child process and returns its PID.
pub fn spawn_detached(
    program: &str,
    args: &[&str],
    extra_env: &[(&str, &str)],
) -> DomainResult<u32> {
    spawn_detached_child(program, args, extra_env).map(|child| child.id())
}

static SCOPED_LAUNCH_SEQ: AtomicU64 = AtomicU64::new(0);

fn systemd_user_bus_available() -> bool {
    if env::var_os("DBUS_SESSION_BUS_ADDRESS")
        .is_some_and(|v| !v.is_empty())
    {
        return true;
    }
    let bus = format!("/run/user/{}/bus", current_uid());
    Path::new(&bus).exists()
}

/// Spawns a GUI application detached (`setsid()`, `/dev/null` stdio) inside its own transient
/// `systemd --user` scope and per-app slice when a user systemd bus is active. Falls back
/// cleanly to direct detached launch if already inside an app lifecycle scope or headless.
pub fn spawn_scoped_detached(scope: &str, cmd: &[String]) -> DomainResult<u32> {
    spawn_scoped_detached_env(scope, cmd, &[])
}

/// Variant of `spawn_scoped_detached` that forwards extra environment variables into the
/// launched scoped GUI process (used by AI profile isolation).
pub fn spawn_scoped_detached_env(
    scope: &str,
    cmd: &[String],
    extra_env: &[(&str, &str)],
) -> DomainResult<u32> {
    if cmd.is_empty() {
        return Err(DomainError::InvalidArgument(
            "app-lifecycle: missing command".into(),
        ));
    }
    let expanded_prog = expand_tilde_path(&cmd[0]);
    let mut owned_args = Vec::with_capacity(cmd.len());
    owned_args.push(expanded_prog);
    owned_args.extend(cmd[1..].iter().cloned());

    let mut env_pairs: Vec<(&str, &str)> = Vec::with_capacity(extra_env.len() + 1);
    env_pairs.push(("APP_LIFECYCLE_ACTIVE", "1"));
    env_pairs.extend_from_slice(extra_env);

    let use_systemd = env::var_os("APP_LIFECYCLE_ACTIVE").is_none()
        && systemd_user_bus_available()
        && Path::new("/usr/bin/systemd-run").is_file();

    if use_systemd {
        let clean_scope = blueprint_domain::ai::sanitize_lifecycle_scope(scope);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let pid = std::process::id();
        let seq = SCOPED_LAUNCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let slice = format!("app-blueprint-{clean_scope}.slice");
        let unit = format!("blueprint-app-{clean_scope}-{ts}-{pid}-{seq}.scope");

        let mut sd_args = Vec::with_capacity(owned_args.len() + 8);
        sd_args.extend([
            "--user",
            "--scope",
            "--collect",
            "--slice",
            slice.as_str(),
            "--unit",
            unit.as_str(),
            "--",
        ]);
        for part in &owned_args {
            sd_args.push(part.as_str());
        }
        if let Ok(child_pid) = spawn_detached("/usr/bin/systemd-run", &sd_args, &env_pairs) {
            return Ok(child_pid);
        }
    }

    let direct_args: Vec<&str> = owned_args[1..].iter().map(String::as_str).collect();
    spawn_detached(&owned_args[0], &direct_args, &env_pairs)
}

pub fn boottime_secs() -> f64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if unsafe { clock_gettime(CLOCK_BOOTTIME, &mut ts) } == 0 {
        ts.tv_sec as f64 + (ts.tv_nsec as f64 / 1_000_000_000.0)
    } else {
        unix_now_secs()
    }
}

pub fn boottime_nanos() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if unsafe { clock_gettime(CLOCK_BOOTTIME, &mut ts) } == 0 && ts.tv_sec >= 0 && ts.tv_nsec >= 0 {
        (ts.tv_sec as u64)
            .saturating_mul(1_000_000_000)
            .saturating_add(ts.tv_nsec as u64)
    } else {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
    }
}

pub fn unix_now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_stop_signal(_sig: c_int) {
    STOP_REQUESTED.store(true, Ordering::SeqCst);
}

pub fn install_stop_signals() -> &'static AtomicBool {
    STOP_REQUESTED.store(false, Ordering::SeqCst);
    unsafe {
        signal(SIGTERM, on_stop_signal);
        signal(SIGINT, on_stop_signal);
        signal(SIGHUP, on_stop_signal);
    }
    &STOP_REQUESTED
}

/// Ensures `path` and every ancestor is non-symlinked, owned by current user, and mode 0700.
pub fn ensure_private_dir(path: &Path) -> DomainResult<()> {
    for ancestor in path.ancestors() {
        if ancestor.as_os_str().is_empty() {
            continue;
        }
        if let Ok(meta) = fs::symlink_metadata(ancestor) {
            if meta.file_type().is_symlink() {
                return Err(DomainError::Unsupported(format!(
                    "direktori berupa symlink: {}",
                    ancestor.display()
                )));
            }
        }
    }
    fs::create_dir_all(path)
        .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", path.display())))?;
    let meta = fs::symlink_metadata(path)
        .map_err(|e| DomainError::Io(format!("stat {}: {e}", path.display())))?;
    if meta.file_type().is_symlink() {
        return Err(DomainError::Unsupported(format!(
            "direktori berupa symlink: {}",
            path.display()
        )));
    }
    if meta.uid() != current_uid() {
        return Err(DomainError::Unsupported(format!(
            "direktori bukan milik pengguna: {}",
            path.display()
        )));
    }
    if (meta.mode() & 0o077) != 0 {
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
            .map_err(|e| DomainError::Io(format!("chmod 0700 {}: {e}", path.display())))?;
    }
    Ok(())
}

/// Refuses symlink targets and atomically writes `data` with permissions `mode` and fsync.
pub fn atomic_write_private(path: &Path, data: &[u8], mode: u32) -> DomainResult<()> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(DomainError::Unsupported(format!(
                "file berupa symlink: {}",
                path.display()
            )));
        }
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("state");
    let suffix = random_hex_16().unwrap_or_else(|_| format!("{}", std::process::id()));
    let tmp = path.with_file_name(format!(".{name}.{suffix}.tmp"));
    let write_res = (|| -> DomainResult<()> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| DomainError::Io(format!("create {}: {e}", tmp.display())))?;
        f.set_permissions(fs::Permissions::from_mode(mode))
            .map_err(|e| DomainError::Io(format!("chmod {}: {e}", tmp.display())))?;
        f.write_all(data)
            .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
        f.sync_all()
            .map_err(|e| DomainError::Io(format!("fsync {}: {e}", tmp.display())))?;
        fs::rename(&tmp, path)
            .map_err(|e| DomainError::Io(format!("rename {} -> {}: {e}", tmp.display(), path.display())))?;
        Ok(())
    })();
    if write_res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_res
}

/// Checks X11 `_NET_WM_CM_S0` selection owner via runtime `dlopen(libX11.so.6)`.
pub fn x11_compositor_owner() -> DomainResult<u64> {
    let x11 = DlLib::open("libX11.so.6")?;
    type OpenDisplayFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type CloseDisplayFn = unsafe extern "C" fn(*mut c_void) -> c_int;
    type InternAtomFn = unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong;
    type GetSelOwnerFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_ulong;

    unsafe {
        let x_open: OpenDisplayFn = x11.symbol("XOpenDisplay")?;
        let x_close: CloseDisplayFn = x11.symbol("XCloseDisplay")?;
        let x_atom: InternAtomFn = x11.symbol("XInternAtom")?;
        let x_owner: GetSelOwnerFn = x11.symbol("XGetSelectionOwner")?;

        let raw_dpy = x_open(std::ptr::null());
        if raw_dpy.is_null() {
            return Err(DomainError::Unsupported("X11 tidak dapat dibuka.".into()));
        }
        let dpy_guard = X11DisplayGuard {
            dpy: raw_dpy,
            close_fn: x_close,
        };
        let atom_name =
            CString::new("_NET_WM_CM_S0").map_err(|_| DomainError::Io("invalid atom".into()))?;
        let atom = x_atom(dpy_guard.dpy, atom_name.as_ptr(), 0);
        Ok(x_owner(dpy_guard.dpy, atom) as u64)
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

/// Active graphical session descriptor (native Wayland or local X11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphicalSession {
    Wayland {
        wayland_display: String,
        display: Option<String>,
        xauthority: Option<String>,
    },
    X11 {
        display: String,
        xauthority: Option<String>,
    },
}

impl GraphicalSession {
    pub fn apply_env(&self, cmd: &mut Command) {
        match self {
            Self::Wayland {
                wayland_display,
                display,
                xauthority,
            } => {
                cmd.env("WAYLAND_DISPLAY", wayland_display);
                cmd.env("XDG_SESSION_TYPE", "wayland");
                if let Some(d) = display {
                    cmd.env("DISPLAY", d);
                }
                if let Some(xa) = xauthority {
                    cmd.env("XAUTHORITY", xa);
                }
            }
            Self::X11 {
                display,
                xauthority,
            } => {
                cmd.env("DISPLAY", display);
                cmd.env("XDG_SESSION_TYPE", "x11");
                if let Some(xa) = xauthority {
                    cmd.env("XAUTHORITY", xa);
                }
            }
        }
    }

    pub fn env_pairs(&self) -> Vec<String> {
        let mut out = Vec::new();
        match self {
            Self::Wayland {
                wayland_display,
                display,
                xauthority,
            } => {
                out.push(format!("WAYLAND_DISPLAY={wayland_display}"));
                out.push("XDG_SESSION_TYPE=wayland".to_string());
                if let Some(d) = display {
                    out.push(format!("DISPLAY={d}"));
                }
                if let Some(xa) = xauthority {
                    out.push(format!("XAUTHORITY={xa}"));
                }
            }
            Self::X11 {
                display,
                xauthority,
            } => {
                out.push(format!("DISPLAY={display}"));
                out.push("XDG_SESSION_TYPE=x11".to_string());
                if let Some(xa) = xauthority {
                    out.push(format!("XAUTHORITY={xa}"));
                }
            }
        }
        out
    }
}

/// Parses `WAYLAND_DISPLAY`, `DISPLAY`, and `XAUTHORITY` from `systemctl --user show-environment`.
pub fn parse_systemd_graphical_env(
    raw: &str,
) -> (Option<String>, Option<String>, Option<String>) {
    let mut wayland_display = None;
    let mut display = None;
    let mut xauthority = None;
    for line in raw.lines() {
        if let Some(val) = line.strip_prefix("WAYLAND_DISPLAY=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                wayland_display = Some(trimmed.to_string());
            }
        } else if let Some(val) = line.strip_prefix("DISPLAY=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                display = Some(trimmed.to_string());
            }
        } else if let Some(val) = line.strip_prefix("XAUTHORITY=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                xauthority = Some(trimmed.to_string());
            }
        }
    }
    (wayland_display, display, xauthority)
}

/// Returns the active local graphical session (Wayland preferred when live, else X11).
pub fn active_graphical_session() -> Option<GraphicalSession> {
    let mut wayland_display = env::var("WAYLAND_DISPLAY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let mut display = env::var("DISPLAY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let mut xauthority = env::var("XAUTHORITY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if wayland_display.is_none() && display.is_none() {
        if let Ok(out) = Command::new("systemctl")
            .args(["--user", "show-environment"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                let (sd_wd, sd_disp, sd_xauth) =
                    parse_systemd_graphical_env(&String::from_utf8_lossy(&out.stdout));
                wayland_display = sd_wd;
                display = sd_disp;
                if xauthority.is_none() {
                    xauthority = sd_xauth;
                }
            }
        }
    }

    if let Some(wd) = wayland_display {
        if super::wayland::wayland_socket_path(&wd).is_some() {
            return Some(GraphicalSession::Wayland {
                wayland_display: wd,
                display,
                xauthority,
            });
        }
    }

    let (disp, xauth) = active_x11_session()?;
    Some(GraphicalSession::X11 {
        display: disp,
        xauthority: xauth,
    })
}

/// Parses `DISPLAY` and `XAUTHORITY` from `systemctl --user show-environment` output.
pub fn parse_systemd_x11_env(raw: &str) -> (Option<String>, Option<String>) {
    let mut display = None;
    let mut xauthority = None;
    for line in raw.lines() {
        if let Some(val) = line.strip_prefix("DISPLAY=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                display = Some(trimmed.to_string());
            }
        } else if let Some(val) = line.strip_prefix("XAUTHORITY=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                xauthority = Some(trimmed.to_string());
            }
        }
    }
    (display, xauthority)
}

/// Returns `(DISPLAY, XAUTHORITY)` only when a live local X11 session is active for this user.
/// Background daemons started before `startx` (under `default.target`) may lack `DISPLAY` in
/// their own environment, so this falls back to `systemctl --user show-environment` and verifies
/// the local X11 socket and server process are actually alive (preventing headless D-Bus
/// activation of `dunst.service` or crashing GUI apps with `Cannot open X11 display`).
pub fn active_x11_session() -> Option<(String, Option<String>)> {
    let mut display = env::var("DISPLAY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let mut xauthority = env::var("XAUTHORITY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if display.is_none() {
        if let Ok(out) = Command::new("systemctl")
            .args(["--user", "show-environment"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                let (sd_disp, sd_xauth) =
                    parse_systemd_x11_env(&String::from_utf8_lossy(&out.stdout));
                display = sd_disp;
                if xauthority.is_none() {
                    xauthority = sd_xauth;
                }
            }
        }
    }

    let disp = display?;
    if let Some(rest) = disp.strip_prefix(':') {
        let num = rest.split('.').next().unwrap_or("");
        if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        if !Path::new(&format!("/tmp/.X11-unix/X{num}")).exists() {
            return None;
        }
        if x11_server_identity(&disp).is_err() {
            return None;
        }
    }
    Some((disp, xauthority))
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

    let guard = RawTerminalGuard::enter(0, false, false)?;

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
    Left,
    Backspace,
    Enter,
    Escape,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerOutcome {
    Selected(usize),
    Back,
    Cancelled,
}

/// Interactive raw-terminal single-list selector (arrows/j/k + Enter, Esc cancels).
pub fn run_terminal_menu(title: &str, items: &[(String, bool)]) -> DomainResult<Option<usize>> {
    if !is_tty_stdin_stdout() {
        return Err(DomainError::Unsupported(
            "Gunakan menu lewat terminal atau --check".into(),
        ));
    }
    let guard = RawTerminalGuard::enter(0, true, true)?;

    let mut stdout = io::stdout();
    let mut idx = 0usize;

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

        let key = read_tui_key();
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
            TuiKey::Left | TuiKey::Backspace | TuiKey::Other => {}
        }
    };

    guard.restore()?;
    Ok(selection)
}

/// Ultra-minimal inline list selector with optional single-line header (no help banners or
/// extra text) that erases its temporary lines cleanly before returning.
pub fn run_minimal_picker(
    header: Option<&str>,
    items: &[String],
    default_index: usize,
    allow_back: bool,
) -> DomainResult<PickerOutcome> {
    if items.is_empty() {
        return Ok(PickerOutcome::Cancelled);
    }
    if !is_tty_stdin_stdout() {
        return Err(DomainError::Unsupported(
            "Menu -user memerlukan terminal interaktif (TTY).".into(),
        ));
    }

    let guard = RawTerminalGuard::enter(0, true, false)?;
    let mut stdout = io::stdout();
    let mut idx = default_index.min(items.len() - 1);
    let total_lines = items.len() + usize::from(header.is_some());
    let mut first_draw = true;

    let outcome = loop {
        if !first_draw {
            let _ = write!(stdout, "\x1b[{total_lines}A\r");
        }
        first_draw = false;
        if let Some(h) = header {
            let _ = write!(stdout, "\x1b[2K{h}\r\n");
        }
        for (i, label) in items.iter().enumerate() {
            if i == idx {
                let _ = write!(stdout, "\x1b[2K\x1b[1;7m> {label}\x1b[0m\r\n");
            } else {
                let _ = write!(stdout, "\x1b[2K  {label}\r\n");
            }
        }
        let _ = stdout.flush();

        match read_tui_key() {
            TuiKey::Up => {
                idx = if idx == 0 {
                    items.len() - 1
                } else {
                    idx - 1
                };
            }
            TuiKey::Down => {
                idx = (idx + 1) % items.len();
            }
            TuiKey::Enter => break PickerOutcome::Selected(idx),
            TuiKey::Left | TuiKey::Backspace if allow_back => break PickerOutcome::Back,
            TuiKey::Escape => break PickerOutcome::Cancelled,
            TuiKey::Left | TuiKey::Backspace | TuiKey::Other => {}
        }
    };

    let _ = write!(stdout, "\x1b[{total_lines}A\r\x1b[J");
    let _ = stdout.flush();
    guard.restore()?;
    Ok(outcome)
}

/// Minimal single-line raw-mode text prompt (Esc / Ctrl-C cancels, clears its own line on exit).
pub fn read_minimal_line(prompt: &str) -> DomainResult<Option<String>> {
    if !is_tty_stdin_stdout() {
        return Err(DomainError::Unsupported(
            "Input interaktif memerlukan terminal TTY.".into(),
        ));
    }

    let guard = RawTerminalGuard::enter(0, false, false)?;
    let mut stdout = io::stdout();
    let _ = write!(stdout, "\x1b[2K\r{prompt}");
    let _ = stdout.flush();

    let mut buf = String::new();
    let result = loop {
        let Some(b) = read_raw_byte(0) else {
            break None;
        };
        match b {
            b'\r' | b'\n' => break Some(buf),
            3 | 4 => break None,
            27 => {
                // Drain arrow/CSI escape sequences without cancelling; bare Esc cancels.
                if wait_fd_readable(0, 25) {
                    let _ = read_raw_byte(0);
                    while wait_fd_readable(0, 10) {
                        let _ = read_raw_byte(0);
                    }
                } else {
                    break None;
                }
            }
            8 | 127 => {
                if buf.pop().is_some() {
                    let _ = write!(stdout, "\x08 \x08");
                    let _ = stdout.flush();
                }
            }
            c if (32..=126).contains(&c) => {
                buf.push(c as char);
                let _ = write!(stdout, "{}", c as char);
                let _ = stdout.flush();
            }
            _ => {}
        }
    };

    let _ = write!(stdout, "\x1b[2K\r");
    let _ = stdout.flush();
    guard.restore()?;
    Ok(result)
}

/// Interactive inline arrow-key selector rendered directly below existing terminal output
/// without clearing the screen (arrows/j/k/Tab + Enter, Esc/q/Ctrl-C cancels).
pub fn run_inline_menu(
    prompt: &str,
    items: &[&str],
    default_index: usize,
) -> DomainResult<Option<usize>> {
    if items.is_empty() {
        return Ok(None);
    }
    if !is_tty_stdin_stdout() {
        return Err(DomainError::Unsupported(
            "Menu interaktif memerlukan terminal TTY.".into(),
        ));
    }

    let mut stdout = io::stdout();
    writeln!(stdout, "\n{prompt}").map_err(|e| DomainError::Io(e.to_string()))?;
    let _ = stdout.flush();

    let guard = RawTerminalGuard::enter(0, true, false)?;
    let mut idx = default_index.min(items.len() - 1);
    let mut first_draw = true;

    let selection = loop {
        if !first_draw {
            let _ = write!(stdout, "\x1b[{}A\r", items.len());
        }
        first_draw = false;
        for (i, label) in items.iter().enumerate() {
            if i == idx {
                let _ = write!(stdout, "\x1b[2K\x1b[1;7m > {label} \x1b[0m\r\n");
            } else {
                let _ = write!(stdout, "\x1b[2K   {label}\r\n");
            }
        }
        let _ = stdout.flush();

        match read_tui_key() {
            TuiKey::Up => {
                idx = if idx == 0 {
                    items.len() - 1
                } else {
                    idx - 1
                };
            }
            TuiKey::Down => {
                idx = (idx + 1) % items.len();
            }
            TuiKey::Enter => break Some(idx),
            TuiKey::Escape => break None,
            TuiKey::Left | TuiKey::Backspace | TuiKey::Other => {}
        }
    };

    // Replace the highlighted option block with a single clean line, preserving scrollback.
    let _ = write!(stdout, "\x1b[{}A\r\x1b[J", items.len());
    match selection {
        Some(chosen) => {
            let _ = write!(stdout, "  > {}\r\n", items[chosen]);
        }
        None => {
            let _ = write!(stdout, "  > Cancel (dibatalkan)\r\n");
        }
    }
    let _ = stdout.flush();

    guard.restore()?;
    Ok(selection)
}

pub fn decode_tui_single_byte(byte: u8) -> Option<TuiKey> {
    match byte {
        b'k' | b'K' => Some(TuiKey::Up),
        b'j' | b'J' | b'\t' => Some(TuiKey::Down),
        8 | 127 => Some(TuiKey::Backspace),
        b'\r' | b'\n' => Some(TuiKey::Enter),
        3 | 4 | b'q' | b'Q' => Some(TuiKey::Escape),
        27 => None,
        _ => Some(TuiKey::Other),
    }
}

pub fn decode_tui_escape_seq(prefix: u8, code: u8) -> TuiKey {
    if prefix == b'[' || prefix == b'O' {
        match code {
            b'A' => TuiKey::Up,
            b'B' => TuiKey::Down,
            b'D' => TuiKey::Left,
            _ => TuiKey::Other,
        }
    } else {
        TuiKey::Other
    }
}

/// Unbuffered single-byte POSIX `read(fd)` so `poll(fd)` stays in sync with kernel input
/// (unlike `std::io::stdin()`, whose internal `BufReader` drains multi-byte escape sequences).
fn read_raw_byte(fd: c_int) -> Option<u8> {
    let mut b: u8 = 0;
    loop {
        let rc = unsafe { read(fd, (&mut b as *mut u8).cast::<c_void>(), 1) };
        if rc == 1 {
            return Some(b);
        }
        if rc == 0 {
            return None;
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return None;
        }
    }
}

fn read_tui_key() -> TuiKey {
    let Some(first) = read_raw_byte(0) else {
        return TuiKey::Escape;
    };
    if let Some(key) = decode_tui_single_byte(first) {
        return key;
    }
    // Standalone Escape produces no follow-up bytes; poll briefly to distinguish CSI/SS3 arrows.
    if !wait_fd_readable(0, 25) {
        return TuiKey::Escape;
    }
    let Some(prefix) = read_raw_byte(0) else {
        return TuiKey::Escape;
    };
    if (prefix == b'[' || prefix == b'O') && wait_fd_readable(0, 25) {
        if let Some(code) = read_raw_byte(0) {
            return decode_tui_escape_seq(prefix, code);
        }
    }
    TuiKey::Escape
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
