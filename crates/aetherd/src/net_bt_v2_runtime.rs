use std::collections::HashMap;
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    NetBtError, encode_svg_data_uri, format_wifi_qr_payload, normalize_wifi_qr_security,
    parse_nmcli_vpn_profiles, parse_tailscale_status_json, upower_device_type_name, validate_ssid,
    validate_vpn_profile_id,
};
use aether_protocol::{PeripheralBattery, TailscaleState, VpnProfile};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use zbus::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zeroize::Zeroizing;

const CMD_TIMEOUT: Duration = Duration::from_secs(6);
const VPN_TIMEOUT: Duration = Duration::from_secs(15);
const QR_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_QR_SVG_BYTES: usize = 44 * 1024;
const UPOWER_SERVICE: &str = "org.freedesktop.UPower";
const UPOWER_PATH: &str = "/org/freedesktop/UPower";
const UPOWER_IFACE: &str = "org.freedesktop.UPower";
const UPOWER_DEVICE_IFACE: &str = "org.freedesktop.UPower.Device";
const DBUS_PROPS_IFACE: &str = "org.freedesktop.DBus.Properties";

async fn run_capture(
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
    let output = tokio::time::timeout(timeout_dur, cmd.output())
        .await
        .map_err(|_| NetBtError::Timeout(format!("{program} timed out")))?
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                NetBtError::Unavailable(format!("{program} is not installed"))
            } else {
                NetBtError::CommandFailed(format!("{program} failed: {err}"))
            }
        })?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

async fn run_qrencode_svg(payload: &Zeroizing<String>) -> Result<Vec<u8>, NetBtError> {
    let mut child = Command::new("qrencode")
        .args([
            "-t",
            "SVG",
            "-m",
            "2",
            "--foreground=000000",
            "--background=FFFFFF",
            "-o",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                NetBtError::Unavailable("qrencode is not installed".to_owned())
            } else {
                NetBtError::CommandFailed(format!("failed to start qrencode: {err}"))
            }
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        let write_res = stdin.write_all(payload.as_bytes()).await;
        let _ = stdin.shutdown().await;
        write_res.map_err(|err| {
            NetBtError::CommandFailed(format!("failed to pipe QR payload: {err}"))
        })?;
    }

    let output = tokio::time::timeout(QR_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| NetBtError::Timeout("qrencode timed out".to_owned()))?
        .map_err(|err| NetBtError::CommandFailed(format!("qrencode failed: {err}")))?;

    if !output.status.success() {
        return Err(NetBtError::CommandFailed(
            "qrencode exited with an error".to_owned(),
        ));
    }
    if output.stdout.len() > MAX_QR_SVG_BYTES {
        return Err(NetBtError::CommandFailed(
            "generated QR SVG exceeds safe size limit".to_owned(),
        ));
    }
    Ok(output.stdout)
}

pub async fn generate_wifi_qr_data_uri(raw_ssid: &str) -> Result<String, NetBtError> {
    let ssid = validate_ssid(raw_ssid)?;
    let (km_ok, km_out, _) = run_capture(
        "nmcli",
        &[
            "-g",
            "802-11-wireless-security.key-mgmt",
            "connection",
            "show",
            "id",
            &ssid,
        ],
        CMD_TIMEOUT,
    )
    .await?;
    let security = if km_ok { km_out.trim() } else { "wpa-psk" };
    let auth = normalize_wifi_qr_security(security);
    let psk = if auth != "nopass" {
        let (psk_ok, psk_out, _) = run_capture(
            "nmcli",
            &[
                "-s",
                "-g",
                "802-11-wireless-security.psk",
                "connection",
                "show",
                "id",
                &ssid,
            ],
            CMD_TIMEOUT,
        )
        .await?;
        let trimmed = Zeroizing::new(psk_out.trim_end_matches(['\r', '\n']).to_owned());
        if !psk_ok || trimmed.is_empty() {
            return Err(NetBtError::AuthFailed(
                "Wi-Fi password unavailable for QR generation".to_owned(),
            ));
        }
        Some(trimmed)
    } else {
        None
    };

    let payload = format_wifi_qr_payload(&ssid, security, psk.as_ref(), false)?;
    let svg_bytes = run_qrencode_svg(&payload).await?;
    encode_svg_data_uri(&svg_bytes)
}

pub async fn query_vpn_profiles() -> Vec<VpnProfile> {
    match run_capture(
        "nmcli",
        &["-t", "-f", "UUID,NAME,TYPE,DEVICE", "connection", "show"],
        CMD_TIMEOUT,
    )
    .await
    {
        Ok((true, stdout, _)) => parse_nmcli_vpn_profiles(&stdout),
        _ => Vec::new(),
    }
}

