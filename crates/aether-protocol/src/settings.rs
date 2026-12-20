//! Validated system settings Value Objects and domain enums for Aether Engine v2.1.

use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

/// Validated XKB keyboard layout string (e.g. `"latam"`, `"es"`, `"us"`, `"br"`, `"latam,us"`).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct KeyboardLayout(String);

impl KeyboardLayout {
    /// Creates a new validated `KeyboardLayout`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let valid_len = (1..=32).contains(&raw.len());
        let valid_segments = raw.split(',').all(is_valid_layout_segment);

        if valid_len && valid_segments {
            Ok(Self(raw))
        } else {
            Err(ProtocolError::InvalidKeyboardLayout(raw))
        }
    }

    /// Default XKB keyboard layout (`"us"`).
    #[must_use]
    pub fn default_layout() -> Self {
        Self("us".to_owned())
    }

    /// Returns the validated keyboard layout string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for KeyboardLayout {
    fn default() -> Self {
        Self::default_layout()
    }
}

impl TryFrom<String> for KeyboardLayout {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<KeyboardLayout> for String {
    fn from(value: KeyboardLayout) -> Self {
        value.0
    }
}

impl FromStr for KeyboardLayout {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for KeyboardLayout {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for KeyboardLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn is_valid_layout_segment(segment: &str) -> bool {
    let valid_len = (1..=16).contains(&segment.len());
    let valid_chars = segment
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    let valid_edges = segment
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_lowercase())
        && segment
            .bytes()
            .last()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    valid_len && valid_chars && valid_edges
}

/// Validated display color temperature in Kelvin (`2500..=6500`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u16", into = "u16")]
pub struct ColorTemperature(u16);

impl ColorTemperature {
    /// Warmest safe color temperature (2500K).
    pub const MIN_KELVIN: u16 = 2500;
    /// Neutral daylight color temperature (6500K).
    pub const MAX_KELVIN: u16 = 6500;
    /// Warm evening preset (3400K).
    pub const WARM_PRESET_KELVIN: u16 = 3400;
    /// Reading preset (4200K).
    pub const READING_PRESET_KELVIN: u16 = 4200;

    /// Creates a new validated `ColorTemperature` within `2500..=6500` Kelvin.
    pub const fn new(kelvin: u16) -> Result<Self, ProtocolError> {
        if kelvin >= Self::MIN_KELVIN && kelvin <= Self::MAX_KELVIN {
            Ok(Self(kelvin))
        } else {
            Err(ProtocolError::InvalidColorTemperature(kelvin))
        }
    }

    /// Warm evening preset (`3400K`).
    #[must_use]
    pub const fn warm() -> Self {
        Self(Self::WARM_PRESET_KELVIN)
    }

    /// Reading comfort preset (`4200K`).
    #[must_use]
    pub const fn reading() -> Self {
        Self(Self::READING_PRESET_KELVIN)
    }

    /// Neutral daylight preset (`6500K`).
    #[must_use]
    pub const fn neutral() -> Self {
        Self(Self::MAX_KELVIN)
    }

    /// Returns the validated temperature in Kelvin.
    #[must_use]
    pub const fn kelvin(self) -> u16 {
        self.0
    }
}

impl Default for ColorTemperature {
    fn default() -> Self {
        Self::warm()
    }
}

impl TryFrom<u16> for ColorTemperature {
    type Error = ProtocolError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ColorTemperature> for u16 {
    fn from(value: ColorTemperature) -> Self {
        value.0
    }
}

impl fmt::Display for ColorTemperature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}K", self.0)
    }
}

/// Night-light blue-light filter state (`Disabled` or `Enabled(ColorTemperature)`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", content = "temperature", rename_all = "snake_case")]
pub enum NightLightState {
    #[default]
    Disabled,
    Enabled(ColorTemperature),
}

/// System power/performance profile synchronized with `net.hadess.PowerProfiles`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceProfile {
    PowerSaver,
    #[default]
    Balanced,
    Performance,
}

impl PerformanceProfile {
    /// Returns the `net.hadess.PowerProfiles` D-Bus `ActiveProfile` string value.
    #[must_use]
    pub const fn as_dbus_profile(self) -> &'static str {
        match self {
            Self::PowerSaver => "power-saver",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }
}

/// Pointer acceleration curve (`Adaptive` for desktop ergonomics, `Flat` for FPS raw input).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PointerAccelProfile {
    #[default]
    Adaptive,
    Flat,
}

impl PointerAccelProfile {
    /// Returns the compositor keyword token (`"adaptive"` or `"flat"`).
    #[must_use]
    pub const fn as_compositor_token(self) -> &'static str {
        match self {
            Self::Adaptive => "adaptive",
            Self::Flat => "flat",
        }
    }
}

/// Notification presentation mode (`Normal` or `DoNotDisturb`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationMode {
    #[default]
    Normal,
    DoNotDisturb,
}

/// Manual screen/suspend idle inhibitor mode (`Inactive` or `Active`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CaffeineMode {
    #[default]
    Inactive,
    Active,
}

/// Visibility state of `AetherSettingsHub.qml` (lazy-mounted via `Loader`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SettingsHubState {
    #[default]
    Hidden,
    Visible,
}

impl SettingsHubState {
    /// Returns the toggled visibility state.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Hidden => Self::Visible,
            Self::Visible => Self::Hidden,
        }
    }
}

/// Supported interface localization codes (`es-419`, `es-ES`, `qu`, `en`, `de`, `pt`, `fr`, `it`).
/// Legacy `"es"` persists cleanly as `EsLatam` for backwards compatibility.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum UiLanguage {
    #[default]
    #[serde(
        rename = "es-419",
        alias = "es",
        alias = "es_latam",
        alias = "es-latam"
    )]
    EsLatam,
    #[serde(rename = "es-ES", alias = "es-es", alias = "es_spain", alias = "es_es")]
    EsSpain,
    #[serde(rename = "qu")]
    Qu,
    #[serde(rename = "en")]
    En,
    #[serde(rename = "de")]
    De,
    #[serde(rename = "pt")]
    Pt,
    #[serde(rename = "fr")]
    Fr,
    #[serde(rename = "it")]
    It,
}

