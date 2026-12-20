//! Hardened NDJSON IPC protocol contracts for `aetherd`, `aetherctl`, and Quickshell.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::error::ProtocolError;
use crate::manifest::{AccentMode, GeometryConfig, PaletteHarmony, ThemeMode};
use crate::screenshot::{
    AnnotationOp, CropRect, ScreenshotCaptureMode, ScreenshotExportAction, ScreenshotSessionInfo,
};
use crate::settings::{
    AppIntegrationEntry, AudioPlaybackState, AudioSpectrumState, BarPosition, BarStyle,
    CaffeineMode, CalendarEventDraft, CalendarEventItem, ClockQuote, CursorSize, CursorThemeSource,
    DesktopAppId, DesktopWidgetsConfig, DesktopWidgetsSuspendReason, DockVisibilityMode,
    EditModeState, GameModeState, GpuPowerState, KeyboardLayout, MotionPreference,
    NetworkConnectionState, NightLightState, NotificationDisposition, NotificationMode,
    NotificationUrgency, OverlayVisibility, PerformanceProfile, PetAssetSource,
    PointerAccelProfile, QuickNoteDraft, QuickNoteItem, QuickNoteText, ResolvedWidgetAppearance,
    SettingsHubState, SoundEffectsMode, StoredNotification, SystemSoundEvent, UiLanguage,
    VisualizerStyle, WeatherFetchState, WeatherLocation, WeatherSnapshot, WidgetGaugeStyle,
    WidgetGlowLevel, WidgetKind, WidgetLayoutPreset, WidgetPlacement, WidgetSurfaceStyle,
};
use crate::types::{HexColor, MonitorName, SafeRelativePath, ThemeId, WidgetId, WindowId};

/// Current IPC wire protocol version.
pub const IPC_PROTOCOL_VERSION: u32 = 1;

/// Maximum allowed size of a single NDJSON frame (64 KiB).
pub const MAX_IPC_FRAME_BYTES: usize = 64 * 1024;

/// Format classification for per-monitor wallpapers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperKind {
    Static,
    AnimatedWebp,
    AnimatedGif,
    Video,
}

/// Active wallpaper state tracked independently per monitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WallpaperState {
    pub path: SafeRelativePath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_path: Option<String>,
    pub kind: WallpaperKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blake3_hash: Option<String>,
    pub paused: bool,
}

/// Wallpaper variant discovered under `themes/<active_theme>/wallpapers/` with optional
/// pre-generated BLAKE3 `.webp` thumbnail path in `$XDG_CACHE_HOME/aether/thumbs/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WallpaperVariant {
    pub path: SafeRelativePath,
    pub kind: WallpaperKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_path: Option<String>,
}

/// Hardware telemetry snapshot displayed in the floating bar without spawning idle shell scripts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SystemMetrics {
    pub cpu_percent: u8,
    pub ram_used_mib: u32,
    pub ram_total_mib: u32,
    pub ram_percent: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_temp_c: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_temp_c: Option<i16>,
    #[serde(default)]
    pub gpu_state: GpuPowerState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_percent: Option<u8>,
    #[serde(default)]
    pub net_rx_kib_s: u32,
    #[serde(default)]
    pub net_tx_kib_s: u32,
    #[serde(default)]
    pub net_state: NetworkConnectionState,
}

/// Single top-process metric entry returned on-demand by `GetSystemDetails`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcessMetricEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_percent_tenths: u16,
    pub mem_mib: u32,
}

/// Active network interface details returned on-demand by `GetSystemDetails`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkDetailSnapshot {
    pub interface_name: String,
    pub ipv4: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
    pub rx_kib_s: u32,
    pub tx_kib_s: u32,
}

/// Ephemeral OSD overlay category (`volume` | `brightness`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OsdKind {
    Volume,
    Brightness,
}

/// Summary metadata for an installed theme under `themes/<id>/` displayed in `ThemePickerPopover`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThemeSummary {
    pub id: ThemeId,
    pub name: String,
    pub author: String,
    pub mode: ThemeMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_wallpaper_thumb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tertiary_color: Option<HexColor>,
    #[serde(default)]
    pub harmony: PaletteHarmony,
}

