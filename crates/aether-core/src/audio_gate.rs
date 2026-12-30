pub const DEFAULT_SILENCE_GRACE_MS: u64 = 1500;
pub const MAX_AUDIO_SPECTRUM_FPS: u32 = 25;
pub const MIN_AUDIO_BROADCAST_INTERVAL_MS: u64 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioReactivityState {
    Silent,
    ActiveMpris,
    ActiveZenFocus,
    GraceCooldown { remaining_ms: u64 },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AudioGateInput {
    pub mpris_playing: bool,
    pub zen_focus_active: bool,
    pub eco_mode: bool,
    pub game_mode: bool,
    pub widgets_suspended: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioGateDirective {
    SpawnOrKeep,
    ScheduleGrace { delay_ms: u64 },
    TeardownImmediate { emit_zero_frame: bool },
    RemainSilent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioReactivityGate {
    state: AudioReactivityState,
    grace_ms: u64,
}

impl Default for AudioReactivityGate {
    fn default() -> Self {
        Self::new(DEFAULT_SILENCE_GRACE_MS)
    }
}

impl AudioReactivityGate {
    #[must_use]
    pub const fn new(grace_ms: u64) -> Self {
        Self {
            state: AudioReactivityState::Silent,
            grace_ms,
        }
    }

    #[must_use]
    pub const fn state(&self) -> AudioReactivityState {
        self.state
    }

    #[must_use]
    pub const fn is_reader_active(&self) -> bool {
        !matches!(self.state, AudioReactivityState::Silent)
    }

    pub fn on_inputs(&mut self, input: AudioGateInput) -> AudioGateDirective {
        let suppressed = input.eco_mode || input.game_mode || input.widgets_suspended;
        if suppressed {
            let was_active = self.is_reader_active();
            self.state = AudioReactivityState::Silent;
            return if was_active {
                AudioGateDirective::TeardownImmediate {
                    emit_zero_frame: true,
                }
            } else {
                AudioGateDirective::RemainSilent
            };
        }

        if input.mpris_playing {
            self.state = AudioReactivityState::ActiveMpris;
            return AudioGateDirective::SpawnOrKeep;
        }

        if input.zen_focus_active {
            self.state = AudioReactivityState::ActiveZenFocus;
            return AudioGateDirective::SpawnOrKeep;
        }

        match self.state {
            AudioReactivityState::Silent => AudioGateDirective::RemainSilent,
            AudioReactivityState::GraceCooldown { remaining_ms } => {
                AudioGateDirective::ScheduleGrace {
                    delay_ms: remaining_ms,
                }
            }
            AudioReactivityState::ActiveMpris | AudioReactivityState::ActiveZenFocus => {
                if self.grace_ms == 0 {
                    self.state = AudioReactivityState::Silent;
                    AudioGateDirective::TeardownImmediate {
                        emit_zero_frame: true,
                    }
                } else {
                    self.state = AudioReactivityState::GraceCooldown {
                        remaining_ms: self.grace_ms,
                    };
                    AudioGateDirective::ScheduleGrace {
                        delay_ms: self.grace_ms,
                    }
                }
            }
        }
    }

    pub fn on_grace_elapsed(&mut self) -> AudioGateDirective {
        match self.state {
            AudioReactivityState::GraceCooldown { .. } => {
                self.state = AudioReactivityState::Silent;
                AudioGateDirective::TeardownImmediate {
                    emit_zero_frame: true,
                }
            }
            AudioReactivityState::Silent => AudioGateDirective::RemainSilent,
            AudioReactivityState::ActiveMpris | AudioReactivityState::ActiveZenFocus => {
                AudioGateDirective::SpawnOrKeep
            }
        }
    }
}

#[must_use]
pub fn compute_audio_energy_milli(bands: &[u8]) -> u16 {
    if bands.is_empty() {
        return 0;
    }
    let sum: u64 = bands.iter().map(|&b| u64::from(b.min(100))).sum();
    let count = bands.len() as u64;
    let milli = (sum.saturating_mul(10)) / count;
    u16::try_from(milli.min(1000)).unwrap_or(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_silent_mpris_grace_silent() {
        let mut gate = AudioReactivityGate::default();
        assert_eq!(gate.state(), AudioReactivityState::Silent);
        assert_eq!(
            gate.on_inputs(AudioGateInput::default()),
            AudioGateDirective::RemainSilent
        );

        let playing = AudioGateInput {
            mpris_playing: true,
            ..AudioGateInput::default()
        };
        assert_eq!(gate.on_inputs(playing), AudioGateDirective::SpawnOrKeep);
        assert_eq!(gate.state(), AudioReactivityState::ActiveMpris);

        assert_eq!(
            gate.on_inputs(AudioGateInput::default()),
            AudioGateDirective::ScheduleGrace {
                delay_ms: DEFAULT_SILENCE_GRACE_MS
            }
        );
        assert_eq!(
            gate.state(),
            AudioReactivityState::GraceCooldown {
                remaining_ms: DEFAULT_SILENCE_GRACE_MS
            }
        );

        assert_eq!(
            gate.on_grace_elapsed(),
            AudioGateDirective::TeardownImmediate {
                emit_zero_frame: true
            }
        );
        assert_eq!(gate.state(), AudioReactivityState::Silent);
    }

    #[test]
    fn zen_focus_overrides_silence_and_cancels_grace_cooldown() {
        let mut gate = AudioReactivityGate::default();
        let _ = gate.on_inputs(AudioGateInput {
            mpris_playing: true,
            ..AudioGateInput::default()
        });
        let _ = gate.on_inputs(AudioGateInput::default());
        assert!(matches!(
            gate.state(),
            AudioReactivityState::GraceCooldown { .. }
        ));

        let zen = AudioGateInput {
            zen_focus_active: true,
            ..AudioGateInput::default()
        };
        assert_eq!(gate.on_inputs(zen), AudioGateDirective::SpawnOrKeep);
        assert_eq!(gate.state(), AudioReactivityState::ActiveZenFocus);
        assert_eq!(gate.on_grace_elapsed(), AudioGateDirective::SpawnOrKeep);
    }

    #[test]
    fn eco_mode_and_game_mode_force_immediate_teardown_with_zero_frame() {
        let mut gate = AudioReactivityGate::default();
        let _ = gate.on_inputs(AudioGateInput {
            mpris_playing: true,
            ..AudioGateInput::default()
        });

        assert_eq!(
            gate.on_inputs(AudioGateInput {
                mpris_playing: true,
                eco_mode: true,
                ..AudioGateInput::default()
            }),
            AudioGateDirective::TeardownImmediate {
                emit_zero_frame: true
            }
        );
        assert_eq!(gate.state(), AudioReactivityState::Silent);

        let _ = gate.on_inputs(AudioGateInput {
            zen_focus_active: true,
            ..AudioGateInput::default()
        });
        assert_eq!(
            gate.on_inputs(AudioGateInput {
                zen_focus_active: true,
                game_mode: true,
                ..AudioGateInput::default()
            }),
            AudioGateDirective::TeardownImmediate {
                emit_zero_frame: true
            }
        );
        assert_eq!(gate.state(), AudioReactivityState::Silent);
    }

    #[test]
    fn computes_clamped_normalized_energy_milli() {
        assert_eq!(compute_audio_energy_milli(&[]), 0);
        assert_eq!(compute_audio_energy_milli(&[0, 0, 0]), 0);
        assert_eq!(compute_audio_energy_milli(&[50, 50, 50]), 500);
        assert_eq!(compute_audio_energy_milli(&[100, 120, 255]), 1000);
    }
}
