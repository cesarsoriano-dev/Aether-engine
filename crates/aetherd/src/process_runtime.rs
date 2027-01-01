use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use aether_core::{
    ProcStatSample, normalize_top_limit, parse_proc_stat, parse_proc_status_uid,
    rank_top_culprits_with_window, sanitize_proc_comm, validate_signal_target_outcome,
};
use aether_protocol::{ProcessSignalOutcome, TopProcessesSnapshot};
use rustix::io::Errno;
use rustix::process::{Pid, Signal, kill_process};

pub const SAMPLE_WINDOW_MS: u32 = 150;
pub const SAMPLE_THROTTLE_MS: u64 = 150;
pub const DEFAULT_PAGE_SIZE_BYTES: u64 = 4096;

#[derive(Default)]
pub struct SampleThrottle {
    cached: Mutex<Option<(Instant, TopProcessesSnapshot)>>,
}

impl SampleThrottle {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cached: Mutex::new(None),
        }
    }

    pub fn get_fresh(
        &self,
        now: Instant,
        max_age: Duration,
        limit: u8,
    ) -> Option<TopProcessesSnapshot> {
        let guard = self.cached.lock().ok()?;
        let (ts, snap) = guard.as_ref()?;
        if now.saturating_duration_since(*ts) <= max_age {
            let max_items = usize::from(normalize_top_limit(limit));
            let mut top_cpu = snap.top_cpu.clone();
            top_cpu.truncate(max_items);
            let mut top_mem = snap.top_mem.clone();
            top_mem.truncate(max_items);
            return Some(TopProcessesSnapshot {
                top_cpu,
                top_mem,
                sample_window_ms: snap.sample_window_ms,
            });
        }
        None
    }

    pub fn store(&self, now: Instant, snapshot: TopProcessesSnapshot) {
        if let Ok(mut guard) = self.cached.lock() {
            *guard = Some((now, snapshot));
        }
    }
}

fn global_sample_throttle() -> &'static SampleThrottle {
    static THROTTLE: OnceLock<SampleThrottle> = OnceLock::new();
    THROTTLE.get_or_init(SampleThrottle::new)
}

#[must_use]
pub fn parse_total_cpu_ticks(stat_content: &str) -> Option<u64> {
    let line = stat_content.lines().find(|l| l.starts_with("cpu "))?;
    let mut sum = 0u64;
    let mut count = 0usize;
    for token in line.split_whitespace().skip(1) {
        let value = token.parse::<u64>().ok()?;
        sum = sum.saturating_add(value);
        count = count.saturating_add(1);
    }
    if count >= 4 { Some(sum) } else { None }
}

pub fn is_active_compositor_comm(comm: &str, active_compositor: Option<&str>) -> bool {
    let Some(compositor) = active_compositor else {
        return false;
    };
    let normalized = sanitize_proc_comm(comm).to_ascii_lowercase();
    let expected = compositor.trim().to_ascii_lowercase();
    !expected.is_empty() && normalized == expected
}

fn collect_proc_stat_samples(
    active_compositor: Option<&str>,
) -> (Vec<ProcStatSample>, Vec<u32>, u64) {
    let total_ticks = fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|raw| parse_total_cpu_ticks(&raw))
        .unwrap_or(0);
    let mut protected_pids = vec![std::process::id()];
    let mut samples = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return (samples, protected_pids, total_ticks);
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(pid_str) = file_name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let Ok(raw_stat) = fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        let Some(sample) = parse_proc_stat(&raw_stat) else {
            continue;
        };
        if is_active_compositor_comm(&sample.comm, active_compositor) {
            protected_pids.push(pid);
        }
        samples.push(sample);
    }
    protected_pids.sort_unstable();
    protected_pids.dedup();
    (samples, protected_pids, total_ticks)
}

pub async fn sample_top_processes_on_demand(
    limit: u8,
    active_compositor: Option<String>,
) -> TopProcessesSnapshot {
    let max_age = Duration::from_millis(SAMPLE_THROTTLE_MS);
    if let Some(cached) = global_sample_throttle().get_fresh(Instant::now(), max_age, limit) {
        return cached;
    }

    let comp_t0 = active_compositor.clone();
    let (t0, _, total_t0) =
        tokio::task::spawn_blocking(move || collect_proc_stat_samples(comp_t0.as_deref()))
            .await
            .unwrap_or_default();

    tokio::time::sleep(Duration::from_millis(u64::from(SAMPLE_WINDOW_MS))).await;

    let (t1, protected_pids, total_t1) = tokio::task::spawn_blocking(move || {
        collect_proc_stat_samples(active_compositor.as_deref())
    })
    .await
    .unwrap_or_default();

    let total_delta = total_t1.saturating_sub(total_t0);
    let full = rank_top_culprits_with_window(
        &t0,
        &t1,
        total_delta,
        DEFAULT_PAGE_SIZE_BYTES,
        5,
        SAMPLE_WINDOW_MS,
        &protected_pids,
    );
    global_sample_throttle().store(Instant::now(), full.clone());

    let max_items = usize::from(normalize_top_limit(limit));
    let mut top_cpu = full.top_cpu;
    top_cpu.truncate(max_items);
    let mut top_mem = full.top_mem;
    top_mem.truncate(max_items);
    TopProcessesSnapshot {
        top_cpu,
        top_mem,
        sample_window_ms: SAMPLE_WINDOW_MS,
    }
}

