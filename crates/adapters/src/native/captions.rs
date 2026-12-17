use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::env;
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use blueprint_domain::ai::{
    base64_encode, build_wav_pcm16_mono, is_blocked_dictation_wm_class, is_terminal_wm_class,
    normalize_whisper_text, parse_captions_args, pcm16_is_audible, pcm16_level_percent, pcm16_rms,
    trim_trailing_silence_pcm16, whisper_cli_args_with_gpu, CaptionsAction, CAPTIONS_MODEL_FILE,
    CAPTIONS_MODEL_SHA, CAPTIONS_MODEL_SIZE, CAPTIONS_RATE, DICTATION_MANUAL_MSG,
    VOICE_MAX_RECORD_SECS, VOICE_NODE, VOICE_SILENCE_TIMEOUT_MS,
};
use blueprint_domain::sync::escape_json_string;
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::{
    current_uid, random_hex_16, read_proc_identity, send_sigterm, send_sigusr1, wait_fd_readable,
    x11_server_identity, DlLib, FileLockGuard,
};

const PR_SET_PDEATHSIG: c_int = 1;
const SIGINT: c_int = 2;
const SIGHUP: c_int = 1;
const SIGTERM: c_int = 15;
const SIGUSR1: c_int = 10;

static WORKER_STOP: AtomicBool = AtomicBool::new(false);
static WORKER_FINISH: AtomicBool = AtomicBool::new(false);
static HUD_STATE: AtomicU8 = AtomicU8::new(0); // 0=ready, 1=speaking, 2=processing
static HUD_LEVEL: AtomicU8 = AtomicU8::new(0); // 0..=100 live mic level
static HUD_SILENCE_PCT: AtomicU8 = AtomicU8::new(100); // 100..=0 remaining 5s window
static HUD_SPIN_STEP: AtomicU8 = AtomicU8::new(0);

extern "C" fn on_stop_signal(_sig: c_int) {
    WORKER_STOP.store(true, Ordering::SeqCst);
}

extern "C" fn on_finish_signal(_sig: c_int) {
    WORKER_FINISH.store(true, Ordering::SeqCst);
}

extern "C" {
    fn prctl(option: c_int, arg2: c_ulong, arg3: c_ulong, arg4: c_ulong, arg5: c_ulong) -> c_int;
    fn getppid() -> c_int;
    fn setsid() -> c_int;
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
}

/// RAII WebRTC Voice Activity Detector backed by native `libfvad.so.0`.
pub struct VoiceActivity {
    handle: *mut c_void,
    free_fn: unsafe extern "C" fn(*mut c_void),
    process_fn: unsafe extern "C" fn(*mut c_void, *const i16, usize) -> c_int,
    _lib: DlLib,
}

impl VoiceActivity {
    pub fn new(sample_rate: u32, mode: i32) -> DomainResult<Self> {
        let lib = DlLib::open("libfvad.so.0")?;
        type FvadNew = unsafe extern "C" fn() -> *mut c_void;
        type FvadFree = unsafe extern "C" fn(*mut c_void);
        type FvadSetRate = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
        type FvadSetMode = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
        type FvadProcess = unsafe extern "C" fn(*mut c_void, *const i16, usize) -> c_int;

        let new_fn: FvadNew = unsafe { lib.symbol("fvad_new")? };
        let free_fn: FvadFree = unsafe { lib.symbol("fvad_free")? };
        let set_rate: FvadSetRate = unsafe { lib.symbol("fvad_set_sample_rate")? };
        let set_mode: FvadSetMode = unsafe { lib.symbol("fvad_set_mode")? };
        let process_fn: FvadProcess = unsafe { lib.symbol("fvad_process")? };

        let handle = unsafe { new_fn() };
        if handle.is_null() {
            return Err(DomainError::Unsupported(
                "deteksi ucapan tidak tersedia.".into(),
            ));
        }
        let rate_rc = unsafe { set_rate(handle, sample_rate as c_int) };
        let mode_rc = unsafe { set_mode(handle, mode as c_int) };
        if rate_rc != 0 || mode_rc != 0 {
            unsafe { free_fn(handle) };
            return Err(DomainError::Unsupported(
                "konfigurasi deteksi ucapan gagal.".into(),
            ));
        }
        Ok(Self {
            handle,
            free_fn,
            process_fn,
            _lib: lib,
        })
    }

    /// Evaluates one 10ms 16kHz s16le mono frame (320 bytes / 160 samples).
    pub fn process_frame_10ms(&self, raw: &[u8]) -> DomainResult<bool> {
        if raw.len() != 320 {
            return Err(DomainError::InvalidArgument(
                "frame deteksi ucapan harus 10ms (320 byte).".into(),
            ));
        }
        let mut pcm = [0i16; 160];
        for (i, sample) in pcm.iter_mut().enumerate() {
            *sample = i16::from_le_bytes([raw[2 * i], raw[2 * i + 1]]);
        }
        let rc = unsafe { (self.process_fn)(self.handle, pcm.as_ptr(), 160) };
        match rc {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(DomainError::Unsupported(
                "deteksi ucapan menolak format audio.".into(),
            )),
        }
    }
}

impl Drop for VoiceActivity {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { (self.free_fn)(self.handle) };
            self.handle = ptr::null_mut();
        }
    }
}

pub fn has_speech(raw: &[u8]) -> DomainResult<bool> {
    let vad = VoiceActivity::new(CAPTIONS_RATE, 2)?;
    let mut voiced = 0usize;
    let mut offset = 0usize;
    while offset + 320 <= raw.len() {
        if vad.process_frame_10ms(&raw[offset..offset + 320])? {
            voiced += 1;
            if voiced >= 20 {
                return Ok(true);
            }
        }
        offset += 320;
    }
    Ok(false)
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

fn model_path(home: &Path) -> PathBuf {
    home.join("bin/.teks").join(CAPTIONS_MODEL_FILE)
}

/// Fast startup check (regular file, owner, exact byte size) so `Copilot + D` opens instantly
/// without reading an ~834 MiB Whisper Large v3 Turbo file into RAM before `whisper-cli` loads it.
fn verify_model(home: &Path) -> DomainResult<PathBuf> {
    let path = model_path(home);
    let meta = fs::symlink_metadata(&path).map_err(|_| {
        DomainError::NotFound(format!(
            "model Whisper belum ada ({}); jalankan ai dikte verify atau apply blueprint.",
            CAPTIONS_MODEL_FILE
        ))
    })?;
    if meta.file_type().is_symlink()
        || !meta.is_file()
        || meta.uid() != current_uid()
        || meta.len() != CAPTIONS_MODEL_SIZE
    {
        return Err(DomainError::Unsupported(format!(
            "model Whisper tidak cocok ({}); jalankan ai dikte verify.",
            CAPTIONS_MODEL_FILE
        )));
    }
    Ok(path)
}

/// Full streaming SHA-256 verification via `sha256sum` for `ai dikte verify`.
fn verify_model_strict(home: &Path) -> DomainResult<String> {
    let path = verify_model(home)?;
    let out = Command::new("sha256sum")
        .arg(&path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| DomainError::Io(format!("sha256sum gagal: {e}")))?;
    if !out.status.success() {
        return Err(DomainError::Unsupported(
            "gagal menghitung SHA-256 model Whisper.".into(),
        ));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let actual = stdout.split_whitespace().next().unwrap_or("");
    if actual != CAPTIONS_MODEL_SHA {
        return Err(DomainError::Unsupported(format!(
            "SHA-256 model Whisper tidak cocok (diharapkan {}, terbaca {}).",
            CAPTIONS_MODEL_SHA, actual
        )));
    }
    Ok(format!(
        "AI_DICTATION_MODEL=OK ({}; {} bytes; sha256 verified)\n",
        CAPTIONS_MODEL_FILE, CAPTIONS_MODEL_SIZE
    ))
}

fn current_session_id() -> DomainResult<String> {
    if super::wayland::is_wayland_active() {
        let (_, pid, start) = super::wayland::wayland_session_identity()?;
        return Ok(format!("wl:{pid}:{start}"));
    }
    let display = env::var("DISPLAY").unwrap_or_default();
    let (_, pid, start) = x11_server_identity(&display)?;
    Ok(format!("{pid}:{start}"))
}

fn now_epoch_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn run_cmd_capture(program: &str, args: &[&str]) -> DomainResult<String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|_| DomainError::Unsupported(format!("provider gagal: {program}")))?;
    if !out.status.success() {
        return Err(DomainError::Unsupported(format!(
            "provider gagal: {program}"
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn pw_graph() -> DomainResult<Vec<JsonVal>> {
    let raw = run_cmd_capture("pw-dump", &[])?;
    let val = JsonParser::parse(&raw)
        .ok_or_else(|| DomainError::Unsupported("pw-dump JSON tidak valid.".into()))?;
    match val {
        JsonVal::Arr(items) => Ok(items),
        _ => Err(DomainError::Unsupported(
            "pw-dump bukan array node.".into(),
        )),
    }
}

fn node_pid_string(
    props: &BTreeMap<String, JsonVal>,
    clients: &BTreeMap<i64, &BTreeMap<String, JsonVal>>,
) -> Option<String> {
    if let Some(v) = props.get("application.process.id") {
        if let Some(n) = v.as_i64() {
            return Some(n.to_string());
        }
        if let Some(s) = v.as_str() {
            return Some(s.to_string());
        }
    }
    let cid = props.get("client.id")?.as_i64()?;
    let cprops = clients.get(&cid)?;
    let v = cprops.get("application.process.id")?;
    if let Some(n) = v.as_i64() {
        Some(n.to_string())
    } else {
        v.as_str().map(String::from)
    }
}

fn pw_node_exists(items: &[JsonVal], node_name: &str) -> bool {
    items.iter().any(|item| {
        item.as_obj()
            .and_then(|o| o.get("info"))
            .and_then(JsonVal::as_obj)
            .and_then(|i| i.get("props"))
            .and_then(JsonVal::as_obj)
            .and_then(|p| p.get("node.name"))
            .and_then(JsonVal::as_str)
            == Some(node_name)
    })
}

fn spawn_with_pdeathsig(program: &str, args: &[String]) -> DomainResult<Child> {
    let parent_pid = std::process::id() as c_int;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(move || {
            if prctl(PR_SET_PDEATHSIG, SIGTERM as c_ulong, 0, 0, 0) != 0
                || getppid() != parent_pid
            {
                return Err(std::io::Error::other("parent hilang"));
            }
            Ok(())
        });
    }
    cmd.spawn()
        .map_err(|e| DomainError::Io(format!("spawn {program}: {e}")))
}

fn terminate_child(child: &mut Option<Child>) -> DomainResult<()> {
    let Some(mut proc) = child.take() else {
        return Ok(());
    };
    if proc.try_wait().ok().flatten().is_none() {
        let _ = send_sigterm(proc.id() as i32);
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if proc.try_wait().ok().flatten().is_some() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(25));
    }
    let _ = proc.kill();
    let _ = proc.wait();
    Err(DomainError::Unsupported(
        "RECOVERY_FAILED: child caption belum berhenti.".into(),
    ))
}

fn run_whisper_once(
    model: &Path,
    translate: bool,
    pcm: &[u8],
    timeout: Duration,
    use_gpu: bool,
) -> DomainResult<String> {
    let args = whisper_cli_args_with_gpu(&model.to_string_lossy(), translate, use_gpu);
    let mut child = spawn_with_pdeathsig("whisper-cli", &args)?;
    let wav = build_wav_pcm16_mono(CAPTIONS_RATE, pcm);
    if let Some(mut stdin) = child.stdin.take() {
        let writer_handle = thread::spawn(move || {
            let _ = stdin.write_all(&wav);
        });
        let Some(mut stdout) = child.stdout.take() else {
            let mut opt = Some(child);
            let _ = terminate_child(&mut opt);
            return Err(DomainError::Io("whisper-cli stdout unavailable".into()));
        };
        let reader_handle = thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.read_to_end(&mut buf);
            buf
        });
        let deadline = Instant::now() + timeout;
        let status = loop {
            if let Some(st) = child
                .try_wait()
                .map_err(|e| DomainError::Io(format!("whisper wait: {e}")))?
            {
                break st;
            }
            if WORKER_STOP.load(Ordering::SeqCst) {
                let mut opt = Some(child);
                let _ = terminate_child(&mut opt);
                return Ok(String::new());
            }
            if Instant::now() >= deadline {
                let mut opt = Some(child);
                let _ = terminate_child(&mut opt);
                return Err(DomainError::Unsupported(
                    "ASR melewati batas waktu; tidak menumpuk antrean.".into(),
                ));
            }
            thread::sleep(Duration::from_millis(25));
        };
        let _ = writer_handle.join();
        let output = reader_handle.join().unwrap_or_default();
        if !status.success() || output.len() > 65_536 {
            return Err(DomainError::Unsupported(
                "provider transkripsi gagal.".into(),
            ));
        }
        Ok(normalize_whisper_text(&String::from_utf8_lossy(&output)))
    } else {
        let mut opt = Some(child);
        let _ = terminate_child(&mut opt);
        Err(DomainError::Io("whisper-cli stdin unavailable".into()))
    }
}

/// Runs Whisper Large v3 Turbo on Vulkan GPU (`ggml-vulkan` / Radeon 840M) with automatic
/// CPU fallback (`-ng`) if GPU initialization fails (e.g. headless VM or driver reset).
fn run_whisper(model: &Path, translate: bool, pcm: &[u8], timeout: Duration) -> DomainResult<String> {
    match run_whisper_once(model, translate, pcm, timeout, true) {
        Ok(text) => Ok(text),
        Err(_) if !WORKER_STOP.load(Ordering::SeqCst) => {
            run_whisper_once(model, translate, pcm, timeout, false)
        }
        Err(err) => Err(err),
    }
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

fn write_json_atomic(path: &Path, json_text: &str) -> DomainResult<()> {
    let tmp = path.with_extension("tmp");
    if is_symlink(&tmp) {
        return Err(DomainError::Unsupported(
            "state sementara berupa symlink.".into(),
        ));
    }
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp)
        .map_err(|e| DomainError::Io(format!("open {}: {e}", tmp.display())))?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))
        .map_err(|e| DomainError::Io(format!("chmod {}: {e}", tmp.display())))?;
    f.write_all(json_text.as_bytes())
        .map_err(|e| DomainError::Io(format!("write {}: {e}", tmp.display())))?;
    fs::rename(&tmp, path)
        .map_err(|e| DomainError::Io(format!("rename {}: {e}", path.display())))?;
    Ok(())
}

