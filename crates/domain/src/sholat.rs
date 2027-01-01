use std::collections::BTreeMap;

use crate::{DomainError, DomainResult};

pub const SHOLAT_WINDOW_DAYS: i64 = 30;
pub const SHOLAT_NOTIFY_TOLERANCE_MINS: i32 = 5;

pub const SHOLAT_HELP: &str = "\
jadwal sholat
jadwal sholat sync
jadwal sholat kota \"NAMA KOTA\"
jadwal sholat kota auto
Menampilkan jadwal sholat hari ini dari data resmi Kemenag RI (tersimpan 30 hari ke depan).
Sync otomatis 1x sehari & saat pindah Wi-Fi baru; notifikasi 1x tepat di setiap jam tanpa daemon.\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SholatAction {
    Show,
    Sync,
    SetCity(String),
    SetCityAuto,
    Notify,
    Arm,
    DailySync,
    OnWifiUp,
    Help,
}

pub fn parse_jadwal_args(args: &[String]) -> DomainResult<SholatAction> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(SholatAction::Help);
    };
    let rest = match first {
        "-h" | "--help" | "help" => return Ok(SholatAction::Help),
        "sholat" => &args[1..],
        other => {
            return Err(DomainError::InvalidArgument(format!(
                "jadwal: subperintah tidak dikenal `{other}` (gunakan `jadwal sholat`)"
            )));
        }
    };

    let Some(sub) = rest.first().map(String::as_str) else {
        return Ok(SholatAction::Show);
    };
    match sub {
        "-h" | "--help" | "help" => Ok(SholatAction::Help),
        "sync" | "update" => {
            if rest.len() > 1 {
                return Err(DomainError::InvalidArgument(
                    "Usage: jadwal sholat sync".into(),
                ));
            }
            Ok(SholatAction::Sync)
        }
        "kota" | "lokasi" => {
            if rest.len() < 2 {
                return Err(DomainError::InvalidArgument(
                    "Usage: jadwal sholat kota \"NAMA KOTA\" | auto".into(),
                ));
            }
            let joined = rest[1..].join(" ").trim().to_string();
            if joined.is_empty() {
                return Err(DomainError::InvalidArgument(
                    "Usage: jadwal sholat kota \"NAMA KOTA\" | auto".into(),
                ));
            }
            if joined.eq_ignore_ascii_case("auto") {
                Ok(SholatAction::SetCityAuto)
            } else {
                Ok(SholatAction::SetCity(joined))
            }
        }
        "notify" => Ok(SholatAction::Notify),
        "arm" => Ok(SholatAction::Arm),
        "daily-sync" => Ok(SholatAction::DailySync),
        "on-wifi-up" => Ok(SholatAction::OnWifiUp),
        other => Err(DomainError::InvalidArgument(format!(
            "jadwal sholat: subperintah tidak dikenal `{other}` (gunakan sync, kota, atau help)"
        ))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CivilDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CivilDate {
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if !(1..=12).contains(&month) {
            return None;
        }
        let max_d = days_in_month(year, month);
        if day == 0 || day > max_d {
            return None;
        }
        Some(Self { year, month, day })
    }

    pub fn parse_ymd(raw: &str) -> Option<Self> {
        let mut parts = raw.trim().split('-');
        let y = parts.next()?.parse::<i32>().ok()?;
        let m = parts.next()?.parse::<u8>().ok()?;
        let d = parts.next()?.parse::<u8>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Self::new(y, m, d)
    }

    pub fn format_ymd(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn format_ym(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    pub fn format_dmy(self) -> String {
        format!("{:02}/{:02}/{:04}", self.day, self.month, self.year)
    }

    /// Howard Hinnant civil-from-days algorithm (exact proleptic Gregorian calendar).
    pub fn from_days_since_epoch(z: i64) -> Self {
        let z = z + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Self {
            year,
            month: m as u8,
            day: d as u8,
        }
    }

    pub fn days_since_epoch(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = (y - era * 400) as u64;
        let m = self.month as u64;
        let d = self.day as u64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe as i64 - 719_468
    }

    pub fn add_days(self, delta: i64) -> Self {
        Self::from_days_since_epoch(self.days_since_epoch() + delta)
    }

    pub fn next_month(self) -> (i32, u8) {
        if self.month == 12 {
            (self.year + 1, 1)
        } else {
            (self.year, self.month + 1)
        }
    }
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrayerSlot {
    Subuh,
    Terbit,
    Zuhur,
    Ashar,
    Maghrib,
    Isya,
}

impl PrayerSlot {
    pub const ALL: &'static [PrayerSlot] = &[
        PrayerSlot::Subuh,
        PrayerSlot::Terbit,
        PrayerSlot::Zuhur,
        PrayerSlot::Ashar,
        PrayerSlot::Maghrib,
        PrayerSlot::Isya,
    ];

    pub fn cli_label(self) -> &'static str {
        match self {
            Self::Subuh => "subuh",
            Self::Terbit => "terbit",
            Self::Zuhur => "zuhur",
            Self::Ashar => "ashar",
            Self::Maghrib => "maghrib",
            Self::Isya => "isya",
        }
    }

    pub fn notify_title(self) -> &'static str {
        match self {
            Self::Subuh => "Subuh",
            Self::Terbit => "Terbit",
            Self::Zuhur => "Zuhur",
            Self::Ashar => "Ashar",
            Self::Maghrib => "Maghrib",
            Self::Isya => "Isya",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrayerDay {
    pub subuh: String,
    pub terbit: String,
    pub zuhur: String,
    pub ashar: String,
    pub maghrib: String,
    pub isya: String,
}

impl PrayerDay {
    pub fn time_for(&self, slot: PrayerSlot) -> &str {
        match slot {
            PrayerSlot::Subuh => &self.subuh,
            PrayerSlot::Terbit => &self.terbit,
            PrayerSlot::Zuhur => &self.zuhur,
            PrayerSlot::Ashar => &self.ashar,
            PrayerSlot::Maghrib => &self.maghrib,
            PrayerSlot::Isya => &self.isya,
        }
    }
}

/// Normalize `"04:14"` or `"04.14"` (with optional trailing timezone text) into `"04.14"`.
pub fn normalize_hhmm(raw: &str) -> Option<String> {
    let token = raw.trim().split_whitespace().next()?;
    let (h, m) = token.split_once(':').or_else(|| token.split_once('.'))?;
    let hour = h.parse::<u8>().ok()?;
    let min = m.parse::<u8>().ok()?;
    if hour > 23 || min > 59 {
        return None;
    }
    Some(format!("{hour:02}.{min:02}"))
}

pub fn parse_hhmm_minutes(hhmm: &str) -> Option<(u8, u8, i32)> {
    let (h, m) = hhmm
        .trim()
        .split_once('.')
        .or_else(|| hhmm.trim().split_once(':'))?;
    let hour = h.parse::<u8>().ok()?;
    let min = m.parse::<u8>().ok()?;
    if hour > 23 || min > 59 {
        return None;
    }
    Some((hour, min, i32::from(hour) * 60 + i32::from(min)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SholatStore {
    pub source: String,
    pub city_mode: String,
    pub city_query: String,
    pub city_id: String,
    pub city_name: String,
    pub province: String,
    pub wifi_ssid: String,
    pub synced_date: String,
    pub days: BTreeMap<String, PrayerDay>,
}

impl SholatStore {
    pub fn day_for(&self, date: CivilDate) -> Option<&PrayerDay> {
        self.days.get(&date.format_ymd())
    }

    pub fn retain_window(&mut self, today: CivilDate, window_days: i64) {
        let start = today.format_ymd();
        let end = today.add_days(window_days).format_ymd();
        self.days.retain(|k, _| k >= &start && k <= &end);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledPrayer {
    pub date: CivilDate,
    pub slot: PrayerSlot,
    pub time_dot: String,
    pub hour: u8,
    pub minute: u8,
}

impl ScheduledPrayer {
    pub fn on_calendar(&self) -> String {
        format!(
            "{} {:02}:{:02}:00",
            self.date.format_ymd(),
            self.hour,
            self.minute
        )
    }

    pub fn dedup_key(&self) -> String {
        format!("{}:{}", self.date.format_ymd(), self.slot.cli_label())
    }
}

/// Find the next prayer slot strictly after (or at, when `strictly_after == false`) `now_date` + `now_hhmm`.
pub fn find_next_prayer(
    store: &SholatStore,
    now_date: CivilDate,
    now_hour: u8,
    now_minute: u8,
    strictly_after: bool,
) -> Option<ScheduledPrayer> {
    let now_total = i32::from(now_hour) * 60 + i32::from(now_minute);
    let today_key = now_date.format_ymd();

    for (date_key, day) in store.days.range(today_key.clone()..) {
        let Some(date) = CivilDate::parse_ymd(date_key) else {
            continue;
        };
        for &slot in PrayerSlot::ALL {
            let Some((h, m, total)) = parse_hhmm_minutes(day.time_for(slot)) else {
                continue;
            };
            let is_future = if date > now_date {
                true
            } else if strictly_after {
                total > now_total
            } else {
                total >= now_total
            };
            if is_future {
                return Some(ScheduledPrayer {
                    date,
                    slot,
                    time_dot: format!("{h:02}.{m:02}"),
                    hour: h,
                    minute: m,
                });
            }
        }
    }
    None
}

/// Find a prayer slot due right now (within `[now - tolerance_mins, now + 1]` minutes).
/// Prevents stale notifications after waking from suspend hours later.
pub fn find_due_prayer(
    store: &SholatStore,
    now_date: CivilDate,
    now_hour: u8,
    now_minute: u8,
    tolerance_mins: i32,
) -> Option<ScheduledPrayer> {
    let day = store.day_for(now_date)?;
    let now_total = i32::from(now_hour) * 60 + i32::from(now_minute);
    let mut best: Option<(i32, ScheduledPrayer)> = None;

    for &slot in PrayerSlot::ALL {
        let Some((h, m, total)) = parse_hhmm_minutes(day.time_for(slot)) else {
            continue;
        };
        let elapsed = now_total - total;
        if (-1..=tolerance_mins).contains(&elapsed) {
            let score = elapsed.abs();
            let candidate = ScheduledPrayer {
                date: now_date,
                slot,
                time_dot: format!("{h:02}.{m:02}"),
                hour: h,
                minute: m,
            };
            if best.as_ref().is_none_or(|(s, _)| score < *s) {
                best = Some((score, candidate));
            }
        }
    }
    best.map(|(_, p)| p)
}

pub fn render_today_schedule(city_name: &str, date: CivilDate, day: &PrayerDay) -> String {
    let mut out = String::new();
    out.push_str(&format!("{city_name} • {}\n", date.format_dmy()));
    for &slot in PrayerSlot::ALL {
        out.push_str(&format!("{:<8}{}\n", slot.cli_label(), day.time_for(slot)));
    }
    out
}

pub fn title_case_kemenag_location(raw: &str) -> String {
    raw.split_whitespace()
        .map(|word| {
            let upper = word.to_ascii_uppercase();
            match upper.as_str() {
                "DKI" | "DIY" | "D.I." | "RI" => upper,
                _ => {
                    let mut chars = word.chars();
                    match chars.next() {
                        None => String::new(),
                        Some(first) => {
                            let mut s = first.to_uppercase().to_string();
                            s.push_str(&chars.as_str().to_lowercase());
                            s
                        }
                    }
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Generate ordered Kemenag search keywords from IP geolocation `(city, region)`.
pub fn normalize_ip_city_candidates(city: &str, region: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut push_unique = |s: String| {
        let trimmed = s.trim().to_string();
        if !trimmed.is_empty() && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(&trimmed)) {
            out.push(trimmed);
        }
    };

    let c = city.trim();
    if !c.is_empty() {
        let lower = c.to_ascii_lowercase();
        if lower.contains("jakarta") {
            push_unique("Jakarta".into());
        } else if lower.contains("yogyakarta") || lower.contains("jogja") {
            push_unique("Yogyakarta".into());
        } else if lower.contains("denpasar") {
            push_unique("Denpasar".into());
        } else {
            let stripped = lower
                .replace("regency", "")
                .replace("city", "")
                .replace("kabupaten", "")
                .replace("kota", "");
            push_unique(c.to_string());
            push_unique(stripped);
        }
    }

    let r = region.trim();
    if !r.is_empty() {
        let rl = r.to_ascii_lowercase();
        if rl.contains("jakarta") {
            push_unique("Jakarta".into());
        } else if rl.contains("yogyakarta") {
            push_unique("Yogyakarta".into());
        } else if rl.contains("west java") || rl.contains("jawa barat") {
            push_unique("Bandung".into());
        } else if rl.contains("central java") || rl.contains("jawa tengah") {
            push_unique("Semarang".into());
        } else if rl.contains("east java") || rl.contains("jawa timur") {
            push_unique("Surabaya".into());
        } else if rl.contains("bali") {
            push_unique("Denpasar".into());
        } else if !rl.eq("java") {
            push_unique(r.to_string());
        }
    }
    out
}

/// Select the best `(id, lokasi)` candidate returned by Kemenag/MyQuran search.
pub fn select_best_kabkota(
    query: &str,
    candidates: &[(String, String)],
) -> Option<(String, String)> {
    if candidates.is_empty() {
        return None;
    }
    let q = query.trim().to_ascii_uppercase();
    let wants_kab = q.starts_with("KAB") || q.contains("KABUPATEN");
    let wants_kota = q.starts_with("KOTA");
    let core = q
        .trim_start_matches("KABUPATEN ")
        .trim_start_matches("KAB. ")
        .trim_start_matches("KAB ")
        .trim_start_matches("KOTA ")
        .trim();

    let mut best: Option<(i32, &(String, String))> = None;
    for cand in candidates {
        let loc = cand.1.trim().to_ascii_uppercase();
        let loc_core = loc
            .trim_start_matches("KAB. ")
            .trim_start_matches("KAB ")
            .trim_start_matches("KOTA ")
            .trim();
        let is_kota = loc.starts_with("KOTA ");
        let is_kab = loc.starts_with("KAB");

        let mut score = 0;
        if loc == q {
            score += 1000;
        }
        if loc_core == core {
            score += 500;
        } else if loc_core.starts_with(core) {
            score += 200;
        } else if loc_core.contains(core) {
            score += 100;
        }

        if wants_kab && is_kab {
            score += 150;
        } else if wants_kota && is_kota {
            score += 150;
        } else if !wants_kab && is_kota {
            score += 50;
        }

        // Prefer shorter exact match when scores tie (e.g., "KAB. BANDUNG" over "KAB. BANDUNG BARAT").
        score -= (loc.len() as i32).min(40);

        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, cand));
        }
    }
    best.map(|(_, c)| c.clone())
}
