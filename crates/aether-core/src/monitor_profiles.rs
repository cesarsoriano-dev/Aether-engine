use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use aether_protocol::{
    IpcEvent, IpcEventPayload, MAX_MONITOR_PROFILE_LABEL_LEN, MAX_MONITOR_PROFILES,
    MonitorFingerprint, MonitorProfileOutputRule, MonitorProfileRule, encode_ndjson,
};

use crate::error::CoreError;

pub const SAFE_MONITOR_PROFILES_IPC_BYTES: usize = 58_000;

fn normalize_edid_field(raw: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty()
        || lower == "unknown"
        || lower == "none"
        || lower == "0x00000000"
        || lower == "0"
    {
        String::new()
    } else {
        trimmed.to_owned()
    }
}

#[must_use]
pub fn build_monitor_fingerprint(
    connector: &str,
    make: &str,
    model: &str,
    serial: &str,
) -> MonitorFingerprint {
    let clean_connector = connector.trim().to_owned();
    let clean_make = normalize_edid_field(make);
    let clean_model = normalize_edid_field(model);
    let clean_serial = normalize_edid_field(serial);
    let identity = if clean_make.is_empty() && clean_model.is_empty() && clean_serial.is_empty() {
        format!("connector|{clean_connector}")
    } else {
        format!("{clean_make}|{clean_model}|{clean_serial}")
    };
    let hash_hex = blake3::hash(identity.as_bytes()).to_hex().to_string();
    let edid_hash = hash_hex.chars().take(16).collect();
    MonitorFingerprint {
        connector: clean_connector,
        make: clean_make,
        model: clean_model,
        serial: clean_serial,
        edid_hash,
    }
}

#[must_use]
pub fn compute_topology_key(connected: &[MonitorFingerprint]) -> String {
    if connected.is_empty() {
        return String::new();
    }
    let mut base_tokens: Vec<String> = connected
        .iter()
        .map(|fp| format!("{}:{}", fp.edid_hash, fp.make.to_ascii_lowercase()))
        .collect();
    base_tokens.sort();

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut canonical = Vec::with_capacity(base_tokens.len());
    for token in base_tokens {
        let entry = counts.entry(token.clone()).or_insert(0);
        *entry = entry.saturating_add(1);
        canonical.push(format!("{token}#{entry}"));
    }
    let joined = canonical.join(";");
    blake3::hash(joined.as_bytes())
        .to_hex()
        .to_string()
        .chars()
        .take(24)
        .collect()
}

pub fn validate_anti_blackout(
    outputs: &[MonitorProfileOutputRule],
    connected_connectors: &[&str],
) -> Result<(), CoreError> {
    let any_enabled = outputs.iter().any(|out| {
        out.enabled
            && connected_connectors
                .iter()
                .any(|c| c.eq_ignore_ascii_case(&out.connector))
    });
    if any_enabled {
        Ok(())
    } else {
        Err(CoreError::CatalogError(
            "refusing monitor layout that disables all connected displays".to_owned(),
        ))
    }
}

pub fn build_mirror_outputs(
    outputs: &[MonitorProfileOutputRule],
) -> Result<Vec<MonitorProfileOutputRule>, CoreError> {
    let enabled: Vec<&MonitorProfileOutputRule> = outputs.iter().filter(|o| o.enabled).collect();
    if enabled.len() < 2 {
        return Err(CoreError::CatalogError(
            "no secondary monitor connected for mirror mode".to_owned(),
        ));
    }
    let primary_connector = enabled[0].connector.clone();
    Ok(outputs
        .iter()
        .map(|out| {
            let mut next = out.clone();
            if out.enabled && out.connector != primary_connector {
                next.mirror_of = Some(primary_connector.clone());
            } else {
                next.mirror_of = None;
            }
            next
        })
        .collect())
}

#[must_use]
pub fn build_extend_outputs(
    baseline: &[MonitorProfileOutputRule],
) -> Vec<MonitorProfileOutputRule> {
    baseline
        .iter()
        .map(|out| {
            let mut next = out.clone();
            next.mirror_of = None;
            next
        })
        .collect()
}

pub fn sanitize_profile_label(raw: &str, fallback_key: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_MONITOR_PROFILE_LABEL_LEN)
        .collect();
    if cleaned.is_empty() {
        fallback_key.chars().take(12).collect()
    } else {
        cleaned
    }
}

pub fn upsert_monitor_profile(
    profiles: &mut Vec<MonitorProfileRule>,
    rule: MonitorProfileRule,
) -> Result<MonitorProfileRule, CoreError> {
    if rule.topology_key.trim().is_empty() || rule.outputs.is_empty() {
        return Err(CoreError::CatalogError(
            "monitor profile requires a non-empty topology key and outputs".to_owned(),
        ));
    }
    let clean = MonitorProfileRule {
        topology_key: rule.topology_key.trim().to_owned(),
        label: sanitize_profile_label(&rule.label, &rule.topology_key),
        outputs: rule.outputs,
        presentation_mode: rule.presentation_mode,
    };
    if let Some(existing) = profiles
        .iter_mut()
        .find(|p| p.topology_key == clean.topology_key)
    {
        *existing = clean.clone();
    } else {
        if profiles.len() >= MAX_MONITOR_PROFILES {
            return Err(CoreError::CatalogError(format!(
                "monitor profile limit reached ({MAX_MONITOR_PROFILES})"
            )));
        }
        profiles.push(clean.clone());
    }
    profiles.sort_by(|a, b| {
        a.label
            .to_ascii_lowercase()
            .cmp(&b.label.to_ascii_lowercase())
    });
    Ok(clean)
}

