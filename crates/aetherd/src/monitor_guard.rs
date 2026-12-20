//! Automatic 15-second monitor profile confirmation and rollback supervisor.

use std::time::Duration;

use aether_core::{
    MONITOR_CONFIRM_TIMEOUT, MonitorProfile, XdgPaths, apply_monitor_profile_atomic,
};
use tokio::sync::oneshot;
use tracing::{info, warn};

use crate::error::DaemonError;

/// Explicit user decision on a newly applied display layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorDecision {
    Confirm,
    Revert,
}

/// Final outcome after applying a display profile under the 15-second rollback guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorApplyOutcome {
    Confirmed,
    RevertedByTimeout,
    RevertedByUser,
}

/// Applies `profile` atomically and automatically reverts `monitors.conf` if no confirmation
/// arrives on `decision_rx` before `MONITOR_CONFIRM_TIMEOUT` (15 s).
pub async fn apply_monitor_profile_with_guard(
    xdg: &XdgPaths,
    profile: &MonitorProfile,
    decision_rx: oneshot::Receiver<MonitorDecision>,
) -> Result<MonitorApplyOutcome, DaemonError> {
    apply_monitor_profile_with_timeout(xdg, profile, decision_rx, MONITOR_CONFIRM_TIMEOUT).await
}

/// Applies `profile` atomically with an injectable confirmation deadline (for fast deterministic tests).
pub async fn apply_monitor_profile_with_timeout(
    xdg: &XdgPaths,
    profile: &MonitorProfile,
    decision_rx: oneshot::Receiver<MonitorDecision>,
    timeout: Duration,
) -> Result<MonitorApplyOutcome, DaemonError> {
    let snapshot = apply_monitor_profile_atomic(xdg, profile)?;

    match tokio::time::timeout(timeout, decision_rx).await {
        Ok(Ok(MonitorDecision::Confirm)) => {
            info!(
                path = %snapshot.target_path().display(),
                "monitor profile confirmed by user"
            );
            Ok(MonitorApplyOutcome::Confirmed)
        }
        Ok(Ok(MonitorDecision::Revert)) => {
            snapshot.revert()?;
            info!("monitor profile reverted by user request");
            Ok(MonitorApplyOutcome::RevertedByUser)
        }
        Ok(Err(_)) | Err(_) => {
            snapshot.revert()?;
            warn!(
                timeout_ms = timeout.as_millis(),
                "monitor profile unconfirmed before deadline; reverted atomically"
            );
            Ok(MonitorApplyOutcome::RevertedByTimeout)
        }
    }
}
