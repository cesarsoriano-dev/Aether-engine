use aether_protocol::{
    ClockSilhouetteStyle, MotionLanguage, PanelTransitionPreset, RenderingStyle,
    SurfaceGrainPreset, ThemeMode,
};

use crate::clock_silhouette::resolve_clock_silhouette;
use crate::panel_transition::resolve_panel_transition_preset;
use crate::surface_grain::{
    clamp_surface_grain_opacity, resolve_surface_grain as resolve_grain_milli,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereBundle {
    pub panel_transition: Option<PanelTransitionPreset>,
    pub surface_grain: SurfaceGrainPreset,
    pub surface_grain_opacity: f32,
    pub clock_silhouette: ClockSilhouetteStyle,
}

#[must_use]
pub fn resolve_panel_transition(
    manifest_override: Option<PanelTransitionPreset>,
    theme_id: &str,
    rendering_style: RenderingStyle,
    motion_language: MotionLanguage,
    eco_mode: bool,
) -> Option<PanelTransitionPreset> {
    if eco_mode || motion_language == MotionLanguage::CrispInstant {
        return None;
    }
    Some(resolve_panel_transition_preset(
        theme_id,
        manifest_override,
        rendering_style,
    ))
}

#[must_use]
pub fn resolve_surface_grain_clamped(
    manifest_override: Option<SurfaceGrainPreset>,
    opacity_override: Option<f32>,
    theme_id: &str,
    rendering_style: RenderingStyle,
) -> (SurfaceGrainPreset, f32) {
    let (preset, milli) = resolve_grain_milli(
        theme_id,
        manifest_override,
        opacity_override,
        rendering_style,
    );
    (
        preset,
        clamp_surface_grain_opacity(f32::from(milli) / 1000.0),
    )
}

#[must_use]
pub fn resolve_clock_silhouette_for_mode(
    user_override: ClockSilhouetteStyle,
    theme_id: &str,
    rendering_style: RenderingStyle,
    mode: ThemeMode,
) -> ClockSilhouetteStyle {
    resolve_clock_silhouette(
        theme_id,
        user_override,
        rendering_style,
        mode == ThemeMode::Light,
    )
}

#[must_use]
pub fn resolve_atmosphere(
    theme_id: &str,
    rendering_style: RenderingStyle,
    mode: ThemeMode,
    motion_language: MotionLanguage,
    eco_mode: bool,
) -> AtmosphereBundle {
    let (surface_grain, surface_grain_opacity) =
        resolve_surface_grain_clamped(None, None, theme_id, rendering_style);
    AtmosphereBundle {
        panel_transition: resolve_panel_transition(
            None,
            theme_id,
            rendering_style,
            motion_language,
            eco_mode,
        ),
        surface_grain,
        surface_grain_opacity,
        clock_silhouette: resolve_clock_silhouette_for_mode(
            ClockSilhouetteStyle::Auto,
            theme_id,
            rendering_style,
            mode,
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use aether_protocol::ThemeManifest;

    use super::*;
    use crate::theme_catalog::load_theme_registry;

    #[test]
    fn manifest_omission_preserves_backward_compatibility() -> Result<(), Box<dyn std::error::Error>>
    {
        let raw = serde_json::json!({
            "schema_version": 2,
            "id": "evergreen",
            "name": "Evergreen",
            "author": "Aether",
            "version": "1.0.0",
            "mode": "dark",
            "color_strategy": "oklch_apca",
            "default_wallpaper": "wallpapers/main.jpg",
            "geometry": { "rounding": 12, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "physics": { "bezier": [0.22, 1.0, 0.36, 1.0], "duration_ms": 200 },
            "effects": { "blur_enabled": true, "blur_size": 6, "blur_passes": 2 }
        });
        let manifest: ThemeManifest = serde_json::from_value(raw)?;
        assert_eq!(manifest.panel_transition, None);
        assert_eq!(manifest.surface_grain, None);
        assert_eq!(manifest.surface_grain_opacity, None);
        Ok(())
    }

    #[test]
    fn clamps_surface_grain_opacity_strictly() {
        let (_, low) =
            resolve_surface_grain_clamped(None, Some(-1.0), "evergreen", RenderingStyle::Standard);
        let (_, high) =
            resolve_surface_grain_clamped(None, Some(0.5), "evergreen", RenderingStyle::Standard);
        let (_, nan) = resolve_surface_grain_clamped(
            None,
            Some(f32::NAN),
            "evergreen",
            RenderingStyle::Standard,
        );
        assert_eq!(low, 0.0);
        assert_eq!(high, 0.06);
        assert_eq!(nan, 0.0);
    }

    #[test]
    fn bypasses_panel_transition_on_eco_mode_and_crisp_instant() {
        assert_eq!(
            resolve_panel_transition(
                Some(PanelTransitionPreset::HoloScan),
                "event-horizon",
                RenderingStyle::Standard,
                MotionLanguage::CinematicSpring,
                true,
            ),
            None
        );
        assert_eq!(
            resolve_panel_transition(
                Some(PanelTransitionPreset::InkWipe),
                "ukiyo-ink",
                RenderingStyle::Standard,
                MotionLanguage::CrispInstant,
                false,
            ),
            None
        );
    }

    #[test]
    fn resolves_representative_transition_presets() {
        assert_eq!(
            resolve_panel_transition(
                None,
                "pixel-dungeon",
                RenderingStyle::Standard,
                MotionLanguage::CinematicSpring,
                false,
            ),
            Some(PanelTransitionPreset::PixelDissolve)
        );
        assert_eq!(
            resolve_panel_transition(
                None,
                "ukiyo-ink",
                RenderingStyle::Standard,
                MotionLanguage::CinematicSpring,
                false,
            ),
            Some(PanelTransitionPreset::InkWipe)
        );
        assert_eq!(
            resolve_panel_transition(
                None,
                "cottage-berry",
                RenderingStyle::Standard,
                MotionLanguage::CinematicSpring,
                false,
            ),
            Some(PanelTransitionPreset::OrigamiFold)
        );
        assert_eq!(
            resolve_panel_transition(
                None,
                "event-horizon",
                RenderingStyle::Standard,
                MotionLanguage::CinematicSpring,
                false,
            ),
            Some(PanelTransitionPreset::HoloScan)
        );
    }

    #[test]
    fn resolves_clock_silhouettes_by_family_and_override() {
        use ClockSilhouetteStyle as S;
        assert_eq!(
            resolve_clock_silhouette_for_mode(
                S::Auto,
                "matcha-latte",
                RenderingStyle::Standard,
                ThemeMode::Light
            ),
            S::Scallop
        );
        assert_eq!(
            resolve_clock_silhouette_for_mode(
                S::Auto,
                "kintsugi-lacquer",
                RenderingStyle::Standard,
                ThemeMode::Dark
            ),
            S::Seal
        );
        assert_eq!(
            resolve_clock_silhouette_for_mode(
                S::Auto,
                "obsidian-eden",
                RenderingStyle::Standard,
                ThemeMode::Dark
            ),
            S::Prism
        );
        assert_eq!(
            resolve_clock_silhouette_for_mode(
                S::Auto,
                "pixel-lofi",
                RenderingStyle::Standard,
                ThemeMode::Dark
            ),
            S::PixelBubble
        );
        assert_eq!(
            resolve_clock_silhouette_for_mode(
                S::None,
                "pixel-lofi",
                RenderingStyle::PixelArt,
                ThemeMode::Dark
            ),
            S::None
        );
    }

    #[test]
    fn resolves_all_53_official_themes_within_opacity_bounds()
    -> Result<(), Box<dyn std::error::Error>> {
        let registry_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/registry.json");
        let registry = load_theme_registry(&registry_path)?;
        assert_eq!(registry.themes.len(), 53);
        for entry in &registry.themes {
            let mode = if entry.mode.eq_ignore_ascii_case("light") {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            };
            let bundle = resolve_atmosphere(
                &entry.id,
                RenderingStyle::Standard,
                mode,
                MotionLanguage::CinematicSpring,
                false,
            );
            assert!((0.0..=0.06).contains(&bundle.surface_grain_opacity));
            assert_ne!(bundle.clock_silhouette, ClockSilhouetteStyle::Auto);
            assert!(bundle.panel_transition.is_some());
        }
        Ok(())
    }
}