pub fn delete_monitor_profile(profiles: &mut Vec<MonitorProfileRule>, topology_key: &str) -> bool {
    let target = topology_key.trim();
    let before = profiles.len();
    profiles.retain(|p| p.topology_key != target);
    profiles.len() != before
}

#[must_use]
pub fn match_edid_profile<'a>(
    connected: &[MonitorFingerprint],
    profiles: &'a [MonitorProfileRule],
) -> Option<&'a MonitorProfileRule> {
    let key = compute_topology_key(connected);
    if key.is_empty() {
        return None;
    }
    profiles.iter().find(|p| p.topology_key == key)
}

pub fn load_monitor_profiles(path: &Path) -> Vec<MonitorProfileRule> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Vec<MonitorProfileRule>>(&raw) else {
        return Vec::new();
    };
    let mut clean = Vec::new();
    for rule in parsed {
        let _ = upsert_monitor_profile(&mut clean, rule);
    }
    clean
}

pub fn truncate_monitor_profiles_for_ipc(profiles: &mut Vec<MonitorProfileRule>) {
    while !profiles.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::MonitorProfilesUpdated {
                profiles: profiles.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|line| line.len() <= SAFE_MONITOR_PROFILES_IPC_BYTES) {
            break;
        }
        let _ = profiles.pop();
    }
}

#[cfg(test)]
mod tests {
    use aether_protocol::{MonitorVrrMode, PresentationMode};

    use super::*;

    fn sample_output(connector: &str, x: i32, enabled: bool) -> MonitorProfileOutputRule {
        MonitorProfileOutputRule {
            connector: connector.to_owned(),
            width: 1920,
            height: 1080,
            refresh_rate_mhz: 144_000,
            scale_hundredths: 100,
            x,
            y: 0,
            enabled,
            vrr_mode: MonitorVrrMode::Off,
            mirror_of: None,
        }
    }

    #[test]
    fn edid_topology_key_is_order_independent_and_handles_duplicates() {
        let a = build_monitor_fingerprint("DP-1", "Dell", "U2723QE", "SER-A");
        let b = build_monitor_fingerprint("HDMI-A-1", "LG", "C2", "SER-B");
        assert_eq!(
            compute_topology_key(&[a.clone(), b.clone()]),
            compute_topology_key(&[b, a])
        );

        let dup1 = build_monitor_fingerprint("DP-1", "Generic", "24FHD", "");
        let dup2 = build_monitor_fingerprint("DP-2", "Generic", "24FHD", "");
        assert_eq!(dup1.edid_hash, dup2.edid_hash);
        let single_key = compute_topology_key(std::slice::from_ref(&dup1));
        let dual_key = compute_topology_key(&[dup1, dup2]);
        assert_ne!(single_key, dual_key);

        let fallback = build_monitor_fingerprint("eDP-1", "unknown", "", "0x00000000");
        assert!(fallback.make.is_empty());
        assert!(fallback.serial.is_empty());
        assert!(!fallback.edid_hash.is_empty());
    }

    #[test]
    fn anti_blackout_and_mirror_extend_round_trip_work() -> Result<(), Box<dyn std::error::Error>> {
        let single = vec![sample_output("eDP-1", 0, true)];
        assert!(build_mirror_outputs(&single).is_err());

        let disabled = vec![sample_output("eDP-1", 0, false)];
        assert!(validate_anti_blackout(&disabled, &["eDP-1"]).is_err());

        let dual = vec![
            sample_output("eDP-1", 0, true),
            sample_output("HDMI-A-1", 1920, true),
        ];
        validate_anti_blackout(&dual, &["eDP-1", "HDMI-A-1"])?;
        let mirrored = build_mirror_outputs(&dual)?;
        assert_eq!(mirrored[0].mirror_of, None);
        assert_eq!(mirrored[1].mirror_of.as_deref(), Some("eDP-1"));

        let extended = build_extend_outputs(&dual);
        assert!(extended.iter().all(|o| o.mirror_of.is_none()));
        assert_eq!(extended[1].x, 1920);
        Ok(())
    }

    #[test]
    fn matches_upserts_and_truncates_profiles_under_ipc_budget()
    -> Result<(), Box<dyn std::error::Error>> {
        let fp = build_monitor_fingerprint("eDP-1", "BOE", "0x0C29", "0x00000067");
        let key = compute_topology_key(std::slice::from_ref(&fp));
        let mut profiles = Vec::new();
        let _ = upsert_monitor_profile(
            &mut profiles,
            MonitorProfileRule {
                topology_key: key.clone(),
                label: "Laptop Desk".to_owned(),
                outputs: vec![sample_output("eDP-1", 0, true)],
                presentation_mode: PresentationMode::Extend,
            },
        )?;
        assert_eq!(
            match_edid_profile(&[fp], &profiles).map(|p| p.label.as_str()),
            Some("Laptop Desk")
        );
        truncate_monitor_profiles_for_ipc(&mut profiles);
        let probe = IpcEvent::new(0, IpcEventPayload::MonitorProfilesUpdated { profiles });
        assert!(encode_ndjson(&probe)?.len() <= SAFE_MONITOR_PROFILES_IPC_BYTES);
        Ok(())
    }
}
