use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GlassModeOverride {
    #[default]
    Auto,
    Blur,
    Solid,
}

impl GlassModeOverride {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Blur => "blur",
            Self::Solid => "solid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EffectiveGlassMode {
    #[default]
    RealBlur,
    TranslucentTinted,
    SolidApcaFallback,
}

impl EffectiveGlassMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RealBlur => "real_blur",
            Self::TranslucentTinted => "translucent_tinted",
            Self::SolidApcaFallback => "solid_apca_fallback",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GlassSurfaceAlpha {
    pub surface_top_pct: u8,
    pub surface_bottom_pct: u8,
    pub popover_top_pct: u8,
    pub popover_bottom_pct: u8,
    pub bar_bg_pct: u8,
    pub pill_bg_pct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct GlassRuntimeState {
    #[serde(default)]
    pub override_mode: GlassModeOverride,
    #[serde(default)]
    pub effective_mode: EffectiveGlassMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GlassStatusPayload {
    pub override_mode: GlassModeOverride,
    pub effective_mode: EffectiveGlassMode,
    pub compositor_supports_blur: bool,
    pub blur_enabled: bool,
    pub software_renderer: bool,
    pub eco_mode: bool,
    pub alpha: GlassSurfaceAlpha,
    pub code: String,
    pub message: String,
}
