#![forbid(unsafe_code)]

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::path::Path;

use aether_core::studio::build_generated_manifest_v2;
use aether_core::templates::TemplateContext;
use aether_core::{
    ChameleonModeRequest, GeneratedManifestV2Input, RgbColor, XdgPaths, audit_theme_directory,
    audit_theme_directory_quota, derive_palette_with_overrides, extract_wallpaper_palettes,
    pack_audited_theme_directory, prune_dangling_aether_symlinks_in, render_all_templates,
    rollback_all_app_integrations_in, sha256_hex, sync_app_integration_target_in,
    verify_and_unpack_theme_archive, verify_sha256_digest, write_rendered_templates,
};
use aether_protocol::{
    AppIntegrationTarget, IntegrationPresence, IpcCommand, PanelTransitionPreset, SafeRelativePath,
    StudioActionReportPayload, StudioLivePreviewStatePayload, StudioPaletteVariant,
    StudioQuotaReportPayload, StudioThemeDraft, SurfaceGrainPreset, ThemeId, ThemeMode,
};
use tempfile::TempDir;

const ALL_SYMLINK_TARGETS: [AppIntegrationTarget; 9] = [
    AppIntegrationTarget::Kitty,
    AppIntegrationTarget::Ghostty,
    AppIntegrationTarget::Alacritty,
    AppIntegrationTarget::Neovim,
    AppIntegrationTarget::Btop,
    AppIntegrationTarget::Starship,
    AppIntegrationTarget::Gtk3,
    AppIntegrationTarget::Gtk4,
    AppIntegrationTarget::Qt6ct,
];

const ISOLATED_APP_FILES: [&str; 9] = [
    "apps/kitty.conf",
    "apps/ghostty.conf",
    "apps/alacritty.toml",
    "apps/neovim.lua",
    "apps/btop.theme",
    "apps/starship.toml",
    "apps/gtk-theme.css",
    "apps/qtct.conf",
    "apps/aether.kvconfig",
];

fn synthetic_wallpaper_pixels(width: u32, height: u32, light_scene: bool) -> Vec<[u8; 3]> {
    let total = usize::try_from(width.saturating_mul(height)).unwrap_or(0);
    let mut pixels = Vec::with_capacity(total);
    for idx in 0..total {
        let wave = u8::try_from((idx.saturating_mul(7)) % 40).unwrap_or(0);
        let px = if light_scene {
            [
                210u8.saturating_add(wave % 30),
                218u8.saturating_add(wave % 25),
                228u8.saturating_add(wave % 20),
            ]
        } else {
            [
                18u8.saturating_add(wave),
                26u8.saturating_add(wave),
                58u8.saturating_add(wave),
            ]
        };
        pixels.push(px);
    }
    pixels
}

fn write_test_theme(
    dir: &Path,
    theme_id: &str,
    mode_req: ChameleonModeRequest,
    light_scene: bool,
) -> Result<aether_core::studio::ExtractedPaletteCandidate, Box<dyn std::error::Error>> {
    let pixels = synthetic_wallpaper_pixels(8, 8, light_scene);
    let (mode, candidates) = extract_wallpaper_palettes(&pixels, 8, 8, mode_req)?;
    for candidate in &candidates {
        assert!(candidate.apca_passed);
        assert!(candidate.apca_lc.abs() >= 75.0);
    }

    let selected = candidates[0].clone();
    let manifest = build_generated_manifest_v2(&GeneratedManifestV2Input {
        theme_id: ThemeId::new(theme_id)?,
        name: "Lot 9 Contract Theme".to_owned(),
        mode,
        candidate: selected.clone(),
        wallpaper_rel: SafeRelativePath::new("wallpapers/default.png")?,
        panel_transition: Some(PanelTransitionPreset::OrigamiFold),
        surface_grain: Some(SurfaceGrainPreset::PaperFiber),
        mascot_theme: None,
    })?;

    let wall_dir = dir.join("wallpapers");
    fs::create_dir_all(&wall_dir)?;
    fs::write(wall_dir.join("default.png"), b"synthetic-wallpaper-bytes")?;
    fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    Ok(selected)
}

