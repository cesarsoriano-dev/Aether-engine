use std::fs;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

use aether_protocol::{HexColor, SafeRelativePath, ThemeId, ThemeManifest, ThemeMode};
use serde::Serialize;

use crate::color::{
    ApcaContrast, MIN_APCA_BASE_TEXT, MIN_APCA_SYNTAX_TOKEN, OklchColor, RgbColor,
    derive_palette_with_overrides,
};
use crate::error::CoreError;
use crate::signing::{SignaturePolicy, verify_detached_signature};
use crate::storage::write_atomic;
use crate::studio::sha256_hex;

pub const MAX_ARCHIVE_UNCOMPRESSED_BYTES: u64 = 50 * 1024 * 1024;

pub const MAX_ARCHIVE_FILE_COUNT: usize = 50;

pub const PROG_PRISM_MAX_UNCOMPRESSED_BYTES: u64 = 64 * 1024 * 1024;

pub const PROG_PRISM_MAX_FILE_COUNT: usize = 64;

pub fn theme_audit_limits(theme_id: &str) -> (u64, usize) {
    if theme_id == "prog-prism" {
        (PROG_PRISM_MAX_UNCOMPRESSED_BYTES, PROG_PRISM_MAX_FILE_COUNT)
    } else {
        (MAX_ARCHIVE_UNCOMPRESSED_BYTES, MAX_ARCHIVE_FILE_COUNT)
    }
}

const AETHER_INSTALL_SCHEME: &str = "aether://install/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedArchiveFile {
    pub relative_path: SafeRelativePath,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct VerifiedThemePackage {
    pub manifest: ThemeManifest,
    pub files: Vec<VerifiedArchiveFile>,
}

pub fn parse_aether_install_uri(uri: &str) -> Result<ThemeId, CoreError> {
    let Some(raw_id) = uri.strip_prefix(AETHER_INSTALL_SCHEME) else {
        return Err(CoreError::InvalidAetherUri(uri.to_owned()));
    };
    if raw_id.contains('/') || raw_id.contains('?') || raw_id.contains('#') {
        return Err(CoreError::InvalidAetherUri(uri.to_owned()));
    }
    Ok(ThemeId::new(raw_id)?)
}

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

pub fn verify_and_unpack_signed_theme_archive(
    archive_bytes: &[u8],
    expected_sha256_hex: &str,
    policy: SignaturePolicy<'_>,
) -> Result<VerifiedThemePackage, CoreError> {
    let package = verify_and_unpack_signed_with_limits(
        archive_bytes,
        expected_sha256_hex,
        policy,
        PROG_PRISM_MAX_UNCOMPRESSED_BYTES,
        PROG_PRISM_MAX_FILE_COUNT,
    )?;
    enforce_package_theme_limits(&package)?;
    Ok(package)
}

pub fn verify_and_unpack_signed_with_limits(
    archive_bytes: &[u8],
    expected_sha256_hex: &str,
    policy: SignaturePolicy<'_>,
    max_uncompressed_bytes: u64,
    max_file_count: usize,
) -> Result<VerifiedThemePackage, CoreError> {
    if let SignaturePolicy::RequireValid {
        public_key,
        signature_text,
    } = policy
    {
        verify_detached_signature(archive_bytes, signature_text, public_key)?;
    }

    verify_and_unpack_with_limits(
        archive_bytes,
        expected_sha256_hex,
        max_uncompressed_bytes,
        max_file_count,
    )
}

pub fn verify_and_unpack_theme_archive(
    archive_bytes: &[u8],
    expected_sha256_hex: &str,
) -> Result<VerifiedThemePackage, CoreError> {
    let package = verify_and_unpack_with_limits(
        archive_bytes,
        expected_sha256_hex,
        PROG_PRISM_MAX_UNCOMPRESSED_BYTES,
        PROG_PRISM_MAX_FILE_COUNT,
    )?;
    enforce_package_theme_limits(&package)?;
    Ok(package)
}

fn enforce_package_theme_limits(package: &VerifiedThemePackage) -> Result<(), CoreError> {
    let (max_bytes, max_files) = theme_audit_limits(package.manifest.id.as_str());
    if package.files.len() > max_files {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "archive for '{}' exceeds maximum file count of {max_files}",
            package.manifest.id
        )));
    }
    let total_bytes = package.files.iter().fold(0u64, |acc, file| {
        acc.saturating_add(file.bytes.len() as u64)
    });
    if total_bytes > max_bytes {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "archive for '{}' exceeds {max_bytes} byte decompressed quota (Zip-Bomb)",
            package.manifest.id
        )));
    }
    Ok(())
}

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThemeQuotaAudit {
    pub total_bytes: u64,
    pub max_bytes: u64,
    pub file_count: usize,
    pub max_files: usize,
    pub symlink_count: usize,
    pub schema_valid: bool,
    pub violations: Vec<String>,
}

