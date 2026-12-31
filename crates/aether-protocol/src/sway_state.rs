use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SwayContainerLayout {
    SplitH,
    SplitV,
    Tabbed,
    Stacked,
    Output,
    #[default]
    Unknown,
}

impl SwayContainerLayout {
    #[must_use]
    pub fn from_ipc_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "splith" => Self::SplitH,
            "splitv" => Self::SplitV,
            "tabbed" => Self::Tabbed,
            "stacked" => Self::Stacked,
            "output" => Self::Output,
            _ => Self::Unknown,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SplitH => "splith",
            Self::SplitV => "splitv",
            Self::Tabbed => "tabbed",
            Self::Stacked => "stacked",
            Self::Output => "output",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SwayWorkspaceItem {
    #[serde(default)]
    pub num: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub visible: bool,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SwayScratchpadEntry {
    #[serde(default)]
    pub con_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub marks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SwayTreeState {
    #[serde(default = "default_binding_mode")]
    pub binding_mode: String,
    #[serde(default)]
    pub focused_layout: SwayContainerLayout,
    #[serde(default)]
    pub focused_marks: Vec<String>,
    #[serde(default)]
    pub workspaces: Vec<SwayWorkspaceItem>,
    #[serde(default)]
    pub scratchpad_count: u16,
    #[serde(default)]
    pub is_swayfx: bool,
}

fn default_binding_mode() -> String {
    "default".to_owned()
}

impl Default for SwayTreeState {
    fn default() -> Self {
        Self {
            binding_mode: default_binding_mode(),
            focused_layout: SwayContainerLayout::default(),
            focused_marks: Vec::new(),
            workspaces: Vec::new(),
            scratchpad_count: 0,
            is_swayfx: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SwayLayoutTarget {
    SplitH,
    SplitV,
    ToggleSplit,
    Tabbed,
    Stacking,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SwayAction {
    SetLayout { target: SwayLayoutTarget },
    FocusParent,
    FocusChild,
    ScratchpadShowAny,
    MoveFocusedToScratchpad,
    FocusScratchpadCon { con_id: i64 },
    ExitBindingMode,
    SwitchWorkspaceByName { name: String },
}