impl UiLanguage {
    /// Returns the canonical BCP-47 locale code.
    #[must_use]
    pub const fn as_code(self) -> &'static str {
        match self {
            Self::EsLatam => "es-419",
            Self::EsSpain => "es-ES",
            Self::Qu => "qu",
            Self::En => "en",
            Self::De => "de",
            Self::Pt => "pt",
            Self::Fr => "fr",
            Self::It => "it",
        }
    }
}

impl FromStr for UiLanguage {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "es" | "es-419" | "es_419" | "es-latam" | "es_latam" => Ok(Self::EsLatam),
            "es-es" | "es_es" | "es-spain" | "es_spain" => Ok(Self::EsSpain),
            "qu" | "quechua" => Ok(Self::Qu),
            "en" => Ok(Self::En),
            "de" => Ok(Self::De),
            "pt" => Ok(Self::Pt),
            "fr" => Ok(Self::Fr),
            "it" => Ok(Self::It),
            other => Err(ProtocolError::InvalidUiLanguage(other.to_owned())),
        }
    }
}

/// Visual shape/presentation style for `Bar.qml`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarStyle {
    #[default]
    FloatingIslands,
    FullGlass,
    MinimalPill,
}

impl FromStr for BarStyle {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "islands" | "floating_islands" => Ok(Self::FloatingIslands),
            "full" | "full_glass" => Ok(Self::FullGlass),
            "minimal" | "minimal_pill" => Ok(Self::MinimalPill),
            other => Err(ProtocolError::InvalidBarStyle(other.to_owned())),
        }
    }
}

/// Screen edge attachment for `Bar.qml` (`Bottom` is intentionally forbidden to avoid colliding with `AetherDock`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarPosition {
    #[default]
    Top,
    Left,
    Right,
}

impl FromStr for BarPosition {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "top" => Ok(Self::Top),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            other => Err(ProtocolError::InvalidBarPosition(other.to_owned())),
        }
    }
}

/// Network connectivity status reported alongside `/proc/net/dev` throughput deltas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NetworkConnectionState {
    #[default]
    Disconnected,
    Connected,
}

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

impl fmt::Display for UiLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_code())
    }
}

/// Explicit RTD3 power state for discrete GPU telemetry without waking a suspended dGPU.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GpuPowerState {
    #[default]
    SuspendedRtd3,
    Active,
}

/// Validated `.desktop` application identifier (e.g. `firefox`, `com.mitchellh.ghostty`).
/// Strictly rejects path traversal (`..`), slashes, whitespace, and control characters.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct DesktopAppId(String);

impl DesktopAppId {
    /// Creates a new validated `DesktopAppId`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let valid_len = (1..=128).contains(&raw.len());
        let valid_chars = raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'@' | b'+'));
        let safe_dots = !raw.starts_with('.') && !raw.ends_with('.') && !raw.contains("..");

        if valid_len && valid_chars && safe_dots {
            Ok(Self(raw))
        } else {
            Err(ProtocolError::InvalidDesktopAppId(raw))
        }
    }

    /// Returns the inner validated desktop app identifier slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DesktopAppId {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<DesktopAppId> for String {
    fn from(value: DesktopAppId) -> Self {
        value.0
    }
}

impl FromStr for DesktopAppId {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for DesktopAppId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for DesktopAppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Visibility state for ephemeral lazy-mounted overlays such as `AetherLauncher.qml`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OverlayVisibility {
    #[default]
    Hidden,
    Visible,
}

impl OverlayVisibility {
    /// Returns the toggled overlay visibility state.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Hidden => Self::Visible,
            Self::Visible => Self::Hidden,
        }
    }
}

/// Visibility behavior for the floating bottom `AetherDock.qml`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DockVisibilityMode {
    AlwaysVisible,
    #[default]
    IntelliHide,
    Disabled,
}

impl FromStr for DockVisibilityMode {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "always" | "always_visible" => Ok(Self::AlwaysVisible),
            "intellihide" | "intelli_hide" => Ok(Self::IntelliHide),
            "disabled" => Ok(Self::Disabled),
            other => Err(ProtocolError::InvalidDockVisibilityMode(other.to_owned())),
        }
    }
}

/// UI animation motion preference (automatically forced to `0 ms` during Surgical Game Mode).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MotionPreference {
    #[default]
    Full,
    Reduced,
    Disabled,
}

impl MotionPreference {
    /// Full motion duration (`180 ms`).
    pub const FULL_DURATION_MS: u32 = 180;
    /// Reduced motion duration (`90 ms`).
    pub const REDUCED_DURATION_MS: u32 = 90;

    /// Computes effective UI transition duration in milliseconds.
    /// Forces `0 ms` automatically when Surgical Game Mode or `PowerSaver` is active.
    #[must_use]
    pub const fn effective_duration_ms(
        self,
        game_mode: GameModeState,
        profile: PerformanceProfile,
    ) -> u32 {
        if matches!(game_mode, GameModeState::Active)
            || matches!(profile, PerformanceProfile::PowerSaver)
        {
            return 0;
        }
        match self {
            Self::Full => Self::FULL_DURATION_MS,
            Self::Reduced => Self::REDUCED_DURATION_MS,
            Self::Disabled => 0,
        }
    }
}

impl FromStr for MotionPreference {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "full" => Ok(Self::Full),
            "reduced" => Ok(Self::Reduced),
            "disabled" | "off" => Ok(Self::Disabled),
            other => Err(ProtocolError::InvalidMotionPreference(other.to_owned())),
        }
    }
}

/// Surgical Game Mode runtime activity state (zero `bool` flags).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GameModeState {
    #[default]
    Inactive,
    Active,
}

/// System sound effects mode (`Enabled` or `Muted`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SoundEffectsMode {
    #[default]
    Enabled,
    Muted,
}

