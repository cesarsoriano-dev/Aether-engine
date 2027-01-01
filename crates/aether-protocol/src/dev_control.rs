use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct DevPortEntry {
    pub port: u16,
    pub bind_addr: String,
    pub ipv6: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VpnBackendKind {
    #[default]
    None,
    NetworkManager,
    Tailscale,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct VpnConnectionSummary {
    pub id: String,
    pub name: String,
    pub backend: VpnBackendKind,
    pub active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_node: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct DevPowerSnapshot {
    pub power_profile: String,
    pub vpn_connections: Vec<VpnConnectionSummary>,
    pub active_dev_ports: Vec<DevPortEntry>,
}
