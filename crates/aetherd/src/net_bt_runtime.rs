use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use aether_core::{
    BluetoothDevice, BluetoothState, ExternalManagerKind, MAX_BLUETOOTH_DEVICES, NetBtError,
    NetworkState, merge_upower_batteries_into_bt, parse_bluetoothctl_devices,
    parse_bluetoothctl_info, parse_bluetoothctl_show, parse_nmcli_general_and_device,
    parse_nmcli_saved_wifi_connections, parse_nmcli_wifi_list, sort_and_truncate_bluetooth_state,
    truncate_network_state_for_ipc, validate_iface_or_ssid, validate_mac_address, validate_ssid,
};
use tokio::process::Command;
use zeroize::Zeroizing;

pub const BT_SCAN_HARD_TIMEOUT: Duration = Duration::from_secs(10);
pub const BT_SCAN_REFRESH_INTERVAL: Duration = Duration::from_millis(2500);
const STATUS_CMD_TIMEOUT: Duration = Duration::from_secs(6);
const RESCAN_CMD_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_CMD_TIMEOUT: Duration = Duration::from_secs(15);
const SECRET_FILE_MODE: u32 = 0o600;
const RUNTIME_DIR_MODE: u32 = 0o700;

static SECRET_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

struct EphemeralSecretFile {
    path: PathBuf,
    byte_len: usize,
}

impl EphemeralSecretFile {
    fn create(content: &Zeroizing<String>) -> Result<Self, NetBtError> {
        let base_dir = resolve_secret_dir()?;
        fs::create_dir_all(&base_dir).map_err(|err| {
            NetBtError::CommandFailed(format!("failed to prepare runtime dir: {err}"))
        })?;
        let _ = fs::set_permissions(&base_dir, fs::Permissions::from_mode(RUNTIME_DIR_MODE));

        let pid = std::process::id();
        let seq = SECRET_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = base_dir.join(format!(".nm-secret-{pid}-{seq}.conf"));

        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(SECRET_FILE_MODE)
            .open(&path)
            .map_err(|err| {
                NetBtError::CommandFailed(format!("failed to create secret file: {err}"))
            })?;
        let _ = file.set_permissions(fs::Permissions::from_mode(SECRET_FILE_MODE));
        let bytes = content.as_bytes();
        if let Err(err) = file.write_all(bytes) {
            let _ = fs::remove_file(&path);
            return Err(NetBtError::CommandFailed(format!(
                "failed to write secret file: {err}"
            )));
        }
        let _ = file.sync_all();
        Ok(Self {
            path,
            byte_len: bytes.len(),
        })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for EphemeralSecretFile {
    fn drop(&mut self) {
        if let Ok(mut file) = OpenOptions::new().write(true).open(&self.path) {
            let zeros = vec![0u8; self.byte_len.max(64)];
            let _ = file.write_all(&zeros);
            let _ = file.sync_all();
        }
        let _ = fs::remove_file(&self.path);
    }
}

fn resolve_secret_dir() -> Result<PathBuf, NetBtError> {
    if let Ok(runtime) = env::var("XDG_RUNTIME_DIR")
        && !runtime.is_empty()
    {
        return Ok(PathBuf::from(runtime).join("aether"));
    }
    Err(NetBtError::Unavailable(
        "XDG_RUNTIME_DIR is not set".to_owned(),
    ))
}

async fn run_cmd_capture(
    program: &str,
    args: &[&str],
    timeout_dur: Duration,
) -> Result<(bool, String, String), NetBtError> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let fut = cmd.output();
    let result = tokio::time::timeout(timeout_dur, fut)
        .await
        .map_err(|_| NetBtError::Timeout(format!("{program} timed out")))?;

    let output = result.map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            NetBtError::Unavailable(format!("{program} is not installed"))
        } else {
            NetBtError::CommandFailed(format!("{program} failed: {err}"))
        }
    })?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    Ok((output.status.success(), stdout, stderr))
}