/// Supported synthesized one-shot UI and session sound events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SystemSoundEvent {
    VolumeTick,
    SessionStartup,
    SessionShutdown,
    SessionLock,
    ThemeChanged,
    OverlayOpen,
}

impl SystemSoundEvent {
    /// Returns the deterministic cached `.wav` filename inside `$XDG_CACHE_HOME/aether/sounds/`.
    #[must_use]
    pub const fn cache_filename(self) -> &'static str {
        match self {
            Self::VolumeTick => "volume_tick.wav",
            Self::SessionStartup => "session_startup.wav",
            Self::SessionShutdown => "session_shutdown.wav",
            Self::SessionLock => "session_lock.wav",
            Self::ThemeChanged => "theme_changed.wav",
            Self::OverlayOpen => "overlay_open.wav",
        }
    }
}

impl FromStr for SystemSoundEvent {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "volume" | "volume_tick" => Ok(Self::VolumeTick),
            "startup" | "session_startup" => Ok(Self::SessionStartup),
            "shutdown" | "session_shutdown" => Ok(Self::SessionShutdown),
            "lock" | "session_lock" => Ok(Self::SessionLock),
            "theme" | "theme_changed" => Ok(Self::ThemeChanged),
            "overlay" | "overlay_open" => Ok(Self::OverlayOpen),
            other => Err(ProtocolError::InvalidSystemSoundEvent(other.to_owned())),
        }
    }
}

/// Classification layer for universal system standards vs auto-detected user applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationTier {
    SystemStandard,
    DetectedApp,
}

/// Supported universal system standards and external applications synchronized by Aether Engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AppIntegrationTarget {
    XdgPortal,
    Gtk3,
    Gtk4,
    Qt5ct,
    Qt6ct,
    UniversalPalette,
    Ghostty,
    Kitty,
    Alacritty,
    Foot,
    Wezterm,
    Neovim,
    Zed,
    Helix,
    Vscode,
    Btop,
}

impl AppIntegrationTarget {
    /// Human-readable display label for CLI and Settings Hub.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::XdgPortal => "XDG Portal",
            Self::Gtk3 => "GTK3",
            Self::Gtk4 => "GTK4",
            Self::Qt5ct => "Qt5ct",
            Self::Qt6ct => "Qt6ct",
            Self::UniversalPalette => "Universal Palette",
            Self::Ghostty => "Ghostty",
            Self::Kitty => "Kitty",
            Self::Alacritty => "Alacritty",
            Self::Foot => "Foot",
            Self::Wezterm => "WezTerm",
            Self::Neovim => "Neovim",
            Self::Zed => "Zed",
            Self::Helix => "Helix",
            Self::Vscode => "VS Code",
            Self::Btop => "btop",
        }
    }

    /// Returns whether this target belongs to universal system standards or auto-detected apps.
    #[must_use]
    pub const fn tier(self) -> IntegrationTier {
        match self {
            Self::XdgPortal
            | Self::Gtk3
            | Self::Gtk4
            | Self::Qt5ct
            | Self::Qt6ct
            | Self::UniversalPalette => IntegrationTier::SystemStandard,
            Self::Ghostty
            | Self::Kitty
            | Self::Alacritty
            | Self::Foot
            | Self::Wezterm
            | Self::Neovim
            | Self::Zed
            | Self::Helix
            | Self::Vscode
            | Self::Btop => IntegrationTier::DetectedApp,
        }
    }
}

/// Environment detection and symlink status reported for each managed integration target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationPresence {
    InstalledAndLinked,
    InstalledPending,
    NotInstalled,
}

/// Per-application live theme integration status entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AppIntegrationEntry {
    pub target: AppIntegrationTarget,
    pub tier: IntegrationTier,
    pub presence: IntegrationPresence,
    pub config_path: String,
    pub generated_path: String,
}

/// Explicit binary toggle for desktop widget settings (zero bare `bool` flags in Rust APIs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WidgetToggle {
    #[default]
    Enabled,
    Disabled,
}

impl WidgetToggle {
    /// Returns the toggled state.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Enabled => Self::Disabled,
            Self::Disabled => Self::Enabled,
        }
    }

    /// Returns `true` when this toggle is `Enabled`.
    #[must_use]
    pub const fn is_enabled(self) -> bool {
        matches!(self, Self::Enabled)
    }
}

/// Clock presentation format for the wallpaper clock widget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClockFormat {
    #[default]
    Hour24,
    Hour12,
}

/// Horizontal facing orientation for the patrolling desktop pet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FacingDirection {
    #[default]
    Right,
    Left,
}

impl FacingDirection {
    /// Flips facing direction when bouncing off a monitor edge.
    #[must_use]
    pub const fn flipped(self) -> Self {
        match self {
            Self::Right => Self::Left,
            Self::Left => Self::Right,
        }
    }
}

/// Anchor placement on the desktop wallpaper layer (`WlrLayer.Bottom`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WidgetAnchor {
    TopLeft,
    TopCenter,
    #[default]
    TopRight,
    Center,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl FromStr for WidgetAnchor {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "top_left" => Ok(Self::TopLeft),
            "top_center" => Ok(Self::TopCenter),
            "top_right" => Ok(Self::TopRight),
            "center" => Ok(Self::Center),
            "bottom_left" => Ok(Self::BottomLeft),
            "bottom_center" => Ok(Self::BottomCenter),
            "bottom_right" => Ok(Self::BottomRight),
            other => Err(ProtocolError::InvalidWidgetAnchor(other.to_owned())),
        }
    }
}

/// Validated percentage scale factor (`50..=250`) for wallpaper desktop widgets.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u16", into = "u16")]
pub struct WidgetScale(u16);

impl WidgetScale {
    /// Minimum allowed widget scale (`50%`).
    pub const MIN_PERCENT: u16 = 50;
    /// Default widget scale (`100%`).
    pub const DEFAULT_PERCENT: u16 = 100;
    /// Maximum allowed widget scale (`250%`).
    pub const MAX_PERCENT: u16 = 250;

