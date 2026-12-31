use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{EffectsConfig, GeometryConfig, HexColor, ThemeMode};

use crate::error::CompositorError;
use crate::sway::build_swayfx_effect_commands;

pub const SWAY_THEME_CONF_FILENAME: &str = "aether-theme.conf";
const DEFAULT_CURSOR_THEME: &str = "default";
const DEFAULT_CURSOR_SIZE: u16 = 24;
const MIN_CURSOR_SIZE: u16 = 12;
const MAX_CURSOR_SIZE: u16 = 96;
const MAX_CURSOR_NAME_LEN: usize = 64;
const DARK_BG_HEX: &str = "#1a1b26";
const DARK_INACTIVE_HEX: &str = "#414868";
const DARK_UNFOCUSED_HEX: &str = "#24283b";
const DARK_TEXT_HEX: &str = "#ffffff";
const DARK_URGENT_HEX: &str = "#f7768e";
const LIGHT_BG_HEX: &str = "#f4f1ea";
const LIGHT_INACTIVE_HEX: &str = "#64748b";
const LIGHT_UNFOCUSED_HEX: &str = "#cbd5e1";
const LIGHT_TEXT_HEX: &str = "#111827";
const LIGHT_URGENT_HEX: &str = "#dc2626";
static SWAY_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq)]
pub struct SwayThemeConfigInput {
    pub theme_mode: ThemeMode,
    pub accent_color: HexColor,
    pub secondary_color: Option<HexColor>,
    pub geometry: GeometryConfig,
    pub effects: EffectsConfig,
    pub cursor_theme: String,
    pub cursor_size: u16,
    pub is_swayfx: bool,
    pub eco_mode: bool,
    pub solid_glass: bool,
}

impl SwayThemeConfigInput {
    #[must_use]
    pub fn default_dark(accent_color: HexColor) -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            accent_color,
            secondary_color: None,
            geometry: GeometryConfig {
                rounding: 8,
                border_size: 2,
                gaps_in: 6,
                gaps_out: 10,
            },
            effects: EffectsConfig {
                blur_enabled: true,
                blur_size: 8,
                blur_passes: 3,
                wallpaper_transition: None,
                screen_shader: None,
            },
            cursor_theme: DEFAULT_CURSOR_THEME.to_owned(),
            cursor_size: DEFAULT_CURSOR_SIZE,
            is_swayfx: false,
            eco_mode: false,
            solid_glass: false,
        }
    }
}

struct SwayModePalette {
    bg: &'static str,
    inactive: &'static str,
    unfocused: &'static str,
    text: &'static str,
    urgent: &'static str,
}

fn palette_for_mode(mode: ThemeMode) -> SwayModePalette {
    match mode {
        ThemeMode::Dark => SwayModePalette {
            bg: DARK_BG_HEX,
            inactive: DARK_INACTIVE_HEX,
            unfocused: DARK_UNFOCUSED_HEX,
            text: DARK_TEXT_HEX,
            urgent: DARK_URGENT_HEX,
        },
        ThemeMode::Light => SwayModePalette {
            bg: LIGHT_BG_HEX,
            inactive: LIGHT_INACTIVE_HEX,
            unfocused: LIGHT_UNFOCUSED_HEX,
            text: LIGHT_TEXT_HEX,
            urgent: LIGHT_URGENT_HEX,
        },
    }
}

#[must_use]
pub fn sanitize_sway_cursor_theme(raw: &str) -> &str {
    let trimmed = raw.trim();
    let valid_len = !trimmed.is_empty() && trimmed.len() <= MAX_CURSOR_NAME_LEN;
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if valid_len && valid_chars {
        trimmed
    } else {
        DEFAULT_CURSOR_THEME
    }
}

