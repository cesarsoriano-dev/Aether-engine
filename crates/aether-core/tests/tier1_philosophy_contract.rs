use std::fs;
use std::path::PathBuf;

use aether_core::{
    EditionEnvSnapshot, profile_for_edition, resolve_edition_bar_style,
    resolve_edition_blur_enabled, resolve_edition_dock_mode, resolve_edition_from_env,
};
use aether_protocol::{
    BarPhilosophy, DockPhilosophy, EditionId, EditionTier, MotionLanguage, SurfacePhilosophy,
    WorkspacePhilosophy,
};
use serde_json::Value;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn load_edition_manifest(folder: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = repo_root()
        .join("editions")
        .join(folder)
        .join("edition.json");
    let raw = fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&raw)?)
}

fn tier_snake_case(tier: EditionTier) -> &'static str {
    match tier {
        EditionTier::Tier1FullWayland => "tier1_full_wayland",
        EditionTier::Tier2WlrootsWayland => "tier2_wlroots_wayland",
        EditionTier::Tier3ThemeBridge => "tier3_theme_bridge",
    }
}

#[test]
fn aether_hy_resolves_canonical_philosophy() {
    let profile = profile_for_edition(EditionId::Hyprland);
    assert_eq!(profile.slug, "aether-hy");
    assert_eq!(profile.tier, EditionTier::Tier1FullWayland);
    assert_eq!(profile.bar, BarPhilosophy::FloatingIslands);
    assert_eq!(profile.workspace, WorkspacePhilosophy::NumericPills);
    assert_eq!(profile.dock, DockPhilosophy::IntellihideFloating);
    assert_eq!(profile.motion, MotionLanguage::CinematicSpring);
    assert_eq!(profile.surface, SurfacePhilosophy::GlassBlur);
    assert!(profile.capabilities.layer_shell);
    assert!(profile.capabilities.blur);
    assert!(profile.capabilities.hyprcursor);
    assert!(profile.capabilities.native_ipc_theme);
    assert!(!profile.capabilities.external_bar_preserved);
    assert!(resolve_edition_blur_enabled(false, &profile));
    assert!(!resolve_edition_blur_enabled(true, &profile));
}

#[test]
fn aether_niri_resolves_canonical_philosophy() {
    let profile = profile_for_edition(EditionId::Niri);
    assert_eq!(profile.slug, "aether-niri");
    assert_eq!(profile.tier, EditionTier::Tier1FullWayland);
    assert_eq!(profile.bar, BarPhilosophy::EdgeRibbon);
    assert_eq!(profile.workspace, WorkspacePhilosophy::ScrollableColumns);
    assert_eq!(profile.dock, DockPhilosophy::DisabledByDefault);
    assert_eq!(profile.motion, MotionLanguage::HorizontalGlide);
    assert_eq!(profile.surface, SurfacePhilosophy::AdaptiveGlass);
    assert!(profile.capabilities.layer_shell);
    assert!(!profile.capabilities.blur);
    assert!(!profile.capabilities.hyprcursor);
    assert!(profile.capabilities.native_ipc_theme);
    assert!(!profile.capabilities.external_bar_preserved);
    assert!(!resolve_edition_blur_enabled(false, &profile));
    assert!(!resolve_edition_blur_enabled(true, &profile));
}

#[test]
fn aether_sway_resolves_canonical_philosophy() {
    let sway = profile_for_edition(EditionId::Sway);
    assert_eq!(sway.slug, "aether-sway");
    assert_eq!(sway.tier, EditionTier::Tier1FullWayland);
    assert_eq!(sway.bar, BarPhilosophy::CompactKeyboardFirst);
    assert_eq!(sway.workspace, WorkspacePhilosophy::BindingModeAndLayouts);
    assert_eq!(sway.dock, DockPhilosophy::DisabledByDefault);
    assert_eq!(sway.motion, MotionLanguage::CrispInstant);
    assert_eq!(sway.surface, SurfacePhilosophy::CrispFlat);
    assert!(sway.capabilities.layer_shell);
    assert!(!sway.capabilities.blur);
    assert!(!sway.capabilities.hyprcursor);
    assert!(sway.capabilities.native_ipc_theme);
    assert!(!sway.capabilities.external_bar_preserved);
    assert!(!resolve_edition_blur_enabled(false, &sway));
}

