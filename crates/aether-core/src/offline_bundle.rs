use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use aether_protocol::{SafeRelativePath, ThemeId, ThemeManifest};
use serde::{Deserialize, Serialize};

use crate::downloader::blake3_bytes_hex;
use crate::error::CoreError;
use crate::migrate::is_path_inside_git_checkout;
use crate::storage::write_atomic;
use crate::studio::{ThemeBundleEntry, build_verified_theme_bundle, sha256_hex};
use crate::supply_chain::{
    VerifiedThemePackage, install_verified_theme_package, theme_audit_limits,
    verify_and_unpack_theme_archive, verify_sha256_digest,
};

pub const OFFLINE_BUNDLE_SCHEMA_VERSION: u32 = 1;
pub const BUNDLE_MANIFEST_FILENAME: &str = "bundle-manifest.json";
pub const BUNDLE_SETTINGS_ARCHIVE_PATH: &str = "settings/active_state.json";
pub const MAX_BUNDLE_UNCOMPRESSED_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_BUNDLE_ENTRIES: usize = 64;
pub const MAX_SETTINGS_SNAPSHOT_BYTES: u64 = 2 * 1024 * 1024;
const BUNDLE_ZSTD_LEVEL: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleImportMode {
    DryRun,
    Apply,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OfflineBundleEntry {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub blake3: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OfflineBundleManifest {
    pub schema_version: u32,
    pub theme_ids: Vec<String>,
    pub settings_included: bool,
    pub entries: Vec<OfflineBundleEntry>,
}

#[derive(Debug, Clone)]
pub struct BundleExportRequest<'a> {
    pub themes_dir: &'a Path,
    pub selected_theme_ids: &'a [String],
    pub settings_path: Option<&'a Path>,
    pub output_path: &'a Path,
}

#[derive(Debug, Clone)]
pub struct BundleImportRequest<'a> {
    pub expected_sha256: Option<&'a str>,
    pub target_themes_dir: &'a Path,
    pub settings_out_path: Option<&'a Path>,
    pub mode: BundleImportMode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BundleExportReport {
    pub output_path: PathBuf,
    pub sha256_path: PathBuf,
    pub sha256_hex: String,
    pub blake3_hex: String,
    pub theme_ids: Vec<String>,
    pub settings_included: bool,
    pub total_payload_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BundleImportReport {
    pub theme_ids: Vec<String>,
    pub settings_restored: bool,
    pub verified_entry_count: usize,
    pub applied: bool,
}

pub fn export_offline_bundle(
    req: &BundleExportRequest<'_>,
) -> Result<BundleExportReport, CoreError> {
    let theme_ids = resolve_theme_ids_to_export(req.themes_dir, req.selected_theme_ids)?;
    if theme_ids.is_empty() {
        return Err(CoreError::CatalogError(
            "no themes available to export into offline bundle".to_owned(),
        ));
    }

    let mut payloads: Vec<(String, Vec<u8>)> = Vec::new();
    let mut entries: Vec<OfflineBundleEntry> = Vec::new();
    let mut total_payload_bytes = 0u64;

    for theme_id in &theme_ids {
        let theme_dir = req.themes_dir.join(theme_id);
        let packed = pack_theme_dir_verified(&theme_dir, theme_id)?;
        let archive_rel = format!("themes/{theme_id}.aether.tar.zst");
        record_bundle_entry(
            archive_rel,
            packed,
            &mut payloads,
            &mut entries,
            &mut total_payload_bytes,
        )?;
    }

    let settings_included = if let Some(settings_file) = req.settings_path {
        let bytes = read_regular_file_bounded(settings_file, MAX_SETTINGS_SNAPSHOT_BYTES)?;
        let _parsed: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(aether_protocol::ProtocolError::from)?;
        record_bundle_entry(
            BUNDLE_SETTINGS_ARCHIVE_PATH.to_owned(),
            bytes,
            &mut payloads,
            &mut entries,
            &mut total_payload_bytes,
        )?;
        true
    } else {
        false
    };

    let manifest = OfflineBundleManifest {
        schema_version: OFFLINE_BUNDLE_SCHEMA_VERSION,
        theme_ids: theme_ids.clone(),
        settings_included,
        entries,
    };
    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(aether_protocol::ProtocolError::from)?;
    let archive_bytes = encode_bundle_tar_zst(&manifest_bytes, &payloads)?;
    let sha_hex = sha256_hex(&archive_bytes);
    let b3_hex = blake3_bytes_hex(&archive_bytes);

    write_atomic(req.output_path, &archive_bytes)?;
    let sha256_path = PathBuf::from(format!("{}.sha256", req.output_path.display()));
    let bundle_name = req
        .output_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("bundle.aether-bundle.tar.zst");
    write_atomic(
        &sha256_path,
        format!("{sha_hex}  {bundle_name}\n").as_bytes(),
    )?;

    Ok(BundleExportReport {
        output_path: req.output_path.to_path_buf(),
        sha256_path,
        sha256_hex: sha_hex,
        blake3_hex: b3_hex,
        theme_ids,
        settings_included,
        total_payload_bytes,
    })
}

pub fn import_offline_bundle_from_path(
    bundle_path: &Path,
    req: &BundleImportRequest<'_>,
) -> Result<BundleImportReport, CoreError> {
    let bytes = read_regular_file_bounded(bundle_path, MAX_BUNDLE_UNCOMPRESSED_BYTES)?;
    import_offline_bundle_bytes(&bytes, req)
}

pub fn import_offline_bundle_bytes(
    bundle_bytes: &[u8],
    req: &BundleImportRequest<'_>,
) -> Result<BundleImportReport, CoreError> {
    if let Some(expected) = req.expected_sha256 {
        verify_sha256_digest(bundle_bytes, expected)?;
    }
    let decompressed = decompress_bundle_bounded(bundle_bytes, MAX_BUNDLE_UNCOMPRESSED_BYTES)?;
    let mut raw_files = extract_verified_bundle_entries(
        &decompressed,
        MAX_BUNDLE_UNCOMPRESSED_BYTES,
        MAX_BUNDLE_ENTRIES,
    )?;

    let manifest_bytes = raw_files.remove(BUNDLE_MANIFEST_FILENAME).ok_or_else(|| {
        CoreError::UnsafeThemeArchive(format!(
            "offline bundle missing required {BUNDLE_MANIFEST_FILENAME}"
        ))
    })?;
    let manifest: OfflineBundleManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("invalid bundle manifest: {err}")))?;
    if manifest.schema_version != OFFLINE_BUNDLE_SCHEMA_VERSION {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "unsupported offline bundle schema_version {}",
            manifest.schema_version
        )));
    }

    let (verified_themes, settings_bytes) = verify_manifest_and_payloads(&manifest, &raw_files)?;
    let theme_ids: Vec<String> = verified_themes
        .iter()
        .map(|pkg| pkg.manifest.id.as_str().to_owned())
        .collect();
    let applied = req.mode == BundleImportMode::Apply;

    if applied {
        if is_path_inside_git_checkout(req.target_themes_dir) {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "refusing to import offline bundle into git checkout: {}",
                req.target_themes_dir.display()
            )));
        }
        if let Some(settings_dest) = req.settings_out_path
            && is_path_inside_git_checkout(settings_dest)
        {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "refusing to write settings snapshot inside git checkout: {}",
                settings_dest.display()
            )));
        }
        for pkg in &verified_themes {
            install_verified_theme_package(req.target_themes_dir, pkg)?;
        }
        if let (Some(bytes), Some(dest)) = (&settings_bytes, req.settings_out_path) {
            write_atomic(dest, bytes)?;
        }
    }

    Ok(BundleImportReport {
        theme_ids,
        settings_restored: applied && settings_bytes.is_some() && req.settings_out_path.is_some(),
        verified_entry_count: manifest.entries.len(),
        applied,
    })
}

