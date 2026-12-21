//! GPU power state, desktop apps, overlays, dock, motion, sound, app integrations, and notifications.

use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

use super::system::PerformanceProfile;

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
