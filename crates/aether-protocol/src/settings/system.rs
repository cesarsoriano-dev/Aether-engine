//! Keyboard, night light, performance profile, pointer, language, bar, and network settings.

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

impl fmt::Display for UiLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_code())
    }
}
