use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{
    CalendarEventItem, EventAccentTag, IsoDateString, QuickNoteItem, QuickNoteKind, QuickNoteState,
    QuickNoteText,
};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

pub const QUICK_NOTES_MARKDOWN_FILENAME: &str = "quick_notes.md";
pub const MAX_ICS_SCAN_DEPTH: usize = 4;
pub const MAX_ICS_FILES: usize = 256;
pub const MAX_ICS_FILE_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_ICS_EVENTS: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IcsCalendarEvent {
    pub uid: String,
    pub summary: String,
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

#[must_use]
pub fn quick_notes_markdown_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir()
        .join(QUICK_NOTES_MARKDOWN_FILENAME)
}

#[must_use]
pub fn serialize_quick_notes_markdown(notes: &[QuickNoteItem]) -> String {
    let mut out = String::from("# Aether Notes\n\n");
    for note in notes {
        let marker = if note.state == QuickNoteState::Completed {
            "x"
        } else {
            " "
        };
        out.push_str("- [");
        out.push_str(marker);
        out.push_str("] ");
        out.push_str(note.text.as_str().trim());
        if let Some(date) = &note.date {
            out.push_str(" @");
            out.push_str(date.as_str());
        }
        if note.kind == QuickNoteKind::Task {
            out.push_str(" #task");
        }
        if note.pinned {
            out.push_str(" #pinned");
        }
        out.push('\n');
        for body_line in note.body.lines() {
            let trimmed_end = body_line.trim_end();
            if !trimmed_end.is_empty() {
                out.push_str("  ");
                out.push_str(trimmed_end);
                out.push('\n');
            }
        }
    }
    out
}

#[must_use]
pub fn parse_quick_notes_markdown(markdown: &str) -> Vec<QuickNoteItem> {
    let mut notes: Vec<QuickNoteItem> = Vec::new();
    let mut next_id = 1u64;

    for raw_line in markdown.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((state, rest)) = parse_checklist_prefix(trimmed) {
            if let Some(note) = build_note_from_checklist(next_id, state, rest) {
                next_id = next_id.saturating_add(1);
                notes.push(note);
            }
            continue;
        }
        if (raw_line.starts_with("  ") || raw_line.starts_with('\t'))
            && let Some(last) = notes.last_mut()
        {
            if !last.body.is_empty() {
                last.body.push('\n');
            }
            last.body.push_str(trimmed);
        }
    }

    notes
}

fn parse_checklist_prefix(line: &str) -> Option<(QuickNoteState, &str)> {
    for prefix in ["- [ ] ", "* [ ] ", "- TODO ", "* TODO "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return Some((QuickNoteState::Open, rest));
        }
    }
    for prefix in ["- [x] ", "- [X] ", "* [x] ", "* [X] ", "- DONE ", "* DONE "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return Some((QuickNoteState::Completed, rest));
        }
    }
    None
}

fn build_note_from_checklist(
    id: u64,
    state: QuickNoteState,
    raw_rest: &str,
) -> Option<QuickNoteItem> {
    let mut pinned = false;
    let mut kind = QuickNoteKind::Note;
    let mut date: Option<IsoDateString> = None;
    let mut title_tokens: Vec<&str> = Vec::new();
    let mut expect_calendar_date = false;

    for token in raw_rest.split_whitespace() {
        if expect_calendar_date {
            expect_calendar_date = false;
            if let Ok(parsed) = IsoDateString::new(token) {
                date = Some(parsed);
                continue;
            }
        }
        if token == "📅" {
            expect_calendar_date = true;
            continue;
        }
        if token.eq_ignore_ascii_case("#pinned") {
            pinned = true;
            continue;
        }
        if token.eq_ignore_ascii_case("#task") {
            kind = QuickNoteKind::Task;
            continue;
        }
        if let Some(candidate) = token.strip_prefix('@')
            && let Ok(parsed) = IsoDateString::new(candidate)
        {
            date = Some(parsed);
            continue;
        }
        title_tokens.push(token);
    }

    let joined = title_tokens.join(" ");
    let text = QuickNoteText::new(joined).ok()?;
    Some(QuickNoteItem {
        id,
        text,
        state,
        body: String::new(),
        kind,
        date,
        pinned,
        updated_at: 0,
    })
}