    /// Creates a new validated `WidgetScale` within `50..=250`.
    pub const fn new(percent: u16) -> Result<Self, ProtocolError> {
        if percent >= Self::MIN_PERCENT && percent <= Self::MAX_PERCENT {
            Ok(Self(percent))
        } else {
            Err(ProtocolError::InvalidWidgetScale(percent))
        }
    }

    /// Returns the scale percentage (`50..=250`).
    #[must_use]
    pub const fn percent(self) -> u16 {
        self.0
    }
}

impl Default for WidgetScale {
    fn default() -> Self {
        Self(Self::DEFAULT_PERCENT)
    }
}

impl TryFrom<u16> for WidgetScale {
    type Error = ProtocolError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<WidgetScale> for u16 {
    fn from(value: WidgetScale) -> Self {
        value.0
    }
}

/// Movement behavior for the animated GIF/WebP desktop pet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PetMotionMode {
    Static,
    #[default]
    PatrolBottom,
    PatrolWallpaper,
}

impl FromStr for PetMotionMode {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "static" => Ok(Self::Static),
            "patrol" | "patrol_bottom" => Ok(Self::PatrolBottom),
            "wallpaper" | "patrol_wallpaper" => Ok(Self::PatrolWallpaper),
            other => Err(ProtocolError::InvalidPetMotionMode(other.to_owned())),
        }
    }
}

/// Validated desktop pet horizontal patrol speed in logical pixels per second (`20..=240`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u16", into = "u16")]
pub struct PetSpeed(u16);

impl PetSpeed {
    /// Minimum patrol speed (`20 px/s`).
    pub const MIN_PX_PER_SEC: u16 = 20;
    /// Default patrol speed (`75 px/s`).
    pub const DEFAULT_PX_PER_SEC: u16 = 75;
    /// Maximum patrol speed (`240 px/s`).
    pub const MAX_PX_PER_SEC: u16 = 240;

    /// Creates a new validated `PetSpeed` within `20..=240` px/s.
    pub const fn new(px_per_sec: u16) -> Result<Self, ProtocolError> {
        if px_per_sec >= Self::MIN_PX_PER_SEC && px_per_sec <= Self::MAX_PX_PER_SEC {
            Ok(Self(px_per_sec))
        } else {
            Err(ProtocolError::InvalidPetSpeed(px_per_sec))
        }
    }

    /// Returns the speed in logical pixels per second.
    #[must_use]
    pub const fn px_per_sec(self) -> u16 {
        self.0
    }
}

impl Default for PetSpeed {
    fn default() -> Self {
        Self(Self::DEFAULT_PX_PER_SEC)
    }
}

impl TryFrom<u16> for PetSpeed {
    type Error = ProtocolError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<PetSpeed> for u16 {
    fn from(value: PetSpeed) -> Self {
        value.0
    }
}

/// Validated path to a user-provided animated `.gif` or `.webp` desktop pet asset.
/// Rejects path traversal (`..`), backslashes, control characters, and unsupported extensions.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct PetAssetPath(String);

impl PetAssetPath {
    /// Maximum allowed length for a pet asset path string.
    pub const MAX_LEN: usize = 512;

    /// Creates a new validated `PetAssetPath`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let trimmed = raw.trim();
        let valid_len = (1..=Self::MAX_LEN).contains(&trimmed.len());
        let no_control_or_backslash = !trimmed
            .chars()
            .any(|ch| ch.is_control() || ch == '\\' || ch == '\0');
        let no_traversal = trimmed.split('/').all(|seg| seg != "..");
        let lower = trimmed.to_ascii_lowercase();
        let valid_ext = lower.ends_with(".gif") || lower.ends_with(".webp");

        if valid_len && no_control_or_backslash && no_traversal && valid_ext {
            Ok(Self(trimmed.to_owned()))
        } else {
            Err(ProtocolError::InvalidPetAssetPath(raw))
        }
    }

    /// Returns the validated asset path string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for PetAssetPath {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<PetAssetPath> for String {
    fn from(value: PetAssetPath) -> Self {
        value.0
    }
}

impl FromStr for PetAssetPath {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for PetAssetPath {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for PetAssetPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Live suspension state of the wallpaper desktop widgets engine (`0 FPS` when suspended).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DesktopWidgetsSuspendReason {
    #[default]
    Active,
    SuspendedByGameMode,
    SuspendedByEcoMode,
    SuspendedByFullscreen,
    DisabledByUser,
}

/// Visual surface treatment applied to wallpaper widget cards.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSurfaceStyle {
    #[default]
    LuminousGlass,
    FrostedMinimal,
    TechnicalFrame,
}

/// Telemetry indicator presentation style inside the system widget card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WidgetGaugeStyle {
    #[default]
    RadialArc,
    LinearBar,
    CompactNumeric,
}

/// Static SDF glow halo intensity around wallpaper widget cards (`0 FPS` idle).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WidgetGlowLevel {
    #[default]
    Subtle,
    Vivid,
    None,
}

/// Adaptive rendering style for the desktop Zero-Idle audio visualizer widget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VisualizerStyle {
    #[default]
    ThemeDefault,
    LiquidWave,
    HarmonicBars,
    MinimalLine,
}

impl VisualizerStyle {
    /// Returns the canonical snake_case identifier used in IPC and QML.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ThemeDefault => "theme_default",
            Self::LiquidWave => "liquid_wave",
            Self::HarmonicBars => "harmonic_bars",
            Self::MinimalLine => "minimal_line",
        }
    }

    /// Resolves `ThemeDefault` into a concrete renderer aligned with the active widget surface style.
    #[must_use]
    pub const fn resolve_for_surface(self, surface: WidgetSurfaceStyle) -> Self {
        match self {
            Self::ThemeDefault => match surface {
                WidgetSurfaceStyle::LuminousGlass => Self::LiquidWave,
                WidgetSurfaceStyle::TechnicalFrame => Self::HarmonicBars,
                WidgetSurfaceStyle::FrostedMinimal => Self::MinimalLine,
            },
            concrete => concrete,
        }
    }
}