pub async fn toggle_vpn_profile(raw_id: &str, enable: bool) -> Result<(), NetBtError> {
    let id = validate_vpn_profile_id(raw_id)?;
    let verb = if enable { "up" } else { "down" };
    let (ok, stdout, stderr) = run_capture(
        "nmcli",
        &["-w", "15", "connection", verb, "uuid", &id],
        VPN_TIMEOUT,
    )
    .await?;
    if !ok {
        let msg = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(NetBtError::CommandFailed(if msg.is_empty() {
            format!("failed to bring WireGuard profile {verb}")
        } else {
            msg.chars().take(200).collect()
        }));
    }
    Ok(())
}

pub async fn query_tailscale_state() -> TailscaleState {
    match run_capture("tailscale", &["status", "--json"], CMD_TIMEOUT).await {
        Ok((_, stdout, _)) if !stdout.trim().is_empty() => parse_tailscale_status_json(&stdout),
        Ok((true, _, _)) => TailscaleState {
            available: true,
            ..TailscaleState::default()
        },
        _ => TailscaleState::default(),
    }
}

pub async fn set_tailscale_active(enable: bool) -> Result<(), NetBtError> {
    let verb = if enable { "up" } else { "down" };
    let (ok, stdout, stderr) = run_capture("tailscale", &[verb], VPN_TIMEOUT).await?;
    if !ok {
        let msg = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(NetBtError::CommandFailed(if msg.is_empty() {
            format!("tailscale {verb} failed")
        } else {
            msg.chars().take(200).collect()
        }));
    }
    Ok(())
}

fn value_as_string(props: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let owned = props.get(key)?;
    let val: &Value<'_> = owned;
    match val {
        Value::Str(s) => {
            let trimmed = s.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        _ => None,
    }
}

fn value_as_bool(props: &HashMap<String, OwnedValue>, key: &str) -> bool {
    let Some(owned) = props.get(key) else {
        return false;
    };
    let val: &Value<'_> = owned;
    matches!(val, Value::Bool(true))
}

fn value_as_u32(props: &HashMap<String, OwnedValue>, key: &str) -> u32 {
    let Some(owned) = props.get(key) else {
        return 0;
    };
    let val: &Value<'_> = owned;
    match val {
        Value::U32(n) => *n,
        Value::I32(n) => u32::try_from(*n).unwrap_or(0),
        _ => 0,
    }
}

fn value_as_percent(props: &HashMap<String, OwnedValue>, key: &str) -> Option<u8> {
    let owned = props.get(key)?;
    let val: &Value<'_> = owned;
    let raw = match val {
        Value::F64(f) if f.is_finite() => f.round(),
        Value::U32(n) => f64::from(*n),
        Value::U8(n) => f64::from(*n),
        _ => return None,
    };
    if !(0.0..=100.0).contains(&raw) {
        return None;
    }
    format!("{raw:.0}").parse::<u8>().ok()
}

pub async fn query_upower_peripheral_batteries() -> Vec<PeripheralBattery> {
    let Ok(Ok(conn)) = tokio::time::timeout(CMD_TIMEOUT, Connection::system()).await else {
        return Vec::new();
    };
    let Ok(Ok(reply)) = tokio::time::timeout(
        CMD_TIMEOUT,
        conn.call_method(
            Some(UPOWER_SERVICE),
            UPOWER_PATH,
            Some(UPOWER_IFACE),
            "EnumerateDevices",
            &(),
        ),
    )
    .await
    else {
        return Vec::new();
    };
    let Ok(paths) = reply.body().deserialize::<Vec<OwnedObjectPath>>() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for obj_path in paths {
        let path_str = obj_path.as_str();
        if path_str.ends_with("/DisplayDevice") {
            continue;
        }
        let Ok(Ok(props_reply)) = tokio::time::timeout(
            Duration::from_secs(2),
            conn.call_method(
                Some(UPOWER_SERVICE),
                obj_path.as_ref(),
                Some(DBUS_PROPS_IFACE),
                "GetAll",
                &(UPOWER_DEVICE_IFACE,),
            ),
        )
        .await
        else {
            continue;
        };
        let Ok(props) = props_reply
            .body()
            .deserialize::<HashMap<String, OwnedValue>>()
        else {
            continue;
        };
        if value_as_bool(&props, "PowerSupply") || !value_as_bool(&props, "IsPresent") {
            continue;
        }
        let Some(percent) = value_as_percent(&props, "Percentage") else {
            continue;
        };
        let kind_code = value_as_u32(&props, "Type");
        let kind = upower_device_type_name(kind_code).to_owned();
        let native_path = value_as_string(&props, "NativePath");
        let model = value_as_string(&props, "Model")
            .or_else(|| native_path.clone())
            .unwrap_or_else(|| kind.clone());
        let serial = value_as_string(&props, "Serial");
        let charging = value_as_u32(&props, "State") == 1;
        out.push(PeripheralBattery {
            id: path_str.to_owned(),
            model,
            kind,
            percent,
            charging,
            serial,
            native_path,
        });
    }
    out
}
