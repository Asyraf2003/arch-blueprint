use std::env;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use blueprint_domain::banner::{
    parse_iw_link_output, render_terminal_banner, BatteryBannerState, BluetoothBannerState,
    RamBannerState, TerminalBannerData, WifiBannerState,
};
use blueprint_domain::{DomainError, DomainResult};

use super::posix::{unix_now_secs, DlLib};

const DBUS_BUS_SYSTEM: c_int = 1;
const DBUS_TYPE_BOOLEAN: c_int = b'b' as c_int;
const DBUS_TYPE_STRING: c_int = b's' as c_int;
const DBUS_TYPE_OBJECT_PATH: c_int = b'o' as c_int;
const DBUS_TYPE_VARIANT: c_int = b'v' as c_int;
const DBUS_TYPE_ARRAY: c_int = b'a' as c_int;
const DBUS_TYPE_DICT_ENTRY: c_int = b'e' as c_int;

#[repr(C)]
struct DBusError {
    name: *const c_char,
    message: *const c_char,
    dummy: c_uint,
    _pad: c_uint,
    padding1: *mut c_void,
}
const _: () = assert!(std::mem::size_of::<DBusError>() == 32);

#[repr(C, align(8))]
struct DBusMessageIter {
    _opaque: [u8; 72],
}
const _: () = assert!(std::mem::size_of::<DBusMessageIter>() == 72);

extern "C" {
    fn isatty(fd: c_int) -> c_int;
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_battery_banner() -> Option<BatteryBannerState> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();

    for dir in dirs {
        if read_trimmed(&dir.join("type")).as_deref() != Some("Battery") {
            continue;
        }
        let pct = read_trimmed(&dir.join("capacity"))?.parse::<u8>().ok()?;
        let status = read_trimmed(&dir.join("status")).unwrap_or_default();
        return Some(BatteryBannerState {
            percent: pct,
            charging: status == "Charging",
        });
    }
    None
}

fn read_ram_banner() -> Option<RamBannerState> {
    let raw = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kib: Option<u64> = None;
    let mut avail_kib: Option<u64> = None;

    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kib = rest.split_whitespace().next()?.parse::<u64>().ok();
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kib = rest.split_whitespace().next()?.parse::<u64>().ok();
        }
        if total_kib.is_some() && avail_kib.is_some() {
            break;
        }
    }

    let total_bytes = total_kib?.saturating_mul(1024);
    let avail_bytes = avail_kib?.saturating_mul(1024);
    Some(RamBannerState {
        used_bytes: total_bytes.saturating_sub(avail_bytes),
        total_bytes,
    })
}

fn read_wifi_banner() -> WifiBannerState {
    let Ok(entries) = fs::read_dir("/sys/class/net") else {
        return WifiBannerState::Off;
    };
    let mut ifaces: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.join("wireless").exists() || p.join("phy80211").exists() {
                Some((e.file_name().to_string_lossy().into_owned(), p))
            } else {
                None
            }
        })
        .collect();
    ifaces.sort_by(|a, b| a.0.cmp(&b.0));

    for (iface, path) in ifaces {
        let state = read_trimmed(&path.join("operstate")).unwrap_or_default();
        if state != "up" && state != "dormant" {
            continue;
        }
        let Ok(out) = Command::new("iw").args(["dev", &iface, "link"]).output() else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let parsed = parse_iw_link_output(&stdout);
        if matches!(parsed, WifiBannerState::Connected { .. }) {
            return parsed;
        }
    }
    WifiBannerState::Off
}

fn bluetooth_hardware_present_and_unblocked() -> bool {
    let has_hci = fs::read_dir("/sys/class/bluetooth")
        .ok()
        .map(|it| {
            it.flatten().any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("hci")
            })
        })
        .unwrap_or(false);
    if !has_hci {
        return false;
    }

    let Ok(entries) = fs::read_dir("/sys/class/rfkill") else {
        return true;
    };
    let mut saw_bt = false;
    let mut any_unblocked = false;
    for entry in entries.flatten() {
        let p = entry.path();
        if read_trimmed(&p.join("type")).as_deref() == Some("bluetooth") {
            saw_bt = true;
            if read_trimmed(&p.join("state")).as_deref() == Some("1") {
                any_unblocked = true;
            }
        }
    }
    !saw_bt || any_unblocked
}

