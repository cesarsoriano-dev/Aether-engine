use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use aether_protocol::{
    ActiveGameSession, GamingBaselineSnapshot, GamingProfileRule, IpcEvent, IpcEventPayload,
    MAX_GAMING_LABEL_LEN, MAX_GAMING_PROFILES, MonitorVrrMode, PerformanceProfile, encode_ndjson,
};

use crate::error::CoreError;
use crate::rules::has_steam_app_id;

pub const MAX_PROC_ENVIRON_READ_BYTES: usize = 64 * 1024;
pub const SAFE_GAMING_IPC_BYTES: usize = 58_000;

const STEAM_APP_CLASS_PREFIX: &str = "steam_app_";
const STEAM_APP_ENV_PREFIX: &[u8] = b"SteamAppId=";
const STEAM_GAME_ENV_PREFIX: &[u8] = b"SteamGameId=";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GamingTransitionAction {
    Unchanged,
    Apply {
        steam_app_id: Option<String>,
        profile_label: Option<String>,
        vrr_mode: Option<MonitorVrrMode>,
        allow_tearing: Option<bool>,
        performance_profile: Option<PerformanceProfile>,
        keyboard_lock: Option<bool>,
        capture_baseline: bool,
    },
    Restore {
        baseline: GamingBaselineSnapshot,
    },
}

fn is_valid_numeric_app_id(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 16
        && trimmed.bytes().all(|b| b.is_ascii_digit())
        && trimmed != "0"
        && trimmed.bytes().any(|b| b != b'0')
}

#[must_use]
pub fn parse_steam_app_id_from_class(window_class: &str) -> Option<String> {
    let lower = window_class.trim().to_ascii_lowercase();
    let suffix = lower.strip_prefix(STEAM_APP_CLASS_PREFIX)?;
    let digits_end = suffix
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(suffix.len());
    let candidate = &suffix[..digits_end];
    if is_valid_numeric_app_id(candidate) {
        Some(candidate.to_owned())
    } else {
        None
    }
}

