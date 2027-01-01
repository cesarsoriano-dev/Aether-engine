use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::manifest::{PanelTransitionPreset, SurfaceGrainPreset, ThemeMode};

pub const STUDIO_LIVE_PREVIEW_DEFAULT_SECS: u8 = 15;
pub const STUDIO_LIVE_PREVIEW_MAX_SECS: u8 = 30;
pub const STUDIO_APCA_PASS_TENTHS: u32 = 750;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StudioPaletteVariant {
    #[default]
    Balanced,
    Vibrant,
    Soft,
}

impl StudioPaletteVariant {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Balanced => "balanced",
            Self::Vibrant => "vibrant",
            Self::Soft => "soft",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StudioThemeDraft {
    pub name: String,
    pub theme_id: String,
    pub mode: ThemeMode,
    pub wallpaper_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_wallpaper_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pet_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetch_path: Option<String>,
    #[serde(default)]
    pub reuse_pet_for_fetch: bool,
    #[serde(default)]
    pub pixel_art: bool,
    #[serde(default)]
    pub variant: StudioPaletteVariant,
    #[serde(default)]
    pub seed_hex: String,
    #[serde(default)]
    pub primary_hex: String,
    #[serde(default)]
    pub surface_hex: String,
    #[serde(default)]
    pub foreground_hex: String,
    #[serde(default)]
    pub panel_transition: PanelTransitionPreset,
    #[serde(default)]
    pub surface_grain: SurfaceGrainPreset,
    #[serde(default)]
    pub audio_profile: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StudioPaletteCandidatePayload {
    pub variant: StudioPaletteVariant,
    pub seed_hex: String,
    pub primary_hex: String,
    pub surface_hex: String,
    pub foreground_hex: String,
    pub apca_lc_tenths: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StudioApcaStatusPayload {
    pub foreground_hex: String,
    pub surface_hex: String,
    pub apca_lc_tenths: u32,
    pub passes: bool,
    pub fixed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StudioQuotaReportPayload {
    pub total_bytes: u64,
    pub max_bytes: u64,
    pub file_count: u32,
    pub max_files: u32,
    pub symlink_count: u32,
    pub within_budget: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StudioLivePreviewStatePayload {
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_theme_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_theme_id: Option<String>,
    #[serde(default)]
    pub remaining_secs: u8,
    #[serde(default)]
    pub reverted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StudioActionReportPayload {
    pub ok: bool,
    pub theme_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256_hex: Option<String>,
    pub file_count: u32,
    pub unpacked_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
