use aether_protocol::{EffectiveGlassMode, GlassModeOverride, GlassSurfaceAlpha};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlassCapabilityInputs {
    pub compositor_supports_blur: bool,
    pub blur_enabled: bool,
    pub software_renderer: bool,
    pub eco_mode: bool,
    pub user_override: GlassModeOverride,
}

#[must_use]
pub const fn resolve_glass_mode(inputs: GlassCapabilityInputs) -> EffectiveGlassMode {
    match inputs.user_override {
        GlassModeOverride::Solid => EffectiveGlassMode::SolidApcaFallback,
        GlassModeOverride::Blur => {
            if inputs.software_renderer {
                EffectiveGlassMode::TranslucentTinted
            } else {
                EffectiveGlassMode::RealBlur
            }
        }
        GlassModeOverride::Auto => {
            if inputs.software_renderer {
                EffectiveGlassMode::SolidApcaFallback
            } else if inputs.compositor_supports_blur && inputs.blur_enabled && !inputs.eco_mode {
                EffectiveGlassMode::RealBlur
            } else if !inputs.eco_mode && inputs.compositor_supports_blur {
                EffectiveGlassMode::TranslucentTinted
            } else {
                EffectiveGlassMode::SolidApcaFallback
            }
        }
    }
}

#[must_use]
pub const fn glass_surface_alpha(mode: EffectiveGlassMode) -> GlassSurfaceAlpha {
    match mode {
        EffectiveGlassMode::RealBlur => GlassSurfaceAlpha {
            surface_top_pct: 74,
            surface_bottom_pct: 86,
            popover_top_pct: 84,
            popover_bottom_pct: 92,
            bar_bg_pct: 72,
            pill_bg_pct: 70,
        },
        EffectiveGlassMode::TranslucentTinted => GlassSurfaceAlpha {
            surface_top_pct: 88,
            surface_bottom_pct: 94,
            popover_top_pct: 92,
            popover_bottom_pct: 96,
            bar_bg_pct: 86,
            pill_bg_pct: 84,
        },
        EffectiveGlassMode::SolidApcaFallback => GlassSurfaceAlpha {
            surface_top_pct: 98,
            surface_bottom_pct: 100,
            popover_top_pct: 98,
            popover_bottom_pct: 100,
            bar_bg_pct: 98,
            pill_bg_pct: 96,
        },
    }
}

#[must_use]
pub fn is_software_renderer_hint(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    lower == "1"
        || lower == "true"
        || lower.contains("llvmpipe")
        || lower.contains("lavapipe")
        || lower.contains("softpipe")
        || lower.contains("swrast")
        || lower.contains("swiftshader")
}

#[must_use]
pub fn parse_glass_mode_override(raw: &str) -> Option<GlassModeOverride> {
    match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "auto" => Some(GlassModeOverride::Auto),
        "blur" | "real_blur" => Some(GlassModeOverride::Blur),
        "solid" | "apca" | "fallback" | "solid_apca_fallback" => Some(GlassModeOverride::Solid),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_real_blur_tinted_and_solid_fallback_modes() {
        let hw_blur = GlassCapabilityInputs {
            compositor_supports_blur: true,
            blur_enabled: true,
            software_renderer: false,
            eco_mode: false,
            user_override: GlassModeOverride::Auto,
        };
        assert_eq!(resolve_glass_mode(hw_blur), EffectiveGlassMode::RealBlur);

        let blur_off = GlassCapabilityInputs {
            blur_enabled: false,
            ..hw_blur
        };
        assert_eq!(
            resolve_glass_mode(blur_off),
            EffectiveGlassMode::TranslucentTinted
        );

        let sw = GlassCapabilityInputs {
            software_renderer: true,
            ..hw_blur
        };
        assert_eq!(
            resolve_glass_mode(sw),
            EffectiveGlassMode::SolidApcaFallback
        );

        let forced_solid = GlassCapabilityInputs {
            user_override: GlassModeOverride::Solid,
            ..hw_blur
        };
        assert_eq!(
            resolve_glass_mode(forced_solid),
            EffectiveGlassMode::SolidApcaFallback
        );

        let forced_blur_sw = GlassCapabilityInputs {
            software_renderer: true,
            user_override: GlassModeOverride::Blur,
            ..hw_blur
        };
        assert_eq!(
            resolve_glass_mode(forced_blur_sw),
            EffectiveGlassMode::TranslucentTinted
        );
    }

    #[test]
    fn enforces_monotonic_apca_opacity_floors_and_software_hints() {
        let a_blur = glass_surface_alpha(EffectiveGlassMode::RealBlur);
        let a_tint = glass_surface_alpha(EffectiveGlassMode::TranslucentTinted);
        let a_solid = glass_surface_alpha(EffectiveGlassMode::SolidApcaFallback);
        assert!(a_blur.popover_top_pct < a_tint.popover_top_pct);
        assert!(a_tint.popover_top_pct < a_solid.popover_top_pct);
        assert!(a_solid.popover_bottom_pct >= 98);
        assert!(a_solid.bar_bg_pct >= 96);

        assert!(is_software_renderer_hint("llvmpipe (LLVM 19.1)"));
        assert!(is_software_renderer_hint("lavapipe"));
        assert!(!is_software_renderer_hint("AMD Radeon RX 780M"));
        assert_eq!(
            parse_glass_mode_override("solid"),
            Some(GlassModeOverride::Solid)
        );
        assert!(parse_glass_mode_override("invalid").is_none());
    }
}
