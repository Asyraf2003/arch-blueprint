use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void, CString};
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use blueprint_domain::emoji::{
    apply_skin_tone, build_grid_rows, canonical_lookup_key, merge_frecency_lines,
    parse_rofimoji_csv_line, sanitize_meta, strip_skin_tone, supports_skin_tone,
    update_rows_skin_tone, EmojiEntry, EmojiState, GridRow, GridSection, SkinTone,
    EMOJI_CATEGORIES, GRID_COLUMNS, MAX_FAV_SLOTS,
};
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::DlLib;

const LOCK_EX: c_int = 2;
const LOCK_UN: c_int = 8;

const REVERT_TO_PARENT: c_int = 2;
const CURRENT_TIME: c_ulong = 0;
const XA_WINDOW: c_ulong = 33;
const XA_STRING: c_ulong = 31;

extern "C" {
    fn flock(fd: c_int, operation: c_int) -> c_int;
}

extern "C" fn silent_x11_error_handler(_dpy: *mut c_void, _err: *mut c_void) -> c_int {
    0
}

struct BlockingLockGuard {
    file: fs::File,
}

impl BlockingLockGuard {
    fn acquire(path: &Path) -> DomainResult<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| DomainError::Io(e.to_string()))?;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(path)
            .map_err(|e| DomainError::Io(format!("open emoji lock: {e}")))?;
        let rc = unsafe { flock(file.as_raw_fd(), LOCK_EX) };
        if rc != 0 {
            return Err(DomainError::Io("flock emoji state gagal".into()));
        }
        Ok(Self { file })
    }
}

impl Drop for BlockingLockGuard {
    fn drop(&mut self) {
        unsafe {
            flock(self.file.as_raw_fd(), LOCK_UN);
        }
    }
}

fn home_dir() -> DomainResult<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| DomainError::NotFound("HOME tidak diset".into()))
}

fn state_dir() -> DomainResult<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or(home_dir()?.join(".local/state"));
    Ok(base.join("arch-blueprint"))
}

fn runtime_dir() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", super::posix::current_uid())))
        .join("arch-blueprint")
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn find_picker_data_dir() -> Option<PathBuf> {
    if let Ok(custom) = env::var("BLUEPRINT_EMOJI_DATA_DIR") {
        let p = PathBuf::from(custom);
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Ok(entries) = fs::read_dir("/usr/lib") {
        let mut py_dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("python3"))
                    .unwrap_or(false)
            })
            .collect();
        py_dirs.sort();
        py_dirs.reverse();
        for py in py_dirs {
            let candidate = py.join("site-packages/picker/data");
            if candidate.join("emojis_smileys_emotion.csv").is_file() {
                return Some(candidate);
            }
        }
    }
    let fallback = PathBuf::from("/usr/share/rofimoji/data");
    if fallback.join("emojis_smileys_emotion.csv").is_file() {
        return Some(fallback);
    }
    None
}

fn load_catalog() -> DomainResult<Vec<EmojiEntry>> {
    let data_dir = find_picker_data_dir().ok_or_else(|| {
        DomainError::NotFound(
            "Dataset emoji rofimoji tidak ditemukan di /usr/lib/python*/site-packages/picker/data"
                .into(),
        )
    })?;

    let mut additional_aliases: HashMap<String, Vec<String>> = HashMap::new();
    let add_dir = data_dir.join("additional");
    if add_dir.is_dir() {
        for cat in EMOJI_CATEGORIES {
            let path = add_dir.join(format!("emojis_{cat}.csv"));
            if let Ok(content) = fs::read_to_string(&path) {
                for line in content.lines() {
                    if let Some((emoji, desc)) = parse_rofimoji_csv_line(line) {
                        if !desc.is_empty() {
                            additional_aliases
                                .entry(canonical_lookup_key(&emoji))
                                .or_default()
                                .push(desc);
                        }
                    }
                }
            }
        }
    }

    let mut catalog = Vec::with_capacity(2048);
    let mut seen: HashSet<String> = HashSet::with_capacity(2048);

    for cat in EMOJI_CATEGORIES {
        let path = data_dir.join(format!("emojis_{cat}.csv"));
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        for line in content.lines() {
            let Some((emoji, mut desc)) = parse_rofimoji_csv_line(line) else {
                continue;
            };
            if !seen.insert(emoji.clone()) {
                continue;
            }
            let key = canonical_lookup_key(&emoji);
            if let Some(extras) = additional_aliases.get(&key) {
                for extra in extras {
                    if !desc.is_empty() {
                        desc.push(' ');
                    }
                    desc.push_str(extra);
                }
            }
            catalog.push(EmojiEntry {
                base: emoji,
                description: desc,
                category: (*cat).to_string(),
            });
        }
    }

    if catalog.len() < 100 {
        return Err(DomainError::Unsupported(format!(
            "Dataset emoji tidak lengkap (hanya {} entri)",
            catalog.len()
        )));
    }
    Ok(catalog)
}

fn state_to_json(state: &EmojiState) -> String {
    let mut root = BTreeMap::new();
    let counts_map: BTreeMap<String, JsonVal> = state
        .counts
        .iter()
        .map(|(k, &v)| (k.clone(), JsonVal::Num(v as f64)))
        .collect();
    let last_map: BTreeMap<String, JsonVal> = state
        .last_used
        .iter()
        .map(|(k, &v)| (k.clone(), JsonVal::Num(v as f64)))
        .collect();
    let tones_map: BTreeMap<String, JsonVal> = state
        .skin_tones
        .iter()
        .map(|(k, v)| (k.clone(), JsonVal::Str(v.clone())))
        .collect();
    root.insert("counts".into(), JsonVal::Obj(counts_map));
    root.insert("last_used".into(), JsonVal::Obj(last_map));
    root.insert("skin_tones".into(), JsonVal::Obj(tones_map));
    format!("{}\n", JsonVal::Obj(root).to_pretty_json())
}

