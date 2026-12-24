use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{XdgPaths, write_atomic_with_mode};
use aether_protocol::{GamingBaselineSnapshot, GamingProfileRule};

use crate::error::DaemonError;

pub(crate) fn gaming_profiles_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir()
        .parent()
        .unwrap_or_else(|| xdg.state_generated_dir())
        .join("gaming_profiles.json")
}

pub(crate) fn gaming_lock_recovery_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir()
        .parent()
        .unwrap_or_else(|| xdg.state_generated_dir())
        .join("gaming_lock_recovery.json")
}

pub(crate) fn save_gaming_profiles(
    path: &Path,
    profiles: &[GamingProfileRule],
) -> Result<(), DaemonError> {
    let encoded =
        serde_json::to_vec_pretty(profiles).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic_with_mode(path, &encoded, 0o600)?;
    Ok(())
}

pub(crate) fn save_gaming_recovery_marker(
    path: &Path,
    baseline: &GamingBaselineSnapshot,
) -> Result<(), DaemonError> {
    let encoded =
        serde_json::to_vec_pretty(baseline).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic_with_mode(path, &encoded, 0o600)?;
    Ok(())
}

pub(crate) fn load_gaming_recovery_marker(path: &Path) -> Option<GamingBaselineSnapshot> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<GamingBaselineSnapshot>(&raw).ok()
}

pub(crate) fn clear_gaming_recovery_marker(path: &Path) {
    let _ = fs::remove_file(path);
}