fn extract_env_numeric_id(environ_bytes: &[u8], prefix: &[u8]) -> Option<String> {
    for entry in environ_bytes.split(|&b| b == 0) {
        if let Some(val) = entry.strip_prefix(prefix) {
            let Ok(text) = std::str::from_utf8(val) else {
                continue;
            };
            let trimmed = text.trim();
            if is_valid_numeric_app_id(trimmed) {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

#[must_use]
pub fn parse_steam_app_id_from_environ(environ_bytes: &[u8]) -> Option<String> {
    if has_steam_app_id(environ_bytes)
        && let Some(id) = extract_env_numeric_id(environ_bytes, STEAM_APP_ENV_PREFIX)
    {
        return Some(id);
    }
    extract_env_numeric_id(environ_bytes, STEAM_GAME_ENV_PREFIX)
}

#[must_use]
pub fn read_steam_app_id_for_pid(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let path = format!("/proc/{pid}/environ");
    let file = File::open(path).ok()?;
    let mut buf = Vec::new();
    let mut limited = file.take(MAX_PROC_ENVIRON_READ_BYTES as u64);
    limited.read_to_end(&mut buf).ok()?;
    parse_steam_app_id_from_environ(&buf)
}

#[must_use]
pub fn resolve_steam_app_id(window_class: &str, pid_environ: Option<&[u8]>) -> Option<String> {
    parse_steam_app_id_from_class(window_class)
        .or_else(|| pid_environ.and_then(parse_steam_app_id_from_environ))
}

pub fn validate_gaming_profile(rule: &GamingProfileRule) -> Result<GamingProfileRule, CoreError> {
    let id = rule.steam_app_id.trim();
    if !is_valid_numeric_app_id(id) {
        return Err(CoreError::CatalogError(format!(
            "invalid SteamAppId '{id}': expected non-zero digits (1..=16 chars)"
        )));
    }
    let label: String = rule
        .label
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_GAMING_LABEL_LEN)
        .collect();
    Ok(GamingProfileRule {
        steam_app_id: id.to_owned(),
        label,
        vrr_mode: rule.vrr_mode,
        allow_tearing: rule.allow_tearing,
        performance_profile: rule.performance_profile,
        keyboard_lock: rule.keyboard_lock,
    })
}

pub fn upsert_gaming_profile(
    profiles: &mut Vec<GamingProfileRule>,
    rule: &GamingProfileRule,
) -> Result<GamingProfileRule, CoreError> {
    let valid = validate_gaming_profile(rule)?;
    if let Some(existing) = profiles
        .iter_mut()
        .find(|item| item.steam_app_id == valid.steam_app_id)
    {
        *existing = valid.clone();
    } else {
        if profiles.len() >= MAX_GAMING_PROFILES {
            return Err(CoreError::CatalogError(format!(
                "gaming profile limit reached ({MAX_GAMING_PROFILES})"
            )));
        }
        profiles.push(valid.clone());
    }
    profiles.sort_by(|a, b| a.steam_app_id.cmp(&b.steam_app_id));
    Ok(valid)
}

pub fn delete_gaming_profile(profiles: &mut Vec<GamingProfileRule>, steam_app_id: &str) -> bool {
    let target = steam_app_id.trim();
    let before = profiles.len();
    profiles.retain(|item| item.steam_app_id != target);
    profiles.len() != before
}

pub fn load_gaming_profiles(path: &Path) -> Vec<GamingProfileRule> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Vec<GamingProfileRule>>(&raw) else {
        return Vec::new();
    };
    let mut clean = Vec::new();
    for rule in parsed {
        let _ = upsert_gaming_profile(&mut clean, &rule);
    }
    clean
}

pub fn truncate_gaming_profiles_for_ipc(profiles: &mut Vec<GamingProfileRule>) {
    while !profiles.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::GamingProfilesUpdated {
                profiles: profiles.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|line| line.len() <= SAFE_GAMING_IPC_BYTES) {
            break;
        }
        let _ = profiles.pop();
    }
}

#[must_use]
pub fn resolve_game_profile_transition(
    current_session: &ActiveGameSession,
    saved_baseline: Option<&GamingBaselineSnapshot>,
    next_app_id: Option<&str>,
    profiles: &[GamingProfileRule],
) -> GamingTransitionAction {
    let prev_app_id = current_session.steam_app_id.as_deref();
    if prev_app_id == next_app_id {
        return GamingTransitionAction::Unchanged;
    }

    match next_app_id {
        Some(app_id) => {
            if let Some(rule) = profiles.iter().find(|p| p.steam_app_id == app_id) {
                GamingTransitionAction::Apply {
                    steam_app_id: Some(rule.steam_app_id.clone()),
                    profile_label: if rule.label.is_empty() {
                        None
                    } else {
                        Some(rule.label.clone())
                    },
                    vrr_mode: rule.vrr_mode,
                    allow_tearing: if rule.allow_tearing { Some(true) } else { None },
                    performance_profile: rule.performance_profile,
                    keyboard_lock: if rule.keyboard_lock {
                        Some(true)
                    } else {
                        Some(false)
                    },
                    capture_baseline: saved_baseline.is_none(),
                }
            } else if let Some(baseline) = saved_baseline {
                GamingTransitionAction::Restore {
                    baseline: baseline.clone(),
                }
            } else {
                GamingTransitionAction::Unchanged
            }
        }
        None => {
            if let Some(baseline) = saved_baseline {
                GamingTransitionAction::Restore {
                    baseline: baseline.clone(),
                }
            } else {
                GamingTransitionAction::Unchanged
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn parses_steam_app_id_from_class_and_environ_safely() {
        assert_eq!(
            parse_steam_app_id_from_class("steam_app_730"),
            Some("730".to_owned())
        );
        assert_eq!(
            parse_steam_app_id_from_class("STEAM_APP_1091500"),
            Some("1091500".to_owned())
        );
        assert_eq!(parse_steam_app_id_from_class("steam_app_0"), None);
        assert_eq!(parse_steam_app_id_from_class("steam_app_abc"), None);
        assert_eq!(parse_steam_app_id_from_class("firefox"), None);

        let env_app = b"FOO=bar\0SteamAppId=570\0BAZ=1";
        assert_eq!(
            parse_steam_app_id_from_environ(env_app),
            Some("570".to_owned())
        );

        let env_game = b"FOO=bar\0SteamAppId=0\0SteamGameId=1245620\0";
        assert_eq!(
            parse_steam_app_id_from_environ(env_game),
            Some("1245620".to_owned())
        );

        let env_bad = b"SteamAppId=0\0SteamGameId=notdigits\0";
        assert_eq!(parse_steam_app_id_from_environ(env_bad), None);

        assert_eq!(read_steam_app_id_for_pid(0), None);
        assert_eq!(read_steam_app_id_for_pid(u32::MAX), None);
    }

    #[test]
    fn validates_upserts_and_deletes_gaming_profiles_bounded()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut profiles = Vec::new();
        let bad = GamingProfileRule {
            steam_app_id: "0".to_owned(),
            label: "Bad".to_owned(),
            vrr_mode: None,
            allow_tearing: false,
            performance_profile: None,
            keyboard_lock: false,
        };
        assert!(upsert_gaming_profile(&mut profiles, &bad).is_err());

        let cs2 = GamingProfileRule {
            steam_app_id: " 730 ".to_owned(),
            label: "Counter-Strike 2\n".to_owned(),
            vrr_mode: Some(MonitorVrrMode::FullscreenOnly),
            allow_tearing: true,
            performance_profile: Some(PerformanceProfile::Performance),
            keyboard_lock: true,
        };
        let saved = upsert_gaming_profile(&mut profiles, &cs2)?;
        assert_eq!(saved.steam_app_id, "730");
        assert_eq!(saved.label, "Counter-Strike 2");
        assert_eq!(profiles.len(), 1);

        let mut updated = saved;
        updated.keyboard_lock = false;
        let _ = upsert_gaming_profile(&mut profiles, &updated)?;
        assert_eq!(profiles.len(), 1);
        assert!(!profiles[0].keyboard_lock);

        assert!(delete_gaming_profile(&mut profiles, "730"));
        assert!(!delete_gaming_profile(&mut profiles, "730"));
        assert!(profiles.is_empty());
        Ok(())
    }

    #[test]
    fn enforces_max_profiles_and_ipc_truncation() -> Result<(), Box<dyn std::error::Error>> {
        let mut profiles = Vec::new();
        for i in 1..=MAX_GAMING_PROFILES {
            let _ = upsert_gaming_profile(
                &mut profiles,
                &GamingProfileRule {
                    steam_app_id: i.to_string(),
                    label: format!("Game {i} {}", "x".repeat(40)),
                    vrr_mode: Some(MonitorVrrMode::On),
                    allow_tearing: true,
                    performance_profile: Some(PerformanceProfile::Performance),
                    keyboard_lock: true,
                },
            )?;
        }
        assert!(
            upsert_gaming_profile(
                &mut profiles,
                &GamingProfileRule {
                    steam_app_id: "99999".to_owned(),
                    label: "Overflow".to_owned(),
                    vrr_mode: None,
                    allow_tearing: false,
                    performance_profile: None,
                    keyboard_lock: false,
                }
            )
            .is_err()
        );
        truncate_gaming_profiles_for_ipc(&mut profiles);
        let probe = IpcEvent::new(0, IpcEventPayload::GamingProfilesUpdated { profiles });
        assert!(encode_ndjson(&probe)?.len() <= SAFE_GAMING_IPC_BYTES);
        Ok(())
    }

    #[test]
    fn transitions_apply_and_restore_deterministically_under_20ms() {
        let profiles = vec![GamingProfileRule {
            steam_app_id: "730".to_owned(),
            label: "CS2".to_owned(),
            vrr_mode: Some(MonitorVrrMode::FullscreenOnly),
            allow_tearing: true,
            performance_profile: Some(PerformanceProfile::Performance),
            keyboard_lock: true,
        }];
        let idle = ActiveGameSession::default();
        let enter = resolve_game_profile_transition(&idle, None, Some("730"), &profiles);
        assert_eq!(
            enter,
            GamingTransitionAction::Apply {
                steam_app_id: Some("730".to_owned()),
                profile_label: Some("CS2".to_owned()),
                vrr_mode: Some(MonitorVrrMode::FullscreenOnly),
                allow_tearing: Some(true),
                performance_profile: Some(PerformanceProfile::Performance),
                keyboard_lock: Some(true),
                capture_baseline: true,
            }
        );

        let active = ActiveGameSession {
            active: true,
            steam_app_id: Some("730".to_owned()),
            keyboard_lock_active: true,
            ..ActiveGameSession::default()
        };
        let baseline = GamingBaselineSnapshot {
            vrr_mode: Some(MonitorVrrMode::Off),
            allow_tearing: Some(false),
            performance_profile: PerformanceProfile::Balanced,
            keyboard_locked: false,
        };
        let start = Instant::now();
        let exit = resolve_game_profile_transition(&active, Some(&baseline), None, &profiles);
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(
            exit,
            GamingTransitionAction::Restore {
                baseline: baseline.clone()
            }
        );
        assert!(elapsed_ms < 20.0, "restore took {elapsed_ms:.3} ms");
    }
}