struct OwnerRecord<'a> {
    phase: &'a str,
    pid: Option<u32>,
    start: Option<&'a str>,
    token: Option<&'a str>,
    session: Option<&'a str>,
    translate: Option<bool>,
    reason: Option<&'a str>,
}

fn save_owner_json(path: &Path, rec: &OwnerRecord<'_>) -> DomainResult<()> {
    let mut fields = Vec::new();
    fields.push(format!("\"phase\":{}", escape_json_string(rec.phase)));
    fields.push(format!("\"updated\":{:.3}", now_epoch_secs()));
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
    if let Some(tr) = rec.translate {
        fields.push(format!("\"translate\":{}", if tr { "true" } else { "false" }));
    }
    if let Some(r) = rec.reason {
        fields.push(format!("\"reason\":{}", escape_json_string(r)));
    }
    write_json_atomic(path, &format!("{{{}}}\n", fields.join(",")))
}

fn worker_alive(record: &BTreeMap<String, JsonVal>, kind: &str) -> bool {
    let Some(pid) = record.get("pid").and_then(JsonVal::as_i64) else {
        return false;
    };
    let Some(start) = record.get("start").and_then(JsonVal::as_str) else {
        return false;
    };
    let Some(token) = record.get("token").and_then(JsonVal::as_str) else {
        return false;
    };
    if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let Some(proc) = read_proc_identity(pid as i32) else {
        return false;
    };
    proc.start_time == start
        && proc.cmdline.iter().any(|a| a == kind)
        && proc.cmdline.iter().any(|a| a == token)
}

fn validate_runtime_dir(subdir: &str, create: bool) -> DomainResult<Option<PathBuf>> {
    let xdg = env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if !xdg.starts_with('/') {
        return Err(DomainError::Unsupported(
            "XDG_RUNTIME_DIR tidak tersedia.".into(),
        ));
    }
    let base = PathBuf::from(&xdg);
    let parent = base.join("arch-blueprint");
    let root = parent.join(subdir);
    let uid = current_uid();
    for p in [&base, &parent, &root] {
        if is_symlink(p) {
            return Err(DomainError::Unsupported(
                "runtime bukan milik operator.".into(),
            ));
        }
        if let Ok(m) = fs::metadata(p) {
            if m.uid() != uid {
                return Err(DomainError::Unsupported(
                    "runtime bukan milik operator.".into(),
                ));
            }
        }
    }
    if !root.exists() && !create {
        return Ok(None);
    }
    fs::create_dir_all(&root)
        .map_err(|e| DomainError::Io(format!("mkdir {}: {e}", root.display())))?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))
        .map_err(|e| DomainError::Io(format!("chmod {}: {e}", root.display())))?;
    for name in [
        "api.lock",
        "worker.lock",
        "owner.json",
        "owner.tmp",
        "request.json",
        "request.tmp",
    ] {
        if is_symlink(&root.join(name)) {
            return Err(DomainError::Unsupported(
                "state runtime berupa symlink.".into(),
            ));
        }
    }
    Ok(Some(root))
}

fn check_pc_mode_ready(home: &Path) -> DomainResult<()> {
    let cfg = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("arch-blueprint/pc-mode");
    if let Ok(raw) = fs::read_to_string(&cfg) {
        let mode = raw.trim();
        if mode != "ai" && mode != "off" {
            return Err(DomainError::Unsupported(
                "pemulihan perangkat belum selesai; gunakan pc ai off atau pc ai.".into(),
            ));
        }
    }
    Ok(())
}

// --- Native GTK3 centered Mic-only HUD via DlLib + Cairo vector icon (zero external Cargo crates) ---

const DIKTE_OLED_CSS: &str = concat!(
    "window, window.background {\n",
    "  background-color: transparent;\n",
    "  border: none;\n",
    "  box-shadow: none;\n",
    "}\n",
    "button#dikte-mic-btn {\n",
    "  background-color: transparent;\n",
    "  background-image: none;\n",
    "  border: none;\n",
    "  border-radius: 28px;\n",
    "  padding: 0px;\n",
    "  margin: 0px;\n",
    "  min-height: 0px;\n",
    "  min-width: 0px;\n",
    "  box-shadow: none;\n",
    "  outline: none;\n",
    "}\n",
    "button#dikte-mic-btn:hover, button#dikte-mic-btn:focus {\n",
    "  background-color: transparent;\n",
    "  border: none;\n",
    "  box-shadow: none;\n",
    "  outline: none;\n",
    "}\n",
);

struct CairoApi {
    set_source_rgba: unsafe extern "C" fn(*mut c_void, f64, f64, f64, f64),
    set_line_width: unsafe extern "C" fn(*mut c_void, f64),
    set_line_cap: unsafe extern "C" fn(*mut c_void, c_int),
    new_path: unsafe extern "C" fn(*mut c_void),
    arc: unsafe extern "C" fn(*mut c_void, f64, f64, f64, f64, f64),
    move_to: unsafe extern "C" fn(*mut c_void, f64, f64),
    line_to: unsafe extern "C" fn(*mut c_void, f64, f64),
    stroke: unsafe extern "C" fn(*mut c_void),
    fill: unsafe extern "C" fn(*mut c_void),
    _cairo: DlLib,
}

impl CairoApi {
    fn load() -> DomainResult<Self> {
        let cairo = DlLib::open("libcairo.so.2")?;
        unsafe {
            Ok(Self {
                set_source_rgba: cairo.symbol("cairo_set_source_rgba")?,
                set_line_width: cairo.symbol("cairo_set_line_width")?,
                set_line_cap: cairo.symbol("cairo_set_line_cap")?,
                new_path: cairo.symbol("cairo_new_path")?,
                arc: cairo.symbol("cairo_arc")?,
                move_to: cairo.symbol("cairo_move_to")?,
                line_to: cairo.symbol("cairo_line_to")?,
                stroke: cairo.symbol("cairo_stroke")?,
                fill: cairo.symbol("cairo_fill")?,
                _cairo: cairo,
            })
        }
    }
}

