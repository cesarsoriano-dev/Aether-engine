//! Daemon state store, bounded subscriber fan-out, theme gallery rotation,
//! and atomic `active_state.json` persistence.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aether_compositor::{CompositorEvent, WorkspaceSnapshot};
use aether_core::{
    GameModeSignal, OklchColor, RgbColor, SystemMetricsCollector, TemplateContext, WindowGameClass,
    XdgPaths, apply_widget_layout_preset, classify_wallpaper_extension, classify_wallpaper_file,
    classify_window_game, derive_palette_with_overrides, detect_serial_ports_in,
    discover_installed_themes, discover_theme_wallpapers, ensure_all_widget_placements,
    evaluate_audio_visualizer_state, evaluate_widgets_runtime_state, inspect_app_integrations,
    render_all_templates, resolve_effective_pet_asset, resolve_effective_widget_appearance,
    select_next_wallpaper_variant, set_widget_visibility, sync_app_integrations,
    sync_placements_from_toggles, upsert_widget_placement, write_atomic, write_rendered_templates,
};
use aether_protocol::{
    AccentMode, ActiveState, AudioPlaybackState, AudioSpectrumState, BarPosition, BarStyle,
    CaffeineMode, CalendarEventDraft, CalendarEventItem, ClockQuote, CursorSize, CursorThemeSource,
    DesktopAppId, DesktopWidgetsConfig, DesktopWidgetsSuspendReason, DockVisibilityMode,
    EditModeState, GameModeState, GeometryConfig, HexColor, IPC_PROTOCOL_VERSION, IpcEvent,
    IpcEventPayload, KeyboardLayout, MAX_CALENDAR_EVENTS, MAX_QUICK_NOTES, MonitorName,
    MotionPreference, NightLightState, NotificationMode, NotificationUrgency, OverlayVisibility,
    PaletteHarmony, PerformanceProfile, PetAssetSource, PointerAccelProfile, ProtocolError,
    QuickNoteDraft, QuickNoteItem, QuickNoteKind, QuickNoteState, QuickNoteText,
    ResolvedWidgetAppearance, SafeRelativePath, ScreenshotCaptureMode, ScreenshotSessionInfo,
    SettingsHubState, SoundEffectsMode, StoredNotification, SystemMetrics, ThemeId, ThemeManifest,
    ThemeMode, UiLanguage, VisualizerStyle, WallpaperState, WeatherFetchState, WeatherLocation,
    WidgetGaugeStyle, WidgetGlowLevel, WidgetKind, WidgetLayoutPreset, WidgetPlacement,
    WidgetSurfaceStyle, WidgetToggle, WidgetVisibility, default_pinned_dock_apps, encode_ndjson,
};
use tokio::sync::mpsc;

use crate::cursor_runtime::{
    discover_installed_cursor_themes, resolve_effective_cursor_theme, sync_theme_bundled_cursor,
};
use crate::error::DaemonError;
use crate::notifications::{HistoryMutation, NotificationHistory};
use crate::pause_engine::{PowerProfile, SmartPauseEngine};
use crate::screenshot_runtime::cleanup_temp_capture;
use crate::settings_runtime::{
    MonitorRule, render_aether_hypr_conf, render_aether_hypr_lua, render_compositor_tokens,
    render_compositor_tokens_lua, render_hyprlock_conf,
};

/// Bounded per-client queue capacity preventing slow subscribers from stalling `aetherd`.
pub const CLIENT_CHANNEL_CAPACITY: usize = 64;

const DEFAULT_THEME_ID: &str = "evergreen";
const DEFAULT_ACCENT_HEX: &str = "#4c9a6e";
const FALLBACK_MONITOR_NAME: &str = "DP-1";

/// Authoritative in-memory daemon state synchronized atomically to `$XDG_STATE_HOME`.
pub struct DaemonState {
    active: ActiveState,
    xdg: XdgPaths,
    themes_root: PathBuf,
    config_home: PathBuf,
    pause_engine: SmartPauseEngine,
    metrics_collector: SystemMetricsCollector,
    last_metrics: Option<SystemMetrics>,
    notification_history: NotificationHistory,
    audio_playback: AudioPlaybackState,
    next_screenshot_session_id: u64,
    pending_monitor: Option<(u64, PendingMonitorConfig)>,
    next_monitor_token: u64,
    subscribers: Vec<mpsc::Sender<String>>,
}

/// Last-known-good and freshly applied monitor rules awaiting explicit user confirmation.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingMonitorConfig {
    pub previous: MonitorRule,
    pub applied: MonitorRule,
}

impl DaemonState {
    /// Registers a pending monitor configuration and returns its unique confirmation token.
    /// Re-applying the same monitor while pending preserves the original last-known-good rule.
    pub fn begin_monitor_confirmation(&mut self, mut pending: PendingMonitorConfig) -> u64 {
        if let Some((_, existing)) = self.pending_monitor.take() {
            if existing.applied.monitor == pending.applied.monitor {
                pending.previous = existing.previous;
            }
        }
        let token = self.next_monitor_token;
        self.next_monitor_token = self.next_monitor_token.saturating_add(1);
        self.pending_monitor = Some((token, pending));
        token
    }

    /// Returns the monitor whose configuration currently awaits confirmation, if any.
    #[must_use]
    pub fn pending_monitor_name(&self) -> Option<&MonitorName> {
        self.pending_monitor
            .as_ref()
            .map(|(_, pending)| &pending.applied.monitor)
    }

    /// Returns the confirmation token of the active pending configuration, if any.
    #[must_use]
    pub fn pending_monitor_token(&self) -> Option<u64> {
        self.pending_monitor.as_ref().map(|(token, _)| *token)
    }

    /// Takes the pending configuration unconditionally (explicit confirm / revert).
    pub fn take_pending_monitor(&mut self) -> Option<PendingMonitorConfig> {
        self.pending_monitor.take().map(|(_, pending)| pending)
    }

    /// Takes the pending configuration only if `token` still owns it (countdown expiry).
    pub fn take_pending_monitor_if_current(&mut self, token: u64) -> Option<PendingMonitorConfig> {
        match self.pending_monitor_token() {
            Some(current) if current == token => self.take_pending_monitor(),
            _ => None,
        }
    }

    /// Broadcasts a non-persisted event tagged with the current state revision.
    pub fn broadcast_ephemeral(&mut self, payload: IpcEventPayload) {
        let event = IpcEvent::new(self.active.state_revision, payload);
        self.broadcast(&event);
    }

    /// Returns the user configuration home (`$XDG_CONFIG_HOME`).
    #[must_use]
    pub fn config_home_dir(&self) -> &Path {
        &self.config_home
    }
}

impl DaemonState {
    /// Hydrates state from `active_state.json` if valid, discovers active theme wallpapers,
    /// inspects app symlink integrations, and falls back to clean defaults.
    pub fn load_or_default(
        xdg: XdgPaths,
        themes_root: PathBuf,
        config_home: PathBuf,
    ) -> Result<Self, DaemonError> {
        let mut active = load_persisted_state(&xdg).unwrap_or(default_active_state()?);
        active.settings_hub = SettingsHubState::Hidden;
        active.launcher = OverlayVisibility::Hidden;
        active.clipboard = OverlayVisibility::Hidden;
        active.wallpaper_picker = OverlayVisibility::Hidden;
        active.session_overlay = OverlayVisibility::Hidden;
        active.screenshot_session = None;
        active.widget_gallery = OverlayVisibility::Hidden;
        active.widget_edit_mode = EditModeState::Inactive;
        active.game_mode = GameModeState::Inactive;
        ensure_all_widget_placements(&mut active.desktop_widgets);
        let notification_history = NotificationHistory::from_stored(active.notifications.clone());
        active.notifications = notification_history.items();
        active.unread_notifications = notification_history.unread_count();
        refresh_theme_metadata(&themes_root, &xdg, &mut active);
        active.serial_ports = detect_serial_ports_in(Path::new("/dev"));
        active.app_integrations = inspect_app_integrations(&config_home, &xdg);
        active.effective_motion_ms = active
            .motion_preference
            .effective_duration_ms(active.game_mode, active.performance_profile);
        active.desktop_widgets_state = evaluate_widgets_runtime_state(
            &active.desktop_widgets,
            active.game_mode,
            active.performance_profile,
            WidgetToggle::Disabled,
        );

        let mut pause_engine = SmartPauseEngine::new();
        for monitor in active.wallpapers.keys() {
            pause_engine.register_monitor(monitor.clone());
        }
        if active.eco_mode {
            pause_engine.set_power_profile(PowerProfile::BatteryEco);
        }

        Ok(Self {
            active,
            xdg,
            themes_root,
            config_home,
            pause_engine,
            metrics_collector: SystemMetricsCollector::new(),
            last_metrics: None,
            notification_history,
            audio_playback: AudioPlaybackState::Stopped,
            next_screenshot_session_id: 1,
            pending_monitor: None,
            next_monitor_token: 1,
            subscribers: Vec::new(),
        })
    }

