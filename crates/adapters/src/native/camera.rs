use std::collections::BTreeMap;
use std::env;
use std::ffi::{c_char, c_int, c_long, c_ulong, c_void, CStr, CString};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use blueprint_domain::ai::{
    next_camera_shortcut_level, parse_camera_args, CameraAction, CameraBlurLevel, CameraTarget,
    CAMERA_EYE_MODEL_SHA, CAMERA_FACE_SHA, CAMERA_FPS, CAMERA_GROUP, CAMERA_HEIGHT, CAMERA_HELP,
    CAMERA_LABEL, CAMERA_MODEL_ID, CAMERA_MODEL_SHA, CAMERA_RGB_PATH, CAMERA_VENDOR_ID,
    CAMERA_WIDTH,
};
use blueprint_domain::sync::escape_json_string;
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::{
    current_uid, random_hex_16, read_proc_identity, send_sigterm, sha256_hex, wait_fd_readable,
    x11_server_identity, FileLockGuard,
};

const CAMERA_RVM_SHA: &str = "88d4531297118f595bf2fd60f6f566aec2e559393802d1f436c380f0cbbd2828";
const CAMERA_RVM_FILE: &str = "rvm_mobilenetv3_fp32.onnx";

const CLIENT_USAGE: u32 = 0x10E0_0001;
const VIDIOC_G_CTRL: c_ulong = 0xC008_561B;
const VIDIOC_S_CTRL: c_ulong = 0xC008_561C;
const VIDIOC_SUBSCRIBE_EVENT: c_ulong = 0x4020_565A;
const VIDIOC_DQEVENT: c_ulong = 0x8088_5659;
const V4L2_CID_SUSTAIN_FRAMERATE: u32 = 0x0098_F901;

const POLLPRI: i16 = 0x0002;
const PR_SET_PDEATHSIG: c_int = 1;
const SIGHUP: c_int = 1;
const SIGINT: c_int = 2;
const SIGTERM: c_int = 15;
const O_NONBLOCK: c_int = 0o4000;

static CAM_STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_cam_stop(_sig: c_int) {
    CAM_STOP.store(true, Ordering::SeqCst);
}

#[repr(C)]
struct V4l2Control {
    id: u32,
    value: i32,
}

#[repr(C)]
struct V4l2EventSubscription {
    event_type: u32,
    id: u32,
    flags: u32,
    reserved: [u32; 5],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct V4l2Event {
    event_type: u32,
    _pad: u32,
    data: [u64; 8],
    pending: u32,
    sequence: u32,
    timestamp: [c_long; 2],
    id: u32,
    reserved: [u32; 8],
    _tail_pad: u32,
}

// Compile-time ABI check matching Linux x86_64 `struct v4l2_event` (136 bytes).
const _: () = assert!(std::mem::size_of::<V4l2Event>() == 136);

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

#[repr(C)]
struct Passwd {
    pw_name: *const c_char,
    pw_passwd: *const c_char,
    pw_uid: u32,
    pw_gid: u32,
    pw_gecos: *const c_char,
    pw_dir: *const c_char,
    pw_shell: *const c_char,
}

#[repr(C)]
struct Group {
    gr_name: *const c_char,
    gr_passwd: *const c_char,
    gr_gid: u32,
    gr_mem: *const *const c_char,
}

extern "C" {
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn prctl(option: c_int, arg2: c_ulong, arg3: c_ulong, arg4: c_ulong, arg5: c_ulong) -> c_int;
    fn getppid() -> c_int;
    fn getgid() -> u32;
    fn getegid() -> u32;
    fn getgroups(size: c_int, list: *mut u32) -> c_int;
    fn getgrnam(name: *const c_char) -> *const Group;
    fn getpwuid(uid: u32) -> *const Passwd;
    fn setsid() -> c_int;
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
}

// --- Native OpenCV 5.1.0 + MediaPipe C API kernel FFI (lazy dlopen, zero DT_NEEDED overhead) ---

mod ml_ffi {
    use super::*;
    use crate::native::posix::DlLib;
    use std::sync::OnceLock;

    type FnBgrToI420 = unsafe extern "C" fn(*const u8, c_int, c_int, *mut u8) -> c_int;
    type FnBlurCreate = unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> *mut c_void;
    type FnBlurDestroy = unsafe extern "C" fn(*mut c_void);
    type FnBlurProcess =
        unsafe extern "C" fn(*mut c_void, *mut u8, c_int, c_int, c_int, *mut c_char, usize) -> c_int;
    type FnFramingCreate = unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> *mut c_void;
    type FnFramingDestroy = unsafe extern "C" fn(*mut c_void);
    type FnFramingProcess = unsafe extern "C" fn(
        *mut c_void,
        *mut u8,
        c_int,
        c_int,
        f64,
        *mut c_int,
        *mut f64,
        *mut c_char,
        usize,
    ) -> c_int;
    type FnEyeCreate = unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> *mut c_void;
    type FnEyeReset = unsafe extern "C" fn(*mut c_void);
    type FnEyeDestroy = unsafe extern "C" fn(*mut c_void);
    type FnEyeProcess = unsafe extern "C" fn(
        *mut c_void,
        *mut u8,
        c_int,
        c_int,
        f64,
        *mut c_int,
        *mut c_char,
        usize,
    ) -> c_int;
    type FnOcrRecognize = unsafe extern "C" fn(
        *const c_char, *const c_char, *const c_char, *const *const c_char, usize,
        *mut c_char, usize, *mut usize, *mut c_char, usize,
    ) -> c_int;

    struct CameraMlLib {
        bgr_to_i420: FnBgrToI420,
        blur_create: FnBlurCreate,
        blur_destroy: FnBlurDestroy,
        blur_process: FnBlurProcess,
        framing_create: FnFramingCreate,
        framing_destroy: FnFramingDestroy,
        framing_process: FnFramingProcess,
        eye_create: FnEyeCreate,
        eye_reset: FnEyeReset,
        eye_destroy: FnEyeDestroy,
        eye_process: FnEyeProcess,
        ocr_recognize: FnOcrRecognize,
        _lib: DlLib,
    }

    // SAFETY: Function pointers loaded from an immutable process-lifetime shared library.
    unsafe impl Send for CameraMlLib {}
    unsafe impl Sync for CameraMlLib {}

    static ML_LIB: OnceLock<Result<CameraMlLib, String>> = OnceLock::new();

    fn candidate_paths() -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Some(home) = env::var_os("HOME") {
            out.push(PathBuf::from(home).join(".local/lib/blueprint/libbp_camera_ml.so"));
        }
        if let Ok(exe) = env::current_exe() {
            if let Some(dir) = exe.parent() {
                out.push(dir.join("libbp_camera_ml.so"));
            }
        }
        if let Some(build_path) = option_env!("BP_CAMERA_ML_BUILD_PATH") {
            out.push(PathBuf::from(build_path));
        }
        out
    }

    pub(super) fn open_compatible(path: &Path) -> DomainResult<DlLib> {
        let lib = DlLib::open(&path.to_string_lossy())?;
        let version = unsafe {
            let get_version: unsafe extern "C" fn() -> u32 = lib.symbol("bp_camera_ml_abi_version")?;
            get_version()
        };
        if version != 3 {
            return Err(DomainError::Unsupported(format!(
                "camera ML ABI {version} at {}, expected 3", path.display()
            )));
        }
        Ok(lib)
    }

    fn load_lib() -> DomainResult<&'static CameraMlLib> {
        let res = ML_LIB.get_or_init(|| {
            let mut last_err = String::from("binary dibangun tanpa OpenCV5 camera ML backend.");
            for cand in candidate_paths() {
                if !cand.is_file() {
                    continue;
                }
                let lib = match open_compatible(&cand) {
                    Ok(l) => l,
                    Err(e) => {
                        last_err = e.to_string();
                        continue;
                    }
                };
                let loaded = unsafe {
                    (|| -> DomainResult<CameraMlLib> {
                        Ok(CameraMlLib {
                            bgr_to_i420: lib.symbol("bp_cam_bgr_to_i420")?,
                            blur_create: lib.symbol("bp_cam_blur_create")?,
                            blur_destroy: lib.symbol("bp_cam_blur_destroy")?,
                            blur_process: lib.symbol("bp_cam_blur_process")?,
                            framing_create: lib.symbol("bp_cam_framing_create")?,
                            framing_destroy: lib.symbol("bp_cam_framing_destroy")?,
                            framing_process: lib.symbol("bp_cam_framing_process")?,
                            eye_create: lib.symbol("bp_cam_eye_create")?,
                            eye_reset: lib.symbol("bp_cam_eye_reset")?,
                            eye_destroy: lib.symbol("bp_cam_eye_destroy")?,
                            eye_process: lib.symbol("bp_cam_eye_process")?,
                            ocr_recognize: lib.symbol("bp_ocr_recognize_v2")?,
                            _lib: lib,
                        })
                    })()
                };
                match loaded {
                    Ok(api) => return Ok(api),
                    Err(e) => last_err = e.to_string(),
                }
            }
            Err(last_err)
        });
        res.as_ref().map_err(|e| DomainError::Unsupported(e.clone()))
    }

    fn read_err(buf: &[c_char]) -> String {
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn bgr_to_i420(bgr: &[u8], w: usize, h: usize, out: &mut [u8]) -> DomainResult<()> {
        if bgr.len() != w * h * 3 || out.len() != w * h * 3 / 2 {
            return Err(DomainError::InvalidArgument(
                "ukuran buffer frame tidak cocok".into(),
            ));
        }
        let lib = load_lib()?;
        let rc = unsafe { (lib.bgr_to_i420)(bgr.as_ptr(), w as c_int, h as c_int, out.as_mut_ptr()) };
        if rc != 0 {
            return Err(DomainError::Unsupported("konversi BGR->YUV_I420 gagal.".into()));
        }
        Ok(())
    }

    pub struct BlurKernel {
        lib: &'static CameraMlLib,
        ptr: *mut c_void,
    }

    impl BlurKernel {
        pub fn new(model: &Path) -> DomainResult<Self> {
            let lib = load_lib()?;
            let c_path = CString::new(model.to_string_lossy().as_bytes())
                .map_err(|_| DomainError::InvalidArgument("path model invalid".into()))?;
            let mut err = [0 as c_char; 512];
            let ptr = unsafe { (lib.blur_create)(c_path.as_ptr(), err.as_mut_ptr(), err.len()) };
            if ptr.is_null() {
                return Err(DomainError::Unsupported(read_err(&err)));
            }
            Ok(Self { lib, ptr })
        }

        pub fn process(
            &mut self,
            bgr: &mut [u8],
            w: usize,
            h: usize,
            level: CameraBlurLevel,
        ) -> DomainResult<()> {
            let mut err = [0 as c_char; 512];
            let rc = unsafe {
                (self.lib.blur_process)(
                    self.ptr,
                    bgr.as_mut_ptr(),
                    w as c_int,
                    h as c_int,
                    level.as_u8() as c_int,
                    err.as_mut_ptr(),
                    err.len(),
                )
            };
            if rc != 0 {
                return Err(DomainError::Unsupported(read_err(&err)));
            }
            Ok(())
        }
    }

    impl Drop for BlurKernel {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                unsafe { (self.lib.blur_destroy)(self.ptr) };
                self.ptr = std::ptr::null_mut();
            }
        }
    }

    pub struct FramingKernel {
        lib: &'static CameraMlLib,
        ptr: *mut c_void,
    }

    impl FramingKernel {
        pub fn new(model: &Path) -> DomainResult<Self> {
            let lib = load_lib()?;
            let c_path = CString::new(model.to_string_lossy().as_bytes())
                .map_err(|_| DomainError::InvalidArgument("path model framing invalid".into()))?;
            let mut err = [0 as c_char; 512];
            let ptr =
                unsafe { (lib.framing_create)(c_path.as_ptr(), err.as_mut_ptr(), err.len()) };
            if ptr.is_null() {
                return Err(DomainError::Unsupported(read_err(&err)));
            }
            Ok(Self { lib, ptr })
        }

        pub fn process(
            &mut self,
            bgr: &mut [u8],
            w: usize,
            h: usize,
            now_sec: f64,
        ) -> DomainResult<(&'static str, f64)> {
            let mut err = [0 as c_char; 512];
            let mut st: c_int = 0;
            let mut zoom: f64 = 1.0;
            let rc = unsafe {
                (self.lib.framing_process)(
                    self.ptr,
                    bgr.as_mut_ptr(),
                    w as c_int,
                    h as c_int,
                    now_sec,
                    &mut st,
                    &mut zoom,
                    err.as_mut_ptr(),
                    err.len(),
                )
            };
            if rc != 0 {
                return Err(DomainError::Unsupported(read_err(&err)));
            }
            let label = match st {
                1 => "TRACKING",
                2 => "LOST",
                _ => "SEARCHING",
            };
            Ok((label, zoom))
        }
    }

    impl Drop for FramingKernel {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                unsafe { (self.lib.framing_destroy)(self.ptr) };
                self.ptr = std::ptr::null_mut();
            }
        }
    }

    pub struct EyeKernel {
        lib: &'static CameraMlLib,
        ptr: *mut c_void,
    }

    impl EyeKernel {
        pub fn new(model: &Path) -> DomainResult<Self> {
            let lib = load_lib()?;
            let c_path = CString::new(model.to_string_lossy().as_bytes())
                .map_err(|_| DomainError::InvalidArgument("path model eye invalid".into()))?;
            let mut err = [0 as c_char; 512];
            let ptr = unsafe { (lib.eye_create)(c_path.as_ptr(), err.as_mut_ptr(), err.len()) };
            if ptr.is_null() {
                return Err(DomainError::Unsupported(read_err(&err)));
            }
            Ok(Self { lib, ptr })
        }

        pub fn reset(&mut self) {
            unsafe { (self.lib.eye_reset)(self.ptr) };
        }

        pub fn process(
            &mut self,
            bgr: &mut [u8],
            w: usize,
            h: usize,
            now_sec: f64,
        ) -> DomainResult<&'static str> {
            let mut err = [0 as c_char; 512];
            let mut st: c_int = 0;
            let rc = unsafe {
                (self.lib.eye_process)(
                    self.ptr,
                    bgr.as_mut_ptr(),
                    w as c_int,
                    h as c_int,
                    now_sec,
                    &mut st,
                    err.as_mut_ptr(),
                    err.len(),
                )
            };
            if rc != 0 {
                return Err(DomainError::Unsupported(read_err(&err)));
            }
            Ok(if st == 1 { "FACE_FOUND" } else { "NO_FACE" })
        }
    }

    impl Drop for EyeKernel {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                unsafe { (self.lib.eye_destroy)(self.ptr) };
                self.ptr = std::ptr::null_mut();
            }
        }
    }

    pub fn ocr_recognize(
        image: &Path,
        det_model: &Path,
        rec_model: &Path,
        chars_json: &Path,
    ) -> DomainResult<String> {
        let lib = load_lib()?;
        let to_c = |p: &Path| {
            CString::new(p.to_string_lossy().as_bytes())
                .map_err(|_| DomainError::InvalidArgument("path OCR tidak valid".into()))
        };
        let c_img = to_c(image)?;
        let c_det = to_c(det_model)?;
        let c_rec = to_c(rec_model)?;
        let table = fs::read_to_string(chars_json)
            .map_err(|e| DomainError::Io(format!("{}: {e}", chars_json.display())))?;
        let alphabet = JsonParser::string_array(&table)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| DomainError::InvalidArgument("tabel karakter OCR tidak valid".into()))?;
        let alphabet = alphabet.into_iter().map(CString::new).collect::<Result<Vec<_>, _>>()
            .map_err(|_| DomainError::InvalidArgument("tabel karakter OCR berisi NUL".into()))?;
        let pointers: Vec<_> = alphabet.iter().map(|s| s.as_ptr()).collect();
        let mut out = vec![0 as c_char; 256 * 1024];
        let mut err = [0 as c_char; 512];
        let mut required = 0;
        let recognize = |out: &mut [c_char], required: &mut usize, err: &mut [c_char]| unsafe {
            (lib.ocr_recognize)(
                c_img.as_ptr(), c_det.as_ptr(), c_rec.as_ptr(), pointers.as_ptr(), pointers.len(),
                out.as_mut_ptr(), out.len(), required, err.as_mut_ptr(), err.len(),
            )
        };
        let mut rc = recognize(&mut out, &mut required, &mut err);
        if rc == -2 && required > out.len() {
            out.try_reserve_exact(required - out.len())
                .map_err(|e| DomainError::Io(format!("alokasi buffer OCR: {e}")))?;
            out.resize(required, 0);
            rc = recognize(&mut out, &mut required, &mut err);
        }
        if rc != 0 {
            return Err(DomainError::Unsupported(read_err(&err)));
        }
        Ok(read_err(&out))
    }
}

