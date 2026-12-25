use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PipPlacement {
    #[default]
    BottomRight,
    TopRight,
    BottomLeft,
    TopLeft,
}

impl PipPlacement {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BottomRight => "bottom_right",
            Self::TopRight => "top_right",
            Self::BottomLeft => "bottom_left",
            Self::TopLeft => "top_left",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScratchpadPreset {
    Terminal,
    Notes,
    Music,
    Files,
}

impl ScratchpadPreset {
    #[must_use]
    pub const fn as_slug(self) -> &'static str {
        match self {
            Self::Terminal => "terminal",
            Self::Notes => "notes",
            Self::Music => "music",
            Self::Files => "files",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct PipStatusPayload {
    pub active: bool,
    pub placement: PipPlacement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_class: Option<String>,
    pub supported: bool,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ScratchpadActionPayload {
    pub ok: bool,
    pub name: String,
    pub workspace: String,
    pub action: String,
    pub spawned: bool,
    pub themed_border_applied: bool,
    pub code: String,
    pub message: String,
}