fn resolve_theme_ids_to_export(
    themes_dir: &Path,
    selected: &[String],
) -> Result<Vec<String>, CoreError> {
    if !selected.is_empty() {
        let mut validated = Vec::with_capacity(selected.len());
        let mut seen = BTreeSet::new();
        for raw in selected {
            let id = ThemeId::new(raw)?;
            let id_str = id.as_str().to_owned();
            if seen.insert(id_str.clone()) {
                validated.push(id_str);
            }
        }
        validated.sort();
        return Ok(validated);
    }

    let entries = fs::read_dir(themes_dir).map_err(|source| CoreError::Io {
        path: themes_dir.to_path_buf(),
        source,
    })?;
    let mut discovered = Vec::new();
    for item in entries {
        let entry = item.map_err(|source| CoreError::Io {
            path: themes_dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;
        if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
            continue;
        }
        if path.join("manifest.json").is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
        {
            let id = ThemeId::new(name)?;
            discovered.push(id.as_str().to_owned());
        }
    }
    discovered.sort();
    Ok(discovered)
}

fn pack_theme_dir_verified(theme_dir: &Path, expected_id: &str) -> Result<Vec<u8>, CoreError> {
    let manifest_path = theme_dir.join("manifest.json");
    let raw_manifest = read_regular_file_bounded(&manifest_path, 1024 * 1024)?;
    let manifest_str = String::from_utf8(raw_manifest).map_err(|_| {
        CoreError::UnsafeThemeArchive(format!("manifest.json for '{expected_id}' is not UTF-8"))
    })?;
    let manifest = ThemeManifest::from_json_str(&manifest_str)?;
    if manifest.id.as_str() != expected_id {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "theme dir '{expected_id}' contains mismatched manifest id '{}'",
            manifest.id
        )));
    }
    let (max_bytes, max_files) = theme_audit_limits(expected_id);
    let mut extra_entries = Vec::new();
    let mut total_bytes = manifest_str.len() as u64;
    collect_theme_extra_entries(
        theme_dir,
        theme_dir,
        max_bytes,
        max_files.saturating_sub(1),
        &mut total_bytes,
        &mut extra_entries,
    )?;
    extra_entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    let bundle = build_verified_theme_bundle(&manifest, &extra_entries)?;
    Ok(bundle.archive_bytes)
}

