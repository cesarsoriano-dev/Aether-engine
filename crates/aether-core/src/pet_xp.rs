use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{FocusSessionKind, PetXpProgress, PetXpStatusPayload};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

pub const PET_XP_FILENAME: &str = "pet_xp.json";
pub const PET_XP_MAX_LEVEL: u32 = 50;
pub const PET_XP_MAX_SESSION_MINUTES: u32 = 120;
pub const PET_XP_MAX_CREDITED_SESSIONS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusSessionOutcome {
    Completed {
        minutes: u32,
        kind: FocusSessionKind,
    },
    Cancelled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetXpState {
    #[serde(default)]
    pub pet_xp_enabled: bool,
    #[serde(default)]
    pub xp_by_pet: BTreeMap<String, u64>,
    #[serde(default)]
    pub credited_sessions: Vec<String>,
}

#[must_use]
pub fn pet_xp_state_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir().join(PET_XP_FILENAME)
}

#[must_use]
pub const fn total_xp_for_level(level: u32) -> u64 {
    let clamped = if level < 1 {
        1
    } else if level > PET_XP_MAX_LEVEL {
        PET_XP_MAX_LEVEL
    } else {
        level
    };
    let n = clamped as u64;
    50u64.saturating_mul(n).saturating_mul(n.saturating_sub(1))
}

#[must_use]
pub fn derive_level_from_xp(xp: u64) -> u32 {
    let mut level = 1u32;
    let mut candidate = 2u32;
    while candidate <= PET_XP_MAX_LEVEL {
        if xp >= total_xp_for_level(candidate) {
            level = candidate;
            candidate += 1;
        } else {
            break;
        }
    }
    level
}

#[must_use]
pub fn compute_pet_xp_progress(state: &PetXpState, pet_id: &str) -> PetXpProgress {
    let clean_pet = sanitize_identifier(pet_id);
    let xp = state.xp_by_pet.get(&clean_pet).copied().unwrap_or(0);
    let level = derive_level_from_xp(xp);
    let floor_xp = total_xp_for_level(level);
    let (xp_into_level, xp_for_next_level) = if level >= PET_XP_MAX_LEVEL {
        (0, 0)
    } else {
        let next_total = total_xp_for_level(level.saturating_add(1));
        (
            xp.saturating_sub(floor_xp),
            next_total.saturating_sub(floor_xp),
        )
    };
    PetXpProgress {
        pet_id: clean_pet,
        xp,
        level,
        xp_into_level,
        xp_for_next_level,
    }
}

#[must_use]
pub fn build_pet_xp_status_payload(state: &PetXpState, active_pet_id: &str) -> PetXpStatusPayload {
    let clean_pet = sanitize_identifier(active_pet_id);
    let active = compute_pet_xp_progress(state, &clean_pet);
    let total_pets_tracked = u32::try_from(state.xp_by_pet.len()).unwrap_or(u32::MAX);
    PetXpStatusPayload {
        pet_xp_enabled: state.pet_xp_enabled,
        active_pet_id: clean_pet,
        active,
        total_pets_tracked,
    }
}

pub fn set_pet_xp_enabled(state: &mut PetXpState, enabled: bool) {
    state.pet_xp_enabled = enabled;
}

pub fn credit_focus_session(
    state: &mut PetXpState,
    pet_id: &str,
    session_id: &str,
    outcome: FocusSessionOutcome,
) -> u64 {
    if !state.pet_xp_enabled {
        return 0;
    }
    let minutes = match outcome {
        FocusSessionOutcome::Completed { minutes, kind } => {
            let _ = kind;
            minutes
        }
        FocusSessionOutcome::Cancelled => return 0,
    };
    let clean_pet = sanitize_identifier(pet_id);
    let clean_session = sanitize_identifier(session_id);
    if clean_pet.is_empty() || clean_session.is_empty() {
        return 0;
    }
    if state.credited_sessions.iter().any(|s| s == &clean_session) {
        return 0;
    }
    let award = u64::from(minutes.min(PET_XP_MAX_SESSION_MINUTES));
    if award == 0 {
        return 0;
    }

    let entry = state.xp_by_pet.entry(clean_pet).or_insert(0);
    *entry = entry.saturating_add(award);
    state.credited_sessions.push(clean_session);
    if state.credited_sessions.len() > PET_XP_MAX_CREDITED_SESSIONS {
        let excess = state.credited_sessions.len() - PET_XP_MAX_CREDITED_SESSIONS;
        state.credited_sessions.drain(0..excess);
    }
    award
}

pub fn load_pet_xp_state(path: &Path) -> Result<PetXpState, CoreError> {
    if !path.exists() {
        return Ok(PetXpState::default());
    }
    let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let parsed: PetXpState =
        serde_json::from_str(&raw).map_err(aether_protocol::ProtocolError::from)?;
    Ok(parsed)
}

pub fn save_pet_xp_state_atomic(path: &Path, state: &PetXpState) -> Result<(), CoreError> {
    let bytes = serde_json::to_vec_pretty(state).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(path, &bytes)
}