#[must_use]
pub fn default_sway_generated_dir() -> Option<PathBuf> {
    if let Ok(state_home) = env::var("XDG_STATE_HOME")
        && !state_home.is_empty()
    {
        return Some(
            PathBuf::from(state_home)
                .join("aether")
                .join("generated")
                .join("sway"),
        );
    }
    let home = env::var("HOME").ok().filter(|v| !v.is_empty())?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("aether")
            .join("generated")
            .join("sway"),
    )
}

#[must_use]
pub fn render_sway_theme_conf(input: &SwayThemeConfigInput) -> String {
    let mut out = String::new();
    let border = input.geometry.border_size.min(16);
    let gaps_in = input.geometry.gaps_in.min(64);
    let gaps_out = input.geometry.gaps_out.min(64);
    let accent = input.accent_color.as_str();
    let indicator = input
        .secondary_color
        .as_ref()
        .map_or(accent, HexColor::as_str);
    let pal = palette_for_mode(input.theme_mode);
    let cursor = sanitize_sway_cursor_theme(&input.cursor_theme);
    let cursor_size = input.cursor_size.clamp(MIN_CURSOR_SIZE, MAX_CURSOR_SIZE);

    let _ = writeln!(out, "default_border pixel {border}");
    let _ = writeln!(out, "default_floating_border pixel {border}");
    let _ = writeln!(out, "gaps inner {gaps_in}");
    let _ = writeln!(out, "gaps outer {gaps_out}");
    let _ = writeln!(
        out,
        "client.focused {accent} {accent} {} {indicator} {accent}",
        pal.text
    );
    let _ = writeln!(
        out,
        "client.focused_inactive {} {} {} {} {}",
        pal.inactive, pal.inactive, pal.text, pal.inactive, pal.inactive
    );
    let _ = writeln!(
        out,
        "client.unfocused {} {} {} {} {}",
        pal.unfocused, pal.unfocused, pal.text, pal.unfocused, pal.unfocused
    );
    let _ = writeln!(
        out,
        "client.urgent {} {} {} {} {}",
        pal.urgent, pal.urgent, pal.text, pal.urgent, pal.urgent
    );
    let _ = writeln!(out, "client.background {}", pal.bg);
    let _ = writeln!(out, "seat seat0 xcursor_theme {cursor} {cursor_size}");

    if input.is_swayfx && !input.eco_mode {
        for cmd in build_swayfx_effect_commands(
            &input.effects,
            input.geometry.rounding,
            input.eco_mode,
            input.solid_glass,
        ) {
            let _ = writeln!(out, "{cmd}");
        }
    }

    out
}

pub fn write_sway_theme_conf_atomic(
    output_dir: &Path,
    input: &SwayThemeConfigInput,
) -> Result<PathBuf, CompositorError> {
    let path = output_dir.join(SWAY_THEME_CONF_FILENAME);
    let rendered = render_sway_theme_conf(input);
    write_atomic_sway_file(&path, rendered.as_bytes())?;
    Ok(path)
}

pub fn ensure_sway_theme_conf_materialized(
    output_dir: &Path,
    input: &SwayThemeConfigInput,
) -> Result<bool, CompositorError> {
    let path = output_dir.join(SWAY_THEME_CONF_FILENAME);
    if path.is_file() {
        return Ok(false);
    }
    let _ = write_sway_theme_conf_atomic(output_dir, input)?;
    Ok(true)
}

