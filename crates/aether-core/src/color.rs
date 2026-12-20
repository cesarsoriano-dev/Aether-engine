//! Perceptual color engine: OKLCH quantization, Material 3 tokens, and APCA contrast verification.

use aether_protocol::{
    ACCENT_SLOT_COUNT, AccentMode, HexColor, MAX_PALETTE_ACCENTS, PaletteHarmony, PaletteOverrides,
    ThemeMode,
};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::media::{Dimensions, RgbImage, resize_rgb_simd};

/// Subsampled grid side used for fast dominant-color quantization.
pub const COLOR_SAMPLE_SIDE: u32 = 128;

/// Minimum absolute APCA lightness contrast (`|Lc|`) required for base editor/UI text.
pub const MIN_APCA_BASE_TEXT: f64 = 75.0;

/// Minimum absolute APCA lightness contrast (`|Lc|`) required for syntax highlighting tokens.
pub const MIN_APCA_SYNTAX_TOKEN: f64 = 60.0;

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

// APCA W3 0.0.98G-4g perceptual contrast constants.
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

/// Immutable 8-bit sRGB color value object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl RgbColor {
    /// Creates an sRGB color value object.
    #[must_use]
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Formats the color as a validated protocol `HexColor`.
    pub fn to_hex_color(self) -> Result<HexColor, CoreError> {
        let formatted = format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue);
        Ok(HexColor::new(formatted)?)
    }

    /// Converts this sRGB color into perceptual OKLCH coordinates.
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

    /// Converts perceptual OKLCH coordinates into gamut-clamped sRGB.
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

/// Perceptual color in cylindrical OKLCH space (`L in [0, 1]`, `C >= 0`, `H in [0, 360)`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OklchColor {
    pub lightness: f64,
    pub chroma: f64,
    pub hue_degrees: f64,
}

impl OklchColor {
    /// Creates a clamped, normalized OKLCH color value object.
    #[must_use]
    pub fn new(lightness: f64, chroma: f64, hue_degrees: f64) -> Self {
        Self {
            lightness: lightness.clamp(0.0, 1.0),
            chroma: chroma.max(0.0),
            hue_degrees: hue_degrees.rem_euclid(360.0),
        }
    }

    /// Returns a new color rotated along the hue circle.
    #[must_use]
    pub fn with_hue_shift(self, delta_degrees: f64) -> Self {
        Self::new(
            self.lightness,
            self.chroma,
            self.hue_degrees + delta_degrees,
        )
    }
}

/// Signed APCA lightness contrast value (`Lc`, roughly `-108..=106`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct ApcaContrast(f64);

impl ApcaContrast {
    /// Calculates APCA W3 lightness contrast between foreground text and background colors.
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

    /// Returns the signed APCA `Lc` value.
    #[must_use]
    pub const fn lc(self) -> f64 {
        self.0
    }

    /// Returns the absolute APCA `|Lc|` contrast magnitude.
    #[must_use]
    pub fn abs_lc(self) -> f64 {
        self.0.abs()
    }

    /// Checks whether contrast satisfies the base text requirement (`|Lc| >= 75`).
    #[must_use]
    pub fn meets_base_text_threshold(self) -> bool {
        self.abs_lc() >= MIN_APCA_BASE_TEXT
    }

    /// Checks whether contrast satisfies the syntax token requirement (`|Lc| >= 60`).
    #[must_use]
    pub fn meets_syntax_threshold(self) -> bool {
        self.abs_lc() >= MIN_APCA_SYNTAX_TOKEN
    }
}

/// Harmonic 12-slot accent projection derived in OKLCH space with APCA-verified text slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonicAccentSlots {
    pub accents: Vec<HexColor>,
    pub accent_slots: [HexColor; ACCENT_SLOT_COUNT],
    pub accent_text_slots: [HexColor; ACCENT_SLOT_COUNT],
    pub accent_count: usize,
    pub accent_mode: AccentMode,
}

/// Material 3 UI surface and multicolor accent tokens derived from a wallpaper seed
/// or declarative `palette_overrides`.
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

/// Syntax highlighting palette guaranteed to satisfy APCA legibility thresholds.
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

/// Complete theme palette output cached per BLAKE3 wallpaper hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemePalette {
    pub seed: OklchColor,
    pub material: MaterialTokens,
    pub syntax: SyntaxPalette,
}

/// Subsamples any RGB image to `128x128`, quantizes its dominant OKLCH seed,
/// and derives APCA-verified Material 3 and syntax palettes.
pub fn extract_palette_from_rgb(
    image: &RgbImage,
    mode: ThemeMode,
) -> Result<ThemePalette, CoreError> {
    let sample_dims = Dimensions::new(COLOR_SAMPLE_SIDE, COLOR_SAMPLE_SIDE)?;
    let sample = resize_rgb_simd(image, sample_dims)?;
    let seed = quantize_dominant_oklch(&sample);
    derive_palette_from_seed(seed, mode)
}

/// Derives Material 3 UI tokens and APCA-verified syntax colors from an OKLCH seed.
pub fn derive_palette_from_seed(
    seed: OklchColor,
    mode: ThemeMode,
) -> Result<ThemePalette, CoreError> {
    derive_palette_with_overrides(seed, mode, None)
}

/// Derives Material 3 UI tokens (including hybrid `secondary` and `tertiary` accents)
/// and APCA-verified syntax colors from an OKLCH seed plus optional `PaletteOverrides`.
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

/// Projects `1..=12` raw accent colors into 12 harmonic OKLCH slots with APCA-verified text colors.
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

fn interpolate_oklch(a: OklchColor, b: OklchColor, t: f64) -> OklchColor {
    let frac = t.clamp(0.0, 1.0);
    let mut delta_h = (b.hue_degrees - a.hue_degrees).rem_euclid(360.0);
    if delta_h > 180.0 {
        delta_h -= 360.0;
    }
    OklchColor::new(
        a.lightness + (b.lightness - a.lightness) * frac,
        a.chroma + (b.chroma - a.chroma) * frac,
        (a.hue_degrees + delta_h * frac).rem_euclid(360.0),
    )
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

/// Quantizes a `128x128` RGB sample into a single dominant OKLCH seed color,
/// weighting pixels by perceptual chroma so vibrant accents drive the theme.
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

/// Adjusts lightness (and gently reduces chroma if needed) so the returned color
/// satisfies `|Lc| >= min_lc` against `background`.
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

    // Fallback to pure achromatic extreme when chroma cannot reach target contrast.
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
