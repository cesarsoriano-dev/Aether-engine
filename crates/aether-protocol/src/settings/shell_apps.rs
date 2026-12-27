use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

use super::system::PerformanceProfile;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GpuPowerState {
    #[default]
    SuspendedRtd3,
    Active,
}

#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct DesktopAppId(String);

impl DesktopAppId {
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OverlayVisibility {
    #[default]
    Hidden,
    Visible,
}

impl OverlayVisibility {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Hidden => Self::Visible,
            Self::Visible => Self::Hidden,
        }
    }
}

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MotionPreference {
    #[default]
    Full,
    Reduced,
    Disabled,
}

impl MotionPreference {
    pub const FULL_DURATION_MS: u32 = 180;
    pub const REDUCED_DURATION_MS: u32 = 90;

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperTransition {
    #[default]
    Auto,
    CrossfadeOrganic,
    RadialMist,
    PrismaticWipe,
    GlacialFracture,
    PixelDissolve,
    EclipseIris,
}

impl WallpaperTransition {
    #[must_use]
    pub const fn as_shader_name(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::CrossfadeOrganic => Some("crossfade_organic"),
            Self::RadialMist => Some("radial_mist"),
            Self::PrismaticWipe => Some("prismatic_wipe"),
            Self::GlacialFracture => Some("glacial_fracture"),
            Self::PixelDissolve => Some("pixel_dissolve"),
            Self::EclipseIris => Some("eclipse_iris"),
        }
    }
}

impl FromStr for WallpaperTransition {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "crossfade_organic" | "crossfade" | "organic" | "smooth_dissolve" => {
                Ok(Self::CrossfadeOrganic)
            }
            "radial_mist" | "radial" | "mist" => Ok(Self::RadialMist),
            "prismatic_wipe" | "prismatic" | "wipe" => Ok(Self::PrismaticWipe),
            "glacial_fracture" | "glacial" | "fracture" => Ok(Self::GlacialFracture),
            "pixel_dissolve" | "pixel" | "bayer" => Ok(Self::PixelDissolve),
            "eclipse_iris" | "eclipse" | "iris" => Ok(Self::EclipseIris),
            other => Err(ProtocolError::InvalidWallpaperTransition(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GameModeState {
    #[default]
    Inactive,
    Active,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SoundEffectsMode {
    #[default]
    Enabled,
    Muted,
}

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ZenAmbientSound {
    #[default]
    Off,
    BrownNoise,
    SoftRain,
}

impl ZenAmbientSound {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::BrownNoise => "brown_noise",
            Self::SoftRain => "soft_rain",
        }
    }

    #[must_use]
    pub const fn cache_filename(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::BrownNoise => Some("zen_brown_noise.wav"),
            Self::SoftRain => Some("zen_soft_rain.wav"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationTier {
    SystemStandard,
    DetectedApp,
}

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
    Konsole,
    Neovim,
    Zed,
    Helix,
    Vscode,
    Btop,
    Firefox,
    Zen,
    Spicetify,
    Vesktop,
    Obsidian,
    Zellij,
    Tmux,
    Starship,
}

impl AppIntegrationTarget {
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
            Self::Konsole => "Konsole",
            Self::Neovim => "Neovim",
            Self::Zed => "Zed",
            Self::Helix => "Helix",
            Self::Vscode => "VS Code",
            Self::Btop => "btop",
            Self::Firefox => "Firefox",
            Self::Zen => "Zen Browser",
            Self::Spicetify => "Spicetify",
            Self::Vesktop => "Vesktop",
            Self::Obsidian => "Obsidian",
            Self::Zellij => "Zellij",
            Self::Tmux => "tmux",
            Self::Starship => "Starship",
        }
    }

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
            | Self::Konsole
            | Self::Neovim
            | Self::Zed
            | Self::Helix
            | Self::Vscode
            | Self::Btop
            | Self::Firefox
            | Self::Zen
            | Self::Spicetify
            | Self::Vesktop
            | Self::Obsidian
            | Self::Zellij
            | Self::Tmux
            | Self::Starship => IntegrationTier::DetectedApp,
        }
    }

    #[must_use]
    pub const fn is_opt_in_only(self) -> bool {
        matches!(self, Self::Starship)
    }

    #[must_use]
    pub const fn is_layer3(self) -> bool {
        matches!(
            self,
            Self::Firefox
                | Self::Zen
                | Self::Spicetify
                | Self::Vesktop
                | Self::Obsidian
                | Self::Zellij
                | Self::Tmux
                | Self::Starship
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationPresence {
    InstalledAndLinked,
    InstalledPending,
    NotInstalled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AppIntegrationEntry {
    pub target: AppIntegrationTarget,
    pub tier: IntegrationTier,
    pub presence: IntegrationPresence,
    pub config_path: String,
    pub generated_path: String,
    #[serde(default)]
    pub opt_in_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

pub const MAX_NOTIFICATION_HISTORY: usize = 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationUrgency {
    Low,
    #[default]
    Normal,
    Critical,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadStatus {
    #[default]
    Unread,
    Read,
}

pub const MAX_NOTIFICATION_RULES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationDisposition {
    DisplayAndStore,
    StoreSilently,
    Drop,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationRuleAction {
    #[default]
    StoreSilently,
    Drop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotificationRule {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_filter: Option<String>,
    pub keyword: String,
    #[serde(default)]
    pub action: NotificationRuleAction,
    #[serde(default = "default_rule_enabled")]
    pub enabled: bool,
}

const fn default_rule_enabled() -> bool {
    true
}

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuthFailureTelemetry {
    #[serde(default)]
    pub count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_failed_unix: Option<u64>,
}