impl ThemeQuotaAudit {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.schema_valid && self.symlink_count == 0 && self.violations.is_empty()
    }
}

fn collect_quota_entries(root: &Path, current: &Path, audit: &mut ThemeQuotaAudit) {
    let Ok(entries) = fs::read_dir(current) else {
        audit
            .violations
            .push(format!("cannot read directory: {}", current.display()));
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            audit
                .violations
                .push(format!("cannot stat entry: {}", path.display()));
            continue;
        };
        if meta.file_type().is_symlink() {
            audit.symlink_count = audit.symlink_count.saturating_add(1);
            audit
                .violations
                .push(format!("disallowed symlink: {}", path.display()));
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else {
            audit
                .violations
                .push(format!("path escapes theme root: {}", path.display()));
            continue;
        };
        if rel
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir))
        {
            audit
                .violations
                .push(format!("unsafe path traversal: {}", rel.display()));
            continue;
        }
        if meta.is_dir() {
            collect_quota_entries(root, &path, audit);
            continue;
        }
        if !meta.is_file() {
            audit
                .violations
                .push(format!("non-regular file entry: {}", path.display()));
            continue;
        }
        audit.file_count = audit.file_count.saturating_add(1);
        audit.total_bytes = audit.total_bytes.saturating_add(meta.len());
    }
}

pub fn audit_theme_directory_quota(theme_dir: &Path) -> Result<ThemeQuotaAudit, CoreError> {
    if !theme_dir.exists() {
        return Err(CoreError::ThemeAuditFailed(format!(
            "theme directory not found: {}",
            theme_dir.display()
        )));
    }
    let mut audit = ThemeQuotaAudit {
        total_bytes: 0,
        max_bytes: MAX_ARCHIVE_UNCOMPRESSED_BYTES,
        file_count: 0,
        max_files: MAX_ARCHIVE_FILE_COUNT,
        symlink_count: 0,
        schema_valid: false,
        violations: Vec::new(),
    };
    collect_quota_entries(theme_dir, theme_dir, &mut audit);

    let manifest_path = theme_dir.join("manifest.json");
    match fs::read_to_string(&manifest_path) {
        Ok(raw) => match ThemeManifest::from_json_str(&raw) {
            Ok(manifest) => {
                audit.schema_valid = true;
                match evaluate_manifest_apca(&manifest) {
                    Ok((_, _, true)) => {}
                    Ok((base_lc, syn_lc, false)) => {
                        audit.violations.push(format!(
                            "APCA failed (base_text_lc={base_lc:.1} < {MIN_APCA_BASE_TEXT}, min_syntax_lc={syn_lc:.1} < {MIN_APCA_SYNTAX_TOKEN})"
                        ));
                    }
                    Err(err) => audit.violations.push(err.to_string()),
                }
            }
            Err(err) => audit.violations.push(format!("invalid manifest: {err}")),
        },
        Err(err) => audit
            .violations
            .push(format!("missing or unreadable manifest.json: {err}")),
    }

    if audit.file_count > audit.max_files {
        audit.violations.push(format!(
            "file count {} exceeds limit {}",
            audit.file_count, audit.max_files
        ));
    }
    if audit.total_bytes > audit.max_bytes {
        audit.violations.push(format!(
            "total size {} bytes exceeds limit {} bytes",
            audit.total_bytes, audit.max_bytes
        ));
    }
    Ok(audit)
}

#[derive(Debug, Clone, Serialize)]
pub struct ThemeAuditReport {
    pub theme_id: String,
    pub mode: ThemeMode,
    pub file_count: usize,
    pub total_bytes: u64,
    pub base_text_lc: f64,
    pub min_syntax_lc: f64,
    pub shader_count: usize,
    pub passes_apca: bool,
}

