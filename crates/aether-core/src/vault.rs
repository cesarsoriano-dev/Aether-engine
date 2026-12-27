use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{LauncherStyle, PerformanceProfile};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

pub const VAULT_SCHEMA_VERSION: u32 = 1;
pub const VAULT_FILENAME: &str = "vault_profiles.json";
pub const MAX_PROFILE_ID_LEN: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceProfile {
    pub id: String,
    pub name: String,
    pub theme_id: String,
    #[serde(default)]
    pub performance_profile: PerformanceProfile,
    #[serde(default)]
    pub widgets: Vec<String>,
    #[serde(default)]
    pub apps: Vec<String>,
    #[serde(default = "default_layout_name")]
    pub layout: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher_style: Option<LauncherStyle>,
}

fn default_layout_name() -> String {
    "tiling".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceVaultStore {
    #[serde(default = "default_vault_schema_version")]
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile_id: Option<String>,
    #[serde(default)]
    pub profiles: Vec<WorkspaceProfile>,
}

const fn default_vault_schema_version() -> u32 {
    VAULT_SCHEMA_VERSION
}

impl Default for WorkspaceVaultStore {
    fn default() -> Self {
        Self {
            schema_version: VAULT_SCHEMA_VERSION,
            active_profile_id: None,
            profiles: default_workspace_presets(),
        }
    }
}

#[must_use]
pub fn default_workspace_presets() -> Vec<WorkspaceProfile> {
    vec![
        WorkspaceProfile {
            id: "rust-dev".to_owned(),
            name: "Rust Dev".to_owned(),
            theme_id: "kernel-dev".to_owned(),
            performance_profile: PerformanceProfile::Performance,
            widgets: vec![
                "clock".to_owned(),
                "dev_hud".to_owned(),
                "focus_timer".to_owned(),
                "system_monitor".to_owned(),
            ],
            apps: vec!["ghostty".to_owned(), "code".to_owned()],
            layout: "dev_split".to_owned(),
            builtin: true,
            launcher_style: None,
        },
        WorkspaceProfile {
            id: "gaming".to_owned(),
            name: "Gaming".to_owned(),
            theme_id: "synthwave-84".to_owned(),
            performance_profile: PerformanceProfile::Performance,
            widgets: vec!["clock".to_owned()],
            apps: vec!["steam".to_owned(), "lutris".to_owned()],
            layout: "fullscreen_clean".to_owned(),
            builtin: true,
            launcher_style: None,
        },
        WorkspaceProfile {
            id: "diseno".to_owned(),
            name: "Diseño".to_owned(),
            theme_id: "chroma-flow".to_owned(),
            performance_profile: PerformanceProfile::Balanced,
            widgets: vec![
                "clock".to_owned(),
                "calendar".to_owned(),
                "notes".to_owned(),
                "weather".to_owned(),
            ],
            apps: vec!["figma".to_owned(), "krita".to_owned()],
            layout: "studio_canvas".to_owned(),
            builtin: true,
            launcher_style: None,
        },
    ]
}

#[must_use]
pub fn vault_store_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir().join(VAULT_FILENAME)
}

pub fn validate_profile_id(raw: &str) -> Result<String, CoreError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty()
        || normalized.len() > MAX_PROFILE_ID_LEN
        || normalized.contains("..")
        || !normalized
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(CoreError::Io {
            path: PathBuf::from(raw),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "invalid workspace profile id '{raw}': use [a-z0-9_-] (1..={MAX_PROFILE_ID_LEN})"
                ),
            ),
        });
    }
    Ok(normalized)
}

pub fn load_or_seed_vault(path: &Path) -> Result<WorkspaceVaultStore, CoreError> {
    if path.is_file() {
        let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let store: WorkspaceVaultStore =
            serde_json::from_str(&raw).map_err(aether_protocol::ProtocolError::from)?;
        return Ok(store);
    }
    let seeded = WorkspaceVaultStore::default();
    persist_vault(path, &seeded)?;
    Ok(seeded)
}

pub fn persist_vault(path: &Path, store: &WorkspaceVaultStore) -> Result<(), CoreError> {
    let bytes = serde_json::to_vec_pretty(store).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(path, &bytes)
}

