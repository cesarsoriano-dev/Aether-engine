use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;
use crate::manifest::{BarMaterial, RenderingStyle, is_retro_pixel_art_theme_id};
use crate::settings::GameModeState;
use crate::types::HexColor;

pub const DEFAULT_SURFACE_INTENSITY: u8 = 55;
pub const DEFAULT_SCRIM_OPACITY: u8 = 82;
pub const MIN_SCRIM_OPACITY: u8 = 50;
pub const MAX_SCRIM_OPACITY: u8 = 95;
pub const DEFAULT_BORDER_GLOW: u8 = 60;
pub const DEFAULT_SURFACE_SEED: u16 = 42;
pub const MAX_CUSTOM_SHADER_ID_LEN: usize = 48;

/// User-level selection mode for `Bar.qml` and `AetherDock.qml` surface effects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarSurfaceMode {
    Clean,
    #[default]
    Theme,
    Custom,
}

impl FromStr for BarSurfaceMode {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "clean" | "glass" | "glass_clean" => Ok(Self::Clean),
            "theme" | "auto" => Ok(Self::Theme),
            "custom" => Ok(Self::Custom),
            other => Err(ProtocolError::InvalidBarSurfaceMode(other.to_owned())),
        }
    }
}

/// Universal parametric GPU surface effect identifier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarSurfaceEffect {
    #[default]
    GlassClean,
    FrostIce,
    EmberFire,
    LavaMagma,
    ForestCanopy,
    MyceliumSpores,
    OceanCaustics,
    RainGlass,
    MistFog,
    SandDune,
    PrismSpectrum,
    AuroraVeil,
    PlasmaArc,
    NebulaCosmos,
    SolarEclipse,
    AeroGloss,
    LaserHorizon,
    StainedLead,
    KintsugiVeins,
    BrassRivets,
    PaperGrain,
    HalftoneInk,
    ScanlineCrt,
    CadGrid,
    PixelDither,
    LcdMatrix,
    SwissFlat,
    CustomShader,
}