fn parse_state_json(raw: &str) -> Option<EmojiState> {
    let val = JsonParser::parse(raw)?;
    let mut state = EmojiState::default();
    if let Some(counts) = val.get("counts").and_then(JsonVal::as_obj) {
        for (k, v) in counts {
            if let Some(n) = v.as_i64() {
                if n > 0 {
                    state.counts.insert(k.clone(), n as u64);
                }
            }
        }
    }
    if let Some(last) = val.get("last_used").and_then(JsonVal::as_obj) {
        for (k, v) in last {
            if let Some(n) = v.as_i64() {
                if n >= 0 {
                    state.last_used.insert(k.clone(), n as u64);
                }
            }
        }
    }
    if let Some(tones) = val.get("skin_tones").and_then(JsonVal::as_obj) {
        for (k, v) in tones {
            if let Some(s) = v.as_str() {
                if SkinTone::from_modifier_str(s).is_some() {
                    state.skin_tones.insert(k.clone(), s.to_string());
                }
            }
        }
    }
    Some(state)
}

fn write_atomic_private(path: &Path, content: &str) -> DomainResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| DomainError::Io("path tanpa direktori induk".into()))?;
    fs::create_dir_all(parent).map_err(|e| DomainError::Io(e.to_string()))?;
    let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    let tmp = parent.join(format!(".emoji-state.{}.tmp", std::process::id()));
    fs::write(&tmp, content).map_err(|e| DomainError::Io(e.to_string()))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        DomainError::Io(e.to_string())
    })
}

fn seed_from_legacy_files(
    state: &mut EmojiState,
    lookup: &HashMap<String, String>,
) -> DomainResult<bool> {
    let mut changed = false;
    let home = home_dir()?;
    let data_home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    let frecency_path = data_home.join("rofimoji/frecency");
    if let Ok(raw) = fs::read_to_string(&frecency_path) {
        let before = state.clone();
        merge_frecency_lines(state, &raw, lookup);
        if *state != before {
            changed = true;
        }
    }
    let old_freq_path = state_dir()?.join("emoji-frequency.json");
    if let Ok(raw) = fs::read_to_string(&old_freq_path) {
        if let Some(JsonVal::Obj(map)) = JsonParser::parse(&raw) {
            for (emoji_raw, v) in map {
                let Some(cnt) = v.as_i64() else {
                    continue;
                };
                if cnt <= 0 {
                    continue;
                }
                let (_, maybe_tone) = strip_skin_tone(&emoji_raw);
                let key = canonical_lookup_key(&emoji_raw);
                let base = lookup
                    .get(&key)
                    .cloned()
                    .unwrap_or_else(|| strip_skin_tone(&emoji_raw).0);
                let entry = state.counts.entry(base.clone()).or_insert(0);
                let u = cnt as u64;
                if u > *entry {
                    *entry = u;
                    changed = true;
                }
                if let Some(tone) = maybe_tone {
                    if supports_skin_tone(&base) && !state.skin_tones.contains_key(&base) {
                        state.set_skin_tone(&base, tone);
                        changed = true;
                    }
                }
            }
        }
    }
    Ok(changed)
}

fn load_or_init_state(catalog: Option<&[EmojiEntry]>) -> DomainResult<EmojiState> {
    let dir = state_dir()?;
    let path = dir.join("emoji-state.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Some(state) = parse_state_json(&raw) {
            return Ok(state);
        }
    }
    let _guard = BlockingLockGuard::acquire(&dir.join("emoji-state.lock"))?;
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Some(state) = parse_state_json(&raw) {
            return Ok(state);
        }
    }
    let mut state = EmojiState::default();
    let lookup: HashMap<String, String> = catalog
        .map(|cats| {
            cats.iter()
                .map(|e| (canonical_lookup_key(&e.base), e.base.clone()))
                .collect()
        })
        .unwrap_or_default();
    let _ = seed_from_legacy_files(&mut state, &lookup)?;
    let _ = write_atomic_private(&path, &state_to_json(&state));
    Ok(state)
}

fn update_state<F, T>(mutate: F) -> DomainResult<T>
where
    F: FnOnce(&mut EmojiState) -> T,
{
    let dir = state_dir()?;
    let _guard = BlockingLockGuard::acquire(&dir.join("emoji-state.lock"))?;
    let path = dir.join("emoji-state.json");
    let mut state = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| parse_state_json(&raw))
        .unwrap_or_default();
    let res = mutate(&mut state);
    write_atomic_private(&path, &state_to_json(&state))?;
    Ok(res)
}

// --- Session snapshot (frozen layout while Rofi popup is open) ---

#[derive(Debug, Clone)]
struct SessionSnapshot {
    return_index: usize,
    skin_base: String,
    rows: Vec<GridRow>,
}

