use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use aether_protocol::{
    ColorStrategy, EffectsConfig, GeometryConfig, MANIFEST_SCHEMA_VERSION, PaletteHarmony,
    PaletteOverrides, PhysicsConfig, RenderingStyle, SafeRelativePath, ThemeId, ThemeManifest,
    ThemeMode,
};
use serde::{Deserialize, Serialize};

use crate::color::{
    ApcaContrast, COLOR_SAMPLE_SIDE, OklchColor, RgbColor, ThemePalette,
    derive_palette_with_overrides, quantize_dominant_oklch,
};
use crate::error::CoreError;
use crate::media::{Dimensions, resize_rgb_simd, select_decoder};
use crate::storage::write_atomic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChameleonModeRequest {
    Auto,
    Dark,
    Light,
}

#[derive(Debug, Clone)]
pub struct ChameleonRequest {
    pub image_path: PathBuf,
    pub theme_id: ThemeId,
    pub name: String,
    pub mode: ChameleonModeRequest,
    pub harmony: PaletteHarmony,
    pub output_themes_dir: PathBuf,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChameleonApcaMetrics {
    pub base_text_lc: f64,
    pub min_syntax_lc: f64,
    pub passes: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChameleonResult {
    pub theme_id: String,
    pub theme_dir: PathBuf,
    pub wallpaper_rel: String,
    pub mode: ThemeMode,
    pub harmony: PaletteHarmony,
    pub seed_oklch: OklchColor,
    pub seed_hex: String,
    pub palette: ThemePalette,
    pub apca: ChameleonApcaMetrics,
    pub manifest: ThemeManifest,
    pub elapsed_ms: f64,
    pub wrote_files: bool,
}

pub fn generate_chameleon_theme(request: &ChameleonRequest) -> Result<ChameleonResult, CoreError> {
    let start = Instant::now();
    let image_bytes = fs::read(&request.image_path).map_err(|source| CoreError::Io {
        path: request.image_path.clone(),
        source,
    })?;

    let decoder = select_decoder(&image_bytes)?;
    let backdrop = RgbColor::new(18, 22, 24);
    let decoded = decoder.decode_rgb(&image_bytes, backdrop)?;
    let sample_dims = Dimensions::new(COLOR_SAMPLE_SIDE, COLOR_SAMPLE_SIDE)?;
    let sample = resize_rgb_simd(&decoded, sample_dims)?;

    let seed = quantize_dominant_oklch(&sample);
    let effective_mode = match request.mode {
        ChameleonModeRequest::Dark => ThemeMode::Dark,
        ChameleonModeRequest::Light => ThemeMode::Light,
        ChameleonModeRequest::Auto => detect_mode_from_sample(&sample),
    };

    let seed_hex = RgbColor::from_oklch(seed).to_hex_color()?;
    let overrides = PaletteOverrides {
        seed: Some(seed_hex.clone()),
        primary: None,
        secondary: None,
        tertiary: None,
        surface: None,
        accents: None,
        harmony: request.harmony,
    };
    let palette = derive_palette_with_overrides(seed, effective_mode, Some(&overrides))?;
    let apca = evaluate_palette_apca(&palette)?;

    let ext = normalize_image_ext(&request.image_path, decoder.format_name());
    let wallpaper_rel_str = format!("wallpapers/chameleon_cover.{ext}");
    let manifest = build_chameleon_manifest(
        request,
        effective_mode,
        &seed_hex,
        &palette,
        &wallpaper_rel_str,
    )?;

    let theme_dir = request.output_themes_dir.join(request.theme_id.as_str());
    let wrote_files = if request.dry_run {
        false
    } else {
        write_chameleon_bundle(
            &theme_dir,
            &wallpaper_rel_str,
            &image_bytes,
            &manifest,
            &palette,
        )?;
        true
    };

    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    Ok(ChameleonResult {
        theme_id: request.theme_id.as_str().to_owned(),
        theme_dir,
        wallpaper_rel: wallpaper_rel_str,
        mode: effective_mode,
        harmony: request.harmony,
        seed_oklch: seed,
        seed_hex: seed_hex.as_str().to_owned(),
        palette,
        apca,
        manifest,
        elapsed_ms,
        wrote_files,
    })
}

fn build_chameleon_manifest(
    request: &ChameleonRequest,
    mode: ThemeMode,
    seed_hex: &aether_protocol::HexColor,
    palette: &ThemePalette,
    wallpaper_rel_str: &str,
) -> Result<ThemeManifest, CoreError> {
    let wallpaper_rel = SafeRelativePath::new(wallpaper_rel_str)?;
    let final_overrides = PaletteOverrides {
        seed: Some(seed_hex.clone()),
        primary: Some(palette.material.primary.clone()),
        secondary: Some(palette.material.secondary.clone()),
        tertiary: Some(palette.material.tertiary.clone()),
        surface: Some(palette.material.surface.clone()),
        accents: None,
        harmony: request.harmony,
    };

    let manifest = ThemeManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        id: request.theme_id.clone(),
        name: request.name.clone(),
        author: "AetherChameleon".to_owned(),
        version: "1.0.0".to_owned(),
        mode,
        rendering_style: RenderingStyle::Standard,
        panel_transition: None,
        surface_grain: None,
        surface_grain_opacity: None,
        bar_material: None,
        bar_material_intensity: None,
        bar_surface: None,
        color_strategy: ColorStrategy::OklchApca,
        default_wallpaper: wallpaper_rel,
        dynamic_wallpapers: None,
        palette_overrides: Some(final_overrides),
        geometry: GeometryConfig {
            rounding: 16,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 12,
        },
        physics: PhysicsConfig {
            bezier: [0.05, 0.9, 0.1, 1.05],
            duration_ms: 350,
        },
        effects: EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        },
        fetch: None,
        default_pet: None,
        default_cursor: None,
        widgets: None,
    };
    manifest.validate()?;
    Ok(manifest)
}

