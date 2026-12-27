use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use aether_protocol::{
    DesktopAppId, LauncherBlockSize, LauncherModularBlockConfig, LauncherModularBlockId,
    LauncherModularConfig, LauncherUsageEntry,
};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::write_atomic;

pub const MAX_LAUNCHER_USAGE_ENTRIES: usize = 256;
pub const LAUNCHER_USAGE_SCHEMA_VERSION: u32 = 1;
pub const LAUNCHER_USAGE_FILENAME: &str = "launcher_usage.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordOutcome {
    Recorded { pruned: bool },
    Rejected,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherUsageStore {
    #[serde(default = "default_usage_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub entries: BTreeMap<String, LauncherUsageEntry>,
}

const fn default_usage_schema_version() -> u32 {
    LAUNCHER_USAGE_SCHEMA_VERSION
}

impl LauncherUsageStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn record(&mut self, desktop_id: &str, now_unix: i64) -> RecordOutcome {
        let Some(id) = sanitize_desktop_id(desktop_id) else {
            return RecordOutcome::Rejected;
        };
        let entry = self.entries.entry(id).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.last_launched_unix = now_unix;
        let pruned = self.prune_overflow();
        RecordOutcome::Recorded { pruned }
    }

    #[must_use]
    pub fn top_by_recency(&self, limit: usize) -> Vec<(String, LauncherUsageEntry)> {
        self.rank_by(
            |a, b| {
                b.1.last_launched_unix
                    .cmp(&a.1.last_launched_unix)
                    .then_with(|| b.1.count.cmp(&a.1.count))
            },
            limit,
        )
    }

    #[must_use]
    pub fn top_by_frequency(&self, limit: usize) -> Vec<(String, LauncherUsageEntry)> {
        self.rank_by(
            |a, b| {
                b.1.count
                    .cmp(&a.1.count)
                    .then_with(|| b.1.last_launched_unix.cmp(&a.1.last_launched_unix))
            },
            limit,
        )
    }

    fn rank_by<F>(&self, mut cmp: F, limit: usize) -> Vec<(String, LauncherUsageEntry)>
    where
        F: FnMut(
            &(String, LauncherUsageEntry),
            &(String, LauncherUsageEntry),
        ) -> std::cmp::Ordering,
    {
        let mut entries: Vec<(String, LauncherUsageEntry)> = self
            .entries
            .iter()
            .map(|(id, entry)| (id.clone(), *entry))
            .collect();
        entries.sort_by(|a, b| cmp(a, b));
        entries.truncate(limit);
        entries
    }

    fn prune_overflow(&mut self) -> bool {
        if self.entries.len() <= MAX_LAUNCHER_USAGE_ENTRIES {
            return false;
        }
        let mut ranked: Vec<(String, LauncherUsageEntry)> = self
            .entries
            .iter()
            .map(|(id, entry)| (id.clone(), *entry))
            .collect();
        ranked.sort_by(|a, b| {
            a.1.count
                .cmp(&b.1.count)
                .then_with(|| a.1.last_launched_unix.cmp(&b.1.last_launched_unix))
        });
        let drop_count = self.entries.len() - MAX_LAUNCHER_USAGE_ENTRIES;
        for (id, _) in ranked.into_iter().take(drop_count) {
            self.entries.remove(&id);
        }
        true
    }

    pub fn load(path: &Path) -> Result<Self, CoreError> {
        if !path.is_file() {
            return Ok(Self::new());
        }
        let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let store = serde_json::from_str(&raw).map_err(aether_protocol::ProtocolError::from)?;
        Ok(store)
    }

    pub fn persist(&self, path: &Path) -> Result<(), CoreError> {
        let bytes =
            serde_json::to_vec_pretty(self).map_err(aether_protocol::ProtocolError::from)?;
        write_atomic(path, &bytes)
    }
}

#[must_use]
pub fn sanitize_desktop_id(raw: &str) -> Option<String> {
    DesktopAppId::new(raw.trim()).ok().map(String::from)
}

#[must_use]
pub fn normalize_launcher_modular_config(config: &LauncherModularConfig) -> LauncherModularConfig {
    let mut seen: Vec<LauncherModularBlockId> = Vec::new();
    let mut blocks: Vec<LauncherModularBlockConfig> = Vec::with_capacity(config.blocks.len() + 1);
    for block in &config.blocks {
        if seen.contains(&block.id) {
            continue;
        }
        seen.push(block.id);
        blocks.push(block.clone());
    }

    for id in LauncherModularBlockId::ALL {
        if !seen.contains(&id) {
            blocks.push(default_block_config(id));
        }
    }

    if !blocks.iter().any(|block| block.visible) {
        if let Some(first) = blocks.first_mut() {
            first.visible = true;
        }
    }

    LauncherModularConfig { blocks }
}

#[must_use]
pub fn default_block_config(id: LauncherModularBlockId) -> LauncherModularBlockConfig {
    LauncherModularBlockConfig::new(id, true, default_size_for(id))
}

