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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use blueprint_domain::ai::{
    base64_encode, build_wav_pcm16_mono, is_blocked_dictation_wm_class, is_terminal_wm_class,
    normalize_whisper_text, parse_captions_args, pcm16_is_audible, whisper_cli_args,
    CaptionsAction, CAPTIONS_FIRST_SECS, CAPTIONS_HELP, CAPTIONS_MAX_BYTES, CAPTIONS_MODEL_SHA,
    CAPTIONS_NODE, CAPTIONS_RATE, CAPTIONS_STEP_SECS, DICTATION_MANUAL_MSG, VOICE_NODE,
};
use blueprint_domain::sync::escape_json_string;
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::{
    current_uid, random_hex_16, read_proc_identity, send_sigterm, send_sigusr1, sha256_hex,
    wait_fd_readable, x11_server_identity, DlLib, FileLockGuard,
};

const PR_SET_PDEATHSIG: c_int = 1;
const SIGINT: c_int = 2;
const SIGHUP: c_int = 1;
const SIGTERM: c_int = 15;
const SIGUSR1: c_int = 10;

static WORKER_STOP: AtomicBool = AtomicBool::new(false);
static WORKER_FINISH: AtomicBool = AtomicBool::new(false);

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
    home.join("bin/.teks/ggml-base-q5_1.bin")
}

