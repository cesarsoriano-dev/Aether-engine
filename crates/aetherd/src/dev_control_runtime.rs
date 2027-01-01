use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    filter_common_dev_ports, parse_dev_tcp_ports, parse_nmcli_vpn_connections,
    parse_proc_status_uid, parse_tailscale_vpn_summary, plan_vpn_toggle_command,
    sanitize_proc_comm,
};
use aether_protocol::{DevPortEntry, DevPowerSnapshot, VpnBackendKind, VpnConnectionSummary};
use tokio::process::Command;
use tokio::time::timeout;
use zbus::Connection;

const CMD_TIMEOUT: Duration = Duration::from_secs(3);
const POWER_PROFILES_SERVICE: &str = "net.hadess.PowerProfiles";
const POWER_PROFILES_PATH: &str = "/net/hadess/PowerProfiles";
const POWER_PROFILES_IFACE: &str = "net.hadess.PowerProfiles";
const DBUS_PROPERTIES_IFACE: &str = "org.freedesktop.DBus.Properties";

#[must_use]
pub fn parse_socket_inode(link_target: &str) -> Option<u64> {
    let inner = link_target.strip_prefix("socket:[")?.strip_suffix(']')?;
    inner.parse::<u64>().ok()
}

pub fn attach_inode_owners(
    ports: &mut [(DevPortEntry, u64)],
    inode_owners: &HashMap<u64, (u32, String)>,
) {
    for (entry, inode) in ports.iter_mut() {
        if let Some((pid, name)) = inode_owners.get(inode) {
            entry.pid = Some(*pid);
            entry.process_name = Some(name.clone());
        }
    }
}

fn collect_user_socket_inodes(current_uid: u32) -> HashMap<u64, (u32, String)> {
    let mut map = HashMap::new();
    let Ok(proc_entries) = fs::read_dir("/proc") else {
        return map;
    };
    for entry in proc_entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let proc_dir = entry.path();
        let Ok(status) = fs::read_to_string(proc_dir.join("status")) else {
            continue;
        };
        if parse_proc_status_uid(&status) != Some(current_uid) {
            continue;
        }
        let comm = fs::read_to_string(proc_dir.join("comm"))
            .ok()
            .map(|raw| sanitize_proc_comm(&raw))
            .unwrap_or_else(|| "unknown".to_owned());
        let Ok(fd_entries) = fs::read_dir(proc_dir.join("fd")) else {
            continue;
        };
        for fd in fd_entries.flatten() {
            let Ok(target) = fs::read_link(fd.path()) else {
                continue;
            };
            if let Some(inode) = target.to_str().and_then(parse_socket_inode) {
                map.entry(inode).or_insert_with(|| (pid, comm.clone()));
            }
        }
    }
    map
}

#[must_use]
pub fn collect_active_dev_ports(current_uid: u32, custom_ports: &[u16]) -> Vec<DevPortEntry> {
    let mut raw_ports = Vec::new();
    if let Ok(v4) = fs::read_to_string(Path::new("/proc/net/tcp")) {
        raw_ports.extend(parse_dev_tcp_ports(&v4, false));
    }
    if let Ok(v6) = fs::read_to_string(Path::new("/proc/net/tcp6")) {
        raw_ports.extend(parse_dev_tcp_ports(&v6, true));
    }
    let owners = collect_user_socket_inodes(current_uid);
    attach_inode_owners(&mut raw_ports, &owners);
    let entries: Vec<DevPortEntry> = raw_ports.into_iter().map(|(entry, _)| entry).collect();
    filter_common_dev_ports(&entries, custom_ports)
}