pub fn sync_quick_notes_markdown_atomic(
    path: &Path,
    notes: &[QuickNoteItem],
) -> Result<(), CoreError> {
    let rendered = serialize_quick_notes_markdown(notes);
    write_atomic(path, rendered.as_bytes())
}

#[must_use]
pub fn unfold_ics_lines(raw: &str) -> Vec<String> {
    let normalized = raw.replace("\r\n", "\n");
    let mut lines: Vec<String> = Vec::new();
    for line in normalized.split('\n') {
        if let Some(continuation) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(prev) = lines.last_mut() {
                prev.push_str(continuation);
                continue;
            }
        }
        lines.push(line.to_owned());
    }
    lines
}

#[must_use]
pub fn unescape_ics_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(',') => out.push(','),
                Some(';') => out.push(';'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[must_use]
pub fn parse_ics_dtstart(raw: &str) -> Option<(String, Option<String>)> {
    let cleaned = raw.trim().trim_end_matches('Z');
    let bytes = cleaned.as_bytes();
    if bytes.len() < 8 || !bytes[..8].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year: u16 = cleaned.get(0..4)?.parse().ok()?;
    let month: u8 = cleaned.get(4..6)?.parse().ok()?;
    let day: u8 = cleaned.get(6..8)?.parse().ok()?;
    if !(1900..=2999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let date = format!("{year:04}-{month:02}-{day:02}");
    if bytes.len() >= 13 && bytes[8] == b'T' && bytes[9..13].iter().all(u8::is_ascii_digit) {
        let hour: u8 = cleaned.get(9..11)?.parse().ok()?;
        let minute: u8 = cleaned.get(11..13)?.parse().ok()?;
        if hour <= 23 && minute <= 59 {
            return Some((date, Some(format!("{hour:02}:{minute:02}"))));
        }
    }
    Some((date, None))
}

#[derive(Default)]
struct VEventBuilder {
    uid: String,
    summary: Option<String>,
    date: Option<String>,
    time: Option<String>,
    completed: bool,
    description: Option<String>,
    location: Option<String>,
}

impl VEventBuilder {
    fn apply_property(&mut self, name: &str, value: &str) {
        match name {
            "UID" => self.uid = value.trim().to_owned(),
            "SUMMARY" => {
                let text = unescape_ics_text(value.trim());
                if !text.is_empty() {
                    self.summary = Some(text);
                }
            }
            "DTSTART" => {
                if let Some((date, time)) = parse_ics_dtstart(value) {
                    self.date = Some(date);
                    self.time = time;
                }
            }
            "STATUS" => {
                self.completed = value.trim().eq_ignore_ascii_case("COMPLETED");
            }
            "DESCRIPTION" => {
                let text = unescape_ics_text(value.trim());
                if !text.is_empty() {
                    self.description = Some(text);
                }
            }
            "LOCATION" => {
                let text = unescape_ics_text(value.trim());
                if !text.is_empty() {
                    self.location = Some(text);
                }
            }
            _ => {}
        }
    }

    fn finish(self) -> Option<IcsCalendarEvent> {
        Some(IcsCalendarEvent {
            uid: self.uid,
            summary: self.summary?,
            date: self.date?,
            time: self.time,
            completed: self.completed,
            description: self.description,
            location: self.location,
        })
    }
}

#[must_use]
pub fn parse_ics_events(raw: &str) -> Vec<IcsCalendarEvent> {
    let mut events: Vec<IcsCalendarEvent> = Vec::new();
    let mut current: Option<VEventBuilder> = None;

    for line in unfold_ics_lines(raw) {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            current = Some(VEventBuilder::default());
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if let Some(builder) = current.take()
                && let Some(event) = builder.finish()
            {
                events.push(event);
            }
            continue;
        }
        if let Some(builder) = current.as_mut()
            && let Some((left, value)) = trimmed.split_once(':')
        {
            let prop_name = left
                .split(';')
                .next()
                .unwrap_or(left)
                .trim()
                .to_ascii_uppercase();
            builder.apply_property(&prop_name, value);
        }
    }

    events.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.time.cmp(&b.time))
            .then_with(|| a.summary.cmp(&b.summary))
    });
    events
}

