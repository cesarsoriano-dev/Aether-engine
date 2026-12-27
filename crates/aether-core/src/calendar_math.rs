use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use aether_protocol::{
    CalendarEventItem, EventAccentTag, QuickNoteItem, QuickNoteKind, QuickNoteState,
};
use serde::{Deserialize, Serialize};

use crate::notes_ics::{IcsCalendarEvent, ics_events_to_calendar_items, load_local_ics_events};

pub const CALENDAR_MIN_YEAR: i32 = 1900;
pub const CALENDAR_MAX_YEAR: i32 = 2100;
pub const MAX_ICS_IPC_EVENTS: usize = 128;
pub const ICS_EVENT_ID_BASE: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalendarWeekStart {
    #[default]
    Monday,
    Sunday,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarGridCell {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub iso_date: String,
    pub in_current_month: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgendaEntrySource {
    Event,
    Task,
    Note,
    Ics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgendaEntry {
    pub id: u64,
    pub source: AgendaEntrySource,
    pub date: String,
    pub time: Option<String>,
    pub title: String,
    pub done: bool,
    pub accent_tag: EventAccentTag,
    pub tags: Vec<String>,
}

#[must_use]
pub const fn clamp_calendar_year(year: i32) -> i32 {
    if year < CALENDAR_MIN_YEAR {
        CALENDAR_MIN_YEAR
    } else if year > CALENDAR_MAX_YEAR {
        CALENDAR_MAX_YEAR
    } else {
        year
    }
}

#[must_use]
pub const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

#[must_use]
pub const fn days_in_month(year: i32, month: u8) -> u8 {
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

#[must_use]
pub fn iso_weekday(year: i32, month: u8, day: u8) -> Option<u8> {
    if !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    if day == 0 || day > max_day {
        return None;
    }
    let days = days_from_civil(year, u32::from(month), u32::from(day));
    let zero_based_mon = (days + 3).rem_euclid(7);
    u8::try_from(zero_based_mon + 1).ok()
}

#[must_use]
pub const fn decade_bounds(year: i32) -> (i32, i32) {
    let clamped = clamp_calendar_year(year);
    let start = (clamped / 10) * 10;
    let end = if start + 9 > CALENDAR_MAX_YEAR {
        CALENDAR_MAX_YEAR
    } else {
        start + 9
    };
    (start, end)
}

#[must_use]
pub fn normalize_iso_date(year: i32, month: u8, day: u8) -> Option<String> {
    if !(CALENDAR_MIN_YEAR..=CALENDAR_MAX_YEAR).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    if day == 0 || day > max_day {
        return None;
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

#[must_use]
pub fn parse_iso_date(raw: &str) -> Option<(i32, u8, u8)> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let year: i32 = trimmed.get(0..4)?.parse().ok()?;
    let month: u8 = trimmed.get(5..7)?.parse().ok()?;
    let day: u8 = trimmed.get(8..10)?.parse().ok()?;
    if !(CALENDAR_MIN_YEAR..=CALENDAR_MAX_YEAR).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    if day == 0 || day > max_day {
        return None;
    }
    Some((year, month, day))
}

#[must_use]
pub fn shift_year_month(year: i32, month: u8, delta_months: i32) -> (i32, u8) {
    let safe_month = i32::from(month.clamp(1, 12)) - 1;
    let total = clamp_calendar_year(year) * 12 + safe_month + delta_months;
    let min_total = CALENDAR_MIN_YEAR * 12;
    let max_total = CALENDAR_MAX_YEAR * 12 + 11;
    let clamped = total.clamp(min_total, max_total);
    let next_year = clamped.div_euclid(12);
    let next_month = u8::try_from(clamped.rem_euclid(12) + 1).unwrap_or(1);
    (next_year, next_month)
}

#[must_use]
pub fn build_month_grid(
    year: i32,
    month: u8,
    week_start: CalendarWeekStart,
) -> Vec<CalendarGridCell> {
    let safe_year = clamp_calendar_year(year);
    let safe_month = month.clamp(1, 12);
    let first_iso = iso_weekday(safe_year, safe_month, 1).unwrap_or(1);
    let lead_days = match week_start {
        CalendarWeekStart::Monday => usize::from(first_iso.saturating_sub(1)),
        CalendarWeekStart::Sunday => usize::from(first_iso % 7),
    };

    let (prev_year, prev_month) = previous_month_unclamped(safe_year, safe_month);
    let prev_month_days = days_in_month(prev_year, prev_month);
    let cur_month_days = days_in_month(safe_year, safe_month);
    let (next_year, next_month) = next_month_unclamped(safe_year, safe_month);

    let mut cells = Vec::with_capacity(42);
    for idx in 0..lead_days {
        let offset = u8::try_from(lead_days.saturating_sub(idx)).unwrap_or(1);
        let day = prev_month_days.saturating_sub(offset).saturating_add(1);
        cells.push(CalendarGridCell {
            year: prev_year,
            month: prev_month,
            day,
            iso_date: format!("{prev_year:04}-{prev_month:02}-{day:02}"),
            in_current_month: false,
        });
    }
    for day in 1..=cur_month_days {
        cells.push(CalendarGridCell {
            year: safe_year,
            month: safe_month,
            day,
            iso_date: format!("{safe_year:04}-{safe_month:02}-{day:02}"),
            in_current_month: true,
        });
    }
    let mut trail_day = 1u8;
    while cells.len() < 42 {
        cells.push(CalendarGridCell {
            year: next_year,
            month: next_month,
            day: trail_day,
            iso_date: format!("{next_year:04}-{next_month:02}-{trail_day:02}"),
            in_current_month: false,
        });
        trail_day = trail_day.saturating_add(1);
    }
    cells
}

#[must_use]
pub fn extract_hashtags(text: &str) -> Vec<String> {
    let mut tags = BTreeSet::new();
    for token in text.split_whitespace() {
        if let Some(rest) = token.strip_prefix('#') {
            let clean: String = rest
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '-')
                .collect::<String>()
                .to_ascii_lowercase();
            if !clean.is_empty() {
                tags.insert(format!("#{clean}"));
            }
        }
    }
    tags.into_iter().collect()
}

#[must_use]
pub fn index_agenda_by_date(
    events: &[CalendarEventItem],
    notes: &[QuickNoteItem],
    ics_events: &[IcsCalendarEvent],
) -> BTreeMap<String, Vec<AgendaEntry>> {
    let mut by_date: BTreeMap<String, Vec<AgendaEntry>> = BTreeMap::new();

    for ev in events {
        let date = ev.date.as_str().to_owned();
        let tags = extract_hashtags(ev.title.as_str());
        by_date.entry(date.clone()).or_default().push(AgendaEntry {
            id: ev.id,
            source: AgendaEntrySource::Event,
            date,
            time: ev.time.clone(),
            title: ev.title.as_str().to_owned(),
            done: ev.done,
            accent_tag: ev.accent_tag,
            tags,
        });
    }

    for (idx, ics) in ics_events.iter().enumerate() {
        if parse_iso_date(&ics.date).is_none() {
            continue;
        }
        let mut combined = ics.summary.clone();
        if let Some(desc) = &ics.description {
            combined.push(' ');
            combined.push_str(desc);
        }
        let tags = extract_hashtags(&combined);
        let synthetic_id = ICS_EVENT_ID_BASE.saturating_add(u64::try_from(idx).unwrap_or(0));
        by_date
            .entry(ics.date.clone())
            .or_default()
            .push(AgendaEntry {
                id: synthetic_id,
                source: AgendaEntrySource::Ics,
                date: ics.date.clone(),
                time: ics.time.clone(),
                title: ics.summary.clone(),
                done: ics.completed,
                accent_tag: EventAccentTag::Secondary,
                tags,
            });
    }

    for note in notes {
        let Some(date) = &note.date else {
            continue;
        };
        let mut combined = note.text.as_str().to_owned();
        if !note.body.is_empty() {
            combined.push(' ');
            combined.push_str(&note.body);
        }
        let tags = extract_hashtags(&combined);
        let source = match note.kind {
            QuickNoteKind::Task => AgendaEntrySource::Task,
            QuickNoteKind::Note => AgendaEntrySource::Note,
        };
        by_date
            .entry(date.as_str().to_owned())
            .or_default()
            .push(AgendaEntry {
                id: note.id,
                source,
                date: date.as_str().to_owned(),
                time: None,
                title: note.text.as_str().to_owned(),
                done: note.state == QuickNoteState::Completed,
                accent_tag: EventAccentTag::Tertiary,
                tags,
            });
    }

    for entries in by_date.values_mut() {
        entries.sort_by(|a, b| {
            source_sort_rank(a.source)
                .cmp(&source_sort_rank(b.source))
                .then_with(|| a.time.is_none().cmp(&b.time.is_none()))
                .then_with(|| a.time.cmp(&b.time))
                .then_with(|| a.title.cmp(&b.title))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    by_date
}

#[must_use]
pub fn filter_agenda_entries<'a>(
    entries: &'a [AgendaEntry],
    tag_filter: Option<&str>,
) -> Vec<&'a AgendaEntry> {
    let Some(raw_filter) = tag_filter.map(str::trim).filter(|s| !s.is_empty()) else {
        return entries.iter().collect();
    };
    let lower = raw_filter.to_ascii_lowercase();
    entries
        .iter()
        .filter(|entry| match lower.as_str() {
            "event" | "events" => entry.source == AgendaEntrySource::Event,
            "task" | "tasks" => {
                entry.source == AgendaEntrySource::Task || entry.source == AgendaEntrySource::Note
            }
            "ics" => entry.source == AgendaEntrySource::Ics,
            other => {
                let needle = if other.starts_with('#') {
                    other.to_owned()
                } else {
                    format!("#{other}")
                };
                entry.tags.iter().any(|t| t == &needle)
            }
        })
        .collect()
}

#[must_use]
pub fn load_local_ics_calendar_items(config_home: &Path) -> Vec<CalendarEventItem> {
    let dir = config_home.join("aether").join("calendars");
    let Ok(raw_events) = load_local_ics_events(&dir) else {
        return Vec::new();
    };
    let mut items = ics_events_to_calendar_items(&raw_events, ICS_EVENT_ID_BASE);
    for item in &mut items {
        item.accent_tag = EventAccentTag::Secondary;
    }
    items.truncate(MAX_ICS_IPC_EVENTS);
    items
}

const fn source_sort_rank(source: AgendaEntrySource) -> u8 {
    match source {
        AgendaEntrySource::Event => 0,
        AgendaEntrySource::Ics => 1,
        AgendaEntrySource::Task => 2,
        AgendaEntrySource::Note => 3,
    }
}

const fn previous_month_unclamped(year: i32, month: u8) -> (i32, u8) {
    if month <= 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

const fn next_month_unclamped(year: i32, month: u8) -> (i32, u8) {
    if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

const fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = (year as i64) - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

#[cfg(test)]
mod tests {
    use aether_protocol::{IsoDateString, QuickNoteText};

    use super::*;

    #[test]
    fn leap_year_handles_century_exceptions_and_standard_rules() {
        assert!(!is_leap_year(1900));
        assert!(is_leap_year(2000));
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(2026));
        assert!(!is_leap_year(2100));
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2100, 2), 28);
    }

    #[test]
    fn clamps_years_and_computes_decade_bounds() {
        assert_eq!(clamp_calendar_year(1850), 1900);
        assert_eq!(clamp_calendar_year(2026), 2026);
        assert_eq!(clamp_calendar_year(2500), 2100);
        assert_eq!(decade_bounds(2026), (2020, 2029));
        assert_eq!(decade_bounds(1900), (1900, 1909));
        assert_eq!(decade_bounds(2100), (2100, 2100));
        assert_eq!(shift_year_month(1900, 1, -1), (1900, 1));
        assert_eq!(shift_year_month(2100, 12, 1), (2100, 12));
        assert_eq!(shift_year_month(2026, 12, 1), (2027, 1));
    }

    #[test]
    fn computes_exact_iso_weekdays_and_validates_dates() {
        assert_eq!(iso_weekday(1900, 1, 1), Some(1));
        assert_eq!(iso_weekday(2000, 2, 29), Some(2));
        assert_eq!(iso_weekday(2026, 12, 26), Some(6));
        assert_eq!(iso_weekday(2100, 12, 31), Some(5));
        assert_eq!(iso_weekday(1900, 2, 29), None);
        assert_eq!(
            normalize_iso_date(2000, 2, 29).as_deref(),
            Some("2000-02-29")
        );
        assert_eq!(normalize_iso_date(2100, 2, 29), None);
        assert_eq!(parse_iso_date("2026-12-26"), Some((2026, 12, 26)));
        assert_eq!(parse_iso_date("1900-02-29"), None);
    }

    #[test]
    fn builds_42_cell_monday_first_month_grid_with_adjacent_days() {
        let grid = build_month_grid(2026, 12, CalendarWeekStart::Monday);
        assert_eq!(grid.len(), 42);
        assert!(!grid[0].in_current_month);
        assert_eq!(grid[0].iso_date, "2026-11-30");
        assert!(grid[1].in_current_month);
        assert_eq!(grid[1].iso_date, "2026-12-01");
        assert!(grid[31].in_current_month);
        assert_eq!(grid[31].iso_date, "2026-12-31");
        assert!(!grid[32].in_current_month);
        assert_eq!(grid[32].iso_date, "2027-01-01");
    }

    #[test]
    fn indexes_and_filters_events_notes_and_ics_by_date_and_tag()
    -> Result<(), Box<dyn std::error::Error>> {
        let events = vec![CalendarEventItem {
            id: 1,
            date: IsoDateString::new("2026-12-26")?,
            time: Some("10:00".to_owned()),
            title: QuickNoteText::new("Release Review #dev")?,
            done: false,
            accent_tag: EventAccentTag::Primary,
        }];
        let notes = vec![
            QuickNoteItem {
                id: 2,
                text: QuickNoteText::new("Buy coffee #personal")?,
                state: QuickNoteState::Open,
                body: String::new(),
                kind: QuickNoteKind::Task,
                date: Some(IsoDateString::new("2026-12-26")?),
                pinned: false,
                updated_at: 10,
            },
            QuickNoteItem {
                id: 3,
                text: QuickNoteText::new("Undated scratchpad")?,
                state: QuickNoteState::Open,
                body: String::new(),
                kind: QuickNoteKind::Note,
                date: None,
                pinned: false,
                updated_at: 11,
            },
        ];
        let ics = vec![IcsCalendarEvent {
            uid: "u1".to_owned(),
            summary: "Sprint Sync #dev".to_owned(),
            date: "2026-12-26".to_owned(),
            time: Some("09:00".to_owned()),
            completed: false,
            description: None,
            location: None,
        }];

        let indexed = index_agenda_by_date(&events, &notes, &ics);
        let day = indexed.get("2026-12-26").ok_or("missing date key")?;
        assert_eq!(day.len(), 3);
        assert_eq!(day[0].source, AgendaEntrySource::Event);
        assert_eq!(day[1].source, AgendaEntrySource::Ics);
        assert_eq!(day[2].source, AgendaEntrySource::Task);

        let dev_only = filter_agenda_entries(day, Some("#dev"));
        assert_eq!(dev_only.len(), 2);
        let personal_only = filter_agenda_entries(day, Some("personal"));
        assert_eq!(personal_only.len(), 1);
        assert_eq!(personal_only[0].id, 2);
        let ics_only = filter_agenda_entries(day, Some("ics"));
        assert_eq!(ics_only.len(), 1);
        assert_eq!(ics_only[0].source, AgendaEntrySource::Ics);
        Ok(())
    }
}
