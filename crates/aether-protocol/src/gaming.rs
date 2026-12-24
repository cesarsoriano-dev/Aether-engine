use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ipc::MonitorVrrMode;
use crate::settings::PerformanceProfile;

pub const MAX_GAMING_PROFILES: usize = 64;
pub const MAX_GAMING_LABEL_LEN: usize = 64;
pub const GAME_KEYBOARD_LOCK_SUBMAP: &str = "aether_game_lock";
pub const GAME_KEYBOARD_LOCK_ESCAPE_CHORD: &str = "SUPER + SHIFT + Escape";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GamingProfileRule {
    pub steam_app_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vrr_mode: Option<MonitorVrrMode>,
    #[serde(default)]
    pub allow_tearing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub performance_profile: Option<PerformanceProfile>,
    #[serde(default)]
    pub keyboard_lock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GamingBaselineSnapshot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vrr_mode: Option<MonitorVrrMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_tearing: Option<bool>,
    #[serde(default)]
    pub performance_profile: PerformanceProfile,
    #[serde(default)]
    pub keyboard_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActiveGameSession {
    #[serde(default)]
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam_app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_label: Option<String>,
    #[serde(default)]
    pub keyboard_lock_active: bool,
    #[serde(default)]
    pub keyboard_lock_supported: bool,
    #[serde(default = "default_escape_chord")]
    pub keyboard_lock_escape_chord: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied_vrr: Option<MonitorVrrMode>,
    #[serde(default)]
    pub applied_allow_tearing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied_performance_profile: Option<PerformanceProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_restore_ms: Option<f64>,
}

fn default_escape_chord() -> String {
    GAME_KEYBOARD_LOCK_ESCAPE_CHORD.to_owned()
}

impl Default for ActiveGameSession {
    fn default() -> Self {
        Self {
            active: false,
            steam_app_id: None,
            window_class: None,
            profile_label: None,
            keyboard_lock_active: false,
            keyboard_lock_supported: false,
            keyboard_lock_escape_chord: default_escape_chord(),
            applied_vrr: None,
            applied_allow_tearing: false,
            applied_performance_profile: None,
            last_restore_ms: None,
        }
    }
}

impl Eq for ActiveGameSession {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GamingStatusPayload {
    pub session: ActiveGameSession,
    pub profiles: Vec<GamingProfileRule>,
}
