use aether_protocol::{AudioPlaybackState, BuildStatus, PetReaction, PetReactionStatePayload};

use crate::rules::{VisualGuardSeverity, evaluate_visual_guard};

pub const SSH_ALERT_DURATION_MS: u64 = 4_500;
pub const SSH_ALERT_COOLDOWN_MS: u64 = 6_000;
pub const POKE_DURATION_MS: u64 = 2_200;
pub const POKE_COOLDOWN_MS: u64 = 2_500;
pub const BUILD_SUCCESS_DURATION_MS: u64 = 3_200;
pub const BUILD_SUCCESS_COOLDOWN_MS: u64 = 4_000;
pub const MUSIC_BOUNCE_DURATION_MS: u64 = 2_600;
pub const MUSIC_BOUNCE_COOLDOWN_MS: u64 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveTransientReaction {
    reaction: PetReaction,
    expires_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetReactionTransition {
    pub changed: bool,
    pub state: PetReactionStatePayload,
    pub next_deadline_ms: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct PetReactionEngine {
    eco_sleep_active: bool,
    transient: Option<ActiveTransientReaction>,
    cooldown_until_ms: [u64; 6],
    last_reported: PetReaction,
}

#[must_use]
pub const fn pet_reaction_priority(reaction: PetReaction) -> u8 {
    match reaction {
        PetReaction::Idle => 0,
        PetReaction::MusicBounce => 1,
        PetReaction::BuildSuccess => 2,
        PetReaction::Poke => 3,
        PetReaction::EcoSleep => 4,
        PetReaction::SshAlert => 5,
    }
}

#[must_use]
pub const fn pet_reaction_index(reaction: PetReaction) -> usize {
    match reaction {
        PetReaction::Idle => 0,
        PetReaction::MusicBounce => 1,
        PetReaction::BuildSuccess => 2,
        PetReaction::Poke => 3,
        PetReaction::EcoSleep => 4,
        PetReaction::SshAlert => 5,
    }
}

#[must_use]
pub const fn pet_reaction_duration_ms(reaction: PetReaction) -> Option<u64> {
    match reaction {
        PetReaction::Idle | PetReaction::EcoSleep => None,
        PetReaction::MusicBounce => Some(MUSIC_BOUNCE_DURATION_MS),
        PetReaction::BuildSuccess => Some(BUILD_SUCCESS_DURATION_MS),
        PetReaction::Poke => Some(POKE_DURATION_MS),
        PetReaction::SshAlert => Some(SSH_ALERT_DURATION_MS),
    }
}

#[must_use]
pub const fn pet_reaction_cooldown_ms(reaction: PetReaction) -> u64 {
    match reaction {
        PetReaction::Idle | PetReaction::EcoSleep => 0,
        PetReaction::MusicBounce => MUSIC_BOUNCE_COOLDOWN_MS,
        PetReaction::BuildSuccess => BUILD_SUCCESS_COOLDOWN_MS,
        PetReaction::Poke => POKE_COOLDOWN_MS,
        PetReaction::SshAlert => SSH_ALERT_COOLDOWN_MS,
    }
}

impl PetReactionEngine {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn expire_if_due(&mut self, now_ms: u64) -> PetReactionTransition {
        if let Some(active) = self.transient
            && now_ms >= active.expires_at_ms
        {
            self.transient = None;
        }
        self.finalize_transition(now_ms)
    }

    pub fn enter_eco_sleep(&mut self, now_ms: u64) -> PetReactionTransition {
        self.prune_expired(now_ms);
        self.eco_sleep_active = true;
        if let Some(active) = self.transient
            && pet_reaction_priority(active.reaction) < pet_reaction_priority(PetReaction::EcoSleep)
        {
            self.transient = None;
        }
        self.finalize_transition(now_ms)
    }

    pub fn exit_eco_sleep(&mut self, now_ms: u64) -> PetReactionTransition {
        self.prune_expired(now_ms);
        self.eco_sleep_active = false;
        self.finalize_transition(now_ms)
    }

    pub fn clear_reaction(&mut self, reaction: PetReaction, now_ms: u64) -> PetReactionTransition {
        self.prune_expired(now_ms);
        match reaction {
            PetReaction::EcoSleep => {
                self.eco_sleep_active = false;
            }
            PetReaction::Idle => {
                self.transient = None;
            }
            other => {
                if self.transient.is_some_and(|t| t.reaction == other) {
                    self.transient = None;
                }
            }
        }
        self.finalize_transition(now_ms)
    }

    pub fn trigger(&mut self, reaction: PetReaction, now_ms: u64) -> PetReactionTransition {
        self.prune_expired(now_ms);
        match reaction {
            PetReaction::Idle => return self.finalize_transition(now_ms),
            PetReaction::EcoSleep => return self.enter_eco_sleep(now_ms),
            _ => {}
        }

        let idx = pet_reaction_index(reaction);
        if now_ms < self.cooldown_until_ms[idx] {
            return PetReactionTransition {
                changed: false,
                state: self.snapshot(now_ms),
                next_deadline_ms: self.next_expiry_delay_ms(now_ms),
            };
        }

        let current_eff = self.effective_reaction();
        let incoming_prio = pet_reaction_priority(reaction);
        let current_prio = pet_reaction_priority(current_eff);
        if incoming_prio < current_prio {
            return PetReactionTransition {
                changed: false,
                state: self.snapshot(now_ms),
                next_deadline_ms: self.next_expiry_delay_ms(now_ms),
            };
        }

        let duration = pet_reaction_duration_ms(reaction).unwrap_or(0);
        let cooldown = pet_reaction_cooldown_ms(reaction);
        self.transient = Some(ActiveTransientReaction {
            reaction,
            expires_at_ms: now_ms.saturating_add(duration),
        });
        self.cooldown_until_ms[idx] = now_ms.saturating_add(cooldown);
        self.finalize_transition(now_ms)
    }

    #[must_use]
    pub fn snapshot(&self, now_ms: u64) -> PetReactionStatePayload {
        let reaction = self.effective_reaction_at(now_ms);
        let persistent = matches!(reaction, PetReaction::EcoSleep);
        let expires_in_ms = if persistent || matches!(reaction, PetReaction::Idle) {
            0
        } else {
            self.transient
                .filter(|t| t.reaction == reaction)
                .map_or(0, |t| t.expires_at_ms.saturating_sub(now_ms))
        };
        PetReactionStatePayload {
            reaction,
            persistent,
            expires_in_ms,
        }
    }

    #[must_use]
    pub fn next_expiry_delay_ms(&self, now_ms: u64) -> Option<u64> {
        let active = self.transient?;
        if now_ms >= active.expires_at_ms {
            Some(0)
        } else {
            Some(active.expires_at_ms.saturating_sub(now_ms))
        }
    }

    fn prune_expired(&mut self, now_ms: u64) {
        if let Some(active) = self.transient
            && now_ms >= active.expires_at_ms
        {
            self.transient = None;
        }
    }

    fn effective_reaction(&self) -> PetReaction {
        let eco = if self.eco_sleep_active {
            PetReaction::EcoSleep
        } else {
            PetReaction::Idle
        };
        match self.transient {
            Some(active)
                if pet_reaction_priority(active.reaction) >= pet_reaction_priority(eco) =>
            {
                active.reaction
            }
            _ => eco,
        }
    }

    fn effective_reaction_at(&self, now_ms: u64) -> PetReaction {
        let eco = if self.eco_sleep_active {
            PetReaction::EcoSleep
        } else {
            PetReaction::Idle
        };
        match self.transient {
            Some(active)
                if now_ms < active.expires_at_ms
                    && pet_reaction_priority(active.reaction) >= pet_reaction_priority(eco) =>
            {
                active.reaction
            }
            _ => eco,
        }
    }

    fn finalize_transition(&mut self, now_ms: u64) -> PetReactionTransition {
        let eff = self.effective_reaction();
        let changed = eff != self.last_reported;
        self.last_reported = eff;
        PetReactionTransition {
            changed,
            state: self.snapshot(now_ms),
            next_deadline_ms: self.next_expiry_delay_ms(now_ms),
        }
    }
}

#[must_use]
pub fn reaction_for_build_status(status: &BuildStatus) -> Option<PetReaction> {
    match status {
        BuildStatus::Finished { exit_code: 0, .. } => Some(PetReaction::BuildSuccess),
        _ => None,
    }
}

#[must_use]
pub fn reaction_for_window_title(window_title: &str) -> Option<PetReaction> {
    match evaluate_visual_guard(window_title) {
        VisualGuardSeverity::ProductionOrRoot => Some(PetReaction::SshAlert),
        VisualGuardSeverity::Normal | VisualGuardSeverity::StagingOrSudo => None,
    }
}

#[must_use]
pub const fn reaction_for_audio_playback_transition(
    previous: AudioPlaybackState,
    next: AudioPlaybackState,
) -> Option<PetReaction> {
    match (previous, next) {
        (AudioPlaybackState::Stopped, AudioPlaybackState::Playing) => {
            Some(PetReaction::MusicBounce)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_strict_priority_order_across_all_reactions() {
        assert!(
            pet_reaction_priority(PetReaction::SshAlert)
                > pet_reaction_priority(PetReaction::EcoSleep)
        );
        assert!(
            pet_reaction_priority(PetReaction::EcoSleep) > pet_reaction_priority(PetReaction::Poke)
        );
        assert!(
            pet_reaction_priority(PetReaction::Poke)
                > pet_reaction_priority(PetReaction::BuildSuccess)
        );
        assert!(
            pet_reaction_priority(PetReaction::BuildSuccess)
                > pet_reaction_priority(PetReaction::MusicBounce)
        );
        assert!(
            pet_reaction_priority(PetReaction::MusicBounce)
                > pet_reaction_priority(PetReaction::Idle)
        );
    }

    #[test]
    fn higher_priority_preempts_and_returns_to_eco_sleep_on_expiry() {
        let mut engine = PetReactionEngine::new();
        let t1 = engine.trigger(PetReaction::MusicBounce, 1_000);
        assert!(t1.changed);
        assert_eq!(t1.state.reaction, PetReaction::MusicBounce);

        let t2 = engine.trigger(PetReaction::BuildSuccess, 1_100);
        assert!(t2.changed);
        assert_eq!(t2.state.reaction, PetReaction::BuildSuccess);

        let t3 = engine.trigger(PetReaction::Poke, 1_200);
        assert!(t3.changed);
        assert_eq!(t3.state.reaction, PetReaction::Poke);

        let t4 = engine.enter_eco_sleep(1_300);
        assert!(t4.changed);
        assert_eq!(t4.state.reaction, PetReaction::EcoSleep);
        assert!(t4.state.persistent);
        assert_eq!(t4.next_deadline_ms, None);

        let ignored = engine.trigger(PetReaction::Poke, 5_000);
        assert!(!ignored.changed);
        assert_eq!(ignored.state.reaction, PetReaction::EcoSleep);

        let ssh = engine.trigger(PetReaction::SshAlert, 5_100);
        assert!(ssh.changed);
        assert_eq!(ssh.state.reaction, PetReaction::SshAlert);
        assert_eq!(ssh.next_deadline_ms, Some(SSH_ALERT_DURATION_MS));

        let after_ssh = engine.expire_if_due(5_100 + SSH_ALERT_DURATION_MS);
        assert!(after_ssh.changed);
        assert_eq!(after_ssh.state.reaction, PetReaction::EcoSleep);
        assert!(after_ssh.state.persistent);

        let exit_eco = engine.exit_eco_sleep(20_000);
        assert!(exit_eco.changed);
        assert_eq!(exit_eco.state.reaction, PetReaction::Idle);
    }

    #[test]
    fn repeated_events_during_cooldown_are_ignored_and_do_not_extend_deadline() {
        let mut engine = PetReactionEngine::new();
        let first = engine.trigger(PetReaction::Poke, 10_000);
        assert!(first.changed);
        assert_eq!(first.next_deadline_ms, Some(POKE_DURATION_MS));

        let repeat = engine.trigger(PetReaction::Poke, 11_000);
        assert!(!repeat.changed);
        assert_eq!(repeat.next_deadline_ms, Some(POKE_DURATION_MS - 1_000));

        let expired = engine.expire_if_due(10_000 + POKE_DURATION_MS);
        assert!(expired.changed);
        assert_eq!(expired.state.reaction, PetReaction::Idle);
        assert_eq!(expired.next_deadline_ms, None);

        let still_cooling = engine.trigger(PetReaction::Poke, 10_000 + POKE_COOLDOWN_MS - 1);
        assert!(!still_cooling.changed);
        assert_eq!(still_cooling.state.reaction, PetReaction::Idle);

        let after_cooldown = engine.trigger(PetReaction::Poke, 10_000 + POKE_COOLDOWN_MS);
        assert!(after_cooldown.changed);
        assert_eq!(after_cooldown.state.reaction, PetReaction::Poke);
    }

    #[test]
    fn classifiers_map_existing_event_sources_deterministically() {
        let ok_build = BuildStatus::Finished {
            command: "cargo test".to_owned(),
            exit_code: 0,
        };
        let fail_build = BuildStatus::Finished {
            command: "cargo test".to_owned(),
            exit_code: 1,
        };
        assert_eq!(
            reaction_for_build_status(&ok_build),
            Some(PetReaction::BuildSuccess)
        );
        assert_eq!(reaction_for_build_status(&fail_build), None);
        assert_eq!(
            reaction_for_window_title("root@prod-db-01: ~"),
            Some(PetReaction::SshAlert)
        );
        assert_eq!(reaction_for_window_title("nvim main.rs"), None);
        assert_eq!(
            reaction_for_audio_playback_transition(
                AudioPlaybackState::Stopped,
                AudioPlaybackState::Playing
            ),
            Some(PetReaction::MusicBounce)
        );
        assert_eq!(
            reaction_for_audio_playback_transition(
                AudioPlaybackState::Playing,
                AudioPlaybackState::Playing
            ),
            None
        );
    }
}
