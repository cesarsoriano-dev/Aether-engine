use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct KeyboardLayout(String);

impl KeyboardLayout {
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

    #[must_use]
    pub fn default_layout() -> Self {
        Self("us".to_owned())
    }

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

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u16", into = "u16")]
pub struct ColorTemperature(u16);

impl ColorTemperature {
    pub const MIN_KELVIN: u16 = 2500;
    pub const MAX_KELVIN: u16 = 6500;
    pub const WARM_PRESET_KELVIN: u16 = 3400;
    pub const READING_PRESET_KELVIN: u16 = 4200;

    pub const fn new(kelvin: u16) -> Result<Self, ProtocolError> {
        if kelvin >= Self::MIN_KELVIN && kelvin <= Self::MAX_KELVIN {
            Ok(Self(kelvin))
        } else {
            Err(ProtocolError::InvalidColorTemperature(kelvin))
        }
    }

    #[must_use]
    pub const fn warm() -> Self {
        Self(Self::WARM_PRESET_KELVIN)
    }

    #[must_use]
    pub const fn reading() -> Self {
        Self(Self::READING_PRESET_KELVIN)
    }

    #[must_use]
    pub const fn neutral() -> Self {
        Self(Self::MAX_KELVIN)
    }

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", content = "temperature", rename_all = "snake_case")]
pub enum NightLightState {
    #[default]
    Disabled,
    Enabled(ColorTemperature),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceProfile {
    PowerSaver,
    #[default]
    Balanced,
    Performance,
}

impl PerformanceProfile {
    #[must_use]
    pub const fn as_dbus_profile(self) -> &'static str {
        match self {
            Self::PowerSaver => "power-saver",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PointerAccelProfile {
    #[default]
    Adaptive,
    Flat,
}

impl PointerAccelProfile {
    #[must_use]
    pub const fn as_compositor_token(self) -> &'static str {
        match self {
            Self::Adaptive => "adaptive",
            Self::Flat => "flat",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationMode {
    #[default]
    Normal,
    DoNotDisturb,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CaffeineMode {
    #[default]
    Inactive,
    Active,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SettingsHubState {
    #[default]
    Hidden,
    Visible,
}

impl SettingsHubState {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Hidden => Self::Visible,
            Self::Visible => Self::Hidden,
        }
    }
}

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
    #[serde(rename = "ja")]
    Ja,
    #[serde(
        rename = "zh-CN",
        alias = "zh-cn",
        alias = "zh_cn",
        alias = "zh_CN",
        alias = "zh-Hans",
        alias = "zh-hans",
        alias = "zh"
    )]
    ZhCn,
    #[serde(rename = "ko")]
    Ko,
    #[serde(rename = "ru")]
    Ru,
    #[serde(rename = "pl")]
    Pl,
    #[serde(rename = "tr")]
    Tr,
    #[serde(rename = "ar")]
    Ar,
}

impl UiLanguage {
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
            Self::Ja => "ja",
            Self::ZhCn => "zh-CN",
            Self::Ko => "ko",
            Self::Ru => "ru",
            Self::Pl => "pl",
            Self::Tr => "tr",
            Self::Ar => "ar",
        }
    }

    #[must_use]
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Ar)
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
            "ja" | "ja-jp" | "ja_jp" => Ok(Self::Ja),
            "zh" | "zh-cn" | "zh_cn" | "zh-hans" | "zh_hans" | "zh-sg" | "zh_sg" => Ok(Self::ZhCn),
            "ko" | "ko-kr" | "ko_kr" => Ok(Self::Ko),
            "ru" | "ru-ru" | "ru_ru" => Ok(Self::Ru),
            "pl" | "pl-pl" | "pl_pl" => Ok(Self::Pl),
            "tr" | "tr-tr" | "tr_tr" => Ok(Self::Tr),
            "ar" | "ar-sa" | "ar_sa" | "ar-eg" | "ar_eg" | "ar-ae" | "ar_ae" => Ok(Self::Ar),
            other => Err(ProtocolError::InvalidUiLanguage(other.to_owned())),
        }
    }
}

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarMaterialMode {
    #[default]
    Theme,
    Clean,
}

impl FromStr for BarMaterialMode {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "theme" | "auto" => Ok(Self::Theme),
            "clean" | "glass" | "glass_clean" => Ok(Self::Clean),
            other => Err(ProtocolError::InvalidBarMaterialMode(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NetworkConnectionState {
    #[default]
    Disconnected,
    Connected,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TemperatureUnit {
    #[default]
    Celsius,
    Fahrenheit,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WeekStartDay {
    #[default]
    Monday,
    Sunday,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegionalFormatSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_format: Option<super::widget_primitives::ClockFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temp_unit: Option<TemperatureUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week_start: Option<WeekStartDay>,
}

impl fmt::Display for UiLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_code())
    }
}
