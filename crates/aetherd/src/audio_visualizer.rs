use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex as StdMutex, MutexGuard};
use std::time::{Duration, Instant};

use aether_core::{
    AudioGateDirective, AudioGateInput, AudioReactivityGate, AudioReactivityState,
    DEFAULT_SILENCE_GRACE_MS, MAX_AUDIO_SPECTRUM_FPS, MIN_AUDIO_BROADCAST_INTERVAL_MS,
    compute_audio_energy_milli,
};
use aether_protocol::{AUDIO_SPECTRUM_BANDS, AudioSpectrumState, IpcEvent, IpcEventPayload};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing::{debug, info};

use crate::state::DaemonState;

pub const DEFAULT_STOP_HOLDOFF: Duration = Duration::from_millis(DEFAULT_SILENCE_GRACE_MS);
pub const DEFAULT_RESTART_COOLDOWN: Duration = Duration::from_secs(3);
const MIN_BROADCAST_INTERVAL: Duration = Duration::from_millis(MIN_AUDIO_BROADCAST_INTERVAL_MS);

type ReaderSpawner = Arc<dyn Fn(Arc<Mutex<DaemonState>>) -> JoinHandle<()> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioVisualizerTimings {
    pub stop_holdoff: Duration,
    pub restart_cooldown: Duration,
}

impl Default for AudioVisualizerTimings {
    fn default() -> Self {
        Self {
            stop_holdoff: DEFAULT_STOP_HOLDOFF,
            restart_cooldown: DEFAULT_RESTART_COOLDOWN,
        }
    }
}

struct VisualizerInner {
    gate: AudioReactivityGate,
    desired: AudioSpectrumState,
    state: AudioSpectrumState,
    active_task: Option<JoinHandle<()>>,
    pending_stop: Option<JoinHandle<()>>,
    pending_start: Option<JoinHandle<()>>,
    last_stopped_at: Option<Instant>,
}

impl VisualizerInner {
    const fn new(grace_ms: u64) -> Self {
        Self {
            gate: AudioReactivityGate::new(grace_ms),
            desired: AudioSpectrumState::Idle,
            state: AudioSpectrumState::Idle,
            active_task: None,
            pending_stop: None,
            pending_start: None,
            last_stopped_at: None,
        }
    }
}

pub struct AudioVisualizerController {
    inner: Arc<StdMutex<VisualizerInner>>,
    timings: AudioVisualizerTimings,
    spawner: ReaderSpawner,
}

impl Default for AudioVisualizerController {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioVisualizerController {
    #[must_use]
    pub fn new() -> Self {
        Self::with_spawner_and_timings(
            Arc::new(spawn_default_reader),
            AudioVisualizerTimings::default(),
        )
    }

    #[must_use]
    fn with_spawner_and_timings(spawner: ReaderSpawner, timings: AudioVisualizerTimings) -> Self {
        let grace_ms = u64::try_from(timings.stop_holdoff.as_millis()).unwrap_or(u64::MAX);
        Self {
            inner: Arc::new(StdMutex::new(VisualizerInner::new(grace_ms))),
            timings,
            spawner,
        }
    }

    pub async fn sync_gate(&mut self, input: AudioGateInput, daemon: Arc<Mutex<DaemonState>>) {
        let directive = {
            let mut guard = lock_inner(&self.inner);
            guard.gate.on_inputs(input)
        };
        match directive {
            AudioGateDirective::SpawnOrKeep => self.schedule_active(daemon),
            AudioGateDirective::ScheduleGrace { .. } => self.schedule_idle(daemon).await,
            AudioGateDirective::TeardownImmediate { emit_zero_frame } => {
                let should_emit = {
                    let mut guard = lock_inner(&self.inner);
                    guard.desired = AudioSpectrumState::Idle;
                    if let Some(handle) = guard.pending_start.take() {
                        handle.abort();
                    }
                    let stopped = stop_reader_now(&mut guard);
                    (emit_zero_frame || stopped) && guard.gate.should_emit_frame(true)
                };
                if should_emit {
                    emit_idle_event(&daemon).await;
                }
            }
            AudioGateDirective::RemainSilent => {
                let should_emit = {
                    let mut guard = lock_inner(&self.inner);
                    guard.desired = AudioSpectrumState::Idle;
                    if let Some(handle) = guard.pending_start.take() {
                        handle.abort();
                    }
                    let stopped = if guard.active_task.is_some() {
                        stop_reader_now(&mut guard)
                    } else {
                        false
                    };
                    stopped && guard.gate.should_emit_frame(true)
                };
                if should_emit {
                    emit_idle_event(&daemon).await;
                }
            }
        }
    }

