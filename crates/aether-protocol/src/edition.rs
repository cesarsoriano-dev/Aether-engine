use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
pub enum EditionId {
    #[default]
    Hyprland,
    Niri,
    Sway,
    SwayFx,
    River,
    Labwc,
    Mangowc,
    I3,
    Bspwm,
    Openbox,
    Qtile,
    Awesome,
}

impl EditionId {
    pub const ALL: [Self; 12] = [
        Self::Hyprland,
        Self::Niri,
        Self::Sway,
        Self::SwayFx,
        Self::River,
        Self::Labwc,
        Self::Mangowc,
        Self::I3,
        Self::Bspwm,
        Self::Openbox,
        Self::Qtile,
        Self::Awesome,
    ];

    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Hyprland => "aether-hy",
            Self::Niri => "aether-niri",
            Self::Sway => "aether-sway",
            Self::SwayFx => "aether-swayfx",
            Self::River => "aether-river",
            Self::Labwc => "aether-labwc",
            Self::Mangowc => "aether-mangowc",
            Self::I3 => "aether-i3",
            Self::Bspwm => "aether-bspwm",
            Self::Openbox => "aether-openbox",
            Self::Qtile => "aether-qtile",
            Self::Awesome => "aether-awesome",
        }
    }

    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        let normalized = slug.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|edition| edition.slug() == normalized)
    }

    #[must_use]
    pub const fn tier(self) -> EditionTier {
        match self {
            Self::Hyprland | Self::Niri | Self::Sway | Self::SwayFx => {
                EditionTier::Tier1FullWayland
            }
            Self::River | Self::Labwc | Self::Mangowc => EditionTier::Tier2WlrootsWayland,
            Self::I3 | Self::Bspwm | Self::Openbox | Self::Qtile | Self::Awesome => {
                EditionTier::Tier3ThemeBridge
            }
        }
    }
}

impl fmt::Display for EditionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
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
pub enum EditionTier {
    #[default]
    Tier1FullWayland,
    Tier2WlrootsWayland,
    Tier3ThemeBridge,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkspacePhilosophy {
    #[default]
    NumericPills,
    ScrollableColumns,
    BindingModeAndLayouts,
    BitmaskTags,
    StackingTaskbar,
    MasterStackTags,
    ExternalNativeBar,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DockPhilosophy {
    #[default]
    IntellihideFloating,
    DisabledByDefault,
    MinimalTaskbar,
    ExternalNative,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BarPhilosophy {
    #[default]
    FloatingIslands,
    EdgeRibbon,
    CompactKeyboardFirst,
    StackingPanel,
    UltraMinimalTags,
    ExternalNative,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MotionLanguage {
    #[default]
    CinematicSpring,
    HorizontalGlide,
    CrispInstant,
    SubtleFade,
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SurfacePhilosophy {
    #[default]
    GlassBlur,
    CrispFlat,
    AdaptiveGlass,
    NativeCompositor,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EditionCapabilities {
    #[serde(default)]
    pub layer_shell: bool,
    #[serde(default)]
    pub blur: bool,
    #[serde(default)]
    pub hyprcursor: bool,
    #[serde(default)]
    pub native_ipc_theme: bool,
    #[serde(default)]
    pub external_bar_preserved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EditionProfile {
    #[serde(default)]
    pub id: EditionId,
    #[serde(default = "default_edition_slug")]
    pub slug: String,
    #[serde(default)]
    pub tier: EditionTier,
    #[serde(default)]
    pub workspace: WorkspacePhilosophy,
    #[serde(default)]
    pub dock: DockPhilosophy,
    #[serde(default)]
    pub bar: BarPhilosophy,
    #[serde(default)]
    pub motion: MotionLanguage,
    #[serde(default)]
    pub surface: SurfacePhilosophy,
    #[serde(default)]
    pub capabilities: EditionCapabilities,
}

fn default_edition_slug() -> String {
    EditionId::default().slug().to_owned()
}

impl Default for EditionProfile {
    fn default() -> Self {
        let id = EditionId::default();
        Self {
            id,
            slug: id.slug().to_owned(),
            tier: id.tier(),
            workspace: WorkspacePhilosophy::default(),
            dock: DockPhilosophy::default(),
            bar: BarPhilosophy::default(),
            motion: MotionLanguage::default(),
            surface: SurfacePhilosophy::default(),
            capabilities: EditionCapabilities::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn edition_profile_round_trips_json_cleanly() -> Result<(), serde_json::Error> {
        let profile = EditionProfile {
            id: EditionId::Niri,
            slug: EditionId::Niri.slug().to_owned(),
            tier: EditionId::Niri.tier(),
            workspace: WorkspacePhilosophy::ScrollableColumns,
            dock: DockPhilosophy::IntellihideFloating,
            bar: BarPhilosophy::EdgeRibbon,
            motion: MotionLanguage::HorizontalGlide,
            surface: SurfacePhilosophy::AdaptiveGlass,
            capabilities: EditionCapabilities {
                layer_shell: true,
                blur: false,
                hyprcursor: false,
                native_ipc_theme: true,
                external_bar_preserved: false,
            },
        };
        let encoded = serde_json::to_string(&profile)?;
        let decoded: EditionProfile = serde_json::from_str(&encoded)?;
        assert_eq!(decoded, profile);
        Ok(())
    }

    #[test]
    fn edition_profile_serde_default_handles_empty_and_partial_json()
    -> Result<(), serde_json::Error> {
        let empty: EditionProfile = serde_json::from_str("{}")?;
        assert_eq!(empty, EditionProfile::default());
        assert_eq!(empty.id, EditionId::Hyprland);
        assert_eq!(empty.slug, "aether-hy");
        assert_eq!(empty.tier, EditionTier::Tier1FullWayland);

        let partial: EditionProfile =
            serde_json::from_str(r#"{"id":"river","workspace":"bitmask_tags"}"#)?;
        assert_eq!(partial.id, EditionId::River);
        assert_eq!(partial.workspace, WorkspacePhilosophy::BitmaskTags);
        assert_eq!(partial.bar, BarPhilosophy::FloatingIslands);
        assert!(!partial.capabilities.layer_shell);
        Ok(())
    }

    #[test]
    fn all_edition_ids_have_unique_kebab_slugs_and_exclude_dwm() {
        let mut slugs = BTreeSet::new();
        for id in EditionId::ALL {
            let slug = id.slug();
            assert!(slug.starts_with("aether-"));
            assert!(!slug.contains("dwm"));
            assert!(
                slug.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            );
            assert!(slugs.insert(slug));
            assert_eq!(EditionId::from_slug(slug), Some(id));
        }
        assert_eq!(slugs.len(), EditionId::ALL.len());
        assert_eq!(EditionId::from_slug("aether-dwm"), None);
    }
}
