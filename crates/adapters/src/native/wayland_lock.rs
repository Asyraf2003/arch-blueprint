//! Pure-Rust Wayland `ext-session-lock-v1` compositor-enforced screen locker.
//! Zero external crates: speaks Wayland wire protocol directly over `$WAYLAND_DISPLAY`,
//! allocates `memfd_create` `wl_shm` pure-black OLED surfaces with crisp embedded bitmap text,
//! decodes `wl_keyboard` events via `dlopen("libxkbcommon.so.0")`, and reuses `lock.rs` Howdy IR
//! face scan + PAM password authentication.

use std::collections::{HashMap, VecDeque};
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
use std::fs::OpenOptions;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

use blueprint_domain::{DomainError, DomainResult};

use super::posix::DlLib;
use super::wayland::wayland_socket_path;

const WL_DISPLAY_ID: u32 = 1;
const WL_SHM_FORMAT_XRGB8888: u32 = 1;
const WL_SEAT_CAPABILITY_KEYBOARD: u32 = 2;
const WL_KEYBOARD_KEY_STATE_PRESSED: u32 = 1;

const SOL_SOCKET: c_int = 1;
const SCM_RIGHTS: c_int = 1;
const MSG_CMSG_CLOEXEC: c_int = 0x4000_0000;
const MSG_DONTWAIT: c_int = 0x40;
const POLLIN: i16 = 0x0001;
const PROT_READ: c_int = 1;
const PROT_WRITE: c_int = 2;
const MAP_SHARED: c_int = 1;
const MFD_CLOEXEC: c_uint = 1;
const SIGUSR1: c_int = 10;
const SIGUSR2: c_int = 12;
const LOCK_EX: c_int = 2;
const LOCK_NB: c_int = 4;
const LOCK_UN: c_int = 8;

const XKB_KEY_ESCAPE: u32 = 0xff1b;
const XKB_KEY_TAB: u32 = 0xff09;
const XKB_KEY_RETURN: u32 = 0xff0d;
const XKB_KEY_KP_ENTER: u32 = 0xff8d;
const XKB_KEY_BACKSPACE: u32 = 0xff08;
const XKB_MOD_CTRL_NAME: &[u8] = b"Control\0";

const PROMPT_TEXT: &str = "Face not recognized. Enter password: ";
const SCAN_TEXT: &str = "Verifying face...";
const FACE_TIMEOUT_SECS: f64 = 5.5;
const RESUME_WAIT_SECS: f64 = 4.0;

static WL_WAKE_PIPE_W: AtomicI32 = AtomicI32::new(-1);
static WL_GOT_RESUME: AtomicBool = AtomicBool::new(false);
static WL_GOT_SLEEP: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct IoVec {
    iov_base: *mut c_void,
    iov_len: usize,
}

#[repr(C)]
struct MsgHdr {
    msg_name: *mut c_void,
    msg_namelen: u32,
    msg_iov: *mut IoVec,
    msg_iovlen: usize,
    msg_control: *mut c_void,
    msg_controllen: usize,
    msg_flags: c_int,
}

#[repr(C)]
struct CMsgHdr {
    cmsg_len: usize,
    cmsg_level: c_int,
    cmsg_type: c_int,
}

#[repr(C)]
struct WlPollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

extern "C" {
    fn sendmsg(fd: c_int, msg: *const MsgHdr, flags: c_int) -> isize;
    fn recvmsg(fd: c_int, msg: *mut MsgHdr, flags: c_int) -> isize;
    fn memfd_create(name: *const c_char, flags: c_uint) -> c_int;
    fn ftruncate(fd: c_int, length: i64) -> c_int;
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn pipe(fds: *mut c_int) -> c_int;
    fn poll(fds: *mut WlPollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn flock(fd: c_int, operation: c_int) -> c_int;
}

extern "C" fn on_wl_lock_signal(sig: c_int) {
    if sig == SIGUSR1 {
        WL_GOT_RESUME.store(true, Ordering::SeqCst);
    } else if sig == SIGUSR2 {
        WL_GOT_SLEEP.store(true, Ordering::SeqCst);
    }
    let wfd = WL_WAKE_PIPE_W.load(Ordering::Relaxed);
    if wfd >= 0 {
        let byte: u8 = 1;
        unsafe {
            let _ = write(wfd, (&byte as *const u8).cast::<c_void>(), 1);
        }
    }
}

// --- Dynamic libxkbcommon.so.0 key decoder ---

struct XkbDecoder {
    ctx: *mut c_void,
    keymap: *mut c_void,
    state: *mut c_void,
    xkb_context_unref: unsafe extern "C" fn(*mut c_void),
    xkb_keymap_new_from_string:
        unsafe extern "C" fn(*mut c_void, *const c_char, u32, u32) -> *mut c_void,
    xkb_keymap_unref: unsafe extern "C" fn(*mut c_void),
    xkb_state_new: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    xkb_state_unref: unsafe extern "C" fn(*mut c_void),
    xkb_state_update_mask: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, u32) -> u32,
    xkb_state_key_get_one_sym: unsafe extern "C" fn(*mut c_void, u32) -> u32,
    xkb_state_key_get_utf8: unsafe extern "C" fn(*mut c_void, u32, *mut c_char, usize) -> c_int,
    xkb_state_mod_name_is_active: unsafe extern "C" fn(*mut c_void, *const c_char, u32) -> c_int,
    _lib: DlLib,
}

impl XkbDecoder {
    fn new() -> DomainResult<Self> {
        let lib = DlLib::open("libxkbcommon.so.0")?;
        type CtxNew = unsafe extern "C" fn(u32) -> *mut c_void;
        unsafe {
            let ctx_new: CtxNew = lib.symbol("xkb_context_new")?;
            let ctx = ctx_new(0);
            if ctx.is_null() {
                return Err(DomainError::Unsupported(
                    "xkb_context_new gagal di Wayland locker.".into(),
                ));
            }
            Ok(Self {
                ctx,
                keymap: std::ptr::null_mut(),
                state: std::ptr::null_mut(),
                xkb_context_unref: lib.symbol("xkb_context_unref")?,
                xkb_keymap_new_from_string: lib.symbol("xkb_keymap_new_from_string")?,
                xkb_keymap_unref: lib.symbol("xkb_keymap_unref")?,
                xkb_state_new: lib.symbol("xkb_state_new")?,
                xkb_state_unref: lib.symbol("xkb_state_unref")?,
                xkb_state_update_mask: lib.symbol("xkb_state_update_mask")?,
                xkb_state_key_get_one_sym: lib.symbol("xkb_state_key_get_one_sym")?,
                xkb_state_key_get_utf8: lib.symbol("xkb_state_key_get_utf8")?,
                xkb_state_mod_name_is_active: lib.symbol("xkb_state_mod_name_is_active")?,
                _lib: lib,
            })
        }
    }

