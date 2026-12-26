use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use aether_protocol::{SafeRelativePath, ThemeId, ThemeManifest};
use serde::{Deserialize, Serialize};

use crate::downloader::blake3_bytes_hex;
use crate::error::CoreError;
use crate::migrate::is_path_inside_git_checkout;
use crate::storage::write_atomic;
use crate::studio::sha256_hex;
use crate::supply_chain::theme_audit_limits;

pub const THEME_INDEX_SCHEMA_VERSION: u32 = 1;
pub const THEME_INDEX_FILENAME: &str = "theme-index.json";
const MAX_THEME_INDEX_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemeDeltaMode {
    #[default]
    DryRun,
    Apply,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeFileDigest {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub blake3: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeFileIndex {
    pub schema_version: u32,
    pub theme_id: String,
    pub version: String,
    pub files: Vec<ThemeFileDigest>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeDeltaPlan {
    pub theme_id: String,
    pub added: Vec<ThemeFileDigest>,
    pub modified: Vec<ThemeFileDigest>,
    pub removed: Vec<String>,
    pub unchanged_count: usize,
    pub download_bytes: u64,
    pub total_target_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeDeltaApplyReport {
    pub plan: ThemeDeltaPlan,
    pub applied: bool,
    pub files_updated: usize,
    pub files_removed: usize,
}

struct RollbackSnapshot {
    backups: Vec<(String, Vec<u8>)>,
    written_new: Vec<String>,
    overwritten: Vec<String>,
    deleted: Vec<String>,
}

pub fn load_theme_file_index(path: &Path) -> Result<ThemeFileIndex, CoreError> {
    let meta = fs::symlink_metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(CoreError::ThemeAuditFailed(format!(
            "theme index must be a regular non-symlink file: {}",
            path.display()
        )));
    }
    if meta.len() > MAX_THEME_INDEX_BYTES {
        return Err(CoreError::ThemeAuditFailed(format!(
            "theme index exceeds maximum size of {} bytes",
            MAX_THEME_INDEX_BYTES
        )));
    }
    let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let index: ThemeFileIndex =
        serde_json::from_str(&raw).map_err(aether_protocol::ProtocolError::from)?;
    Ok(index)
}

pub fn build_local_theme_index(theme_dir: &Path) -> Result<ThemeFileIndex, CoreError> {
    let manifest = read_theme_manifest(theme_dir)?;
    let theme_id = manifest.id.as_str().to_owned();
    let version = manifest.version;
    let (max_bytes, max_files) = theme_audit_limits(&theme_id);

    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    walk_theme_files(
        theme_dir,
        theme_dir,
        max_bytes,
        max_files,
        &mut total_bytes,
        &mut files,
    )?;
    files.sort_by(|a, b| a.path.cmp(&b.path));

    Ok(ThemeFileIndex {
        schema_version: THEME_INDEX_SCHEMA_VERSION,
        theme_id,
        version,
        files,
    })
}

pub fn compute_theme_delta(
    local: &ThemeFileIndex,
    target: &ThemeFileIndex,
) -> Result<ThemeDeltaPlan, CoreError> {
    validate_target_index_header(local, target)?;
    let (max_bytes, max_files) = theme_audit_limits(&target.theme_id);

    let local_map = index_entries_by_path(&local.files, "local")?;
    let target_map = index_entries_by_path(&target.files, "target")?;

    if !target_map.contains_key("manifest.json") {
        return Err(CoreError::ThemeAuditFailed(
            "target theme index must include manifest.json".to_owned(),
        ));
    }
    if target_map.len() > max_files {
        return Err(CoreError::ThemeAuditFailed(format!(
            "target theme index exceeds maximum file count ({} > {})",
            target_map.len(),
            max_files
        )));
    }

    let mut added = Vec::new();
    let mut modified = Vec::new();
    let mut unchanged_count = 0usize;
    let mut download_bytes = 0u64;
    let mut total_target_bytes = 0u64;

    for (path, entry) in &target_map {
        total_target_bytes = total_target_bytes
            .checked_add(entry.size_bytes)
            .ok_or_else(|| {
                CoreError::ThemeAuditFailed("target theme index byte total overflow".to_owned())
            })?;
        if total_target_bytes > max_bytes {
            return Err(CoreError::ThemeAuditFailed(format!(
                "target theme index exceeds byte quota ({} > {})",
                total_target_bytes, max_bytes
            )));
        }

        match local_map.get(path.as_str()) {
            None => {
                download_bytes = download_bytes.saturating_add(entry.size_bytes);
                added.push((*entry).clone());
            }
            Some(existing) if *existing != *entry => {
                download_bytes = download_bytes.saturating_add(entry.size_bytes);
                modified.push((*entry).clone());
            }
            Some(_) => {
                unchanged_count += 1;
            }
        }
    }

    let removed: Vec<String> = local_map
        .keys()
        .filter(|path| !target_map.contains_key((*path).as_str()))
        .cloned()
        .collect();

    Ok(ThemeDeltaPlan {
        theme_id: target.theme_id.clone(),
        added,
        modified,
        removed,
        unchanged_count,
        download_bytes,
        total_target_bytes,
    })
}

pub fn apply_theme_delta_from_local_source(
    theme_dir: &Path,
    source_dir: &Path,
    target: &ThemeFileIndex,
    mode: ThemeDeltaMode,
) -> Result<ThemeDeltaApplyReport, CoreError> {
    let local = build_local_theme_index(theme_dir)?;
    let plan = compute_theme_delta(&local, target)?;
    if matches!(mode, ThemeDeltaMode::DryRun) {
        return Ok(ThemeDeltaApplyReport {
            plan,
            applied: false,
            files_updated: 0,
            files_removed: 0,
        });
    }

    if is_path_inside_git_checkout(theme_dir) {
        return Err(CoreError::ThemeAuditFailed(
            "refusing to apply theme delta inside a Git checkout".to_owned(),
        ));
    }
    ensure_distinct_directories(theme_dir, source_dir)?;

    let staged_writes = stage_verified_updates(source_dir, &plan)?;
    let backups = capture_rollback_backups(theme_dir, &plan)?;
    let files_updated = staged_writes.len();
    let files_removed = plan.removed.len();

    commit_staged_delta(theme_dir, &staged_writes, &plan.removed, backups)?;

    Ok(ThemeDeltaApplyReport {
        plan,
        applied: true,
        files_updated,
        files_removed,
    })
}

fn validate_target_index_header(
    local: &ThemeFileIndex,
    target: &ThemeFileIndex,
) -> Result<(), CoreError> {
    if target.schema_version != THEME_INDEX_SCHEMA_VERSION {
        return Err(CoreError::ThemeAuditFailed(format!(
            "unsupported theme index schema version {}",
            target.schema_version
        )));
    }
    ThemeId::new(&target.theme_id)?;
    if local.theme_id != target.theme_id {
        return Err(CoreError::ThemeAuditFailed(format!(
            "theme id mismatch: local '{}' vs target '{}'",
            local.theme_id, target.theme_id
        )));
    }
    Ok(())
}

fn index_entries_by_path<'a>(
    entries: &'a [ThemeFileDigest],
    label: &str,
) -> Result<BTreeMap<String, &'a ThemeFileDigest>, CoreError> {
    let mut map = BTreeMap::new();
    for entry in entries {
        let safe = SafeRelativePath::new(&entry.path)
            .map_err(|err| CoreError::UnsafeThemeArchive(err.to_string()))?;
        let key = safe.as_str().to_owned();
        if map.insert(key.clone(), entry).is_some() {
            return Err(CoreError::ThemeAuditFailed(format!(
                "duplicate path '{key}' in {label} theme index"
            )));
        }
    }
    Ok(map)
}

fn read_theme_manifest(theme_dir: &Path) -> Result<ThemeManifest, CoreError> {
    let manifest_path = theme_dir.join("manifest.json");
    let raw_bytes = read_regular_non_symlink(&manifest_path, "manifest.json")?;
    let raw = String::from_utf8(raw_bytes).map_err(|err| {
        CoreError::ThemeAuditFailed(format!("invalid UTF-8 in manifest.json: {err}"))
    })?;
    Ok(ThemeManifest::from_json_str(&raw)?)
}

fn walk_theme_files(
    root: &Path,
    current: &Path,
    max_bytes: u64,
    max_files: usize,
    total_bytes: &mut u64,
    out: &mut Vec<ThemeFileDigest>,
) -> Result<(), CoreError> {
    let entries = fs::read_dir(current).map_err(|source| CoreError::Io {
        path: current.to_path_buf(),
        source,
    })?;
    for item in entries {
        let entry = item.map_err(|source| CoreError::Io {
            path: current.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            return Err(CoreError::ThemeAuditFailed(format!(
                "disallowed symlink in theme directory: {}",
                path.display()
            )));
        }
        if file_type.is_dir() {
            walk_theme_files(root, &path, max_bytes, max_files, total_bytes, out)?;
            continue;
        }
        if !file_type.is_file() {
            return Err(CoreError::ThemeAuditFailed(format!(
                "disallowed non-regular file in theme directory: {}",
                path.display()
            )));
        }
        if out.len() >= max_files {
            return Err(CoreError::ThemeAuditFailed(format!(
                "theme exceeds maximum file count ({max_files})"
            )));
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|err| CoreError::ThemeAuditFailed(err.to_string()))?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let safe = SafeRelativePath::new(&rel_str)
            .map_err(|err| CoreError::UnsafeThemeArchive(err.to_string()))?;
        let bytes = fs::read(&path).map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;
        let size_bytes = bytes.len() as u64;
        *total_bytes = total_bytes
            .checked_add(size_bytes)
            .ok_or_else(|| CoreError::ThemeAuditFailed("theme byte quota overflow".to_owned()))?;
        if *total_bytes > max_bytes {
            return Err(CoreError::ThemeAuditFailed(format!(
                "theme exceeds byte quota ({} > {})",
                *total_bytes, max_bytes
            )));
        }
        out.push(ThemeFileDigest {
            path: safe.as_str().to_owned(),
            size_bytes,
            sha256: sha256_hex(&bytes),
            blake3: blake3_bytes_hex(&bytes),
        });
    }
    Ok(())
}

fn ensure_distinct_directories(theme_dir: &Path, source_dir: &Path) -> Result<(), CoreError> {
    if let (Ok(dst), Ok(src)) = (fs::canonicalize(theme_dir), fs::canonicalize(source_dir))
        && dst == src
    {
        return Err(CoreError::ThemeAuditFailed(
            "delta source directory must differ from destination theme directory".to_owned(),
        ));
    }
    Ok(())
}

fn read_regular_non_symlink(path: &Path, label: &str) -> Result<Vec<u8>, CoreError> {
    let meta = fs::symlink_metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if meta.file_type().is_symlink() {
        return Err(CoreError::ThemeAuditFailed(format!(
            "disallowed symlink for {label}: {}",
            path.display()
        )));
    }
    if !meta.file_type().is_file() {
        return Err(CoreError::ThemeAuditFailed(format!(
            "{label} must be a regular file: {}",
            path.display()
        )));
    }
    fs::read(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn stage_verified_updates(
    source_dir: &Path,
    plan: &ThemeDeltaPlan,
) -> Result<Vec<(String, Vec<u8>)>, CoreError> {
    let mut staged = Vec::with_capacity(plan.added.len() + plan.modified.len());
    let mut added_or_modified = BTreeSet::new();
    for entry in plan.added.iter().chain(plan.modified.iter()) {
        let safe = SafeRelativePath::new(&entry.path)
            .map_err(|err| CoreError::UnsafeThemeArchive(err.to_string()))?;
        if !added_or_modified.insert(safe.as_str().to_owned()) {
            return Err(CoreError::ThemeAuditFailed(format!(
                "duplicate path '{}' in delta plan",
                safe.as_str()
            )));
        }
        let src_path = source_dir.join(safe.as_str());
        let bytes = read_regular_non_symlink(&src_path, "delta source file")?;
        if bytes.len() as u64 != entry.size_bytes {
            return Err(CoreError::ThemeAuditFailed(format!(
                "delta size mismatch for '{}': expected {}, got {}",
                safe.as_str(),
                entry.size_bytes,
                bytes.len()
            )));
        }
        let actual_sha = sha256_hex(&bytes);
        if actual_sha != entry.sha256 {
            return Err(CoreError::ChecksumMismatch {
                expected: entry.sha256.clone(),
                actual: actual_sha,
            });
        }
        let actual_b3 = blake3_bytes_hex(&bytes);
        if actual_b3 != entry.blake3 {
            return Err(CoreError::Blake3Mismatch {
                expected: entry.blake3.clone(),
                actual: actual_b3,
            });
        }
        if safe.as_str() == "manifest.json" {
            let text = String::from_utf8(bytes.clone()).map_err(|err| {
                CoreError::ThemeAuditFailed(format!("invalid UTF-8 in delta manifest.json: {err}"))
            })?;
            let parsed = ThemeManifest::from_json_str(&text)?;
            if parsed.id.as_str() != plan.theme_id {
                return Err(CoreError::ThemeAuditFailed(format!(
                    "delta manifest id '{}' does not match '{}'",
                    parsed.id, plan.theme_id
                )));
            }
        }
        staged.push((safe.as_str().to_owned(), bytes));
    }
    Ok(staged)
}

fn capture_rollback_backups(
    theme_dir: &Path,
    plan: &ThemeDeltaPlan,
) -> Result<Vec<(String, Vec<u8>)>, CoreError> {
    let mut backups = Vec::with_capacity(plan.modified.len() + plan.removed.len());
    for entry in &plan.modified {
        let safe = SafeRelativePath::new(&entry.path)
            .map_err(|err| CoreError::UnsafeThemeArchive(err.to_string()))?;
        let bytes = read_regular_non_symlink(&theme_dir.join(safe.as_str()), "local theme file")?;
        backups.push((safe.as_str().to_owned(), bytes));
    }
    for rel in &plan.removed {
        let safe = SafeRelativePath::new(rel)
            .map_err(|err| CoreError::UnsafeThemeArchive(err.to_string()))?;
        let bytes = read_regular_non_symlink(&theme_dir.join(safe.as_str()), "local theme file")?;
        backups.push((safe.as_str().to_owned(), bytes));
    }
    Ok(backups)
}

fn commit_staged_delta(
    theme_dir: &Path,
    staged_writes: &[(String, Vec<u8>)],
    removed: &[String],
    backups: Vec<(String, Vec<u8>)>,
) -> Result<(), CoreError> {
    let backup_paths: BTreeSet<String> = backups.iter().map(|(p, _)| p.clone()).collect();
    let mut snapshot = RollbackSnapshot {
        backups,
        written_new: Vec::new(),
        overwritten: Vec::new(),
        deleted: Vec::new(),
    };

    for (rel, bytes) in staged_writes {
        let target_path = theme_dir.join(rel);
        if let Err(err) = write_atomic(&target_path, bytes) {
            rollback_delta(theme_dir, &snapshot);
            return Err(err);
        }
        if backup_paths.contains(rel) {
            snapshot.overwritten.push(rel.clone());
        } else {
            snapshot.written_new.push(rel.clone());
        }
    }

    for rel in removed {
        let target_path = theme_dir.join(rel);
        if let Err(source) = fs::remove_file(&target_path) {
            rollback_delta(theme_dir, &snapshot);
            return Err(CoreError::Io {
                path: target_path,
                source,
            });
        }
        snapshot.deleted.push(rel.clone());
    }

    Ok(())
}

fn rollback_delta(theme_dir: &Path, snapshot: &RollbackSnapshot) {
    for rel in &snapshot.written_new {
        let _ = fs::remove_file(theme_dir.join(rel));
    }
    for (rel, bytes) in &snapshot.backups {
        if snapshot.overwritten.contains(rel) || snapshot.deleted.contains(rel) {
            let _ = write_atomic(&theme_dir.join(rel), bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_manifest(id: &str, version: &str) -> String {
        format!(
            r##"{{
  "schema_version": 2,
  "id": "{id}",
  "name": "Delta Test",
  "author": "aether",
  "version": "{version}",
  "mode": "dark",
  "color_strategy": "oklch_apca",
  "default_wallpaper": "wallpapers/main.bin",
  "palette_overrides": {{
    "seed": "#4f7cac",
    "primary": "#7aa2f7"
  }},
  "geometry": {{
    "rounding": 12,
    "border_size": 2,
    "gaps_in": 6,
    "gaps_out": 12
  }},
  "physics": {{
    "bezier": [0.22, 1.0, 0.36, 1.0],
    "duration_ms": 220
  }},
  "effects": {{
    "blur_enabled": true,
    "blur_size": 8,
    "blur_passes": 3
  }}
}}"##
        )
    }

    fn seed_theme(
        dir: &Path,
        id: &str,
        version: &str,
        files: &[(&str, &[u8])],
    ) -> Result<(), Box<dyn std::error::Error>> {
        fs::create_dir_all(dir)?;
        write_atomic(
            &dir.join("manifest.json"),
            valid_manifest(id, version).as_bytes(),
        )?;
        for (rel, bytes) in files {
            write_atomic(&dir.join(rel), bytes)?;
        }
        Ok(())
    }

    #[test]
    fn unchanged_theme_yields_empty_delta() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let theme_dir = tmp.path().join("delta-theme");
        seed_theme(
            &theme_dir,
            "delta-theme",
            "1.0.0",
            &[("wallpapers/main.bin", b"same-bytes")],
        )?;

        let local = build_local_theme_index(&theme_dir)?;
        let plan = compute_theme_delta(&local, &local)?;
        assert!(plan.added.is_empty());
        assert!(plan.modified.is_empty());
        assert!(plan.removed.is_empty());
        assert_eq!(plan.unchanged_count, 2);
        assert_eq!(plan.download_bytes, 0);
        Ok(())
    }

    #[test]
    fn computes_and_applies_added_modified_and_removed_files()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let local_dir = tmp.path().join("local");
        let source_dir = tmp.path().join("source");
        seed_theme(
            &local_dir,
            "delta-theme",
            "1.0.0",
            &[
                ("wallpapers/main.bin", b"old-main"),
                ("wallpapers/legacy.bin", b"drop-me"),
                ("wallpapers/keep.bin", b"constant"),
            ],
        )?;
        seed_theme(
            &source_dir,
            "delta-theme",
            "1.1.0",
            &[
                ("wallpapers/main.bin", b"new-main-bytes"),
                ("wallpapers/extra.bin", b"brand-new"),
                ("wallpapers/keep.bin", b"constant"),
            ],
        )?;

        let target = build_local_theme_index(&source_dir)?;
        let dry = apply_theme_delta_from_local_source(
            &local_dir,
            &source_dir,
            &target,
            ThemeDeltaMode::DryRun,
        )?;
        assert!(!dry.applied);
        assert_eq!(dry.plan.added.len(), 1);
        assert_eq!(dry.plan.modified.len(), 2);
        assert_eq!(dry.plan.removed, vec!["wallpapers/legacy.bin"]);
        assert_eq!(dry.plan.unchanged_count, 1);
        assert_eq!(
            fs::read(local_dir.join("wallpapers/main.bin"))?,
            b"old-main"
        );
        assert!(local_dir.join("wallpapers/legacy.bin").is_file());

        let applied = apply_theme_delta_from_local_source(
            &local_dir,
            &source_dir,
            &target,
            ThemeDeltaMode::Apply,
        )?;
        assert!(applied.applied);
        assert_eq!(applied.files_updated, 3);
        assert_eq!(applied.files_removed, 1);
        assert_eq!(
            fs::read(local_dir.join("wallpapers/main.bin"))?,
            b"new-main-bytes"
        );
        assert_eq!(
            fs::read(local_dir.join("wallpapers/extra.bin"))?,
            b"brand-new"
        );
        assert!(!local_dir.join("wallpapers/legacy.bin").exists());

        let post = build_local_theme_index(&local_dir)?;
        let recheck = compute_theme_delta(&post, &target)?;
        assert_eq!(recheck.download_bytes, 0);
        assert!(recheck.removed.is_empty());
        Ok(())
    }

    #[test]
    fn rejects_sha256_and_blake3_mismatch_without_touching_destination()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let local_dir = tmp.path().join("local");
        let source_dir = tmp.path().join("source");
        seed_theme(
            &local_dir,
            "delta-theme",
            "1.0.0",
            &[("wallpapers/main.bin", b"orig")],
        )?;
        seed_theme(
            &source_dir,
            "delta-theme",
            "1.0.1",
            &[("wallpapers/main.bin", b"next")],
        )?;

        let mut bad_sha_target = build_local_theme_index(&source_dir)?;
        if let Some(entry) = bad_sha_target
            .files
            .iter_mut()
            .find(|f| f.path == "wallpapers/main.bin")
        {
            entry.sha256 = "0".repeat(64);
        }
        let sha_err = apply_theme_delta_from_local_source(
            &local_dir,
            &source_dir,
            &bad_sha_target,
            ThemeDeltaMode::Apply,
        )
        .err()
        .map(|e| e.to_string());
        assert!(sha_err.as_deref().is_some_and(|m| m.contains("SHA-256")));
        assert_eq!(fs::read(local_dir.join("wallpapers/main.bin"))?, b"orig");

        let mut bad_b3_target = build_local_theme_index(&source_dir)?;
        if let Some(entry) = bad_b3_target
            .files
            .iter_mut()
            .find(|f| f.path == "wallpapers/main.bin")
        {
            entry.blake3 = "f".repeat(64);
        }
        let b3_err = apply_theme_delta_from_local_source(
            &local_dir,
            &source_dir,
            &bad_b3_target,
            ThemeDeltaMode::Apply,
        )
        .err()
        .map(|e| e.to_string());
        assert!(b3_err.as_deref().is_some_and(|m| m.contains("BLAKE3")));
        assert_eq!(fs::read(local_dir.join("wallpapers/main.bin"))?, b"orig");
        Ok(())
    }

    #[test]
    fn preserves_original_theme_when_second_delta_file_is_corrupt_or_missing()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let local_dir = tmp.path().join("local");
        let source_dir = tmp.path().join("source");
        seed_theme(
            &local_dir,
            "delta-theme",
            "1.0.0",
            &[
                ("wallpapers/a.bin", b"orig-a"),
                ("wallpapers/b.bin", b"orig-b"),
                ("wallpapers/drop.bin", b"keep-on-fail"),
            ],
        )?;
        seed_theme(
            &source_dir,
            "delta-theme",
            "1.1.0",
            &[
                ("wallpapers/a.bin", b"new-a"),
                ("wallpapers/b.bin", b"new-b"),
                ("wallpapers/added.bin", b"new-added"),
            ],
        )?;
        let target = build_local_theme_index(&source_dir)?;
        fs::remove_file(source_dir.join("wallpapers/b.bin"))?;

        let err = apply_theme_delta_from_local_source(
            &local_dir,
            &source_dir,
            &target,
            ThemeDeltaMode::Apply,
        );
        assert!(err.is_err());
        assert_eq!(fs::read(local_dir.join("wallpapers/a.bin"))?, b"orig-a");
        assert_eq!(fs::read(local_dir.join("wallpapers/b.bin"))?, b"orig-b");
        assert_eq!(
            fs::read(local_dir.join("wallpapers/drop.bin"))?,
            b"keep-on-fail"
        );
        assert!(!local_dir.join("wallpapers/added.bin").exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_in_local_and_source_dirs() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let local_dir = tmp.path().join("local");
        let source_dir = tmp.path().join("source");
        let outside = tmp.path().join("outside.txt");
        fs::write(&outside, b"secret")?;

        seed_theme(
            &local_dir,
            "delta-theme",
            "1.0.0",
            &[("wallpapers/main.bin", b"orig")],
        )?;
        seed_theme(
            &source_dir,
            "delta-theme",
            "1.1.0",
            &[("wallpapers/main.bin", b"next")],
        )?;
        let target = build_local_theme_index(&source_dir)?;

        fs::remove_file(source_dir.join("wallpapers/main.bin"))?;
        std::os::unix::fs::symlink(&outside, source_dir.join("wallpapers/main.bin"))?;
        let src_err = apply_theme_delta_from_local_source(
            &local_dir,
            &source_dir,
            &target,
            ThemeDeltaMode::Apply,
        )
        .err()
        .map(|e| e.to_string());
        assert!(src_err.as_deref().is_some_and(|m| m.contains("symlink")));

        std::os::unix::fs::symlink(&outside, local_dir.join("wallpapers/evil.bin"))?;
        let local_err = build_local_theme_index(&local_dir)
            .err()
            .map(|e| e.to_string());
        assert!(local_err.as_deref().is_some_and(|m| m.contains("symlink")));
        Ok(())
    }
}
