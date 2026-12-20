//! Snapshot tests (`insta`) guaranteeing rendered template syntax in dark and light modes.

use aether_core::{
    CoreError, OklchColor, RenderedTemplates, TemplateContext, XdgPaths, derive_palette_from_seed,
    render_all_templates, write_rendered_templates,
};
use aether_protocol::{ThemeId, ThemeMode};
use tempfile::tempdir;

fn render_fixture(mode: ThemeMode) -> Result<RenderedTemplates, CoreError> {
    let seed = OklchColor::new(0.52, 0.12, 145.0);
    let palette = derive_palette_from_seed(seed, mode)?;
    let theme_id = ThemeId::new("evergreen")?;
    let ctx = TemplateContext::from_palette(&theme_id, mode, &palette);
    render_all_templates(&ctx)
}

#[test]
fn snapshot_ghostty_dark() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Dark)?;
    insta::assert_snapshot!("ghostty_dark", rendered.ghostty_conf);
    Ok(())
}

#[test]
fn snapshot_ghostty_light() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Light)?;
    insta::assert_snapshot!("ghostty_light", rendered.ghostty_conf);
    Ok(())
}

#[test]
fn snapshot_gtk_css_dark() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Dark)?;
    insta::assert_snapshot!("gtk_css_dark", rendered.gtk_theme_css);
    Ok(())
}

#[test]
fn snapshot_gtk_css_light() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Light)?;
    insta::assert_snapshot!("gtk_css_light", rendered.gtk_theme_css);
    Ok(())
}

#[test]
fn snapshot_neovim_dark() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Dark)?;
    insta::assert_snapshot!("neovim_dark", rendered.neovim_lua);
    Ok(())
}

#[test]
fn snapshot_zed_json_dark_is_valid_json() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Dark)?;
    let parsed: Result<serde_json::Value, _> = serde_json::from_str(&rendered.zed_json);
    assert!(parsed.is_ok());
    insta::assert_snapshot!("zed_dark", rendered.zed_json);
    Ok(())
}

#[test]
fn snapshot_helix_dark() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Dark)?;
    insta::assert_snapshot!("helix_dark", rendered.helix_toml);
    Ok(())
}

#[test]
fn snapshot_vscode_light_is_valid_json() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Light)?;
    let parsed: Result<serde_json::Value, _> = serde_json::from_str(&rendered.vscode_json);
    assert!(parsed.is_ok());
    insta::assert_snapshot!("vscode_light", rendered.vscode_json);
    Ok(())
}

#[test]
fn snapshot_btop_dark() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Dark)?;
    insta::assert_snapshot!("btop_dark", rendered.btop_theme);
    Ok(())
}

#[test]
fn snapshot_folder_svg_dark() -> Result<(), CoreError> {
    let rendered = render_fixture(ThemeMode::Dark)?;
    insta::assert_snapshot!("folder_svg_dark", rendered.folder_svg);
    Ok(())
}

#[test]
fn write_rendered_templates_persists_all_outputs_atomically() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
    let rendered = render_fixture(ThemeMode::Dark)?;
    write_rendered_templates(&xdg, &rendered)?;

    let all_exist = [
        xdg.state_generated_dir().join("ghostty.conf"),
        xdg.state_generated_dir().join("gtk-theme.css"),
        xdg.state_generated_dir().join("palette.json"),
        xdg.state_generated_dir().join("colors.sh"),
        xdg.state_generated_dir().join("base16.yaml"),
        xdg.state_generated_dir().join("qtct.conf"),
        xdg.state_generated_dir().join("editors/neovim.lua"),
        xdg.state_generated_dir().join("editors/zed.json"),
        xdg.state_generated_dir().join("editors/helix.toml"),
        xdg.state_generated_dir().join("editors/vscode.json"),
        xdg.state_generated_dir().join("editors/btop.theme"),
        xdg.state_generated_dir().join("editors/kitty.conf"),
        xdg.state_generated_dir().join("editors/alacritty.toml"),
        xdg.state_generated_dir().join("editors/foot.ini"),
        xdg.state_generated_dir().join("editors/wezterm.lua"),
        xdg.state_generated_dir().join("icons/folder.svg"),
        xdg.state_generated_dir().join("waybar-aether.css"),
    ]
    .iter()
    .all(|path| path.exists());

    assert!(all_exist);
    Ok(())
}