fn save_session(path: &Path, snap: &SessionSnapshot) -> DomainResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| DomainError::Io(e.to_string()))?;
    }
    let tmp = path.with_extension("tmp");
    let file = fs::File::create(&tmp).map_err(|e| DomainError::Io(e.to_string()))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    let mut w = BufWriter::new(file);
    writeln!(w, "META\t{}\t{}", snap.return_index, snap.skin_base)
        .map_err(|e| DomainError::Io(e.to_string()))?;
    for row in &snap.rows {
        let sec = match row.section {
            GridSection::Fav => 'F',
            GridSection::Spacer => 'S',
            GridSection::Catalog => 'C',
        };
        writeln!(w, "{sec}\t{}\t{}\t{}", row.base, row.rendered, row.meta)
            .map_err(|e| DomainError::Io(e.to_string()))?;
    }
    w.flush().map_err(|e| DomainError::Io(e.to_string()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        DomainError::Io(e.to_string())
    })
}

fn load_session(path: &Path) -> DomainResult<SessionSnapshot> {
    let raw = fs::read_to_string(path).map_err(|e| DomainError::Io(e.to_string()))?;
    let mut lines = raw.lines();
    let header = lines
        .next()
        .ok_or_else(|| DomainError::Io("session emoji kosong".into()))?;
    let mut hparts = header.splitn(3, '\t');
    let tag = hparts.next().unwrap_or("");
    if tag != "META" {
        return Err(DomainError::Io("header session emoji rusak".into()));
    }
    let return_index = hparts
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    let skin_base = hparts.next().unwrap_or("").to_string();

    let mut rows = Vec::with_capacity(2048);
    for line in lines {
        let mut p = line.splitn(4, '\t');
        let sec = match p.next() {
            Some("F") => GridSection::Fav,
            Some("S") => GridSection::Spacer,
            Some("C") => GridSection::Catalog,
            _ => continue,
        };
        let base = p.next().unwrap_or("").to_string();
        let rendered = p.next().unwrap_or("").to_string();
        let meta = p.next().unwrap_or("").to_string();
        let index = rows.len();
        rows.push(GridRow {
            index,
            section: sec,
            base,
            rendered,
            meta,
        });
    }
    Ok(SessionSnapshot {
        return_index,
        skin_base,
        rows,
    })
}

// --- Native X11 + XTest fast paste (zero Python, sub-15ms target focus) ---

struct X11EmojiClient {
    dpy: *mut c_void,
    x_default_root: unsafe extern "C" fn(*mut c_void) -> c_ulong,
    x_intern_atom: unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong,
    x_get_window_property: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_ulong,
        c_long,
        c_long,
        c_int,
        c_ulong,
        *mut c_ulong,
        *mut c_int,
        *mut c_ulong,
        *mut c_ulong,
        *mut *mut c_uchar,
    ) -> c_int,
    x_free: unsafe extern "C" fn(*mut c_void) -> c_int,
    x_get_input_focus: unsafe extern "C" fn(*mut c_void, *mut c_ulong, *mut c_int) -> c_int,
    x_set_input_focus: unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_ulong) -> c_int,
    x_query_keymap: unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int,
    x_string_to_keysym: unsafe extern "C" fn(*const c_char) -> c_ulong,
    x_keysym_to_keycode: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_uchar,
    x_sync: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    x_close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
    xtest_fake_key: unsafe extern "C" fn(*mut c_void, c_uint, c_int, c_ulong) -> c_int,
    _xtest: DlLib,
    _x11: DlLib,
}

impl X11EmojiClient {
    fn open() -> DomainResult<Self> {
        let x11 = DlLib::open("libX11.so.6")?;
        let xtest = DlLib::open("libXtst.so.6")?;
        type OpenFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type ErrHandlerFn =
            unsafe extern "C" fn(extern "C" fn(*mut c_void, *mut c_void) -> c_int) -> *mut c_void;

        unsafe {
            let x_open: OpenFn = x11.symbol("XOpenDisplay")?;
            let x_set_err: ErrHandlerFn = x11.symbol("XSetErrorHandler")?;
            let x_default_root = x11.symbol("XDefaultRootWindow")?;
            let x_intern_atom = x11.symbol("XInternAtom")?;
            let x_get_window_property = x11.symbol("XGetWindowProperty")?;
            let x_free = x11.symbol("XFree")?;
            let x_get_input_focus = x11.symbol("XGetInputFocus")?;
            let x_set_input_focus = x11.symbol("XSetInputFocus")?;
            let x_query_keymap = x11.symbol("XQueryKeymap")?;
            let x_string_to_keysym = x11.symbol("XStringToKeysym")?;
            let x_keysym_to_keycode = x11.symbol("XKeysymToKeycode")?;
            let x_sync = x11.symbol("XSync")?;
            let x_close_display = x11.symbol("XCloseDisplay")?;
            let xtest_fake_key = xtest.symbol("XTestFakeKeyEvent")?;

            x_set_err(silent_x11_error_handler);
            let dpy = x_open(std::ptr::null());
            if dpy.is_null() {
                return Err(DomainError::Unsupported("X11 display tidak tersedia".into()));
            }
            Ok(Self {
                dpy,
                x_default_root,
                x_intern_atom,
                x_get_window_property,
                x_free,
                x_get_input_focus,
                x_set_input_focus,
                x_query_keymap,
                x_string_to_keysym,
                x_keysym_to_keycode,
                x_sync,
                x_close_display,
                xtest_fake_key,
                _xtest: xtest,
                _x11: x11,
            })
        }
    }

    fn keycode_for(&self, name: &str) -> Option<u8> {
        let cs = CString::new(name).ok()?;
        unsafe {
            let sym = (self.x_string_to_keysym)(cs.as_ptr());
            if sym == 0 {
                return None;
            }
            let kc = (self.x_keysym_to_keycode)(self.dpy, sym);
            if kc == 0 {
                None
            } else {
                Some(kc)
            }
        }
    }

