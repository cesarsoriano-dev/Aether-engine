use std::collections::{BTreeMap, BTreeSet};

use aether_protocol::{IpcEvent, IpcEventPayload, MAX_IPC_FRAME_BYTES, encode_ndjson};
use thiserror::Error;

pub use aether_protocol::{
    BluetoothDevice, BluetoothDeviceKind, BluetoothState, ExternalManagerKind, NetworkState,
    WifiNetwork,
};

pub const MAX_BLUETOOTH_DEVICES: usize = 30;
pub const MAX_WIFI_NETWORKS: usize = 25;
pub const MAX_SSID_BYTES: usize = 128;
pub const SAFE_NET_BT_IPC_BYTES: usize = MAX_IPC_FRAME_BYTES - 4096;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NetBtError {
    #[error("service unavailable: {0}")]
    Unavailable(String),
    #[error("authentication failed: {0}")]
    AuthFailed(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("operation timed out: {0}")]
    Timeout(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("command failed: {0}")]
    CommandFailed(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BluetoothAdapterSummary {
    pub available: bool,
    pub powered: bool,
    pub scanning: bool,
    pub adapter_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDeviceEntry {
    pub mac: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BluetoothDeviceDetails {
    pub name_override: Option<String>,
    pub kind: BluetoothDeviceKind,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
    pub battery_percent: Option<u8>,
    pub rssi: Option<i16>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NmcliDeviceSummary {
    pub wifi_enabled: bool,
    pub active_ssid: Option<String>,
    pub active_iface: Option<String>,
    pub ethernet_connected: bool,
    pub ipv4: Option<String>,
}

pub fn validate_mac_address(raw: &str) -> Result<String, NetBtError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 17 {
        return Err(NetBtError::InvalidInput(
            "MAC address must be formatted as XX:XX:XX:XX:XX:XX".to_owned(),
        ));
    }
    for (idx, &ch) in bytes.iter().enumerate() {
        if idx % 3 == 2 {
            if ch != b':' {
                return Err(NetBtError::InvalidInput(
                    "MAC address octets must be separated by ':'".to_owned(),
                ));
            }
        } else if !ch.is_ascii_hexdigit() {
            return Err(NetBtError::InvalidInput(
                "MAC address must contain only hexadecimal digits".to_owned(),
            ));
        }
    }
    Ok(trimmed.to_ascii_uppercase())
}

pub fn validate_ssid(raw: &str) -> Result<String, NetBtError> {
    if raw.is_empty() || raw.len() > MAX_SSID_BYTES {
        return Err(NetBtError::InvalidInput(
            "SSID must be between 1 and 128 bytes".to_owned(),
        ));
    }
    if raw.chars().any(char::is_control) {
        return Err(NetBtError::InvalidInput(
            "SSID must not contain control characters".to_owned(),
        ));
    }
    Ok(raw.to_owned())
}

pub fn validate_iface_or_ssid(raw: &str) -> Result<String, NetBtError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_SSID_BYTES {
        return Err(NetBtError::InvalidInput(
            "target interface or SSID must be between 1 and 128 bytes".to_owned(),
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(NetBtError::InvalidInput(
            "target must not contain control characters".to_owned(),
        ));
    }
    if trimmed.starts_with('-') {
        return Err(NetBtError::InvalidInput(
            "target must not start with '-'".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

pub fn parse_bluetoothctl_show(output: &str) -> BluetoothAdapterSummary {
    let mut summary = BluetoothAdapterSummary::default();
    let mut saw_controller = false;
    let mut name = String::new();
    let mut alias = String::new();

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Controller ") {
            saw_controller = true;
            continue;
        }
        if let Some(val) = trimmed.strip_prefix("Name:") {
            name = val.trim().to_owned();
        } else if let Some(val) = trimmed.strip_prefix("Alias:") {
            alias = val.trim().to_owned();
        } else if let Some(val) = trimmed.strip_prefix("Powered:") {
            summary.powered = val.trim().eq_ignore_ascii_case("yes");
        } else if let Some(val) = trimmed.strip_prefix("Discovering:") {
            summary.scanning = val.trim().eq_ignore_ascii_case("yes");
        }
    }

    summary.available = saw_controller;
    summary.adapter_name = if !alias.is_empty() { alias } else { name };
    summary
}

pub fn parse_bluetoothctl_devices(output: &str) -> Vec<BluetoothDeviceEntry> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("Device ") else {
            continue;
        };
        let mut split = rest.splitn(2, ' ');
        let Some(raw_mac) = split.next() else {
            continue;
        };
        let Ok(mac) = validate_mac_address(raw_mac) else {
            continue;
        };
        if !seen.insert(mac.clone()) {
            continue;
        }
        let raw_name = split.next().map_or("", str::trim);
        let name = if raw_name.is_empty() {
            mac.clone()
        } else {
            raw_name.to_owned()
        };
        out.push(BluetoothDeviceEntry { mac, name });
    }
    out
}

pub fn parse_bluetoothctl_info(output: &str) -> BluetoothDeviceDetails {
    let mut details = BluetoothDeviceDetails::default();
    let mut icon_value = String::new();
    let mut class_hex: Option<u32> = None;
    let mut name_field = String::new();
    let mut alias_field = String::new();

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("Name:") {
            name_field = val.trim().to_owned();
        } else if let Some(val) = trimmed.strip_prefix("Alias:") {
            alias_field = val.trim().to_owned();
        } else if let Some(val) = trimmed.strip_prefix("Icon:") {
            icon_value = val.trim().to_ascii_lowercase();
        } else if let Some(val) = trimmed.strip_prefix("Class:") {
            class_hex = parse_hex_prefix(val.trim());
        } else if let Some(val) = trimmed.strip_prefix("Paired:") {
            details.paired = val.trim().eq_ignore_ascii_case("yes");
        } else if let Some(val) = trimmed.strip_prefix("Connected:") {
            details.connected = val.trim().eq_ignore_ascii_case("yes");
        } else if let Some(val) = trimmed.strip_prefix("Trusted:") {
            details.trusted = val.trim().eq_ignore_ascii_case("yes");
        } else if let Some(val) = trimmed.strip_prefix("Battery Percentage:") {
            details.battery_percent = parse_bt_battery_percent(val.trim());
        } else if let Some(val) = trimmed.strip_prefix("RSSI:") {
            details.rssi = parse_bt_rssi(val.trim());
        }
    }

    if !alias_field.is_empty() {
        details.name_override = Some(alias_field);
    } else if !name_field.is_empty() {
        details.name_override = Some(name_field);
    }
    details.kind = classify_bluetooth_device_kind(&icon_value, class_hex);
    details
}

fn parse_hex_prefix(raw: &str) -> Option<u32> {
    let token = raw.split_whitespace().next()?;
    let hex = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))?;
    u32::from_str_radix(hex, 16).ok()
}

fn parse_bt_battery_percent(raw: &str) -> Option<u8> {
    if let Some(start) = raw.find('(')
        && let Some(end) = raw[start + 1..].find(')')
        && let Ok(val) = raw[start + 1..start + 1 + end].trim().parse::<u8>()
    {
        return Some(val.min(100));
    }
    if let Some(hex_val) = parse_hex_prefix(raw) {
        return u8::try_from(hex_val.min(100)).ok();
    }
    raw.split_whitespace()
        .next()
        .and_then(|tok| tok.trim_end_matches('%').parse::<u8>().ok())
        .map(|val| val.min(100))
}

fn parse_bt_rssi(raw: &str) -> Option<i16> {
    if let Some(start) = raw.find('(')
        && let Some(end) = raw[start + 1..].find(')')
        && let Ok(val) = raw[start + 1..start + 1 + end].trim().parse::<i16>()
    {
        return Some(val);
    }
    raw.split_whitespace().next()?.parse::<i16>().ok()
}

fn classify_bluetooth_device_kind(icon: &str, class_code: Option<u32>) -> BluetoothDeviceKind {
    if icon.contains("headset") || icon.contains("headphone") || icon.contains("earbud") {
        return BluetoothDeviceKind::Headphones;
    }
    if icon.contains("audio-card") || icon.contains("speaker") || icon.contains("multimedia") {
        return BluetoothDeviceKind::Speaker;
    }
    if icon.contains("keyboard") {
        return BluetoothDeviceKind::Keyboard;
    }
    if icon.contains("mouse") || icon.contains("touchpad") {
        return BluetoothDeviceKind::Mouse;
    }
    if icon.contains("gaming") || icon.contains("joystick") || icon.contains("gamepad") {
        return BluetoothDeviceKind::Gamepad;
    }
    if icon.contains("phone") || icon.contains("smartphone") {
        return BluetoothDeviceKind::Phone;
    }
    if icon.contains("computer") || icon.contains("laptop") || icon.contains("desktop") {
        return BluetoothDeviceKind::Computer;
    }

    if let Some(code) = class_code {
        let major = (code >> 8) & 0x1F;
        let minor = (code >> 2) & 0x3F;
        return match major {
            0x01 => BluetoothDeviceKind::Computer,
            0x02 => BluetoothDeviceKind::Phone,
            0x04 => match minor {
                0x01 | 0x02 | 0x06 => BluetoothDeviceKind::Headphones,
                0x04 | 0x05 | 0x08 | 0x0A => BluetoothDeviceKind::Speaker,
                _ => BluetoothDeviceKind::Headphones,
            },
            0x05 => {
                if (minor & 0x30) == 0x10 {
                    BluetoothDeviceKind::Keyboard
                } else if (minor & 0x30) == 0x20 {
                    BluetoothDeviceKind::Mouse
                } else if (minor & 0x0F) == 0x01 || (minor & 0x0F) == 0x02 {
                    BluetoothDeviceKind::Gamepad
                } else {
                    BluetoothDeviceKind::Unknown
                }
            }
            _ => BluetoothDeviceKind::Unknown,
        };
    }

    BluetoothDeviceKind::Unknown
}

pub fn split_nmcli_terse_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(&next) = chars.peek()
                && (next == ':' || next == '\\')
            {
                let _ = chars.next();
                current.push(next);
                continue;
            }
            current.push(ch);
        } else if ch == ':' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    fields.push(current);
    fields
}

