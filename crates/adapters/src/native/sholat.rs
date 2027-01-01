use std::collections::BTreeMap;
use std::env;
use std::ffi::{c_char, c_int, c_long};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use blueprint_domain::network::select_active_wifi_profile;
use blueprint_domain::sholat::{
    find_due_prayer, find_next_prayer, normalize_hhmm, normalize_ip_city_candidates,
    parse_jadwal_args, render_today_schedule, select_best_kabkota, title_case_kemenag_location,
    CivilDate, PrayerDay, SholatAction, SholatStore, SHOLAT_HELP, SHOLAT_NOTIFY_TOLERANCE_MINS,
    SHOLAT_WINDOW_DAYS,
};
use blueprint_domain::{DomainError, DomainResult};

use super::json::{JsonParser, JsonVal};
use super::posix::{atomic_write_private, current_uid, ensure_private_dir, unix_now_secs, FileLockGuard};

const HOTSPOT_PROFILE: &str = "arch-blueprint-hotspot";
const NOTIFY_TIMER_UNIT: &str = "blueprint-sholat-notify";
const MYQURAN_V3_BASE: &str = "https://api.myquran.com/v3/sholat";
const EQURAN_V2_BASE: &str = "https://equran.id/api/v2/shalat";

#[repr(C)]
struct LocalTm {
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

const _: () = assert!(std::mem::size_of::<LocalTm>() == 56);

extern "C" {
    fn localtime_r(timep: *const c_long, result: *mut LocalTm) -> *mut LocalTm;
}

fn current_local_datetime() -> (CivilDate, u8, u8) {
    let ts = unix_now_secs() as c_long;
    let mut tm = LocalTm {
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
    let ok = unsafe { !localtime_r(&ts, &mut tm).is_null() };
    if ok {
        let date = CivilDate::new(tm.tm_year + 1900, (tm.tm_mon + 1) as u8, tm.tm_mday as u8)
            .unwrap_or(CivilDate {
                year: 1970,
                month: 1,
                day: 1,
            });
        (date, tm.tm_hour.clamp(0, 23) as u8, tm.tm_min.clamp(0, 59) as u8)
    } else {
        (
            CivilDate::from_days_since_epoch(ts / 86_400),
            ((ts.rem_euclid(86_400)) / 3600) as u8,
            ((ts.rem_euclid(3600)) / 60) as u8,
        )
    }
}

fn store_dir() -> DomainResult<PathBuf> {
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .ok_or_else(|| DomainError::NotFound("HOME unset".into()))?;
    Ok(base.join("blueprint"))
}

fn store_path() -> DomainResult<PathBuf> {
    Ok(store_dir()?.join("sholat.json"))
}

fn runtime_last_notify_path() -> PathBuf {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", current_uid())));
    base.join("blueprint-sholat.last")
}

fn jadwal_bin_path() -> PathBuf {
    if let Some(home) = env::var_os("HOME") {
        let p = PathBuf::from(home).join("bin/jadwal");
        if p.exists() {
            return p;
        }
    }
    env::current_exe().unwrap_or_else(|_| PathBuf::from("jadwal"))
}

fn url_encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn http_get_json(url: &str, timeout_secs: u32) -> DomainResult<JsonVal> {
    let timeout = timeout_secs.to_string();
    let out = Command::new("curl")
        .args([
            "-fsS",
            "--connect-timeout",
            &timeout,
            "--max-time",
            &timeout,
            "-H",
            "Accept: application/json",
            url,
        ])
        .output()
        .map_err(|e| DomainError::Io(format!("curl {url}: {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(DomainError::CommandFailed {
            program: "curl".into(),
            code: out.status.code(),
            stderr: if err.is_empty() {
                format!("HTTP gagal untuk {url}")
            } else {
                err
            },
        });
    }
    let body = String::from_utf8_lossy(&out.stdout);
    JsonParser::parse(&body)
        .ok_or_else(|| DomainError::Unsupported(format!("JSON tidak valid dari {url}")))
}

fn active_wifi_ssid() -> String {
    let Ok(out) = Command::new("nmcli")
        .args([
            "-t",
            "--escape",
            "no",
            "-f",
            "UUID,TYPE,NAME",
            "connection",
            "show",
            "--active",
        ])
        .output()
    else {
        return String::new();
    };
    if !out.status.success() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    select_active_wifi_profile(&text, HOTSPOT_PROFILE)
        .map(|(_, name)| name)
        .unwrap_or_default()
}

fn detect_ip_location() -> DomainResult<(String, String)> {
    // 1. ipwho.is (HTTPS, no API key, reliable city/region in Indonesia)
    if let Ok(v) = http_get_json("https://ipwho.is/", 7) {
        if v.get("success").and_then(JsonVal::as_bool) != Some(false) {
            let city = v.get("city").and_then(JsonVal::as_str).unwrap_or("").trim();
            let region = v
                .get("region")
                .and_then(JsonVal::as_str)
                .unwrap_or("")
                .trim();
            if !city.is_empty() || !region.is_empty() {
                return Ok((city.to_string(), region.to_string()));
            }
        }
    }
    // 2. ipapi.co fallback
    if let Ok(v) = http_get_json("https://ipapi.co/json/", 7) {
        let city = v.get("city").and_then(JsonVal::as_str).unwrap_or("").trim();
        let region = v
            .get("region")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .trim();
        if !city.is_empty() || !region.is_empty() {
            return Ok((city.to_string(), region.to_string()));
        }
    }
    // 3. ip-api.com fallback
    if let Ok(v) = http_get_json(
        "http://ip-api.com/json/?fields=status,regionName,city",
        7,
    ) {
        if v.get("status").and_then(JsonVal::as_str) == Some("success") {
            let city = v.get("city").and_then(JsonVal::as_str).unwrap_or("").trim();
            let region = v
                .get("regionName")
                .and_then(JsonVal::as_str)
                .unwrap_or("")
                .trim();
            if !city.is_empty() || !region.is_empty() {
                return Ok((city.to_string(), region.to_string()));
            }
        }
    }
    Err(DomainError::Unsupported(
        "gagal mendeteksi lokasi dari jaringan/IP saat ini; cek internet atau set manual `jadwal sholat kota \"Nama Kota\"`."
            .into(),
    ))
}

fn parse_myquran_month_days(val: &JsonVal, days: &mut BTreeMap<String, PrayerDay>) -> Option<(String, String)> {
    let data = val.get("data")?;
    let kabko = data.get("kabko").and_then(JsonVal::as_str).unwrap_or("");
    let prov = data.get("prov").and_then(JsonVal::as_str).unwrap_or("");
    let jadwal = data.get("jadwal")?.as_obj()?;
    for (ymd, entry) in jadwal {
        let Some(_) = CivilDate::parse_ymd(ymd) else {
            continue;
        };
        let (Some(subuh), Some(terbit), Some(zuhur), Some(ashar), Some(maghrib), Some(isya)) = (
            entry.get("subuh").and_then(JsonVal::as_str).and_then(normalize_hhmm),
            entry.get("terbit").and_then(JsonVal::as_str).and_then(normalize_hhmm),
            entry
                .get("dzuhur")
                .or_else(|| entry.get("zuhur"))
                .and_then(JsonVal::as_str)
                .and_then(normalize_hhmm),
            entry.get("ashar").and_then(JsonVal::as_str).and_then(normalize_hhmm),
            entry.get("maghrib").and_then(JsonVal::as_str).and_then(normalize_hhmm),
            entry.get("isya").and_then(JsonVal::as_str).and_then(normalize_hhmm),
        ) else {
            continue;
        };
        days.insert(
            ymd.clone(),
            PrayerDay {
                subuh,
                terbit,
                zuhur,
                ashar,
                maghrib,
                isya,
            },
        );
    }
    Some((
        title_case_kemenag_location(kabko),
        title_case_kemenag_location(prov),
    ))
}

fn fetch_myquran_v3_schedule(
    queries: &[String],
    today: CivilDate,
) -> DomainResult<(String, String, String, BTreeMap<String, PrayerDay>)> {
    let mut chosen: Option<(String, String)> = None;
    for q in queries {
        let enc = url_encode_component(q);
        let url = format!("{MYQURAN_V3_BASE}/kabkota/cari/{enc}");
        let Ok(resp) = http_get_json(&url, 8) else {
            continue;
        };
        let Some(arr) = resp.get("data").and_then(JsonVal::as_arr) else {
            continue;
        };
        let cands: Vec<(String, String)> = arr
            .iter()
            .filter_map(|item| {
                let id = item.get("id").and_then(JsonVal::as_str)?;
                let lokasi = item.get("lokasi").and_then(JsonVal::as_str)?;
                Some((id.to_string(), lokasi.to_string()))
            })
            .collect();
        if let Some(best) = select_best_kabkota(q, &cands) {
            chosen = Some(best);
            break;
        }
    }

    let Some((city_id, raw_loc)) = chosen else {
        return Err(DomainError::NotFound(format!(
            "kota Kemenag tidak ditemukan untuk `{}`",
            queries.first().map(String::as_str).unwrap_or("")
        )));
    };

    let (next_year, next_month) = today.next_month();
    let ym1 = today.format_ym();
    let ym2 = format!("{next_year:04}-{next_month:02}");

    let mut days = BTreeMap::new();
    let mut city_name = title_case_kemenag_location(&raw_loc);
    let mut province = String::new();

    for ym in [ym1, ym2] {
        let url = format!("{MYQURAN_V3_BASE}/jadwal/{city_id}/{ym}");
        let resp = http_get_json(&url, 10)?;
        if let Some((cn, pr)) = parse_myquran_month_days(&resp, &mut days) {
            if !cn.is_empty() {
                city_name = cn;
            }
            if !pr.is_empty() {
                province = pr;
            }
        }
    }

    if days.is_empty() {
        return Err(DomainError::Unsupported(
            "MyQuran v3 tidak mengembalikan data jadwal.".into(),
        ));
    }
    Ok((city_id, city_name, province, days))
}

fn fetch_equran_v2_schedule(
    queries: &[String],
    today: CivilDate,
) -> DomainResult<(String, String, String, BTreeMap<String, PrayerDay>)> {
    let prov_resp = http_get_json(&format!("{EQURAN_V2_BASE}/provinsi"), 8)?;
    let provinces: Vec<String> = prov_resp
        .get("data")
        .and_then(JsonVal::as_arr)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let mut matched: Option<(String, String)> = None;
    'outer: for q in queries {
        let q_up = q.trim().to_ascii_uppercase();
        if q_up.is_empty() {
            continue;
        }
        // Check matching provinces first, then scan all provinces if needed.
        let mut ordered_provs = provinces.clone();
        ordered_provs.sort_by_key(|p| {
            let pu = p.to_ascii_uppercase();
            if pu.contains(&q_up) || q_up.contains(&pu) {
                0
            } else {
                1
            }
        });
        for prov in ordered_provs {
            let url = format!(
                "{EQURAN_V2_BASE}/kabkota?provinsi={}",
                url_encode_component(&prov)
            );
            let Ok(resp) = http_get_json(&url, 6) else {
                continue;
            };
            let Some(arr) = resp.get("data").and_then(JsonVal::as_arr) else {
                continue;
            };
            let cands: Vec<(String, String)> = arr
                .iter()
                .filter_map(|v| v.as_str().map(|s| (s.to_string(), s.to_string())))
                .collect();
            let filtered: Vec<(String, String)> = cands
                .into_iter()
                .filter(|(_, loc)| loc.to_ascii_uppercase().contains(&q_up))
                .collect();
            if let Some((_, best_loc)) = select_best_kabkota(q, &filtered) {
                matched = Some((prov, best_loc));
                break 'outer;
            }
        }
    }

    let Some((prov, kabkota)) = matched else {
        return Err(DomainError::NotFound(
            "kota Kemenag tidak ditemukan di fallback EQuran.id.".into(),
        ));
    };

    let (next_year, next_month) = today.next_month();
    let mut days = BTreeMap::new();
    for (year, month) in [(today.year, today.month), (next_year, next_month)] {
        let url = format!(
            "{EQURAN_V2_BASE}?provinsi={}&kabkota={}&bulan={month}&tahun={year}",
            url_encode_component(&prov),
            url_encode_component(&kabkota)
        );
        let resp = http_get_json(&url, 10)?;
        if let Some(arr) = resp
            .get("data")
            .and_then(|d| d.get("jadwal"))
            .and_then(JsonVal::as_arr)
        {
            for entry in arr {
                let Some(ymd) = entry.get("tanggal_lengkap").and_then(JsonVal::as_str) else {
                    continue;
                };
                let (Some(subuh), Some(terbit), Some(zuhur), Some(ashar), Some(maghrib), Some(isya)) = (
                    entry.get("subuh").and_then(JsonVal::as_str).and_then(normalize_hhmm),
                    entry.get("terbit").and_then(JsonVal::as_str).and_then(normalize_hhmm),
                    entry
                        .get("dzuhur")
                        .or_else(|| entry.get("zuhur"))
                        .and_then(JsonVal::as_str)
                        .and_then(normalize_hhmm),
                    entry.get("ashar").and_then(JsonVal::as_str).and_then(normalize_hhmm),
                    entry.get("maghrib").and_then(JsonVal::as_str).and_then(normalize_hhmm),
                    entry.get("isya").and_then(JsonVal::as_str).and_then(normalize_hhmm),
                ) else {
                    continue;
                };
                days.insert(
                    ymd.to_string(),
                    PrayerDay {
                        subuh,
                        terbit,
                        zuhur,
                        ashar,
                        maghrib,
                        isya,
                    },
                );
            }
        }
    }
    if days.is_empty() {
        return Err(DomainError::Unsupported(
            "EQuran.id tidak mengembalikan data jadwal.".into(),
        ));
    }
    Ok((
        format!("equran:{prov}:{kabkota}"),
        title_case_kemenag_location(&kabkota),
        title_case_kemenag_location(&prov),
        days,
    ))
}

fn load_store(path: &Path) -> Option<SholatStore> {
    let raw = fs::read_to_string(path).ok()?;
    let val = JsonParser::parse(&raw)?;
    let days_obj = val.get("days")?.as_obj()?;
    let mut days = BTreeMap::new();
    for (ymd, entry) in days_obj {
        let (Some(subuh), Some(terbit), Some(zuhur), Some(ashar), Some(maghrib), Some(isya)) = (
            entry.get("subuh").and_then(JsonVal::as_str),
            entry.get("terbit").and_then(JsonVal::as_str),
            entry.get("zuhur").and_then(JsonVal::as_str),
            entry.get("ashar").and_then(JsonVal::as_str),
            entry.get("maghrib").and_then(JsonVal::as_str),
            entry.get("isya").and_then(JsonVal::as_str),
        ) else {
            continue;
        };
        days.insert(
            ymd.clone(),
            PrayerDay {
                subuh: subuh.to_string(),
                terbit: terbit.to_string(),
                zuhur: zuhur.to_string(),
                ashar: ashar.to_string(),
                maghrib: maghrib.to_string(),
                isya: isya.to_string(),
            },
        );
    }
    Some(SholatStore {
        source: val
            .get("source")
            .and_then(JsonVal::as_str)
            .unwrap_or("kemenag")
            .to_string(),
        city_mode: val
            .get("city_mode")
            .and_then(JsonVal::as_str)
            .unwrap_or("auto")
            .to_string(),
        city_query: val
            .get("city_query")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
        city_id: val
            .get("city_id")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
        city_name: val
            .get("city_name")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
        province: val
            .get("province")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
        wifi_ssid: val
            .get("wifi_ssid")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
        synced_date: val
            .get("synced_date")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string(),
        days,
    })
}

fn save_store(path: &Path, store: &SholatStore) -> DomainResult<()> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    let mut days_map = BTreeMap::new();
    for (ymd, d) in &store.days {
        let mut obj = BTreeMap::new();
        obj.insert("subuh".into(), JsonVal::Str(d.subuh.clone()));
        obj.insert("terbit".into(), JsonVal::Str(d.terbit.clone()));
        obj.insert("zuhur".into(), JsonVal::Str(d.zuhur.clone()));
        obj.insert("ashar".into(), JsonVal::Str(d.ashar.clone()));
        obj.insert("maghrib".into(), JsonVal::Str(d.maghrib.clone()));
        obj.insert("isya".into(), JsonVal::Str(d.isya.clone()));
        days_map.insert(ymd.clone(), JsonVal::Obj(obj));
    }
    let mut root = BTreeMap::new();
    root.insert("version".into(), JsonVal::Num(1.0));
    root.insert("source".into(), JsonVal::Str(store.source.clone()));
    root.insert("city_mode".into(), JsonVal::Str(store.city_mode.clone()));
    root.insert("city_query".into(), JsonVal::Str(store.city_query.clone()));
    root.insert("city_id".into(), JsonVal::Str(store.city_id.clone()));
    root.insert("city_name".into(), JsonVal::Str(store.city_name.clone()));
    root.insert("province".into(), JsonVal::Str(store.province.clone()));
    root.insert("wifi_ssid".into(), JsonVal::Str(store.wifi_ssid.clone()));
    root.insert("synced_date".into(), JsonVal::Str(store.synced_date.clone()));
    root.insert("days".into(), JsonVal::Obj(days_map));