struct GtkOverlayApi {
    gtk_init: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char),
    gtk_window_new: unsafe extern "C" fn(c_int) -> *mut c_void,
    gtk_window_set_title: unsafe extern "C" fn(*mut c_void, *const c_char),
    gtk_window_set_decorated: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_window_set_keep_above: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_window_set_accept_focus: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_window_set_focus_on_map: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_window_set_skip_taskbar_hint: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_window_set_skip_pager_hint: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_window_set_type_hint: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_window_move: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    gtk_widget_get_screen: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    gdk_screen_get_rgba_visual: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    gtk_widget_set_visual: unsafe extern "C" fn(*mut c_void, *mut c_void),
    gdk_screen_get_width: unsafe extern "C" fn(*mut c_void) -> c_int,
    gdk_screen_get_height: unsafe extern "C" fn(*mut c_void) -> c_int,
    gtk_css_provider_new: unsafe extern "C" fn() -> *mut c_void,
    gtk_css_provider_load_from_data:
        unsafe extern "C" fn(*mut c_void, *const c_char, isize, *mut *mut c_void) -> c_int,
    gtk_style_context_add_provider_for_screen: unsafe extern "C" fn(*mut c_void, *mut c_void, c_uint),
    g_object_unref: unsafe extern "C" fn(*mut c_void),
    gtk_container_add: unsafe extern "C" fn(*mut c_void, *mut c_void),
    gtk_button_new: unsafe extern "C" fn() -> *mut c_void,
    gtk_drawing_area_new: unsafe extern "C" fn() -> *mut c_void,
    gtk_widget_set_size_request: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    gtk_widget_set_name: unsafe extern "C" fn(*mut c_void, *const c_char),
    gtk_widget_queue_draw: unsafe extern "C" fn(*mut c_void),
    gtk_widget_set_focus_on_click: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_widget_show_all: unsafe extern "C" fn(*mut c_void),
    gtk_widget_hide: unsafe extern "C" fn(*mut c_void),
    gtk_widget_destroy: unsafe extern "C" fn(*mut c_void),
    gtk_events_pending: unsafe extern "C" fn() -> c_int,
    gtk_main_iteration_do: unsafe extern "C" fn(c_int) -> c_int,
    gdk_display_get_default: unsafe extern "C" fn() -> *mut c_void,
    gdk_display_flush: unsafe extern "C" fn(*mut c_void),
    gdk_display_sync: unsafe extern "C" fn(*mut c_void),
    gtk_main: unsafe extern "C" fn(),
    gtk_main_quit: unsafe extern "C" fn(),
    g_signal_connect_data: unsafe extern "C" fn(
        *mut c_void,
        *const c_char,
        *const c_void,
        *mut c_void,
        *const c_void,
        c_int,
    ) -> c_ulong,
    g_timeout_add: unsafe extern "C" fn(c_uint, extern "C" fn(*mut c_void) -> c_int, *mut c_void) -> c_uint,
    _gtk: DlLib,
    _gdk: DlLib,
    _gobject: DlLib,
    _glib: DlLib,
}

impl GtkOverlayApi {
    fn load() -> DomainResult<Self> {
        let gtk = DlLib::open("libgtk-3.so.0")?;
        let gdk = DlLib::open("libgdk-3.so.0")?;
        let gobject = DlLib::open("libgobject-2.0.so.0")?;
        let glib = DlLib::open("libglib-2.0.so.0")?;
        unsafe {
            Ok(Self {
                gtk_init: gtk.symbol("gtk_init")?,
                gtk_window_new: gtk.symbol("gtk_window_new")?,
                gtk_window_set_title: gtk.symbol("gtk_window_set_title")?,
                gtk_window_set_decorated: gtk.symbol("gtk_window_set_decorated")?,
                gtk_window_set_keep_above: gtk.symbol("gtk_window_set_keep_above")?,
                gtk_window_set_accept_focus: gtk.symbol("gtk_window_set_accept_focus")?,
                gtk_window_set_focus_on_map: gtk.symbol("gtk_window_set_focus_on_map")?,
                gtk_window_set_skip_taskbar_hint: gtk.symbol("gtk_window_set_skip_taskbar_hint")?,
                gtk_window_set_skip_pager_hint: gtk.symbol("gtk_window_set_skip_pager_hint")?,
                gtk_window_set_type_hint: gtk.symbol("gtk_window_set_type_hint")?,
                gtk_window_move: gtk.symbol("gtk_window_move")?,
                gtk_widget_get_screen: gtk.symbol("gtk_widget_get_screen")?,
                gdk_screen_get_rgba_visual: gdk.symbol("gdk_screen_get_rgba_visual")?,
                gtk_widget_set_visual: gtk.symbol("gtk_widget_set_visual")?,
                gdk_screen_get_width: gdk.symbol("gdk_screen_get_width")?,
                gdk_screen_get_height: gdk.symbol("gdk_screen_get_height")?,
                gtk_css_provider_new: gtk.symbol("gtk_css_provider_new")?,
                gtk_css_provider_load_from_data: gtk.symbol("gtk_css_provider_load_from_data")?,
                gtk_style_context_add_provider_for_screen: gtk
                    .symbol("gtk_style_context_add_provider_for_screen")?,
                g_object_unref: gobject.symbol("g_object_unref")?,
                gtk_container_add: gtk.symbol("gtk_container_add")?,
                gtk_button_new: gtk.symbol("gtk_button_new")?,
                gtk_drawing_area_new: gtk.symbol("gtk_drawing_area_new")?,
                gtk_widget_set_size_request: gtk.symbol("gtk_widget_set_size_request")?,
                gtk_widget_set_name: gtk.symbol("gtk_widget_set_name")?,
                gtk_widget_queue_draw: gtk.symbol("gtk_widget_queue_draw")?,
                gtk_widget_set_focus_on_click: gtk.symbol("gtk_widget_set_focus_on_click")?,
                gtk_widget_show_all: gtk.symbol("gtk_widget_show_all")?,
                gtk_widget_hide: gtk.symbol("gtk_widget_hide")?,
                gtk_widget_destroy: gtk.symbol("gtk_widget_destroy")?,
                gtk_events_pending: gtk.symbol("gtk_events_pending")?,
                gtk_main_iteration_do: gtk.symbol("gtk_main_iteration_do")?,
                gdk_display_get_default: gdk.symbol("gdk_display_get_default")?,
                gdk_display_flush: gdk.symbol("gdk_display_flush")?,
                gdk_display_sync: gdk.symbol("gdk_display_sync")?,
                gtk_main: gtk.symbol("gtk_main")?,
                gtk_main_quit: gtk.symbol("gtk_main_quit")?,
                g_signal_connect_data: gobject.symbol("g_signal_connect_data")?,
                g_timeout_add: glib.symbol("g_timeout_add")?,
                _gtk: gtk,
                _gdk: gdk,
                _gobject: gobject,
                _glib: glib,
            })
        }
    }
}

extern "C" fn on_finish_clicked(_widget: *mut c_void, _data: *mut c_void) {
    WORKER_FINISH.store(true, Ordering::SeqCst);
}

extern "C" fn on_delete_event(_widget: *mut c_void, _event: *mut c_void, _data: *mut c_void) -> c_int {
    WORKER_STOP.store(true, Ordering::SeqCst);
    1 // GDK_EVENT_STOP
}

/// Intercepts Enter (finish & transcribe immediately) and Esc (cancel) on the exclusive Wayland
/// layer-shell overlay so neither keystroke leaks into the focused form underneath.
extern "C" fn on_key_press(_widget: *mut c_void, event: *mut c_void, _data: *mut c_void) -> c_int {
    if event.is_null() {
        return 0;
    }
    // Verified x86_64 GdkEventKey ABI: offsetof(GdkEventKey, keyval) == 28.
    let keyval = unsafe { *((event as *const u8).add(28) as *const u32) };
    match keyval {
        0xff0d | 0xff8d => {
            // GDK_KEY_Return / GDK_KEY_KP_Enter -> finish & process immediately
            WORKER_FINISH.store(true, Ordering::SeqCst);
        }
        0xff1b => {
            // GDK_KEY_Escape -> cancel cleanly
            WORKER_STOP.store(true, Ordering::SeqCst);
        }
        _ => {}
    }
    1 // GDK_EVENT_STOP: consume key while dictation mic is active
}

/// Renders a standalone 56x56 circular OLED microphone badge with zero text clutter:
/// - Ready/pause: crisp white mic + quiet 5s countdown rim arc
/// - Speaking: coral-red mic + live amplitude ring reacting to real microphone RMS
/// - Processing: muted mic + smooth rotating progress arc while Whisper runs
extern "C" fn on_mic_draw(_widget: *mut c_void, cr: *mut c_void, data: *mut c_void) -> c_int {
    if cr.is_null() || data.is_null() {
        return 0;
    }
    let cairo = unsafe { &*(data as *const CairoApi) };
    let state = HUD_STATE.load(Ordering::Relaxed);
    let level = HUD_LEVEL.load(Ordering::Relaxed) as f64 / 100.0;
    let silence_frac = HUD_SILENCE_PCT.load(Ordering::Relaxed) as f64 / 100.0;
    let spin = HUD_SPIN_STEP.load(Ordering::Relaxed) as f64;
    let cx = 28.0_f64;
    let cy = 28.0_f64;
    let top_angle = -std::f64::consts::FRAC_PI_2;

    unsafe {
        (cairo.set_line_cap)(cr, 1); // CAIRO_LINE_CAP_ROUND

        // Pure OLED circular badge surface
        (cairo.new_path)(cr);
        (cairo.set_source_rgba)(cr, 0.0, 0.0, 0.0, 0.96);
        (cairo.arc)(cr, cx, cy, 25.5, 0.0, std::f64::consts::TAU);
        (cairo.fill)(cr);

        // Quiet hairline border
        (cairo.new_path)(cr);
        (cairo.set_source_rgba)(cr, 0.20, 0.20, 0.20, 1.0);
        (cairo.set_line_width)(cr, 1.2);
        (cairo.arc)(cr, cx, cy, 25.0, 0.0, std::f64::consts::TAU);
        (cairo.stroke)(cr);

        // State ring along the circular rim
        match state {
            1 => {
                // Active voice: reactive amplitude ring in coral-red
                let a = 0.45 + level * 0.55;
                (cairo.new_path)(cr);
                (cairo.set_source_rgba)(cr, 0.937, 0.267, 0.267, a);
                (cairo.set_line_width)(cr, 1.8 + level * 0.9);
                (cairo.arc)(cr, cx, cy, 24.6, 0.0, std::f64::consts::TAU);
                (cairo.stroke)(cr);
            }
            2 => {
                // Transcribing: smooth rotating progress arc
                let start = top_angle + (spin / 20.0) * std::f64::consts::TAU;
                (cairo.new_path)(cr);
                (cairo.set_source_rgba)(cr, 0.95, 0.95, 0.95, 0.9);
                (cairo.set_line_width)(cr, 2.0);
                (cairo.arc)(cr, cx, cy, 24.6, start, start + std::f64::consts::PI * 0.75);
                (cairo.stroke)(cr);
            }
            _ => {
                // Silent/waiting: subtle 5-second remaining arc
                if silence_frac > 0.01 {
                    (cairo.new_path)(cr);
                    (cairo.set_source_rgba)(cr, 0.48, 0.48, 0.48, 0.9);
                    (cairo.set_line_width)(cr, 1.6);
                    (cairo.arc)(
                        cr,
                        cx,
                        cy,
                        24.6,
                        top_angle,
                        top_angle + std::f64::consts::TAU * silence_frac,
                    );
                    (cairo.stroke)(cr);
                }
            }
        }

        // Centered vector microphone glyph
        match state {
            1 => (cairo.set_source_rgba)(cr, 0.937, 0.267, 0.267, 1.0), // #ef4444
            2 => (cairo.set_source_rgba)(cr, 0.72, 0.72, 0.72, 1.0),
            _ => (cairo.set_source_rgba)(cr, 1.0, 1.0, 1.0, 1.0),
        }

        // Capsule head
        (cairo.new_path)(cr);
        (cairo.arc)(cr, cx, 20.0, 4.4, std::f64::consts::PI, std::f64::consts::TAU);
        (cairo.arc)(cr, cx, 27.6, 4.4, 0.0, std::f64::consts::PI);
        (cairo.fill)(cr);

        // U-cradle
        (cairo.new_path)(cr);
        (cairo.set_line_width)(cr, 2.2);
        (cairo.arc)(cr, cx, 27.4, 8.2, 0.14, std::f64::consts::PI - 0.14);
        (cairo.stroke)(cr);

        // Stem + flat base
        (cairo.new_path)(cr);
        (cairo.move_to)(cr, cx, 35.8);
        (cairo.line_to)(cr, cx, 40.4);
        (cairo.move_to)(cr, cx - 5.2, 40.4);
        (cairo.line_to)(cr, cx + 5.2, 40.4);
        (cairo.stroke)(cr);
    }
    0
}