impl BarSurfaceEffect {
    pub const ALL_BUILTINS: &'static [Self] = &[
        Self::GlassClean,
        Self::FrostIce,
        Self::EmberFire,
        Self::LavaMagma,
        Self::ForestCanopy,
        Self::MyceliumSpores,
        Self::OceanCaustics,
        Self::RainGlass,
        Self::MistFog,
        Self::SandDune,
        Self::PrismSpectrum,
        Self::AuroraVeil,
        Self::PlasmaArc,
        Self::NebulaCosmos,
        Self::SolarEclipse,
        Self::AeroGloss,
        Self::LaserHorizon,
        Self::StainedLead,
        Self::KintsugiVeins,
        Self::BrassRivets,
        Self::PaperGrain,
        Self::HalftoneInk,
        Self::ScanlineCrt,
        Self::CadGrid,
        Self::PixelDither,
        Self::LcdMatrix,
        Self::SwissFlat,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GlassClean => "glass_clean",
            Self::FrostIce => "frost_ice",
            Self::EmberFire => "ember_fire",
            Self::LavaMagma => "lava_magma",
            Self::ForestCanopy => "forest_canopy",
            Self::MyceliumSpores => "mycelium_spores",
            Self::OceanCaustics => "ocean_caustics",
            Self::RainGlass => "rain_glass",
            Self::MistFog => "mist_fog",
            Self::SandDune => "sand_dune",
            Self::PrismSpectrum => "prism_spectrum",
            Self::AuroraVeil => "aurora_veil",
            Self::PlasmaArc => "plasma_arc",
            Self::NebulaCosmos => "nebula_cosmos",
            Self::SolarEclipse => "solar_eclipse",
            Self::AeroGloss => "aero_gloss",
            Self::LaserHorizon => "laser_horizon",
            Self::StainedLead => "stained_lead",
            Self::KintsugiVeins => "kintsugi_veins",
            Self::BrassRivets => "brass_rivets",
            Self::PaperGrain => "paper_grain",
            Self::HalftoneInk => "halftone_ink",
            Self::ScanlineCrt => "scanline_crt",
            Self::CadGrid => "cad_grid",
            Self::PixelDither => "pixel_dither",
            Self::LcdMatrix => "lcd_matrix",
            Self::SwissFlat => "swiss_flat",
            Self::CustomShader => "custom_shader",
        }
    }

    #[must_use]
    pub const fn category(self) -> &'static str {
        match self {
            Self::GlassClean => "minimal",
            Self::FrostIce
            | Self::EmberFire
            | Self::LavaMagma
            | Self::ForestCanopy
            | Self::MyceliumSpores
            | Self::OceanCaustics
            | Self::RainGlass
            | Self::MistFog
            | Self::SandDune => "nature",
            Self::PrismSpectrum
            | Self::AuroraVeil
            | Self::PlasmaArc
            | Self::NebulaCosmos
            | Self::SolarEclipse
            | Self::AeroGloss
            | Self::LaserHorizon
            | Self::StainedLead => "optical",
            Self::KintsugiVeins
            | Self::BrassRivets
            | Self::PaperGrain
            | Self::HalftoneInk
            | Self::ScanlineCrt
            | Self::CadGrid
            | Self::PixelDither
            | Self::LcdMatrix
            | Self::SwissFlat => "craft",
            Self::CustomShader => "custom",
        }
    }

    #[must_use]
    pub const fn from_legacy_material(material: BarMaterial) -> Self {
        match material {
            BarMaterial::GlassClean => Self::GlassClean,
            BarMaterial::FrostCrystal => Self::FrostIce,
            BarMaterial::PrismSpectrum => Self::PrismSpectrum,
            BarMaterial::AeroGloss => Self::AeroGloss,
            BarMaterial::PixelDither => Self::PixelDither,
            BarMaterial::HalftoneInk => Self::HalftoneInk,
            BarMaterial::PaperGrain => Self::PaperGrain,
            BarMaterial::ScanlineCrt => Self::ScanlineCrt,
            BarMaterial::CadGrid => Self::CadGrid,
            BarMaterial::KintsugiVeins => Self::KintsugiVeins,
            BarMaterial::BrassRivets => Self::BrassRivets,
            BarMaterial::StainedLead => Self::StainedLead,
        }
    }

    #[must_use]
    pub const fn to_legacy_material(self) -> BarMaterial {
        match self {
            Self::FrostIce => BarMaterial::FrostCrystal,
            Self::PrismSpectrum => BarMaterial::PrismSpectrum,
            Self::AeroGloss => BarMaterial::AeroGloss,
            Self::PixelDither | Self::LcdMatrix => BarMaterial::PixelDither,
            Self::HalftoneInk => BarMaterial::HalftoneInk,
            Self::PaperGrain => BarMaterial::PaperGrain,
            Self::ScanlineCrt => BarMaterial::ScanlineCrt,
            Self::CadGrid => BarMaterial::CadGrid,
            Self::KintsugiVeins => BarMaterial::KintsugiVeins,
            Self::BrassRivets => BarMaterial::BrassRivets,
            Self::StainedLead => BarMaterial::StainedLead,
            _ => BarMaterial::GlassClean,
        }
    }
}

impl FromStr for BarSurfaceEffect {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let normalized = s.trim().to_ascii_lowercase().replace('-', "_");
        match normalized.as_str() {
            "glass_clean" | "clean" | "glass" => Ok(Self::GlassClean),
            "frost_ice" | "frost_crystal" | "frost" | "ice" => Ok(Self::FrostIce),
            "ember_fire" | "fire" | "ember" => Ok(Self::EmberFire),
            "lava_magma" | "lava" | "magma" => Ok(Self::LavaMagma),
            "forest_canopy" | "forest" | "canopy" => Ok(Self::ForestCanopy),
            "mycelium_spores" | "mycelium" | "spores" => Ok(Self::MyceliumSpores),
            "ocean_caustics" | "ocean" | "caustics" | "water" => Ok(Self::OceanCaustics),
            "rain_glass" | "rain" => Ok(Self::RainGlass),
            "mist_fog" | "mist" | "fog" => Ok(Self::MistFog),
            "sand_dune" | "sand" | "dune" => Ok(Self::SandDune),
            "prism_spectrum" | "prism" | "rainbow" => Ok(Self::PrismSpectrum),
            "aurora_veil" | "aurora" => Ok(Self::AuroraVeil),
            "plasma_arc" | "plasma" | "lightning" => Ok(Self::PlasmaArc),
            "nebula_cosmos" | "nebula" | "cosmos" => Ok(Self::NebulaCosmos),
            "solar_eclipse" | "eclipse" => Ok(Self::SolarEclipse),
            "aero_gloss" | "aero" | "aqua" => Ok(Self::AeroGloss),
            "laser_horizon" | "laser" | "synthwave" => Ok(Self::LaserHorizon),
            "stained_lead" | "stained" | "cathedral" => Ok(Self::StainedLead),
            "kintsugi_veins" | "kintsugi" | "gold" => Ok(Self::KintsugiVeins),
            "brass_rivets" | "brass" | "steampunk" => Ok(Self::BrassRivets),
            "paper_grain" | "paper" | "washi" => Ok(Self::PaperGrain),
            "halftone_ink" | "halftone" | "comic" => Ok(Self::HalftoneInk),
            "scanline_crt" | "crt" | "scanline" => Ok(Self::ScanlineCrt),
            "cad_grid" | "cad" | "blueprint" => Ok(Self::CadGrid),
            "pixel_dither" | "pixel" | "bayer" => Ok(Self::PixelDither),
            "lcd_matrix" | "lcd" | "dmg" => Ok(Self::LcdMatrix),
            "swiss_flat" | "swiss" | "editorial" => Ok(Self::SwissFlat),
            "custom_shader" | "custom" => Ok(Self::CustomShader),
            other => Err(ProtocolError::InvalidBarSurfaceEffect(other.to_owned())),
        }
    }
}

