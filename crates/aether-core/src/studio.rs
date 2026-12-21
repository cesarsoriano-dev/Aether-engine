use std::fmt::Write as _;
use std::io::Cursor;
use std::path::Path;
use std::time::{Duration, Instant};

use aether_protocol::{HexColor, ThemeManifest, ThemeMode};
use sha2::{Digest, Sha256};

use crate::color::{ApcaContrast, OklchColor, RgbColor, derive_palette_from_seed};
use crate::error::CoreError;
use crate::storage::write_atomic;
use crate::supply_chain::{MAX_ARCHIVE_FILE_COUNT, MAX_ARCHIVE_UNCOMPRESSED_BYTES};

pub const COMPOSITOR_GEOMETRY_MIN_INTERVAL: Duration = Duration::from_millis(33);

const ZSTD_COMPRESSION_LEVEL: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottleDecision {
    Dispatch,
    Coalesce,
}

#[derive(Debug, Clone)]
pub struct GeometryThrottleGate {
    min_interval: Duration,
    last_dispatched: Option<Instant>,
}

impl Default for GeometryThrottleGate {
    fn default() -> Self {
        Self::new(COMPOSITOR_GEOMETRY_MIN_INTERVAL)
    }
}

impl GeometryThrottleGate {
    #[must_use]
    pub const fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_dispatched: None,
        }
    }

    pub fn evaluate(&mut self, now: Instant) -> ThrottleDecision {
        match self.last_dispatched {
            Some(previous) if now.duration_since(previous) < self.min_interval => {
                ThrottleDecision::Coalesce
            }
            _ => {
                self.last_dispatched = Some(now);
                ThrottleDecision::Dispatch
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudioApcaReport {
    pub base_text_lc: f64,
    pub min_syntax_lc: f64,
    pub passes_all_thresholds: bool,
}

pub fn evaluate_studio_apca(
    seed: OklchColor,
    mode: ThemeMode,
) -> Result<StudioApcaReport, CoreError> {
    let palette = derive_palette_from_seed(seed, mode)?;
    let bg = parse_hex_rgb(&palette.syntax.background)?;
    let fg = parse_hex_rgb(&palette.syntax.foreground)?;

    let base_contrast = ApcaContrast::calculate(fg, bg);
    let syntax_colors = [
        parse_hex_rgb(&palette.syntax.keyword)?,
        parse_hex_rgb(&palette.syntax.function)?,
        parse_hex_rgb(&palette.syntax.string)?,
        parse_hex_rgb(&palette.syntax.constant)?,
        parse_hex_rgb(&palette.syntax.comment)?,
        parse_hex_rgb(&palette.syntax.type_name)?,
    ];

    let mut min_syntax_lc = f64::INFINITY;
    let mut syntax_ok = true;
    for color in syntax_colors {
        let contrast = ApcaContrast::calculate(color, bg);
        min_syntax_lc = min_syntax_lc.min(contrast.abs_lc());
        if !contrast.meets_syntax_threshold() {
            syntax_ok = false;
        }
    }

    Ok(StudioApcaReport {
        base_text_lc: base_contrast.abs_lc(),
        min_syntax_lc,
        passes_all_thresholds: base_contrast.meets_base_text_threshold() && syntax_ok,
    })
}

#[derive(Debug, Clone)]
pub struct ThemeBundleEntry {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedThemeBundle {
    pub archive_bytes: Vec<u8>,
    pub sha256_hex: String,
}

#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

pub fn build_verified_theme_bundle(
    manifest: &ThemeManifest,
    extra_entries: &[ThemeBundleEntry],
) -> Result<ExportedThemeBundle, CoreError> {
    manifest.validate()?;
    let manifest_bytes =
        serde_json::to_vec_pretty(manifest).map_err(aether_protocol::ProtocolError::from)?;

    let total_files = extra_entries.len().saturating_add(1);
    if total_files > MAX_ARCHIVE_FILE_COUNT {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "bundle file count {total_files} exceeds limit of {MAX_ARCHIVE_FILE_COUNT}"
        )));
    }
    let mut total_bytes = manifest_bytes.len() as u64;
    for entry in extra_entries {
        let _ = aether_protocol::SafeRelativePath::new(&entry.relative_path).map_err(|err| {
            CoreError::UnsafeThemeArchive(format!(
                "unsafe bundle path '{}': {err}",
                entry.relative_path
            ))
        })?;
        total_bytes = total_bytes.saturating_add(entry.bytes.len() as u64);
        if total_bytes > MAX_ARCHIVE_UNCOMPRESSED_BYTES {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "bundle uncompressed size {total_bytes} exceeds quota of {MAX_ARCHIVE_UNCOMPRESSED_BYTES} bytes"
            )));
        }
    }

    let mut tar_buffer = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buffer);
        append_tar_entry(&mut builder, "manifest.json", &manifest_bytes)?;
        for entry in extra_entries {
            append_tar_entry(&mut builder, &entry.relative_path, &entry.bytes)?;
        }
        builder
            .finish()
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    }

    let archive_bytes = zstd::stream::encode_all(Cursor::new(tar_buffer), ZSTD_COMPRESSION_LEVEL)
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    let sha256_hex = sha256_hex(&archive_bytes);

    Ok(ExportedThemeBundle {
        archive_bytes,
        sha256_hex,
    })
}

pub fn write_verified_theme_bundle(
    archive_path: &Path,
    bundle: &ExportedThemeBundle,
) -> Result<(), CoreError> {
    write_atomic(archive_path, &bundle.archive_bytes)?;
    let filename = archive_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("theme.aether.tar.zst");
    let checksum_line = format!("{}  {filename}\n", bundle.sha256_hex);
    let checksum_path = Path::new(&format!("{}.sha256", archive_path.display())).to_path_buf();
    write_atomic(&checksum_path, checksum_line.as_bytes())
}

fn append_tar_entry(
    builder: &mut tar::Builder<&mut Vec<u8>>,
    path: &str,
    bytes: &[u8],
) -> Result<(), CoreError> {
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    builder
        .append_data(&mut header, path, bytes)
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))
}

fn parse_hex_rgb(hex: &HexColor) -> Result<RgbColor, CoreError> {
    let digits = hex.as_str().trim_start_matches('#');
    let red = u8::from_str_radix(&digits[0..2], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(hex.as_str().to_owned()))?;
    let green = u8::from_str_radix(&digits[2..4], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(hex.as_str().to_owned()))?;
    let blue = u8::from_str_radix(&digits[4..6], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(hex.as_str().to_owned()))?;
    Ok(RgbColor::new(red, green, blue))
}