    let text = format!("{}\n", JsonVal::Obj(root).to_compact_json());
    atomic_write_private(path, text.as_bytes(), 0o600)
}

fn arm_next_notification(store: &SholatStore, strictly_after: bool) {
    let (today, hour, minute) = current_local_datetime();
    let Some(next) = find_next_prayer(store, today, hour, minute, strictly_after) else {
        return;
    };
    let timer_unit = format!("{NOTIFY_TIMER_UNIT}.timer");
    let _ = Command::new("systemctl")
        .args(["--user", "stop", &timer_unit])
        .output();
    let _ = Command::new("systemctl")
        .args(["--user", "reset-failed", NOTIFY_TIMER_UNIT])
        .output();

    let bin = jadwal_bin_path();
    let on_cal = next.on_calendar();
    let desc = format!(
        "Notifikasi {} ({}) • {}",
        next.slot.notify_title(),
        next.time_dot,
        store.city_name
    );
    let _ = Command::new("systemd-run")
        .args([
            "--user",
            "--quiet",
            &format!("--unit={NOTIFY_TIMER_UNIT}"),
            &format!("--description={desc}"),
            "--timer-property=AccuracySec=1s",
            &format!("--on-calendar={on_cal}"),
            &bin.to_string_lossy(),
            "sholat",
            "notify",
        ])
        .output();
}