impl fmt::Display for VisualizerStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for VisualizerStyle {
    type Err = ProtocolError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "theme_default" | "theme-default" | "default" | "auto" => Ok(Self::ThemeDefault),
            "liquid_wave" | "liquid-wave" | "wave" => Ok(Self::LiquidWave),
            "harmonic_bars" | "harmonic-bars" | "bars" => Ok(Self::HarmonicBars),
            "minimal_line" | "minimal-line" | "line" => Ok(Self::MinimalLine),
            other => Err(ProtocolError::InvalidVisualizerStyle(other.to_owned())),
        }
    }
}

/// Number of normalized frequency bands (`0..=100`) emitted by the Zero-Idle audio visualizer.
pub const AUDIO_SPECTRUM_BANDS: usize = 18;

/// Explicit playback status reported by MPRIS to gate the Zero-Idle audio visualizer backend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AudioPlaybackState {
    Playing,
    #[default]
    Stopped,
}

impl AudioPlaybackState {
    /// Returns `true` when media playback is actively producing audio.
    #[must_use]
    pub const fn is_playing(self) -> bool {
        matches!(self, Self::Playing)
    }
}

/// Runtime activity state for emitted audio spectrum frames (zero bare `bool` flags).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AudioSpectrumState {
    Active,
    #[default]
    Idle,
}

/// Validated cursor size in pixels (`16..=64`, default `24`) for Hyprcursor and XCursor.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u32", into = "u32")]
pub struct CursorSize(u32);

impl CursorSize {
    /// Minimum safe cursor size in pixels.
    pub const MIN_PX: u32 = 16;
    /// Maximum safe cursor size in pixels.
    pub const MAX_PX: u32 = 64;
    /// Standard default cursor size in pixels.
    pub const DEFAULT_PX: u32 = 24;

    /// Validates and constructs a [`CursorSize`] within `16..=64`.
    pub const fn new(px: u32) -> Result<Self, ProtocolError> {
        if px < Self::MIN_PX || px > Self::MAX_PX {
            return Err(ProtocolError::InvalidCursorSize(px));
        }
        Ok(Self(px))
    }

    /// Returns the validated pixel size.
    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }
}

impl Default for CursorSize {
    fn default() -> Self {
        Self(Self::DEFAULT_PX)
    }
}

impl fmt::Display for CursorSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}px", self.0)
    }
}

impl TryFrom<u32> for CursorSize {
    type Error = ProtocolError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<CursorSize> for u32 {
    fn from(value: CursorSize) -> Self {
        value.0
    }
}

/// Validated cursor theme identifier (`1..=128` safe printable characters without path separators).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub struct CursorThemeName(String);

impl CursorThemeName {
    /// Validates and constructs a [`CursorThemeName`].
    pub fn new(raw: impl Into<String>) -> Result<Self, ProtocolError> {
        let trimmed = raw.into().trim().to_owned();
        if trimmed.is_empty()
            || trimmed.len() > 128
            || trimmed.contains('/')
            || trimmed.contains('\\')
            || trimmed.contains("..")
            || trimmed.chars().any(char::is_control)
        {
            return Err(ProtocolError::InvalidCursorThemeName(trimmed));
        }
        Ok(Self(trimmed))
    }

    /// Returns the validated cursor theme name slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CursorThemeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CursorThemeName {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<CursorThemeName> for String {
    fn from(value: CursorThemeName) -> Self {
        value.0
    }
}

/// Resolution source for the active Hyprcursor / XCursor theme.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CursorThemeSource {
    #[default]
    ThemeDefault,
    CustomTheme {
        name: CursorThemeName,
    },
}

/// Optional declarative widgets styling profile embedded in `manifest.json` v2.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThemeWidgetsProfile {
    #[serde(default)]
    pub surface_style: WidgetSurfaceStyle,
    #[serde(default)]
    pub gauge_style: WidgetGaugeStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_quote: Option<ClockQuote>,
    #[serde(default)]
    pub accent_glow: WidgetGlowLevel,
    #[serde(default)]
    pub visualizer_style: VisualizerStyle,
}

/// Origin of wallpaper widget visual styling (`ThemeDefault` follows active theme, `CustomOverride` persists user choice).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WidgetStyleSource {
    #[default]
    ThemeDefault,
    CustomOverride {
        surface_style: WidgetSurfaceStyle,
        gauge_style: WidgetGaugeStyle,
        accent_glow: WidgetGlowLevel,
    },
}

/// Origin of the wallpaper clock quote (`ThemeDefault` follows active theme's `default_quote`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", content = "quote", rename_all = "snake_case")]
pub enum ClockQuoteSource {
    #[default]
    ThemeDefault,
    CustomOverride(ClockQuote),
}

/// Effective resolved widget appearance transmitted atomically to Quickshell.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResolvedWidgetAppearance {
    #[serde(default)]
    pub surface_style: WidgetSurfaceStyle,
    #[serde(default)]
    pub gauge_style: WidgetGaugeStyle,
    #[serde(default)]
    pub clock_quote: ClockQuote,
    #[serde(default)]
    pub glow_level: WidgetGlowLevel,
    #[serde(default)]
    pub visualizer_style: VisualizerStyle,
}

/// Configuration for the wallpaper typographic clock widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClockWidgetConfig {
    #[serde(default)]
    pub enabled: WidgetToggle,
    #[serde(default = "default_clock_anchor")]
    pub anchor: WidgetAnchor,
    #[serde(default)]
    pub scale: WidgetScale,
    #[serde(default)]
    pub format: ClockFormat,
    #[serde(default)]
    pub quote_source: ClockQuoteSource,
}

const fn default_clock_anchor() -> WidgetAnchor {
    WidgetAnchor::TopRight
}

impl Default for ClockWidgetConfig {
    fn default() -> Self {
        Self {
            enabled: WidgetToggle::Enabled,
            anchor: default_clock_anchor(),
            scale: WidgetScale::default(),
            format: ClockFormat::Hour24,
            quote_source: ClockQuoteSource::ThemeDefault,
        }
    }
}