/// Full atomic snapshot of daemon state (`active_state.json` and `FullStateSnapshot`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActiveState {
    pub protocol_version: u32,
    pub state_revision: u64,
    pub active_theme: ThemeId,
    pub mode: ThemeMode,
    pub accent_color: HexColor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_color: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tertiary_color: Option<HexColor>,
    #[serde(default)]
    pub palette_harmony: PaletteHarmony,
    #[serde(default)]
    pub accents: Vec<HexColor>,
    #[serde(default)]
    pub accent_slots: Vec<HexColor>,
    #[serde(default)]
    pub accent_text_slots: Vec<HexColor>,
    #[serde(default)]
    pub accent_mode: AccentMode,
    #[serde(default = "default_active_geometry")]
    pub geometry: GeometryConfig,
    pub wallpapers: BTreeMap<MonitorName, WallpaperState>,
    #[serde(default)]
    pub available_wallpapers: Vec<WallpaperVariant>,
    #[serde(default)]
    pub available_themes: Vec<ThemeSummary>,
    #[serde(default)]
    pub eco_mode: bool,
    #[serde(default)]
    pub serial_ports: Vec<String>,
    #[serde(default)]
    pub keyboard_layout: KeyboardLayout,
    #[serde(default)]
    pub night_light: NightLightState,
    #[serde(default)]
    pub performance_profile: PerformanceProfile,
    #[serde(default)]
    pub pointer_accel: PointerAccelProfile,
    #[serde(default)]
    pub notification_mode: NotificationMode,
    #[serde(default)]
    pub caffeine_mode: CaffeineMode,
    #[serde(default)]
    pub settings_hub: SettingsHubState,
    #[serde(default = "default_active_workspace")]
    pub active_workspace: u32,
    #[serde(default = "default_occupied_workspaces")]
    pub occupied_workspaces: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_window_class: Option<String>,
    #[serde(default)]
    pub ui_language: UiLanguage,
    #[serde(default)]
    pub launcher: OverlayVisibility,
    #[serde(default)]
    pub clipboard: OverlayVisibility,
    #[serde(default)]
    pub wallpaper_picker: OverlayVisibility,
    #[serde(default)]
    pub session_overlay: OverlayVisibility,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshot_session: Option<ScreenshotSessionInfo>,
    #[serde(default)]
    pub widget_gallery: OverlayVisibility,
    #[serde(default)]
    pub widget_edit_mode: EditModeState,
    #[serde(default)]
    pub favorite_apps: Vec<DesktopAppId>,
    #[serde(default = "default_pinned_dock_apps")]
    pub pinned_dock_apps: Vec<DesktopAppId>,
    #[serde(default)]
    pub dock_mode: DockVisibilityMode,
    #[serde(default)]
    pub motion_preference: MotionPreference,
    #[serde(default = "default_effective_motion_ms")]
    pub effective_motion_ms: u32,
    #[serde(default)]
    pub sound_effects_mode: SoundEffectsMode,
    #[serde(default)]
    pub game_mode: GameModeState,
    #[serde(default)]
    pub app_integrations: Vec<AppIntegrationEntry>,
    #[serde(default)]
    pub desktop_widgets: DesktopWidgetsConfig,
    #[serde(default)]
    pub desktop_widgets_state: DesktopWidgetsSuspendReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_pet_asset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_fetch_asset: Option<String>,
    #[serde(default)]
    pub resolved_widget_style: WidgetSurfaceStyle,
    #[serde(default)]
    pub resolved_gauge_style: WidgetGaugeStyle,
    #[serde(default)]
    pub resolved_clock_quote: ClockQuote,
    #[serde(default)]
    pub resolved_glow_level: WidgetGlowLevel,
    #[serde(default)]
    pub resolved_visualizer_style: VisualizerStyle,
    #[serde(default)]
    pub cursor_size: CursorSize,
    #[serde(default)]
    pub cursor_theme_source: CursorThemeSource,
    #[serde(default)]
    pub resolved_cursor_theme: String,
    #[serde(default)]
    pub available_cursor_themes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallpaper_transition_shader: Option<String>,
    #[serde(default)]
    pub bar_style: BarStyle,
    #[serde(default)]
    pub bar_position: BarPosition,
    #[serde(default)]
    pub quick_notes: Vec<QuickNoteItem>,
    #[serde(default)]
    pub calendar_events: Vec<CalendarEventItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<WeatherSnapshot>,
    #[serde(default)]
    pub weather_state: WeatherFetchState,
    #[serde(default)]
    pub notifications: Vec<StoredNotification>,
    #[serde(default)]
    pub unread_notifications: usize,
}

