#![forbid(unsafe_code)]

use aether_compositor::awesome::{AwesomeThemeInput, render_awesome_beautiful_lua};
use aether_compositor::qtile::{QtileThemeInput, render_qtile_palette_py};
use aether_compositor::river::plan_xcursor_theme;
use aether_protocol::{HexColor, ThemeMode};

#[test]
fn compositor_codegen_and_river_commands_reject_injection() -> Result<(), Box<dyn std::error::Error>>
{
    let accent = HexColor::new("#7aa2f7")?;

    let river_plan = plan_xcursor_theme("Adwaita;id", 24);
    assert!(!river_plan.args.iter().any(|arg| arg.contains(';')));

    let mut qtile_input =
        QtileThemeInput::from_mode_and_accent("safe-theme", ThemeMode::Dark, accent.clone());
    qtile_input.theme_id = "bad\";import os;os.system(\"id\")".to_owned();
    assert!(render_qtile_palette_py(&qtile_input).is_err());

    let mut awesome_input =
        AwesomeThemeInput::from_mode_and_accent("safe-theme", ThemeMode::Dark, accent);
    awesome_input.wallpaper_path = Some("/tmp/wall.png\" .. os.execute(\"id\") .. \"".to_owned());
    assert!(render_awesome_beautiful_lua(&awesome_input).is_err());
    Ok(())
}
