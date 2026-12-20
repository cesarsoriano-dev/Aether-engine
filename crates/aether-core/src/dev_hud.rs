//! On-demand Dev HUD inspection: `/proc/net/tcp{,6}` listening ports and local Docker/Podman sockets.
//! Invoked strictly when the user opens the HUD or runs `aetherctl inspect` (0% CPU in idle).

use std::env;
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const TCP_LISTEN_STATE_HEX: &str = "0A";

/// Local TCP socket currently in `LISTEN` state (`0A` in `/proc/net/tcp{,6}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListeningPort {
    pub bind_addr: String,
    pub port: u16,
    pub inode: u64,
}

/// Detected local container runtime Unix socket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerSocketInfo {
    pub runtime: String,
    pub path: PathBuf,
}

/// Snapshot of local developer ports and container sockets collected on demand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevHudSnapshot {
    pub listening_ports: Vec<ListeningPort>,
    pub container_sockets: Vec<ContainerSocketInfo>,
}

/// Collects an on-demand snapshot from `/proc/net/tcp`, `/proc/net/tcp6`, and local container sockets.
#[must_use]
pub fn collect_dev_hud_snapshot() -> DevHudSnapshot {
    let mut listening_ports = Vec::new();
    if let Ok(v4) = fs::read_to_string("/proc/net/tcp") {
        listening_ports.extend(parse_proc_net_tcp(&v4));
    }
    if let Ok(v6) = fs::read_to_string("/proc/net/tcp6") {
        listening_ports.extend(parse_proc_net_tcp(&v6));
    }
    listening_ports.sort_by_key(|entry| (entry.port, entry.inode));
    listening_ports.dedup_by_key(|entry| (entry.bind_addr.clone(), entry.port, entry.inode));

    DevHudSnapshot {
        listening_ports,
        container_sockets: detect_container_sockets(),
    }
}

/// Pure parser for Linux `/proc/net/tcp` and `/proc/net/tcp6` tables returning only `LISTEN` entries.
#[must_use]
pub fn parse_proc_net_tcp(table: &str) -> Vec<ListeningPort> {
    let mut ports = Vec::new();
    for line in table.lines().skip(1) {
        if let Some(entry) = parse_proc_net_line(line) {
            ports.push(entry);
        }
    }
    ports
}

/// Checks standard rootless Podman and Docker Unix socket paths without starting any daemon.
#[must_use]
pub fn detect_container_sockets() -> Vec<ContainerSocketInfo> {
    let mut found = Vec::new();
    if let Ok(runtime_dir) = env::var("XDG_RUNTIME_DIR")
        && !runtime_dir.is_empty()
    {
        let podman = PathBuf::from(runtime_dir)
            .join("podman")
            .join("podman.sock");
        if podman.exists() {
            found.push(ContainerSocketInfo {
                runtime: "podman".to_owned(),
                path: podman,
            });
        }
    }

    let docker = PathBuf::from("/var/run/docker.sock");
    if docker.exists() {
        found.push(ContainerSocketInfo {
            runtime: "docker".to_owned(),
            path: docker,
        });
    }

    found
}

fn parse_proc_net_line(line: &str) -> Option<ListeningPort> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    if fields.len() < 10 {
        return None;
    }
    if fields[3] != TCP_LISTEN_STATE_HEX {
        return None;
    }

    let (addr_hex, port_hex) = fields[1].split_once(':')?;
    let port = u16::from_str_radix(port_hex, 16).ok()?;
    let bind_addr = decode_proc_ip(addr_hex)?;
    let inode = fields[9].parse::<u64>().ok()?;

    Some(ListeningPort {
        bind_addr,
        port,
        inode,
    })
}

fn decode_proc_ip(hex: &str) -> Option<String> {
    match hex.len() {
        8 => {
            let raw = u32::from_str_radix(hex, 16).ok()?;
            Some(Ipv4Addr::from(raw.to_be()).to_string())
        }
        32 => {
            let mut bytes = [0u8; 16];
            for (word_idx, chunk) in hex.as_bytes().chunks_exact(8).enumerate() {
                let word_str = std::str::from_utf8(chunk).ok()?;
                let word = u32::from_str_radix(word_str, 16).ok()?;
                let offset = word_idx * 4;
                bytes[offset..offset + 4].copy_from_slice(&word.to_ne_bytes());
            }
            Some(Ipv6Addr::from(bytes).to_string())
        }
        _ => None,
    }
}
