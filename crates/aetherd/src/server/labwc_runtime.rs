use std::path::PathBuf;
use std::time::Duration;

use tokio::process::Command;
use tokio::time::timeout;

use crate::error::DaemonError;

const LABWC_RECONFIGURE_TIMEOUT: Duration = Duration::from_secs(2);

pub(super) async fn trigger_labwc_reconfigure() -> Result<(), DaemonError> {
    let mut cmd = Command::new("labwc");
    cmd.arg("--reconfigure").kill_on_drop(true);
    let status = timeout(LABWC_RECONFIGURE_TIMEOUT, cmd.status())
        .await
        .map_err(|_| DaemonError::Io {
            path: PathBuf::from("labwc"),
            source: std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "labwc --reconfigure timed out",
            ),
        })?
        .map_err(|source| DaemonError::Io {
            path: PathBuf::from("labwc"),
            source,
        })?;
    if !status.success() {
        return Err(DaemonError::Io {
            path: PathBuf::from("labwc"),
            source: std::io::Error::other(format!("labwc --reconfigure exited {status}")),
        });
    }
    Ok(())
}
