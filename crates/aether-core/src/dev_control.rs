use aether_protocol::{DevPortEntry, VpnBackendKind, VpnConnectionSummary};
use serde::Deserialize;
use thiserror::Error;

use crate::dev_hud::parse_proc_net_tcp;

pub const DEV_CONTROL_DEFAULT_PORTS: &[u16] = &[
    3000, 3001, 4000, 4200, 5000, 5173, 5432, 6379, 8000, 8080, 8443, 8888, 9000,
];
pub const MAX_VPN_TARGET_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VpnPlanError {
    #[error("no VPN backend selected")]
    UnsupportedBackend,
    #[error("VPN target must not be empty")]
    EmptyTarget,
    #[error("VPN target exceeds maximum length of {max} characters")]
    TargetTooLong { max: usize },
    #[error("VPN target must not start with '-'")]
    LeadingDash,
    #[error("VPN target contains disallowed characters")]
    InvalidCharacters,
}

#[derive(Debug, Clone, Deserialize)]
struct TailscaleSelfNode {
    #[serde(rename = "HostName", default)]
    host_name: String,
}

#[derive(Debug, Clone, Deserialize)]
struct TailscaleExitNodeStatus {
    #[serde(rename = "ID", default)]
    id: String,
    #[serde(rename = "Online", default)]
    online: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct TailscaleStatusDoc {
    #[serde(rename = "BackendState", default)]
    backend_state: String,
    #[serde(rename = "Self", default)]
    self_node: Option<TailscaleSelfNode>,
    #[serde(rename = "ExitNodeStatus", default)]
    exit_node_status: Option<TailscaleExitNodeStatus>,
}

#[must_use]
pub fn parse_dev_tcp_ports(content: &str, ipv6: bool) -> Vec<(DevPortEntry, u64)> {
    parse_proc_net_tcp(content)
        .into_iter()
        .map(|listening| {
            let entry = DevPortEntry {
                port: listening.port,
                bind_addr: listening.bind_addr,
                ipv6,
                process_name: None,
                pid: None,
            };
            (entry, listening.inode)
        })
        .collect()
}

#[must_use]
pub fn filter_common_dev_ports(
    entries: &[DevPortEntry],
    custom_ports: &[u16],
) -> Vec<DevPortEntry> {
    let mut allowed: Vec<u16> = DEV_CONTROL_DEFAULT_PORTS.to_vec();
    for &port in custom_ports {
        if port > 0 && !allowed.contains(&port) {
            allowed.push(port);
        }
    }
    let mut out: Vec<DevPortEntry> = entries
        .iter()
        .filter(|entry| allowed.contains(&entry.port))
        .cloned()
        .collect();
    out.sort_by(|a, b| {
        a.port
            .cmp(&b.port)
            .then_with(|| a.bind_addr.cmp(&b.bind_addr))
    });
    out.dedup_by(|a, b| a.port == b.port && a.bind_addr == b.bind_addr);
    out
}

pub fn sanitize_vpn_target(raw: &str) -> Result<String, VpnPlanError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(VpnPlanError::EmptyTarget);
    }
    if trimmed.chars().count() > MAX_VPN_TARGET_LEN {
        return Err(VpnPlanError::TargetTooLong {
            max: MAX_VPN_TARGET_LEN,
        });
    }
    if trimmed.starts_with('-') {
        return Err(VpnPlanError::LeadingDash);
    }
    let valid = trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | ':' | '@' | '/' | '-'));
    if !valid {
        return Err(VpnPlanError::InvalidCharacters);
    }
    Ok(trimmed.to_owned())
}

fn split_nmcli_escaped_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == ':' {
            fields.push(std::mem::take(&mut current));
            continue;
        }
        current.push(ch);
    }
    fields.push(current);
    fields
}

