use std::fmt::Write as _;
use std::fs;
use std::io::Cursor;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use aether_protocol::{
    ColorStrategy, EffectsConfig, FetchConfig, FetchLoopMode, GeometryConfig, HexColor,
    MANIFEST_SCHEMA_VERSION, PaletteHarmony, PaletteOverrides, PanelTransitionPreset, PetAssetPath,
    PhysicsConfig, RenderingStyle, STUDIO_APCA_PASS_TENTHS, SafeRelativePath,
    StudioActionReportPayload, StudioApcaStatusPayload, StudioPaletteCandidatePayload,
    StudioPaletteVariant, StudioQuotaReportPayload, StudioThemeDraft, SurfaceGrainPreset, ThemeId,
    ThemeManifest, ThemeMode,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::chameleon::ChameleonModeRequest;
use crate::color::{
    ApcaContrast, MIN_APCA_BASE_TEXT, OklchColor, RgbColor, derive_palette_from_seed,
    derive_palette_with_overrides, quantize_dominant_oklch,
};
use crate::error::CoreError;
use crate::media::{Dimensions, RgbImage, resize_rgb_simd, select_decoder};
use crate::storage::write_atomic;
use crate::supply_chain::{audit_theme_directory, theme_audit_limits};

pub const COMPOSITOR_GEOMETRY_MIN_INTERVAL: Duration = Duration::from_millis(33);
pub const PACK_MAX_UNCOMPRESSED_BYTES: u64 = 50 * 1024 * 1024;
pub const MAX_WALLPAPER_INPUT_BYTES: u64 = 32 * 1024 * 1024;
const ALLOWED_WALLPAPER_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];
pub const PACK_MAX_FILE_COUNT: usize = 50;

