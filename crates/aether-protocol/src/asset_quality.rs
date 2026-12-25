use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetQualityProfile {
    Lite,
    #[default]
    Ultra,
}

impl AssetQualityProfile {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lite => "lite",
            Self::Ultra => "ultra",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AssetQualityStatusPayload {
    pub profile: AssetQualityProfile,
    pub max_width_px: u32,
    pub max_height_px: u32,
    pub target_theme_mib: u32,
    pub estimated_catalog_mib: u64,
    pub installed_theme_count: u32,
    pub code: String,
    pub message: String,
}
