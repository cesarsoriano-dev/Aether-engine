use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const CURRENT_WELCOME_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PreferredFileManager {
    #[default]
    AetherFiles,
    External {
        desktop_id: String,
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PreferredTerminal {
    #[default]
    Auto,
    Command {
        command: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WelcomeProfilePreset {
    Eco,
    #[default]
    Daily,
    Developer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WelcomeLaunchMode {
    #[default]
    Hidden,
    Full,
    Delta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HostCapabilityStatus {
    Ready,
    OptionalMissing,
    Attention,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HostCapabilityItem {
    pub id: String,
    pub category: String,
    pub status: HostCapabilityStatus,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DetectedDesktopApp {
    pub desktop_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WelcomeThemeEntry {
    pub id: String,
    pub name: String,
    pub mode: String,
    pub seed_hex: String,
    pub installed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_wallpaper_thumb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tertiary_color: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WelcomeCapabilitiesPayload {
    #[serde(default)]
    pub file_managers: Vec<DetectedDesktopApp>,
    #[serde(default)]
    pub terminals: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<HostCapabilityItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_dev_repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_xdg_dir_handler: Option<String>,
    #[serde(default)]
    pub theme_catalog: Vec<WelcomeThemeEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WelcomeSetupPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_preset: Option<WelcomeProfilePreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_file_manager: Option<PreferredFileManager>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_terminal: Option<PreferredTerminal>,
    #[serde(default)]
    pub register_xdg_mime: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_dev_hud: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dev_hud_repo_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_theme_id: Option<String>,
    #[serde(default)]
    pub selected_theme_packs: Vec<String>,
    #[serde(default)]
    pub mark_complete: bool,
}