    fn load_keymap_fd(&mut self, fd: c_int, size: u32) {
        if fd < 0 || size == 0 {
            return;
        }
        unsafe {
            let ptr = mmap(
                std::ptr::null_mut(),
                size as usize,
                PROT_READ,
                MAP_SHARED,
                fd,
                0,
            );
            close(fd);
            if ptr == (-1isize) as *mut c_void || ptr.is_null() {
                return;
            }
            let new_km = (self.xkb_keymap_new_from_string)(
                self.ctx,
                ptr.cast::<c_char>(),
                1, // XKB_KEYMAP_FORMAT_TEXT_V1
                0,
            );
            munmap(ptr, size as usize);
            if new_km.is_null() {
                return;
            }
            let new_st = (self.xkb_state_new)(new_km);
            if new_st.is_null() {
                (self.xkb_keymap_unref)(new_km);
                return;
            }
            if !self.state.is_null() {
                (self.xkb_state_unref)(self.state);
            }
            if !self.keymap.is_null() {
                (self.xkb_keymap_unref)(self.keymap);
            }
            self.keymap = new_km;
            self.state = new_st;
        }
    }

    fn update_mods(&mut self, depressed: u32, latched: u32, locked: u32, group: u32) {
        if !self.state.is_null() {
            unsafe {
                (self.xkb_state_update_mask)(
                    self.state, depressed, latched, locked, 0, 0, group,
                );
            }
        }
    }

    fn decode_key(&self, evdev_key: u32) -> (u32, String, bool) {
        if self.state.is_null() {
            return (0, String::new(), false);
        }
        let xkb_code = evdev_key + 8;
        unsafe {
            let sym = (self.xkb_state_key_get_one_sym)(self.state, xkb_code);
            let mut buf = [0u8; 32];
            let n = (self.xkb_state_key_get_utf8)(
                self.state,
                xkb_code,
                buf.as_mut_ptr().cast::<c_char>(),
                buf.len(),
            );
            let text = if n > 0 {
                String::from_utf8_lossy(&buf[..(n as usize).min(buf.len())]).into_owned()
            } else {
                String::new()
            };
            let ctrl = (self.xkb_state_mod_name_is_active)(
                self.state,
                XKB_MOD_CTRL_NAME.as_ptr().cast::<c_char>(),
                15, // XKB_STATE_MODS_EFFECTIVE
            ) > 0;
            (sym, text, ctrl)
        }
    }
}

impl Drop for XkbDecoder {
    fn drop(&mut self) {
        unsafe {
            if !self.state.is_null() {
                (self.xkb_state_unref)(self.state);
            }
            if !self.keymap.is_null() {
                (self.xkb_keymap_unref)(self.keymap);
            }
            if !self.ctx.is_null() {
                (self.xkb_context_unref)(self.ctx);
            }
        }
    }
}

// --- Minimal pure-Rust Wayland wire socket ---

struct WlConn {
    stream: UnixStream,
    next_id: u32,
    rx_bytes: Vec<u8>,
    rx_fds: VecDeque<c_int>,
}

struct WlEvent {
    obj_id: u32,
    opcode: u16,
    payload: Vec<u8>,
}

impl WlConn {
    fn connect(display: &str) -> DomainResult<Self> {
        let path = wayland_socket_path(display).ok_or_else(|| {
            DomainError::Unsupported("socket Wayland tidak aktif untuk screen lock.".into())
        })?;
        let stream = UnixStream::connect(&path)
            .map_err(|e| DomainError::Io(format!("connect wayland {}: {e}", path.display())))?;
        Ok(Self {
            stream,
            next_id: 2,
            rx_bytes: Vec::with_capacity(4096),
            rx_fds: VecDeque::new(),
        })
    }

    fn fd(&self) -> c_int {
        self.stream.as_raw_fd()
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn send(&self, obj_id: u32, opcode: u16, args: &[u8], pass_fd: Option<c_int>) -> DomainResult<()> {
        let total = 8 + args.len();
        let mut msg = Vec::with_capacity(total);
        msg.extend_from_slice(&obj_id.to_ne_bytes());
        let header = ((total as u32) << 16) | (opcode as u32);
        msg.extend_from_slice(&header.to_ne_bytes());
        msg.extend_from_slice(args);

        let mut iov = IoVec {
            iov_base: msg.as_mut_ptr().cast::<c_void>(),
            iov_len: msg.len(),
        };
        // CMSG_SPACE(sizeof(int)) on x86_64 = 24 bytes (aligned to 8)
        let mut cmsg_buf = [0u64; 4];
        let mut hdr = MsgHdr {
            msg_name: std::ptr::null_mut(),
            msg_namelen: 0,
            msg_iov: &mut iov,
            msg_iovlen: 1,
            msg_control: std::ptr::null_mut(),
            msg_controllen: 0,
            msg_flags: 0,
        };
        if let Some(fd) = pass_fd {
            let cmsg_hdr_size = std::mem::size_of::<CMsgHdr>(); // 16 on x86_64
            let cmsg_len = cmsg_hdr_size + std::mem::size_of::<c_int>(); // 20
            let cmsg_space = (cmsg_len + 7) & !7; // 24
            unsafe {
                let cptr = cmsg_buf.as_mut_ptr().cast::<CMsgHdr>();
                (*cptr).cmsg_len = cmsg_len;
                (*cptr).cmsg_level = SOL_SOCKET;
                (*cptr).cmsg_type = SCM_RIGHTS;
                let data_ptr = cmsg_buf.as_mut_ptr().cast::<u8>().add(cmsg_hdr_size).cast::<c_int>();
                *data_ptr = fd;
            }
            hdr.msg_control = cmsg_buf.as_mut_ptr().cast::<c_void>();
            hdr.msg_controllen = cmsg_space;
        }
        let sent = unsafe { sendmsg(self.fd(), &hdr, 0) };
        if sent < 0 {
            return Err(DomainError::Io("wayland sendmsg gagal".into()));
        }
        Ok(())
    }

    fn recv_nonblock(&mut self) -> DomainResult<bool> {
        let mut buf = [0u8; 4096];
        let mut cmsg_buf = [0u64; 32];
        let mut got_any = false;
        loop {
            let mut iov = IoVec {
                iov_base: buf.as_mut_ptr().cast::<c_void>(),
                iov_len: buf.len(),
            };
            let mut hdr = MsgHdr {
                msg_name: std::ptr::null_mut(),
                msg_namelen: 0,
                msg_iov: &mut iov,
                msg_iovlen: 1,
                msg_control: cmsg_buf.as_mut_ptr().cast::<c_void>(),
                msg_controllen: std::mem::size_of_val(&cmsg_buf),
                msg_flags: 0,
            };
            let n = unsafe { recvmsg(self.fd(), &mut hdr, MSG_DONTWAIT | MSG_CMSG_CLOEXEC) };
            if n < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::WouldBlock
                    || err.kind() == std::io::ErrorKind::Interrupted
                {
                    break;
                }
                return Err(DomainError::Io(format!("wayland recvmsg gagal: {err}")));
            }
            if n == 0 {
                return Err(DomainError::Unsupported(
                    "koneksi compositor Wayland ditutup.".into(),
                ));
            }
            got_any = true;
            self.rx_bytes.extend_from_slice(&buf[..n as usize]);

            // Parse SCM_RIGHTS fds if any.
            let cmsg_hdr_size = std::mem::size_of::<CMsgHdr>();
            let mut offset = 0usize;
            let raw_ctrl = cmsg_buf.as_ptr().cast::<u8>();
            while offset + cmsg_hdr_size <= hdr.msg_controllen {
                let chdr = unsafe { &*(raw_ctrl.add(offset).cast::<CMsgHdr>()) };
                if chdr.cmsg_len < cmsg_hdr_size || offset + chdr.cmsg_len > hdr.msg_controllen {
                    break;
                }
                if chdr.cmsg_level == SOL_SOCKET && chdr.cmsg_type == SCM_RIGHTS {
                    let fd_bytes = chdr.cmsg_len - cmsg_hdr_size;
                    let fd_count = fd_bytes / std::mem::size_of::<c_int>();
                    let fd_ptr = unsafe { raw_ctrl.add(offset + cmsg_hdr_size).cast::<c_int>() };
                    for i in 0..fd_count {
                        self.rx_fds.push_back(unsafe { *fd_ptr.add(i) });
                    }
                }
                let step = (chdr.cmsg_len + 7) & !7;
                if step == 0 {
                    break;
                }
                offset += step;
            }
        }
        Ok(got_any)
    }