const fn default_effective_motion_ms() -> u32 {
    MotionPreference::FULL_DURATION_MS
}

/// Sensible default pinned applications for the bottom floating dock.
#[must_use]
pub fn default_pinned_dock_apps() -> Vec<DesktopAppId> {
    [
        "firefox",
        "com.mitchellh.ghostty",
        "org.gnome.Nautilus",
        "code",
    ]
    .into_iter()
    .filter_map(|id| DesktopAppId::new(id).ok())
    .collect()
}

const fn default_active_workspace() -> u32 {
    1
}

fn default_occupied_workspaces() -> Vec<u32> {
    vec![1]
}

const fn default_active_geometry() -> GeometryConfig {
    GeometryConfig {
        rounding: 16,
        border_size: 2,
        gaps_in: 6,
        gaps_out: 12,
    }
}

/// Language-agnostic external widget payload rendered natively by Quickshell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WidgetUpdate {
    pub id: WidgetId,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<HexColor>,
}

/// Build Watcher status reported by `aetherctl watch` or Ghostty OSC 133 hooks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum BuildStatus {
    Running { command: String },
    Finished { command: String, exit_code: i32 },
}

/// Validation errors raised by the native Monitor Manager Value Objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MonitorConfigError {
    #[error("invalid refresh rate {0} mHz: must be within 1000..=1000000")]
    InvalidRefreshRate(u32),
    #[error("invalid monitor scale {0}/100: must be within 50..=300")]
    InvalidScale(u32),
}

/// Validated monitor refresh rate stored in millihertz (serialized as Hz, e.g. `144.0`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "f64", into = "f64")]
pub struct RefreshRate(u32);

impl RefreshRate {
    pub const MIN_MILLIHERTZ: u32 = 1_000;
    pub const MAX_MILLIHERTZ: u32 = 1_000_000;

    /// Validates a refresh rate expressed in millihertz.
    pub const fn from_millihertz(millihertz: u32) -> Result<Self, MonitorConfigError> {
        if millihertz < Self::MIN_MILLIHERTZ || millihertz > Self::MAX_MILLIHERTZ {
            return Err(MonitorConfigError::InvalidRefreshRate(millihertz));
        }
        Ok(Self(millihertz))
    }

    /// Validates a refresh rate expressed in (possibly fractional) Hz.
    pub fn from_hz(hz: f64) -> Result<Self, MonitorConfigError> {
        let millihertz = (hz * 1000.0).round();
        let within = (f64::from(Self::MIN_MILLIHERTZ)..=f64::from(Self::MAX_MILLIHERTZ))
            .contains(&millihertz);
        if !within {
            return Err(MonitorConfigError::InvalidRefreshRate(0));
        }
        let parsed = format!("{millihertz:.0}")
            .parse::<u32>()
            .map_err(|_| MonitorConfigError::InvalidRefreshRate(0))?;
        Self::from_millihertz(parsed)
    }

    /// Returns the inner millihertz value.
    #[must_use]
    pub const fn millihertz(self) -> u32 {
        self.0
    }

    /// Renders the compositor mode token with two decimals (e.g. `144.00`).
    #[must_use]
    pub fn as_mode_token(self) -> String {
        let centi = self.0.saturating_add(5) / 10;
        format!("{}.{:02}", centi / 100, centi % 100)
    }
}

impl TryFrom<f64> for RefreshRate {
    type Error = MonitorConfigError;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::from_hz(value)
    }
}

