use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use aether_protocol::{
    CachePruneSummary, PruneSkipReason, ThemePruneAction, ThemePruneDecision, ThemePrunePolicy,
    ThemePruneReport,
};

use crate::store::{
    delete_installed_theme_safe, measure_theme_dir_bytes, safe_resolve_theme_dir,
    validate_store_theme_id,
};

pub const PRUNE_IPC_MAX_BYTES: usize = 56 * 1024;
const BYTES_PER_MIB: u64 = 1024 * 1024;
const SECONDS_PER_DAY: u64 = 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePruneCandidate {
    pub id: String,
    pub size_bytes: u64,
    pub last_used_unix: Option<u64>,
    pub mtime_unix: u64,
    pub is_favorite: bool,
    pub is_symlink_or_unsafe: bool,
}

impl ThemePruneCandidate {
    #[must_use]
    pub const fn effective_timestamp(&self) -> u64 {
        match self.last_used_unix {
            Some(ts) => ts,
            None => self.mtime_unix,
        }
    }
}

#[must_use]
pub fn compute_theme_prune_plan(
    candidates: &[ThemePruneCandidate],
    active_theme: &str,
    policy: &ThemePrunePolicy,
    now_unix: u64,
) -> ThemePruneReport {
    let active_trimmed = active_theme.trim();
    let total_bytes_before: u64 = candidates
        .iter()
        .filter(|c| !c.is_symlink_or_unsafe)
        .map(|c| c.size_bytes)
        .fold(0u64, u64::saturating_add);
    let quota_bytes = policy
        .max_total_mib
        .map(|mib| mib.saturating_mul(BYTES_PER_MIB));

    let active_known = !active_trimmed.is_empty()
        && candidates
            .iter()
            .any(|c| !c.is_symlink_or_unsafe && c.id == active_trimmed);
    if !active_known {
        return empty_error_report(
            "active_theme_unknown",
            active_trimmed,
            candidates.len() as u32,
            total_bytes_before,
            quota_bytes,
            true,
        );
    }

    let (mut decisions, evictable) = partition_protected(candidates, active_trimmed, policy);
    let mut remaining_bytes = total_bytes_before;
    let mut reclaimable_bytes: u64 = 0;

    apply_eviction_rules(
        evictable,
        policy,
        now_unix,
        quota_bytes,
        &mut remaining_bytes,
        &mut reclaimable_bytes,
        &mut decisions,
    );

    decisions.sort_by(|a, b| {
        action_rank(a.action)
            .cmp(&action_rank(b.action))
            .then_with(|| a.effective_timestamp_unix.cmp(&b.effective_timestamp_unix))
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
            .then_with(|| a.id.cmp(&b.id))
    });

    let prune_count = decisions
        .iter()
        .filter(|d| d.action == ThemePruneAction::Prune)
        .count() as u32;
    let keep_count = decisions.len() as u32 - prune_count;
    let (quota_exceeded_by_protected, remaining_over_quota_bytes) = match quota_bytes {
        Some(limit) if remaining_bytes > limit => (true, remaining_bytes - limit),
        _ => (false, 0),
    };

    let mut report = ThemePruneReport {
        ok: true,
        code: "dry_run_ready".to_owned(),
        message: String::new(),
        dry_run: true,
        active_theme: active_trimmed.to_owned(),
        total_themes_scanned: candidates.len() as u32,
        total_bytes_before,
        projected_bytes_after: remaining_bytes,
        reclaimable_theme_bytes: reclaimable_bytes,
        reclaimed_theme_bytes: 0,
        prune_count,
        keep_count,
        quota_bytes,
        quota_exceeded_by_protected,
        remaining_over_quota_bytes,
        decisions_truncated: false,
        decisions,
        cache: CachePruneSummary {
            included: policy.include_cache,
            ..CachePruneSummary::default()
        },
    };
    truncate_prune_report_for_ipc(&mut report);
    report
}