pub fn save_workspace_profile(
    path: &Path,
    mut profile: WorkspaceProfile,
) -> Result<WorkspaceVaultStore, CoreError> {
    profile.id = validate_profile_id(&profile.id)?;
    if profile.name.trim().is_empty() {
        profile.name = profile.id.clone();
    }
    let mut store = load_or_seed_vault(path)?;
    if let Some(existing) = store.profiles.iter_mut().find(|p| p.id == profile.id) {
        *existing = profile;
    } else {
        store.profiles.push(profile);
    }
    store.profiles.sort_by(|a, b| a.id.cmp(&b.id));
    persist_vault(path, &store)?;
    Ok(store)
}

pub fn switch_workspace_profile(
    path: &Path,
    profile_id: &str,
) -> Result<WorkspaceProfile, CoreError> {
    let id = validate_profile_id(profile_id)?;
    let mut store = load_or_seed_vault(path)?;
    let Some(found) = store.profiles.iter().find(|p| p.id == id).cloned() else {
        return Err(CoreError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("workspace profile '{id}' not found"),
            ),
        });
    };
    store.active_profile_id = Some(id);
    persist_vault(path, &store)?;
    Ok(found)
}

pub fn delete_workspace_profile(
    path: &Path,
    profile_id: &str,
) -> Result<WorkspaceVaultStore, CoreError> {
    let id = validate_profile_id(profile_id)?;
    let mut store = load_or_seed_vault(path)?;
    let prev_len = store.profiles.len();
    store.profiles.retain(|p| p.id != id);
    if store.profiles.len() == prev_len {
        return Err(CoreError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("workspace profile '{id}' not found"),
            ),
        });
    }
    if store.active_profile_id.as_deref() == Some(id.as_str()) {
        store.active_profile_id = None;
    }
    persist_vault(path, &store)?;
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_three_presets_and_handles_atomic_save_switch_delete_cycle()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let vault_path = tmp.path().join(VAULT_FILENAME);

        let seeded = load_or_seed_vault(&vault_path)?;
        assert!(vault_path.is_file());
        assert_eq!(seeded.profiles.len(), 3);
        assert!(seeded.profiles.iter().any(|p| p.id == "rust-dev"));
        assert!(seeded.profiles.iter().any(|p| p.id == "gaming"));
        assert!(seeded.profiles.iter().any(|p| p.id == "diseno"));

        let custom = WorkspaceProfile {
            id: "focus-writing".to_owned(),
            name: "Focus Writing".to_owned(),
            theme_id: "e-ink-paper".to_owned(),
            performance_profile: PerformanceProfile::PowerSaver,
            widgets: vec!["clock".to_owned(), "notes".to_owned()],
            apps: vec!["obsidian".to_owned()],
            layout: "zen_single".to_owned(),
            builtin: false,
            launcher_style: None,
        };
        let after_save = save_workspace_profile(&vault_path, custom)?;
        assert_eq!(after_save.profiles.len(), 4);

        let active = switch_workspace_profile(&vault_path, "focus-writing")?;
        assert_eq!(active.theme_id, "e-ink-paper");
        let reloaded = load_or_seed_vault(&vault_path)?;
        assert_eq!(reloaded.active_profile_id.as_deref(), Some("focus-writing"));

        let after_del = delete_workspace_profile(&vault_path, "focus-writing")?;
        assert_eq!(after_del.profiles.len(), 3);
        assert_eq!(after_del.active_profile_id, None);
        assert!(delete_workspace_profile(&vault_path, "missing").is_err());
        Ok(())
    }

    #[test]
    fn rejects_invalid_profile_ids() {
        assert!(validate_profile_id("").is_err());
        assert!(validate_profile_id("../escape").is_err());
        assert!(validate_profile_id("bad/name").is_err());
        assert!(validate_profile_id("has space").is_err());
        assert_eq!(
            validate_profile_id("Rust-Dev_2").ok().as_deref(),
            Some("rust-dev_2")
        );
    }

    #[test]
    fn deserializes_legacy_profile_without_launcher_style() -> Result<(), Box<dyn std::error::Error>>
    {
        let legacy = serde_json::json!({
            "id": "legacy",
            "name": "Legacy",
            "theme_id": "evergreen",
            "layout": "tiling"
        });
        let profile: WorkspaceProfile = serde_json::from_value(legacy)?;
        assert_eq!(profile.launcher_style, None);
        Ok(())
    }
}
