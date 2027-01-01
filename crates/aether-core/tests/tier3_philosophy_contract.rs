use std::fs;
use std::path::PathBuf;

use aether_core::{
    X11PaletteInput, profile_for_edition, render_rofi_theme_rasi, render_xresources,
};
use aether_protocol::{BarPhilosophy, DockPhilosophy, EditionId, EditionTier, ThemeMode};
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
fn all_tier3_editions_preserve_external_bar_and_skip_layer_shell() {
    for id in [
        EditionId::I3,
        EditionId::Bspwm,
        EditionId::Openbox,
        EditionId::Qtile,
        EditionId::Awesome,
    ] {
        let profile = profile_for_edition(id);
        assert_eq!(profile.tier, EditionTier::Tier3ThemeBridge);
        assert_eq!(profile.bar, BarPhilosophy::ExternalNative);
        assert_eq!(profile.dock, DockPhilosophy::ExternalNative);
        assert!(!profile.capabilities.layer_shell);
        assert!(profile.capabilities.external_bar_preserved);
    }
}

#[test]
fn all_eleven_edition_manifests_match_registry_without_dwm()
-> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        ("hyprland", EditionId::Hyprland),
        ("niri", EditionId::Niri),
        ("sway", EditionId::Sway),
        ("river", EditionId::River),
        ("labwc", EditionId::Labwc),
        ("mangowc", EditionId::Mangowc),
        ("i3", EditionId::I3),
        ("bspwm", EditionId::Bspwm),
        ("openbox", EditionId::Openbox),
        ("qtile", EditionId::Qtile),
        ("awesome", EditionId::Awesome),
    ];
    assert!(!repo_root().join("editions").join("dwm").exists());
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
    Ok(())
}

#[test]
fn x11_bridge_syntax_invariants_dark_and_light() {
    let dark = X11PaletteInput::from_mode_and_accent(
        ThemeMode::Dark,
        "#7aa2f7",
        Some("#bb9af7"),
        "Adwaita",
        24,
    );
    let light = X11PaletteInput::from_mode_and_accent(
        ThemeMode::Light,
        "#1d4ed8",
        Some("#64748b"),
        "Adwaita",
        24,
    );
    let xr_dark = render_xresources(&dark);
    let xr_light = render_xresources(&light);
    for idx in 0..16 {
        assert!(xr_dark.contains(&format!("*.color{idx}: #")));
        assert!(xr_light.contains(&format!("*.color{idx}: #")));
    }
    assert!(xr_dark.contains("Xcursor.theme: Adwaita"));
    assert!(xr_light.contains("*.background: #f4f1ea"));

    let rasi_dark = render_rofi_theme_rasi(&dark);
    let rasi_light = render_rofi_theme_rasi(&light);
    assert!(rasi_dark.contains("bg: #1a1b26;"));
    assert!(rasi_light.contains("bg: #f4f1ea;"));
    assert!(rasi_light.contains("fg: #111827;"));
}
