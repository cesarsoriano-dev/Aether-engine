use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShellHookTarget {
    #[default]
    Auto,
    Zsh,
    Bash,
    Fish,
    All,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShellHookEntry {
    #[serde(default)]
    pub shell: String,
    #[serde(default)]
    pub rc_path: String,
    #[serde(default)]
    pub file_exists: bool,
    #[serde(default)]
    pub installed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TerminalFetchHookStatusPayload {
    #[serde(default)]
    pub active_shell: String,
    #[serde(default)]
    pub active_installed: bool,
    #[serde(default)]
    pub shells: Vec<ShellHookEntry>,
}