const ZSTD_COMPRESSION_LEVEL: i32 = 3;
const WALLPAPER_SAMPLE_SIDE: u32 = 64;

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

    let (max_bytes, max_files) = theme_audit_limits(manifest.id.as_str());
    let total_files = extra_entries.len().saturating_add(1);
    if total_files > max_files {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "bundle file count {total_files} exceeds limit of {max_files}"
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
        if total_bytes > max_bytes {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "bundle uncompressed size {total_bytes} exceeds quota of {max_bytes} bytes"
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeVariant {
    #[default]
    Balanced,
    Vibrant,
    Soft,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExtractedPaletteCandidate {
    pub variant: ThemeVariant,
    pub mode: ThemeMode,
    pub background_hex: HexColor,
    pub surface_hex: HexColor,
    pub text_hex: HexColor,
    pub primary_hex: HexColor,
    pub secondary_hex: HexColor,
    pub tertiary_hex: HexColor,
    pub apca_lc: f32,
    pub apca_passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AutoFixApcaResult {
    pub bg_hex: HexColor,
    pub fg_hex: HexColor,
    pub accent_hex: HexColor,
    pub apca_lc: f32,
    pub apca_passed: bool,
}

#[derive(Debug, Clone)]
pub struct GeneratedManifestV2Input {
    pub theme_id: ThemeId,
    pub name: String,
    pub mode: ThemeMode,
    pub candidate: ExtractedPaletteCandidate,
    pub wallpaper_rel: SafeRelativePath,
    pub panel_transition: Option<PanelTransitionPreset>,
    pub surface_grain: Option<SurfaceGrainPreset>,
    pub mascot_theme: Option<ThemeId>,
}

fn adjust_oklch_for_min_lc(
    target_oklch: OklchColor,
    bg_rgb: RgbColor,
    mode: ThemeMode,
    min_lc: f64,
) -> (RgbColor, f64) {
    let initial_rgb = RgbColor::from_oklch(target_oklch);
    let initial_lc = ApcaContrast::calculate(initial_rgb, bg_rgb).abs_lc();
    if initial_lc >= min_lc {
        return (initial_rgb, initial_lc);
    }
    let mut best_rgb = initial_rgb;
    let mut best_lc = initial_lc;
    let step_up = matches!(mode, ThemeMode::Dark);
    for step in 1..=48u16 {
        let frac = f64::from(step) / 48.0;
        let next_l = if step_up {
            target_oklch.lightness + (0.99 - target_oklch.lightness) * frac
        } else {
            target_oklch.lightness * (1.0 - frac) + 0.04 * frac
        };
        let next_c = target_oklch.chroma * (1.0 - frac * 0.62);
        let candidate = OklchColor::new(
            next_l.clamp(0.0, 1.0),
            next_c.max(0.0),
            target_oklch.hue_degrees,
        );
        let rgb = RgbColor::from_oklch(candidate);
        let lc = ApcaContrast::calculate(rgb, bg_rgb).abs_lc();
        if lc > best_lc {
            best_lc = lc;
            best_rgb = rgb;
        }
        if lc >= min_lc {
            return (rgb, lc);
        }
    }
    let fallback = if step_up {
        RgbColor::new(255, 255, 255)
    } else {
        RgbColor::new(8, 10, 12)
    };
    let fallback_lc = ApcaContrast::calculate(fallback, bg_rgb).abs_lc();
    if fallback_lc > best_lc {
        (fallback, fallback_lc)
    } else {
        (best_rgb, best_lc)
    }
}

pub fn auto_fix_apca_contrast(
    bg_hex: &HexColor,
    fg_hex: &HexColor,
    accent_hex: &HexColor,
    min_lc: f32,
) -> Result<AutoFixApcaResult, CoreError> {
    let threshold = if min_lc.is_finite() && min_lc > 0.0 {
        f64::from(min_lc)
    } else {
        MIN_APCA_BASE_TEXT
    };
    let bg_rgb = parse_hex_rgb(bg_hex)?;
    let mode = if bg_rgb.to_oklch().lightness >= 0.62 {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    let fg_rgb = parse_hex_rgb(fg_hex)?;
    let accent_rgb = parse_hex_rgb(accent_hex)?;
    let (fixed_fg, fg_lc) = adjust_oklch_for_min_lc(fg_rgb.to_oklch(), bg_rgb, mode, threshold);
    let (fixed_accent, _) = adjust_oklch_for_min_lc(
        accent_rgb.to_oklch(),
        bg_rgb,
        mode,
        threshold.min(MIN_APCA_BASE_TEXT),
    );
    let lc_f32 = f64_to_f32_clamped(fg_lc, 0.0, 108.0);
    Ok(AutoFixApcaResult {
        bg_hex: bg_hex.clone(),
        fg_hex: fixed_fg.to_hex_color()?,
        accent_hex: fixed_accent.to_hex_color()?,
        apca_lc: lc_f32,
        apca_passed: fg_lc >= threshold,
    })
}

fn f64_to_f32_clamped(value: f64, min: f64, max: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let clamped = value.clamp(min, max);
    let rounded_milli = (clamped * 1000.0).round();
    let units = u32::try_from(rounded_milli as u64).unwrap_or(0);
    units as f32 / 1000.0
}

fn build_extracted_candidate(
    base_seed: OklchColor,
    variant: ThemeVariant,
    mode: ThemeMode,
) -> Result<ExtractedPaletteCandidate, CoreError> {
    let shifted = shift_seed_for_variant(base_seed, variant, mode);
    let seed_hex = RgbColor::from_oklch(shifted).to_hex_color()?;
    let overrides = PaletteOverrides {
        seed: Some(seed_hex),
        primary: None,
        secondary: None,
        tertiary: None,
        surface: None,
        accents: None,
        harmony: PaletteHarmony::Analogous,
    };
    let palette = derive_palette_with_overrides(shifted, mode, Some(&overrides))?;
    let bg_rgb = parse_hex_rgb(&palette.material.surface)?;
    let raw_fg = parse_hex_rgb(&palette.syntax.foreground)?;
    let (fixed_fg, fg_lc) = enforce_apca_foreground_contrast(raw_fg.to_oklch(), bg_rgb, mode);
    Ok(ExtractedPaletteCandidate {
        variant,
        mode,
        background_hex: palette.material.surface_container,
        surface_hex: palette.material.surface,
        text_hex: fixed_fg.to_hex_color()?,
        primary_hex: palette.material.primary,
        secondary_hex: palette.material.secondary,
        tertiary_hex: palette.material.tertiary,
        apca_lc: f64_to_f32_clamped(fg_lc, 0.0, 108.0),
        apca_passed: fg_lc >= MIN_APCA_BASE_TEXT,
    })
}

pub fn extract_wallpaper_palettes(
    rgb_pixels: &[[u8; 3]],
    width: u32,
    height: u32,
    mode_req: ChameleonModeRequest,
) -> Result<(ThemeMode, [ExtractedPaletteCandidate; 3]), CoreError> {
    let dims = Dimensions::new(width, height)?;
    let mut flat = Vec::with_capacity(rgb_pixels.len().saturating_mul(3));
    for px in rgb_pixels {
        flat.extend_from_slice(px);
    }
    let sample = RgbImage::new(dims, flat)?;
    let seed = quantize_dominant_oklch(&sample);
    let mode = match mode_req {
        ChameleonModeRequest::Dark => ThemeMode::Dark,
        ChameleonModeRequest::Light => ThemeMode::Light,
        ChameleonModeRequest::Auto => detect_sample_mode(&sample),
    };
    let balanced = build_extracted_candidate(seed, ThemeVariant::Balanced, mode)?;
    let vibrant = build_extracted_candidate(seed, ThemeVariant::Vibrant, mode)?;
    let soft = build_extracted_candidate(seed, ThemeVariant::Soft, mode)?;
    Ok((mode, [balanced, vibrant, soft]))
}

pub fn build_generated_manifest_v2(
    input: &GeneratedManifestV2Input,
) -> Result<ThemeManifest, CoreError> {
    let default_pet = match &input.mascot_theme {
        Some(mascot_id) => Some(PetAssetPath::new(format!(
            "pets/{}_pet.webp",
            mascot_id.as_str()
        ))?),
        None => None,
    };
    let manifest = ThemeManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        id: input.theme_id.clone(),
        name: input.name.clone(),
        author: "AetherFromWallpaper".to_owned(),
        version: "1.0.0".to_owned(),
        mode: input.mode,
        rendering_style: RenderingStyle::Standard,
        panel_transition: input.panel_transition,
        surface_grain: input.surface_grain,
        surface_grain_opacity: None,
        bar_material: None,
        bar_material_intensity: None,
        bar_surface: None,
        color_strategy: ColorStrategy::OklchApca,
        default_wallpaper: input.wallpaper_rel.clone(),
        dynamic_wallpapers: None,
        palette_overrides: Some(PaletteOverrides {
            seed: Some(input.candidate.primary_hex.clone()),
            primary: Some(input.candidate.primary_hex.clone()),
            secondary: Some(input.candidate.secondary_hex.clone()),
            tertiary: Some(input.candidate.tertiary_hex.clone()),
            surface: Some(input.candidate.surface_hex.clone()),
            accents: None,
            harmony: PaletteHarmony::Analogous,
        }),
        geometry: GeometryConfig {
            rounding: 16,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 12,
        },
        physics: PhysicsConfig {
            bezier: [0.05, 0.9, 0.1, 1.05],
            duration_ms: 280,
        },
        effects: EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        },
        fetch: None,
        default_pet,
        default_cursor: None,
        widgets: None,
    };
    manifest.validate()?;
    Ok(manifest)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WallpaperPaletteCandidate {
    pub variant: ThemeVariant,
    pub seed_oklch: OklchColor,
    pub seed_hex: HexColor,
    pub primary_hex: HexColor,
    pub surface_hex: HexColor,
    pub foreground_hex: HexColor,
    pub apca_lc: f64,
}

#[derive(Debug, Clone)]
pub struct WallpaperThemeRequest {
    pub image_path: PathBuf,
    pub theme_id: ThemeId,
    pub name: String,
    pub mode: ChameleonModeRequest,
    pub variant: ThemeVariant,
    pub mascot_theme: Option<ThemeId>,
    pub panel_transition: Option<PanelTransitionPreset>,
    pub surface_grain: Option<SurfaceGrainPreset>,
    pub output_root: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct WallpaperThemeResult {
    pub theme_id: String,
    pub theme_dir: PathBuf,
    pub mode: ThemeMode,
    pub selected_variant: ThemeVariant,
    pub candidates: Vec<WallpaperPaletteCandidate>,
    pub apca_lc: f64,
    pub manifest: ThemeManifest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackThemeReport {
    pub theme_id: String,
    pub archive_path: PathBuf,
    pub sha256_path: PathBuf,
    pub sha256_hex: String,
    pub file_count: usize,
    pub unpacked_bytes: u64,
    pub compressed_bytes: usize,
}

pub fn enforce_apca_foreground_contrast(
    fg_oklch: OklchColor,
    surface_rgb: RgbColor,
    mode: ThemeMode,
) -> (RgbColor, f64) {
    let initial_rgb = RgbColor::from_oklch(fg_oklch);
    let initial_lc = ApcaContrast::calculate(initial_rgb, surface_rgb).abs_lc();
    if initial_lc >= MIN_APCA_BASE_TEXT {
        return (initial_rgb, initial_lc);
    }
    let mut best_rgb = initial_rgb;
    let mut best_lc = initial_lc;
    let step_up = matches!(mode, ThemeMode::Dark);
    for step in 1..=40u16 {
        let frac = f64::from(step) / 40.0;
        let next_l = if step_up {
            fg_oklch.lightness + (0.99 - fg_oklch.lightness) * frac
        } else {
            fg_oklch.lightness * (1.0 - frac) + 0.04 * frac
        };
        let next_c = fg_oklch.chroma * (1.0 - frac * 0.65);
        let candidate = OklchColor::new(
            next_l.clamp(0.0, 1.0),
            next_c.max(0.0),
            fg_oklch.hue_degrees,
        );
        let rgb = RgbColor::from_oklch(candidate);
        let lc = ApcaContrast::calculate(rgb, surface_rgb).abs_lc();
        if lc > best_lc {
            best_lc = lc;
            best_rgb = rgb;
        }
        if lc >= MIN_APCA_BASE_TEXT {
            return (rgb, lc);
        }
    }
    let fallback = if step_up {
        RgbColor::new(255, 255, 255)
    } else {
        RgbColor::new(8, 10, 12)
    };
    let fallback_lc = ApcaContrast::calculate(fallback, surface_rgb).abs_lc();
    if fallback_lc > best_lc {
        (fallback, fallback_lc)
    } else {
        (best_rgb, best_lc)
    }
}

fn detect_sample_mode(sample: &RgbImage) -> ThemeMode {
    let pixels = sample.pixels();
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for chunk in pixels.chunks_exact(3) {
        sum += RgbColor::new(chunk[0], chunk[1], chunk[2])
            .to_oklch()
            .lightness;
        count = count.saturating_add(1);
    }
    if count > 0 && (sum / count as f64) >= 0.62 {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    }
}

fn shift_seed_for_variant(seed: OklchColor, variant: ThemeVariant, mode: ThemeMode) -> OklchColor {
    match variant {
        ThemeVariant::Balanced => seed,
        ThemeVariant::Vibrant => OklchColor::new(
            if matches!(mode, ThemeMode::Dark) {
                (seed.lightness + 0.06).clamp(0.45, 0.80)
            } else {
                (seed.lightness - 0.05).clamp(0.32, 0.62)
            },
            (seed.chroma * 1.38).clamp(0.10, 0.28),
            seed.hue_degrees,
        ),
        ThemeVariant::Soft => OklchColor::new(
            if matches!(mode, ThemeMode::Dark) {
                (seed.lightness + 0.03).clamp(0.50, 0.78)
            } else {
                (seed.lightness + 0.04).clamp(0.42, 0.68)
            },
            (seed.chroma * 0.62).clamp(0.03, 0.12),
            seed.hue_degrees,
        ),
    }
}

fn build_candidate(
    base_seed: OklchColor,
    variant: ThemeVariant,
    mode: ThemeMode,
) -> Result<WallpaperPaletteCandidate, CoreError> {
    let shifted = shift_seed_for_variant(base_seed, variant, mode);
    let seed_hex = RgbColor::from_oklch(shifted).to_hex_color()?;
    let overrides = PaletteOverrides {
        seed: Some(seed_hex.clone()),
        primary: None,
        secondary: None,
        tertiary: None,
        surface: None,
        accents: None,
        harmony: PaletteHarmony::Analogous,
    };
    let palette = derive_palette_with_overrides(shifted, mode, Some(&overrides))?;
    let surface_rgb = parse_hex_rgb(&palette.material.surface)?;
    let raw_fg = parse_hex_rgb(&palette.syntax.foreground)?;
    let (adjusted_fg, apca_lc) =
        enforce_apca_foreground_contrast(raw_fg.to_oklch(), surface_rgb, mode);
    Ok(WallpaperPaletteCandidate {
        variant,
        seed_oklch: shifted,
        seed_hex,
        primary_hex: palette.material.primary,
        surface_hex: palette.material.surface,
        foreground_hex: adjusted_fg.to_hex_color()?,
        apca_lc,
    })
}

pub fn extract_wallpaper_candidates(
    image_bytes: &[u8],
    mode_req: ChameleonModeRequest,
) -> Result<(ThemeMode, Vec<WallpaperPaletteCandidate>), CoreError> {
    let decoder = select_decoder(image_bytes)?;
    let decoded = decoder.decode_rgb(image_bytes, RgbColor::new(18, 22, 24))?;
    let dims = Dimensions::new(WALLPAPER_SAMPLE_SIDE, WALLPAPER_SAMPLE_SIDE)?;
    let sample = resize_rgb_simd(&decoded, dims)?;
    let seed = quantize_dominant_oklch(&sample);
    let mode = match mode_req {
        ChameleonModeRequest::Dark => ThemeMode::Dark,
        ChameleonModeRequest::Light => ThemeMode::Light,
        ChameleonModeRequest::Auto => detect_sample_mode(&sample),
    };
    let candidates = vec![
        build_candidate(seed, ThemeVariant::Balanced, mode)?,
        build_candidate(seed, ThemeVariant::Vibrant, mode)?,
        build_candidate(seed, ThemeVariant::Soft, mode)?,
    ];
    Ok((mode, candidates))
}

fn wallpaper_ext_for_image(path: &Path, format_name: &'static str) -> &'static str {
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        match ext.to_ascii_lowercase().as_str() {
            "png" => return "png",
            "jpg" | "jpeg" => return "jpg",
            "webp" => return "webp",
            "gif" => return "gif",
            _ => {}
        }
    }
    match format_name {
        "jpeg" => "jpg",
        "webp" => "webp",
        "gif" => "gif",
        _ => "png",
    }
}

fn build_wallpaper_manifest(
    request: &WallpaperThemeRequest,
    mode: ThemeMode,
    seed_hex: &HexColor,
    palette: &crate::color::ThemePalette,
    wallpaper_rel: SafeRelativePath,
) -> Result<ThemeManifest, CoreError> {
    let default_pet = match &request.mascot_theme {
        Some(mascot_id) => Some(PetAssetPath::new(format!(
            "pets/{}_pet.webp",
            mascot_id.as_str()
        ))?),
        None => None,
    };
    let manifest = ThemeManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        id: request.theme_id.clone(),
        name: request.name.clone(),
        author: "AetherFromWallpaper".to_owned(),
        version: "1.0.0".to_owned(),
        mode,
        rendering_style: RenderingStyle::Standard,
        panel_transition: request.panel_transition,
        surface_grain: request.surface_grain,
        surface_grain_opacity: None,
        bar_material: None,
        bar_material_intensity: None,
        bar_surface: None,
        color_strategy: ColorStrategy::OklchApca,
        default_wallpaper: wallpaper_rel,
        dynamic_wallpapers: None,
        palette_overrides: Some(PaletteOverrides {
            seed: Some(seed_hex.clone()),
            primary: Some(palette.material.primary.clone()),
            secondary: Some(palette.material.secondary.clone()),
            tertiary: Some(palette.material.tertiary.clone()),
            surface: Some(palette.material.surface.clone()),
            accents: None,
            harmony: PaletteHarmony::Analogous,
        }),
        geometry: GeometryConfig {
            rounding: 16,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 12,
        },
        physics: PhysicsConfig {
            bezier: [0.05, 0.9, 0.1, 1.05],
            duration_ms: 280,
        },
        effects: EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        },
        fetch: None,
        default_pet,
        default_cursor: None,
        widgets: None,
    };
    manifest.validate()?;
    Ok(manifest)
}

fn read_validated_wallpaper_bytes(path: &Path) -> Result<Vec<u8>, CoreError> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !ALLOWED_WALLPAPER_EXTS.contains(&ext.as_str()) {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "unsupported wallpaper extension: {}",
            path.display()
        )));
    }
    let meta = fs::symlink_metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if meta.file_type().is_symlink() {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "disallowed symlink for wallpaper: {}",
            path.display()
        )));
    }
    if !meta.is_file() {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "expected regular file for wallpaper: {}",
            path.display()
        )));
    }
    if meta.len() == 0 {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "empty wallpaper file: {}",
            path.display()
        )));
    }
    if meta.len() > MAX_WALLPAPER_INPUT_BYTES {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "wallpaper exceeds {} MiB limit",
            MAX_WALLPAPER_INPUT_BYTES / (1024 * 1024)
        )));
    }
    fs::read(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub fn generate_theme_from_wallpaper(
    request: &WallpaperThemeRequest,
) -> Result<WallpaperThemeResult, CoreError> {
    let image_bytes = read_validated_wallpaper_bytes(&request.image_path)?;
    let decoder = select_decoder(&image_bytes)?;
    let (mode, candidates) = extract_wallpaper_candidates(&image_bytes, request.mode)?;
    let selected = candidates
        .iter()
        .find(|c| c.variant == request.variant)
        .or_else(|| candidates.first())
        .ok_or_else(|| CoreError::EncodeFailed("missing palette candidate".to_owned()))?;
    let palette = derive_palette_with_overrides(
        selected.seed_oklch,
        mode,
        Some(&PaletteOverrides {
            seed: Some(selected.seed_hex.clone()),
            primary: Some(selected.primary_hex.clone()),
            secondary: None,
            tertiary: None,
            surface: Some(selected.surface_hex.clone()),
            accents: None,
            harmony: PaletteHarmony::Analogous,
        }),
    )?;

    let ext = wallpaper_ext_for_image(&request.image_path, decoder.format_name());
    let wallpaper_rel = SafeRelativePath::new(format!("wallpapers/cover.{ext}"))?;
    let manifest = build_wallpaper_manifest(
        request,
        mode,
        &selected.seed_hex,
        &palette,
        wallpaper_rel.clone(),
    )?;

    let theme_dir = request.output_root.join(request.theme_id.as_str());
    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(aether_protocol::ProtocolError::from)?;
    let palette_bytes = serde_json::to_vec_pretty(&palette.material)
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    write_atomic(&theme_dir.join("manifest.json"), &manifest_bytes)?;
    write_atomic(&theme_dir.join(wallpaper_rel.as_str()), &image_bytes)?;
    write_atomic(&theme_dir.join("palette_m3.json"), &palette_bytes)?;

    Ok(WallpaperThemeResult {
        theme_id: request.theme_id.as_str().to_owned(),
        theme_dir,
        mode,
        selected_variant: selected.variant,
        apca_lc: selected.apca_lc,
        candidates,
        manifest,
    })
}

fn collect_audited_pack_entries(
    root: &Path,
    current: &Path,
    entries: &mut Vec<ThemeBundleEntry>,
    total_files: &mut usize,
    total_bytes: &mut u64,
) -> Result<(), CoreError> {
    let mut children: Vec<PathBuf> = fs::read_dir(current)
        .map_err(|source| CoreError::Io {
            path: current.to_path_buf(),
            source,
        })?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    children.sort();

    for path in children {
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
        let rel_path = path.strip_prefix(root).map_err(|_| {
            CoreError::UnsafeThemeArchive(format!("path escapes theme root: {}", path.display()))
        })?;
        if rel_path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir))
        {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "unsafe path traversal in theme directory: {}",
                rel_path.display()
            )));
        }
        if meta.is_dir() {
            collect_audited_pack_entries(root, &path, entries, total_files, total_bytes)?;
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        let rel_str = rel_path.to_str().ok_or_else(|| {
            CoreError::UnsafeThemeArchive(format!("non-UTF-8 path: {}", rel_path.display()))
        })?;
        if rel_str == "manifest.json"
            || rel_str.ends_with(".aether.tar.zst")
            || rel_str.ends_with(".sha256")
            || rel_str.ends_with(".sig")
        {
            continue;
        }
        let _ = SafeRelativePath::new(rel_str)?;
        let relative_path = rel_str.to_owned();
        *total_files = total_files.saturating_add(1);
        if *total_files > PACK_MAX_FILE_COUNT {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "theme file count {} exceeds pack limit of {PACK_MAX_FILE_COUNT}",
                *total_files
            )));
        }
        let bytes = fs::read(&path).map_err(|source| CoreError::Io { path, source })?;
        *total_bytes = total_bytes.saturating_add(bytes.len() as u64);
        if *total_bytes > PACK_MAX_UNCOMPRESSED_BYTES {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "theme unpacked size {} exceeds pack limit of {PACK_MAX_UNCOMPRESSED_BYTES} bytes",
                *total_bytes
            )));
        }
        entries.push(ThemeBundleEntry {
            relative_path,
            bytes,
        });
    }
    Ok(())
}

