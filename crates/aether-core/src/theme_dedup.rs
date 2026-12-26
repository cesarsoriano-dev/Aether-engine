use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{SafeRelativePath, ThemeManifest};
use serde::{Deserialize, Serialize};

use crate::downloader::blake3_bytes_hex;
use crate::error::CoreError;
use crate::migrate::is_path_inside_git_checkout;
use crate::storage::write_atomic;
use crate::studio::sha256_hex;
use crate::supply_chain::theme_audit_limits;

pub const DEDUP_MANIFEST_FILENAME: &str = "dedup-manifest.json";
pub const MAX_ESTIMATED_SAVINGS_BPS: u64 = 3500;
const COMPRESSION_MIN_ASSET_BYTES: u64 = 4096;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompressionCodecRecommendation {
    #[default]
    KeepAsIs,
    Webp,
    Avif,
    Vp9Webm,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeAssetDigest {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub blake3: String,
    pub canonical_path: String,
    pub is_duplicate: bool,
    pub recommended_codec: CompressionCodecRecommendation,
    pub estimated_saved_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DuplicateAssetGroup {
    pub sha256: String,
    pub blake3: String,
    pub canonical_path: String,
    pub duplicate_paths: Vec<String>,
    pub bytes_saved: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeDedupPlan {
    pub theme_id: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub unique_file_count: usize,
    pub unique_bytes: u64,
    pub duplicate_bytes_saved: u64,
    pub estimated_codec_bytes_saved: u64,
    pub estimated_total_bytes_saved: u64,
    pub quota_max_bytes: u64,
    pub quota_max_files: usize,
    pub duplicates: Vec<DuplicateAssetGroup>,
    pub assets: Vec<ThemeAssetDigest>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DedupApplyReport {
    pub output_dir: PathBuf,
    pub unique_files_written: usize,
    pub deduplicated_references: usize,
    pub manifest_path: PathBuf,
}

struct ScannedAsset {
    relative_path: String,
    size_bytes: u64,
    sha256: String,
    blake3: String,
}

pub fn analyze_theme_dedup(theme_dir: &Path) -> Result<ThemeDedupPlan, CoreError> {
    let manifest = read_theme_manifest(theme_dir)?;
    let theme_id = manifest.id.as_str().to_owned();
    let (max_bytes, max_files) = theme_audit_limits(&theme_id);

    let mut scanned = Vec::new();
    let mut total_bytes = 0u64;
    walk_theme_assets_checked(
        theme_dir,
        theme_dir,
        max_bytes,
        max_files,
        &mut total_bytes,
        &mut scanned,
    )?;
    scanned.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

    Ok(build_dedup_plan_from_scanned(
        theme_id,
        max_bytes,
        max_files,
        total_bytes,
        &scanned,
    ))
}

fn build_dedup_plan_from_scanned(
    theme_id: String,
    max_bytes: u64,
    max_files: usize,
    total_bytes: u64,
    scanned: &[ScannedAsset],
) -> ThemeDedupPlan {
    let mut canonical_by_digest: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut dup_groups_map: BTreeMap<(String, String), DuplicateAssetGroup> = BTreeMap::new();
    let mut assets = Vec::with_capacity(scanned.len());
    let mut unique_bytes = 0u64;
    let mut duplicate_bytes_saved = 0u64;
    let mut estimated_codec_bytes_saved = 0u64;

    for item in scanned {
        let key = (item.sha256.clone(), item.blake3.clone());
        if let Some(canonical) = canonical_by_digest.get(&key) {
            duplicate_bytes_saved = duplicate_bytes_saved.saturating_add(item.size_bytes);
            let group = dup_groups_map
                .entry(key)
                .or_insert_with(|| DuplicateAssetGroup {
                    sha256: item.sha256.clone(),
                    blake3: item.blake3.clone(),
                    canonical_path: canonical.clone(),
                    duplicate_paths: Vec::new(),
                    bytes_saved: 0,
                });
            group.duplicate_paths.push(item.relative_path.clone());
            group.bytes_saved = group.bytes_saved.saturating_add(item.size_bytes);
            assets.push(ThemeAssetDigest {
                path: item.relative_path.clone(),
                size_bytes: item.size_bytes,
                sha256: item.sha256.clone(),
                blake3: item.blake3.clone(),
                canonical_path: canonical.clone(),
                is_duplicate: true,
                recommended_codec: CompressionCodecRecommendation::KeepAsIs,
                estimated_saved_bytes: item.size_bytes,
            });
            continue;
        }

        canonical_by_digest.insert(key, item.relative_path.clone());
        unique_bytes = unique_bytes.saturating_add(item.size_bytes);
        let (codec, est_saved) = recommend_adaptive_codec(&item.relative_path, item.size_bytes);
        estimated_codec_bytes_saved = estimated_codec_bytes_saved.saturating_add(est_saved);
        assets.push(ThemeAssetDigest {
            path: item.relative_path.clone(),
            size_bytes: item.size_bytes,
            sha256: item.sha256.clone(),
            blake3: item.blake3.clone(),
            canonical_path: item.relative_path.clone(),
            is_duplicate: false,
            recommended_codec: codec,
            estimated_saved_bytes: est_saved,
        });
    }

    let duplicates: Vec<DuplicateAssetGroup> = dup_groups_map.into_values().collect();
    let max_total_savings = total_bytes.saturating_mul(MAX_ESTIMATED_SAVINGS_BPS) / 10_000;
    let raw_total_savings = duplicate_bytes_saved.saturating_add(estimated_codec_bytes_saved);
    let estimated_total_bytes_saved =
        raw_total_savings.min(max_total_savings.max(duplicate_bytes_saved));

    ThemeDedupPlan {
        theme_id,
        file_count: scanned.len(),
        total_bytes,
        unique_file_count: canonical_by_digest.len(),
        unique_bytes,
        duplicate_bytes_saved,
        estimated_codec_bytes_saved,
        estimated_total_bytes_saved,
        quota_max_bytes: max_bytes,
        quota_max_files: max_files,
        duplicates,
        assets,
    }
}

pub fn apply_dedup_plan_to_output(
    source_theme_dir: &Path,
    output_dir: &Path,
    plan: &ThemeDedupPlan,
) -> Result<DedupApplyReport, CoreError> {
    if is_path_inside_git_checkout(output_dir) {
        return Err(CoreError::ThemeAuditFailed(format!(
            "refusing to write deduplicated output inside git checkout: {}",
            output_dir.display()
        )));
    }
    let src_canon = fs::canonicalize(source_theme_dir).map_err(|source| CoreError::Io {
        path: source_theme_dir.to_path_buf(),
        source,
    })?;
    if output_dir.exists() {
        let out_canon = fs::canonicalize(output_dir).map_err(|source| CoreError::Io {
            path: output_dir.to_path_buf(),
            source,
        })?;
        if out_canon == src_canon {
            return Err(CoreError::ThemeAuditFailed(
                "dedup output directory must differ from source theme directory".to_owned(),
            ));
        }
    }

    let mut unique_written = 0usize;
    let mut dedup_refs = 0usize;
    for asset in &plan.assets {
        if asset.is_duplicate {
            dedup_refs += 1;
            continue;
        }
        let safe = SafeRelativePath::new(&asset.path)
            .map_err(|err| CoreError::UnsafeThemeArchive(err.to_string()))?;
        let src_file = source_theme_dir.join(safe.as_str());
        let meta = fs::symlink_metadata(&src_file).map_err(|source| CoreError::Io {
            path: src_file.clone(),
            source,
        })?;
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(CoreError::ThemeAuditFailed(format!(
                "disallowed non-regular file in source theme: {}",
                src_file.display()
            )));
        }
        let bytes = fs::read(&src_file).map_err(|source| CoreError::Io {
            path: src_file.clone(),
            source,
        })?;
        let actual_sha = sha256_hex(&bytes);
        let actual_b3 = blake3_bytes_hex(&bytes);
        if actual_sha != asset.sha256 {
            return Err(CoreError::ChecksumMismatch {
                expected: asset.sha256.clone(),
                actual: actual_sha,
            });
        }
        if actual_b3 != asset.blake3 {
            return Err(CoreError::Blake3Mismatch {
                expected: asset.blake3.clone(),
                actual: actual_b3,
            });
        }
        write_atomic(&output_dir.join(safe.as_str()), &bytes)?;
        unique_written += 1;
    }

    let manifest_path = output_dir.join(DEDUP_MANIFEST_FILENAME);
    let manifest_bytes =
        serde_json::to_vec_pretty(plan).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(&manifest_path, &manifest_bytes)?;

    Ok(DedupApplyReport {
        output_dir: output_dir.to_path_buf(),
        unique_files_written: unique_written,
        deduplicated_references: dedup_refs,
        manifest_path,
    })
}

fn read_theme_manifest(theme_dir: &Path) -> Result<ThemeManifest, CoreError> {
    let manifest_path = theme_dir.join("manifest.json");
    let meta = fs::symlink_metadata(&manifest_path).map_err(|source| CoreError::Io {
        path: manifest_path.clone(),
        source,
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(CoreError::ThemeAuditFailed(format!(
            "manifest.json must be a regular non-symlink file: {}",
            manifest_path.display()
        )));
    }
    let raw = fs::read_to_string(&manifest_path).map_err(|source| CoreError::Io {
        path: manifest_path,
        source,
    })?;
    Ok(ThemeManifest::from_json_str(&raw)?)
}

fn walk_theme_assets_checked(
    root: &Path,
    current: &Path,
    max_bytes: u64,
    max_files: usize,
    total_bytes: &mut u64,
    out: &mut Vec<ScannedAsset>,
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
        if meta.file_type().is_symlink() {
            return Err(CoreError::ThemeAuditFailed(format!(
                "disallowed symlink inside theme directory: {}",
                path.display()
            )));
        }
        if meta.file_type().is_dir() {
            walk_theme_assets_checked(root, &path, max_bytes, max_files, total_bytes, out)?;
            continue;
        }
        if !meta.file_type().is_file() {
            return Err(CoreError::ThemeAuditFailed(format!(
                "disallowed special file inside theme directory: {}",
                path.display()
            )));
        }
        if out.len() >= max_files {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "theme exceeds maximum file count of {max_files}"
            )));
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|_| CoreError::UnsafeThemeArchive("asset escaped theme root".to_owned()))?;
        let rel_str = rel
            .to_str()
            .ok_or_else(|| CoreError::UnsafeThemeArchive("non-UTF-8 asset path".to_owned()))?;
        let safe_rel = SafeRelativePath::new(rel_str)
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("unsafe path: {err}")))?;
        let size = meta.len();
        *total_bytes = total_bytes.saturating_add(size);
        if *total_bytes > max_bytes {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "theme exceeds {max_bytes} byte quota (Zip-Bomb)"
            )));
        }
        let bytes = fs::read(&path).map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;
        out.push(ScannedAsset {
            relative_path: safe_rel.as_str().to_owned(),
            size_bytes: size,
            sha256: sha256_hex(&bytes),
            blake3: blake3_bytes_hex(&bytes),
        });
    }
    Ok(())
}