use ml_ffi::{bgr_to_i420, BlurKernel, EyeKernel, FramingKernel};

pub(crate) fn native_ocr_recognize(
    image: &Path,
    det_model: &Path,
    rec_model: &Path,
    chars_json: &Path,
) -> DomainResult<String> {
    ml_ffi::ocr_recognize(image, det_model, rec_model, chars_json)
}

fn verify_blur_model_sha(path: &Path) -> DomainResult<()> {
    let expected = if path.extension().and_then(|e| e.to_str()) == Some("onnx") {
        CAMERA_RVM_SHA
    } else {
        CAMERA_MODEL_SHA
    };
    verify_sha(
        path,
        expected,
        "checksum model salah; apply ulang model canonical, tidak fallback raw.",
    )
}

fn resolve_blur_model(home: &Path) -> DomainResult<PathBuf> {
    let assets = home.join("bin/.ai");
    let has_ort = Path::new("/usr/lib/libonnxruntime.so.1").is_file()
        || Path::new("/usr/lib/libonnxruntime.so").is_file();
    if has_ort {
        let rvm_candidates = [
            assets.join(CAMERA_RVM_FILE),
            home.join("projects/arch-blueprint/desired/host/zenbook/camera").join(CAMERA_RVM_FILE),
        ];
        for cand in rvm_candidates {
            if cand.is_file() && verify_sha(&cand, CAMERA_RVM_SHA, "rvm sha mismatch").is_ok() {
                return Ok(cand);
            }
        }
    }
    let fallback = assets.join("selfie_segmenter_landscape.tflite");
    verify_sha(
        &fallback,
        CAMERA_MODEL_SHA,
        "checksum model salah; apply ulang model canonical, tidak fallback raw.",
    )?;
    Ok(fallback)
}

/// Fast pure-Rust BT.601 BGR24 -> YUV420P (I420) conversion so RAW/idle Camera AI
/// never needs to `dlopen` `libbp_camera_ml.so` or OpenCV5 (saves ~100 MiB RAM when RAW/idle).
pub fn bgr24_to_i420_pure(bgr: &[u8], w: usize, h: usize, out: &mut [u8]) -> DomainResult<()> {
    if bgr.len() != w * h * 3 || out.len() != w * h * 3 / 2 || !w.is_multiple_of(2) || !h.is_multiple_of(2) {
        return Err(DomainError::InvalidArgument(
            "ukuran buffer frame tidak cocok".into(),
        ));
    }
    let y_size = w * h;
    let uv_size = y_size / 4;
    let (y_plane, uv_planes) = out.split_at_mut(y_size);
    let (u_plane, v_plane) = uv_planes.split_at_mut(uv_size);

    for row in 0..h {
        let row_bgr = &bgr[row * w * 3..(row + 1) * w * 3];
        let row_y = &mut y_plane[row * w..(row + 1) * w];
        for (&[b, g, r], dst) in row_bgr.as_chunks::<3>().0.iter().zip(row_y.iter_mut()) {
            let y = ((66 * i32::from(r) + 129 * i32::from(g) + 25 * i32::from(b) + 128) >> 8) + 16;
            *dst = y.clamp(0, 255) as u8;
        }
    }

    let half_w = w / 2;
    let half_h = h / 2;
    let stride = w * 3;
    for by in 0..half_h {
        let r0 = by * 2 * stride;
        let r1 = (by * 2 + 1) * stride;
        let uv_row = by * half_w;
        for bx in 0..half_w {
            let c0 = bx * 6;
            let b_sum = bgr[r0 + c0] as i32
                + bgr[r0 + c0 + 3] as i32
                + bgr[r1 + c0] as i32
                + bgr[r1 + c0 + 3] as i32;
            let g_sum = bgr[r0 + c0 + 1] as i32
                + bgr[r0 + c0 + 4] as i32
                + bgr[r1 + c0 + 1] as i32
                + bgr[r1 + c0 + 4] as i32;
            let r_sum = bgr[r0 + c0 + 2] as i32
                + bgr[r0 + c0 + 5] as i32
                + bgr[r1 + c0 + 2] as i32
                + bgr[r1 + c0 + 5] as i32;
            let b = b_sum >> 2;
            let g = g_sum >> 2;
            let r = r_sum >> 2;
            let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
            let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
            u_plane[uv_row + bx] = u.clamp(0, 255) as u8;
            v_plane[uv_row + bx] = v.clamp(0, 255) as u8;
        }
    }
    Ok(())
}

/// Check the native contract before publishing an installed camera library.
pub fn verify_camera_ml_abi(path: &Path) -> DomainResult<()> {
    ml_ffi::open_compatible(path).map(drop)
}

// Keep installation relocatable even when Cargo separates the build and target directories.
#[cfg(has_camera_ml)]
pub const BUNDLED_CAMERA_ML: Option<&[u8]> = Some(include_bytes!(env!("BP_CAMERA_ML_BUILD_PATH")));
#[cfg(not(has_camera_ml))]
pub const BUNDLED_CAMERA_ML: Option<&[u8]> = None;

/// Runs a synthetic single-frame probe through all three native ML kernels (blur, framing, eye).
pub fn probe_ml_kernels(blur_model: &Path, face_model: &Path, eye_model: &Path) -> DomainResult<()> {
    let w = 640usize;
    let h = 360usize;
    let mut frame = vec![0u8; w * h * 3];
    let mut yuv = vec![0u8; w * h * 3 / 2];

    let mut blur = BlurKernel::new(blur_model)?;
    blur.process(&mut frame, w, h, CameraBlurLevel::Soft)?;
    blur.process(&mut frame, w, h, CameraBlurLevel::Strong)?;

    let mut framing = FramingKernel::new(face_model)?;
    let (track_state, zoom) = framing.process(&mut frame, w, h, 0.1)?;
    if track_state.is_empty() || zoom < 1.0 {
        return Err(DomainError::Unsupported("framing output invalid".into()));
    }

    let mut eye = EyeKernel::new(eye_model)?;
    let eye_state = eye.process(&mut frame, w, h, 0.1)?;
    if eye_state.is_empty() {
        return Err(DomainError::Unsupported("eye output invalid".into()));
    }

    bgr_to_i420(&frame, w, h, &mut yuv)?;
    Ok(())
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

fn verify_sha(path: &Path, expected: &str, err_msg: &str) -> DomainResult<()> {
    let meta = fs::symlink_metadata(path).map_err(|_| DomainError::NotFound(err_msg.into()))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(DomainError::Unsupported(err_msg.into()));
    }
    let bytes = fs::read(path).map_err(|_| DomainError::Unsupported(err_msg.into()))?;
    if sha256_hex(&bytes) != expected {
        return Err(DomainError::Unsupported(err_msg.into()));
    }
    Ok(())
}

fn home_dir() -> DomainResult<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))
}

fn recovery_path(home: &Path) -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/state"))
        .join("arch-blueprint/ai-camera/node.json")
}

fn boot_id() -> DomainResult<String> {
    fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map(|s| s.trim().to_string())
        .map_err(|e| DomainError::Io(format!("read boot_id: {e}")))
}

fn current_session() -> DomainResult<String> {
    if super::wayland::is_wayland_active() {
        let (_, pid, start) = super::wayland::wayland_session_identity()?;
        return Ok(format!("wl:{pid}:{start}"));
    }
    let display = env::var("DISPLAY").unwrap_or_default();
    let (_, pid, start) = x11_server_identity(&display)?;
    Ok(format!("{pid}:{start}"))
}