pub fn pack_audited_theme_directory(
    theme_dir: &Path,
    out_dir: &Path,
) -> Result<PackThemeReport, CoreError> {
    let audit = audit_theme_directory(theme_dir)?;
    if audit.file_count > PACK_MAX_FILE_COUNT {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "theme '{}' has {} files (pack limit: {PACK_MAX_FILE_COUNT})",
            audit.theme_id, audit.file_count
        )));
    }
    if audit.total_bytes > PACK_MAX_UNCOMPRESSED_BYTES {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "theme '{}' has {} bytes (pack limit: {PACK_MAX_UNCOMPRESSED_BYTES})",
            audit.theme_id, audit.total_bytes
        )));
    }

    let manifest_path = theme_dir.join("manifest.json");
    let raw_manifest = fs::read_to_string(&manifest_path).map_err(|source| CoreError::Io {
        path: manifest_path,
        source,
    })?;
    let manifest = ThemeManifest::from_json_str(&raw_manifest)?;

    let mut entries = Vec::new();
    let mut total_files = 1usize;
    let mut total_bytes = raw_manifest.len() as u64;
    collect_audited_pack_entries(
        theme_dir,
        theme_dir,
        &mut entries,
        &mut total_files,
        &mut total_bytes,
    )?;

    let bundle = build_verified_theme_bundle(&manifest, &entries)?;
    let archive_name = format!("{}.aether.tar.zst", manifest.id.as_str());
    let archive_path = out_dir.join(&archive_name);
    let sha256_path = out_dir.join(format!("{archive_name}.sha256"));
    write_verified_theme_bundle(&archive_path, &bundle)?;

    Ok(PackThemeReport {
        theme_id: manifest.id.as_str().to_owned(),
        archive_path,
        sha256_path,
        sha256_hex: bundle.sha256_hex,
        file_count: total_files,
        unpacked_bytes: total_bytes,
        compressed_bytes: bundle.archive_bytes.len(),
    })
}