fn recommend_adaptive_codec(
    relative_path: &str,
    size_bytes: u64,
) -> (CompressionCodecRecommendation, u64) {
    if size_bytes < COMPRESSION_MIN_ASSET_BYTES {
        return (CompressionCodecRecommendation::KeepAsIs, 0);
    }
    let ext = Path::new(relative_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "png" | "bmp" => (
            CompressionCodecRecommendation::Webp,
            size_bytes.saturating_mul(30) / 100,
        ),
        "jpg" | "jpeg" => (
            CompressionCodecRecommendation::Avif,
            size_bytes.saturating_mul(35) / 100,
        ),
        "gif" | "mp4" | "mkv" | "mov" => (
            CompressionCodecRecommendation::Vp9Webm,
            size_bytes.saturating_mul(25) / 100,
        ),
        _ => (CompressionCodecRecommendation::KeepAsIs, 0),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::supply_chain::{MAX_ARCHIVE_FILE_COUNT, MAX_ARCHIVE_UNCOMPRESSED_BYTES};

    fn sample_manifest_json(theme_id: &str) -> String {
        format!(
            r##"{{
  "schema_version": 2,
  "id": "{theme_id}",
  "name": "Dedup Sample",
  "author": "test",
  "version": "1.0.0",
  "mode": "dark",
  "color_strategy": "oklch_apca",
  "default_wallpaper": "wallpapers/a.png",
  "palette_overrides": {{
    "seed": "#4c9a6e",
    "primary": "#68c28d"
  }},
  "geometry": {{
    "rounding": 14,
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

    #[test]
    fn detects_duplicates_and_keeps_source_immutable_on_dry_run_and_apply()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let theme_dir = tmp.path().join("theme");
        let walls = theme_dir.join("wallpapers");
        fs::create_dir_all(&walls)?;
        let manifest_content = sample_manifest_json("dedup-test");
        fs::write(theme_dir.join("manifest.json"), &manifest_content)?;
        let payload = vec![0x5Au8; 8192];
        fs::write(walls.join("a.png"), &payload)?;
        fs::write(walls.join("b.png"), &payload)?;
        fs::write(walls.join("c.jpg"), vec![0x33u8; 8192])?;

        let plan = analyze_theme_dedup(&theme_dir)?;
        assert_eq!(plan.file_count, 4);
        assert_eq!(plan.unique_file_count, 3);
        assert_eq!(plan.duplicate_bytes_saved, 8192);
        assert_eq!(plan.duplicates.len(), 1);
        assert_eq!(plan.duplicates[0].canonical_path, "wallpapers/a.png");
        assert_eq!(plan.duplicates[0].duplicate_paths, vec!["wallpapers/b.png"]);
        assert!(plan.estimated_codec_bytes_saved > 0);
        assert!(walls.join("b.png").is_file());

        let out_dir = tmp.path().join("dedup_out");
        let report = apply_dedup_plan_to_output(&theme_dir, &out_dir, &plan)?;
        assert_eq!(report.unique_files_written, 3);
        assert_eq!(report.deduplicated_references, 1);
        assert!(report.manifest_path.is_file());
        assert!(out_dir.join("wallpapers/a.png").is_file());
        assert!(!out_dir.join("wallpapers/b.png").exists());
        assert!(walls.join("b.png").is_file());
        Ok(())
    }

    #[test]
    fn rejects_symlinks_inside_theme_directory() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let theme_dir = tmp.path().join("sym-theme");
        fs::create_dir_all(&theme_dir)?;
        fs::write(
            theme_dir.join("manifest.json"),
            sample_manifest_json("sym-theme"),
        )?;
        let outside = tmp.path().join("secret.txt");
        fs::write(&outside, b"outside")?;
        symlink(&outside, theme_dir.join("leak.txt"))?;

        let err = analyze_theme_dedup(&theme_dir).err().map(|e| e.to_string());
        assert!(err.as_deref().is_some_and(|m| m.contains("symlink")));
        Ok(())
    }

    #[test]
    fn enforces_file_count_and_byte_quotas() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let too_many_dir = tmp.path().join("many-files");
        fs::create_dir_all(&too_many_dir)?;
        fs::write(
            too_many_dir.join("manifest.json"),
            sample_manifest_json("many-files"),
        )?;
        for idx in 0..MAX_ARCHIVE_FILE_COUNT {
            fs::write(too_many_dir.join(format!("f_{idx:02}.txt")), b"x")?;
        }
        let count_err = analyze_theme_dedup(&too_many_dir)
            .err()
            .map(|e| e.to_string());
        assert!(
            count_err
                .as_deref()
                .is_some_and(|m| m.contains("maximum file count"))
        );

        let too_big_dir = tmp.path().join("big-file");
        fs::create_dir_all(&too_big_dir)?;
        fs::write(
            too_big_dir.join("manifest.json"),
            sample_manifest_json("big-file"),
        )?;
        let big = std::fs::File::create(too_big_dir.join("bomb.bin"))?;
        big.set_len(MAX_ARCHIVE_UNCOMPRESSED_BYTES + 1)?;
        let size_err = analyze_theme_dedup(&too_big_dir)
            .err()
            .map(|e| e.to_string());
        assert!(
            size_err
                .as_deref()
                .is_some_and(|m| m.contains("byte quota"))
        );
        Ok(())
    }
}