pub fn parse_nmcli_saved_wifi_connections(output: &str) -> Vec<String> {
    let mut saved = BTreeSet::new();
    for line in output.lines() {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }
        let fields = split_nmcli_terse_fields(trimmed);
        if fields.len() >= 2 && fields[1] == "802-11-wireless" && !fields[0].is_empty() {
            saved.insert(fields[0].clone());
        }
    }
    saved.into_iter().collect()
}

pub fn parse_nmcli_wifi_list(output: &str, saved_ssids: &[String]) -> Vec<WifiNetwork> {
    let saved_set: BTreeSet<&str> = saved_ssids.iter().map(String::as_str).collect();
    let mut by_ssid: BTreeMap<String, WifiNetwork> = BTreeMap::new();

    for line in output.lines() {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }
        let fields = split_nmcli_terse_fields(trimmed);
        if fields.len() < 6 {
            continue;
        }
        let in_use = fields[0].trim() == "*";
        let bssid = fields[1].trim().to_owned();
        let ssid = fields[2].clone();
        if ssid.trim().is_empty() {
            continue;
        }
        let signal = fields[3].trim().parse::<u8>().unwrap_or(0).min(100);
        let bars = fields[4].trim().to_owned();
        let raw_security = fields[5..].join(":").trim().to_owned();
        let secured = !raw_security.is_empty() && raw_security != "--";
        let security = if secured { raw_security } else { String::new() };
        let saved = saved_set.contains(ssid.as_str()) || in_use;

        let candidate = WifiNetwork {
            ssid: ssid.clone(),
            bssid,
            signal,
            bars,
            security,
            secured,
            in_use,
            saved,
        };

        match by_ssid.get(&ssid) {
            Some(existing) if !should_replace_wifi_entry(existing, &candidate) => {}
            _ => {
                by_ssid.insert(ssid, candidate);
            }
        }
    }

    let mut list: Vec<WifiNetwork> = by_ssid.into_values().collect();
    list.sort_by(|a, b| {
        b.in_use
            .cmp(&a.in_use)
            .then_with(|| b.signal.cmp(&a.signal))
            .then_with(|| {
                a.ssid
                    .to_ascii_lowercase()
                    .cmp(&b.ssid.to_ascii_lowercase())
            })
    });
    list.truncate(MAX_WIFI_NETWORKS);
    list
}