    /// Registers a new IPC client subscriber with a bounded channel and returns both ends.
    pub fn subscribe(&mut self) -> (mpsc::Sender<String>, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel(CLIENT_CHANNEL_CAPACITY);
        self.subscribers.push(tx.clone());
        (tx, rx)
    }

    /// Builds a `FullStateSnapshot` event after refreshing on-demand serial port status.
    pub fn snapshot_event(&mut self) -> IpcEvent {
        self.active.serial_ports = detect_serial_ports_in(Path::new("/dev"));
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::FullStateSnapshot {
                state: Box::new(self.active.clone()),
            },
        )
    }

    /// Returns the current monotonic state revision.
    #[must_use]
    pub const fn state_revision(&self) -> u64 {
        self.active.state_revision
    }

    /// Returns the currently active `ThemeId`.
    #[must_use]
    pub fn active_theme_id(&self) -> ThemeId {
        self.active.active_theme.clone()
    }

    /// Returns a cloned copy of `XdgPaths` for background `spawn_blocking` warmup tasks.
    #[must_use]
    pub fn xdg_paths(&self) -> XdgPaths {
        self.xdg.clone()
    }

    /// Returns the configured themes root directory.
    #[must_use]
    pub fn themes_root(&self) -> PathBuf {
        self.themes_root.clone()
    }

    /// Returns true while at least one IPC client is subscribed.
    #[must_use]
    pub fn has_subscribers(&self) -> bool {
        !self.subscribers.is_empty()
    }

    /// Returns the most recently sampled network RX rate in KiB/s.
    #[must_use]
    pub fn latest_metrics_rx_kib_s(&self) -> u32 {
        self.last_metrics
            .as_ref()
            .map_or(0, |metrics| metrics.net_rx_kib_s)
    }

    /// Returns the most recently sampled network TX rate in KiB/s.
    #[must_use]
    pub fn latest_metrics_tx_kib_s(&self) -> u32 {
        self.last_metrics
            .as_ref()
            .map_or(0, |metrics| metrics.net_tx_kib_s)
    }

    /// Samples current hardware metrics immediately for an explicit `GetSystemMetrics` request.
    pub fn sample_metrics_event(&mut self) -> IpcEvent {
        let metrics = self.metrics_collector.collect();
        self.last_metrics = Some(metrics);
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SystemMetricsUpdated(metrics),
        )
    }

    /// Samples metrics only when subscribers are attached and broadcasts ONLY on delta change
    /// so Quickshell never repaints unchanged frames.
    pub fn broadcast_metrics_if_changed(&mut self) {
        if self.subscribers.is_empty() {
            return;
        }
        let metrics = self.metrics_collector.collect();
        if self.last_metrics == Some(metrics) {
            return;
        }
        self.last_metrics = Some(metrics);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SystemMetricsUpdated(metrics),
        );
        self.broadcast(&event);
    }

    /// Refreshes gallery metadata after background thumbnail precomputation finishes and
    /// broadcasts `WallpapersGalleryUpdated` when `theme_id` is still active.
    pub fn notify_thumbnails_warmed(&mut self, theme_id: &ThemeId) {
        if self.active.active_theme != *theme_id {
            return;
        }
        refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        if self.bump_and_persist().is_ok() {
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WallpapersGalleryUpdated {
                    theme_id: theme_id.clone(),
                    wallpapers: self.active.available_wallpapers.clone(),
                },
            );
            self.broadcast(&event);
        }
    }

    /// Applies a theme change, refreshes its wallpaper gallery, generates app templates,
    /// persists atomically, and broadcasts the update.
    pub fn apply_theme(&mut self, theme_id: ThemeId) -> Result<IpcEvent, DaemonError> {
        self.active.active_theme = theme_id.clone();
        refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        if let Some(manifest) =
            read_active_theme_manifest(&self.themes_root, &self.active.active_theme)
        {
            sync_monitor_wallpapers_to_theme_default(
                &self.themes_root,
                &self.active.active_theme,
                &manifest,
                &mut self.active.wallpapers,
            );
        }
        let _ = render_and_write_theme_templates(&self.themes_root, &self.xdg, &self.active);
        self.active.app_integrations = inspect_app_integrations(&self.config_home, &self.xdg);
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let event = IpcEvent::new(rev, IpcEventPayload::ThemeApplied { theme_id });
        self.broadcast(&event);
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::DesktopWidgetsConfigChanged {
                config: Box::new(self.active.desktop_widgets.clone()),
                resolved_pet_asset: self.active.resolved_pet_asset.clone(),
                resolved_appearance: self.current_resolved_appearance(),
            },
        ));
        Ok(event)
    }

    /// Updates a monitor's wallpaper state, bumps `state_revision`, persists atomically, and fans out.
    pub fn set_wallpaper(
        &mut self,
        monitor: MonitorName,
        path: SafeRelativePath,
        blake3_hash: Option<String>,
    ) -> Result<IpcEvent, DaemonError> {
        self.pause_engine.register_monitor(monitor.clone());
        let resolved_path =
            resolve_theme_asset_abs(&self.themes_root, &self.active.active_theme, path.as_str());
        let kind = resolved_path.as_deref().map(Path::new).map_or_else(
            || classify_wallpaper_extension(path.as_str()),
            classify_wallpaper_file,
        );
        let paused = matches!(
            self.pause_engine.effective_playback(&monitor),
            crate::pause_engine::WallpaperPlayback::Paused
        );
        let wallpaper = WallpaperState {
            path,
            resolved_path,
            kind,
            blake3_hash,
            paused,
        };
        self.active
            .wallpapers
            .insert(monitor.clone(), wallpaper.clone());
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WallpaperUpdated { monitor, wallpaper },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Rotates circularly to the next wallpaper variant of the active theme in `< 15 ms`.
    /// When `monitor` is `None`, rotates all registered monitors in lockstep so every active screen
    /// updates immediately on `Super + W`.
    pub fn next_wallpaper(
        &mut self,
        monitor: Option<MonitorName>,
    ) -> Result<IpcEvent, DaemonError> {
        if self.active.available_wallpapers.is_empty() {
            refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        }

        let explicit_target = monitor.is_some();
        let target_monitor = match monitor {
            Some(explicit) => explicit,
            None => self
                .active
                .wallpapers
                .keys()
                .next()
                .cloned()
                .unwrap_or(MonitorName::new(FALLBACK_MONITOR_NAME)?),
        };

        let current_path = self
            .active
            .wallpapers
            .get(&target_monitor)
            .map(|state| &state.path);
        let next_variant =
            select_next_wallpaper_variant(&self.active.available_wallpapers, current_path)
                .cloned()
                .ok_or_else(|| aether_core::CoreError::Io {
                    path: self
                        .themes_root
                        .join(self.active.active_theme.as_str())
                        .join("wallpapers"),
                    source: std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "active theme has no wallpaper variants to rotate",
                    ),
                })?;

        if explicit_target {
            return self.set_wallpaper(target_monitor, next_variant.path, None);
        }

        let mut monitors: Vec<MonitorName> = self.active.wallpapers.keys().cloned().collect();
        let Some(last_monitor) = monitors.pop() else {
            return self.set_wallpaper(target_monitor, next_variant.path, None);
        };
        for mon in monitors {
            let _ = self.set_wallpaper(mon, next_variant.path.clone(), None)?;
        }
        self.set_wallpaper(last_monitor, next_variant.path, None)
    }

    /// Toggles `AetherSettingsHub.qml` visibility in-memory and enforces mutual exclusion
    /// against `AetherLauncher` and `AetherClipboardModal`.
    pub fn toggle_settings_hub(&mut self) -> IpcEvent {
        let next_state = self.active.settings_hub.toggled();
        self.active.settings_hub = next_state;
        if next_state == SettingsHubState::Visible {
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SettingsHubToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Toggles `AetherLauncher.qml` visibility in-memory and enforces mutual exclusion
    /// against `AetherSettingsHub` and `AetherClipboardModal`.
    pub fn toggle_launcher(&mut self) -> IpcEvent {
        let next_state = self.active.launcher.toggled();
        self.active.launcher = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LauncherToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Toggles `AetherClipboardModal.qml` visibility in-memory and enforces mutual exclusion
    /// against `AetherLauncher` and `AetherSettingsHub`.
    pub fn toggle_clipboard(&mut self) -> IpcEvent {
        let next_state = self.active.clipboard.toggled();
        self.active.clipboard = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ClipboardToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Returns the current visibility state of `AetherSettingsHub`.
    #[must_use]
    pub const fn settings_hub_state(&self) -> SettingsHubState {
        self.active.settings_hub
    }

    /// Returns the current visibility state of `AetherLauncher`.
    #[must_use]
    pub const fn launcher_state(&self) -> OverlayVisibility {
        self.active.launcher
    }

    /// Returns the current visibility state of `AetherClipboardModal`.
    #[must_use]
    pub const fn clipboard_state(&self) -> OverlayVisibility {
        self.active.clipboard
    }

    fn hide_settings_hub_if_visible(&mut self) {
        if self.active.settings_hub == SettingsHubState::Visible {
            self.active.settings_hub = SettingsHubState::Hidden;
            let hide_hub = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::SettingsHubToggled {
                    state: SettingsHubState::Hidden,
                },
            );
            self.broadcast(&hide_hub);
        }
    }

    fn hide_launcher_if_visible(&mut self) {
        if self.active.launcher == OverlayVisibility::Visible {
            self.active.launcher = OverlayVisibility::Hidden;
            let hide_launcher = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::LauncherToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&hide_launcher);
        }
    }

    fn hide_clipboard_if_visible(&mut self) {
        if self.active.clipboard == OverlayVisibility::Visible {
            self.active.clipboard = OverlayVisibility::Hidden;
            let hide_clip = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::ClipboardToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&hide_clip);
        }
    }

    fn hide_wallpaper_picker_if_visible(&mut self) {
        if self.active.wallpaper_picker == OverlayVisibility::Visible {
            self.active.wallpaper_picker = OverlayVisibility::Hidden;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WallpaperPickerToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&event);
        }
    }

    /// Toggles the cinematic full-screen Wallpaper & Theme Fast Picker (`Super + Shift + W`)
    /// with mutual exclusion across all other overlays.
    pub fn toggle_wallpaper_picker(&mut self) -> IpcEvent {
        let next_state = self.active.wallpaper_picker.toggled();
        self.active.wallpaper_picker = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
            refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WallpaperPickerToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Returns the current visibility state of `FastPicker.qml`.
    #[must_use]
    pub const fn wallpaper_picker_state(&self) -> OverlayVisibility {
        self.active.wallpaper_picker
    }

    fn hide_widget_gallery_if_visible(&mut self) {
        if self.active.widget_gallery == OverlayVisibility::Visible {
            self.active.widget_gallery = OverlayVisibility::Hidden;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WidgetGalleryToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&event);
        }
    }

    fn hide_session_overlay_if_visible(&mut self) {
        if self.active.session_overlay == OverlayVisibility::Visible {
            self.active.session_overlay = OverlayVisibility::Hidden;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::SessionOverlayToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&event);
        }
    }

    /// Toggles the full-screen Glassmorphism Session/Suspend overlay (`Super + S`) with mutual exclusion.
    pub fn toggle_session_overlay(&mut self) -> IpcEvent {
        let next_state = self.active.session_overlay.toggled();
        self.active.session_overlay = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SessionOverlayToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Allocates a monotonically increasing ephemeral screenshot session ID.
    pub fn allocate_screenshot_session_id(&mut self) -> u64 {
        let id = self.next_screenshot_session_id;
        self.next_screenshot_session_id = self.next_screenshot_session_id.saturating_add(1);
        id
    }

    /// Opens a native Screenshot Studio session with mutual exclusion across all overlays.
    pub fn open_screenshot_session(
        &mut self,
        session_id: u64,
        image_path: String,
        image_width: u32,
        image_height: u32,
        mode: ScreenshotCaptureMode,
    ) -> IpcEvent {
        if let Some(prev) = self.active.screenshot_session.take() {
            cleanup_temp_capture(Path::new(&prev.image_path));
        }
        self.hide_settings_hub_if_visible();
        self.hide_launcher_if_visible();
        self.hide_clipboard_if_visible();
        self.hide_widget_gallery_if_visible();
        self.hide_session_overlay_if_visible();
        self.exit_widget_edit_mode_if_active();

        self.active.screenshot_session = Some(ScreenshotSessionInfo {
            session_id,
            image_path: image_path.clone(),
            image_width,
            image_height,
            mode,
        });
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ScreenshotSessionOpened {
                session_id,
                image_path,
                image_width,
                image_height,
                mode,
            },
        );
        self.broadcast(&event);
        event
    }

    /// Looks up the active temporary capture PNG path for `session_id`.
    #[must_use]
    pub fn screenshot_session_temp_path(&self, session_id: u64) -> Option<PathBuf> {
        let current = self.active.screenshot_session.as_ref()?;
        if session_id == 0 || current.session_id == session_id {
            return Some(PathBuf::from(&current.image_path));
        }
        None
    }

    /// Cancels or finishes a screenshot session, deletes its temporary PNG, and broadcasts close.
    pub fn cancel_screenshot_session(&mut self, session_id: u64) -> IpcEvent {
        let closed_id = if let Some(active_session) = self.active.screenshot_session.take() {
            cleanup_temp_capture(Path::new(&active_session.image_path));
            active_session.session_id
        } else {
            session_id
        };
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ScreenshotSessionClosed {
                session_id: closed_id,
            },
        );
        self.broadcast(&event);
        event
    }

    fn exit_widget_edit_mode_if_active(&mut self) {
        if self.active.widget_edit_mode == EditModeState::Active {
            self.active.widget_edit_mode = EditModeState::Inactive;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WidgetEditModeChanged {
                    state: EditModeState::Inactive,
                },
            );
            self.broadcast(&event);
        }
    }

    /// Toggles the native Widget Gallery modal overlay with mutual exclusion.
    pub fn toggle_widget_gallery(&mut self) -> IpcEvent {
        let next_state = self.active.widget_gallery.toggled();
        self.active.widget_gallery = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WidgetGalleryToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Activates or deactivates desktop widget drag-and-drop edit mode with mutual exclusion.
    pub fn set_widget_edit_mode(&mut self, state: EditModeState) -> IpcEvent {
        self.active.widget_edit_mode = state;
        if state.is_active() {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WidgetEditModeChanged { state },
        );
        self.broadcast(&event);
        event
    }

    /// Updates a single desktop widget's normalized coordinates/scale/visibility and persists atomically.
    pub fn set_widget_placement(
        &mut self,
        placement: WidgetPlacement,
    ) -> Result<IpcEvent, DaemonError> {
        upsert_widget_placement(&mut self.active.desktop_widgets, placement);
        self.broadcast_mutated_desktop_widgets()
    }

    /// Makes a native desktop widget visible on the desktop canvas and persists atomically.
    pub fn add_desktop_widget(&mut self, kind: WidgetKind) -> Result<IpcEvent, DaemonError> {
        self.active.desktop_widgets.enabled = WidgetToggle::Enabled;
        set_widget_visibility(
            &mut self.active.desktop_widgets,
            kind,
            WidgetVisibility::Visible,
        );
        self.broadcast_mutated_desktop_widgets()
    }

    /// Hides a native desktop widget from the desktop canvas while keeping its coordinates.
    pub fn remove_desktop_widget(&mut self, kind: WidgetKind) -> Result<IpcEvent, DaemonError> {
        set_widget_visibility(
            &mut self.active.desktop_widgets,
            kind,
            WidgetVisibility::Hidden,
        );
        self.broadcast_mutated_desktop_widgets()
    }

    /// Applies one of the 4 curated desktop widget layout presets and persists atomically.
    pub fn apply_widget_layout_preset(
        &mut self,
        preset: WidgetLayoutPreset,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.desktop_widgets.enabled = WidgetToggle::Enabled;
        apply_widget_layout_preset(&mut self.active.desktop_widgets, preset);
        self.broadcast_mutated_desktop_widgets()
    }

    fn broadcast_mutated_desktop_widgets(&mut self) -> Result<IpcEvent, DaemonError> {
        self.refresh_resolved_widgets_state();
        let next_runtime_state = self.recompute_desktop_widgets_state();
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let event = IpcEvent::new(
            rev,
            IpcEventPayload::DesktopWidgetsConfigChanged {
                config: Box::new(self.active.desktop_widgets.clone()),
                resolved_pet_asset: self.active.resolved_pet_asset.clone(),
                resolved_appearance: self.current_resolved_appearance(),
            },
        );
        self.broadcast(&event);
        if let Some(state) = next_runtime_state {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }
        Ok(event)
    }

    /// Records an incoming desktop notification into the bounded RAM ring buffer
    /// (both in `Normal` and `DoNotDisturb` modes) and broadcasts the live & history events.
    pub fn record_notification(
        &mut self,
        app_name: &str,
        summary: &str,
        body: &str,
        urgency: NotificationUrgency,
    ) -> IpcEvent {
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (stored, disposition) = self.notification_history.record(
            app_name,
            summary,
            body,
            urgency,
            now_unix,
            self.active.notification_mode,
        );
        self.sync_notification_snapshot();
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let rev = self.active.state_revision;
        let received = IpcEvent::new(
            rev,
            IpcEventPayload::NotificationReceived {
                notification: stored,
                disposition,
            },
        );
        let history_event = self.notification_history_event(rev);
        self.broadcast(&received);
        self.broadcast(&history_event);
        history_event
    }

    /// Removes a single notification from RAM history by ID and broadcasts if changed.
    pub fn dismiss_notification_history_item(&mut self, id: u64) -> IpcEvent {
        if self.notification_history.dismiss(id) == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    /// Clears all notifications from RAM history and broadcasts the empty state.
    pub fn clear_notification_history(&mut self) -> IpcEvent {
        if self.notification_history.clear() == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    /// Marks every stored notification as `ReadStatus::Read` and broadcasts the updated count.
    pub fn mark_notifications_read(&mut self) -> IpcEvent {
        if self.notification_history.mark_all_read() == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    /// Returns the stored notification history slice for diagnostics/tests.
    #[must_use]
    pub fn notifications(&self) -> &[StoredNotification] {
        &self.active.notifications
    }

    /// Returns the unread notification count.
    #[must_use]
    pub const fn unread_notifications(&self) -> usize {
        self.active.unread_notifications
    }

    fn sync_notification_snapshot(&mut self) {
        self.active.notifications = self.notification_history.items();
        self.active.unread_notifications = self.notification_history.unread_count();
    }

    fn notification_history_event(&self, rev: u64) -> IpcEvent {
        IpcEvent::new(
            rev,
            IpcEventPayload::NotificationHistoryUpdated {
                notifications: self.active.notifications.clone(),
                unread_count: self.active.unread_notifications,
            },
        )
    }

    /// Toggles a `DesktopAppId` in `favorite_apps`, persists atomically, and broadcasts changes.
    pub fn toggle_favorite_app(&mut self, app_id: DesktopAppId) -> Result<IpcEvent, DaemonError> {
        if let Some(pos) = self
            .active
            .favorite_apps
            .iter()
            .position(|existing| *existing == app_id)
        {
            self.active.favorite_apps.remove(pos);
        } else {
            self.active.favorite_apps.push(app_id);
        }
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::FavoriteAppsChanged {
                apps: self.active.favorite_apps.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Replaces the ordered pinned dock apps list (deduplicated), persists atomically, and broadcasts.
    pub fn set_pinned_dock_apps(
        &mut self,
        apps: Vec<DesktopAppId>,
    ) -> Result<IpcEvent, DaemonError> {
        let mut deduped = Vec::with_capacity(apps.len());
        for app in apps {
            if !deduped.contains(&app) {
                deduped.push(app);
            }
        }
        self.active.pinned_dock_apps = deduped;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::PinnedDockAppsChanged {
                apps: self.active.pinned_dock_apps.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates `DockVisibilityMode`, persists atomically, and broadcasts changes.
    pub fn set_dock_mode(&mut self, mode: DockVisibilityMode) -> Result<IpcEvent, DaemonError> {
        self.active.dock_mode = mode;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::DockModeChanged { mode },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates UI motion preference, recomputes `effective_motion_ms`, persists, and broadcasts.
    pub fn set_motion_preference(
        &mut self,
        preference: MotionPreference,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.motion_preference = preference;
        self.recompute_effective_motion_ms();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::MotionPreferenceChanged {
                preference,
                effective_motion_ms: self.active.effective_motion_ms,
                game_mode: self.active.game_mode,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates system sound effects mode, persists atomically, and broadcasts changes.
    pub fn set_sound_effects_mode(
        &mut self,
        mode: SoundEffectsMode,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.sound_effects_mode = mode;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SoundEffectsModeChanged { mode },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Returns the tuple of gating states required by `SoundRuntime::play_if_allowed`.
    #[must_use]
    pub const fn sound_gating_state(&self) -> (SoundEffectsMode, NotificationMode, GameModeState) {
        (
            self.active.sound_effects_mode,
            self.active.notification_mode,
            self.active.game_mode,
        )
    }

    /// Inspects all managed application symlinks without modifying disk.
    pub fn app_integration_status_event(&mut self) -> IpcEvent {
        let entries = inspect_app_integrations(&self.config_home, &self.xdg);
        self.active.app_integrations = entries.clone();
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::AppIntegrationsUpdated { entries },
        )
    }

    /// Generates current templates, creates/updates atomic symlinks with `.aether.bak` backups,
    /// and broadcasts the updated integration status list.
    pub fn sync_apps(&mut self) -> Result<IpcEvent, DaemonError> {
        render_and_write_theme_templates(&self.themes_root, &self.xdg, &self.active)?;
        let entries = sync_app_integrations(&self.config_home, &self.xdg)?;
        self.active.app_integrations = entries.clone();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::AppIntegrationsUpdated { entries },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates persisted wallpaper desktop widget settings and recomputes suspension state.
    pub fn update_desktop_widgets_config(
        &mut self,
        config: DesktopWidgetsConfig,
    ) -> Result<IpcEvent, DaemonError> {
        let mut synced = config;
        sync_placements_from_toggles(&mut synced);
        self.active.desktop_widgets = synced.clone();
        self.refresh_resolved_widgets_state();
        let next_runtime_state = self.recompute_desktop_widgets_state();
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let event = IpcEvent::new(
            rev,
            IpcEventPayload::DesktopWidgetsConfigChanged {
                config: Box::new(synced),
                resolved_pet_asset: self.active.resolved_pet_asset.clone(),
                resolved_appearance: self.current_resolved_appearance(),
            },
        );
        self.broadcast(&event);
        if let Some(state) = next_runtime_state {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }
        Ok(event)
    }

    /// Updates the desktop pet asset source (`ThemeDefault` or `CustomOverride`).
    pub fn set_desktop_pet_asset(
        &mut self,
        source: PetAssetSource,
    ) -> Result<IpcEvent, DaemonError> {
        let mut config = self.active.desktop_widgets.clone();
        config.pet_widget.asset_source = source;
        self.update_desktop_widgets_config(config)
    }

    /// Returns the currently resolved desktop pet asset path (if any).
    #[must_use]
    pub fn resolved_pet_asset(&self) -> Option<&str> {
        self.active.resolved_pet_asset.as_deref()
    }

    fn current_resolved_appearance(&self) -> ResolvedWidgetAppearance {
        ResolvedWidgetAppearance {
            surface_style: self.active.resolved_widget_style,
            gauge_style: self.active.resolved_gauge_style,
            clock_quote: self.active.resolved_clock_quote.clone(),
            glow_level: self.active.resolved_glow_level,
            visualizer_style: self.active.resolved_visualizer_style,
        }
    }

    fn refresh_resolved_widgets_state(&mut self) {
        let manifest = read_active_theme_manifest(&self.themes_root, &self.active.active_theme);
        let manifest_pet = manifest.as_ref().and_then(|m| m.default_pet.as_ref());
        let manifest_widgets = manifest.as_ref().and_then(|m| m.widgets.as_ref());
        self.active.resolved_pet_asset = resolve_effective_pet_asset(
            &self.active.desktop_widgets.pet_widget.asset_source,
            &self.themes_root,
            &self.active.active_theme,
            manifest_pet,
        );
        let appearance =
            resolve_effective_widget_appearance(&self.active.desktop_widgets, manifest_widgets);
        self.active.resolved_widget_style = appearance.surface_style;
        self.active.resolved_gauge_style = appearance.gauge_style;
        self.active.resolved_clock_quote = appearance.clock_quote;
        self.active.resolved_glow_level = appearance.glow_level;
        self.active.resolved_visualizer_style = appearance.visualizer_style;
    }

    /// Updates persisted cursor pixel size (`16..=64`), persists atomically, and broadcasts `CursorConfigChanged`.
    pub fn set_cursor_size(&mut self, size: CursorSize) -> Result<IpcEvent, DaemonError> {
        self.active.cursor_size = size;
        refresh_cursor_metadata(&self.themes_root, &mut self.active);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CursorConfigChanged {
                size: self.active.cursor_size,
                source: self.active.cursor_theme_source.clone(),
                resolved_theme: self.active.resolved_cursor_theme.clone(),
                available_themes: self.active.available_cursor_themes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates persisted cursor theme source (`ThemeDefault` or `CustomTheme`), persists, and broadcasts.
    pub fn set_cursor_theme(&mut self, source: CursorThemeSource) -> Result<IpcEvent, DaemonError> {
        self.active.cursor_theme_source = source;
        refresh_cursor_metadata(&self.themes_root, &mut self.active);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CursorConfigChanged {
                size: self.active.cursor_size,
                source: self.active.cursor_theme_source.clone(),
                resolved_theme: self.active.resolved_cursor_theme.clone(),
                available_themes: self.active.available_cursor_themes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Returns the resolved cursor theme name and validated pixel size for live Hyprland/GTK sync.
    #[must_use]
    pub fn effective_cursor_target(&self) -> (String, CursorSize) {
        (
            self.active.resolved_cursor_theme.clone(),
            self.active.cursor_size,
        )
    }

    /// Updates MPRIS playback state reported by the shell and returns the desired Zero-Idle visualizer state.
    pub fn set_audio_playback_state(&mut self, state: AudioPlaybackState) -> AudioSpectrumState {
        self.audio_playback = state;
        self.desired_audio_visualizer_state()
    }

    /// Evaluates whether the Zero-Idle audio visualizer subprocess should be active right now.
    #[must_use]
    pub const fn desired_audio_visualizer_state(&self) -> AudioSpectrumState {
        evaluate_audio_visualizer_state(
            &self.active.desktop_widgets,
            self.active.desktop_widgets_state,
            self.audio_playback,
        )
    }

    /// Returns the current computed runtime state for wallpaper desktop widgets.
    #[must_use]
    pub const fn desktop_widgets_state(&self) -> DesktopWidgetsSuspendReason {
        self.active.desktop_widgets_state
    }

    fn recompute_desktop_widgets_state(&mut self) -> Option<DesktopWidgetsSuspendReason> {
        let next = evaluate_widgets_runtime_state(
            &self.active.desktop_widgets,
            self.active.game_mode,
            self.active.performance_profile,
            WidgetToggle::Disabled,
        );
        if next != self.active.desktop_widgets_state {
            self.active.desktop_widgets_state = next;
            return Some(next);
        }
        None
    }

    fn recompute_effective_motion_ms(&mut self) -> bool {
        let next = self
            .active
            .motion_preference
            .effective_duration_ms(self.active.game_mode, self.active.performance_profile);
        if next != self.active.effective_motion_ms {
            self.active.effective_motion_ms = next;
            return true;
        }
        false
    }

    /// Persists the active XKB keyboard layout atomically and broadcasts the change.
    pub fn set_keyboard_layout(&mut self, layout: KeyboardLayout) -> Result<IpcEvent, DaemonError> {
        self.active.keyboard_layout = layout.clone();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::KeyboardLayoutChanged { layout },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists the active night-light state atomically and broadcasts the change.
    pub fn set_night_light(&mut self, state: NightLightState) -> Result<IpcEvent, DaemonError> {
        self.active.night_light = state;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::NightLightChanged { state },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists `PerformanceProfile`, syncs `SmartPauseEngine` Eco mode, and broadcasts changes.
    pub fn set_performance_profile(
        &mut self,
        profile: PerformanceProfile,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.performance_profile = profile;
        let eco_enabled = matches!(profile, PerformanceProfile::PowerSaver);
        self.active.eco_mode = eco_enabled;

        let pause_profile = if eco_enabled {
            PowerProfile::BatteryEco
        } else {
            PowerProfile::Standard
        };
        let transitions = self.pause_engine.set_power_profile(pause_profile);
        self.apply_wallpaper_transitions(&transitions);
        let motion_changed = self.recompute_effective_motion_ms();
        let widgets_state_changed = self.recompute_desktop_widgets_state();

        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        for transition in transitions {
            self.broadcast(&transition.into_ipc_event(rev));
        }
        if motion_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::MotionPreferenceChanged {
                    preference: self.active.motion_preference,
                    effective_motion_ms: self.active.effective_motion_ms,
                    game_mode: self.active.game_mode,
                },
            ));
        }
        if let Some(state) = widgets_state_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }

        let event = IpcEvent::new(rev, IpcEventPayload::PerformanceProfileChanged { profile });
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists pointer acceleration profile atomically and broadcasts the change.
    pub fn set_pointer_accel(
        &mut self,
        profile: PointerAccelProfile,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.pointer_accel = profile;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::PointerAccelChanged { profile },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists notification mode (`Normal` / `DoNotDisturb`) atomically and broadcasts the change.
    pub fn set_notification_mode(
        &mut self,
        mode: NotificationMode,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.notification_mode = mode;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::NotificationModeChanged { mode },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists manual Caffeine mode atomically and broadcasts the change.
    pub fn set_caffeine_mode(&mut self, mode: CaffeineMode) -> Result<IpcEvent, DaemonError> {
        self.active.caffeine_mode = mode;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CaffeineModeChanged { mode },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates `BarStyle` (`FloatingIslands`, `FullGlass`, `MinimalPill`), persists, and broadcasts.
    pub fn set_bar_style(&mut self, style: BarStyle) -> Result<IpcEvent, DaemonError> {
        self.active.bar_style = style;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::BarLayoutChanged {
                style: self.active.bar_style,
                position: self.active.bar_position,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates `BarPosition` (`Top`, `Left`, `Right`), persists, and broadcasts.
    pub fn set_bar_position(&mut self, position: BarPosition) -> Result<IpcEvent, DaemonError> {
        self.active.bar_position = position;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::BarLayoutChanged {
                style: self.active.bar_style,
                position: self.active.bar_position,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Appends a validated quick note (bounded to `MAX_QUICK_NOTES`), persists, and broadcasts.
    pub fn add_quick_note(&mut self, text: QuickNoteText) -> Result<IpcEvent, DaemonError> {
        if self.active.quick_notes.len() >= MAX_QUICK_NOTES {
            return Err(ProtocolError::QuickNoteLimitExceeded(MAX_QUICK_NOTES).into());
        }
        let next_id = self
            .active
            .quick_notes
            .iter()
            .map(|n| n.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.active.quick_notes.push(QuickNoteItem {
            id: next_id,
            text,
            state: QuickNoteState::Open,
            body: String::new(),
            kind: QuickNoteKind::Note,
            date: None,
            pinned: false,
            updated_at: current_unix_secs(),
        });
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Creates or updates a rich quick note / daily planner task, persists, and broadcasts.
    pub fn save_quick_note(
        &mut self,
        id: Option<u64>,
        draft: QuickNoteDraft,
    ) -> Result<IpcEvent, DaemonError> {
        let now = current_unix_secs();
        let safe_body = sanitize_note_body(&draft.body);
        if let Some(target_id) = id
            && let Some(existing) = self
                .active
                .quick_notes
                .iter_mut()
                .find(|n| n.id == target_id)
        {
            existing.text = draft.title;
            existing.body = safe_body;
            existing.kind = draft.kind;
            existing.date = draft.date;
            existing.pinned = draft.pinned;
            existing.updated_at = now;
        } else {
            if self.active.quick_notes.len() >= MAX_QUICK_NOTES {
                return Err(ProtocolError::QuickNoteLimitExceeded(MAX_QUICK_NOTES).into());
            }
            let next_id = self
                .active
                .quick_notes
                .iter()
                .map(|n| n.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            self.active.quick_notes.push(QuickNoteItem {
                id: next_id,
                text: draft.title,
                state: QuickNoteState::Open,
                body: safe_body,
                kind: draft.kind,
                date: draft.date,
                pinned: draft.pinned,
                updated_at: now,
            });
        }
        self.active
            .quick_notes
            .sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.id.cmp(&a.id)));
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Toggles pinned status of a quick note by ID, persists, and broadcasts.
    pub fn toggle_pin_quick_note(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        if let Some(note) = self.active.quick_notes.iter_mut().find(|n| n.id == id) {
            note.pinned = !note.pinned;
            note.updated_at = current_unix_secs();
        }
        self.active
            .quick_notes
            .sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.id.cmp(&a.id)));
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Toggles completion state of a quick note by ID, persists, and broadcasts.
    pub fn toggle_quick_note(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        if let Some(note) = self.active.quick_notes.iter_mut().find(|n| n.id == id) {
            note.state = note.state.toggled();
            note.updated_at = current_unix_secs();
        }
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Removes a quick note by ID, persists, and broadcasts.
    pub fn remove_quick_note(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        self.active.quick_notes.retain(|n| n.id != id);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::QuickNotesChanged {
                notes: self.active.quick_notes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Creates or updates a calendar event, persists atomically, and broadcasts.
    pub fn save_calendar_event(
        &mut self,
        id: Option<u64>,
        draft: CalendarEventDraft,
    ) -> Result<IpcEvent, DaemonError> {
        let clean_time = draft
            .time
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 16 && !s.contains('<') && !s.contains('>'))
            .map(str::to_owned);
        if let Some(target_id) = id
            && let Some(existing) = self
                .active
                .calendar_events
                .iter_mut()
                .find(|ev| ev.id == target_id)
        {
            existing.date = draft.date;
            existing.time = clean_time;
            existing.title = draft.title;
            existing.accent_tag = draft.accent_tag;
        } else {
            if self.active.calendar_events.len() >= MAX_CALENDAR_EVENTS {
                return Err(ProtocolError::QuickNoteLimitExceeded(MAX_CALENDAR_EVENTS).into());
            }
            let next_id = self
                .active
                .calendar_events
                .iter()
                .map(|ev| ev.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            self.active.calendar_events.push(CalendarEventItem {
                id: next_id,
                date: draft.date,
                time: clean_time,
                title: draft.title,
                done: false,
                accent_tag: draft.accent_tag,
            });
        }
        self.active.calendar_events.sort_by(|a, b| {
            a.date
                .as_str()
                .cmp(b.date.as_str())
                .then_with(|| a.time.cmp(&b.time))
                .then_with(|| a.id.cmp(&b.id))
        });
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CalendarEventsChanged {
                events: self.active.calendar_events.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Toggles completion state of a calendar event by ID, persists, and broadcasts.
    pub fn toggle_calendar_event(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        if let Some(ev) = self.active.calendar_events.iter_mut().find(|e| e.id == id) {
            ev.done = !ev.done;
        }
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CalendarEventsChanged {
                events: self.active.calendar_events.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Removes a calendar event by ID, persists, and broadcasts.
    pub fn remove_calendar_event(&mut self, id: u64) -> Result<IpcEvent, DaemonError> {
        self.active.calendar_events.retain(|e| e.id != id);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CalendarEventsChanged {
                events: self.active.calendar_events.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates optional weather city location (`None` = IP auto-detect), enables weather, and broadcasts.
    pub fn set_weather_location(
        &mut self,
        location: Option<WeatherLocation>,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.desktop_widgets.weather_location = location;
        self.active.desktop_widgets.weather_widget = WidgetToggle::Enabled;
        set_widget_visibility(
            &mut self.active.desktop_widgets,
            WidgetKind::Weather,
            WidgetVisibility::Visible,
        );
        self.active.weather = None;
        self.active.weather_state = WeatherFetchState::Loading;
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let cfg_event = IpcEvent::new(
            rev,
            IpcEventPayload::DesktopWidgetsConfigChanged {
                config: Box::new(self.active.desktop_widgets.clone()),
                resolved_pet_asset: self.active.resolved_pet_asset.clone(),
                resolved_appearance: self.current_resolved_appearance(),
            },
        );
        self.broadcast(&cfg_event);
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::WeatherUpdated {
                weather: None,
                weather_state: WeatherFetchState::Loading,
            },
        ));
        Ok(cfg_event)
    }

    /// Returns `Some(optional_city)` when weather should be fetched (enabled and not suspended by Gaming/Eco).
    /// `Some(None)` triggers IP auto-geolocation; `None` skips network activity completely.
    #[must_use]
    pub fn active_weather_request(&self) -> Option<Option<WeatherLocation>> {
        if self.active.desktop_widgets_state != DesktopWidgetsSuspendReason::Active
            || !self.active.desktop_widgets.weather_widget.is_enabled()
        {
            return None;
        }
        Some(self.active.desktop_widgets.weather_location.clone())
    }

    /// Marks weather as `Loading` and broadcasts immediately so the UI shows refresh feedback.
    pub fn mark_weather_loading(&mut self) {
        self.active.weather_state = WeatherFetchState::Loading;
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::WeatherUpdated {
                weather: self.active.weather.clone(),
                weather_state: WeatherFetchState::Loading,
            },
        ));
    }

    /// Applies a completed `WeatherFetchState` (`Ready` or `Unavailable`) and broadcasts delta.
    pub fn apply_weather_state(&mut self, state: WeatherFetchState) {
        if self.active.weather_state == state {
            return;
        }
        let next_snapshot = match &state {
            WeatherFetchState::Ready { snapshot } => Some(snapshot.clone()),
            WeatherFetchState::Loading | WeatherFetchState::Unavailable { .. } => None,
        };
        self.active.weather = next_snapshot.clone();
        self.active.weather_state = state.clone();
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::WeatherUpdated {
                weather: next_snapshot,
                weather_state: state,
            },
        ));
    }

    /// Persists the active UI localization language atomically and broadcasts the change.
    pub fn set_ui_language(&mut self, language: UiLanguage) -> Result<IpcEvent, DaemonError> {
        self.active.ui_language = language;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::UiLanguageChanged { language },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Hydrates initial workspace state from the compositor on startup without bumping revision.
    pub fn apply_workspace_snapshot(&mut self, snapshot: WorkspaceSnapshot) {
        self.active.active_workspace = snapshot.active_workspace.max(1);
        self.active.occupied_workspaces = snapshot.occupied_workspaces;
        self.ensure_active_workspace_occupied();
        self.active.active_window_class = snapshot.active_window_class;
    }

    /// Applies an incoming reactive compositor event (zero polling) and broadcasts only on change.
    pub fn apply_compositor_event(&mut self, event: CompositorEvent) {
        let mut changed = false;
        match event {
            CompositorEvent::WorkspaceFocused { id } if id > 0 => {
                if self.active.active_workspace != id {
                    self.active.active_workspace = id;
                    changed = true;
                }
                if self.ensure_active_workspace_occupied() {
                    changed = true;
                }
            }
            CompositorEvent::WorkspaceCreated { id }
            | CompositorEvent::WindowMovedToWorkspace { id }
                if id > 0 =>
            {
                if !self.active.occupied_workspaces.contains(&id) {
                    self.active.occupied_workspaces.push(id);
                    self.active.occupied_workspaces.sort_unstable();
                    changed = true;
                }
            }
            CompositorEvent::WorkspaceDestroyed { id } if id > 0 => {
                if id != self.active.active_workspace
                    && let Some(pos) = self
                        .active
                        .occupied_workspaces
                        .iter()
                        .position(|ws| *ws == id)
                {
                    self.active.occupied_workspaces.remove(pos);
                    changed = true;
                }
            }
            CompositorEvent::ActiveWindowChanged { class, .. }
                if self.active.active_window_class != class =>
            {
                let next_game_mode = class
                    .as_deref()
                    .map(|c| classify_window_game(c, None, GameModeSignal::Inactive))
                    .map_or(GameModeState::Inactive, |kind| match kind {
                        WindowGameClass::SurgicalGame => GameModeState::Active,
                        WindowGameClass::StandardApp => GameModeState::Inactive,
                    });
                self.active.active_window_class = class;
                if self.active.game_mode != next_game_mode {
                    self.active.game_mode = next_game_mode;
                    self.broadcast_game_mode_side_effects();
                }
                changed = true;
            }
            _ => {}
        }

        if changed {
            self.broadcast_workspace_state();
        }
    }

    /// Updates local workspace tracking immediately after an explicit `SwitchWorkspace` command.
    pub fn record_workspace_switch(&mut self, id: u32) -> IpcEvent {
        self.active.active_workspace = id;
        self.ensure_active_workspace_occupied();
        self.broadcast_workspace_state()
    }

    /// Updates occupied workspaces immediately after a `MoveWindowToWorkspace` command.
    pub fn record_workspace_move(&mut self, id: u32) -> IpcEvent {
        if !self.active.occupied_workspaces.contains(&id) {
            self.active.occupied_workspaces.push(id);
            self.active.occupied_workspaces.sort_unstable();
        }
        self.broadcast_workspace_state()
    }

    fn broadcast_game_mode_side_effects(&mut self) {
        let motion_changed = self.recompute_effective_motion_ms();
        let widgets_state = self.recompute_desktop_widgets_state();
        if !motion_changed && widgets_state.is_none() {
            return;
        }
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        if motion_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::MotionPreferenceChanged {
                    preference: self.active.motion_preference,
                    effective_motion_ms: self.active.effective_motion_ms,
                    game_mode: self.active.game_mode,
                },
            ));
        }
        if let Some(state) = widgets_state {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }
    }

    fn ensure_active_workspace_occupied(&mut self) -> bool {
        let active = self.active.active_workspace.max(1);
        if self.active.occupied_workspaces.contains(&active) {
            return false;
        }
        self.active.occupied_workspaces.push(active);
        self.active.occupied_workspaces.sort_unstable();
        self.active.occupied_workspaces.dedup();
        true
    }

    fn broadcast_workspace_state(&mut self) -> IpcEvent {
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WorkspaceStateChanged {
                active_workspace: self.active.active_workspace,
                occupied_workspaces: self.active.occupied_workspaces.clone(),
                active_window_class: self.active.active_window_class.clone(),
            },
        );
        self.broadcast(&event);
        event
    }

    /// Toggles Eco power profile, synchronizing `SmartPauseEngine` and broadcasting changes.
    pub fn set_eco_mode(&mut self, enabled: bool) -> Result<IpcEvent, DaemonError> {
        self.active.eco_mode = enabled;
        self.active.performance_profile = if enabled {
            PerformanceProfile::PowerSaver
        } else {
            PerformanceProfile::Balanced
        };
        let profile = if enabled {
            PowerProfile::BatteryEco
        } else {
            PowerProfile::Standard
        };
        let transitions = self.pause_engine.set_power_profile(profile);
        self.apply_wallpaper_transitions(&transitions);
        let motion_changed = self.recompute_effective_motion_ms();
        let widgets_state_changed = self.recompute_desktop_widgets_state();

        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        for transition in transitions {
            self.broadcast(&transition.into_ipc_event(rev));
        }
        if motion_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::MotionPreferenceChanged {
                    preference: self.active.motion_preference,
                    effective_motion_ms: self.active.effective_motion_ms,
                    game_mode: self.active.game_mode,
                },
            ));
        }
        if let Some(state) = widgets_state_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }

        let eco_event = IpcEvent::new(rev, IpcEventPayload::EcoModeChanged { enabled });
        self.broadcast(&eco_event);
        Ok(eco_event)
    }

    fn apply_wallpaper_transitions(
        &mut self,
        transitions: &[crate::pause_engine::PauseTransition],
    ) {
        for transition in transitions {
            if let Some(entry) = self.active.wallpapers.get_mut(&transition.monitor) {
                entry.paused = matches!(
                    transition.playback,
                    crate::pause_engine::WallpaperPlayback::Paused
                );
            }
        }
    }

    /// Non-blocking fan-out to all active subscribers, pruning disconnected or saturated queues.
    pub fn broadcast(&mut self, event: &IpcEvent) {
        let Ok(encoded) = encode_ndjson(event) else {
            return;
        };
        self.subscribers
            .retain(|sender| sender.try_send(encoded.clone()).is_ok());
    }

    fn bump_and_persist(&mut self) -> Result<(), DaemonError> {
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let serialized = serde_json::to_vec_pretty(&self.active)
            .map_err(aether_protocol::ProtocolError::from)?;
        write_atomic(&self.xdg.active_state_path(), &serialized)?;
        let tokens = render_compositor_tokens(&self.active);
        write_atomic(&self.xdg.compositor_tokens_path(), tokens.as_bytes())?;
        write_atomic(
            &self.xdg.state_generated_dir().join("hyprland.conf"),
            tokens.as_bytes(),
        )?;
        let lua_tokens = render_compositor_tokens_lua(&self.active);
        write_atomic(
            &self.xdg.compositor_tokens_path().with_extension("lua"),
            lua_tokens.as_bytes(),
        )?;
        let hyprlock_conf = render_hyprlock_conf(&self.active);
        write_atomic(
            &self.xdg.state_generated_dir().join("hyprlock.conf"),
            hyprlock_conf.as_bytes(),
        )?;
        let aether_conf = render_aether_hypr_conf(&self.active);
        write_atomic(
            &self.xdg.state_generated_dir().join("aether.conf"),
            aether_conf.as_bytes(),
        )?;
        let aether_lua = render_aether_hypr_lua(&self.active);
        write_atomic(
            &self.xdg.state_generated_dir().join("aether.lua"),
            aether_lua.as_bytes(),
        )?;
        Ok(())
    }
}

fn refresh_theme_metadata(themes_root: &Path, xdg: &XdgPaths, active: &mut ActiveState) {
    let resolved_root = resolve_theme_root(&active.active_theme, themes_root);
    let effective_themes_base = resolved_root
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(themes_root);

    if let Ok(variants) =
        discover_theme_wallpapers(effective_themes_base, &active.active_theme, xdg)
    {
        active.available_wallpapers = variants;
    }
    if let Ok(themes) = discover_installed_themes(effective_themes_base, xdg) {
        active.available_themes = themes;
    }

    let manifest = read_active_theme_manifest(effective_themes_base, &active.active_theme);
    if let Some(ref parsed) = manifest {
        active.geometry = parsed.geometry.clone();
        active.mode = parsed.mode;
        if let Some(overrides) = parsed.palette_overrides.as_ref()
            && let Some(accent) = overrides
                .accents
                .as_ref()
                .and_then(|list| list.first())
                .or(overrides.primary.as_ref())
                .or(overrides.seed.as_ref())
        {
            active.accent_color = accent.clone();
        }
        if !active.wallpapers.is_empty() {
            sync_monitor_wallpapers_to_theme_default(
                effective_themes_base,
                &active.active_theme,
                parsed,
                &mut active.wallpapers,
            );
        }
    }
    sync_active_palette_tokens(manifest.as_ref(), active);
    let manifest_pet = manifest
        .as_ref()
        .and_then(|parsed| parsed.default_pet.as_ref());
    let manifest_widgets = manifest.as_ref().and_then(|parsed| parsed.widgets.as_ref());
    active.resolved_pet_asset = resolve_effective_pet_asset(
        &active.desktop_widgets.pet_widget.asset_source,
        effective_themes_base,
        &active.active_theme,
        manifest_pet,
    );
    active.resolved_fetch_asset = manifest
        .as_ref()
        .and_then(|parsed| parsed.fetch.as_ref())
        .and_then(|fetch| {
            resolve_theme_asset_abs(
                effective_themes_base,
                &active.active_theme,
                fetch.asset.as_str(),
            )
        })
        .or_else(|| active.resolved_pet_asset.clone());
    let appearance = resolve_effective_widget_appearance(&active.desktop_widgets, manifest_widgets);
    active.resolved_widget_style = appearance.surface_style;
    active.resolved_gauge_style = appearance.gauge_style;
    active.resolved_clock_quote = appearance.clock_quote;
    active.resolved_glow_level = appearance.glow_level;
    active.resolved_visualizer_style = appearance.visualizer_style;

    active.wallpaper_transition_shader = manifest
        .as_ref()
        .and_then(|parsed| {
            parsed
                .effects
                .wallpaper_transition
                .as_ref()
                .map(SafeRelativePath::as_str)
        })
        .and_then(|rel| {
            let root = resolved_root.as_deref()?;
            let candidate = root.join(rel);
            if candidate.is_file() {
                Some(
                    fs::canonicalize(&candidate)
                        .unwrap_or(candidate)
                        .to_string_lossy()
                        .into_owned(),
                )
            } else {
                None
            }
        });

    refresh_cursor_metadata(effective_themes_base, active);
}

fn refresh_cursor_metadata(themes_root: &Path, active: &mut ActiveState) {
    let resolved_root = resolve_theme_root(&active.active_theme, themes_root);
    let effective_base = resolved_root
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(themes_root);
    let manifest = read_active_theme_manifest(effective_base, &active.active_theme);
    let manifest_cursor = manifest
        .as_ref()
        .and_then(|parsed| parsed.default_cursor.as_ref());
    let tinted = sync_theme_bundled_cursor(
        resolved_root.as_deref(),
        &active.active_theme,
        active.accent_color.as_str(),
    );
    let mut installed = discover_installed_cursor_themes();
    if let Some(ref tinted_name) = tinted
        && !installed.iter().any(|item| item == tinted_name)
    {
        installed.push(tinted_name.clone());
        installed.sort();
    }
    let keep_previous = matches!(active.cursor_theme_source, CursorThemeSource::ThemeDefault)
        && tinted.is_none()
        && manifest_cursor.is_none()
        && !active.resolved_cursor_theme.is_empty();
    if !keep_previous {
        active.resolved_cursor_theme = resolve_effective_cursor_theme(
            &active.cursor_theme_source,
            manifest_cursor,
            tinted.as_deref(),
            &installed,
        );
    }
    active.available_cursor_themes = installed;
}

/// Resolves the canonical filesystem directory of `theme_id` deterministically across
/// `configured_themes_dir`, `$XDG_CONFIG_HOME/aether/themes`, and `$XDG_DATA_HOME/aether/themes`.
#[must_use]
pub fn resolve_theme_root(theme_id: &ThemeId, configured_themes_dir: &Path) -> Option<PathBuf> {
    let mut candidates = vec![configured_themes_dir.join(theme_id.as_str())];
    if let Ok(xdg_cfg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg_cfg.is_empty()
    {
        candidates.push(
            PathBuf::from(xdg_cfg)
                .join("aether")
                .join("themes")
                .join(theme_id.as_str()),
        );
    }
    if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME")
        && !xdg_data.is_empty()
    {
        candidates.push(
            PathBuf::from(xdg_data)
                .join("aether")
                .join("themes")
                .join(theme_id.as_str()),
        );
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.is_empty()
    {
        let home_path = PathBuf::from(home);
        candidates.push(
            home_path
                .join(".config")
                .join("aether")
                .join("themes")
                .join(theme_id.as_str()),
        );
        candidates.push(
            home_path
                .join(".local")
                .join("share")
                .join("aether")
                .join("themes")
                .join(theme_id.as_str()),
        );
    }

    for candidate in candidates {
        if candidate.is_dir() {
            return Some(fs::canonicalize(&candidate).unwrap_or(candidate));
        }
    }
    None
}

fn resolve_theme_asset_abs(
    configured_themes_dir: &Path,
    theme_id: &ThemeId,
    relative_path: &str,
) -> Option<String> {
    let theme_root = resolve_theme_root(theme_id, configured_themes_dir)?;
    let candidate = theme_root.join(relative_path);
    if candidate.is_file() {
        let canonical = fs::canonicalize(&candidate).unwrap_or(candidate);
        return Some(canonical.to_string_lossy().into_owned());
    }
    None
}

fn read_active_theme_manifest(themes_root: &Path, theme_id: &ThemeId) -> Option<ThemeManifest> {
    let manifest_path = themes_root.join(theme_id.as_str()).join("manifest.json");
    let raw = fs::read_to_string(&manifest_path).ok()?;
    ThemeManifest::from_json_str(&raw).ok()
}

fn sync_monitor_wallpapers_to_theme_default(
    themes_root: &Path,
    theme_id: &ThemeId,
    manifest: &ThemeManifest,
    wallpapers: &mut BTreeMap<MonitorName, WallpaperState>,
) {
    let default_kind = classify_wallpaper_extension(manifest.default_wallpaper.as_str());
    let has_valid_current = !wallpapers.is_empty()
        && wallpapers.values().all(|wp| {
            themes_root
                .join(theme_id.as_str())
                .join(wp.path.as_str())
                .exists()
        });
    if has_valid_current {
        for wp in wallpapers.values_mut() {
            wp.resolved_path = resolve_theme_asset_abs(themes_root, theme_id, wp.path.as_str());
            wp.kind = wp.resolved_path.as_deref().map(Path::new).map_or_else(
                || classify_wallpaper_extension(wp.path.as_str()),
                classify_wallpaper_file,
            );
        }
        return;
    }
    let resolved_default =
        resolve_theme_asset_abs(themes_root, theme_id, manifest.default_wallpaper.as_str());
    let resolved_kind = resolved_default
        .as_deref()
        .map(Path::new)
        .map_or(default_kind, classify_wallpaper_file);
    if wallpapers.is_empty() {
        if let Ok(mon) = MonitorName::new(FALLBACK_MONITOR_NAME) {
            wallpapers.insert(
                mon,
                WallpaperState {
                    path: manifest.default_wallpaper.clone(),
                    resolved_path: resolved_default,
                    kind: resolved_kind,
                    blake3_hash: None,
                    paused: false,
                },
            );
        }
    } else {
        for wp in wallpapers.values_mut() {
            wp.path = manifest.default_wallpaper.clone();
            wp.resolved_path = resolved_default.clone();
            wp.kind = resolved_kind;
            wp.blake3_hash = None;
        }
    }
}

fn load_persisted_state(xdg: &XdgPaths) -> Option<ActiveState> {
    let raw = fs::read_to_string(xdg.active_state_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

fn default_active_state() -> Result<ActiveState, DaemonError> {
    Ok(ActiveState {
        protocol_version: IPC_PROTOCOL_VERSION,
        state_revision: 0,
        active_theme: ThemeId::new(DEFAULT_THEME_ID)?,
        mode: ThemeMode::Dark,
        accent_color: HexColor::new(DEFAULT_ACCENT_HEX)?,
        secondary_color: None,
        tertiary_color: None,
        palette_harmony: PaletteHarmony::Analogous,
        accents: Vec::new(),
        accent_slots: Vec::new(),
        accent_text_slots: Vec::new(),
        accent_mode: AccentMode::Mono,
        geometry: GeometryConfig {
            rounding: 16,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 12,
        },
        wallpapers: BTreeMap::new(),
        available_wallpapers: Vec::new(),
        available_themes: Vec::new(),
        eco_mode: false,
        serial_ports: Vec::new(),
        keyboard_layout: KeyboardLayout::default(),
        night_light: NightLightState::Disabled,
        performance_profile: PerformanceProfile::Balanced,
        pointer_accel: PointerAccelProfile::Adaptive,
        notification_mode: NotificationMode::Normal,
        caffeine_mode: CaffeineMode::Inactive,
        settings_hub: SettingsHubState::Hidden,
        active_workspace: 1,
        occupied_workspaces: vec![1],
        active_window_class: None,
        ui_language: UiLanguage::EsLatam,
        launcher: OverlayVisibility::Hidden,
        clipboard: OverlayVisibility::Hidden,
        wallpaper_picker: OverlayVisibility::Hidden,
        session_overlay: OverlayVisibility::Hidden,
        screenshot_session: None,
        widget_gallery: OverlayVisibility::Hidden,
        widget_edit_mode: EditModeState::Inactive,
        favorite_apps: Vec::new(),
        pinned_dock_apps: default_pinned_dock_apps(),
        dock_mode: DockVisibilityMode::IntelliHide,
        motion_preference: MotionPreference::Full,
        effective_motion_ms: MotionPreference::FULL_DURATION_MS,
        sound_effects_mode: SoundEffectsMode::Enabled,
        game_mode: GameModeState::Inactive,
        app_integrations: Vec::new(),
        desktop_widgets: DesktopWidgetsConfig::default(),
        desktop_widgets_state: DesktopWidgetsSuspendReason::Active,
        resolved_pet_asset: None,
        resolved_fetch_asset: None,
        resolved_widget_style: WidgetSurfaceStyle::LuminousGlass,
        resolved_gauge_style: WidgetGaugeStyle::RadialArc,
        resolved_clock_quote: ClockQuote::default(),
        resolved_glow_level: WidgetGlowLevel::Subtle,
        resolved_visualizer_style: VisualizerStyle::LiquidWave,
        cursor_size: CursorSize::default(),
        cursor_theme_source: CursorThemeSource::ThemeDefault,
        resolved_cursor_theme: String::from("default"),
        available_cursor_themes: Vec::new(),
        wallpaper_transition_shader: None,
        bar_style: BarStyle::FloatingIslands,
        bar_position: BarPosition::Top,
        quick_notes: Vec::new(),
        calendar_events: Vec::new(),
        weather: None,
        weather_state: WeatherFetchState::Loading,
        notifications: Vec::new(),
        unread_notifications: 0,
    })
}

fn render_and_write_theme_templates(
    themes_root: &Path,
    xdg: &XdgPaths,
    active: &ActiveState,
) -> Result<(), DaemonError> {
    let resolved_root = resolve_theme_root(&active.active_theme, themes_root);
    let effective_base = resolved_root
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(themes_root);
    let manifest = read_active_theme_manifest(effective_base, &active.active_theme);
    let overrides = manifest
        .as_ref()
        .and_then(|parsed| parsed.palette_overrides.as_ref());
    let seed = hex_to_oklch(&active.accent_color).unwrap_or(OklchColor::new(0.58, 0.13, 150.0));
    let palette = derive_palette_with_overrides(seed, active.mode, overrides)?;
    let ctx = TemplateContext::from_palette(&active.active_theme, active.mode, &palette)
        .with_fetch_asset(active.resolved_fetch_asset.as_deref());
    let rendered = render_all_templates(&ctx)?;
    write_rendered_templates(xdg, &rendered)?;
    Ok(())
}

fn sync_active_palette_tokens(manifest: Option<&ThemeManifest>, active: &mut ActiveState) {
    let palette_overrides = manifest.and_then(|parsed| parsed.palette_overrides.as_ref());
    active.palette_harmony = palette_overrides.map_or(PaletteHarmony::Analogous, |ov| ov.harmony);
    let seed = hex_to_oklch(&active.accent_color).unwrap_or(OklchColor::new(0.58, 0.13, 150.0));
    if let Ok(derived) = derive_palette_with_overrides(seed, active.mode, palette_overrides) {
        active.secondary_color = Some(derived.material.secondary);
        active.tertiary_color = Some(derived.material.tertiary);
        active.accents = derived.material.accents;
        active.accent_slots = derived.material.accent_slots;
        active.accent_text_slots = derived.material.accent_text_slots;
        active.accent_mode = derived.material.accent_mode;
    }
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn sanitize_note_body(raw: &str) -> String {
    raw.chars()
        .filter(|&ch| ch == '\n' || ch == '\t' || (!ch.is_control() && ch != '<' && ch != '>'))
        .take(1024)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn hex_to_oklch(color: &HexColor) -> Option<OklchColor> {
    let digits = color.as_str().trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
    let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
    let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
    Some(RgbColor::new(r, g, b).to_oklch())
}
