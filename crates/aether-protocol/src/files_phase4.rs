use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileTransferSimulationPayload {
    pub dest_dir: String,
    #[serde(default)]
    pub is_move: bool,
    pub file_count: u32,
    pub dir_count: u32,
    pub total_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_bytes: Option<u64>,
    #[serde(default)]
    pub has_enough_space: bool,
    #[serde(default)]
    pub collisions: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub truncated: bool,
    pub equivalent_command: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileGitEntryStatus {
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileGitStatusPayload {
    pub dir: String,
    #[serde(default)]
    pub is_repo: bool,
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub dirty_count: u32,
    #[serde(default)]
    pub untracked_count: u32,
    #[serde(default)]
    pub entries: Vec<FileGitEntryStatus>,
    #[serde(default)]
    pub truncated: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileHashPayload {
    pub path: String,
    pub blake3: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileDuplicateGroup {
    pub blake3: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileDuplicatesPayload {
    pub request_id: u64,
    pub root_dir: String,
    #[serde(default)]
    pub groups: Vec<FileDuplicateGroup>,
    #[serde(default)]
    pub recoverable_bytes: u64,
    #[serde(default)]
    pub truncated: bool,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub cancelled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileTerminalCommandEntry {
    pub label: String,
    pub command: String,
    pub timestamp_unix: u64,
}