const fn should_replace_wifi_entry(existing: &WifiNetwork, candidate: &WifiNetwork) -> bool {
    if candidate.in_use != existing.in_use {
        return candidate.in_use;
    }
    candidate.signal > existing.signal
}

#[derive(Default)]
struct NmcliDeviceBlock {
    dev: String,
    dev_type: String,
    state: String,
    conn: String,
    ip: Option<String>,
}

impl NmcliDeviceBlock {
    fn clear(&mut self) {
        self.dev.clear();
        self.dev_type.clear();
        self.state.clear();
        self.conn.clear();
        self.ip = None;
    }

    fn flush(
        &mut self,
        summary: &mut NmcliDeviceSummary,
        wifi_ipv4: &mut Option<String>,
        eth_ipv4: &mut Option<String>,
        eth_iface: &mut Option<String>,
    ) {
        if self.dev.is_empty() {
            return;
        }
        let is_connected = self.state.starts_with("100")
            || self.state.eq_ignore_ascii_case("connected")
            || self.state.starts_with("connected ");
        if is_connected {
            if self.dev_type == "wifi" {
                if !self.conn.is_empty() && self.conn != "--" {
                    summary.active_ssid = Some(self.conn.clone());
                }
                summary.active_iface = Some(self.dev.clone());
                if let Some(addr) = &self.ip {
                    *wifi_ipv4 = Some(addr.clone());
                }
            } else if self.dev_type == "ethernet" {
                summary.ethernet_connected = true;
                *eth_iface = Some(self.dev.clone());
                if let Some(addr) = &self.ip {
                    *eth_ipv4 = Some(addr.clone());
                }
            }
        }
        self.clear();
    }
}