#[must_use]
pub fn parse_nmcli_vpn_connections(output: &str) -> Vec<VpnConnectionSummary> {
    let mut connections = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let fields = split_nmcli_escaped_fields(trimmed);
        if fields.len() < 4 {
            continue;
        }
        let conn_type = fields[2].trim().to_ascii_lowercase();
        if conn_type != "vpn" && conn_type != "wireguard" {
            continue;
        }
        let state = fields[3].trim().to_ascii_lowercase();
        let active = state == "activated" || state == "activating";
        let name = fields[0].trim().to_owned();
        let id = if fields[1].trim().is_empty() {
            name.clone()
        } else {
            fields[1].trim().to_owned()
        };
        connections.push(VpnConnectionSummary {
            id,
            name,
            backend: VpnBackendKind::NetworkManager,
            active,
            exit_node: None,
        });
    }
    connections
}

#[must_use]
pub fn parse_tailscale_vpn_summary(raw: &str) -> Option<VpnConnectionSummary> {
    let doc: TailscaleStatusDoc = serde_json::from_str(raw).ok()?;
    let active = doc.backend_state.eq_ignore_ascii_case("running");
    let host = doc
        .self_node
        .map(|node| node.host_name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "tailscale".to_owned());
    let exit_node = doc
        .exit_node_status
        .filter(|status| status.online && !status.id.trim().is_empty())
        .map(|status| status.id.trim().to_owned());
    Some(VpnConnectionSummary {
        id: "tailscale".to_owned(),
        name: host,
        backend: VpnBackendKind::Tailscale,
        active,
        exit_node,
    })
}