#[test]
fn aether_swayfx_resolves_canonical_philosophy() {
    let swayfx = profile_for_edition(EditionId::SwayFx);
    assert_eq!(swayfx.slug, "aether-swayfx");
    assert_eq!(swayfx.tier, EditionTier::Tier1FullWayland);
    assert_eq!(swayfx.bar, BarPhilosophy::CompactKeyboardFirst);
    assert_eq!(swayfx.workspace, WorkspacePhilosophy::BindingModeAndLayouts);
    assert_eq!(swayfx.dock, DockPhilosophy::DisabledByDefault);
    assert_eq!(swayfx.motion, MotionLanguage::SubtleFade);
    assert_eq!(swayfx.surface, SurfacePhilosophy::GlassBlur);
    assert!(swayfx.capabilities.layer_shell);
    assert!(swayfx.capabilities.blur);
    assert!(!swayfx.capabilities.hyprcursor);
    assert!(swayfx.capabilities.native_ipc_theme);
    assert!(!swayfx.capabilities.external_bar_preserved);
    assert!(resolve_edition_blur_enabled(false, &swayfx));
    assert!(!resolve_edition_blur_enabled(true, &swayfx));
}

#[test]
fn tier1_edition_manifests_match_rust_registry() -> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        ("hyprland", EditionId::Hyprland),
        ("niri", EditionId::Niri),
        ("sway", EditionId::Sway),
    ];
    for (folder, edition_id) in cases {
        let profile = profile_for_edition(edition_id);
        let manifest = load_edition_manifest(folder)?;
        assert_eq!(
            manifest.get("id").and_then(Value::as_str),
            Some(profile.slug.as_str())
        );
        assert_eq!(
            manifest.get("edition").and_then(Value::as_str),
            Some(folder)
        );
        assert_eq!(
            manifest.get("tier").and_then(Value::as_str),
            Some(tier_snake_case(profile.tier))
        );
        assert_eq!(
            manifest
                .get("requires_wayland_shell")
                .and_then(Value::as_bool),
            Some(profile.capabilities.layer_shell)
        );
        let snippets = manifest
            .get("config_snippets")
            .and_then(Value::as_array)
            .ok_or("config_snippets must be an array")?;
        assert!(!snippets.is_empty());
        for snippet in snippets {
            let rel = snippet.as_str().ok_or("snippet entry must be a string")?;
            assert!(
                repo_root().join(rel).is_file(),
                "missing snippet file: {rel}"
            );
        }
    }

    let niri_manifest = load_edition_manifest("niri")?;
    let phil = niri_manifest
        .get("philosophy")
        .ok_or("niri edition.json must include philosophy object")?;
    assert_eq!(
        phil.get("workspace").and_then(Value::as_str),
        Some("scrollable_columns")
    );
    assert_eq!(phil.get("bar").and_then(Value::as_str), Some("edge_ribbon"));
    assert_eq!(
        phil.get("dock").and_then(Value::as_str),
        Some("disabled_by_default")
    );
    assert_eq!(
        phil.get("motion").and_then(Value::as_str),
        Some("horizontal_glide")
    );
    assert_eq!(
        phil.get("surface").and_then(Value::as_str),
        Some("adaptive_glass")
    );

    let sway_manifest = load_edition_manifest("sway")?;
    let sway_phil = sway_manifest
        .get("philosophy")
        .ok_or("sway edition.json must include philosophy object")?;
    assert_eq!(
        sway_phil.get("workspace").and_then(Value::as_str),
        Some("binding_mode_and_layouts")
    );
    assert_eq!(
        sway_phil.get("bar").and_then(Value::as_str),
        Some("compact_keyboard_first")
    );
    assert_eq!(
        sway_phil.get("dock").and_then(Value::as_str),
        Some("disabled_by_default")
    );
    assert_eq!(
        sway_phil.get("motion").and_then(Value::as_str),
        Some("crisp_instant")
    );
    assert_eq!(
        sway_phil.get("surface").and_then(Value::as_str),
        Some("crisp_flat")
    );
    let promo = sway_phil
        .get("swayfx_promotion")
        .ok_or("sway edition.json must include swayfx_promotion")?;
    assert_eq!(
        promo.get("edition_id").and_then(Value::as_str),
        Some(EditionId::SwayFx.slug())
    );
    assert_eq!(
        promo.get("motion").and_then(Value::as_str),
        Some("subtle_fade")
    );
    assert_eq!(
        promo.get("surface").and_then(Value::as_str),
        Some("glass_blur")
    );
    Ok(())
}

