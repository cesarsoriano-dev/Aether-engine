#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use aether_core::{
    PORTAL_FAMILIES, PortalBuildOptions, PortalThemesCatalog, build_theme_portal_with_options,
    classify_theme_family, load_theme_registry, render_theme_portal_html,
};

#[test]
fn portal_build_is_byte_identical_across_runs() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let registry_path = manifest_dir.join("../../themes/registry.json");
    let mascot_dir = manifest_dir.join("../../docs/assets/demos/mascots");
    let registry = load_theme_registry(&registry_path)?;

    let first_tmp = tempfile::tempdir()?;
    let second_tmp = tempfile::tempdir()?;

    let first_opts = PortalBuildOptions {
        out_dir: first_tmp.path().to_path_buf(),
        assets_prefix: Some("assets/demos/mascots".to_owned()),
        mascot_scan_dir: Some(mascot_dir.clone()),
    };
    let second_opts = PortalBuildOptions {
        out_dir: second_tmp.path().to_path_buf(),
        assets_prefix: Some("assets/demos/mascots".to_owned()),
        mascot_scan_dir: Some(mascot_dir),
    };

    let first_report = build_theme_portal_with_options(&registry, &first_opts)?;
    let second_report = build_theme_portal_with_options(&registry, &second_opts)?;

    assert_eq!(
        fs::read(&first_report.output_path)?,
        fs::read(&second_report.output_path)?
    );
    assert_eq!(
        fs::read(&first_report.catalog_path)?,
        fs::read(&second_report.catalog_path)?
    );
    Ok(())
}

#[test]
fn portal_neutralizes_xss_payloads_across_all_fields() -> Result<(), Box<dyn std::error::Error>> {
    let registry_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/registry.json");
    let mut registry = load_theme_registry(&registry_path)?;
    let first = registry.themes.first_mut().ok_or("registry is empty")?;
    first.name = "<script>alert('name')</script>".to_owned();
    first.author = "\"onmouseover=\"alert('author')".to_owned();
    first.color_strategy = "<img src=x onerror=alert('harmony')>".to_owned();
    first.seed_hex = "#123456;background:url(javascript:alert(1))".to_owned();

    let html = render_theme_portal_html(&registry)?;
    assert!(!html.contains("<script>alert("));
    assert!(!html.contains("<img src=x onerror="));
    assert!(!html.contains("javascript:alert"));
    assert!(!html.contains("innerHTML"));
    assert!(html.contains("&lt;script&gt;alert(&#39;name&#39;)&lt;/script&gt;"));
    assert!(html.contains("&quot;onmouseover=&quot;alert(&#39;author&#39;)"));
    assert!(html.contains("&lt;img src=x onerror=alert(&#39;harmony&#39;)&gt;"));
    assert!(html.contains("#4f7cac"));
    Ok(())
}

#[test]
fn portal_classifies_all_53_themes_with_valid_families() -> Result<(), Box<dyn std::error::Error>> {
    let registry_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/registry.json");
    let registry = load_theme_registry(&registry_path)?;
    let tmp = tempfile::tempdir()?;
    let options = PortalBuildOptions {
        out_dir: tmp.path().to_path_buf(),
        assets_prefix: None,
        mascot_scan_dir: None,
    };
    let report = build_theme_portal_with_options(&registry, &options)?;
    let catalog: PortalThemesCatalog = serde_json::from_slice(&fs::read(&report.catalog_path)?)?;

    assert_eq!(catalog.total_count, 53);
    assert_eq!(catalog.dark_count + catalog.light_count, 53);
    assert_eq!(catalog.themes.len(), 53);
    for entry in &catalog.themes {
        assert!(!entry.family.is_empty());
        assert!(PORTAL_FAMILIES.contains(&entry.family.as_str()));
        assert_eq!(entry.family, classify_theme_family(&entry.id));
        assert!(entry.primary_color.starts_with('#'));
        assert!(entry.secondary_color.starts_with('#'));
        assert!(entry.tertiary_color.starts_with('#'));
        assert_eq!(
            entry.apply_command,
            format!("aetherctl theme apply {}", entry.id)
        );
    }
    Ok(())
}