pub fn derive_chameleon_theme_id(image_path: &Path) -> Result<ThemeId, CoreError> {
    let stem = image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("wallpaper");
    let mut slug = String::from("chameleon-");
    let mut last_dash = true;
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            slug.push('-');
            last_dash = true;
        }
        if slug.len() >= 40 {
            break;
        }
    }
    let trimmed = slug.trim_end_matches('-');
    let candidate = if trimmed.len() <= "chameleon-".len() {
        "chameleon-custom"
    } else {
        trimmed
    };
    Ok(ThemeId::new(candidate)?)
}

pub fn humanize_theme_name(theme_id: &ThemeId) -> String {
    theme_id
        .as_str()
        .split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut word = String::new();
                    word.push(first.to_ascii_uppercase());
                    word.push_str(chars.as_str());
                    word
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn write_chameleon_bundle(
    theme_dir: &Path,
    wallpaper_rel: &str,
    image_bytes: &[u8],
    manifest: &ThemeManifest,
    palette: &ThemePalette,
) -> Result<(), CoreError> {
    let manifest_bytes =
        serde_json::to_vec_pretty(manifest).map_err(aether_protocol::ProtocolError::from)?;
    let m3_bytes = serde_json::to_vec_pretty(&palette.material)
        .map_err(|err| CoreError::EncodeFailed(format!("serialize Material 3 palette: {err}")))?;

    write_atomic(&theme_dir.join("manifest.json"), &manifest_bytes)?;
    write_atomic(&theme_dir.join(wallpaper_rel), image_bytes)?;
    write_atomic(&theme_dir.join("palette_m3.json"), &m3_bytes)?;
    Ok(())
}

fn detect_mode_from_sample(sample: &crate::media::RgbImage) -> ThemeMode {
    let pixels = sample.pixels();
    if pixels.len() < 3 {
        return ThemeMode::Dark;
    }
    let mut sum_l = 0.0f64;
    let mut count = 0usize;
    for chunk in pixels.chunks_exact(3) {
        let rgb = RgbColor::new(chunk[0], chunk[1], chunk[2]);
        sum_l += rgb.to_oklch().lightness;
        count = count.saturating_add(1);
    }
    if count == 0 {
        return ThemeMode::Dark;
    }
    let mean_l = sum_l / count as f64;
    if mean_l >= 0.62 {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    }
}

fn normalize_image_ext(path: &Path, format_name: &'static str) -> &'static str {
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        return match ext.to_ascii_lowercase().as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpg",
            "webp" => "webp",
            "gif" => "gif",
            _ => default_ext_for_format(format_name),
        };
    }
    default_ext_for_format(format_name)
}

fn default_ext_for_format(format_name: &'static str) -> &'static str {
    match format_name {
        "jpeg" => "jpg",
        "webp" => "webp",
        "gif" => "gif",
        _ => "png",
    }
}

fn evaluate_palette_apca(palette: &ThemePalette) -> Result<ChameleonApcaMetrics, CoreError> {
    let bg = parse_hex_rgb(palette.syntax.background.as_str())?;
    let fg = parse_hex_rgb(palette.syntax.foreground.as_str())?;
    let base_lc = ApcaContrast::calculate(fg, bg).abs_lc();

    let tokens = [
        &palette.syntax.keyword,
        &palette.syntax.function,
        &palette.syntax.string,
        &palette.syntax.constant,
        &palette.syntax.comment,
        &palette.syntax.type_name,
    ];
    let mut min_syntax_lc = f64::INFINITY;
    for token in tokens {
        let rgb = parse_hex_rgb(token.as_str())?;
        min_syntax_lc = min_syntax_lc.min(ApcaContrast::calculate(rgb, bg).abs_lc());
    }

    let passes = base_lc >= crate::color::MIN_APCA_BASE_TEXT
        && min_syntax_lc >= crate::color::MIN_APCA_SYNTAX_TOKEN;
    Ok(ChameleonApcaMetrics {
        base_text_lc: base_lc,
        min_syntax_lc,
        passes,
    })
}

fn parse_hex_rgb(raw: &str) -> Result<RgbColor, CoreError> {
    let digits = raw.trim_start_matches('#');
    if digits.len() != 6 {
        return Err(aether_protocol::ProtocolError::InvalidHexColor(raw.to_owned()).into());
    }
    let red = u8::from_str_radix(&digits[0..2], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(raw.to_owned()))?;
    let green = u8::from_str_radix(&digits[2..4], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(raw.to_owned()))?;
    let blue = u8::from_str_radix(&digits[4..6], 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(raw.to_owned()))?;
    Ok(RgbColor::new(red, green, blue))
}
