use std::fs;
use std::path::Path;

use aether_core::{
    DEFAULT_PROC_PAGE_SIZE_KIB, DEFAULT_PROC_USER_HZ, ProcessSnapshotInput, TopProcessesRanking,
    normalize_top_limit, parse_proc_stat, parse_proc_statm, parse_proc_status_uid,
    parse_proc_uptime_secs, rank_top_processes, sanitize_proc_comm, validate_signal_target,
};
use aether_protocol::{IpcEvent, IpcEventPayload};
use rustix::process::{Pid, Signal, kill_process};

use super::{ServerContext, error_event};

fn is_active_compositor_comm(comm: &str, active_compositor: Option<&str>) -> bool {
    let Some(compositor) = active_compositor else {
        return false;
    };
    let normalized = sanitize_proc_comm(comm).to_ascii_lowercase();
    let expected = compositor.trim().to_ascii_lowercase();
    !expected.is_empty() && normalized == expected
}

fn read_process_snapshot(pid: u32, proc_dir: &Path) -> Option<ProcessSnapshotInput> {
    let stat_raw = fs::read_to_string(proc_dir.join("stat")).ok()?;
    let stat = parse_proc_stat(&stat_raw)?;
    let status_raw = fs::read_to_string(proc_dir.join("status")).ok()?;
    let uid = parse_proc_status_uid(&status_raw)?;
    let comm = fs::read_to_string(proc_dir.join("comm"))
        .ok()
        .map(|raw| sanitize_proc_comm(&raw))
        .unwrap_or(stat.comm);
    let rss_kib = fs::read_to_string(proc_dir.join("statm"))
        .ok()
        .and_then(|raw| parse_proc_statm(&raw))
        .map(|statm| {
            statm
                .resident_pages
                .saturating_mul(DEFAULT_PROC_PAGE_SIZE_KIB)
        })
        .unwrap_or_else(|| stat.rss_pages.saturating_mul(DEFAULT_PROC_PAGE_SIZE_KIB));
    let cpu_ticks = stat.utime_ticks.saturating_add(stat.stime_ticks);
    Some(ProcessSnapshotInput {
        pid,
        uid,
        comm,
        cpu_ticks,
        start_ticks: stat.start_ticks,
        rss_kib,
    })
}

fn collect_proc_snapshots_and_protected(
    active_compositor: Option<&str>,
) -> (Vec<ProcessSnapshotInput>, Vec<u32>, f64) {
    let uptime_secs = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|raw| parse_proc_uptime_secs(&raw))
        .unwrap_or(0.0);
    let mut protected_pids = vec![std::process::id()];
    let mut samples = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return (samples, protected_pids, uptime_secs);
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(pid_str) = file_name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let proc_dir = entry.path();
        if let Some(sample) = read_process_snapshot(pid, &proc_dir) {
            if is_active_compositor_comm(&sample.comm, active_compositor) {
                protected_pids.push(pid);
            }
            samples.push(sample);
        }
    }
    protected_pids.sort_unstable();
    protected_pids.dedup();
    (samples, protected_pids, uptime_secs)
}

fn collect_top_processes(limit: u8, active_compositor: Option<&str>) -> TopProcessesRanking {
    let (samples, protected_pids, uptime_secs) =
        collect_proc_snapshots_and_protected(active_compositor);
    rank_top_processes(
        &samples,
        normalize_top_limit(limit),
        uptime_secs,
        DEFAULT_PROC_USER_HZ,
        &protected_pids,
    )
}

fn read_target_uid_and_comm(pid: u32) -> Result<(u32, String), String> {
    let proc_dir = Path::new("/proc").join(pid.to_string());
    let status_raw = fs::read_to_string(proc_dir.join("status"))
        .map_err(|err| format!("failed to inspect PID {pid} status: {err}"))?;
    let uid = parse_proc_status_uid(&status_raw)
        .ok_or_else(|| format!("unable to determine owner UID for PID {pid}"))?;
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

fn send_validated_signal(
    pid: u32,
    force_kill: bool,
    current_uid: u32,
    active_compositor: Option<&str>,
) -> Result<(), String> {
    if pid <= 1 {
        return Err(format!("refusing to signal protected PID {pid}"));
    }
    let (target_uid, comm) = read_target_uid_and_comm(pid)?;
    let mut protected_pids = vec![std::process::id()];
    if is_active_compositor_comm(&comm, active_compositor) {
        protected_pids.push(pid);
    }
    validate_signal_target(pid, target_uid, current_uid, &protected_pids, &comm)
        .map_err(|err| err.to_string())?;
    let raw_pid = i32::try_from(pid).map_err(|_| format!("PID {pid} exceeds platform range"))?;
    let target = Pid::from_raw(raw_pid).ok_or_else(|| format!("invalid PID {pid}"))?;
    let signal = if force_kill {
        Signal::KILL
    } else {
        Signal::TERM
    };
    kill_process(target, signal).map_err(|err| format!("failed to signal PID {pid}: {err}"))
}

fn active_compositor_name(ctx: &ServerContext) -> Option<String> {
    ctx.compositor
        .as_ref()
        .map(|backend| backend.name().to_owned())
}

pub(super) async fn handle_get_top_processes(ctx: &ServerContext, limit: u8) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let compositor = active_compositor_name(ctx);
    let result =
        tokio::task::spawn_blocking(move || collect_top_processes(limit, compositor.as_deref()))
            .await;
    match result {
        Ok(ranking) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::TopProcessesSnapshot {
                top_cpu: ranking.top_cpu,
                top_mem: ranking.top_mem,
                limit: ranking.limit,
            },
        )),
        Err(err) => Some(error_event(rev, "top_processes_failed", err.to_string())),
    }
}

pub(super) async fn handle_signal_process(
    ctx: &ServerContext,
    pid: u32,
    force_kill: bool,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let current_uid = ctx.owner_uid;
    let compositor = active_compositor_name(ctx);
    let result = tokio::task::spawn_blocking(move || {
        send_validated_signal(pid, force_kill, current_uid, compositor.as_deref())
    })
    .await;
    let (ok, error) = match result {
        Ok(Ok(())) => (true, None),
        Ok(Err(message)) => (false, Some(message)),
        Err(err) => (false, Some(err.to_string())),
    };
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::ProcessSignalResult { pid, ok, error },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_compositor_comm_match_is_case_insensitive() {
        assert!(is_active_compositor_comm("Hyprland\n", Some("hyprland")));
        assert!(is_active_compositor_comm("sway", Some("sway")));
        assert!(!is_active_compositor_comm("firefox", Some("hyprland")));
        assert!(!is_active_compositor_comm("hyprland", None));
    }

    #[test]
    fn refuses_pid_one_and_self_without_sending_signal() {
        assert!(send_validated_signal(1, false, 1000, Some("hyprland")).is_err());
        assert!(send_validated_signal(0, true, 1000, Some("hyprland")).is_err());
        let self_pid = std::process::id();
        let uid = read_target_uid_and_comm(self_pid)
            .map(|(u, _)| u)
            .unwrap_or(0);
        assert!(send_validated_signal(self_pid, false, uid, Some("hyprland")).is_err());
    }
}
