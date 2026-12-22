use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BluetoothDeviceKind {
    Headphones,
    Speaker,
    Keyboard,
    Mouse,
    Gamepad,
    Phone,
    Computer,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BluetoothDevice {
    pub mac: String,
    pub name: String,
    #[serde(default)]
    pub kind: BluetoothDeviceKind,
    #[serde(default)]
    pub paired: bool,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub trusted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rssi: Option<i16>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BluetoothState {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub powered: bool,
    #[serde(default)]
    pub scanning: bool,
    #[serde(default)]
    pub adapter_name: String,
    #[serde(default)]
    pub devices: Vec<BluetoothDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WifiNetwork {
    pub ssid: String,
    #[serde(default)]
    pub bssid: String,
    #[serde(default)]
    pub signal: u8,
    #[serde(default)]
    pub bars: String,
    #[serde(default)]
    pub security: String,
    #[serde(default)]
    pub secured: bool,
    #[serde(default)]
    pub in_use: bool,
    #[serde(default)]
    pub saved: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkState {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub wifi_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_ssid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_iface: Option<String>,
    #[serde(default)]
    pub ethernet_connected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ipv4: Option<String>,
    #[serde(default)]
    pub networks: Vec<WifiNetwork>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExternalManagerKind {
    Bluetooth,
    Network,
}