/// Configuration for the wallpaper compact CPU/RAM/GPU telemetry widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HardwareWidgetConfig {
    #[serde(default)]
    pub enabled: WidgetToggle,
    #[serde(default = "default_hardware_anchor")]
    pub anchor: WidgetAnchor,
    #[serde(default)]
    pub scale: WidgetScale,
}

const fn default_hardware_anchor() -> WidgetAnchor {
    WidgetAnchor::BottomLeft
}

impl Default for HardwareWidgetConfig {
    fn default() -> Self {
        Self {
            enabled: WidgetToggle::Enabled,
            anchor: default_hardware_anchor(),
            scale: WidgetScale::default(),
        }
    }
}

/// Origin of the animated desktop pet sprite (zero `bool` flags).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", content = "path", rename_all = "snake_case")]
pub enum PetAssetSource {
    /// Automatically uses the active theme's `default_pet` (or built-in adaptive sprite fallback).
    #[default]
    ThemeDefault,
    /// User-selected `.gif` or `.webp` override persisting across theme switches.
    CustomOverride(PetAssetPath),
}

/// Configuration for the animated GIF/WebP desktop pet companion widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PetWidgetConfig {
    #[serde(default)]
    pub enabled: WidgetToggle,
    #[serde(default)]
    pub asset_source: PetAssetSource,
    #[serde(default)]
    pub motion_mode: PetMotionMode,
    #[serde(default)]
    pub speed: PetSpeed,
    #[serde(default)]
    pub scale: WidgetScale,
    #[serde(default = "default_pet_anchor")]
    pub anchor: WidgetAnchor,
}

const fn default_pet_anchor() -> WidgetAnchor {
    WidgetAnchor::BottomCenter
}

impl Default for PetWidgetConfig {
    fn default() -> Self {
        Self {
            enabled: WidgetToggle::Enabled,
            asset_source: PetAssetSource::ThemeDefault,
            motion_mode: PetMotionMode::PatrolBottom,
            speed: PetSpeed::default(),
            scale: WidgetScale::default(),
            anchor: default_pet_anchor(),
        }
    }
}

const fn default_disabled_widget() -> WidgetToggle {
    WidgetToggle::Disabled
}

/// Strongly typed catalog of all 10 native Rust-managed desktop widgets.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    Clock,
    SystemHardware,
    MediaPlayer,
    NetworkMonitor,
    AudioVisualizer,
    Weather,
    QuickNotes,
    Calendar,
    FocusTimer,
    ThemePet,
}

impl WidgetKind {
    /// Complete deterministic catalog order of all 10 native widgets.
    pub const ALL: [Self; 10] = [
        Self::Clock,
        Self::SystemHardware,
        Self::MediaPlayer,
        Self::NetworkMonitor,
        Self::AudioVisualizer,
        Self::Weather,
        Self::QuickNotes,
        Self::Calendar,
        Self::FocusTimer,
        Self::ThemePet,
    ];

    /// Canonical snake_case identifier used across IPC and QML.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Clock => "clock",
            Self::SystemHardware => "system_hardware",
            Self::MediaPlayer => "media_player",
            Self::NetworkMonitor => "network_monitor",
            Self::AudioVisualizer => "audio_visualizer",
            Self::Weather => "weather",
            Self::QuickNotes => "quick_notes",
            Self::Calendar => "calendar",
            Self::FocusTimer => "focus_timer",
            Self::ThemePet => "theme_pet",
        }
    }
}

impl fmt::Display for WidgetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for WidgetKind {
    type Err = ProtocolError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "clock" => Ok(Self::Clock),
            "system_hardware" | "hardware" | "system" => Ok(Self::SystemHardware),
            "media_player" | "media" => Ok(Self::MediaPlayer),
            "network_monitor" | "network" => Ok(Self::NetworkMonitor),
            "audio_visualizer" | "visualizer" => Ok(Self::AudioVisualizer),
            "weather" => Ok(Self::Weather),
            "quick_notes" | "notes" => Ok(Self::QuickNotes),
            "calendar" => Ok(Self::Calendar),
            "focus_timer" | "pomodoro" => Ok(Self::FocusTimer),
            "theme_pet" | "pet" => Ok(Self::ThemePet),
            other => Err(ProtocolError::InvalidWidgetKind(other.to_owned())),
        }
    }
}

/// Explicit per-widget visibility on the desktop canvas (zero bare `bool` flags).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WidgetVisibility {
    #[default]
    Visible,
    Hidden,
}

impl WidgetVisibility {
    /// Returns `true` when the widget should render on the desktop.
    #[must_use]
    pub const fn is_visible(self) -> bool {
        matches!(self, Self::Visible)
    }

    /// Converts visibility into a [`WidgetToggle`].
    #[must_use]
    pub const fn as_toggle(self) -> WidgetToggle {
        match self {
            Self::Visible => WidgetToggle::Enabled,
            Self::Hidden => WidgetToggle::Disabled,
        }
    }
}

/// Explicit desktop widget interactive drag-and-drop edit mode state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EditModeState {
    Active,
    #[default]
    Inactive,
}

impl EditModeState {
    /// Returns `true` when widget drag-and-drop edit mode is active.
    #[must_use]
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Active)
    }
}

/// One-click curated desktop widget layout presets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WidgetLayoutPreset {
    #[default]
    AetherClassic,
    MinimalFocus,
    SystemMonitor,
    CleanCanvas,
}

impl WidgetLayoutPreset {
    /// Canonical snake_case preset identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AetherClassic => "aether_classic",
            Self::MinimalFocus => "minimal_focus",
            Self::SystemMonitor => "system_monitor",
            Self::CleanCanvas => "clean_canvas",
        }
    }
}