const STUDIO_BASE_METADATA_BYTES: u64 = 2_048;

#[must_use]
pub fn studio_apca_tenths(lc: f64) -> u32 {
    if !lc.is_finite() {
        return 0;
    }
    (lc.abs() * 10.0).round().clamp(0.0, 2_000.0) as u32
}

#[must_use]
pub const fn studio_variant_to_theme_variant(variant: StudioPaletteVariant) -> ThemeVariant {
    match variant {
        StudioPaletteVariant::Balanced => ThemeVariant::Balanced,
        StudioPaletteVariant::Vibrant => ThemeVariant::Vibrant,
        StudioPaletteVariant::Soft => ThemeVariant::Soft,
    }
}

#[must_use]
pub const fn theme_variant_to_studio_variant(variant: ThemeVariant) -> StudioPaletteVariant {
    match variant {
        ThemeVariant::Balanced => StudioPaletteVariant::Balanced,
        ThemeVariant::Vibrant => StudioPaletteVariant::Vibrant,
        ThemeVariant::Soft => StudioPaletteVariant::Soft,
    }
}

fn fold_latin_accent(ch: char) -> Option<char> {
    match ch {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => {
            Some('a')
        }
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => Some('e'),
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => Some('i'),
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => {
            Some('o')
        }
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => Some('u'),
        'ñ' | 'Ñ' => Some('n'),
        'ç' | 'Ç' => Some('c'),
        'ý' | 'ÿ' | 'Ý' => Some('y'),
        _ => None,
    }
}