fn partition_protected<'a>(
    candidates: &'a [ThemePruneCandidate],
    active_theme: &str,
    policy: &ThemePrunePolicy,
) -> (Vec<ThemePruneDecision>, Vec<&'a ThemePruneCandidate>) {
    let mut decisions = Vec::with_capacity(candidates.len());
    let mut non_fixed: Vec<&ThemePruneCandidate> = Vec::new();

    for cand in candidates {
        if cand.is_symlink_or_unsafe {
            decisions.push(keep_decision(cand, PruneSkipReason::UnsafeOrSymlink));
        } else if cand.id == active_theme {
            decisions.push(keep_decision(cand, PruneSkipReason::ActiveTheme));
        } else if policy.keep_favorites && cand.is_favorite {
            decisions.push(keep_decision(cand, PruneSkipReason::Favorite));
        } else {
            non_fixed.push(cand);
        }
    }

    non_fixed.sort_by(|a, b| {
        b.effective_timestamp()
            .cmp(&a.effective_timestamp())
            .then_with(|| a.size_bytes.cmp(&b.size_bytes))
            .then_with(|| a.id.cmp(&b.id))
    });

    let keep_recent = (policy.keep_recent as usize).min(non_fixed.len());
    for cand in non_fixed.iter().take(keep_recent) {
        decisions.push(keep_decision(cand, PruneSkipReason::Recent));
    }
    let evictable = non_fixed.into_iter().skip(keep_recent).collect();
    (decisions, evictable)
}

fn apply_eviction_rules(
    mut evictable: Vec<&ThemePruneCandidate>,
    policy: &ThemePrunePolicy,
    now_unix: u64,
    quota_bytes: Option<u64>,
    remaining_bytes: &mut u64,
    reclaimable_bytes: &mut u64,
    decisions: &mut Vec<ThemePruneDecision>,
) {
    evictable.sort_by(|a, b| {
        a.effective_timestamp()
            .cmp(&b.effective_timestamp())
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
            .then_with(|| a.id.cmp(&b.id))
    });

    let cutoff = policy
        .older_than_days
        .map(|days| now_unix.saturating_sub(u64::from(days).saturating_mul(SECONDS_PER_DAY)));

    let mut after_age: Vec<&ThemePruneCandidate> = Vec::with_capacity(evictable.len());
    for cand in evictable {
        if let Some(limit_ts) = cutoff
            && cand.effective_timestamp() < limit_ts
        {
            *remaining_bytes = remaining_bytes.saturating_sub(cand.size_bytes);
            *reclaimable_bytes = reclaimable_bytes.saturating_add(cand.size_bytes);
            decisions.push(prune_decision(cand));
        } else {
            after_age.push(cand);
        }
    }

    for cand in after_age {
        if let Some(limit_bytes) = quota_bytes
            && *remaining_bytes > limit_bytes
        {
            *remaining_bytes = remaining_bytes.saturating_sub(cand.size_bytes);
            *reclaimable_bytes = reclaimable_bytes.saturating_add(cand.size_bytes);
            decisions.push(prune_decision(cand));
        } else {
            let reason = if cutoff.is_some() && quota_bytes.is_none() {
                PruneSkipReason::NewerThanCutoff
            } else {
                PruneSkipReason::WithinQuota
            };
            decisions.push(keep_decision(cand, reason));
        }
    }
}

pub fn truncate_prune_report_for_ipc(report: &mut ThemePruneReport) {
    while !report.decisions.is_empty() {
        let size = serde_json::to_string(report).map_or(0, |s| s.len());
        if size <= PRUNE_IPC_MAX_BYTES {
            return;
        }
        let next_len = (report.decisions.len() * 3) / 4;
        report.decisions.truncate(next_len);
        report.decisions_truncated = true;
    }
}

#[must_use]
pub fn is_git_repo_themes_dir(themes_root: &Path) -> bool {
    let canonical = match themes_root.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let mut cur: Option<&Path> = Some(canonical.as_path());
    for _ in 0..4 {
        let Some(dir) = cur else {
            break;
        };
        let git_entry = dir.join(".git");
        if let Ok(meta) = fs::symlink_metadata(&git_entry)
            && (meta.is_dir() || meta.is_file())
        {
            return true;
        }
        cur = dir.parent();
    }
    false
}