fn collect_theme_extra_entries(
    root: &Path,
    current: &Path,
    max_bytes: u64,
    max_extra_files: usize,
    total_bytes: &mut u64,
    out: &mut Vec<ThemeBundleEntry>,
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
            return Err(CoreError::UnsafeThemeArchive(format!(
                "disallowed symlink inside theme directory: {}",
                path.display()
            )));
        }
        if meta.file_type().is_dir() {
            collect_theme_extra_entries(root, &path, max_bytes, max_extra_files, total_bytes, out)?;
            continue;
        }
        if !meta.file_type().is_file() {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "disallowed special file inside theme directory: {}",
                path.display()
            )));
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|_| CoreError::UnsafeThemeArchive("asset escaped theme root".to_owned()))?;
        let rel_str = rel
            .to_str()
            .ok_or_else(|| CoreError::UnsafeThemeArchive("non-UTF-8 asset path".to_owned()))?;
        if rel_str == "manifest.json" {
            continue;
        }
        let safe_rel = SafeRelativePath::new(rel_str)
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("unsafe path: {err}")))?;
        if out.len() >= max_extra_files {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "theme exceeds maximum file count of {}",
                max_extra_files.saturating_add(1)
            )));
        }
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
        out.push(ThemeBundleEntry {
            relative_path: safe_rel.as_str().to_owned(),
            bytes,
        });
    }
    Ok(())
}

fn record_bundle_entry(
    archive_path: String,
    bytes: Vec<u8>,
    payloads: &mut Vec<(String, Vec<u8>)>,
    entries: &mut Vec<OfflineBundleEntry>,
    total_payload_bytes: &mut u64,
) -> Result<(), CoreError> {
    let safe = SafeRelativePath::new(&archive_path)
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("unsafe bundle path: {err}")))?;
    if entries.len().saturating_add(1) >= MAX_BUNDLE_ENTRIES {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "offline bundle exceeds max entries ({MAX_BUNDLE_ENTRIES})"
        )));
    }
    let size = bytes.len() as u64;
    *total_payload_bytes = total_payload_bytes.saturating_add(size);
    if *total_payload_bytes > MAX_BUNDLE_UNCOMPRESSED_BYTES {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "offline bundle exceeds {MAX_BUNDLE_UNCOMPRESSED_BYTES} byte quota (Zip-Bomb)"
        )));
    }
    entries.push(OfflineBundleEntry {
        path: safe.as_str().to_owned(),
        size_bytes: size,
        sha256: sha256_hex(&bytes),
        blake3: blake3_bytes_hex(&bytes),
    });
    payloads.push((safe.as_str().to_owned(), bytes));
    Ok(())
}