fn sanitize_error_text(raw: &str, secret: Option<&Zeroizing<String>>) -> String {
    let mut cleaned = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if let Some(pw) = secret
        && !pw.is_empty()
    {
        cleaned = cleaned.replace(pw.as_str(), "[REDACTED]");
    }
    if cleaned.len() > 220 {
        cleaned.truncate(220);
    }
    cleaned
}

pub async fn query_bluetooth_state(scanning_active: bool) -> BluetoothState {
    let show = match run_cmd_capture("bluetoothctl", &["show"], STATUS_CMD_TIMEOUT).await {
        Ok((_, stdout, stderr)) => {
            if stdout.contains("No default controller") || stderr.contains("No default controller")
            {
                return BluetoothState {
                    available: false,
                    error: Some("No Bluetooth adapter available".to_owned()),
                    ..BluetoothState::default()
                };
            }
            parse_bluetoothctl_show(&stdout)
        }
        Err(err) => {
            return BluetoothState {
                available: false,
                error: Some(err.to_string()),
                ..BluetoothState::default()
            };
        }
    };

    if !show.available {
        return BluetoothState {
            available: false,
            error: Some("BlueZ controller unavailable".to_owned()),
            ..BluetoothState::default()
        };
    }

    let mut state = BluetoothState {
        available: true,
        powered: show.powered,
        scanning: scanning_active || show.scanning,
        adapter_name: show.adapter_name,
        devices: Vec::new(),
        peripherals: Vec::new(),
        error: None,
    };

    let upower = crate::net_bt_v2_runtime::query_upower_peripheral_batteries().await;

    if !state.powered {
        merge_upower_batteries_into_bt(&mut state, &upower);
        return state;
    }

    let Ok((_, dev_stdout, _)) =
        run_cmd_capture("bluetoothctl", &["devices"], STATUS_CMD_TIMEOUT).await
    else {
        return state;
    };

    let entries = parse_bluetoothctl_devices(&dev_stdout);
    let mut devices = Vec::with_capacity(entries.len().min(MAX_BLUETOOTH_DEVICES));
    for entry in entries.into_iter().take(MAX_BLUETOOTH_DEVICES + 8) {
        let details = match run_cmd_capture(
            "bluetoothctl",
            &["info", &entry.mac],
            Duration::from_secs(3),
        )
        .await
        {
            Ok((_, info_out, _)) => parse_bluetoothctl_info(&info_out),
            Err(_) => Default::default(),
        };
        let resolved_name = details
            .name_override
            .filter(|n| !n.is_empty())
            .unwrap_or(entry.name);
        devices.push(BluetoothDevice {
            mac: entry.mac,
            name: resolved_name,
            kind: details.kind,
            paired: details.paired,
            connected: details.connected,
            trusted: details.trusted,
            battery_percent: details.battery_percent,
            rssi: details.rssi,
        });
    }

    state.devices = devices;
    merge_upower_batteries_into_bt(&mut state, &upower);
    sort_and_truncate_bluetooth_state(&mut state);
    state
}

pub async fn set_bluetooth_power(powered: bool) -> Result<(), NetBtError> {
    let arg = if powered { "on" } else { "off" };
    let (ok, stdout, stderr) =
        run_cmd_capture("bluetoothctl", &["power", arg], STATUS_CMD_TIMEOUT).await?;
    if !ok {
        let msg = sanitize_error_text(if stderr.is_empty() { &stdout } else { &stderr }, None);
        return Err(NetBtError::CommandFailed(if msg.is_empty() {
            format!("failed to set Bluetooth power {arg}")
        } else {
            msg
        }));
    }
    Ok(())
}

pub async fn stop_bluetooth_scan_command() {
    let _ = run_cmd_capture("bluetoothctl", &["scan", "off"], Duration::from_secs(3)).await;
}

