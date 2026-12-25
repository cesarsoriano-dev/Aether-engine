use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use aether_protocol::{GpuPowerState, NetworkConnectionState, SystemMetrics};

const CPU_HWMON_DRIVERS: &[&str] = &["k10temp", "coretemp", "zenpower", "acpitz"];
const GPU_HWMON_DRIVERS: &[&str] = &["amdgpu", "nouveau", "i915", "xe"];
const NVIDIA_VENDOR_HEX: &str = "0x10de";
const KIB_PER_MIB: u64 = 1024;
const MILLIDEGREES_PER_C: i32 = 1000;
const DISK_REFRESH_INTERVAL_TICKS: u8 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuCounters {
    pub total: u64,
    pub idle: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryUsage {
    pub used_mib: u32,
    pub total_mib: u32,
    pub percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetCounters {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub state: NetworkConnectionState,
}

#[derive(Debug, Default)]
pub struct SystemMetricsCollector {
    previous_cpu: Option<CpuCounters>,
    previous_net: Option<(NetCounters, Instant)>,
    cached_disk_percent: Option<u8>,
    ticks_since_disk_refresh: u8,
}

impl SystemMetricsCollector {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            previous_cpu: None,
            previous_net: None,
            cached_disk_percent: None,
            ticks_since_disk_refresh: DISK_REFRESH_INTERVAL_TICKS,
        }
    }

    pub fn collect(&mut self) -> SystemMetrics {
        let cpu_percent = self.sample_cpu_percent();
        let mem = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|raw| parse_proc_meminfo(&raw))
            .unwrap_or(MemoryUsage {
                used_mib: 0,
                total_mib: 0,
                percent: 0,
            });
        let hwmon_root = Path::new("/sys/class/hwmon");
        let cpu_temp_c = read_hwmon_temperature_c(hwmon_root, CPU_HWMON_DRIVERS);
        let gpu_temp_c = read_gpu_temperature_rtd3_safe(hwmon_root);
        let gpu_state = if gpu_temp_c.is_some() {
            GpuPowerState::Active
        } else {
            GpuPowerState::SuspendedRtd3
        };
        let disk_percent = self.sample_cached_disk_percent();
        let (net_rx_kib_s, net_tx_kib_s, net_state) = self.sample_network_rates();

        SystemMetrics {
            cpu_percent,
            ram_used_mib: mem.used_mib,
            ram_total_mib: mem.total_mib,
            ram_percent: mem.percent,
            cpu_temp_c,
            gpu_temp_c,
            gpu_state,
            disk_percent,
            net_rx_kib_s,
            net_tx_kib_s,
            net_state,
        }
    }

    fn sample_network_rates(&mut self) -> (u32, u32, NetworkConnectionState) {
        let Some(raw) = fs::read_to_string("/proc/net/dev").ok() else {
            return (0, 0, NetworkConnectionState::Disconnected);
        };
        let Some(current) = parse_proc_net_dev(&raw) else {
            return (0, 0, NetworkConnectionState::Disconnected);
        };
        let now = Instant::now();
        let (rx, tx) = match self.previous_net {
            Some((prev, prev_ts)) => {
                let elapsed_ms = u64::try_from(now.saturating_duration_since(prev_ts).as_millis())
                    .unwrap_or(1000)
                    .max(1);
                compute_net_kib_per_sec(prev, current, elapsed_ms)
            }
            None => (0, 0),
        };
        self.previous_net = Some((current, now));
        (rx, tx, current.state)
    }

    fn sample_cached_disk_percent(&mut self) -> Option<u8> {
        if self.cached_disk_percent.is_none()
            || self.ticks_since_disk_refresh >= DISK_REFRESH_INTERVAL_TICKS
        {
            self.cached_disk_percent = read_root_disk_percent();
            self.ticks_since_disk_refresh = 0;
        } else {
            self.ticks_since_disk_refresh = self.ticks_since_disk_refresh.saturating_add(1);
        }
        self.cached_disk_percent
    }

    fn sample_cpu_percent(&mut self) -> u8 {
        let Some(raw) = fs::read_to_string("/proc/stat").ok() else {
            return 0;
        };
        let Some(current) = parse_proc_stat_cpu(&raw) else {
            return 0;
        };
        let pct = self
            .previous_cpu
            .map_or(0, |prev| compute_cpu_percent(prev, current));
        self.previous_cpu = Some(current);
        pct
    }
}