fn encode_bundle_tar_zst(
    manifest_bytes: &[u8],
    payloads: &[(String, Vec<u8>)],
) -> Result<Vec<u8>, CoreError> {
    let mut tar_buf = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buf);
        append_tar_file(&mut builder, BUNDLE_MANIFEST_FILENAME, manifest_bytes)?;
        for (rel, bytes) in payloads {
            append_tar_file(&mut builder, rel, bytes)?;
        }
        builder
            .finish()
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    }
    zstd::stream::encode_all(Cursor::new(tar_buf), BUNDLE_ZSTD_LEVEL)
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))
}

fn append_tar_file(
    builder: &mut tar::Builder<&mut Vec<u8>>,
    rel_path: &str,
    bytes: &[u8],
) -> Result<(), CoreError> {
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(0);
    header.set_cksum();
    builder
        .append_data(&mut header, rel_path, Cursor::new(bytes))
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))
}

fn decompress_bundle_bounded(archive_bytes: &[u8], max_bytes: u64) -> Result<Vec<u8>, CoreError> {
    let decoder = zstd::stream::read::Decoder::new(Cursor::new(archive_bytes))
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("invalid zstd stream: {err}")))?;
    let mut out = Vec::new();
    decoder
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut out)
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("zstd decode error: {err}")))?;
    if (out.len() as u64) > max_bytes {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "offline bundle exceeds {max_bytes} byte decompressed quota (Zip-Bomb)"
        )));
    }
    Ok(out)
}

fn extract_verified_bundle_entries(
    tar_bytes: &[u8],
    max_total_bytes: u64,
    max_entries: usize,
) -> Result<BTreeMap<String, Vec<u8>>, CoreError> {
    let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
    let entries = archive
        .entries()
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("invalid tar archive: {err}")))?;
    let mut map: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut total_bytes = 0u64;

    for raw_entry in entries {
        let entry = raw_entry
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("corrupt tar entry: {err}")))?;
        let entry_type = entry.header().entry_type();
        if entry_type.is_dir() {
            continue;
        }
        if !entry_type.is_file() {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "disallowed tar entry type (symlink/link/special): {entry_type:?}"
            )));
        }
        if map.len() >= max_entries {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "offline bundle exceeds max entries ({max_entries})"
            )));
        }
        let raw_path = entry.path_bytes().into_owned();
        let path_str = String::from_utf8(raw_path).map_err(|_| {
            CoreError::UnsafeThemeArchive("non-UTF-8 path in offline bundle".to_owned())
        })?;
        let cleaned = path_str.strip_prefix("./").unwrap_or(&path_str);
        let safe_path = SafeRelativePath::new(cleaned).map_err(|err| {
            CoreError::UnsafeThemeArchive(format!("Zip-Slip path rejected: {err}"))
        })?;
        if map.contains_key(safe_path.as_str()) {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "duplicate entry '{}' in offline bundle",
                safe_path.as_str()
            )));
        }
        let remaining = max_total_bytes.saturating_sub(total_bytes);
        let mut contents = Vec::new();
        entry
            .take(remaining.saturating_add(1))
            .read_to_end(&mut contents)
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("failed reading entry: {err}")))?;
        total_bytes = total_bytes.saturating_add(contents.len() as u64);
        if total_bytes > max_total_bytes {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "offline bundle exceeds {max_total_bytes} byte decompressed quota (Zip-Bomb)"
            )));
        }
        map.insert(safe_path.as_str().to_owned(), contents);
    }
    Ok(map)
}