fn write_atomic_sway_file(target: &Path, bytes: &[u8]) -> Result<(), CompositorError> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    let seq = SWAY_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(SWAY_THEME_CONF_FILENAME);
    let tmp_path = parent.join(format!(".{name}.tmp.{}.{seq}", std::process::id()));

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(source) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: tmp_path,
            source,
        });
    }

    if let Err(source) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: target.to_path_buf(),
            source,
        });
    }

    let dir = File::open(parent).map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    dir.sync_all().map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_vanilla_without_swayfx_directives_and_with_swayfx_when_enabled()
    -> Result<(), CompositorError> {
        let vanilla_in = SwayThemeConfigInput::default_dark(HexColor::new("#7aa2f7")?);
        let vanilla = render_sway_theme_conf(&vanilla_in);
        assert!(vanilla.contains("default_border pixel 2"));
        assert!(vanilla.contains("default_floating_border pixel 2"));
        assert!(vanilla.contains("gaps inner 6"));
        assert!(vanilla.contains("gaps outer 10"));
        assert!(!vanilla.contains("corner_radius"));
        assert!(!vanilla.contains("blur"));
        assert!(!vanilla.contains("shadows"));
        assert!(!vanilla.contains("layer_effects"));

        let mut fx_in = vanilla_in.clone();
        fx_in.is_swayfx = true;
        let fx = render_sway_theme_conf(&fx_in);
        assert!(fx.contains("corner_radius 8"));
        assert!(fx.contains("blur enable"));
        assert!(fx.contains("shadows enable"));
        assert!(fx.contains("layer_effects \"quickshell\""));

        fx_in.eco_mode = true;
        let eco_fx = render_sway_theme_conf(&fx_in);
        assert!(!eco_fx.contains("blur enable"));
        assert!(!eco_fx.contains("shadows enable"));
        Ok(())
    }

    #[test]
    fn differentiates_light_and_dark_palette_contrast_classes() -> Result<(), CompositorError> {
        let dark = render_sway_theme_conf(&SwayThemeConfigInput::default_dark(HexColor::new(
            "#34d399",
        )?));
        assert!(dark.contains("client.focused #34d399 #34d399 #ffffff"));
        assert!(dark.contains("client.urgent #f7768e"));
        assert!(dark.contains("client.background #1a1b26"));

        let mut light_in = SwayThemeConfigInput::default_dark(HexColor::new("#1f2937")?);
        light_in.theme_mode = ThemeMode::Light;
        light_in.secondary_color = Some(HexColor::new("#52525b")?);
        let light = render_sway_theme_conf(&light_in);
        assert!(light.contains("client.focused #1f2937 #1f2937 #111827 #52525b #1f2937"));
        assert!(light.contains("client.urgent #dc2626"));
        assert!(light.contains("client.background #f4f1ea"));
        Ok(())
    }

    #[test]
    fn sanitizes_cursor_theme_tokens_and_clamps_size() -> Result<(), CompositorError> {
        assert_eq!(
            sanitize_sway_cursor_theme("Bibata-Modern-Ice"),
            "Bibata-Modern-Ice"
        );
        assert_eq!(sanitize_sway_cursor_theme("Bad; exec rm -rf"), "default");
        assert_eq!(sanitize_sway_cursor_theme(""), "default");
        assert_eq!(sanitize_sway_cursor_theme("name\"quoted"), "default");

        let mut input = SwayThemeConfigInput::default_dark(HexColor::new("#7aa2f7")?);
        input.cursor_theme = "Evil$(whoami)".to_owned();
        input.cursor_size = 500;
        let rendered = render_sway_theme_conf(&input);
        assert!(rendered.contains("seat seat0 xcursor_theme default 96"));
        assert!(!rendered.contains("whoami"));
        Ok(())
    }

    #[test]
    fn materializes_atomically_and_validates_with_sway_if_installed() -> Result<(), CompositorError>
    {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let dir = env::temp_dir().join(format!(
            "aether-sway-conf-test-{}-{stamp}",
            std::process::id()
        ));
        let input = SwayThemeConfigInput::default_dark(HexColor::new("#7aa2f7")?);
        assert!(ensure_sway_theme_conf_materialized(&dir, &input)?);
        assert!(!ensure_sway_theme_conf_materialized(&dir, &input)?);
        let conf_path = dir.join(SWAY_THEME_CONF_FILENAME);
        assert!(conf_path.is_file());

        if let Ok(output) = std::process::Command::new("sway")
            .args(["-C", "-c"])
            .arg(&conf_path)
            .output()
        {
            assert!(
                output.status.success(),
                "sway -C failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
