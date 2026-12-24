use std::path::{Path, PathBuf};

use aether_core::{XdgPaths, write_atomic_with_mode};
use aether_protocol::MonitorProfileRule;

use crate::error::DaemonError;

pub(crate) fn monitor_profiles_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir()
        .parent()
        .unwrap_or_else(|| xdg.state_generated_dir())
        .join("monitor_profiles.json")
}

pub(crate) fn save_monitor_profiles(
    path: &Path,
    profiles: &[MonitorProfileRule],
) -> Result<(), DaemonError> {
    let encoded =
        serde_json::to_vec_pretty(profiles).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic_with_mode(path, &encoded, 0o600)?;
    Ok(())
}