fn count_generated_symlinks(root: &Path, generated_root: &Path) -> Result<usize, std::io::Error> {
    let mut stack = vec![root.to_path_buf()];
    let mut count = 0usize;
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path)?;
            if meta.file_type().is_symlink() {
                if let Ok(target) = fs::read_link(&path)
                    && target.starts_with(generated_root)
                {
                    count = count.saturating_add(1);
                }
            } else if meta.is_dir() {
                stack.push(path);
            }
        }
    }
    Ok(count)
}

#[test]
fn full_creator_pipeline_extracts_audits_packs_and_verifies_sidecar()
-> Result<(), Box<dyn std::error::Error>> {
    for (label, mode_req, light_scene, expected_mode) in [
        (
            "lot9-dark-studio",
            ChameleonModeRequest::Dark,
            false,
            ThemeMode::Dark,
        ),
        (
            "lot9-light-studio",
            ChameleonModeRequest::Light,
            true,
            ThemeMode::Light,
        ),
    ] {
        let tmp = TempDir::new()?;
        let theme_dir = tmp.path().join(label);
        let out_dir = tmp.path().join("dist");
        fs::create_dir_all(&theme_dir)?;
        fs::create_dir_all(&out_dir)?;

        let candidate = write_test_theme(&theme_dir, label, mode_req, light_scene)?;
        assert_eq!(candidate.mode, expected_mode);
        assert!(candidate.apca_lc.abs() >= 75.0);

        let quota = audit_theme_directory_quota(&theme_dir)?;
        assert!(quota.schema_valid);
        assert_eq!(quota.symlink_count, 0);
        assert!(quota.is_valid(), "violations: {:?}", quota.violations);

        let audit = audit_theme_directory(&theme_dir)?;
        assert_eq!(audit.theme_id, label);
        assert_eq!(audit.mode, expected_mode);
        assert!(audit.passes_apca);
        assert!(audit.base_text_lc.abs() >= 75.0);

        let packed = pack_audited_theme_directory(&theme_dir, &out_dir)?;
        assert_eq!(packed.theme_id, label);
        assert!(packed.archive_path.is_file());
        assert!(packed.sha256_path.is_file());

        let archive_bytes = fs::read(&packed.archive_path)?;
        let sidecar = fs::read_to_string(&packed.sha256_path)?;
        let sidecar_hex = sidecar
            .split_whitespace()
            .next()
            .ok_or("missing sha256 digest in sidecar")?;
        let computed_hex = sha256_hex(&archive_bytes);
        assert_eq!(sidecar_hex, computed_hex);
        assert_eq!(packed.sha256_hex, computed_hex);
        verify_sha256_digest(&archive_bytes, sidecar_hex)?;

        let unpacked = verify_and_unpack_theme_archive(&archive_bytes, sidecar_hex)?;
        assert_eq!(unpacked.manifest.id.as_str(), label);
        assert_eq!(
            unpacked.manifest.panel_transition,
            Some(PanelTransitionPreset::OrigamiFold)
        );
        assert_eq!(
            unpacked.manifest.surface_grain,
            Some(SurfaceGrainPreset::PaperFiber)
        );
        assert!(
            unpacked
                .files
                .iter()
                .any(|file| file.relative_path.as_str() == "wallpapers/default.png")
        );
    }
    Ok(())
}

