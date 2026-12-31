use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NiriColumnSummary {
    #[serde(default)]
    pub column_index: u32,
    #[serde(default)]
    pub window_count: u16,
    #[serde(default)]
    pub is_focused: bool,
    #[serde(default)]
    pub is_tabbed: bool,
    #[serde(default)]
    pub is_floating: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_app_id: Option<String>,
    #[serde(default)]
    pub width_proportion: f32,
}

impl PartialEq for NiriColumnSummary {
    fn eq(&self, other: &Self) -> bool {
        self.column_index == other.column_index
            && self.window_count == other.window_count
            && self.is_focused == other.is_focused
            && self.is_tabbed == other.is_tabbed
            && self.is_floating == other.is_floating
            && self.active_app_id == other.active_app_id
            && self.width_proportion.to_bits() == other.width_proportion.to_bits()
    }
}

impl Eq for NiriColumnSummary {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NiriWorkspacePill {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub idx: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_focused: bool,
    #[serde(default)]
    pub column_count: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NiriStripState {
    #[serde(default)]
    pub workspaces: Vec<NiriWorkspacePill>,
    #[serde(default)]
    pub active_columns: Vec<NiriColumnSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focused_column_index: Option<u32>,
    #[serde(default)]
    pub floating_window_count: u16,
    #[serde(default)]
    pub overview_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NiriAction {
    ToggleOverview,
    FocusColumn { index: u32 },
    FocusColumnLeft,
    FocusColumnRight,
    CenterColumn,
    CyclePresetColumnWidth,
    MaximizeColumn,
    ToggleColumnTabbed,
    FocusWorkspaceUp,
    FocusWorkspaceDown,
}