#[must_use]
pub fn scan_theme_prune_candidates(
    themes_root: &Path,
    favorites: &BTreeSet<String>,
) -> Vec<ThemePruneCandidate> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(themes_root) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name == "registry.json" || name.starts_with('.') {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let mtime_unix = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());

        if meta.file_type().is_symlink() {
            out.push(ThemePruneCandidate {
                id: name.to_owned(),
                size_bytes: 0,
                last_used_unix: None,
                mtime_unix,
                is_favorite: false,
                is_symlink_or_unsafe: true,
            });
            continue;
        }
        if !meta.is_dir() {
            continue;
        }
        if !validate_store_theme_id(name) || safe_resolve_theme_dir(themes_root, name).is_err() {
            out.push(ThemePruneCandidate {
                id: name.to_owned(),
                size_bytes: 0,
                last_used_unix: None,
                mtime_unix,
                is_favorite: false,
                is_symlink_or_unsafe: true,
            });
            continue;
        }
        let size_bytes = measure_theme_dir_bytes(&path);
        out.push(ThemePruneCandidate {
            id: name.to_owned(),
            size_bytes,
            last_used_unix: None,
            mtime_unix,
            is_favorite: favorites.contains(name),
            is_symlink_or_unsafe: false,
        });
    }
    out
}

#[must_use]
pub fn is_blake3_cache_filename(name: &str) -> bool {
    let Some((stem, _ext)) = name.rsplit_once('.') else {
        return false;
    };
    stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit())
}

#[must_use]
pub fn is_stale_temp_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".tmp")
        || lower.ends_with(".part")
        || lower.ends_with(".aether.tar.zst")
        || lower.ends_with(".tar.zst")
        || lower.ends_with(".sig")
}

#[must_use]
pub fn extract_theme_thumb_owner(name: &str) -> Option<String> {
    if is_blake3_cache_filename(name) || is_stale_temp_filename(name) {
        return None;
    }
    let (stem, ext) = name.rsplit_once('.')?;
    let ext_lower = ext.to_ascii_lowercase();
    if !matches!(ext_lower.as_str(), "webp" | "png" | "jpg" | "jpeg") {
        return None;
    }
    let owner = stem.split("__").next().unwrap_or(stem);
    if validate_store_theme_id(owner) {
        Some(owner.to_owned())
    } else {
        None
    }
}

#[must_use]
pub fn scan_and_prune_cache(
    cache_dir: &Path,
    kept_theme_ids: &BTreeSet<String>,
    dry_run: bool,
) -> CachePruneSummary {
    let mut summary = CachePruneSummary {
        included: true,
        ..CachePruneSummary::default()
    };
    process_cache_subdir(
        &cache_dir.join("thumbs"),
        kept_theme_ids,
        false,
        dry_run,
        &mut summary,
    );
    process_cache_subdir(
        &cache_dir.join("store"),
        kept_theme_ids,
        true,
        dry_run,
        &mut summary,
    );
    summary
}

fn process_cache_subdir(
    subdir: &Path,
    kept_theme_ids: &BTreeSet<String>,
    allow_bundle_leftovers: bool,
    dry_run: bool,
    summary: &mut CachePruneSummary,
) {
    let Ok(dir_meta) = fs::symlink_metadata(subdir) else {
        return;
    };
    if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
        if dir_meta.file_type().is_symlink() {
            summary.skipped_unsafe_entries = summary.skipped_unsafe_entries.saturating_add(1);
        }
        return;
    }
    let Ok(canonical_dir) = subdir.canonicalize() else {
        return;
    };
    let Ok(entries) = fs::read_dir(&canonical_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            summary.skipped_unsafe_entries = summary.skipped_unsafe_entries.saturating_add(1);
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        let Ok(canonical_file) = path.canonicalize() else {
            continue;
        };
        if canonical_file.parent() != Some(canonical_dir.as_path()) {
            summary.skipped_unsafe_entries = summary.skipped_unsafe_entries.saturating_add(1);
            continue;
        }
        let len = meta.len();
        if is_stale_temp_filename(name)
            && (allow_bundle_leftovers
                || name.to_ascii_lowercase().ends_with(".tmp")
                || name.to_ascii_lowercase().ends_with(".part"))
        {
            summary.stale_temp_files = summary.stale_temp_files.saturating_add(1);
            summary.stale_temp_bytes = summary.stale_temp_bytes.saturating_add(len);
            if !dry_run && fs::remove_file(&canonical_file).is_ok() {
                summary.reclaimed_bytes = summary.reclaimed_bytes.saturating_add(len);
            }
        } else if !allow_bundle_leftovers
            && let Some(owner) = extract_theme_thumb_owner(name)
            && !kept_theme_ids.contains(&owner)
        {
            summary.orphan_thumb_files = summary.orphan_thumb_files.saturating_add(1);
            summary.orphan_thumb_bytes = summary.orphan_thumb_bytes.saturating_add(len);
            if !dry_run && fs::remove_file(&canonical_file).is_ok() {
                summary.reclaimed_bytes = summary.reclaimed_bytes.saturating_add(len);
            }
        }
    }
}