pub fn slugify_theme_id(raw: &str) -> Result<ThemeId, CoreError> {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        let normalized = fold_latin_accent(ch).unwrap_or_else(|| ch.to_ascii_lowercase());
        if normalized.is_ascii_lowercase() || normalized.is_ascii_digit() {
            slug.push(normalized);
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        slug.push_str("custom-studio-theme");
    }
    Ok(ThemeId::new(slug)?)
}

pub fn normalize_studio_theme_id(raw: &str) -> Result<ThemeId, CoreError> {
    slugify_theme_id(raw)
}

fn read_non_symlink_asset_bytes(path: &Path, label: &str) -> Result<Vec<u8>, CoreError> {
    let meta = fs::symlink_metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if meta.file_type().is_symlink() {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "disallowed symlink for {label}: {}",
            path.display()
        )));
    }
    if !meta.is_file() {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "expected regular file for {label}: {}",
            path.display()
        )));
    }
    if meta.len() > PACK_MAX_UNCOMPRESSED_BYTES {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "{label} exceeds {} MiB limit",
            PACK_MAX_UNCOMPRESSED_BYTES / (1024 * 1024)
        )));
    }
    fs::read(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub fn studio_extract_candidates_from_path(
    image_path: &Path,
    mode: Option<ThemeMode>,
) -> Result<(ThemeMode, Vec<StudioPaletteCandidatePayload>), CoreError> {
    let bytes = read_non_symlink_asset_bytes(image_path, "wallpaper")?;
    let req_mode = match mode {
        Some(ThemeMode::Dark) => ChameleonModeRequest::Dark,
        Some(ThemeMode::Light) => ChameleonModeRequest::Light,
        None => ChameleonModeRequest::Auto,
    };
    let (resolved_mode, candidates) = extract_wallpaper_candidates(&bytes, req_mode)?;
    let mapped = candidates
        .into_iter()
        .map(|candidate| StudioPaletteCandidatePayload {
            variant: theme_variant_to_studio_variant(candidate.variant),
            seed_hex: candidate.seed_hex.as_str().to_owned(),
            primary_hex: candidate.primary_hex.as_str().to_owned(),
            surface_hex: candidate.surface_hex.as_str().to_owned(),
            foreground_hex: candidate.foreground_hex.as_str().to_owned(),
            apca_lc_tenths: studio_apca_tenths(candidate.apca_lc),
        })
        .collect();
    Ok((resolved_mode, mapped))
}

pub fn auto_fix_studio_apca(
    foreground_hex: &str,
    surface_hex: &str,
    mode: ThemeMode,
) -> Result<StudioApcaStatusPayload, CoreError> {
    let fg_rgb = parse_hex_rgb(&HexColor::new(foreground_hex.trim())?)?;
    let surface_rgb = parse_hex_rgb(&HexColor::new(surface_hex.trim())?)?;
    let initial_lc = ApcaContrast::calculate(fg_rgb, surface_rgb).abs_lc();
    let (fixed_rgb, final_lc) =
        enforce_apca_foreground_contrast(fg_rgb.to_oklch(), surface_rgb, mode);
    let fixed_hex = fixed_rgb.to_hex_color()?;
    let tenths = studio_apca_tenths(final_lc);
    Ok(StudioApcaStatusPayload {
        foreground_hex: fixed_hex.as_str().to_owned(),
        surface_hex: surface_rgb.to_hex_color()?.as_str().to_owned(),
        apca_lc_tenths: tenths,
        passes: tenths >= STUDIO_APCA_PASS_TENTHS,
        fixed: initial_lc < MIN_APCA_BASE_TEXT,
    })
}

fn inspect_draft_asset(
    raw: &str,
    file_count: &mut u32,
    total_bytes: &mut u64,
    symlink_count: &mut u32,
    first_error: &mut Option<String>,
) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let path = Path::new(trimmed);
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                *symlink_count = symlink_count.saturating_add(1);
                if first_error.is_none() {
                    *first_error = Some(format!("symlink disallowed: {}", path.display()));
                }
            } else if meta.is_file() {
                *file_count = file_count.saturating_add(1);
                *total_bytes = total_bytes.saturating_add(meta.len());
            } else if first_error.is_none() {
                *first_error = Some(format!("not a regular file: {}", path.display()));
            }
        }
        Err(err) => {
            if first_error.is_none() {
                *first_error = Some(format!("{}: {err}", path.display()));
            }
        }
    }
}

