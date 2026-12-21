//! Audio spectrum visualizer state and Hyprcursor / XCursor configuration contracts.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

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

#[cfg(test)]
mod cursor_and_visualizer_tests {
    use super::*;
    use crate::settings::{VisualizerStyle, WidgetSurfaceStyle};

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
}