    fn pop_event(&mut self) -> Option<WlEvent> {
        if self.rx_bytes.len() < 8 {
            return None;
        }
        let obj_id = u32::from_ne_bytes(self.rx_bytes[0..4].try_into().ok()?);
        let word = u32::from_ne_bytes(self.rx_bytes[4..8].try_into().ok()?);
        let size = (word >> 16) as usize;
        let opcode = (word & 0xffff) as u16;
        if size < 8 || self.rx_bytes.len() < size {
            return None;
        }
        let payload = self.rx_bytes[8..size].to_vec();
        self.rx_bytes.drain(..size);
        Some(WlEvent {
            obj_id,
            opcode,
            payload,
        })
    }

    fn pop_fd(&mut self) -> Option<c_int> {
        self.rx_fds.pop_front()
    }

    fn roundtrip(&mut self) -> DomainResult<Vec<WlEvent>> {
        let cb = self.alloc_id();
        self.send(WL_DISPLAY_ID, 0, &cb.to_ne_bytes(), None)?;
        let mut events = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            self.recv_nonblock()?;
            while let Some(ev) = self.pop_event() {
                if ev.obj_id == cb && ev.opcode == 0 {
                    return Ok(events);
                }
                if ev.obj_id == WL_DISPLAY_ID && ev.opcode == 0 {
                    let msg = parse_wl_display_error(&ev.payload);
                    return Err(DomainError::Unsupported(format!(
                        "Wayland protocol error: {msg}"
                    )));
                }
                events.push(ev);
            }
            let mut pfd = WlPollFd {
                fd: self.fd(),
                events: POLLIN,
                revents: 0,
            };
            unsafe {
                poll(&mut pfd, 1, 50);
            }
        }
        Err(DomainError::Unsupported("Wayland roundtrip timeout.".into()))
    }
}

impl Drop for WlConn {
    fn drop(&mut self) {
        while let Some(fd) = self.rx_fds.pop_front() {
            unsafe {
                close(fd);
            }
        }
    }
}

fn push_wl_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len_with_nul = (bytes.len() + 1) as u32;
    buf.extend_from_slice(&len_with_nul.to_ne_bytes());
    buf.extend_from_slice(bytes);
    buf.push(0);
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn read_u32(slice: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_ne_bytes(slice.get(off..off + 4)?.try_into().ok()?))
}

fn read_wl_string(slice: &[u8], off: usize) -> Option<(String, usize)> {
    let len = read_u32(slice, off)? as usize;
    if len == 0 || off + 4 + len > slice.len() {
        return None;
    }
    let raw = &slice[off + 4..off + 4 + len - 1];
    let padded = (len + 3) & !3;
    Some((String::from_utf8_lossy(raw).into_owned(), off + 4 + padded))
}

fn parse_wl_display_error(payload: &[u8]) -> String {
    let obj = read_u32(payload, 0).unwrap_or(0);
    let code = read_u32(payload, 4).unwrap_or(0);
    let msg = read_wl_string(payload, 8)
        .map(|(s, _)| s)
        .unwrap_or_default();
    format!("obj={obj} code={code} {msg}")
}

// --- Crisp PangoCairo renderer matching Alacritty font (JetBrainsMonoNL Nerd Font Mono 10 Regular) ---
// Falls back seamlessly to the embedded 8x8 bitmap font if Cairo/Pango libraries are unavailable.

const ALACRITTY_LOCK_FONT: &[u8] = b"JetBrainsMonoNL Nerd Font Mono 10\0";

struct PangoCairoLockFont {
    _cairo: DlLib,
    _pango: DlLib,
    _pangocairo: DlLib,
    _gobject: DlLib,
    cairo_image_surface_create_for_data:
        unsafe extern "C" fn(*mut u8, c_int, c_int, c_int, c_int) -> *mut c_void,
    cairo_surface_flush: unsafe extern "C" fn(*mut c_void),
    cairo_surface_destroy: unsafe extern "C" fn(*mut c_void),
    cairo_create: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    cairo_destroy: unsafe extern "C" fn(*mut c_void),
    cairo_set_source_rgb: unsafe extern "C" fn(*mut c_void, f64, f64, f64),
    cairo_move_to: unsafe extern "C" fn(*mut c_void, f64, f64),
    pango_cairo_create_layout: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    pango_cairo_show_layout: unsafe extern "C" fn(*mut c_void, *mut c_void),
    pango_font_description_from_string: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    pango_font_description_free: unsafe extern "C" fn(*mut c_void),
    pango_layout_set_font_description: unsafe extern "C" fn(*mut c_void, *mut c_void),
    pango_layout_set_text: unsafe extern "C" fn(*mut c_void, *const c_char, c_int),
    pango_layout_get_pixel_size: unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int),
    g_object_unref: unsafe extern "C" fn(*mut c_void),
}

