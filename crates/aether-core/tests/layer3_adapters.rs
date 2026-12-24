use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use aether_core::{
    CoreError, OklchColor, TemplateContext, XdgPaths, build_backup_path, derive_palette_from_seed,
    inspect_app_integrations_in, parse_firefox_profiles_ini, parse_obsidian_vault_path,
    render_all_templates, rollback_app_integration_target_in, rollback_atomic_symlink,
    sync_app_integration_target_in, sync_app_integrations_in, write_rendered_templates,
};
use aether_protocol::{AppIntegrationTarget, IntegrationPresence, ThemeId, ThemeMode};
use tempfile::tempdir;

fn render_mode(
    mode: ThemeMode,
) -> Result<(TemplateContext, aether_core::RenderedTemplates), CoreError> {
    let seed = OklchColor::new(0.54, 0.14, 155.0);
    let palette = derive_palette_from_seed(seed, mode)?;
    let theme_id = ThemeId::new("evergreen")?;
    let ctx = TemplateContext::from_palette(&theme_id, mode, &palette);
    let rendered = render_all_templates(&ctx)?;
    Ok((ctx, rendered))
}

fn assert_layer3_mode_tokens(mode: ThemeMode, mode_name: &str) -> Result<(), CoreError> {
    let (ctx, rendered) = render_mode(mode)?;
    let l3 = &rendered.layer3;

    assert!(l3.firefox_userchrome_css.contains(":root {"));
    assert!(l3.firefox_userchrome_css.contains(&ctx.primary));
    assert!(l3.firefox_userchrome_css.contains(&ctx.bg));
    assert!(l3.firefox_userchrome_css.contains("#navigator-toolbox"));

    assert!(l3.spicetify_color_ini.contains("[Aether]"));
    assert!(
        l3.spicetify_color_ini
            .contains(ctx.primary.trim_start_matches('#'))
    );
    assert!(!l3.spicetify_color_ini.contains('#'));

    assert!(l3.vesktop_theme_css.contains("@name Aether (evergreen)"));
    assert!(l3.vesktop_theme_css.contains("--background-primary:"));
    assert!(l3.vesktop_theme_css.contains(&ctx.primary));

    assert!(
        l3.obsidian_snippet_css
            .contains(&format!(".theme-{mode_name}"))
    );
    assert!(l3.obsidian_snippet_css.contains("--interactive-accent:"));
    assert!(l3.obsidian_snippet_css.contains(&ctx.on_primary));

    assert!(l3.zellij_theme_kdl.contains("themes {"));
    assert!(l3.zellij_theme_kdl.contains("aether {"));
    assert!(l3.zellij_theme_kdl.contains(&format!("fg \"{}\"", ctx.fg)));

    assert!(l3.tmux_theme_conf.contains("set -g status-style"));
    assert!(l3.tmux_theme_conf.contains(&ctx.surface));
    assert!(l3.tmux_theme_conf.contains(&ctx.primary));

    assert!(l3.starship_toml.contains("palette = \"aether\""));
    assert!(l3.starship_toml.contains("[palettes.aether]"));
    assert!(l3.starship_toml.contains(&ctx.secondary));
    Ok(())
}

#[test]
fn layer3_templates_render_valid_tokens_dark_and_light() -> Result<(), CoreError> {
    assert_layer3_mode_tokens(ThemeMode::Dark, "dark")?;
    assert_layer3_mode_tokens(ThemeMode::Light, "light")?;

    let dir = tempdir().map_err(|source| CoreError::Io {
        path: PathBuf::from("tempdir"),
        source,
    })?;
    let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
    let (_, rendered) = render_mode(ThemeMode::Dark)?;
    write_rendered_templates(&xdg, &rendered)?;

    for name in [
        "firefox-userChrome.css",
        "spicetify-color.ini",
        "vesktop-aether.theme.css",
        "obsidian-aether.css",
        "zellij-aether.kdl",
        "tmux-aether.conf",
        "starship-aether.toml",
    ] {
        assert!(
            xdg.state_generated_dir()
                .join("layer3")
                .join(name)
                .is_file(),
            "missing rendered layer3 template {name}"
        );
    }
    Ok(())
}

#[test]
fn firefox_profiles_ini_parser_handles_variants_and_rejects_traversal() {
    let base = PathBuf::from("/home/alice/.mozilla/firefox");

    let with_install = r#"
[Install4F96D1932A9F858E]
Default=abcd1234.default-release
Locked=1

[Profile0]
Name=default
IsRelative=1
Path=old.default
Default=1
"#;
    assert_eq!(
        parse_firefox_profiles_ini(with_install, &base),
        Some(base.join("abcd1234.default-release"))
    );

    let with_abs = r#"
[Profile0]
Name=work
IsRelative=0
Path=/opt/ff-profile
Default=1
"#;
    assert_eq!(
        parse_firefox_profiles_ini(with_abs, &base),
        Some(PathBuf::from("/opt/ff-profile"))
    );

    let fallback_first = r#"
[Profile0]
Name=first
IsRelative=1
Path=first.profile
"#;
    assert_eq!(
        parse_firefox_profiles_ini(fallback_first, &base),
        Some(base.join("first.profile"))
    );

    let traversal = r#"
[Install123]
Default=../../etc
[Profile0]
Name=evil
IsRelative=1
Path=../outside
"#;
    assert_eq!(parse_firefox_profiles_ini(traversal, &base), None);
    assert_eq!(parse_firefox_profiles_ini("", &base), None);
}

