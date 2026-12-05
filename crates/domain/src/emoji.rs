use std::collections::{BTreeMap, HashMap};

pub const GRID_COLUMNS: usize = 10;
pub const MAX_FAV_SLOTS: usize = 20;

/// Canonical Unicode emoji category order matching rofimoji's `emojis_*.csv` files.
pub const EMOJI_CATEGORIES: &[&str] = &[
    "smileys_emotion",
    "people_body",
    "animals_nature",
    "food_drink",
    "travel_places",
    "activities",
    "objects",
    "symbols",
    "flags",
];

/// Unicode base codepoints supporting single Fitzpatrick skin-tone modifiers.
/// Matches standard Unicode Emoji Modifier Base (hands, gestures, people/body)
/// excluding multi-person symbols (`👪`, `👯`, `🤼`) that reject a single modifier.
pub const SKIN_TONE_BASES: &[char] = &[
    '☝', '⛹', '✊', '✋', '✌', '✍', '🎅', '🏂', '🏃', '🏄', '🏇', '🏊', '🏋', '🏌', '👂', '👃',
    '👆', '👇', '👈', '👉', '👊', '👋', '👌', '👍', '👎', '👏', '👐', '👦', '👧', '👨', '👩', '👫',
    '👬', '👭', '👮', '👰', '👱', '👲', '👳', '👴', '👵', '👶', '👷', '👸', '👼', '💁', '💂', '💃',
    '💅', '💆', '💇', '💏', '💑', '💪', '🕴', '🕵', '🕺', '🖐', '🖕', '🖖', '🙅', '🙆', '🙇', '🙋',
    '🙌', '🙍', '🙎', '🙏', '🚣', '🚴', '🚵', '🚶', '🛀', '🛌', '🤌', '🤏', '🤘', '🤙', '🤚', '🤛',
    '🤜', '🤝', '🤞', '🤟', '🤦', '🤰', '🤱', '🤲', '🤳', '🤴', '🤵', '🤶', '🤷', '🤸', '🤹', '🤽',
    '🤾', '🥷', '🦵', '🦶', '🦸', '🦹', '🦻', '🧍', '🧎', '🧏', '🧑', '🧒', '🧓', '🧔', '🧕', '🧖',
    '🧗', '🧘', '🧙', '🧚', '🧛', '🧜', '🧝', '🫃', '🫄', '🫅', '🫰', '🫱', '🫲', '🫳', '🫴', '🫵',
    '🫶', '🫷', '🫸',
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinTone {
    Neutral,
    Light,
    MediumLight,
    Medium,
    MediumDark,
    Dark,
}

impl SkinTone {
    pub const ALL: [Self; 6] = [
        Self::Neutral,
        Self::Light,
        Self::MediumLight,
        Self::Medium,
        Self::MediumDark,
        Self::Dark,
    ];

    pub fn modifier(self) -> &'static str {
        match self {
            Self::Neutral => "",
            Self::Light => "\u{1F3FB}",
            Self::MediumLight => "\u{1F3FC}",
            Self::Medium => "\u{1F3FD}",
            Self::MediumDark => "\u{1F3FE}",
            Self::Dark => "\u{1F3FF}",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Neutral => "0",
            Self::Light => "1",
            Self::MediumLight => "2",
            Self::Medium => "3",
            Self::MediumDark => "4",
            Self::Dark => "5",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Neutral => 0,
            Self::Light => 1,
            Self::MediumLight => 2,
            Self::Medium => 3,
            Self::MediumDark => 4,
            Self::Dark => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Neutral => "neutral default kuning",
            Self::Light => "light skin cerah putih",
            Self::MediumLight => "medium-light skin kuning langsat",
            Self::Medium => "moderate medium skin sawo matang",
            Self::MediumDark => "dark brown skin coklat gelap",
            Self::Dark => "black dark skin gelap",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim() {
            "0" => Some(Self::Neutral),
            "1" => Some(Self::Light),
            "2" => Some(Self::MediumLight),
            "3" => Some(Self::Medium),
            "4" => Some(Self::MediumDark),
            "5" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn from_modifier_str(s: &str) -> Option<Self> {
        match s {
            "" => Some(Self::Neutral),
            "\u{1F3FB}" => Some(Self::Light),
            "\u{1F3FC}" => Some(Self::MediumLight),
            "\u{1F3FD}" => Some(Self::Medium),
            "\u{1F3FE}" => Some(Self::MediumDark),
            "\u{1F3FF}" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn from_char(c: char) -> Option<Self> {
        match c {
            '\u{1F3FB}' => Some(Self::Light),
            '\u{1F3FC}' => Some(Self::MediumLight),
            '\u{1F3FD}' => Some(Self::Medium),
            '\u{1F3FE}' => Some(Self::MediumDark),
            '\u{1F3FF}' => Some(Self::Dark),
            _ => None,
        }
    }
}

pub fn is_fitzpatrick(c: char) -> bool {
    matches!(c, '\u{1F3FB}'..='\u{1F3FF}')
}

pub fn is_skin_tone_base_char(c: char) -> bool {
    SKIN_TONE_BASES.contains(&c)
}

/// Strip Fitzpatrick modifiers and FE0F variation selectors to produce a stable
/// lookup key matching catalog entries even across tone/VS16 variations.
pub fn canonical_lookup_key(s: &str) -> String {
    s.chars()
        .filter(|&c| !is_fitzpatrick(c) && c != '\u{FE0F}')
        .collect()
}

/// Extract base string (without Fitzpatrick modifier) and the first Fitzpatrick modifier found.
pub fn strip_skin_tone(s: &str) -> (String, Option<SkinTone>) {
    let mut base = String::with_capacity(s.len());
    let mut tone = None;
    for c in s.chars() {
        if let Some(found) = SkinTone::from_char(c) {
            if tone.is_none() {
                tone = Some(found);
            }
        } else {
            base.push(c);
        }
    }
    (base, tone)
}

/// True if `base` supports applying a single Fitzpatrick skin tone cleanly.
pub fn supports_skin_tone(base: &str) -> bool {
    let mut chars = base.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !is_skin_tone_base_char(first) {
        return false;
    }
    let rest: Vec<char> = chars.collect();
    if rest.is_empty() || rest == ['\u{FE0F}'] {
        return true;
    }
    // Single-person ZWJ sequence like 🤷‍♂️, 👨‍💻, 🏋️‍♀️:
    // allow one ZWJ joiner after optional FE0F, as long as the tail does not
    // contain another person/skin-tone base (multi-person family/couple ZWJ).
    let after_vs = if rest.first() == Some(&'\u{FE0F}') {
        &rest[1..]
    } else {
        &rest[..]
    };
    if after_vs.first() != Some(&'\u{200D}') {
        return false;
    }
    !after_vs[1..]
        .iter()
        .any(|&c| is_skin_tone_base_char(c) || c == '❤' || c == '💋')
}

/// Apply `tone` to a canonical catalog `base` emoji.
/// Strips FE0F right after the base codepoint before adding a Fitzpatrick modifier
/// so emojis like `✌️` become `✌🏽` (single glyph) while `Neutral` preserves `✌️`.
pub fn apply_skin_tone(base: &str, tone: SkinTone) -> String {
    if tone == SkinTone::Neutral || !supports_skin_tone(base) {
        return base.to_string();
    }
    let mut chars = base.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(base.len() + 4);
    out.push(first);
    out.push_str(tone.modifier());
    let mut peek = chars.peekable();
    if peek.peek() == Some(&'\u{FE0F}') {
        peek.next();
    }
    for c in peek {
        if !is_fitzpatrick(c) {
            out.push(c);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiEntry {
    pub base: String,
    pub description: String,
    pub category: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmojiState {
    pub counts: BTreeMap<String, u64>,
    pub last_used: BTreeMap<String, u64>,
    pub skin_tones: BTreeMap<String, String>,
}

impl EmojiState {
    pub fn count(&self, base: &str) -> u64 {
        self.counts.get(base).copied().unwrap_or(0)
    }

    pub fn last_used_at(&self, base: &str) -> u64 {
        self.last_used.get(base).copied().unwrap_or(0)
    }

    pub fn saved_skin_tone(&self, base: &str) -> Option<SkinTone> {
        self.skin_tones
            .get(base)
            .and_then(|s| SkinTone::from_modifier_str(s))
    }

    pub fn record_usage(&mut self, base: &str, now_unix: u64) -> u64 {
        let entry = self.counts.entry(base.to_string()).or_insert(0);
        *entry = entry.saturating_add(1);
        self.last_used.insert(base.to_string(), now_unix);
        *entry
    }

    pub fn set_skin_tone(&mut self, base: &str, tone: SkinTone) {
        self.skin_tones
            .insert(base.to_string(), tone.modifier().to_string());
    }

    pub fn render_emoji(&self, base: &str) -> String {
        match self.saved_skin_tone(base) {
            Some(tone) => apply_skin_tone(base, tone),
            None => base.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSection {
    Fav,
    Spacer,
    Catalog,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridRow {
    pub index: usize,
    pub section: GridSection,
    pub base: String,
    pub rendered: String,
    pub meta: String,
}

/// Build the two-section grid layout:
/// 1. Top `Fav` block: up to `max_favs` most frequently used emojis (sorted by
///    count desc, last_used desc, canonical catalog order asc), padded with
///    invisible nonselectable `Spacer` cells to a full multiple of `columns`.
/// 2. Full `Catalog` block below: every emoji in canonical order, intentionally
///    keeping duplicates of entries already present in `Fav`.
pub fn build_grid_rows(
    catalog: &[EmojiEntry],
    state: &EmojiState,
    max_favs: usize,
    columns: usize,
) -> Vec<GridRow> {
    let mut rows = Vec::with_capacity(catalog.len() + max_favs + columns);

    let mut fav_candidates: Vec<(usize, &EmojiEntry, u64, u64)> = catalog
        .iter()
        .enumerate()
        .filter_map(|(cat_idx, entry)| {
            let cnt = state.count(&entry.base);
            if cnt > 0 {
                Some((cat_idx, entry, cnt, state.last_used_at(&entry.base)))
            } else {
                None
            }
        })
        .collect();

    fav_candidates.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.0.cmp(&b.0))
    });
    fav_candidates.truncate(max_favs);

    for (_, entry, _, _) in &fav_candidates {
        let index = rows.len();
        let rendered = state.render_emoji(&entry.base);
        let meta = format!("fav favorit sering {} {}", entry.description, entry.category);
        rows.push(GridRow {
            index,
            section: GridSection::Fav,
            base: entry.base.clone(),
            rendered,
            meta,
        });
    }

    if columns > 0 && !fav_candidates.is_empty() {
        let rem = fav_candidates.len() % columns;
        if rem != 0 {
            for _ in 0..(columns - rem) {
                let index = rows.len();
                rows.push(GridRow {
                    index,
                    section: GridSection::Spacer,
                    base: String::new(),
                    rendered: String::new(),
                    meta: String::new(),
                });
            }
        }
    }

    for entry in catalog {
        let index = rows.len();
        let rendered = state.render_emoji(&entry.base);
        let meta = format!("{} {}", entry.description, entry.category);
        rows.push(GridRow {
            index,
            section: GridSection::Catalog,
            base: entry.base.clone(),
            rendered,
            meta,
        });
    }

    rows
}

/// Update the rendered glyph for `base` across every matching row in an already
/// frozen session snapshot (both Fav and Catalog) without altering row positions.
pub fn update_rows_skin_tone(rows: &mut [GridRow], base: &str, tone: SkinTone) {
    let rendered = apply_skin_tone(base, tone);
    for row in rows.iter_mut() {
        if row.section != GridSection::Spacer && row.base == base {
            row.rendered = rendered.clone();
        }
    }
}

/// Parse one line from rofimoji's `emojis_*.csv` into `(emoji, clean_description)`.
pub fn parse_rofimoji_csv_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim().trim_start_matches('\u{FEFF}');
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let emoji = parts.next()?.trim();
    let desc_raw = parts.next().unwrap_or("").trim();
    if emoji.is_empty() {
        return None;
    }
    let clean_desc = sanitize_meta(desc_raw);
    Some((emoji.to_string(), clean_desc))
}

pub fn sanitize_meta(raw: &str) -> String {
    let no_tags = raw
        .replace("<small>", " ")
        .replace("</small>", " ")
        .replace(['\0', '\x1f', '\t', '\r', '\n'], " ");
    no_tags.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Seed an `EmojiState` from legacy rofimoji `frecency` lines (`<count> <emoji>`).
/// Preserves counts and infers saved skin tone when an entry already carries one.
pub fn merge_frecency_lines(
    state: &mut EmojiState,
    frecency_text: &str,
    lookup_by_key: &HashMap<String, String>,
) {
    for raw in frecency_text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let Some(cnt_str) = parts.next() else {
            continue;
        };
        let Some(emoji_raw) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Ok(cnt) = cnt_str.parse::<u64>() else {
            continue;
        };
        if cnt == 0 {
            continue;
        }
        let (_, maybe_tone) = strip_skin_tone(emoji_raw);
        let key = canonical_lookup_key(emoji_raw);
        let base = lookup_by_key
            .get(&key)
            .cloned()
            .unwrap_or_else(|| strip_skin_tone(emoji_raw).0);
        let entry = state.counts.entry(base.clone()).or_insert(0);
        *entry = (*entry).max(cnt);
        if let Some(tone) = maybe_tone {
            if supports_skin_tone(&base) && !state.skin_tones.contains_key(&base) {
                state.set_skin_tone(&base, tone);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_catalog() -> Vec<EmojiEntry> {
        vec![
            EmojiEntry {
                base: "😀".into(),
                description: "grinning face".into(),
                category: "smileys_emotion".into(),
            },
            EmojiEntry {
                base: "😭".into(),
                description: "loudly crying face".into(),
                category: "smileys_emotion".into(),
            },
            EmojiEntry {
                base: "👍".into(),
                description: "thumbs up hand".into(),
                category: "people_body".into(),
            },
            EmojiEntry {
                base: "✌️".into(),
                description: "victory hand".into(),
                category: "people_body".into(),
            },
            EmojiEntry {
                base: "🤷‍♂️".into(),
                description: "man shrugging".into(),
                category: "people_body".into(),
            },
        ]
    }

    #[test]
    fn skin_tone_application_handles_vs16_and_zwj() {
        assert!(supports_skin_tone("👍"));
        assert!(supports_skin_tone("✌️"));
        assert!(supports_skin_tone("🤷‍♂️"));
        assert!(!supports_skin_tone("😀"));
        assert!(!supports_skin_tone("👨‍👩‍👧"));

        assert_eq!(apply_skin_tone("👍", SkinTone::Medium), "👍🏽");
        assert_eq!(apply_skin_tone("✌️", SkinTone::Medium), "✌🏽");
        assert_eq!(apply_skin_tone("✌️", SkinTone::Neutral), "✌️");
        assert_eq!(apply_skin_tone("🤷‍♂️", SkinTone::Light), "🤷🏻‍♂️");
    }

    #[test]
    fn grid_duplicates_favorites_and_pads_to_column_boundary() {
        let catalog = sample_catalog();
        let mut state = EmojiState::default();
        state.counts.insert("👍".into(), 10);
        state.counts.insert("😭".into(), 25);
        state.set_skin_tone("👍", SkinTone::MediumLight);

        let rows = build_grid_rows(&catalog, &state, 20, 10);
        // 2 favs + 8 spacers = 10, followed by all 5 catalog entries = 15 total
        assert_eq!(rows.len(), 15);
        assert_eq!(rows[0].section, GridSection::Fav);
        assert_eq!(rows[0].base, "😭");
        assert_eq!(rows[1].section, GridSection::Fav);
        assert_eq!(rows[1].base, "👍");
        assert_eq!(rows[1].rendered, "👍🏼");
        for spacer in &rows[2..10] {
            assert_eq!(spacer.section, GridSection::Spacer);
        }
        // Catalog starts cleanly at column 1 (index 10) and STILL includes 😭 and 👍🏼
        assert_eq!(rows[10].section, GridSection::Catalog);
        assert_eq!(rows[10].base, "😀");
        assert_eq!(rows[11].base, "😭");
        assert_eq!(rows[12].base, "👍");
        assert_eq!(rows[12].rendered, "👍🏼");
    }

    #[test]
    fn in_place_skin_tone_update_preserves_positions() {
        let catalog = sample_catalog();
        let mut state = EmojiState::default();
        state.counts.insert("✌️".into(), 5);
        let mut rows = build_grid_rows(&catalog, &state, 20, 10);
        assert_eq!(rows[0].rendered, "✌️");
        assert_eq!(rows[13].rendered, "✌️");

        update_rows_skin_tone(&mut rows, "✌️", SkinTone::Dark);
        assert_eq!(rows[0].rendered, "✌🏿");
        assert_eq!(rows[13].rendered, "✌🏿");
        assert_eq!(rows[0].index, 0);
        assert_eq!(rows[13].index, 13);
    }

    #[test]
    fn frecency_migration_imports_counts_and_skin_tones() {
        let catalog = sample_catalog();
        let lookup: HashMap<String, String> = catalog
            .iter()
            .map(|e| (canonical_lookup_key(&e.base), e.base.clone()))
            .collect();
        let mut state = EmojiState::default();
        merge_frecency_lines(&mut state, "43 😭\n7 ✌🏽\n", &lookup);
        assert_eq!(state.count("😭"), 43);
        assert_eq!(state.count("✌️"), 7);
        assert_eq!(state.saved_skin_tone("✌️"), Some(SkinTone::Medium));
    }

    #[test]
    fn csv_parser_strips_small_tags() {
        let parsed = parse_rofimoji_csv_line("👍 thumbs up <small>(+1, hand, thumb)</small>");
        assert_eq!(
            parsed,
            Some(("👍".into(), "thumbs up (+1, hand, thumb)".into()))
        );
    }
}