#[must_use]
pub fn audit_studio_draft_quota(draft: &StudioThemeDraft) -> StudioQuotaReportPayload {
    let mut file_count = 2u32;
    let mut total_bytes = STUDIO_BASE_METADATA_BYTES;
    let mut symlink_count = 0u32;
    let mut first_error = None;

    if draft.wallpaper_path.trim().is_empty() {
        first_error = Some("static wallpaper is required".to_owned());
    } else {
        inspect_draft_asset(
            &draft.wallpaper_path,
            &mut file_count,
            &mut total_bytes,
            &mut symlink_count,
            &mut first_error,
        );
    }
    if let Some(ref live) = draft.live_wallpaper_path {
        inspect_draft_asset(
            live,
            &mut file_count,
            &mut total_bytes,
            &mut symlink_count,
            &mut first_error,
        );
    }
    if let Some(ref pet) = draft.pet_path {
        inspect_draft_asset(
            pet,
            &mut file_count,
            &mut total_bytes,
            &mut symlink_count,
            &mut first_error,
        );
        if draft.reuse_pet_for_fetch && !pet.trim().is_empty() {
            inspect_draft_asset(
                pet,
                &mut file_count,
                &mut total_bytes,
                &mut symlink_count,
                &mut first_error,
            );
        }
    }
    if !draft.reuse_pet_for_fetch
        && let Some(ref fetch) = draft.fetch_path
    {
        inspect_draft_asset(
            fetch,
            &mut file_count,
            &mut total_bytes,
            &mut symlink_count,
            &mut first_error,
        );
    }

    let max_files = PACK_MAX_FILE_COUNT as u32;
    let within_budget = first_error.is_none()
        && symlink_count == 0
        && file_count <= max_files
        && total_bytes <= PACK_MAX_UNCOMPRESSED_BYTES;
    if first_error.is_none() && total_bytes > PACK_MAX_UNCOMPRESSED_BYTES {
        first_error = Some("bundle exceeds 50 MiB limit".to_owned());
    } else if first_error.is_none() && file_count > max_files {
        first_error = Some("bundle exceeds 50 files limit".to_owned());
    }

    StudioQuotaReportPayload {
        total_bytes,
        max_bytes: PACK_MAX_UNCOMPRESSED_BYTES,
        file_count,
        max_files,
        symlink_count,
        within_budget,
        error: first_error,
    }
}

fn resolve_studio_palette(
    draft: &StudioThemeDraft,
    wallpaper_bytes: &[u8],
) -> Result<(HexColor, crate::color::ThemePalette), CoreError> {
    let req_mode = match draft.mode {
        ThemeMode::Dark => ChameleonModeRequest::Dark,
        ThemeMode::Light => ChameleonModeRequest::Light,
    };
    let (_, candidates) = extract_wallpaper_candidates(wallpaper_bytes, req_mode)?;
    let target_variant = studio_variant_to_theme_variant(draft.variant);
    let selected = candidates
        .iter()
        .find(|c| c.variant == target_variant)
        .or_else(|| candidates.first())
        .ok_or_else(|| CoreError::EncodeFailed("missing palette candidate".to_owned()))?;
    let seed_hex = if draft.seed_hex.trim().is_empty() {
        selected.seed_hex.clone()
    } else {
        HexColor::new(draft.seed_hex.trim())?
    };
    let primary_hex = if draft.primary_hex.trim().is_empty() {
        selected.primary_hex.clone()
    } else {
        HexColor::new(draft.primary_hex.trim())?
    };
    let surface_hex = if draft.surface_hex.trim().is_empty() {
        selected.surface_hex.clone()
    } else {
        HexColor::new(draft.surface_hex.trim())?
    };
    let seed_oklch = parse_hex_rgb(&seed_hex)?.to_oklch();
    let palette = derive_palette_with_overrides(
        seed_oklch,
        draft.mode,
        Some(&PaletteOverrides {
            seed: Some(seed_hex.clone()),
            primary: Some(primary_hex),
            secondary: None,
            tertiary: None,
            surface: Some(surface_hex),
            accents: None,
            harmony: PaletteHarmony::Analogous,
        }),
    )?;
    Ok((seed_hex, palette))
}

fn stage_optional_studio_assets(
    draft: &StudioThemeDraft,
    theme_id: &ThemeId,
    theme_dir: &Path,
) -> Result<(Option<PetAssetPath>, Option<FetchConfig>), CoreError> {
    if let Some(ref live_raw) = draft.live_wallpaper_path
        && !live_raw.trim().is_empty()
    {
        let live_path = Path::new(live_raw.trim());
        let bytes = read_non_symlink_asset_bytes(live_path, "live wallpaper")?;
        write_atomic(&theme_dir.join("wallpapers/live.webm"), &bytes)?;
    }

    let mut default_pet = None;
    let mut pet_bytes_cache: Option<Vec<u8>> = None;
    if let Some(ref pet_raw) = draft.pet_path
        && !pet_raw.trim().is_empty()
    {
        let pet_path = Path::new(pet_raw.trim());
        let bytes = read_non_symlink_asset_bytes(pet_path, "desktop mascot")?;
        let rel = format!("pets/{}_pet.webp", theme_id.as_str());
        write_atomic(&theme_dir.join(&rel), &bytes)?;
        default_pet = Some(PetAssetPath::new(rel)?);
        pet_bytes_cache = Some(bytes);
    }

    let mut fetch_config = None;
    let fetch_rel = format!("fetch/{}_fetch.webp", theme_id.as_str());
    if draft.reuse_pet_for_fetch {
        if let Some(bytes) = pet_bytes_cache {
            write_atomic(&theme_dir.join(&fetch_rel), &bytes)?;
            fetch_config = Some(FetchConfig {
                asset: SafeRelativePath::new(fetch_rel)?,
                loop_mode: FetchLoopMode::Loop,
            });
        }
    } else if let Some(ref fetch_raw) = draft.fetch_path
        && !fetch_raw.trim().is_empty()
    {
        let fetch_path = Path::new(fetch_raw.trim());
        let bytes = read_non_symlink_asset_bytes(fetch_path, "fetch mascot")?;
        write_atomic(&theme_dir.join(&fetch_rel), &bytes)?;
        fetch_config = Some(FetchConfig {
            asset: SafeRelativePath::new(fetch_rel)?,
            loop_mode: FetchLoopMode::Loop,
        });
    }

    Ok((default_pet, fetch_config))
}