// --- Voice Dictation (clipboard 8s mode + Copilot+D voice typing) ---

#[derive(Debug, Clone, PartialEq, Eq)]
struct VoiceTarget {
    window: String,
    pid: i32,
    start: String,
    kind: String,
}

impl VoiceTarget {
    /// Compares window identity without failing when a browser tab or terminal updates its title.
    fn same_window(&self, other: &Self) -> bool {
        self.window == other.window && self.pid == other.pid && self.start == other.start
    }
}

fn current_voice_target() -> DomainResult<VoiceTarget> {
    if super::wayland::is_wayland_active() {
        let win = super::wayland::labwc_active_window()?.ok_or_else(|| {
            DomainError::Unsupported("tidak ada jendela aktif untuk menerima dikte.".into())
        })?;
        let proc = read_proc_identity(win.pid).ok_or_else(|| {
            DomainError::Unsupported("dikte hanya ke aplikasi milik pengguna saat ini.".into())
        })?;
        let kind = format!("{} {}", win.app_id, win.title).to_ascii_lowercase();
        if is_blocked_dictation_wm_class(&kind) {
            return Err(DomainError::Unsupported(
                "jendela autentikasi/password manager tidak menerima dikte.".into(),
            ));
        }
        return Ok(VoiceTarget {
            window: win.id.to_string(),
            pid: win.pid,
            start: proc.start_time,
            kind,
        });
    }
    let window = run_cmd_capture("xdotool", &["getactivewindow"])?;
    let pid_str = run_cmd_capture("xdotool", &["getwindowpid", &window])?;
    let pid: i32 = pid_str
        .parse()
        .map_err(|_| DomainError::Unsupported("PID jendela aktif tidak valid.".into()))?;
    let proc = read_proc_identity(pid).ok_or_else(|| {
        DomainError::Unsupported("dikte hanya ke aplikasi milik pengguna saat ini.".into())
    })?;
    let kind = run_cmd_capture("xprop", &["-id", &window, "WM_CLASS"])?.to_ascii_lowercase();
    if is_blocked_dictation_wm_class(&kind) {
        return Err(DomainError::Unsupported(
            "jendela autentikasi/password manager tidak menerima dikte.".into(),
        ));
    }
    Ok(VoiceTarget {
        window,
        pid,
        start: proc.start_time,
        kind,
    })
}

fn wait_wayland_modifiers_released(max_wait: Duration) {
    let Ok(mut ev) = super::wayland::EvdevKeyboardWatcher::open() else {
        return;
    };
    let deadline = Instant::now() + max_wait;
    while Instant::now() < deadline {
        let _ = ev.poll_events(0);
        let held = ev.is_key_down(super::wayland::KEY_LEFTMETA)
            || ev.is_key_down(super::wayland::KEY_RIGHTMETA)
            || ev.is_key_down(super::wayland::KEY_LEFTSHIFT)
            || ev.is_key_down(super::wayland::KEY_RIGHTSHIFT)
            || ev.is_key_down(super::wayland::KEY_F23)
            || ev.is_key_down(super::wayland::KEY_LEFTCTRL)
            || ev.is_key_down(super::wayland::KEY_RIGHTCTRL)
            || ev.is_key_down(super::wayland::KEY_LEFTALT)
            || ev.is_key_down(super::wayland::KEY_RIGHTALT);
        if !held {
            break;
        }
        thread::sleep(Duration::from_millis(15));
    }
}