#[test]
fn quota_and_pack_reject_symlink_injection_and_file_count_overflow()
-> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()?;

    let symlink_dir = tmp.path().join("symlink-theme");
    let out_dir = tmp.path().join("out");
    fs::create_dir_all(&symlink_dir)?;
    fs::create_dir_all(&out_dir)?;
    let _ = write_test_theme(
        &symlink_dir,
        "symlink-theme",
        ChameleonModeRequest::Dark,
        false,
    )?;

    #[cfg(unix)]
    {
        let outside = tmp.path().join("secret.txt");
        fs::write(&outside, b"do-not-pack")?;
        symlink(&outside, symlink_dir.join("wallpapers/leak.png"))?;

        let quota = audit_theme_directory_quota(&symlink_dir)?;
        assert_eq!(quota.symlink_count, 1);
        assert!(!quota.is_valid());
        assert!(pack_audited_theme_directory(&symlink_dir, &out_dir).is_err());
    }

    let overflow_dir = tmp.path().join("overflow-theme");
    fs::create_dir_all(&overflow_dir)?;
    let _ = write_test_theme(
        &overflow_dir,
        "overflow-theme",
        ChameleonModeRequest::Dark,
        false,
    )?;
    let extras = overflow_dir.join("extras");
    fs::create_dir_all(&extras)?;
    for idx in 0..49usize {
        fs::write(extras.join(format!("item-{idx:02}.txt")), b"x")?;
    }

    let overflow_quota = audit_theme_directory_quota(&overflow_dir)?;
    assert_eq!(overflow_quota.file_count, 51);
    assert_eq!(overflow_quota.max_files, 50);
    assert!(!overflow_quota.is_valid());
    assert!(pack_audited_theme_directory(&overflow_dir, &out_dir).is_err());
    Ok(())
}

fn parse_rgb(hex: &str) -> Result<RgbColor, Box<dyn std::error::Error>> {
    let raw = hex.strip_prefix('#').unwrap_or(hex);
    if raw.len() != 6 {
        return Err(format!("expected 6-digit hex color, got '{hex}'").into());
    }
    let r = u8::from_str_radix(&raw[0..2], 16)?;
    let g = u8::from_str_radix(&raw[2..4], 16)?;
    let b = u8::from_str_radix(&raw[4..6], 16)?;
    Ok(RgbColor::new(r, g, b))
}

#[test]
fn ten_target_app_exports_roundtrip_dark_and_light_with_clean_rollback()
-> Result<(), Box<dyn std::error::Error>> {
    for (label, mode_req, light_scene, mode) in [
        (
            "lot9-apps-dark",
            ChameleonModeRequest::Dark,
            false,
            ThemeMode::Dark,
        ),
        (
            "lot9-apps-light",
            ChameleonModeRequest::Light,
            true,
            ThemeMode::Light,
        ),
    ] {
        let tmp = TempDir::new()?;
        let config_home = tmp.path().join("config");
        let state_home = tmp.path().join("state");
        let cache_home = tmp.path().join("cache");
        let xdg = XdgPaths::from_roots(state_home, cache_home);

        let pixels = synthetic_wallpaper_pixels(8, 8, light_scene);
        let (_, candidates) = extract_wallpaper_palettes(&pixels, 8, 8, mode_req)?;
        let selected = &candidates[0];
        let seed_rgb = parse_rgb(selected.primary_hex.as_str())?;
        let palette = derive_palette_with_overrides(seed_rgb.to_oklch(), mode, None)?;
        let theme_id = ThemeId::new(label)?;
        let context = TemplateContext::from_palette(&theme_id, mode, &palette);
        let rendered = render_all_templates(&context)?;
        write_rendered_templates(&xdg, &rendered)?;

        let generated_root = xdg.state_generated_dir();
        for rel in ISOLATED_APP_FILES {
            let exported = generated_root.join(rel);
            assert!(exported.is_file(), "missing export: {}", exported.display());
            assert!(fs::metadata(&exported)?.len() > 0);
        }

        let kv_content = fs::read_to_string(generated_root.join("apps/aether.kvconfig"))?;
        assert!(kv_content.contains("[%General]"));

        let original_files: [(&str, &str); 9] = [
            ("kitty/themes/aether.conf", "foreground #111111\n"),
            ("ghostty/config", "font-size = 13\n"),
            ("alacritty/themes/aether.toml", "[colors.primary]\n"),
            ("nvim/colors/aether.lua", "return {}\n"),
            ("btop/themes/aether.theme", "theme[main_bg]=\"#000000\"\n"),
            ("starship.toml", "add_newline = false\n"),
            ("gtk-3.0/gtk.css", "window { background: #101010; }\n"),
            ("gtk-4.0/gtk.css", "window { background: #121212; }\n"),
            ("qt6ct/colors/aether.conf", "[ColorScheme]\n"),
        ];

        for (rel, body) in original_files {
            let path = config_home.join(rel);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&path, body)?;
        }

        for target in ALL_SYMLINK_TARGETS {
            let entries = sync_app_integration_target_in(&config_home, &xdg, "", target)?;
            let matched = entries
                .iter()
                .find(|entry| entry.target == target)
                .ok_or("missing target entry after sync")?;
            assert_eq!(
                matched.presence,
                IntegrationPresence::InstalledAndLinked,
                "target {target:?} did not link"
            );
        }

        let _ = rollback_all_app_integrations_in(&config_home, &xdg, "")?;

        assert_eq!(count_generated_symlinks(&config_home, generated_root)?, 0);
        for (rel, expected_body) in original_files {
            let path = config_home.join(rel);
            let actual = fs::read_to_string(&path)?;
            assert_eq!(
                actual, expected_body,
                "rollback mismatch for {rel} ({label})"
            );
        }

        let pruned = prune_dangling_aether_symlinks_in(&config_home, &xdg)?;
        assert_eq!(pruned, 0);
    }
    Ok(())
}

