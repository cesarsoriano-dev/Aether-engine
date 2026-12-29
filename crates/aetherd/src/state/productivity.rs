use std::time::{SystemTime, UNIX_EPOCH};

use aether_core::{
    quick_notes_markdown_path, set_widget_visibility, sync_quick_notes_markdown_atomic,
};
use aether_protocol::{
    CalendarEventDraft, CalendarEventItem, DesktopWidgetsSuspendReason, IpcEvent, IpcEventPayload,
    MAX_CALENDAR_EVENTS, MAX_QUICK_NOTES, ProtocolError, QuickNoteDraft, QuickNoteItem,
    QuickNoteKind, QuickNoteState, QuickNoteText, WeatherFetchState, WeatherLocation, WidgetKind,
    WidgetToggle, WidgetVisibility,
};

use crate::error::DaemonError;

use super::DaemonState;

impl DaemonState {
    pub fn add_quick_note(&mut self, text: QuickNoteText) -> Result<IpcEvent, DaemonError> {
        if self.active.quick_notes.len() >= MAX_QUICK_NOTES {
            return Err(ProtocolError::QuickNoteLimitExceeded(MAX_QUICK_NOTES).into());
        }
        let next_id = self
            .active
            .quick_notes
            .iter()
            .map(|n| n.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.active.quick_notes.push(QuickNoteItem {
            id: next_id,
            text,
            state: QuickNoteState::Open,
            body: String::new(),
            kind: QuickNoteKind::Note,
            date: None,
            pinned: false,
            updated_at: current_unix_secs(),
        });
        self.bump_and_persist()?;
        self.sync_notes_markdown_mirror()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn save_quick_note(
        &mut self,
        id: Option<u64>,
        draft: QuickNoteDraft,
    ) -> Result<IpcEvent, DaemonError> {
        let now = current_unix_secs();
        let safe_body = sanitize_note_body(&draft.body);
        if let Some(target_id) = id
            && let Some(existing) = self
                .active
                .quick_notes
                .iter_mut()
                .find(|n| n.id == target_id)
        {
            existing.text = draft.title;
            existing.body = safe_body;
            existing.kind = draft.kind;
            existing.date = draft.date;
            existing.pinned = draft.pinned;
            existing.updated_at = now;
        } else {
            if self.active.quick_notes.len() >= MAX_QUICK_NOTES {
                return Err(ProtocolError::QuickNoteLimitExceeded(MAX_QUICK_NOTES).into());
            }
            let next_id = self
                .active
                .quick_notes
                .iter()
                .map(|n| n.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            self.active.quick_notes.push(QuickNoteItem {
                id: next_id,
                text: draft.title,
                state: QuickNoteState::Open,
                body: safe_body,
                kind: draft.kind,
                date: draft.date,
                pinned: draft.pinned,
                updated_at: now,
            });
        }
        self.active
            .quick_notes
            .sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.id.cmp(&a.id)));
        self.bump_and_persist()?;
        self.sync_notes_markdown_mirror()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn toggle_pin_quick_note(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        if let Some(note) = self.active.quick_notes.iter_mut().find(|n| n.id == id) {
            note.pinned = !note.pinned;
            note.updated_at = current_unix_secs();
        }
        self.active
            .quick_notes
            .sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.id.cmp(&a.id)));
        self.bump_and_persist()?;
        self.sync_notes_markdown_mirror()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn toggle_quick_note(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        if let Some(note) = self.active.quick_notes.iter_mut().find(|n| n.id == id) {
            note.state = note.state.toggled();
            note.updated_at = current_unix_secs();
        }
        self.bump_and_persist()?;
        self.sync_notes_markdown_mirror()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn remove_quick_note(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        self.active.quick_notes.retain(|n| n.id != id);
        self.bump_and_persist()?;
        self.sync_notes_markdown_mirror()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    #[must_use]
    pub fn notes_markdown_path(&self) -> Option<&str> {
        self.active.notes_markdown_path.as_deref()
    }

    pub fn set_notes_markdown_path(&mut self, path: Option<String>) -> Result<(), DaemonError> {
        self.active.notes_markdown_path = path;
        self.bump_and_persist()?;
        Ok(())
    }

    fn sync_notes_markdown_mirror(&self) -> Result<(), DaemonError> {
        sync_quick_notes_markdown_atomic(
            &quick_notes_markdown_path(&self.xdg),
            &self.active.quick_notes,
        )?;
        Ok(())
    }

    pub fn save_calendar_event(
        &mut self,
        id: Option<u64>,
        draft: CalendarEventDraft,
    ) -> Result<IpcEvent, DaemonError> {
        let clean_time = draft
            .time
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 16 && !s.contains('<') && !s.contains('>'))
            .map(str::to_owned);
        if let Some(target_id) = id
            && let Some(existing) = self
                .active
                .calendar_events
                .iter_mut()
                .find(|ev| ev.id == target_id)
        {
            existing.date = draft.date;
            existing.time = clean_time;
            existing.title = draft.title;
            existing.accent_tag = draft.accent_tag;
        } else {
            if self.active.calendar_events.len() >= MAX_CALENDAR_EVENTS {
                return Err(ProtocolError::QuickNoteLimitExceeded(MAX_CALENDAR_EVENTS).into());
            }
            let next_id = self
                .active
                .calendar_events
                .iter()
                .map(|ev| ev.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            self.active.calendar_events.push(CalendarEventItem {
                id: next_id,
                date: draft.date,
                time: clean_time,
                title: draft.title,
                done: false,
                accent_tag: draft.accent_tag,
            });
        }
        self.active.calendar_events.sort_by(|a, b| {
            a.date
                .as_str()
                .cmp(b.date.as_str())
                .then_with(|| a.time.cmp(&b.time))
                .then_with(|| a.id.cmp(&b.id))
        });
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CalendarEventsChanged {
                events: self.active.calendar_events.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn toggle_calendar_event(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        if let Some(ev) = self.active.calendar_events.iter_mut().find(|e| e.id == id) {
            ev.done = !ev.done;
        }
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CalendarEventsChanged {
                events: self.active.calendar_events.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn remove_calendar_event(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        self.active.calendar_events.retain(|e| e.id != id);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CalendarEventsChanged {
                events: self.active.calendar_events.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn refresh_local_calendars(&mut self) -> IpcEvent {
        let loaded = aether_core::load_local_ics_calendar_items(&self.config_home);
        if self.active.ics_calendar_events != loaded {
            self.active.ics_calendar_events = loaded;
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::IcsCalendarEventsChanged {
                events: self.active.ics_calendar_events.clone(),
            },
        );
        self.broadcast(&event);
        event
    }

    pub fn set_weather_location(
        &mut self,
        location: Option<WeatherLocation>,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.desktop_widgets.weather_location = location;
        self.active.desktop_widgets.weather_widget = WidgetToggle::Enabled;
        set_widget_visibility(
            &mut self.active.desktop_widgets,
            WidgetKind::Weather,
            WidgetVisibility::Visible,
        );
        self.active.weather = None;
        self.active.weather_state = WeatherFetchState::Loading;
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let cfg_event = IpcEvent::new(
            rev,
            IpcEventPayload::DesktopWidgetsConfigChanged {
                config: Box::new(self.active.desktop_widgets.clone()),
                resolved_pet_asset: self.active.resolved_pet_asset.clone(),
                resolved_appearance: self.current_resolved_appearance(),
            },
        );
        self.broadcast(&cfg_event);
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::WeatherUpdated {
                weather: None,
                weather_state: WeatherFetchState::Loading,
            },
        ));
        Ok(cfg_event)
    }

    #[must_use]
    pub fn active_weather_request(&self) -> Option<Option<WeatherLocation>> {
        if self.active.desktop_widgets_state != DesktopWidgetsSuspendReason::Active
            || !self.active.desktop_widgets.weather_widget.is_enabled()
        {
            return None;
        }
        Some(self.active.desktop_widgets.weather_location.clone())
    }

    pub fn mark_weather_loading(&mut self) {
        self.active.weather_state = WeatherFetchState::Loading;
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::WeatherUpdated {
                weather: self.active.weather.clone(),
                weather_state: WeatherFetchState::Loading,
            },
        ));
    }

    pub fn apply_weather_state(&mut self, state: WeatherFetchState) {
        if self.active.weather_state == state {
            return;
        }
        let next_snapshot = match &state {
            WeatherFetchState::Ready { snapshot } => Some(snapshot.clone()),
            WeatherFetchState::Loading | WeatherFetchState::Unavailable { .. } => None,
        };
        self.active.weather = next_snapshot.clone();
        self.active.weather_state = state.clone();
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::WeatherUpdated {
                weather: next_snapshot,
                weather_state: state,
            },
        ));
    }
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn sanitize_note_body(raw: &str) -> String {
    raw.chars()
        .filter(|&ch| ch == '\n' || ch == '\t' || (!ch.is_control() && ch != '<' && ch != '>'))
        .take(1024)
        .collect::<String>()
        .trim()
        .to_owned()
}