#[must_use]
pub fn execute_theme_prune(
    themes_root: &Path,
    cache_dir: Option<&Path>,
    active_theme: &str,
    favorites: &BTreeSet<String>,
    policy: &ThemePrunePolicy,
    dry_run: bool,
    now_unix: u64,
) -> ThemePruneReport {
    let candidates = scan_theme_prune_candidates(themes_root, favorites);
    let mut plan = compute_theme_prune_plan(&candidates, active_theme, policy, now_unix);
    plan.dry_run = dry_run;

    if !plan.ok {
        return plan;
    }

    if !dry_run && is_git_repo_themes_dir(themes_root) {
        plan.ok = false;
        plan.code = "git_checkout_protected".to_owned();
        return plan;
    }

    let kept_ids: BTreeSet<String> = candidates
        .iter()
        .filter(|c| !c.is_symlink_or_unsafe)
        .filter(|c| {
            !plan
                .decisions
                .iter()
                .any(|d| d.id == c.id && d.action == ThemePruneAction::Prune)
        })
        .map(|c| c.id.clone())
        .collect();

    if !dry_run {
        let to_remove: Vec<(String, u64)> = plan
            .decisions
            .iter()
            .filter(|d| d.action == ThemePruneAction::Prune)
            .map(|d| (d.id.clone(), d.size_bytes))
            .collect();
        let mut reclaimed: u64 = 0;
        for (id, bytes) in to_remove {
            if delete_installed_theme_safe(themes_root, &id, active_theme).is_ok() {
                reclaimed = reclaimed.saturating_add(bytes);
            }
        }
        plan.reclaimed_theme_bytes = reclaimed;
        plan.code = "ok".to_owned();
    }

    if policy.include_cache
        && let Some(cache) = cache_dir
    {
        plan.cache = scan_and_prune_cache(cache, &kept_ids, dry_run);
    }

    truncate_prune_report_for_ipc(&mut plan);
    plan
}

fn keep_decision(cand: &ThemePruneCandidate, reason: PruneSkipReason) -> ThemePruneDecision {
    ThemePruneDecision {
        id: cand.id.clone(),
        size_bytes: cand.size_bytes,
        effective_timestamp_unix: cand.effective_timestamp(),
        action: ThemePruneAction::Keep,
        reason: Some(reason),
    }
}

fn prune_decision(cand: &ThemePruneCandidate) -> ThemePruneDecision {
    ThemePruneDecision {
        id: cand.id.clone(),
        size_bytes: cand.size_bytes,
        effective_timestamp_unix: cand.effective_timestamp(),
        action: ThemePruneAction::Prune,
        reason: None,
    }
}

fn empty_error_report(
    code: &str,
    active_theme: &str,
    scanned: u32,
    total_bytes: u64,
    quota_bytes: Option<u64>,
    dry_run: bool,
) -> ThemePruneReport {
    ThemePruneReport {
        ok: false,
        code: code.to_owned(),
        message: String::new(),
        dry_run,
        active_theme: active_theme.to_owned(),
        total_themes_scanned: scanned,
        total_bytes_before: total_bytes,
        projected_bytes_after: total_bytes,
        reclaimable_theme_bytes: 0,
        reclaimed_theme_bytes: 0,
        prune_count: 0,
        keep_count: scanned,
        quota_bytes,
        quota_exceeded_by_protected: false,
        remaining_over_quota_bytes: 0,
        decisions_truncated: false,
        decisions: Vec::new(),
        cache: CachePruneSummary::default(),
    }
}

