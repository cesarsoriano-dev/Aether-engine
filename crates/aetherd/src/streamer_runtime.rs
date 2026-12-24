use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{XdgPaths, write_atomic_with_mode};
use aether_protocol::StreamerModeBaseline;

use crate::error::DaemonError;

pub(crate) fn streamer_baseline_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir()
        .parent()
        .unwrap_or_else(|| xdg.state_generated_dir())
        .join("streamer_mode_baseline.json")
}

pub(crate) fn save_streamer_baseline(
    path: &Path,
    baseline: StreamerModeBaseline,
) -> Result<(), DaemonError> {
    let encoded =
        serde_json::to_vec_pretty(&baseline).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic_with_mode(path, &encoded, 0o600)?;
    Ok(())
}

pub(crate) fn load_streamer_baseline(path: &Path) -> Option<StreamerModeBaseline> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<StreamerModeBaseline>(&raw).ok()
}

pub(crate) fn clear_streamer_baseline(path: &Path) {
    let _ = fs::remove_file(path);
}
