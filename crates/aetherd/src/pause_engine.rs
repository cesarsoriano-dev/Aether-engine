use std::collections::BTreeMap;

use aether_protocol::{IpcEvent, IpcEventPayload, MonitorName};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorActivityState {
    VisibleDesktop,
    FullscreenOrGame,
    OpaqueOccluded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerProfile {
    Standard,
    BatteryEco,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionLockState {
    Unlocked,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperPlayback {
    Playing,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseTransition {
    pub monitor: MonitorName,
    pub playback: WallpaperPlayback,
}

impl PauseTransition {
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
    #[must_use]
    pub const fn new() -> Self {
        Self {
            monitors: BTreeMap::new(),
            power_profile: PowerProfile::Standard,
            session_lock: SessionLockState::Unlocked,
            last_emitted: BTreeMap::new(),
        }
    }

    pub fn register_monitor(&mut self, monitor: MonitorName) -> Option<PauseTransition> {
        self.monitors
            .entry(monitor.clone())
            .or_insert(MonitorActivityState::VisibleDesktop);
        self.evaluate_monitor(&monitor)
    }

    pub fn set_monitor_activity(
        &mut self,
        monitor: MonitorName,
        activity: MonitorActivityState,
    ) -> Option<PauseTransition> {
        self.monitors.insert(monitor.clone(), activity);
        self.evaluate_monitor(&monitor)
    }

    pub fn set_all_monitors_activity(
        &mut self,
        activity: MonitorActivityState,
    ) -> Vec<PauseTransition> {
        let names: Vec<MonitorName> = self.monitors.keys().cloned().collect();
        for monitor in names {
            self.monitors.insert(monitor, activity);
        }
        self.evaluate_all_monitors()
    }

    pub fn set_power_profile(&mut self, profile: PowerProfile) -> Vec<PauseTransition> {
        self.power_profile = profile;
        self.evaluate_all_monitors()
    }

    pub fn set_session_lock(&mut self, state: SessionLockState) -> Vec<PauseTransition> {
        self.session_lock = state;
        self.evaluate_all_monitors()
    }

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
