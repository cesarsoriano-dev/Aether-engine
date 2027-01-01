pub mod asset_quality;
pub mod audio;
pub mod bar_surface;
pub mod ddcci;
pub mod dev_control;
pub mod edition;
pub mod error;
pub mod files;
pub mod files_phase2;
pub mod files_phase3;
pub mod files_phase4;
pub mod gaming;
pub mod glass;
pub mod ipc;
pub mod ipc_sdk;
pub mod manifest;
pub mod monitor_profiles;
pub mod net_bt;
pub mod niri_strip;
pub mod process_inspector;
pub mod prune;
pub mod scratchpad;
pub mod screenshot;
pub mod settings;
pub mod store;
pub mod streamer;
pub mod studio;
pub mod sway_state;
pub mod tier2_state;
pub mod types;
pub mod welcome;

pub use asset_quality::{AssetQualityProfile, AssetQualityStatusPayload};
pub use audio::{AudioAppStream, AudioDevice, AudioDeviceKind, AudioMixerState, RnnoiseState};

pub use bar_surface::{
    BarColorSource, BarMotionMode, BarScrimOpacity, BarSurfaceEffect, BarSurfaceMode,
    BarSurfacePercent, BarSurfaceResolveContext, BarSurfaceSpec, CustomShaderId,
    DEFAULT_BORDER_GLOW, DEFAULT_SCRIM_OPACITY, DEFAULT_SURFACE_INTENSITY, DEFAULT_SURFACE_SEED,
    MAX_CUSTOM_SHADER_ID_LEN, MAX_SCRIM_OPACITY, MIN_SCRIM_OPACITY, curated_bar_surface_for_theme,
    resolve_effective_bar_surface,
};

