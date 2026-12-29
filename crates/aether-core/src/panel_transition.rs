use aether_protocol::{PanelTransitionPreset, RenderingStyle};

const PIXEL_TOKENS: &[&str] = &["pixel", "retro", "crt", "arcade", "vaporwave", "synthwave"];

const HOLO_TOKENS: &[&str] = &[
    "cyber",
    "blueprint",
    "kernel",
    "terminal",
    "matrix",
    "tron",
    "neon",
    "event-horizon",
    "stellar",
    "obsidian",
    "prog-",
    "monolith",
    "midnight",
];

const INK_TOKENS: &[&str] = &[
    "ukiyo",
    "e-ink",
    "ink",
    "sakura",
    "evergreen",
    "forest",
    "moss",
    "botanical",
    "sunflower",
    "aurora",
    "ocean",
    "coral",
    "meadow",
    "bamboo",
    "zen",
    "lotus",
    "mist",
    "pine",
    "terracotta",
    "dune",
];

#[must_use]
pub fn resolve_panel_transition_preset(
    theme_id: &str,
    explicit: Option<PanelTransitionPreset>,
    rendering_style: RenderingStyle,
) -> PanelTransitionPreset {
    if let Some(preset) = explicit {
        return preset;
    }
    let normalized = theme_id.trim().to_ascii_lowercase();
    if rendering_style == RenderingStyle::PixelArt
        || PIXEL_TOKENS.iter().any(|tok| normalized.contains(tok))
    {
        return PanelTransitionPreset::PixelDissolve;
    }
    if HOLO_TOKENS.iter().any(|tok| normalized.contains(tok)) {
        return PanelTransitionPreset::HoloScan;
    }
    if INK_TOKENS.iter().any(|tok| normalized.contains(tok)) {
        return PanelTransitionPreset::InkWipe;
    }
    PanelTransitionPreset::OrigamiFold
}

#[cfg(test)]
mod tests {
    use aether_protocol::{ActiveState, ThemeManifest};

    use super::*;

    #[test]
    fn resolves_family_defaults_and_honors_explicit_override() {
        assert_eq!(
            resolve_panel_transition_preset("pixel-dungeon", None, RenderingStyle::Standard),
            PanelTransitionPreset::PixelDissolve
        );
        assert_eq!(
            resolve_panel_transition_preset("custom-theme", None, RenderingStyle::PixelArt),
            PanelTransitionPreset::PixelDissolve
        );
        assert_eq!(
            resolve_panel_transition_preset("event-horizon", None, RenderingStyle::Standard),
            PanelTransitionPreset::HoloScan
        );
        assert_eq!(
            resolve_panel_transition_preset("prog-prism", None, RenderingStyle::Standard),
            PanelTransitionPreset::HoloScan
        );
        assert_eq!(
            resolve_panel_transition_preset("e-ink-paper", None, RenderingStyle::Standard),
            PanelTransitionPreset::InkWipe
        );
        assert_eq!(
            resolve_panel_transition_preset("evergreen", None, RenderingStyle::Standard),
            PanelTransitionPreset::InkWipe
        );
        assert_eq!(
            resolve_panel_transition_preset("cottage-berry", None, RenderingStyle::Standard),
            PanelTransitionPreset::OrigamiFold
        );
        assert_eq!(
            resolve_panel_transition_preset(
                "evergreen",
                Some(PanelTransitionPreset::HoloScan),
                RenderingStyle::Standard
            ),
            PanelTransitionPreset::HoloScan
        );
    }

    #[test]
    fn serde_default_preserves_backwards_compatibility_for_manifest_and_state()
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
        assert_eq!(
            parsed_state.panel_transition,
            PanelTransitionPreset::OrigamiFold
        );

        let manifest_without = serde_json::json!({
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
        let parsed_without: ThemeManifest = serde_json::from_value(manifest_without)?;
        assert_eq!(parsed_without.panel_transition, None);

        let manifest_with = serde_json::json!({
            "schema_version": 2,
            "id": "cyber-grid",
            "name": "Cyber Grid",
            "author": "Aether",
            "version": "1.0.0",
            "mode": "dark",
            "panel_transition": "holo_scan",
            "color_strategy": "oklch_apca",
            "default_wallpaper": "wallpapers/main.jpg",
            "geometry": { "rounding": 12, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "physics": { "bezier": [0.22, 1.0, 0.36, 1.0], "duration_ms": 200 },
            "effects": { "blur_enabled": true, "blur_size": 6, "blur_passes": 2 }
        });
        let parsed_with: ThemeManifest = serde_json::from_value(manifest_with)?;
        assert_eq!(
            parsed_with.panel_transition,
            Some(PanelTransitionPreset::HoloScan)
        );
        Ok(())
    }
}