    #[must_use]
    pub fn gate_state(&self) -> AudioReactivityState {
        lock_inner(&self.inner).gate.state()
    }

    pub async fn sync_state(
        &mut self,
        desired: AudioSpectrumState,
        daemon: Arc<Mutex<DaemonState>>,
    ) {
        if matches!(desired, AudioSpectrumState::Idle) {
            self.schedule_idle(daemon).await;
        } else {
            self.schedule_active(daemon);
        }
    }

    async fn schedule_idle(&mut self, daemon: Arc<Mutex<DaemonState>>) {
        let emit_idle = {
            let mut guard = lock_inner(&self.inner);
            guard.desired = AudioSpectrumState::Idle;
            if let Some(handle) = guard.pending_start.take() {
                handle.abort();
            }

            let reader_running = guard
                .active_task
                .as_ref()
                .is_some_and(|handle| !handle.is_finished());

            if !reader_running {
                guard.active_task = None;
                if let Some(handle) = guard.pending_stop.take() {
                    handle.abort();
                }
                let was_active = !matches!(guard.state, AudioSpectrumState::Idle);
                guard.state = AudioSpectrumState::Idle;
                was_active && guard.gate.should_emit_frame(true)
            } else if self.timings.stop_holdoff.is_zero() {
                stop_reader_now(&mut guard) && guard.gate.should_emit_frame(true)
            } else {
                let already_stopping = guard
                    .pending_stop
                    .as_ref()
                    .is_some_and(|handle| !handle.is_finished());
                if !already_stopping {
                    let inner = Arc::clone(&self.inner);
                    let holdoff = self.timings.stop_holdoff;
                    let daemon_for_stop = Arc::clone(&daemon);
                    guard.pending_stop = Some(tokio::spawn(async move {
                        tokio::time::sleep(holdoff).await;
                        let should_emit = {
                            let mut inner_guard = lock_inner(&inner);
                            inner_guard.pending_stop = None;
                            if matches!(inner_guard.desired, AudioSpectrumState::Idle) {
                                let _ = inner_guard.gate.on_grace_elapsed();
                                let stopped = stop_reader_now(&mut inner_guard);
                                stopped && inner_guard.gate.should_emit_frame(true)
                            } else {
                                false
                            }
                        };
                        if should_emit {
                            emit_idle_event(&daemon_for_stop).await;
                        }
                    }));
                }
                false
            }
        };

        if emit_idle {
            emit_idle_event(&daemon).await;
        }
    }

    fn schedule_active(&mut self, daemon: Arc<Mutex<DaemonState>>) {
        let mut guard = lock_inner(&self.inner);
        guard.desired = AudioSpectrumState::Active;
        if let Some(handle) = guard.pending_stop.take() {
            handle.abort();
        }
        if guard
            .active_task
            .as_ref()
            .is_some_and(|handle| !handle.is_finished())
        {
            guard.state = AudioSpectrumState::Active;
            return;
        }
        if guard
            .pending_start
            .as_ref()
            .is_some_and(|handle| !handle.is_finished())
        {
            return;
        }

        let remaining_cooldown = guard
            .last_stopped_at
            .and_then(|stopped| self.timings.restart_cooldown.checked_sub(stopped.elapsed()))
            .unwrap_or(Duration::ZERO);

        if remaining_cooldown.is_zero() {
            guard.state = AudioSpectrumState::Active;
            let _ = guard.gate.should_emit_frame(false);
            guard.active_task = Some((self.spawner)(daemon));
            return;
        }

        let inner = Arc::clone(&self.inner);
        let spawner = Arc::clone(&self.spawner);
        guard.pending_start = Some(tokio::spawn(async move {
            tokio::time::sleep(remaining_cooldown).await;
            let mut inner_guard = lock_inner(&inner);
            inner_guard.pending_start = None;
            if !matches!(inner_guard.desired, AudioSpectrumState::Active) {
                return;
            }
            if inner_guard
                .active_task
                .as_ref()
                .is_some_and(|handle| !handle.is_finished())
            {
                inner_guard.state = AudioSpectrumState::Active;
                return;
            }
            inner_guard.state = AudioSpectrumState::Active;
            let _ = inner_guard.gate.should_emit_frame(false);
            inner_guard.active_task = Some((spawner)(daemon));
        }));
    }