impl fmt::Display for WidgetLayoutPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for WidgetLayoutPreset {
    type Err = ProtocolError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "aether_classic" | "aether-classic" | "classic" => Ok(Self::AetherClassic),
            "minimal_focus" | "minimal-focus" | "focus" => Ok(Self::MinimalFocus),
            "system_monitor" | "system-monitor" | "monitor" => Ok(Self::SystemMonitor),
            "clean_canvas" | "clean-canvas" | "clean" => Ok(Self::CleanCanvas),
            other => Err(ProtocolError::InvalidWidgetLayoutPreset(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RawWidgetPlacement {
    kind: WidgetKind,
    x_permille: u16,
    y_permille: u16,
    #[serde(default = "default_placement_scale")]
    scale_percent: u16,
    #[serde(default)]
    visibility: WidgetVisibility,
}

const fn default_placement_scale() -> u16 {
    WidgetPlacement::DEFAULT_SCALE_PERCENT
}

/// Validated resolution-independent placement for a desktop widget inside the safe area.
/// Coordinates use permille integers (`0..=1000`) and scale percentage (`75..=175`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "RawWidgetPlacement", into = "RawWidgetPlacement")]
pub struct WidgetPlacement {
    pub kind: WidgetKind,
    pub x_permille: u16,
    pub y_permille: u16,
    pub scale_percent: u16,
    pub visibility: WidgetVisibility,
}

impl WidgetPlacement {
    /// Maximum normalized coordinate inside the safe area (`1000` = 100%).
    pub const MAX_PERMILLE: u16 = 1000;
    /// Minimum safe per-widget scale percentage.
    pub const MIN_SCALE_PERCENT: u16 = 75;
    /// Maximum safe per-widget scale percentage.
    pub const MAX_SCALE_PERCENT: u16 = 175;
    /// Standard default widget scale percentage.
    pub const DEFAULT_SCALE_PERCENT: u16 = 100;

    /// Validates and constructs a [`WidgetPlacement`].
    pub const fn new(
        kind: WidgetKind,
        x_permille: u16,
        y_permille: u16,
        scale_percent: u16,
        visibility: WidgetVisibility,
    ) -> Result<Self, ProtocolError> {
        if x_permille > Self::MAX_PERMILLE {
            return Err(ProtocolError::InvalidWidgetPlacementCoord(x_permille));
        }
        if y_permille > Self::MAX_PERMILLE {
            return Err(ProtocolError::InvalidWidgetPlacementCoord(y_permille));
        }
        if scale_percent < Self::MIN_SCALE_PERCENT || scale_percent > Self::MAX_SCALE_PERCENT {
            return Err(ProtocolError::InvalidWidgetPlacementScale(scale_percent));
        }
        Ok(Self {
            kind,
            x_permille,
            y_permille,
            scale_percent,
            visibility,
        })
    }
}

impl TryFrom<RawWidgetPlacement> for WidgetPlacement {
    type Error = ProtocolError;

    fn try_from(raw: RawWidgetPlacement) -> Result<Self, Self::Error> {
        Self::new(
            raw.kind,
            raw.x_permille,
            raw.y_permille,
            raw.scale_percent,
            raw.visibility,
        )
    }
}

impl From<WidgetPlacement> for RawWidgetPlacement {
    fn from(value: WidgetPlacement) -> Self {
        Self {
            kind: value.kind,
            x_permille: value.x_permille,
            y_permille: value.y_permille,
            scale_percent: value.scale_percent,
            visibility: value.visibility,
        }
    }
}

/// Default `AetherClassic` normalized placements for all 10 native desktop widgets.
#[must_use]
pub fn default_widget_placements() -> Vec<WidgetPlacement> {
    vec![
        WidgetPlacement {
            kind: WidgetKind::SystemHardware,
            x_permille: 0,
            y_permille: 0,
            scale_percent: 100,
            visibility: WidgetVisibility::Visible,
        },
        WidgetPlacement {
            kind: WidgetKind::MediaPlayer,
            x_permille: 0,
            y_permille: 270,
            scale_percent: 100,
            visibility: WidgetVisibility::Visible,
        },
        WidgetPlacement {
            kind: WidgetKind::NetworkMonitor,
            x_permille: 0,
            y_permille: 520,
            scale_percent: 100,
            visibility: WidgetVisibility::Visible,
        },
        WidgetPlacement {
            kind: WidgetKind::AudioVisualizer,
            x_permille: 0,
            y_permille: 740,
            scale_percent: 100,
            visibility: WidgetVisibility::Visible,
        },
        WidgetPlacement {
            kind: WidgetKind::Clock,
            x_permille: 1000,
            y_permille: 0,
            scale_percent: 100,
            visibility: WidgetVisibility::Visible,
        },
        WidgetPlacement {
            kind: WidgetKind::Weather,
            x_permille: 1000,
            y_permille: 230,
            scale_percent: 100,
            visibility: WidgetVisibility::Hidden,
        },
        WidgetPlacement {
            kind: WidgetKind::QuickNotes,
            x_permille: 1000,
            y_permille: 280,
            scale_percent: 100,
            visibility: WidgetVisibility::Visible,
        },
        WidgetPlacement {
            kind: WidgetKind::Calendar,
            x_permille: 1000,
            y_permille: 590,
            scale_percent: 100,
            visibility: WidgetVisibility::Hidden,
        },
        WidgetPlacement {
            kind: WidgetKind::FocusTimer,
            x_permille: 500,
            y_permille: 0,
            scale_percent: 100,
            visibility: WidgetVisibility::Hidden,
        },
        WidgetPlacement {
            kind: WidgetKind::ThemePet,
            x_permille: 500,
            y_permille: 1000,
            scale_percent: 100,
            visibility: WidgetVisibility::Visible,
        },
    ]
}

/// Persisted configuration for all Rust-managed wallpaper desktop widgets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DesktopWidgetsConfig {
    #[serde(default)]
    pub enabled: WidgetToggle,
    #[serde(default)]
    pub style_source: WidgetStyleSource,
    #[serde(default)]
    pub clock_widget: ClockWidgetConfig,
    #[serde(default)]
    pub hardware_widget: HardwareWidgetConfig,
    #[serde(default)]
    pub media_widget: WidgetToggle,
    #[serde(default)]
    pub network_widget: WidgetToggle,
    #[serde(default)]
    pub visualizer_widget: WidgetToggle,
    #[serde(default)]
    pub visualizer_style: VisualizerStyle,
    #[serde(default = "default_disabled_widget")]
    pub weather_widget: WidgetToggle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather_location: Option<WeatherLocation>,
    #[serde(default)]
    pub notes_widget: WidgetToggle,
    #[serde(default = "default_disabled_widget")]
    pub calendar_widget: WidgetToggle,
    #[serde(default = "default_disabled_widget")]
    pub focus_timer_widget: WidgetToggle,
    #[serde(default)]
    pub pet_widget: PetWidgetConfig,
    #[serde(default)]
    pub active_preset: WidgetLayoutPreset,
    #[serde(default = "default_widget_placements")]
    pub placements: Vec<WidgetPlacement>,
    #[serde(default)]
    pub auto_suspend_in_gaming: WidgetToggle,
}

impl Default for DesktopWidgetsConfig {
    fn default() -> Self {
        Self {
            enabled: WidgetToggle::Enabled,
            style_source: WidgetStyleSource::ThemeDefault,
            clock_widget: ClockWidgetConfig::default(),
            hardware_widget: HardwareWidgetConfig::default(),
            media_widget: WidgetToggle::Enabled,
            network_widget: WidgetToggle::Enabled,
            visualizer_widget: WidgetToggle::Enabled,
            visualizer_style: VisualizerStyle::ThemeDefault,
            weather_widget: WidgetToggle::Disabled,
            weather_location: None,
            notes_widget: WidgetToggle::Enabled,
            calendar_widget: WidgetToggle::Disabled,
            focus_timer_widget: WidgetToggle::Disabled,
            pet_widget: PetWidgetConfig::default(),
            active_preset: WidgetLayoutPreset::AetherClassic,
            placements: default_widget_placements(),
            auto_suspend_in_gaming: WidgetToggle::Enabled,
        }
    }
}

/// Maximum number of recent desktop notifications retained in `aetherd` RAM history.
pub const MAX_NOTIFICATION_HISTORY: usize = 30;

/// Freedesktop notification urgency level without raw numeric codes or `bool` flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationUrgency {
    Low,
    #[default]
    Normal,
    Critical,
}

/// Read/unread tracking status for persisted notification history items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadStatus {
    #[default]
    Unread,
    Read,
}

