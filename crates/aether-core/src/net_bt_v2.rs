use aether_protocol::{
    BluetoothState, PeripheralBattery, TailscaleState, VpnProfile, VpnTunnelKind,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use zeroize::Zeroizing;

use crate::net_bt::{NetBtError, SAFE_NET_BT_IPC_BYTES, split_nmcli_terse_fields, validate_ssid};

pub const MAX_VPN_PROFILES: usize = 16;
pub const MAX_PERIPHERAL_BATTERIES: usize = 16;

#[must_use]
pub fn escape_wifi_qr_field(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\\' | ';' | ',' | ':' | '"') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

#[must_use]
pub fn normalize_wifi_qr_security(raw: &str) -> &'static str {
    let upper = raw.trim().to_ascii_uppercase();
    if upper.is_empty() || upper == "--" || upper == "NONE" || upper == "OPEN" || upper == "NOPASS"
    {
        return "nopass";
    }
    if upper.contains("WEP") {
        return "WEP";
    }
    if upper.contains("WPA") || upper.contains("SAE") || upper.contains("PSK") {
        return "WPA";
    }
    "WPA"
}

pub fn format_wifi_qr_payload(
    ssid: &str,
    security: &str,
    psk: Option<&Zeroizing<String>>,
    hidden: bool,
) -> Result<Zeroizing<String>, NetBtError> {
    let valid_ssid = validate_ssid(ssid)?;
    let auth = normalize_wifi_qr_security(security);
    if auth != "nopass" {
        let secret = psk.map(|s| s.as_str()).unwrap_or("");
        if secret.is_empty() {
            return Err(NetBtError::AuthFailed(
                "Wi-Fi password unavailable for QR code".to_owned(),
            ));
        }
        if secret.chars().any(char::is_control) {
            return Err(NetBtError::InvalidInput(
                "Wi-Fi password contains control characters".to_owned(),
            ));
        }
        let payload = format!(
            "WIFI:T:{auth};S:{};P:{};H:{};;",
            escape_wifi_qr_field(&valid_ssid),
            escape_wifi_qr_field(secret),
            if hidden { "true" } else { "false" }
        );
        return Ok(Zeroizing::new(payload));
    }
    let payload = format!(
        "WIFI:T:nopass;S:{};H:{};;",
        escape_wifi_qr_field(&valid_ssid),
        if hidden { "true" } else { "false" }
    );
    Ok(Zeroizing::new(payload))
}

pub fn encode_svg_data_uri(svg_bytes: &[u8]) -> Result<String, NetBtError> {
    if svg_bytes.is_empty() {
        return Err(NetBtError::CommandFailed(
            "QR generator returned empty SVG".to_owned(),
        ));
    }
    let trimmed = std::str::from_utf8(svg_bytes)
        .map_err(|_| NetBtError::CommandFailed("QR generator returned invalid UTF-8".to_owned()))?;
    if !trimmed.contains("<svg") {
        return Err(NetBtError::CommandFailed(
            "QR generator did not produce SVG markup".to_owned(),
        ));
    }
    let encoded = STANDARD.encode(trimmed.as_bytes());
    let data_uri = format!("data:image/svg+xml;base64,{encoded}");
    if data_uri.len() > SAFE_NET_BT_IPC_BYTES {
        return Err(NetBtError::CommandFailed(
            "QR SVG exceeds safe IPC frame size".to_owned(),
        ));
    }
    Ok(data_uri)
}

pub fn validate_vpn_profile_id(raw: &str) -> Result<String, NetBtError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(NetBtError::InvalidInput(
            "VPN profile id must be between 1 and 128 bytes".to_owned(),
        ));
    }
    if trimmed.starts_with('-') || trimmed.chars().any(char::is_control) {
        return Err(NetBtError::InvalidInput(
            "VPN profile id contains invalid characters".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

pub fn validate_vpn_toggle_target(raw: &str) -> Result<String, NetBtError> {
    if raw.chars().any(char::is_control) {
        return Err(NetBtError::InvalidInput(
            "VPN target contains control characters".to_owned(),
        ));
    }
    let base = validate_vpn_profile_id(raw)?;
    if base.contains("..")
        || base.contains('/')
        || base.contains('\\')
        || base.chars().any(|ch| {
            ch.is_whitespace()
                || matches!(
                    ch,
                    ';' | '`' | '$' | '|' | '&' | '<' | '>' | '(' | ')' | '\'' | '"'
                )
        })
    {
        return Err(NetBtError::InvalidInput(
            "VPN target contains disallowed characters".to_owned(),
        ));
    }
    Ok(base)
}

#[must_use]
pub fn parse_nmcli_vpn_profiles(output: &str) -> Vec<VpnProfile> {
    let mut profiles = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let fields = split_nmcli_terse_fields(trimmed);
        if fields.len() < 3 {
            continue;
        }
        let uuid = fields[0].trim();
        let name = fields[1].trim();
        let kind_token = fields[2].trim().to_ascii_lowercase();
        if kind_token != "wireguard" {
            continue;
        }
        let device = fields
            .get(3)
            .map(|d| d.trim())
            .filter(|d| !d.is_empty() && *d != "--");
        if uuid.is_empty() || name.is_empty() {
            continue;
        }
        profiles.push(VpnProfile {
            id: uuid.to_owned(),
            name: name.to_owned(),
            kind: VpnTunnelKind::WireGuard,
            active: device.is_some(),
            iface: device.map(ToOwned::to_owned),
            endpoint: None,
        });
    }
    profiles.sort_by(|a, b| {
        b.active.cmp(&a.active).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });
    profiles.truncate(MAX_VPN_PROFILES);
    profiles
}

#[must_use]
pub fn parse_tailscale_status_json(output: &str) -> TailscaleState {
    let Ok(val) = serde_json::from_str::<Value>(output) else {
        return TailscaleState::default();
    };
    let backend_state = val
        .get("BackendState")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let active = backend_state
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("Running"));
    let self_ip = val
        .get("Self")
        .and_then(|s| s.get("TailscaleIPs"))
        .and_then(Value::as_array)
        .and_then(|arr| arr.iter().find_map(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let tailnet_name = val
        .get("CurrentTailnet")
        .and_then(|t| t.get("Name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let exit_node = val
        .get("ExitNodeStatus")
        .and_then(|e| e.get("ID").or_else(|| e.get("Online")))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    TailscaleState {
        available: true,
        active,
        backend_state,
        self_ip,
        tailnet_name,
        exit_node,
    }
}

#[must_use]
pub const fn upower_device_type_name(kind_code: u32) -> &'static str {
    match kind_code {
        2 => "battery",
        3 => "ups",
        5 => "mouse",
        6 => "keyboard",
        7 => "pda",
        8 => "phone",
        11 => "media_player",
        12 => "tablet",
        17 => "gaming_input",
        20 => "headset",
        21 => "speakers",
        22 => "headphones",
        23 => "video",
        _ => "peripheral",
    }
}

fn normalize_mac_key(raw: &str) -> Option<String> {
    let hex: String = raw
        .chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if hex.len() == 12 { Some(hex) } else { None }
}

pub fn merge_upower_batteries_into_bt(bt: &mut BluetoothState, upower: &[PeripheralBattery]) {
    let mut extras = Vec::new();
    for item in upower {
        let upower_mac = item
            .serial
            .as_deref()
            .and_then(normalize_mac_key)
            .or_else(|| item.native_path.as_deref().and_then(normalize_mac_key));
        let matched = bt.devices.iter_mut().find(|dev| {
            if let Some(target_mac) = upower_mac.as_deref()
                && normalize_mac_key(&dev.mac).as_deref() == Some(target_mac)
            {
                return true;
            }
            !item.model.is_empty() && dev.name.eq_ignore_ascii_case(item.model.trim())
        });
        if let Some(dev) = matched {
            if dev.battery_percent.is_none() {
                dev.battery_percent = Some(item.percent.min(100));
            }
            continue;
        }
        extras.push(item.clone());
    }
    extras.sort_by(|a, b| {
        a.model
            .to_ascii_lowercase()
            .cmp(&b.model.to_ascii_lowercase())
    });
    extras.truncate(MAX_PERIPHERAL_BATTERIES);
    bt.peripherals = extras;
}

#[cfg(test)]
mod tests {
    use aether_protocol::{BluetoothDevice, BluetoothDeviceKind};

    use super::*;

    #[test]
    fn escapes_wifi_qr_special_characters() {
        assert_eq!(
            escape_wifi_qr_field(r#"a;b,c:d\e"f"#),
            r#"a\;b\,c\:d\\e\"f"#
        );
    }

    #[test]
    fn formats_wpa_and_open_wifi_qr_payloads() -> Result<(), NetBtError> {
        let psk = Zeroizing::new("pass;with:colon".to_owned());
        let wpa = format_wifi_qr_payload("Home:5G", "wpa-psk", Some(&psk), false)?;
        assert_eq!(
            wpa.as_str(),
            r"WIFI:T:WPA;S:Home\:5G;P:pass\;with\:colon;H:false;;"
        );
        let open = format_wifi_qr_payload("CafeGuest", "", None, true)?;
        assert_eq!(open.as_str(), "WIFI:T:nopass;S:CafeGuest;H:true;;");
        assert!(format_wifi_qr_payload("SecuredNet", "WPA2", None, false).is_err());
        Ok(())
    }

    #[test]
    fn encodes_svg_data_uri_and_rejects_non_svg() -> Result<(), NetBtError> {
        let uri = encode_svg_data_uri(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>")?;
        assert!(uri.starts_with("data:image/svg+xml;base64,"));
        assert!(encode_svg_data_uri(b"not an svg").is_err());
        Ok(())
    }

    #[test]
    fn parses_nmcli_wireguard_profiles_sorted_active_first() {
        let sample = "\
1111-aaaa:Home-WiFi:802-11-wireless:wlan0\n\
2222-bbbb:WorkWG:wireguard:--\n\
3333-cccc:HomeWG:wireguard:wg0\n\
4444-dddd:Wired:802-3-ethernet:eth0\n";
        let profiles = parse_nmcli_vpn_profiles(sample);
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].name, "HomeWG");
        assert!(profiles[0].active);
        assert_eq!(profiles[0].iface.as_deref(), Some("wg0"));
        assert_eq!(profiles[1].name, "WorkWG");
        assert!(!profiles[1].active);
    }

    #[test]
    fn parses_tailscale_status_json_running_and_stopped() {
        let running = r#"{
            "BackendState": "Running",
            "Self": { "TailscaleIPs": ["100.64.0.12", "fd7a::12"] },
            "CurrentTailnet": { "Name": "lesori.ts.net" }
        }"#;
        let state = parse_tailscale_status_json(running);
        assert!(state.available && state.active);
        assert_eq!(state.self_ip.as_deref(), Some("100.64.0.12"));
        assert_eq!(state.tailnet_name.as_deref(), Some("lesori.ts.net"));

        let stopped = r#"{ "BackendState": "Stopped" }"#;
        let state_stopped = parse_tailscale_status_json(stopped);
        assert!(state_stopped.available && !state_stopped.active);
        assert_eq!(state_stopped.backend_state.as_deref(), Some("Stopped"));
    }

    #[test]
    fn merges_upower_battery_by_mac_and_keeps_usb_peripherals() {
        let mut bt = BluetoothState {
            available: true,
            powered: true,
            devices: vec![BluetoothDevice {
                mac: "AA:BB:CC:DD:EE:FF".to_owned(),
                name: "WH-1000XM5".to_owned(),
                kind: BluetoothDeviceKind::Headphones,
                paired: true,
                connected: true,
                trusted: true,
                battery_percent: None,
                rssi: None,
            }],
            ..BluetoothState::default()
        };
        let upower = vec![
            PeripheralBattery {
                id: "/org/freedesktop/UPower/devices/headset_1".to_owned(),
                model: "Sony Headset".to_owned(),
                kind: "headset".to_owned(),
                percent: 78,
                charging: false,
                serial: Some("aa:bb:cc:dd:ee:ff".to_owned()),
                native_path: None,
            },
            PeripheralBattery {
                id: "/org/freedesktop/UPower/devices/mouse_hidpp".to_owned(),
                model: "MX Master 3S".to_owned(),
                kind: "mouse".to_owned(),
                percent: 62,
                charging: true,
                serial: Some("12345678".to_owned()),
                native_path: Some("hidpp_battery_0".to_owned()),
            },
        ];
        merge_upower_batteries_into_bt(&mut bt, &upower);
        assert_eq!(bt.devices[0].battery_percent, Some(78));
        assert_eq!(bt.peripherals.len(), 1);
        assert_eq!(bt.peripherals[0].model, "MX Master 3S");
        assert!(bt.peripherals[0].charging);
    }

    #[test]
    fn validates_vpn_toggle_target_identifiers() {
        assert_eq!(
            validate_vpn_toggle_target("tailscale").as_deref(),
            Ok("tailscale")
        );
        assert_eq!(
            validate_vpn_toggle_target("  123e4567-e89b-12d3-a456-426614174000  ").as_deref(),
            Ok("123e4567-e89b-12d3-a456-426614174000")
        );
        assert!(validate_vpn_toggle_target("").is_err());
        assert!(validate_vpn_toggle_target("-rf").is_err());
        assert!(validate_vpn_toggle_target("wg0;rm").is_err());
        assert!(validate_vpn_toggle_target("../etc/passwd").is_err());
        assert!(validate_vpn_toggle_target("wg0 profile").is_err());
        assert!(validate_vpn_toggle_target("wg0\n").is_err());
    }
}