fn notify_timer_is_active() -> bool {
    Command::new("systemctl")
        .args([
            "--user",
            "is-active",
            "--quiet",
            &format!("{NOTIFY_TIMER_UNIT}.timer"),
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn send_prayer_notification(title: &str, body: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "Jadwal Sholat", "-u", "normal", title, body])
        .status();
}

fn sync_schedule(override_city: Option<Option<String>>) -> DomainResult<SholatStore> {
    let path = store_path()?;
    let lock_path = store_dir()?.join(".sholat.lock");
    ensure_private_dir(&store_dir()?)?;
    let _lock = FileLockGuard::acquire_blocking(&lock_path)?;

    let existing = load_store(&path);
    let (city_mode, manual_query) = match override_city {
        Some(Some(city)) => ("manual".to_string(), city),
        Some(None) => ("auto".to_string(), String::new()),
        None => match existing.as_ref() {
            Some(prev) if prev.city_mode == "manual" && !prev.city_query.is_empty() => {
                ("manual".to_string(), prev.city_query.clone())
            }
            _ => ("auto".to_string(), String::new()),
        },
    };

    let (today, _, _) = current_local_datetime();
    let ssid = active_wifi_ssid();

    let (queries, recorded_query) = if city_mode == "manual" {
        (vec![manual_query.clone()], manual_query)
    } else {
        let (ip_city, ip_region) = detect_ip_location()?;
        let cands = normalize_ip_city_candidates(&ip_city, &ip_region);
        if cands.is_empty() {
            return Err(DomainError::Unsupported(
                "lokasi IP tidak berisi nama kota; gunakan `jadwal sholat kota \"Nama Kota\"`."
                    .into(),
            ));
        }
        let rec = if !ip_city.is_empty() { ip_city } else { ip_region };
        (cands, rec)
    };

    let (source, city_id, city_name, province, days) =
        match fetch_myquran_v3_schedule(&queries, today) {
            Ok((id, name, prov, d)) => ("kemenag-myquran-v3".to_string(), id, name, prov, d),
            Err(primary_err) => match fetch_equran_v2_schedule(&queries, today) {
                Ok((id, name, prov, d)) => ("kemenag-equran-v2".to_string(), id, name, prov, d),
                Err(_) => return Err(primary_err),
            },
        };

    let mut store = SholatStore {
        source,
        city_mode,
        city_query: recorded_query,
        city_id,
        city_name,
        province,
        wifi_ssid: ssid,
        synced_date: today.format_ymd(),
        days,
    };
    store.retain_window(today, SHOLAT_WINDOW_DAYS);
    save_store(&path, &store)?;
    arm_next_notification(&store, true);
    Ok(store)
}

pub fn run_jadwal_command(args: &[String]) -> DomainResult<String> {
    match parse_jadwal_args(args)? {
        SholatAction::Help => Ok(SHOLAT_HELP.to_string()),
        SholatAction::Show => {
            let path = store_path()?;
            let (today, _, _) = current_local_datetime();
            let store = match load_store(&path) {
                Some(s) if s.day_for(today).is_some() => {
                    if !notify_timer_is_active() {
                        arm_next_notification(&s, true);
                    }
                    s
                }
                _ => sync_schedule(None)?,
            };
            let Some(day) = store.day_for(today) else {
                return Err(DomainError::NotFound(format!(
                    "jadwal untuk {} tidak tersedia di penyimpanan lokal.",
                    today.format_dmy()
                )));
            };
            Ok(render_today_schedule(&store.city_name, today, day))
        }
        SholatAction::Sync => {
            let store = sync_schedule(None)?;
            let (today, _, _) = current_local_datetime();
            let Some(day) = store.day_for(today) else {
                return Err(DomainError::NotFound(
                    "jadwal hari ini tidak ditemukan setelah sync.".into(),
                ));
            };
            Ok(render_today_schedule(&store.city_name, today, day))
        }
        SholatAction::SetCity(city) => {
            let store = sync_schedule(Some(Some(city)))?;
            let (today, _, _) = current_local_datetime();
            let Some(day) = store.day_for(today) else {
                return Err(DomainError::NotFound(
                    "jadwal hari ini tidak ditemukan untuk kota tersebut.".into(),
                ));
            };
            Ok(render_today_schedule(&store.city_name, today, day))
        }
        SholatAction::SetCityAuto => {
            let store = sync_schedule(Some(None))?;
            let (today, _, _) = current_local_datetime();
            let Some(day) = store.day_for(today) else {
                return Err(DomainError::NotFound(
                    "jadwal hari ini tidak ditemukan setelah deteksi otomatis.".into(),
                ));
            };
            Ok(render_today_schedule(&store.city_name, today, day))
        }
        SholatAction::Arm => {
            let path = store_path()?;
            if let Some(store) = load_store(&path) {
                arm_next_notification(&store, true);
            }
            Ok(String::new())
        }
        SholatAction::Notify => {
            let path = store_path()?;
            let Some(store) = load_store(&path) else {
                return Ok(String::new());
            };
            let (today, hour, minute) = current_local_datetime();
            if let Some(due) =
                find_due_prayer(&store, today, hour, minute, SHOLAT_NOTIFY_TOLERANCE_MINS)
            {
                let dedup_path = runtime_last_notify_path();
                let key = due.dedup_key();
                let already_sent = fs::read_to_string(&dedup_path)
                    .map(|s| s.trim() == key)
                    .unwrap_or(false);
                if !already_sent {
                    let title = format!("{} • {}", due.slot.notify_title(), due.time_dot);
                    send_prayer_notification(&title, &store.city_name);
                    let _ = atomic_write_private(&dedup_path, format!("{key}\n").as_bytes(), 0o600);
                }
            }
            arm_next_notification(&store, true);
            Ok(String::new())
        }
        SholatAction::DailySync => {
            let path = store_path()?;
            let (today, _, _) = current_local_datetime();
            let today_str = today.format_ymd();
            let ssid = active_wifi_ssid();
            if let Some(store) = load_store(&path) {
                if store.synced_date == today_str
                    && (store.city_mode == "manual" || store.wifi_ssid == ssid)
                    && store.day_for(today).is_some()
                {
                    if !notify_timer_is_active() {
                        arm_next_notification(&store, true);
                    }
                    return Ok(String::new());
                }
            }
            match sync_schedule(None) {
                Ok(_) => Ok(String::new()),
                Err(_) => {
                    // Offline fallback: keep local 30-day schedule armed without failing systemd timer.
                    if let Some(store) = load_store(&path) {
                        arm_next_notification(&store, true);
                    }
                    Ok(String::new())
                }
            }
        }
        SholatAction::OnWifiUp => {
            let ssid = active_wifi_ssid();
            if ssid.is_empty() {
                return Ok(String::new());
            }
            let path = store_path()?;
            let (today, _, _) = current_local_datetime();
            let today_str = today.format_ymd();
            if let Some(store) = load_store(&path) {
                let same_wifi = store.wifi_ssid == ssid;
                let fresh_today = store.synced_date == today_str && store.day_for(today).is_some();
                if (same_wifi && fresh_today) || (store.city_mode == "manual" && fresh_today) {
                    if !notify_timer_is_active() {
                        arm_next_notification(&store, true);
                    }
                    return Ok(String::new());
                }
            }
            let _ = sync_schedule(None);
            Ok(String::new())
        }
    }
}
