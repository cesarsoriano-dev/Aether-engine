use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    collect_proc_entries_from_dir, parse_proc_diskstats, parse_proc_status_uid_and_rss_kib,
    parse_smartctl_json, select_top_processes_by_cpu, select_top_processes_by_ram,
    unavailable_nvme_smart, validate_sigterm_target,
};
use aether_protocol::{
    AdvancedTelemetrySnapshot, DiskIoSummary, NetworkDetailSnapshot, NvmeSmartSummary,
    ProcessMetricEntry,
};
use tokio::process::Command;
use tokio::time::timeout;

const SMARTCTL_TIMEOUT: Duration = Duration::from_millis(800);
const TOP_PROCESS_LIMIT: usize = 5;

pub async fn collect_top_processes() -> Vec<ProcessMetricEntry> {
    let Ok(output) = Command::new("ps")
        .args(["-eo", "pid=,comm=,%cpu=,rss=", "--sort=-%cpu"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_ps_output(&text)
}

#[must_use]
pub fn parse_ps_output(body: &str) -> Vec<ProcessMetricEntry> {
    let mut entries = Vec::with_capacity(5);
    for line in body.lines() {
        if entries.len() >= 5 {
            break;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let Ok(pid) = parts[0].parse::<u32>() else {
            continue;
        };
        let Some(rss_str) = parts.last() else {
            continue;
        };
        let Some(cpu_str) = parts.get(parts.len() - 2) else {
            continue;
        };
        let rss_kib = rss_str.parse::<u32>().unwrap_or(0);
        let cpu_f = cpu_str.parse::<f32>().unwrap_or(0.0);
        let cpu_tenths = u16::try_from((cpu_f * 10.0).round().max(0.0) as u32).unwrap_or(u16::MAX);
        let name = parts[1..parts.len() - 2].join(" ");
        entries.push(ProcessMetricEntry {
            pid,
            name,
            cpu_percent_tenths: cpu_tenths,
            mem_mib: rss_kib / 1024,
        });
    }
    entries
}

pub async fn collect_network_details(rx_kib_s: u32, tx_kib_s: u32) -> NetworkDetailSnapshot {
    let (interface_name, ipv4) = read_active_ipv4().await;
    let ssid = read_active_ssid().await;
    NetworkDetailSnapshot {
        interface_name,
        ipv4,
        ssid,
        rx_kib_s,
        tx_kib_s,
    }
}

async fn read_active_ipv4() -> (String, String) {
    let Ok(output) = Command::new("ip")
        .args(["-4", "-o", "addr", "show", "up", "scope", "global"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
    else {
        return (String::from("--"), String::from("--"));
    };
    if !output.status.success() {
        return (String::from("--"), String::from("--"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_ip_addr_line(&text)
}

#[must_use]
pub fn parse_ip_addr_line(body: &str) -> (String, String) {
    for line in body.lines() {
        let mut iter = line.split_whitespace();
        let _idx = iter.next();
        let Some(iface) = iter.next() else {
            continue;
        };
        let _family = iter.next();
        let Some(cidr) = iter.next() else {
            continue;
        };
        let ip_only = cidr.split('/').next().unwrap_or(cidr);
        return (iface.to_owned(), ip_only.to_owned());
    }
    (String::from("--"), String::from("--"))
}

async fn read_active_ssid() -> Option<String> {
    if let Ok(output) = Command::new("iwgetid")
        .arg("-r")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        && output.status.success()
    {
        let ssid = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !ssid.is_empty() {
            return Some(ssid);
        }
    }
    None
}

pub async fn collect_advanced_telemetry() -> AdvancedTelemetrySnapshot {
    let entries = collect_proc_entries_from_dir(Path::new("/proc"));
    let total_ticks: u64 = entries
        .iter()
        .fold(0u64, |acc, item| acc.saturating_add(item.cpu_ticks))
        .max(1);

    let to_metric = |item: aether_core::ProcSnapshotEntry| -> ProcessMetricEntry {
        let share_tenths = item
            .cpu_ticks
            .saturating_mul(1000)
            .checked_div(total_ticks)
            .unwrap_or(0);
        ProcessMetricEntry {
            pid: item.pid,
            name: item.name,
            cpu_percent_tenths: u16::try_from(share_tenths.min(1000)).unwrap_or(1000),
            mem_mib: item.rss_mib,
        }
    };

    let top_cpu = select_top_processes_by_cpu(&entries, TOP_PROCESS_LIMIT)
        .into_iter()
        .map(to_metric)
        .collect();
    let top_ram = select_top_processes_by_ram(&entries, TOP_PROCESS_LIMIT)
        .into_iter()
        .map(to_metric)
        .collect();

    let disk_io = collect_disk_io_stats();
    let nvme_smart = collect_nvme_smart_on_demand(&disk_io).await;

    AdvancedTelemetrySnapshot {
        top_cpu,
        top_ram,
        disk_io,
        nvme_smart,
    }
}

#[must_use]
pub fn collect_disk_io_stats() -> Vec<DiskIoSummary> {
    let Ok(body) = fs::read_to_string("/proc/diskstats") else {
        return Vec::new();
    };
    parse_proc_diskstats(&body)
}

pub async fn collect_nvme_smart_on_demand(disks: &[DiskIoSummary]) -> Vec<NvmeSmartSummary> {
    let mut results = Vec::new();
    for disk in disks {
        if !disk.device.starts_with("nvme") {
            continue;
        }
        let dev_path = format!("/dev/{}", disk.device);
        let mut cmd = Command::new("smartctl");
        cmd.args(["-j", "-A", &dev_path])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        let summary = match timeout(SMARTCTL_TIMEOUT, cmd.output()).await {
            Ok(Ok(output)) if !output.stdout.is_empty() => {
                let text = String::from_utf8_lossy(&output.stdout);
                parse_smartctl_json(&dev_path, &text)
            }
            _ => unavailable_nvme_smart(&dev_path),
        };
        results.push(summary);
    }
    results
}

pub async fn send_safe_sigterm(pid: u32, owner_uid: u32) -> Result<(), String> {
    let status_path = format!("/proc/{pid}/status");
    let target_uid = fs::read_to_string(&status_path)
        .ok()
        .and_then(|text| parse_proc_status_uid_and_rss_kib(&text).0);

    validate_sigterm_target(pid, target_uid, owner_uid, std::process::id())
        .map_err(|err| err.to_string())?;

    let mut cmd = Command::new("kill");
    cmd.args(["-TERM", "--", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let output = timeout(Duration::from_millis(800), cmd.output())
        .await
        .map_err(|_| format!("timed out signaling PID {pid}"))?
        .map_err(|err| format!("failed to execute kill for PID {pid}: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if stderr.is_empty() {
            format!("SIGTERM failed for PID {pid}")
        } else {
            stderr
        });
    }
    Ok(())
}