/// Delivery disposition computed by `aetherd` based on active `NotificationMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationDisposition {
    DisplayAndStore,
    StoreSilently,
}

/// Bounded in-RAM desktop notification entry displayed in `ControlCenterPopover`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StoredNotification {
    pub id: u64,
    pub app_name: String,
    pub summary: String,
    pub body: String,
    #[serde(default)]
    pub urgency: NotificationUrgency,
    pub timestamp_unix: u64,
    #[serde(default)]
    pub read: ReadStatus,
}

#[cfg(test)]
mod cursor_and_visualizer_tests {
    use super::*;

    #[test]
    fn cursor_size_accepts_lower_bound() {
        assert_eq!(CursorSize::new(16).map(CursorSize::value).ok(), Some(16));
    }

    #[test]
    fn cursor_size_accepts_upper_bound() {
        assert_eq!(CursorSize::new(64).map(CursorSize::value).ok(), Some(64));
    }

    #[test]
    fn cursor_size_rejects_below_minimum() {
        assert!(CursorSize::new(15).is_err());
    }

    #[test]
    fn cursor_size_rejects_above_maximum() {
        assert!(CursorSize::new(65).is_err());
    }

    #[test]
    fn cursor_theme_name_rejects_path_traversal() {
        assert!(CursorThemeName::new("../evil").is_err());
    }

    #[test]
    fn cursor_theme_source_defaults_to_theme_default() {
        assert_eq!(
            CursorThemeSource::default(),
            CursorThemeSource::ThemeDefault
        );
    }

    #[test]
    fn visualizer_style_resolves_luminous_glass_to_liquid_wave() {
        assert_eq!(
            VisualizerStyle::ThemeDefault.resolve_for_surface(WidgetSurfaceStyle::LuminousGlass),
            VisualizerStyle::LiquidWave
        );
    }

    #[test]
    fn visualizer_style_resolves_technical_frame_to_harmonic_bars() {
        assert_eq!(
            VisualizerStyle::ThemeDefault.resolve_for_surface(WidgetSurfaceStyle::TechnicalFrame),
            VisualizerStyle::HarmonicBars
        );
    }

    #[test]
    fn visualizer_style_resolves_frosted_minimal_to_minimal_line() {
        assert_eq!(
            VisualizerStyle::ThemeDefault.resolve_for_surface(WidgetSurfaceStyle::FrostedMinimal),
            VisualizerStyle::MinimalLine
        );
    }

    #[test]
    fn widget_placement_accepts_upper_permille_and_scale_bounds() {
        let placement = WidgetPlacement::new(
            WidgetKind::Clock,
            1000,
            1000,
            175,
            WidgetVisibility::Visible,
        );
        assert!(placement.is_ok());
    }

    #[test]
    fn widget_placement_rejects_x_permille_above_1000() {
        let placement =
            WidgetPlacement::new(WidgetKind::Clock, 1001, 500, 100, WidgetVisibility::Visible);
        assert!(placement.is_err());
    }

    #[test]
    fn widget_placement_rejects_y_permille_above_1000() {
        let placement = WidgetPlacement::new(
            WidgetKind::Calendar,
            500,
            1001,
            100,
            WidgetVisibility::Visible,
        );
        assert!(placement.is_err());
    }

    #[test]
    fn widget_placement_rejects_scale_below_75() {
        let placement = WidgetPlacement::new(
            WidgetKind::FocusTimer,
            500,
            500,
            74,
            WidgetVisibility::Visible,
        );
        assert!(placement.is_err());
    }

    #[test]
    fn widget_placement_rejects_scale_above_175() {
        let placement = WidgetPlacement::new(
            WidgetKind::FocusTimer,
            500,
            500,
            176,
            WidgetVisibility::Visible,
        );
        assert!(placement.is_err());
    }
}
