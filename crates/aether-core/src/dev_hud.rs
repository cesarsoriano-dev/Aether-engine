use std::env;
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};

use aether_protocol::{
    DevHudGitStatus, DevHudPayload, IpcEvent, IpcEventPayload, MAX_IPC_FRAME_BYTES, encode_ndjson,
};
use serde::{Deserialize, Serialize};

const TCP_LISTEN_STATE_HEX: &str = "0A";
pub const MAX_DEV_HUD_PORTS: usize = 12;
pub const SAFE_DEV_HUD_IPC_BYTES: usize = MAX_IPC_FRAME_BYTES - 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListeningPort {
    pub bind_addr: String,
    pub port: u16,
    pub inode: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerSocketInfo {
    pub runtime: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevHudSnapshot {
    pub listening_ports: Vec<ListeningPort>,
    pub container_sockets: Vec<ContainerSocketInfo>,
}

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

#[must_use]
pub fn validate_repo_dir(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    !raw.is_empty() && !raw.chars().any(char::is_control) && path.join(".git").exists()
}

#[must_use]
pub fn parse_git_status_porcelain_branch(repo_name: &str, output: &str) -> DevHudGitStatus {
    let mut branch = String::from("HEAD");
    let mut dirty_count: u32 = 0;
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("# branch.head ") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                branch = if trimmed == "(detached)" {
                    "detached".to_owned()
                } else {
                    trimmed.chars().take(64).collect()
                };
            }
        } else if !line.is_empty() && !line.starts_with('#') {
            dirty_count = dirty_count.saturating_add(1);
        }
    }
    DevHudGitStatus {
        repo_name: repo_name.chars().take(48).collect(),
        branch,
        dirty_count,
    }
}

#[must_use]
pub fn parse_container_ps_count(output: &str) -> u32 {
    let count = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

pub fn truncate_dev_hud_for_ipc(payload: &mut DevHudPayload) {
    payload.listening_ports.truncate(MAX_DEV_HUD_PORTS);
    while !payload.listening_ports.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::DevHudSnapshotUpdated {
                snapshot: payload.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|f| f.len() <= SAFE_DEV_HUD_IPC_BYTES) {
            break;
        }
        let _ = payload.listening_ports.pop();
    }
}

#[cfg(test)]
mod tests {
    use aether_protocol::DevHudPortEntry;

    use super::*;

    #[test]
    fn parses_git_porcelain_v2_branch_and_dirty_count() {
        let sample = "\
# branch.oid 1234567890abcdef\n\
# branch.head feat/p1-dev-hud\n\
1 .M N... 100644 100644 100644 abc def src/lib.rs\n\
? untracked.txt\n";
        let status = parse_git_status_porcelain_branch("aether-engine", sample);
        assert_eq!(status.repo_name, "aether-engine");
        assert_eq!(status.branch, "feat/p1-dev-hud");
        assert_eq!(status.dirty_count, 2);

        let detached = parse_git_status_porcelain_branch("repo", "# branch.head (detached)\n");
        assert_eq!(detached.branch, "detached");
        assert_eq!(detached.dirty_count, 0);
    }

    #[test]
    fn parses_container_ps_count_ignoring_blank_lines() {
        assert_eq!(parse_container_ps_count("a1b2\n\nc3d4\n"), 2);
        assert_eq!(parse_container_ps_count("  \n"), 0);
    }

    #[test]
    fn truncates_dev_hud_ports_within_safe_ipc_frame() -> Result<(), Box<dyn std::error::Error>> {
        let mut payload = DevHudPayload {
            listening_ports: (1..=40u16)
                .map(|port| DevHudPortEntry {
                    bind_addr: "127.0.0.1".to_owned(),
                    port: 3000 + port,
                })
                .collect(),
            containers: Vec::new(),
            git: None,
        };
        truncate_dev_hud_for_ipc(&mut payload);
        assert!(payload.listening_ports.len() <= MAX_DEV_HUD_PORTS);
        let frame = encode_ndjson(&IpcEvent::new(
            1,
            IpcEventPayload::DevHudSnapshotUpdated { snapshot: payload },
        ))?;
        assert!(frame.len() <= MAX_IPC_FRAME_BYTES);
        Ok(())
    }
}
