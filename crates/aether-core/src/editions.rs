use aether_protocol::{
    BarPhilosophy, DockPhilosophy, EditionCapabilities, EditionId, EditionProfile, MotionLanguage,
    SurfacePhilosophy, WorkspacePhilosophy,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditionEnvSnapshot {
    pub wayland_display: Option<String>,
    pub x11_display: Option<String>,
    pub xdg_current_desktop: Option<String>,
    pub xdg_session_desktop: Option<String>,
    pub desktop_session: Option<String>,
    pub hyprland_instance_signature: Option<String>,
    pub niri_socket: Option<String>,
    pub swaysock: Option<String>,
    pub i3sock: Option<String>,
    pub bspc_socket: Option<String>,
    pub river_socket: Option<String>,
    pub labwc_pid: Option<String>,
    pub mangowc_socket: Option<String>,
    pub swayfx_detected: bool,
}

impl EditionEnvSnapshot {
    #[must_use]
    pub fn from_process_env() -> Self {
        let env = |key: &str| std::env::var(key).ok();
        let desktop_tokens = [
            env("XDG_CURRENT_DESKTOP"),
            env("XDG_SESSION_DESKTOP"),
            env("DESKTOP_SESSION"),
        ];
        let swayfx_detected = desktop_tokens
            .iter()
            .filter_map(Option::as_deref)
            .any(|v| v.to_ascii_lowercase().contains("swayfx"));
        Self {
            wayland_display: env("WAYLAND_DISPLAY"),
            x11_display: env("DISPLAY"),
            xdg_current_desktop: desktop_tokens[0].clone(),
            xdg_session_desktop: desktop_tokens[1].clone(),
            desktop_session: desktop_tokens[2].clone(),
            hyprland_instance_signature: env("HYPRLAND_INSTANCE_SIGNATURE"),
            niri_socket: env("NIRI_SOCKET"),
            swaysock: env("SWAYSOCK"),
            i3sock: env("I3SOCK"),
            bspc_socket: env("BSPWM_SOCKET"),
            river_socket: env("RIVER_SOCKET"),
            labwc_pid: env("LABWC_PID"),
            mangowc_socket: env("MANGOWC_SOCKET"),
            swayfx_detected,
        }
    }

    fn has_desktop_token(&self, token: &str) -> bool {
        let needle = token.to_ascii_lowercase();
        [
            self.xdg_current_desktop.as_deref(),
            self.xdg_session_desktop.as_deref(),
            self.desktop_session.as_deref(),
        ]
        .into_iter()
        .flatten()
        .flat_map(|raw| raw.split([':', ';', ',', ' ']))
        .any(|part| part.trim().eq_ignore_ascii_case(&needle))
    }

    fn is_wayland_session(&self) -> bool {
        has_non_empty(self.wayland_display.as_deref())
    }
}

#[must_use]
pub fn profile_for_edition(id: EditionId) -> EditionProfile {
    let (workspace, dock, bar, motion, surface) = match id {
        EditionId::Hyprland => (
            WorkspacePhilosophy::NumericPills,
            DockPhilosophy::IntellihideFloating,
            BarPhilosophy::FloatingIslands,
            MotionLanguage::CinematicSpring,
            SurfacePhilosophy::GlassBlur,
        ),
        EditionId::Niri => (
            WorkspacePhilosophy::ScrollableColumns,
            DockPhilosophy::DisabledByDefault,
            BarPhilosophy::EdgeRibbon,
            MotionLanguage::HorizontalGlide,
            SurfacePhilosophy::AdaptiveGlass,
        ),
        EditionId::Sway => (
            WorkspacePhilosophy::BindingModeAndLayouts,
            DockPhilosophy::DisabledByDefault,
            BarPhilosophy::CompactKeyboardFirst,
            MotionLanguage::CrispInstant,
            SurfacePhilosophy::CrispFlat,
        ),
        EditionId::SwayFx => (
            WorkspacePhilosophy::BindingModeAndLayouts,
            DockPhilosophy::DisabledByDefault,
            BarPhilosophy::CompactKeyboardFirst,
            MotionLanguage::SubtleFade,
            SurfacePhilosophy::GlassBlur,
        ),
        EditionId::River => (
            WorkspacePhilosophy::BitmaskTags,
            DockPhilosophy::DisabledByDefault,
            BarPhilosophy::CompactKeyboardFirst,
            MotionLanguage::CrispInstant,
            SurfacePhilosophy::CrispFlat,
        ),
        EditionId::Labwc => (
            WorkspacePhilosophy::StackingTaskbar,
            DockPhilosophy::MinimalTaskbar,
            BarPhilosophy::StackingPanel,
            MotionLanguage::SubtleFade,
            SurfacePhilosophy::AdaptiveGlass,
        ),
        EditionId::Mangowc => (
            WorkspacePhilosophy::MasterStackTags,
            DockPhilosophy::DisabledByDefault,
            BarPhilosophy::UltraMinimalTags,
            MotionLanguage::CrispInstant,
            SurfacePhilosophy::CrispFlat,
        ),
        EditionId::I3 | EditionId::Bspwm | EditionId::Qtile | EditionId::Awesome => (
            WorkspacePhilosophy::ExternalNativeBar,
            DockPhilosophy::ExternalNative,
            BarPhilosophy::ExternalNative,
            MotionLanguage::CrispInstant,
            SurfacePhilosophy::NativeCompositor,
        ),
        EditionId::Openbox => (
            WorkspacePhilosophy::ExternalNativeBar,
            DockPhilosophy::ExternalNative,
            BarPhilosophy::ExternalNative,
            MotionLanguage::SubtleFade,
            SurfacePhilosophy::NativeCompositor,
        ),
    };
    EditionProfile {
        id,
        slug: id.slug().to_owned(),
        tier: id.tier(),
        workspace,
        dock,
        bar,
        motion,
        surface,
        capabilities: edition_capabilities(id),
    }
}

const fn edition_capabilities(id: EditionId) -> EditionCapabilities {
    match id {
        EditionId::Hyprland => EditionCapabilities {
            layer_shell: true,
            blur: true,
            hyprcursor: true,
            native_ipc_theme: true,
            external_bar_preserved: false,
        },
        EditionId::SwayFx => EditionCapabilities {
            layer_shell: true,
            blur: true,
            hyprcursor: false,
            native_ipc_theme: true,
            external_bar_preserved: false,
        },
        EditionId::Niri | EditionId::Sway | EditionId::River | EditionId::Mangowc => {
            EditionCapabilities {
                layer_shell: true,
                blur: false,
                hyprcursor: false,
                native_ipc_theme: true,
                external_bar_preserved: false,
            }
        }
        EditionId::Labwc => EditionCapabilities {
            layer_shell: true,
            blur: false,
            hyprcursor: false,
            native_ipc_theme: false,
            external_bar_preserved: false,
        },
        EditionId::I3 | EditionId::Bspwm | EditionId::Qtile | EditionId::Awesome => {
            EditionCapabilities {
                layer_shell: false,
                blur: false,
                hyprcursor: false,
                native_ipc_theme: true,
                external_bar_preserved: true,
            }
        }
        EditionId::Openbox => EditionCapabilities {
            layer_shell: false,
            blur: false,
            hyprcursor: false,
            native_ipc_theme: false,
            external_bar_preserved: true,
        },
    }
}

#[must_use]
pub fn all_edition_profiles() -> Vec<EditionProfile> {
    EditionId::ALL
        .into_iter()
        .map(profile_for_edition)
        .collect()
}

#[must_use]
pub fn resolve_edition_from_env(env: &EditionEnvSnapshot) -> Option<EditionId> {
    if has_non_empty(env.hyprland_instance_signature.as_deref())
        || env.has_desktop_token("hyprland")
    {
        return Some(EditionId::Hyprland);
    }
    if has_non_empty(env.niri_socket.as_deref()) || env.has_desktop_token("niri") {
        return Some(EditionId::Niri);
    }
    if env.swayfx_detected || env.has_desktop_token("swayfx") {
        return Some(EditionId::SwayFx);
    }
    if has_non_empty(env.swaysock.as_deref()) || env.has_desktop_token("sway") {
        return Some(EditionId::Sway);
    }
    if has_non_empty(env.river_socket.as_deref()) || env.has_desktop_token("river") {
        return Some(EditionId::River);
    }
    if has_non_empty(env.labwc_pid.as_deref()) || env.has_desktop_token("labwc") {
        return Some(EditionId::Labwc);
    }
    if has_non_empty(env.mangowc_socket.as_deref()) || env.has_desktop_token("mangowc") {
        return Some(EditionId::Mangowc);
    }
    let is_qtile = env.has_desktop_token("qtile");
    if is_qtile && env.is_wayland_session() {
        return Some(EditionId::Qtile);
    }
    if has_non_empty(env.i3sock.as_deref()) || env.has_desktop_token("i3") {
        return Some(EditionId::I3);
    }
    if has_non_empty(env.bspc_socket.as_deref()) || env.has_desktop_token("bspwm") {
        return Some(EditionId::Bspwm);
    }
    if env.has_desktop_token("openbox") {
        return Some(EditionId::Openbox);
    }
    if is_qtile {
        return Some(EditionId::Qtile);
    }
    if env.has_desktop_token("awesome") {
        return Some(EditionId::Awesome);
    }
    None
}

#[must_use]
pub fn resolve_active_edition_profile(env: &EditionEnvSnapshot) -> Option<EditionProfile> {
    resolve_edition_from_env(env).map(profile_for_edition)
}

#[must_use]
pub fn resolve_edition_bar_style(user_bar_style: &str, profile: &EditionProfile) -> String {
    let trimmed = user_bar_style.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("auto")
        || trimmed.eq_ignore_ascii_case("edition_default")
    {
        return match profile.bar {
            BarPhilosophy::FloatingIslands => "floating_islands",
            BarPhilosophy::StackingPanel | BarPhilosophy::EdgeRibbon => "full_glass",
            BarPhilosophy::CompactKeyboardFirst
            | BarPhilosophy::UltraMinimalTags
            | BarPhilosophy::ExternalNative => "minimal_pill",
        }
        .to_owned();
    }
    trimmed.to_owned()
}

#[must_use]
pub fn resolve_edition_dock_mode(user_dock_mode: &str, profile: &EditionProfile) -> String {
    let trimmed = user_dock_mode.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("auto")
        || trimmed.eq_ignore_ascii_case("edition_default")
    {
        return match profile.dock {
            DockPhilosophy::IntellihideFloating => "intelli_hide",
            DockPhilosophy::MinimalTaskbar => "always_visible",
            DockPhilosophy::DisabledByDefault | DockPhilosophy::ExternalNative => "disabled",
        }
        .to_owned();
    }
    trimmed.to_owned()
}

#[must_use]
pub const fn resolve_edition_blur_enabled(eco_mode: bool, profile: &EditionProfile) -> bool {
    !eco_mode && profile.capabilities.blur
}

fn has_non_empty(raw: Option<&str>) -> bool {
    raw.is_some_and(|val| !val.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use aether_protocol::EditionTier;

    use super::*;

    #[test]
    fn wayland_edition_profiles_preserve_native_philosophy() {
        let profiles = all_edition_profiles();
        assert_eq!(profiles.len(), EditionId::ALL.len());

        let hy = profile_for_edition(EditionId::Hyprland);
        assert_eq!(hy.bar, BarPhilosophy::FloatingIslands);
        assert_eq!(hy.workspace, WorkspacePhilosophy::NumericPills);
        assert_eq!(hy.dock, DockPhilosophy::IntellihideFloating);
        assert_eq!(hy.motion, MotionLanguage::CinematicSpring);
        assert_eq!(hy.surface, SurfacePhilosophy::GlassBlur);
        assert!(hy.capabilities.hyprcursor && hy.capabilities.blur);

        let niri = profile_for_edition(EditionId::Niri);
        assert_eq!(niri.bar, BarPhilosophy::EdgeRibbon);
        assert_eq!(niri.workspace, WorkspacePhilosophy::ScrollableColumns);
        assert_eq!(niri.dock, DockPhilosophy::DisabledByDefault);
        assert_eq!(niri.motion, MotionLanguage::HorizontalGlide);
        assert_eq!(niri.surface, SurfacePhilosophy::AdaptiveGlass);

        let sway = profile_for_edition(EditionId::Sway);
        assert_eq!(sway.bar, BarPhilosophy::CompactKeyboardFirst);
        assert_eq!(sway.workspace, WorkspacePhilosophy::BindingModeAndLayouts);
        assert_ne!(sway.surface, SurfacePhilosophy::GlassBlur);
        assert!(!sway.capabilities.blur);

        let swayfx = profile_for_edition(EditionId::SwayFx);
        assert_eq!(swayfx.surface, SurfacePhilosophy::GlassBlur);
        assert!(swayfx.capabilities.blur);

        let river = profile_for_edition(EditionId::River);
        assert_eq!(river.workspace, WorkspacePhilosophy::BitmaskTags);

        let labwc = profile_for_edition(EditionId::Labwc);
        assert_eq!(labwc.bar, BarPhilosophy::StackingPanel);
        assert_eq!(labwc.workspace, WorkspacePhilosophy::StackingTaskbar);
        assert_eq!(labwc.dock, DockPhilosophy::MinimalTaskbar);

        let mango = profile_for_edition(EditionId::Mangowc);
        assert_eq!(mango.bar, BarPhilosophy::UltraMinimalTags);
        assert_eq!(mango.workspace, WorkspacePhilosophy::MasterStackTags);
    }

    #[test]
    fn tier3_edition_profiles_preserve_external_bar_and_no_layer_shell() {
        for id in [
            EditionId::I3,
            EditionId::Bspwm,
            EditionId::Openbox,
            EditionId::Qtile,
            EditionId::Awesome,
        ] {
            let p = profile_for_edition(id);
            assert_eq!(p.tier, EditionTier::Tier3ThemeBridge);
            assert_eq!(p.bar, BarPhilosophy::ExternalNative);
            assert_eq!(p.dock, DockPhilosophy::ExternalNative);
            assert_eq!(p.workspace, WorkspacePhilosophy::ExternalNativeBar);
            assert!(!p.capabilities.layer_shell);
            assert!(p.capabilities.external_bar_preserved);
        }
    }

    #[test]
    fn resolves_wayland_and_x11_editions_with_strict_priority() {
        assert_eq!(
            resolve_edition_from_env(&EditionEnvSnapshot::default()),
            None
        );

        let whitespace = EditionEnvSnapshot {
            hyprland_instance_signature: Some("   ".to_owned()),
            swaysock: Some("\t".to_owned()),
            ..EditionEnvSnapshot::default()
        };
        assert_eq!(resolve_edition_from_env(&whitespace), None);

        let all_set = EditionEnvSnapshot {
            hyprland_instance_signature: Some("sig".to_owned()),
            niri_socket: Some("/tmp/niri.sock".to_owned()),
            swaysock: Some("/tmp/sway.sock".to_owned()),
            swayfx_detected: true,
            i3sock: Some("/tmp/i3.sock".to_owned()),
            ..EditionEnvSnapshot::default()
        };
        assert_eq!(
            resolve_edition_from_env(&all_set),
            Some(EditionId::Hyprland)
        );

        let swayfx_vs_sway = EditionEnvSnapshot {
            swaysock: Some("/tmp/sway.sock".to_owned()),
            swayfx_detected: true,
            ..EditionEnvSnapshot::default()
        };
        assert_eq!(
            resolve_edition_from_env(&swayfx_vs_sway),
            Some(EditionId::SwayFx)
        );

        let qtile_wayland = EditionEnvSnapshot {
            wayland_display: Some("wayland-1".to_owned()),
            xdg_current_desktop: Some("qtile".to_owned()),
            i3sock: Some("/tmp/i3.sock".to_owned()),
            ..EditionEnvSnapshot::default()
        };
        assert_eq!(
            resolve_edition_from_env(&qtile_wayland),
            Some(EditionId::Qtile)
        );

        let qtile_x11_vs_i3 = EditionEnvSnapshot {
            x11_display: Some(":0".to_owned()),
            xdg_current_desktop: Some("qtile".to_owned()),
            i3sock: Some("/tmp/i3.sock".to_owned()),
            ..EditionEnvSnapshot::default()
        };
        assert_eq!(
            resolve_edition_from_env(&qtile_x11_vs_i3),
            Some(EditionId::I3)
        );

        let openbox = EditionEnvSnapshot {
            xdg_session_desktop: Some("openbox".to_owned()),
            desktop_session: Some("awesome".to_owned()),
            ..EditionEnvSnapshot::default()
        };
        assert_eq!(resolve_edition_from_env(&openbox), Some(EditionId::Openbox));

        let awesome = EditionEnvSnapshot {
            desktop_session: Some("awesome".to_owned()),
            ..EditionEnvSnapshot::default()
        };
        assert_eq!(resolve_edition_from_env(&awesome), Some(EditionId::Awesome));
    }

    #[test]
    fn edition_default_resolves_hyprland_and_respects_manual_overrides() {
        let hy = profile_for_edition(EditionId::Hyprland);
        assert_eq!(
            resolve_edition_bar_style("edition_default", &hy),
            "floating_islands"
        );
        assert_eq!(resolve_edition_bar_style("auto", &hy), "floating_islands");
        assert_eq!(
            resolve_edition_bar_style("minimal_pill", &hy),
            "minimal_pill"
        );
        assert_eq!(
            resolve_edition_dock_mode("edition_default", &hy),
            "intelli_hide"
        );
        assert_eq!(resolve_edition_dock_mode("disabled", &hy), "disabled");
        assert!(resolve_edition_blur_enabled(false, &hy));
        assert!(!resolve_edition_blur_enabled(true, &hy));

        let niri = profile_for_edition(EditionId::Niri);
        assert_eq!(
            resolve_edition_bar_style("edition_default", &niri),
            "full_glass"
        );
        assert_eq!(resolve_edition_dock_mode("auto", &niri), "disabled");
        assert_eq!(
            resolve_edition_dock_mode("always_visible", &niri),
            "always_visible"
        );
        assert!(!resolve_edition_blur_enabled(false, &niri));
    }

    #[test]
    fn resolve_active_edition_profile_returns_matching_slug_and_tier() {
        let env = EditionEnvSnapshot {
            river_socket: Some("/run/user/1000/river".to_owned()),
            ..EditionEnvSnapshot::default()
        };
        let profile = resolve_active_edition_profile(&env);
        assert!(profile.is_some());
        if let Some(p) = profile {
            assert_eq!(p.id, EditionId::River);
            assert_eq!(p.slug, "aether-river");
            assert_eq!(p.tier, EditionTier::Tier2WlrootsWayland);
        }
    }
}