    #[must_use]
    pub fn state(&self) -> AudioSpectrumState {
        lock_inner(&self.inner).state
    }
}

impl Drop for AudioVisualizerController {
    fn drop(&mut self) {
        let mut guard = lock_inner(&self.inner);
        if let Some(handle) = guard.pending_start.take() {
            handle.abort();
        }
        if let Some(handle) = guard.pending_stop.take() {
            handle.abort();
        }
        if let Some(handle) = guard.active_task.take() {
            handle.abort();
        }
    }
}

fn lock_inner(inner: &StdMutex<VisualizerInner>) -> MutexGuard<'_, VisualizerInner> {
    match inner.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn stop_reader_now(guard: &mut VisualizerInner) -> bool {
    if let Some(handle) = guard.pending_stop.take() {
        handle.abort();
    }
    if let Some(handle) = guard.active_task.take() {
        handle.abort();
        guard.last_stopped_at = Some(Instant::now());
        info!("stopped Zero-Idle audio spectrum reader");
    }
    let was_active = !matches!(guard.state, AudioSpectrumState::Idle);
    guard.state = AudioSpectrumState::Idle;
    was_active
}

async fn emit_idle_event(daemon: &Arc<Mutex<DaemonState>>) {
    let mut guard = daemon.lock().await;
    let event = IpcEvent::new(
        guard.state_revision(),
        IpcEventPayload::AudioSpectrumUpdated {
            bands: vec![0; AUDIO_SPECTRUM_BANDS],
            state: AudioSpectrumState::Idle,
            audio_energy_milli: 0,
            audio_reactive_active: false,
        },
    );
    guard.broadcast(&event);
}

fn spawn_default_reader(daemon: Arc<Mutex<DaemonState>>) -> JoinHandle<()> {
    tokio::spawn(async move {
        if run_cava_stream(&daemon).await {
            return;
        }
        run_pw_cat_fallback(&daemon).await;
    })
}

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
        "[general]\nframerate = {MAX_AUDIO_SPECTRUM_FPS}\nbars = {AUDIO_SPECTRUM_BANDS}\nsleep_timer = 1\n\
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
    let mut last_broadcast: Option<Instant> = None;
    while let Ok(Some(line)) = reader.next_line().await {
        if last_broadcast.is_some_and(|prev| prev.elapsed() < MIN_BROADCAST_INTERVAL) {
            continue;
        }
        last_broadcast = Some(Instant::now());
        let bands = parse_cava_ascii_frame(&line);
        let audio_energy_milli = compute_audio_energy_milli(&bands);
        let mut guard = daemon.lock().await;
        let event = IpcEvent::new(
            guard.state_revision(),
            IpcEventPayload::AudioSpectrumUpdated {
                bands,
                state: AudioSpectrumState::Active,
                audio_energy_milli,
                audio_reactive_active: true,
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
    let mut buf = [0u8; 1080];
    let mut last_broadcast: Option<Instant> = None;
    while stdout.read_exact(&mut buf).await.is_ok() {
        if last_broadcast.is_some_and(|prev| prev.elapsed() < MIN_BROADCAST_INTERVAL) {
            continue;
        }
        last_broadcast = Some(Instant::now());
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
        let audio_energy_milli = compute_audio_energy_milli(&bands);
        let mut guard = daemon.lock().await;
        let event = IpcEvent::new(
            guard.state_revision(),
            IpcEventPayload::AudioSpectrumUpdated {
                bands,
                state: AudioSpectrumState::Active,
                audio_energy_milli,
                audio_reactive_active: true,
            },
        );
        guard.broadcast(&event);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use aether_core::XdgPaths;
    use tempfile::tempdir;

    use super::*;

    type TestDaemonFixture = (tempfile::TempDir, Arc<Mutex<DaemonState>>);

    fn build_test_daemon() -> Result<TestDaemonFixture, Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let daemon = DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;
        Ok((dir, Arc::new(Mutex::new(daemon))))
    }

    fn counting_spawner(spawns: Arc<AtomicUsize>) -> ReaderSpawner {
        Arc::new(move |_daemon| {
            spawns.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async {
                std::future::pending::<()>().await;
            })
        })
    }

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

    #[tokio::test]
    async fn rapid_idle_active_flapping_keeps_single_reader_without_restarting()
    -> Result<(), Box<dyn std::error::Error>> {
        let (_dir, daemon) = build_test_daemon()?;
        let spawns = Arc::new(AtomicUsize::new(0));
        let mut controller = AudioVisualizerController::with_spawner_and_timings(
            counting_spawner(Arc::clone(&spawns)),
            AudioVisualizerTimings {
                stop_holdoff: Duration::from_millis(80),
                restart_cooldown: Duration::from_millis(80),
            },
        );

        controller
            .sync_state(AudioSpectrumState::Active, Arc::clone(&daemon))
            .await;
        assert_eq!(spawns.load(Ordering::SeqCst), 1);
        assert_eq!(controller.state(), AudioSpectrumState::Active);

        for _ in 0..3 {
            controller
                .sync_state(AudioSpectrumState::Idle, Arc::clone(&daemon))
                .await;
            tokio::time::sleep(Duration::from_millis(20)).await;
            controller
                .sync_state(AudioSpectrumState::Active, Arc::clone(&daemon))
                .await;
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(spawns.load(Ordering::SeqCst), 1);
        assert_eq!(controller.state(), AudioSpectrumState::Active);
        Ok(())
    }

    #[tokio::test]
    async fn cleanly_stops_reader_after_holdoff_and_emits_idle_event()
    -> Result<(), Box<dyn std::error::Error>> {
        let (_dir, daemon) = build_test_daemon()?;
        let mut rx = {
            let mut guard = daemon.lock().await;
            guard.subscribe().1
        };
        let initial_rev = daemon.lock().await.state_revision();
        let spawns = Arc::new(AtomicUsize::new(0));
        let mut controller = AudioVisualizerController::with_spawner_and_timings(
            counting_spawner(Arc::clone(&spawns)),
            AudioVisualizerTimings {
                stop_holdoff: Duration::from_millis(50),
                restart_cooldown: Duration::from_millis(60),
            },
        );

        controller
            .sync_state(AudioSpectrumState::Active, Arc::clone(&daemon))
            .await;
        controller
            .sync_state(AudioSpectrumState::Idle, Arc::clone(&daemon))
            .await;
        assert_eq!(controller.state(), AudioSpectrumState::Active);

        let raw = tokio::time::timeout(Duration::from_millis(250), rx.recv())
            .await?
            .ok_or("expected idle spectrum event")?;
        let event: IpcEvent = serde_json::from_str(&raw)?;
        assert_eq!(controller.state(), AudioSpectrumState::Idle);
        assert_eq!(event.state_revision, initial_rev);
        assert_eq!(daemon.lock().await.state_revision(), initial_rev);
        assert!(matches!(
            event.payload,
            IpcEventPayload::AudioSpectrumUpdated {
                state: AudioSpectrumState::Idle,
                ..
            }
        ));
        Ok(())
    }

    #[tokio::test]
    async fn restart_cooldown_delays_respawn_and_cancels_if_returned_to_idle()
    -> Result<(), Box<dyn std::error::Error>> {
        let (_dir, daemon) = build_test_daemon()?;
        let spawns = Arc::new(AtomicUsize::new(0));
        let mut controller = AudioVisualizerController::with_spawner_and_timings(
            counting_spawner(Arc::clone(&spawns)),
            AudioVisualizerTimings {
                stop_holdoff: Duration::from_millis(30),
                restart_cooldown: Duration::from_millis(90),
            },
        );

        controller
            .sync_state(AudioSpectrumState::Active, Arc::clone(&daemon))
            .await;
        controller
            .sync_state(AudioSpectrumState::Idle, Arc::clone(&daemon))
            .await;
        tokio::time::sleep(Duration::from_millis(55)).await;
        assert_eq!(controller.state(), AudioSpectrumState::Idle);

        controller
            .sync_state(AudioSpectrumState::Active, Arc::clone(&daemon))
            .await;
        assert_eq!(spawns.load(Ordering::SeqCst), 1);

        tokio::time::sleep(Duration::from_millis(25)).await;
        controller
            .sync_state(AudioSpectrumState::Idle, Arc::clone(&daemon))
            .await;
        tokio::time::sleep(Duration::from_millis(90)).await;

        assert_eq!(spawns.load(Ordering::SeqCst), 1);
        assert_eq!(controller.state(), AudioSpectrumState::Idle);
        Ok(())
    }

    #[tokio::test]
    async fn restart_after_cooldown_spawns_new_reader_cleanly()
    -> Result<(), Box<dyn std::error::Error>> {
        let (_dir, daemon) = build_test_daemon()?;
        let spawns = Arc::new(AtomicUsize::new(0));
        let mut controller = AudioVisualizerController::with_spawner_and_timings(
            counting_spawner(Arc::clone(&spawns)),
            AudioVisualizerTimings {
                stop_holdoff: Duration::from_millis(30),
                restart_cooldown: Duration::from_millis(60),
            },
        );

        controller
            .sync_state(AudioSpectrumState::Active, Arc::clone(&daemon))
            .await;
        controller
            .sync_state(AudioSpectrumState::Idle, Arc::clone(&daemon))
            .await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(controller.state(), AudioSpectrumState::Idle);

        controller
            .sync_state(AudioSpectrumState::Active, Arc::clone(&daemon))
            .await;
        assert_eq!(spawns.load(Ordering::SeqCst), 1);

        tokio::time::sleep(Duration::from_millis(90)).await;
        assert_eq!(spawns.load(Ordering::SeqCst), 2);
        assert_eq!(controller.state(), AudioSpectrumState::Active);
        Ok(())
    }

    #[tokio::test]
    async fn sync_gate_handles_mpris_zen_focus_and_eco_immediate_kill()
    -> Result<(), Box<dyn std::error::Error>> {
        let (_dir, daemon) = build_test_daemon()?;
        let mut rx = {
            let mut guard = daemon.lock().await;
            guard.subscribe().1
        };
        let spawns = Arc::new(AtomicUsize::new(0));
        let mut controller = AudioVisualizerController::with_spawner_and_timings(
            counting_spawner(Arc::clone(&spawns)),
            AudioVisualizerTimings {
                stop_holdoff: Duration::from_millis(80),
                restart_cooldown: Duration::from_millis(20),
            },
        );

        controller
            .sync_gate(AudioGateInput::default(), Arc::clone(&daemon))
            .await;
        assert_eq!(spawns.load(Ordering::SeqCst), 0);
        assert_eq!(controller.gate_state(), AudioReactivityState::Silent);

        controller
            .sync_gate(
                AudioGateInput {
                    zen_focus_active: true,
                    ..AudioGateInput::default()
                },
                Arc::clone(&daemon),
            )
            .await;
        assert_eq!(spawns.load(Ordering::SeqCst), 1);
        assert_eq!(
            controller.gate_state(),
            AudioReactivityState::ActiveZenFocus
        );

        controller
            .sync_gate(
                AudioGateInput {
                    zen_focus_active: true,
                    eco_mode: true,
                    ..AudioGateInput::default()
                },
                Arc::clone(&daemon),
            )
            .await;
        assert_eq!(controller.gate_state(), AudioReactivityState::Silent);
        assert_eq!(controller.state(), AudioSpectrumState::Idle);
        let raw = tokio::time::timeout(Duration::from_millis(120), rx.recv())
            .await?
            .ok_or("expected immediate zero frame on eco mode")?;
        let event: IpcEvent = serde_json::from_str(&raw)?;
        assert!(matches!(
            event.payload,
            IpcEventPayload::AudioSpectrumUpdated {
                state: AudioSpectrumState::Idle,
                audio_energy_milli: 0,
                audio_reactive_active: false,
                ..
            }
        ));
        Ok(())
    }
}
