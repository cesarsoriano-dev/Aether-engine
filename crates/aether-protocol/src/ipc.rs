use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::audio::{AudioDeviceKind, AudioMixerState};
use crate::bar_surface::{BarSurfaceMode, BarSurfaceSpec, CustomShaderId};
use crate::ddcci::DdcBrightnessState;
use crate::error::ProtocolError;
use crate::files::{
    FileActionReport, FileBatchConflictPolicy, FileBatchOperation, FileBatchReport,
    FileClipboardState, FileCopyMode, FileDirectorySnapshot, FileSortField, OpenWithAppEntry,
    QuickLookPayload, TrashEntry,
};
use crate::files_phase2::{
    FileArchiveCapabilities, FileArchiveFormat, FileConflictResolution, FileJobSnapshot,
    FilePropertiesPayload, FileUndoState, FileUserDirs, MountDeviceEntry,
};
use crate::files_phase3::{FileBatchRenamePreviewPayload, FileSearchResultsPayload};
use crate::files_phase4::{
    FileDuplicatesPayload, FileGitStatusPayload, FileHashPayload, FileTerminalCommandEntry,
    FileTransferSimulationPayload,
};
use crate::manifest::{
    AccentMode, BarMaterial, BarMaterialIntensity, GeometryConfig, PaletteHarmony, RenderingStyle,
    ThemeMode,
};
use crate::net_bt::{
    BluetoothState, ExternalManagerKind, NetworkState, PeripheralBattery, VpnTunnelKind,
};
use crate::screenshot::{
    AnnotationOp, CropRect, ScreenshotCaptureMode, ScreenshotExportAction, ScreenshotSessionInfo,
};
use crate::settings::{
    AppIntegrationEntry, AudioPlaybackState, AudioSpectrumState, AuthFailureTelemetry,
    BarMaterialMode, BarPosition, BarStyle, CaffeineMode, CalendarEventDraft, CalendarEventItem,
    ClockFormat, ClockQuote, CursorSize, CursorThemeSource, DesktopAppId, DesktopWidgetsConfig,
    DesktopWidgetsSuspendReason, DockVisibilityMode, EditModeState, GameModeState, GpuPowerState,
    KeyboardLayout, LauncherModularConfig, LauncherStyle, MotionPreference, NetworkConnectionState,
    NightLightState, NotificationDisposition, NotificationMode, NotificationRule,
    NotificationRuleAction, NotificationUrgency, OverlayVisibility, PerformanceProfile,
    PetAssetSource, PointerAccelProfile, QuickNoteDraft, QuickNoteItem, QuickNoteText,
    RegionalFormatSettings, ResolvedWidgetAppearance, SettingsHubState, SoundEffectsMode,
    StoredNotification, SystemSoundEvent, TemperatureUnit, UiLanguage, VisualizerStyle,
    WallpaperTransition, WeatherFetchState, WeatherLocation, WeatherSnapshot, WeekStartDay,
    WidgetGaugeStyle, WidgetGlowLevel, WidgetKind, WidgetLayoutPreset, WidgetPlacement,
    WidgetSurfaceStyle, ZenAmbientSound,
};
use crate::types::{HexColor, MonitorName, SafeRelativePath, ThemeId, WidgetId, WindowId};

pub const IPC_PROTOCOL_VERSION: u32 = 1;