pub fn spawn_bluetooth_scan_process() -> Result<tokio::process::Child, NetBtError> {
    let secs = BT_SCAN_HARD_TIMEOUT.as_secs().to_string();
    Command::new("bluetoothctl")
        .args(["--timeout", &secs, "scan", "on"])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                NetBtError::Unavailable("bluetoothctl is not installed".to_owned())
            } else {
                NetBtError::CommandFailed(format!("failed to start Bluetooth scan: {err}"))
            }
        })
}

pub async fn run_bluetooth_device_action(raw_mac: &str, action: &str) -> Result<(), NetBtError> {
    let mac = validate_mac_address(raw_mac)?;
    let timeout = if action == "connect" || action == "pair" {
        CONNECT_CMD_TIMEOUT
    } else {
        STATUS_CMD_TIMEOUT
    };
    let (ok, stdout, stderr) = run_cmd_capture("bluetoothctl", &[action, &mac], timeout).await?;
    let combined = format!("{stdout}\n{stderr}");
    let lower = combined.to_ascii_lowercase();
    if !ok || lower.contains("failed to ") || lower.contains("not available") {
        let msg = sanitize_error_text(&combined, None);
        if lower.contains("not available") || lower.contains("not found") {
            return Err(NetBtError::NotFound(msg));
        }
        if lower.contains("authentication") || lower.contains("pin") {
            return Err(NetBtError::AuthFailed(msg));
        }
        return Err(NetBtError::CommandFailed(if msg.is_empty() {
            format!("Bluetooth {action} failed")
        } else {
            msg
        }));
    }
    if action == "pair" {
        let _ = run_cmd_capture("bluetoothctl", &["trust", &mac], STATUS_CMD_TIMEOUT).await;
    }
    Ok(())
}

pub async fn query_network_state(rescan: bool) -> NetworkState {
    let radio_out = match run_cmd_capture("nmcli", &["-t", "-f", "WIFI", "g"], STATUS_CMD_TIMEOUT)
        .await
    {
        Ok((true, stdout, _)) => stdout,
        Ok((false, stdout, stderr)) => {
            let msg = sanitize_error_text(if stderr.is_empty() { &stdout } else { &stderr }, None);
            return NetworkState {
                available: false,
                error: Some(if msg.is_empty() {
                    "NetworkManager unavailable".to_owned()
                } else {
                    msg
                }),
                ..NetworkState::default()
            };
        }
        Err(err) => {
            return NetworkState {
                available: false,
                error: Some(err.to_string()),
                ..NetworkState::default()
            };
        }
    };

    let dev_show_out = run_cmd_capture(
        "nmcli",
        &[
            "-t",
            "-f",
            "GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,IP4.ADDRESS",
            "dev",
            "show",
        ],
        STATUS_CMD_TIMEOUT,
    )
    .await
    .map(|(_, out, _)| out)
    .unwrap_or_default();

    let summary = parse_nmcli_general_and_device(&radio_out, &dev_show_out);

    let saved_out = run_cmd_capture(
        "nmcli",
        &["-t", "-f", "NAME,TYPE", "connection", "show"],
        STATUS_CMD_TIMEOUT,
    )
    .await
    .map(|(_, out, _)| out)
    .unwrap_or_default();
    let saved_ssids = parse_nmcli_saved_wifi_connections(&saved_out);

    let (networks, scan_error) = if summary.wifi_enabled {
        query_wifi_networks(rescan, &saved_ssids).await
    } else {
        (Vec::new(), None)
    };
    let vpn_profiles = crate::net_bt_v2_runtime::query_vpn_profiles().await;
    let tailscale = crate::net_bt_v2_runtime::query_tailscale_state().await;

    let mut state = NetworkState {
        available: true,
        wifi_enabled: summary.wifi_enabled,
        scanning: false,
        active_ssid: summary.active_ssid,
        active_iface: summary.active_iface,
        ethernet_connected: summary.ethernet_connected,
        ipv4: summary.ipv4,
        networks,
        vpn_profiles,
        tailscale,
        error: scan_error,
    };
    truncate_network_state_for_ipc(&mut state);
    state
}

