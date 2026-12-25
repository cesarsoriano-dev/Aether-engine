use aether_protocol::{
    ACCENT_SLOT_COUNT, AccentMode, AudioPlaybackState, GameModeState, HexColor,
    MAX_PALETTE_ACCENTS, PaletteHarmony, PaletteOverrides, ThemeMode,
};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::media::{Dimensions, RgbImage, resize_rgb_simd};

pub const COLOR_SAMPLE_SIDE: u32 = 128;

pub const MIN_APCA_BASE_TEXT: f64 = 75.0;

pub const MIN_APCA_SYNTAX_TOKEN: f64 = 60.0;

pub const MIN_APCA_HIGH_CONTRAST: f64 = 90.0;

pub const FONT_SCALE_MIN_PERCENT: u16 = 90;

pub const FONT_SCALE_DEFAULT_PERCENT: u16 = 100;

pub const FONT_SCALE_MAX_PERCENT: u16 = 140;

pub const MIN_MULTI_ACCENTS: usize = 2;

const DARK_SURFACE_LIGHTNESS: f64 = 0.17;
const DARK_CONTAINER_LIGHTNESS: f64 = 0.22;
const LIGHT_SURFACE_LIGHTNESS: f64 = 0.97;
const LIGHT_CONTAINER_LIGHTNESS: f64 = 0.92;
const SURFACE_CHROMA_CAP: f64 = 0.015;
const OUTLINE_CHROMA_CAP: f64 = 0.03;
const ACCENT_CHROMA_MIN: f64 = 0.09;
const ACCENT_CHROMA_MAX: f64 = 0.16;
const SYNTAX_CHROMA_TARGET: f64 = 0.13;
const BINARY_SEARCH_ITERATIONS: usize = 20;

