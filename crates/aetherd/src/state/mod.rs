mod bar_surface_runtime;
mod compositor;
mod gaming;
mod lockscreen_state;
mod monitor_profiles;
mod overlays;
mod productivity;
mod scratchpad;
mod store;
mod streamer;
mod system_settings;
mod theme;
mod theme_assets;
mod widgets;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aether_core::{
    SystemMetricsCollector, XdgPaths, detect_serial_ports_in, ensure_all_widget_placements,
    evaluate_widgets_runtime_state, inspect_app_integrations, write_atomic,
};
use aether_protocol::{
    ActiveState, AudioPlaybackState, EditModeState, GameModeState, IpcEvent, IpcEventPayload,
    LauncherStyle, MonitorName, OverlayVisibility, SettingsHubState, SystemMetrics, ThemeId,
    UiLanguage, WidgetToggle, encode_ndjson,
};
use tokio::sync::mpsc;

use crate::error::DaemonError;
use crate::notifications::NotificationHistory;
use crate::pause_engine::{PowerProfile, SmartPauseEngine};
use crate::settings_runtime::{
    MonitorRule, render_aether_hypr_conf, render_aether_hypr_lua, render_compositor_tokens,
    render_compositor_tokens_lua, render_hyprlock_conf,
};

pub use overlays::OpenScreenshotSessionParams;
pub use theme_assets::resolve_theme_root;

#[cfg(test)]
pub(crate) fn default_state_for_tests() -> Result<ActiveState, DaemonError> {
    default_active_state()
}
use theme_assets::{default_active_state, load_persisted_state, refresh_theme_metadata};

pub const CLIENT_CHANNEL_CAPACITY: usize = 64;

const DEFAULT_THEME_ID: &str = "evergreen";
const DEFAULT_ACCENT_HEX: &str = "#4c9a6e";
const FALLBACK_MONITOR_NAME: &str = "DP-1";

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
    zen_focus_active: bool,
    next_screenshot_session_id: u64,
    active_pins: BTreeMap<u64, PathBuf>,
    next_pin_id: u64,
    pending_monitor: Option<(u64, PendingMonitorConfig)>,
    next_monitor_token: u64,
    gaming_baseline: Option<aether_protocol::GamingBaselineSnapshot>,
    presentation_baseline: Option<Vec<aether_protocol::MonitorProfileOutputRule>>,
    last_applied_topology_key: Option<String>,
    pip_store: aether_core::PipRestoreStore,
    preview_launcher_style: Option<LauncherStyle>,
    subscribers: Vec<mpsc::Sender<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingMonitorConfig {
    pub previous: MonitorRule,
    pub applied: MonitorRule,
}

impl DaemonState {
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

    #[must_use]
    pub fn pending_monitor_name(&self) -> Option<&MonitorName> {
        self.pending_monitor
            .as_ref()
            .map(|(_, pending)| &pending.applied.monitor)
    }

    #[must_use]
    pub fn pending_monitor_token(&self) -> Option<u64> {
        self.pending_monitor.as_ref().map(|(token, _)| *token)
    }

    pub fn take_pending_monitor(&mut self) -> Option<PendingMonitorConfig> {
        self.pending_monitor.take().map(|(_, pending)| pending)
    }

    pub fn take_pending_monitor_if_current(&mut self, token: u64) -> Option<PendingMonitorConfig> {
        match self.pending_monitor_token() {
            Some(current) if current == token => self.take_pending_monitor(),
            _ => None,
        }
    }

    pub fn broadcast_ephemeral(&mut self, payload: IpcEventPayload) {
        let event = IpcEvent::new(self.active.state_revision, payload);
        self.broadcast(&event);
    }

    #[must_use]
    pub fn config_home_dir(&self) -> &Path {
        &self.config_home
    }

    #[must_use]
    pub fn preferred_file_manager(&self) -> &aether_protocol::PreferredFileManager {
        &self.active.preferred_file_manager
    }

    #[must_use]
    pub fn preferred_terminal(&self) -> &aether_protocol::PreferredTerminal {
        &self.active.preferred_terminal
    }

    #[must_use]
    pub fn dev_hud_repo_path(&self) -> Option<&str> {
        self.active.dev_hud_repo_path.as_deref()
    }
}

