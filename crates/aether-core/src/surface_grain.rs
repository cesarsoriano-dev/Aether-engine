use aether_protocol::{RenderingStyle, SurfaceGrainPreset};

pub const MIN_SURFACE_GRAIN_OPACITY: f32 = 0.0;
pub const MAX_SURFACE_GRAIN_OPACITY: f32 = 0.06;
pub const MAX_SURFACE_GRAIN_OPACITY_MILLI: u16 = 60;

const PIXEL_TOKENS: &[&str] = &["pixel", "retro", "crt", "arcade", "vaporwave", "synthwave"];

const PAPER_TOKENS: &[&str] = &[
    "e-ink",
    "ukiyo",
    "cozy",
    "cottage",
    "paper",
    "sakura",
    "evergreen",
    "forest",
    "botanical",
    "sunflower",
    "terracotta",
    "meadow",
    "bamboo",
    "zen",
    "lotus",
    "moss",
    "dune",
];

#[must_use]
pub fn clamp_surface_grain_opacity(raw: f32) -> f32 {
    if !raw.is_finite() {
        return MIN_SURFACE_GRAIN_OPACITY;
    }
    raw.clamp(MIN_SURFACE_GRAIN_OPACITY, MAX_SURFACE_GRAIN_OPACITY)
}

#[must_use]
pub fn surface_grain_opacity_milli(raw: f32) -> u16 {
    let clamped = clamp_surface_grain_opacity(raw);
    let rounded = (clamped * 1000.0).round();
    if !rounded.is_finite() || rounded <= 0.0 {
        0
    } else if rounded >= f32::from(MAX_SURFACE_GRAIN_OPACITY_MILLI) {
        MAX_SURFACE_GRAIN_OPACITY_MILLI
    } else {
        rounded as u16
    }
}

#[must_use]
pub fn resolve_surface_grain(
    theme_id: &str,
    explicit_preset: Option<SurfaceGrainPreset>,
    explicit_opacity: Option<f32>,
    rendering_style: RenderingStyle,
) -> (SurfaceGrainPreset, u16) {
    let normalized = theme_id.trim().to_ascii_lowercase();
    let (default_preset, default_opacity) = if rendering_style == RenderingStyle::PixelArt
        || PIXEL_TOKENS.iter().any(|tok| normalized.contains(tok))
    {
        (SurfaceGrainPreset::BayerDither, 0.04)
    } else if PAPER_TOKENS.iter().any(|tok| normalized.contains(tok)) {
        (SurfaceGrainPreset::PaperFiber, 0.045)
    } else {
        (SurfaceGrainPreset::FilmSubtle, 0.03)
    };

    let preset = explicit_preset.unwrap_or(default_preset);
    if preset == SurfaceGrainPreset::None {
        return (SurfaceGrainPreset::None, 0);
    }
    let opacity = explicit_opacity.unwrap_or(default_opacity);
    (preset, surface_grain_opacity_milli(opacity))
}

#[cfg(test)]
mod tests {
    use aether_protocol::{ActiveState, ThemeManifest};

    use super::*;

    #[test]
    fn clamps_grain_opacity_within_zero_to_six_percent() {
        assert_eq!(clamp_surface_grain_opacity(-0.5), 0.0);
        assert_eq!(clamp_surface_grain_opacity(f32::NAN), 0.0);
        assert_eq!(clamp_surface_grain_opacity(f32::INFINITY), 0.0);
        assert_eq!(clamp_surface_grain_opacity(0.035), 0.035);
        assert_eq!(clamp_surface_grain_opacity(0.25), 0.06);
        assert_eq!(surface_grain_opacity_milli(0.045), 45);
        assert_eq!(surface_grain_opacity_milli(0.99), 60);
    }

    #[test]
    fn resolves_family_defaults_and_honors_overrides() {
        assert_eq!(
            resolve_surface_grain("pixel-lofi", None, None, RenderingStyle::Standard),
            (SurfaceGrainPreset::BayerDither, 40)
        );
        assert_eq!(
            resolve_surface_grain("custom", None, None, RenderingStyle::PixelArt),
            (SurfaceGrainPreset::BayerDither, 40)
        );
        assert_eq!(
            resolve_surface_grain("e-ink-paper", None, None, RenderingStyle::Standard),
            (SurfaceGrainPreset::PaperFiber, 45)
        );
        assert_eq!(
            resolve_surface_grain("event-horizon", None, None, RenderingStyle::Standard),
            (SurfaceGrainPreset::FilmSubtle, 30)
        );
        assert_eq!(
            resolve_surface_grain(
                "evergreen",
                Some(SurfaceGrainPreset::None),
                Some(0.05),
                RenderingStyle::Standard
            ),
            (SurfaceGrainPreset::None, 0)
        );
        assert_eq!(
            resolve_surface_grain(
                "evergreen",
                Some(SurfaceGrainPreset::FilmSubtle),
                Some(0.5),
                RenderingStyle::Standard
            ),
            (SurfaceGrainPreset::FilmSubtle, 60)
        );
    }

    #[test]
    fn serde_default_parses_legacy_manifest_and_active_state()
    -> Result<(), Box<dyn std::error::Error>> {
        let legacy_state = serde_json::json!({
            "protocol_version": aether_protocol::IPC_PROTOCOL_VERSION,
            "state_revision": 1,
            "active_theme": "evergreen",
            "mode": "dark",
            "accent_color": "#4c9a6e",
            "wallpapers": {}
        });
        let parsed_state: ActiveState = serde_json::from_value(legacy_state)?;
        assert_eq!(parsed_state.surface_grain, SurfaceGrainPreset::FilmSubtle);
        assert_eq!(parsed_state.surface_grain_opacity_milli, 30);

        let manifest_with = serde_json::json!({
            "schema_version": 2,
            "id": "e-ink-paper",
            "name": "E-Ink Paper",
            "author": "Aether",
            "version": "1.0.0",
            "mode": "light",
            "surface_grain": "paper_fiber",
            "surface_grain_opacity": 0.05,
            "color_strategy": "oklch_apca",
            "default_wallpaper": "wallpapers/main.jpg",
            "geometry": { "rounding": 12, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "physics": { "bezier": [0.22, 1.0, 0.36, 1.0], "duration_ms": 200 },
            "effects": { "blur_enabled": true, "blur_size": 6, "blur_passes": 2 }
        });
        let parsed: ThemeManifest = serde_json::from_value(manifest_with)?;
        assert_eq!(parsed.surface_grain, Some(SurfaceGrainPreset::PaperFiber));
        assert_eq!(parsed.surface_grain_opacity, Some(0.05));
        Ok(())
    }
}
