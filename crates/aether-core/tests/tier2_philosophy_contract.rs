use std::fs;
use std::path::PathBuf;

use aether_core::{EditionEnvSnapshot, profile_for_edition, resolve_edition_from_env};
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
fn aether_labwc_resolves_canonical_philosophy() {
    let profile = profile_for_edition(EditionId::Labwc);
    assert_eq!(profile.slug, "aether-labwc");
    assert_eq!(profile.tier, EditionTier::Tier2WlrootsWayland);
    assert_eq!(profile.bar, BarPhilosophy::StackingPanel);
    assert_eq!(profile.workspace, WorkspacePhilosophy::StackingTaskbar);
    assert_eq!(profile.dock, DockPhilosophy::MinimalTaskbar);
    assert_eq!(profile.motion, MotionLanguage::SubtleFade);
    assert_eq!(profile.surface, SurfacePhilosophy::AdaptiveGlass);
    assert!(profile.capabilities.layer_shell);
}

#[test]
fn aether_mango_resolves_canonical_philosophy() {
    let profile = profile_for_edition(EditionId::Mangowc);
    assert_eq!(profile.slug, "aether-mangowc");
    assert_eq!(profile.tier, EditionTier::Tier2WlrootsWayland);
    assert_eq!(profile.bar, BarPhilosophy::UltraMinimalTags);
    assert_eq!(profile.workspace, WorkspacePhilosophy::MasterStackTags);
    assert_eq!(profile.dock, DockPhilosophy::DisabledByDefault);
    assert_eq!(profile.motion, MotionLanguage::CrispInstant);
    assert_eq!(profile.surface, SurfacePhilosophy::CrispFlat);
    assert!(profile.capabilities.layer_shell);
}

#[test]
fn aether_river_resolves_canonical_philosophy() {
    let profile = profile_for_edition(EditionId::River);
    assert_eq!(profile.slug, "aether-river");
    assert_eq!(profile.tier, EditionTier::Tier2WlrootsWayland);
    assert_eq!(profile.bar, BarPhilosophy::CompactKeyboardFirst);
    assert_eq!(profile.workspace, WorkspacePhilosophy::BitmaskTags);
    assert_eq!(profile.dock, DockPhilosophy::DisabledByDefault);
    assert_eq!(profile.motion, MotionLanguage::CrispInstant);
    assert_eq!(profile.surface, SurfacePhilosophy::CrispFlat);
    assert!(profile.capabilities.layer_shell);
}

#[test]
fn tier2_edition_manifests_match_rust_registry() -> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        ("labwc", EditionId::Labwc),
        ("mangowc", EditionId::Mangowc),
        ("river", EditionId::River),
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
            Some(true)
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
    Ok(())
}

#[test]
fn env_detection_order_spans_all_six_wayland_compositors() {
    let all = EditionEnvSnapshot {
        hyprland_instance_signature: Some("sig".to_owned()),
        niri_socket: Some("/tmp/niri.sock".to_owned()),
        swaysock: Some("/tmp/sway.sock".to_owned()),
        xdg_current_desktop: Some("river:labwc:mangowc".to_owned()),
        ..EditionEnvSnapshot::default()
    };
    assert_eq!(resolve_edition_from_env(&all), Some(EditionId::Hyprland));

    let from_niri = EditionEnvSnapshot {
        hyprland_instance_signature: None,
        ..all.clone()
    };
    assert_eq!(resolve_edition_from_env(&from_niri), Some(EditionId::Niri));

    let from_sway = EditionEnvSnapshot {
        niri_socket: None,
        ..from_niri
    };
    assert_eq!(resolve_edition_from_env(&from_sway), Some(EditionId::Sway));

    let from_river = EditionEnvSnapshot {
        swaysock: None,
        ..from_sway
    };
    assert_eq!(
        resolve_edition_from_env(&from_river),
        Some(EditionId::River)
    );

    let from_labwc = EditionEnvSnapshot {
        xdg_current_desktop: Some("labwc:mangowc".to_owned()),
        ..from_river
    };
    assert_eq!(
        resolve_edition_from_env(&from_labwc),
        Some(EditionId::Labwc)
    );

    let from_mango = EditionEnvSnapshot {
        xdg_current_desktop: Some("mangowc".to_owned()),
        ..from_labwc
    };
    assert_eq!(
        resolve_edition_from_env(&from_mango),
        Some(EditionId::Mangowc)
    );
}