#[must_use]
pub fn parse_proc_stat_cpu(content: &str) -> Option<CpuCounters> {
    let first_line = content.lines().find(|line| line.starts_with("cpu "))?;
    let mut numbers = first_line
        .split_whitespace()
        .skip(1)
        .filter_map(|token| token.parse::<u64>().ok());

    let user = numbers.next()?;
    let nice = numbers.next()?;
    let system = numbers.next()?;
    let idle = numbers.next()?;
    let iowait = numbers.next().unwrap_or(0);
    let irq = numbers.next().unwrap_or(0);
    let softirq = numbers.next().unwrap_or(0);
    let steal = numbers.next().unwrap_or(0);

    let total = user
        .saturating_add(nice)
        .saturating_add(system)
        .saturating_add(idle)
        .saturating_add(iowait)
        .saturating_add(irq)
        .saturating_add(softirq)
        .saturating_add(steal);
    let total_idle = idle.saturating_add(iowait);
    Some(CpuCounters {
        total,
        idle: total_idle,
    })
}

#[must_use]
pub fn compute_cpu_percent(previous: CpuCounters, current: CpuCounters) -> u8 {
    let delta_total = current.total.saturating_sub(previous.total);
    let delta_idle = current.idle.saturating_sub(previous.idle);
    let Some(busy) = delta_total.checked_sub(delta_idle) else {
        return 0;
    };
    let Some(pct) = busy.saturating_mul(100).checked_div(delta_total) else {
        return 0;
    };
    u8::try_from(pct.min(100)).unwrap_or(100)
}

#[must_use]
pub fn parse_proc_meminfo(content: &str) -> Option<MemoryUsage> {
    let mut total_kib: Option<u64> = None;
    let mut available_kib: Option<u64> = None;

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kib = parse_kib_field(rest);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            available_kib = parse_kib_field(rest);
        }
    }

    let total = total_kib?;
    let available = available_kib.unwrap_or(0).min(total);
    let used = total.saturating_sub(available);
    let percent = used
        .saturating_mul(100)
        .checked_div(total)
        .map_or(0, |pct| u8::try_from(pct.min(100)).unwrap_or(100));

    Some(MemoryUsage {
        used_mib: u32::try_from(used / KIB_PER_MIB).unwrap_or(u32::MAX),
        total_mib: u32::try_from(total / KIB_PER_MIB).unwrap_or(u32::MAX),
        percent,
    })
}

#[must_use]
pub fn read_hwmon_temperature_c(hwmon_root: &Path, preferred_drivers: &[&str]) -> Option<i16> {
    let entries = fs::read_dir(hwmon_root).ok()?;
    let hwmon_dirs: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();

    for driver in preferred_drivers {
        for dir in &hwmon_dirs {
            let Ok(name) = fs::read_to_string(dir.join("name")) else {
                continue;
            };
            if name.trim() != *driver {
                continue;
            }
            if let Some(temp) = read_millidegrees_as_celsius(&dir.join("temp1_input")) {
                return Some(temp);
            }
        }
    }
    None
}

#[must_use]
pub fn is_nvidia_gpu_awake(pci_devices_root: &Path) -> bool {
    let Ok(entries) = fs::read_dir(pci_devices_root) else {
        return false;
    };

    for entry in entries.flatten() {
        let dev_dir = entry.path();
        let Ok(vendor) = fs::read_to_string(dev_dir.join("vendor")) else {
            continue;
        };
        if vendor.trim() != NVIDIA_VENDOR_HEX {
            continue;
        }
        let Ok(class) = fs::read_to_string(dev_dir.join("class")) else {
            continue;
        };
        if !class.trim().starts_with("0x03") {
            continue;
        }
        let Ok(status) = fs::read_to_string(dev_dir.join("power").join("runtime_status")) else {
            continue;
        };
        if status.trim() == "active" {
            return true;
        }
    }
    false
}