impl DaemonState {
    pub fn load_or_default(
        xdg: XdgPaths,
        themes_root: PathBuf,
        config_home: PathBuf,
    ) -> Result<Self, DaemonError> {
        let persisted = load_persisted_state(&xdg);
        let has_existing_state = persisted.is_some();
        let persisted_welcome_version = persisted.as_ref().map_or(0, |s| s.welcome_version);
        let welcome_version =
            overlays::read_onboarding_version(&xdg, has_existing_state, persisted_welcome_version);
        let welcome_mode = aether_core::resolve_welcome_launch_mode(
            welcome_version,
            aether_protocol::CURRENT_WELCOME_VERSION,
        );
        let onboarding_done = welcome_version >= aether_protocol::CURRENT_WELCOME_VERSION;
        let mut active = persisted.unwrap_or(default_active_state()?);
        active.settings_hub = SettingsHubState::Hidden;
        active.launcher = OverlayVisibility::Hidden;
        active.command_palette = OverlayVisibility::Hidden;
        active.files_overlay = OverlayVisibility::Hidden;
        active.clipboard = OverlayVisibility::Hidden;
        active.wallpaper_picker = OverlayVisibility::Hidden;
        active.session_overlay = OverlayVisibility::Hidden;
        active.screenshot_session = None;
        active.widget_gallery = OverlayVisibility::Hidden;
        active.widget_edit_mode = EditModeState::Inactive;
        active.game_mode = GameModeState::Inactive;
        active.welcome_version = welcome_version;
        active.welcome_launch_mode = welcome_mode;
        active.onboarding_completed = onboarding_done;
        active.welcome_overlay = if welcome_mode == aether_protocol::WelcomeLaunchMode::Hidden {
            OverlayVisibility::Hidden
        } else {
            OverlayVisibility::Visible
        };
        ensure_all_widget_placements(&mut active.desktop_widgets);
        let notification_history = NotificationHistory::from_stored(active.notifications.clone());
        active.notifications = notification_history.items();
        active.unread_notifications = notification_history.unread_count();
        refresh_theme_metadata(&themes_root, &xdg, &mut active);
        let _ =
            theme_assets::recompute_resolved_bar_surface(&themes_root, &config_home, &mut active);
        active.serial_ports = detect_serial_ports_in(Path::new("/dev"));
        active.app_integrations = inspect_app_integrations(&config_home, &xdg);
        active.ics_calendar_events = aether_core::load_local_ics_calendar_items(&config_home);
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
            zen_focus_active: false,
            next_screenshot_session_id: 1,
            active_pins: BTreeMap::new(),
            next_pin_id: 1,
            pending_monitor: None,
            next_monitor_token: 1,
            gaming_baseline: None,
            presentation_baseline: None,
            last_applied_topology_key: None,
            pip_store: aether_core::PipRestoreStore::default(),
            preview_launcher_style: None,
            subscribers: Vec::new(),
        })
    }

    pub fn subscribe(&mut self) -> (mpsc::Sender<String>, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel(CLIENT_CHANNEL_CAPACITY);
        self.subscribers.push(tx.clone());
        (tx, rx)
    }

    pub fn snapshot_event(&mut self) -> IpcEvent {
        self.active.serial_ports = detect_serial_ports_in(Path::new("/dev"));
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::FullStateSnapshot {
                state: Box::new(self.active.clone()),
            },
        )
    }

    #[must_use]
    pub const fn state_revision(&self) -> u64 {
        self.active.state_revision
    }

    #[must_use]
    pub fn active_state(&self) -> aether_protocol::ActiveState {
        self.active.clone()
    }

    #[must_use]
    pub fn active_theme_id(&self) -> ThemeId {
        self.active.active_theme.clone()
    }

    #[must_use]
    pub fn xdg_paths(&self) -> XdgPaths {
        self.xdg.clone()
    }

    #[must_use]
    pub fn themes_root(&self) -> PathBuf {
        self.themes_root.clone()
    }

    #[must_use]
    pub fn available_themes(&self) -> &[aether_protocol::ThemeSummary] {
        &self.active.available_themes
    }

    #[must_use]
    pub const fn ui_language(&self) -> UiLanguage {
        self.active.ui_language
    }

    #[must_use]
    pub const fn is_dev_hud_polling_suspended(&self) -> bool {
        self.active.eco_mode || matches!(self.active.game_mode, GameModeState::Active)
    }

    #[must_use]
    pub fn has_subscribers(&self) -> bool {
        !self.subscribers.is_empty()
    }

    #[must_use]
    pub fn latest_metrics_rx_kib_s(&self) -> u32 {
        self.last_metrics
            .as_ref()
            .map_or(0, |metrics| metrics.net_rx_kib_s)
    }

    #[must_use]
    pub fn latest_metrics_tx_kib_s(&self) -> u32 {
        self.last_metrics
            .as_ref()
            .map_or(0, |metrics| metrics.net_tx_kib_s)
    }

    pub fn sample_metrics_event(&mut self) -> IpcEvent {
        let metrics = self.metrics_collector.collect();
        self.last_metrics = Some(metrics);
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SystemMetricsUpdated(metrics),
        )
    }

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
