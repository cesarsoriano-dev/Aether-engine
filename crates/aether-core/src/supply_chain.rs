//! Hardened community theme supply-chain verification (`aether://`, SHA-256,
//! Zip-Slip protection, anti Zip-Bomb 50 MiB / 50 files quota, and symlink rejection).

use std::io::{Cursor, Read};
use std::path::Path;

use aether_protocol::{SafeRelativePath, ThemeId, ThemeManifest};

use crate::error::CoreError;
use crate::storage::write_atomic;
use crate::studio::sha256_hex;

/// Strict maximum total decompressed bytes allowed per community theme archive (50 MiB).
pub const MAX_ARCHIVE_UNCOMPRESSED_BYTES: u64 = 50 * 1024 * 1024;

/// Strict maximum number of files allowed per community theme archive.
pub const MAX_ARCHIVE_FILE_COUNT: usize = 50;

const AETHER_INSTALL_SCHEME: &str = "aether://install/";

/// Validated file extracted in memory after passing all supply-chain security checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedArchiveFile {
    pub relative_path: SafeRelativePath,
    pub bytes: Vec<u8>,
}

/// Verified theme archive ready to be atomically written to disk.
#[derive(Debug, Clone)]
pub struct VerifiedThemePackage {
    pub manifest: ThemeManifest,
    pub files: Vec<VerifiedArchiveFile>,
}

/// Parses and strictly validates an `aether://install/<theme_id>` URI.
pub fn parse_aether_install_uri(uri: &str) -> Result<ThemeId, CoreError> {
    let Some(raw_id) = uri.strip_prefix(AETHER_INSTALL_SCHEME) else {
        return Err(CoreError::InvalidAetherUri(uri.to_owned()));
    };
    if raw_id.contains('/') || raw_id.contains('?') || raw_id.contains('#') {
        return Err(CoreError::InvalidAetherUri(uri.to_owned()));
    }
    Ok(ThemeId::new(raw_id)?)
}

/// Verifies `archive_bytes` against `expected_sha256_hex` before any decompression occurs.
pub fn verify_sha256_digest(
    archive_bytes: &[u8],
    expected_sha256_hex: &str,
) -> Result<(), CoreError> {
    let normalized_expected = expected_sha256_hex.trim().to_ascii_lowercase();
    let actual = sha256_hex(archive_bytes);
    if actual != normalized_expected {
        return Err(CoreError::ChecksumMismatch {
            expected: normalized_expected,
            actual,
        });
    }
    Ok(())
}

/// Inspects, verifies SHA-256, and decompresses a `.aether.tar.zst` archive strictly in memory
/// enforcing: (1) SHA-256 match, (2) Zip-Slip rejection via `SafeRelativePath`,
/// (3) symlink/device rejection, (4) anti Zip-Bomb quota (<= 50 files, <= 50 MiB total),
/// and (5) strict `ThemeManifest` v2 validation — all BEFORE touching disk.
pub fn verify_and_unpack_theme_archive(
    archive_bytes: &[u8],
    expected_sha256_hex: &str,
) -> Result<VerifiedThemePackage, CoreError> {
    verify_and_unpack_with_limits(
        archive_bytes,
        expected_sha256_hex,
        MAX_ARCHIVE_UNCOMPRESSED_BYTES,
        MAX_ARCHIVE_FILE_COUNT,
    )
}

/// Same hardened verifier with injectable quotas for fast deterministic security testing.
pub fn verify_and_unpack_with_limits(
    archive_bytes: &[u8],
    expected_sha256_hex: &str,
    max_uncompressed_bytes: u64,
    max_file_count: usize,
) -> Result<VerifiedThemePackage, CoreError> {
    verify_sha256_digest(archive_bytes, expected_sha256_hex)?;

    let decoder = zstd::stream::read::Decoder::new(Cursor::new(archive_bytes))
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("invalid zstd stream: {err}")))?;
    let bounded_stream = decoder.take(max_uncompressed_bytes.saturating_add(1));

    let mut decompressed = Vec::new();
    let mut reader = bounded_stream;
    reader
        .read_to_end(&mut decompressed)
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("zstd decode error: {err}")))?;

    if (decompressed.len() as u64) > max_uncompressed_bytes {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "archive exceeds {max_uncompressed_bytes} byte decompressed quota (Zip-Bomb)"
        )));
    }

    extract_verified_tar_entries(&decompressed, max_uncompressed_bytes, max_file_count)
}

/// Atomically installs a pre-verified theme package into `<themes_root>/<theme_id>/`.
pub fn install_verified_theme_package(
    themes_root: &Path,
    package: &VerifiedThemePackage,
) -> Result<(), CoreError> {
    let target_root = themes_root.join(package.manifest.id.as_str());
    for file in &package.files {
        let dest = target_root.join(file.relative_path.as_str());
        write_atomic(&dest, &file.bytes)?;
    }
    Ok(())
}

fn extract_verified_tar_entries(
    tar_bytes: &[u8],
    max_total_bytes: u64,
    max_file_count: usize,
) -> Result<VerifiedThemePackage, CoreError> {
    let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
    let entries = archive
        .entries()
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("invalid tar archive: {err}")))?;

    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    let mut manifest: Option<ThemeManifest> = None;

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

        if files.len() >= max_file_count {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "archive exceeds maximum file count of {max_file_count}"
            )));
        }

        let raw_path = entry.path_bytes().into_owned();
        let path_str = String::from_utf8(raw_path)
            .map_err(|_| CoreError::UnsafeThemeArchive("non-UTF-8 path in archive".to_owned()))?;
        let cleaned = path_str.strip_prefix("./").unwrap_or(&path_str);
        let safe_path = SafeRelativePath::new(cleaned).map_err(|err| {
            CoreError::UnsafeThemeArchive(format!("Zip-Slip path rejected: {err}"))
        })?;

        let remaining = max_total_bytes.saturating_sub(total_bytes);
        let mut contents = Vec::new();
        entry
            .take(remaining.saturating_add(1))
            .read_to_end(&mut contents)
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("failed reading entry: {err}")))?;

        total_bytes = total_bytes.saturating_add(contents.len() as u64);
        if total_bytes > max_total_bytes {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "archive exceeds {max_total_bytes} byte decompressed quota (Zip-Bomb)"
            )));
        }

        if safe_path.as_str() == "manifest.json" {
            let text = String::from_utf8(contents.clone()).map_err(|_| {
                CoreError::UnsafeThemeArchive("manifest.json is not valid UTF-8".to_owned())
            })?;
            manifest = Some(ThemeManifest::from_json_str(&text)?);
        }

        files.push(VerifiedArchiveFile {
            relative_path: safe_path,
            bytes: contents,
        });
    }

    let manifest = manifest.ok_or_else(|| {
        CoreError::UnsafeThemeArchive("archive is missing required manifest.json".to_owned())
    })?;

    Ok(VerifiedThemePackage { manifest, files })
}
