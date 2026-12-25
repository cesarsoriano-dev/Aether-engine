use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aether_core::{
    DEFAULT_VAAPI_RENDER_NODE, GpuEncoderKind, RecorderBackend, build_live_wallpaper_webp_args,
    build_recorder_launch_plan, select_gpu_encoder, select_recorder_backend,
    validate_live_wallpaper_size,
};
use aether_protocol::{IpcEvent, IpcEventPayload, RecorderStatusPayload};
use rustix::process::{Pid, Signal, kill_process};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex as AsyncMutex, watch};
use tokio::time::timeout;
use tracing::{debug, warn};

use crate::state::DaemonState;

const RECORDER_STOP_GRACE_SECS: u64 = 3;
const FFMPEG_CONVERT_TIMEOUT_SECS: u64 = 90;

struct ActiveRecorderSlot {
    stop_tx: watch::Sender<bool>,
    status: RecorderStatusPayload,
}

struct RecorderMonitorJob {
    coordinator: RecorderCoordinator,
    state: Arc<AsyncMutex<DaemonState>>,
    child: Child,
    stop_rx: watch::Receiver<bool>,
    recorded_path: PathBuf,
    max_secs: u32,
    export_live_wallpaper: bool,
    template: RecorderStatusPayload,
}

#[derive(Clone, Default)]
pub struct RecorderCoordinator {
    slot: Arc<Mutex<Option<ActiveRecorderSlot>>>,
    last_status: Arc<Mutex<RecorderStatusPayload>>,
}

impl RecorderCoordinator {
    #[must_use]
    pub fn new() -> Self {
        let backend = detect_host_recorder_backend();
        let encoder = detect_host_gpu_encoder();
        let initial = RecorderStatusPayload {
            active: false,
            backend: backend.as_str().to_owned(),
            encoder: encoder.as_str().to_owned(),
            target: "screen".to_owned(),
            max_duration_secs: aether_core::RECORDER_DEFAULT_DURATION_SECS,
            output_path: None,
            live_wallpaper_webp: None,
            note: None,
        };
        Self {
            slot: Arc::new(Mutex::new(None)),
            last_status: Arc::new(Mutex::new(initial)),
        }
    }

    #[must_use]
    pub fn status(&self) -> RecorderStatusPayload {
        if let Some(active) = self
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            return active.status.clone();
        }
        self.last_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn stop(&self) -> RecorderStatusPayload {
        let stopped_tx = self
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map(|s| s.stop_tx.clone());
        if let Some(tx) = stopped_tx {
            let _ = tx.send(true);
        }
        let mut status = self.status();
        status.active = false;
        status.note = Some("stop_requested".to_owned());
        status
    }

    pub fn start(
        &self,
        state: Arc<AsyncMutex<DaemonState>>,
        output_dir: &Path,
        target: &str,
        geometry: Option<&str>,
        max_duration_secs: u32,
        export_live_wallpaper: bool,
    ) -> RecorderStatusPayload {
        if let Some(active) = self
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            return active.status.clone();
        }

        let backend = detect_host_recorder_backend();
        let encoder = detect_host_gpu_encoder();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = fs::create_dir_all(output_dir);
        let output_path = output_dir.join(format!("aether-recording-{ts}.mp4"));

        let plan = match build_recorder_launch_plan(
            backend,
            encoder,
            target,
            geometry,
            output_path,
            max_duration_secs,
        ) {
            Ok(plan) => plan,
            Err(err) => {
                return self.record_degraded_status(
                    backend,
                    encoder,
                    target.to_owned(),
                    max_duration_secs,
                    err.to_string(),
                );
            }
        };

        let mut cmd = Command::new(&plan.program);
        cmd.args(&plan.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        let child = match cmd.spawn() {
            Ok(child) => child,
            Err(err) => {
                return self.record_degraded_status(
                    backend,
                    encoder,
                    plan.target,
                    plan.max_duration_secs,
                    format!("recorder spawn failed: {err}"),
                );
            }
        };

        let (stop_tx, stop_rx) = watch::channel(false);
        let active_status = RecorderStatusPayload {
            active: true,
            backend: plan.backend.as_str().to_owned(),
            encoder: plan.encoder.as_str().to_owned(),
            target: plan.target,
            max_duration_secs: plan.max_duration_secs,
            output_path: Some(plan.output_path.display().to_string()),
            live_wallpaper_webp: None,
            note: None,
        };
        *self
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(ActiveRecorderSlot {
            stop_tx,
            status: active_status.clone(),
        });
        *self
            .last_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = active_status.clone();

        let job = RecorderMonitorJob {
            coordinator: self.clone(),
            state,
            child,
            stop_rx,
            recorded_path: plan.output_path,
            max_secs: plan.max_duration_secs,
            export_live_wallpaper,
            template: active_status.clone(),
        };
        tokio::spawn(monitor_recorder_process(job));
        active_status
    }