#[must_use]
pub const fn default_size_for(id: LauncherModularBlockId) -> LauncherBlockSize {
    match id {
        LauncherModularBlockId::Favorites | LauncherModularBlockId::Categories => {
            LauncherBlockSize::Grid2Col
        }
        LauncherModularBlockId::Recents | LauncherModularBlockId::Recommended => {
            LauncherBlockSize::List
        }
        LauncherModularBlockId::System => LauncherBlockSize::Compact,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_deduplicates_blocks_by_id() {
        let config = LauncherModularConfig {
            blocks: vec![
                LauncherModularBlockConfig::new(
                    LauncherModularBlockId::Favorites,
                    true,
                    LauncherBlockSize::Compact,
                ),
                LauncherModularBlockConfig::new(
                    LauncherModularBlockId::Favorites,
                    false,
                    LauncherBlockSize::List,
                ),
            ],
        };
        let normalized = normalize_launcher_modular_config(&config);
        assert_eq!(
            normalized
                .blocks
                .iter()
                .filter(|b| b.id == LauncherModularBlockId::Favorites)
                .count(),
            1
        );
        assert_eq!(normalized.blocks[0].size, LauncherBlockSize::Compact);
    }

    #[test]
    fn normalize_fills_missing_blocks_in_default_order() {
        let config = LauncherModularConfig {
            blocks: vec![LauncherModularBlockConfig::new(
                LauncherModularBlockId::System,
                true,
                LauncherBlockSize::List,
            )],
        };
        let normalized = normalize_launcher_modular_config(&config);
        let mut ids: Vec<LauncherModularBlockId> = normalized.blocks.iter().map(|b| b.id).collect();
        ids.sort_unstable();
        let mut expected = LauncherModularBlockId::ALL.to_vec();
        expected.sort_unstable();
        assert_eq!(ids, expected);
        assert_eq!(normalized.blocks[0].id, LauncherModularBlockId::System);
    }

    #[test]
    fn normalize_guarantees_at_least_one_visible_block() {
        let config = LauncherModularConfig {
            blocks: vec![
                LauncherModularBlockConfig::new(
                    LauncherModularBlockId::Favorites,
                    false,
                    LauncherBlockSize::Compact,
                ),
                LauncherModularBlockConfig::new(
                    LauncherModularBlockId::System,
                    false,
                    LauncherBlockSize::Compact,
                ),
            ],
        };
        let normalized = normalize_launcher_modular_config(&config);
        assert!(normalized.blocks.iter().any(|b| b.visible));
    }

    #[test]
    fn normalize_resets_to_default() {
        let normalized = normalize_launcher_modular_config(&LauncherModularConfig::default());
        assert_eq!(normalized, LauncherModularConfig::default());
    }

    #[test]
    fn sanitize_accepts_valid_and_rejects_invalid_desktop_ids() {
        assert_eq!(
            sanitize_desktop_id("com.mitchellh.ghostty").as_deref(),
            Some("com.mitchellh.ghostty")
        );
        assert_eq!(
            sanitize_desktop_id("  firefox  ").as_deref(),
            Some("firefox")
        );
        assert_eq!(sanitize_desktop_id("../etc/passwd"), None);
        assert_eq!(sanitize_desktop_id(""), None);
    }

    #[test]
    fn record_increments_count_and_rejects_invalid_ids() {
        let mut store = LauncherUsageStore::new();
        assert_eq!(
            store.record("firefox", 100),
            RecordOutcome::Recorded { pruned: false }
        );
        assert_eq!(
            store.record("firefox", 200),
            RecordOutcome::Recorded { pruned: false }
        );
        assert_eq!(store.entries["firefox"].count, 2);
        assert_eq!(store.entries["firefox"].last_launched_unix, 200);
        assert_eq!(store.record("../evil", 300), RecordOutcome::Rejected);
    }

    #[test]
    fn count_saturates_at_u64_max() {
        let mut store = LauncherUsageStore::new();
        let _ = store.record("firefox", 1);
        if let Some(entry) = store.entries.get_mut("firefox") {
            entry.count = u64::MAX;
        }
        assert_eq!(
            store.record("firefox", 2),
            RecordOutcome::Recorded { pruned: false }
        );
        assert_eq!(store.entries["firefox"].count, u64::MAX);
    }

    #[test]
    fn prunes_least_used_oldest_entries_beyond_capacity() {
        let mut store = LauncherUsageStore::new();
        for index in 0..MAX_LAUNCHER_USAGE_ENTRIES {
            let id = format!("app-{index:04}");
            assert_eq!(
                store.record(&id, index as i64),
                RecordOutcome::Recorded { pruned: false }
            );
        }
        assert_eq!(store.len(), MAX_LAUNCHER_USAGE_ENTRIES);
        let _ = store.record("brand-new", 10_000);
        assert_eq!(store.len(), MAX_LAUNCHER_USAGE_ENTRIES);
        assert!(store.entries.contains_key("brand-new"));
        assert!(!store.entries.contains_key("app-0000"));
    }

    #[test]
    fn ranks_by_recency_and_frequency() {
        let mut store = LauncherUsageStore::new();
        let _ = store.record("old", 1);
        let _ = store.record("old", 2);
        let _ = store.record("frequent", 50);
        let _ = store.record("frequent", 60);
        let _ = store.record("frequent", 70);
        let _ = store.record("recent", 100);

        let recents = store.top_by_recency(2);
        assert_eq!(recents[0].0, "recent");
        assert_eq!(recents[1].0, "frequent");

        let frequent = store.top_by_frequency(2);
        assert_eq!(frequent[0].0, "frequent");
        assert_eq!(frequent[1].0, "old");
    }

    #[test]
    fn load_returns_empty_for_missing_file_and_errors_on_corrupt()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("usage.json");

        let loaded = LauncherUsageStore::load(&path)?;
        assert!(loaded.is_empty());

        std::fs::write(&path, b"{ not valid json")?;
        assert!(LauncherUsageStore::load(&path).is_err());
        Ok(())
    }

    #[test]
    fn persist_and_reload_roundtrips_entries() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("usage.json");
        let mut store = LauncherUsageStore::new();
        let _ = store.record("firefox", 42);
        store.persist(&path)?;
        let reloaded = LauncherUsageStore::load(&path)?;
        assert_eq!(reloaded, store);
        Ok(())
    }
}