fn verify_model(home: &Path) -> DomainResult<PathBuf> {
    let path = model_path(home);
    let meta = fs::symlink_metadata(&path).map_err(|_| {
        DomainError::NotFound("model caption belum cocok; apply/verify blueprint dahulu.".into())
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(DomainError::Unsupported(
            "model caption belum cocok; apply/verify blueprint dahulu.".into(),
        ));
    }
    let bytes = fs::read(&path)
        .map_err(|e| DomainError::Io(format!("read model {}: {e}", path.display())))?;
    if sha256_hex(&bytes) != CAPTIONS_MODEL_SHA {
        return Err(DomainError::Unsupported(
            "model caption belum cocok; apply/verify blueprint dahulu.".into(),
        ));
    }
    Ok(path)
}

fn current_session_id() -> DomainResult<String> {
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

fn verify_caption_monitor(items: &[JsonVal], capture_pid: u32) -> DomainResult<Vec<(String, String)>> {
    let mut nodes: BTreeMap<i64, &BTreeMap<String, JsonVal>> = BTreeMap::new();
    let mut clients: BTreeMap<i64, &BTreeMap<String, JsonVal>> = BTreeMap::new();
    for item in items {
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
        if ty.ends_with(":Node") {
            nodes.insert(id, props);
        } else if ty.ends_with(":Client") {
            clients.insert(id, props);
        }
    }
    let pid_str = capture_pid.to_string();
    let mut own = Vec::new();
    for (&id, props) in &nodes {
        if props.get("node.name").and_then(JsonVal::as_str) == Some(CAPTIONS_NODE)
            && node_pid_string(props, &clients).as_deref() == Some(pid_str.as_str())
        {
            own.push(id);
        }
    }
    if own.len() != 1 {
        return Err(DomainError::Unsupported(
            "stream caption belum tersedia unik.".into(),
        ));
    }
    let own_id = own[0];
    let mut sources = BTreeSet::new();
    for item in items {
        let Some(obj) = item.as_obj() else { continue };
        let Some(ty) = obj.get("type").and_then(JsonVal::as_str) else { continue };
        if !ty.ends_with(":Link") {
            continue;
        }
        let Some(info) = obj.get("info").and_then(JsonVal::as_obj) else { continue };
        if info.get("input-node-id").and_then(JsonVal::as_i64) == Some(own_id) {
            if let Some(out_id) = info.get("output-node-id").and_then(JsonVal::as_i64) {
                sources.insert(out_id);
            }
        }
    }
    if sources.is_empty()
        || sources.iter().any(|id| {
            nodes
                .get(id)
                .and_then(|p| p.get("media.class"))
                .and_then(JsonVal::as_str)
                != Some("Audio/Sink")
        })
    {
        return Err(DomainError::Unsupported(
            "caption tidak terhubung ke monitor output; tidak memakai mic.".into(),
        ));
    }
    let mut result = Vec::new();
    for id in sources {
        let props = nodes[&id];
        let name = props
            .get("node.name")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string();
        let serial = props
            .get("object.serial")
            .and_then(|v| {
                v.as_i64()
                    .map(|n| n.to_string())
                    .or_else(|| v.as_str().map(String::from))
            })
            .unwrap_or_default();
        result.push((name, serial));
    }
    result.sort();
    Ok(result)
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

fn run_whisper(model: &Path, translate: bool, pcm: &[u8], timeout: Duration) -> DomainResult<String> {
    let args = whisper_cli_args(&model.to_string_lossy(), translate);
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
        if !status.success() || output.len() > 16_384 {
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

// --- Native GTK3 overlay via DlLib (zero external Cargo crates) ---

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
    gtk_window_set_default_size: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    gtk_window_move: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    gtk_widget_get_screen: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    gdk_screen_get_width: unsafe extern "C" fn(*mut c_void) -> c_int,
    gdk_screen_get_height: unsafe extern "C" fn(*mut c_void) -> c_int,
    gtk_box_new: unsafe extern "C" fn(c_int, c_int) -> *mut c_void,
    gtk_container_set_border_width: unsafe extern "C" fn(*mut c_void, c_uint),
    gtk_container_add: unsafe extern "C" fn(*mut c_void, *mut c_void),
    gtk_box_pack_start: unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, c_int, c_uint),
    gtk_box_pack_end: unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, c_int, c_uint),
    gtk_label_new: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    gtk_label_set_text: unsafe extern "C" fn(*mut c_void, *const c_char),
    gtk_label_set_xalign: unsafe extern "C" fn(*mut c_void, f32),
    gtk_label_set_line_wrap: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_label_set_line_wrap_mode: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_label_set_max_width_chars: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_label_set_lines: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_label_set_ellipsize: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_widget_set_name: unsafe extern "C" fn(*mut c_void, *const c_char),
    gtk_button_new_with_label: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    gtk_button_set_relief: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_widget_set_focus_on_click: unsafe extern "C" fn(*mut c_void, c_int),
    gtk_css_provider_new: unsafe extern "C" fn() -> *mut c_void,
    gtk_css_provider_load_from_data:
        unsafe extern "C" fn(*mut c_void, *const c_char, isize, *mut *mut c_void) -> c_int,
    gtk_style_context_add_provider_for_screen: unsafe extern "C" fn(*mut c_void, *mut c_void, c_uint),
    gtk_widget_show_all: unsafe extern "C" fn(*mut c_void),
    gtk_widget_destroy: unsafe extern "C" fn(*mut c_void),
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
                gtk_window_set_default_size: gtk.symbol("gtk_window_set_default_size")?,
                gtk_window_move: gtk.symbol("gtk_window_move")?,
                gtk_widget_get_screen: gtk.symbol("gtk_widget_get_screen")?,
                gdk_screen_get_width: gdk.symbol("gdk_screen_get_width")?,
                gdk_screen_get_height: gdk.symbol("gdk_screen_get_height")?,
                gtk_box_new: gtk.symbol("gtk_box_new")?,
                gtk_container_set_border_width: gtk.symbol("gtk_container_set_border_width")?,
                gtk_container_add: gtk.symbol("gtk_container_add")?,
                gtk_box_pack_start: gtk.symbol("gtk_box_pack_start")?,
                gtk_box_pack_end: gtk.symbol("gtk_box_pack_end")?,
                gtk_label_new: gtk.symbol("gtk_label_new")?,
                gtk_label_set_text: gtk.symbol("gtk_label_set_text")?,
                gtk_label_set_xalign: gtk.symbol("gtk_label_set_xalign")?,
                gtk_label_set_line_wrap: gtk.symbol("gtk_label_set_line_wrap")?,
                gtk_label_set_line_wrap_mode: gtk.symbol("gtk_label_set_line_wrap_mode")?,
                gtk_label_set_max_width_chars: gtk.symbol("gtk_label_set_max_width_chars")?,
                gtk_label_set_lines: gtk.symbol("gtk_label_set_lines")?,
                gtk_label_set_ellipsize: gtk.symbol("gtk_label_set_ellipsize")?,
                gtk_widget_set_name: gtk.symbol("gtk_widget_set_name")?,
                gtk_button_new_with_label: gtk.symbol("gtk_button_new_with_label")?,
                gtk_button_set_relief: gtk.symbol("gtk_button_set_relief")?,
                gtk_widget_set_focus_on_click: gtk.symbol("gtk_widget_set_focus_on_click")?,
                gtk_css_provider_new: gtk.symbol("gtk_css_provider_new")?,
                gtk_css_provider_load_from_data: gtk.symbol("gtk_css_provider_load_from_data")?,
                gtk_style_context_add_provider_for_screen: gtk
                    .symbol("gtk_style_context_add_provider_for_screen")?,
                gtk_widget_show_all: gtk.symbol("gtk_widget_show_all")?,
                gtk_widget_destroy: gtk.symbol("gtk_widget_destroy")?,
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

extern "C" fn on_close_clicked(_widget: *mut c_void, _data: *mut c_void) {
    WORKER_STOP.store(true, Ordering::SeqCst);
}

extern "C" fn on_delete_event(_widget: *mut c_void, _event: *mut c_void, _data: *mut c_void) -> c_int {
    WORKER_STOP.store(true, Ordering::SeqCst);
    1 // GDK_EVENT_STOP
}

struct RingState {
    data: Vec<u8>,
    total: usize,
    updated: Instant,
    generation: u64,
}

struct CaptionShared {
    ring: Mutex<RingState>,
    pending: Mutex<Option<(String, String)>>,
    error: Mutex<Option<String>>,
    halt: AtomicBool,
}

impl CaptionShared {
    fn new() -> Self {
        Self {
            ring: Mutex::new(RingState {
                data: Vec::new(),
                total: 0,
                updated: Instant::now(),
                generation: 0,
            }),
            pending: Mutex::new(Some((
                "Menunggu suara aplikasi…".into(),
                "Siap · lokal · bahasa otomatis".into(),
            ))),
            error: Mutex::new(None),
            halt: AtomicBool::new(false),
        }
    }

    fn publish(&self, text: impl Into<String>, status: impl Into<String>) {
        if let Ok(mut p) = self.pending.lock() {
            *p = Some((text.into(), status.into()));
        }
    }

    fn reset_ring(&self) {
        if let Ok(mut r) = self.ring.lock() {
            r.data.clear();
            r.total = 0;
            r.generation += 1;
            r.updated = Instant::now();
        }
    }

    fn set_error(&self, msg: String) {
        if let Ok(mut e) = self.error.lock() {
            if e.is_none() {
                *e = Some(msg);
            }
        }
    }

    fn get_error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|e| e.clone())
    }
}

struct CaptionTickState {
    api: *const GtkOverlayApi,
    label: *mut c_void,
    status: *mut c_void,
    shared: Arc<CaptionShared>,
    capture_pid: u32,
    sid: String,
    owner_path: PathBuf,
    pid: u32,
    start: String,
    token: String,
    translate: bool,
    last_source: Vec<(String, String)>,
    heartbeat: Instant,
    checked: Instant,
    route_missing: Option<Instant>,
}

extern "C" fn caption_gtk_tick(data: *mut c_void) -> c_int {
    let st = unsafe { &mut *(data as *mut CaptionTickState) };
    let api = unsafe { &*st.api };

    if WORKER_STOP.load(Ordering::SeqCst)
        || st.shared.halt.load(Ordering::SeqCst)
        || st.shared.get_error().is_some()
    {
        unsafe { (api.gtk_main_quit)() };
        return 0;
    }

    if st.heartbeat.elapsed() >= Duration::from_secs(1) {
        match current_session_id() {
            Ok(cur) if cur == st.sid => {
                let _ = save_owner_json(
                    &st.owner_path,
                    &OwnerRecord {
                        phase: "READY",
                        pid: Some(st.pid),
                        start: Some(&st.start),
                        token: Some(&st.token),
                        session: Some(&st.sid),
                        translate: Some(st.translate),
                        reason: None,
                    },
                );
                st.heartbeat = Instant::now();
            }
            _ => {
                st.shared.set_error("sesi X11 berubah.".into());
                unsafe { (api.gtk_main_quit)() };
                return 0;
            }
        }
    }

    if st.checked.elapsed() >= Duration::from_secs(2) {
        st.checked = Instant::now();
        match pw_graph().and_then(|g| verify_caption_monitor(&g, st.capture_pid)) {
            Ok(sources) => {
                if st.last_source != sources {
                    st.shared.reset_ring();
                    st.last_source = sources;
                    st.shared.publish(
                        "Menunggu suara aplikasi…",
                        "Output terhubung · lokal · bahasa otomatis",
                    );
                }
                st.route_missing = None;
            }
            Err(_) => {
                st.shared.reset_ring();
                st.shared
                    .publish("Menunggu output audio…", "Tidak mengambil mikrofon");
                match st.route_missing {
                    None => st.route_missing = Some(Instant::now()),
                    Some(since) if since.elapsed() > Duration::from_secs(6) => {
                        st.shared
                            .set_error("monitor output terputus melebihi batas waktu.".into());
                        unsafe { (api.gtk_main_quit)() };
                        return 0;
                    }
                    _ => {}
                }
            }
        }
    }

    let pending = st.shared.pending.lock().ok().and_then(|mut p| p.take());
    if let Some((text, status)) = pending {
        if let Ok(c_text) = CString::new(text) {
            unsafe { (api.gtk_label_set_text)(st.label, c_text.as_ptr()) };
        }
        if let Ok(c_status) = CString::new(status) {
            unsafe { (api.gtk_label_set_text)(st.status, c_status.as_ptr()) };
        }
    }
    1
}

fn run_captions_worker(root_str: &str, token: &str) -> DomainResult<String> {
    WORKER_STOP.store(false, Ordering::SeqCst);
    unsafe {
        signal(SIGTERM, on_stop_signal);
        signal(SIGINT, on_stop_signal);
        signal(SIGHUP, on_stop_signal);
    }
    let root = PathBuf::from(root_str);
    let request = read_json_obj(&root.join("request.json"));
    if request.get("token").and_then(JsonVal::as_str) != Some(token) {
        return Err(DomainError::Unsupported("token worker tidak cocok.".into()));
    }
    let sid = request
        .get("session")
        .and_then(JsonVal::as_str)
        .unwrap_or("")
        .to_string();
    let translate = request
        .get("translate")
        .and_then(JsonVal::as_bool)
        .unwrap_or(false);
    let pid = std::process::id();
    let start = read_proc_identity(pid as i32)
        .map(|p| p.start_time)
        .unwrap_or_default();
    let owner_path = root.join("owner.json");
    let _worker_lock = FileLockGuard::try_acquire(&root.join("worker.lock"))
        .ok_or_else(|| DomainError::Unsupported("worker caption sudah aktif.".into()))?;

    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    let model = verify_model(&home)?;

    if current_session_id()? != sid {
        let _ = save_owner_json(
            &owner_path,
            &OwnerRecord {
                phase: "UNAVAILABLE",
                pid: Some(pid),
                start: Some(&start),
                token: Some(token),
                session: Some(&sid),
                translate: Some(translate),
                reason: Some("sesi X11 berubah."),
            },
        );
        return Err(DomainError::Unsupported("sesi X11 berubah.".into()));
    }

    let props = format!(
        "{{stream.capture.sink=true node.name={CAPTIONS_NODE} node.dont-fallback=true media.role=Accessibility}}"
    );
    let mut capture = spawn_with_pdeathsig(
        "pw-record",
        &[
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
    let capture_pid = capture.id();
    let shared = Arc::new(CaptionShared::new());
    let cap_stdout = capture
        .stdout
        .take()
        .ok_or_else(|| DomainError::Io("pw-record stdout unavailable".into()))?;

    let reader_shared = shared.clone();
    let reader = thread::spawn(move || {
        let fd = cap_stdout.as_raw_fd();
        let mut buf = vec![0u8; (CAPTIONS_RATE as usize / 5) * 2];
        while !reader_shared.halt.load(Ordering::SeqCst) && !WORKER_STOP.load(Ordering::SeqCst) {
            if !wait_fd_readable(fd, 200) {
                continue;
            }
            let n = unsafe { read(fd, buf.as_mut_ptr() as *mut c_void, buf.len()) };
            if n <= 0 {
                if !reader_shared.halt.load(Ordering::SeqCst) {
                    reader_shared.set_error("stream monitor output berhenti.".into());
                }
                break;
            }
            if let Ok(mut ring) = reader_shared.ring.lock() {
                ring.data.extend_from_slice(&buf[..n as usize]);
                ring.total += n as usize;
                ring.updated = Instant::now();
                if ring.data.len() > CAPTIONS_MAX_BYTES {
                    let drop_n = ring.data.len() - CAPTIONS_MAX_BYTES;
                    ring.data.drain(..drop_n);
                }
            }
        }
    });

    // Wait up to 5s for PipeWire monitor sink link verification
    let deadline = Instant::now() + Duration::from_secs(5);
    let initial_sources = loop {
        if let Some(err) = shared.get_error() {
            shared.halt.store(true, Ordering::SeqCst);
            let mut opt = Some(capture);
            let _ = terminate_child(&mut opt);
            let _ = reader.join();
            let _ = save_owner_json(
                &owner_path,
                &OwnerRecord {
                    phase: "UNAVAILABLE",
                    pid: Some(pid),
                    start: Some(&start),
                    token: Some(token),
                    session: Some(&sid),
                    translate: Some(translate),
                    reason: Some(&err),
                },
            );
            return Err(DomainError::Unsupported(err));
        }
        match pw_graph().and_then(|g| verify_caption_monitor(&g, capture_pid)) {
            Ok(src) => break src,
            Err(err) if Instant::now() >= deadline => {
                shared.halt.store(true, Ordering::SeqCst);
                let mut opt = Some(capture);
                let _ = terminate_child(&mut opt);
                let _ = reader.join();
                let _ = save_owner_json(
                    &owner_path,
                    &OwnerRecord {
                        phase: "UNAVAILABLE",
                        pid: Some(pid),
                        start: Some(&start),
                        token: Some(token),
                        session: Some(&sid),
                        translate: Some(translate),
                        reason: Some(&err.to_string()),
                    },
                );
                return Err(err);
            }
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    };

    let dec_shared = shared.clone();
    let dec_model = model.clone();
    let decoder = thread::spawn(move || {
        let mut last_total = 0usize;
        let mut last_gen = 0u64;
        let mut next_run = Instant::now();
        while !dec_shared.halt.load(Ordering::SeqCst) && !WORKER_STOP.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(100));
            let (audio, total, updated, generation) = {
                let Ok(ring) = dec_shared.ring.lock() else {
                    break;
                };
                (ring.data.clone(), ring.total, ring.updated, ring.generation)
            };
            if generation != last_gen {
                last_total = 0;
                last_gen = generation;
            }
            if updated.elapsed() > Duration::from_secs(4) {
                dec_shared.set_error("monitor output tidak mengirim audio.".into());
                break;
            }
            let min_bytes = (CAPTIONS_RATE as usize) * 2 * CAPTIONS_FIRST_SECS;
            let step_bytes = (CAPTIONS_RATE as usize) * 2 * CAPTIONS_STEP_SECS;
            if audio.len() < min_bytes
                || total.saturating_sub(last_total) < step_bytes
                || Instant::now() < next_run
            {
                continue;
            }
            last_total = total;
            next_run = Instant::now() + Duration::from_secs(CAPTIONS_STEP_SECS as u64);
            let voiced = pcm16_is_audible(&audio) && has_speech(&audio).unwrap_or(false);
            if !voiced {
                dec_shared.publish("Menunggu suara aplikasi…", "Senyap · tidak menjalankan ASR");
                continue;
            }
            let started = Instant::now();
            match run_whisper(&dec_model, translate, &audio, Duration::from_secs(8)) {
                Ok(text) => {
                    if dec_shared.halt.load(Ordering::SeqCst) || WORKER_STOP.load(Ordering::SeqCst) {
                        break;
                    }
                    let cur_gen = dec_shared.ring.lock().map(|r| r.generation).unwrap_or(0);
                    if cur_gen != generation {
                        continue;
                    }
                    let shown = if text.is_empty() {
                        "Belum ada ucapan yang dikenali…".to_string()
                    } else {
                        let chars: Vec<char> = text.chars().collect();
                        if chars.len() > 360 {
                            chars[chars.len() - 360..].iter().collect()
                        } else {
                            text
                        }
                    };
                    let mode_lbl = if translate {
                        "terjemahan Inggris"
                    } else {
                        "bahasa otomatis"
                    };
                    dec_shared.publish(
                        shown,
                        format!(
                            "Lokal · {mode_lbl} · proses {:.1} dtk",
                            started.elapsed().as_secs_f64()
                        ),
                    );
                }
                Err(err) => {
                    if !dec_shared.halt.load(Ordering::SeqCst) {
                        dec_shared.set_error(err.to_string());
                    }
                    break;
                }
            }
        }
    });

    let api = GtkOverlayApi::load()?;
    unsafe {
        (api.gtk_init)(ptr::null_mut(), ptr::null_mut());
        let window = (api.gtk_window_new)(0);
        let title = CString::new(if translate {
            "Live Captions · English"
        } else {
            "Live Captions"
        })
        .unwrap();
        (api.gtk_window_set_title)(window, title.as_ptr());
        (api.gtk_window_set_decorated)(window, 0);
        (api.gtk_window_set_keep_above)(window, 1);
        (api.gtk_window_set_accept_focus)(window, 0);
        (api.gtk_window_set_skip_taskbar_hint)(window, 1);
        (api.gtk_window_set_skip_pager_hint)(window, 1);
        (api.gtk_window_set_type_hint)(window, 5); // GDK_WINDOW_TYPE_HINT_NOTIFICATION

        let screen = (api.gtk_widget_get_screen)(window);
        let sw = (api.gdk_screen_get_width)(screen).max(800);
        let sh = (api.gdk_screen_get_height)(screen).max(600);
        let width = ((sw as f64 * 0.7).round() as c_int).clamp(500, 1100);
        (api.gtk_window_set_default_size)(window, width, 126);

        let vbox = (api.gtk_box_new)(1, 8);
        (api.gtk_container_set_border_width)(vbox, 14);
        (api.gtk_container_add)(window, vbox);

        let header = (api.gtk_box_new)(0, 10);
        (api.gtk_box_pack_start)(vbox, header, 0, 0, 0);

        let init_status = CString::new("Siap · lokal · bahasa otomatis").unwrap();
        let status_lbl = (api.gtk_label_new)(init_status.as_ptr());
        (api.gtk_label_set_xalign)(status_lbl, 0.0);
        (api.gtk_box_pack_start)(header, status_lbl, 1, 1, 0);

        let close_txt = CString::new("×").unwrap();
        let close_btn = (api.gtk_button_new_with_label)(close_txt.as_ptr());
        (api.gtk_button_set_relief)(close_btn, 2);
        let sig_clicked = CString::new("clicked").unwrap();
        (api.g_signal_connect_data)(
            close_btn,
            sig_clicked.as_ptr(),
            on_close_clicked as *const c_void,
            ptr::null_mut(),
            ptr::null(),
            0,
        );
        (api.gtk_box_pack_end)(header, close_btn, 0, 0, 0);

        let init_text = CString::new("Menunggu suara aplikasi…").unwrap();
        let text_lbl = (api.gtk_label_new)(init_text.as_ptr());
        (api.gtk_label_set_line_wrap)(text_lbl, 1);
        (api.gtk_label_set_line_wrap_mode)(text_lbl, 2);
        (api.gtk_label_set_max_width_chars)(text_lbl, 85);
        (api.gtk_label_set_lines)(text_lbl, 3);
        (api.gtk_label_set_ellipsize)(text_lbl, 1);
        let lbl_name = CString::new("caption-text").unwrap();
        (api.gtk_widget_set_name)(text_lbl, lbl_name.as_ptr());
        (api.gtk_box_pack_start)(vbox, text_lbl, 1, 1, 0);

        let css = (api.gtk_css_provider_new)();
        let css_str = CString::new(
            "window { background:#15171c; color:#f0f1f4; border:1px solid #454956; border-radius:10px; } \
             #caption-text { font:20px sans-serif; } \
             button { color:#d0d2db; font:22px sans-serif; padding:0 8px; }",
        )
        .unwrap();
        (api.gtk_css_provider_load_from_data)(css, css_str.as_ptr(), -1, ptr::null_mut());
        (api.gtk_style_context_add_provider_for_screen)(screen, css, 600);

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
        (api.gtk_window_move)(window, (sw - width) / 2, (sh - 165).max(0));

        let _ = save_owner_json(
            &owner_path,
            &OwnerRecord {
                phase: "READY",
                pid: Some(pid),
                start: Some(&start),
                token: Some(token),
                session: Some(&sid),
                translate: Some(translate),
                reason: None,
            },
        );

        let tick_box = Box::new(CaptionTickState {
            api: &api as *const GtkOverlayApi,
            label: text_lbl,
            status: status_lbl,
            shared: shared.clone(),
            capture_pid,
            sid: sid.clone(),
            owner_path: owner_path.clone(),
            pid,
            start: start.clone(),
            token: token.to_string(),
            translate,
            last_source: initial_sources,
            heartbeat: Instant::now(),
            checked: Instant::now(),
            route_missing: None,
        });
        let tick_ptr = Box::into_raw(tick_box);
        (api.g_timeout_add)(100, caption_gtk_tick, tick_ptr as *mut c_void);
        (api.gtk_main)();
        let _ = Box::from_raw(tick_ptr);
        (api.gtk_widget_destroy)(window);
    }

    shared.halt.store(true, Ordering::SeqCst);
    let mut cap_opt = Some(capture);
    let term_res = terminate_child(&mut cap_opt);
    let _ = reader.join();
    let _ = decoder.join();
    if let Ok(mut r) = shared.ring.lock() {
        r.data.clear();
    }

    if let Err(err) = term_res {
        let _ = save_owner_json(
            &owner_path,
            &OwnerRecord {
                phase: "UNAVAILABLE",
                pid: Some(pid),
                start: Some(&start),
                token: Some(token),
                session: Some(&sid),
                translate: Some(translate),
                reason: Some(&err.to_string()),
            },
        );
        return Err(err);
    }
    if let Some(err) = shared.get_error() {
        let _ = save_owner_json(
            &owner_path,
            &OwnerRecord {
                phase: "UNAVAILABLE",
                pid: Some(pid),
                start: Some(&start),
                token: Some(token),
                session: Some(&sid),
                translate: Some(translate),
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
            translate: Some(translate),
            reason: None,
        },
    );
    Ok(String::new())
}

// --- Voice Dictation (clipboard 8s mode + Win+H toggle voice typing) ---

#[derive(Debug, Clone, PartialEq, Eq)]
struct VoiceTarget {
    window: String,
    pid: i32,
    start: String,
    kind: String,
}

fn current_voice_target() -> DomainResult<VoiceTarget> {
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

fn voice_insert_via_copyq(text: &str, target: &VoiceTarget) -> DomainResult<()> {
    if current_voice_target()? != *target {
        return Err(DomainError::Unsupported(
            "jendela berubah; dikte dibatalkan agar tidak masuk ke aplikasi lain.".into(),
        ));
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
        if props.get("node.name").and_then(JsonVal::as_str) == Some(selected.as_str())
            && props.get("media.class").and_then(JsonVal::as_str) == Some("Audio/Source")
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
            "pilih mikrofon native/AI; monitor speaker bukan input dikte.".into(),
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

struct X11EscapeGrab {
    dpy: *mut c_void,
    escape_keycode: c_int,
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
        let keycode = unsafe { ks_to_code(dpy, 0xff1b) as c_int }; // XK_Escape
        unsafe {
            // AnyModifier = 1 << 15, GrabModeAsync = 1
            grab_key(dpy, keycode, 1 << 15, root, 0, 1, 1);
            sync(dpy, 0);
        }
        Ok(Self {
            dpy,
            escape_keycode: keycode,
            pending_fn,
            next_event_fn,
            close_fn,
            _lib: lib,
        })
    }

    fn escape_pressed(&self) -> bool {
        let mut ev = [0u8; 192];
        while unsafe { (self.pending_fn)(self.dpy) } > 0 {
            unsafe { (self.next_event_fn)(self.dpy, ev.as_mut_ptr()) };
            // XKeyEvent: type (c_int at 0, KeyPress=2), keycode (c_uint at offset 84 on x86_64)
            let ev_type = i32::from_ne_bytes([ev[0], ev[1], ev[2], ev[3]]);
            let keycode = u32::from_ne_bytes([ev[84], ev[85], ev[86], ev[87]]) as c_int;
            if ev_type == 2 && keycode == self.escape_keycode {
                return true;
            }
        }
        false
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

struct VoiceTickState {
    api: *const GtkOverlayApi,
    label: *mut c_void,
    x11: X11EscapeGrab,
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
    failed_at: Option<Instant>,
}

extern "C" fn voice_gtk_tick(data: *mut c_void) -> c_int {
    let st = unsafe { &mut *(data as *mut VoiceTickState) };
    let api = unsafe { &*st.api };

    if st.x11.escape_pressed() {
        WORKER_STOP.store(true, Ordering::SeqCst);
    }
    if WORKER_STOP.load(Ordering::SeqCst) || st.done.load(Ordering::SeqCst) {
        unsafe { (api.gtk_main_quit)() };
        return 0;
    }
    if let Some(err) = st.error.lock().ok().and_then(|e| e.clone()) {
        if st.failed_at.is_none() {
            st.failed_at = Some(Instant::now());
            if let Ok(c) = CString::new(err) {
                unsafe { (api.gtk_label_set_text)(st.label, c.as_ptr()) };
            }
        }
        if st
            .failed_at
            .is_some_and(|t| t.elapsed() > Duration::from_secs(3))
        {
            unsafe { (api.gtk_main_quit)() };
            return 0;
        }
        return 1;
    }
    if st.checked.elapsed() >= Duration::from_secs(1) {
        st.checked = Instant::now();
        let ok_session = current_session_id().ok().as_deref() == Some(st.sid.as_str());
        let ok_target = current_voice_target().ok().as_ref() == Some(&st.target);
        if !ok_session || !ok_target {
            if let Ok(mut e) = st.error.lock() {
                *e = Some("jendela/sesi berubah; dikte dibatalkan.".into());
            }
            return 1;
        }
        if check_pc_mode_ready(&st.home).is_err() {
            WORKER_STOP.store(true, Ordering::SeqCst);
            return 1;
        }
        if !verify_voice_source_linked(st.capture_pid, st.expected_source_id).unwrap_or(false) {
            if let Ok(mut e) = st.error.lock() {
                *e = Some("mikrofon dipindah/hilang; sesi dikte dihentikan.".into());
            }
            return 1;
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
    let msg = if WORKER_FINISH.load(Ordering::SeqCst) {
        "Memproses ucapan terakhir…"
    } else {
        "● Dikte aktif · Win+H selesai · Esc batal"
    };
    if let Ok(c) = CString::new(msg) {
        unsafe { (api.gtk_label_set_text)(st.label, c.as_ptr()) };
    }
    1
}

fn run_voice_worker(root_str: &str, token: &str) -> DomainResult<String> {
    WORKER_STOP.store(false, Ordering::SeqCst);
    WORKER_FINISH.store(false, Ordering::SeqCst);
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
    let reader_stop = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let error = Arc::new(Mutex::new(None::<String>));
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(100);

    let r_stop = reader_stop.clone();
    let r_err = error.clone();
    let reader = thread::spawn(move || {
        let fd = cap_stdout.as_raw_fd();
        let mut pending = Vec::new();
        let mut buf = [0u8; 3200];
        while !r_stop.load(Ordering::SeqCst) {
            if !wait_fd_readable(fd, 200) {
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
                pending.clear();
                continue;
            }
            pending.extend_from_slice(&buf[..n as usize]);
            while pending.len() >= 1600 {
                let frame: Vec<u8> = pending.drain(..1600).collect();
                if tx.try_send(frame).is_err() {
                    if let Ok(mut e) = r_err.lock() {
                        *e = Some("audio tidak dapat diproses tepat waktu; sesi dihentikan.".into());
                    }
                }
            }
        }
    });

    let link_deadline = Instant::now() + Duration::from_secs(4);
    while !verify_voice_source_linked(cap_pid, expected_id).unwrap_or(false) {
        if Instant::now() >= link_deadline {
            WORKER_STOP.store(true, Ordering::SeqCst);
            let mut opt = Some(capture);
            let _ = terminate_child(&mut opt);
            reader_stop.store(true, Ordering::SeqCst);
            let _ = reader.join();
            return Err(DomainError::Unsupported(
                "dikte belum terhubung ke mikrofon yang dipilih.".into(),
            ));
        }
        thread::sleep(Duration::from_millis(80));
    }

    let x11 = X11EscapeGrab::grab()?;
    let d_done = done.clone();
    let d_err = error.clone();
    let d_target = target.clone();
    let d_model = model.clone();
    let decoder = thread::spawn(move || {
        let Ok(vad) = VoiceActivity::new(CAPTIONS_RATE, 2) else {
            if let Ok(mut e) = d_err.lock() {
                *e = Some("deteksi ucapan tidak tersedia.".into());
            }
            return;
        };
        let mut raw = Vec::<u8>::new();
        let mut preroll = VecDeque::<Vec<u8>>::with_capacity(4);
        let mut silent = 0usize;

        let flush_utterance = |buf: &[u8]| -> DomainResult<()> {
            if WORKER_STOP.load(Ordering::SeqCst) || !pcm16_is_audible(buf) || !has_speech(buf)? {
                return Ok(());
            }
            let text = run_whisper(&d_model, false, buf, Duration::from_secs(12))?;
            if !text.is_empty() && !WORKER_STOP.load(Ordering::SeqCst) {
                if !verify_voice_source_linked(cap_pid, expected_id).unwrap_or(false) {
                    return Err(DomainError::Unsupported(
                        "mikrofon dipindah/hilang; sesi dikte dihentikan.".into(),
                    ));
                }
                voice_insert_via_copyq(&format!("{text} "), &d_target)?;
            }
            Ok(())
        };

        while !WORKER_STOP.load(Ordering::SeqCst) {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(frame) => {
                    let mut voiced_10ms = 0usize;
                    for i in 0..5 {
                        if vad
                            .process_frame_10ms(&frame[i * 320..(i + 1) * 320])
                            .unwrap_or(false)
                        {
                            voiced_10ms += 1;
                        }
                    }
                    let sound = voiced_10ms >= 2;
                    if !raw.is_empty() {
                        raw.extend_from_slice(&frame);
                        silent = if sound { 0 } else { silent + 1 };
                        if silent >= 20 || raw.len() >= (CAPTIONS_RATE as usize) * 2 * 16 {
                            if let Err(err) = flush_utterance(&raw) {
                                if let Ok(mut e) = d_err.lock() {
                                    *e = Some(err.to_string());
                                }
                                break;
                            }
                            raw.clear();
                            silent = 0;
                            preroll.clear();
                        }
                    } else if sound {
                        for prev in preroll.drain(..) {
                            raw.extend_from_slice(&prev);
                        }
                        raw.extend_from_slice(&frame);
                    } else {
                        if preroll.len() == 4 {
                            preroll.pop_front();
                        }
                        preroll.push_back(frame);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if WORKER_FINISH.load(Ordering::SeqCst) {
                        if let Err(err) = flush_utterance(&raw) {
                            if let Ok(mut e) = d_err.lock() {
                                *e = Some(err.to_string());
                            }
                        }
                        d_done.store(true, Ordering::SeqCst);
                        return;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    let api = GtkOverlayApi::load()?;
    unsafe {
        (api.gtk_init)(ptr::null_mut(), ptr::null_mut());
        let window = (api.gtk_window_new)(0);
        let title = CString::new("Dikte").unwrap();
        (api.gtk_window_set_title)(window, title.as_ptr());
        (api.gtk_window_set_decorated)(window, 0);
        (api.gtk_window_set_keep_above)(window, 1);
        (api.gtk_window_set_accept_focus)(window, 0);
        (api.gtk_window_set_focus_on_map)(window, 0);
        (api.gtk_window_set_skip_taskbar_hint)(window, 1);
        (api.gtk_window_set_skip_pager_hint)(window, 1);
        (api.gtk_window_set_type_hint)(window, 5);

        let hbox = (api.gtk_box_new)(0, 12);
        (api.gtk_container_set_border_width)(hbox, 10);
        (api.gtk_container_add)(window, hbox);

        let init_lbl = CString::new("● Dikte aktif · Win+H selesai · Esc batal").unwrap();
        let lbl = (api.gtk_label_new)(init_lbl.as_ptr());
        (api.gtk_box_pack_start)(hbox, lbl, 1, 1, 0);

        let close_txt = CString::new("×").unwrap();
        let close_btn = (api.gtk_button_new_with_label)(close_txt.as_ptr());
        (api.gtk_widget_set_focus_on_click)(close_btn, 0);
        let sig_clicked = CString::new("clicked").unwrap();
        (api.g_signal_connect_data)(
            close_btn,
            sig_clicked.as_ptr(),
            on_close_clicked as *const c_void,
            ptr::null_mut(),
            ptr::null(),
            0,
        );
        (api.gtk_box_pack_end)(hbox, close_btn, 0, 0, 0);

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
        let screen = (api.gtk_widget_get_screen)(window);
        let sw = (api.gdk_screen_get_width)(screen).max(600);
        (api.gtk_window_move)(window, ((sw - 440) / 2).max(0), 24);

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
            label: lbl,
            x11,
            done: done.clone(),
            error: error.clone(),
            target,
            sid: sid.clone(),
            home: home.clone(),
            owner_path: owner_path.clone(),
            pid,
            start: start.clone(),
            token: token.to_string(),
            capture_pid: cap_pid,
            expected_source_id: expected_id,
            checked: Instant::now(),
            failed_at: None,
        });
        let tick_ptr = Box::into_raw(tick_box);
        (api.g_timeout_add)(50, voice_gtk_tick, tick_ptr as *mut c_void);
        (api.gtk_main)();
        let _ = Box::from_raw(tick_ptr);
        (api.gtk_widget_destroy)(window);
    }

    WORKER_STOP.store(true, Ordering::SeqCst);
    let mut cap_opt = Some(capture);
    let _ = terminate_child(&mut cap_opt);
    reader_stop.store(true, Ordering::SeqCst);
    let _ = reader.join();
    let _ = decoder.join();

    if let Some(err) = error.lock().ok().and_then(|e| e.clone()) {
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
    if pw_node_exists(&pw_graph()?, VOICE_NODE) {
        return Err(DomainError::Unsupported(
            "capture dikte lain masih ada; tidak mengadopsinya.".into(),
        ));
    }
    let _ = run_cmd_capture("copyq", &["eval", "print(version())"])?;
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
        CaptionsAction::Help => Ok(CAPTIONS_HELP.to_string()),
        CaptionsAction::DictateStatus => Ok(DICTATION_MANUAL_MSG.to_string()),
        CaptionsAction::DictateClipboard => run_dictate_clipboard(&home),
        CaptionsAction::DictateToggle => run_voice_toggle_or_off(&home, false),
        CaptionsAction::DictateOff => run_voice_toggle_or_off(&home, true),
        CaptionsAction::InternalWorker { root, token } => run_captions_worker(&root, &token),
        CaptionsAction::InternalVoice { root, token } => run_voice_worker(&root, &token),
        CaptionsAction::Status | CaptionsAction::On { .. } | CaptionsAction::Off => {
            let starting = matches!(action, CaptionsAction::On { .. });
            let translating = matches!(action, CaptionsAction::On { translate: true });
            if starting {
                check_pc_mode_ready(&home)?;
            }
            let Some(root) = validate_runtime_dir("ai-teks", starting)? else {
                return Ok(format!("AI_CAPTIONS=OFF\n{CAPTIONS_HELP}"));
            };
            let _api_lock = FileLockGuard::acquire_blocking(&root.join("api.lock"))?;
            let owner_path = root.join("owner.json");
            let record = read_json_obj(&owner_path);

            if matches!(action, CaptionsAction::Off) {
                if worker_alive(&record, "_worker") {
                    let pid = record.get("pid").and_then(JsonVal::as_i64).unwrap_or(0) as i32;
                    send_sigterm(pid)?;
                    let mut stopped = false;
                    for _ in 0..120 {
                        if !worker_alive(&record, "_worker") {
                            stopped = true;
                            break;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                    if !stopped {
                        return Err(DomainError::Unsupported(
                            "worker caption belum berhenti; tidak SIGKILL.".into(),
                        ));
                    }
                }
                if pw_node_exists(&pw_graph()?, CAPTIONS_NODE) {
                    return Err(DomainError::Unsupported(
                        "stream caption masih ada; tidak menganggap OFF berhasil.".into(),
                    ));
                }
                let cur = read_json_obj(&owner_path);
                if cur.get("phase").and_then(JsonVal::as_str) == Some("UNAVAILABLE") {
                    if let Some(reason) = cur.get("reason").and_then(JsonVal::as_str) {
                        if reason.contains("RECOVERY_FAILED") {
                            return Err(DomainError::Unsupported(reason.to_string()));
                        }
                    }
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
                return Ok("AI_CAPTIONS=OFF (capture, ASR, dan jendela dihentikan)\n".into());
            }

            if worker_alive(&record, "_worker") {
                let sid = current_session_id()?;
                if record.get("session").and_then(JsonVal::as_str) != Some(sid.as_str()) {
                    return Err(DomainError::Unsupported(
                        "worker milik sesi X11 lain; ai teks off dahulu.".into(),
                    ));
                }
                let updated = record.get("updated").and_then(JsonVal::as_f64).unwrap_or(0.0);
                if record.get("phase").and_then(JsonVal::as_str) != Some("READY")
                    || (now_epoch_secs() - updated).abs() > 5.0
                {
                    let reason = record
                        .get("reason")
                        .and_then(JsonVal::as_str)
                        .unwrap_or("worker belum siap/tidak merespons.");
                    return Err(DomainError::Unsupported(reason.to_string()));
                }
                let rec_tr = record
                    .get("translate")
                    .and_then(JsonVal::as_bool)
                    .unwrap_or(false);
                if starting && rec_tr != translating {
                    return Err(DomainError::Unsupported(
                        "mode bahasa berbeda; ai teks off dahulu.".into(),
                    ));
                }
                let mode_lbl = if rec_tr {
                    "terjemahan Inggris"
                } else {
                    "bahasa otomatis"
                };
                let mut out = format!("AI_CAPTIONS=ON (CPU; monitor output; {mode_lbl})\n");
                if matches!(action, CaptionsAction::Status) {
                    out.push_str(CAPTIONS_HELP);
                }
                return Ok(out);
            }

            let phase = record.get("phase").and_then(JsonVal::as_str);
            if matches!(action, CaptionsAction::Status) {
                if !matches!(phase, None | Some("STOPPED")) {
                    let reason = record
                        .get("reason")
                        .and_then(JsonVal::as_str)
                        .unwrap_or("worker hilang; ai teks off untuk recovery.");
                    return Err(DomainError::Unsupported(reason.to_string()));
                }
                return Ok(format!("AI_CAPTIONS=OFF\n{CAPTIONS_HELP}"));
            }

            if !matches!(phase, None | Some("STOPPED")) {
                return Err(DomainError::Unsupported(
                    "owner lama belum dipulihkan; ai teks off dahulu.".into(),
                ));
            }
            let _ = verify_model(&home)?;
            let _ = run_cmd_capture("whisper-cli", &["--version"])?;
            let _ = run_cmd_capture("pw-record", &["--version"])?;
            if pw_node_exists(&pw_graph()?, CAPTIONS_NODE) {
                return Err(DomainError::Unsupported(
                    "stream bernama sama sudah ada; tidak mengadopsinya.".into(),
                ));
            }
            let sid = current_session_id()?;
            let token = random_hex_16()?;
            let req = format!(
                "{{\"token\":{},\"session\":{},\"translate\":{}}}\n",
                escape_json_string(&token),
                escape_json_string(&sid),
                if translating { "true" } else { "false" }
            );
            write_json_atomic(&root.join("request.json"), &req)?;
            let mut child = spawn_detached_worker("_worker", &root, &token)?;
            for _ in 0..100 {
                let cur = read_json_obj(&owner_path);
                if cur.get("token").and_then(JsonVal::as_str) == Some(token.as_str())
                    && worker_alive(&cur, "_worker")
                    && cur.get("phase").and_then(JsonVal::as_str) == Some("READY")
                {
                    let mode_lbl = if translating {
                        "terjemahan Inggris"
                    } else {
                        "bahasa otomatis"
                    };
                    return Ok(format!(
                        "AI_CAPTIONS=ON (CPU; monitor output; {mode_lbl})\n"
                    ));
                }
                if child.try_wait().ok().flatten().is_some() {
                    let reason = cur
                        .get("reason")
                        .and_then(JsonVal::as_str)
                        .unwrap_or("worker caption gagal mulai.");
                    return Err(DomainError::Unsupported(reason.to_string()));
                }
                thread::sleep(Duration::from_millis(100));
            }
            let mut opt = Some(child);
            let _ = terminate_child(&mut opt);
            Err(DomainError::Unsupported(
                "startup caption melewati batas waktu.".into(),
            ))
        }
    }
}