const fn action_rank(action: ThemePruneAction) -> u8 {
    match action {
        ThemePruneAction::Prune => 0,
        ThemePruneAction::Keep => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn cand(id: &str, mib: u64, ts: u64, fav: bool, unsafe_flag: bool) -> ThemePruneCandidate {
        ThemePruneCandidate {
            id: id.to_owned(),
            size_bytes: mib * BYTES_PER_MIB,
            last_used_unix: Some(ts),
            mtime_unix: ts,
            is_favorite: fav,
            is_symlink_or_unsafe: unsafe_flag,
        }
    }

    fn write_theme_with_bytes(root: &Path, id: &str, payload_bytes: usize) {
        let dir = root.join(id);
        assert!(fs::create_dir_all(&dir).is_ok());
        assert!(fs::write(dir.join("manifest.json"), r#"{"id":"x"}"#).is_ok());
        assert!(fs::write(dir.join("wall.bin"), vec![1u8; payload_bytes]).is_ok());
    }

    #[test]
    fn aggressive_zero_quota_protects_active_and_favorites() {
        let list = vec![
            cand("active-one", 20, 100, false, false),
            cand("fav-one", 15, 50, true, false),
            cand("normal-old", 10, 10, false, false),
        ];
        let policy = ThemePrunePolicy {
            max_total_mib: Some(0),
            keep_favorites: true,
            ..ThemePrunePolicy::default()
        };
        let report = compute_theme_prune_plan(&list, "active-one", &policy, 1_000);
        assert!(report.ok);
        assert_eq!(report.prune_count, 1);
        assert_eq!(report.keep_count, 2);
        assert!(report.quota_exceeded_by_protected);
        assert_eq!(report.remaining_over_quota_bytes, 35 * BYTES_PER_MIB);
        assert_eq!(report.projected_bytes_after, 35 * BYTES_PER_MIB);
        assert_eq!(report.reclaimable_theme_bytes, 10 * BYTES_PER_MIB);
    }

    #[test]
    fn fails_closed_on_empty_or_unknown_active_theme() {
        let list = vec![cand("alpha", 10, 100, false, false)];
        let policy = ThemePrunePolicy {
            max_total_mib: Some(0),
            ..ThemePrunePolicy::default()
        };
        let r1 = compute_theme_prune_plan(&list, "", &policy, 200);
        assert!(!r1.ok);
        assert_eq!(r1.code, "active_theme_unknown");
        assert_eq!(r1.prune_count, 0);

        let r2 = compute_theme_prune_plan(&list, "missing", &policy, 200);
        assert!(!r2.ok);
        assert_eq!(r2.code, "active_theme_unknown");
    }

    #[test]
    fn keep_recent_and_older_than_days_respect_eviction_order() {
        let now = 100 * SECONDS_PER_DAY;
        let list = vec![
            cand("active", 10, now, false, false),
            cand("recent-1", 10, now - SECONDS_PER_DAY, false, false),
            cand("tie-small", 5, 10 * SECONDS_PER_DAY, false, false),
            cand("tie-large", 25, 10 * SECONDS_PER_DAY, false, false),
            cand("fresh-big", 30, now - 2 * SECONDS_PER_DAY, false, false),
        ];
        let policy = ThemePrunePolicy {
            max_total_mib: Some(30),
            keep_recent: 1,
            older_than_days: Some(30),
            keep_favorites: true,
            include_cache: false,
            now_unix: Some(now),
        };
        let report = compute_theme_prune_plan(&list, "active", &policy, now);
        assert!(report.ok);
        let pruned_ids: Vec<&str> = report
            .decisions
            .iter()
            .filter(|d| d.action == ThemePruneAction::Prune)
            .map(|d| d.id.as_str())
            .collect();
        assert_eq!(pruned_ids, vec!["tie-large", "tie-small", "fresh-big"]);
        assert!(report.decisions.iter().any(|d| {
            d.id == "recent-1"
                && d.action == ThemePruneAction::Keep
                && d.reason == Some(PruneSkipReason::Recent)
        }));
    }

    #[cfg(unix)]
    #[cfg(unix)]
    fn seed_symlink_and_cache_fixture(
        themes_root: &Path,
        cache_root: &Path,
        outside: &Path,
    ) -> String {
        assert!(fs::create_dir_all(cache_root.join("thumbs")).is_ok());
        assert!(fs::create_dir_all(cache_root.join("store")).is_ok());
        assert!(fs::create_dir_all(cache_root.join("sounds")).is_ok());
        write_theme_with_bytes(themes_root, "active-theme", 2048);
        write_theme_with_bytes(themes_root, "old-theme", 4096);
        write_theme_with_bytes(outside, "canary-theme", 1024);
        assert!(fs::write(outside.join("canary.txt"), b"safe").is_ok());
        assert!(
            std::os::unix::fs::symlink(
                outside.join("canary-theme"),
                themes_root.join("evil-theme")
            )
            .is_ok()
        );
        assert!(
            std::os::unix::fs::symlink(
                outside.join("canary.txt"),
                cache_root.join("thumbs").join("orphan-link.webp")
            )
            .is_ok()
        );
        let blake3_name = format!("{}.webp", "a".repeat(64));
        let files = [
            (cache_root.join("thumbs").join(&blake3_name), 512usize),
            (cache_root.join("thumbs").join("active-theme.webp"), 100),
            (cache_root.join("thumbs").join("old-theme.webp"), 200),
            (cache_root.join("thumbs").join("ghost-theme.webp"), 300),
            (cache_root.join("store").join("leftover.tmp"), 250),
            (cache_root.join("sounds").join("chime.ogg"), 400),
        ];
        for (path, size) in files {
            assert!(fs::write(path, vec![7u8; size]).is_ok());
        }
        blake3_name
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_in_themes_and_cache_and_preserves_blake3_lru() {
        let (Ok(tmp), Ok(outside)) = (tempdir(), tempdir()) else {
            return;
        };
        let themes_root = tmp.path().join("themes");
        let cache_root = tmp.path().join("cache");
        let blake3_name = seed_symlink_and_cache_fixture(&themes_root, &cache_root, outside.path());

        let policy = ThemePrunePolicy {
            max_total_mib: Some(0),
            keep_recent: 0,
            older_than_days: None,
            keep_favorites: true,
            include_cache: true,
            now_unix: Some(1_000_000),
        };
        let dry = execute_theme_prune(
            &themes_root,
            Some(&cache_root),
            "active-theme",
            &BTreeSet::new(),
            &policy,
            true,
            1_000_000,
        );
        assert!(dry.ok);
        assert_eq!(dry.prune_count, 1);
        assert!(themes_root.join("old-theme").is_dir());
        assert_eq!(dry.cache.orphan_thumb_files, 2);
        assert_eq!(dry.cache.stale_temp_files, 1);
        assert_eq!(dry.cache.skipped_unsafe_entries, 1);
        assert_eq!(dry.cache.reclaimed_bytes, 0);

        let applied = execute_theme_prune(
            &themes_root,
            Some(&cache_root),
            "active-theme",
            &BTreeSet::new(),
            &policy,
            false,
            1_000_000,
        );
        assert!(applied.ok);
        assert_eq!(applied.code, "ok");
        assert!(!themes_root.join("old-theme").exists());
        assert!(themes_root.join("active-theme").is_dir());
        assert!(outside.path().join("canary-theme").is_dir());
        assert!(outside.path().join("canary.txt").is_file());
        assert!(cache_root.join("thumbs").join(&blake3_name).is_file());
        assert!(
            cache_root
                .join("thumbs")
                .join("active-theme.webp")
                .is_file()
        );
        assert!(!cache_root.join("thumbs").join("old-theme.webp").exists());
        assert!(!cache_root.join("thumbs").join("ghost-theme.webp").exists());
        assert!(!cache_root.join("store").join("leftover.tmp").exists());
        assert!(cache_root.join("sounds").join("chime.ogg").is_file());
    }

    #[test]
    fn refuses_apply_on_git_checkout_and_truncates_large_ipc_reports() {
        let tmp = match tempdir() {
            Ok(t) => t,
            Err(e) => {
                assert!(e.to_string().is_empty());
                return;
            }
        };
        assert!(fs::create_dir_all(tmp.path().join(".git")).is_ok());
        let themes_root = tmp.path().join("themes");
        write_theme_with_bytes(&themes_root, "active-theme", 1024);
        write_theme_with_bytes(&themes_root, "other-theme", 1024);

        let policy = ThemePrunePolicy {
            max_total_mib: Some(0),
            ..ThemePrunePolicy::default()
        };
        let blocked = execute_theme_prune(
            &themes_root,
            None,
            "active-theme",
            &BTreeSet::new(),
            &policy,
            false,
            10_000,
        );
        assert!(!blocked.ok);
        assert_eq!(blocked.code, "git_checkout_protected");
        assert!(themes_root.join("other-theme").is_dir());

        let many: Vec<ThemePruneCandidate> = (0..1200)
            .map(|i| {
                cand(
                    &format!("theme-long-identifier-name-{i:04}"),
                    10,
                    i as u64,
                    false,
                    false,
                )
            })
            .collect();
        let report =
            compute_theme_prune_plan(&many, "theme-long-identifier-name-0000", &policy, 5000);
        let wire = serde_json::to_string(&report).unwrap_or_default();
        assert!(wire.len() <= PRUNE_IPC_MAX_BYTES, "wire={}", wire.len());
        assert!(report.decisions_truncated);
        assert_eq!(report.total_themes_scanned, 1200);
    }
}