impl PangoCairoLockFont {
    fn open() -> Option<Self> {
        let cairo = DlLib::open("libcairo.so.2").ok()?;
        let pango = DlLib::open("libpango-1.0.so.0").ok()?;
        let pangocairo = DlLib::open("libpangocairo-1.0.so.0").ok()?;
        let gobject = DlLib::open("libgobject-2.0.so.0").ok()?;
        unsafe {
            Some(Self {
                cairo_image_surface_create_for_data: cairo
                    .symbol("cairo_image_surface_create_for_data")
                    .ok()?,
                cairo_surface_flush: cairo.symbol("cairo_surface_flush").ok()?,
                cairo_surface_destroy: cairo.symbol("cairo_surface_destroy").ok()?,
                cairo_create: cairo.symbol("cairo_create").ok()?,
                cairo_destroy: cairo.symbol("cairo_destroy").ok()?,
                cairo_set_source_rgb: cairo.symbol("cairo_set_source_rgb").ok()?,
                cairo_move_to: cairo.symbol("cairo_move_to").ok()?,
                pango_cairo_create_layout: pangocairo
                    .symbol("pango_cairo_create_layout")
                    .ok()?,
                pango_cairo_show_layout: pangocairo.symbol("pango_cairo_show_layout").ok()?,
                pango_font_description_from_string: pango
                    .symbol("pango_font_description_from_string")
                    .ok()?,
                pango_font_description_free: pango
                    .symbol("pango_font_description_free")
                    .ok()?,
                pango_layout_set_font_description: pango
                    .symbol("pango_layout_set_font_description")
                    .ok()?,
                pango_layout_set_text: pango.symbol("pango_layout_set_text").ok()?,
                pango_layout_get_pixel_size: pango
                    .symbol("pango_layout_get_pixel_size")
                    .ok()?,
                g_object_unref: gobject.symbol("g_object_unref").ok()?,
                _cairo: cairo,
                _pango: pango,
                _pangocairo: pangocairo,
                _gobject: gobject,
            })
        }
    }

    fn draw_centered_lines(
        &self,
        shm_ptr: *mut u32,
        width: u32,
        height: u32,
        stride: u32,
        lines: &[(&str, u32)],
    ) -> bool {
        if shm_ptr.is_null() || width == 0 || height == 0 || lines.is_empty() {
            return true;
        }
        unsafe {
            // CAIRO_FORMAT_RGB24 = 1 matches WL_SHM_FORMAT_XRGB8888 on little-endian x86_64.
            let surface = (self.cairo_image_surface_create_for_data)(
                shm_ptr.cast::<u8>(),
                1,
                width as c_int,
                height as c_int,
                stride as c_int,
            );
            if surface.is_null() {
                return false;
            }
            let cr = (self.cairo_create)(surface);
            if cr.is_null() {
                (self.cairo_surface_destroy)(surface);
                return false;
            }
            let layout = (self.pango_cairo_create_layout)(cr);
            let desc = (self.pango_font_description_from_string)(
                ALACRITTY_LOCK_FONT.as_ptr().cast::<c_char>(),
            );
            if layout.is_null() || desc.is_null() {
                if !desc.is_null() {
                    (self.pango_font_description_free)(desc);
                }
                if !layout.is_null() {
                    (self.g_object_unref)(layout);
                }
                (self.cairo_destroy)(cr);
                (self.cairo_surface_destroy)(surface);
                return false;
            }
            (self.pango_layout_set_font_description)(layout, desc);

            let mut metrics: Vec<(c_int, c_int)> = Vec::with_capacity(lines.len());
            let mut max_h: c_int = 18;
            for &(text, _) in lines {
                (self.pango_layout_set_text)(
                    layout,
                    text.as_ptr().cast::<c_char>(),
                    text.len() as c_int,
                );
                let mut tw: c_int = 0;
                let mut th: c_int = 0;
                (self.pango_layout_get_pixel_size)(layout, &mut tw, &mut th);
                if th > max_h {
                    max_h = th;
                }
                metrics.push((tw, th));
            }

            let line_step = (max_h + 6) as f64;
            let total_h = line_step * (lines.len() as f64) - 6.0;
            let start_y = ((height as f64) - total_h).max(0.0) / 2.0;

            for (idx, &(text, color)) in lines.iter().enumerate() {
                let (tw, _) = metrics[idx];
                let x = ((width as f64) - (tw as f64)).max(0.0) / 2.0;
                let y = start_y + (idx as f64) * line_step;
                let r = (((color >> 16) & 0xff) as f64) / 255.0;
                let g = (((color >> 8) & 0xff) as f64) / 255.0;
                let b = ((color & 0xff) as f64) / 255.0;
                (self.cairo_set_source_rgb)(cr, r, g, b);
                (self.cairo_move_to)(cr, x, y);
                (self.pango_layout_set_text)(
                    layout,
                    text.as_ptr().cast::<c_char>(),
                    text.len() as c_int,
                );
                (self.pango_cairo_show_layout)(cr, layout);
            }

            (self.cairo_surface_flush)(surface);
            (self.pango_font_description_free)(desc);
            (self.g_object_unref)(layout);
            (self.cairo_destroy)(cr);
            (self.cairo_surface_destroy)(surface);
            true
        }
    }
}

// --- Crisp 8x8 ASCII bitmap font fallback on pure #000000 OLED surface ---

