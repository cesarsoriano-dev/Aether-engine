use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aether_core::{
    DayPhaseEvaluation, SolarEvaluation, SolarScheduleConfig, duration_until_next_day_phase,
    duration_until_next_transition, evaluate_day_phase, evaluate_solar_schedule,
};
use aether_protocol::{DayPhase, ThemeMode};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tracing::info;

pub type SolarClockFn = Arc<dyn Fn() -> i64 + Send + Sync>;

#[must_use]
pub fn system_unix_clock() -> SolarClockFn {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    })
}

pub struct SolarSchedulerController {
    config_tx: watch::Sender<SolarScheduleConfig>,
    shutdown_tx: watch::Sender<bool>,
    task: Option<JoinHandle<()>>,
}

impl Default for SolarSchedulerController {
    fn default() -> Self {
        Self::new()
    }
}

impl SolarSchedulerController {
    #[must_use]
    pub fn new() -> Self {
        let (config_tx, _config_rx) = watch::channel(SolarScheduleConfig::default());
        let (shutdown_tx, _shutdown_rx) = watch::channel(false);
        Self {
            config_tx,
            shutdown_tx,
            task: None,
        }
    }

    pub fn update_config(&self, config: SolarScheduleConfig) {
        let _ = self.config_tx.send(config);
    }

    #[must_use]
    pub fn current_config(&self) -> SolarScheduleConfig {
        *self.config_tx.borrow()
    }

    pub fn start_with_handler<F, Fut>(&mut self, on_mode_change: F)
    where
        F: Fn(ThemeMode, SolarEvaluation) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.stop();
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        self.shutdown_tx = shutdown_tx;
        let config_rx = self.config_tx.subscribe();
        self.task = Some(spawn_solar_scheduler_with_clock(
            config_rx,
            shutdown_rx,
            system_unix_clock(),
            None,
            on_mode_change,
        ));
    }

    pub fn stop(&mut self) {
        let _ = self.shutdown_tx.send(true);
        if let Some(handle) = self.task.take() {
            handle.abort();
        }
    }
}

impl Drop for SolarSchedulerController {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn spawn_solar_scheduler<F, Fut>(
    config_rx: watch::Receiver<SolarScheduleConfig>,
    shutdown_rx: watch::Receiver<bool>,
    on_mode_change: F,
) -> JoinHandle<()>
where
    F: Fn(ThemeMode, SolarEvaluation) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    spawn_solar_scheduler_with_clock(
        config_rx,
        shutdown_rx,
        system_unix_clock(),
        None,
        on_mode_change,
    )
}

pub fn spawn_solar_scheduler_with_clock<F, Fut>(
    mut config_rx: watch::Receiver<SolarScheduleConfig>,
    mut shutdown_rx: watch::Receiver<bool>,
    clock: SolarClockFn,
    max_sleep_override: Option<Duration>,
    on_mode_change: F,
) -> JoinHandle<()>
where
    F: Fn(ThemeMode, SolarEvaluation) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        let mut last_applied_mode: Option<ThemeMode> = None;

        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            let config = *config_rx.borrow_and_update();
            if !config.enabled {
                last_applied_mode = None;
                tokio::select! {
                    changed = config_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                }
                continue;
            }

            let now_unix = (clock)();
            let eval = evaluate_solar_schedule(config, now_unix);
            if last_applied_mode != Some(eval.current_mode) {
                info!(
                    mode = ?eval.current_mode,
                    next_trigger_unix = eval.next_transition.trigger_unix,
                    "solar automation evaluated theme mode"
                );
                on_mode_change(eval.current_mode, eval).await;
                last_applied_mode = Some(eval.current_mode);
            }

            let raw_wait = duration_until_next_transition(eval, now_unix);
            let wait = max_sleep_override.map_or(raw_wait, |cap| raw_wait.min(cap));
            let deadline = Instant::now() + wait;

            tokio::select! {
                () = tokio::time::sleep_until(deadline) => {}
                changed = config_rx.changed() => {
                    if changed.is_err() {
                        break;
                    }
                }
                changed = shutdown_rx.changed() => {
                    if changed.is_err() || *shutdown_rx.borrow() {
                        break;
                    }
                }
            }
        }
    })
}

pub fn spawn_day_phase_scheduler<F, Fut>(
    config_rx: watch::Receiver<SolarScheduleConfig>,
    shutdown_rx: watch::Receiver<bool>,
    on_phase_change: F,
) -> JoinHandle<()>
where
    F: Fn(DayPhase, DayPhaseEvaluation) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    spawn_day_phase_scheduler_with_clock(
        config_rx,
        shutdown_rx,
        system_unix_clock(),
        None,
        on_phase_change,
    )
}