pub fn read_target_uid_and_comm(pid: u32) -> Result<(u32, String), ProcessSignalOutcome> {
    let proc_dir = Path::new("/proc").join(pid.to_string());
    let status_raw = fs::read_to_string(proc_dir.join("status"))
        .map_err(|_| ProcessSignalOutcome::AlreadyExited)?;
    let uid = parse_proc_status_uid(&status_raw).ok_or(ProcessSignalOutcome::AlreadyExited)?;
    let comm = fs::read_to_string(proc_dir.join("comm"))
        .ok()
        .map(|raw| sanitize_proc_comm(&raw))
        .or_else(|| {
            fs::read_to_string(proc_dir.join("stat"))
                .ok()
                .and_then(|raw| parse_proc_stat(&raw))
                .map(|sample| sample.comm)
        })
        .unwrap_or_else(|| "unknown".to_owned());
    Ok((uid, comm))
}

pub fn execute_signal_process(
    pid: u32,
    force_kill: bool,
    current_uid: u32,
    protected_pids: &[u32],
    active_compositor: Option<&str>,
) -> ProcessSignalOutcome {
    if pid <= 1 {
        return ProcessSignalOutcome::InvalidPid;
    }
    let (target_uid, comm) = match read_target_uid_and_comm(pid) {
        Ok(pair) => pair,
        Err(outcome) => return outcome,
    };
    let mut all_protected = protected_pids.to_vec();
    all_protected.push(std::process::id());
    if is_active_compositor_comm(&comm, active_compositor) {
        all_protected.push(pid);
    }
    if let Err(outcome) =
        validate_signal_target_outcome(pid, target_uid, current_uid, &all_protected, &comm)
    {
        return outcome;
    }
    let Ok(raw_pid) = i32::try_from(pid) else {
        return ProcessSignalOutcome::InvalidPid;
    };
    let Some(target) = Pid::from_raw(raw_pid) else {
        return ProcessSignalOutcome::InvalidPid;
    };
    let signal = if force_kill {
        Signal::KILL
    } else {
        Signal::TERM
    };
    match kill_process(target, signal) {
        Ok(()) => ProcessSignalOutcome::Signaled,
        Err(Errno::SRCH) => ProcessSignalOutcome::AlreadyExited,
        Err(Errno::PERM) => ProcessSignalOutcome::DeniedForeignUid,
        Err(_) => ProcessSignalOutcome::InvalidPid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_protocol::ProcessCulprit;

    #[test]
    fn sample_throttle_reuses_fresh_snapshot_and_truncates() {
        let throttle = SampleThrottle::new();
        let now = Instant::now();
        let snap = TopProcessesSnapshot {
            top_cpu: vec![
                ProcessCulprit {
                    pid: 10,
                    name: "a".to_owned(),
                    cpu_percent: 50.0,
                    rss_mib: 10.0,
                    protected: false,
                },
                ProcessCulprit {
                    pid: 20,
                    name: "b".to_owned(),
                    cpu_percent: 25.0,
                    rss_mib: 20.0,
                    protected: false,
                },
            ],
            top_mem: Vec::new(),
            sample_window_ms: SAMPLE_WINDOW_MS,
        };
        throttle.store(now, snap);
        let hit = throttle.get_fresh(
            now + Duration::from_millis(50),
            Duration::from_millis(SAMPLE_THROTTLE_MS),
            1,
        );
        assert_eq!(hit.as_ref().map(|s| s.top_cpu.len()), Some(1));
        assert_eq!(hit.and_then(|s| s.top_cpu.first().map(|p| p.pid)), Some(10));
        let miss = throttle.get_fresh(
            now + Duration::from_millis(300),
            Duration::from_millis(SAMPLE_THROTTLE_MS),
            3,
        );
        assert!(miss.is_none());
    }

    #[test]
    fn execute_signal_rejects_invalid_and_protected_pids() {
        assert_eq!(
            execute_signal_process(0, false, 1000, &[], Some("hyprland")),
            ProcessSignalOutcome::InvalidPid
        );
        assert_eq!(
            execute_signal_process(1, true, 1000, &[], Some("hyprland")),
            ProcessSignalOutcome::InvalidPid
        );
        let self_pid = std::process::id();
        let uid = read_target_uid_and_comm(self_pid)
            .map(|(u, _)| u)
            .unwrap_or(0);
        assert_eq!(
            execute_signal_process(self_pid, false, uid, &[], Some("hyprland")),
            ProcessSignalOutcome::DeniedProtected
        );
        assert_eq!(
            execute_signal_process(u32::MAX, false, uid, &[], None),
            ProcessSignalOutcome::AlreadyExited
        );
    }

    #[test]
    fn parses_proc_stat_aggregate_cpu_line() {
        let raw = "cpu  100 20 30 400 5 1 2 0 0 0\ncpu0 50 10 15 200\n";
        assert_eq!(parse_total_cpu_ticks(raw), Some(558));
        assert_eq!(parse_total_cpu_ticks("cpu0 50 10\n"), None);
    }
}