impl From<RefreshRate> for f64 {
    fn from(value: RefreshRate) -> Self {
        Self::from(value.0) / 1000.0
    }
}

/// Validated output scale factor stored in hundredths (`50..=300`, serialized as `1.25`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "f64", into = "f64")]
pub struct MonitorScale(u16);

impl MonitorScale {
    pub const MIN_HUNDREDTHS: u16 = 50;
    pub const MAX_HUNDREDTHS: u16 = 300;

    /// Validates a scale expressed in hundredths (`125` == `1.25`).
    pub const fn from_hundredths(hundredths: u16) -> Result<Self, MonitorConfigError> {
        if hundredths < Self::MIN_HUNDREDTHS || hundredths > Self::MAX_HUNDREDTHS {
            return Err(MonitorConfigError::InvalidScale(hundredths as u32));
        }
        Ok(Self(hundredths))
    }

    /// Validates a fractional scale factor, rounding to the nearest hundredth.
    pub fn from_factor(factor: f64) -> Result<Self, MonitorConfigError> {
        let hundredths = (factor * 100.0).round();
        let within = (f64::from(Self::MIN_HUNDREDTHS)..=f64::from(Self::MAX_HUNDREDTHS))
            .contains(&hundredths);
        if !within {
            return Err(MonitorConfigError::InvalidScale(0));
        }
        let parsed = format!("{hundredths:.0}")
            .parse::<u16>()
            .map_err(|_| MonitorConfigError::InvalidScale(0))?;
        Self::from_hundredths(parsed)
    }

    /// Returns the inner hundredths value.
    #[must_use]
    pub const fn hundredths(self) -> u16 {
        self.0
    }

    /// Renders the compositor scale token with two decimals (e.g. `1.25`).
    #[must_use]
    pub fn as_scale_token(self) -> String {
        format!("{}.{:02}", self.0 / 100, self.0 % 100)
    }
}

impl TryFrom<f64> for MonitorScale {
    type Error = MonitorConfigError;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::from_factor(value)
    }
}

impl From<MonitorScale> for f64 {
    fn from(value: MonitorScale) -> Self {
        Self::from(value.0) / 100.0
    }
}

/// Variable Refresh Rate policy (`misc:vrr` = 0 | 1 | 2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonitorVrrMode {
    #[default]
    Off,
    On,
    FullscreenOnly,
}

impl MonitorVrrMode {
    /// Returns the integer understood by the compositor.
    #[must_use]
    pub const fn as_compositor_value(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::On => 1,
            Self::FullscreenOnly => 2,
        }
    }

    /// Maps the compositor integer back into a policy (unknown values degrade to `Off`).
    #[must_use]
    pub const fn from_compositor_value(value: i64) -> Self {
        match value {
            1 => Self::On,
            2 | 3 => Self::FullscreenOnly,
            _ => Self::Off,
        }
    }
}

/// One unique resolution with its compatible refresh rates sorted from highest to lowest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MonitorModeGroup {
    pub width: u32,
    pub height: u32,
    pub refresh_rates: Vec<RefreshRate>,
}

/// Live snapshot of a connected output as reported by the compositor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MonitorInfo {
    pub name: MonitorName,
    pub description: String,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: RefreshRate,
    pub scale: MonitorScale,
    pub x: i32,
    pub y: i32,
    pub modes: Vec<MonitorModeGroup>,
}

/// Final outcome of a pending monitor configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonitorConfigOutcome {
    Confirmed,
    Reverted,
}

