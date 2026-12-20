//! Declarative theme manifest v2 contract and JSON Schema generation.

use schemars::{JsonSchema, schema::RootSchema, schema_for};
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;
use crate::settings::{CursorThemeName, PetAssetPath, ThemeWidgetsProfile};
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
    pub color_strategy: ColorStrategy,
    pub default_wallpaper: SafeRelativePath,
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