struct BluezDbusApi {
    dbus_error_init: unsafe extern "C" fn(*mut DBusError),
    dbus_error_free: unsafe extern "C" fn(*mut DBusError),
    dbus_bus_get: unsafe extern "C" fn(c_int, *mut DBusError) -> *mut c_void,
    dbus_connection_send_with_reply_and_block:
        unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, *mut DBusError) -> *mut c_void,
    dbus_message_new_method_call: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const c_char,
        *const c_char,
    ) -> *mut c_void,
    dbus_message_unref: unsafe extern "C" fn(*mut c_void),
    dbus_message_iter_init: unsafe extern "C" fn(*mut c_void, *mut DBusMessageIter) -> c_uint,
    dbus_message_iter_get_arg_type: unsafe extern "C" fn(*mut DBusMessageIter) -> c_int,
    dbus_message_iter_recurse: unsafe extern "C" fn(*mut DBusMessageIter, *mut DBusMessageIter),
    dbus_message_iter_next: unsafe extern "C" fn(*mut DBusMessageIter) -> c_uint,
    dbus_message_iter_get_basic: unsafe extern "C" fn(*mut DBusMessageIter, *mut c_void),
    _lib: DlLib,
}

impl BluezDbusApi {
    fn load() -> Option<Self> {
        let lib = DlLib::open("libdbus-1.so.3").ok()?;
        unsafe {
            Some(Self {
                dbus_error_init: lib.symbol("dbus_error_init").ok()?,
                dbus_error_free: lib.symbol("dbus_error_free").ok()?,
                dbus_bus_get: lib.symbol("dbus_bus_get").ok()?,
                dbus_connection_send_with_reply_and_block: lib
                    .symbol("dbus_connection_send_with_reply_and_block")
                    .ok()?,
                dbus_message_new_method_call: lib.symbol("dbus_message_new_method_call").ok()?,
                dbus_message_unref: lib.symbol("dbus_message_unref").ok()?,
                dbus_message_iter_init: lib.symbol("dbus_message_iter_init").ok()?,
                dbus_message_iter_get_arg_type: lib
                    .symbol("dbus_message_iter_get_arg_type")
                    .ok()?,
                dbus_message_iter_recurse: lib.symbol("dbus_message_iter_recurse").ok()?,
                dbus_message_iter_next: lib.symbol("dbus_message_iter_next").ok()?,
                dbus_message_iter_get_basic: lib.symbol("dbus_message_iter_get_basic").ok()?,
                _lib: lib,
            })
        }
    }

    unsafe fn read_string(&self, iter: &mut DBusMessageIter) -> Option<String> {
        let ty = (self.dbus_message_iter_get_arg_type)(iter);
        if ty != DBUS_TYPE_STRING && ty != DBUS_TYPE_OBJECT_PATH {
            return None;
        }
        let mut ptr: *const c_char = std::ptr::null();
        (self.dbus_message_iter_get_basic)(iter, &mut ptr as *mut *const c_char as *mut c_void);
        if ptr.is_null() {
            return None;
        }
        Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
    }

    unsafe fn read_variant_bool(&self, iter: &mut DBusMessageIter) -> Option<bool> {
        if (self.dbus_message_iter_get_arg_type)(iter) != DBUS_TYPE_VARIANT {
            return None;
        }
        let mut val_iter: DBusMessageIter = std::mem::zeroed();
        (self.dbus_message_iter_recurse)(iter, &mut val_iter);
        if (self.dbus_message_iter_get_arg_type)(&mut val_iter) != DBUS_TYPE_BOOLEAN {
            return None;
        }
        let mut raw: c_uint = 0;
        (self.dbus_message_iter_get_basic)(&mut val_iter, &mut raw as *mut c_uint as *mut c_void);
        Some(raw != 0)
    }