fn read_gpu_temperature_rtd3_safe(hwmon_root: &Path) -> Option<i16> {
    if let Some(hwmon_temp) = read_hwmon_temperature_c(hwmon_root, GPU_HWMON_DRIVERS) {
        return Some(hwmon_temp);
    }
    if !is_nvidia_gpu_awake(Path::new("/sys/bus/pci/devices")) {
        return None;
    }

    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    text.lines().next()?.trim().parse::<i16>().ok()
}

fn parse_kib_field(rest: &str) -> Option<u64> {
    rest.split_whitespace().next()?.parse::<u64>().ok()
}

fn read_millidegrees_as_celsius(path: &Path) -> Option<i16> {
    let raw = fs::read_to_string(path).ok()?;
    let milli = raw.trim().parse::<i32>().ok()?;
    i16::try_from((milli + MILLIDEGREES_PER_C / 2) / MILLIDEGREES_PER_C).ok()
}

#[must_use]
pub fn compute_disk_percent(total_blocks: u64, available_blocks: u64) -> Option<u8> {
    if total_blocks == 0 {
        return None;
    }
    let used = total_blocks.saturating_sub(available_blocks.min(total_blocks));
    let pct = used.saturating_mul(100).checked_div(total_blocks)?;
    u8::try_from(pct.min(100)).ok()
}

fn read_root_disk_percent() -> Option<u8> {
    let stats = rustix::fs::statvfs("/").ok()?;
    compute_disk_percent(stats.f_blocks, stats.f_bavail)
}

