pub mod auth_parallel;
pub mod payload;
pub mod proximity;
pub mod security;
pub mod x11_lock;

use std::env;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::process::{Child, Command};
use tokio::sync::Notify;
use tracing::{error, info, warn};

use crate::error::DaemonError;

pub use auth_parallel::{
    AuthCancelSignal, AuthFactorProvider, AuthOutcome, BIOMETRIC_AUTH_TIMEOUT,
    BIOMETRIC_PROBE_TIMEOUT, ParallelAuthError, ParallelAuthResult, detect_auth_factors_state,
    fido2_token_list_has_device, fprintd_list_has_enrolled_fingers, probe_fido2_available,
    probe_fprintd_available, run_parallel_auth,
};
pub use payload::{
    LOCKSCREEN_STATE_FILENAME, build_public_lockscreen_payload, lockscreen_state_path,
    remove_lockscreen_payload, write_lockscreen_payload_atomic,
};
pub use proximity::{
    DEFAULT_USB_SYSFS_ROOT, GraceWindowTracker, PROXIMITY_PROBE_TIMEOUT, ProximityLockAction,
    ProximityPresenceProbe, SystemProximityProbe, evaluate_grace_unlock_with_secret_cleanup,
    evaluate_proximity_transition, is_valid_bt_mac, parse_bluetoothctl_connected,
    probe_bluetooth_connected, usb_sysfs_contains_device,
};
pub use security::{AuthBackoffGuard, BACKOFF_SCHEDULE_SECS, PamSecretBuffer};
pub use x11_lock::{
    I3LOCK_COLOR_BIN, I3LockColorPalette, I3LockColorPlan, LockscreenBackendKind, X11LockOutcome,
    X11LockOutcomeKind, X11LockRunner, activate_x11_lockscreen, activate_x11_lockscreen_default,
    build_i3lock_color_plan, sanitize_i3lock_hex, select_lockscreen_backend_kind,
};

pub const LOCKSCREEN_WATCHDOG_TIMEOUT: Duration = Duration::from_millis(500);
pub const LOCKSCREEN_COLD_START_WATCHDOG: Duration = Duration::from_millis(1_800);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockscreenMode {
    PrimaryQml,
    FailSafeMinimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockscreenLaunchOutcome {
    pub mode: LockscreenMode,
    pub elapsed: Duration,
}

pub type SpawnFuture<'a> = Pin<Box<dyn Future<Output = Result<(), DaemonError>> + Send + 'a>>;

pub trait LockscreenSpawner: Send + Sync {
    fn launch_primary(&self) -> SpawnFuture<'_>;

    fn launch_failsafe(&self) -> SpawnFuture<'_>;
}

pub struct LockscreenSupervisor<S: LockscreenSpawner> {
    spawner: S,
    watchdog_timeout: Duration,
}

impl<S: LockscreenSpawner> LockscreenSupervisor<S> {
    #[must_use]
    pub const fn new(spawner: S) -> Self {
        Self {
            spawner,
            watchdog_timeout: LOCKSCREEN_WATCHDOG_TIMEOUT,
        }
    }

    #[must_use]
    pub const fn with_timeout(spawner: S, watchdog_timeout: Duration) -> Self {
        Self {
            spawner,
            watchdog_timeout,
        }
    }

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

#[derive(Debug, Clone)]
pub struct QuickshellLockscreenSpawner {
    primary_qml: PathBuf,
    failsafe_qml: PathBuf,
    state_file: Option<PathBuf>,
    socket_path: Option<PathBuf>,
    ready_notify: Option<Arc<Notify>>,
}

impl QuickshellLockscreenSpawner {
    #[must_use]
    pub const fn new(primary_qml: PathBuf, failsafe_qml: PathBuf) -> Self {
        Self {
            primary_qml,
            failsafe_qml,
            state_file: None,
            socket_path: None,
            ready_notify: None,
        }
    }

    #[must_use]
    pub fn with_runtime(
        primary_qml: PathBuf,
        failsafe_qml: PathBuf,
        state_file: PathBuf,
        socket_path: PathBuf,
        ready_notify: Arc<Notify>,
    ) -> Self {
        Self {
            primary_qml,
            failsafe_qml,
            state_file: Some(state_file),
            socket_path: Some(socket_path),
            ready_notify: Some(ready_notify),
        }
    }

    async fn spawn_quickshell(
        qml_path: &PathBuf,
        state_file: Option<&PathBuf>,
        socket_path: Option<&PathBuf>,
        ready_notify: Option<&Arc<Notify>>,
    ) -> Result<(), DaemonError> {
        if !qml_path.exists() {
            return Err(DaemonError::Io {
                path: qml_path.clone(),
                source: std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "lockscreen QML entrypoint missing",
                ),
            });
        }

        let mut cmd = Command::new("quickshell");
        cmd.arg("-p").arg(qml_path);
        if let Some(path) = state_file {
            cmd.env("AETHER_LOCKSCREEN_STATE", path);
        }
        if let Some(path) = socket_path {
            cmd.env("AETHER_SOCKET", path);
        }
        if let Some(lang_dir) = resolve_i18n_lang_dir(qml_path) {
            cmd.env("AETHER_I18N_LANG_DIR", lang_dir);
        }

        if let Some(notify) = ready_notify {
            let notified = notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();

            let child = cmd.spawn().map_err(|source| DaemonError::Io {
                path: qml_path.clone(),
                source,
            })?;
            let mut guard = ChildKillGuard::new(child);

            tokio::select! {
                () = notified => {
                    guard.disarm();
                    return Ok(());
                }
                status_res = guard.wait() => {
                    let status = status_res.map_err(|source| DaemonError::Io {
                        path: qml_path.clone(),
                        source,
                    })?;
                    return Err(DaemonError::Io {
                        path: qml_path.clone(),
                        source: std::io::Error::other(format!("quickshell exited before ready: {status}")),
                    });
                }
            }
        }

        let mut child = cmd.spawn().map_err(|source| DaemonError::Io {
            path: qml_path.clone(),
            source,
        })?;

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

struct ChildKillGuard(Option<Child>);

impl ChildKillGuard {
    const fn new(child: Child) -> Self {
        Self(Some(child))
    }

    fn disarm(&mut self) {
        let _ = self.0.take();
    }

    async fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        match self.0.as_mut() {
            Some(child) => child.wait().await,
            None => Err(std::io::Error::other("child process already disarmed")),
        }
    }
}

impl Drop for ChildKillGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.start_kill();
        }
    }
}