async fn query_wifi_networks(
    rescan: bool,
    saved_ssids: &[String],
) -> (Vec<aether_protocol::WifiNetwork>, Option<String>) {
    let rescan_arg = if rescan { "yes" } else { "no" };
    let timeout = if rescan {
        RESCAN_CMD_TIMEOUT
    } else {
        STATUS_CMD_TIMEOUT
    };
    match run_cmd_capture(
        "nmcli",
        &[
            "-t",
            "-f",
            "IN-USE,BSSID,SSID,SIGNAL,BARS,SECURITY",
            "dev",
            "wifi",
            "list",
            "--rescan",
            rescan_arg,
        ],
        timeout,
    )
    .await
    {
        Ok((true, wifi_out, _)) => (parse_nmcli_wifi_list(&wifi_out, saved_ssids), None),
        Ok((false, _, stderr)) => {
            let msg = sanitize_error_text(&stderr, None);
            (Vec::new(), (!msg.is_empty()).then_some(msg))
        }
        Err(err) => (Vec::new(), Some(err.to_string())),
    }
}

pub async fn set_wifi_power(enabled: bool) -> Result<(), NetBtError> {
    let arg = if enabled { "on" } else { "off" };
    let (ok, stdout, stderr) =
        run_cmd_capture("nmcli", &["radio", "wifi", arg], STATUS_CMD_TIMEOUT).await?;
    if !ok {
        let msg = sanitize_error_text(if stderr.is_empty() { &stdout } else { &stderr }, None);
        return Err(NetBtError::CommandFailed(if msg.is_empty() {
            format!("failed to set Wi-Fi {arg}")
        } else {
            msg
        }));
    }
    Ok(())
}

pub async fn connect_wifi_network(
    raw_ssid: &str,
    password: Option<Zeroizing<String>>,
) -> Result<(), NetBtError> {
    let ssid = validate_ssid(raw_ssid)?;
    let saved_out = run_cmd_capture(
        "nmcli",
        &["-t", "-f", "NAME,TYPE", "connection", "show"],
        STATUS_CMD_TIMEOUT,
    )
    .await
    .map(|(_, out, _)| out)
    .unwrap_or_default();
    let saved_ssids = parse_nmcli_saved_wifi_connections(&saved_out);
    let already_saved = saved_ssids.iter().any(|s| s == &ssid);

    let Some(secret) = password.filter(|pw| !pw.is_empty()) else {
        let (ok, stdout, stderr) = if already_saved {
            run_cmd_capture(
                "nmcli",
                &["-w", "15", "connection", "up", "id", &ssid],
                CONNECT_CMD_TIMEOUT,
            )
            .await?
        } else {
            run_cmd_capture(
                "nmcli",
                &["-w", "15", "device", "wifi", "connect", &ssid],
                CONNECT_CMD_TIMEOUT,
            )
            .await?
        };
        if ok {
            return Ok(());
        }
        return Err(classify_nmcli_connect_error(&stdout, &stderr, None));
    };

    let secret_payload = Zeroizing::new(format!(
        "802-11-wireless-security.psk:{}\n",
        secret.as_str()
    ));
    let secret_file = EphemeralSecretFile::create(&secret_payload)?;
    let secret_path_str = secret_file.path().to_string_lossy().into_owned();

    let mut created_profile = false;
    if !already_saved {
        let (add_ok, add_out, add_err) = run_cmd_capture(
            "nmcli",
            &[
                "connection",
                "add",
                "type",
                "wifi",
                "con-name",
                &ssid,
                "ssid",
                &ssid,
                "wifi-sec.key-mgmt",
                "wpa-psk",
            ],
            STATUS_CMD_TIMEOUT,
        )
        .await?;
        if !add_ok {
            return Err(classify_nmcli_connect_error(
                &add_out,
                &add_err,
                Some(&secret),
            ));
        }
        created_profile = true;
    }

    let (up_ok, up_out, up_err) = run_cmd_capture(
        "nmcli",
        &[
            "-w",
            "15",
            "connection",
            "up",
            "id",
            &ssid,
            "passwd-file",
            &secret_path_str,
        ],
        CONNECT_CMD_TIMEOUT,
    )
    .await?;

    drop(secret_file);

    if up_ok {
        return Ok(());
    }

    if created_profile {
        let _ = run_cmd_capture(
            "nmcli",
            &["connection", "delete", "id", &ssid],
            STATUS_CMD_TIMEOUT,
        )
        .await;
    }
    Err(classify_nmcli_connect_error(
        &up_out,
        &up_err,
        Some(&secret),
    ))
}

