use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

pub const TABLET_PROFILES_FILENAME: &str = "tablet_profiles.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabletBackendKind {
    OpenTabletDriver,
    XSetWacom,
    ProfileJsonOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabletButtonBinding {
    pub button: String,
    pub shortcut: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabletAppProfile {
    pub app_id: String,
    pub label: String,
    #[serde(default = "default_pressure_curve")]
    pub pressure_curve: [u8; 4],
    #[serde(default = "default_active_area")]
    pub active_area_percent: u8,
    #[serde(default)]
    pub bindings: Vec<TabletButtonBinding>,
}

const fn default_pressure_curve() -> [u8; 4] {
    [0, 0, 100, 100]
}

const fn default_active_area() -> u8 {
    100
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutCollision {
    pub normalized_shortcut: String,
    pub buttons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabletApplyPlan {
    pub app_id: String,
    pub backend: TabletBackendKind,
    pub profile_json_path: PathBuf,
    pub commands: Vec<Vec<String>>,
    pub collisions: Vec<ShortcutCollision>,
}

#[must_use]
pub fn default_tablet_app_profiles() -> Vec<TabletAppProfile> {
    vec![
        TabletAppProfile {
            app_id: "krita".to_owned(),
            label: "Krita".to_owned(),
            pressure_curve: [0, 12, 88, 100],
            active_area_percent: 100,
            bindings: vec![
                binding("1", "Ctrl+Z", "Undo"),
                binding("2", "Ctrl+Shift+Z", "Redo"),
                binding("3", "B", "Brush"),
                binding("4", "E", "Eraser"),
                binding("8", "Space", "Canvas Pan"),
                binding("9", "M", "Mirror View"),
            ],
        },
        TabletAppProfile {
            app_id: "blender".to_owned(),
            label: "Blender".to_owned(),
            pressure_curve: [0, 0, 100, 100],
            active_area_percent: 100,
            bindings: vec![
                binding("1", "Ctrl+Z", "Undo"),
                binding("2", "Shift+A", "Add Menu"),
                binding("3", "G", "Grab"),
                binding("4", "R", "Rotate"),
                binding("8", "S", "Scale"),
                binding("9", "Tab", "Edit Mode"),
            ],
        },
        TabletAppProfile {
            app_id: "inkscape".to_owned(),
            label: "Inkscape".to_owned(),
            pressure_curve: [0, 5, 95, 100],
            active_area_percent: 100,
            bindings: vec![
                binding("1", "Ctrl+Z", "Undo"),
                binding("2", "Ctrl+Shift+Z", "Redo"),
                binding("3", "P", "Bezier Pen"),
                binding("4", "S", "Selector"),
                binding("8", "N", "Node Tool"),
                binding("9", "Space", "Canvas Pan"),
            ],
        },
    ]
}

fn binding(button: &str, shortcut: &str, label: &str) -> TabletButtonBinding {
    TabletButtonBinding {
        button: button.to_owned(),
        shortcut: shortcut.to_owned(),
        label: label.to_owned(),
    }
}

#[must_use]
pub fn normalize_tablet_shortcut(raw: &str) -> String {
    let mut parts: Vec<String> = raw
        .split('+')
        .map(|p| p.trim().to_ascii_lowercase())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() > 1 {
        let key = parts.pop().unwrap_or_default();
        parts.sort();
        parts.dedup();
        parts.push(key);
    }
    parts.join("+")
}

#[must_use]
pub fn detect_shortcut_collisions(bindings: &[TabletButtonBinding]) -> Vec<ShortcutCollision> {
    let mut by_shortcut: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for item in bindings {
        let norm = normalize_tablet_shortcut(&item.shortcut);
        if norm.is_empty() {
            continue;
        }
        by_shortcut
            .entry(norm)
            .or_default()
            .push(item.button.clone());
    }
    by_shortcut
        .into_iter()
        .filter(|(_, buttons)| buttons.len() > 1)
        .map(|(normalized_shortcut, buttons)| ShortcutCollision {
            normalized_shortcut,
            buttons,
        })
        .collect()
}

pub fn validate_tablet_profile(profile: &TabletAppProfile) -> Result<(), CoreError> {
    let app = profile.app_id.trim();
    if app.is_empty()
        || app.len() > 48
        || app.contains("..")
        || !app
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(CoreError::CatalogError(format!(
            "invalid tablet profile app_id '{app}'"
        )));
    }
    if !(20..=100).contains(&profile.active_area_percent) {
        return Err(CoreError::CatalogError(format!(
            "tablet active_area_percent {} out of range 20..=100",
            profile.active_area_percent
        )));
    }
    for b in &profile.bindings {
        if !is_safe_token(&b.button) || !is_safe_shortcut(&b.shortcut) {
            return Err(CoreError::CatalogError(format!(
                "unsafe tablet binding '{}' -> '{}'",
                b.button, b.shortcut
            )));
        }
    }
    let collisions = detect_shortcut_collisions(&profile.bindings);
    if !collisions.is_empty() {
        return Err(CoreError::CatalogError(format!(
            "shortcut collision detected in tablet profile '{app}': {}",
            collisions[0].normalized_shortcut
        )));
    }
    Ok(())
}

fn is_safe_token(raw: &str) -> bool {
    let t = raw.trim();
    !t.is_empty()
        && t.len() <= 16
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_safe_shortcut(raw: &str) -> bool {
    let t = raw.trim();
    !t.is_empty()
        && t.len() <= 48
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'_' || b == b'-')
}

#[must_use]
pub const fn select_tablet_backend(has_otd_cli: bool, has_xsetwacom: bool) -> TabletBackendKind {
    if has_otd_cli {
        TabletBackendKind::OpenTabletDriver
    } else if has_xsetwacom {
        TabletBackendKind::XSetWacom
    } else {
        TabletBackendKind::ProfileJsonOnly
    }
}

#[must_use]
pub fn tablet_profiles_store_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir().join(TABLET_PROFILES_FILENAME)
}

pub fn load_or_seed_tablet_profiles(path: &Path) -> Result<Vec<TabletAppProfile>, CoreError> {
    if path.is_file() {
        let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let parsed: Vec<TabletAppProfile> =
            serde_json::from_str(&raw).map_err(aether_protocol::ProtocolError::from)?;
        return Ok(parsed);
    }
    let seeded = default_tablet_app_profiles();
    let bytes = serde_json::to_vec_pretty(&seeded).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(path, &bytes)?;
    Ok(seeded)
}

pub fn write_tablet_profile_atomic(
    path: &Path,
    profile: &TabletAppProfile,
) -> Result<(), CoreError> {
    validate_tablet_profile(profile)?;
    let bytes = serde_json::to_vec_pretty(profile).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(path, &bytes)
}

pub fn build_tablet_apply_plan(
    xdg: &XdgPaths,
    profile: &TabletAppProfile,
    backend: TabletBackendKind,
    device_name: Option<&str>,
) -> Result<TabletApplyPlan, CoreError> {
    validate_tablet_profile(profile)?;
    let profile_json_path = xdg
        .state_generated_dir()
        .join("tablets")
        .join(format!("{}.json", profile.app_id));
    let mut commands: Vec<Vec<String>> = Vec::new();
    match backend {
        TabletBackendKind::OpenTabletDriver => {
            commands.push(vec![
                "otd".to_owned(),
                "loadsettings".to_owned(),
                profile_json_path.display().to_string(),
            ]);
        }
        TabletBackendKind::XSetWacom => {
            let dev = device_name
                .map(str::trim)
                .filter(|d| !d.is_empty() && d.len() <= 96 && !d.contains('\0'))
                .unwrap_or("Wacom Pad");
            for item in &profile.bindings {
                commands.push(vec![
                    "xsetwacom".to_owned(),
                    "--set".to_owned(),
                    dev.to_owned(),
                    "Button".to_owned(),
                    item.button.clone(),
                    format!("key {}", item.shortcut),
                ]);
            }
        }
        TabletBackendKind::ProfileJsonOnly => {}
    }
    Ok(TabletApplyPlan {
        app_id: profile.app_id.clone(),
        backend,
        profile_json_path,
        commands,
        collisions: Vec::new(),
    })
}

#[must_use]
pub fn resolve_tablet_profile_for_window<'a>(
    profiles: &'a [TabletAppProfile],
    window_class: &str,
) -> Option<&'a TabletAppProfile> {
    let lower = window_class.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    profiles
        .iter()
        .find(|p| lower == p.app_id || lower.contains(&p.app_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_creative_profiles_have_zero_collisions_and_match_window_classes()
    -> Result<(), Box<dyn std::error::Error>> {
        let profiles = default_tablet_app_profiles();
        assert_eq!(profiles.len(), 3);
        for profile in &profiles {
            validate_tablet_profile(profile)?;
            assert!(detect_shortcut_collisions(&profile.bindings).is_empty());
        }
        assert_eq!(
            resolve_tablet_profile_for_window(&profiles, "org.kde.krita")
                .map(|p| p.app_id.as_str()),
            Some("krita")
        );
        assert_eq!(
            resolve_tablet_profile_for_window(&profiles, "Blender").map(|p| p.app_id.as_str()),
            Some("blender")
        );
        assert_eq!(
            resolve_tablet_profile_for_window(&profiles, "org.inkscape.Inkscape")
                .map(|p| p.app_id.as_str()),
            Some("inkscape")
        );
        Ok(())
    }

    #[test]
    fn detects_reordered_modifier_collisions_and_builds_safe_apply_plans()
    -> Result<(), Box<dyn std::error::Error>> {
        let colliding = TabletAppProfile {
            app_id: "krita".to_owned(),
            label: "Krita".to_owned(),
            pressure_curve: [0, 0, 100, 100],
            active_area_percent: 100,
            bindings: vec![
                binding("1", "Ctrl+Shift+Z", "Redo A"),
                binding("2", "shift+ctrl+z", "Redo B"),
            ],
        };
        let collisions = detect_shortcut_collisions(&colliding.bindings);
        assert_eq!(collisions.len(), 1);
        assert_eq!(collisions[0].normalized_shortcut, "ctrl+shift+z");
        assert!(validate_tablet_profile(&colliding).is_err());

        let tmp = tempfile::tempdir()?;
        let xdg = XdgPaths::from_roots(tmp.path().join("state"), tmp.path().join("cache"));
        let seeded = load_or_seed_tablet_profiles(&tablet_profiles_store_path(&xdg))?;
        let plan = build_tablet_apply_plan(
            &xdg,
            &seeded[0],
            select_tablet_backend(false, true),
            Some("Wacom Intuos Pad"),
        )?;
        assert_eq!(plan.backend, TabletBackendKind::XSetWacom);
        assert_eq!(plan.commands.len(), seeded[0].bindings.len());
        write_tablet_profile_atomic(&plan.profile_json_path, &seeded[0])?;
        assert!(plan.profile_json_path.is_file());
        Ok(())
    }
}
