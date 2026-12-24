use aether_protocol::{
    ActiveGameSession, GamingBaselineSnapshot, GamingProfileRule, IpcEvent, IpcEventPayload,
    PerformanceProfile,
};

use super::DaemonState;

impl DaemonState {
    #[must_use]
    pub fn gaming_profiles(&self) -> &[GamingProfileRule] {
        &self.active.gaming_profiles
    }

    #[must_use]
    pub const fn game_session(&self) -> &ActiveGameSession {
        &self.active.game_session
    }

    #[must_use]
    pub const fn gaming_baseline(&self) -> Option<&GamingBaselineSnapshot> {
        self.gaming_baseline.as_ref()
    }

    #[must_use]
    pub const fn performance_profile(&self) -> PerformanceProfile {
        self.active.performance_profile
    }

    pub fn set_gaming_profiles(&mut self, profiles: Vec<GamingProfileRule>) {
        self.active.gaming_profiles = profiles;
    }

    pub fn set_gaming_baseline(&mut self, baseline: Option<GamingBaselineSnapshot>) {
        self.gaming_baseline = baseline;
    }

    pub fn set_game_keyboard_lock_supported(&mut self, supported: bool) {
        self.active.game_session.keyboard_lock_supported = supported;
    }

    pub fn replace_gaming_profiles_and_broadcast(
        &mut self,
        profiles: Vec<GamingProfileRule>,
    ) -> IpcEvent {
        self.active.gaming_profiles = profiles.clone();
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::GamingProfilesUpdated { profiles },
        );
        self.broadcast(&event);
        event
    }

    pub fn set_game_session_and_broadcast(&mut self, session: ActiveGameSession) -> IpcEvent {
        self.active.game_session = session.clone();
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::GameSessionChanged {
                session: Box::new(session),
            },
        );
        self.broadcast(&event);
        event
    }

    pub fn update_game_keyboard_lock_state(
        &mut self,
        locked: bool,
        last_restore_ms: Option<f64>,
    ) -> IpcEvent {
        self.active.game_session.keyboard_lock_active = locked;
        if let Some(ms) = last_restore_ms {
            self.active.game_session.last_restore_ms = Some(ms);
        }
        let session = self.active.game_session.clone();
        self.set_game_session_and_broadcast(session)
    }
}