    fn active_window(&self) -> Option<u64> {
        let cs = CString::new("_NET_ACTIVE_WINDOW").ok()?;
        unsafe {
            let root = (self.x_default_root)(self.dpy);
            let atom = (self.x_intern_atom)(self.dpy, cs.as_ptr(), 1);
            if atom != 0 {
                let mut actual_type: c_ulong = 0;
                let mut actual_format: c_int = 0;
                let mut nitems: c_ulong = 0;
                let mut bytes_after: c_ulong = 0;
                let mut prop: *mut c_uchar = std::ptr::null_mut();
                let rc = (self.x_get_window_property)(
                    self.dpy,
                    root,
                    atom,
                    0,
                    1,
                    0,
                    XA_WINDOW,
                    &mut actual_type,
                    &mut actual_format,
                    &mut nitems,
                    &mut bytes_after,
                    &mut prop,
                );
                if rc == 0 && !prop.is_null() {
                    let win = if actual_format == 32 && nitems >= 1 {
                        *(prop as *const c_ulong) as u64
                    } else {
                        0
                    };
                    (self.x_free)(prop as *mut c_void);
                    if win > 1 {
                        return Some(win);
                    }
                }
            }
        }
        self.focused_window()
    }

    fn focused_window(&self) -> Option<u64> {
        let mut win: c_ulong = 0;
        let mut revert: c_int = 0;
        unsafe {
            (self.x_get_input_focus)(self.dpy, &mut win, &mut revert);
        }
        if win > 1 {
            Some(win as u64)
        } else {
            None
        }
    }

    fn is_window_class(&self, win: u64, expected: &[&str]) -> bool {
        let Ok(cs) = CString::new("WM_CLASS") else {
            return false;
        };
        unsafe {
            let atom = (self.x_intern_atom)(self.dpy, cs.as_ptr(), 1);
            if atom == 0 {
                return false;
            }
            let mut actual_type: c_ulong = 0;
            let mut actual_format: c_int = 0;
            let mut nitems: c_ulong = 0;
            let mut bytes_after: c_ulong = 0;
            let mut prop: *mut c_uchar = std::ptr::null_mut();
            let rc = (self.x_get_window_property)(
                self.dpy,
                win as c_ulong,
                atom,
                0,
                64,
                0,
                XA_STRING,
                &mut actual_type,
                &mut actual_format,
                &mut nitems,
                &mut bytes_after,
                &mut prop,
            );
            if rc != 0 || prop.is_null() {
                return false;
            }
            let slice = std::slice::from_raw_parts(prop, nitems as usize);
            let text = String::from_utf8_lossy(slice).to_ascii_lowercase();
            (self.x_free)(prop as *mut c_void);
            text.split('\0').any(|tok| expected.contains(&tok))
        }
    }

    fn is_terminal_window(&self, win: u64) -> bool {
        self.is_window_class(
            win,
            &[
                "alacritty",
                "kitty",
                "xterm",
                "urxvt",
                "rxvt",
                "st",
                "st-256color",
                "wezterm",
                "org.wezfurlong.wezterm",
                "gnome-terminal",
                "gnome-terminal-server",
                "konsole",
                "foot",
                "xfce4-terminal",
                "tilix",
                "terminator",
            ],
        )
    }

    fn is_rofi_window(&self, win: u64) -> bool {
        self.is_window_class(win, &["rofi"])
    }

    fn keymap(&self) -> [u8; 32] {
        let mut bits = [0u8; 32];
        unsafe {
            (self.x_query_keymap)(self.dpy, bits.as_mut_ptr());
        }
        bits
    }

    fn is_key_down(bits: &[u8; 32], kc: u8) -> bool {
        (bits[(kc / 8) as usize] & (1 << (kc % 8))) != 0
    }

    fn pulse_key(&self, kc: u8) {
        unsafe {
            (self.xtest_fake_key)(self.dpy, kc as c_uint, 1, 0);
            (self.xtest_fake_key)(self.dpy, kc as c_uint, 0, 0);
            (self.x_sync)(self.dpy, 0);
        }
    }