fn verify_manifest_and_payloads(
    manifest: &OfflineBundleManifest,
    raw_files: &BTreeMap<String, Vec<u8>>,
) -> Result<(Vec<VerifiedThemePackage>, Option<Vec<u8>>), CoreError> {
    let expected_paths: BTreeSet<&str> = manifest.entries.iter().map(|e| e.path.as_str()).collect();
    if expected_paths.len() != manifest.entries.len() || expected_paths.len() != raw_files.len() {
        return Err(CoreError::UnsafeThemeArchive(
            "offline bundle entries do not match bundle-manifest.json".to_owned(),
        ));
    }
    for key in raw_files.keys() {
        if !expected_paths.contains(key.as_str()) {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "unmanifested entry '{key}' in offline bundle"
            )));
        }
    }

    let mut themes = Vec::new();
    let mut settings_bytes = None;

    for entry in &manifest.entries {
        let bytes = raw_files.get(&entry.path).ok_or_else(|| {
            CoreError::UnsafeThemeArchive(format!("missing bundle entry '{}'", entry.path))
        })?;
        if (bytes.len() as u64) != entry.size_bytes {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "size mismatch for bundle entry '{}'",
                entry.path
            )));
        }
        verify_sha256_digest(bytes, &entry.sha256)?;
        let actual_b3 = blake3_bytes_hex(bytes);
        let expected_b3 = entry.blake3.trim().to_ascii_lowercase();
        if actual_b3 != expected_b3 {
            return Err(CoreError::Blake3Mismatch {
                expected: expected_b3,
                actual: actual_b3,
            });
        }
        if let Some(rest) = entry.path.strip_prefix("themes/")
            && let Some(expected_theme_id) = rest.strip_suffix(".aether.tar.zst")
        {
            let pkg = verify_and_unpack_theme_archive(bytes, &entry.sha256)?;
            if pkg.manifest.id.as_str() != expected_theme_id {
                return Err(CoreError::UnsafeThemeArchive(format!(
                    "embedded theme id '{}' does not match bundle entry '{expected_theme_id}'",
                    pkg.manifest.id
                )));
            }
            themes.push(pkg);
        } else if entry.path == BUNDLE_SETTINGS_ARCHIVE_PATH {
            let _parsed: serde_json::Value =
                serde_json::from_slice(bytes).map_err(aether_protocol::ProtocolError::from)?;
            settings_bytes = Some(bytes.clone());
        } else {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "unexpected offline bundle entry path '{}'",
                entry.path
            )));
        }
    }
    Ok((themes, settings_bytes))
}