pub fn plan_vpn_toggle_command(
    backend: VpnBackendKind,
    target: &str,
    enable: bool,
) -> Result<Vec<String>, VpnPlanError> {
    let action = if enable { "up" } else { "down" };
    match backend {
        VpnBackendKind::None => Err(VpnPlanError::UnsupportedBackend),
        VpnBackendKind::NetworkManager => {
            let safe_target = sanitize_vpn_target(target)?;
            Ok(vec![
                "nmcli".to_owned(),
                "connection".to_owned(),
                action.to_owned(),
                safe_target,
            ])
        }
        VpnBackendKind::Tailscale => {
            if !target.trim().is_empty() {
                let _ = sanitize_vpn_target(target)?;
            }
            Ok(vec!["tailscale".to_owned(), action.to_owned()])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipv4_and_ipv6_proc_net_tcp_listen_entries() {
        let v4 = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 0100007F:1435 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 42424 1 0000000000000000 100 0 0 10 0\n\
   1: 0100007F:0050 0100007F:9999 01 00000000:00000000 00:00000000 00000000  1000        0 99999 1 0000000000000000 100 0 0 10 0\n";
        let v6 = "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 00000000000000000000000000000000:0BB8 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 55555 1 0000000000000000 100 0 0 10 0\n";

        let parsed_v4 = parse_dev_tcp_ports(v4, false);
        assert_eq!(parsed_v4.len(), 1);
        assert_eq!(parsed_v4[0].0.port, 5173);
        assert_eq!(parsed_v4[0].0.bind_addr, "127.0.0.1");
        assert!(!parsed_v4[0].0.ipv6);
        assert_eq!(parsed_v4[0].1, 42424);

        let parsed_v6 = parse_dev_tcp_ports(v6, true);
        assert_eq!(parsed_v6.len(), 1);
        assert_eq!(parsed_v6[0].0.port, 3000);
        assert_eq!(parsed_v6[0].0.bind_addr, "::");
        assert!(parsed_v6[0].0.ipv6);
        assert_eq!(parsed_v6[0].1, 55555);
    }

    #[test]
    fn filters_deduplicates_and_sorts_common_and_custom_dev_ports() {
        let entries = vec![
            DevPortEntry {
                port: 8080,
                bind_addr: "0.0.0.0".to_owned(),
                ipv6: false,
                process_name: None,
                pid: None,
            },
            DevPortEntry {
                port: 8080,
                bind_addr: "0.0.0.0".to_owned(),
                ipv6: false,
                process_name: None,
                pid: None,
            },
            DevPortEntry {
                port: 22,
                bind_addr: "0.0.0.0".to_owned(),
                ipv6: false,
                process_name: None,
                pid: None,
            },
            DevPortEntry {
                port: 5432,
                bind_addr: "127.0.0.1".to_owned(),
                ipv6: false,
                process_name: None,
                pid: None,
            },
            DevPortEntry {
                port: 4321,
                bind_addr: "127.0.0.1".to_owned(),
                ipv6: false,
                process_name: None,
                pid: None,
            },
        ];
        let filtered = filter_common_dev_ports(&entries, &[4321]);
        let ports: Vec<u16> = filtered.iter().map(|e| e.port).collect();
        assert_eq!(ports, vec![4321, 5432, 8080]);
    }

    #[test]
    fn parses_nmcli_vpn_and_wireguard_with_escaped_colons() {
        let raw = "Home\\:WG:uuid-wg-1:wireguard:activated\n\
OfficeVPN:uuid-vpn-2:vpn:deactivated\n\
HomeWiFi:uuid-wifi:802-11-wireless:activated\n";
        let conns = parse_nmcli_vpn_connections(raw);
        assert_eq!(conns.len(), 2);
        assert_eq!(conns[0].name, "Home:WG");
        assert_eq!(conns[0].id, "uuid-wg-1");
        assert!(conns[0].active);
        assert_eq!(conns[0].backend, VpnBackendKind::NetworkManager);
        assert_eq!(conns[1].name, "OfficeVPN");
        assert!(!conns[1].active);
    }

    #[test]
    fn parses_tailscale_status_json() {
        let raw = r#"{"BackendState":"Running","Self":{"HostName":"dev-laptop"},"ExitNodeStatus":{"ID":"node-exit-1","Online":true}}"#;
        let summary = parse_tailscale_vpn_summary(raw);
        assert_eq!(
            summary,
            Some(VpnConnectionSummary {
                id: "tailscale".to_owned(),
                name: "dev-laptop".to_owned(),
                backend: VpnBackendKind::Tailscale,
                active: true,
                exit_node: Some("node-exit-1".to_owned()),
            })
        );
        assert_eq!(parse_tailscale_vpn_summary("{invalid"), None);
    }

    #[test]
    fn rejects_flag_injection_and_invalid_vpn_targets() {
        assert_eq!(
            plan_vpn_toggle_command(VpnBackendKind::NetworkManager, "--help", true),
            Err(VpnPlanError::LeadingDash)
        );
        assert_eq!(
            plan_vpn_toggle_command(VpnBackendKind::NetworkManager, "-h", false),
            Err(VpnPlanError::LeadingDash)
        );
        assert_eq!(
            plan_vpn_toggle_command(VpnBackendKind::NetworkManager, "wg0; id", true),
            Err(VpnPlanError::InvalidCharacters)
        );
        assert_eq!(
            plan_vpn_toggle_command(VpnBackendKind::NetworkManager, "", true),
            Err(VpnPlanError::EmptyTarget)
        );
        assert_eq!(
            plan_vpn_toggle_command(VpnBackendKind::None, "wg0", true),
            Err(VpnPlanError::UnsupportedBackend)
        );
    }

    #[test]
    fn plans_safe_nmcli_and_tailscale_commands() {
        assert_eq!(
            plan_vpn_toggle_command(VpnBackendKind::NetworkManager, "work-wg0_2", true),
            Ok(vec![
                "nmcli".to_owned(),
                "connection".to_owned(),
                "up".to_owned(),
                "work-wg0_2".to_owned(),
            ])
        );
        assert_eq!(
            plan_vpn_toggle_command(VpnBackendKind::Tailscale, "tailscale", false),
            Ok(vec!["tailscale".to_owned(), "down".to_owned()])
        );
    }
}