const APCA_SRGB_EXP: f64 = 2.4;
const APCA_COEFF_R: f64 = 0.212_672_9;
const APCA_COEFF_G: f64 = 0.715_152_2;
const APCA_COEFF_B: f64 = 0.072_175_0;
const APCA_BLK_THRS: f64 = 0.022;
const APCA_BLK_CLMP: f64 = 1.414;
const APCA_DELTA_Y_MIN: f64 = 0.0005;
const APCA_NORM_BG: f64 = 0.56;
const APCA_NORM_TXT: f64 = 0.57;
const APCA_REV_BG: f64 = 0.65;
const APCA_REV_TXT: f64 = 0.62;
const APCA_SCALE_BOW: f64 = 1.14;
const APCA_SCALE_WOB: f64 = 1.14;
const APCA_LO_CLIP: f64 = 0.1;
const APCA_LO_OFFSET: f64 = 0.027;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl RgbColor {
    #[must_use]
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    pub fn to_hex_color(self) -> Result<HexColor, CoreError> {
        let formatted = format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue);
        Ok(HexColor::new(formatted)?)
    }

    #[must_use]
    pub fn to_oklch(self) -> OklchColor {
        let r = srgb_channel_to_linear(self.red);
        let g = srgb_channel_to_linear(self.green);
        let b = srgb_channel_to_linear(self.blue);

        let l_cone = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
        let m_cone = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let s_cone = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();

        let lightness =
            0.210_454_255_3 * l_cone + 0.793_617_785_0 * m_cone - 0.004_072_046_8 * s_cone;
        let a_axis = 1.977_998_495_1 * l_cone - 2.428_592_205_0 * m_cone + 0.450_593_709_9 * s_cone;
        let b_axis = 0.025_904_037_1 * l_cone + 0.782_771_766_2 * m_cone - 0.808_675_766_0 * s_cone;

        let chroma = a_axis.hypot(b_axis);
        let hue_degrees = b_axis.atan2(a_axis).to_degrees().rem_euclid(360.0);

        OklchColor::new(lightness, chroma, hue_degrees)
    }

    #[must_use]
    pub fn from_oklch(color: OklchColor) -> Self {
        let hue_rad = color.hue_degrees.to_radians();
        let a_axis = color.chroma * hue_rad.cos();
        let b_axis = color.chroma * hue_rad.sin();

        let l_root = color.lightness + 0.396_337_777_4 * a_axis + 0.215_803_757_3 * b_axis;
        let m_root = color.lightness - 0.105_561_345_8 * a_axis - 0.063_854_172_8 * b_axis;
        let s_root = color.lightness - 0.089_484_177_5 * a_axis - 1.291_485_548_0 * b_axis;

        let l_cone = l_root * l_root * l_root;
        let m_cone = m_root * m_root * m_root;
        let s_cone = s_root * s_root * s_root;

        let r_lin = 4.076_741_662_1 * l_cone - 3.307_711_591_3 * m_cone + 0.230_969_929_2 * s_cone;
        let g_lin = -1.268_438_004_6 * l_cone + 2.609_757_401_1 * m_cone - 0.341_319_396_5 * s_cone;
        let b_lin = -0.004_196_086_3 * l_cone - 0.703_418_614_7 * m_cone + 1.707_614_701_0 * s_cone;

        Self {
            red: linear_channel_to_srgb(r_lin),
            green: linear_channel_to_srgb(g_lin),
            blue: linear_channel_to_srgb(b_lin),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OklchColor {
    pub lightness: f64,
    pub chroma: f64,
    pub hue_degrees: f64,
}

impl OklchColor {
    #[must_use]
    pub fn new(lightness: f64, chroma: f64, hue_degrees: f64) -> Self {
        Self {
            lightness: lightness.clamp(0.0, 1.0),
            chroma: chroma.max(0.0),
            hue_degrees: hue_degrees.rem_euclid(360.0),
        }
    }

    #[must_use]
    pub fn with_hue_shift(self, delta_degrees: f64) -> Self {
        Self::new(
            self.lightness,
            self.chroma,
            self.hue_degrees + delta_degrees,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct ApcaContrast(f64);

impl ApcaContrast {
    #[must_use]
    pub fn calculate(text: RgbColor, background: RgbColor) -> Self {
        let y_txt = soft_clamp_luminance(apca_luminance(text));
        let y_bg = soft_clamp_luminance(apca_luminance(background));

        if (y_bg - y_txt).abs() < APCA_DELTA_Y_MIN {
            return Self(0.0);
        }

        let raw_contrast = if y_bg > y_txt {
            let sapc = (y_bg.powf(APCA_NORM_BG) - y_txt.powf(APCA_NORM_TXT)) * APCA_SCALE_BOW;
            if sapc < APCA_LO_CLIP {
                0.0
            } else {
                (sapc - APCA_LO_OFFSET) * 100.0
            }
        } else {
            let sapc = (y_bg.powf(APCA_REV_BG) - y_txt.powf(APCA_REV_TXT)) * APCA_SCALE_WOB;
            if sapc > -APCA_LO_CLIP {
                0.0
            } else {
                (sapc + APCA_LO_OFFSET) * 100.0
            }
        };

        Self(raw_contrast)
    }

    #[must_use]
    pub const fn lc(self) -> f64 {
        self.0
    }

    #[must_use]
    pub fn abs_lc(self) -> f64 {
        self.0.abs()
    }

    #[must_use]
    pub fn meets_base_text_threshold(self) -> bool {
        self.abs_lc() >= MIN_APCA_BASE_TEXT
    }

    #[must_use]
    pub fn meets_syntax_threshold(self) -> bool {
        self.abs_lc() >= MIN_APCA_SYNTAX_TOKEN
    }

    #[must_use]
    pub fn meets_high_contrast_threshold(self) -> bool {
        self.abs_lc() >= MIN_APCA_HIGH_CONTRAST
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorVisionProfile {
    #[default]
    Normal,
    Deuteranopia,
    Protanopia,
    Tritanopia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisualAccessibilityProfile {
    #[serde(default)]
    pub color_vision: ColorVisionProfile,
    #[serde(default)]
    pub high_contrast: bool,
    #[serde(default = "default_font_scale_percent")]
    pub font_scale_percent: u16,
}

const fn default_font_scale_percent() -> u16 {
    FONT_SCALE_DEFAULT_PERCENT
}

impl Default for VisualAccessibilityProfile {
    fn default() -> Self {
        Self {
            color_vision: ColorVisionProfile::Normal,
            high_contrast: false,
            font_scale_percent: FONT_SCALE_DEFAULT_PERCENT,
        }
    }
}

impl VisualAccessibilityProfile {
    #[must_use]
    pub const fn new(
        color_vision: ColorVisionProfile,
        high_contrast: bool,
        font_scale_percent: u16,
    ) -> Self {
        Self {
            color_vision,
            high_contrast,
            font_scale_percent: clamp_font_scale_percent(font_scale_percent),
        }
    }

    #[must_use]
    pub const fn clamped_font_scale_percent(self) -> u16 {
        clamp_font_scale_percent(self.font_scale_percent)
    }

    #[must_use]
    pub fn font_scale_factor(self) -> f64 {
        f64::from(self.clamped_font_scale_percent()) / 100.0
    }

    #[must_use]
    pub fn scale_font_px(self, base_px: f64) -> f64 {
        (base_px.max(1.0) * self.font_scale_factor()).max(1.0)
    }
}

#[must_use]
pub const fn clamp_font_scale_percent(percent: u16) -> u16 {
    if percent < FONT_SCALE_MIN_PERCENT {
        FONT_SCALE_MIN_PERCENT
    } else if percent > FONT_SCALE_MAX_PERCENT {
        FONT_SCALE_MAX_PERCENT
    } else {
        percent
    }
}

#[must_use]
pub fn simulate_color_vision(rgb: RgbColor, profile: ColorVisionProfile) -> RgbColor {
    if matches!(profile, ColorVisionProfile::Normal) {
        return rgb;
    }
    let r = srgb_channel_to_linear(rgb.red);
    let g = srgb_channel_to_linear(rgb.green);
    let b = srgb_channel_to_linear(rgb.blue);
    let (sr, sg, sb) = apply_cvd_linear_matrix(r, g, b, profile);
    RgbColor::new(
        linear_channel_to_srgb(sr),
        linear_channel_to_srgb(sg),
        linear_channel_to_srgb(sb),
    )
}

#[must_use]
pub fn daltonize_color(rgb: RgbColor, profile: ColorVisionProfile) -> RgbColor {
    if matches!(profile, ColorVisionProfile::Normal) {
        return rgb;
    }
    let r = srgb_channel_to_linear(rgb.red);
    let g = srgb_channel_to_linear(rgb.green);
    let b = srgb_channel_to_linear(rgb.blue);
    let (sr, sg, sb) = apply_cvd_linear_matrix(r, g, b, profile);
    let err_r = r - sr;
    let err_g = g - sg;
    let err_b = b - sb;

    let (cr, cg, cb) = match profile {
        ColorVisionProfile::Normal => (r, g, b),
        ColorVisionProfile::Protanopia => (r, g + 0.7 * err_r, b + 0.7 * err_r + 0.7 * err_g),
        ColorVisionProfile::Deuteranopia => (r + 0.7 * err_g, g, b + 0.7 * err_r + 0.7 * err_g),
        ColorVisionProfile::Tritanopia => (r + 0.7 * err_b, g - 0.7 * err_b, b),
    };

    RgbColor::new(
        linear_channel_to_srgb(cr),
        linear_channel_to_srgb(cg),
        linear_channel_to_srgb(cb),
    )
}

fn apply_cvd_linear_matrix(r: f64, g: f64, b: f64, profile: ColorVisionProfile) -> (f64, f64, f64) {
    match profile {
        ColorVisionProfile::Normal => (r, g, b),
        ColorVisionProfile::Protanopia => (
            0.152_286 * r + 1.052_583 * g - 0.204_868 * b,
            0.114_503 * r + 0.786_281 * g + 0.099_216 * b,
            -0.003_882 * r - 0.048_116 * g + 1.051_998 * b,
        ),
        ColorVisionProfile::Deuteranopia => (
            0.367_322 * r + 0.860_646 * g - 0.227_968 * b,
            0.280_085 * r + 0.672_501 * g + 0.047_413 * b,
            -0.011_820 * r + 0.042_940 * g + 0.968_881 * b,
        ),
        ColorVisionProfile::Tritanopia => (
            1.255_528 * r - 0.076_749 * g - 0.178_779 * b,
            -0.078_411 * r + 0.930_809 * g + 0.147_602 * b,
            0.004_733 * r + 0.691_367 * g + 0.303_900 * b,
        ),
    }
}

struct AccessibleTransformCtx {
    seed: OklchColor,
    surface: RgbColor,
    min_lc: f64,
    mode: ThemeMode,
    vision: ColorVisionProfile,
}

pub fn apply_visual_accessibility(
    palette: &ThemePalette,
    mode: ThemeMode,
    profile: VisualAccessibilityProfile,
) -> Result<ThemePalette, CoreError> {
    if matches!(profile.color_vision, ColorVisionProfile::Normal) && !profile.high_contrast {
        return Ok(palette.clone());
    }

    let (surface_rgb, container_rgb) =
        resolve_accessible_surfaces(palette, mode, profile.high_contrast);
    let text_min_lc = if profile.high_contrast {
        MIN_APCA_HIGH_CONTRAST
    } else {
        MIN_APCA_BASE_TEXT
    };
    let token_min_lc = if profile.high_contrast {
        MIN_APCA_HIGH_CONTRAST
    } else {
        MIN_APCA_SYNTAX_TOKEN
    };

    let ctx = AccessibleTransformCtx {
        seed: palette.seed,
        surface: surface_rgb,
        min_lc: token_min_lc,
        mode,
        vision: profile.color_vision,
    };

    let on_surface_seed = parse_hex_rgb(&palette.material.on_surface).map_or_else(
        || OklchColor::new(0.92, 0.01, palette.seed.hue_degrees),
        RgbColor::to_oklch,
    );
    let on_surface_rgb = ensure_apca_contrast(on_surface_seed, surface_rgb, text_min_lc, mode);
    let material = build_accessible_material(
        &palette.material,
        &ctx,
        container_rgb,
        on_surface_rgb,
        profile.high_contrast,
    )?;
    let syntax = transform_accessible_syntax(&palette.syntax, &ctx, on_surface_rgb)?;

    Ok(ThemePalette {
        seed: palette.seed,
        material,
        syntax,
    })
}

fn resolve_accessible_surfaces(
    palette: &ThemePalette,
    mode: ThemeMode,
    high_contrast: bool,
) -> (RgbColor, RgbColor) {
    if high_contrast {
        return match mode {
            ThemeMode::Dark => (RgbColor::new(6, 7, 10), RgbColor::new(16, 18, 24)),
            ThemeMode::Light => (RgbColor::new(253, 253, 255), RgbColor::new(238, 240, 246)),
        };
    }
    let surface = parse_hex_rgb(&palette.material.surface)
        .unwrap_or_else(|| build_surface_rgb(palette.seed, mode));
    let container = parse_hex_rgb(&palette.material.surface_container)
        .unwrap_or_else(|| build_container_rgb(palette.seed, mode));
    (surface, container)
}

fn build_accessible_material(
    base: &MaterialTokens,
    ctx: &AccessibleTransformCtx,
    container_rgb: RgbColor,
    on_surface_rgb: RgbColor,
    high_contrast: bool,
) -> Result<MaterialTokens, CoreError> {
    let primary_rgb = transform_accessible_token(&base.primary, ctx);
    let secondary_rgb = transform_accessible_token(&base.secondary, ctx);
    let tertiary_rgb = transform_accessible_token(&base.tertiary, ctx);
    let on_primary_mode = match ctx.mode {
        ThemeMode::Dark => ThemeMode::Light,
        ThemeMode::Light => ThemeMode::Dark,
    };
    let on_primary_seed = parse_hex_rgb(&base.on_primary).map_or_else(
        || OklchColor::new(0.15, 0.01, ctx.seed.hue_degrees),
        RgbColor::to_oklch,
    );
    let on_primary_rgb =
        ensure_apca_contrast(on_primary_seed, primary_rgb, ctx.min_lc, on_primary_mode);
    let outline_rgb = if high_contrast {
        let outline_seed = parse_hex_rgb(&base.outline).map_or_else(
            || OklchColor::new(0.60, 0.02, ctx.seed.hue_degrees),
            RgbColor::to_oklch,
        );
        ensure_apca_contrast(outline_seed, ctx.surface, MIN_APCA_SYNTAX_TOKEN, ctx.mode)
    } else {
        parse_hex_rgb(&base.outline).unwrap_or_else(|| {
            RgbColor::from_oklch(OklchColor::new(0.50, 0.02, ctx.seed.hue_degrees))
        })
    };

    Ok(MaterialTokens {
        primary: primary_rgb.to_hex_color()?,
        on_primary: on_primary_rgb.to_hex_color()?,
        secondary: secondary_rgb.to_hex_color()?,
        tertiary: tertiary_rgb.to_hex_color()?,
        surface: ctx.surface.to_hex_color()?,
        surface_container: container_rgb.to_hex_color()?,
        on_surface: on_surface_rgb.to_hex_color()?,
        outline: outline_rgb.to_hex_color()?,
        accents: transform_accessible_hex_list(&base.accents, ctx)?,
        accent_slots: transform_accessible_hex_list(&base.accent_slots, ctx)?,
        accent_text_slots: transform_accessible_hex_list(&base.accent_text_slots, ctx)?,
        accent_count: base.accent_count,
        accent_mode: base.accent_mode,
    })
}

fn transform_accessible_token(hex: &HexColor, ctx: &AccessibleTransformCtx) -> RgbColor {
    let raw = parse_hex_rgb(hex).unwrap_or_else(|| RgbColor::from_oklch(ctx.seed));
    let adapted = daltonize_color(raw, ctx.vision);
    if ApcaContrast::calculate(adapted, ctx.surface).abs_lc() >= ctx.min_lc {
        adapted
    } else {
        ensure_apca_contrast(adapted.to_oklch(), ctx.surface, ctx.min_lc, ctx.mode)
    }
}

fn transform_accessible_hex_list(
    list: &[HexColor],
    ctx: &AccessibleTransformCtx,
) -> Result<Vec<HexColor>, CoreError> {
    let mut out = Vec::with_capacity(list.len());
    for hex in list {
        out.push(transform_accessible_token(hex, ctx).to_hex_color()?);
    }
    Ok(out)
}

fn transform_accessible_syntax(
    syntax: &SyntaxPalette,
    ctx: &AccessibleTransformCtx,
    on_surface_rgb: RgbColor,
) -> Result<SyntaxPalette, CoreError> {
    let adapt = |hex: &HexColor| -> Result<HexColor, CoreError> {
        transform_accessible_token(hex, ctx).to_hex_color()
    };
    Ok(SyntaxPalette {
        background: ctx.surface.to_hex_color()?,
        foreground: on_surface_rgb.to_hex_color()?,
        keyword: adapt(&syntax.keyword)?,
        function: adapt(&syntax.function)?,
        string: adapt(&syntax.string)?,
        constant: adapt(&syntax.constant)?,
        comment: adapt(&syntax.comment)?,
        type_name: adapt(&syntax.type_name)?,
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MprisDynamicPaletteConfig {
    #[serde(default)]
    pub mpris_dynamic_palette: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MprisAlbumArtPalette {
    pub primary: HexColor,
    pub secondary: HexColor,
    pub tertiary: HexColor,
    pub on_primary: HexColor,
    pub seed: OklchColor,
}

#[must_use]
pub const fn should_apply_mpris_dynamic_palette(
    config: MprisDynamicPaletteConfig,
    playback: AudioPlaybackState,
    eco_mode: bool,
    game_mode: GameModeState,
) -> bool {
    config.mpris_dynamic_palette
        && matches!(playback, AudioPlaybackState::Playing)
        && !eco_mode
        && !matches!(game_mode, GameModeState::Active)
}

pub fn extract_mpris_album_art_palette(
    pixels_rgb: &[u8],
    surface: RgbColor,
    mode: ThemeMode,
) -> Result<MprisAlbumArtPalette, CoreError> {
    let seed_oklch = dominant_oklch_from_rgb_slice(pixels_rgb);
    derive_mpris_album_art_palette_from_oklch(seed_oklch, surface, mode)
}

pub fn derive_mpris_album_art_palette_from_seed(
    seed_rgb: RgbColor,
    surface: RgbColor,
    mode: ThemeMode,
) -> Result<MprisAlbumArtPalette, CoreError> {
    derive_mpris_album_art_palette_from_oklch(seed_rgb.to_oklch(), surface, mode)
}

fn dominant_oklch_from_rgb_slice(pixels_rgb: &[u8]) -> OklchColor {
    let mut sum_l = 0.0;
    let mut sum_c = 0.0;
    let mut sum_cos = 0.0;
    let mut sum_sin = 0.0;
    let mut total_weight = 0.0;

    for pixel in pixels_rgb.chunks_exact(3) {
        let oklch = RgbColor::new(pixel[0], pixel[1], pixel[2]).to_oklch();
        let weight = 0.05 + oklch.chroma * oklch.chroma * 12.0;
        let hue_rad = oklch.hue_degrees.to_radians();
        sum_l += oklch.lightness * weight;
        sum_c += oklch.chroma * weight;
        sum_cos += hue_rad.cos() * weight;
        sum_sin += hue_rad.sin() * weight;
        total_weight += weight;
    }

    if total_weight <= f64::EPSILON {
        return OklchColor::new(0.58, 0.12, 150.0);
    }
    OklchColor::new(
        sum_l / total_weight,
        sum_c / total_weight,
        sum_sin.atan2(sum_cos).to_degrees().rem_euclid(360.0),
    )
}

fn derive_mpris_album_art_palette_from_oklch(
    seed: OklchColor,
    surface: RgbColor,
    mode: ThemeMode,
) -> Result<MprisAlbumArtPalette, CoreError> {
    let clamped_chroma = seed.chroma.clamp(ACCENT_CHROMA_MIN, 0.18);
    let base_l = match mode {
        ThemeMode::Dark => 0.72,
        ThemeMode::Light => 0.44,
    };
    let anchor = OklchColor::new(base_l, clamped_chroma, seed.hue_degrees);
    let primary_rgb = ensure_apca_contrast(anchor, surface, MIN_APCA_SYNTAX_TOKEN, mode);
    let secondary_rgb = ensure_apca_contrast(
        anchor.with_hue_shift(32.0),
        surface,
        MIN_APCA_SYNTAX_TOKEN,
        mode,
    );
    let tertiary_rgb = ensure_apca_contrast(
        anchor.with_hue_shift(-32.0),
        surface,
        MIN_APCA_SYNTAX_TOKEN,
        mode,
    );
    let on_primary_mode = match mode {
        ThemeMode::Dark => ThemeMode::Light,
        ThemeMode::Light => ThemeMode::Dark,
    };
    let on_primary_rgb = ensure_apca_contrast(
        OklchColor::new(0.15, 0.01, seed.hue_degrees),
        primary_rgb,
        MIN_APCA_SYNTAX_TOKEN,
        on_primary_mode,
    );

    Ok(MprisAlbumArtPalette {
        primary: primary_rgb.to_hex_color()?,
        secondary: secondary_rgb.to_hex_color()?,
        tertiary: tertiary_rgb.to_hex_color()?,
        on_primary: on_primary_rgb.to_hex_color()?,
        seed: anchor,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonicAccentSlots {
    pub accents: Vec<HexColor>,
    pub accent_slots: [HexColor; ACCENT_SLOT_COUNT],
    pub accent_text_slots: [HexColor; ACCENT_SLOT_COUNT],
    pub accent_count: usize,
    pub accent_mode: AccentMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterialTokens {
    pub primary: HexColor,
    pub on_primary: HexColor,
    pub secondary: HexColor,
    pub tertiary: HexColor,
    pub surface: HexColor,
    pub surface_container: HexColor,
    pub on_surface: HexColor,
    pub outline: HexColor,
    #[serde(default)]
    pub accents: Vec<HexColor>,
    #[serde(default)]
    pub accent_slots: Vec<HexColor>,
    #[serde(default)]
    pub accent_text_slots: Vec<HexColor>,
    #[serde(default)]
    pub accent_count: usize,
    #[serde(default)]
    pub accent_mode: AccentMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntaxPalette {
    pub background: HexColor,
    pub foreground: HexColor,
    pub keyword: HexColor,
    pub function: HexColor,
    pub string: HexColor,
    pub constant: HexColor,
    pub comment: HexColor,
    pub type_name: HexColor,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemePalette {
    pub seed: OklchColor,
    pub material: MaterialTokens,
    pub syntax: SyntaxPalette,
}

pub fn extract_palette_from_rgb(
    image: &RgbImage,
    mode: ThemeMode,
) -> Result<ThemePalette, CoreError> {
    let sample_dims = Dimensions::new(COLOR_SAMPLE_SIDE, COLOR_SAMPLE_SIDE)?;
    let sample = resize_rgb_simd(image, sample_dims)?;
    let seed = quantize_dominant_oklch(&sample);
    derive_palette_from_seed(seed, mode)
}

pub fn derive_palette_from_seed(
    seed: OklchColor,
    mode: ThemeMode,
) -> Result<ThemePalette, CoreError> {
    derive_palette_with_overrides(seed, mode, None)
}

pub fn derive_palette_with_overrides(
    seed: OklchColor,
    mode: ThemeMode,
    overrides: Option<&PaletteOverrides>,
) -> Result<ThemePalette, CoreError> {
    let effective_seed = overrides
        .and_then(|ov| ov.seed.as_ref().and_then(parse_hex_rgb))
        .map_or(seed, RgbColor::to_oklch);
    let harmony = overrides.map_or(PaletteHarmony::Analogous, |ov| ov.harmony);

    let (surface_rgb, container_rgb) = build_surface_pair(
        effective_seed,
        mode,
        overrides.and_then(|ov| ov.surface.as_ref()),
    );

    let accent_chroma = effective_seed
        .chroma
        .clamp(ACCENT_CHROMA_MIN, ACCENT_CHROMA_MAX);
    let primary_candidate = OklchColor::new(0.62, accent_chroma, effective_seed.hue_degrees);
    let (primary_rgb, secondary_rgb, tertiary_rgb, explicit_raw) = resolve_primary_and_accents(
        overrides,
        primary_candidate,
        accent_chroma,
        harmony,
        surface_rgb,
        mode,
    );
    let harmonic = build_harmonic_accent_slots(&explicit_raw, surface_rgb, mode)?;

    let on_primary_mode = match mode {
        ThemeMode::Dark => ThemeMode::Light,
        ThemeMode::Light => ThemeMode::Dark,
    };
    let on_primary_rgb = ensure_apca_contrast(
        OklchColor::new(0.15, 0.01, effective_seed.hue_degrees),
        primary_rgb,
        MIN_APCA_SYNTAX_TOKEN,
        on_primary_mode,
    );

    let on_surface_rgb = ensure_apca_contrast(
        OklchColor::new(0.90, 0.012, effective_seed.hue_degrees),
        surface_rgb,
        MIN_APCA_BASE_TEXT,
        mode,
    );

    let outline_lightness = match mode {
        ThemeMode::Dark => 0.45,
        ThemeMode::Light => 0.55,
    };
    let outline_rgb = RgbColor::from_oklch(OklchColor::new(
        outline_lightness,
        effective_seed.chroma.min(OUTLINE_CHROMA_CAP),
        effective_seed.hue_degrees,
    ));

    let material = MaterialTokens {
        primary: primary_rgb.to_hex_color()?,
        on_primary: on_primary_rgb.to_hex_color()?,
        secondary: secondary_rgb.to_hex_color()?,
        tertiary: tertiary_rgb.to_hex_color()?,
        surface: surface_rgb.to_hex_color()?,
        surface_container: container_rgb.to_hex_color()?,
        on_surface: on_surface_rgb.to_hex_color()?,
        outline: outline_rgb.to_hex_color()?,
        accents: harmonic.accents,
        accent_slots: harmonic.accent_slots.to_vec(),
        accent_text_slots: harmonic.accent_text_slots.to_vec(),
        accent_count: harmonic.accent_count,
        accent_mode: harmonic.accent_mode,
    };

    let syntax = build_syntax_palette(effective_seed, surface_rgb, on_surface_rgb, mode)?;

    Ok(ThemePalette {
        seed: effective_seed,
        material,
        syntax,
    })
}

fn build_surface_pair(
    seed: OklchColor,
    mode: ThemeMode,
    surface_override: Option<&HexColor>,
) -> (RgbColor, RgbColor) {
    if let Some(rgb) = surface_override.and_then(parse_hex_rgb) {
        let base_oklch = rgb.to_oklch();
        let container_l = match mode {
            ThemeMode::Dark => (base_oklch.lightness + 0.05).min(0.32),
            ThemeMode::Light => (base_oklch.lightness - 0.05).max(0.84),
        };
        let container = RgbColor::from_oklch(OklchColor::new(
            container_l,
            base_oklch.chroma.min(SURFACE_CHROMA_CAP * 2.0),
            base_oklch.hue_degrees,
        ));
        return (rgb, container);
    }
    (
        build_surface_rgb(seed, mode),
        build_container_rgb(seed, mode),
    )
}

fn resolve_accent_override(
    explicit: Option<&HexColor>,
    fallback_candidate: OklchColor,
    surface_rgb: RgbColor,
    mode: ThemeMode,
) -> RgbColor {
    if let Some(rgb) = explicit.and_then(parse_hex_rgb) {
        if ApcaContrast::calculate(rgb, surface_rgb).abs_lc() >= MIN_APCA_SYNTAX_TOKEN {
            return rgb;
        }
        return ensure_apca_contrast(rgb.to_oklch(), surface_rgb, MIN_APCA_SYNTAX_TOKEN, mode);
    }
    ensure_apca_contrast(fallback_candidate, surface_rgb, MIN_APCA_SYNTAX_TOKEN, mode)
}

fn derive_harmony_candidates(
    primary_oklch: OklchColor,
    chroma: f64,
    harmony: PaletteHarmony,
    mode: ThemeMode,
) -> (OklchColor, OklchColor) {
    let base_l: f64 = match mode {
        ThemeMode::Dark => 0.72,
        ThemeMode::Light => 0.44,
    };
    let (sec_shift, ter_shift) = match harmony {
        PaletteHarmony::Monochrome => (0.0, 0.0),
        PaletteHarmony::Analogous => (32.0, -32.0),
        PaletteHarmony::Complementary => (180.0, 32.0),
        PaletteHarmony::Triadic => (120.0, 240.0),
        PaletteHarmony::Spectrum | PaletteHarmony::Multihybrid => (60.0, 120.0),
    };
    if matches!(harmony, PaletteHarmony::Monochrome) {
        let sec = OklchColor::new(
            (base_l + 0.06).clamp(0.30, 0.88),
            (chroma * 0.82).max(0.05),
            primary_oklch.hue_degrees,
        );
        let ter = OklchColor::new(
            (base_l - 0.04).clamp(0.30, 0.88),
            (chroma * 0.65).max(0.04),
            primary_oklch.hue_degrees,
        );
        return (sec, ter);
    }
    let anchor = OklchColor::new(base_l, chroma, primary_oklch.hue_degrees);
    (
        anchor.with_hue_shift(sec_shift),
        anchor.with_hue_shift(ter_shift),
    )
}

fn resolve_primary_and_accents(
    overrides: Option<&PaletteOverrides>,
    primary_candidate: OklchColor,
    accent_chroma: f64,
    harmony: PaletteHarmony,
    surface_rgb: RgbColor,
    mode: ThemeMode,
) -> (RgbColor, RgbColor, RgbColor, Vec<RgbColor>) {
    if let Some(explicit_list) = overrides.and_then(|ov| ov.accents.as_ref()) {
        let parsed = dedup_rgb_accents(explicit_list);
        if !parsed.is_empty() {
            let len = parsed.len();
            let p_rgb = ensure_accent_apca(parsed[0], surface_rgb, mode);
            let s_rgb = ensure_accent_apca(parsed[1 % len], surface_rgb, mode);
            let t_rgb = ensure_accent_apca(parsed[2 % len], surface_rgb, mode);
            return (p_rgb, s_rgb, t_rgb, parsed);
        }
    }

    let primary_rgb = resolve_accent_override(
        overrides.and_then(|ov| ov.primary.as_ref()),
        primary_candidate,
        surface_rgb,
        mode,
    );
    let (sec_candidate, ter_candidate) =
        derive_harmony_candidates(primary_rgb.to_oklch(), accent_chroma, harmony, mode);
    let secondary_rgb = resolve_accent_override(
        overrides.and_then(|ov| ov.secondary.as_ref()),
        sec_candidate,
        surface_rgb,
        mode,
    );
    let tertiary_rgb = resolve_accent_override(
        overrides.and_then(|ov| ov.tertiary.as_ref()),
        ter_candidate,
        surface_rgb,
        mode,
    );

    let mut explicit_raw = vec![primary_rgb];
    if overrides.and_then(|ov| ov.secondary.as_ref()).is_some()
        && !explicit_raw.contains(&secondary_rgb)
    {
        explicit_raw.push(secondary_rgb);
    }
    if overrides.and_then(|ov| ov.tertiary.as_ref()).is_some()
        && !explicit_raw.contains(&tertiary_rgb)
    {
        explicit_raw.push(tertiary_rgb);
    }
    (primary_rgb, secondary_rgb, tertiary_rgb, explicit_raw)
}

fn dedup_rgb_accents(hexes: &[HexColor]) -> Vec<RgbColor> {
    let mut out = Vec::with_capacity(hexes.len().min(MAX_PALETTE_ACCENTS));
    for hex in hexes.iter().take(MAX_PALETTE_ACCENTS) {
        if let Some(rgb) = parse_hex_rgb(hex)
            && !out.contains(&rgb)
        {
            out.push(rgb);
        }
    }
    out
}

fn ensure_accent_apca(rgb: RgbColor, surface_rgb: RgbColor, mode: ThemeMode) -> RgbColor {
    if ApcaContrast::calculate(rgb, surface_rgb).abs_lc() >= MIN_APCA_SYNTAX_TOKEN {
        return rgb;
    }
    ensure_apca_contrast(rgb.to_oklch(), surface_rgb, MIN_APCA_SYNTAX_TOKEN, mode)
}

pub fn validate_multi_accent_palette(accents: &[HexColor]) -> Result<(), CoreError> {
    if accents.len() < MIN_MULTI_ACCENTS || accents.len() > MAX_PALETTE_ACCENTS {
        return Err(CoreError::Protocol(
            aether_protocol::ProtocolError::InvalidAccentPalette {
                count: accents.len(),
            },
        ));
    }
    Ok(())
}

pub fn build_studio_multi_accent_slots(
    accents: &[HexColor],
    surface_rgb: RgbColor,
    mode: ThemeMode,
) -> Result<HarmonicAccentSlots, CoreError> {
    validate_multi_accent_palette(accents)?;
    let mut parsed = Vec::with_capacity(accents.len());
    for hex in accents {
        let rgb = parse_hex_rgb(hex).ok_or_else(|| {
            CoreError::Protocol(aether_protocol::ProtocolError::InvalidHexColor(
                hex.as_str().to_owned(),
            ))
        })?;
        parsed.push(rgb);
    }
    build_harmonic_accent_slots(&parsed, surface_rgb, mode)
}

pub fn build_harmonic_accent_slots(
    raw_accents: &[RgbColor],
    surface_rgb: RgbColor,
    mode: ThemeMode,
) -> Result<HarmonicAccentSlots, CoreError> {
    let fallback = [RgbColor::new(76, 154, 110)];
    let source = if raw_accents.is_empty() {
        &fallback[..]
    } else {
        &raw_accents[..raw_accents.len().min(MAX_PALETTE_ACCENTS)]
    };
    let count = source.len();
    let accent_mode = match count {
        0 | 1 => AccentMode::Mono,
        2 | 3 => AccentMode::Hybrid,
        _ => AccentMode::Multihybrid,
    };

    let normalized: Vec<RgbColor> = source
        .iter()
        .map(|&rgb| normalize_accent_for_mode(rgb, count, surface_rgb, mode))
        .collect();
    let mut accents_hex = Vec::with_capacity(normalized.len());
    for rgb in &normalized {
        accents_hex.push(rgb.to_hex_color()?);
    }

    let slot_rgbs = project_twelve_slots(&normalized, surface_rgb, mode);
    let mut slot_hex_vec = Vec::with_capacity(ACCENT_SLOT_COUNT);
    let mut text_hex_vec = Vec::with_capacity(ACCENT_SLOT_COUNT);
    for rgb in slot_rgbs {
        slot_hex_vec.push(rgb.to_hex_color()?);
        let text_rgb = ensure_accent_apca(rgb, surface_rgb, mode);
        text_hex_vec.push(text_rgb.to_hex_color()?);
    }

    let accent_slots = vec_to_slot_array(slot_hex_vec)?;
    let accent_text_slots = vec_to_slot_array(text_hex_vec)?;
    Ok(HarmonicAccentSlots {
        accents: accents_hex,
        accent_slots,
        accent_text_slots,
        accent_count: count,
        accent_mode,
    })
}

fn normalize_accent_for_mode(
    rgb: RgbColor,
    count: usize,
    surface_rgb: RgbColor,
    mode: ThemeMode,
) -> RgbColor {
    if count == ACCENT_SLOT_COUNT {
        let ok = rgb.to_oklch();
        let target_l = match mode {
            ThemeMode::Dark => 0.72,
            ThemeMode::Light => 0.46,
        };
        let balanced_l = (ok.lightness * 0.45 + target_l * 0.55).clamp(0.32, 0.84);
        let balanced_c = ok.chroma.clamp(0.06, 0.22);
        let candidate =
            RgbColor::from_oklch(OklchColor::new(balanced_l, balanced_c, ok.hue_degrees));
        return ensure_accent_apca(candidate, surface_rgb, mode);
    }
    ensure_accent_apca(rgb, surface_rgb, mode)
}

fn project_twelve_slots(
    normalized: &[RgbColor],
    surface_rgb: RgbColor,
    mode: ThemeMode,
) -> [RgbColor; ACCENT_SLOT_COUNT] {
    let mut out = [normalized[0]; ACCENT_SLOT_COUNT];
    let count = normalized.len();
    if count == 1 {
        let base = normalized[0].to_oklch();
        for (idx, slot) in out.iter_mut().enumerate() {
            let phase = (idx as f64 / (ACCENT_SLOT_COUNT - 1) as f64) * 2.0 - 1.0;
            let shifted_l = (base.lightness + phase * 0.035).clamp(0.28, 0.86);
            let shifted_c = (base.chroma * (1.0 - phase.abs() * 0.08)).clamp(0.04, 0.24);
            let candidate =
                RgbColor::from_oklch(OklchColor::new(shifted_l, shifted_c, base.hue_degrees));
            *slot = ensure_accent_apca(candidate, surface_rgb, mode);
        }
        return out;
    }
    if count == ACCENT_SLOT_COUNT {
        for (slot, &rgb) in out.iter_mut().zip(normalized.iter()) {
            *slot = rgb;
        }
        return out;
    }

    let ok_stops: Vec<OklchColor> = normalized.iter().map(|&rgb| rgb.to_oklch()).collect();
    for (idx, slot) in out.iter_mut().enumerate() {
        let pos = (idx as f64) * ((count - 1) as f64) / ((ACCENT_SLOT_COUNT - 1) as f64);
        let lo = (pos.floor() as usize).min(count - 1);
        let hi = (lo + 1).min(count - 1);
        let frac = pos - (lo as f64);
        let blended = interpolate_oklch(ok_stops[lo], ok_stops[hi], frac);
        *slot = ensure_accent_apca(RgbColor::from_oklch(blended), surface_rgb, mode);
    }
    out
}

#[must_use]
pub fn interpolate_oklch(a: OklchColor, b: OklchColor, t: f64) -> OklchColor {
    let frac = t.clamp(0.0, 1.0);
    let a_achromatic = a.chroma < 0.004;
    let b_achromatic = b.chroma < 0.004;
    let hue = if a_achromatic && b_achromatic {
        a.hue_degrees.rem_euclid(360.0)
    } else if a_achromatic {
        b.hue_degrees.rem_euclid(360.0)
    } else if b_achromatic {
        a.hue_degrees.rem_euclid(360.0)
    } else {
        let mut delta_h = (b.hue_degrees - a.hue_degrees).rem_euclid(360.0);
        if delta_h > 180.0 {
            delta_h -= 360.0;
        }
        (a.hue_degrees + delta_h * frac).rem_euclid(360.0)
    };
    OklchColor::new(
        a.lightness + (b.lightness - a.lightness) * frac,
        a.chroma + (b.chroma - a.chroma) * frac,
        hue,
    )
}

#[must_use]
pub fn interpolate_rgb_oklch(a: RgbColor, b: RgbColor, t: f64) -> RgbColor {
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    RgbColor::from_oklch(interpolate_oklch(a.to_oklch(), b.to_oklch(), t))
}

fn vec_to_slot_array(values: Vec<HexColor>) -> Result<[HexColor; ACCENT_SLOT_COUNT], CoreError> {
    values.try_into().map_err(|_| {
        CoreError::Protocol(aether_protocol::ProtocolError::InvalidAccentPalette {
            count: ACCENT_SLOT_COUNT,
        })
    })
}

fn parse_hex_rgb(hex: &HexColor) -> Option<RgbColor> {
    let digits = hex.as_str().trim_start_matches('#');
    if digits.len() < 6 {
        return None;
    }
    let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
    let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
    let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
    Some(RgbColor::new(r, g, b))
}

#[must_use]
pub fn quantize_dominant_oklch(sample: &RgbImage) -> OklchColor {
    let mut sum_l = 0.0;
    let mut sum_c = 0.0;
    let mut sum_cos = 0.0;
    let mut sum_sin = 0.0;
    let mut total_weight = 0.0;

    for pixel in sample.pixels().chunks_exact(3) {
        let oklch = RgbColor::new(pixel[0], pixel[1], pixel[2]).to_oklch();
        let weight = 0.05 + oklch.chroma * oklch.chroma * 10.0;
        let hue_rad = oklch.hue_degrees.to_radians();

        sum_l += oklch.lightness * weight;
        sum_c += oklch.chroma * weight;
        sum_cos += hue_rad.cos() * weight;
        sum_sin += hue_rad.sin() * weight;
        total_weight += weight;
    }

    if total_weight <= f64::EPSILON {
        return OklchColor::new(0.55, 0.10, 150.0);
    }

    let avg_l = sum_l / total_weight;
    let avg_c = sum_c / total_weight;
    let avg_hue = sum_sin.atan2(sum_cos).to_degrees().rem_euclid(360.0);
    OklchColor::new(avg_l, avg_c, avg_hue)
}

#[must_use]
pub fn ensure_apca_contrast(
    candidate: OklchColor,
    background: RgbColor,
    min_lc: f64,
    mode: ThemeMode,
) -> RgbColor {
    let mut chroma = candidate.chroma;
    for _ in 0..8 {
        if let Some(rgb) = search_lightness_for_apca(candidate, chroma, background, min_lc, mode) {
            return rgb;
        }
        chroma *= 0.65;
    }

    match mode {
        ThemeMode::Dark => RgbColor::new(255, 255, 255),
        ThemeMode::Light => RgbColor::new(0, 0, 0),
    }
}

fn search_lightness_for_apca(
    candidate: OklchColor,
    chroma: f64,
    background: RgbColor,
    min_lc: f64,
    mode: ThemeMode,
) -> Option<RgbColor> {
    let extreme_l = match mode {
        ThemeMode::Dark => 1.0,
        ThemeMode::Light => 0.0,
    };
    let extreme_rgb =
        RgbColor::from_oklch(OklchColor::new(extreme_l, chroma, candidate.hue_degrees));
    if ApcaContrast::calculate(extreme_rgb, background).abs_lc() < min_lc {
        return None;
    }

    let mut low = candidate.lightness;
    let mut high = extreme_l;
    let mut best = extreme_rgb;

    for _ in 0..BINARY_SEARCH_ITERATIONS {
        let mid = f64::midpoint(low, high);
        let probe = RgbColor::from_oklch(OklchColor::new(mid, chroma, candidate.hue_degrees));
        if ApcaContrast::calculate(probe, background).abs_lc() >= min_lc {
            best = probe;
            high = mid;
        } else {
            low = mid;
        }
    }

    Some(best)
}

fn build_surface_rgb(seed: OklchColor, mode: ThemeMode) -> RgbColor {
    let lightness = match mode {
        ThemeMode::Dark => DARK_SURFACE_LIGHTNESS,
        ThemeMode::Light => LIGHT_SURFACE_LIGHTNESS,
    };
    RgbColor::from_oklch(OklchColor::new(
        lightness,
        seed.chroma.min(SURFACE_CHROMA_CAP),
        seed.hue_degrees,
    ))
}

fn build_container_rgb(seed: OklchColor, mode: ThemeMode) -> RgbColor {
    let lightness = match mode {
        ThemeMode::Dark => DARK_CONTAINER_LIGHTNESS,
        ThemeMode::Light => LIGHT_CONTAINER_LIGHTNESS,
    };
    RgbColor::from_oklch(OklchColor::new(
        lightness,
        seed.chroma.min(SURFACE_CHROMA_CAP),
        seed.hue_degrees,
    ))
}

fn build_syntax_palette(
    seed: OklchColor,
    background: RgbColor,
    foreground: RgbColor,
    mode: ThemeMode,
) -> Result<SyntaxPalette, CoreError> {
    let base_l = match mode {
        ThemeMode::Dark => 0.72,
        ThemeMode::Light => 0.42,
    };
    let base_token = OklchColor::new(base_l, SYNTAX_CHROMA_TARGET, seed.hue_degrees);

    let keyword = ensure_apca_contrast(base_token, background, MIN_APCA_SYNTAX_TOKEN, mode);
    let function = ensure_apca_contrast(
        base_token.with_hue_shift(45.0),
        background,
        MIN_APCA_SYNTAX_TOKEN,
        mode,
    );
    let string = ensure_apca_contrast(
        base_token.with_hue_shift(120.0),
        background,
        MIN_APCA_SYNTAX_TOKEN,
        mode,
    );
    let constant = ensure_apca_contrast(
        base_token.with_hue_shift(200.0),
        background,
        MIN_APCA_SYNTAX_TOKEN,
        mode,
    );
    let type_name = ensure_apca_contrast(
        base_token.with_hue_shift(285.0),
        background,
        MIN_APCA_SYNTAX_TOKEN,
        mode,
    );
    let comment = ensure_apca_contrast(
        OklchColor::new(base_l, 0.025, seed.hue_degrees),
        background,
        MIN_APCA_SYNTAX_TOKEN,
        mode,
    );

    Ok(SyntaxPalette {
        background: background.to_hex_color()?,
        foreground: foreground.to_hex_color()?,
        keyword: keyword.to_hex_color()?,
        function: function.to_hex_color()?,
        string: string.to_hex_color()?,
        constant: constant.to_hex_color()?,
        comment: comment.to_hex_color()?,
        type_name: type_name.to_hex_color()?,
    })
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let normalized = f64::from(channel) / 255.0;
    if normalized <= 0.040_45 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_channel_to_srgb(linear: f64) -> u8 {
    let clamped = linear.clamp(0.0, 1.0);
    let encoded = if clamped <= 0.003_130_8 {
        12.92 * clamped
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

fn apca_luminance(color: RgbColor) -> f64 {
    let r = (f64::from(color.red) / 255.0).powf(APCA_SRGB_EXP);
    let g = (f64::from(color.green) / 255.0).powf(APCA_SRGB_EXP);
    let b = (f64::from(color.blue) / 255.0).powf(APCA_SRGB_EXP);
    APCA_COEFF_R * r + APCA_COEFF_G * g + APCA_COEFF_B * b
}

fn soft_clamp_luminance(luminance: f64) -> f64 {
    if luminance > APCA_BLK_THRS {
        luminance
    } else {
        luminance + (APCA_BLK_THRS - luminance).powf(APCA_BLK_CLMP)
    }
}

#[cfg(test)]
mod oklch_transition_tests {
    use super::{OklchColor, RgbColor, interpolate_oklch, interpolate_rgb_oklch};

    #[test]
    fn red_to_blue_interpolates_through_shortest_hue_arc_preserving_chroma() {
        let red = RgbColor::new(239, 68, 68);
        let blue = RgbColor::new(59, 130, 246);

        let mid_oklch = interpolate_oklch(red.to_oklch(), blue.to_oklch(), 0.5);
        assert!(
            mid_oklch.chroma > 0.14,
            "expected vibrant OKLCH midpoint chroma, got {}",
            mid_oklch.chroma
        );
        assert!(
            mid_oklch.hue_degrees > 280.0 || mid_oklch.hue_degrees < 30.0,
            "expected shortest magenta/violet arc between red and blue, got hue {}",
            mid_oklch.hue_degrees
        );

        let mid_rgb = interpolate_rgb_oklch(red, blue, 0.5);
        assert!(
            mid_rgb.green < mid_rgb.red && mid_rgb.green < mid_rgb.blue,
            "midpoint should stay magenta/purple rather than muddy green/gray: {:?}",
            mid_rgb
        );
    }

    #[test]
    fn achromatic_to_chromatic_keeps_target_hue_without_rainbow_swing() {
        let dark_gray = OklchColor::new(0.20, 0.0, 0.0);
        let emerald = OklchColor::new(0.68, 0.16, 152.0);
        let mid = interpolate_oklch(dark_gray, emerald, 0.5);
        assert!((mid.hue_degrees - 152.0).abs() < 1e-6);
        assert!((mid.chroma - 0.08).abs() < 1e-6);
        assert!((mid.lightness - 0.44).abs() < 1e-6);
    }

    #[test]
    fn interpolate_rgb_oklch_clamps_endpoints_exactly() {
        let start = RgbColor::new(24, 34, 48);
        let end = RgbColor::new(240, 180, 90);
        assert_eq!(interpolate_rgb_oklch(start, end, 0.0), start);
        assert_eq!(interpolate_rgb_oklch(start, end, -0.5), start);
        assert_eq!(interpolate_rgb_oklch(start, end, 1.0), end);
        assert_eq!(interpolate_rgb_oklch(start, end, 1.5), end);
    }
}

#[cfg(test)]
mod accessibility_tests {
    use aether_protocol::ThemeMode;

    use super::{
        ApcaContrast, ColorVisionProfile, FONT_SCALE_MAX_PERCENT, FONT_SCALE_MIN_PERCENT,
        MIN_APCA_HIGH_CONTRAST, OklchColor, RgbColor, VisualAccessibilityProfile,
        apply_visual_accessibility, clamp_font_scale_percent, daltonize_color,
        derive_palette_from_seed, parse_hex_rgb, simulate_color_vision,
    };

    fn rgb_distance(a: RgbColor, b: RgbColor) -> f64 {
        let dr = f64::from(a.red) - f64::from(b.red);
        let dg = f64::from(a.green) - f64::from(b.green);
        let db = f64::from(a.blue) - f64::from(b.blue);
        (dr * dr + dg * dg + db * db).sqrt()
    }

    #[test]
    fn normal_profile_is_exact_identity_for_colors_and_palettes() -> Result<(), crate::CoreError> {
        let sample = RgbColor::new(212, 74, 98);
        assert_eq!(
            simulate_color_vision(sample, ColorVisionProfile::Normal),
            sample
        );
        assert_eq!(daltonize_color(sample, ColorVisionProfile::Normal), sample);

        let palette =
            derive_palette_from_seed(OklchColor::new(0.62, 0.14, 145.0), ThemeMode::Dark)?;
        let untouched = apply_visual_accessibility(
            &palette,
            ThemeMode::Dark,
            VisualAccessibilityProfile::default(),
        )?;
        assert_eq!(untouched, palette);
        Ok(())
    }

    #[test]
    fn dichromacy_matrices_preserve_neutrals_and_shift_chromatic_primaries() {
        for profile in [
            ColorVisionProfile::Deuteranopia,
            ColorVisionProfile::Protanopia,
            ColorVisionProfile::Tritanopia,
        ] {
            for gray_val in [0u8, 64, 128, 192, 255] {
                let neutral = RgbColor::new(gray_val, gray_val, gray_val);
                let sim = simulate_color_vision(neutral, profile);
                assert!(
                    (i16::from(sim.red) - i16::from(gray_val)).abs() <= 1
                        && (i16::from(sim.green) - i16::from(gray_val)).abs() <= 1
                        && (i16::from(sim.blue) - i16::from(gray_val)).abs() <= 1
                );
            }
        }

        let red = RgbColor::new(220, 40, 40);
        let green = RgbColor::new(40, 195, 65);
        let sky_blue = RgbColor::new(40, 150, 235);
        let teal_green = RgbColor::new(40, 150, 90);

        for profile in [
            ColorVisionProfile::Deuteranopia,
            ColorVisionProfile::Protanopia,
        ] {
            let raw_sep = rgb_distance(
                simulate_color_vision(red, profile),
                simulate_color_vision(green, profile),
            );
            let corr_sep = rgb_distance(
                simulate_color_vision(daltonize_color(red, profile), profile),
                simulate_color_vision(daltonize_color(green, profile), profile),
            );
            assert!(
                corr_sep > raw_sep,
                "expected daltonize to separate red/green for {profile:?}: {corr_sep} vs {raw_sep}"
            );
        }

        let trit_raw = rgb_distance(
            simulate_color_vision(sky_blue, ColorVisionProfile::Tritanopia),
            simulate_color_vision(teal_green, ColorVisionProfile::Tritanopia),
        );
        let trit_corr = rgb_distance(
            simulate_color_vision(
                daltonize_color(sky_blue, ColorVisionProfile::Tritanopia),
                ColorVisionProfile::Tritanopia,
            ),
            simulate_color_vision(
                daltonize_color(teal_green, ColorVisionProfile::Tritanopia),
                ColorVisionProfile::Tritanopia,
            ),
        );
        assert!(
            trit_corr > trit_raw,
            "expected daltonize to separate blue/teal confusion pair for Tritanopia: {trit_corr} vs {trit_raw}"
        );
    }

    #[test]
    fn high_contrast_mode_enforces_apca_lc_90_across_dark_and_light() -> Result<(), crate::CoreError>
    {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let base = derive_palette_from_seed(OklchColor::new(0.58, 0.14, 210.0), mode)?;
            let profile =
                VisualAccessibilityProfile::new(ColorVisionProfile::Deuteranopia, true, 125);
            let hc = apply_visual_accessibility(&base, mode, profile)?;

            let surface = parse_hex_rgb(&hc.material.surface).ok_or_else(|| {
                crate::CoreError::Protocol(aether_protocol::ProtocolError::InvalidHexColor(
                    hc.material.surface.as_str().to_owned(),
                ))
            })?;

            let checked_hexes = [
                &hc.material.on_surface,
                &hc.material.primary,
                &hc.material.secondary,
                &hc.material.tertiary,
                &hc.syntax.foreground,
                &hc.syntax.keyword,
                &hc.syntax.function,
                &hc.syntax.string,
                &hc.syntax.constant,
                &hc.syntax.comment,
                &hc.syntax.type_name,
            ];
            for hex in checked_hexes {
                let rgb = parse_hex_rgb(hex).ok_or_else(|| {
                    crate::CoreError::Protocol(aether_protocol::ProtocolError::InvalidHexColor(
                        hex.as_str().to_owned(),
                    ))
                })?;
                let contrast = ApcaContrast::calculate(rgb, surface);
                assert!(
                    contrast.meets_high_contrast_threshold(),
                    "mode={mode:?} token={} got |Lc|={} < {MIN_APCA_HIGH_CONTRAST}",
                    hex.as_str(),
                    contrast.abs_lc()
                );
            }
        }
        Ok(())
    }

    #[test]
    fn font_scale_clamps_strictly_between_90_and_140_percent() {
        assert_eq!(clamp_font_scale_percent(50), FONT_SCALE_MIN_PERCENT);
        assert_eq!(clamp_font_scale_percent(90), 90);
        assert_eq!(clamp_font_scale_percent(115), 115);
        assert_eq!(clamp_font_scale_percent(140), 140);
        assert_eq!(clamp_font_scale_percent(220), FONT_SCALE_MAX_PERCENT);

        let profile = VisualAccessibilityProfile::new(ColorVisionProfile::Normal, false, 125);
        assert!((profile.font_scale_factor() - 1.25).abs() < 1e-6);
        assert!((profile.scale_font_px(12.0) - 15.0).abs() < 1e-6);
    }
}

#[cfg(test)]
mod mpris_dynamic_palette_tests {
    use aether_protocol::{AudioPlaybackState, GameModeState, ThemeMode};

    use super::{
        ApcaContrast, MIN_APCA_SYNTAX_TOKEN, MprisDynamicPaletteConfig, RgbColor,
        derive_mpris_album_art_palette_from_seed, extract_mpris_album_art_palette, parse_hex_rgb,
        should_apply_mpris_dynamic_palette,
    };

    #[test]
    fn opt_in_defaults_false_and_gates_pause_eco_and_game_mode() -> Result<(), serde_json::Error> {
        let default_cfg: MprisDynamicPaletteConfig = serde_json::from_str("{}")?;
        assert!(!default_cfg.mpris_dynamic_palette);
        assert!(!should_apply_mpris_dynamic_palette(
            default_cfg,
            AudioPlaybackState::Playing,
            false,
            GameModeState::Inactive,
        ));

        let enabled = MprisDynamicPaletteConfig {
            mpris_dynamic_palette: true,
        };
        assert!(should_apply_mpris_dynamic_palette(
            enabled,
            AudioPlaybackState::Playing,
            false,
            GameModeState::Inactive,
        ));
        assert!(!should_apply_mpris_dynamic_palette(
            enabled,
            AudioPlaybackState::Stopped,
            false,
            GameModeState::Inactive,
        ));
        assert!(!should_apply_mpris_dynamic_palette(
            enabled,
            AudioPlaybackState::Playing,
            true,
            GameModeState::Inactive,
        ));
        assert!(!should_apply_mpris_dynamic_palette(
            enabled,
            AudioPlaybackState::Playing,
            false,
            GameModeState::Active,
        ));
        Ok(())
    }

    #[test]
    fn album_art_extractor_guarantees_apca_contrast_across_extreme_covers()
    -> Result<(), crate::CoreError> {
        let covers = [
            vec![8u8, 8, 10, 12, 10, 14],
            vec![250u8, 248, 245, 240, 242, 244],
            vec![229u8, 25, 55, 210, 40, 70],
            Vec::new(),
        ];

        for (mode, surface) in [
            (ThemeMode::Dark, RgbColor::new(18, 22, 20)),
            (ThemeMode::Light, RgbColor::new(247, 248, 250)),
        ] {
            for pixels in &covers {
                let palette = extract_mpris_album_art_palette(pixels, surface, mode)?;
                for hex in [&palette.primary, &palette.secondary, &palette.tertiary] {
                    let rgb = parse_hex_rgb(hex).ok_or_else(|| {
                        crate::CoreError::Protocol(aether_protocol::ProtocolError::InvalidHexColor(
                            hex.as_str().to_owned(),
                        ))
                    })?;
                    let lc = ApcaContrast::calculate(rgb, surface).abs_lc();
                    assert!(
                        lc >= MIN_APCA_SYNTAX_TOKEN,
                        "mode={mode:?} accent={} got |Lc|={lc} < {MIN_APCA_SYNTAX_TOKEN}",
                        hex.as_str()
                    );
                }
            }
        }

        let seeded = derive_mpris_album_art_palette_from_seed(
            RgbColor::new(50, 120, 245),
            RgbColor::new(18, 22, 20),
            ThemeMode::Dark,
        )?;
        assert_ne!(seeded.primary, seeded.secondary);
        assert_ne!(seeded.secondary, seeded.tertiary);
        Ok(())
    }
}

#[cfg(test)]
mod theme_studio_v2_tests {
    use aether_protocol::{HexColor, MAX_PALETTE_ACCENTS, ThemeMode};

    use super::{
        ApcaContrast, MIN_APCA_SYNTAX_TOKEN, RgbColor, build_studio_multi_accent_slots,
        parse_hex_rgb, validate_multi_accent_palette,
    };

    #[test]
    fn multi_accent_validator_enforces_2_to_12_cardinality() -> Result<(), crate::CoreError> {
        let c1 = HexColor::new("#4c9a6e")?;
        let c2 = HexColor::new("#63b3ed")?;
        let c3 = HexColor::new("#f6ad55")?;

        assert!(validate_multi_accent_palette(&[]).is_err());
        assert!(validate_multi_accent_palette(std::slice::from_ref(&c1)).is_err());
        assert!(validate_multi_accent_palette(&[c1.clone(), c2.clone()]).is_ok());

        let twelve: Vec<HexColor> = (0..MAX_PALETTE_ACCENTS).map(|_| c1.clone()).collect();
        assert!(validate_multi_accent_palette(&twelve).is_ok());

        let thirteen: Vec<HexColor> = (0..=MAX_PALETTE_ACCENTS).map(|_| c3.clone()).collect();
        assert!(validate_multi_accent_palette(&thirteen).is_err());
        Ok(())
    }

    #[test]
    fn studio_multi_accent_slots_preserve_apca_contrast_across_dark_and_light()
    -> Result<(), crate::CoreError> {
        let palette_inputs = vec![
            HexColor::new("#4c9a6e")?,
            HexColor::new("#63b3ed")?,
            HexColor::new("#f6ad55")?,
            HexColor::new("#d53f8c")?,
            HexColor::new("#9f7aea")?,
        ];

        for (mode, surface) in [
            (ThemeMode::Dark, RgbColor::new(18, 22, 20)),
            (ThemeMode::Light, RgbColor::new(247, 248, 250)),
        ] {
            let slots = build_studio_multi_accent_slots(&palette_inputs, surface, mode)?;
            assert_eq!(slots.accent_count, 5);
            assert_eq!(slots.accent_slots.len(), 12);
            for hex in &slots.accent_text_slots {
                let rgb = parse_hex_rgb(hex).ok_or_else(|| {
                    crate::CoreError::Protocol(aether_protocol::ProtocolError::InvalidHexColor(
                        hex.as_str().to_owned(),
                    ))
                })?;
                let lc = ApcaContrast::calculate(rgb, surface).abs_lc();
                assert!(lc >= MIN_APCA_SYNTAX_TOKEN);
            }
        }
        Ok(())
    }
}