pub fn parse_nmcli_general_and_device(
    wifi_radio_out: &str,
    dev_show_out: &str,
) -> NmcliDeviceSummary {
    let wifi_enabled = wifi_radio_out
        .lines()
        .map(str::trim)
        .any(|line| line.eq_ignore_ascii_case("enabled"));

    let mut summary = NmcliDeviceSummary {
        wifi_enabled,
        ..NmcliDeviceSummary::default()
    };

    let mut block = NmcliDeviceBlock::default();
    let mut wifi_ipv4: Option<String> = None;
    let mut eth_ipv4: Option<String> = None;
    let mut eth_iface: Option<String> = None;

    for line in dev_show_out.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            block.flush(&mut summary, &mut wifi_ipv4, &mut eth_ipv4, &mut eth_iface);
            continue;
        }

        if let Some(val) = trimmed.strip_prefix("GENERAL.DEVICE:") {
            if !block.dev.is_empty() {
                block.flush(&mut summary, &mut wifi_ipv4, &mut eth_ipv4, &mut eth_iface);
            }
            block.dev = unescape_nmcli_value(val.trim());
        } else if let Some(val) = trimmed.strip_prefix("GENERAL.TYPE:") {
            block.dev_type = unescape_nmcli_value(val.trim());
        } else if let Some(val) = trimmed.strip_prefix("GENERAL.STATE:") {
            block.state = unescape_nmcli_value(val.trim());
        } else if let Some(val) = trimmed.strip_prefix("GENERAL.CONNECTION:") {
            block.conn = unescape_nmcli_value(val.trim());
        } else if let Some(val) = trimmed.strip_prefix("IP4.ADDRESS[1]:")
            && block.ip.is_none()
        {
            let clean = unescape_nmcli_value(val.trim());
            let bare = clean.split('/').next().unwrap_or("").trim();
            if !bare.is_empty() {
                block.ip = Some(bare.to_owned());
            }
        }
    }

    block.flush(&mut summary, &mut wifi_ipv4, &mut eth_ipv4, &mut eth_iface);

    if summary.active_ssid.is_some() {
        summary.wifi_enabled = true;
    }
    if summary.active_iface.is_none() && eth_iface.is_some() {
        summary.active_iface = eth_iface;
    }
    summary.ipv4 = wifi_ipv4.or(eth_ipv4);
    summary
}