pub fn save_studio_draft_theme(
    draft: &StudioThemeDraft,
    generated_root: &Path,
) -> Result<StudioActionReportPayload, CoreError> {
    let quota = audit_studio_draft_quota(draft);
    if !quota.within_budget {
        return Err(CoreError::UnsafeThemeArchive(quota.error.unwrap_or_else(
            || "theme draft exceeds anti-zip-bomb budget".to_owned(),
        )));
    }

    let raw_id = if draft.theme_id.trim().is_empty() {
        draft.name.as_str()
    } else {
        draft.theme_id.as_str()
    };
    let theme_id = normalize_studio_theme_id(raw_id)?;
    let display_name = if draft.name.trim().is_empty() {
        theme_id.as_str().to_owned()
    } else {
        draft.name.trim().to_owned()
    };

    let wallpaper_path = Path::new(draft.wallpaper_path.trim());
    let wallpaper_bytes = read_non_symlink_asset_bytes(wallpaper_path, "wallpaper")?;
    let decoder = select_decoder(&wallpaper_bytes)?;
    let ext = wallpaper_ext_for_image(wallpaper_path, decoder.format_name());
    let wallpaper_rel = SafeRelativePath::new(format!("wallpapers/cover.{ext}"))?;
    let (seed_hex, palette) = resolve_studio_palette(draft, &wallpaper_bytes)?;

    let theme_dir = generated_root.join(theme_id.as_str());
    write_atomic(&theme_dir.join(wallpaper_rel.as_str()), &wallpaper_bytes)?;
    let (default_pet, fetch) = stage_optional_studio_assets(draft, &theme_id, &theme_dir)?;

    let rendering_style = if draft.pixel_art {
        RenderingStyle::PixelArt
    } else {
        RenderingStyle::Standard
    };
    let manifest = ThemeManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        id: theme_id.clone(),
        name: display_name,
        author: "AetherThemeStudio".to_owned(),
        version: "1.0.0".to_owned(),
        mode: draft.mode,
        rendering_style,
        panel_transition: Some(draft.panel_transition),
        surface_grain: Some(draft.surface_grain),
        surface_grain_opacity: None,
        bar_material: None,
        bar_material_intensity: None,
        bar_surface: None,
        color_strategy: ColorStrategy::OklchApca,
        default_wallpaper: wallpaper_rel,
        dynamic_wallpapers: None,
        palette_overrides: Some(PaletteOverrides {
            seed: Some(seed_hex),
            primary: Some(palette.material.primary.clone()),
            secondary: Some(palette.material.secondary.clone()),
            tertiary: Some(palette.material.tertiary.clone()),
            surface: Some(palette.material.surface.clone()),
            accents: None,
            harmony: PaletteHarmony::Analogous,
        }),
        geometry: GeometryConfig {
            rounding: if draft.pixel_art { 2 } else { 16 },
            border_size: 2,
            gaps_in: 6,
            gaps_out: 12,
        },
        physics: PhysicsConfig {
            bezier: [0.05, 0.9, 0.1, 1.05],
            duration_ms: 280,
        },
        effects: EffectsConfig {
            blur_enabled: !draft.pixel_art,
            blur_size: if draft.pixel_art { 0 } else { 8 },
            blur_passes: if draft.pixel_art { 0 } else { 3 },
            wallpaper_transition: None,
            screen_shader: None,
        },
        fetch,
        default_pet,
        default_cursor: None,
        widgets: None,
    };
    manifest.validate()?;

    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(aether_protocol::ProtocolError::from)?;
    let palette_bytes = serde_json::to_vec_pretty(&palette.material)
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    write_atomic(&theme_dir.join("manifest.json"), &manifest_bytes)?;
    write_atomic(&theme_dir.join("palette_m3.json"), &palette_bytes)?;

    let audit = audit_theme_directory(&theme_dir)?;
    Ok(StudioActionReportPayload {
        ok: true,
        theme_id: theme_id.as_str().to_owned(),
        output_path: Some(theme_dir.to_string_lossy().into_owned()),
        sha256_path: None,
        sha256_hex: None,
        file_count: audit.file_count as u32,
        unpacked_bytes: audit.total_bytes,
        error: None,
    })
}

