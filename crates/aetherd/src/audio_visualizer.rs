//! Strictly Zero-Idle audio spectrum controller for the desktop audio visualizer widget.
//!
//! Spawns `cava` in raw ASCII stdout mode (or degrades to `pw-cat` monitor PCM energy bands)
//! ONLY when MPRIS is actively playing, the visualizer widget is enabled, and desktop widgets
//! are in `Active` runtime state. Stops the subprocess immediately on pause, Eco Mode,
//! Surgical Game Mode, or fullscreen occlusion (`0%` CPU, `0` background processes).

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;

use aether_protocol::{AUDIO_SPECTRUM_BANDS, AudioSpectrumState, IpcEvent, IpcEventPayload};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing::{debug, info};

use crate::state::DaemonState;

/// Manages the lifecycle of the optional audio spectrum reader subprocess.
#[derive(Default)]
pub struct AudioVisualizerController {
    active_task: Option<JoinHandle<()>>,
    state: AudioSpectrumState,
}

impl AudioVisualizerController {
    /// Creates an idle audio visualizer controller with zero spawned processes.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active_task: None,
            state: AudioSpectrumState::Idle,
        }
    }

    /// Synchronizes the running subprocess with the requested `AudioSpectrumState`.
    /// When `desired` is `Idle`, kills the reader task immediately and emits a single zeroed frame.
    pub async fn sync_state(
        &mut self,
        desired: AudioSpectrumState,
        daemon: Arc<Mutex<DaemonState>>,
    ) {
        if matches!(desired, AudioSpectrumState::Idle) {
            if let Some(handle) = self.active_task.take() {
                handle.abort();
                info!("stopped Zero-Idle audio spectrum reader");
            }
            if !matches!(self.state, AudioSpectrumState::Idle) {
                self.state = AudioSpectrumState::Idle;
                let mut guard = daemon.lock().await;
                let event = IpcEvent::new(
                    guard.state_revision(),
                    IpcEventPayload::AudioSpectrumUpdated {
                        bands: vec![0; AUDIO_SPECTRUM_BANDS],
                        state: AudioSpectrumState::Idle,
                    },
                );
                guard.broadcast(&event);
            }
            return;
        }

        if let Some(handle) = &self.active_task
            && !handle.is_finished()
        {
            self.state = AudioSpectrumState::Active;
            return;
        }

        self.state = AudioSpectrumState::Active;
        let handle = tokio::spawn(async move {
            if run_cava_stream(&daemon).await {
                return;
            }
            run_pw_cat_fallback(&daemon).await;
        });
        self.active_task = Some(handle);
    }

    /// Returns the current controller state.
    #[must_use]
    pub const fn state(&self) -> AudioSpectrumState {
        self.state
    }
}

impl Drop for AudioVisualizerController {
    fn drop(&mut self) {
        if let Some(handle) = self.active_task.take() {
            handle.abort();
        }
    }
}

/// Parses one semicolon-separated `cava` ASCII raw frame into `AUDIO_SPECTRUM_BANDS` clamped `0..=100`.
#[must_use]
pub fn parse_cava_ascii_frame(line: &str) -> Vec<u8> {
    let mut bands = Vec::with_capacity(AUDIO_SPECTRUM_BANDS);
    for token in line.trim().split(';') {
        if token.is_empty() {
            continue;
        }
        if let Ok(value) = token.parse::<u16>() {
            let clamped = u8::try_from(value.min(100)).unwrap_or(100);
            bands.push(clamped);
            if bands.len() == AUDIO_SPECTRUM_BANDS {
                break;
            }
        }
    }
    bands.resize(AUDIO_SPECTRUM_BANDS, 0);
    bands
}

fn build_cava_config_path() -> PathBuf {
    let base = std::env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("aether");
    let _ = fs::create_dir_all(&base);
    base.join("cava-visualizer.conf")
}

async fn run_cava_stream(daemon: &Arc<Mutex<DaemonState>>) -> bool {
    let config_path = build_cava_config_path();
    let config_body = format!(
        "[general]\nframerate = 30\nbars = {AUDIO_SPECTRUM_BANDS}\nsleep_timer = 1\n\
         [output]\nmethod = raw\nraw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = 100\n\
         [smoothing]\nintegral = 62\nmonstercat = 1\ngravity = 115\n"
    );
    if fs::write(&config_path, config_body).is_err() {
        return false;
    }

    let Ok(mut child) = Command::new("cava")
        .arg("-p")
        .arg(&config_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    else {
        debug!("cava not available; trying pw-cat fallback");
        return false;
    };

    let Some(stdout) = child.stdout.take() else {
        return false;
    };

    info!("started Zero-Idle cava audio spectrum reader");
    let mut reader = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        let bands = parse_cava_ascii_frame(&line);
        let mut guard = daemon.lock().await;
        let event = IpcEvent::new(
            guard.state_revision(),
            IpcEventPayload::AudioSpectrumUpdated {
                bands,
                state: AudioSpectrumState::Active,
            },
        );
        guard.broadcast(&event);
    }
    true
}

async fn run_pw_cat_fallback(daemon: &Arc<Mutex<DaemonState>>) {
    let Ok(mut child) = Command::new("pw-cat")
        .args([
            "--record",
            "--rate",
            "16000",
            "--channels",
            "1",
            "--format",
            "s16",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    else {
        debug!("pw-cat unavailable; audio visualizer remains idle");
        return;
    };

    let Some(mut stdout) = child.stdout.take() else {
        return;
    };

    info!("started Zero-Idle pw-cat audio spectrum fallback");
    // 540 samples (~33 ms at 16 kHz) = 1080 bytes -> 18 bands of 30 samples each.
    let mut buf = [0u8; 1080];
    while stdout.read_exact(&mut buf).await.is_ok() {
        let mut bands = Vec::with_capacity(AUDIO_SPECTRUM_BANDS);
        let chunk_bytes = buf.len() / AUDIO_SPECTRUM_BANDS;
        for chunk in buf.chunks_exact(chunk_bytes) {
            let mut sum_abs: u64 = 0;
            let mut count: u64 = 0;
            for pair in chunk.chunks_exact(2) {
                let sample = i16::from_le_bytes([pair[0], pair[1]]);
                sum_abs = sum_abs.saturating_add(u64::from(sample.unsigned_abs()));
                count = count.saturating_add(1);
            }
            let avg = sum_abs.checked_div(count).unwrap_or(0);
            let scaled = (avg.saturating_mul(100) / 6000).min(100);
            bands.push(u8::try_from(scaled).unwrap_or(100));
        }
        let mut guard = daemon.lock().await;
        let event = IpcEvent::new(
            guard.state_revision(),
            IpcEventPayload::AudioSpectrumUpdated {
                bands,
                state: AudioSpectrumState::Active,
            },
        );
        guard.broadcast(&event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_clamps_cava_ascii_frame_to_18_bands() {
        let raw = "0;15;42;120;88;64;50;30;20;10;5;0;99;101;77;33;22;11;";
        let parsed = parse_cava_ascii_frame(raw);
        assert_eq!(
            parsed,
            vec![
                0, 15, 42, 100, 88, 64, 50, 30, 20, 10, 5, 0, 99, 100, 77, 33, 22, 11
            ]
        );
    }
}
