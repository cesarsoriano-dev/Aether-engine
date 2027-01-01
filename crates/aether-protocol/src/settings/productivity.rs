use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

/// Maximum number of persisted desktop quick notes.
/// Maximum number of persisted quick notes/tasks.
pub const MAX_QUICK_NOTES: usize = 12;

/// Maximum number of persisted calendar events.
pub const MAX_CALENDAR_EVENTS: usize = 64;

/// Validated quick note body (`1..=140` chars, no control chars or HTML `<`/`>`).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct QuickNoteText(String);

impl QuickNoteText {
    /// Maximum character count for a quick note.
    pub const MAX_CHARS: usize = 140;

    /// Creates a new validated `QuickNoteText`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let trimmed = raw.trim();
        let count = trimmed.chars().count();
        let safe = !trimmed
            .chars()
            .any(|ch| ch.is_control() || ch == '<' || ch == '>');
        if (1..=Self::MAX_CHARS).contains(&count) && safe {
            Ok(Self(trimmed.to_owned()))
        } else {
            Err(ProtocolError::InvalidQuickNote(raw))
        }
    }

    /// Returns the validated note text slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for QuickNoteText {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<QuickNoteText> for String {
    fn from(value: QuickNoteText) -> Self {
        value.0
    }
}

/// Completion state of a persisted desktop quick note (zero `bool` flags).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QuickNoteState {
    #[default]
    Open,
    Completed,
}

impl QuickNoteState {
    /// Toggles between `Open` and `Completed`.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Open => Self::Completed,
            Self::Completed => Self::Open,
        }
    }
}

/// Kind of quick note entry (`note` = freeform note, `task` = daily planner task).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QuickNoteKind {
    #[default]
    Note,
    Task,
}

/// Validated ISO-8601 calendar date (`YYYY-MM-DD`).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct IsoDateString(String);

impl IsoDateString {
    /// Creates a validated `YYYY-MM-DD` date string.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let trimmed = raw.trim();
        let bytes = trimmed.as_bytes();
        let valid_format = bytes.len() == 10
            && bytes[0..4].iter().all(u8::is_ascii_digit)
            && bytes[4] == b'-'
            && bytes[5..7].iter().all(u8::is_ascii_digit)
            && bytes[7] == b'-'
            && bytes[8..10].iter().all(u8::is_ascii_digit);
        if valid_format {
            Ok(Self(trimmed.to_owned()))
        } else {
            Err(ProtocolError::InvalidQuickNote(raw))
        }
    }

    /// Returns the `YYYY-MM-DD` string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for IsoDateString {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<IsoDateString> for String {
    fn from(value: IsoDateString) -> Self {
        value.0
    }
}

/// Persisted quick note or daily planner task displayed in the desktop Notes widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuickNoteItem {
    pub id: u64,
    pub text: QuickNoteText,
    #[serde(default)]
    pub state: QuickNoteState,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub kind: QuickNoteKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<IsoDateString>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub updated_at: u64,
}

/// Payload for creating or editing a quick note/task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuickNoteDraft {
    pub title: QuickNoteText,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub kind: QuickNoteKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<IsoDateString>,
    #[serde(default)]
    pub pinned: bool,
}

/// Accent tag for calendar events.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EventAccentTag {
    #[default]
    Primary,
    Secondary,
    Tertiary,
}

/// Persisted interactive calendar event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CalendarEventItem {
    pub id: u64,
    pub date: IsoDateString,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    pub title: QuickNoteText,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub accent_tag: EventAccentTag,
}

/// Payload for creating or editing a calendar event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CalendarEventDraft {
    pub date: IsoDateString,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    pub title: QuickNoteText,
    #[serde(default)]
    pub accent_tag: EventAccentTag,
}

/// Validated city/location query string for cached weather updates (e.g. `"Trujillo, Peru"`).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct WeatherLocation(String);

impl WeatherLocation {
    /// Maximum length for a weather city/region query.
    pub const MAX_CHARS: usize = 80;

    /// Creates a validated `WeatherLocation`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let trimmed = raw.trim();
        let count = trimmed.chars().count();
        let safe = !trimmed.chars().any(|ch| {
            ch.is_control()
                || matches!(
                    ch,
                    '<' | '>' | ';' | '&' | '|' | '$' | '`' | '?' | '#' | '/' | '\\'
                )
        });
        if (1..=Self::MAX_CHARS).contains(&count) && safe {
            Ok(Self(trimmed.to_owned()))
        } else {
            Err(ProtocolError::InvalidWeatherLocation(raw))
        }
    }

    /// Returns the validated location slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for WeatherLocation {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<WeatherLocation> for String {
    fn from(value: WeatherLocation) -> Self {
        value.0
    }
}

/// Single day forecast summary inside `WeatherSnapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WeatherForecastDay {
    pub day_label: String,
    pub min_c: i16,
    pub max_c: i16,
    pub condition_code: u16,
}

/// Cached weather snapshot refreshed at most once every 30 minutes (frozen in Gaming/Eco mode).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WeatherSnapshot {
    pub location: String,
    pub temp_c: i16,
    pub condition: String,
    pub condition_code: u16,
    #[serde(default)]
    pub forecast: Vec<WeatherForecastDay>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub humidity_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_kmh: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apparent_temp_c: Option<i16>,
}

/// Explicit non-hanging fetch lifecycle for the Zero-Idle weather widget (zero bare `bool` flags).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum WeatherFetchState {
    #[default]
    Loading,
    Ready {
        snapshot: WeatherSnapshot,
    },
    Unavailable {
        reason: String,
    },
}

/// Validated motivational quote displayed beneath the wallpaper clock (`0..=96` chars).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct ClockQuote(String);

impl ClockQuote {
    /// Maximum character count for a clock quote.
    pub const MAX_CHARS: usize = 96;

    /// Creates a validated `ClockQuote`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let trimmed = raw.trim();
        let count = trimmed.chars().count();
        let safe = !trimmed
            .chars()
            .any(|ch| ch.is_control() || ch == '<' || ch == '>');
        if count <= Self::MAX_CHARS && safe {
            Ok(Self(trimmed.to_owned()))
        } else {
            Err(ProtocolError::InvalidClockQuote(raw))
        }
    }

    /// Returns the validated quote slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for ClockQuote {
    fn default() -> Self {
        Self("Sigue avanzando.".to_owned())
    }
}

impl TryFrom<String> for ClockQuote {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ClockQuote> for String {
    fn from(value: ClockQuote) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct MarkdownTaskItem {
    pub line_index: usize,
    pub indent_spaces: u8,
    pub checked: bool,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct QuickNotesMarkdownState {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_path: Option<String>,
    pub synced: bool,
    pub raw_markdown: String,
    pub tasks: Vec<MarkdownTaskItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}