pub fn audit_theme_directory(theme_dir: &Path) -> Result<ThemeAuditReport, CoreError> {
    let manifest_path = theme_dir.join("manifest.json");
    let raw_manifest = fs::read_to_string(&manifest_path).map_err(|source| CoreError::Io {
        path: manifest_path,
        source,
    })?;
    let manifest = ThemeManifest::from_json_str(&raw_manifest)?;

    let mut file_count = 0usize;
    let mut total_bytes = 0u64;
    let mut shader_count = 0usize;
    walk_audit_dir(
        theme_dir,
        theme_dir,
        &mut file_count,
        &mut total_bytes,
        &mut shader_count,
    )?;

    let (max_bytes, max_files) = theme_audit_limits(manifest.id.as_str());
    if file_count > max_files {
        return Err(CoreError::ThemeAuditFailed(format!(
            "theme '{}' has {file_count} files (limit: {max_files})",
            manifest.id
        )));
    }
    if total_bytes > max_bytes {
        return Err(CoreError::ThemeAuditFailed(format!(
            "theme '{}' uses {total_bytes} bytes (limit: {max_bytes})",
            manifest.id
        )));
    }

    let (base_text_lc, min_syntax_lc, passes_apca) = evaluate_manifest_apca(&manifest)?;
    if !passes_apca {
        return Err(CoreError::ThemeAuditFailed(format!(
            "theme '{}' failed APCA thresholds (base_text_lc={base_text_lc:.1} < {MIN_APCA_BASE_TEXT}, min_syntax_lc={min_syntax_lc:.1} < {MIN_APCA_SYNTAX_TOKEN})",
            manifest.id
        )));
    }

    Ok(ThemeAuditReport {
        theme_id: manifest.id.as_str().to_owned(),
        mode: manifest.mode,
        file_count,
        total_bytes,
        base_text_lc,
        min_syntax_lc,
        shader_count,
        passes_apca,
    })
}

fn walk_audit_dir(
    root: &Path,
    current: &Path,
    file_count: &mut usize,
    total_bytes: &mut u64,
    shader_count: &mut usize,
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
            walk_audit_dir(root, &path, file_count, total_bytes, shader_count)?;
            continue;
        }
        if !meta.file_type().is_file() {
            return Err(CoreError::ThemeAuditFailed(format!(
                "disallowed non-regular file inside theme directory: {}",
                path.display()
            )));
        }

        let rel = path
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(|| {
                CoreError::ThemeAuditFailed(format!("non-UTF-8 path: {}", path.display()))
            })?;
        let _ = SafeRelativePath::new(rel).map_err(|err| {
            CoreError::ThemeAuditFailed(format!("unsafe relative path '{rel}': {err}"))
        })?;

        if rel.ends_with(".aether.tar.zst") || rel.ends_with(".sha256") || rel.ends_with(".sig") {
            continue;
        }

        *file_count = file_count.saturating_add(1);
        *total_bytes = total_bytes.saturating_add(meta.len());

        if path.extension().and_then(|ext| ext.to_str()) == Some("frag") {
            let shader_src = fs::read_to_string(&path).map_err(|source| CoreError::Io {
                path: path.clone(),
                source,
            })?;
            if shader_src.trim().is_empty() {
                return Err(CoreError::ThemeAuditFailed(format!(
                    "empty shader source: {rel}"
                )));
            }
            *shader_count = shader_count.saturating_add(1);
        }
    }

    Ok(())
}

fn evaluate_manifest_apca(manifest: &ThemeManifest) -> Result<(f64, f64, bool), CoreError> {
    let palette = derive_palette_with_overrides(
        OklchColor::new(0.58, 0.13, 150.0),
        manifest.mode,
        manifest.palette_overrides.as_ref(),
    )?;
    let bg = parse_hex_rgb(&palette.syntax.background)?;
    let fg = parse_hex_rgb(&palette.syntax.foreground)?;

    let base_contrast = ApcaContrast::calculate(fg, bg);
    let syntax_tokens = [
        parse_hex_rgb(&palette.syntax.keyword)?,
        parse_hex_rgb(&palette.syntax.function)?,
        parse_hex_rgb(&palette.syntax.string)?,
        parse_hex_rgb(&palette.syntax.constant)?,
        parse_hex_rgb(&palette.syntax.comment)?,
        parse_hex_rgb(&palette.syntax.type_name)?,
    ];

    let mut min_syntax_lc = f64::INFINITY;
    let mut syntax_ok = true;
    for token in syntax_tokens {
        let contrast = ApcaContrast::calculate(token, bg);
        min_syntax_lc = min_syntax_lc.min(contrast.abs_lc());
        if !contrast.meets_syntax_threshold() {
            syntax_ok = false;
        }
    }

    let passes = base_contrast.meets_base_text_threshold() && syntax_ok;
    Ok((base_contrast.abs_lc(), min_syntax_lc, passes))
}

fn parse_hex_rgb(hex: &HexColor) -> Result<RgbColor, CoreError> {
    let digits = hex.as_str().trim_start_matches('#');
    if digits.len() != 6 {
        return Err(
            aether_protocol::ProtocolError::InvalidHexColor(hex.as_str().to_owned()).into(),
        );
    }
    let red = u8::from_str_radix(&digits[0..2], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(hex.as_str().to_owned()))?;
    let green = u8::from_str_radix(&digits[2..4], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(hex.as_str().to_owned()))?;
    let blue = u8::from_str_radix(&digits[4..6], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(hex.as_str().to_owned()))?;
    Ok(RgbColor::new(red, green, blue))
}