pub fn load_local_ics_events(dir: &Path) -> Result<Vec<IcsCalendarEvent>, CoreError> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut files: Vec<PathBuf> = Vec::new();
    collect_ics_files(dir, 0, &mut files)?;
    files.sort();

    let mut seen_uids: BTreeSet<String> = BTreeSet::new();
    let mut merged: Vec<IcsCalendarEvent> = Vec::new();

    for file in files {
        let meta = fs::metadata(&file).map_err(|source| CoreError::Io {
            path: file.clone(),
            source,
        })?;
        if meta.len() > MAX_ICS_FILE_BYTES {
            continue;
        }
        let raw = fs::read_to_string(&file).map_err(|source| CoreError::Io {
            path: file.clone(),
            source,
        })?;
        for event in parse_ics_events(&raw) {
            if !event.uid.is_empty() && !seen_uids.insert(event.uid.clone()) {
                continue;
            }
            merged.push(event);
            if merged.len() >= MAX_ICS_EVENTS {
                break;
            }
        }
        if merged.len() >= MAX_ICS_EVENTS {
            break;
        }
    }

    merged.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.time.cmp(&b.time))
            .then_with(|| a.summary.cmp(&b.summary))
    });
    Ok(merged)
}

fn collect_ics_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> Result<(), CoreError> {
    if depth > MAX_ICS_SCAN_DEPTH || out.len() >= MAX_ICS_FILES {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(|source| CoreError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    for entry in entries.flatten() {
        if out.len() >= MAX_ICS_FILES {
            break;
        }
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_ics_files(&path, depth + 1, out)?;
        } else if file_type.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ics"))
        {
            out.push(path);
        }
    }
    Ok(())
}

#[must_use]
pub fn ics_events_to_calendar_items(
    events: &[IcsCalendarEvent],
    start_id: u64,
) -> Vec<CalendarEventItem> {
    let mut items = Vec::with_capacity(events.len());
    let mut next_id = start_id;
    for event in events {
        let Ok(date) = IsoDateString::new(&event.date) else {
            continue;
        };
        let Ok(title) = QuickNoteText::new(&event.summary) else {
            continue;
        };
        items.push(CalendarEventItem {
            id: next_id,
            date,
            time: event.time.clone(),
            title,
            done: event.completed,
            accent_tag: EventAccentTag::default(),
        });
        next_id = next_id.saturating_add(1);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_obsidian_and_logseq_markdown_checklists()
    -> Result<(), Box<dyn std::error::Error>> {
        let notes = vec![
            QuickNoteItem {
                id: 1,
                text: QuickNoteText::new("Release Aether Engine")?,
                state: QuickNoteState::Open,
                body: "Verify 50 themes\nRun offline budgets".to_owned(),
                kind: QuickNoteKind::Task,
                date: Some(IsoDateString::new("2026-12-25")?),
                pinned: true,
                updated_at: 100,
            },
            QuickNoteItem {
                id: 2,
                text: QuickNoteText::new("Merge PR")?,
                state: QuickNoteState::Completed,
                body: String::new(),
                kind: QuickNoteKind::Note,
                date: None,
                pinned: false,
                updated_at: 101,
            },
        ];

        let tmp = tempfile::tempdir()?;
        let md_path = tmp.path().join(QUICK_NOTES_MARKDOWN_FILENAME);
        sync_quick_notes_markdown_atomic(&md_path, &notes)?;
        let raw = fs::read_to_string(&md_path)?;
        assert!(raw.contains("- [ ] Release Aether Engine @2026-12-25 #task #pinned"));
        assert!(raw.contains("- [x] Merge PR"));

        let parsed = parse_quick_notes_markdown(&raw);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text.as_str(), "Release Aether Engine");
        assert_eq!(parsed[0].state, QuickNoteState::Open);
        assert!(parsed[0].pinned);
        assert_eq!(parsed[0].kind, QuickNoteKind::Task);
        assert_eq!(
            parsed[0].date.as_ref().map(IsoDateString::as_str),
            Some("2026-12-25")
        );
        assert_eq!(parsed[0].body, "Verify 50 themes\nRun offline budgets");
        assert_eq!(parsed[1].state, QuickNoteState::Completed);

        let logseq =
            "- TODO Ship vdirsyncer 📅 2026-12-30 #pinned\n\tCheck offline parser\n- DONE Audit";
        let logseq_parsed = parse_quick_notes_markdown(logseq);
        assert_eq!(logseq_parsed.len(), 2);
        assert_eq!(
            logseq_parsed[0].date.as_ref().map(IsoDateString::as_str),
            Some("2026-12-30")
        );
        assert_eq!(logseq_parsed[0].body, "Check offline parser");
        assert_eq!(logseq_parsed[1].state, QuickNoteState::Completed);
        Ok(())
    }

    #[test]
    fn parses_rfc5545_unfolded_ics_and_scans_local_vdirsyncer_dir()
    -> Result<(), Box<dyn std::error::Error>> {
        let ics_a = concat!(
            "BEGIN:VCALENDAR\r\n",
            "VERSION:2.0\r\n",
            "BEGIN:VEVENT\r\n",
            "UID:evt-1@aether\r\n",
            "DTSTART;TZID=America/Lima:20261226T093000\r\n",
            "SUMMARY:Rust \\, Wayland & \r\n",
            " QML Sync\r\n",
            "DESCRIPTION:Line one\\nLine two\r\n",
            "LOCATION:Studio\\;Room 2\r\n",
            "END:VEVENT\r\n",
            "END:VCALENDAR\r\n",
        );
        let ics_b = concat!(
            "BEGIN:VCALENDAR\n",
            "BEGIN:VEVENT\n",
            "UID:evt-2@aether\n",
            "DTSTART;VALUE=DATE:20261225\n",
            "SUMMARY:Holiday Release\n",
            "STATUS:COMPLETED\n",
            "END:VEVENT\n",
            "BEGIN:VEVENT\n",
            "UID:evt-1@aether\n",
            "DTSTART:20261226T093000Z\n",
            "SUMMARY:Duplicate UID Ignored\n",
            "END:VEVENT\n",
            "END:VCALENDAR\n",
        );

        let tmp = tempfile::tempdir()?;
        let sub = tmp.path().join("personal");
        fs::create_dir_all(&sub)?;
        fs::write(sub.join("a.ics"), ics_a)?;
        fs::write(sub.join("b.ics"), ics_b)?;

        let events = load_local_ics_events(tmp.path())?;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].date, "2026-12-25");
        assert_eq!(events[0].time, None);
        assert!(events[0].completed);
        assert_eq!(events[1].date, "2026-12-26");
        assert_eq!(events[1].time.as_deref(), Some("09:30"));
        assert_eq!(events[1].summary, "Rust , Wayland & QML Sync");
        assert_eq!(events[1].description.as_deref(), Some("Line one\nLine two"));
        assert_eq!(events[1].location.as_deref(), Some("Studio;Room 2"));

        let cal_items = ics_events_to_calendar_items(&events, 10);
        assert_eq!(cal_items.len(), 2);
        assert_eq!(cal_items[0].id, 10);
        assert_eq!(cal_items[1].id, 11);
        Ok(())
    }
}
