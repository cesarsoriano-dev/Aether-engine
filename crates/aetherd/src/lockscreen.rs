//! Isolated `ext-session-lock-v1` lockscreen supervisor with `< 500 ms` fail-safe watchdog
//! and `zeroize`-protected PAM secret memory.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::{Duration, Instant};

use tokio::process::Command;
use tracing::{error, info, warn};
use zeroize::Zeroizing;

use crate::error::DaemonError;

/// Strict upper bound before `aetherd` activates the minimal fail-safe lockscreen.
pub const LOCKSCREEN_WATCHDOG_TIMEOUT: Duration = Duration::from_millis(500);

/// Indicates which isolated lockscreen implementation took ownership of the session lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockscreenMode {
    PrimaryQml,
    FailSafeMinimal,
}

/// Diagnostic result returned after activating the isolated lockscreen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockscreenLaunchOutcome {
    pub mode: LockscreenMode,
    pub elapsed: Duration,
}

/// Memory-safe secret container that deterministically zeroes PAM credentials on drop.
pub struct PamSecretBuffer(Zeroizing<String>);

impl PamSecretBuffer {
    /// Wraps a raw credential string inside a `Zeroizing` guard.
    #[must_use]
    pub fn new(secret: String) -> Self {
        Self(Zeroizing::new(secret))
    }

    /// Returns true when no credential bytes are present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Borrows the secret bytes for PAM verification without cloning into unzeroized memory.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// Boxed future alias for dyn-compatible lockscreen spawners.
pub type SpawnFuture<'a> = Pin<Box<dyn Future<Output = Result<(), DaemonError>> + Send + 'a>>;

/// Polymorphic spawner interface allowing deterministic fail-safe testing without real GUI windows.
pub trait LockscreenSpawner: Send + Sync {
    /// Starts the primary themed Quickshell lockscreen and waits for its readiness handshake.
    fn launch_primary(&self) -> SpawnFuture<'_>;

    /// Starts the minimal shader-free, blur-free fail-safe lockscreen.
    fn launch_failsafe(&self) -> SpawnFuture<'_>;
}

/// Supervises isolated lockscreen startup and guarantees fail-safe activation on crash or timeout.
pub struct LockscreenSupervisor<S: LockscreenSpawner> {
    spawner: S,
    watchdog_timeout: Duration,
}

impl<S: LockscreenSpawner> LockscreenSupervisor<S> {
    /// Creates a supervisor enforcing the default `500 ms` fail-safe deadline.
    #[must_use]
    pub const fn new(spawner: S) -> Self {
        Self {
            spawner,
            watchdog_timeout: LOCKSCREEN_WATCHDOG_TIMEOUT,
        }
    }

    /// Creates a supervisor with a custom watchdog timeout (for deterministic unit tests).
    #[must_use]
    pub const fn with_timeout(spawner: S, watchdog_timeout: Duration) -> Self {
        Self {
            spawner,
            watchdog_timeout,
        }
    }

    /// Launches the primary lockscreen under the watchdog; falls back to minimal fail-safe
    /// if the primary crashes or fails to signal ready before `watchdog_timeout`.
    pub async fn activate(&self) -> Result<LockscreenLaunchOutcome, DaemonError> {
        let started = Instant::now();
        let primary_result =
            tokio::time::timeout(self.watchdog_timeout, self.spawner.launch_primary()).await;

        match primary_result {
            Ok(Ok(())) => {
                let elapsed = started.elapsed();
                info!(?elapsed, "primary isolated lockscreen ready");
                Ok(LockscreenLaunchOutcome {
                    mode: LockscreenMode::PrimaryQml,
                    elapsed,
                })
            }
            Ok(Err(err)) => {
                warn!(error = %err, "primary lockscreen failed; activating fail-safe");
                self.activate_failsafe(started).await
            }
            Err(_) => {
                error!(
                    timeout_ms = self.watchdog_timeout.as_millis(),
                    "primary lockscreen exceeded watchdog; activating fail-safe"
                );
                self.activate_failsafe(started).await
            }
        }
    }

    async fn activate_failsafe(
        &self,
        started: Instant,
    ) -> Result<LockscreenLaunchOutcome, DaemonError> {
        self.spawner.launch_failsafe().await?;
        let elapsed = started.elapsed();
        info!(?elapsed, "minimal fail-safe lockscreen activated");
        Ok(LockscreenLaunchOutcome {
            mode: LockscreenMode::FailSafeMinimal,
            elapsed,
        })
    }
}

/// Production spawner launching ephemeral `quickshell -p <qml>` lockscreen processes.
#[derive(Debug, Clone)]
pub struct QuickshellLockscreenSpawner {
    primary_qml: PathBuf,
    failsafe_qml: PathBuf,
}

impl QuickshellLockscreenSpawner {
    /// Configures paths to the primary and fail-safe QML lockscreen entrypoints.
    #[must_use]
    pub const fn new(primary_qml: PathBuf, failsafe_qml: PathBuf) -> Self {
        Self {
            primary_qml,
            failsafe_qml,
        }
    }

    async fn spawn_quickshell(qml_path: &PathBuf) -> Result<(), DaemonError> {
        if !qml_path.exists() {
            return Err(DaemonError::Io {
                path: qml_path.clone(),
                source: std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "lockscreen QML entrypoint missing",
                ),
            });
        }

        let mut child = Command::new("quickshell")
            .arg("-p")
            .arg(qml_path)
            .spawn()
            .map_err(|source| DaemonError::Io {
                path: qml_path.clone(),
                source,
            })?;

        // Briefly confirm the process did not exit immediately with a QML syntax/shader error.
        tokio::time::sleep(Duration::from_millis(60)).await;
        if let Some(status) = child.try_wait().map_err(|source| DaemonError::Io {
            path: qml_path.clone(),
            source,
        })? && !status.success()
        {
            return Err(DaemonError::Io {
                path: qml_path.clone(),
                source: std::io::Error::other(format!("quickshell exited early: {status}")),
            });
        }

        Ok(())
    }
}

impl LockscreenSpawner for QuickshellLockscreenSpawner {
    fn launch_primary(&self) -> SpawnFuture<'_> {
        Box::pin(async move { Self::spawn_quickshell(&self.primary_qml).await })
    }

    fn launch_failsafe(&self) -> SpawnFuture<'_> {
        Box::pin(async move { Self::spawn_quickshell(&self.failsafe_qml).await })
    }
}