async fn run_bounded_command(argv: &[String], max_wait: Duration) -> Option<String> {
    let (program, args) = argv.split_first()?;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let child = cmd.spawn().ok()?;
    let output = timeout(max_wait, child.wait_with_output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

pub async fn probe_vpn_connections() -> Vec<VpnConnectionSummary> {
    let mut out = Vec::new();
    let nmcli_argv: Vec<String> = [
        "nmcli",
        "-t",
        "-f",
        "NAME,UUID,TYPE,STATE",
        "connection",
        "show",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    if let Some(stdout) = run_bounded_command(&nmcli_argv, CMD_TIMEOUT).await {
        out.extend(parse_nmcli_vpn_connections(&stdout));
    }
    let tailscale_argv: Vec<String> = ["tailscale", "status", "--json"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    if let Some(stdout) = run_bounded_command(&tailscale_argv, CMD_TIMEOUT).await
        && let Some(summary) = parse_tailscale_vpn_summary(&stdout)
    {
        out.push(summary);
    }
    out
}

pub async fn read_dbus_power_profile(fallback: &str) -> String {
    let Ok(connection) = Connection::system().await else {
        return fallback.to_owned();
    };
    let reply = timeout(
        CMD_TIMEOUT,
        connection.call_method(
            Some(POWER_PROFILES_SERVICE),
            POWER_PROFILES_PATH,
            Some(DBUS_PROPERTIES_IFACE),
            "Get",
            &(POWER_PROFILES_IFACE, "ActiveProfile"),
        ),
    )
    .await;
    if let Ok(Ok(msg)) = reply
        && let Ok(val) = msg.body().deserialize::<zbus::zvariant::OwnedValue>()
        && let Ok(profile) = String::try_from(val)
        && !profile.is_empty()
    {
        return profile;
    }
    fallback.to_owned()
}

pub async fn collect_dev_power_snapshot(
    current_uid: u32,
    fallback_profile: &str,
) -> DevPowerSnapshot {
    let fallback = fallback_profile.to_owned();
    let (power_profile, vpn_connections, active_dev_ports) = tokio::join!(
        read_dbus_power_profile(&fallback),
        probe_vpn_connections(),
        async move {
            tokio::task::spawn_blocking(move || collect_active_dev_ports(current_uid, &[]))
                .await
                .unwrap_or_default()
        }
    );
    DevPowerSnapshot {
        power_profile,
        vpn_connections,
        active_dev_ports,
    }
}

pub async fn execute_vpn_toggle(
    backend: VpnBackendKind,
    target: &str,
    enable: bool,
    current_uid: u32,
    fallback_profile: &str,
) -> Result<DevPowerSnapshot, String> {
    let argv = plan_vpn_toggle_command(backend, target, enable).map_err(|err| err.to_string())?;
    let _ = run_bounded_command(&argv, CMD_TIMEOUT)
        .await
        .ok_or_else(|| format!("VPN command failed or timed out for backend {backend:?}"))?;
    Ok(collect_dev_power_snapshot(current_uid, fallback_profile).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_socket_inodes_and_attaches_owner_metadata() {
        assert_eq!(parse_socket_inode("socket:[42424]"), Some(42424));
        assert_eq!(parse_socket_inode("pipe:[123]"), None);
        assert_eq!(parse_socket_inode("socket:[not-a-num]"), None);

        let mut ports = vec![(
            DevPortEntry {
                port: 5173,
                bind_addr: "127.0.0.1".to_owned(),
                ipv6: false,
                process_name: None,
                pid: None,
            },
            42424,
        )];
        let mut owners = HashMap::new();
        owners.insert(42424, (1337, "node".to_owned()));
        attach_inode_owners(&mut ports, &owners);
        assert_eq!(ports[0].0.pid, Some(1337));
        assert_eq!(ports[0].0.process_name.as_deref(), Some("node"));
    }

    #[tokio::test]
    async fn run_bounded_command_degrades_gracefully_for_missing_binary() {
        let argv = vec!["aether-nonexistent-vpn-bin-xyz".to_owned()];
        assert!(run_bounded_command(&argv, CMD_TIMEOUT).await.is_none());
    }

    #[tokio::test]
    async fn execute_vpn_toggle_rejects_flag_injection() {
        let result = execute_vpn_toggle(
            VpnBackendKind::NetworkManager,
            "--help",
            true,
            1000,
            "balanced",
        )
        .await;
        assert!(result.is_err());
    }
}