#[test]
fn explicit_user_overrides_win_over_edition_defaults_in_all_tier1() {
    let hy = profile_for_edition(EditionId::Hyprland);
    let niri = profile_for_edition(EditionId::Niri);
    let sway = profile_for_edition(EditionId::Sway);
    let swayfx = profile_for_edition(EditionId::SwayFx);

    assert_eq!(resolve_edition_bar_style("auto", &hy), "floating_islands");
    assert_eq!(resolve_edition_dock_mode("auto", &hy), "intelli_hide");
    assert_eq!(resolve_edition_bar_style("auto", &niri), "full_glass");
    assert_eq!(resolve_edition_dock_mode("auto", &niri), "disabled");
    assert_eq!(resolve_edition_bar_style("auto", &sway), "minimal_pill");
    assert_eq!(resolve_edition_dock_mode("auto", &sway), "disabled");
    assert_eq!(resolve_edition_bar_style("auto", &swayfx), "minimal_pill");
    assert_eq!(resolve_edition_dock_mode("auto", &swayfx), "disabled");

    for profile in [&hy, &niri, &sway, &swayfx] {
        assert_eq!(
            resolve_edition_bar_style("minimal_pill", profile),
            "minimal_pill"
        );
        assert_eq!(
            resolve_edition_bar_style("floating_islands", profile),
            "floating_islands"
        );
        assert_eq!(
            resolve_edition_dock_mode("always_visible", profile),
            "always_visible"
        );
        assert_eq!(resolve_edition_dock_mode("disabled", profile), "disabled");
    }
}

#[test]
fn env_detection_distinguishes_all_tier1_editions() {
    let hy_env = EditionEnvSnapshot {
        wayland_display: Some("wayland-1".to_owned()),
        hyprland_instance_signature: Some("sig-abc".to_owned()),
        ..EditionEnvSnapshot::default()
    };
    let niri_env = EditionEnvSnapshot {
        wayland_display: Some("wayland-1".to_owned()),
        niri_socket: Some("/run/user/1000/niri.sock".to_owned()),
        ..EditionEnvSnapshot::default()
    };
    let sway_env = EditionEnvSnapshot {
        wayland_display: Some("wayland-1".to_owned()),
        swaysock: Some("/run/user/1000/sway.sock".to_owned()),
        ..EditionEnvSnapshot::default()
    };
    let swayfx_env = EditionEnvSnapshot {
        wayland_display: Some("wayland-1".to_owned()),
        swaysock: Some("/run/user/1000/sway.sock".to_owned()),
        swayfx_detected: true,
        ..EditionEnvSnapshot::default()
    };
    assert_eq!(resolve_edition_from_env(&hy_env), Some(EditionId::Hyprland));
    assert_eq!(resolve_edition_from_env(&niri_env), Some(EditionId::Niri));
    assert_eq!(resolve_edition_from_env(&sway_env), Some(EditionId::Sway));
    assert_eq!(
        resolve_edition_from_env(&swayfx_env),
        Some(EditionId::SwayFx)
    );
}