fn sanitize_identifier(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == ':')
        .take(64)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_exact_level_boundaries_and_caps_at_level_50() {
        assert_eq!(total_xp_for_level(1), 0);
        assert_eq!(total_xp_for_level(2), 100);
        assert_eq!(total_xp_for_level(3), 300);
        assert_eq!(total_xp_for_level(50), 122_500);

        assert_eq!(derive_level_from_xp(0), 1);
        assert_eq!(derive_level_from_xp(99), 1);
        assert_eq!(derive_level_from_xp(100), 2);
        assert_eq!(derive_level_from_xp(299), 2);
        assert_eq!(derive_level_from_xp(300), 3);
        assert_eq!(derive_level_from_xp(122_499), 49);
        assert_eq!(derive_level_from_xp(122_500), 50);
        assert_eq!(derive_level_from_xp(u64::MAX), 50);
    }

    #[test]
    fn clamps_session_xp_and_uses_saturating_addition() {
        let mut state = PetXpState {
            pet_xp_enabled: true,
            ..PetXpState::default()
        };
        let awarded = credit_focus_session(
            &mut state,
            "evergreen",
            "sess-clamp",
            FocusSessionOutcome::Completed {
                minutes: 240,
                kind: FocusSessionKind::Pomodoro,
            },
        );
        assert_eq!(awarded, 120);
        assert_eq!(state.xp_by_pet.get("evergreen"), Some(&120));

        state.xp_by_pet.insert("evergreen".to_owned(), u64::MAX - 5);
        let sat = credit_focus_session(
            &mut state,
            "evergreen",
            "sess-sat",
            FocusSessionOutcome::Completed {
                minutes: 25,
                kind: FocusSessionKind::DistractionFree,
            },
        );
        assert_eq!(sat, 25);
        assert_eq!(state.xp_by_pet.get("evergreen"), Some(&u64::MAX));
    }

    #[test]
    fn disabled_state_stops_accrual_and_preserves_existing_xp() {
        let mut state = PetXpState::default();
        assert!(!state.pet_xp_enabled);
        let blocked = credit_focus_session(
            &mut state,
            "sakura-cherry",
            "sess-off",
            FocusSessionOutcome::Completed {
                minutes: 25,
                kind: FocusSessionKind::Pomodoro,
            },
        );
        assert_eq!(blocked, 0);

        set_pet_xp_enabled(&mut state, true);
        assert_eq!(
            credit_focus_session(
                &mut state,
                "sakura-cherry",
                "sess-on",
                FocusSessionOutcome::Completed {
                    minutes: 40,
                    kind: FocusSessionKind::Pomodoro,
                },
            ),
            40
        );

        set_pet_xp_enabled(&mut state, false);
        assert_eq!(
            credit_focus_session(
                &mut state,
                "sakura-cherry",
                "sess-after-off",
                FocusSessionOutcome::Completed {
                    minutes: 25,
                    kind: FocusSessionKind::Pomodoro,
                },
            ),
            0
        );
        assert_eq!(state.xp_by_pet.get("sakura-cherry"), Some(&40));
    }

    #[test]
    fn ignores_duplicate_and_cancelled_sessions() {
        let mut state = PetXpState {
            pet_xp_enabled: true,
            ..PetXpState::default()
        };
        assert_eq!(
            credit_focus_session(
                &mut state,
                "kernel-dev",
                "dup-1",
                FocusSessionOutcome::Completed {
                    minutes: 30,
                    kind: FocusSessionKind::Pomodoro,
                },
            ),
            30
        );
        assert_eq!(
            credit_focus_session(
                &mut state,
                "kernel-dev",
                "dup-1",
                FocusSessionOutcome::Completed {
                    minutes: 30,
                    kind: FocusSessionKind::Pomodoro,
                },
            ),
            0
        );
        assert_eq!(
            credit_focus_session(
                &mut state,
                "kernel-dev",
                "cancel-1",
                FocusSessionOutcome::Cancelled,
            ),
            0
        );
        assert_eq!(state.xp_by_pet.get("kernel-dev"), Some(&30));
    }

    #[test]
    fn loads_legacy_json_defaults_and_never_overwrites_corrupt_file()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let legacy_path = tmp.path().join("legacy_pet_xp.json");
        fs::write(&legacy_path, "{}")?;
        let loaded = load_pet_xp_state(&legacy_path)?;
        assert!(!loaded.pet_xp_enabled);
        assert!(loaded.xp_by_pet.is_empty());

        let corrupt_path = tmp.path().join("corrupt_pet_xp.json");
        let garbage = "{ invalid json !!!";
        fs::write(&corrupt_path, garbage)?;
        assert!(load_pet_xp_state(&corrupt_path).is_err());
        assert_eq!(fs::read_to_string(&corrupt_path)?, garbage);

        let fresh_path = tmp.path().join("saved_pet_xp.json");
        let mut state = PetXpState {
            pet_xp_enabled: true,
            ..PetXpState::default()
        };
        credit_focus_session(
            &mut state,
            "prog-prism",
            "s1",
            FocusSessionOutcome::Completed {
                minutes: 100,
                kind: FocusSessionKind::DistractionFree,
            },
        );
        save_pet_xp_state_atomic(&fresh_path, &state)?;
        let raw_saved = fs::read_to_string(&fresh_path)?;
        assert!(!raw_saved.contains("\"level\""));
        let reloaded = load_pet_xp_state(&fresh_path)?;
        assert_eq!(compute_pet_xp_progress(&reloaded, "prog-prism").level, 2);
        Ok(())
    }
}
