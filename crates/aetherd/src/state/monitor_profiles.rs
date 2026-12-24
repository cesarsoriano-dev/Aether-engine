use aether_protocol::{
    IpcEvent, IpcEventPayload, MonitorProfileOutputRule, MonitorProfileRule, PresentationMode,
};

use super::DaemonState;

impl DaemonState {
    #[must_use]
    pub fn monitor_profiles(&self) -> &[MonitorProfileRule] {
        &self.active.monitor_profiles
    }

    #[must_use]
    pub const fn presentation_mode(&self) -> PresentationMode {
        self.active.presentation_mode
    }

    #[must_use]
    pub fn active_monitor_profile_key(&self) -> Option<&str> {
        self.active.active_monitor_profile_key.as_deref()
    }

    #[must_use]
    pub fn presentation_baseline(&self) -> Option<&[MonitorProfileOutputRule]> {
        self.presentation_baseline.as_deref()
    }

    #[must_use]
    pub fn last_applied_topology_key(&self) -> Option<&str> {
        self.last_applied_topology_key.as_deref()
    }

    pub fn set_monitor_profiles(&mut self, profiles: Vec<MonitorProfileRule>) {
        self.active.monitor_profiles = profiles;
    }

    pub fn set_presentation_baseline(&mut self, baseline: Option<Vec<MonitorProfileOutputRule>>) {
        self.presentation_baseline = baseline;
    }

    pub fn set_last_applied_topology_key(&mut self, key: Option<String>) {
        self.last_applied_topology_key = key;
    }

    pub fn set_active_monitor_profile_key(&mut self, key: Option<String>) {
        self.active.active_monitor_profile_key = key;
    }

    pub fn set_presentation_mode_silent(&mut self, mode: PresentationMode) {
        self.active.presentation_mode = mode;
    }

    pub fn replace_monitor_profiles_and_broadcast(
        &mut self,
        profiles: Vec<MonitorProfileRule>,
    ) -> IpcEvent {
        self.active.monitor_profiles = profiles.clone();
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::MonitorProfilesUpdated { profiles },
        );
        self.broadcast(&event);
        event
    }

    pub fn set_presentation_mode_and_broadcast(
        &mut self,
        mode: PresentationMode,
        mirror_supported: bool,
    ) -> IpcEvent {
        self.active.presentation_mode = mode;
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let active_profile_key = self.active.active_monitor_profile_key.clone();
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::PresentationModeChanged {
                mode,
                mirror_supported,
                active_profile_key,
            },
        );
        self.broadcast(&event);
        event
    }
}
