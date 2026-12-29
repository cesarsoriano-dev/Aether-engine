use aether_protocol::{
    DEFAULT_TOP_PROCESSES_LIMIT, MAX_TOP_PROCESSES_LIMIT, MIN_TOP_PROCESSES_LIMIT,
    ProcessCulpritEntry,
};
use thiserror::Error;

pub const DEFAULT_PROC_USER_HZ: u64 = 100;
pub const DEFAULT_PROC_PAGE_SIZE_KIB: u64 = 4;
pub const MAX_PROCESS_COMM_LEN: usize = 64;
pub const PROTECTED_PROCESS_NAMES: &[&str] = &["aetherd", "quickshell"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcStatSample {
    pub pid: u32,
    pub comm: String,
    pub state: char,
    pub ppid: u32,
    pub utime_ticks: u64,
    pub stime_ticks: u64,
    pub start_ticks: u64,
    pub rss_pages: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcStatmSample {
    pub total_pages: u64,
    pub resident_pages: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSnapshotInput {
    pub pid: u32,
    pub uid: u32,
    pub comm: String,
    pub cpu_ticks: u64,
    pub start_ticks: u64,
    pub rss_kib: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopProcessesRanking {
    pub limit: u8,
    pub top_cpu: Vec<ProcessCulpritEntry>,
    pub top_mem: Vec<ProcessCulpritEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProcessSignalRejection {
    #[error("refusing to signal protected PID {pid}")]
    InvalidPid { pid: u32 },
    #[error("refusing to signal out-of-range PID {pid}")]
    PidOutOfRange { pid: u32 },
    #[error(
        "refusing to signal PID {pid} owned by UID {target_uid} (current UID is {current_uid})"
    )]
    DifferentOwner {
        pid: u32,
        target_uid: u32,
        current_uid: u32,
    },
    #[error("refusing to signal protected system/compositor PID {pid}")]
    ProtectedPid { pid: u32 },
    #[error("refusing to signal protected process '{comm}' (PID {pid})")]
    ProtectedProcess { pid: u32, comm: String },
}

#[must_use]
pub fn normalize_top_limit(limit: u8) -> u8 {
    if limit == 0 {
        DEFAULT_TOP_PROCESSES_LIMIT
    } else {
        limit.clamp(MIN_TOP_PROCESSES_LIMIT, MAX_TOP_PROCESSES_LIMIT)
    }
}

#[must_use]
pub fn sanitize_proc_comm(raw: &str) -> String {
    let mut cleaned = String::new();
    let mut prev_space = false;
    for ch in raw.chars() {
        if ch.is_control() {
            continue;
        }
        if ch.is_whitespace() {
            if !cleaned.is_empty() && !prev_space {
                cleaned.push(' ');
                prev_space = true;
            }
            continue;
        }
        cleaned.push(ch);
        prev_space = false;
        if cleaned.chars().count() >= MAX_PROCESS_COMM_LEN {
            break;
        }
    }
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "unknown".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[must_use]
pub fn parse_proc_stat(raw: &str) -> Option<ProcStatSample> {
    let open = raw.find('(')?;
    let close = raw.rfind(')')?;
    if close <= open {
        return None;
    }
    let pid = raw[..open].trim().parse::<u32>().ok()?;
    let comm = sanitize_proc_comm(&raw[open + 1..close]);
    let rest = raw.get(close + 1..)?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    if fields.len() <= 21 {
        return None;
    }
    let state = fields.first()?.chars().next()?;
    let ppid = fields.get(1)?.parse::<u32>().ok()?;
    let utime_ticks = fields.get(11)?.parse::<u64>().ok()?;
    let stime_ticks = fields.get(12)?.parse::<u64>().ok()?;
    let start_ticks = fields.get(19)?.parse::<u64>().ok()?;
    let rss_pages = fields.get(21)?.parse::<u64>().ok()?;
    Some(ProcStatSample {
        pid,
        comm,
        state,
        ppid,
        utime_ticks,
        stime_ticks,
        start_ticks,
        rss_pages,
    })
}

#[must_use]
pub fn parse_proc_statm(raw: &str) -> Option<ProcStatmSample> {
    let mut parts = raw.split_whitespace();
    let total_pages = parts.next()?.parse::<u64>().ok()?;
    let resident_pages = parts.next()?.parse::<u64>().ok()?;
    Some(ProcStatmSample {
        total_pages,
        resident_pages,
    })
}

#[must_use]
pub fn parse_proc_status_uid(raw: &str) -> Option<u32> {
    for line in raw.lines() {
        let Some(rest) = line.strip_prefix("Uid:") else {
            continue;
        };
        return rest.split_whitespace().next()?.parse::<u32>().ok();
    }
    None
}

#[must_use]
pub fn parse_proc_uptime_secs(raw: &str) -> Option<f64> {
    let value = raw.split_whitespace().next()?.parse::<f64>().ok()?;
    if value.is_finite() && value >= 0.0 {
        Some(value)
    } else {
        None
    }
}

#[must_use]
pub fn is_protected_process_name(comm: &str) -> bool {
    let normalized = sanitize_proc_comm(comm).to_ascii_lowercase();
    PROTECTED_PROCESS_NAMES.contains(&normalized.as_str())
}

pub fn validate_signal_target(
    target_pid: u32,
    target_uid: u32,
    current_uid: u32,
    protected_pids: &[u32],
    target_comm: &str,
) -> Result<(), ProcessSignalRejection> {
    if target_pid <= 1 {
        return Err(ProcessSignalRejection::InvalidPid { pid: target_pid });
    }
    if i32::try_from(target_pid).is_err() {
        return Err(ProcessSignalRejection::PidOutOfRange { pid: target_pid });
    }
    if target_uid != current_uid {
        return Err(ProcessSignalRejection::DifferentOwner {
            pid: target_pid,
            target_uid,
            current_uid,
        });
    }
    if protected_pids.contains(&target_pid) {
        return Err(ProcessSignalRejection::ProtectedPid { pid: target_pid });
    }
    let sanitized = sanitize_proc_comm(target_comm);
    if is_protected_process_name(&sanitized) {
        return Err(ProcessSignalRejection::ProtectedProcess {
            pid: target_pid,
            comm: sanitized,
        });
    }
    Ok(())
}

#[must_use]
pub fn compute_cpu_percent_tenths(
    cpu_ticks: u64,
    start_ticks: u64,
    uptime_secs: f64,
    user_hz: u64,
) -> u32 {
    if !uptime_secs.is_finite() || uptime_secs <= 0.0 || user_hz == 0 {
        return 0;
    }
    let hz = user_hz as f64;
    let start_secs = start_ticks as f64 / hz;
    let elapsed_secs = uptime_secs - start_secs;
    if !elapsed_secs.is_finite() || elapsed_secs <= 0.0 {
        return 0;
    }
    let cpu_secs = cpu_ticks as f64 / hz;
    let tenths = ((cpu_secs / elapsed_secs) * 1000.0).round();
    if !tenths.is_finite() || tenths <= 0.0 {
        0
    } else if tenths >= 100_000.0 {
        100_000
    } else {
        tenths as u32
    }
}

#[must_use]
pub fn rank_top_processes(
    samples: &[ProcessSnapshotInput],
    limit: u8,
    uptime_secs: f64,
    user_hz: u64,
    protected_pids: &[u32],
) -> TopProcessesRanking {
    let normalized_limit = normalize_top_limit(limit);
    let max_items = usize::from(normalized_limit);
    let entries: Vec<ProcessCulpritEntry> = samples
        .iter()
        .map(|sample| {
            let name = sanitize_proc_comm(&sample.comm);
            let protected =
                protected_pids.contains(&sample.pid) || is_protected_process_name(&name);
            let cpu_percent_tenths = compute_cpu_percent_tenths(
                sample.cpu_ticks,
                sample.start_ticks,
                uptime_secs,
                user_hz,
            );
            ProcessCulpritEntry {
                pid: sample.pid,
                name,
                uid: sample.uid,
                cpu_percent_tenths,
                cpu_ticks: sample.cpu_ticks,
                rss_kib: sample.rss_kib,
                protected,
            }
        })
        .collect();

    let mut top_cpu = entries.clone();
    top_cpu.sort_by(|a, b| {
        b.cpu_percent_tenths
            .cmp(&a.cpu_percent_tenths)
            .then_with(|| b.cpu_ticks.cmp(&a.cpu_ticks))
            .then_with(|| b.rss_kib.cmp(&a.rss_kib))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    top_cpu.truncate(max_items);

    let mut top_mem = entries;
    top_mem.sort_by(|a, b| {
        b.rss_kib
            .cmp(&a.rss_kib)
            .then_with(|| b.cpu_percent_tenths.cmp(&a.cpu_percent_tenths))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    top_mem.truncate(max_items);

    TopProcessesRanking {
        limit: normalized_limit,
        top_cpu,
        top_mem,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_stat_line(
        pid: u32,
        comm: &str,
        utime: u64,
        stime: u64,
        start: u64,
        rss: u64,
    ) -> String {
        format!(
            "{pid} ({comm}) S 100 100 100 0 -1 4194304 10 0 0 0 {utime} {stime} 0 0 20 0 1 0 {start} 204800 {rss} 18446744073709551615 0 0 0 0 0 0 0 0 0 0 0 0 17 0 0 0 0 0 0"
        )
    }

    #[test]
    fn parses_proc_stat_with_spaces_and_nested_parentheses() {
        let line = sample_stat_line(4242, "Web Content (alpha (1))", 150, 50, 1000, 5120);
        let parsed = parse_proc_stat(&line);
        assert_eq!(
            parsed,
            Some(ProcStatSample {
                pid: 4242,
                comm: "Web Content (alpha (1))".to_owned(),
                state: 'S',
                ppid: 100,
                utime_ticks: 150,
                stime_ticks: 50,
                start_ticks: 1000,
                rss_pages: 5120,
            })
        );
        assert_eq!(parse_proc_stat("4242 broken stat"), None);
        assert_eq!(parse_proc_stat("4242 (only) S 1"), None);
    }

    #[test]
    fn parses_proc_statm_and_status_uid_and_uptime() {
        assert_eq!(
            parse_proc_statm("50000 12345 2000 100 0 3000 0\n"),
            Some(ProcStatmSample {
                total_pages: 50000,
                resident_pages: 12345,
            })
        );
        assert_eq!(parse_proc_statm("bad"), None);

        let status = "Name:\tfirefox\nState:\tS (sleeping)\nUid:\t1000\t1000\t1000\t1000\nGid:\t1000\t1000\t1000\t1000\n";
        assert_eq!(parse_proc_status_uid(status), Some(1000));
        assert_eq!(parse_proc_status_uid("Name:\tfirefox\n"), None);
        assert_eq!(parse_proc_uptime_secs("1234.56 4321.00\n"), Some(1234.56));
        assert_eq!(parse_proc_uptime_secs("-1.0 0.0\n"), None);
    }

    #[test]
    fn sanitizes_control_characters_and_long_comm() {
        assert_eq!(sanitize_proc_comm("  foo\x1b[31m\n\tbar  "), "foo[31mbar");
        assert_eq!(sanitize_proc_comm("\n\t\x07"), "unknown");
        let long = "a".repeat(100);
        assert_eq!(sanitize_proc_comm(&long).len(), MAX_PROCESS_COMM_LEN);
    }

    #[test]
    fn ranks_top_cpu_and_mem_and_clamps_limit() {
        let samples = vec![
            ProcessSnapshotInput {
                pid: 101,
                uid: 1000,
                comm: "idle".to_owned(),
                cpu_ticks: 10,
                start_ticks: 0,
                rss_kib: 1024,
            },
            ProcessSnapshotInput {
                pid: 202,
                uid: 1000,
                comm: "compiler".to_owned(),
                cpu_ticks: 5000,
                start_ticks: 0,
                rss_kib: 256_000,
            },
            ProcessSnapshotInput {
                pid: 303,
                uid: 1000,
                comm: "browser".to_owned(),
                cpu_ticks: 2000,
                start_ticks: 0,
                rss_kib: 900_000,
            },
            ProcessSnapshotInput {
                pid: 404,
                uid: 1000,
                comm: "quickshell".to_owned(),
                cpu_ticks: 1500,
                start_ticks: 0,
                rss_kib: 512_000,
            },
        ];
        let ranking = rank_top_processes(&samples, 0, 100.0, 100, &[999]);
        assert_eq!(ranking.limit, 3);
        let cpu_pids: Vec<u32> = ranking.top_cpu.iter().map(|p| p.pid).collect();
        let mem_pids: Vec<u32> = ranking.top_mem.iter().map(|p| p.pid).collect();
        assert_eq!(cpu_pids, vec![202, 303, 404]);
        assert_eq!(mem_pids, vec![303, 404, 202]);
        assert!(ranking.top_mem.iter().any(|p| p.pid == 404 && p.protected));
        assert_eq!(normalize_top_limit(99), 5);
    }

    #[test]
    fn validate_signal_target_enforces_all_security_guardrails() {
        let protected = [500, 777];
        assert_eq!(
            validate_signal_target(0, 1000, 1000, &protected, "app"),
            Err(ProcessSignalRejection::InvalidPid { pid: 0 })
        );
        assert_eq!(
            validate_signal_target(1, 1000, 1000, &protected, "systemd"),
            Err(ProcessSignalRejection::InvalidPid { pid: 1 })
        );
        assert_eq!(
            validate_signal_target(u32::MAX, 1000, 1000, &protected, "app"),
            Err(ProcessSignalRejection::PidOutOfRange { pid: u32::MAX })
        );
        assert_eq!(
            validate_signal_target(2500, 0, 1000, &protected, "root-svc"),
            Err(ProcessSignalRejection::DifferentOwner {
                pid: 2500,
                target_uid: 0,
                current_uid: 1000,
            })
        );
        assert_eq!(
            validate_signal_target(777, 1000, 1000, &protected, "Hyprland"),
            Err(ProcessSignalRejection::ProtectedPid { pid: 777 })
        );
        assert_eq!(
            validate_signal_target(2500, 1000, 1000, &protected, "aetherd"),
            Err(ProcessSignalRejection::ProtectedProcess {
                pid: 2500,
                comm: "aetherd".to_owned(),
            })
        );
        assert_eq!(
            validate_signal_target(2501, 1000, 1000, &protected, "QuickShell\n"),
            Err(ProcessSignalRejection::ProtectedProcess {
                pid: 2501,
                comm: "QuickShell".to_owned(),
            })
        );
        assert_eq!(
            validate_signal_target(2502, 1000, 1000, &protected, "firefox"),
            Ok(())
        );
    }
}