/// Palette source for parametric surface shaders.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarColorSource {
    #[default]
    ThemePalette,
    ElementNative,
    CustomHex,
}

impl FromStr for BarColorSource {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "theme" | "theme_palette" => Ok(Self::ThemePalette),
            "native" | "element_native" => Ok(Self::ElementNative),
            "custom" | "custom_hex" => Ok(Self::CustomHex),
            other => Err(ProtocolError::InvalidBarColorSource(other.to_owned())),
        }
    }
}

/// Animation cadence policy for bar and dock surface shaders.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarMotionMode {
    #[default]
    Static,
    Ambient,
}

impl FromStr for BarMotionMode {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "static" | "off" => Ok(Self::Static),
            "ambient" | "live" => Ok(Self::Ambient),
            other => Err(ProtocolError::InvalidBarMotionMode(other.to_owned())),
        }
    }
}

/// Bounded percentage (`0..=100`) used for effect intensity and border glow.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct BarSurfacePercent(u8);

impl BarSurfacePercent {
    pub const fn new(percent: u8) -> Result<Self, ProtocolError> {
        if percent <= 100 {
            Ok(Self(percent))
        } else {
            Err(ProtocolError::InvalidBarSurfacePercent(percent))
        }
    }

    #[must_use]
    pub const fn percent(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for BarSurfacePercent {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<BarSurfacePercent> for u8 {
    fn from(value: BarSurfacePercent) -> Self {
        value.0
    }
}

/// APCA-protective frosted scrim opacity percentage (`50..=95`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct BarScrimOpacity(u8);

impl BarScrimOpacity {
    pub const fn new(percent: u8) -> Result<Self, ProtocolError> {
        if percent >= MIN_SCRIM_OPACITY && percent <= MAX_SCRIM_OPACITY {
            Ok(Self(percent))
        } else {
            Err(ProtocolError::InvalidBarScrimOpacity(percent))
        }
    }

    #[must_use]
    pub const fn percent(self) -> u8 {
        self.0
    }
}

impl Default for BarScrimOpacity {
    fn default() -> Self {
        Self(DEFAULT_SCRIM_OPACITY)
    }
}

impl TryFrom<u8> for BarScrimOpacity {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<BarScrimOpacity> for u8 {
    fn from(value: BarScrimOpacity) -> Self {
        value.0
    }
}

/// Safe custom shader identifier (`[a-z0-9_-]`, `<= 48` chars, zero path traversal).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct CustomShaderId(String);

impl CustomShaderId {
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let valid_len = (1..=MAX_CUSTOM_SHADER_ID_LEN).contains(&raw.len());
        let valid_chars = raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        let valid_edges = raw
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && raw
                .bytes()
                .last()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if valid_len && valid_chars && valid_edges {
            Ok(Self(raw))
        } else {
            Err(ProtocolError::InvalidCustomShaderId(raw))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for CustomShaderId {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<CustomShaderId> for String {
    fn from(value: CustomShaderId) -> Self {
        value.0
    }
}

impl FromStr for CustomShaderId {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl fmt::Display for CustomShaderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

const fn default_surface_intensity() -> BarSurfacePercent {
    BarSurfacePercent(DEFAULT_SURFACE_INTENSITY)
}

const fn default_border_glow() -> BarSurfacePercent {
    BarSurfacePercent(DEFAULT_BORDER_GLOW)
}

const fn default_surface_seed() -> u16 {
    DEFAULT_SURFACE_SEED
}

/// Complete declarative specification for `Bar.qml` and `AetherDock.qml` surface effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BarSurfaceSpec {
    #[serde(default)]
    pub effect: BarSurfaceEffect,
    #[serde(default = "default_surface_intensity")]
    pub intensity: BarSurfacePercent,
    #[serde(default)]
    pub scrim_opacity: BarScrimOpacity,
    #[serde(default = "default_border_glow")]
    pub border_glow: BarSurfacePercent,
    #[serde(default)]
    pub color_source: BarColorSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_primary: Option<HexColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_secondary: Option<HexColor>,
    #[serde(default)]
    pub motion: BarMotionMode,
    #[serde(default = "default_surface_seed")]
    pub seed: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_shader_id: Option<CustomShaderId>,
}

impl Default for BarSurfaceSpec {
    fn default() -> Self {
        Self::glass_clean()
    }
}

impl BarSurfaceSpec {
    #[must_use]
    pub const fn glass_clean() -> Self {
        Self {
            effect: BarSurfaceEffect::GlassClean,
            intensity: BarSurfacePercent(DEFAULT_SURFACE_INTENSITY),
            scrim_opacity: BarScrimOpacity(DEFAULT_SCRIM_OPACITY),
            border_glow: BarSurfacePercent(DEFAULT_BORDER_GLOW),
            color_source: BarColorSource::ThemePalette,
            custom_primary: None,
            custom_secondary: None,
            motion: BarMotionMode::Static,
            seed: DEFAULT_SURFACE_SEED,
            custom_shader_id: None,
        }
    }

    #[must_use]
    pub const fn with_effect(effect: BarSurfaceEffect) -> Self {
        Self {
            effect,
            intensity: BarSurfacePercent(DEFAULT_SURFACE_INTENSITY),
            scrim_opacity: BarScrimOpacity(DEFAULT_SCRIM_OPACITY),
            border_glow: BarSurfacePercent(DEFAULT_BORDER_GLOW),
            color_source: BarColorSource::ThemePalette,
            custom_primary: None,
            custom_secondary: None,
            motion: BarMotionMode::Static,
            seed: DEFAULT_SURFACE_SEED,
            custom_shader_id: None,
        }
    }
}

/// Curated default surface effect mapping for iconic built-in themes; minimalist themes keep `glass_clean`.
#[must_use]
pub fn curated_bar_surface_for_theme(
    theme_id: &str,
    rendering_style: RenderingStyle,
) -> BarSurfaceSpec {
    let lower = theme_id.to_ascii_lowercase();
    let effect = match lower.as_str() {
        "glacial" => BarSurfaceEffect::FrostIce,
        "polar-aurora" => BarSurfaceEffect::AuroraVeil,
        "chroma-flow" | "prog-prism" | "acid-mandala" => BarSurfaceEffect::PrismSpectrum,
        "frutiger-aqua" => BarSurfaceEffect::AeroGloss,
        "evergreen" => BarSurfaceEffect::ForestCanopy,
        "abyssal-dive" => BarSurfaceEffect::OceanCaustics,
        "event-horizon" => BarSurfaceEffect::SolarEclipse,
        "deep-cosmos" => BarSurfaceEffect::NebulaCosmos,
        "terracotta-dune" => BarSurfaceEffect::SandDune,
        "biolum-mycelium" => BarSurfaceEffect::MyceliumSpores,
        "kintsugi-lacquer" | "noir-artdeco" => BarSurfaceEffect::KintsugiVeins,
        "clockwork-brass" => BarSurfaceEffect::BrassRivets,
        "stained-cathedral" => BarSurfaceEffect::StainedLead,
        "pop-halftone" => BarSurfaceEffect::HalftoneInk,
        "e-ink-paper" | "ukiyo-ink" => BarSurfaceEffect::PaperGrain,
        "crt-phosphor" => BarSurfaceEffect::ScanlineCrt,
        "blueprint-cad" => BarSurfaceEffect::CadGrid,
        "synthwave-84" => BarSurfaceEffect::LaserHorizon,
        "bauhaus-swiss" => BarSurfaceEffect::SwissFlat,
        "gameboy-sage" => BarSurfaceEffect::LcdMatrix,
        _ if rendering_style == RenderingStyle::PixelArt || is_retro_pixel_art_theme_id(&lower) => {
            BarSurfaceEffect::PixelDither
        }
        _ => BarSurfaceEffect::GlassClean,
    };

    let mut spec = BarSurfaceSpec::with_effect(effect);
    if matches!(effect, BarSurfaceEffect::ForestCanopy) {
        spec.intensity = BarSurfacePercent(42);
        spec.scrim_opacity = BarScrimOpacity(84);
    } else if matches!(effect, BarSurfaceEffect::PaperGrain) {
        spec.scrim_opacity = BarScrimOpacity(88);
    }
    spec
}

/// Input context for pure `BarSurfaceSpec` resolution.
#[derive(Debug, Clone, Copy)]
pub struct BarSurfaceResolveContext<'a> {
    pub theme_id: &'a str,
    pub manifest_spec: Option<&'a BarSurfaceSpec>,
    pub legacy_material: Option<BarMaterial>,
    pub rendering_style: RenderingStyle,
    pub user_mode: BarSurfaceMode,
    pub user_custom_spec: &'a BarSurfaceSpec,
    pub available_custom_shaders: &'a [CustomShaderId],
    pub eco_mode: bool,
    pub game_mode: GameModeState,
}

/// Pure resolver evaluating Eco/Gaming degradation, user mode (`clean`/`theme`/`custom`),
/// manifest declarations, curated defaults, and custom shader validation.
#[must_use]
pub fn resolve_effective_bar_surface(ctx: &BarSurfaceResolveContext<'_>) -> BarSurfaceSpec {
    if ctx.eco_mode || matches!(ctx.game_mode, GameModeState::Active) {
        return BarSurfaceSpec::glass_clean();
    }

    let candidate = match ctx.user_mode {
        BarSurfaceMode::Clean => return BarSurfaceSpec::glass_clean(),
        BarSurfaceMode::Custom => ctx.user_custom_spec.clone(),
        BarSurfaceMode::Theme => {
            if let Some(explicit) = ctx.manifest_spec {
                explicit.clone()
            } else if let Some(legacy) = ctx.legacy_material {
                BarSurfaceSpec::with_effect(BarSurfaceEffect::from_legacy_material(legacy))
            } else {
                curated_bar_surface_for_theme(ctx.theme_id, ctx.rendering_style)
            }
        }
    };

    if candidate.effect == BarSurfaceEffect::CustomShader {
        let valid = candidate
            .custom_shader_id
            .as_ref()
            .is_some_and(|id| ctx.available_custom_shaders.contains(id));
        if !valid {
            return BarSurfaceSpec::glass_clean();
        }
    }

    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_shader_id_rejects_traversal_and_invalid_chars() {
        assert!(CustomShaderId::new("neon-grid_01").is_ok());
        assert!(CustomShaderId::new("../evil").is_err());
        assert!(CustomShaderId::new("dir/shader").is_err());
        assert!(CustomShaderId::new("a.b").is_err());
        assert!(CustomShaderId::new("-leading").is_err());
        assert!(CustomShaderId::new("Upper").is_err());
        assert!(CustomShaderId::new("").is_err());
        assert!(CustomShaderId::new("a".repeat(MAX_CUSTOM_SHADER_ID_LEN + 1)).is_err());
    }

    #[test]
    fn resolves_clean_theme_custom_and_eco_gaming_degradation() -> Result<(), ProtocolError> {
        let valid_custom_id = CustomShaderId::new("my-glow")?;
        let available = vec![valid_custom_id.clone()];
        let mut custom_spec = BarSurfaceSpec::with_effect(BarSurfaceEffect::EmberFire);
        custom_spec.color_source = BarColorSource::ElementNative;
        custom_spec.motion = BarMotionMode::Ambient;

        let resolved_custom = resolve_effective_bar_surface(&BarSurfaceResolveContext {
            theme_id: "evergreen",
            manifest_spec: None,
            legacy_material: None,
            rendering_style: RenderingStyle::Standard,
            user_mode: BarSurfaceMode::Custom,
            user_custom_spec: &custom_spec,
            available_custom_shaders: &available,
            eco_mode: false,
            game_mode: GameModeState::Inactive,
        });
        assert_eq!(resolved_custom.effect, BarSurfaceEffect::EmberFire);
        assert_eq!(resolved_custom.motion, BarMotionMode::Ambient);

        let degraded_eco = resolve_effective_bar_surface(&BarSurfaceResolveContext {
            theme_id: "glacial",
            manifest_spec: None,
            legacy_material: None,
            rendering_style: RenderingStyle::Standard,
            user_mode: BarSurfaceMode::Custom,
            user_custom_spec: &custom_spec,
            available_custom_shaders: &available,
            eco_mode: true,
            game_mode: GameModeState::Inactive,
        });
        assert_eq!(degraded_eco.effect, BarSurfaceEffect::GlassClean);
        assert_eq!(degraded_eco.motion, BarMotionMode::Static);

        let degraded_gaming = resolve_effective_bar_surface(&BarSurfaceResolveContext {
            theme_id: "glacial",
            manifest_spec: None,
            legacy_material: None,
            rendering_style: RenderingStyle::Standard,
            user_mode: BarSurfaceMode::Theme,
            user_custom_spec: &custom_spec,
            available_custom_shaders: &available,
            eco_mode: false,
            game_mode: GameModeState::Active,
        });
        assert_eq!(degraded_gaming.effect, BarSurfaceEffect::GlassClean);

        let missing_shader = BarSurfaceSpec {
            effect: BarSurfaceEffect::CustomShader,
            custom_shader_id: Some(CustomShaderId::new("missing")?),
            ..BarSurfaceSpec::glass_clean()
        };
        let fallback = resolve_effective_bar_surface(&BarSurfaceResolveContext {
            theme_id: "evergreen",
            manifest_spec: None,
            legacy_material: None,
            rendering_style: RenderingStyle::Standard,
            user_mode: BarSurfaceMode::Custom,
            user_custom_spec: &missing_shader,
            available_custom_shaders: &available,
            eco_mode: false,
            game_mode: GameModeState::Inactive,
        });
        assert_eq!(fallback.effect, BarSurfaceEffect::GlassClean);

        let present_shader = BarSurfaceSpec {
            effect: BarSurfaceEffect::CustomShader,
            custom_shader_id: Some(valid_custom_id),
            ..BarSurfaceSpec::glass_clean()
        };
        let loaded = resolve_effective_bar_surface(&BarSurfaceResolveContext {
            theme_id: "evergreen",
            manifest_spec: None,
            legacy_material: None,
            rendering_style: RenderingStyle::Standard,
            user_mode: BarSurfaceMode::Custom,
            user_custom_spec: &present_shader,
            available_custom_shaders: &available,
            eco_mode: false,
            game_mode: GameModeState::Inactive,
        });
        assert_eq!(loaded.effect, BarSurfaceEffect::CustomShader);
        Ok(())
    }

    #[test]
    fn validates_scrim_bounds_and_curated_mappings() -> Result<(), ProtocolError> {
        assert!(BarScrimOpacity::new(49).is_err());
        assert!(BarScrimOpacity::new(96).is_err());
        assert_eq!(BarScrimOpacity::new(82)?.percent(), 82);
        assert_eq!(
            curated_bar_surface_for_theme("glacial", RenderingStyle::Standard).effect,
            BarSurfaceEffect::FrostIce
        );
        assert_eq!(
            curated_bar_surface_for_theme("polar-aurora", RenderingStyle::Standard).effect,
            BarSurfaceEffect::AuroraVeil
        );
        assert_eq!(
            curated_bar_surface_for_theme("abyssal-dive", RenderingStyle::Standard).effect,
            BarSurfaceEffect::OceanCaustics
        );
        assert_eq!(
            curated_bar_surface_for_theme("synthwave-84", RenderingStyle::Standard).effect,
            BarSurfaceEffect::LaserHorizon
        );
        assert_eq!(
            curated_bar_surface_for_theme("gameboy-sage", RenderingStyle::Standard).effect,
            BarSurfaceEffect::LcdMatrix
        );
        assert_eq!(
            curated_bar_surface_for_theme("nordic-snow", RenderingStyle::Standard).effect,
            BarSurfaceEffect::GlassClean
        );
        let parsed: BarSurfaceSpec = serde_json::from_str("{}")?;
        assert_eq!(parsed, BarSurfaceSpec::glass_clean());
        Ok(())
    }
}