#[must_use]
pub fn parse_proc_net_dev(content: &str) -> Option<NetCounters> {
    let mut rx_total = 0_u64;
    let mut tx_total = 0_u64;
    let mut active_iface = false;

    for line in content.lines().skip(2) {
        let Some((iface_raw, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = iface_raw.trim();
        if iface.is_empty() || iface == "lo" {
            continue;
        }
        let mut fields = rest
            .split_whitespace()
            .filter_map(|tok| tok.parse::<u64>().ok());
        let Some(rx_bytes) = fields.next() else {
            continue;
        };
        let Some(tx_bytes) = fields.nth(7) else {
            continue;
        };
        rx_total = rx_total.saturating_add(rx_bytes);
        tx_total = tx_total.saturating_add(tx_bytes);
        if rx_bytes > 0 || tx_bytes > 0 {
            active_iface = true;
        }
    }

    let state = if active_iface {
        NetworkConnectionState::Connected
    } else {
        NetworkConnectionState::Disconnected
    };
    Some(NetCounters {
        rx_bytes: rx_total,
        tx_bytes: tx_total,
        state,
    })
}

#[must_use]
pub fn compute_net_kib_per_sec(
    previous: NetCounters,
    current: NetCounters,
    elapsed_ms: u64,
) -> (u32, u32) {
    if elapsed_ms == 0 {
        return (0, 0);
    }
    let rx_delta = current.rx_bytes.saturating_sub(previous.rx_bytes);
    let tx_delta = current.tx_bytes.saturating_sub(previous.tx_bytes);
    let rx_kib_s = rx_delta
        .saturating_mul(1000)
        .checked_div(elapsed_ms.saturating_mul(KIB_PER_MIB))
        .unwrap_or(0);
    let tx_kib_s = tx_delta
        .saturating_mul(1000)
        .checked_div(elapsed_ms.saturating_mul(KIB_PER_MIB))
        .unwrap_or(0);
    (
        u32::try_from(rx_kib_s).unwrap_or(u32::MAX),
        u32::try_from(tx_kib_s).unwrap_or(u32::MAX),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcSnapshotEntry {
    pub pid: u32,
    pub name: String,
    pub uid: Option<u32>,
    pub cpu_ticks: u64,
    pub rss_mib: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalValidationError {
    InvalidPid(u32),
    SelfSignalBlocked(u32),
    MissingProcessOwner(u32),
    UnauthorizedOwner {
        pid: u32,
        expected_uid: u32,
        actual_uid: u32,
    },
}

impl std::fmt::Display for SignalValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPid(pid) => write!(f, "refusing to signal protected or invalid PID {pid}"),
            Self::SelfSignalBlocked(pid) => {
                write!(f, "refusing to signal aetherd process itself (PID {pid})")
            }
            Self::MissingProcessOwner(pid) => {
                write!(f, "unable to verify owner UID for PID {pid}")
            }
            Self::UnauthorizedOwner {
                pid,
                expected_uid,
                actual_uid,
            } => write!(
                f,
                "PID {pid} belongs to UID {actual_uid}, expected UID {expected_uid}"
            ),
        }
    }
}

impl std::error::Error for SignalValidationError {}

pub fn validate_sigterm_target(
    pid: u32,
    target_uid: Option<u32>,
    owner_uid: u32,
    self_pid: u32,
) -> Result<(), SignalValidationError> {
    if pid <= 1 {
        return Err(SignalValidationError::InvalidPid(pid));
    }
    if pid == self_pid {
        return Err(SignalValidationError::SelfSignalBlocked(pid));
    }
    let Some(actual_uid) = target_uid else {
        return Err(SignalValidationError::MissingProcessOwner(pid));
    };
    if actual_uid != owner_uid {
        return Err(SignalValidationError::UnauthorizedOwner {
            pid,
            expected_uid: owner_uid,
            actual_uid,
        });
    }
    Ok(())
}

#[must_use]
pub fn parse_proc_stat_entry(stat_line: &str) -> Option<(String, u64)> {
    let open = stat_line.find('(')?;
    let close = stat_line.rfind(')')?;
    if close <= open {
        return None;
    }
    let comm = stat_line[open + 1..close].trim().to_owned();
    let tail = stat_line.get(close + 1..)?.trim();
    let fields: Vec<&str> = tail.split_whitespace().collect();
    let utime = fields.get(11)?.parse::<u64>().ok()?;
    let stime = fields.get(12)?.parse::<u64>().ok()?;
    Some((comm, utime.saturating_add(stime)))
}

#[must_use]
pub fn parse_proc_status_uid_and_rss_kib(status_text: &str) -> (Option<u32>, u32) {
    let mut uid = None;
    let mut rss_kib = 0u32;
    for line in status_text.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            uid = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u32>().ok());
        } else if let Some(rest) = line.strip_prefix("VmRSS:") {
            rss_kib = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
        }
    }
    (uid, rss_kib)
}

#[must_use]
pub fn collect_proc_entries_from_dir(proc_root: &Path) -> Vec<ProcSnapshotEntry> {
    let Ok(entries) = fs::read_dir(proc_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let proc_dir = entry.path();
        let Ok(stat_raw) = fs::read_to_string(proc_dir.join("stat")) else {
            continue;
        };
        let Some((name, cpu_ticks)) = parse_proc_stat_entry(&stat_raw) else {
            continue;
        };
        let status_raw = fs::read_to_string(proc_dir.join("status")).unwrap_or_default();
        let (uid, rss_kib) = parse_proc_status_uid_and_rss_kib(&status_raw);
        out.push(ProcSnapshotEntry {
            pid,
            name,
            uid,
            cpu_ticks,
            rss_mib: rss_kib / 1024,
        });
    }
    out
}

