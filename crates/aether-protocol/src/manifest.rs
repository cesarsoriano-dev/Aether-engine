use schemars::{JsonSchema, schema::RootSchema, schema_for};
use serde::{Deserialize, Serialize};

use crate::bar_surface::BarSurfaceSpec;
use crate::error::ProtocolError;
use crate::settings::{
    BarMaterialMode, CursorThemeName, GameModeState, PetAssetPath, ThemeWidgetsProfile,
};
use crate::types::{HexColor, SafeRelativePath, ThemeId};

/// Current supported `manifest.json` schema version.
pub const MANIFEST_SCHEMA_VERSION: u32 = 2;

/// Color polarity of a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
}

/// Strategy used by `aether-core` to derive UI and syntax palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ColorStrategy {
    OklchApca,
    Material3,
    Static,
}

/// Loop behavior for animated WebP/GIF assets rendered by `aetherctl fetch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FetchLoopMode {
    Once,
    Loop,
    OnceOrLoop,
}

/// Window geometry tokens applied to the active Wayland compositor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeometryConfig {
    pub rounding: u16,
    pub border_size: u16,
    pub gaps_in: u16,
    pub gaps_out: u16,
}

/// Motion physics parameters (cubic Bézier curve + transition duration).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhysicsConfig {
    pub bezier: [f32; 4],
    pub duration_ms: u32,
}

/// Visual effects and auditable shader references.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EffectsConfig {
    pub blur_enabled: bool,
    pub blur_size: u8,
    pub blur_passes: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallpaper_transition: Option<SafeRelativePath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_shader: Option<SafeRelativePath>,
}

/// Optional animated asset configuration for `aetherctl fetch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FetchConfig {
    pub asset: SafeRelativePath,
    pub loop_mode: FetchLoopMode,
}

/// Maximum number of explicit accent colors allowed in `palette_overrides.accents`.
pub const MAX_PALETTE_ACCENTS: usize = 12;

/// Fixed number of harmonic accent slots exposed across Waybar, Hyprland, and Quickshell.
pub const ACCENT_SLOT_COUNT: usize = 12;

/// Classification of the active theme's accent palette cardinality.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccentMode {
    #[default]
    Mono,
    Hybrid,
    Multihybrid,
}

/// Color harmony rule used to derive `secondary` and `tertiary` accents in OKLCH space
/// when omitted from `palette_overrides`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaletteHarmony {
    Monochrome,
    #[default]
    Analogous,
    Complementary,
    Triadic,
    Spectrum,
    Multihybrid,
}

/// Optional declarative palette seed/accent overrides in `manifest.json` v2.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaletteOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tertiary: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accents: Option<Vec<HexColor>>,
    #[serde(default)]
    pub harmony: PaletteHarmony,
}

/// Rendering aesthetic hint for wallpaper scaling, geometry sharpness, and default shader.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RenderingStyle {
    #[default]
    Standard,
    PixelArt,
}

/// Returns true when a theme identifier belongs to the curated retro Pixel Art family.
#[must_use]
pub fn is_retro_pixel_art_theme_id(theme_id: &str) -> bool {
    let lower = theme_id.to_ascii_lowercase();
    lower.starts_with("pixel-")
        || matches!(
            lower.as_str(),
            "pixel-arcade"
                | "pixel-valley"
                | "pixel-dungeon"
                | "gameboy-sage"
                | "pixel-lofi"
                | "cyber-bit"
        )
}

/// Procedural Zero-Idle surface material applied to `Bar.qml` and `AetherDock.qml`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarMaterial {
    #[default]
    GlassClean,
    FrostCrystal,
    PrismSpectrum,
    AeroGloss,
    PixelDither,
    HalftoneInk,
    PaperGrain,
    ScanlineCrt,
    CadGrid,
    KintsugiVeins,
    BrassRivets,
    StainedLead,
}

/// Validated procedural texture intensity percentage (`0..=100`) for `bar_material`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct BarMaterialIntensity(u8);

impl BarMaterialIntensity {
    pub const MAX_PERCENT: u8 = 100;

