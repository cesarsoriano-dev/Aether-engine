use aether_protocol::{ClockSilhouetteStyle, RenderingStyle};

const PIXEL_THEMES: &[&str] = &[
    "pixel-dungeon",
    "pixel-lofi",
    "gameboy-sage",
    "pixel-arcade",
    "pixel-valley",
    "pixel",
    "retro",
    "gameboy",
    "arcade",
];

const SEAL_THEMES: &[&str] = &[
    "dark-academia",
    "kintsugi-lacquer",
    "sparta",
    "espresso-craft",
    "academia",
    "kintsugi",
    "espresso",
];

const PRISM_THEMES: &[&str] = &[
    "obsidian-eden",
    "event-horizon",
    "bismuth-paradox",
    "deep-cosmos",
    "obsidian",
    "horizon",
    "bismuth",
    "cosmos",
    "cyber",
    "prog-",
    "monolith",
];

const SCALLOP_THEMES: &[&str] = &[
    "matcha-latte",
    "strawberry-milk",
    "peach-cloud",
    "cottage",
    "cozy",
    "sakura",
    "sunflower",
];

#[must_use]
pub fn resolve_clock_silhouette(
    theme_id: &str,
    configured: ClockSilhouetteStyle,
    rendering_style: RenderingStyle,
    is_light: bool,
) -> ClockSilhouetteStyle {
    if configured != ClockSilhouetteStyle::Auto {
        return configured;
    }
    let normalized = theme_id.trim().to_ascii_lowercase();
    if rendering_style == RenderingStyle::PixelArt
        || PIXEL_THEMES.iter().any(|tok| normalized.contains(tok))
    {
        return ClockSilhouetteStyle::PixelBubble;
    }
    if SEAL_THEMES.iter().any(|tok| normalized.contains(tok)) {
        return ClockSilhouetteStyle::Seal;
    }
    if PRISM_THEMES.iter().any(|tok| normalized.contains(tok)) {
        return ClockSilhouetteStyle::Prism;
    }
    if SCALLOP_THEMES.iter().any(|tok| normalized.contains(tok)) || is_light {
        return ClockSilhouetteStyle::Scallop;
    }
    ClockSilhouetteStyle::Prism
}

#[cfg(test)]
mod tests {
    use aether_protocol::{ActiveState, ClockWidgetConfig};

    use super::*;

    #[test]
    fn maps_theme_families_deterministically() {
        use ClockSilhouetteStyle as S;
        use RenderingStyle as R;
        let cases = [
            ("matcha-latte", S::Auto, R::Standard, true, S::Scallop),
            ("strawberry-milk", S::Auto, R::Standard, true, S::Scallop),
            ("peach-cloud", S::Auto, R::Standard, true, S::Scallop),
            ("dark-academia", S::Auto, R::Standard, false, S::Seal),
            ("kintsugi-lacquer", S::Auto, R::Standard, false, S::Seal),
            ("sparta", S::Auto, R::Standard, false, S::Seal),
            ("espresso-craft", S::Auto, R::Standard, false, S::Seal),
            ("obsidian-eden", S::Auto, R::Standard, false, S::Prism),
            ("event-horizon", S::Auto, R::Standard, false, S::Prism),
            ("bismuth-paradox", S::Auto, R::Standard, false, S::Prism),
            ("deep-cosmos", S::Auto, R::Standard, false, S::Prism),
            ("pixel-dungeon", S::Auto, R::Standard, false, S::PixelBubble),
            ("gameboy-sage", S::Auto, R::Standard, true, S::PixelBubble),
            ("evergreen", S::None, R::Standard, false, S::None),
        ];
        for (theme, cfg, style, is_light, expected) in cases {
            assert_eq!(
                resolve_clock_silhouette(theme, cfg, style, is_light),
                expected
            );
        }
    }

    #[test]
    fn serde_defaults_clock_silhouette_to_auto() -> Result<(), Box<dyn std::error::Error>> {
        let legacy_cfg = serde_json::json!({
            "enabled": "enabled",
            "anchor": "top_right",
            "scale": 100,
            "format": "hour24"
        });
        let parsed_cfg: ClockWidgetConfig = serde_json::from_value(legacy_cfg)?;
        assert_eq!(parsed_cfg.silhouette, ClockSilhouetteStyle::Auto);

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
            parsed_state.resolved_clock_silhouette,
            ClockSilhouetteStyle::Auto
        );
        Ok(())
    }
}
