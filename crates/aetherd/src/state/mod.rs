//! Daemon state store, bounded subscriber fan-out, and atomic `active_state.json` persistence.

mod compositor;
mod overlays;
mod productivity;
mod system_settings;
mod theme;
mod theme_assets;
mod widgets;

use std::path::{Path, PathBuf};

use aether_core::{
    SystemMetricsCollector, XdgPaths, detect_serial_ports_in, ensure_all_widget_placements,
    evaluate_widgets_runtime_state, inspect_app_integrations, write_atomic,
};
use aether_protocol::{
    ActiveState, AudioPlaybackState, EditModeState, GameModeState, IpcEvent, IpcEventPayload,
    MonitorName, OverlayVisibility, SettingsHubState, SystemMetrics, ThemeId, WidgetToggle,
    encode_ndjson,
};
use tokio::sync::mpsc;

use crate::error::DaemonError;
use crate::notifications::NotificationHistory;
use crate::pause_engine::{PowerProfile, SmartPauseEngine};
use crate::settings_runtime::{
    MonitorRule, render_aether_hypr_conf, render_aether_hypr_lua, render_compositor_tokens,
    render_compositor_tokens_lua, render_hyprlock_conf,
};

pub use theme_assets::resolve_theme_root;
use theme_assets::{default_active_state, load_persisted_state, refresh_theme_metadata};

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