pub fn spawn_day_phase_scheduler_with_clock<F, Fut>(
    mut config_rx: watch::Receiver<SolarScheduleConfig>,
    mut shutdown_rx: watch::Receiver<bool>,
    clock: SolarClockFn,
    max_sleep_override: Option<Duration>,
    on_phase_change: F,
) -> JoinHandle<()>
where
    F: Fn(DayPhase, DayPhaseEvaluation) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        let mut last_applied_phase: Option<DayPhase> = None;

        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            let config = *config_rx.borrow_and_update();
            if !config.enabled {
                last_applied_phase = None;
                tokio::select! {
                    changed = config_rx.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                }
                continue;
            }

            let now_unix = (clock)();
            let eval = evaluate_day_phase(config, now_unix);
            if last_applied_phase != Some(eval.current_phase) {
                info!(
                    phase = eval.current_phase.as_str(),
                    next_trigger_unix = eval.next_transition.trigger_unix,
                    "solar day-phase evaluated dynamic wallpaper slot"
                );
                on_phase_change(eval.current_phase, eval).await;
                last_applied_phase = Some(eval.current_phase);
            }

            let raw_wait = duration_until_next_day_phase(eval, now_unix);
            let wait = max_sleep_override.map_or(raw_wait, |cap| raw_wait.min(cap));
            let deadline = Instant::now() + wait;

            tokio::select! {
                () = tokio::time::sleep_until(deadline) => {}
                changed = config_rx.changed() => {
                    if changed.is_err() {
                        break;
                    }
                }
                changed = shutdown_rx.changed() => {
                    if changed.is_err() || *shutdown_rx.borrow() {
                        break;
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

    use aether_core::SolarCoordinates;
    use tokio::sync::Mutex;

    use super::*;

    #[tokio::test]
    async fn disabled_solar_scheduler_parks_with_zero_invocations() {
        let (_cfg_tx, cfg_rx) = watch::channel(SolarScheduleConfig::default());
        let (stop_tx, stop_rx) = watch::channel(false);
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = Arc::clone(&calls);

        let handle = spawn_solar_scheduler_with_clock(
            cfg_rx,
            stop_rx,
            system_unix_clock(),
            None,
            move |_mode, _eval| {
                let c = Arc::clone(&calls_ref);
                async move {
                    c.fetch_add(1, Ordering::SeqCst);
                }
            },
        );

        tokio::time::sleep(Duration::from_millis(25)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        let _ = stop_tx.send(true);
        let _ = handle.await;
    }

    #[tokio::test]
    async fn enabled_solar_scheduler_wakes_at_sleep_until_and_switches_mode() {
        let coords = SolarCoordinates {
            latitude_deg: 0.0,
            longitude_deg: 0.0,
        };
        let cfg = SolarScheduleConfig {
            enabled: true,
            coordinates: coords,
            offset_minutes: 0,
        };
        let initial_eval = evaluate_solar_schedule(cfg, 1_774_094_400);
        let before_sunset = initial_eval.next_transition.trigger_unix - 1;
        let fake_now = Arc::new(AtomicI64::new(before_sunset));
        let clock_ref = Arc::clone(&fake_now);
        let clock: SolarClockFn = Arc::new(move || clock_ref.load(Ordering::SeqCst));

        let (cfg_tx, cfg_rx) = watch::channel(cfg);
        let (stop_tx, stop_rx) = watch::channel(false);
        let observed = Arc::new(Mutex::new(Vec::<ThemeMode>::new()));
        let observed_ref = Arc::clone(&observed);
        let now_advance = Arc::clone(&fake_now);
        let next_unix = initial_eval.next_transition.trigger_unix + 5;

        let handle = spawn_solar_scheduler_with_clock(
            cfg_rx,
            stop_rx,
            clock,
            Some(Duration::from_millis(25)),
            move |mode, _eval| {
                let obs = Arc::clone(&observed_ref);
                let clk = Arc::clone(&now_advance);
                async move {
                    obs.lock().await.push(mode);
                    clk.store(next_unix, Ordering::SeqCst);
                }
            },
        );

        tokio::time::sleep(Duration::from_millis(80)).await;
        let _ = cfg_tx.send(SolarScheduleConfig {
            enabled: false,
            ..cfg
        });
        let _ = stop_tx.send(true);
        let _ = handle.await;

        let modes = observed.lock().await.clone();
        assert_eq!(modes.len(), 2);
        assert_eq!(modes[0], initial_eval.current_mode);
        assert_eq!(modes[1], initial_eval.next_transition.target_mode);
    }

    #[tokio::test]
    async fn day_phase_scheduler_wakes_at_sleep_until_for_next_phase() {
        let cfg = SolarScheduleConfig {
            enabled: true,
            coordinates: SolarCoordinates {
                latitude_deg: 0.0,
                longitude_deg: 0.0,
            },
            offset_minutes: 0,
        };
        let initial_eval = evaluate_day_phase(cfg, 1_774_072_800);
        let before_next = initial_eval.next_transition.trigger_unix - 1;
        let fake_now = Arc::new(AtomicI64::new(before_next));
        let clock_ref = Arc::clone(&fake_now);
        let clock: SolarClockFn = Arc::new(move || clock_ref.load(Ordering::SeqCst));

        let (cfg_tx, cfg_rx) = watch::channel(cfg);
        let (stop_tx, stop_rx) = watch::channel(false);
        let observed = Arc::new(Mutex::new(Vec::<DayPhase>::new()));
        let observed_ref = Arc::clone(&observed);
        let now_advance = Arc::clone(&fake_now);
        let next_unix = initial_eval.next_transition.trigger_unix + 5;

        let handle = spawn_day_phase_scheduler_with_clock(
            cfg_rx,
            stop_rx,
            clock,
            Some(Duration::from_millis(25)),
            move |phase, _eval| {
                let obs = Arc::clone(&observed_ref);
                let clk = Arc::clone(&now_advance);
                async move {
                    obs.lock().await.push(phase);
                    clk.store(next_unix, Ordering::SeqCst);
                }
            },
        );

        tokio::time::sleep(Duration::from_millis(80)).await;
        let _ = cfg_tx.send(SolarScheduleConfig {
            enabled: false,
            ..cfg
        });
        let _ = stop_tx.send(true);
        let _ = handle.await;

        let phases = observed.lock().await.clone();
        assert_eq!(phases.len(), 2);
        assert_eq!(phases[0], initial_eval.current_phase);
        assert_eq!(phases[1], initial_eval.next_transition.target_phase);
    }
}