#[must_use]
pub fn select_top_processes_by_cpu(
    entries: &[ProcSnapshotEntry],
    limit: usize,
) -> Vec<ProcSnapshotEntry> {
    let mut sorted = entries.to_vec();
    sorted.sort_by(|a, b| {
        b.cpu_ticks
            .cmp(&a.cpu_ticks)
            .then_with(|| b.rss_mib.cmp(&a.rss_mib))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    sorted.truncate(limit);
    sorted
}

#[must_use]
pub fn select_top_processes_by_ram(
    entries: &[ProcSnapshotEntry],
    limit: usize,
) -> Vec<ProcSnapshotEntry> {
    let mut sorted = entries.to_vec();
    sorted.sort_by(|a, b| {
        b.rss_mib
            .cmp(&a.rss_mib)
            .then_with(|| b.cpu_ticks.cmp(&a.cpu_ticks))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    sorted.truncate(limit);
    sorted
}

#[must_use]
pub fn parse_proc_diskstats(body: &str) -> Vec<aether_protocol::DiskIoSummary> {
    let mut out = Vec::new();
    for line in body.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }
        let dev = fields[2];
        if !is_primary_block_device(dev) {
            continue;
        }
        let Ok(sectors_read) = fields[5].parse::<u64>() else {
            continue;
        };
        let Ok(sectors_written) = fields[9].parse::<u64>() else {
            continue;
        };
        out.push(aether_protocol::DiskIoSummary {
            device: dev.to_owned(),
            sectors_read,
            sectors_written,
            read_mib: sectors_read / 2048,
            written_mib: sectors_written / 2048,
        });
    }
    out
}

fn is_primary_block_device(dev: &str) -> bool {
    if dev.starts_with("loop") || dev.starts_with("ram") || dev.starts_with("dm-") {
        return false;
    }
    if let Some(rest) = dev.strip_prefix("nvme") {
        return !rest.contains('p');
    }
    if dev.starts_with("sd") || dev.starts_with("vd") || dev.starts_with("hd") {
        return dev.bytes().all(|b| b.is_ascii_alphabetic());
    }
    false
}

#[must_use]
pub fn parse_smartctl_json(device: &str, json_body: &str) -> aether_protocol::NvmeSmartSummary {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_body) else {
        return unavailable_nvme_smart(device);
    };
    let Some(log) = val.get("nvme_smart_health_information_log") else {
        return unavailable_nvme_smart(device);
    };
    let temperature_c = log
        .get("temperature")
        .and_then(serde_json::Value::as_i64)
        .and_then(|v| i16::try_from(v).ok());
    let percentage_used = log
        .get("percentage_used")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u8::try_from(v.min(100)).ok());
    let power_on_hours = log
        .get("power_on_hours")
        .and_then(serde_json::Value::as_u64);
    let critical_warning = log
        .get("critical_warning")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u8::try_from(v.min(255)).ok());

    aether_protocol::NvmeSmartSummary {
        device: device.to_owned(),
        available: true,
        temperature_c,
        percentage_used,
        power_on_hours,
        critical_warning,
    }
}

#[must_use]
pub fn unavailable_nvme_smart(device: &str) -> aether_protocol::NvmeSmartSummary {
    aether_protocol::NvmeSmartSummary {
        device: device.to_owned(),
        available: false,
        temperature_c: None,
        percentage_used: None,
        power_on_hours: None,
        critical_warning: None,
    }
}

#[cfg(test)]
mod advanced_telemetry_tests {
    use super::*;

    #[test]
    fn parses_proc_stat_with_spaces_and_parens_and_status_uid_rss() {
        let stat = "4242 (Web Content (1)) S 1 4242 4242 0 -1 4194304 100 0 0 0 1200 350 0 0 20 0 1 0 12345 0 0";
        let parsed = parse_proc_stat_entry(stat);
        assert_eq!(parsed, Some(("Web Content (1)".to_owned(), 1550)));

        let status = "Name:\tfirefox\nUid:\t1000\t1000\t1000\t1000\nVmRSS:\t   524288 kB\n";
        assert_eq!(
            parse_proc_status_uid_and_rss_kib(status),
            (Some(1000), 524_288)
        );
    }