/// Client-to-daemon IPC command payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum IpcCommand {
    ApplyTheme {
        theme_id: ThemeId,
    },
    SetWallpaper {
        monitor: MonitorName,
        path: SafeRelativePath,
    },
    NextWallpaper {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        monitor: Option<MonitorName>,
    },
    SetEcoMode {
        enabled: bool,
    },
    GetSystemMetrics,
    GetState,
    SetWindowBorder {
        window_id: WindowId,
        color: HexColor,
    },
    RegisterWidget(WidgetUpdate),
    RemoveWidget {
        id: WidgetId,
    },
    ReportBuild(BuildStatus),
    ToggleSettingsHub,
    SetKeyboardLayout {
        layout: KeyboardLayout,
    },
    SetNightLight {
        state: NightLightState,
    },
    SetPerformanceProfile {
        profile: PerformanceProfile,
    },
    SetPointerAccel {
        profile: PointerAccelProfile,
    },
    SetNotificationMode {
        mode: NotificationMode,
    },
    SetCaffeineMode {
        mode: CaffeineMode,
    },
    SwitchWorkspace {
        id: u32,
    },
    MoveWindowToWorkspace {
        id: u32,
    },
    SetUiLanguage {
        language: UiLanguage,
    },
    ToggleLauncher,
    ToggleFavoriteApp {
        app_id: DesktopAppId,
    },
    SetPinnedDockApps {
        apps: Vec<DesktopAppId>,
    },
    SetDockMode {
        mode: DockVisibilityMode,
    },
    SetMotionPreference {
        preference: MotionPreference,
    },
    SetSoundEffectsMode {
        mode: SoundEffectsMode,
    },
    PlaySystemSound {
        event: SystemSoundEvent,
    },
    SyncAppIntegrations,
    GetAppIntegrationStatus,
    UpdateDesktopWidgetsConfig {
        config: Box<DesktopWidgetsConfig>,
    },
    SetDesktopPetAsset {
        source: PetAssetSource,
    },
    SetBarStyle {
        style: BarStyle,
    },
    SetBarPosition {
        position: BarPosition,
    },
    AddQuickNote {
        text: QuickNoteText,
    },
    SaveQuickNote {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<u64>,
        draft: QuickNoteDraft,
    },
    ToggleQuickNote {
        id: u64,
    },
    TogglePinQuickNote {
        id: u64,
    },
    RemoveQuickNote {
        id: u64,
    },
    SaveCalendarEvent {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<u64>,
        draft: CalendarEventDraft,
    },
    ToggleCalendarEvent {
        id: u64,
    },
    RemoveCalendarEvent {
        id: u64,
    },
    GetSystemDetails,
    TriggerOsd {
        kind: OsdKind,
        value: u8,
        #[serde(default)]
        muted: bool,
    },
    SetWeatherLocation {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        location: Option<WeatherLocation>,
    },
    RefreshWeather,
    RecordNotification {
        app_name: String,
        summary: String,
        body: String,
        #[serde(default)]
        urgency: NotificationUrgency,
    },
    DismissNotificationHistoryItem {
        id: u64,
    },
    ClearNotificationHistory,
    MarkNotificationsRead,
    SetCursorSize {
        size: CursorSize,
    },
    SetCursorTheme {
        source: CursorThemeSource,
    },
    SetAudioPlaybackState {
        state: AudioPlaybackState,
    },
    SetWidgetPlacement {
        placement: WidgetPlacement,
    },
    AddDesktopWidget {
        kind: WidgetKind,
    },
    RemoveDesktopWidget {
        kind: WidgetKind,
    },
    ApplyWidgetLayoutPreset {
        preset: WidgetLayoutPreset,
    },
    SetWidgetEditMode {
        state: EditModeState,
    },
    ToggleWidgetGallery,
    ToggleSessionOverlay,
    StartScreenshotSession {
        mode: ScreenshotCaptureMode,
    },
    CommitScreenshot {
        session_id: u64,
        crop: CropRect,
        #[serde(default)]
        annotations: Vec<AnnotationOp>,
        #[serde(default)]
        action: ScreenshotExportAction,
    },
    CancelScreenshot {
        session_id: u64,
    },
    RefreshMonitors,
    ApplyMonitorConfig {
        monitor: MonitorName,
        width: u32,
        height: u32,
        refresh_hz: RefreshRate,
        scale: MonitorScale,
        vrr: MonitorVrrMode,
    },
    ConfirmMonitorConfig,
    RevertMonitorConfig,
    ToggleClipboard,
    ToggleWallpaperPicker,
    LockSession,
    Ping,
}