fn unescape_nmcli_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(&next) = chars.peek()
            && (next == ':' || next == '\\')
        {
            let _ = chars.next();
            out.push(next);
            continue;
        }
        out.push(ch);
    }
    out
}

pub fn sort_and_truncate_bluetooth_state(state: &mut BluetoothState) {
    state.devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| b.paired.cmp(&a.paired))
            .then_with(|| b.rssi.unwrap_or(i16::MIN).cmp(&a.rssi.unwrap_or(i16::MIN)))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
    });
    state.devices.truncate(MAX_BLUETOOTH_DEVICES);

    while !state.devices.is_empty() && !fits_bt_ipc_budget(state) {
        state.devices.pop();
    }
}

pub fn truncate_network_state_for_ipc(state: &mut NetworkState) {
    state.networks.sort_by(|a, b| {
        b.in_use
            .cmp(&a.in_use)
            .then_with(|| b.signal.cmp(&a.signal))
            .then_with(|| {
                a.ssid
                    .to_ascii_lowercase()
                    .cmp(&b.ssid.to_ascii_lowercase())
            })
    });
    state.networks.truncate(MAX_WIFI_NETWORKS);

    while !state.networks.is_empty() && !fits_net_ipc_budget(state) {
        state.networks.pop();
    }
}

fn fits_bt_ipc_budget(state: &BluetoothState) -> bool {
    let event = IpcEvent::new(
        u64::MAX,
        IpcEventPayload::BluetoothStateUpdated {
            state: state.clone(),
        },
    );
    encode_ndjson(&event).is_ok_and(|encoded| encoded.len() <= SAFE_NET_BT_IPC_BYTES)
}