    /// Wait ONLY for modifier keys (Shift/Ctrl/Alt/Super) to be released.
    /// Deliberately does NOT wait for Return/Enter or mouse buttons so holding
    /// Enter or rapid-clicking can spam continuously without stalling.
    fn wait_modifiers_released(&self, max_wait: Duration) {
        let mod_codes: Vec<u8> = [
            "Shift_L",
            "Shift_R",
            "Control_L",
            "Control_R",
            "Alt_L",
            "Alt_R",
            "Super_L",
            "Super_R",
        ]
        .iter()
        .filter_map(|name| self.keycode_for(name))
        .collect();
        if mod_codes.is_empty() {
            return;
        }
        let deadline = Instant::now() + max_wait;
        let mut bits = [0u8; 32];
        loop {
            unsafe {
                (self.x_query_keymap)(self.dpy, bits.as_mut_ptr());
            }
            let any_mod = mod_codes
                .iter()
                .any(|&kc| (bits[(kc / 8) as usize] & (1 << (kc % 8))) != 0);
            if !any_mod || Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(3));
        }
    }

    fn focus_window(&self, win: u64, settle: Duration) {
        unsafe {
            (self.x_set_input_focus)(self.dpy, win as c_ulong, REVERT_TO_PARENT, CURRENT_TIME);
            (self.x_sync)(self.dpy, 0);
        }
        let deadline = Instant::now() + settle;
        while Instant::now() < deadline {
            if self.focused_window() == Some(win) {
                return;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn send_paste_shortcut(&self, use_shift: bool) {
        let Some(ctrl) = self.keycode_for("Control_L") else {
            return;
        };
        let Some(v) = self.keycode_for("v") else {
            return;
        };
        let shift = if use_shift {
            self.keycode_for("Shift_L")
        } else {
            None
        };
        unsafe {
            (self.xtest_fake_key)(self.dpy, ctrl as c_uint, 1, 0);
            if let Some(sh) = shift {
                (self.xtest_fake_key)(self.dpy, sh as c_uint, 1, 0);
            }
            (self.xtest_fake_key)(self.dpy, v as c_uint, 1, 0);
            (self.xtest_fake_key)(self.dpy, v as c_uint, 0, 0);
            if let Some(sh) = shift {
                (self.xtest_fake_key)(self.dpy, sh as c_uint, 0, 0);
            }
            (self.xtest_fake_key)(self.dpy, ctrl as c_uint, 0, 0);
            (self.x_sync)(self.dpy, 0);
        }
    }
}

impl Drop for X11EmojiClient {
    fn drop(&mut self) {
        unsafe {
            if !self.dpy.is_null() {
                (self.x_close_display)(self.dpy);
                self.dpy = std::ptr::null_mut();
            }
        }
    }
}

fn copy_to_clipboard(text: &str) -> DomainResult<()> {
    if super::wayland::is_wayland_active() {
        return super::wayland::wl_copy_text(text);
    }
    // Redirect stdout and stderr to /dev/null so xclip's background selection
    // owner NEVER inherits Rofi's stdout pipe and blocks Rofi's script mode.
    let mut child = Command::new("xclip")
        .args(["-selection", "clipboard", "-in"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| DomainError::Io(format!("xclip gagal: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| DomainError::Io(format!("tulis xclip gagal: {e}")))?;
    }
    let _ = child.wait();
    Ok(())
}

fn paste_to_target(target_win: Option<u64>, text: &str) {
    if copy_to_clipboard(text).is_err() {
        return;
    }
    let Some(target) = target_win.filter(|&w| w > 0) else {
        return;
    };
    if super::wayland::is_wayland_active() {
        let rofi_id = super::wayland::labwc_active_window()
            .ok()
            .flatten()
            .map(|w| w.id);
        if rofi_id == Some(target) {
            return;
        }
        let is_term = super::wayland::labwc_list_windows()
            .ok()
            .and_then(|list| list.into_iter().find(|w| w.id == target))
            .map(|w| {
                let low = format!("{} {}", w.app_id, w.title).to_ascii_lowercase();
                low.contains("alacritty")
                    || low.contains("kitty")
                    || low.contains("foot")
                    || low.contains("wezterm")
                    || low.contains("terminal")
            })
            .unwrap_or(false);
        if super::wayland::labwc_focus_view(target).is_err() {
            return;
        }
        thread::sleep(Duration::from_millis(8));
        let _ = super::wayland::wl_send_paste(is_term);
        thread::sleep(Duration::from_millis(12));
        if let Some(rid) = rofi_id {
            let _ = super::wayland::labwc_focus_view(rid);
        }
        return;
    }
    let Ok(x11) = X11EmojiClient::open() else {
        return;
    };
    let Some(rofi_win) = x11.focused_window() else {
        return;
    };
    if rofi_win == target {
        return;
    }
    x11.wait_modifiers_released(Duration::from_millis(180));
    let is_term = x11.is_terminal_window(target);

    // Keep target focus tight (~10-12ms) so held Enter key-repeat (~30-40ms)
    // lands back on Rofi rather than sending an accidental Return to target.
    x11.focus_window(target, Duration::from_millis(18));
    thread::sleep(Duration::from_millis(2));
    x11.send_paste_shortcut(is_term);
    thread::sleep(Duration::from_millis(8));

    for _ in 0..3 {
        x11.focus_window(rofi_win, Duration::from_millis(12));
        if x11.focused_window() == Some(rofi_win) {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

// --- Rofi script-mode output formatting ---

fn emit_grid(rows: &[GridRow], new_selection: Option<usize>) -> DomainResult<()> {
    let stdout = std::io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let mut write_all = || -> std::io::Result<()> {
        // Lowercase "emoji" prompt matches Openbox's case-sensitive `title="*emoji*"` center rule.
        write!(
            out,
            "\0prompt\x1femoji\n\
             \0no-custom\x1ftrue\n\
             \0use-hot-keys\x1ftrue\n\
             \0keep-selection\x1ftrue\n\
             \0keep-filter\x1ftrue\n"
        )?;
        if let Some(sel) = new_selection {
            writeln!(out, "\0new-selection\x1f{sel}")?;
        }
        for row in rows {
            match row.section {
                GridSection::Fav => {
                    writeln!(
                        out,
                        "{rendered}\0display\x1f{rendered}\x1finfo\x1frow:{idx}:{base}\x1fmeta\x1f{meta}\x1factive\x1ftrue",
                        rendered = row.rendered,
                        idx = row.index,
                        base = row.base,
                        meta = row.meta,
                    )?;
                }
                GridSection::Spacer => {
                    writeln!(
                        out,
                        " \0display\x1f \x1finfo\x1fspacer:{idx}\x1fnonselectable\x1ftrue\x1furgent\x1ftrue\x1fmeta\x1f",
                        idx = row.index,
                    )?;
                }
                GridSection::Catalog => {
                    writeln!(
                        out,
                        "{rendered}\0display\x1f{rendered}\x1finfo\x1frow:{idx}:{base}\x1fmeta\x1f{meta}",
                        rendered = row.rendered,
                        idx = row.index,
                        base = row.base,
                        meta = row.meta,
                    )?;
                }
            }
        }
        out.flush()
    };
    match write_all() {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(DomainError::Io(e.to_string())),
    }
}

fn emit_skin_tone_picker(
    base: &str,
    description_meta: &str,
    preselect: Option<SkinTone>,
) -> DomainResult<()> {
    let stdout = std::io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let sel_idx = preselect.map(SkinTone::index).unwrap_or(0);
    // Keep lowercase "emoji" in prompt so Openbox keeps the popup centered.
    write!(
        out,
        "\0prompt\x1femoji warna kulit\n\
         \0no-custom\x1ftrue\n\
         \0use-hot-keys\x1ftrue\n\
         \0keep-selection\x1ftrue\n\
         \0new-selection\x1f{sel_idx}\n\
         \0keep-filter\x1ftrue\n"
    )
    .map_err(|e| DomainError::Io(e.to_string()))?;
    let clean_desc = sanitize_meta(description_meta);
    for tone in SkinTone::ALL {
        let glyph = apply_skin_tone(base, tone);
        writeln!(
            out,
            "{glyph}\0display\x1f{glyph}\x1finfo\x1fskin:{code}:{base}\x1fmeta\x1f{label} {clean_desc}\x1fpermanent\x1ftrue",
            code = tone.code(),
            label = tone.label(),
        )
        .map_err(|e| DomainError::Io(e.to_string()))?;
    }
    out.flush().map_err(|e| DomainError::Io(e.to_string()))
}

fn run_rofi_mode() -> DomainResult<i32> {
    if env::var("WAYLAND_DISPLAY").unwrap_or_default().is_empty() {
        if let Ok(wd) = env::var("EMOJI_WAYLAND_DISPLAY") {
            if !wd.is_empty() {
                env::set_var("WAYLAND_DISPLAY", wd);
            }
        }
    }
    let retv = env::var("ROFI_RETV")
        .ok()
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(0);
    let info = env::var("ROFI_INFO").unwrap_or_default();
    let input_filter = env::var("ROFI_INPUT").unwrap_or_default();
    let target_win = env::var("EMOJI_TARGET_WINDOW")
        .ok()
        .and_then(|s| s.parse::<u64>().ok());
    let session_path = env::var_os("EMOJI_SESSION_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| runtime_dir().join("emoji-session-fallback.tsv"));

    if retv == 0 || !session_path.is_file() {
        let catalog = load_catalog()?;
        let state = load_or_init_state(Some(&catalog))?;
        let rows = build_grid_rows(&catalog, &state, MAX_FAV_SLOTS, GRID_COLUMNS);
        let snap = SessionSnapshot {
            return_index: 0,
            skin_base: String::new(),
            rows,
        };
        save_session(&session_path, &snap)?;
        emit_grid(&snap.rows, None)?;
        return Ok(0);
    }

    let mut snap = load_session(&session_path)?;

    // Selection from the 6-tone skin-tone picker (`info = "skin:<code>:<base>"`).
    if let Some(rest) = info.strip_prefix("skin:") {
        let mut parts = rest.splitn(2, ':');
        let tone = parts.next().and_then(SkinTone::from_code);
        let base = parts.next().unwrap_or("").to_string();
        if let (Some(tone), false) = (tone, base.is_empty()) {
            let rendered = apply_skin_tone(&base, tone);
            let ts = now_unix();
            let _ = update_state(|st| {
                st.set_skin_tone(&base, tone);
                st.record_usage(&base, ts);
            });
            update_rows_skin_tone(&mut snap.rows, &base, tone);
            let return_idx = snap.return_index;
            snap.skin_base.clear();
            let _ = save_session(&session_path, &snap);
            paste_to_target(target_win, &rendered);
            let restore_sel = if input_filter.trim().is_empty() {
                Some(return_idx)
            } else {
                None
            };
            emit_grid(&snap.rows, restore_sel)?;
            return Ok(0);
        }
        emit_grid(&snap.rows, None)?;
        return Ok(0);
    }

    // Selection from the main emoji grid (`info = "row:<idx>:<base>"`).
    if let Some(rest) = info.strip_prefix("row:") {
        let mut parts = rest.splitn(2, ':');
        let idx = parts
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let base = parts.next().unwrap_or("").to_string();
        if base.is_empty() {
            emit_grid(&snap.rows, None)?;
            return Ok(0);
        }

        let row_meta = snap
            .rows
            .get(idx)
            .map(|r| r.meta.as_str())
            .unwrap_or("");
        let state = load_or_init_state(None)?;
        let saved_tone = state.saved_skin_tone(&base);
        let skin_capable = supports_skin_tone(&base);

        // Shift+Enter (`ROFI_RETV == 10`) explicitly re-opens skin-tone selector;
        // Normal click/Enter (`ROFI_RETV == 1`) opens it ONLY if this emoji has no saved tone yet.
        let open_skin_picker = if retv == 10 {
            skin_capable
        } else if retv == 1 {
            skin_capable && saved_tone.is_none()
        } else {
            false
        };

        if open_skin_picker {
            snap.return_index = idx;
            snap.skin_base = base.clone();
            let _ = save_session(&session_path, &snap);
            emit_skin_tone_picker(&base, row_meta, saved_tone)?;
            return Ok(0);
        }

        if retv == 1 {
            let rendered = state.render_emoji(&base);
            let ts = now_unix();
            let _ = update_state(|st| {
                st.record_usage(&base, ts);
            });
            paste_to_target(target_win, &rendered);
        }
    }

    // Stay on exact tile, exact scroll offset, exact filter without re-sorting!
    emit_grid(&snap.rows, None)?;
    Ok(0)
}

fn resolve_theme_path() -> DomainResult<PathBuf> {
    let home = home_dir()?;
    let candidates = [
        home.join(".config/rofi/emoji-grid.rasi"),
        home.join("projects/arch-blueprint/desired/host/zenbook/desktop/rofi/emoji-grid.rasi"),
    ];
    for p in candidates {
        if p.is_file() {
            return Ok(p);
        }
    }
    Err(DomainError::NotFound(
        "Tema Rofi ~/.config/rofi/emoji-grid.rasi tidak ditemukan".into(),
    ))
}

fn resolve_mode_command() -> String {
    if let Ok(home) = home_dir() {
        let bin_link = home.join("bin/emoji-sticky");
        if bin_link.is_file() {
            return format!("emoji:{} --mode", bin_link.display());
        }
    }
    let exe = env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "blueprint".into());
    format!("emoji:{exe} emoji-sticky --mode")
}

fn run_check() -> DomainResult<i32> {
    let catalog = load_catalog()?;
    let state = load_or_init_state(Some(&catalog))?;
    let rows = build_grid_rows(&catalog, &state, MAX_FAV_SLOTS, GRID_COLUMNS);
    let fav_count = rows
        .iter()
        .filter(|r| r.section == GridSection::Fav)
        .count();
    let spacer_count = rows
        .iter()
        .filter(|r| r.section == GridSection::Spacer)
        .count();
    let cat_count = rows
        .iter()
        .filter(|r| r.section == GridSection::Catalog)
        .count();
    let theme = resolve_theme_path()?;
    println!("EMOJI_DATA=PASS catalog={cat_count} fav={fav_count} spacer={spacer_count}");
    println!("EMOJI_SKIN_SAVED={}", state.skin_tones.len());
    println!("EMOJI_THEME={}", theme.display());
    Ok(0)
}

pub fn run_emoji(args: &[String]) -> DomainResult<i32> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => {
            println!(
                "emoji-sticky / emoji-picker\n\
                 Pemilih emoji Rust murni (Rofi grid hitam pekat, tetap terbuka di posisi yang sama).\n\
                 - Klik kiri / Enter (atau tahan Enter untuk spam): kirim emoji ke jendela aktif tanpa kembali ke awal.\n\
                 - Bagian atas: Sering Dipakai (Fav, urut frekuensi); bagian bawah: Daftar Emoji lengkap (tetap ada).\n\
                 - Warna kulit: dipilih sekali per emoji tangan/orang lalu diingat; tekan Shift+Enter untuk mengganti.\n\
                 - Esc menutup picker. Shortcut aktif: F8 atau Super+.\n"
            );
            return Ok(0);
        }
        Some("--check") => return run_check(),
        Some("--mode") => return run_rofi_mode(),
        _ => {}
    }

    let theme = resolve_theme_path()?;
    let is_wayland = super::wayland::is_wayland_active();
    let target_win = if is_wayland {
        super::wayland::labwc_active_window()
            .ok()
            .flatten()
            .map(|w| w.id)
    } else {
        X11EmojiClient::open()
            .ok()
            .and_then(|x| x.active_window())
            .or_else(|| {
                Command::new("xdotool")
                    .arg("getactivewindow")
                    .output()
                    .ok()
                    .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok())
            })
    };

    let rt = runtime_dir();
    let _ = fs::create_dir_all(&rt);
    let session_file = rt.join(format!("emoji-session-{}.tsv", std::process::id()));
    let mode_spec = resolve_mode_command();

    let mut cmd = Command::new("rofi");
    cmd.args([
        "-normal-window",
        "-hover-select",
        "-show",
        "emoji",
        "-modes",
        &mode_spec,
        "-theme",
        &theme.to_string_lossy(),
        "-me-select-entry",
        "",
        "-me-accept-entry",
        "MousePrimary",
        "-kb-row-left",
        "Left",
        "-kb-row-right",
        "Right",
        "-kb-move-char-back",
        "Control+b",
        "-kb-move-char-forward",
        "Control+f",
        "-kb-accept-alt",
        "",
        "-kb-custom-1",
        "Shift+Return",
    ]);
    cmd.env("EMOJI_SESSION_FILE", &session_file);
    if is_wayland {
        if let Ok(wd) = env::var("WAYLAND_DISPLAY") {
            cmd.env("EMOJI_WAYLAND_DISPLAY", &wd);
        }
        // Rofi 2.x ignores -normal-window on Wayland and grabs exclusive layer-shell focus,
        // preventing labwc_focus_view() from refocusing the target app to paste.
        // Run the sticky popup via XWayland when DISPLAY is available so it is a normal managed view.
        if env::var("DISPLAY").map(|d| !d.is_empty()).unwrap_or(false) {
            cmd.env_remove("WAYLAND_DISPLAY");
            cmd.env("XDG_SESSION_TYPE", "x11");
        }
    }
    if let Some(win) = target_win {
        cmd.env("EMOJI_TARGET_WINDOW", win.to_string());
    } else {
        cmd.env_remove("EMOJI_TARGET_WINDOW");
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| DomainError::Io(format!("rofi emoji gagal dijalankan: {e}")))?;

    // XTest Ctrl+V cancels Xorg's hardware auto-repeat of Return even though
    // physical Return remains held in XQueryKeymap. This lightweight monitor
    // (alive only while Rofi is open) pulses the opposite Enter key so holding
    // Enter spams emojis continuously like holding a keyboard letter.
    let stop_repeat = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_clone = std::sync::Arc::clone(&stop_repeat);
    let sess_clone = session_file.clone();
    let repeater = thread::spawn(move || {
        if is_wayland {
            use super::wayland::{
                EvdevKeyboardWatcher, KEY_ENTER, KEY_KPENTER, KEY_LEFTALT, KEY_LEFTCTRL,
                KEY_LEFTMETA, KEY_LEFTSHIFT, KEY_RIGHTALT, KEY_RIGHTCTRL, KEY_RIGHTMETA,
                KEY_RIGHTSHIFT,
            };
            let Ok(mut evdev) = EvdevKeyboardWatcher::open() else {
                return;
            };
            let mut held_since: Option<Instant> = None;
            let mut last_pulse = Instant::now() - Duration::from_secs(1);
            while !stop_clone.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = evdev.poll_events(12);
                let ret_down = evdev.is_key_down(KEY_ENTER) || evdev.is_key_down(KEY_KPENTER);
                let mod_down = [
                    KEY_LEFTSHIFT,
                    KEY_RIGHTSHIFT,
                    KEY_LEFTCTRL,
                    KEY_RIGHTCTRL,
                    KEY_LEFTALT,
                    KEY_RIGHTALT,
                    KEY_LEFTMETA,
                    KEY_RIGHTMETA,
                ]
                .iter()
                .any(|&c| evdev.is_key_down(c));
                if ret_down && !mod_down {
                    let start = *held_since.get_or_insert_with(Instant::now);
                    if start.elapsed() >= Duration::from_millis(280)
                        && last_pulse.elapsed() >= Duration::from_millis(65)
                    {
                        let in_skin_picker = fs::read_to_string(&sess_clone)
                            .ok()
                            .and_then(|s| s.lines().next().map(str::to_string))
                            .map(|hdr| {
                                hdr.splitn(3, '\t')
                                    .nth(2)
                                    .map(|b| !b.trim().is_empty())
                                    .unwrap_or(false)
                            })
                            .unwrap_or(false);
                        if !in_skin_picker {
                            let is_rofi = super::wayland::labwc_active_window()
                                .ok()
                                .flatten()
                                .map(|w| w.app_id.eq_ignore_ascii_case("rofi"))
                                .unwrap_or(false);
                            if is_rofi {
                                let _ = Command::new("wtype")
                                    .args(["-k", "Return"])
                                    .stdin(Stdio::null())
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .status();
                                last_pulse = Instant::now();
                            }
                        }
                    }
                } else {
                    held_since = None;
                }
            }
            return;
        }
        let Ok(x11) = X11EmojiClient::open() else {
            return;
        };
        let (Some(ret_kc), Some(kp_kc)) =
            (x11.keycode_for("Return"), x11.keycode_for("KP_Enter"))
        else {
            return;
        };
        let mod_codes: Vec<u8> = [
            "Shift_L",
            "Shift_R",
            "Control_L",
            "Control_R",
            "Alt_L",
            "Alt_R",
            "Super_L",
            "Super_R",
        ]
        .iter()
        .filter_map(|name| x11.keycode_for(name))
        .collect();
        let mut held_since: Option<Instant> = None;
        let mut last_pulse = Instant::now() - Duration::from_secs(1);

        while !stop_clone.load(std::sync::atomic::Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(12));
            let bits = x11.keymap();
            let ret_down = X11EmojiClient::is_key_down(&bits, ret_kc);
            let kp_down = X11EmojiClient::is_key_down(&bits, kp_kc);
            let mod_down = mod_codes
                .iter()
                .any(|&kc| X11EmojiClient::is_key_down(&bits, kc));
            if (ret_down || kp_down) && !mod_down {
                let start = *held_since.get_or_insert_with(Instant::now);
                if start.elapsed() >= Duration::from_millis(280)
                    && last_pulse.elapsed() >= Duration::from_millis(65)
                {
                    let in_skin_picker = fs::read_to_string(&sess_clone)
                        .ok()
                        .and_then(|s| s.lines().next().map(str::to_string))
                        .map(|hdr| {
                            hdr.splitn(3, '\t')
                                .nth(2)
                                .map(|b| !b.trim().is_empty())
                                .unwrap_or(false)
                        })
                        .unwrap_or(false);
                    if !in_skin_picker {
                        if let Some(foc) = x11.focused_window() {
                            if x11.is_rofi_window(foc) {
                                let pulse = if ret_down { kp_kc } else { ret_kc };
                                x11.pulse_key(pulse);
                                last_pulse = Instant::now();
                            }
                        }
                    }
                }
            } else {
                held_since = None;
            }
        }
    });

    let status = child
        .wait()
        .map_err(|e| DomainError::Io(format!("wait rofi emoji gagal: {e}")))?;
    stop_repeat.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = repeater.join();
    let _ = fs::remove_file(&session_file);

    let code = status.code().unwrap_or(0);
    if code == 1 {
        // Rofi returns exit code 1 when dismissed with Esc.
        Ok(0)
    } else {
        Ok(code)
    }
}