/// Client-to-daemon versioned NDJSON request envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IpcRequest {
    pub protocol_version: u32,
    pub command: IpcCommand,
}

impl IpcRequest {
    /// Creates a new request using the current `IPC_PROTOCOL_VERSION`.
    #[must_use]
    pub const fn new(command: IpcCommand) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            command,
        }
    }

    /// Validates protocol version compatibility.
    pub const fn validate(&self) -> Result<(), ProtocolError> {
        if self.protocol_version != IPC_PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedProtocolVersion {
                expected: IPC_PROTOCOL_VERSION,
                found: self.protocol_version,
            });
        }
        Ok(())
    }
}

/// Daemon-to-client IPC event payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum IpcEventPayload {
    FullStateSnapshot {
        state: Box<ActiveState>,
    },
    ThemeApplied {
        theme_id: ThemeId,
    },
    WallpaperUpdated {
        monitor: MonitorName,
        wallpaper: WallpaperState,
    },
    WallpaperPaused {
        monitor: MonitorName,
        paused: bool,
    },
    WallpapersGalleryUpdated {
        theme_id: ThemeId,
        wallpapers: Vec<WallpaperVariant>,
    },
    EcoModeChanged {
        enabled: bool,
    },
    SystemMetricsUpdated(SystemMetrics),
    WidgetUpdated(WidgetUpdate),
    WidgetRemoved {
        id: WidgetId,
    },
    BuildUpdated(BuildStatus),
    SettingsHubToggled {
        state: SettingsHubState,
    },
    KeyboardLayoutChanged {
        layout: KeyboardLayout,
    },
    NightLightChanged {
        state: NightLightState,
    },
    PerformanceProfileChanged {
        profile: PerformanceProfile,
    },
    PointerAccelChanged {
        profile: PointerAccelProfile,
    },
    NotificationModeChanged {
        mode: NotificationMode,
    },
    CaffeineModeChanged {
        mode: CaffeineMode,
    },
    WorkspaceStateChanged {
        active_workspace: u32,
        occupied_workspaces: Vec<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        active_window_class: Option<String>,
    },
    UiLanguageChanged {
        language: UiLanguage,
    },
    LauncherToggled {
        state: OverlayVisibility,
    },
    FavoriteAppsChanged {
        apps: Vec<DesktopAppId>,
    },
    PinnedDockAppsChanged {
        apps: Vec<DesktopAppId>,
    },
    DockModeChanged {
        mode: DockVisibilityMode,
    },
    MotionPreferenceChanged {
        preference: MotionPreference,
        effective_motion_ms: u32,
        game_mode: GameModeState,
    },
    SoundEffectsModeChanged {
        mode: SoundEffectsMode,
    },
    AppIntegrationsUpdated {
        entries: Vec<AppIntegrationEntry>,
    },
    DesktopWidgetsConfigChanged {
        config: Box<DesktopWidgetsConfig>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resolved_pet_asset: Option<String>,
        #[serde(default)]
        resolved_appearance: ResolvedWidgetAppearance,
    },
    DesktopWidgetsRuntimeStateChanged {
        state: DesktopWidgetsSuspendReason,
    },
    BarLayoutChanged {
        style: BarStyle,
        position: BarPosition,
    },
    QuickNotesChanged {
        notes: Vec<QuickNoteItem>,
    },
    CalendarEventsChanged {
        events: Vec<CalendarEventItem>,
    },
    SystemDetails {
        top_processes: Vec<ProcessMetricEntry>,
        network: NetworkDetailSnapshot,
    },
    OsdTriggered {
        kind: OsdKind,
        value: u8,
        muted: bool,
    },
    WeatherUpdated {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        weather: Option<WeatherSnapshot>,
        #[serde(default)]
        weather_state: WeatherFetchState,
    },
    NotificationReceived {
        notification: StoredNotification,
        disposition: NotificationDisposition,
    },
    NotificationHistoryUpdated {
        notifications: Vec<StoredNotification>,
        unread_count: usize,
    },
    CursorConfigChanged {
        size: CursorSize,
        source: CursorThemeSource,
        resolved_theme: String,
        available_themes: Vec<String>,
    },
    AudioSpectrumUpdated {
        bands: Vec<u8>,
        state: AudioSpectrumState,
    },
    WidgetEditModeChanged {
        state: EditModeState,
    },
    WidgetGalleryToggled {
        state: OverlayVisibility,
    },
    SessionOverlayToggled {
        state: OverlayVisibility,
    },
    ScreenshotSessionOpened {
        session_id: u64,
        image_path: String,
        image_width: u32,
        image_height: u32,
        mode: ScreenshotCaptureMode,
    },
    ScreenshotSessionClosed {
        session_id: u64,
    },
    MonitorsRefreshed {
        monitors: Vec<MonitorInfo>,
        vrr: MonitorVrrMode,
    },
    MonitorConfigPendingConfirmation {
        monitor: MonitorName,
        remaining_secs: u8,
    },
    MonitorConfigResolved {
        monitor: MonitorName,
        outcome: MonitorConfigOutcome,
    },
    ClipboardToggled {
        state: OverlayVisibility,
    },
    WallpaperPickerToggled {
        state: OverlayVisibility,
    },
    SessionLocked,
    Pong,
    Error {
        code: String,
        message: String,
    },
}