fn run_cmd_capture(program: &str, args: &[&str]) -> DomainResult<String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| DomainError::Io(format!("{program}: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Err(DomainError::Unsupported(format!(
            "{program}: {}",
            if stderr.is_empty() { stdout } else { stderr }
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn read_json_obj(path: &Path) -> BTreeMap<String, JsonVal> {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| JsonParser::parse(&t))
        .and_then(|v| match v {
            JsonVal::Obj(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

fn save_json_atomic(path: &Path, json: &str) -> DomainResult<()> {
    if is_symlink(path) {
        return Err(DomainError::Unsupported("receipt berupa symlink.".into()));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", parent.display())))?;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    let tmp = path.with_file_name(format!(
        "{}.{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    fs::write(&tmp, json).map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
    fs::rename(&tmp, path)
        .map_err(|e| DomainError::Io(format!("rename {}: {e}", path.display())))?;
    Ok(())
}

fn raw_source() -> DomainResult<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir("/sys/class/video4linux")
        .map_err(|e| DomainError::Io(format!("read /sys/class/video4linux: {e}")))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("video"))
        })
        .collect();
    entries.sort();

    let mut matches = Vec::new();
    for path in entries {
        let info = match run_cmd_capture(
            "udevadm",
            &["info", "--query=property", &format!("--path={}", path.display())],
        ) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let mut props = BTreeMap::new();
        for line in info.lines() {
            if let Some((k, v)) = line.split_once('=') {
                props.insert(k, v);
            }
        }
        let idx = fs::read_to_string(path.join("index"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if props.get("ID_PATH").copied() == Some(CAMERA_RGB_PATH)
            && props.get("ID_VENDOR_ID").copied() == Some(CAMERA_VENDOR_ID)
            && props.get("ID_MODEL_ID").copied() == Some(CAMERA_MODEL_ID)
            && idx == "0"
        {
            if let Some(name) = path.file_name() {
                matches.push(Path::new("/dev").join(name));
            }
        }
    }
    if matches.len() != 1 {
        return Err(DomainError::Unsupported(
            "RGB onboard ASUS tidak ditemukan secara unik; IR tidak digunakan sebagai fallback."
                .into(),
        ));
    }
    Ok(matches.remove(0))
}

fn worker_alive(record: &BTreeMap<String, JsonVal>) -> bool {
    let Some(pid) = record.get("pid").and_then(JsonVal::as_i64) else {
        return false;
    };
    let Some(start) = record.get("start").and_then(JsonVal::as_str) else {
        return false;
    };
    let Some(token) = record.get("token").and_then(JsonVal::as_str) else {
        return false;
    };
    let Some(proc) = read_proc_identity(pid as i32) else {
        return false;
    };
    proc.start_time == start
        && proc.cmdline.iter().any(|a| a == "_watch")
        && proc.cmdline.iter().any(|a| a == token)
}

fn group_info(name: &str) -> DomainResult<(u32, bool)> {
    let cname = CString::new(name).unwrap();
    let ptr = unsafe { getgrnam(cname.as_ptr()) };
    if ptr.is_null() {
        return Err(DomainError::NotFound(format!("group `{name}` tidak ada.")));
    }
    let gid = unsafe { (*ptr).gr_gid };
    let has_members = unsafe { !(*ptr).gr_mem.is_null() && !(*(*ptr).gr_mem).is_null() };
    Ok((gid, has_members))
}

fn current_username() -> DomainResult<String> {
    let pw = unsafe { getpwuid(current_uid()) };
    if pw.is_null() || unsafe { (*pw).pw_name.is_null() } {
        return Err(DomainError::NotFound("username operator tidak ditemukan.".into()));
    }
    Ok(unsafe { CStr::from_ptr((*pw).pw_name) }
        .to_string_lossy()
        .into_owned())
}

fn current_groups() -> Vec<u32> {
    let mut buf = vec![0u32; 64];
    let n = unsafe { getgroups(buf.len() as c_int, buf.as_mut_ptr()) };
    if n > 0 {
        buf.truncate(n as usize);
        buf
    } else {
        Vec::new()
    }
}

fn recover_node(home: &Path) -> DomainResult<()> {
    let rec_path = recovery_path(home);
    let record = read_json_obj(&rec_path);
    if record.is_empty() {
        return Ok(());
    }
    if record.get("uid").and_then(JsonVal::as_i64) != Some(current_uid() as i64) {
        return Err(DomainError::Unsupported(
            "recovery node bukan milik controller ini.".into(),
        ));
    }
    if record.get("boot").and_then(JsonVal::as_str) != Some(boot_id()?.as_str()) {
        let _ = fs::remove_file(&rec_path);
        return Ok(());
    }
    if let (Some(pid), Some(start)) = (
        record.get("pid").and_then(JsonVal::as_i64),
        record.get("start").and_then(JsonVal::as_str),
    ) {
        if let Some(info) = read_proc_identity(pid as i32) {
            if info.start_time == start {
                return Err(DomainError::Unsupported(
                    "owner node masih hidup; tidak mengambil alih proses lain.".into(),
                ));
            }
        }
    }
    let name = record.get("name").and_then(JsonVal::as_str).unwrap_or("");
    if !name.starts_with("video") || !name[5..].chars().all(|c| c.is_ascii_digit()) || name.len() <= 5 {
        return Err(DomainError::Unsupported(
            "nama node recovery tidak valid.".into(),
        ));
    }
    let node = Path::new("/dev").join(name);
    if node.exists() {
        let meta = fs::metadata(&node)
            .map_err(|e| DomainError::Io(format!("stat {}: {e}", node.display())))?;
        let sys_name = fs::read_to_string(Path::new("/sys/class/video4linux").join(name).join("name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if !meta.file_type().is_char_device()
            || Some(meta.rdev() as i64) != record.get("rdev").and_then(JsonVal::as_i64)
            || sys_name != CAMERA_LABEL
        {
            return Err(DomainError::Unsupported(
                "identitas node recovery berubah; tidak menghapus device asing.".into(),
            ));
        }
        let node_s = node.to_string_lossy().into_owned();
        let _ = run_cmd_capture("sudo", &["-n", "v4l2loopback-ctl", "query", &node_s])?;
        if run_cmd_capture("sudo", &["-n", "v4l2loopback-ctl", "delete", &node_s]).is_err()
            && node.exists()
        {
            // Node may still be held open by an idle PipeWire/WirePlumber probe; V4l2Output::open
            // will safely adopt this verified virtual Camera AI node when starting.
            return Ok(());
        }
        if node.exists() {
            return Ok(());
        }
    }
    let _ = fs::remove_file(&rec_path);
    Ok(())
}

/// Scans `/proc/<pid>/fd` (current user) to identify which application has opened `/dev/videoN`.
fn detect_camera_client(target_rdev: u64) -> String {
    let my_pid = std::process::id();
    let my_uid = current_uid();
    let Ok(proc_rd) = fs::read_dir("/proc") else {
        return "-".into();
    };
    let mut fallback_pw = None;
    for entry in proc_rd.flatten() {
        let name = entry.file_name();
        let Some(pid_s) = name.to_str() else { continue };
        let Ok(pid) = pid_s.parse::<u32>() else { continue };
        if pid == my_pid {
            continue;
        }
        let p_path = entry.path();
        if fs::metadata(&p_path).map(|m| m.uid()).unwrap_or(u32::MAX) != my_uid {
            continue;
        }
        let Ok(fd_rd) = fs::read_dir(p_path.join("fd")) else { continue };
        let mut holds_node = false;
        for fd_entry in fd_rd.flatten() {
            if let Ok(meta) = fs::metadata(fd_entry.path()) {
                if meta.file_type().is_char_device() && meta.rdev() == target_rdev {
                    holds_node = true;
                    break;
                }
            }
        }
        if !holds_node {
            continue;
        }
        let comm = fs::read_to_string(p_path.join("comm"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let lower = comm.to_ascii_lowercase();
        if lower.contains("pipewire") || lower.contains("wireplumber") {
            fallback_pw = Some(comm);
        } else if !comm.is_empty() {
            return comm;
        }
    }
    fallback_pw.unwrap_or_else(|| "-".into())
}

fn find_orphaned_camera_ai_node() -> Option<PathBuf> {
    let rd = fs::read_dir("/sys/class/video4linux").ok()?;
    for entry in rd.flatten() {
        let path = entry.path();
        let is_virtual = fs::canonicalize(&path)
            .map(|p| p.starts_with("/sys/devices/virtual/video4linux"))
            .unwrap_or(false);
        if !is_virtual {
            continue;
        }
        if let Ok(lbl) = fs::read_to_string(path.join("name")) {
            if lbl.trim() == CAMERA_LABEL {
                if let Some(name) = path.file_name() {
                    return Some(Path::new("/dev").join(name));
                }
            }
        }
    }
    None
}

struct V4l2Output {
    home: PathBuf,
    node: Option<PathBuf>,
    rdev: u64,
    file: Option<File>,
    introduced: bool,
    marker_json: Option<String>,
}

impl V4l2Output {
    fn open(home: &Path) -> DomainResult<Self> {
        let introduced = !Path::new("/sys/module/v4l2loopback").exists();
        let mut out = Self {
            home: home.to_path_buf(),
            node: None,
            rdev: 0,
            file: None,
            introduced,
            marker_json: None,
        };
        let init_res = (|| -> DomainResult<()> {
            if introduced {
                let _ = run_cmd_capture("sudo", &["-n", "modprobe", "v4l2loopback", "devices=0"])?;
            }
            let added = if let Some(orphan) = find_orphaned_camera_ai_node() {
                // Orphaned virtual Camera AI node (e.g. after crash/reboot/WirePlumber idle fd):
                // try clean delete first; if busy, safely adopt it under our exclusive run.lock.
                let orphan_s = orphan.to_string_lossy().into_owned();
                if run_cmd_capture("sudo", &["-n", "v4l2loopback-ctl", "delete", &orphan_s]).is_ok()
                    && !orphan.exists()
                {
                    let _ = fs::remove_file(recovery_path(home));
                    run_cmd_capture(
                        "sudo",
                        &["-n", "v4l2loopback-ctl", "add", "-n", CAMERA_LABEL, "-x", "1"],
                    )?
                } else {
                    orphan_s
                }
            } else {
                run_cmd_capture(
                    "sudo",
                    &["-n", "v4l2loopback-ctl", "add", "-n", CAMERA_LABEL, "-x", "1"],
                )?
            };
            let node = PathBuf::from(&added);
            let meta = fs::metadata(&node).map_err(|_| {
                DomainError::Unsupported("output v4l2loopback-ctl bukan device video.".into())
            })?;
            if !added.starts_with("/dev/video") || !meta.file_type().is_char_device() {
                return Err(DomainError::Unsupported(
                    "output v4l2loopback-ctl bukan device video.".into(),
                ));
            }
            out.node = Some(node.clone());
            out.rdev = meta.rdev();
            let rec_path = recovery_path(home);
            let pid = std::process::id();
            let start = read_proc_identity(pid as i32)
                .map(|p| p.start_time)
                .unwrap_or_default();
            let marker = format!(
                "{{\"name\":{},\"rdev\":{},\"uid\":{},\"boot\":{},\"pid\":{},\"start\":{}}}\n",
                escape_json_string(&node.file_name().unwrap_or_default().to_string_lossy()),
                out.rdev,
                current_uid(),
                escape_json_string(&boot_id()?),
                pid,
                escape_json_string(&start),
            );
            save_json_atomic(&rec_path, &marker)?;
            out.marker_json = Some(marker);

            let caps = format!("YU12:{CAMERA_WIDTH}x{CAMERA_HEIGHT}@{CAMERA_FPS}");
            let _ = run_cmd_capture("sudo", &["-n", "v4l2loopback-ctl", "set-caps", &added, &caps]);
            for _ in 0..30 {
                if OpenOptions::new()
                    .read(true)
                    .write(true)
                    .custom_flags(O_NONBLOCK)
                    .open(&node)
                    .is_ok()
                {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(O_NONBLOCK)
                .open(&node)
                .map_err(|e| DomainError::Io(format!("open {}: {e}", node.display())))?;
            let fd = file.as_raw_fd();
            let mut ctrl = V4l2Control {
                id: V4L2_CID_SUSTAIN_FRAMERATE,
                value: 0,
            };
            unsafe {
                if ioctl(fd, VIDIOC_S_CTRL, &mut ctrl) != 0
                    || ioctl(fd, VIDIOC_G_CTRL, &mut ctrl) != 0
                {
                    return Err(DomainError::Unsupported(
                        "ioctl VIDIOC_S_CTRL/G_CTRL v4l2loopback gagal.".into(),
                    ));
                }
            }
            if ctrl.value != 0 {
                return Err(DomainError::Unsupported(
                    "output masih menduplikasi timestamp frame lama.".into(),
                ));
            }
            let sub = V4l2EventSubscription {
                event_type: CLIENT_USAGE,
                id: 0,
                flags: 1,
                reserved: [0; 5],
            };
            if unsafe { ioctl(fd, VIDIOC_SUBSCRIBE_EVENT, &sub) } != 0 {
                return Err(DomainError::Unsupported(
                    "VIDIOC_SUBSCRIBE_EVENT CLIENT_USAGE gagal.".into(),
                ));
            }
            out.file = Some(file);
            Ok(())
        })();
        if let Err(err) = init_res {
            if let Err(rec_err) = out.close_checked() {
                return Err(DomainError::Unsupported(format!(
                    "{err}; RECOVERY_FAILED: {rec_err}"
                )));
            }
            return Err(err);
        }
        Ok(out)
    }

    fn poll_demand(&self, mut previous: bool) -> DomainResult<bool> {
        let Some(ref file) = self.file else {
            return Ok(previous);
        };
        let fd = file.as_raw_fd();
        let mut pfd = PollFd {
            fd,
            events: POLLPRI,
            revents: 0,
        };
        if unsafe { poll(&mut pfd, 1, 0) } <= 0 {
            return Ok(previous);
        }
        loop {
            let mut ev = V4l2Event {
                event_type: 0,
                _pad: 0,
                data: [0; 8],
                pending: 0,
                sequence: 0,
                timestamp: [0; 2],
                id: 0,
                reserved: [0; 8],
                _tail_pad: 0,
            };
            if unsafe { ioctl(fd, VIDIOC_DQEVENT, &mut ev) } != 0 {
                let err = io::Error::last_os_error();
                if matches!(err.raw_os_error(), Some(2 | 11)) {
                    return Ok(previous);
                }
                return Err(DomainError::Io(format!("VIDIOC_DQEVENT: {err}")));
            }
            if ev.event_type == CLIENT_USAGE {
                previous = (ev.data[0] & 0xFFFF_FFFF) != 0;
            }
        }
    }

    fn write_frame(&self, yuv: &[u8]) -> DomainResult<()> {
        let Some(ref file) = self.file else {
            return Err(DomainError::Io("v4l2 output closed".into()));
        };
        let n = unsafe { write(file.as_raw_fd(), yuv.as_ptr() as *const c_void, yuv.len()) };
        if n != yuv.len() as isize {
            return Err(DomainError::Unsupported(
                "frame virtual ditulis sebagian; bukan sukses.".into(),
            ));
        }
        Ok(())
    }

    fn close_checked(&mut self) -> DomainResult<()> {
        self.file = None;
        if let Some(node) = self.node.take() {
            let meta = fs::metadata(&node).map_err(|_| {
                DomainError::Unsupported(
                    "identitas output berubah; tidak menghapus device asing.".into(),
                )
            })?;
            if meta.rdev() != self.rdev {
                return Err(DomainError::Unsupported(
                    "identitas output berubah; tidak menghapus device asing.".into(),
                ));
            }
            let _ = run_cmd_capture(
                "sudo",
                &["-n", "v4l2loopback-ctl", "delete", &node.to_string_lossy()],
            )?;
            if self.marker_json.take().is_some() {
                let _ = fs::remove_file(recovery_path(&self.home));
            }
        }
        if self.introduced && Path::new("/sys/module/v4l2loopback").exists() {
            let has_virtual = fs::read_dir("/sys/class/video4linux")
                .ok()
                .map(|rd| {
                    rd.flatten().any(|e| {
                        fs::canonicalize(e.path())
                            .map(|p| p.starts_with("/sys/devices/virtual/video4linux"))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false);
            if !has_virtual {
                let _ = run_cmd_capture("sudo", &["-n", "modprobe", "-r", "v4l2loopback"])?;
            }
        }
        Ok(())
    }
}

impl Drop for V4l2Output {
    fn drop(&mut self) {
        let _ = self.close_checked();
    }
}

struct LatestSlot {
    latest: Option<(Vec<u8>, Instant)>,
    error: Option<String>,
    dropped: u64,
}

struct LatestCapture {
    child: Option<Child>,
    halt: Arc<AtomicBool>,
    slot: Arc<(Mutex<LatestSlot>, Condvar)>,
    reader: Option<thread::JoinHandle<()>>,
}

impl LatestCapture {
    fn start(source: &Path, root: &Path) -> DomainResult<Self> {
        let log_file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(root.join("capture.log"))
            .map_err(|e| DomainError::Io(format!("open capture.log: {e}")))?;
        let parent_pid = std::process::id() as c_int;
        let mut cmd = Command::new("/usr/bin/ffmpeg");
        cmd.args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "warning",
            "-fflags",
            "nobuffer",
            "-flags",
            "low_delay",
            "-probesize",
            "32",
            "-analyzeduration",
            "0",
            "-threads",
            "2",
            "-f",
            "v4l2",
            "-input_format",
            "mjpeg",
            "-video_size",
            &format!("{CAMERA_WIDTH}x{CAMERA_HEIGHT}"),
            "-framerate",
            &CAMERA_FPS.to_string(),
            "-i",
            &source.to_string_lossy(),
            "-an",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgr24",
            "-threads",
            "1",
            "-flush_packets",
            "1",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log_file));
        unsafe {
            cmd.pre_exec(move || {
                if prctl(PR_SET_PDEATHSIG, SIGTERM as c_ulong, 0, 0, 0) != 0
                    || getppid() != parent_pid
                {
                    return Err(io::Error::other("capture parent hilang"));
                }
                Ok(())
            });
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| DomainError::Io(format!("spawn ffmpeg capture: {e}")))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| DomainError::Io("ffmpeg stdout unavailable".into()))?;

        let halt = Arc::new(AtomicBool::new(false));
        let slot = Arc::new((
            Mutex::new(LatestSlot {
                latest: None,
                error: None,
                dropped: 0,
            }),
            Condvar::new(),
        ));
        let h_clone = halt.clone();
        let s_clone = slot.clone();
        let reader = thread::spawn(move || {
            let fd = stdout.as_raw_fd();
            let frame_bytes = CAMERA_WIDTH * CAMERA_HEIGHT * 3;
            let mut buf = Vec::with_capacity(frame_bytes);
            let mut chunk = vec![0u8; 65_536];
            let mut deadline = Instant::now() + Duration::from_secs(4);

            while !h_clone.load(Ordering::SeqCst) {
                if Instant::now() > deadline {
                    let (lock, cv) = &*s_clone;
                    if let Ok(mut g) = lock.lock() {
                        g.error = Some(
                            "kamera tidak mengirim frame dalam 4 detik; tidak fallback raw/IR."
                                .into(),
                        );
                    }
                    cv.notify_all();
                    return;
                }
                if !wait_fd_readable(fd, 50) {
                    continue;
                }
                let need = (frame_bytes - buf.len()).min(chunk.len());
                let n = unsafe { read(fd, chunk.as_mut_ptr() as *mut c_void, need) };
                if n <= 0 {
                    if !h_clone.load(Ordering::SeqCst) {
                        let (lock, cv) = &*s_clone;
                        if let Ok(mut g) = lock.lock() {
                            g.error = Some(
                                "capture berhenti; lihat capture.log, tidak memakai kamera IR."
                                    .into(),
                            );
                        }
                        cv.notify_all();
                    }
                    return;
                }
                buf.extend_from_slice(&chunk[..n as usize]);
                if buf.len() == frame_bytes {
                    let ready = std::mem::replace(&mut buf, Vec::with_capacity(frame_bytes));
                    deadline = Instant::now() + Duration::from_secs(4);
                    let (lock, cv) = &*s_clone;
                    if let Ok(mut g) = lock.lock() {
                        if g.latest.is_some() {
                            g.dropped += 1;
                        }
                        g.latest = Some((ready, Instant::now()));
                    }
                    cv.notify_all();
                }
            }
        });
        Ok(Self {
            child: Some(child),
            halt,
            slot,
            reader: Some(reader),
        })
    }

    fn next_frame(&self) -> DomainResult<Option<(Vec<u8>, Instant, u64)>> {
        let (lock, cv) = &*self.slot;
        let Ok(guard) = lock.lock() else {
            return Ok(None);
        };
        let (mut guard, _) = cv
            .wait_timeout_while(guard, Duration::from_millis(50), |s| {
                s.latest.is_none() && s.error.is_none()
            })
            .unwrap_or_else(|e| e.into_inner());
        if let Some(ref err) = guard.error {
            return Err(DomainError::Unsupported(err.clone()));
        }
        let dropped = guard.dropped;
        Ok(guard.latest.take().map(|(f, ts)| (f, ts, dropped)))
    }

    fn close(&mut self) -> DomainResult<()> {
        self.halt.store(true, Ordering::SeqCst);
        if let Some(mut child) = self.child.take() {
            if child.try_wait().ok().flatten().is_none() {
                let _ = send_sigterm(child.id() as i32);
            }
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline {
                if child.try_wait().ok().flatten().is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            if child.try_wait().ok().flatten().is_none() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        Ok(())
    }
}

impl Drop for LatestCapture {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Parses a binary PPM (`P6`) buffer produced by `grim -t ppm -` into `(width, height, rgb24_bytes)`.
pub fn parse_ppm_p6(raw: &[u8]) -> Option<(usize, usize, &[u8])> {
    if raw.len() < 11 || !raw.starts_with(b"P6") {
        return None;
    }
    let mut i = 2usize;
    let mut nums = [0usize; 3];
    let mut found = 0usize;
    while found < 3 && i < raw.len() {
        while i < raw.len() && raw[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < raw.len() && raw[i] == b'#' {
            while i < raw.len() && raw[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        while i < raw.len() && raw[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        nums[found] = std::str::from_utf8(&raw[start..i]).ok()?.parse().ok()?;
        found += 1;
    }
    if found != 3 || nums[0] == 0 || nums[1] == 0 || nums[2] != 255 || i >= raw.len() {
        return None;
    }
    // Exactly one whitespace byte separates maxval from binary pixel payload.
    if !raw[i].is_ascii_whitespace() {
        return None;
    }
    i += 1;
    let expected = nums[0].checked_mul(nums[1])?.checked_mul(3)?;
    let payload = raw.get(i..i.checked_add(expected)?)?;
    Some((nums[0], nums[1], payload))
}

/// Scales an `RGB24` frame into `dst_bgr` (`dst_w x dst_h` `BGR24`) preserving aspect ratio
/// with pure-black letterboxing/pillarboxing and fast fixed-point bilinear interpolation.
pub fn fit_rgb24_letterbox_to_bgr24(
    src_rgb: &[u8],
    src_w: usize,
    src_h: usize,
    dst_bgr: &mut [u8],
    dst_w: usize,
    dst_h: usize,
) -> DomainResult<()> {
    if src_w == 0
        || src_h == 0
        || dst_w == 0
        || dst_h == 0
        || src_rgb.len() != src_w * src_h * 3
        || dst_bgr.len() != dst_w * dst_h * 3
    {
        return Err(DomainError::InvalidArgument(
            "dimensi frame layar tidak cocok.".into(),
        ));
    }
    dst_bgr.fill(0);

    let (fit_w, fit_h) = if src_w * dst_h >= dst_w * src_h {
        let fw = dst_w;
        let fh = ((src_h * dst_w + src_w / 2) / src_w).clamp(1, dst_h);
        (fw, fh)
    } else {
        let fh = dst_h;
        let fw = ((src_w * dst_h + src_h / 2) / src_h).clamp(1, dst_w);
        (fw, fh)
    };
    let off_x = (dst_w - fit_w) / 2;
    let off_y = (dst_h - fit_h) / 2;

    // Precompute horizontal bilinear source indices and 8-bit fractional weights.
    let mut x_map: Vec<(usize, usize, u32)> = Vec::with_capacity(fit_w);
    let max_sx = src_w - 1;
    for dx in 0..fit_w {
        let num = if fit_w > 1 {
            (dx as u64) * ((max_sx as u64) << 8) / ((fit_w - 1) as u64)
        } else {
            0
        };
        let x0 = ((num >> 8) as usize).min(max_sx);
        let x1 = (x0 + 1).min(max_sx);
        let wx = (num & 0xFF) as u32;
        x_map.push((x0 * 3, x1 * 3, wx));
    }

    let src_stride = src_w * 3;
    let dst_stride = dst_w * 3;
    let max_sy = src_h - 1;

    for dy in 0..fit_h {
        let num = if fit_h > 1 {
            (dy as u64) * ((max_sy as u64) << 8) / ((fit_h - 1) as u64)
        } else {
            0
        };
        let y0 = ((num >> 8) as usize).min(max_sy);
        let y1 = (y0 + 1).min(max_sy);
        let wy = (num & 0xFF) as u32;
        let inv_wy = 256 - wy;

        let row0 = &src_rgb[y0 * src_stride..(y0 + 1) * src_stride];
        let row1 = &src_rgb[y1 * src_stride..(y1 + 1) * src_stride];
        let dst_row = &mut dst_bgr[(off_y + dy) * dst_stride..(off_y + dy + 1) * dst_stride];

        for (dx, &(x0, x1, wx)) in x_map.iter().enumerate() {
            let inv_wx = 256 - wx;
            let w00 = inv_wx * inv_wy;
            let w10 = wx * inv_wy;
            let w01 = inv_wx * wy;
            let w11 = wx * wy;

            let r = ((row0[x0] as u32) * w00
                + (row0[x1] as u32) * w10
                + (row1[x0] as u32) * w01
                + (row1[x1] as u32) * w11
                + 32768)
                >> 16;
            let g = ((row0[x0 + 1] as u32) * w00
                + (row0[x1 + 1] as u32) * w10
                + (row1[x0 + 1] as u32) * w01
                + (row1[x1 + 1] as u32) * w11
                + 32768)
                >> 16;
            let b = ((row0[x0 + 2] as u32) * w00
                + (row0[x1 + 2] as u32) * w10
                + (row1[x0 + 2] as u32) * w01
                + (row1[x1 + 2] as u32) * w11
                + 32768)
                >> 16;

            let out_i = (off_x + dx) * 3;
            dst_row[out_i] = b as u8;
            dst_row[out_i + 1] = g as u8;
            dst_row[out_i + 2] = r as u8;
        }
    }
    Ok(())
}

struct ScreenCapture {
    halt: Arc<AtomicBool>,
    slot: Arc<(Mutex<LatestSlot>, Condvar)>,
    reader: Option<thread::JoinHandle<()>>,
}

impl ScreenCapture {
    fn start() -> DomainResult<Self> {
        if !Path::new("/usr/bin/grim").is_file() {
            return Err(DomainError::Unsupported(
                "grim tidak ditemukan; tidak bisa berbagi layar ke Camera AI.".into(),
            ));
        }
        let halt = Arc::new(AtomicBool::new(false));
        let slot = Arc::new((
            Mutex::new(LatestSlot {
                latest: None,
                error: None,
                dropped: 0,
            }),
            Condvar::new(),
        ));
        let h_clone = halt.clone();
        let s_clone = slot.clone();
        let reader = thread::spawn(move || {
            let target_period = Duration::from_millis(50); // ~20 FPS crisp screen share
            let mut consecutive_failures = 0u32;
            while !h_clone.load(Ordering::SeqCst) {
                let tick = Instant::now();
                let output = Command::new("/usr/bin/grim")
                    .args(["-t", "ppm", "-"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .output();
                if h_clone.load(Ordering::SeqCst) {
                    break;
                }
                match output {
                    Ok(out) if out.status.success() => {
                        if let Some((w, h, rgb)) = parse_ppm_p6(&out.stdout) {
                            let mut bgr = vec![0u8; CAMERA_WIDTH * CAMERA_HEIGHT * 3];
                            if fit_rgb24_letterbox_to_bgr24(
                                rgb,
                                w,
                                h,
                                &mut bgr,
                                CAMERA_WIDTH,
                                CAMERA_HEIGHT,
                            )
                            .is_ok()
                            {
                                consecutive_failures = 0;
                                let (lock, cv) = &*s_clone;
                                if let Ok(mut g) = lock.lock() {
                                    if g.latest.is_some() {
                                        g.dropped += 1;
                                    }
                                    g.latest = Some((bgr, Instant::now()));
                                }
                                cv.notify_all();
                            }
                        } else {
                            consecutive_failures += 1;
                        }
                    }
                    Ok(out) => {
                        consecutive_failures += 1;
                        if consecutive_failures >= 10 {
                            let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
                            let (lock, cv) = &*s_clone;
                            if let Ok(mut g) = lock.lock() {
                                g.error = Some(if err_msg.is_empty() {
                                    "grim gagal menangkap layar Wayland.".into()
                                } else {
                                    format!("grim gagal menangkap layar: {err_msg}")
                                });
                            }
                            cv.notify_all();
                            return;
                        }
                    }
                    Err(e) => {
                        let (lock, cv) = &*s_clone;
                        if let Ok(mut g) = lock.lock() {
                            g.error = Some(format!("spawn grim gagal: {e}"));
                        }
                        cv.notify_all();
                        return;
                    }
                }
                if let Some(rem) = target_period.checked_sub(tick.elapsed()) {
                    let sleep_step = Duration::from_millis(10);
                    let mut left = rem;
                    while !left.is_zero() && !h_clone.load(Ordering::SeqCst) {
                        let d = left.min(sleep_step);
                        thread::sleep(d);
                        left = left.saturating_sub(d);
                    }
                }
            }
        });
        Ok(Self {
            halt,
            slot,
            reader: Some(reader),
        })
    }

    fn next_frame(&self) -> DomainResult<Option<(Vec<u8>, Instant, u64)>> {
        let (lock, cv) = &*self.slot;
        let Ok(guard) = lock.lock() else {
            return Ok(None);
        };
        let (mut guard, _) = cv
            .wait_timeout_while(guard, Duration::from_millis(50), |s| {
                s.latest.is_none() && s.error.is_none()
            })
            .unwrap_or_else(|e| e.into_inner());
        if let Some(ref err) = guard.error {
            return Err(DomainError::Unsupported(err.clone()));
        }
        let dropped = guard.dropped;
        Ok(guard.latest.take().map(|(f, ts)| (f, ts, dropped)))
    }

    fn close(&mut self) {
        self.halt.store(true, Ordering::SeqCst);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

impl Drop for ScreenCapture {
    fn drop(&mut self) {
        self.close();
    }
}

struct CameraOwnerState {
    token: String,
    session: String,
    pid: u32,
    start: String,
    state: String,
    node: Option<String>,
    rdev: Option<u64>,
    source: Option<String>,
    active: bool,
    enabled: bool,
    blur_level: CameraBlurLevel,
    framing: bool,
    eye: bool,
    screen: bool,
    tracking: String,
    eye_state: String,
    client: String,
    zoom: f64,
    fps: Option<f64>,
    applied: String,
    dropped: u64,
    reason: Option<String>,
}

impl CameraOwnerState {
    fn to_json(&self) -> String {
        let mut fields = vec![
            format!("\"token\":{}", escape_json_string(&self.token)),
            format!("\"session\":{}", escape_json_string(&self.session)),
            format!("\"pid\":{}", self.pid),
            format!("\"start\":{}", escape_json_string(&self.start)),
            format!("\"state\":{}", escape_json_string(&self.state)),
            "\"backend\":\"OpenCV5 C++/Rust CPU\"".into(),
            format!("\"active\":{}", self.active),
            format!("\"enabled\":{}", self.enabled),
            format!("\"blur_level\":{}", self.blur_level.as_u8()),
            format!("\"framing\":{}", self.framing),
            format!("\"eye\":{}", self.eye),
            format!("\"screen\":{}", self.screen),
            format!("\"tracking\":{}", escape_json_string(&self.tracking)),
            format!("\"eye_state\":{}", escape_json_string(&self.eye_state)),
            format!("\"client\":{}", escape_json_string(&self.client)),
            format!("\"zoom\":{:.2}", self.zoom),
            format!("\"applied\":{}", escape_json_string(&self.applied)),
            format!("\"dropped_frames\":{}", self.dropped),
        ];
        if let Some(ref n) = self.node {
            fields.push(format!("\"node\":{}", escape_json_string(n)));
        }
        if let Some(r) = self.rdev {
            fields.push(format!("\"rdev\":{r}"));
        }
        if let Some(ref s) = self.source {
            fields.push(format!("\"source\":{}", escape_json_string(s)));
        }
        if let Some(f) = self.fps {
            fields.push(format!("\"fps\":{f:.1}"));
        }
        if let Some(ref r) = self.reason {
            fields.push(format!("\"reason\":{}", escape_json_string(r)));
        }
        format!("{{{}}}\n", fields.join(","))
    }
}

fn watch_worker(home: &Path, root: &Path, token: &str) -> DomainResult<String> {
    CAM_STOP.store(false, Ordering::SeqCst);
    unsafe {
        signal(SIGTERM, on_cam_stop);
        signal(SIGINT, on_cam_stop);
        signal(SIGHUP, on_cam_stop);
    }
    let _run_lock = FileLockGuard::try_acquire(&root.join("run.lock"))
        .ok_or_else(|| DomainError::Unsupported("camera worker lock aktif.".into()))?;
    let owner_path = root.join("owner.json");
    let req_path = root.join("request.json");
    let rec = read_json_obj(&owner_path);
    let (group_gid, _) = group_info(CAMERA_GROUP)?;
    if rec.get("token").and_then(JsonVal::as_str) != Some(token)
        || unsafe { getegid() } != group_gid
    {
        return Err(DomainError::Unsupported(
            "worker token/private capture group tidak cocok.".into(),
        ));
    }

    let pid = std::process::id();
    let start = read_proc_identity(pid as i32)
        .map(|p| p.start_time)
        .unwrap_or_default();
    let sid = rec
        .get("session")
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .to_string();

    let mut owner = CameraOwnerState {
        token: token.to_string(),
        session: sid.clone(),
        pid,
        start,
        state: "STARTING".into(),
        node: None,
        rdev: None,
        source: None,
        active: false,
        enabled: false,
        blur_level: CameraBlurLevel::Soft,
        framing: false,
        eye: false,
        screen: false,
        tracking: "IDLE".into(),
        eye_state: "OFF".into(),
        client: "-".into(),
        zoom: 1.0,
        fps: None,
        applied: String::new(),
        dropped: 0,
        reason: None,
    };
    let _ = save_json_atomic(&owner_path, &owner.to_json());

    let assets = home.join("bin/.ai");
    let blur_model = resolve_blur_model(home)?;
    let face_model = assets.join("face_detection_yunet_2023mar.onnx");
    let eye_model = assets.join("face_landmarker.task");

    let black_bgr = vec![0u8; CAMERA_WIDTH * CAMERA_HEIGHT * 3];
    let mut black_yuv = vec![0u8; CAMERA_WIDTH * CAMERA_HEIGHT * 3 / 2];
    let mut yuv_buf = vec![0u8; CAMERA_WIDTH * CAMERA_HEIGHT * 3 / 2];
    let mut output: Option<V4l2Output> = None;
    let mut capture: Option<LatestCapture> = None;
    let mut screen_cap: Option<ScreenCapture> = None;
    let mut blur: Option<BlurKernel> = None;
    let mut framing: Option<FramingKernel> = None;
    let mut eye: Option<EyeKernel> = None;

    let loop_res = (|| -> DomainResult<()> {
        // Pure-Rust black I420 frame: zero OpenCV/TFLite/ONNX RAM while RAW or IDLE!
        bgr24_to_i420_pure(&black_bgr, CAMERA_WIDTH, CAMERA_HEIGHT, &mut black_yuv)?;
        let mut source = raw_source()?;
        let out_dev = V4l2Output::open(home)?;
        out_dev.write_frame(&black_yuv)?;
        owner.node = out_dev.node.as_ref().map(|p| p.to_string_lossy().into_owned());
        owner.rdev = Some(out_dev.rdev);
        owner.source = Some(source.to_string_lossy().into_owned());
        output = Some(out_dev);

        let init_req = read_json_obj(&req_path);
        // Operator decision (A2): Camera AI defaults to RAW (effects OFF) until toggled manually.
        owner.enabled = init_req.get("enabled").and_then(JsonVal::as_bool).unwrap_or(false);
        owner.blur_level = init_req
            .get("blur_level")
            .and_then(JsonVal::as_i64)
            .map(|v| CameraBlurLevel::from_u8(v.clamp(1, 2) as u8))
            .unwrap_or(CameraBlurLevel::Soft);
        owner.framing = init_req.get("framing").and_then(JsonVal::as_bool).unwrap_or(false);
        owner.eye = init_req.get("eye").and_then(JsonVal::as_bool).unwrap_or(false);
        owner.screen = init_req.get("screen").and_then(JsonVal::as_bool).unwrap_or(false);
        owner.applied = init_req
            .get("sequence")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string();
        owner.state = "READY".into();
        let _ = save_json_atomic(&owner_path, &owner.to_json());

        let mut demand = false;
        let mut count = 0u64;
        let mut started = Instant::now();
        let origin = Instant::now();
        let mut idle_since: Option<Instant> = Some(Instant::now());
        let mut last_owner_save = Instant::now();
        let mut capture_retries: u32 = 0;

        while !CAM_STOP.load(Ordering::SeqCst) {
            if current_session().ok().as_deref() != Some(sid.as_str()) {
                break;
            }
            let req = read_json_obj(&req_path);
            let req_tok = req.get("token").and_then(JsonVal::as_str);
            let Some(req_en) = req.get("enabled").and_then(JsonVal::as_bool) else {
                return Err(DomainError::Unsupported("request kamera tidak valid.".into()));
            };
            if req_tok != Some(token) {
                return Err(DomainError::Unsupported("request kamera tidak valid.".into()));
            }
            let req_level = req
                .get("blur_level")
                .and_then(JsonVal::as_i64)
                .map(|v| CameraBlurLevel::from_u8(v.clamp(1, 2) as u8))
                .unwrap_or(CameraBlurLevel::Soft);
            let req_fr = req.get("framing").and_then(JsonVal::as_bool).unwrap_or(false);
            let req_eye = req.get("eye").and_then(JsonVal::as_bool).unwrap_or(false);
            let req_screen = req.get("screen").and_then(JsonVal::as_bool).unwrap_or(false);
            let req_seq = req
                .get("sequence")
                .and_then(JsonVal::as_str)
                .unwrap_or("")
                .to_string();

            let req_changed = req_en != owner.enabled
                || req_level != owner.blur_level
                || req_fr != owner.framing
                || req_eye != owner.eye
                || req_screen != owner.screen
                || req_seq != owner.applied;

            if !req_en || req_screen {
                blur = None;
            }
            if !req_fr || req_screen {
                framing = None;
            }
            if !req_eye || req_screen {
                eye = None;
            }
            if req_screen {
                if let Some(mut cap) = capture.take() {
                    let _ = cap.close();
                }
            } else if let Some(mut scap) = screen_cap.take() {
                scap.close();
            }

            owner.enabled = req_en;
            owner.blur_level = req_level;
            owner.framing = req_fr;
            owner.eye = req_eye;
            owner.screen = req_screen;
            owner.applied = req_seq;

            let out_ref = output.as_ref().unwrap();
            let prev_demand = demand;
            demand = out_ref.poll_demand(demand)?;
            if !demand {
                if let Some(mut cap) = capture.take() {
                    let _ = cap.close();
                    if let Some(ref mut e) = eye {
                        e.reset();
                    }
                }
                if let Some(mut scap) = screen_cap.take() {
                    scap.close();
                }
                let idle_start = *idle_since.get_or_insert_with(Instant::now);
                // Reclaim ML model RAM after 10s of camera idle.
                if idle_start.elapsed() >= Duration::from_secs(10) {
                    blur = None;
                    framing = None;
                    eye = None;
                }
                let _ = out_ref.write_frame(&black_yuv);
                owner.active = false;
                owner.state = "READY".into();
                owner.tracking = if owner.screen { "SCREEN_IDLE" } else { "IDLE" }.into();
                owner.client = "-".into();
                owner.zoom = 1.0;
                owner.eye_state = if owner.eye && !owner.screen { "IDLE" } else { "OFF" }.into();
                if req_changed || prev_demand || last_owner_save.elapsed() >= Duration::from_secs(2)
                {
                    let _ = save_json_atomic(&owner_path, &owner.to_json());
                    last_owner_save = Instant::now();
                }
                thread::sleep(Duration::from_millis(100));
                continue;
            }

            idle_since = None;
            if !prev_demand {
                owner.client = detect_camera_client(out_ref.rdev);
            }

            // Screen share mode: capture Wayland display directly into Camera AI (0 webcam LED, 0 ML RAM).
            if owner.screen {
                if screen_cap.is_none() {
                    screen_cap = Some(ScreenCapture::start()?);
                    count = 0;
                    started = Instant::now();
                }
                let frame_res = screen_cap.as_ref().unwrap().next_frame();
                let (frame, _received, dropped) = match frame_res {
                    Ok(Some(v)) => {
                        capture_retries = 0;
                        v
                    }
                    Ok(None) => {
                        if req_changed {
                            let _ = save_json_atomic(&owner_path, &owner.to_json());
                            last_owner_save = Instant::now();
                        }
                        continue;
                    }
                    Err(err) => {
                        if let Some(mut scap) = screen_cap.take() {
                            scap.close();
                        }
                        let _ = out_ref.write_frame(&black_yuv);
                        capture_retries += 1;
                        if capture_retries > 5 {
                            return Err(err);
                        }
                        thread::sleep(Duration::from_millis(300));
                        continue;
                    }
                };
                bgr24_to_i420_pure(&frame, CAMERA_WIDTH, CAMERA_HEIGHT, &mut yuv_buf)?;
                out_ref.write_frame(&yuv_buf)?;
                count += 1;
                let elapsed = started.elapsed().as_secs_f64().max(0.001);
                owner.active = true;
                owner.state = "READY".into();
                owner.fps = Some((count as f64) / elapsed);
                owner.tracking = "SCREEN".into();
                owner.zoom = 1.0;
                owner.dropped = dropped;
                owner.eye_state = "OFF".into();
                if req_changed || !prev_demand || last_owner_save.elapsed() >= Duration::from_secs(1)
                {
                    owner.client = detect_camera_client(out_ref.rdev);
                    let _ = save_json_atomic(&owner_path, &owner.to_json());
                    last_owner_save = Instant::now();
                }
                continue;
            }

            // Lazily load ML models ONLY when active demand AND effect enabled.
            if owner.enabled && blur.is_none() {
                verify_blur_model_sha(&blur_model)?;
                blur = Some(BlurKernel::new(&blur_model)?);
            }
            if owner.framing && framing.is_none() {
                verify_sha(
                    &face_model,
                    CAMERA_FACE_SHA,
                    "checksum detektor bingkai salah; apply asset canonical dahulu.",
                )?;
                framing = Some(FramingKernel::new(&face_model)?);
            }
            if owner.eye && eye.is_none() {
                verify_sha(
                    &eye_model,
                    CAMERA_EYE_MODEL_SHA,
                    "checksum asset eye contact salah; apply/verify blueprint dahulu.",
                )?;
                eye = Some(EyeKernel::new(&eye_model)?);
            }

            if capture.is_none() {
                match LatestCapture::start(&source, root) {
                    Ok(cap) => {
                        capture = Some(cap);
                        count = 0;
                        started = Instant::now();
                    }
                    Err(err) => {
                        capture_retries += 1;
                        let _ = out_ref.write_frame(&black_yuv);
                        if capture_retries > 5 {
                            return Err(err);
                        }
                        thread::sleep(Duration::from_millis(400));
                        if let Ok(fresh) = raw_source() {
                            source = fresh;
                            owner.source = Some(source.to_string_lossy().into_owned());
                        }
                        continue;
                    }
                }
            }
            let frame_res = capture.as_ref().unwrap().next_frame();
            let (mut frame, _received, dropped) = match frame_res {
                Ok(Some(v)) => {
                    capture_retries = 0;
                    v
                }
                Ok(None) => {
                    if req_changed {
                        let _ = save_json_atomic(&owner_path, &owner.to_json());
                        last_owner_save = Instant::now();
                    }
                    continue;
                }
                Err(err) => {
                    // Transient capture interruption (e.g. resume from sleep): restart ffmpeg in-place
                    // without tearing down /dev/video4 (prevents `Device or resource busy`).
                    if let Some(mut cap) = capture.take() {
                        let _ = cap.close();
                    }
                    let _ = out_ref.write_frame(&black_yuv);
                    capture_retries += 1;
                    if capture_retries > 5 {
                        return Err(err);
                    }
                    thread::sleep(Duration::from_millis(400));
                    if let Ok(fresh) = raw_source() {
                        source = fresh;
                        owner.source = Some(source.to_string_lossy().into_owned());
                    }
                    continue;
                }
            };
            let now_sec = origin.elapsed().as_secs_f64();
            let any_ml = eye.is_some() || blur.is_some() || framing.is_some();
            let eye_st = if let Some(ref mut e) = eye {
                e.process(&mut frame, CAMERA_WIDTH, CAMERA_HEIGHT, now_sec)?
            } else {
                "OFF"
            };
            if let Some(ref mut b) = blur {
                b.process(&mut frame, CAMERA_WIDTH, CAMERA_HEIGHT, owner.blur_level)?;
            }
            let (track_st, zoom) = if let Some(ref mut f) = framing {
                f.process(&mut frame, CAMERA_WIDTH, CAMERA_HEIGHT, now_sec)?
            } else {
                ("OFF", 1.0)
            };
            if any_ml {
                bgr_to_i420(&frame, CAMERA_WIDTH, CAMERA_HEIGHT, &mut yuv_buf)?;
            } else {
                bgr24_to_i420_pure(&frame, CAMERA_WIDTH, CAMERA_HEIGHT, &mut yuv_buf)?;
            }
            out_ref.write_frame(&yuv_buf)?;
            count += 1;
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            owner.active = true;
            owner.state = "READY".into();
            owner.fps = Some((count as f64) / elapsed);
            owner.tracking = track_st.into();
            owner.zoom = zoom;
            owner.dropped = dropped;
            owner.eye_state = eye_st.into();
            if req_changed || !prev_demand || last_owner_save.elapsed() >= Duration::from_secs(1) {
                owner.client = detect_camera_client(out_ref.rdev);
                let _ = save_json_atomic(&owner_path, &owner.to_json());
                last_owner_save = Instant::now();
            }
        }
        Ok(())
    })();

    let mut errors = Vec::new();
    drop(eye);
    drop(framing);
    drop(blur);
    if let Some(mut scap) = screen_cap.take() {
        scap.close();
    }
    if let Some(mut cap) = capture.take() {
        if let Err(e) = cap.close() {
            errors.push(format!("capture: {e}"));
        }
    }
    if let Some(mut out_dev) = output.take() {
        let _ = out_dev.write_frame(&black_yuv);
        if let Err(e) = out_dev.close_checked() {
            errors.push(format!("output close: {e}"));
        }
    }
    if let Err(err) = loop_res {
        owner.state = "UNAVAILABLE".into();
        owner.reason = Some(err.to_string());
    }
    if !errors.is_empty() {
        let joined = errors.join("; ");
        let prev = owner.reason.take().unwrap_or_default();
        owner.state = "UNAVAILABLE".into();
        owner.reason = Some(if prev.is_empty() {
            format!("RECOVERY_FAILED: {joined}")
        } else {
            format!("{prev}; RECOVERY_FAILED: {joined}")
        });
    } else if owner.state != "UNAVAILABLE" {
        owner.state = "STOPPED".into();
    }
    let _ = save_json_atomic(&owner_path, &owner.to_json());
    if owner.state == "UNAVAILABLE" {
        return Err(DomainError::Unsupported(
            owner.reason.unwrap_or_else(|| "camera worker failed".into()),
        ));
    }
    Ok(String::new())
}

fn stop_broker(home: &Path, root: &Path, record: &BTreeMap<String, JsonVal>) -> DomainResult<()> {
    let owner_path = root.join("owner.json");
    if !worker_alive(record) {
        recover_node(home)?;
        if let Some(node) = record.get("node").and_then(JsonVal::as_str) {
            if Path::new(node).exists() {
                return Err(DomainError::Unsupported(
                    "owner kamera hilang; review device/receipt, tidak menebak cleanup.".into(),
                ));
            }
        }
        let st = record.get("state").and_then(JsonVal::as_str);
        if !matches!(st, None | Some("STOPPED")) && record.get("node").is_none() {
            let reason = record
                .get("reason")
                .and_then(JsonVal::as_str)
                .unwrap_or("owner kamera hilang sebelum output tercatat.");
            return Err(DomainError::Unsupported(reason.to_string()));
        }
        if !record.is_empty() {
            let _ = save_json_atomic(&owner_path, "{\"state\":\"STOPPED\",\"active\":false}\n");
        }
        return Ok(());
    }
    let pid = record.get("pid").and_then(JsonVal::as_i64).unwrap_or(0) as i32;
    send_sigterm(pid)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if !worker_alive(record) {
            let final_rec = read_json_obj(&owner_path);
            if final_rec.get("state").and_then(JsonVal::as_str) == Some("UNAVAILABLE") {
                let reason = final_rec
                    .get("reason")
                    .and_then(JsonVal::as_str)
                    .unwrap_or("recovery kamera gagal.");
                return Err(DomainError::Unsupported(reason.to_string()));
            }
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(DomainError::Unsupported(
        "owner belum berhenti; tutup pemakai kamera lalu review recovery.".into(),
    ))
}

pub fn run_camera(args: &[String]) -> DomainResult<String> {
    let action = parse_camera_args(args)?;
    let home = home_dir()?;
    let assets = home.join("bin/.ai");

    match action {
        CameraAction::Help => Ok(CAMERA_HELP.to_string()),
        CameraAction::VerifyModel => {
            let blur_model = resolve_blur_model(&home)?;
            let mut blur = BlurKernel::new(&blur_model)?;
            let mut blank = vec![0u8; CAMERA_WIDTH * CAMERA_HEIGHT * 3];
            blur.process(&mut blank, CAMERA_WIDTH, CAMERA_HEIGHT, CameraBlurLevel::Soft)?;
            blur.process(&mut blank, CAMERA_WIDTH, CAMERA_HEIGHT, CameraBlurLevel::Strong)?;
            let engine = if blur_model
                .extension()
                .and_then(|e| e.to_str())
                == Some("onnx")
            {
                "RVM-ONNX+Bokeh"
            } else {
                "TFLite+Bokeh"
            };
            Ok(format!("CAMERA_MODEL=PASS ({engine}, 2-mode)\n"))
        }
        CameraAction::InternalCapture { parent, source } => {
            let cur_src = raw_source()?;
            if cur_src.to_string_lossy() != source {
                return Err(DomainError::Unsupported("identitas source RGB berubah.".into()));
            }
            if unsafe { prctl(PR_SET_PDEATHSIG, SIGTERM as c_ulong, 0, 0, 0) } != 0
                || unsafe { getppid() } != parent
            {
                return Err(DomainError::Unsupported("capture parent hilang.".into()));
            }
            let err = Command::new("/usr/bin/ffmpeg")
                .args([
                    "-nostdin",
                    "-hide_banner",
                    "-loglevel",
                    "warning",
                    "-fflags",
                    "nobuffer",
                    "-flags",
                    "low_delay",
                    "-probesize",
                    "32",
                    "-analyzeduration",
                    "0",
                    "-threads",
                    "2",
                    "-f",
                    "v4l2",
                    "-input_format",
                    "mjpeg",
                    "-video_size",
                    &format!("{CAMERA_WIDTH}x{CAMERA_HEIGHT}"),
                    "-framerate",
                    &CAMERA_FPS.to_string(),
                    "-i",
                    &source,
                    "-an",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "bgr24",
                    "-threads",
                    "1",
                    "-flush_packets",
                    "1",
                    "pipe:1",
                ])
                .exec();
            Err(DomainError::Io(format!("exec ffmpeg failed: {err}")))
        }
        CameraAction::InternalWatch { token } => {
            let runtime = env::var("XDG_RUNTIME_DIR")
                .map_err(|_| DomainError::Unsupported("XDG_RUNTIME_DIR tidak tersedia.".into()))?;
            let root = PathBuf::from(runtime).join("arch-blueprint/ai-camera");
            fs::create_dir_all(&root)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", root.display())))?;
            let _ = fs::set_permissions(&root, fs::Permissions::from_mode(0o700));
            watch_worker(&home, &root, &token)
        }
        CameraAction::Status(_)
        | CameraAction::Set { .. }
        | CameraAction::Start
        | CameraAction::Stop => {
            let policy_path = env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"))
                .join("arch-blueprint/pc-mode");
            let policy = fs::read_to_string(&policy_path)
                .ok()
                .map(|s| s.trim().to_string());
            let enabling = matches!(
                action,
                CameraAction::Start | CameraAction::Set { enabled: true, .. }
            );
            if enabling {
                if let Some(ref p) = policy {
                    if p != "ai" && p != "off" {
                        return Err(DomainError::Unsupported(
                            "pemulihan perangkat belum selesai; gunakan pc ai off atau pc ai."
                                .into(),
                        ));
                    }
                }
            }
            if policy.as_deref() == Some("default")
                && matches!(
                    action,
                    CameraAction::Status(_) | CameraAction::Set { enabled: false, .. }
                )
            {
                let prefix = match action {
                    CameraAction::Status(t) | CameraAction::Set { target: t, .. } => t.prefix(),
                    _ => "AI_CAMERA",
                };
                return Ok(format!("{prefix}=OFF (pemulihan; kamera RGB native)\n"));
            }

            let runtime = env::var("XDG_RUNTIME_DIR")
                .map_err(|_| DomainError::Unsupported("XDG_RUNTIME_DIR tidak tersedia.".into()))?;
            let root = PathBuf::from(&runtime).join("arch-blueprint/ai-camera");
            fs::create_dir_all(&root)
                .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", root.display())))?;
            let _ = fs::set_permissions(&root, fs::Permissions::from_mode(0o700));

            let _api_lock = FileLockGuard::acquire_blocking(&root.join("api.lock"))?;
            let owner_path = root.join("owner.json");
            let req_path = root.join("request.json");
            let mut record = read_json_obj(&owner_path);

            if let CameraAction::Status(t) = action {
                let st = record.get("state").and_then(JsonVal::as_str);
                if policy.as_deref() == Some("off")
                    && !worker_alive(&record)
                    && matches!(st, None | Some("STOPPED"))
                {
                    return Ok(format!(
                        "{}=OFF (manual; kamera RGB native)\n{CAMERA_HELP}",
                        t.prefix()
                    ));
                }
                if !worker_alive(&record) || st != Some("READY") {
                    let reason = record
                        .get("reason")
                        .and_then(JsonVal::as_str)
                        .unwrap_or("broker kamera belum berjalan; ai kamera on.");
                    return Err(DomainError::Unsupported(reason.to_string()));
                }
                let active = record.get("active").and_then(JsonVal::as_bool).unwrap_or(false);
                let line = match t {
                    CameraTarget::Eye => {
                        let on = record.get("eye").and_then(JsonVal::as_bool).unwrap_or(false);
                        let est = record
                            .get("eye_state")
                            .and_then(JsonVal::as_str)
                            .unwrap_or("OFF");
                        format!("AI_EYE={} (CPU; {est})", if on { "ON" } else { "OFF" })
                    }
                    CameraTarget::Framing => {
                        let on = record.get("framing").and_then(JsonVal::as_bool).unwrap_or(false);
                        let trk = record
                            .get("tracking")
                            .and_then(JsonVal::as_str)
                            .unwrap_or("IDLE");
                        let zoom = record.get("zoom").and_then(JsonVal::as_f64).unwrap_or(1.0);
                        format!(
                            "AI_FRAMING={} (CPU; {}; {trk}; zoom={zoom:.2}x)",
                            if on { "ON" } else { "OFF" },
                            if active { "ACTIVE" } else { "IDLE" }
                        )
                    }
                    CameraTarget::Screen => {
                        let on = record.get("screen").and_then(JsonVal::as_bool).unwrap_or(false);
                        format!(
                            "AI_SCREEN={} (Wayland -> Camera AI; {})",
                            if on { "ON" } else { "OFF" },
                            if active { "ACTIVE" } else { "IDLE" }
                        )
                    }
                    CameraTarget::Blur => {
                        let screen_on =
                            record.get("screen").and_then(JsonVal::as_bool).unwrap_or(false);
                        let on = record.get("enabled").and_then(JsonVal::as_bool).unwrap_or(false);
                        let lvl = record
                            .get("blur_level")
                            .and_then(JsonVal::as_i64)
                            .map(|v| CameraBlurLevel::from_u8(v.clamp(1, 2) as u8))
                            .unwrap_or(CameraBlurLevel::Soft);
                        let backend = record
                            .get("backend")
                            .and_then(JsonVal::as_str)
                            .unwrap_or("OpenCV5 C++/Rust CPU");
                        if screen_on {
                            format!(
                                "AI_CAMERA=BAGI LAYAR (Wayland -> Camera AI; {})",
                                if active { "ACTIVE" } else { "IDLE" }
                            )
                        } else if on {
                            format!(
                                "AI_CAMERA=ON (mode {}/{}; {backend}; {})",
                                lvl.as_u8(),
                                lvl.label(),
                                if active { "ACTIVE" } else { "IDLE" }
                            )
                        } else {
                            format!(
                                "AI_CAMERA=OFF ({backend}; {})",
                                if active { "ACTIVE" } else { "IDLE" }
                            )
                        }
                    }
                };
                let fps_str = record
                    .get("fps")
                    .and_then(JsonVal::as_f64)
                    .map(|f| format!("{f:.1}"))
                    .unwrap_or_else(|| "belum diukur".into());
                let client_str = record
                    .get("client")
                    .and_then(JsonVal::as_str)
                    .unwrap_or("-");
                return Ok(format!(
                    "{line}\nINPUT={CAMERA_LABEL}; {CAMERA_WIDTH}x{CAMERA_HEIGHT}; FPS={fps_str}; CLIENT={client_str}\n{CAMERA_HELP}"
                ));
            }

            if matches!(action, CameraAction::Stop) {
                stop_broker(&home, &root, &record)?;
                return Ok("CAMERA_BROKER=STOPPED\n".into());
            }

            let cur_sid = current_session()?;
            // Preflight native models before altering live request
            if matches!(
                action,
                CameraAction::Set {
                    target: CameraTarget::Eye,
                    enabled: true,
                    ..
                }
            ) {
                let eye_model = assets.join("face_landmarker.task");
                verify_sha(
                    &eye_model,
                    CAMERA_EYE_MODEL_SHA,
                    "checksum asset eye contact salah; apply/verify blueprint dahulu.",
                )?;
                let _probe = EyeKernel::new(&eye_model)?;
            }
            if matches!(
                action,
                CameraAction::Set {
                    target: CameraTarget::Framing,
                    enabled: true,
                    ..
                }
            ) {
                let face_model = assets.join("face_detection_yunet_2023mar.onnx");
                verify_sha(
                    &face_model,
                    CAMERA_FACE_SHA,
                    "checksum detektor bingkai salah; apply asset canonical dahulu.",
                )?;
                let _probe = FramingKernel::new(&face_model)?;
            }

            if worker_alive(&record)
                && record.get("session").and_then(JsonVal::as_str) != Some(cur_sid.as_str())
            {
                stop_broker(&home, &root, &record)?;
                record = read_json_obj(&owner_path);
            }

            if !worker_alive(&record) {
                let _check_lock = FileLockGuard::try_acquire(&root.join("run.lock"))
                    .ok_or_else(|| DomainError::Unsupported("worker lock masih dipegang.".into()))?;
                drop(_check_lock);
                // Best-effort node cleanup: if a camera app still holds `/dev/video4`
                // open, keep the existing verified "Camera AI" loopback node so
                // `V4l2Output::open` adopts it seamlessly without killing the app.
                let _ = recover_node(&home);
                if let Some(node) = record.get("node").and_then(JsonVal::as_str) {
                    let node_path = Path::new(node);
                    if node_path.exists()
                        && find_orphaned_camera_ai_node().as_deref() != Some(node_path)
                    {
                        return Err(DomainError::Unsupported(
                            "node owner lama masih ada dan bukan Camera AI virtual; perlu review.".into(),
                        ));
                    }
                }
                let (grp_gid, has_mem) = group_info(CAMERA_GROUP)?;
                if has_mem
                    || unsafe { getgid() } == grp_gid
                    || current_groups().contains(&grp_gid)
                {
                    return Err(DomainError::Unsupported(
                        "private capture group sudah berisi anggota; raw bypass perlu review."
                            .into(),
                    ));
                }
                let token = random_hex_16()?;
                let seq = random_hex_16()?;
                let init_owner = format!(
                    "{{\"token\":{},\"session\":{},\"state\":\"STARTING\"}}\n",
                    escape_json_string(&token),
                    escape_json_string(&cur_sid),
                );
                save_json_atomic(&owner_path, &init_owner)?;
                let (init_en, init_lvl, init_fr, init_eye, init_screen) = match action {
                    CameraAction::Set {
                        target: CameraTarget::Blur,
                        enabled,
                        blur_level,
                    } => (
                        enabled,
                        blur_level.unwrap_or(CameraBlurLevel::Soft),
                        false,
                        false,
                        false,
                    ),
                    CameraAction::Set {
                        target: CameraTarget::Framing,
                        enabled,
                        ..
                    } => (false, CameraBlurLevel::Soft, enabled, false, false),
                    CameraAction::Set {
                        target: CameraTarget::Eye,
                        enabled,
                        ..
                    } => (false, CameraBlurLevel::Soft, false, enabled, false),
                    CameraAction::Set {
                        target: CameraTarget::Screen,
                        enabled,
                        ..
                    } => (false, CameraBlurLevel::Soft, false, false, enabled),
                    _ => (false, CameraBlurLevel::Soft, false, false, false),
                };
                let init_req = format!(
                    "{{\"token\":{},\"sequence\":{},\"enabled\":{},\"blur_level\":{},\"framing\":{},\"eye\":{},\"screen\":{}}}\n",
                    escape_json_string(&token),
                    escape_json_string(&seq),
                    init_en,
                    init_lvl.as_u8(),
                    init_fr,
                    init_eye,
                    init_screen
                );
                save_json_atomic(&req_path, &init_req)?;

                let user = current_username()?;
                let installed = home.join(".local/bin/blueprint");
                let exe = if installed.is_file() {
                    installed
                } else {
                    env::current_exe()
                        .map_err(|e| DomainError::Io(format!("current_exe: {e}")))?
                };
                let display = env::var("DISPLAY").unwrap_or_default();
                let wayland_display = env::var("WAYLAND_DISPLAY").unwrap_or_default();
                let xdg_state = env::var_os("XDG_STATE_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".local/state"));
                let log_out = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(root.join("worker.log"))
                    .map_err(|e| DomainError::Io(format!("open worker.log: {e}")))?;
                let log_err = log_out
                    .try_clone()
                    .map_err(|e| DomainError::Io(format!("clone worker.log: {e}")))?;

                let mut cmd = Command::new("sudo");
                cmd.args([
                    "-n",
                    "-u",
                    &user,
                    "-g",
                    CAMERA_GROUP,
                    "--",
                    "/usr/bin/env",
                    &format!("HOME={}", home.display()),
                    &format!("DISPLAY={display}"),
                    &format!("XDG_RUNTIME_DIR={runtime}"),
                    "PATH=/usr/bin:/bin",
                    &format!("XDG_STATE_HOME={}", xdg_state.display()),
                ]);
                if !wayland_display.is_empty() {
                    cmd.arg(format!("WAYLAND_DISPLAY={wayland_display}"));
                }
                cmd.args([
                    &exe.to_string_lossy(),
                    "zenbook-camera",
                    "_watch",
                    &token,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::from(log_out))
                .stderr(Stdio::from(log_err));
                unsafe {
                    cmd.pre_exec(|| {
                        let _ = setsid();
                        Ok(())
                    });
                }
                let mut child = cmd
                    .spawn()
                    .map_err(|e| DomainError::Io(format!("spawn camera worker: {e}")))?;
                let mut ready = false;
                for _ in 0..70 {
                    record = read_json_obj(&owner_path);
                    if worker_alive(&record)
                        && record.get("state").and_then(JsonVal::as_str) == Some("READY")
                    {
                        ready = true;
                        break;
                    }
                    if child.try_wait().ok().flatten().is_some() {
                        let reason = record
                            .get("reason")
                            .and_then(JsonVal::as_str)
                            .map(String::from)
                            .unwrap_or_else(|| {
                                format!("worker gagal; lihat {}", root.join("worker.log").display())
                            });
                        return Err(DomainError::Unsupported(reason));
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                if !ready {
                    let _ = stop_broker(&home, &root, &record);
                    return Err(DomainError::Unsupported(
                        "worker belum siap; start dibatalkan.".into(),
                    ));
                }
            }

            if record.get("state").and_then(JsonVal::as_str) != Some("READY") {
                let reason = record
                    .get("reason")
                    .and_then(JsonVal::as_str)
                    .unwrap_or("broker tidak siap.");
                return Err(DomainError::Unsupported(reason.to_string()));
            }

            if matches!(action, CameraAction::Start) {
                return Ok("CAMERA_BROKER=READY (default RAW; efek AI manual via Copilot+C / ai kamera on)\n".into());
            }

            if let CameraAction::Set {
                target,
                enabled,
                blur_level,
            } = action
            {
                let tok = record
                    .get("token")
                    .and_then(JsonVal::as_str)
                    .unwrap_or("")
                    .to_string();
                let seq = random_hex_16()?;
                let cur_en = record.get("enabled").and_then(JsonVal::as_bool).unwrap_or(false);
                let cur_lvl = record
                    .get("blur_level")
                    .and_then(JsonVal::as_i64)
                    .map(|v| CameraBlurLevel::from_u8(v.clamp(1, 2) as u8))
                    .unwrap_or(CameraBlurLevel::Soft);
                let cur_fr = record.get("framing").and_then(JsonVal::as_bool).unwrap_or(false);
                let cur_eye = record.get("eye").and_then(JsonVal::as_bool).unwrap_or(false);
                let (next_en, next_lvl, next_fr, next_eye, next_screen) = match target {
                    CameraTarget::Blur => (
                        enabled,
                        blur_level.unwrap_or(if enabled { cur_lvl } else { CameraBlurLevel::Soft }),
                        cur_fr,
                        cur_eye,
                        false,
                    ),
                    CameraTarget::Framing => (cur_en, cur_lvl, enabled, cur_eye, false),
                    CameraTarget::Eye => (cur_en, cur_lvl, cur_fr, enabled, false),
                    CameraTarget::Screen => (cur_en, cur_lvl, cur_fr, cur_eye, enabled),
                };
                let req_json = format!(
                    "{{\"token\":{},\"sequence\":{},\"enabled\":{},\"blur_level\":{},\"framing\":{},\"eye\":{},\"screen\":{}}}\n",
                    escape_json_string(&tok),
                    escape_json_string(&seq),
                    next_en,
                    next_lvl.as_u8(),
                    next_fr,
                    next_eye,
                    next_screen
                );
                save_json_atomic(&req_path, &req_json)?;
                for _ in 0..60 {
                    let cur = read_json_obj(&owner_path);
                    if !worker_alive(&cur)
                        || cur.get("state").and_then(JsonVal::as_str) != Some("READY")
                    {
                        let reason = cur
                            .get("reason")
                            .and_then(JsonVal::as_str)
                            .unwrap_or("worker berhenti.");
                        return Err(DomainError::Unsupported(reason.to_string()));
                    }
                    if cur.get("applied").and_then(JsonVal::as_str) == Some(seq.as_str()) {
                        let field = match target {
                            CameraTarget::Blur => "enabled",
                            CameraTarget::Framing => "framing",
                            CameraTarget::Eye => "eye",
                            CameraTarget::Screen => "screen",
                        };
                        let actual = cur.get(field).and_then(JsonVal::as_bool).unwrap_or(!enabled);
                        if actual != enabled {
                            return Err(DomainError::Unsupported(
                                "mode readback tidak cocok; bukan sukses.".into(),
                            ));
                        }
                        if target == CameraTarget::Screen {
                            return Ok(format!(
                                "AI_SCREEN={} (Wayland -> Camera AI; hot-switch aktif)\n",
                                if actual { "ON" } else { "OFF" }
                            ));
                        }
                        if target == CameraTarget::Blur && actual {
                            let actual_lvl = cur
                                .get("blur_level")
                                .and_then(JsonVal::as_i64)
                                .map(|v| CameraBlurLevel::from_u8(v.clamp(1, 2) as u8))
                                .unwrap_or(CameraBlurLevel::Soft);
                            if actual_lvl != next_lvl {
                                return Err(DomainError::Unsupported(
                                    "level blur readback tidak cocok; bukan sukses.".into(),
                                ));
                            }
                            return Ok(format!(
                                "AI_CAMERA=ON (mode {} {}; Camera AI; CPU; capture sesuai pemakai)\n",
                                actual_lvl.as_u8(),
                                actual_lvl.label()
                            ));
                        }
                        return Ok(format!(
                            "{}={} (Camera AI; CPU; capture sesuai pemakai)\n",
                            target.prefix(),
                            if actual { "ON" } else { "OFF" }
                        ));
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                return Err(DomainError::Unsupported(
                    "request belum diterapkan; baca status sebelum menganggap sukses.".into(),
                ));
            }
            Ok(String::new())
        }
    }
}

/// Cycles Camera AI Blur for `Copilot+C` (`zenbook-shortcut kamera`):
/// `RAW (OFF) -> Blur 1 (Halus) -> Blur 2 (Brutal) -> RAW (OFF)`.
/// Turning OFF also resets framing/eye back to RAW cleanly without dropping active video streams.
pub fn toggle_camera_shortcut() -> DomainResult<String> {
    let runtime = env::var("XDG_RUNTIME_DIR")
        .map_err(|_| DomainError::Unsupported("XDG_RUNTIME_DIR tidak tersedia.".into()))?;
    let owner_path = PathBuf::from(runtime).join("arch-blueprint/ai-camera/owner.json");
    let rec = read_json_obj(&owner_path);
    let alive = worker_alive(&rec);
    let blur_on = alive && rec.get("enabled").and_then(JsonVal::as_bool).unwrap_or(false);
    let blur_level = rec
        .get("blur_level")
        .and_then(JsonVal::as_i64)
        .map(|v| CameraBlurLevel::from_u8(v.clamp(1, 2) as u8))
        .unwrap_or(CameraBlurLevel::Soft);
    let other_on = alive
        && (rec.get("framing").and_then(JsonVal::as_bool).unwrap_or(false)
            || rec.get("eye").and_then(JsonVal::as_bool).unwrap_or(false));
    let screen_on = alive && rec.get("screen").and_then(JsonVal::as_bool).unwrap_or(false);
    if screen_on {
        let _ = run_camera(&["layar".into(), "off".into()])?;
        return Ok("Kamera AI: Bagi layar OFF (Webcam)\n".into());
    }
    match next_camera_shortcut_level(blur_on, blur_level, other_on) {
        Some(CameraBlurLevel::Soft) => {
            let _ = run_camera(&["on".into(), "1".into()])?;
            Ok("Kamera AI: Blur 1 (Halus)\n".into())
        }
        Some(CameraBlurLevel::Strong) => {
            let _ = run_camera(&["on".into(), "2".into()])?;
            Ok("Kamera AI: Blur 2 (Brutal)\n".into())
        }
        None => {
            let _ = run_camera(&["bingkai".into(), "off".into()]);
            let _ = run_camera(&["mata".into(), "off".into()]);
            let _ = run_camera(&["off".into()])?;
            Ok("Kamera AI: OFF (RAW)\n".into())
        }
    }
}

/// Toggles Wayland Screen Share via Camera AI for `Copilot+Ctrl+C` (`zenbook-shortcut kamera-layar`).
pub fn toggle_screen_shortcut() -> DomainResult<String> {
    let runtime = env::var("XDG_RUNTIME_DIR")
        .map_err(|_| DomainError::Unsupported("XDG_RUNTIME_DIR tidak tersedia.".into()))?;
    let owner_path = PathBuf::from(runtime).join("arch-blueprint/ai-camera/owner.json");
    let rec = read_json_obj(&owner_path);
    let alive = worker_alive(&rec);
    let screen_on = alive && rec.get("screen").and_then(JsonVal::as_bool).unwrap_or(false);
    if screen_on {
        let _ = run_camera(&["layar".into(), "off".into()])?;
        Ok("Kamera AI: Bagi layar OFF (Webcam)\n".into())
    } else {
        let _ = run_camera(&["layar".into(), "on".into()])?;
        Ok("Kamera AI: Bagi layar ON (Wayland -> Camera AI)\n".into())
    }
}