fn read_regular_file_bounded(path: &Path, max_bytes: u64) -> Result<Vec<u8>, CoreError> {
    let meta = fs::symlink_metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "disallowed symlink or non-regular file: {}",
            path.display()
        )));
    }
    if meta.len() > max_bytes {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "file '{}' exceeds {max_bytes} byte limit",
            path.display()
        )));
    }
    fs::read(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_manifest(theme_id: &str) -> String {
        format!(
            r##"{{
  "schema_version": 2,
  "id": "{theme_id}",
  "name": "Bundle Theme",
  "author": "test",
  "version": "1.0.0",
  "mode": "dark",
  "color_strategy": "oklch_apca",
  "default_wallpaper": "wallpapers/main.bin",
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

    fn build_raw_tar_zst_with_zip_slip() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut tar_buf = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_buf);
            let mut header = tar::Header::new_gnu();
            let payload = b"evil";
            header.set_size(payload.len() as u64);
            header.set_mode(0o644);
            let mut path_bytes = [0u8; 100];
            let raw = b"../evil.txt";
            path_bytes[..raw.len()].copy_from_slice(raw);
            if let Some(h) = header.as_gnu_mut() {
                h.name = path_bytes;
            }
            header.set_cksum();
            builder.append(&header, Cursor::new(payload))?;
            builder.finish()?;
        }
        Ok(zstd::stream::encode_all(Cursor::new(tar_buf), 1)?)
    }

    fn build_raw_tar_zst_with_symlink() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut tar_buf = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_buf);
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Symlink);
            header.set_size(0);
            header.set_mode(0o777);
            header.set_cksum();
            builder.append_link(&mut header, "themes/link.aether.tar.zst", "/etc/passwd")?;
            builder.finish()?;
        }
        Ok(zstd::stream::encode_all(Cursor::new(tar_buf), 1)?)
    }

    #[test]
    fn roundtrips_offline_bundle_export_and_import_with_settings()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let src_themes = tmp.path().join("src_themes");
        let theme_dir = src_themes.join("alpha-theme");
        fs::create_dir_all(theme_dir.join("wallpapers"))?;
        fs::write(
            theme_dir.join("manifest.json"),
            valid_manifest("alpha-theme"),
        )?;
        fs::write(theme_dir.join("wallpapers/main.bin"), b"wallpaper-data")?;
        let settings_src = tmp.path().join("active_state.json");
        fs::write(&settings_src, r#"{"active_theme":"alpha-theme"}"#)?;
        let out_bundle = tmp.path().join("offline.aether-bundle.tar.zst");

        let export = export_offline_bundle(&BundleExportRequest {
            themes_dir: &src_themes,
            selected_theme_ids: &["alpha-theme".to_owned()],
            settings_path: Some(&settings_src),
            output_path: &out_bundle,
        })?;
        assert_eq!(export.theme_ids, vec!["alpha-theme"]);
        assert!(export.settings_included);
        assert!(out_bundle.is_file());
        assert!(export.sha256_path.is_file());

        let dst_themes = tmp.path().join("dst_themes");
        let settings_dst = tmp.path().join("restored_state.json");
        let dry = import_offline_bundle_from_path(
            &out_bundle,
            &BundleImportRequest {
                expected_sha256: Some(&export.sha256_hex),
                target_themes_dir: &dst_themes,
                settings_out_path: Some(&settings_dst),
                mode: BundleImportMode::DryRun,
            },
        )?;
        assert!(!dry.applied);
        assert!(!dst_themes.exists());
        assert!(!settings_dst.exists());

        let applied = import_offline_bundle_from_path(
            &out_bundle,
            &BundleImportRequest {
                expected_sha256: Some(&export.sha256_hex),
                target_themes_dir: &dst_themes,
                settings_out_path: Some(&settings_dst),
                mode: BundleImportMode::Apply,
            },
        )?;
        assert!(applied.applied);
        assert!(applied.settings_restored);
        assert_eq!(
            fs::read(dst_themes.join("alpha-theme/wallpapers/main.bin"))?,
            b"wallpaper-data"
        );
        assert_eq!(
            fs::read_to_string(&settings_dst)?,
            r#"{"active_theme":"alpha-theme"}"#
        );
        Ok(())
    }

    #[test]
    fn rejects_tampered_archive_without_touching_destination()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let src_themes = tmp.path().join("src_themes");
        let theme_dir = src_themes.join("beta-theme");
        fs::create_dir_all(theme_dir.join("wallpapers"))?;
        fs::write(
            theme_dir.join("manifest.json"),
            valid_manifest("beta-theme"),
        )?;
        fs::write(theme_dir.join("wallpapers/main.bin"), b"clean-bytes")?;
        let out_bundle = tmp.path().join("beta.aether-bundle.tar.zst");

        let export = export_offline_bundle(&BundleExportRequest {
            themes_dir: &src_themes,
            selected_theme_ids: &[],
            settings_path: None,
            output_path: &out_bundle,
        })?;
        let mut tampered = fs::read(&out_bundle)?;
        if let Some(last) = tampered.last_mut() {
            *last ^= 0xFF;
        }
        let dst = tmp.path().join("dst_themes");
        let err = import_offline_bundle_bytes(
            &tampered,
            &BundleImportRequest {
                expected_sha256: Some(&export.sha256_hex),
                target_themes_dir: &dst,
                settings_out_path: None,
                mode: BundleImportMode::Apply,
            },
        )
        .err()
        .map(|e| e.to_string());
        assert!(err.as_deref().is_some_and(|m| m.contains("SHA-256")));
        assert!(!dst.exists());
        Ok(())
    }

    #[test]
    fn rejects_zip_slip_and_symlink_entries_in_bundle() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let dst = tmp.path().join("dst_themes");
        let req = BundleImportRequest {
            expected_sha256: None,
            target_themes_dir: &dst,
            settings_out_path: None,
            mode: BundleImportMode::Apply,
        };

        let slip_bytes = build_raw_tar_zst_with_zip_slip()?;
        let slip_err = import_offline_bundle_bytes(&slip_bytes, &req)
            .err()
            .map(|e| e.to_string());
        assert!(slip_err.as_deref().is_some_and(|m| m.contains("Zip-Slip")));

        let sym_bytes = build_raw_tar_zst_with_symlink()?;
        let sym_err = import_offline_bundle_bytes(&sym_bytes, &req)
            .err()
            .map(|e| e.to_string());
        assert!(sym_err.as_deref().is_some_and(|m| m.contains("symlink")));
        assert!(!dst.exists());
        Ok(())
    }
}