    pub const fn new(percent: u8) -> Result<Self, ProtocolError> {
        if percent <= Self::MAX_PERCENT {
            Ok(Self(percent))
        } else {
            Err(ProtocolError::InvalidBarMaterialIntensity(percent))
        }
    }

    #[must_use]
    pub const fn percent(self) -> u8 {
        self.0
    }
}

impl Default for BarMaterialIntensity {
    fn default() -> Self {
        Self(100)
    }
}

impl TryFrom<u8> for BarMaterialIntensity {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<BarMaterialIntensity> for u8 {
    fn from(value: BarMaterialIntensity) -> Self {
        value.0
    }
}

/// Resolves the signature `BarMaterial` for any theme using explicit manifest override,
/// `rendering_style`, and deterministic curated mappings for all 50 built-in themes.
#[must_use]
pub fn resolve_effective_bar_material(
    theme_id: &str,
    explicit: Option<BarMaterial>,
    rendering_style: RenderingStyle,
) -> BarMaterial {
    if let Some(material) = explicit {
        return material;
    }
    if rendering_style == RenderingStyle::PixelArt {
        return BarMaterial::PixelDither;
    }
    let lower = theme_id.to_ascii_lowercase();
    if is_retro_pixel_art_theme_id(&lower) {
        return BarMaterial::PixelDither;
    }
    match lower.as_str() {
        "chroma-flow" | "prog-prism" | "acid-mandala" => BarMaterial::PrismSpectrum,
        "glacial" | "polar-aurora" => BarMaterial::FrostCrystal,
        "frutiger-aqua" => BarMaterial::AeroGloss,
        "pop-halftone" => BarMaterial::HalftoneInk,
        "e-ink-paper" | "ukiyo-ink" => BarMaterial::PaperGrain,
        "crt-phosphor" => BarMaterial::ScanlineCrt,
        "blueprint-cad" => BarMaterial::CadGrid,
        "kintsugi-lacquer" | "noir-artdeco" => BarMaterial::KintsugiVeins,
        "clockwork-brass" => BarMaterial::BrassRivets,
        "stained-cathedral" => BarMaterial::StainedLead,
        _ => BarMaterial::GlassClean,
    }
}

/// Applies user preference (`theme` vs `clean`) and Zero-Idle Eco/Gaming degradation.
#[must_use]
pub const fn resolve_runtime_bar_material(
    theme_material: BarMaterial,
    mode: BarMaterialMode,
    eco_mode: bool,
    game_mode: GameModeState,
) -> BarMaterial {
    if matches!(mode, BarMaterialMode::Clean)
        || eco_mode
        || matches!(game_mode, GameModeState::Active)
    {
        BarMaterial::GlassClean
    } else {
        theme_material
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DayPhase {
    Dawn,
    #[default]
    Day,
    Dusk,
    Night,
}

impl DayPhase {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dawn => "dawn",
            Self::Day => "day",
            Self::Dusk => "dusk",
            Self::Night => "night",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DynamicWallpapersConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dawn: Option<SafeRelativePath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<SafeRelativePath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dusk: Option<SafeRelativePath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub night: Option<SafeRelativePath>,
}

impl DynamicWallpapersConfig {
    #[must_use]
    pub const fn for_phase(&self, phase: DayPhase) -> Option<&SafeRelativePath> {
        match phase {
            DayPhase::Dawn => self.dawn.as_ref(),
            DayPhase::Day => self.day.as_ref(),
            DayPhase::Dusk => self.dusk.as_ref(),
            DayPhase::Night => self.night.as_ref(),
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.dawn.is_none() && self.day.is_none() && self.dusk.is_none() && self.night.is_none()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PanelTransitionPreset {
    PixelDissolve,
    InkWipe,
    #[default]
    OrigamiFold,
    HoloScan,
}

impl PanelTransitionPreset {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PixelDissolve => "pixel_dissolve",
            Self::InkWipe => "ink_wipe",
            Self::OrigamiFold => "origami_fold",
            Self::HoloScan => "holo_scan",
        }
    }

    #[must_use]
    pub const fn shader_filename(self) -> &'static str {
        match self {
            Self::PixelDissolve => "panel_pixel_dissolve.frag.qsb",
            Self::InkWipe => "panel_ink_wipe.frag.qsb",
            Self::OrigamiFold => "panel_origami_fold.frag.qsb",
            Self::HoloScan => "panel_holo_scan.frag.qsb",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceGrainPreset {
    None,
    BayerDither,
    PaperFiber,
    #[default]
    FilmSubtle,
}

impl SurfaceGrainPreset {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::BayerDither => "bayer_dither",
            Self::PaperFiber => "paper_fiber",
            Self::FilmSubtle => "film_subtle",
        }
    }
}

/// Strict declarative contract for `manifest.json` (schema v2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThemeManifest {
    pub schema_version: u32,
    pub id: ThemeId,
    pub name: String,
    pub author: String,
    pub version: String,
    pub mode: ThemeMode,
    #[serde(default)]
    pub rendering_style: RenderingStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_transition: Option<PanelTransitionPreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_grain: Option<SurfaceGrainPreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_grain_opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_material: Option<BarMaterial>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_material_intensity: Option<BarMaterialIntensity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_surface: Option<BarSurfaceSpec>,
    pub color_strategy: ColorStrategy,
    pub default_wallpaper: SafeRelativePath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic_wallpapers: Option<DynamicWallpapersConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette_overrides: Option<PaletteOverrides>,
    pub geometry: GeometryConfig,
    pub physics: PhysicsConfig,
    pub effects: EffectsConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetch: Option<FetchConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_pet: Option<PetAssetPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_cursor: Option<CursorThemeName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widgets: Option<ThemeWidgetsProfile>,
}

impl ThemeManifest {
    #[must_use]
    pub fn resolve_wallpaper_for_phase(&self, phase: DayPhase) -> &SafeRelativePath {
        self.dynamic_wallpapers
            .as_ref()
            .and_then(|cfg| cfg.for_phase(phase))
            .unwrap_or(&self.default_wallpaper)
    }

    /// Resolves the effective surface material for `Bar.qml` and `AetherDock.qml`.
    #[must_use]
    pub fn effective_bar_material(&self) -> BarMaterial {
        resolve_effective_bar_material(
            self.id.as_str(),
            self.bar_material,
            self.effective_rendering_style(),
        )
    }
    /// Resolves the effective rendering style, combining explicit manifest declaration
    /// with retro auto-detection for curated Pixel Art themes.
    #[must_use]
    pub fn effective_rendering_style(&self) -> RenderingStyle {
        if self.rendering_style == RenderingStyle::PixelArt
            || is_retro_pixel_art_theme_id(self.id.as_str())
        {
            RenderingStyle::PixelArt
        } else {
            RenderingStyle::Standard
        }
    }

    /// Returns true when the theme should render with native Pixel Art fidelity.
    #[must_use]
    pub fn is_pixel_art(&self) -> bool {
        self.effective_rendering_style() == RenderingStyle::PixelArt
    }
    /// Parses and validates a `manifest.json` string strictly against schema v2.
    pub fn from_json_str(input: &str) -> Result<Self, ProtocolError> {
        let manifest: Self = serde_json::from_str(input)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validates semantic invariants beyond structural deserialization.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(ProtocolError::UnsupportedSchemaVersion {
                expected: MANIFEST_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        if let Some(pet) = self.default_pet.as_ref()
            && pet.as_str().starts_with('/')
        {
            return Err(ProtocolError::InvalidPetAssetPath(pet.as_str().to_owned()));
        }
        if let Some(accents) = self
            .palette_overrides
            .as_ref()
            .and_then(|ov| ov.accents.as_ref())
            && (accents.is_empty() || accents.len() > MAX_PALETTE_ACCENTS)
        {
            return Err(ProtocolError::InvalidAccentPalette {
                count: accents.len(),
            });
        }
        Ok(())
    }

    /// Generates the JSON Schema for `manifest.json` v2 (`themes/manifest.schema.json`).
    #[must_use]
    pub fn json_schema() -> RootSchema {
        schema_for!(Self)
    }
}