fn fits_net_ipc_budget(state: &NetworkState) -> bool {
    let event = IpcEvent::new(
        u64::MAX,
        IpcEventPayload::NetworkStateUpdated {
            state: state.clone(),
        },
    );
    encode_ndjson(&event).is_ok_and(|encoded| encoded.len() <= SAFE_NET_BT_IPC_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bluetoothctl_show_powered_and_discovering() {
        let sample = "\
Controller EC:91:61:47:8F:4E (public)
\tName: LESORI-28
\tAlias: AetherHost
\tPowered: yes
\tDiscovering: yes
";
        let parsed = parse_bluetoothctl_show(sample);
        assert!(parsed.available);
        assert!(parsed.powered);
        assert!(parsed.scanning);
        assert_eq!(parsed.adapter_name, "AetherHost");
    }

    #[test]
    fn parses_bluetoothctl_devices_including_unnamed_macs() {
        let sample = "\
Device 41:42:BA:D5:2F:46 Philips TAT1120
Device AA:BB:CC:DD:EE:FF
Device 41:42:ba:d5:2f:46 Duplicate Ignored
Device INVALID Bad Entry
";
        let devices = parse_bluetoothctl_devices(sample);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].mac, "41:42:BA:D5:2F:46");
        assert_eq!(devices[0].name, "Philips TAT1120");
        assert_eq!(devices[1].mac, "AA:BB:CC:DD:EE:FF");
        assert_eq!(devices[1].name, "AA:BB:CC:DD:EE:FF");
    }

    #[test]
    fn parses_bluetoothctl_info_battery_icon_and_rssi() {
        let sample = "\
Device 41:42:BA:D5:2F:46 (public)
\tName: Philips TAT1120
\tAlias: Philips TAT1120
\tClass: 0x00240404 (2360324)
\tIcon: audio-headset
\tPaired: yes
\tTrusted: yes
\tConnected: yes
\tRSSI: 0xffffffc4 (-60)
\tBattery Percentage: 0x55 (85)
";
        let info = parse_bluetoothctl_info(sample);
        assert!(info.paired);
        assert!(info.connected);
        assert!(info.trusted);
        assert_eq!(info.kind, BluetoothDeviceKind::Headphones);
        assert_eq!(info.battery_percent, Some(85));
        assert_eq!(info.rssi, Some(-60));
    }

    #[test]
    fn parses_nmcli_wifi_list_with_escaped_colons_spaces_dedup_and_sort() {
        let sample = "\
 :9C\\:B2\\:E8\\:3E\\:63\\:38:Cafe\\: Guest Wi-Fi:79:▂▄▆_:WPA1 WPA2
 :FC\\:12\\:63\\:B9\\:EA\\:9F:GEMELOS:77:▂▄▆_:WPA2
 :E6\\:12\\:63\\:B9\\:EA\\:9E:GEMELOS:54:▂▄__:WPA2
*:FC\\:12\\:63\\:B9\\:EA\\:9E:GEMELOS 5G:71:▂▄▆_:WPA2
 :11\\:22\\:33\\:44\\:55\\:66:Open Lobby:42:▂▄__:--
 :AA\\:BB\\:CC\\:DD\\:EE\\:FF::90:▂▄▆█:WPA2
";
        let saved = vec!["GEMELOS".to_owned(), "GEMELOS 5G".to_owned()];
        let list = parse_nmcli_wifi_list(sample, &saved);
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].ssid, "GEMELOS 5G");
        assert!(list[0].in_use);
        assert!(list[0].saved);
        assert_eq!(list[1].ssid, "Cafe: Guest Wi-Fi");
        assert_eq!(list[1].bssid, "9C:B2:E8:3E:63:38");
        assert_eq!(list[1].signal, 79);
        assert!(!list[1].saved);
        assert_eq!(list[2].ssid, "GEMELOS");
        assert_eq!(list[2].signal, 77);
        assert!(list[2].saved);
        assert_eq!(list[3].ssid, "Open Lobby");
        assert!(!list[3].secured);
    }

    #[test]
    fn parses_nmcli_general_and_device_summary() {
        let dev_out = "\
GENERAL.DEVICE:wlan0
GENERAL.TYPE:wifi
GENERAL.STATE:100 (connected)
GENERAL.CONNECTION:GEMELOS 5G
IP4.ADDRESS[1]:192.168.1.36/24

GENERAL.DEVICE:enp2s0
GENERAL.TYPE:ethernet
GENERAL.STATE:100 (connected)
GENERAL.CONNECTION:Wired
IP4.ADDRESS[1]:10.0.0.5/24
";
        let summary = parse_nmcli_general_and_device("enabled\n", dev_out);
        assert!(summary.wifi_enabled);
        assert_eq!(summary.active_ssid.as_deref(), Some("GEMELOS 5G"));
        assert_eq!(summary.active_iface.as_deref(), Some("wlan0"));
        assert!(summary.ethernet_connected);
        assert_eq!(summary.ipv4.as_deref(), Some("192.168.1.36"));
    }

    #[test]
    fn validates_mac_and_ssid_and_rejects_malformed_inputs() {
        assert_eq!(
            validate_mac_address("41:42:ba:d5:2f:46"),
            Ok("41:42:BA:D5:2F:46".to_owned())
        );
        assert!(validate_mac_address("41:42:BA:D5:2F").is_err());
        assert!(validate_mac_address("ZZ:42:BA:D5:2F:46").is_err());
        assert!(validate_mac_address("41:42:BA:D5:2F:46;rm -rf /").is_err());

        assert_eq!(validate_ssid("GEMELOS 5G"), Ok("GEMELOS 5G".to_owned()));
        assert!(validate_ssid("").is_err());
        assert!(validate_ssid("bad\nssid").is_err());
        assert!(validate_ssid(&"a".repeat(129)).is_err());
        assert!(validate_iface_or_ssid("--evil-flag").is_err());
    }

    #[test]
    fn truncates_large_bt_and_wifi_payloads_safely_below_64_kib()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut bt = BluetoothState {
            available: true,
            powered: true,
            scanning: false,
            adapter_name: "LESORI-28".to_owned(),
            devices: (0..80)
                .map(|i| BluetoothDevice {
                    mac: format!("AA:BB:CC:DD:EE:{i:02X}"),
                    name: format!("Device-{i:02}-{}", "x".repeat(60)),
                    kind: BluetoothDeviceKind::Headphones,
                    paired: i % 2 == 0,
                    connected: i == 5,
                    trusted: true,
                    battery_percent: Some(90),
                    rssi: Some(-55),
                })
                .collect(),
            peripherals: Vec::new(),
            error: None,
        };
        sort_and_truncate_bluetooth_state(&mut bt);
        assert!(bt.devices.len() <= MAX_BLUETOOTH_DEVICES);
        assert!(bt.devices[0].connected);
        let bt_frame = encode_ndjson(&IpcEvent::new(
            1,
            IpcEventPayload::BluetoothStateUpdated { state: bt },
        ))?;
        assert!(bt_frame.len() <= MAX_IPC_FRAME_BYTES);

        let mut net = NetworkState {
            available: true,
            wifi_enabled: true,
            scanning: false,
            active_ssid: Some("ActiveNet".to_owned()),
            active_iface: Some("wlan0".to_owned()),
            ethernet_connected: false,
            ipv4: Some("192.168.1.36".to_owned()),
            networks: (0..60)
                .map(|i| WifiNetwork {
                    ssid: format!("Net-{i:02}-{}", "y".repeat(60)),
                    bssid: format!("11:22:33:44:55:{i:02X}"),
                    signal: u8::try_from((i * 3) % 100).unwrap_or(50),
                    bars: "▂▄▆_".to_owned(),
                    security: "WPA2".to_owned(),
                    secured: true,
                    in_use: i == 12,
                    saved: i % 3 == 0,
                })
                .collect(),
            vpn_profiles: Vec::new(),
            tailscale: aether_protocol::TailscaleState::default(),
            error: None,
        };
        truncate_network_state_for_ipc(&mut net);
        assert!(net.networks.len() <= MAX_WIFI_NETWORKS);
        assert!(net.networks[0].in_use);
        let net_frame = encode_ndjson(&IpcEvent::new(
            2,
            IpcEventPayload::NetworkStateUpdated { state: net },
        ))?;
        assert!(net_frame.len() <= MAX_IPC_FRAME_BYTES);
        Ok(())
    }

    #[test]
    fn active_wifi_connection_forces_wifi_enabled_true() {
        let dev_show = "\
GENERAL.DEVICE:wlan0
GENERAL.TYPE:wifi
GENERAL.STATE:100 (connected)
GENERAL.CONNECTION:GEMELOS 5G
IP4.ADDRESS[1]:192.168.1.36/24
";
        let summary = parse_nmcli_general_and_device("activado\n", dev_show);
        assert!(summary.wifi_enabled);
        assert_eq!(summary.active_ssid.as_deref(), Some("GEMELOS 5G"));
        assert_eq!(summary.ipv4.as_deref(), Some("192.168.1.36"));
    }
}
