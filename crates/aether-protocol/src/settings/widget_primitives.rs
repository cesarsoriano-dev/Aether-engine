//! Core widget value objects, anchor/scale/motion primitives, and surface styling enums.

use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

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