#[test]
fn studio_ipc_contracts_preserve_serde_default_backward_compatibility()
-> Result<(), Box<dyn std::error::Error>> {
    let legacy_draft_json = r#"{
        "name": "Legacy Draft",
        "theme_id": "legacy-draft",
        "mode": "dark",
        "wallpaper_path": "/tmp/wall.png"
    }"#;
    let draft: StudioThemeDraft = serde_json::from_str(legacy_draft_json)?;
    assert_eq!(draft.variant, StudioPaletteVariant::default());
    assert_eq!(draft.panel_transition, PanelTransitionPreset::OrigamiFold);
    assert_eq!(draft.surface_grain, SurfaceGrainPreset::FilmSubtle);
    assert!(!draft.reuse_pet_for_fetch);
    assert!(!draft.pixel_art);
    assert!(draft.live_wallpaper_path.is_none());
    let roundtrip_draft: StudioThemeDraft = serde_json::from_value(serde_json::to_value(&draft)?)?;
    assert_eq!(roundtrip_draft, draft);

    let legacy_preview_json = r#"{"active":true,"preview_theme_id":"lot9-draft"}"#;
    let preview: StudioLivePreviewStatePayload = serde_json::from_str(legacy_preview_json)?;
    assert!(preview.active);
    assert_eq!(preview.remaining_secs, 0);
    assert!(!preview.reverted);
    assert!(preview.previous_theme_id.is_none());

    let legacy_report_json =
        r#"{"ok":true,"theme_id":"lot9-draft","file_count":3,"unpacked_bytes":1024}"#;
    let report: StudioActionReportPayload = serde_json::from_str(legacy_report_json)?;
    assert!(report.ok);
    assert!(report.output_path.is_none());
    assert!(report.sha256_hex.is_none());
    assert!(report.error.is_none());

    let legacy_quota_json = r#"{"total_bytes":512,"max_bytes":52428800,"file_count":2,"max_files":50,"symlink_count":0,"within_budget":true}"#;
    let quota: StudioQuotaReportPayload = serde_json::from_str(legacy_quota_json)?;
    assert!(quota.within_budget);
    assert!(quota.error.is_none());

    let revert_cmd: IpcCommand = serde_json::from_str(r#"{"type":"studio_live_preview_revert"}"#)?;
    assert_eq!(
        revert_cmd,
        IpcCommand::StudioLivePreviewRevert {
            keep_preview: false
        }
    );
    let keep_cmd: IpcCommand = serde_json::from_str(r#"{"type":"studio_live_preview_keep"}"#)?;
    assert_eq!(keep_cmd, IpcCommand::StudioLivePreviewKeep);
    let start_cmd: IpcCommand = serde_json::from_value(serde_json::json!({
        "type": "studio_live_preview_start",
        "draft": draft
    }))?;
    assert!(matches!(
        start_cmd,
        IpcCommand::StudioLivePreviewStart {
            duration_secs: None,
            ..
        }
    ));
    Ok(())
}