fn voice_insert_via_copyq(text: &str, target: &VoiceTarget) -> DomainResult<()> {
    if !current_voice_target()?.same_window(target) {
        return Err(DomainError::Unsupported(
            "jendela berubah; dikte dibatalkan agar tidak masuk ke aplikasi lain.".into(),
        ));
    }
    if super::wayland::is_wayland_active() {
        wait_wayland_modifiers_released(Duration::from_millis(350));
        if let Ok(view_id) = target.window.parse::<u64>() {
            let _ = super::wayland::labwc_focus_view(view_id);
        }
        if !current_voice_target()?.same_window(target) {
            return Err(DomainError::Unsupported(
                "jendela berubah; dikte dibatalkan.".into(),
            ));
        }
        return super::wayland::wl_type_text(text);
    }
    let tag = random_hex_16()?;
    let b64 = base64_encode(text.as_bytes());
    let key = if is_terminal_wm_class(&target.kind) {
        "ctrl+shift+v"
    } else {
        "ctrl+v"
    };
    let script = format!(
        "var saved={{}}, total=0;\n\
         str(clipboard('?')).split(String.fromCharCode(10)).forEach(function(m) {{\n\
             if(m) {{ var b=clipboard(m); total+=b.length; saved[m]=b; }}\n\
         }});\n\
         if(total>16*1024*1024) throw Error('Clipboard terlalu besar untuk pemulihan dikte.');\n\
         var tag={tag_js}, text=str(fromBase64({b64_js}));\n\
         try {{\n\
             if(queryKeyboardModifiers().length) throw Error('Lepaskan tombol modifier untuk dikte.');\n\
             var w=execute('xdotool','getactivewindow');\n\
             if(!w || w.exit_code!==0 || str(w.stdout).trim()!=={win_js}) throw Error('Jendela berubah.');\n\
             copy(mimeText,text,'application/x-blueprint-dictation',tag,'x-kde-passwordManagerHint','secret');\n\
             w=execute('xdotool','getactivewindow');\n\
             if(!w || str(w.stdout).trim()!=={win_js}) throw Error('Jendela berubah.');\n\
             var r=execute('xdotool','key','--clearmodifiers',{key_js});\n\
             if(!r || r.exit_code!==0) throw Error('Aplikasi tidak menerima paste.');\n\
             sleep(450);\n\
         }} finally {{\n\
             if(str(clipboard('application/x-blueprint-dictation'))===tag) copy(saved);\n\
         }}\n\
         print('INSERTED');\n",
        tag_js = escape_json_string(&tag),
        b64_js = escape_json_string(&b64),
        win_js = escape_json_string(&target.window),
        key_js = escape_json_string(key),
    );
    let mut child = Command::new("copyq")
        .args(["eval", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| {
            DomainError::Unsupported(
                "dikte tidak dimasukkan; fokus/clipboard/modifier tidak siap.".into(),
            )
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(script.as_bytes());
    }
    let out = child.wait_with_output().map_err(|_| {
        DomainError::Unsupported(
            "dikte tidak dimasukkan; fokus/clipboard/modifier tidak siap.".into(),
        )
    })?;
    if !out.status.success() || String::from_utf8_lossy(&out.stdout).trim() != "INSERTED" {
        return Err(DomainError::Unsupported(
            "dikte tidak dimasukkan; fokus/clipboard/modifier tidak siap.".into(),
        ));
    }
    Ok(())
}

fn find_default_audio_source() -> DomainResult<(String, i64, String)> {
    let selected = run_cmd_capture("pactl", &["get-default-source"])?;
    if selected.is_empty() || selected.ends_with(".monitor") {
        return Err(DomainError::Unsupported(
            "pilih mikrofon aktif (PC/kabel/Bluetooth); monitor speaker bukan input dikte.".into(),
        ));
    }
    if let Ok(mute_out) = run_cmd_capture("pactl", &["get-source-mute", &selected]) {
        if mute_out.to_ascii_lowercase().contains("yes") {
            return Err(DomainError::Unsupported(
                "mikrofon sedang dibisukan; tekan F9 untuk menyalakan.".into(),
            ));
        }
    }
    let items = pw_graph()?;
    let mut matches = Vec::new();
    for item in &items {
        let Some(obj) = item.as_obj() else { continue };
        let Some(ty) = obj.get("type").and_then(JsonVal::as_str) else { continue };
        if !ty.ends_with(":Node") {
            continue;
        }
        let Some(id) = obj.get("id").and_then(JsonVal::as_i64) else { continue };
        let Some(props) = obj
            .get("info")
            .and_then(JsonVal::as_obj)
            .and_then(|i| i.get("props"))
            .and_then(JsonVal::as_obj)
        else {
            continue;
        };
        let media_class = props.get("media.class").and_then(JsonVal::as_str);
        if props.get("node.name").and_then(JsonVal::as_str) == Some(selected.as_str())
            && matches!(media_class, Some("Audio/Source" | "Audio/Source/Virtual"))
        {
            let serial = props
                .get("object.serial")
                .and_then(|v| {
                    v.as_i64()
                        .map(|n| n.to_string())
                        .or_else(|| v.as_str().map(String::from))
                })
                .unwrap_or_default();
            matches.push((id, serial));
        }
    }
    if matches.len() != 1 {
        return Err(DomainError::Unsupported(
            "pilih mikrofon aktif (PC/kabel/Bluetooth); monitor speaker bukan input dikte.".into(),
        ));
    }
    Ok((selected, matches[0].0, matches[0].1.clone()))
}

fn verify_voice_source_linked(capture_pid: u32, expected_source_id: i64) -> DomainResult<bool> {
    let items = pw_graph()?;
    let mut clients: BTreeMap<i64, &BTreeMap<String, JsonVal>> = BTreeMap::new();
    let mut own = Vec::new();
    for item in &items {
        let Some(obj) = item.as_obj() else { continue };
        let Some(id) = obj.get("id").and_then(JsonVal::as_i64) else { continue };
        let Some(ty) = obj.get("type").and_then(JsonVal::as_str) else { continue };
        let Some(props) = obj
            .get("info")
            .and_then(JsonVal::as_obj)
            .and_then(|i| i.get("props"))
            .and_then(JsonVal::as_obj)
        else {
            continue;
        };
        if ty.ends_with(":Client") {
            clients.insert(id, props);
        }
    }
    let pid_str = capture_pid.to_string();
    for item in &items {
        let Some(obj) = item.as_obj() else { continue };
        let Some(id) = obj.get("id").and_then(JsonVal::as_i64) else { continue };
        let Some(ty) = obj.get("type").and_then(JsonVal::as_str) else { continue };
        if !ty.ends_with(":Node") {
            continue;
        }
        let Some(props) = obj
            .get("info")
            .and_then(JsonVal::as_obj)
            .and_then(|i| i.get("props"))
            .and_then(JsonVal::as_obj)
        else {
            continue;
        };
        if props.get("node.name").and_then(JsonVal::as_str) == Some(VOICE_NODE)
            && node_pid_string(props, &clients).as_deref() == Some(pid_str.as_str())
        {
            own.push(id);
        }
    }
    if own.len() != 1 {
        return Ok(false);
    }
    let own_id = own[0];
    let mut links = BTreeSet::new();
    for item in &items {
        let Some(obj) = item.as_obj() else { continue };
        let Some(ty) = obj.get("type").and_then(JsonVal::as_str) else { continue };
        if !ty.ends_with(":Link") {
            continue;
        }
        let Some(info) = obj.get("info").and_then(JsonVal::as_obj) else { continue };
        if info.get("input-node-id").and_then(JsonVal::as_i64) == Some(own_id) {
            if let Some(out_id) = info.get("output-node-id").and_then(JsonVal::as_i64) {
                links.insert(out_id);
            }
        }
    }
    Ok(links.len() == 1 && links.contains(&expected_source_id))
}

fn run_dictate_clipboard(home: &Path) -> DomainResult<String> {
    let _ = current_session_id()?;
    let model = verify_model(home)?;
    let (selected, expected_id, _) = find_default_audio_source()?;
    let Some(root) = validate_runtime_dir("ai-dikte", true)? else {
        return Err(DomainError::Unsupported("runtime dikte tidak tersedia.".into()));
    };
    let _lock = FileLockGuard::try_acquire(&root.join("lock"))
        .ok_or_else(|| DomainError::Unsupported("sesi dikte sudah berjalan.".into()))?;

    let props = format!(
        "{{node.name={VOICE_NODE} node.dont-fallback=true node.dont-move=true media.role=Communication}}"
    );
    let mut capture = spawn_with_pdeathsig(
        "pw-record",
        &[
            "--target".into(),
            selected,
            "--properties".into(),
            props,
            "--rate".into(),
            CAPTIONS_RATE.to_string(),
            "--channels".into(),
            "1".into(),
            "--format".into(),
            "s16".into(),
            "--raw".into(),
            "-".into(),
        ],
    )?;
    let cap_pid = capture.id();
    let cap_stdout = capture
        .stdout
        .take()
        .ok_or_else(|| DomainError::Io("pw-record stdout unavailable".into()))?;
    let halted = Arc::new(AtomicBool::new(false));
    let audio_buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let max_8s = (CAPTIONS_RATE as usize) * 2 * 8;

    let h_clone = halted.clone();
    let b_clone = audio_buf.clone();
    let reader = thread::spawn(move || {
        let fd = cap_stdout.as_raw_fd();
        let mut chunk = vec![0u8; (CAPTIONS_RATE as usize) * 2];
        while !h_clone.load(Ordering::SeqCst) {
            if !wait_fd_readable(fd, 200) {
                continue;
            }
            let n = unsafe { read(fd, chunk.as_mut_ptr() as *mut c_void, chunk.len()) };
            if n <= 0 {
                break;
            }
            if let Ok(mut buf) = b_clone.lock() {
                let rem = max_8s.saturating_sub(buf.len());
                if rem > 0 {
                    buf.extend_from_slice(&chunk[..(n as usize).min(rem)]);
                }
            }
        }
    });

    let link_deadline = Instant::now() + Duration::from_secs(3);
    while !verify_voice_source_linked(cap_pid, expected_id).unwrap_or(false) {
        if capture.try_wait().ok().flatten().is_some() || Instant::now() >= link_deadline {
            halted.store(true, Ordering::SeqCst);
            let mut opt = Some(capture);
            let _ = terminate_child(&mut opt);
            let _ = reader.join();
            return Err(DomainError::Unsupported(
                "input dikte tidak terhubung ke mikrofon yang dipilih.".into(),
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }

    println!("AI_DICTATION=LISTENING (8 detik; lokal; Ctrl+C membatalkan)");
    let rec_deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < rec_deadline {
        if capture.try_wait().ok().flatten().is_some() {
            halted.store(true, Ordering::SeqCst);
            let _ = reader.join();
            return Err(DomainError::Unsupported(
                "capture dikte berhenti sebelum selesai.".into(),
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
    let still_linked = verify_voice_source_linked(cap_pid, expected_id).unwrap_or(false);
    let mut opt = Some(capture);
    let _ = terminate_child(&mut opt);
    halted.store(true, Ordering::SeqCst);
    let _ = reader.join();

    if !still_linked {
        return Err(DomainError::Unsupported(
            "mikrofon berubah/hilang; clipboard dipertahankan.".into(),
        ));
    }
    let audio = audio_buf.lock().map(|b| b.clone()).unwrap_or_default();
    if !pcm16_is_audible(&audio) || !has_speech(&audio)? {
        return Err(DomainError::Unsupported(
            "tidak ada ucapan; clipboard dipertahankan.".into(),
        ));
    }
    let text = run_whisper(&model, false, &audio, Duration::from_secs(20))?;
    if text.is_empty() {
        return Err(DomainError::Unsupported(
            "ucapan tidak dikenali; clipboard dipertahankan.".into(),
        ));
    }

    if super::wayland::is_wayland_active() {
        super::wayland::wl_copy_text(&text)?;
        if super::wayland::wl_paste_text().as_deref() != Some(text.as_str()) {
            return Err(DomainError::Unsupported(
                "clipboard dikte Wayland belum cocok.".into(),
            ));
        }
        return Ok("AI_DICTATION=COPIED; tempel dengan shortcut aplikasi Anda.\n".into());
    }

    let mut xclip = Command::new("xclip")
        .args(["-selection", "clipboard"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| DomainError::Unsupported("xclip tidak tersedia.".into()))?;
    if let Some(mut stdin) = xclip.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    let st = xclip
        .wait()
        .map_err(|e| DomainError::Io(format!("xclip wait: {e}")))?;
    if !st.success() {
        return Err(DomainError::Unsupported("gagal menyalin ke clipboard.".into()));
    }
    let verify = Command::new("xclip")
        .args(["-selection", "clipboard", "-o"])
        .output()
        .map_err(|e| DomainError::Io(format!("xclip verify: {e}")))?;
    if !verify.status.success() || verify.stdout != text.as_bytes() {
        return Err(DomainError::Unsupported(
            "clipboard dikte belum cocok.".into(),
        ));
    }
    Ok("AI_DICTATION=COPIED; tempel dengan shortcut aplikasi Anda.\n".into())
}

// --- Win+H toggle voice worker with X11 Escape grab + GTK3 banner ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VoiceKeyEvent {
    None,
    Cancel,
    Finish,
}

struct X11EscapeGrab {
    dpy: *mut c_void,
    escape_keycode: c_int,
    return_keycode: c_int,
    kp_enter_keycode: c_int,
    pending_fn: unsafe extern "C" fn(*mut c_void) -> c_int,
    next_event_fn: unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int,
    close_fn: unsafe extern "C" fn(*mut c_void) -> c_int,
    _lib: DlLib,
}

impl X11EscapeGrab {
    fn grab() -> DomainResult<Self> {
        let lib = DlLib::open("libX11.so.6")?;
        type XOpen = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type XDefRoot = unsafe extern "C" fn(*mut c_void) -> c_ulong;
        type XKeysymToCode = unsafe extern "C" fn(*mut c_void, c_ulong) -> u8;
        type XGrabKey = unsafe extern "C" fn(
            *mut c_void,
            c_int,
            c_uint,
            c_ulong,
            c_int,
            c_int,
            c_int,
        ) -> c_int;
        type XSync = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
        type XPending = unsafe extern "C" fn(*mut c_void) -> c_int;
        type XNextEvent = unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int;
        type XClose = unsafe extern "C" fn(*mut c_void) -> c_int;

        let open: XOpen = unsafe { lib.symbol("XOpenDisplay")? };
        let def_root: XDefRoot = unsafe { lib.symbol("XDefaultRootWindow")? };
        let ks_to_code: XKeysymToCode = unsafe { lib.symbol("XKeysymToKeycode")? };
        let grab_key: XGrabKey = unsafe { lib.symbol("XGrabKey")? };
        let sync: XSync = unsafe { lib.symbol("XSync")? };
        let pending_fn: XPending = unsafe { lib.symbol("XPending")? };
        let next_event_fn: XNextEvent = unsafe { lib.symbol("XNextEvent")? };
        let close_fn: XClose = unsafe { lib.symbol("XCloseDisplay")? };

        let dpy = unsafe { open(ptr::null()) };
        if dpy.is_null() {
            return Err(DomainError::Unsupported(
                "XOpenDisplay gagal untuk dikte.".into(),
            ));
        }
        let root = unsafe { def_root(dpy) };
        let escape_keycode = unsafe { ks_to_code(dpy, 0xff1b) as c_int }; // XK_Escape
        let return_keycode = unsafe { ks_to_code(dpy, 0xff0d) as c_int }; // XK_Return
        let kp_enter_keycode = unsafe { ks_to_code(dpy, 0xff8d) as c_int }; // XK_KP_Enter
        unsafe {
            // AnyModifier = 1 << 15, GrabModeAsync = 1
            for kc in [escape_keycode, return_keycode, kp_enter_keycode] {
                if kc > 0 {
                    grab_key(dpy, kc, 1 << 15, root, 0, 1, 1);
                }
            }
            sync(dpy, 0);
        }
        Ok(Self {
            dpy,
            escape_keycode,
            return_keycode,
            kp_enter_keycode,
            pending_fn,
            next_event_fn,
            close_fn,
            _lib: lib,
        })
    }

    fn poll_action(&self) -> VoiceKeyEvent {
        let mut ev = [0u8; 192];
        while unsafe { (self.pending_fn)(self.dpy) } > 0 {
            unsafe { (self.next_event_fn)(self.dpy, ev.as_mut_ptr()) };
            // XKeyEvent: type (c_int at 0, KeyPress=2), keycode (c_uint at offset 84 on x86_64)
            let ev_type = i32::from_ne_bytes([ev[0], ev[1], ev[2], ev[3]]);
            let keycode = u32::from_ne_bytes([ev[84], ev[85], ev[86], ev[87]]) as c_int;
            if ev_type == 2 {
                if keycode == self.escape_keycode {
                    return VoiceKeyEvent::Cancel;
                }
                if keycode == self.return_keycode || keycode == self.kp_enter_keycode {
                    return VoiceKeyEvent::Finish;
                }
            }
        }
        VoiceKeyEvent::None
    }
}

impl Drop for X11EscapeGrab {
    fn drop(&mut self) {
        if !self.dpy.is_null() {
            unsafe { (self.close_fn)(self.dpy) };
            self.dpy = ptr::null_mut();
        }
    }
}

enum EscapeWatcher {
    Wayland(super::wayland::EvdevKeyboardWatcher),
    X11(X11EscapeGrab),
}

impl EscapeWatcher {
    fn grab() -> DomainResult<Self> {
        if super::wayland::is_wayland_active() {
            return Ok(Self::Wayland(super::wayland::EvdevKeyboardWatcher::open()?));
        }
        Ok(Self::X11(X11EscapeGrab::grab()?))
    }

    fn poll_action(&mut self) -> VoiceKeyEvent {
        match self {
            Self::Wayland(ev) => {
                for (code, val) in ev.poll_events(0) {
                    if val != 1 {
                        continue;
                    }
                    if code == super::wayland::KEY_ESC {
                        return VoiceKeyEvent::Cancel;
                    }
                    if code == super::wayland::KEY_ENTER || code == super::wayland::KEY_KPENTER {
                        return VoiceKeyEvent::Finish;
                    }
                }
                VoiceKeyEvent::None
            }
            Self::X11(x) => x.poll_action(),
        }
    }
}

struct WaylandLayerShellGuard {
    set_kb: unsafe extern "C" fn(*mut c_void, c_int),
    _lib: DlLib,
}

fn try_attach_wayland_layer_shell(window: *mut c_void) -> Option<WaylandLayerShellGuard> {
    if !super::wayland::is_wayland_active() {
        return None;
    }
    let lib = DlLib::open("libgtk-layer-shell.so.0").ok()?;
    type InitFn = unsafe extern "C" fn(*mut c_void);
    type SetLayerFn = unsafe extern "C" fn(*mut c_void, c_int);
    type SetKbFn = unsafe extern "C" fn(*mut c_void, c_int);
    unsafe {
        let init: InitFn = lib.symbol("gtk_layer_init_for_window").ok()?;
        let set_layer: SetLayerFn = lib.symbol("gtk_layer_set_layer").ok()?;
        let set_kb: SetKbFn = lib.symbol("gtk_layer_set_keyboard_mode").ok()?;
        init(window);
        set_layer(window, 3); // GTK_LAYER_SHELL_LAYER_OVERLAY
        // Unanchored on all edges -> centered cleanly on screen.
        // Exclusive keyboard mode intercepts Enter (finish) & Esc (cancel) without leaking
        // keystrokes to the form underneath; flushed & unmapped before pasting so Labwc
        // restores keyboard focus cleanly to the target form.
        set_kb(window, 1); // GTK_LAYER_SHELL_KEYBOARD_MODE_EXCLUSIVE
        Some(WaylandLayerShellGuard { set_kb, _lib: lib })
    }
}

fn notify_dictation_error(detail: &str) {
    let brief = detail.lines().next().unwrap_or("Dikte suara gagal");
    let _ = Command::new("notify-send")
        .args(["-a", "blueprint", "Dikte suara", brief])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

struct VoiceTickState {
    api: *const GtkOverlayApi,
    mic_area: *mut c_void,
    x11: EscapeWatcher,
    wayland_exclusive: bool,
    done: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    target: VoiceTarget,
    sid: String,
    home: PathBuf,
    owner_path: PathBuf,
    pid: u32,
    start: String,
    token: String,
    capture_pid: u32,
    expected_source_id: i64,
    checked: Instant,
}

extern "C" fn voice_gtk_tick(data: *mut c_void) -> c_int {
    let st = unsafe { &mut *(data as *mut VoiceTickState) };
    let api = unsafe { &*st.api };

    if !st.wayland_exclusive {
        match st.x11.poll_action() {
            VoiceKeyEvent::Cancel => {
                WORKER_STOP.store(true, Ordering::SeqCst);
            }
            VoiceKeyEvent::Finish => {
                WORKER_FINISH.store(true, Ordering::SeqCst);
            }
            VoiceKeyEvent::None => {}
        }
    }
    if WORKER_STOP.load(Ordering::SeqCst) || st.done.load(Ordering::SeqCst) {
        unsafe { (api.gtk_main_quit)() };
        return 0;
    }
    if st.error.lock().ok().and_then(|e| e.clone()).is_some() {
        unsafe { (api.gtk_main_quit)() };
        return 0;
    }
    let finishing = WORKER_FINISH.load(Ordering::SeqCst);
    if st.checked.elapsed() >= Duration::from_secs(1) {
        st.checked = Instant::now();
        let ok_session = current_session_id().ok().as_deref() == Some(st.sid.as_str());
        let ok_target = current_voice_target()
            .ok()
            .is_some_and(|cur| cur.same_window(&st.target));
        if !ok_session || !ok_target {
            if let Ok(mut e) = st.error.lock() {
                *e = Some("jendela/sesi berubah; dikte dibatalkan.".into());
            }
            WORKER_STOP.store(true, Ordering::SeqCst);
            unsafe { (api.gtk_main_quit)() };
            return 0;
        }
        if check_pc_mode_ready(&st.home).is_err() {
            WORKER_STOP.store(true, Ordering::SeqCst);
            unsafe { (api.gtk_main_quit)() };
            return 0;
        }
        if !finishing
            && !verify_voice_source_linked(st.capture_pid, st.expected_source_id).unwrap_or(false)
            && !WORKER_FINISH.load(Ordering::SeqCst)
            && !st.done.load(Ordering::SeqCst)
        {
            if let Ok(mut e) = st.error.lock() {
                *e = Some("mikrofon dipindah/hilang; sesi dikte dihentikan.".into());
            }
            WORKER_STOP.store(true, Ordering::SeqCst);
            unsafe { (api.gtk_main_quit)() };
            return 0;
        }
        let _ = save_owner_json(
            &st.owner_path,
            &OwnerRecord {
                phase: "READY",
                pid: Some(st.pid),
                start: Some(&st.start),
                token: Some(&st.token),
                session: Some(&st.sid),
                translate: None,
                reason: None,
            },
        );
    }

    let state = HUD_STATE.load(Ordering::Relaxed);
    if state == 2 {
        let next = (HUD_SPIN_STEP.load(Ordering::Relaxed) + 1) % 20;
        HUD_SPIN_STEP.store(next, Ordering::Relaxed);
    }
    unsafe { (api.gtk_widget_queue_draw)(st.mic_area) };
    1
}

fn run_voice_worker(root_str: &str, token: &str) -> DomainResult<String> {
    WORKER_STOP.store(false, Ordering::SeqCst);
    WORKER_FINISH.store(false, Ordering::SeqCst);
    HUD_STATE.store(0, Ordering::Relaxed);
    HUD_LEVEL.store(0, Ordering::Relaxed);
    HUD_SILENCE_PCT.store(100, Ordering::Relaxed);
    HUD_SPIN_STEP.store(0, Ordering::Relaxed);
    unsafe {
        signal(SIGUSR1, on_finish_signal);
        signal(SIGTERM, on_stop_signal);
        signal(SIGINT, on_stop_signal);
        signal(SIGHUP, on_stop_signal);
    }
    let root = PathBuf::from(root_str);
    let request = read_json_obj(&root.join("request.json"));
    let sid = request
        .get("session")
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .to_string();
    if request.get("token").and_then(JsonVal::as_str) != Some(token) || current_session_id()? != sid
    {
        return Err(DomainError::Unsupported("sesi/token dikte berubah.".into()));
    }
    let target_obj = request
        .get("target")
        .and_then(JsonVal::as_obj)
        .ok_or_else(|| DomainError::Unsupported("target dikte hilang.".into()))?;
    let target = VoiceTarget {
        window: target_obj
            .get("window")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
        pid: target_obj
            .get("pid")
            .and_then(JsonVal::as_i64)
            .unwrap_or(0) as i32,
        start: target_obj
            .get("start")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
        kind: target_obj
            .get("kind")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
    };

    let pid = std::process::id();
    let start = read_proc_identity(pid as i32)
        .map(|p| p.start_time)
        .unwrap_or_default();
    let owner_path = root.join("owner.json");
    let _worker_lock = FileLockGuard::try_acquire(&root.join("worker.lock"))
        .ok_or_else(|| DomainError::Unsupported("worker dikte sudah aktif.".into()))?;
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let model = verify_model(&home)?;
    let (selected, expected_id, _) = find_default_audio_source()?;

    let props = format!(
        "{{node.name={VOICE_NODE} node.dont-fallback=true node.dont-move=true media.role=Communication}}"
    );
    let mut capture = spawn_with_pdeathsig(
        "pw-record",
        &[
            "--target".into(),
            selected,
            "--properties".into(),
            props,
            "--rate".into(),
            CAPTIONS_RATE.to_string(),
            "--channels".into(),
            "1".into(),
            "--format".into(),
            "s16".into(),
            "--raw".into(),
            "-".into(),
        ],
    )?;
    let cap_pid = capture.id();
    let cap_stdout = capture
        .stdout
        .take()
        .ok_or_else(|| DomainError::Io("pw-record stdout unavailable".into()))?;
    let capture_slot = Arc::new(Mutex::new(Some(capture)));
    let reader_stop = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let error = Arc::new(Mutex::new(None::<String>));
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(200);

    let r_stop = reader_stop.clone();
    let r_err = error.clone();
    let reader = thread::spawn(move || {
        let fd = cap_stdout.as_raw_fd();
        let mut pending = Vec::new();
        let mut buf = [0u8; 3200];
        while !r_stop.load(Ordering::SeqCst) {
            if !wait_fd_readable(fd, 100) {
                if WORKER_STOP.load(Ordering::SeqCst) || WORKER_FINISH.load(Ordering::SeqCst) {
                    break;
                }
                continue;
            }
            let n = unsafe { read(fd, buf.as_mut_ptr() as *mut c_void, buf.len()) };
            if n <= 0 {
                if !WORKER_STOP.load(Ordering::SeqCst) && !WORKER_FINISH.load(Ordering::SeqCst) {
                    if let Ok(mut e) = r_err.lock() {
                        *e = Some("stream mikrofon berhenti.".into());
                    }
                }
                break;
            }
            if WORKER_STOP.load(Ordering::SeqCst) || WORKER_FINISH.load(Ordering::SeqCst) {
                break;
            }
            pending.extend_from_slice(&buf[..n as usize]);
            while pending.len() >= 1600 {
                let frame: Vec<u8> = pending.drain(..1600).collect();
                if tx.try_send(frame).is_err() {
                    if let Ok(mut e) = r_err.lock() {
                        *e = Some("audio tidak dapat diproses tepat waktu; sesi dihentikan.".into());
                    }
                    return;
                }
            }
        }
    });

    let link_deadline = Instant::now() + Duration::from_secs(4);
    while !verify_voice_source_linked(cap_pid, expected_id).unwrap_or(false) {
        if Instant::now() >= link_deadline {
            WORKER_STOP.store(true, Ordering::SeqCst);
            if let Ok(mut guard) = capture_slot.lock() {
                let _ = terminate_child(&mut guard);
            }
            reader_stop.store(true, Ordering::SeqCst);
            let _ = reader.join();
            return Err(DomainError::Unsupported(
                "dikte belum terhubung ke mikrofon yang dipilih.".into(),
            ));
        }
        thread::sleep(Duration::from_millis(80));
    }

    let x11 = EscapeWatcher::grab()?;
    let pending_text = Arc::new(Mutex::new(None::<String>));
    let d_done = done.clone();
    let d_err = error.clone();
    let d_model = model.clone();
    let d_reader_stop = reader_stop.clone();
    let d_capture = capture_slot.clone();
    let d_pending = pending_text.clone();
    let decoder = thread::spawn(move || {
        // WebRTC VAD mode 2 + hysteresis RMS gate (onset vs continuous speech) and silence-only
        // noise floor adaptation so continuous talking is never cut off while 5s silence finishes cleanly.
        let Ok(vad) = VoiceActivity::new(CAPTIONS_RATE, 2) else {
            if let Ok(mut e) = d_err.lock() {
                *e = Some("deteksi ucapan tidak tersedia.".into());
            }
            return;
        };
        let mut raw = Vec::<u8>::new();
        let mut preroll = VecDeque::<Vec<u8>>::with_capacity(16);
        let mut speech_detected = false;
        let mut last_voice_at = Instant::now();
        let mut noise_floor_rms = 0.006_f64;
        let mut warmup_frames = 0usize;
        let mut consecutive_voiced = 0usize;
        let max_bytes = (CAPTIONS_RATE as usize) * 2 * VOICE_MAX_RECORD_SECS;

        while !WORKER_STOP.load(Ordering::SeqCst) {
            if WORKER_FINISH.load(Ordering::SeqCst) {
                break;
            }
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(frame) => {
                    let rms = pcm16_rms(&frame);
                    let mut voiced_10ms = 0usize;
                    for i in 0..5 {
                        if vad
                            .process_frame_10ms(&frame[i * 320..(i + 1) * 320])
                            .unwrap_or(false)
                        {
                            voiced_10ms += 1;
                        }
                    }

                    // Calibrate ambient floor from the first 4 non-zero frames (skipping PipeWire startup zeros).
                    if rms > 0.0005 && warmup_frames < 4 {
                        warmup_frames += 1;
                        if warmup_frames == 1 {
                            noise_floor_rms = rms.clamp(0.003, 0.055);
                        } else {
                            noise_floor_rms = (noise_floor_rms * 0.55 + rms * 0.45).clamp(0.003, 0.055);
                        }
                    }

                    // Update noise floor ONLY on truly unvoiced ambient frames so soft human speech
                    // never raises the noise floor and cuts off continuous talking.
                    if voiced_10ms == 0 && rms > 0.0005 {
                        noise_floor_rms = (noise_floor_rms * 0.90 + rms * 0.10).clamp(0.003, 0.055);
                    }

                    let recently_speaking =
                        speech_detected && last_voice_at.elapsed() < Duration::from_millis(1500);
                    let onset_gate = (noise_floor_rms * 1.65).max(0.011);
                    let cont_gate = (noise_floor_rms * 1.35).max(0.009);
                    let frame_voiced = warmup_frames >= 3
                        && voiced_10ms >= 2
                        && rms >= if recently_speaking { cont_gate } else { onset_gate };

                    if frame_voiced {
                        consecutive_voiced = consecutive_voiced.saturating_add(1);
                    } else {
                        consecutive_voiced = 0;
                    }

                    let sound = if recently_speaking {
                        frame_voiced
                    } else {
                        consecutive_voiced >= 2
                    };

                    HUD_LEVEL.store(
                        if frame_voiced {
                            pcm16_level_percent(&frame)
                        } else {
                            0
                        },
                        Ordering::Relaxed,
                    );

                    if sound {
                        last_voice_at = Instant::now();
                        HUD_STATE.store(1, Ordering::Relaxed);
                        HUD_SILENCE_PCT.store(100, Ordering::Relaxed);
                        if !speech_detected {
                            speech_detected = true;
                            for prev in preroll.drain(..) {
                                raw.extend_from_slice(&prev);
                            }
                        }
                        raw.extend_from_slice(&frame);
                    } else {
                        if speech_detected {
                            raw.extend_from_slice(&frame);
                        } else {
                            if preroll.len() == 16 {
                                preroll.pop_front();
                            }
                            preroll.push_back(frame);
                        }
                        let silent_ms = last_voice_at.elapsed().as_millis() as u64;
                        if silent_ms >= 650 {
                            HUD_STATE.store(0, Ordering::Relaxed);
                        }
                        let rem_ms = VOICE_SILENCE_TIMEOUT_MS.saturating_sub(silent_ms);
                        let pct = ((rem_ms.saturating_mul(100)) / VOICE_SILENCE_TIMEOUT_MS).min(100) as u8;
                        HUD_SILENCE_PCT.store(pct, Ordering::Relaxed);
                        if silent_ms >= VOICE_SILENCE_TIMEOUT_MS {
                            WORKER_FINISH.store(true, Ordering::SeqCst);
                            break;
                        }
                    }
                    if raw.len() >= max_bytes {
                        WORKER_FINISH.store(true, Ordering::SeqCst);
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let silent_ms = last_voice_at.elapsed().as_millis() as u64;
                    let rem_ms = VOICE_SILENCE_TIMEOUT_MS.saturating_sub(silent_ms);
                    let pct = ((rem_ms.saturating_mul(100)) / VOICE_SILENCE_TIMEOUT_MS).min(100) as u8;
                    HUD_SILENCE_PCT.store(pct, Ordering::Relaxed);
                    if silent_ms >= VOICE_SILENCE_TIMEOUT_MS {
                        WORKER_FINISH.store(true, Ordering::SeqCst);
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }

        // Stop mic capture immediately before Whisper transcription runs.
        d_reader_stop.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = d_capture.lock() {
            let _ = terminate_child(&mut guard);
        }

        if WORKER_STOP.load(Ordering::SeqCst) {
            d_done.store(true, Ordering::SeqCst);
            return;
        }

        // If user hit Enter / Copilot+D right after a very short word before onset finished,
        // recover the preroll buffer so quick utterances are never lost.
        if raw.is_empty() && !preroll.is_empty() && WORKER_FINISH.load(Ordering::SeqCst) {
            for prev in preroll.drain(..) {
                raw.extend_from_slice(&prev);
            }
        }

        if !raw.is_empty() {
            let trimmed = trim_trailing_silence_pcm16(&raw, 8000);
            let has_voiced =
                speech_detected || (pcm16_is_audible(trimmed) && has_speech(trimmed).unwrap_or(false));
            if has_voiced && pcm16_is_audible(trimmed) {
                HUD_STATE.store(2, Ordering::Relaxed);
                HUD_LEVEL.store(0, Ordering::Relaxed);
                match run_whisper(&d_model, false, trimmed, Duration::from_secs(30)) {
                    Ok(text) => {
                        if !text.is_empty() && !WORKER_STOP.load(Ordering::SeqCst) {
                            if let Ok(mut slot) = d_pending.lock() {
                                *slot = Some(text);
                            }
                        }
                    }
                    Err(err) => {
                        if let Ok(mut e) = d_err.lock() {
                            *e = Some(err.to_string());
                        }
                    }
                }
            }
        }
        d_done.store(true, Ordering::SeqCst);
    });

    let api = GtkOverlayApi::load()?;
    let cairo = CairoApi::load()?;
    unsafe {
        (api.gtk_init)(ptr::null_mut(), ptr::null_mut());
        let window = (api.gtk_window_new)(0);
        let title = CString::new("Dikte").unwrap();
        (api.gtk_window_set_title)(window, title.as_ptr());
        (api.gtk_window_set_decorated)(window, 0);
        // Apply pure-OLED transparent circular styling strictly to this Dikte process.
        let screen = (api.gtk_widget_get_screen)(window);
        if !screen.is_null() {
            let rgba_visual = (api.gdk_screen_get_rgba_visual)(screen);
            if !rgba_visual.is_null() {
                (api.gtk_widget_set_visual)(window, rgba_visual);
            }
            let provider = (api.gtk_css_provider_new)();
            if !provider.is_null() {
                if let Ok(css_c) = CString::new(DIKTE_OLED_CSS) {
                    let _ = (api.gtk_css_provider_load_from_data)(
                        provider,
                        css_c.as_ptr(),
                        -1,
                        ptr::null_mut(),
                    );
                    (api.gtk_style_context_add_provider_for_screen)(screen, provider, 800);
                }
                (api.g_object_unref)(provider);
            }
        }
        let layer_shell_guard = try_attach_wayland_layer_shell(window);
        let wayland_exclusive = layer_shell_guard.is_some();

        (api.gtk_window_set_keep_above)(window, 1);
        // Accept keyboard events on Wayland exclusive layer-shell so Enter/Esc never leak into the form.
        (api.gtk_window_set_accept_focus)(window, if wayland_exclusive { 1 } else { 0 });
        (api.gtk_window_set_focus_on_map)(window, if wayland_exclusive { 1 } else { 0 });
        (api.gtk_window_set_skip_taskbar_hint)(window, 1);
        (api.gtk_window_set_skip_pager_hint)(window, 1);
        (api.gtk_window_set_type_hint)(window, 5);

        // Standalone 56x56 circular vector mic icon (click or press Enter to finish immediately).
        let mic_btn = (api.gtk_button_new)();
        let mic_btn_name = CString::new("dikte-mic-btn").unwrap();
        (api.gtk_widget_set_name)(mic_btn, mic_btn_name.as_ptr());
        (api.gtk_widget_set_focus_on_click)(mic_btn, 0);
        let mic_area = (api.gtk_drawing_area_new)();
        (api.gtk_widget_set_size_request)(mic_area, 56, 56);
        let sig_draw = CString::new("draw").unwrap();
        (api.g_signal_connect_data)(
            mic_area,
            sig_draw.as_ptr(),
            on_mic_draw as *const c_void,
            (&cairo as *const CairoApi) as *mut c_void,
            ptr::null(),
            0,
        );
        (api.gtk_container_add)(mic_btn, mic_area);
        let sig_clicked = CString::new("clicked").unwrap();
        (api.g_signal_connect_data)(
            mic_btn,
            sig_clicked.as_ptr(),
            on_finish_clicked as *const c_void,
            ptr::null_mut(),
            ptr::null(),
            0,
        );
        (api.gtk_container_add)(window, mic_btn);

        let sig_key = CString::new("key-press-event").unwrap();
        (api.g_signal_connect_data)(
            window,
            sig_key.as_ptr(),
            on_key_press as *const c_void,
            ptr::null_mut(),
            ptr::null(),
            0,
        );
        let sig_del = CString::new("delete-event").unwrap();
        (api.g_signal_connect_data)(
            window,
            sig_del.as_ptr(),
            on_delete_event as *const c_void,
            ptr::null_mut(),
            ptr::null(),
            0,
        );
        (api.gtk_widget_show_all)(window);
        if !super::wayland::is_wayland_active() {
            let screen = (api.gtk_widget_get_screen)(window);
            let sw = (api.gdk_screen_get_width)(screen).max(600);
            let sh = (api.gdk_screen_get_height)(screen).max(400);
            (api.gtk_window_move)(window, ((sw - 56) / 2).max(0), ((sh - 56) / 2).max(0));
        }

        let _ = save_owner_json(
            &owner_path,
            &OwnerRecord {
                phase: "READY",
                pid: Some(pid),
                start: Some(&start),
                token: Some(token),
                session: Some(&sid),
                translate: None,
                reason: None,
            },
        );

        let tick_box = Box::new(VoiceTickState {
            api: &api as *const GtkOverlayApi,
            mic_area,
            x11,
            wayland_exclusive,
            done: done.clone(),
            error: error.clone(),
            target: target.clone(),
            sid: sid.clone(),
            home: home.clone(),
            owner_path: owner_path.clone(),
            pid,
            start: start.clone(),
            token: token.to_string(),
            capture_pid: cap_pid,
            expected_source_id: expected_id,
            checked: Instant::now(),
        });
        let tick_ptr = Box::into_raw(tick_box);
        (api.g_timeout_add)(50, voice_gtk_tick, tick_ptr as *mut c_void);
        (api.gtk_main)();
        let _ = Box::from_raw(tick_ptr);
        // Release Wayland exclusive keyboard & flush/sync surface destroy to Labwc BEFORE
        // pasting, otherwise wl_surface.destroy stays buffered until process exit and wtype
        // sends Ctrl+V into the still-mapped dead overlay instead of the target form!
        if let Some(ref ls) = layer_shell_guard {
            (ls.set_kb)(window, 0); // GTK_LAYER_SHELL_KEYBOARD_MODE_NONE
        }
        (api.gtk_widget_hide)(window);
        (api.gtk_widget_destroy)(window);
        for _ in 0..32 {
            if (api.gtk_events_pending)() == 0 {
                break;
            }
            (api.gtk_main_iteration_do)(0);
        }
        let dpy = (api.gdk_display_get_default)();
        if !dpy.is_null() {
            (api.gdk_display_flush)(dpy);
            (api.gdk_display_sync)(dpy);
        }
        drop(layer_shell_guard);
    }

    if let Ok(mut guard) = capture_slot.lock() {
        let _ = terminate_child(&mut guard);
    }
    reader_stop.store(true, Ordering::SeqCst);
    let _ = reader.join();
    let _ = decoder.join();

    // Insert transcribed text AFTER flushing/unmapping the exclusive layer-shell overlay so Labwc
    // has cleanly restored keyboard focus straight back to the target form underneath.
    if !WORKER_STOP.load(Ordering::SeqCst) {
        if let Some(text) = pending_text.lock().ok().and_then(|mut s| s.take()) {
            if super::wayland::is_wayland_active() {
                if let Ok(view_id) = target.window.parse::<u64>() {
                    let _ = super::wayland::labwc_focus_view(view_id);
                }
            }
            thread::sleep(Duration::from_millis(120));
            if let Err(err) = voice_insert_via_copyq(&text, &target) {
                if let Ok(mut e) = error.lock() {
                    *e = Some(err.to_string());
                }
            }
        }
    }

    WORKER_STOP.store(true, Ordering::SeqCst);

    if let Some(err) = error.lock().ok().and_then(|e| e.clone()) {
        notify_dictation_error(&err);
        let _ = save_owner_json(
            &owner_path,
            &OwnerRecord {
                phase: "UNAVAILABLE",
                pid: Some(pid),
                start: Some(&start),
                token: Some(token),
                session: Some(&sid),
                translate: None,
                reason: Some(&err),
            },
        );
        return Err(DomainError::Unsupported(err));
    }
    let _ = save_owner_json(
        &owner_path,
        &OwnerRecord {
            phase: "STOPPED",
            pid: Some(pid),
            start: Some(&start),
            token: Some(token),
            session: Some(&sid),
            translate: None,
            reason: None,
        },
    );
    Ok(String::new())
}

fn spawn_detached_worker(kind: &str, root: &Path, token: &str) -> DomainResult<Child> {
    let exe = env::current_exe()
        .map_err(|e| DomainError::Io(format!("current_exe: {e}")))?;
    let mut cmd = Command::new(exe);
    cmd.args([
        "zenbook-captions",
        kind,
        &root.to_string_lossy(),
        token,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            let _ = setsid();
            Ok(())
        });
    }
    cmd.spawn()
        .map_err(|e| DomainError::Io(format!("spawn worker {kind}: {e}")))
}

fn run_voice_toggle_or_off(home: &Path, off: bool) -> DomainResult<String> {
    let Some(root) = validate_runtime_dir("ai-voice", !off)? else {
        return Ok("AI_VOICE=OFF\n".into());
    };
    let _api_lock = FileLockGuard::acquire_blocking(&root.join("api.lock"))?;
    let owner_path = root.join("owner.json");
    let record = read_json_obj(&owner_path);
    if worker_alive(&record, "_voice") {
        let sid = current_session_id()?;
        if record.get("session").and_then(JsonVal::as_str) != Some(sid.as_str()) {
            return Err(DomainError::Unsupported("dikte milik sesi X11 lain.".into()));
        }
        let pid = record.get("pid").and_then(JsonVal::as_i64).unwrap_or(0) as i32;
        if off {
            send_sigterm(pid)?;
            return Ok("AI_VOICE=CANCELLING\n".into());
        } else {
            send_sigusr1(pid)?;
            return Ok("AI_VOICE=FINISHING\n".into());
        }
    }
    if off {
        if pw_node_exists(&pw_graph()?, VOICE_NODE) {
            return Err(DomainError::Unsupported(
                "capture dikte lain masih ada; tidak menganggap OFF berhasil.".into(),
            ));
        }
        save_owner_json(
            &owner_path,
            &OwnerRecord {
                phase: "STOPPED",
                pid: None,
                start: None,
                token: None,
                session: None,
                translate: None,
                reason: None,
            },
        )?;
        return Ok("AI_VOICE=OFF\n".into());
    }
    check_pc_mode_ready(home)?;
    let _ = verify_model(home)?;
    let _ = find_default_audio_source()?;
    if pw_node_exists(&pw_graph()?, VOICE_NODE) {
        return Err(DomainError::Unsupported(
            "capture dikte lain masih ada; tidak mengadopsinya.".into(),
        ));
    }
    if !super::wayland::is_wayland_active() {
        let _ = run_cmd_capture("copyq", &["eval", "print(version())"])?;
    } else if Command::new("wtype")
        .arg("--help")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_err()
    {
        return Err(DomainError::Unsupported("provider dikte Wayland (wtype) tidak tersedia.".into()));
    }
    let sid = current_session_id()?;
    let target = current_voice_target()?;
    let token = random_hex_16()?;
    let req_json = format!(
        "{{\"token\":{},\"session\":{},\"target\":{{\"window\":{},\"pid\":{},\"start\":{},\"kind\":{}}}}}\n",
        escape_json_string(&token),
        escape_json_string(&sid),
        escape_json_string(&target.window),
        target.pid,
        escape_json_string(&target.start),
        escape_json_string(&target.kind),
    );
    write_json_atomic(&root.join("request.json"), &req_json)?;
    let mut child = spawn_detached_worker("_voice", &root, &token)?;
    for _ in 0..70 {
        let cur = read_json_obj(&owner_path);
        if cur.get("token").and_then(JsonVal::as_str) == Some(token.as_str())
            && worker_alive(&cur, "_voice")
            && cur.get("phase").and_then(JsonVal::as_str) == Some("READY")
        {
            return Ok("AI_VOICE=ON\n".into());
        }
        if child.try_wait().ok().flatten().is_some() {
            let reason = cur
                .get("reason")
                .and_then(JsonVal::as_str)
                .unwrap_or("dikte gagal dimulai.");
            return Err(DomainError::Unsupported(reason.to_string()));
        }
        thread::sleep(Duration::from_millis(100));
    }
    let mut opt = Some(child);
    let _ = terminate_child(&mut opt);
    Err(DomainError::Unsupported(
        "dikte melewati batas startup.".into(),
    ))
}

pub fn run_captions(args: &[String]) -> DomainResult<String> {
    let action = parse_captions_args(args)?;
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;

    match action {
        CaptionsAction::Help | CaptionsAction::DictateStatus => {
            Ok(DICTATION_MANUAL_MSG.to_string())
        }
        CaptionsAction::DictateClipboard => run_dictate_clipboard(&home),
        CaptionsAction::DictateToggle => run_voice_toggle_or_off(&home, false),
        CaptionsAction::DictateOff => run_voice_toggle_or_off(&home, true),
        CaptionsAction::DictateVerify => verify_model_strict(&home),
        CaptionsAction::InternalVoice { root, token } => run_voice_worker(&root, &token),
    }
}
