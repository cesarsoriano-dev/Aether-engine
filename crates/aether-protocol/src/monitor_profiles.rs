use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ipc::MonitorVrrMode;

pub const MAX_MONITOR_PROFILES: usize = 32;
pub const MAX_MONITOR_PROFILE_LABEL_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PresentationMode {
    #[default]
    Extend,
    Mirror,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MonitorFingerprint {
    pub connector: String,
    #[serde(default)]
    pub make: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub serial: String,
    pub edid_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MonitorProfileOutputRule {
    pub connector: String,
    pub width: u32,
    pub height: u32,
    pub refresh_rate_mhz: u32,
    pub scale_hundredths: u16,
    pub x: i32,
    pub y: i32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub vrr_mode: MonitorVrrMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_of: Option<String>,
}

const fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MonitorProfileRule {
    pub topology_key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub outputs: Vec<MonitorProfileOutputRule>,
    #[serde(default)]
    pub presentation_mode: PresentationMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MonitorProfilesStatusPayload {
    #[serde(default)]
    pub topology_key: String,
    #[serde(default)]
    pub connected: Vec<MonitorFingerprint>,
    #[serde(default)]
    pub presentation_mode: PresentationMode,
    #[serde(default)]
    pub mirror_supported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile_key: Option<String>,
    #[serde(default)]
    pub profiles: Vec<MonitorProfileRule>,
}