fn glyph_8x8(ch: char) -> [u8; 8] {
    match ch {
        'A' => [0x18, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x00],
        'B' => [0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00],
        'C' => [0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00],
        'D' => [0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00],
        'E' => [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x7E, 0x00],
        'F' => [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x60, 0x00],
        'G' => [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3E, 0x00],
        'H' => [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
        'I' => [0x3C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
        'J' => [0x1E, 0x0C, 0x0C, 0x0C, 0x6C, 0x6C, 0x38, 0x00],
        'K' => [0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00],
        'L' => [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00],
        'M' => [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00],
        'N' => [0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00],
        'O' => [0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
        'P' => [0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00],
        'Q' => [0x3C, 0x66, 0x66, 0x66, 0x6A, 0x6C, 0x36, 0x00],
        'R' => [0x7C, 0x66, 0x66, 0x7C, 0x6C, 0x66, 0x66, 0x00],
        'S' => [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00],
        'T' => [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        'U' => [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
        'V' => [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
        'W' => [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00],
        'X' => [0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00],
        'Y' => [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00],
        'Z' => [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00],
        'a' => [0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E, 0x00],
        'b' => [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x7C, 0x00],
        'c' => [0x00, 0x00, 0x3C, 0x60, 0x60, 0x60, 0x3C, 0x00],
        'd' => [0x06, 0x06, 0x3E, 0x66, 0x66, 0x66, 0x3E, 0x00],
        'e' => [0x00, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C, 0x00],
        'f' => [0x1C, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x30, 0x00],
        'g' => [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x3C],
        'h' => [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00],
        'i' => [0x18, 0x00, 0x38, 0x18, 0x18, 0x18, 0x3C, 0x00],
        'j' => [0x0C, 0x00, 0x1C, 0x0C, 0x0C, 0x6C, 0x38, 0x00],
        'k' => [0x60, 0x60, 0x66, 0x6C, 0x78, 0x6C, 0x66, 0x00],
        'l' => [0x38, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
        'm' => [0x00, 0x00, 0x66, 0x7F, 0x6B, 0x6B, 0x63, 0x00],
        'n' => [0x00, 0x00, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00],
        'o' => [0x00, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C, 0x00],
        'p' => [0x00, 0x00, 0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60],
        'q' => [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x06],
        'r' => [0x00, 0x00, 0x7C, 0x66, 0x60, 0x60, 0x60, 0x00],
        's' => [0x00, 0x00, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x00],
        't' => [0x30, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x1C, 0x00],
        'u' => [0x00, 0x00, 0x66, 0x66, 0x66, 0x66, 0x3E, 0x00],
        'v' => [0x00, 0x00, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
        'w' => [0x00, 0x00, 0x63, 0x6B, 0x6B, 0x7F, 0x36, 0x00],
        'x' => [0x00, 0x00, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x00],
        'y' => [0x00, 0x00, 0x66, 0x66, 0x66, 0x3E, 0x06, 0x3C],
        'z' => [0x00, 0x00, 0x7E, 0x0C, 0x18, 0x30, 0x7E, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00],
        ':' => [0x00, 0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00],
        '*' => [0x00, 0x66, 0x3C, 0xFF, 0x3C, 0x66, 0x00, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
        '!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
        ' ' => [0x00; 8],
        _ => [0x00, 0x00, 0x3C, 0x3C, 0x3C, 0x3C, 0x00, 0x00],
    }
}

struct LockSurface {
    surface_id: u32,
    lock_surface_id: u32,
    width: u32,
    height: u32,
    configured: bool,
    buffer_id: Option<u32>,
    pool_id: Option<u32>,
    shm_fd: c_int,
    shm_ptr: *mut u32,
    shm_len: usize,
    pango_font: Option<PangoCairoLockFont>,
    pango_tried: bool,
}

impl LockSurface {
    fn new(surface_id: u32, lock_surface_id: u32) -> Self {
        Self {
            surface_id,
            lock_surface_id,
            width: 0,
            height: 0,
            configured: false,
            buffer_id: None,
            pool_id: None,
            shm_fd: -1,
            shm_ptr: std::ptr::null_mut(),
            shm_len: 0,
            pango_font: None,
            pango_tried: false,
        }
    }

    fn release_shm(&mut self, conn: &WlConn) {
        if let Some(bid) = self.buffer_id.take() {
            let _ = conn.send(bid, 0, &[], None);
        }
        if let Some(pid) = self.pool_id.take() {
            let _ = conn.send(pid, 1, &[], None);
        }
        if !self.shm_ptr.is_null() && self.shm_len > 0 {
            unsafe {
                munmap(self.shm_ptr.cast::<c_void>(), self.shm_len);
            }
            self.shm_ptr = std::ptr::null_mut();
            self.shm_len = 0;
        }
        if self.shm_fd >= 0 {
            unsafe {
                close(self.shm_fd);
            }
            self.shm_fd = -1;
        }
    }

    fn render(&mut self, conn: &mut WlConn, shm_id: u32, lines: &[(&str, u32)]) -> DomainResult<()> {
        if !self.configured || self.width == 0 || self.height == 0 {
            return Ok(());
        }
        let stride = self.width * 4;
        let needed = (stride as usize) * (self.height as usize);
        if self.shm_ptr.is_null() || self.shm_len != needed {
            self.release_shm(conn);
            let cname = CString::new("blueprint-lock-shm").unwrap();
            let fd = unsafe { memfd_create(cname.as_ptr(), MFD_CLOEXEC) };
            if fd < 0 {
                return Err(DomainError::Io("memfd_create gagal".into()));
            }
            if unsafe { ftruncate(fd, needed as i64) } != 0 {
                unsafe {
                    close(fd);
                }
                return Err(DomainError::Io("ftruncate shm gagal".into()));
            }
            let ptr = unsafe {
                mmap(
                    std::ptr::null_mut(),
                    needed,
                    PROT_READ | PROT_WRITE,
                    MAP_SHARED,
                    fd,
                    0,
                )
            };
            if ptr == (-1isize) as *mut c_void || ptr.is_null() {
                unsafe {
                    close(fd);
                }
                return Err(DomainError::Io("mmap shm gagal".into()));
            }
            let pool_id = conn.alloc_id();
            let mut pool_args = Vec::with_capacity(8);
            pool_args.extend_from_slice(&pool_id.to_ne_bytes());
            pool_args.extend_from_slice(&(needed as i32).to_ne_bytes());
            conn.send(shm_id, 0, &pool_args, Some(fd))?;

            let buf_id = conn.alloc_id();
            let mut buf_args = Vec::with_capacity(24);
            buf_args.extend_from_slice(&buf_id.to_ne_bytes());
            buf_args.extend_from_slice(&0i32.to_ne_bytes());
            buf_args.extend_from_slice(&(self.width as i32).to_ne_bytes());
            buf_args.extend_from_slice(&(self.height as i32).to_ne_bytes());
            buf_args.extend_from_slice(&(stride as i32).to_ne_bytes());
            buf_args.extend_from_slice(&WL_SHM_FORMAT_XRGB8888.to_ne_bytes());
            conn.send(pool_id, 0, &buf_args, None)?;

            self.shm_fd = fd;
            self.shm_ptr = ptr.cast::<u32>();
            self.shm_len = needed;
            self.pool_id = Some(pool_id);
            self.buffer_id = Some(buf_id);
        }

        // Fill pure OLED black (#000000).
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.shm_ptr, (self.width * self.height) as usize) };
        pixels.fill(0x0000_0000);

        if !self.pango_tried {
            self.pango_tried = true;
            self.pango_font = PangoCairoLockFont::open();
        }
        let drew_pango = self
            .pango_font
            .as_ref()
            .map(|pf| pf.draw_centered_lines(self.shm_ptr, self.width, self.height, stride, lines))
            .unwrap_or(false);

        if !drew_pango {
            // Fallback: crisp centered 2x bitmap lines.
            let scale: u32 = 2;
            let char_w: u32 = 8 * scale;
            let line_h: u32 = 12 * scale;
            let total_h = (lines.len() as u32).saturating_mul(line_h);
            let start_y = self.height.saturating_sub(total_h) / 2;

            for (li, &(text, color)) in lines.iter().enumerate() {
                let text_w = (text.chars().count() as u32).saturating_mul(char_w);
                let start_x = self.width.saturating_sub(text_w) / 2;
                let y0 = start_y + (li as u32) * line_h;
                for (ci, ch) in text.chars().enumerate() {
                    let gx = start_x + (ci as u32) * char_w;
                    let glyph = glyph_8x8(ch);
                    for (row, &bits) in glyph.iter().enumerate() {
                        for col in 0..8u32 {
                            if (bits & (0x80 >> col)) != 0 {
                                for sy in 0..scale {
                                    for sx in 0..scale {
                                        let px = gx + col * scale + sx;
                                        let py = y0 + (row as u32) * scale + sy;
                                        if px < self.width && py < self.height {
                                            pixels[(py * self.width + px) as usize] = color;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Some(bid) = self.buffer_id {
            let mut att = Vec::with_capacity(12);
            att.extend_from_slice(&bid.to_ne_bytes());
            att.extend_from_slice(&0i32.to_ne_bytes());
            att.extend_from_slice(&0i32.to_ne_bytes());
            conn.send(self.surface_id, 1, &att, None)?;
            let mut dmg = Vec::with_capacity(16);
            dmg.extend_from_slice(&0i32.to_ne_bytes());
            dmg.extend_from_slice(&0i32.to_ne_bytes());
            dmg.extend_from_slice(&(self.width as i32).to_ne_bytes());
            dmg.extend_from_slice(&(self.height as i32).to_ne_bytes());
            conn.send(self.surface_id, 2, &dmg, None)?;
            conn.send(self.surface_id, 6, &[], None)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WlLockPhase {
    Sleeping,
    IdleOff,
    ManualIdle,
    WaitResume,
    Scanning,
    Password,
}

fn spawn_howdy_scan(user: &str) -> Option<Child> {
    if !std::path::Path::new("/usr/lib/howdy/compare.py").is_file() {
        return None;
    }
    if let Ok(cfg) = std::fs::read_to_string("/etc/howdy/config.ini") {
        if blueprint_domain::security::is_howdy_disabled(&cfg) {
            return None;
        }
    }
    Command::new("/usr/bin/sudo")
        .args([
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
            "/usr/lib/howdy/compare.py",
            user,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

fn verify_pam_pw(user: &str, password: &str) -> bool {
    use std::io::Write;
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

fn pause_dunst_for_lock() -> bool {
    let was = Command::new("dunstctl")
        .arg("is-paused")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
        .unwrap_or(false);
    let _ = Command::new("dunstctl")
        .args(["set-paused", "true"])
        .status();
    was
}

fn restore_dunst_after_lock(was_paused: bool) {
    let _ = Command::new("dunstctl")
        .args(["set-paused", if was_paused { "true" } else { "false" }])
        .status();
}

/// Runs the compositor-enforced Wayland `ext-session-lock-v1` screen lock.
/// If `self_test_ms` is `Some(ms)`, locks the compositor, waits for `ext_session_lock_v1::locked`,
/// holds for `ms` milliseconds, then cleanly unlocks and exits 0 (for automated headless verification).
pub fn run_wayland_lock(
    mode: &str,
    ready_fd: Option<c_int>,
    self_test_ms: Option<u64>,
) -> DomainResult<i32> {
    let user = std::env::var("USER")
        .map_err(|_| DomainError::NotFound("USER environment variable unset".into()))?;
    if user == "guest" {
        return Ok(0);
    }

    let wd = super::wayland::wayland_display_var()?;
    let rt = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
        .join("arch-blueprint");
    let _ = std::fs::create_dir_all(&rt);
    let lock_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(rt.join("screen-lock.active"))
        .map_err(|e| DomainError::Io(e.to_string()))?;
    if unsafe { flock(lock_file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
        if let Some(fd) = ready_fd {
            unsafe {
                let _ = write(fd, b"LOCKED\n".as_ptr().cast::<c_void>(), 7);
                close(fd);
            }
        }
        return Ok(0);
    }

    let mut conn = WlConn::connect(&wd)?;
    let mut xkb = XkbDecoder::new()?;

    // 1. Discover globals via wl_registry.
    let registry_id = conn.alloc_id();
    conn.send(WL_DISPLAY_ID, 1, &registry_id.to_ne_bytes(), None)?;
    let init_events = conn.roundtrip()?;

    let mut compositor_id = 0u32;
    let mut shm_id = 0u32;
    let mut seat_id = 0u32;
    let mut lock_mgr_id = 0u32;
    let mut output_ids: Vec<u32> = Vec::new();

    for ev in init_events {
        if ev.obj_id == registry_id && ev.opcode == 0 {
            let Some(name) = read_u32(&ev.payload, 0) else { continue };
            let Some((iface, next)) = read_wl_string(&ev.payload, 4) else { continue };
            let Some(ver) = read_u32(&ev.payload, next) else { continue };
            let bind_ver = match iface.as_str() {
                "wl_compositor" => ver.min(4),
                "wl_shm" => 1,
                "wl_seat" => ver.min(7),
                "wl_output" => ver.min(3),
                "ext_session_lock_manager_v1" => 1,
                _ => continue,
            };
            let id = conn.alloc_id();
            let mut args = Vec::with_capacity(64);
            args.extend_from_slice(&name.to_ne_bytes());
            push_wl_string(&mut args, &iface);
            args.extend_from_slice(&bind_ver.to_ne_bytes());
            args.extend_from_slice(&id.to_ne_bytes());
            conn.send(registry_id, 0, &args, None)?;
            match iface.as_str() {
                "wl_compositor" => compositor_id = id,
                "wl_shm" => shm_id = id,
                "wl_seat" => seat_id = id,
                "wl_output" => output_ids.push(id),
                "ext_session_lock_manager_v1" => lock_mgr_id = id,
                _ => {}
            }
        }
    }

    if compositor_id == 0 || shm_id == 0 || lock_mgr_id == 0 {
        return Err(DomainError::Unsupported(
            "compositor Wayland tidak mendukung ext-session-lock-v1.".into(),
        ));
    }

    // Roundtrip to receive wl_seat capabilities.
    let seat_events = conn.roundtrip()?;
    let mut keyboard_id = 0u32;
    for ev in seat_events {
        if seat_id != 0 && ev.obj_id == seat_id && ev.opcode == 0 {
            let caps = read_u32(&ev.payload, 0).unwrap_or(0);
            if (caps & WL_SEAT_CAPABILITY_KEYBOARD) != 0 && keyboard_id == 0 {
                keyboard_id = conn.alloc_id();
                conn.send(seat_id, 1, &keyboard_id.to_ne_bytes(), None)?;
            }
        }
    }

    // 2. Acquire compositor-enforced session lock & create lock surfaces for every output.
    let lock_id = conn.alloc_id();
    conn.send(lock_mgr_id, 1, &lock_id.to_ne_bytes(), None)?;

    let mut surfaces: HashMap<u32, LockSurface> = HashMap::new();
    for out_id in output_ids {
        let surf_id = conn.alloc_id();
        conn.send(compositor_id, 0, &surf_id.to_ne_bytes(), None)?;
        let ls_id = conn.alloc_id();
        let mut args = Vec::with_capacity(12);
        args.extend_from_slice(&ls_id.to_ne_bytes());
        args.extend_from_slice(&surf_id.to_ne_bytes());
        args.extend_from_slice(&out_id.to_ne_bytes());
        conn.send(lock_id, 1, &args, None)?;
        surfaces.insert(ls_id, LockSurface::new(surf_id, ls_id));
    }

    let was_paused = if self_test_ms.is_none() {
        pause_dunst_for_lock()
    } else {
        false
    };

    // Wake pipe for SIGUSR1 (resume) / SIGUSR2 (sleep).
    let mut wake_fds = [-1 as c_int; 2];
    if unsafe { pipe(wake_fds.as_mut_ptr()) } != 0 {
        return Err(DomainError::Io("pipe gagal".into()));
    }
    WL_GOT_RESUME.store(false, Ordering::SeqCst);
    WL_GOT_SLEEP.store(false, Ordering::SeqCst);
    WL_WAKE_PIPE_W.store(wake_fds[1], Ordering::SeqCst);
    unsafe {
        signal(SIGUSR1, on_wl_lock_signal);
        signal(SIGUSR2, on_wl_lock_signal);
    }

    let mut locked_confirmed = false;
    let mut finished_rejected = false;
    let mut ready_signaled = false;
    let mut phase = match mode {
        "sleep" => WlLockPhase::Sleeping,
        "idle" => WlLockPhase::IdleOff,
        "resume" => WlLockPhase::WaitResume,
        _ => WlLockPhase::ManualIdle,
    };
    let mut scan_proc: Option<Child> = None;
    let mut scan_started = Instant::now();
    let mut phase_started = Instant::now();
    let mut pw_buf = String::new();
    let mut err_msg: Option<&'static str> = None;
    let mut unlocked = false;
    let mut test_deadline: Option<Instant> = None;

    let redraw_all = |conn: &mut WlConn,
                      surfaces: &mut HashMap<u32, LockSurface>,
                      phase: WlLockPhase,
                      pw_len: usize,
                      err_msg: Option<&str>| {
        let mask_line = format!("{PROMPT_TEXT}{}", "*".repeat(pw_len));
        let lines: Vec<(&str, u32)> = match phase {
            WlLockPhase::Scanning => vec![(SCAN_TEXT, 0x00ff_ffff)],
            WlLockPhase::Password => {
                if let Some(e) = err_msg {
                    vec![(e, 0x00ff_6666), (mask_line.as_str(), 0x00ff_ffff)]
                } else {
                    vec![(mask_line.as_str(), 0x00ff_ffff)]
                }
            }
            _ => Vec::new(),
        };
        for surf in surfaces.values_mut() {
            let _ = surf.render(conn, shm_id, &lines);
        }
    };

    // Wait for initial configure + locked events and run interactive lock loop.
    loop {
        if let Some(dl) = test_deadline {
            if Instant::now() >= dl {
                unlocked = true;
                break;
            }
        }

        if WL_GOT_SLEEP.swap(false, Ordering::SeqCst) {
            if let Some(mut c) = scan_proc.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            pw_buf.clear();
            err_msg = None;
            phase = WlLockPhase::Sleeping;
            redraw_all(&mut conn, &mut surfaces, phase, 0, None);
        }
        if WL_GOT_RESUME.swap(false, Ordering::SeqCst)
            && matches!(phase, WlLockPhase::Sleeping | WlLockPhase::IdleOff)
        {
            phase = WlLockPhase::WaitResume;
            phase_started = Instant::now();
        }

        if phase == WlLockPhase::WaitResume
            && phase_started.elapsed() >= Duration::from_secs_f64(RESUME_WAIT_SECS)
        {
            if let Some(c) = spawn_howdy_scan(&user) {
                scan_proc = Some(c);
                scan_started = Instant::now();
                phase = WlLockPhase::Scanning;
            } else {
                phase = WlLockPhase::Password;
            }
            redraw_all(&mut conn, &mut surfaces, phase, pw_buf.len(), err_msg);
        }

        if phase == WlLockPhase::Scanning {
            if let Some(child) = scan_proc.as_mut() {
                if let Ok(Some(st)) = child.try_wait() {
                    scan_proc = None;
                    if st.success() {
                        eprintln!("LOCK_UNLOCK=FACE");
                        unlocked = true;
                        break;
                    }
                    phase = WlLockPhase::Password;
                    err_msg = None;
                    redraw_all(&mut conn, &mut surfaces, phase, pw_buf.len(), err_msg);
                } else if scan_started.elapsed() >= Duration::from_secs_f64(FACE_TIMEOUT_SECS) {
                    let _ = child.kill();
                    let _ = child.wait();
                    scan_proc = None;
                    phase = WlLockPhase::Password;
                    err_msg = None;
                    redraw_all(&mut conn, &mut surfaces, phase, pw_buf.len(), err_msg);
                }
            }
        }

        let _ = conn.recv_nonblock()?;
        while let Some(ev) = conn.pop_event() {
            if ev.obj_id == WL_DISPLAY_ID && ev.opcode == 0 {
                let msg = parse_wl_display_error(&ev.payload);
                return Err(DomainError::Unsupported(format!(
                    "Wayland locker protocol error: {msg}"
                )));
            } else if ev.obj_id == lock_id && ev.opcode == 0 {
                // ext_session_lock_v1::locked
                locked_confirmed = true;
                if !ready_signaled {
                    ready_signaled = true;
                    if let Some(fd) = ready_fd {
                        unsafe {
                            let _ = write(fd, b"LOCKED\n".as_ptr().cast::<c_void>(), 7);
                            close(fd);
                        }
                    }
                }
                if let Some(ms) = self_test_ms {
                    test_deadline = Some(Instant::now() + Duration::from_millis(ms));
                }
            } else if ev.obj_id == lock_id && ev.opcode == 1 {
                // ext_session_lock_v1::finished (denied by compositor)
                finished_rejected = true;
                break;
            } else if let Some(surf) = surfaces.get_mut(&ev.obj_id) {
                if ev.opcode == 0 {
                    // ext_session_lock_surface_v1::configure(serial, width, height)
                    let serial = read_u32(&ev.payload, 0).unwrap_or(0);
                    let w = read_u32(&ev.payload, 4).unwrap_or(1920);
                    let h = read_u32(&ev.payload, 8).unwrap_or(1200);
                    surf.width = w.max(1);
                    surf.height = h.max(1);
                    surf.configured = true;
                    conn.send(surf.lock_surface_id, 1, &serial.to_ne_bytes(), None)?;
                    redraw_all(&mut conn, &mut surfaces, phase, pw_buf.len(), err_msg);
                }
            } else if keyboard_id != 0 && ev.obj_id == keyboard_id {
                match ev.opcode {
                    0 => {
                        // wl_keyboard::keymap(format, fd, size)
                        let size = read_u32(&ev.payload, 4).unwrap_or(0);
                        if let Some(fd) = conn.pop_fd() {
                            xkb.load_keymap_fd(fd, size);
                        }
                    }
                    4 => {
                        // wl_keyboard::modifiers(serial, depressed, latched, locked, group)
                        let dep = read_u32(&ev.payload, 4).unwrap_or(0);
                        let lat = read_u32(&ev.payload, 8).unwrap_or(0);
                        let loc = read_u32(&ev.payload, 12).unwrap_or(0);
                        let grp = read_u32(&ev.payload, 16).unwrap_or(0);
                        xkb.update_mods(dep, lat, loc, grp);
                    }
                    3 => {
                        // wl_keyboard::key(serial, time, key, state)
                        let key = read_u32(&ev.payload, 8).unwrap_or(0);
                        let state = read_u32(&ev.payload, 12).unwrap_or(0);
                        if state != WL_KEYBOARD_KEY_STATE_PRESSED {
                            continue;
                        }
                        let (sym, text, ctrl) = xkb.decode_key(key);
                        match phase {
                            WlLockPhase::Sleeping
                            | WlLockPhase::IdleOff
                            | WlLockPhase::ManualIdle
                            | WlLockPhase::WaitResume => {
                                let skip = matches!(sym, XKB_KEY_ESCAPE | XKB_KEY_TAB);
                                if !skip {
                                    if let Some(c) = spawn_howdy_scan(&user) {
                                        scan_proc = Some(c);
                                        scan_started = Instant::now();
                                        phase = WlLockPhase::Scanning;
                                        err_msg = None;
                                        redraw_all(&mut conn, &mut surfaces, phase, 0, None);
                                        continue;
                                    }
                                }
                                phase = WlLockPhase::Password;
                                err_msg = None;
                                redraw_all(&mut conn, &mut surfaces, phase, pw_buf.len(), None);
                            }
                            WlLockPhase::Scanning => {
                                if matches!(
                                    sym,
                                    XKB_KEY_ESCAPE | XKB_KEY_TAB | XKB_KEY_RETURN | XKB_KEY_KP_ENTER
                                ) {
                                    if let Some(mut c) = scan_proc.take() {
                                        let _ = c.kill();
                                        let _ = c.wait();
                                    }
                                    phase = WlLockPhase::Password;
                                    err_msg = None;
                                    redraw_all(&mut conn, &mut surfaces, phase, pw_buf.len(), None);
                                }
                            }
                            WlLockPhase::Password => {
                                if sym == XKB_KEY_RETURN || sym == XKB_KEY_KP_ENTER {
                                    if pw_buf.is_empty() {
                                        if let Some(c) = spawn_howdy_scan(&user) {
                                            scan_proc = Some(c);
                                            scan_started = Instant::now();
                                            phase = WlLockPhase::Scanning;
                                            err_msg = None;
                                            redraw_all(&mut conn, &mut surfaces, phase, 0, None);
                                        }
                                    } else {
                                        let entered = std::mem::take(&mut pw_buf);
                                        if verify_pam_pw(&user, &entered) {
                                            eprintln!("LOCK_UNLOCK=PASSWORD");
                                            unlocked = true;
                                            break;
                                        }
                                        err_msg = Some("Authentication failed.");
                                        redraw_all(&mut conn, &mut surfaces, phase, 0, err_msg);
                                    }
                                } else if sym == XKB_KEY_BACKSPACE {
                                    if !pw_buf.is_empty() {
                                        pw_buf.pop();
                                        redraw_all(
                                            &mut conn,
                                            &mut surfaces,
                                            phase,
                                            pw_buf.len(),
                                            err_msg,
                                        );
                                    }
                                } else if sym == XKB_KEY_ESCAPE
                                    || (ctrl
                                        && matches!(
                                            text.to_ascii_lowercase().as_str(),
                                            "u" | "c" | "\x15" | "\x03"
                                        ))
                                {
                                    pw_buf.clear();
                                    err_msg = None;
                                    redraw_all(&mut conn, &mut surfaces, phase, 0, None);
                                } else if !ctrl && !text.is_empty() {
                                    let mut changed = false;
                                    for ch in text.chars() {
                                        if ch as u32 >= 32 && ch != '\x7f' {
                                            pw_buf.push(ch);
                                            changed = true;
                                        }
                                    }
                                    if changed {
                                        err_msg = None;
                                        redraw_all(
                                            &mut conn,
                                            &mut surfaces,
                                            phase,
                                            pw_buf.len(),
                                            None,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        if unlocked || finished_rejected {
            break;
        }

        let timeout_ms = if matches!(phase, WlLockPhase::Scanning | WlLockPhase::WaitResume)
            || self_test_ms.is_some()
        {
            30
        } else {
            200
        };
        let mut fds = [
            WlPollFd {
                fd: conn.fd(),
                events: POLLIN,
                revents: 0,
            },
            WlPollFd {
                fd: wake_fds[0],
                events: POLLIN,
                revents: 0,
            },
        ];
        unsafe {
            let rc = poll(fds.as_mut_ptr(), 2, timeout_ms);
            if rc > 0 && (fds[1].revents & POLLIN) != 0 {
                let mut drain = [0u8; 32];
                let _ = read(wake_fds[0], drain.as_mut_ptr().cast::<c_void>(), drain.len());
            }
        }
    }

    WL_WAKE_PIPE_W.store(-1, Ordering::SeqCst);
    if let Some(mut c) = scan_proc.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    if unlocked && locked_confirmed {
        // ext_session_lock_v1::unlock_and_destroy (opcode 2) + roundtrip so compositor unlocks cleanly.
        let _ = conn.send(lock_id, 2, &[], None);
        let _ = conn.roundtrip();
    } else {
        let _ = conn.send(lock_id, 0, &[], None);
    }
    for surf in surfaces.values_mut() {
        surf.release_shm(&conn);
        let _ = conn.send(surf.lock_surface_id, 0, &[], None);
        let _ = conn.send(surf.surface_id, 0, &[], None);
    }
    if self_test_ms.is_none() {
        restore_dunst_after_lock(was_paused);
    }
    unsafe {
        close(wake_fds[0]);
        close(wake_fds[1]);
        flock(lock_file.as_raw_fd(), LOCK_UN);
    }

    if finished_rejected && !unlocked {
        return Err(DomainError::Unsupported(
            "compositor menolak ext-session-lock-v1 (mungkin sesi sudah terkunci).".into(),
        ));
    }
    Ok(if unlocked { 0 } else { 1 })
}