/// Daemon-to-client versioned NDJSON event envelope with monotonic `state_revision`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IpcEvent {
    pub protocol_version: u32,
    pub state_revision: u64,
    pub payload: IpcEventPayload,
}

impl IpcEvent {
    /// Creates a new event using the current `IPC_PROTOCOL_VERSION`.
    #[must_use]
    pub const fn new(state_revision: u64, payload: IpcEventPayload) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            state_revision,
            payload,
        }
    }

    /// Validates protocol version compatibility.
    pub const fn validate(&self) -> Result<(), ProtocolError> {
        if self.protocol_version != IPC_PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedProtocolVersion {
                expected: IPC_PROTOCOL_VERSION,
                found: self.protocol_version,
            });
        }
        Ok(())
    }
}

/// Encodes any serializable IPC message as a single NDJSON line bounded to `MAX_IPC_FRAME_BYTES`.
pub fn encode_ndjson<T: Serialize>(message: &T) -> Result<String, ProtocolError> {
    let mut line = serde_json::to_string(message)?;
    line.push('\n');

    if line.len() > MAX_IPC_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge {
            max_bytes: MAX_IPC_FRAME_BYTES,
            actual_bytes: line.len(),
        });
    }

    Ok(line)
}

/// Decodes a single NDJSON line bounded to `MAX_IPC_FRAME_BYTES` without embedded newlines.
pub fn decode_ndjson<T: DeserializeOwned>(frame: &str) -> Result<T, ProtocolError> {
    if frame.len() > MAX_IPC_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge {
            max_bytes: MAX_IPC_FRAME_BYTES,
            actual_bytes: frame.len(),
        });
    }

    let trimmed = frame.strip_suffix('\n').unwrap_or(frame);
    let trimmed = trimmed.strip_suffix('\r').unwrap_or(trimmed);

    if trimmed.contains('\n') || trimmed.contains('\r') {
        return Err(ProtocolError::FrameContainsNewline);
    }

    let value = serde_json::from_str(trimmed)?;
    Ok(value)
}

#[cfg(test)]
mod monitor_manager_tests {
    use super::{MonitorScale, RefreshRate};

    #[test]
    fn refresh_rate_renders_two_decimal_mode_token() {
        let token = RefreshRate::from_hz(143.999).map(RefreshRate::as_mode_token);
        assert_eq!(token, Ok("144.00".to_owned()));
    }

    #[test]
    fn monitor_scale_rejects_factor_above_maximum() {
        assert!(MonitorScale::from_factor(3.5).is_err());
    }

    #[test]
    fn monitor_scale_rounds_float_noise_to_hundredths() {
        let scale =
            MonitorScale::from_factor(0.999_999_999_999_999_7).map(MonitorScale::hundredths);
        assert_eq!(scale, Ok(100));
    }
}