fn classify_nmcli_connect_error(
    stdout: &str,
    stderr: &str,
    secret: Option<&Zeroizing<String>>,
) -> NetBtError {
    let raw = if stderr.trim().is_empty() {
        stdout
    } else {
        stderr
    };
    let clean = sanitize_error_text(raw, secret);
    let lower = clean.to_ascii_lowercase();
    if lower.contains("secrets were required")
        || lower.contains("no secrets")
        || lower.contains("password")
        || lower.contains("psk")
        || lower.contains("authentication")
        || lower.contains("802-11-wireless-security")
        || lower.contains("wrong")
    {
        return NetBtError::AuthFailed("Authentication failed: check Wi-Fi password".to_owned());
    }
    if lower.contains("no network with ssid") || lower.contains("not found") {
        return NetBtError::NotFound(clean);
    }
    if lower.contains("not running") {
        return NetBtError::Unavailable(clean);
    }
    NetBtError::CommandFailed(if clean.is_empty() {
        "Wi-Fi connection failed".to_owned()
    } else {
        clean
    })
}

pub async fn disconnect_wifi_target(raw_target: &str) -> Result<(), NetBtError> {
    let target = validate_iface_or_ssid(raw_target)?;
    let (ok, _, _) = run_cmd_capture(
        "nmcli",
        &["-w", "10", "connection", "down", "id", &target],
        CONNECT_CMD_TIMEOUT,
    )
    .await?;
    if ok {
        return Ok(());
    }
    let (dev_ok, stdout, stderr) = run_cmd_capture(
        "nmcli",
        &["-w", "10", "device", "disconnect", &target],
        CONNECT_CMD_TIMEOUT,
    )
    .await?;
    if dev_ok {
        return Ok(());
    }
    let msg = sanitize_error_text(if stderr.is_empty() { &stdout } else { &stderr }, None);
    Err(NetBtError::CommandFailed(if msg.is_empty() {
        "Failed to disconnect network".to_owned()
    } else {
        msg
    }))
}

pub fn spawn_external_manager(manager: ExternalManagerKind) -> Result<(), NetBtError> {
    let binary = match manager {
        ExternalManagerKind::Bluetooth => "blueman-manager",
        ExternalManagerKind::Network => "nm-connection-editor",
    };
    Command::new(binary)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                NetBtError::Unavailable(format!("{binary} is not installed"))
            } else {
                NetBtError::CommandFailed(format!("failed to launch {binary}: {err}"))
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_error_text_redacts_secret_completely() {
        let secret = Zeroizing::new("SuperSecretWiFiPass!99".to_owned());
        let raw = "Error: failed with SuperSecretWiFiPass!99 while connecting";
        let sanitized = sanitize_error_text(raw, Some(&secret));
        assert!(!sanitized.contains("SuperSecretWiFiPass!99"));
        assert!(sanitized.contains("[REDACTED]"));
    }

    #[test]
    fn classifies_nmcli_auth_error_without_leaking_password() {
        let secret = Zeroizing::new("wrongpass123".to_owned());
        let err = classify_nmcli_connect_error(
            "",
            "Error: Connection activation failed: Secrets were required, but not provided (wrongpass123).",
            Some(&secret),
        );
        assert!(matches!(err, NetBtError::AuthFailed(_)));
        assert!(!err.to_string().contains("wrongpass123"));
    }
}