#[test]
fn obsidian_json_parser_prefers_open_vault_and_rejects_unsafe_paths() {
    let ok = r#"{
        "vaults": {
            "a": { "path": "/home/alice/notes-old" },
            "b": { "path": "/home/alice/notes-active", "open": true }
        }
    }"#;
    assert_eq!(
        parse_obsidian_vault_path(ok),
        Some(PathBuf::from("/home/alice/notes-active"))
    );

    let fallback = r#"{"vaults":{"a":{"path":"/home/alice/notes"}}}"#;
    assert_eq!(
        parse_obsidian_vault_path(fallback),
        Some(PathBuf::from("/home/alice/notes"))
    );

    let unsafe_rel = r#"{"vaults":{"a":{"path":"relative/notes"}}}"#;
    assert_eq!(parse_obsidian_vault_path(unsafe_rel), None);

    let unsafe_traversal = r#"{"vaults":{"a":{"path":"/home/alice/../etc"}}}"#;
    assert_eq!(parse_obsidian_vault_path(unsafe_traversal), None);
    assert_eq!(parse_obsidian_vault_path("{not json"), None);
}

fn assert_starship_backup_and_rollback(
    home: &Path,
    config_home: &Path,
    xdg: &XdgPaths,
    starship_cfg: &Path,
    original_bytes: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let synced_starship =
        sync_app_integration_target_in(config_home, xdg, "", AppIntegrationTarget::Starship)?;
    assert_eq!(
        synced_starship
            .iter()
            .find(|e| e.target == AppIntegrationTarget::Starship)
            .map(|e| e.presence),
        Some(IntegrationPresence::InstalledAndLinked)
    );
    let backup_path = build_backup_path(starship_cfg);
    assert_eq!(fs::read(&backup_path)?, original_bytes);

    let _ = sync_app_integration_target_in(config_home, xdg, "", AppIntegrationTarget::Starship)?;
    assert_eq!(fs::read(&backup_path)?, original_bytes);

    let unrelated = home.join("unrelated.toml");
    fs::write(&unrelated, b"keep me")?;
    assert!(!rollback_atomic_symlink(
        &unrelated,
        &xdg.state_generated_dir()
            .join("layer3/starship-aether.toml"),
    )?);
    assert_eq!(fs::read(&unrelated)?, b"keep me");

    let foreign_link = home.join("foreign.toml");
    symlink(home.join("other.toml"), &foreign_link)?;
    assert!(!rollback_atomic_symlink(
        &foreign_link,
        &xdg.state_generated_dir()
            .join("layer3/starship-aether.toml"),
    )?);
    assert!(foreign_link.is_symlink());

    let after_rollback =
        rollback_app_integration_target_in(config_home, xdg, "", AppIntegrationTarget::Starship)?;
    assert_eq!(
        after_rollback
            .iter()
            .find(|e| e.target == AppIntegrationTarget::Starship)
            .map(|e| e.presence),
        Some(IntegrationPresence::InstalledPending)
    );
    assert!(!fs::symlink_metadata(starship_cfg)?.file_type().is_symlink());
    assert_eq!(fs::read(starship_cfg)?, original_bytes);
    assert!(!backup_path.exists());
    Ok(())
}

#[test]
fn layer3_opt_in_backup_preservation_and_byte_exact_rollback()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let home = dir.path();
    let config_home = home.join(".config");
    let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
    let (_, rendered) = render_mode(ThemeMode::Dark)?;
    write_rendered_templates(&xdg, &rendered)?;

    let starship_cfg = config_home.join("starship.toml");
    let original_bytes = b"format = \"$directory$character\"\n# user custom\n";
    fs::create_dir_all(&config_home)?;
    fs::write(&starship_cfg, original_bytes)?;

    let ff_profile = home.join(".mozilla/firefox/abc.default-release");
    fs::create_dir_all(&ff_profile)?;
    fs::write(
        home.join(".mozilla/firefox/profiles.ini"),
        "[Install1]\nDefault=abc.default-release\n",
    )?;

    let vault = home.join("Vault");
    fs::create_dir_all(&vault)?;
    fs::create_dir_all(config_home.join("obsidian"))?;
    fs::write(
        config_home.join("obsidian/obsidian.json"),
        format!(
            r#"{{"vaults":{{"v1":{{"path":"{}","open":true}}}}}}"#,
            vault.display()
        ),
    )?;
    fs::create_dir_all(config_home.join("vesktop/themes"))?;
    fs::create_dir_all(config_home.join("zellij/themes"))?;

    let initial = inspect_app_integrations_in(&config_home, &xdg, "");
    assert_eq!(initial.len(), 24);
    let starship_entry = initial
        .iter()
        .find(|e| e.target == AppIntegrationTarget::Starship)
        .ok_or("missing starship entry")?;
    assert!(starship_entry.opt_in_only);
    assert_eq!(
        starship_entry.presence,
        IntegrationPresence::InstalledPending
    );

    let after_bulk = sync_app_integrations_in(&config_home, &xdg, "")?;
    assert_eq!(after_bulk.len(), 24);
    assert_eq!(fs::read(&starship_cfg)?, original_bytes);
    assert!(!build_backup_path(&starship_cfg).exists());
    assert!(ff_profile.join("chrome/userChrome.css").is_symlink());
    assert!(vault.join(".obsidian/snippets/aether.css").is_symlink());
    assert!(
        config_home
            .join("vesktop/themes/aether.theme.css")
            .is_symlink()
    );
    assert!(config_home.join("zellij/themes/aether.kdl").is_symlink());
    assert!(!config_home.join("spicetify").exists());
    assert_eq!(
        after_bulk
            .iter()
            .find(|e| e.target == AppIntegrationTarget::Zen)
            .map(|e| e.presence),
        Some(IntegrationPresence::NotInstalled)
    );

    assert_starship_backup_and_rollback(home, &config_home, &xdg, &starship_cfg, original_bytes)
}
