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
fn tier1_edition_manifests_match_rust_registry() -> Result<(), Box<dyn std::error::Error>> {
    let cases = [("hyprland", EditionId::Hyprland), ("niri", EditionId::Niri)];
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
    Ok(())
}

#[test]
fn explicit_user_overrides_win_over_edition_defaults_in_both() {
    let hy = profile_for_edition(EditionId::Hyprland);
    let niri = profile_for_edition(EditionId::Niri);

    assert_eq!(resolve_edition_bar_style("auto", &hy), "floating_islands");
    assert_eq!(
        resolve_edition_bar_style("edition_default", &hy),
        "floating_islands"
    );
    assert_eq!(resolve_edition_dock_mode("auto", &hy), "intelli_hide");
    assert_eq!(
        resolve_edition_dock_mode("edition_default", &hy),
        "intelli_hide"
    );

    assert_eq!(resolve_edition_bar_style("auto", &niri), "full_glass");
    assert_eq!(
        resolve_edition_bar_style("edition_default", &niri),
        "full_glass"
    );
    assert_eq!(resolve_edition_dock_mode("auto", &niri), "disabled");
    assert_eq!(
        resolve_edition_dock_mode("edition_default", &niri),
        "disabled"
    );

    for profile in [&hy, &niri] {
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
fn env_detection_distinguishes_hyprland_and_niri() {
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
    assert_eq!(resolve_edition_from_env(&hy_env), Some(EditionId::Hyprland));
    assert_eq!(resolve_edition_from_env(&niri_env), Some(EditionId::Niri));
}
