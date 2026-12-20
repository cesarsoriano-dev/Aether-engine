//! On-demand (Zero-Idle) system process & network interface inspection for widget popovers.

use std::process::Stdio;

use aether_protocol::{NetworkDetailSnapshot, ProcessMetricEntry};
use tokio::process::Command;

/// Collects the top 5 CPU/memory processes on demand via `ps`.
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

/// Pure parser for `ps -eo pid=,comm=,%cpu=,rss= --sort=-%cpu` output.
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

/// Collects the active non-loopback interface name, IPv4 address, and Wi-Fi SSID on demand.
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

/// Pure parser for `ip -4 -o addr show up scope global` output.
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
