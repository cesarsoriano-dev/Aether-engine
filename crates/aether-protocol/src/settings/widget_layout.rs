//! Desktop widget catalog, free-placement layout presets, and root desktop widgets config.

use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

use super::productivity::WeatherLocation;
use super::widget_primitives::{VisualizerStyle, WidgetToggle};
use super::widget_profiles::{
    ClockWidgetConfig, HardwareWidgetConfig, PetWidgetConfig, WidgetStyleSource,
    default_disabled_widget,
};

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

#[cfg(test)]
mod widget_layout_tests {
    use super::*;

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
