use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const fn default_keep_favorites() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThemePruneAction {
    Prune,
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PruneSkipReason {
    ActiveTheme,
    Favorite,
    Recent,
    WithinQuota,
    NewerThanCutoff,
    UnsafeOrSymlink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ThemePrunePolicy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_total_mib: Option<u64>,
    #[serde(default)]
    pub keep_recent: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub older_than_days: Option<u32>,
    #[serde(default = "default_keep_favorites")]
    pub keep_favorites: bool,
    #[serde(default)]
    pub include_cache: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now_unix: Option<u64>,
}

impl Default for ThemePrunePolicy {
    fn default() -> Self {
        Self {
            max_total_mib: None,
            keep_recent: 0,
            older_than_days: None,
            keep_favorites: true,
            include_cache: false,
            now_unix: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ThemePruneDecision {
    pub id: String,
    pub size_bytes: u64,
    pub effective_timestamp_unix: u64,
    pub action: ThemePruneAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<PruneSkipReason>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CachePruneSummary {
    pub included: bool,
    pub orphan_thumb_files: u32,
    pub orphan_thumb_bytes: u64,
    pub stale_temp_files: u32,
    pub stale_temp_bytes: u64,
    pub skipped_unsafe_entries: u32,
    pub reclaimed_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ThemePruneReport {
    pub ok: bool,
    pub code: String,
    pub message: String,
    pub dry_run: bool,
    pub active_theme: String,
    pub total_themes_scanned: u32,
    pub total_bytes_before: u64,
    pub projected_bytes_after: u64,
    pub reclaimable_theme_bytes: u64,
    pub reclaimed_theme_bytes: u64,
    pub prune_count: u32,
    pub keep_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota_bytes: Option<u64>,
    pub quota_exceeded_by_protected: bool,
    pub remaining_over_quota_bytes: u64,
    pub decisions_truncated: bool,
    pub decisions: Vec<ThemePruneDecision>,
    pub cache: CachePruneSummary,
}
