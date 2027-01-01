use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::productivity::ClockQuote;
use super::widget_primitives::{
    ClockFormat, PetAssetPath, PetMotionMode, PetSpeed, VisualizerStyle, WidgetAnchor,
    WidgetGaugeStyle, WidgetGlowLevel, WidgetScale, WidgetSurfaceStyle, WidgetToggle,
};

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClockSilhouetteStyle {
    #[default]
    Auto,
    None,
    Scallop,
    Seal,
    Prism,
    PixelBubble,
}

impl ClockSilhouetteStyle {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::None => "none",
            Self::Scallop => "scallop",
            Self::Seal => "seal",
            Self::Prism => "prism",
            Self::PixelBubble => "pixel_bubble",
        }
    }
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
    #[serde(default)]
    pub silhouette: ClockSilhouetteStyle,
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
            silhouette: ClockSilhouetteStyle::Auto,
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
    #[serde(default = "default_true")]
    pub reactions_enabled: bool,
}

const fn default_true() -> bool {
    true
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
            reactions_enabled: true,
        }
    }
}

pub(super) const fn default_disabled_widget() -> WidgetToggle {
    WidgetToggle::Disabled
}
