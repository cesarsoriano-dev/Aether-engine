use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::settings::NotificationMode;

const fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StreamerPrivacyConfig {
    #[serde(default = "default_true")]
    pub mask_ips: bool,
    #[serde(default = "default_true")]
    pub silence_notifications: bool,
    #[serde(default = "default_true")]
    pub hide_clipboard: bool,
    #[serde(default = "default_true")]
    pub guard_ssh_docker: bool,
}

impl Default for StreamerPrivacyConfig {
    fn default() -> Self {
        Self {
            mask_ips: true,
            silence_notifications: true,
            hide_clipboard: true,
            guard_ssh_docker: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StreamerModeBaseline {
    pub previous_notification_mode: NotificationMode,
}