pub fn export_studio_draft_package(
    draft: &StudioThemeDraft,
    generated_root: &Path,
    out_dir: &Path,
) -> Result<StudioActionReportPayload, CoreError> {
    let saved = save_studio_draft_theme(draft, generated_root)?;
    let theme_dir = generated_root.join(&saved.theme_id);
    let report = pack_audited_theme_directory(&theme_dir, out_dir)?;
    Ok(StudioActionReportPayload {
        ok: true,
        theme_id: report.theme_id,
        output_path: Some(report.archive_path.to_string_lossy().into_owned()),
        sha256_path: Some(report.sha256_path.to_string_lossy().into_owned()),
        sha256_hex: Some(report.sha256_hex),
        file_count: report.file_count as u32,
        unpacked_bytes: report.unpacked_bytes,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    fn encode_solid_png(r: u8, g: u8, b: u8) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut buf = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut buf, 16, 16);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header()?;
            let pixels = [r, g, b].repeat(16 * 16);
            writer.write_image_data(&pixels)?;
        }
        Ok(buf)
    }

    #[test]
    fn extract_wallpaper_candidates_guarantees_apca_75_across_modes()
    -> Result<(), Box<dyn std::error::Error>> {
        for (rgb, mode_req) in [
            ((34, 88, 128), ChameleonModeRequest::Dark),
            ((232, 224, 210), ChameleonModeRequest::Light),
            ((128, 128, 128), ChameleonModeRequest::Auto),
        ] {
            let png_bytes = encode_solid_png(rgb.0, rgb.1, rgb.2)?;
            let (_mode, candidates) = extract_wallpaper_candidates(&png_bytes, mode_req)?;
            assert_eq!(candidates.len(), 3);
            for cand in &candidates {
                assert!(cand.apca_lc >= MIN_APCA_BASE_TEXT);
            }
        }
        Ok(())
    }

    #[test]
    fn generate_and_pack_theme_emits_verified_sha256_and_rejects_violations()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let img_path = tmp.path().join("forest.png");
        fs::write(&img_path, encode_solid_png(48, 112, 76)?)?;

        let generated_root = tmp.path().join("generated");
        let generated = generate_theme_from_wallpaper(&WallpaperThemeRequest {
            image_path: img_path,
            theme_id: ThemeId::new("custom-forest")?,
            name: "Custom Forest".to_owned(),
            mode: ChameleonModeRequest::Dark,
            variant: ThemeVariant::Vibrant,
            mascot_theme: Some(ThemeId::new("evergreen")?),
            panel_transition: Some(PanelTransitionPreset::InkWipe),
            surface_grain: Some(SurfaceGrainPreset::PaperFiber),
            output_root: generated_root,
        })?;
        assert!(generated.apca_lc >= MIN_APCA_BASE_TEXT);
        assert_eq!(
            generated.manifest.panel_transition,
            Some(PanelTransitionPreset::InkWipe)
        );
        assert_eq!(
            generated.manifest.surface_grain,
            Some(SurfaceGrainPreset::PaperFiber)
        );
        assert!(generated.manifest.default_pet.is_some());

        let out_dir = tmp.path().join("packed");
        let report = pack_audited_theme_directory(&generated.theme_dir, &out_dir)?;
        assert!(report.archive_path.is_file());
        assert!(report.sha256_path.is_file());
        let archive_bytes = fs::read(&report.archive_path)?;
        assert_eq!(sha256_hex(&archive_bytes), report.sha256_hex);
        let sidecar = fs::read_to_string(&report.sha256_path)?;
        assert!(sidecar.starts_with(&report.sha256_hex));

        let bad_link = generated.theme_dir.join("evil.txt");
        symlink(generated.theme_dir.join("manifest.json"), &bad_link)?;
        assert!(pack_audited_theme_directory(&generated.theme_dir, &out_dir).is_err());
        fs::remove_file(&bad_link)?;

        let spam_dir = generated.theme_dir.join("spam");
        fs::create_dir_all(&spam_dir)?;
        for idx in 0..52 {
            fs::write(spam_dir.join(format!("f{idx}.txt")), b"x")?;
        }
        assert!(pack_audited_theme_directory(&generated.theme_dir, &out_dir).is_err());
        Ok(())
    }

    #[test]
    fn auto_fix_apca_lifts_low_contrast_pastel_and_neon_pairs()
    -> Result<(), Box<dyn std::error::Error>> {
        let cases = [
            ("#f5f0e8", "#dcd6cc", "#ffd6e0"),
            ("#161820", "#2f3240", "#3a4052"),
        ];
        for (bg, fg, accent) in cases {
            let fixed = auto_fix_apca_contrast(
                &HexColor::new(bg)?,
                &HexColor::new(fg)?,
                &HexColor::new(accent)?,
                75.0,
            )?;
            assert!(fixed.apca_passed, "expected APCA pass for {bg}/{fg}");
            assert!(fixed.apca_lc >= 75.0, "lc too low: {}", fixed.apca_lc);
        }
        Ok(())
    }

    #[test]
    fn extract_wallpaper_palettes_detects_dark_and_light_modes()
    -> Result<(), Box<dyn std::error::Error>> {
        let dark_pixels = vec![[18_u8, 22, 34]; 16];
        let (dark_mode, dark_cands) =
            extract_wallpaper_palettes(&dark_pixels, 4, 4, ChameleonModeRequest::Auto)?;
        assert_eq!(dark_mode, ThemeMode::Dark);
        assert!(
            dark_cands
                .iter()
                .all(|c| c.apca_passed && c.apca_lc >= 75.0)
        );

        let light_pixels = vec![[238_u8, 234, 224]; 16];
        let (light_mode, light_cands) =
            extract_wallpaper_palettes(&light_pixels, 4, 4, ChameleonModeRequest::Auto)?;
        assert_eq!(light_mode, ThemeMode::Light);
        assert!(
            light_cands
                .iter()
                .all(|c| c.apca_passed && c.apca_lc >= 75.0)
        );
        Ok(())
    }

    #[test]
    fn extract_wallpaper_palettes_produces_three_divergent_variants()
    -> Result<(), Box<dyn std::error::Error>> {
        let pixels = vec![[54_u8, 128, 96]; 16];
        let (_mode, [balanced, vibrant, soft]) =
            extract_wallpaper_palettes(&pixels, 4, 4, ChameleonModeRequest::Dark)?;
        assert_eq!(balanced.variant, ThemeVariant::Balanced);
        assert_eq!(vibrant.variant, ThemeVariant::Vibrant);
        assert_eq!(soft.variant, ThemeVariant::Soft);
        assert_ne!(balanced.primary_hex, vibrant.primary_hex);
        assert_ne!(vibrant.primary_hex, soft.primary_hex);
        Ok(())
    }

    #[test]
    fn slugify_theme_id_folds_accents_and_sanitizes_injection()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(slugify_theme_id("Bosque Neón")?.as_str(), "bosque-neon");
        assert_eq!(
            slugify_theme_id("  Café  &  Piña!!  ")?.as_str(),
            "cafe-pina"
        );
        assert_eq!(slugify_theme_id("../evil;rm -rf /")?.as_str(), "evil-rm-rf");
        assert_eq!(slugify_theme_id("!!!")?.as_str(), "custom-studio-theme");
        Ok(())
    }

    #[test]
    fn extract_wallpaper_palettes_is_byte_deterministic() -> Result<(), Box<dyn std::error::Error>>
    {
        let pixels: Vec<[u8; 3]> = (0..16_u8)
            .map(|i| {
                [
                    40_u8.saturating_add(i * 6),
                    92,
                    130_u8.saturating_sub(i * 3),
                ]
            })
            .collect();
        let first = extract_wallpaper_palettes(&pixels, 4, 4, ChameleonModeRequest::Auto)?;
        let second = extract_wallpaper_palettes(&pixels, 4, 4, ChameleonModeRequest::Auto)?;
        assert_eq!(
            serde_json::to_string(&first)?,
            serde_json::to_string(&second)?
        );
        Ok(())
    }

    #[test]
    fn build_generated_manifest_v2_conforms_to_schema_v2() -> Result<(), Box<dyn std::error::Error>>
    {
        let pixels = vec![[48_u8, 112, 76]; 16];
        let (mode, [balanced, _, _]) =
            extract_wallpaper_palettes(&pixels, 4, 4, ChameleonModeRequest::Dark)?;
        let manifest = build_generated_manifest_v2(&GeneratedManifestV2Input {
            theme_id: slugify_theme_id("Bosque Neón")?,
            name: "Bosque Neón".to_owned(),
            mode,
            candidate: balanced,
            wallpaper_rel: SafeRelativePath::new("wallpapers/main.png")?,
            panel_transition: Some(PanelTransitionPreset::InkWipe),
            surface_grain: Some(SurfaceGrainPreset::PaperFiber),
            mascot_theme: Some(ThemeId::new("evergreen")?),
        })?;
        assert_eq!(manifest.schema_version, MANIFEST_SCHEMA_VERSION);
        assert_eq!(manifest.id.as_str(), "bosque-neon");
        assert_eq!(
            manifest.panel_transition,
            Some(PanelTransitionPreset::InkWipe)
        );
        assert_eq!(manifest.surface_grain, Some(SurfaceGrainPreset::PaperFiber));
        assert!(manifest.default_pet.is_some());
        Ok(())
    }
}
