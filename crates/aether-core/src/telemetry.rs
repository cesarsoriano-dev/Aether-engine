//! Lightweight Linux `/proc` and `/sys/class/hwmon` hardware telemetry reader
//! (CPU %, RAM MiB/%, CPU °C, and RTD3-safe GPU °C).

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

/// Cumulative CPU jiffies parsed from `/proc/stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuCounters {
    pub total: u64,
    pub idle: u64,
}

/// Instantaneous RAM usage parsed from `/proc/meminfo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryUsage {
    pub used_mib: u32,
    pub total_mib: u32,
    pub percent: u8,
}

/// Aggregate non-loopback network byte counters parsed from `/proc/net/dev`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetCounters {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub state: NetworkConnectionState,
}

/// Stateful collector computing CPU delta %, RAM, thermals, disk %, and `/proc/net/dev` KiB/s.
#[derive(Debug, Default)]
pub struct SystemMetricsCollector {
    previous_cpu: Option<CpuCounters>,
    previous_net: Option<(NetCounters, Instant)>,
    cached_disk_percent: Option<u8>,
    ticks_since_disk_refresh: u8,
}

impl SystemMetricsCollector {
    /// Creates a new telemetry collector.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            previous_cpu: None,
            previous_net: None,
            cached_disk_percent: None,
            ticks_since_disk_refresh: DISK_REFRESH_INTERVAL_TICKS,
        }
    }

    /// Reads current CPU %, RAM, CPU temperature, RTD3-safe GPU state/temperature, and cached disk %.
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

/// Parses the aggregate `cpu ` line from `/proc/stat`.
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

/// Computes integer CPU utilization percentage (`0..=100`) between two `/proc/stat` samples.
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

/// Parses `MemTotal` and `MemAvailable` from `/proc/meminfo` into MiB and percentage.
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

/// Reads temperature in degrees Celsius from the first matching driver in `hwmon_root`.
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

/// Checks whether an NVIDIA PCI GPU is currently awake (`runtime_status == "active"`).
/// Prevents polling `nvidia-smi` from waking a sleeping RTD3 D3cold laptop dGPU.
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

/// Computes root filesystem utilization percentage (`0..=100`) from `statvfs` block counts.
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

/// Parses aggregate non-loopback RX/TX byte counters from `/proc/net/dev`.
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
        // Skip rx packets..multicast (7 columns) to reach tx_bytes (column 8).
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

/// Computes `(rx_kib_s, tx_kib_s)` from two `/proc/net/dev` snapshots separated by `elapsed_ms`.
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