    unsafe fn read_variant_string(&self, iter: &mut DBusMessageIter) -> Option<String> {
        if (self.dbus_message_iter_get_arg_type)(iter) != DBUS_TYPE_VARIANT {
            return None;
        }
        let mut val_iter: DBusMessageIter = std::mem::zeroed();
        (self.dbus_message_iter_recurse)(iter, &mut val_iter);
        self.read_string(&mut val_iter)
    }

    fn query_bluetooth_state(&self) -> Option<BluetoothBannerState> {
        let dest = CString::new("org.bluez").ok()?;
        let path = CString::new("/").ok()?;
        let iface = CString::new("org.freedesktop.DBus.ObjectManager").ok()?;
        let method = CString::new("GetManagedObjects").ok()?;

        unsafe {
            let mut err: DBusError = std::mem::zeroed();
            (self.dbus_error_init)(&mut err);
            let conn = (self.dbus_bus_get)(DBUS_BUS_SYSTEM, &mut err);
            (self.dbus_error_free)(&mut err);
            if conn.is_null() {
                return None;
            }

            let msg = (self.dbus_message_new_method_call)(
                dest.as_ptr(),
                path.as_ptr(),
                iface.as_ptr(),
                method.as_ptr(),
            );
            if msg.is_null() {
                return None;
            }

            (self.dbus_error_init)(&mut err);
            let reply = (self.dbus_connection_send_with_reply_and_block)(conn, msg, 120, &mut err);
            (self.dbus_message_unref)(msg);
            (self.dbus_error_free)(&mut err);
            if reply.is_null() {
                return None;
            }

            let mut any_powered = false;
            let mut connected_devices: Vec<String> = Vec::new();

            let mut root_iter: DBusMessageIter = std::mem::zeroed();
            if (self.dbus_message_iter_init)(reply, &mut root_iter) != 0
                && (self.dbus_message_iter_get_arg_type)(&mut root_iter) == DBUS_TYPE_ARRAY
            {
                let mut obj_iter: DBusMessageIter = std::mem::zeroed();
                (self.dbus_message_iter_recurse)(&mut root_iter, &mut obj_iter);

                while (self.dbus_message_iter_get_arg_type)(&mut obj_iter) == DBUS_TYPE_DICT_ENTRY {
                    let mut obj_entry: DBusMessageIter = std::mem::zeroed();
                    (self.dbus_message_iter_recurse)(&mut obj_iter, &mut obj_entry);

                    // Skip object path key -> advance to interfaces dict a{sa{sv}}
                    if (self.dbus_message_iter_next)(&mut obj_entry) != 0
                        && (self.dbus_message_iter_get_arg_type)(&mut obj_entry) == DBUS_TYPE_ARRAY
                    {
                        let mut iface_iter: DBusMessageIter = std::mem::zeroed();
                        (self.dbus_message_iter_recurse)(&mut obj_entry, &mut iface_iter);

                        while (self.dbus_message_iter_get_arg_type)(&mut iface_iter)
                            == DBUS_TYPE_DICT_ENTRY
                        {
                            let mut iface_entry: DBusMessageIter = std::mem::zeroed();
                            (self.dbus_message_iter_recurse)(&mut iface_iter, &mut iface_entry);

                            if let Some(iface_name) = self.read_string(&mut iface_entry) {
                                if (iface_name == "org.bluez.Adapter1"
                                    || iface_name == "org.bluez.Device1")
                                    && (self.dbus_message_iter_next)(&mut iface_entry) != 0
                                    && (self.dbus_message_iter_get_arg_type)(&mut iface_entry)
                                        == DBUS_TYPE_ARRAY
                                {
                                    let mut prop_iter: DBusMessageIter = std::mem::zeroed();
                                    (self.dbus_message_iter_recurse)(
                                        &mut iface_entry,
                                        &mut prop_iter,
                                    );

                                    let mut dev_connected = false;
                                    let mut dev_alias: Option<String> = None;
                                    let mut dev_name: Option<String> = None;

                                    while (self.dbus_message_iter_get_arg_type)(&mut prop_iter)
                                        == DBUS_TYPE_DICT_ENTRY
                                    {
                                        let mut prop_entry: DBusMessageIter = std::mem::zeroed();
                                        (self.dbus_message_iter_recurse)(
                                            &mut prop_iter,
                                            &mut prop_entry,
                                        );

                                        if let Some(prop_key) = self.read_string(&mut prop_entry) {
                                            if (self.dbus_message_iter_next)(&mut prop_entry) != 0 {
                                                if iface_name == "org.bluez.Adapter1"
                                                    && prop_key == "Powered"
                                                {
                                                    if self.read_variant_bool(&mut prop_entry)
                                                        == Some(true)
                                                    {
                                                        any_powered = true;
                                                    }
                                                } else if iface_name == "org.bluez.Device1" {
                                                    match prop_key.as_str() {
                                                        "Connected" => {
                                                            dev_connected = self
                                                                .read_variant_bool(&mut prop_entry)
                                                                .unwrap_or(false);
                                                        }
                                                        "Alias" => {
                                                            dev_alias = self
                                                                .read_variant_string(&mut prop_entry)
                                                                .filter(|s| !s.trim().is_empty());
                                                        }
                                                        "Name" => {
                                                            dev_name = self
                                                                .read_variant_string(&mut prop_entry)
                                                                .filter(|s| !s.trim().is_empty());
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                        if (self.dbus_message_iter_next)(&mut prop_iter) == 0 {
                                            break;
                                        }
                                    }

                                    if dev_connected {
                                        if let Some(label) = dev_alias.or(dev_name) {
                                            if !connected_devices.contains(&label) {
                                                connected_devices.push(label);
                                            }
                                        }
                                    }
                                }
                            }

                            if (self.dbus_message_iter_next)(&mut iface_iter) == 0 {
                                break;
                            }
                        }
                    }

                    if (self.dbus_message_iter_next)(&mut obj_iter) == 0 {
                        break;
                    }
                }
            }

            (self.dbus_message_unref)(reply);

            if !any_powered {
                Some(BluetoothBannerState::Off)
            } else if !connected_devices.is_empty() {
                Some(BluetoothBannerState::Connected(connected_devices))
            } else {
                Some(BluetoothBannerState::On)
            }
        }
    }
}

fn read_bluetooth_banner() -> BluetoothBannerState {
    if !bluetooth_hardware_present_and_unblocked() {
        return BluetoothBannerState::Off;
    }
    BluezDbusApi::load()
        .and_then(|api| api.query_bluetooth_state())
        .unwrap_or(BluetoothBannerState::Off)
}

pub fn collect_terminal_banner() -> TerminalBannerData {
    TerminalBannerData {
        unix_secs: unix_now_secs().floor() as i64,
        battery: read_battery_banner(),
        ram: read_ram_banner(),
        wifi: read_wifi_banner(),
        bluetooth: read_bluetooth_banner(),
    }
}

pub fn run_terminal_banner(args: &[String]) -> DomainResult<String> {
    let mut force_color: Option<bool> = None;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" | "help" => {
                return Ok(
                    "blueprint banner [--plain | --color]\n\
                     Cetak baris status ringkas (jam WIB, tanggal, baterai, RAM, Wi-Fi + link bitrate, Bluetooth)\n\
                     secara instan untuk pembukaan terminal interaktif.\n"
                        .into(),
                );
            }
            "--plain" | "--no-color" => force_color = Some(false),
            "--color" => force_color = Some(true),
            other => {
                return Err(DomainError::InvalidArgument(format!(
                    "banner: opsi tidak dikenal `{other}` (gunakan --plain | --color | --help)"
                )));
            }
        }
    }

    let color = force_color
        .unwrap_or_else(|| unsafe { isatty(1) == 1 } && env::var_os("NO_COLOR").is_none());
    let data = collect_terminal_banner();
    Ok(render_terminal_banner(&data, color))
}
