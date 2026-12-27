use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LauncherStyle {
    #[default]
    Classic,
    Spotlight,
    Categories,
    Dock,
    SmartList,
    Carousel,
    Compact,
    Modular,
}

impl LauncherStyle {
    pub const ALL: [LauncherStyle; 8] = [
        LauncherStyle::Classic,
        LauncherStyle::Spotlight,
        LauncherStyle::Categories,
        LauncherStyle::Dock,
        LauncherStyle::SmartList,
        LauncherStyle::Carousel,
        LauncherStyle::Compact,
        LauncherStyle::Modular,
    ];

    #[must_use]
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Spotlight => "spotlight",
            Self::Categories => "categories",
            Self::Dock => "dock",
            Self::SmartList => "smart-list",
            Self::Carousel => "carousel",
            Self::Compact => "compact",
            Self::Modular => "modular",
        }
    }
}

impl FromStr for LauncherStyle {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "classic" => Ok(Self::Classic),
            "spotlight" => Ok(Self::Spotlight),
            "categories" => Ok(Self::Categories),
            "dock" => Ok(Self::Dock),
            "smart-list" | "smartlist" => Ok(Self::SmartList),
            "carousel" => Ok(Self::Carousel),
            "compact" => Ok(Self::Compact),
            "modular" => Ok(Self::Modular),
            other => Err(ProtocolError::InvalidLauncherStyle(other.to_owned())),
        }
    }
}

impl fmt::Display for LauncherStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_token())
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LauncherModularBlockId {
    #[default]
    Favorites,
    Recents,
    Categories,
    Recommended,
    System,
}

impl LauncherModularBlockId {
    pub const ALL: [LauncherModularBlockId; 5] = [
        LauncherModularBlockId::Favorites,
        LauncherModularBlockId::Recents,
        LauncherModularBlockId::Categories,
        LauncherModularBlockId::Recommended,
        LauncherModularBlockId::System,
    ];
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LauncherBlockSize {
    #[default]
    Compact,
    List,
    #[serde(rename = "grid_2_col")]
    Grid2Col,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LauncherModularBlockConfig {
    pub id: LauncherModularBlockId,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub size: LauncherBlockSize,
}

const fn default_true() -> bool {
    true
}

impl LauncherModularBlockConfig {
    #[must_use]
    pub const fn new(id: LauncherModularBlockId, visible: bool, size: LauncherBlockSize) -> Self {
        Self { id, visible, size }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct LauncherModularConfig {
    pub blocks: Vec<LauncherModularBlockConfig>,
}

impl Default for LauncherModularConfig {
    fn default() -> Self {
        Self {
            blocks: default_modular_blocks(),
        }
    }
}

#[must_use]
pub fn default_modular_blocks() -> Vec<LauncherModularBlockConfig> {
    vec![
        LauncherModularBlockConfig::new(
            LauncherModularBlockId::Favorites,
            true,
            LauncherBlockSize::Grid2Col,
        ),
        LauncherModularBlockConfig::new(
            LauncherModularBlockId::Recents,
            true,
            LauncherBlockSize::List,
        ),
        LauncherModularBlockConfig::new(
            LauncherModularBlockId::Categories,
            true,
            LauncherBlockSize::Grid2Col,
        ),
        LauncherModularBlockConfig::new(
            LauncherModularBlockId::Recommended,
            true,
            LauncherBlockSize::List,
        ),
        LauncherModularBlockConfig::new(
            LauncherModularBlockId::System,
            true,
            LauncherBlockSize::Compact,
        ),
    ]
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LauncherUsageEntry {
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub last_launched_unix: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_displays_every_style_token() {
        for style in LauncherStyle::ALL {
            let token = style.as_token();
            assert_eq!(token.parse::<LauncherStyle>().ok(), Some(style));
            assert_eq!(style.to_string(), token);
        }
        assert_eq!(
            "smartlist".parse::<LauncherStyle>().ok(),
            Some(LauncherStyle::SmartList)
        );
    }

    #[test]
    fn rejects_unknown_style_token() {
        assert!(matches!(
            "unknown".parse::<LauncherStyle>(),
            Err(ProtocolError::InvalidLauncherStyle(_))
        ));
    }

    #[test]
    fn serializes_style_as_kebab_case() {
        assert_eq!(
            serde_json::to_string(&LauncherStyle::SmartList)
                .ok()
                .as_deref(),
            Some("\"smart-list\"")
        );
        assert_eq!(
            serde_json::to_string(&LauncherBlockSize::Grid2Col)
                .ok()
                .as_deref(),
            Some("\"grid_2_col\"")
        );
    }

    #[test]
    fn modular_config_defaults_to_five_visible_blocks() {
        let config = LauncherModularConfig::default();
        assert_eq!(config.blocks.len(), 5);
        assert!(config.blocks.iter().all(|b| b.visible));
    }

    #[test]
    fn modular_config_deserializes_missing_blocks_field() -> Result<(), Box<dyn std::error::Error>>
    {
        let parsed: LauncherModularConfig = serde_json::from_str("{}")?;
        assert_eq!(parsed, LauncherModularConfig::default());
        Ok(())
    }
}