pub use ddcci::{DdcBrightnessState, DdcDisplayInfo};
pub use dev_control::{DevPortEntry, DevPowerSnapshot, VpnBackendKind, VpnConnectionSummary};
pub use edition::{
    BarPhilosophy, DockPhilosophy, EditionCapabilities, EditionId, EditionProfile, EditionTier,
    MotionLanguage, SurfacePhilosophy, WorkspacePhilosophy,
};
pub use error::ProtocolError;
pub use files::{
    FileActionKind, FileActionReport, FileBatchConflictPolicy, FileBatchFailure,
    FileBatchOperation, FileBatchReport, FileClipboardMode, FileClipboardState, FileCopyMode,
    FileDirectorySnapshot, FileEntry, FileEntryKind, FileSortField, OpenWithAppEntry,
    QuickLookKind, QuickLookMediaMeta, QuickLookPayload, TrashEntry,
};
pub use files_phase2::{
    FileArchiveCapabilities, FileArchiveFormat, FileConflictPrompt, FileConflictResolution,
    FileJobKind, FileJobSnapshot, FileJobState, FilePropertiesPayload, FileUndoState, FileUserDirs,
    FileVolumeInfo, MountDeviceEntry,
};
pub use files_phase3::{
    FileBatchRenameEntry, FileBatchRenamePreviewPayload, FileSearchMatch, FileSearchResultsPayload,
};
pub use files_phase4::{
    FileDuplicateGroup, FileDuplicatesPayload, FileGitEntryStatus, FileGitStatusPayload,
    FileHashPayload, FileTerminalCommandEntry, FileTransferSimulationPayload,
};
pub use gaming::{
    ActiveGameSession, GAME_KEYBOARD_LOCK_ESCAPE_CHORD, GAME_KEYBOARD_LOCK_SUBMAP,
    GamingBaselineSnapshot, GamingProfileRule, GamingStatusPayload, MAX_GAMING_LABEL_LEN,
    MAX_GAMING_PROFILES,
};
pub use glass::{
    EffectiveGlassMode, GlassModeOverride, GlassRuntimeState, GlassStatusPayload, GlassSurfaceAlpha,
};
pub use ipc::{
    ActiveState, AdvancedTelemetrySnapshot, AuthFactorKind, AuthFactorsState, BuildStatus,
    ClipboardPinItem, DevHudContainerRuntime, DevHudGitStatus, DevHudPayload, DevHudPortEntry,
    DiskIoSummary, FocusSessionKind, IPC_PROTOCOL_VERSION, IpcCommand, IpcEvent, IpcEventPayload,
    IpcRequest, LOCKSCREEN_GRACE_DEFAULT_SECS, LOCKSCREEN_GRACE_MAX_SECS,
    LOCKSCREEN_GRACE_MIN_SECS, LauncherConfigPayload, LauncherUsageRankingEntry,
    LockscreenGraceProximityConfig, LockscreenGraceState, LockscreenPublicPayload,
    MAX_IPC_FRAME_BYTES, MarkdownNoteTask, MonitorVrrMode, MotionCurveMode, NetworkDetailSnapshot,
    NvmeSmartSummary, OsdKind, PetReaction, PetReactionStatePayload, PetXpProgress,
    PetXpStatusPayload, PowerControlStatePayload, ProcessMetricEntry, ProximityDeviceKind,
    RecorderStatusPayload, StudioMotionPayload, SystemMetrics, SystemPowerActionKind, ThemeSummary,
    WallpaperKind, WallpaperState, WallpaperVariant, WidgetUpdate, decode_ndjson,
    default_pinned_dock_apps, encode_ndjson,
};
pub use ipc_sdk::{
    AETHER_IPC_SDK_VERSION, DeclarativeWidgetPayload, MAX_ACTION_ID_LEN, MAX_WIDGET_ELEMENTS,
    MAX_WIDGET_SPARKLINE_POINTS, MAX_WIDGET_TEXT_LEN, WidgetElement, decode_widget_ndjson,
    encode_widget_ndjson, so_peercred_allows,
};
pub use manifest::{
    ACCENT_SLOT_COUNT, AccentMode, BarMaterial, BarMaterialIntensity, ColorStrategy, DayPhase,
    DynamicWallpapersConfig, EffectsConfig, FetchConfig, FetchLoopMode, GeometryConfig,
    MANIFEST_SCHEMA_VERSION, MAX_PALETTE_ACCENTS, PaletteHarmony, PaletteOverrides,
    PanelTransitionPreset, PhysicsConfig, RenderingStyle, SurfaceGrainPreset, ThemeManifest,
    ThemeMode, is_retro_pixel_art_theme_id, resolve_effective_bar_material,
    resolve_runtime_bar_material,
};
pub use monitor_profiles::{
    MAX_MONITOR_PROFILE_LABEL_LEN, MAX_MONITOR_PROFILES, MonitorFingerprint,
    MonitorProfileOutputRule, MonitorProfileRule, MonitorProfilesStatusPayload, PresentationMode,
};
pub use net_bt::{
    BluetoothDevice, BluetoothDeviceKind, BluetoothState, ExternalManagerKind, NetworkState,
    PeripheralBattery, TailscaleState, VpnProfile, VpnTunnelKind, WifiNetwork,
};
pub use niri_strip::{NiriAction, NiriColumnSummary, NiriStripState, NiriWorkspacePill};
pub use process_inspector::{
    DEFAULT_TOP_PROCESSES_LIMIT, MAX_TOP_PROCESSES_LIMIT, MIN_TOP_PROCESSES_LIMIT, ProcessCulprit,
    ProcessCulpritEntry, ProcessSignalOutcome, TopProcessesSnapshot, default_top_processes_limit,
};
pub use prune::{
    CachePruneSummary, PruneSkipReason, ThemePruneAction, ThemePruneDecision, ThemePrunePolicy,
    ThemePruneReport,
};
pub use scratchpad::{PipPlacement, PipStatusPayload, ScratchpadActionPayload, ScratchpadPreset};
pub use screenshot::{
    AnnotationColor, AnnotationOp, AnnotationStrokeWidth, CropRect, ImagePoint,
    MAX_SCREENSHOT_DELAY_SECS, PinnedScreenshotInfo, ScreenshotCaptureMode, ScreenshotExportAction,
    ScreenshotSessionInfo,
};
pub use settings::{
    AUDIO_SPECTRUM_BANDS, AccountSecuritySnapshot, AppIntegrationEntry, AppIntegrationTarget,
    AudioPlaybackState, AudioSpectrumState, AuthFailureTelemetry, AvatarCropOffset, AvatarCropZoom,
    AvatarRingStyle, BarMaterialMode, BarPosition, BarStyle, CaffeineMode, CalendarEventDraft,
    CalendarEventItem, ClockFormat, ClockQuote, ClockQuoteSource, ClockSilhouetteStyle,
    ClockWidgetConfig, ColorTemperature, CursorSize, CursorThemeName, CursorThemeSource,
    DesktopAppId, DesktopWidgetsConfig, DesktopWidgetsSuspendReason, DockVisibilityMode,
    EditModeState, EventAccentTag, FacingDirection, GameModeState, GpuPowerState,
    HardwareWidgetConfig, IntegrationPresence, IntegrationTier, IsoDateString, KeyboardLayout,
    LauncherBlockSize, LauncherModularBlockConfig, LauncherModularBlockId, LauncherModularConfig,
    LauncherStyle, LauncherUsageEntry, MAX_AVATAR_CROP_OFFSET_MILLI, MAX_AVATAR_CROP_ZOOM_MILLI,
    MAX_CALENDAR_EVENTS, MAX_DISPLAY_NAME_LEN, MAX_NOTIFICATION_HISTORY, MAX_NOTIFICATION_RULES,
    MAX_QUICK_NOTES, MIN_AVATAR_CROP_ZOOM_MILLI, MarkdownTaskItem, MotionPreference,
    NetworkConnectionState, NightLightState, NotificationDisposition, NotificationMode,
    NotificationRule, NotificationRuleAction, NotificationUrgency, OverlayVisibility,
    PasswordChangeStatus, PerformanceProfile, PetAssetPath, PetAssetSource, PetMotionMode,
    PetSpeed, PetWidgetConfig, PointerAccelProfile, QuickNoteDraft, QuickNoteItem, QuickNoteKind,
    QuickNoteState, QuickNoteText, QuickNotesMarkdownState, ReadStatus, RedactedSecret,
    RegionalFormatSettings, ResolvedWidgetAppearance, SettingsHubState, ShellHookEntry,
    ShellHookTarget, SoundEffectsMode, StoredNotification, SystemSoundEvent, TemperatureUnit,
    TerminalFetchHookStatusPayload, ThemeWidgetsProfile, UiLanguage, UserProfileSettings,
    VisualizerStyle, WallpaperTransition, WeatherFetchState, WeatherForecastDay, WeatherLocation,
    WeatherSnapshot, WeekStartDay, WidgetAnchor, WidgetGaugeStyle, WidgetGlowLevel, WidgetKind,
    WidgetLayoutPreset, WidgetPlacement, WidgetScale, WidgetStyleSource, WidgetSurfaceStyle,
    WidgetToggle, WidgetVisibility, ZenAmbientSound, default_modular_blocks,
    default_widget_placements,
};
pub use store::{StoreActionOutcome, StoreThemeItem};
pub use streamer::{StreamerModeBaseline, StreamerPrivacyConfig};
pub use studio::{
    STUDIO_APCA_PASS_TENTHS, STUDIO_LIVE_PREVIEW_DEFAULT_SECS, STUDIO_LIVE_PREVIEW_MAX_SECS,
    StudioActionReportPayload, StudioApcaStatusPayload, StudioLivePreviewStatePayload,
    StudioPaletteCandidatePayload, StudioPaletteVariant, StudioQuotaReportPayload,
    StudioThemeDraft,
};
pub use sway_state::{
    SwayAction, SwayContainerLayout, SwayLayoutTarget, SwayScratchpadEntry, SwayTreeState,
    SwayWorkspaceItem,
};
pub use tier2_state::{
    DEFAULT_TAG_COUNT, LabwcTaskbarState, LabwcWindowAction, MAX_HANDLE_ID_LEN,
    MAX_LAYOUT_TOKEN_LEN, MAX_TAG_COUNT, MangoAction, RiverTagAction, TagBitmaskState,
    ToplevelWindowItem,
};
pub use types::{HexColor, MonitorName, SafeRelativePath, ThemeId, WidgetId, WindowId};
pub use welcome::{
    CURRENT_WELCOME_VERSION, DetectedDesktopApp, HostCapabilityItem, HostCapabilityStatus,
    PreferredFileManager, PreferredTerminal, WelcomeCapabilitiesPayload, WelcomeLaunchMode,
    WelcomeProfilePreset, WelcomeSetupPatch, WelcomeThemeEntry,
};

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    const REFERENCE_MANIFEST: &str = r#"{
        "schema_version": 2,
        "id": "evergreen",
        "name": "Evergreen / Bosque",
        "author": "cesarsoriano-dev",
        "version": "1.0.0",
        "mode": "dark",
        "color_strategy": "oklch_apca",
        "default_wallpaper": "lluvia.jpg",
        "geometry": {
            "rounding": 16,
            "border_size": 2,
            "gaps_in": 6,
            "gaps_out": 12
        },
        "physics": {
            "bezier": [0.05, 0.9, 0.1, 1.05],
            "duration_ms": 350
        },
        "effects": {
            "blur_enabled": true,
            "blur_size": 8,
            "blur_passes": 3,
            "wallpaper_transition": "crossfade_organic.qsb",
            "screen_shader": "forest_warmth.frag"
        },
        "fetch": {
            "asset": "fetch/logo.webp",
            "loop_mode": "once_or_loop"
        }
    }"#;

    #[test]
    fn parses_reference_manifest_v2() -> Result<(), ProtocolError> {
        let manifest = ThemeManifest::from_json_str(REFERENCE_MANIFEST)?;
        assert_eq!(manifest.schema_version, MANIFEST_SCHEMA_VERSION);
        assert_eq!(manifest.id.as_str(), "evergreen");
        assert_eq!(manifest.mode, ThemeMode::Dark);
        assert_eq!(manifest.color_strategy, ColorStrategy::OklchApca);
        assert_eq!(manifest.default_wallpaper.as_str(), "lluvia.jpg");
        assert_eq!(manifest.geometry.rounding, 16);
        assert_eq!(manifest.physics.duration_ms, 350);
        assert!(manifest.effects.blur_enabled);
        Ok(())
    }

    #[test]
    fn rejects_unknown_fields_in_manifest() {
        let invalid = r#"{
            "schema_version": 2,
            "id": "evergreen",
            "name": "Evergreen",
            "author": "cesarsoriano-dev",
            "version": "1.0.0",
            "mode": "dark",
            "color_strategy": "oklch_apca",
            "default_wallpaper": "lluvia.jpg",
            "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
            "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 },
            "unexpected_field": true
        }"#;

        let result = ThemeManifest::from_json_str(invalid);
        assert!(result.is_err());
    }

    #[test]
    fn rejects_path_traversal_in_manifest_and_newtype() {
        assert!(SafeRelativePath::new("../secret.png").is_err());
        assert!(SafeRelativePath::new("wallpapers/../../etc/passwd").is_err());
        assert!(SafeRelativePath::new("/etc/passwd").is_err());
        assert!(SafeRelativePath::new("fetch\\logo.webp").is_err());
        assert!(SafeRelativePath::new("").is_err());
        assert!(SafeRelativePath::new("wallpapers/lluvia.jpg").is_ok());

        let traversal_manifest = REFERENCE_MANIFEST.replace("lluvia.jpg", "../lluvia.jpg");
        assert!(ThemeManifest::from_json_str(&traversal_manifest).is_err());
    }

    #[test]
    fn validates_hex_colors_and_other_newtypes() -> Result<(), ProtocolError> {
        let color = HexColor::new("#A1B2C3")?;
        assert_eq!(color.as_str(), "#a1b2c3");
        assert!(HexColor::new("#112233ff").is_ok());
        assert!(HexColor::new("112233").is_err());
        assert!(HexColor::new("#12345").is_err());
        assert!(HexColor::new("#zzzzzz").is_err());

        assert!(ThemeId::new("evergreen-2").is_ok());
        assert!(ThemeId::new("Evergreen").is_err());
        assert!(ThemeId::new("-bad").is_err());

        assert!(MonitorName::new("DP-1").is_ok());
        assert!(MonitorName::new("DP 1").is_err());
        assert!(MonitorName::new("../DP-1").is_err());

        assert!(WindowId::new("0x55a8f12c").is_ok());
        assert!(WindowId::new("").is_err());
        assert!(WindowId::new("bad id").is_err());

        Ok(())
    }

    #[test]
    fn roundtrips_ipc_ndjson_frames_and_enforces_limits() -> Result<(), ProtocolError> {
        let req = IpcRequest::new(IpcCommand::ApplyTheme {
            theme_id: ThemeId::new("evergreen")?,
        });
        req.validate()?;

        let encoded = encode_ndjson(&req)?;
        assert!(encoded.ends_with('\n'));
        let decoded: IpcRequest = decode_ndjson(&encoded)?;
        assert_eq!(decoded, req);

        let mut wallpapers = BTreeMap::new();
        wallpapers.insert(
            MonitorName::new("DP-1")?,
            WallpaperState {
                path: SafeRelativePath::new("wallpapers/lluvia.jpg")?,
                resolved_path: None,
                kind: WallpaperKind::Static,
                blake3_hash: Some("abcdef0123456789".to_owned()),
                paused: false,
            },
        );

        let state = sample_active_state(wallpapers)?;
        let event = IpcEvent::new(
            42,
            IpcEventPayload::FullStateSnapshot {
                state: Box::new(state),
            },
        );
        event.validate()?;

        let encoded_event = encode_ndjson(&event)?;
        let decoded_event: IpcEvent = decode_ndjson(&encoded_event)?;
        assert_eq!(decoded_event, event);

        let oversized = "x".repeat(MAX_IPC_FRAME_BYTES + 1);
        assert!(matches!(
            decode_ndjson::<IpcRequest>(&oversized),
            Err(ProtocolError::FrameTooLarge { .. })
        ));
        assert!(matches!(
            decode_ndjson::<IpcRequest>("{\"a\":1}\n{\"b\":2}\n"),
            Err(ProtocolError::FrameContainsNewline)
        ));
        Ok(())
    }

    fn sample_active_state(
        wallpapers: BTreeMap<MonitorName, WallpaperState>,
    ) -> Result<ActiveState, ProtocolError> {
        let mut state: ActiveState = serde_json::from_value(serde_json::json!({
            "protocol_version": IPC_PROTOCOL_VERSION,
            "state_revision": 42,
            "active_theme": "evergreen",
            "mode": "dark",
            "accent_color": "#4c9a6e",
            "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "wallpapers": {},
            "eco_mode": false,
            "ui_language": "es-419",
            "active_workspace": 1,
            "occupied_workspaces": [1],
            "effective_motion_ms": MotionPreference::FULL_DURATION_MS,
            "pinned_dock_apps": default_pinned_dock_apps(),
            "resolved_cursor_theme": "default",
            "bar_style": "floating_islands",
            "bar_position": "top",
            "unread_notifications": 0
        }))?;
        state.wallpapers = wallpapers;
        Ok(state)
    }

    #[test]
    fn generates_valid_json_schema_matching_checked_in_file() -> Result<(), ProtocolError> {
        let schema = ThemeManifest::json_schema();
        let rendered = serde_json::to_string_pretty(&schema)?;
        assert!(rendered.contains("ThemeManifest"));
        assert!(rendered.contains("schema_version"));
        assert!(rendered.contains("\"additionalProperties\": false"));

        let checked_in = include_str!("../../../themes/manifest.schema.json").trim_end();
        assert_eq!(
            rendered, checked_in,
            "themes/manifest.schema.json is out of date; regenerate with `cargo run -p aether-protocol --example gen_schema > themes/manifest.schema.json`"
        );
        Ok(())
    }

    #[test]
    fn keyboard_layout_accepts_single_and_multi_layouts() -> Result<(), ProtocolError> {
        let layout = KeyboardLayout::new("latam,us")?;
        assert_eq!(layout.as_str(), "latam,us");
        Ok(())
    }

    #[test]
    fn keyboard_layout_rejects_shell_metacharacters() {
        assert!(matches!(
            KeyboardLayout::new("us;rm -rf"),
            Err(ProtocolError::InvalidKeyboardLayout(_))
        ));
    }

    #[test]
    fn color_temperature_accepts_warm_preset_within_safe_bounds() -> Result<(), ProtocolError> {
        let temp = ColorTemperature::new(3400)?;
        assert_eq!(temp.kelvin(), 3400);
        Ok(())
    }

    #[test]
    fn color_temperature_rejects_out_of_range_kelvin() {
        assert!(matches!(
            ColorTemperature::new(1500),
            Err(ProtocolError::InvalidColorTemperature(1500))
        ));
    }

    #[test]
    fn night_light_state_roundtrips_enabled_temperature_over_ndjson() -> Result<(), ProtocolError> {
        let req = IpcRequest::new(IpcCommand::SetNightLight {
            state: NightLightState::Enabled(ColorTemperature::warm()),
        });
        let encoded = encode_ndjson(&req)?;
        let decoded: IpcRequest = decode_ndjson(&encoded)?;
        assert_eq!(decoded, req);
        Ok(())
    }

    #[test]
    fn pointer_accel_profile_maps_flat_to_compositor_token() {
        assert_eq!(PointerAccelProfile::Flat.as_compositor_token(), "flat");
    }

    #[test]
    fn notification_mode_serializes_do_not_disturb_as_snake_case() -> Result<(), ProtocolError> {
        let encoded = serde_json::to_string(&NotificationMode::DoNotDisturb)?;
        assert_eq!(encoded, "\"do_not_disturb\"");
        Ok(())
    }

    #[test]
    fn ui_language_parses_supported_locale_codes() -> Result<(), ProtocolError> {
        let lang: UiLanguage = "pt".parse()?;
        assert_eq!(lang, UiLanguage::Pt);
        Ok(())
    }

    #[test]
    fn ui_language_rejects_unsupported_locale() {
        assert!(matches!(
            "xx".parse::<UiLanguage>(),
            Err(ProtocolError::InvalidUiLanguage(_))
        ));
    }

    #[test]
    fn ui_language_parses_15_locales_and_rtl_flag() -> Result<(), ProtocolError> {
        for (raw, expected, rtl) in [
            ("ja", UiLanguage::Ja, false),
            ("zh-CN", UiLanguage::ZhCn, false),
            ("zh-Hans", UiLanguage::ZhCn, false),
            ("ko", UiLanguage::Ko, false),
            ("ru", UiLanguage::Ru, false),
            ("pl", UiLanguage::Pl, false),
            ("tr", UiLanguage::Tr, false),
            ("ar", UiLanguage::Ar, true),
        ] {
            let parsed: UiLanguage = raw.parse()?;
            assert_eq!(parsed, expected);
            assert_eq!(parsed.is_rtl(), rtl);
        }
        assert_eq!(UiLanguage::ZhCn.as_code(), "zh-CN");
        assert!(!UiLanguage::En.is_rtl());
        assert!(UiLanguage::Ar.is_rtl());
        Ok(())
    }

    #[test]
    fn ui_language_deserializes_legacy_es_as_es_latam() -> Result<(), ProtocolError> {
        let decoded: UiLanguage = serde_json::from_str("\"es\"")?;
        assert_eq!(decoded, UiLanguage::EsLatam);
        Ok(())
    }

    #[test]
    fn ui_language_parses_quechua_locale_code() -> Result<(), ProtocolError> {
        let lang: UiLanguage = "qu".parse()?;
        assert_eq!(lang, UiLanguage::Qu);
        Ok(())
    }

    #[test]
    fn bar_style_parses_full_glass_token() -> Result<(), ProtocolError> {
        let style: BarStyle = "full".parse()?;
        assert_eq!(style, BarStyle::FullGlass);
        Ok(())
    }

    #[test]
    fn bar_position_accepts_left_edge() -> Result<(), ProtocolError> {
        let pos: BarPosition = "left".parse()?;
        assert_eq!(pos, BarPosition::Left);
        Ok(())
    }

    #[test]
    fn bar_position_rejects_bottom_edge() {
        assert!(matches!(
            "bottom".parse::<BarPosition>(),
            Err(ProtocolError::InvalidBarPosition(_))
        ));
    }

    #[test]
    fn quick_note_text_rejects_html_angle_brackets() {
        assert!(matches!(
            QuickNoteText::new("<script>alert(1)</script>"),
            Err(ProtocolError::InvalidQuickNote(_))
        ));
    }

    #[test]
    fn quick_note_text_accepts_clean_unicode_task() -> Result<(), ProtocolError> {
        let note = QuickNoteText::new("Revisar PR de Aether Engine")?;
        assert_eq!(note.as_str(), "Revisar PR de Aether Engine");
        Ok(())
    }

    #[test]
    fn switch_workspace_command_roundtrips_over_ndjson() -> Result<(), ProtocolError> {
        let req = IpcRequest::new(IpcCommand::SwitchWorkspace { id: 3 });
        let encoded = encode_ndjson(&req)?;
        let decoded: IpcRequest = decode_ndjson(&encoded)?;
        assert_eq!(decoded, req);
        Ok(())
    }

    #[test]
    fn desktop_app_id_accepts_reverse_dns_identifier() -> Result<(), ProtocolError> {
        let app = DesktopAppId::new("com.mitchellh.ghostty")?;
        assert_eq!(app.as_str(), "com.mitchellh.ghostty");
        Ok(())
    }

    #[test]
    fn desktop_app_id_rejects_path_traversal() {
        assert!(matches!(
            DesktopAppId::new("../etc/passwd"),
            Err(ProtocolError::InvalidDesktopAppId(_))
        ));
    }

    #[test]
    fn dock_visibility_mode_parses_intellihide_cli_token() -> Result<(), ProtocolError> {
        let mode: DockVisibilityMode = "intellihide".parse()?;
        assert_eq!(mode, DockVisibilityMode::IntelliHide);
        Ok(())
    }

    #[test]
    fn motion_preference_full_returns_180ms_when_not_gaming() {
        let ms = MotionPreference::Full
            .effective_duration_ms(GameModeState::Inactive, PerformanceProfile::Balanced);
        assert_eq!(ms, 180);
    }

    #[test]
    fn motion_preference_reduced_returns_90ms_when_not_gaming() {
        let ms = MotionPreference::Reduced
            .effective_duration_ms(GameModeState::Inactive, PerformanceProfile::Balanced);
        assert_eq!(ms, 90);
    }

    #[test]
    fn motion_preference_forces_zero_ms_during_active_game_mode() {
        let ms = MotionPreference::Full
            .effective_duration_ms(GameModeState::Active, PerformanceProfile::Performance);
        assert_eq!(ms, 0);
    }

    #[test]
    fn motion_preference_forces_zero_ms_under_power_saver() {
        let ms = MotionPreference::Full
            .effective_duration_ms(GameModeState::Inactive, PerformanceProfile::PowerSaver);
        assert_eq!(ms, 0);
    }

    #[test]
    fn widget_scale_accepts_bounds_between_50_and_200() -> Result<(), ProtocolError> {
        let scale = WidgetScale::new(125)?;
        assert_eq!(scale.percent(), 125);
        Ok(())
    }

    #[test]
    fn widget_scale_rejects_below_minimum_bound() {
        assert!(matches!(
            WidgetScale::new(40),
            Err(ProtocolError::InvalidWidgetScale(40))
        ));
    }

    #[test]
    fn pet_speed_rejects_above_maximum_bound() {
        assert!(matches!(
            PetSpeed::new(300),
            Err(ProtocolError::InvalidPetSpeed(300))
        ));
    }

    #[test]
    fn pet_asset_path_accepts_gif_and_webp_extensions() -> Result<(), ProtocolError> {
        let asset = PetAssetPath::new("/home/lesorius/pets/fox.webp")?;
        assert_eq!(asset.as_str(), "/home/lesorius/pets/fox.webp");
        Ok(())
    }

    #[test]
    fn pet_asset_path_rejects_parent_traversal() {
        assert!(matches!(
            PetAssetPath::new("../secret/cat.gif"),
            Err(ProtocolError::InvalidPetAssetPath(_))
        ));
    }

    #[test]
    fn pet_asset_path_rejects_unsupported_extension() {
        assert!(matches!(
            PetAssetPath::new("/home/lesorius/pets/cat.png"),
            Err(ProtocolError::InvalidPetAssetPath(_))
        ));
    }

    #[test]
    fn update_desktop_widgets_config_roundtrips_over_ndjson() -> Result<(), ProtocolError> {
        let req = IpcRequest::new(IpcCommand::UpdateDesktopWidgetsConfig {
            config: Box::new(DesktopWidgetsConfig::default()),
        });
        let encoded = encode_ndjson(&req)?;
        let decoded: IpcRequest = decode_ndjson(&encoded)?;
        assert_eq!(decoded, req);
        Ok(())
    }

    #[test]
    fn manifest_accepts_valid_relative_default_pet() -> Result<(), ProtocolError> {
        let with_pet = REFERENCE_MANIFEST.replace(
            "\"default_wallpaper\": \"lluvia.jpg\",",
            "\"default_wallpaper\": \"lluvia.jpg\",\n        \"default_pet\": \"pets/forest_spirit.webp\",",
        );
        let manifest = ThemeManifest::from_json_str(&with_pet)?;
        assert_eq!(
            manifest.default_pet.as_ref().map(PetAssetPath::as_str),
            Some("pets/forest_spirit.webp")
        );
        Ok(())
    }

    #[test]
    fn manifest_rejects_traversal_in_default_pet() {
        let bad_pet = REFERENCE_MANIFEST.replace(
            "\"default_wallpaper\": \"lluvia.jpg\",",
            "\"default_wallpaper\": \"lluvia.jpg\",\n        \"default_pet\": \"../escape.gif\",",
        );
        assert!(ThemeManifest::from_json_str(&bad_pet).is_err());
    }

    #[test]
    fn manifest_rejects_absolute_path_in_default_pet() {
        let abs_pet = REFERENCE_MANIFEST.replace(
            "\"default_wallpaper\": \"lluvia.jpg\",",
            "\"default_wallpaper\": \"lluvia.jpg\",\n        \"default_pet\": \"/etc/evil.webp\",",
        );
        assert!(ThemeManifest::from_json_str(&abs_pet).is_err());
    }

    #[test]
    fn manifest_parses_optional_theme_widgets_profile() -> Result<(), ProtocolError> {
        let with_widgets = REFERENCE_MANIFEST.replace(
            "\"default_wallpaper\": \"lluvia.jpg\",",
            "\"default_wallpaper\": \"lluvia.jpg\",\n        \"widgets\": { \"surface_style\": \"technical_frame\", \"gauge_style\": \"linear_bar\", \"default_quote\": \"Modo enfoque.\", \"accent_glow\": \"vivid\" },",
        );
        let manifest = ThemeManifest::from_json_str(&with_widgets)?;
        assert_eq!(
            manifest.widgets.as_ref().map(|w| w.surface_style),
            Some(WidgetSurfaceStyle::TechnicalFrame)
        );
        Ok(())
    }

    #[test]
    fn clock_quote_rejects_html_angle_brackets() {
        assert!(matches!(
            ClockQuote::new("<b>hola</b>"),
            Err(ProtocolError::InvalidClockQuote(_))
        ));
    }

    #[test]
    fn clock_quote_rejects_control_characters() {
        assert!(matches!(
            ClockQuote::new("linea1\nlinea2"),
            Err(ProtocolError::InvalidClockQuote(_))
        ));
    }

    #[test]
    fn manifest_parses_optional_palette_overrides() -> Result<(), ProtocolError> {
        let with_palette = REFERENCE_MANIFEST.replace(
            "\"default_wallpaper\": \"lluvia.jpg\",",
            "\"default_wallpaper\": \"lluvia.jpg\",\n        \"palette_overrides\": { \"seed\": \"#34d399\", \"primary\": \"#34d399\" },",
        );
        let manifest = ThemeManifest::from_json_str(&with_palette)?;
        assert_eq!(
            manifest
                .palette_overrides
                .as_ref()
                .and_then(|p| p.seed.as_ref())
                .map(HexColor::as_str),
            Some("#34d399")
        );
        assert_eq!(
            manifest.palette_overrides.as_ref().map(|p| p.harmony),
            Some(PaletteHarmony::Analogous)
        );
        Ok(())
    }

    #[test]
    fn manifest_parses_hybrid_multicolor_palette_overrides() -> Result<(), ProtocolError> {
        let hybrid = REFERENCE_MANIFEST.replace(
            "\"default_wallpaper\": \"lluvia.jpg\",",
            "\"default_wallpaper\": \"lluvia.jpg\",\n        \"palette_overrides\": { \"seed\": \"#a855f7\", \"primary\": \"#a855f7\", \"secondary\": \"#38bdf8\", \"tertiary\": \"#f472b6\", \"surface\": \"#0f0b18\", \"harmony\": \"triadic\" },",
        );
        let manifest = ThemeManifest::from_json_str(&hybrid)?;
        let overrides = manifest
            .palette_overrides
            .as_ref()
            .ok_or_else(|| ProtocolError::InvalidHexColor("missing overrides".to_owned()))?;
        assert_eq!(
            overrides.secondary.as_ref().map(HexColor::as_str),
            Some("#38bdf8")
        );
        assert_eq!(
            overrides.tertiary.as_ref().map(HexColor::as_str),
            Some("#f472b6")
        );
        assert_eq!(overrides.harmony, PaletteHarmony::Triadic);
        Ok(())
    }

    #[test]
    fn manifest_validates_multihybrid_accents_bounds_1_to_12() {
        let make_json = |accents_json: &str| {
            format!(
                r##"{{
                    "schema_version": 2,
                    "id": "prism-test",
                    "name": "Prism Test",
                    "author": "aether",
                    "version": "1.0.0",
                    "mode": "dark",
                    "color_strategy": "oklch_apca",
                    "default_wallpaper": "wallpapers/01.webp",
                    "palette_overrides": {{
                        "surface": "#100e14",
                        "harmony": "multihybrid",
                        "accents": {accents_json}
                    }},
                    "geometry": {{ "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 }},
                    "physics": {{ "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 }},
                    "effects": {{ "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }}
                }}"##
            )
        };
        assert!(matches!(
            ThemeManifest::from_json_str(&make_json("[]")),
            Err(ProtocolError::InvalidAccentPalette { count: 0 })
        ));
        let thirteen = r##"["#ef4444","#f97316","#f59e0b","#eab308","#84cc16","#22c55e","#10b981","#14b8a6","#06b6d4","#3b82f6","#6366f1","#a855f7","#ec4899"]"##;
        assert!(matches!(
            ThemeManifest::from_json_str(&make_json(thirteen)),
            Err(ProtocolError::InvalidAccentPalette { count: 13 })
        ));
        let twelve = r##"["#ef4444","#f97316","#f59e0b","#eab308","#84cc16","#22c55e","#10b981","#14b8a6","#06b6d4","#3b82f6","#6366f1","#a855f7"]"##;
        assert!(ThemeManifest::from_json_str(&make_json(twelve)).is_ok());
    }

    #[test]
    fn manifest_defaults_rendering_style_and_detects_pixel_art() -> Result<(), ProtocolError> {
        let standard = ThemeManifest::from_json_str(REFERENCE_MANIFEST)?;
        assert_eq!(standard.rendering_style, RenderingStyle::Standard);
        assert!(!standard.is_pixel_art());

        let explicit = REFERENCE_MANIFEST.replace(
            "\"mode\": \"dark\",",
            "\"mode\": \"dark\",\n        \"rendering_style\": \"pixel_art\",",
        );
        let parsed_explicit = ThemeManifest::from_json_str(&explicit)?;
        assert_eq!(parsed_explicit.rendering_style, RenderingStyle::PixelArt);
        assert!(parsed_explicit.is_pixel_art());

        let retro =
            REFERENCE_MANIFEST.replace("\"id\": \"evergreen\",", "\"id\": \"gameboy-sage\",");
        let parsed_retro = ThemeManifest::from_json_str(&retro)?;
        assert_eq!(parsed_retro.rendering_style, RenderingStyle::Standard);
        assert_eq!(
            parsed_retro.effective_rendering_style(),
            RenderingStyle::PixelArt
        );
        assert!(parsed_retro.is_pixel_art());
        Ok(())
    }

    #[test]
    fn wallpaper_transition_parses_all_six_shaders_and_roundtrips_ipc() -> Result<(), ProtocolError>
    {
        for (token, expected) in [
            ("auto", WallpaperTransition::Auto),
            ("crossfade_organic", WallpaperTransition::CrossfadeOrganic),
            ("radial_mist", WallpaperTransition::RadialMist),
            ("prismatic_wipe", WallpaperTransition::PrismaticWipe),
            ("glacial_fracture", WallpaperTransition::GlacialFracture),
            ("pixel_dissolve", WallpaperTransition::PixelDissolve),
            ("eclipse_iris", WallpaperTransition::EclipseIris),
        ] {
            let parsed: WallpaperTransition = token.parse()?;
            assert_eq!(parsed, expected);
            let req = IpcRequest::new(IpcCommand::SetWallpaperTransition { transition: parsed });
            let encoded = encode_ndjson(&req)?;
            let decoded: IpcRequest = decode_ndjson(&encoded)?;
            assert_eq!(decoded, req);
        }
        assert!(matches!(
            "invalid_fx".parse::<WallpaperTransition>(),
            Err(ProtocolError::InvalidWallpaperTransition(_))
        ));
        Ok(())
    }

    #[test]
    fn bar_material_maps_all_featured_themes_and_respects_overrides() -> Result<(), ProtocolError> {
        let cases = [
            ("chroma-flow", BarMaterial::PrismSpectrum),
            ("prog-prism", BarMaterial::PrismSpectrum),
            ("acid-mandala", BarMaterial::PrismSpectrum),
            ("glacial", BarMaterial::FrostCrystal),
            ("polar-aurora", BarMaterial::FrostCrystal),
            ("frutiger-aqua", BarMaterial::AeroGloss),
            ("pixel-arcade", BarMaterial::PixelDither),
            ("pixel-valley", BarMaterial::PixelDither),
            ("pixel-dungeon", BarMaterial::PixelDither),
            ("gameboy-sage", BarMaterial::PixelDither),
            ("pixel-lofi", BarMaterial::PixelDither),
            ("cyber-bit", BarMaterial::PixelDither),
            ("pop-halftone", BarMaterial::HalftoneInk),
            ("e-ink-paper", BarMaterial::PaperGrain),
            ("ukiyo-ink", BarMaterial::PaperGrain),
            ("crt-phosphor", BarMaterial::ScanlineCrt),
            ("blueprint-cad", BarMaterial::CadGrid),
            ("kintsugi-lacquer", BarMaterial::KintsugiVeins),
            ("noir-artdeco", BarMaterial::KintsugiVeins),
            ("clockwork-brass", BarMaterial::BrassRivets),
            ("stained-cathedral", BarMaterial::StainedLead),
            ("evergreen", BarMaterial::GlassClean),
        ];
        for (theme_id, expected) in cases {
            assert_eq!(
                resolve_effective_bar_material(theme_id, None, RenderingStyle::Standard),
                expected
            );
        }
        assert_eq!(
            resolve_effective_bar_material("custom-retro", None, RenderingStyle::PixelArt),
            BarMaterial::PixelDither
        );
        assert_eq!(
            resolve_effective_bar_material(
                "evergreen",
                Some(BarMaterial::KintsugiVeins),
                RenderingStyle::Standard
            ),
            BarMaterial::KintsugiVeins
        );

        let with_explicit = REFERENCE_MANIFEST.replace(
            "\"mode\": \"dark\",",
            "\"mode\": \"dark\",\n        \"bar_material\": \"frost_crystal\",\n        \"bar_material_intensity\": 85,",
        );
        let parsed = ThemeManifest::from_json_str(&with_explicit)?;
        assert_eq!(parsed.effective_bar_material(), BarMaterial::FrostCrystal);
        assert_eq!(
            parsed
                .bar_material_intensity
                .map(BarMaterialIntensity::percent),
            Some(85)
        );
        assert!(matches!(
            BarMaterialIntensity::new(101),
            Err(ProtocolError::InvalidBarMaterialIntensity(101))
        ));

        let legacy = ThemeManifest::from_json_str(REFERENCE_MANIFEST)?;
        assert_eq!(legacy.bar_material, None);
        assert_eq!(legacy.effective_bar_material(), BarMaterial::GlassClean);
        Ok(())
    }

    #[test]
    fn bar_material_runtime_degrades_for_clean_eco_and_gaming_and_roundtrips_ipc()
    -> Result<(), ProtocolError> {
        assert_eq!(
            resolve_runtime_bar_material(
                BarMaterial::PrismSpectrum,
                BarMaterialMode::Theme,
                false,
                GameModeState::Inactive
            ),
            BarMaterial::PrismSpectrum
        );
        assert_eq!(
            resolve_runtime_bar_material(
                BarMaterial::PrismSpectrum,
                BarMaterialMode::Clean,
                false,
                GameModeState::Inactive
            ),
            BarMaterial::GlassClean
        );
        assert_eq!(
            resolve_runtime_bar_material(
                BarMaterial::FrostCrystal,
                BarMaterialMode::Theme,
                true,
                GameModeState::Inactive
            ),
            BarMaterial::GlassClean
        );
        assert_eq!(
            resolve_runtime_bar_material(
                BarMaterial::AeroGloss,
                BarMaterialMode::Theme,
                false,
                GameModeState::Active
            ),
            BarMaterial::GlassClean
        );

        assert_eq!("theme".parse::<BarMaterialMode>()?, BarMaterialMode::Theme);
        assert_eq!("clean".parse::<BarMaterialMode>()?, BarMaterialMode::Clean);
        assert!(matches!(
            "invalid".parse::<BarMaterialMode>(),
            Err(ProtocolError::InvalidBarMaterialMode(_))
        ));

        let req = IpcRequest::new(IpcCommand::SetBarMaterialMode {
            mode: BarMaterialMode::Clean,
        });
        let encoded = encode_ndjson(&req)?;
        let decoded: IpcRequest = decode_ndjson(&encoded)?;
        assert_eq!(decoded, req);
        Ok(())
    }
}