impl LockscreenSpawner for QuickshellLockscreenSpawner {
    fn launch_primary(&self) -> SpawnFuture<'_> {
        Box::pin(async move {
            Self::spawn_quickshell(
                &self.primary_qml,
                self.state_file.as_ref(),
                self.socket_path.as_ref(),
                self.ready_notify.as_ref(),
            )
            .await
        })
    }

    fn launch_failsafe(&self) -> SpawnFuture<'_> {
        Box::pin(async move {
            Self::spawn_quickshell(
                &self.failsafe_qml,
                self.state_file.as_ref(),
                self.socket_path.as_ref(),
                None,
            )
            .await
        })
    }
}

#[must_use]
pub fn resolve_i18n_lang_dir(qml_path: &Path) -> Option<PathBuf> {
    let lockscreen_dir = qml_path.parent()?;
    let shell_dir = lockscreen_dir.parent()?;
    let lang_dir = shell_dir.join("bridge").join("i18n").join("lang");
    lang_dir.is_dir().then_some(lang_dir)
}

#[must_use]
pub fn resolve_lockscreen_qml_paths() -> (PathBuf, PathBuf) {
    let candidates = [
        env::var("AETHER_SHELL_DIR").ok().map(PathBuf::from),
        Some(PathBuf::from("/home/lesorius/aether-engine/shell")),
        Some(PathBuf::from("/usr/share/aether-engine/shell")),
        Some(PathBuf::from("shell")),
    ];

    for candidate in candidates.into_iter().flatten() {
        let primary = candidate.join("lockscreen").join("Lockscreen.qml");
        let failsafe = candidate.join("lockscreen").join("FailSafeLockscreen.qml");
        if primary.exists() || failsafe.exists() {
            return (primary, failsafe);
        }
    }

    (
        PathBuf::from("shell/lockscreen/Lockscreen.qml"),
        PathBuf::from("shell/lockscreen/FailSafeLockscreen.qml"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn collect_lockscreen_sources(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                collect_lockscreen_sources(&path, out)?;
            } else if matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("qml" | "js")
            ) {
                out.push(path);
            }
        }
        Ok(())
    }

    #[test]
    fn resolve_i18n_lang_dir_finds_workspace_lang_folder() {
        let primary =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shell/lockscreen/Lockscreen.qml");
        let resolved = resolve_i18n_lang_dir(&primary);
        assert!(resolved.is_some());
        if let Some(dir) = resolved {
            assert!(dir.join("es-419.json").is_file());
            assert!(dir.join("en.json").is_file());
        }
    }

    #[test]
    fn lockscreen_qml_sources_never_import_parent_directory_outside_vfs_root()
    -> Result<(), Box<dyn std::error::Error>> {
        let lockscreen_root =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shell/lockscreen");
        let mut sources = Vec::new();
        collect_lockscreen_sources(&lockscreen_root, &mut sources)?;
        assert!(!sources.is_empty());

        for path in sources {
            let content = fs::read_to_string(&path)?;
            for (idx, line) in content.lines().enumerate() {
                let trimmed = line.trim();
                assert!(
                    !trimmed.starts_with("import \"../")
                        && !trimmed.contains("Qt.resolvedUrl(\"../"),
                    "parent-escape QML reference in {}:{} breaks Quickshell VFS sandbox: {}",
                    path.display(),
                    idx + 1,
                    trimmed
                );
            }
        }
        Ok(())
    }
}
