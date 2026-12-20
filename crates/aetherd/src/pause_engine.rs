//! Per-monitor Smart Pause Engine preventing idle CPU/GPU waste on animated wallpapers.

use std::collections::BTreeMap;

use aether_protocol::{IpcEvent, IpcEventPayload, MonitorName};

/// Per-monitor window visibility factor affecting animated wallpaper playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorActivityState {
    VisibleDesktop,
    FullscreenOrGame,
    OpaqueOccluded,
}

/// System power profile reported by UPower over D-Bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerProfile {
    Standard,
    BatteryEco,
}

/// Session lock state tied to `ext-session-lock-v1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionLockState {
    Unlocked,
    Locked,
}

/// Effective playback directive emitted to `WallpaperLayer.qml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperPlayback {
    Playing,
    Paused,
}

/// Emitted only when a monitor's effective playback state changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseTransition {
    pub monitor: MonitorName,
    pub playback: WallpaperPlayback,
}

impl PauseTransition {
    /// Converts this transition into a versioned `WallpaperPaused` IPC event.
    #[must_use]
    pub fn into_ipc_event(self, state_revision: u64) -> IpcEvent {
        let paused = matches!(self.playback, WallpaperPlayback::Paused);
        IpcEvent::new(
            state_revision,
            IpcEventPayload::WallpaperPaused {
                monitor: self.monitor,
                paused,
            },
        )
    }
}

/// Pure event-driven state machine evaluating all four anti-waste pause rules per monitor:
/// (1) fullscreen or Game Mode, (2) opaque window occlusion, (3) battery Eco profile,
/// and (4) locked session.
#[derive(Debug, Clone)]
pub struct SmartPauseEngine {
    monitors: BTreeMap<MonitorName, MonitorActivityState>,
    power_profile: PowerProfile,
    session_lock: SessionLockState,
    last_emitted: BTreeMap<MonitorName, WallpaperPlayback>,
}

impl Default for SmartPauseEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SmartPauseEngine {
    /// Creates an empty pause engine in standard power, unlocked state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            monitors: BTreeMap::new(),
            power_profile: PowerProfile::Standard,
            session_lock: SessionLockState::Unlocked,
            last_emitted: BTreeMap::new(),
        }
    }

    /// Registers a monitor with visible desktop state and returns its initial directive.
    pub fn register_monitor(&mut self, monitor: MonitorName) -> Option<PauseTransition> {
        self.monitors
            .entry(monitor.clone())
            .or_insert(MonitorActivityState::VisibleDesktop);
        self.evaluate_monitor(&monitor)
    }

    /// Updates window occlusion / fullscreen state for a single monitor.
    pub fn set_monitor_activity(
        &mut self,
        monitor: MonitorName,
        activity: MonitorActivityState,
    ) -> Option<PauseTransition> {
        self.monitors.insert(monitor.clone(), activity);
        self.evaluate_monitor(&monitor)
    }

    /// Updates global power profile (e.g., UPower battery Eco) and returns changed monitors.
    pub fn set_power_profile(&mut self, profile: PowerProfile) -> Vec<PauseTransition> {
        self.power_profile = profile;
        self.evaluate_all_monitors()
    }

    /// Updates global session lock state and returns changed monitors.
    pub fn set_session_lock(&mut self, state: SessionLockState) -> Vec<PauseTransition> {
        self.session_lock = state;
        self.evaluate_all_monitors()
    }

    /// Computes the current effective playback directive for `monitor`.
    #[must_use]
    pub fn effective_playback(&self, monitor: &MonitorName) -> WallpaperPlayback {
        let global_pause = matches!(self.power_profile, PowerProfile::BatteryEco)
            || matches!(self.session_lock, SessionLockState::Locked);
        if global_pause {
            return WallpaperPlayback::Paused;
        }

        match self.monitors.get(monitor) {
            Some(MonitorActivityState::FullscreenOrGame | MonitorActivityState::OpaqueOccluded) => {
                WallpaperPlayback::Paused
            }
            Some(MonitorActivityState::VisibleDesktop) | None => WallpaperPlayback::Playing,
        }
    }

    fn evaluate_all_monitors(&mut self) -> Vec<PauseTransition> {
        let names: Vec<MonitorName> = self.monitors.keys().cloned().collect();
        let mut transitions = Vec::new();
        for monitor in names {
            if let Some(transition) = self.evaluate_monitor(&monitor) {
                transitions.push(transition);
            }
        }
        transitions
    }

    fn evaluate_monitor(&mut self, monitor: &MonitorName) -> Option<PauseTransition> {
        let desired = self.effective_playback(monitor);
        let previous = self.last_emitted.insert(monitor.clone(), desired);
        if previous == Some(desired) {
            return None;
        }
        Some(PauseTransition {
            monitor: monitor.clone(),
            playback: desired,
        })
    }
}