pub const MAX_IPC_FRAME_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperKind {
    Static,
    AnimatedWebp,
    AnimatedGif,
    Video,
}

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

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PowerControlStatePayload {
    pub available: bool,
    pub writable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold_percent: Option<u8>,
    pub tdp_profile: String,
    pub platform_profile_available: bool,
    pub platform_profile_writable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiskIoSummary {
    pub device: String,
    pub sectors_read: u64,
    pub sectors_written: u64,
    pub read_mib: u64,
    pub written_mib: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NvmeSmartSummary {
    pub device: String,
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature_c: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percentage_used: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_on_hours: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub critical_warning: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdvancedTelemetrySnapshot {
    #[serde(default)]
    pub top_cpu: Vec<ProcessMetricEntry>,
    #[serde(default)]
    pub top_ram: Vec<ProcessMetricEntry>,
    #[serde(default)]
    pub disk_io: Vec<DiskIoSummary>,
    #[serde(default)]
    pub nvme_smart: Vec<NvmeSmartSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcessMetricEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_percent_tenths: u16,
    pub mem_mib: u32,
}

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClipboardPinItem {
    pub id: u64,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub created_unix: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SystemPowerActionKind {
    Suspend,
    Reboot,
    PowerOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OsdKind {
    Volume,
    Brightness,
    ExternalBrightness,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThemeSummary {
    pub id: ThemeId,
    pub name: String,
    pub author: String,
    pub mode: ThemeMode,
    #[serde(default)]
    pub rendering_style: RenderingStyle,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActiveState {
    pub protocol_version: u32,
    pub state_revision: u64,
    pub active_theme: ThemeId,
    pub mode: ThemeMode,
    #[serde(default)]
    pub rendering_style: RenderingStyle,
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
    #[serde(default)]
    pub special_workspace_active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special_workspace_name: Option<String>,
    #[serde(default)]
    pub special_workspace_window_count: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_window_class: Option<String>,
    #[serde(default)]
    pub ui_language: UiLanguage,
    #[serde(default)]
    pub regional_format: RegionalFormatSettings,
    #[serde(default)]
    pub launcher: OverlayVisibility,
    #[serde(default)]
    pub launcher_style: LauncherStyle,
    #[serde(default)]
    pub launcher_modular_config: LauncherModularConfig,
    #[serde(default)]
    pub command_palette: OverlayVisibility,
    #[serde(default)]
    pub clipboard: OverlayVisibility,
    #[serde(default)]
    pub files_overlay: OverlayVisibility,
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
    pub wallpaper_transition: WallpaperTransition,
    #[serde(default)]
    pub panel_transition: crate::manifest::PanelTransitionPreset,
    #[serde(default)]
    pub surface_grain: crate::manifest::SurfaceGrainPreset,
    #[serde(default = "default_surface_grain_opacity_milli")]
    pub surface_grain_opacity_milli: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_grain_override: Option<crate::manifest::SurfaceGrainPreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_grain_opacity_override_milli: Option<u16>,
    #[serde(default)]
    pub resolved_clock_silhouette: crate::settings::ClockSilhouetteStyle,
    #[serde(default)]
    pub bar_style: BarStyle,
    #[serde(default)]
    pub bar_position: BarPosition,
    #[serde(default)]
    pub bar_material_mode: BarMaterialMode,
    #[serde(default)]
    pub resolved_bar_material: BarMaterial,
    #[serde(default)]
    pub bar_material_intensity: BarMaterialIntensity,
    #[serde(default)]
    pub bar_surface_mode: BarSurfaceMode,
    #[serde(default)]
    pub custom_bar_surface: BarSurfaceSpec,
    #[serde(default)]
    pub resolved_bar_surface: BarSurfaceSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_custom_bar_shader_path: Option<String>,
    #[serde(default)]
    pub available_custom_bar_shaders: Vec<CustomShaderId>,
    #[serde(default)]
    pub quick_notes: Vec<QuickNoteItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_markdown_path: Option<String>,
    #[serde(default)]
    pub calendar_events: Vec<CalendarEventItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ics_calendar_events: Vec<CalendarEventItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<WeatherSnapshot>,
    #[serde(default)]
    pub weather_state: WeatherFetchState,
    #[serde(default)]
    pub notifications: Vec<StoredNotification>,
    #[serde(default)]
    pub unread_notifications: usize,
    #[serde(default)]
    pub auth_failures: AuthFailureTelemetry,
    #[serde(default)]
    pub welcome_overlay: OverlayVisibility,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub welcome_version: u32,
    #[serde(default)]
    pub welcome_launch_mode: crate::welcome::WelcomeLaunchMode,
    #[serde(default)]
    pub welcome_profile_preset: crate::welcome::WelcomeProfilePreset,
    #[serde(default)]
    pub preferred_file_manager: crate::welcome::PreferredFileManager,
    #[serde(default)]
    pub preferred_terminal: crate::welcome::PreferredTerminal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dev_hud_repo_path: Option<String>,
    #[serde(default)]
    pub gaming_profiles: Vec<crate::gaming::GamingProfileRule>,
    #[serde(default)]
    pub game_session: crate::gaming::ActiveGameSession,
    #[serde(default)]
    pub monitor_profiles: Vec<crate::monitor_profiles::MonitorProfileRule>,
    #[serde(default)]
    pub presentation_mode: crate::monitor_profiles::PresentationMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_monitor_profile_key: Option<String>,
    #[serde(default)]
    pub streamer_mode: bool,
    #[serde(default)]
    pub streamer_privacy: crate::streamer::StreamerPrivacyConfig,
    #[serde(default)]
    pub store_overlay: OverlayVisibility,
    #[serde(default)]
    pub asset_quality: crate::asset_quality::AssetQualityProfile,
    #[serde(default)]
    pub glass: crate::glass::GlassRuntimeState,
    #[serde(default)]
    pub mpris_dynamic_palette: bool,
    #[serde(default)]
    pub user_profile: crate::settings::UserProfileSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compositor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_backend: Option<String>,
    #[serde(default)]
    pub local_api_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_edition: Option<crate::edition::EditionId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition_profile: Option<crate::edition::EditionProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub niri_strip: Option<crate::niri_strip::NiriStripState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sway_state: Option<crate::sway_state::SwayTreeState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labwc_taskbar: Option<crate::tier2_state::LabwcTaskbarState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_bitmask_state: Option<crate::tier2_state::TagBitmaskState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuthFactorKind {
    Password,
    Fingerprint,
    Fido2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuthFactorsState {
    #[serde(default = "default_true_flag")]
    pub password: bool,
    #[serde(default)]
    pub fingerprint_available: bool,
    #[serde(default)]
    pub fido2_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_auth_provider: Option<AuthFactorKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_auth_hint: Option<String>,
}

const fn default_true_flag() -> bool {
    true
}

impl Default for AuthFactorsState {
    fn default() -> Self {
        Self {
            password: true,
            fingerprint_available: false,
            fido2_available: false,
            active_auth_provider: Some(AuthFactorKind::Password),
            last_auth_hint: None,
        }
    }
}

pub const LOCKSCREEN_GRACE_MIN_SECS: u8 = 3;
pub const LOCKSCREEN_GRACE_DEFAULT_SECS: u8 = 5;
pub const LOCKSCREEN_GRACE_MAX_SECS: u8 = 10;

const fn default_lockscreen_grace_secs() -> u8 {
    LOCKSCREEN_GRACE_DEFAULT_SECS
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProximityDeviceKind {
    #[default]
    Bluetooth,
    UsbToken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LockscreenGraceProximityConfig {
    #[serde(default)]
    pub grace_enabled: bool,
    #[serde(default = "default_lockscreen_grace_secs")]
    pub grace_secs: u8,
    #[serde(default)]
    pub proximity_enabled: bool,
    #[serde(default)]
    pub proximity_kind: ProximityDeviceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trusted_device_id: Option<String>,
}

impl Default for LockscreenGraceProximityConfig {
    fn default() -> Self {
        Self {
            grace_enabled: false,
            grace_secs: LOCKSCREEN_GRACE_DEFAULT_SECS,
            proximity_enabled: false,
            proximity_kind: ProximityDeviceKind::Bluetooth,
            trusted_device_id: None,
        }
    }
}

impl LockscreenGraceProximityConfig {
    #[must_use]
    pub const fn clamped_grace_secs(&self) -> u8 {
        if self.grace_secs < LOCKSCREEN_GRACE_MIN_SECS {
            LOCKSCREEN_GRACE_MIN_SECS
        } else if self.grace_secs > LOCKSCREEN_GRACE_MAX_SECS {
            LOCKSCREEN_GRACE_MAX_SECS
        } else {
            self.grace_secs
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LockscreenGraceState {
    #[serde(default)]
    pub grace_active: bool,
    #[serde(default)]
    pub grace_remaining_ms: u64,
    #[serde(default)]
    pub proximity_device_present: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LockscreenPublicPayload {
    pub theme_id: ThemeId,
    pub mode: ThemeMode,
    pub primary: HexColor,
    pub secondary: HexColor,
    pub tertiary: HexColor,
    pub geometry_rounding: u16,
    #[serde(default)]
    pub wallpapers: BTreeMap<MonitorName, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_wallpaper: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_pet_asset: Option<String>,
    #[serde(default)]
    pub resolved_clock_quote: ClockQuote,
    #[serde(default)]
    pub clock_format: ClockFormat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<WeatherSnapshot>,
    #[serde(default)]
    pub unread_notifications: usize,
    #[serde(default)]
    pub keyboard_layout: KeyboardLayout,
    #[serde(default)]
    pub available_layouts: Vec<String>,
    #[serde(default)]
    pub ui_language: UiLanguage,
    #[serde(default)]
    pub effective_motion_ms: u32,
    pub username: String,
    #[serde(default)]
    pub auth_failures: AuthFailureTelemetry,
    #[serde(default)]
    pub backoff_remaining_ms: u64,
    #[serde(default)]
    pub auth_factors: AuthFactorsState,
    #[serde(default)]
    pub grace_state: LockscreenGraceState,
    #[serde(default)]
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_static_path: Option<String>,
    #[serde(default)]
    pub avatar_is_animated: bool,
    #[serde(default)]
    pub avatar_ring_style: crate::settings::AvatarRingStyle,
    #[serde(default = "default_true_flag")]
    pub show_avatar_on_lockscreen: bool,
}

const fn default_effective_motion_ms() -> u32 {
    MotionPreference::FULL_DURATION_MS
}

const fn default_surface_grain_opacity_milli() -> u16 {
    30
}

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

const fn default_zen_ambient_volume() -> u8 {
    55
}

pub fn validate_special_workspace_name(raw: &str) -> Result<String, ProtocolError> {
    let trimmed = raw.trim();
    let valid_len = (1..=32).contains(&trimmed.len());
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    if valid_len && valid_chars && !trimmed.contains("..") {
        Ok(trimmed.to_owned())
    } else {
        Err(ProtocolError::InvalidSpecialWorkspaceName(raw.to_owned()))
    }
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum BuildStatus {
    Running { command: String },
    Finished { command: String, exit_code: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkdownNoteTask {
    pub line_index: usize,
    #[serde(default)]
    pub indent: String,
    pub text: String,
    #[serde(default)]
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevHudPortEntry {
    pub bind_addr: String,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevHudContainerRuntime {
    pub runtime: String,
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub running_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevHudGitStatus {
    pub repo_name: String,
    pub branch: String,
    #[serde(default)]
    pub dirty_count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevHudPayload {
    #[serde(default)]
    pub listening_ports: Vec<DevHudPortEntry>,
    #[serde(default)]
    pub containers: Vec<DevHudContainerRuntime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<DevHudGitStatus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MonitorConfigError {
    #[error("invalid refresh rate {0} mHz: must be within 1000..=1000000")]
    InvalidRefreshRate(u32),
    #[error("invalid monitor scale {0}/100: must be within 50..=300")]
    InvalidScale(u32),
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "f64", into = "f64")]
pub struct RefreshRate(u32);

impl RefreshRate {
    pub const MIN_MILLIHERTZ: u32 = 1_000;
    pub const MAX_MILLIHERTZ: u32 = 1_000_000;

    pub const fn from_millihertz(millihertz: u32) -> Result<Self, MonitorConfigError> {
        if millihertz < Self::MIN_MILLIHERTZ || millihertz > Self::MAX_MILLIHERTZ {
            return Err(MonitorConfigError::InvalidRefreshRate(millihertz));
        }
        Ok(Self(millihertz))
    }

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

    #[must_use]
    pub const fn millihertz(self) -> u32 {
        self.0
    }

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "f64", into = "f64")]
pub struct MonitorScale(u16);

impl MonitorScale {
    pub const MIN_HUNDREDTHS: u16 = 50;
    pub const MAX_HUNDREDTHS: u16 = 300;

    pub const fn from_hundredths(hundredths: u16) -> Result<Self, MonitorConfigError> {
        if hundredths < Self::MIN_HUNDREDTHS || hundredths > Self::MAX_HUNDREDTHS {
            return Err(MonitorConfigError::InvalidScale(hundredths as u32));
        }
        Ok(Self(hundredths))
    }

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

    #[must_use]
    pub const fn hundredths(self) -> u16 {
        self.0
    }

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonitorVrrMode {
    #[default]
    Off,
    On,
    FullscreenOnly,
}

impl MonitorVrrMode {
    #[must_use]
    pub const fn as_compositor_value(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::On => 1,
            Self::FullscreenOnly => 2,
        }
    }

    #[must_use]
    pub const fn from_compositor_value(value: i64) -> Self {
        match value {
            1 => Self::On,
            2 | 3 => Self::FullscreenOnly,
            _ => Self::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MonitorModeGroup {
    pub width: u32,
    pub height: u32,
    pub refresh_rates: Vec<RefreshRate>,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonitorConfigOutcome {
    Confirmed,
    Reverted,
}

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
    SetWallpaperTransition {
        transition: WallpaperTransition,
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
    ToggleSpecialWorkspace {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    NiriAction {
        action: crate::niri_strip::NiriAction,
    },
    SwayAction {
        action: crate::sway_state::SwayAction,
    },
    GetSwayScratchpadList,
    LabwcAction {
        action: crate::tier2_state::LabwcWindowAction,
    },
    RiverAction {
        action: crate::tier2_state::RiverTagAction,
    },
    MangoAction {
        action: crate::tier2_state::MangoAction,
    },
    SetUiLanguage {
        language: UiLanguage,
    },
    ToggleLauncher,
    GetLauncherConfig,
    SetLauncherStyle {
        style: LauncherStyle,
    },
    SetLauncherPreviewStyle {
        style: Option<LauncherStyle>,
    },
    SetLauncherModularConfig {
        config: LauncherModularConfig,
    },
    ResetLauncherModularConfig,
    RecordLauncherAppLaunch {
        desktop_id: DesktopAppId,
    },
    ToggleCommandPalette,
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
    SetZenFocusAmbient {
        sound: ZenAmbientSound,
        #[serde(default = "default_zen_ambient_volume")]
        volume_percent: u8,
    },
    SyncAppIntegrations,
    SyncAppIntegrationTarget {
        target: crate::AppIntegrationTarget,
    },
    RollbackAppIntegrationTarget {
        target: crate::AppIntegrationTarget,
    },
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
    SetBarMaterialMode {
        mode: BarMaterialMode,
    },
    SetBarSurfaceConfig {
        mode: BarSurfaceMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        custom: Option<Box<BarSurfaceSpec>>,
    },
    SetSurfaceGrain {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preset: Option<crate::manifest::SurfaceGrainPreset>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opacity_milli: Option<u16>,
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
    RefreshLocalCalendars,
    GetSystemDetails,
    GetAdvancedTelemetry,
    TerminateProcess {
        pid: u32,
    },
    GetPowerControlState,
    SetBatteryChargeThreshold {
        percent: u8,
    },
    SetTdpProfile {
        profile: String,
    },
    GetRecorderStatus,
    StartRecording {
        #[serde(default)]
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        geometry: Option<String>,
        #[serde(default)]
        max_duration_secs: u32,
        #[serde(default)]
        export_live_wallpaper: bool,
    },
    StopRecording,
    GetPetReactionState,
    TriggerPetReaction {
        reaction: PetReaction,
    },
    ClearPetReaction {
        reaction: PetReaction,
    },
    GetPetXpStatus,
    SetPetXpEnabled {
        enabled: bool,
    },
    RecordFocusSessionCompleted {
        session_id: String,
        completed_minutes: u32,
        #[serde(default)]
        kind: FocusSessionKind,
    },
    GetStudioMotion,
    ApplyStudioMotion {
        motion: StudioMotionPayload,
    },
    StudioExtractFromWallpaper {
        image_path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<ThemeMode>,
    },
    StudioAutoFixApca {
        foreground_hex: String,
        surface_hex: String,
        mode: ThemeMode,
    },
    StudioAuditQuota {
        draft: Box<crate::studio::StudioThemeDraft>,
    },
    StudioLivePreviewStart {
        draft: Box<crate::studio::StudioThemeDraft>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_secs: Option<u8>,
    },
    StudioLivePreviewKeep,
    StudioLivePreviewRevert {
        #[serde(default)]
        keep_preview: bool,
    },
    StudioSaveLocal {
        draft: Box<crate::studio::StudioThemeDraft>,
    },
    StudioExportPackage {
        draft: Box<crate::studio::StudioThemeDraft>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        out_dir: Option<String>,
    },
    TriggerOsd {
        kind: OsdKind,
        value: u8,
        #[serde(default)]
        muted: bool,
    },
    GetDdcDisplays,
    SetDdcBrightness {
        display_index: u16,
        percent: u8,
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
    OpenScreenshotBar {
        #[serde(default)]
        mode: ScreenshotCaptureMode,
        #[serde(default)]
        delay_secs: u8,
    },
    CloseScreenshotBar,
    StartScreenshotSession {
        mode: ScreenshotCaptureMode,
        #[serde(default)]
        delay_secs: u8,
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
    UnpinScreenshot {
        pin_id: u64,
    },
    CopyPinnedScreenshot {
        pin_id: u64,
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
    GetClipboardPins,
    PinClipboardEntry {
        cliphist_id: String,
    },
    PinClipboardText {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    UnpinClipboardItem {
        id: u64,
    },
    CopyClipboardPin {
        id: u64,
    },
    RunClipboardImageOcr {
        cliphist_id: String,
    },
    ScheduleClipboardSecretExpiry {
        seconds: u32,
    },
    ToggleWallpaperPicker,
    LockSession,
    LogoutSession,
    SystemPowerAction {
        action: SystemPowerActionKind,
    },
    LockscreenReady,
    GetLockscreenSnapshot,
    RecordLockAuthFailure,
    RecordLockAuthSuccess,
    DismissAuthFailureTelemetry,
    SetWelcomeOverlay {
        state: OverlayVisibility,
    },
    CompleteOnboarding,
    GetWelcomeCapabilities,
    ApplyWelcomeSetup {
        setup: Box<crate::welcome::WelcomeSetupPatch>,
    },
    DismissWelcome {
        target_version: u32,
    },
    OpenWelcome {
        #[serde(default)]
        mode_override: Option<crate::welcome::WelcomeLaunchMode>,
    },
    ResetWelcome {
        #[serde(default)]
        version: u32,
    },
    OpenPreferredFileManager,
    SetDefaultApps {
        preferred_file_manager: crate::welcome::PreferredFileManager,
        preferred_terminal: crate::welcome::PreferredTerminal,
        #[serde(default)]
        register_xdg_mime: bool,
    },
    GetGamingStatus,
    UpsertGamingProfile {
        rule: Box<crate::gaming::GamingProfileRule>,
    },
    DeleteGamingProfile {
        steam_app_id: String,
    },
    SetGameKeyboardLock {
        enabled: bool,
    },
    GetMonitorProfiles,
    UpsertMonitorProfile {
        label: String,
        #[serde(default)]
        presentation_mode: Option<crate::monitor_profiles::PresentationMode>,
    },
    DeleteMonitorProfile {
        topology_key: String,
    },
    ApplyMonitorProfile {
        topology_key: String,
    },
    SetPresentationMode {
        mode: crate::monitor_profiles::PresentationMode,
    },
    GetStreamerStatus,
    ToggleStore,
    SetStoreOverlay {
        state: OverlayVisibility,
    },
    GetStoreCatalog {
        #[serde(default)]
        page: u32,
        #[serde(default)]
        page_size: u32,
        #[serde(default)]
        filter_mode: Option<String>,
        #[serde(default)]
        filter_installed: Option<String>,
        #[serde(default)]
        filter_source: Option<String>,
        #[serde(default)]
        query: Option<String>,
    },
    RemoveInstalledTheme {
        theme_id: String,
    },
    InstallStoreTheme {
        theme_id: String,
    },
    PruneThemes {
        #[serde(default)]
        policy: crate::prune::ThemePrunePolicy,
        #[serde(default = "default_prune_dry_run")]
        dry_run: bool,
    },
    ToggleScratchpad {
        name: String,
    },
    ToggleSmartPip,
    SetPipPlacement {
        placement: String,
    },
    GetPipStatus,
    GetAssetQualityProfile,
    SetAssetQualityProfile {
        profile: crate::asset_quality::AssetQualityProfile,
    },
    GetGlassStatus,
    SetGlassModeOverride {
        mode: crate::glass::GlassModeOverride,
    },
    SetStreamerMode {
        active: bool,
    },
    ToggleStreamerMode,
    UpdateStreamerPrivacyConfig {
        config: crate::streamer::StreamerPrivacyConfig,
    },
    GetBluetoothState,
    ToggleBluetoothPower {
        powered: bool,
    },
    BluetoothScan {
        enable: bool,
    },
    BluetoothConnect {
        mac: String,
    },
    BluetoothDisconnect {
        mac: String,
    },
    BluetoothPair {
        mac: String,
    },
    BluetoothRemove {
        mac: String,
    },
    GetNetworkState {
        #[serde(default)]
        rescan: bool,
    },
    CancelNetworkScan,
    ToggleWifiPower {
        enabled: bool,
    },
    WifiConnect {
        ssid: String,
        #[serde(default)]
        password: Option<String>,
    },
    WifiDisconnect {
        iface_or_ssid: String,
    },
    GetWifiQr {
        ssid: String,
    },
    ToggleVpnProfile {
        id: String,
        enable: bool,
    },
    ToggleVpn {
        #[serde(default)]
        target: String,
    },
    GetDevPowerSnapshot,
    ToggleVpnWithBackend {
        backend: crate::dev_control::VpnBackendKind,
        target: String,
        enable: bool,
    },
    GetLocalDevPorts {
        #[serde(default)]
        ports: Vec<u16>,
    },
    ToggleQuickNoteTask {
        line_index: usize,
    },
    AddQuickNoteTask {
        text: String,
    },
    SetQuickNotesFilePath {
        #[serde(default)]
        path: Option<String>,
    },
    SaveQuickNotesMarkdownRaw {
        content: String,
    },
    SetTailscaleActive {
        enable: bool,
    },
    GetPeripheralBatteries,
    GetAudioMixerState,
    SetAudioMixerWatch {
        active: bool,
    },
    SetAudioDeviceVolume {
        kind: AudioDeviceKind,
        id: u32,
        percent: u8,
    },
    SetAudioDeviceMute {
        kind: AudioDeviceKind,
        id: u32,
        muted: bool,
    },
    SetDefaultAudioDevice {
        kind: AudioDeviceKind,
        name: String,
    },
    SetStreamVolume {
        id: u32,
        percent: u8,
    },
    SetStreamMute {
        id: u32,
        muted: bool,
    },
    MoveStreamToSink {
        stream_id: u32,
        sink_name: String,
    },
    SetRnnoiseEnabled {
        enabled: bool,
    },
    SetDefaultAudioVolume {
        #[serde(default)]
        percent: u8,
    },
    StepDefaultAudioVolume {
        #[serde(default)]
        delta_percent: i8,
    },
    ToggleDefaultAudioMute,
    GetNotificationRules,
    UpsertNotificationRule {
        #[serde(default)]
        app_filter: Option<String>,
        keyword: String,
        action: NotificationRuleAction,
    },
    RemoveNotificationRule {
        id: u64,
    },
    SetNotificationRuleEnabled {
        id: u64,
        enabled: bool,
    },
    DismissNotificationGroup {
        app_name: String,
    },
    SetNotificationSnooze {
        minutes: u32,
    },
    SetRegionalFormat {
        settings: RegionalFormatSettings,
    },
    GetDevHudSnapshot,
    SetDevHudWatch {
        active: bool,
    },
    ToggleFiles,
    OpenFilesWindow {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
    },
    ListFilesDir {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
        #[serde(default)]
        show_hidden: bool,
        #[serde(default)]
        sort_by: FileSortField,
        #[serde(default)]
        descending: bool,
        #[serde(default = "default_true_flag")]
        dirs_first: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter_query: Option<String>,
        #[serde(default)]
        offset: usize,
        #[serde(default)]
        limit: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window_id: Option<u64>,
    },
    FilesClipboardSet {
        paths: Vec<String>,
        #[serde(default)]
        cut: bool,
    },
    FilesClipboardPaste {
        dest_dir: String,
    },
    FilesDuplicate {
        paths: Vec<String>,
    },
    FilesDeletePermanent {
        paths: Vec<String>,
    },
    FilesCopyPathToClipboard {
        path: String,
        #[serde(default)]
        as_uri: bool,
    },
    FilesCopyPaths {
        paths: Vec<String>,
        #[serde(default)]
        mode: FileCopyMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base_dir: Option<String>,
    },
    FilesBatchOperate {
        operation: FileBatchOperation,
        sources: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dest_dir: Option<String>,
        #[serde(default)]
        policy: FileBatchConflictPolicy,
        #[serde(default)]
        apply_to_all: bool,
    },
    FilesOpenWithList {
        path: String,
    },
    FilesOpenWithApp {
        path: String,
        desktop_id: String,
    },
    FilesGetUserDirs,
    FilesEnqueueTransfer {
        sources: Vec<String>,
        dest_dir: String,
        #[serde(default)]
        cut: bool,
    },
    FilesJobPause {
        id: u64,
    },
    FilesJobResume {
        id: u64,
    },
    FilesJobCancel {
        id: u64,
    },
    FilesJobResolveConflict {
        id: u64,
        resolution: FileConflictResolution,
        #[serde(default)]
        apply_to_all: bool,
    },
    FilesJobsDismiss {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<u64>,
    },
    FilesUndo,
    FilesRedo,
    FilesArchiveCapabilities,
    FilesCreateArchive {
        sources: Vec<String>,
        dest_dir: String,
        archive_name: String,
        format: FileArchiveFormat,
    },
    FilesExtractArchive {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dest_dir: Option<String>,
    },
    FilesGetProperties {
        path: String,
    },
    FilesSetPermissions {
        path: String,
        mode_octal: String,
        #[serde(default)]
        recursive: bool,
    },
    FilesListMounts,
    FilesMountDevice {
        device_or_uuid: String,
    },
    FilesUnmountDevice {
        target: String,
        #[serde(default)]
        eject: bool,
    },
    SetFilesWatch {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
    },
    SetFilesWatches {
        #[serde(default)]
        paths: Vec<String>,
    },
    FilesSearchStart {
        request_id: u64,
        root_dir: String,
        query: String,
        #[serde(default)]
        content_mode: bool,
        #[serde(default)]
        extensions: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_bytes: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_bytes: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        modified_after_epoch: Option<u64>,
        #[serde(default)]
        include_hidden: bool,
        #[serde(default)]
        offset: u32,
        #[serde(default)]
        limit: u32,
    },
    FilesSearchCancel {
        request_id: u64,
    },
    FilesBatchRenamePreview {
        dir: String,
        paths: Vec<String>,
        #[serde(default)]
        find: String,
        #[serde(default)]
        replace: String,
        #[serde(default)]
        prefix: String,
        #[serde(default)]
        suffix: String,
        #[serde(default)]
        start_index: u32,
        #[serde(default)]
        pad_width: u32,
        #[serde(default)]
        case_sensitive: bool,
    },
    FilesBatchRenameApply {
        dir: String,
        paths: Vec<String>,
        #[serde(default)]
        find: String,
        #[serde(default)]
        replace: String,
        #[serde(default)]
        prefix: String,
        #[serde(default)]
        suffix: String,
        #[serde(default)]
        start_index: u32,
        #[serde(default)]
        pad_width: u32,
        #[serde(default)]
        case_sensitive: bool,
    },
    FilesOpenTerminal {
        dir: String,
    },
    FilesSimulateTransfer {
        paths: Vec<String>,
        dest_dir: String,
        #[serde(default)]
        is_move: bool,
    },
    FilesGetGitStatus {
        dir: String,
    },
    FilesComputeHash {
        path: String,
    },
    FilesFindDuplicatesStart {
        request_id: u64,
        root_dir: String,
        #[serde(default)]
        include_hidden: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_bytes: Option<u64>,
    },
    FilesFindDuplicatesCancel {
        request_id: u64,
    },
    FilesGetTerminalHistory,
    CreateFilesDir {
        parent: String,
        name: String,
    },
    FilesCreateFile {
        dir: String,
        name: String,
    },
    FilesTrashBatch {
        paths: Vec<String>,
    },
    RenameFileEntry {
        path: String,
        new_name: String,
    },
    TrashFileEntry {
        path: String,
    },
    ListTrash,
    RestoreTrashEntry {
        trash_id: String,
    },
    DeleteTrashEntry {
        trash_id: String,
    },
    EmptyTrash,
    OpenFileEntry {
        path: String,
    },
    RequestQuickLook {
        path: String,
    },
    OpenExternalManager {
        manager: ExternalManagerKind,
    },
    GetAccountProfileSecurity,
    UpdateUserProfile {
        #[serde(default)]
        display_name: String,
        #[serde(default)]
        avatar_ring_style: crate::settings::AvatarRingStyle,
        #[serde(default = "default_true_flag")]
        show_avatar_on_lockscreen: bool,
        #[serde(default = "default_true_flag")]
        sync_dot_face: bool,
    },
    SetUserAvatar {
        source_path: String,
        #[serde(default)]
        crop_x: crate::settings::AvatarCropOffset,
        #[serde(default)]
        crop_y: crate::settings::AvatarCropOffset,
        #[serde(default)]
        crop_zoom: crate::settings::AvatarCropZoom,
        #[serde(default)]
        pixel_art_mode: bool,
    },
    ClearUserAvatar,
    VerifyCurrentPassword {
        current_password: crate::settings::RedactedSecret,
    },
    ChangeUserPassword {
        reauth_token: crate::settings::RedactedSecret,
        current_password: crate::settings::RedactedSecret,
        new_password: crate::settings::RedactedSecret,
        confirm_password: crate::settings::RedactedSecret,
    },
    GetTerminalFetchHookStatus,
    SetTerminalFetchHook {
        enabled: bool,
        #[serde(default)]
        shell: crate::settings::ShellHookTarget,
    },
    GetTopProcesses {
        #[serde(default = "crate::process_inspector::default_top_processes_limit")]
        limit: u8,
    },
    SignalProcess {
        pid: u32,
        #[serde(default)]
        force_kill: bool,
    },
    Ping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IpcRequest {
    pub protocol_version: u32,
    pub command: IpcCommand,
}

impl IpcRequest {
    #[must_use]
    pub const fn new(command: IpcCommand) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            command,
        }
    }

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

const fn default_prune_dry_run() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecorderStatusPayload {
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub backend: String,
    #[serde(default)]
    pub encoder: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub max_duration_secs: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_wallpaper_webp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PetReaction {
    #[default]
    Idle,
    BuildSuccess,
    SshAlert,
    EcoSleep,
    MusicBounce,
    Poke,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PetReactionStatePayload {
    #[serde(default)]
    pub reaction: PetReaction,
    #[serde(default)]
    pub persistent: bool,
    #[serde(default)]
    pub expires_in_ms: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FocusSessionKind {
    #[default]
    Pomodoro,
    DistractionFree,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PetXpProgress {
    #[serde(default)]
    pub pet_id: String,
    #[serde(default)]
    pub xp: u64,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub xp_into_level: u64,
    #[serde(default)]
    pub xp_for_next_level: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PetXpStatusPayload {
    #[serde(default)]
    pub pet_xp_enabled: bool,
    #[serde(default)]
    pub active_pet_id: String,
    #[serde(default)]
    pub active: PetXpProgress,
    #[serde(default)]
    pub total_pets_tracked: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MotionCurveMode {
    #[default]
    Bezier,
    Spring,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct StudioMotionPayload {
    #[serde(default)]
    pub mode: MotionCurveMode,
    #[serde(default = "default_motion_x1_milli")]
    pub x1_milli: i32,
    #[serde(default = "default_motion_y1_milli")]
    pub y1_milli: i32,
    #[serde(default = "default_motion_x2_milli")]
    pub x2_milli: i32,
    #[serde(default = "default_motion_y2_milli")]
    pub y2_milli: i32,
    #[serde(default = "default_motion_stiffness_tenths")]
    pub stiffness_tenths: u32,
    #[serde(default = "default_motion_damping_tenths")]
    pub damping_tenths: u32,
    #[serde(default = "default_motion_mass_tenths")]
    pub mass_tenths: u32,
    #[serde(default = "default_motion_duration_ms")]
    pub duration_ms: u32,
}

const fn default_motion_x1_milli() -> i32 {
    220
}
const fn default_motion_y1_milli() -> i32 {
    1000
}
const fn default_motion_x2_milli() -> i32 {
    360
}
const fn default_motion_y2_milli() -> i32 {
    1000
}
const fn default_motion_stiffness_tenths() -> u32 {
    2800
}
const fn default_motion_damping_tenths() -> u32 {
    240
}
const fn default_motion_mass_tenths() -> u32 {
    10
}
const fn default_motion_duration_ms() -> u32 {
    420
}

impl Default for StudioMotionPayload {
    fn default() -> Self {
        Self {
            mode: MotionCurveMode::Bezier,
            x1_milli: default_motion_x1_milli(),
            y1_milli: default_motion_y1_milli(),
            x2_milli: default_motion_x2_milli(),
            y2_milli: default_motion_y2_milli(),
            stiffness_tenths: default_motion_stiffness_tenths(),
            damping_tenths: default_motion_damping_tenths(),
            mass_tenths: default_motion_mass_tenths(),
            duration_ms: default_motion_duration_ms(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LauncherUsageRankingEntry {
    pub desktop_id: DesktopAppId,
    pub count: u64,
    pub last_launched_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LauncherConfigPayload {
    pub style: LauncherStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_style: Option<LauncherStyle>,
    #[serde(default)]
    pub modular: LauncherModularConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum IpcEventPayload {
    LauncherConfigReady {
        config: LauncherConfigPayload,
    },
    LauncherConfigChanged {
        config: LauncherConfigPayload,
    },
    LauncherUsageUpdated {
        recents: Vec<LauncherUsageRankingEntry>,
        frequent: Vec<LauncherUsageRankingEntry>,
    },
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
    WallpaperTransitionChanged {
        transition: WallpaperTransition,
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
        #[serde(default)]
        special_workspace_active: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        special_workspace_name: Option<String>,
        #[serde(default)]
        special_workspace_window_count: u16,
    },
    SwayStateChanged {
        state: crate::sway_state::SwayTreeState,
    },
    SwayScratchpadList {
        entries: Vec<crate::sway_state::SwayScratchpadEntry>,
    },
    LabwcTaskbarChanged {
        state: crate::tier2_state::LabwcTaskbarState,
    },
    TagBitmaskStateChanged {
        state: crate::tier2_state::TagBitmaskState,
    },
    UiLanguageChanged {
        language: UiLanguage,
    },
    LauncherToggled {
        state: OverlayVisibility,
    },
    CommandPaletteToggled {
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
    ZenFocusAmbientChanged {
        sound: ZenAmbientSound,
        active: bool,
        volume_percent: u8,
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
    BarMaterialChanged {
        mode: BarMaterialMode,
        resolved_material: BarMaterial,
        intensity: BarMaterialIntensity,
    },
    BarSurfaceChanged {
        mode: BarSurfaceMode,
        custom: Box<BarSurfaceSpec>,
        resolved: Box<BarSurfaceSpec>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resolved_custom_shader_path: Option<String>,
        #[serde(default)]
        available_custom_shaders: Vec<CustomShaderId>,
    },
    SurfaceGrainChanged {
        surface_grain: crate::manifest::SurfaceGrainPreset,
        surface_grain_opacity_milli: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        override_preset: Option<crate::manifest::SurfaceGrainPreset>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        override_opacity_milli: Option<u16>,
    },
    QuickNotesChanged {
        notes: Vec<QuickNoteItem>,
    },
    CalendarEventsChanged {
        events: Vec<CalendarEventItem>,
    },
    IcsCalendarEventsChanged {
        events: Vec<CalendarEventItem>,
    },
    SystemDetails {
        top_processes: Vec<ProcessMetricEntry>,
        network: NetworkDetailSnapshot,
    },
    AdvancedTelemetryReady {
        snapshot: AdvancedTelemetrySnapshot,
    },
    ProcessSignalResult {
        pid: u32,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    PowerControlStateUpdated {
        state: PowerControlStatePayload,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    OsdTriggered {
        kind: OsdKind,
        value: u8,
        muted: bool,
    },
    DdcDisplaysState {
        state: DdcBrightnessState,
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
        #[serde(default)]
        audio_energy_milli: u16,
        #[serde(default)]
        audio_reactive_active: bool,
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
    ScreenshotBarOpened {
        mode: ScreenshotCaptureMode,
        delay_secs: u8,
    },
    ScreenshotBarClosed,
    ScreenshotSessionOpened {
        session_id: u64,
        image_path: String,
        image_width: u32,
        image_height: u32,
        mode: ScreenshotCaptureMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        initial_crop: Option<CropRect>,
        #[serde(default)]
        ocr_available: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        external_editor: Option<String>,
    },
    ScreenshotSessionClosed {
        session_id: u64,
    },
    ScreenshotCountdownUpdated {
        remaining_secs: u8,
        mode: ScreenshotCaptureMode,
    },
    ScreenshotPinned {
        pin_id: u64,
        image_path: String,
        width: u32,
        height: u32,
    },
    ScreenshotUnpinned {
        pin_id: u64,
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
    ClipboardPinsUpdated {
        pins: Vec<ClipboardPinItem>,
    },
    ClipboardOcrResult {
        cliphist_id: String,
        ok: bool,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    ClipboardSecretExpiryScheduled {
        seconds: u32,
    },
    ClipboardSecretExpired {
        cleared: bool,
    },
    WallpaperPickerToggled {
        state: OverlayVisibility,
    },
    SessionLocked,
    LockscreenSnapshot {
        payload: Box<LockscreenPublicPayload>,
    },
    LockAuthStatus {
        auth_failures: AuthFailureTelemetry,
        backoff_remaining_ms: u64,
    },
    SessionUnlocked {
        auth_failures: AuthFailureTelemetry,
    },
    AuthFailureTelemetryDismissed,
    WelcomeOverlayChanged {
        state: OverlayVisibility,
        onboarding_completed: bool,
    },
    WelcomeCapabilitiesReady {
        capabilities: Box<crate::welcome::WelcomeCapabilitiesPayload>,
    },
    GamingStatusReady {
        status: Box<crate::gaming::GamingStatusPayload>,
    },
    GamingProfilesUpdated {
        profiles: Vec<crate::gaming::GamingProfileRule>,
    },
    GameSessionChanged {
        session: Box<crate::gaming::ActiveGameSession>,
    },
    MonitorProfilesStatusReady {
        status: Box<crate::monitor_profiles::MonitorProfilesStatusPayload>,
    },
    MonitorProfilesUpdated {
        profiles: Vec<crate::monitor_profiles::MonitorProfileRule>,
    },
    PresentationModeChanged {
        mode: crate::monitor_profiles::PresentationMode,
        mirror_supported: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        active_profile_key: Option<String>,
    },
    StreamerStatusReady {
        active: bool,
        privacy: crate::streamer::StreamerPrivacyConfig,
    },
    StreamerModeChanged {
        active: bool,
        privacy: crate::streamer::StreamerPrivacyConfig,
    },
    StoreToggled {
        state: OverlayVisibility,
    },
    StoreCatalogReady {
        items: Vec<crate::store::StoreThemeItem>,
        total_matching: u32,
        total_catalog: u32,
        installed_count: u32,
        page: u32,
        page_size: u32,
        active_theme: String,
    },
    StoreActionCompleted {
        outcome: crate::store::StoreActionOutcome,
    },
    ThemePruneCompleted {
        report: crate::prune::ThemePruneReport,
    },
    ScratchpadActionCompleted {
        payload: crate::scratchpad::ScratchpadActionPayload,
    },
    PipStatusReady {
        status: crate::scratchpad::PipStatusPayload,
    },
    AssetQualityProfileReady {
        status: crate::asset_quality::AssetQualityStatusPayload,
    },
    AssetQualityProfileChanged {
        status: crate::asset_quality::AssetQualityStatusPayload,
    },
    GlassStatusReady {
        status: crate::glass::GlassStatusPayload,
    },
    GlassModeChanged {
        status: crate::glass::GlassStatusPayload,
    },
    WelcomeStateChanged {
        state: OverlayVisibility,
        mode: crate::welcome::WelcomeLaunchMode,
        welcome_version: u32,
        onboarding_completed: bool,
        profile_preset: crate::welcome::WelcomeProfilePreset,
        preferred_file_manager: crate::welcome::PreferredFileManager,
        preferred_terminal: crate::welcome::PreferredTerminal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dev_hud_repo_path: Option<String>,
    },
    PreferredFileManagerLaunched {
        used_aether_files: bool,
        launched_app: String,
        fallback_triggered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        notice: Option<String>,
    },
    BluetoothStateUpdated {
        state: BluetoothState,
    },
    BluetoothActionResult {
        mac: String,
        action: String,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    NetworkStateUpdated {
        state: NetworkState,
    },
    WifiActionResult {
        ssid: String,
        ok: bool,
        #[serde(default)]
        auth_failed: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    WifiQrGenerated {
        ssid: String,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        svg_data_uri: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    VpnActionResult {
        id: String,
        kind: VpnTunnelKind,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    PeripheralBatteriesUpdated {
        peripherals: Vec<PeripheralBattery>,
    },
    RecorderStatusChanged {
        status: RecorderStatusPayload,
    },
    PetReactionChanged {
        state: PetReactionStatePayload,
    },
    PetXpStatusChanged {
        status: PetXpStatusPayload,
    },
    StudioMotionChanged {
        motion: StudioMotionPayload,
    },
    StudioPaletteExtracted {
        mode: ThemeMode,
        candidates: Vec<crate::studio::StudioPaletteCandidatePayload>,
    },
    StudioApcaEvaluated {
        status: crate::studio::StudioApcaStatusPayload,
    },
    StudioQuotaAudited {
        report: crate::studio::StudioQuotaReportPayload,
    },
    StudioLivePreviewUpdated {
        state: crate::studio::StudioLivePreviewStatePayload,
    },
    StudioSaved {
        report: crate::studio::StudioActionReportPayload,
    },
    StudioExported {
        report: crate::studio::StudioActionReportPayload,
    },
    AudioMixerStateUpdated {
        state: AudioMixerState,
    },
    AudioMixerActionResult {
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    NotificationRulesUpdated {
        rules: Vec<NotificationRule>,
    },
    NotificationSnoozeUpdated {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until_unix: Option<u64>,
    },
    RegionalFormatChanged {
        settings: RegionalFormatSettings,
        effective_time_format: ClockFormat,
        effective_temp_unit: TemperatureUnit,
        effective_week_start: WeekStartDay,
    },
    DevHudSnapshotUpdated {
        snapshot: DevHudPayload,
    },
    FilesOverlayToggled {
        state: OverlayVisibility,
    },
    FilesWindowRequested {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
    },
    FilesDirectoryUpdated {
        snapshot: FileDirectorySnapshot,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window_id: Option<u64>,
    },
    FilesTrashUpdated {
        entries: Vec<TrashEntry>,
    },
    FilesQuickLookReady {
        preview: QuickLookPayload,
    },
    FilesActionResult {
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    FilesClipboardChanged {
        state: FileClipboardState,
    },
    FilesOpenWithAppsReady {
        path: String,
        mime_type: String,
        apps: Vec<OpenWithAppEntry>,
    },
    FilesActionReportReady {
        report: FileActionReport,
    },
    FilesBatchReportReady {
        report: FileBatchReport,
    },
    FilesUserDirsUpdated {
        dirs: FileUserDirs,
    },
    FilesJobsUpdated {
        jobs: Vec<FileJobSnapshot>,
    },
    FilesUndoStateChanged {
        state: FileUndoState,
    },
    FilesArchiveCapabilitiesReady {
        capabilities: FileArchiveCapabilities,
    },
    FilesPropertiesReady {
        properties: FilePropertiesPayload,
    },
    FilesMountsUpdated {
        mounts: Vec<MountDeviceEntry>,
        udisks_available: bool,
    },
    FilesSearchResults {
        results: FileSearchResultsPayload,
    },
    FilesBatchRenamePreviewReady {
        preview: FileBatchRenamePreviewPayload,
    },
    FilesTransferSimulationReady {
        simulation: FileTransferSimulationPayload,
    },
    FilesGitStatusReady {
        status: FileGitStatusPayload,
    },
    FilesHashReady {
        hash: FileHashPayload,
    },
    FilesDuplicatesFound {
        duplicates: FileDuplicatesPayload,
    },
    FilesTerminalHistoryUpdated {
        entries: Vec<FileTerminalCommandEntry>,
    },
    AccountProfileSecurity {
        snapshot: Box<crate::settings::AccountSecuritySnapshot>,
    },
    UserProfileUpdated {
        profile: Box<crate::settings::UserProfileSettings>,
    },
    PasswordReauthVerified {
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reauth_token: Option<crate::settings::RedactedSecret>,
        #[serde(default)]
        retry_after_secs: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error_code: Option<String>,
    },
    PasswordChangeResult {
        status: crate::settings::PasswordChangeStatus,
    },
    TerminalFetchHookStatus {
        status: crate::settings::TerminalFetchHookStatusPayload,
    },
    TopProcessesSnapshot {
        #[serde(default)]
        top_cpu: Vec<crate::process_inspector::ProcessCulpritEntry>,
        #[serde(default)]
        top_mem: Vec<crate::process_inspector::ProcessCulpritEntry>,
        #[serde(default = "crate::process_inspector::default_top_processes_limit")]
        limit: u8,
    },
    LocalDevPortsSnapshot {
        #[serde(default)]
        ports: Vec<DevHudPortEntry>,
    },
    DevPowerSnapshotUpdated {
        #[serde(default)]
        snapshot: crate::dev_control::DevPowerSnapshot,
    },
    QuickNotesMarkdownSynced {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
        #[serde(default)]
        tasks: Vec<MarkdownNoteTask>,
        #[serde(default)]
        raw: String,
        #[serde(default)]
        synced: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    Pong,
    Error {
        code: String,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IpcEvent {
    pub protocol_version: u32,
    pub state_revision: u64,
    pub payload: IpcEventPayload,
}

impl IpcEvent {
    #[must_use]
    pub const fn new(state_revision: u64, payload: IpcEventPayload) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            state_revision,
            payload,
        }
    }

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

    #[test]
    fn logout_session_command_round_trips_ndjson() {
        let req = super::IpcRequest::new(super::IpcCommand::LogoutSession);
        let encoded = super::encode_ndjson(&req);
        assert!(encoded.is_ok());
        if let Ok(line) = encoded {
            assert!(line.contains(r#""type":"logout_session""#));
            let decoded: Result<super::IpcRequest, _> = super::decode_ndjson(&line);
            assert!(matches!(
                decoded,
                Ok(super::IpcRequest {
                    command: super::IpcCommand::LogoutSession,
                    ..
                })
            ));
        }
    }

    #[test]
    fn system_power_action_and_cancel_network_scan_round_trip_ndjson() {
        for action in [
            super::SystemPowerActionKind::Suspend,
            super::SystemPowerActionKind::Reboot,
            super::SystemPowerActionKind::PowerOff,
        ] {
            let req = super::IpcRequest::new(super::IpcCommand::SystemPowerAction { action });
            let encoded = super::encode_ndjson(&req);
            assert!(encoded.is_ok());
            if let Ok(line) = encoded {
                assert!(line.contains(r#""type":"system_power_action""#));
                let decoded: Result<super::IpcRequest, _> = super::decode_ndjson(&line);
                assert!(matches!(
                    decoded,
                    Ok(super::IpcRequest {
                        command: super::IpcCommand::SystemPowerAction { action: got },
                        ..
                    }) if got == action
                ));
            }
        }
        let cancel_req = super::IpcRequest::new(super::IpcCommand::CancelNetworkScan);
        let encoded = super::encode_ndjson(&cancel_req);
        assert!(encoded.is_ok());
        if let Ok(line) = encoded {
            let decoded: Result<super::IpcRequest, _> = super::decode_ndjson(&line);
            assert!(matches!(
                decoded,
                Ok(super::IpcRequest {
                    command: super::IpcCommand::CancelNetworkScan,
                    ..
                })
            ));
        }
    }

    #[test]
    fn active_state_and_lockscreen_payload_default_missing_profile_fields() {
        let legacy_state = serde_json::json!({
            "protocol_version": super::IPC_PROTOCOL_VERSION,
            "state_revision": 1,
            "active_theme": "evergreen",
            "mode": "dark",
            "accent_color": "#4c9a6e",
            "wallpapers": {}
        });
        let parsed_state: Result<super::ActiveState, _> = serde_json::from_value(legacy_state);
        assert!(parsed_state.is_ok());
        if let Ok(state) = parsed_state {
            assert!(state.user_profile.show_avatar_on_lockscreen);
            assert!(state.user_profile.sync_dot_face);
            assert!(state.user_profile.avatar_path.is_none());
            assert!(state.active_edition.is_none());
            assert!(state.edition_profile.is_none());
            assert!(!state.special_workspace_active);
            assert!(state.special_workspace_name.is_none());
            assert_eq!(state.special_workspace_window_count, 0);
        }

        let edition_state = serde_json::json!({
            "protocol_version": super::IPC_PROTOCOL_VERSION,
            "state_revision": 2,
            "active_theme": "evergreen",
            "mode": "dark",
            "accent_color": "#4c9a6e",
            "wallpapers": {},
            "active_edition": "niri",
            "edition_profile": {
                "id": "niri",
                "slug": "aether-niri",
                "tier": "tier1_full_wayland",
                "workspace": "scrollable_columns",
                "dock": "disabled_by_default",
                "bar": "edge_ribbon",
                "motion": "horizontal_glide",
                "surface": "adaptive_glass"
            }
        });
        let parsed_edition: Result<super::ActiveState, _> = serde_json::from_value(edition_state);
        assert!(parsed_edition.is_ok());
        if let Ok(state) = parsed_edition {
            assert_eq!(state.active_edition, Some(crate::edition::EditionId::Niri));
            assert_eq!(
                state.edition_profile.as_ref().map(|p| p.slug.as_str()),
                Some("aether-niri")
            );
            assert_eq!(
                state.edition_profile.as_ref().map(|p| p.workspace),
                Some(crate::edition::WorkspacePhilosophy::ScrollableColumns)
            );
            let encoded = serde_json::to_value(&state);
            assert!(encoded.is_ok());
            if let Ok(val) = encoded {
                assert_eq!(val["active_edition"], "niri");
                assert_eq!(val["edition_profile"]["slug"], "aether-niri");
            }
        }

        let legacy_lock = serde_json::json!({
            "theme_id": "evergreen",
            "mode": "dark",
            "primary": "#4c9a6e",
            "secondary": "#3b7a57",
            "tertiary": "#2a5a3f",
            "geometry_rounding": 16,
            "username": "alice"
        });
        let parsed_lock: Result<super::LockscreenPublicPayload, _> =
            serde_json::from_value(legacy_lock);
        assert!(parsed_lock.is_ok());
        if let Ok(payload) = parsed_lock {
            assert!(payload.show_avatar_on_lockscreen);
            assert!(payload.avatar_path.is_none());
            assert!(!payload.avatar_is_animated);
        }
    }

    #[test]
    fn special_workspace_name_validation_rejects_unsafe_tokens() {
        assert_eq!(
            super::validate_special_workspace_name("magic")
                .ok()
                .as_deref(),
            Some("magic")
        );
        assert_eq!(
            super::validate_special_workspace_name("scratch_1")
                .ok()
                .as_deref(),
            Some("scratch_1")
        );
        assert!(super::validate_special_workspace_name("").is_err());
        assert!(super::validate_special_workspace_name("magic;rm").is_err());
        assert!(super::validate_special_workspace_name("bad name").is_err());
    }

    #[test]
    fn password_commands_round_trip_and_redact_debug_output() {
        let req = super::IpcRequest::new(super::IpcCommand::ChangeUserPassword {
            reauth_token: crate::settings::RedactedSecret::new("tok-secret-999"),
            current_password: crate::settings::RedactedSecret::new("OldPass!123"),
            new_password: crate::settings::RedactedSecret::new("NewPass!456"),
            confirm_password: crate::settings::RedactedSecret::new("NewPass!456"),
        });
        let debug_str = format!("{req:?}");
        assert!(!debug_str.contains("tok-secret-999"));
        assert!(!debug_str.contains("OldPass!123"));
        assert!(!debug_str.contains("NewPass!456"));
        assert!(debug_str.contains("[REDACTED]"));

        let encoded = super::encode_ndjson(&req);
        assert!(encoded.is_ok());
        if let Ok(line) = encoded {
            let decoded: Result<super::IpcRequest, _> = super::decode_ndjson(&line);
            assert_eq!(decoded.ok(), Some(req));
        }
    }

    #[test]
    fn launcher_commands_round_trip_ndjson() -> Result<(), crate::error::ProtocolError> {
        let desktop_id = crate::settings::DesktopAppId::new("firefox")?;
        let commands = vec![
            super::IpcCommand::GetLauncherConfig,
            super::IpcCommand::SetLauncherStyle {
                style: crate::settings::LauncherStyle::Modular,
            },
            super::IpcCommand::SetLauncherPreviewStyle {
                style: Some(crate::settings::LauncherStyle::Dock),
            },
            super::IpcCommand::SetLauncherPreviewStyle { style: None },
            super::IpcCommand::SetLauncherModularConfig {
                config: crate::settings::LauncherModularConfig::default(),
            },
            super::IpcCommand::ResetLauncherModularConfig,
            super::IpcCommand::RecordLauncherAppLaunch { desktop_id },
        ];
        for command in commands {
            let req = super::IpcRequest::new(command);
            let encoded = super::encode_ndjson(&req)?;
            let decoded: super::IpcRequest = super::decode_ndjson(&encoded)?;
            assert_eq!(decoded, req);
        }
        Ok(())
    }

    #[test]
    fn active_state_defaults_missing_launcher_fields() {
        let legacy = serde_json::json!({
            "protocol_version": super::IPC_PROTOCOL_VERSION,
            "state_revision": 1,
            "active_theme": "evergreen",
            "mode": "dark",
            "accent_color": "#4c9a6e",
            "wallpapers": {}
        });
        let parsed: Result<super::ActiveState, _> = serde_json::from_value(legacy);
        assert!(parsed.is_ok());
        if let Ok(state) = parsed {
            assert_eq!(
                state.launcher_style,
                crate::settings::LauncherStyle::Classic
            );
            assert_eq!(
                state.launcher_modular_config,
                crate::settings::LauncherModularConfig::default()
            );
        }
    }

    #[test]
    fn dev_ports_and_toggle_vpn_ipc_default_and_round_trip()
    -> Result<(), crate::error::ProtocolError> {
        let raw_ports = r#"{"protocol_version":1,"command":{"type":"get_local_dev_ports"}}"#;
        let parsed_ports: super::IpcRequest = super::decode_ndjson(raw_ports)?;
        assert_eq!(
            parsed_ports.command,
            super::IpcCommand::GetLocalDevPorts { ports: Vec::new() }
        );

        let raw_vpn = r#"{"protocol_version":1,"command":{"type":"toggle_vpn"}}"#;
        let parsed_vpn: super::IpcRequest = super::decode_ndjson(raw_vpn)?;
        assert_eq!(
            parsed_vpn.command,
            super::IpcCommand::ToggleVpn {
                target: String::new()
            }
        );

        let evt = super::IpcEvent::new(
            3,
            super::IpcEventPayload::LocalDevPortsSnapshot {
                ports: vec![super::DevHudPortEntry {
                    bind_addr: "127.0.0.1".to_owned(),
                    port: 5173,
                }],
            },
        );
        let encoded = super::encode_ndjson(&evt)?;
        let decoded: super::IpcEvent = super::decode_ndjson(&encoded)?;
        assert_eq!(decoded, evt);
        Ok(())
    }
}