    fn record_degraded_status(
        &self,
        backend: RecorderBackend,
        encoder: GpuEncoderKind,
        target: String,
        max_duration_secs: u32,
        note: String,
    ) -> RecorderStatusPayload {
        let degraded = RecorderStatusPayload {
            active: false,
            backend: backend.as_str().to_owned(),
            encoder: encoder.as_str().to_owned(),
            target,
            max_duration_secs,
            output_path: None,
            live_wallpaper_webp: None,
            note: Some(note),
        };
        *self
            .last_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = degraded.clone();
        degraded
    }
}

async fn monitor_recorder_process(mut job: RecorderMonitorJob) {
    let deadline = tokio::time::sleep(Duration::from_secs(u64::from(job.max_secs)));
    tokio::pin!(deadline);
    let mut stop_reason = "completed";

    tokio::select! {
        _ = &mut deadline => {
            stop_reason = "max_duration_reached";
            terminate_recorder_cleanly(&mut job.child).await;
        }
        changed = job.stop_rx.changed() => {
            if changed.is_ok() {
                stop_reason = "stopped_by_user";
                terminate_recorder_cleanly(&mut job.child).await;
            }
        }
        _ = job.child.wait() => {}
    }

    let mut live_webp: Option<String> = None;
    let mut note = Some(stop_reason.to_owned());
    if job.export_live_wallpaper && job.recorded_path.is_file() {
        match convert_recording_to_live_webp(&job.recorded_path).await {
            Ok(webp_path) => {
                live_webp = Some(webp_path.display().to_string());
            }
            Err(err) => {
                warn!(error = %err, "live wallpaper WebP conversion degraded");
                note = Some(format!("{stop_reason}; live_webp_error={err}"));
            }
        }
    }

    let final_status = RecorderStatusPayload {
        active: false,
        backend: job.template.backend,
        encoder: job.template.encoder,
        target: job.template.target,
        max_duration_secs: job.template.max_duration_secs,
        output_path: job.template.output_path,
        live_wallpaper_webp: live_webp,
        note,
    };

    *job.coordinator
        .slot
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    *job.coordinator
        .last_status
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = final_status.clone();

    let mut guard = job.state.lock().await;
    let event = IpcEvent::new(
        guard.state_revision(),
        IpcEventPayload::RecorderStatusChanged {
            status: final_status,
        },
    );
    guard.broadcast(&event);
}

async fn terminate_recorder_cleanly(child: &mut Child) {
    if let Some(raw_pid) = child.id()
        && let Ok(pid_i32) = i32::try_from(raw_pid)
        && let Some(pid) = Pid::from_raw(pid_i32)
    {
        let _ = kill_process(pid, Signal::INT);
    }
    if timeout(Duration::from_secs(RECORDER_STOP_GRACE_SECS), child.wait())
        .await
        .is_ok()
    {
        return;
    }
    if let Some(raw_pid) = child.id()
        && let Ok(pid_i32) = i32::try_from(raw_pid)
        && let Some(pid) = Pid::from_raw(pid_i32)
    {
        let _ = kill_process(pid, Signal::TERM);
    }
    if timeout(Duration::from_secs(1), child.wait()).await.is_err() {
        let _ = child.kill().await;
    }
}

async fn convert_recording_to_live_webp(input_video: &Path) -> Result<PathBuf, String> {
    if !binary_in_path("ffmpeg") {
        return Err("ffmpeg_unavailable".to_owned());
    }
    let final_webp = input_video.with_extension("webp");
    let tmp_webp = input_video.with_extension("tmp.webp");
    let args = build_live_wallpaper_webp_args(input_video, &tmp_webp, 24, 1920);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|e| format!("ffmpeg spawn: {e}"))?;
    let status = timeout(
        Duration::from_secs(FFMPEG_CONVERT_TIMEOUT_SECS),
        child.wait(),
    )
    .await
    .map_err(|_| "ffmpeg_timeout".to_owned())?
    .map_err(|e| format!("ffmpeg wait: {e}"))?;
    if !status.success() {
        let _ = fs::remove_file(&tmp_webp);
        return Err(format!("ffmpeg exit {status}"));
    }
    if let Err(err) = validate_live_wallpaper_size(&tmp_webp) {
        let _ = fs::remove_file(&tmp_webp);
        return Err(err.to_string());
    }
    fs::rename(&tmp_webp, &final_webp).map_err(|e| format!("atomic webp rename: {e}"))?;
    debug!(path = %final_webp.display(), "exported live wallpaper WebP");
    Ok(final_webp)
}

fn binary_in_path(binary: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|dir| dir.join(binary).is_file())
}

#[must_use]
pub fn detect_host_recorder_backend() -> RecorderBackend {
    select_recorder_backend(
        binary_in_path("gpu-screen-recorder"),
        binary_in_path("wf-recorder"),
    )
}

#[must_use]
pub fn detect_host_gpu_encoder() -> GpuEncoderKind {
    select_gpu_encoder(
        Path::new("/dev/nvidia0").exists(),
        Path::new(DEFAULT_VAAPI_RENDER_NODE).exists(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinator_initializes_idle_and_stop_is_idempotent() {
        let coord = RecorderCoordinator::new();
        let initial = coord.status();
        assert!(!initial.active);
        let stopped = coord.stop();
        assert!(!stopped.active);
    }
}