    #[test]
    fn ranks_top_5_processes_by_cpu_and_ram_independently() {
        let entries = vec![
            ProcSnapshotEntry {
                pid: 10,
                name: "a".into(),
                uid: Some(1000),
                cpu_ticks: 100,
                rss_mib: 50,
            },
            ProcSnapshotEntry {
                pid: 11,
                name: "b".into(),
                uid: Some(1000),
                cpu_ticks: 500,
                rss_mib: 20,
            },
            ProcSnapshotEntry {
                pid: 12,
                name: "c".into(),
                uid: Some(1000),
                cpu_ticks: 20,
                rss_mib: 900,
            },
            ProcSnapshotEntry {
                pid: 13,
                name: "d".into(),
                uid: Some(1000),
                cpu_ticks: 300,
                rss_mib: 400,
            },
            ProcSnapshotEntry {
                pid: 14,
                name: "e".into(),
                uid: Some(1000),
                cpu_ticks: 400,
                rss_mib: 300,
            },
            ProcSnapshotEntry {
                pid: 15,
                name: "f".into(),
                uid: Some(1000),
                cpu_ticks: 250,
                rss_mib: 600,
            },
        ];
        let top_cpu = select_top_processes_by_cpu(&entries, 5);
        assert_eq!(top_cpu.len(), 5);
        assert_eq!(top_cpu[0].pid, 11);
        assert_eq!(top_cpu[1].pid, 14);

        let top_ram = select_top_processes_by_ram(&entries, 5);
        assert_eq!(top_ram.len(), 5);
        assert_eq!(top_ram[0].pid, 12);
        assert_eq!(top_ram[1].pid, 15);
    }

    #[test]
    fn parses_proc_diskstats_and_smartctl_json_cleanly() {
        let diskstats = "\
   7       0 loop0 0 0 0 0 0 0 0 0 0 0 0
 259       0 nvme0n1 100 0 4096 0 200 0 8192 0 0 0 0
 259       1 nvme0n1p1 100 0 4096 0 200 0 8192 0 0 0 0
   8       0 sda 10 0 2048 0 5 0 6144 0 0 0 0
   8       1 sda1 10 0 2048 0 5 0 6144 0 0 0 0
";
        let disks = parse_proc_diskstats(diskstats);
        assert_eq!(disks.len(), 2);
        assert_eq!(disks[0].device, "nvme0n1");
        assert_eq!(disks[0].read_mib, 2);
        assert_eq!(disks[0].written_mib, 4);
        assert_eq!(disks[1].device, "sda");
        assert_eq!(disks[1].read_mib, 1);
        assert_eq!(disks[1].written_mib, 3);

        let smart_json = r#"{"nvme_smart_health_information_log":{"critical_warning":0,"temperature":41,"percentage_used":4,"power_on_hours":1250}}"#;
        let smart = parse_smartctl_json("/dev/nvme0n1", smart_json);
        assert!(smart.available);
        assert_eq!(smart.temperature_c, Some(41));
        assert_eq!(smart.percentage_used, Some(4));
        assert_eq!(smart.power_on_hours, Some(1250));
        assert_eq!(smart.critical_warning, Some(0));

        let bad = parse_smartctl_json("/dev/nvme0n1", "not json");
        assert!(!bad.available);
    }

    #[test]
    fn sigterm_validation_blocks_pid_0_1_self_and_other_users() {
        assert_eq!(
            validate_sigterm_target(0, Some(1000), 1000, 999),
            Err(SignalValidationError::InvalidPid(0))
        );
        assert_eq!(
            validate_sigterm_target(1, Some(0), 1000, 999),
            Err(SignalValidationError::InvalidPid(1))
        );
        assert_eq!(
            validate_sigterm_target(999, Some(1000), 1000, 999),
            Err(SignalValidationError::SelfSignalBlocked(999))
        );
        assert_eq!(
            validate_sigterm_target(2500, None, 1000, 999),
            Err(SignalValidationError::MissingProcessOwner(2500))
        );
        assert_eq!(
            validate_sigterm_target(2500, Some(0), 1000, 999),
            Err(SignalValidationError::UnauthorizedOwner {
                pid: 2500,
                expected_uid: 1000,
                actual_uid: 0,
            })
        );
        assert_eq!(validate_sigterm_target(2500, Some(1000), 1000, 999), Ok(()));
    }
}
