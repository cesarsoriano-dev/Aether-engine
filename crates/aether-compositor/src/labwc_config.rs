use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{HexColor, ThemeMode};

use crate::error::CompositorError;
use crate::wayland_std::LABWC_THEMERC_OVERRIDE_FILENAME;

const DARK_ACTIVE_BG: &str = "#1e2030";
const DARK_INACTIVE_BG: &str = "#161822";
const DARK_ACTIVE_TEXT: &str = "#e5e9f0";
const DARK_INACTIVE_TEXT: &str = "#7f849c";
const DARK_MENU_BG: &str = "#1a1b26";
const DARK_MENU_TEXT: &str = "#e5e9f0";
const DARK_OSD_BG: &str = "#1a1b26";
const DARK_OSD_TEXT: &str = "#e5e9f0";
const LIGHT_ACTIVE_BG: &str = "#f4f1ea";
const LIGHT_INACTIVE_BG: &str = "#e6e1d6";
const LIGHT_ACTIVE_TEXT: &str = "#111827";
const LIGHT_INACTIVE_TEXT: &str = "#4b5563";
const LIGHT_MENU_BG: &str = "#f8f5ef";
const LIGHT_MENU_TEXT: &str = "#111827";
const LIGHT_OSD_BG: &str = "#f4f1ea";
const LIGHT_OSD_TEXT: &str = "#111827";
const DEFAULT_BORDER_WIDTH: u16 = 2;
const MAX_BORDER_WIDTH: u16 = 12;
const DEFAULT_PADDING_X: u16 = 8;
const DEFAULT_PADDING_Y: u16 = 5;
const MAX_PADDING: u16 = 32;
static LABWC_CONFIG_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackingThemeInput {
    pub theme_mode: ThemeMode,
    pub accent_color: HexColor,
    pub inactive_border: Option<HexColor>,
    pub active_title_bg: Option<HexColor>,
    pub inactive_title_bg: Option<HexColor>,
    pub active_text: Option<HexColor>,
    pub inactive_text: Option<HexColor>,
    pub menu_bg: Option<HexColor>,
    pub menu_text: Option<HexColor>,
    pub osd_bg: Option<HexColor>,
    pub osd_text: Option<HexColor>,
    pub border_width: u16,
    pub titlebar_padding_x: u16,
    pub titlebar_padding_y: u16,
}

impl StackingThemeInput {
    #[must_use]
    pub fn from_mode_and_accent(theme_mode: ThemeMode, accent_color: HexColor) -> Self {
        Self {
            theme_mode,
            accent_color,
            inactive_border: None,
            active_title_bg: None,
            inactive_title_bg: None,
            active_text: None,
            inactive_text: None,
            menu_bg: None,
            menu_text: None,
            osd_bg: None,
            osd_text: None,
            border_width: DEFAULT_BORDER_WIDTH,
            titlebar_padding_x: DEFAULT_PADDING_X,
            titlebar_padding_y: DEFAULT_PADDING_Y,
        }
    }
}

struct ModeDefaults {
    active_bg: &'static str,
    inactive_bg: &'static str,
    active_text: &'static str,
    inactive_text: &'static str,
    menu_bg: &'static str,
    menu_text: &'static str,
    osd_bg: &'static str,
    osd_text: &'static str,
}

fn defaults_for_mode(mode: ThemeMode) -> ModeDefaults {
    match mode {
        ThemeMode::Dark => ModeDefaults {
            active_bg: DARK_ACTIVE_BG,
            inactive_bg: DARK_INACTIVE_BG,
            active_text: DARK_ACTIVE_TEXT,
            inactive_text: DARK_INACTIVE_TEXT,
            menu_bg: DARK_MENU_BG,
            menu_text: DARK_MENU_TEXT,
            osd_bg: DARK_OSD_BG,
            osd_text: DARK_OSD_TEXT,
        },
        ThemeMode::Light => ModeDefaults {
            active_bg: LIGHT_ACTIVE_BG,
            inactive_bg: LIGHT_INACTIVE_BG,
            active_text: LIGHT_ACTIVE_TEXT,
            inactive_text: LIGHT_INACTIVE_TEXT,
            menu_bg: LIGHT_MENU_BG,
            menu_text: LIGHT_MENU_TEXT,
            osd_bg: LIGHT_OSD_BG,
            osd_text: LIGHT_OSD_TEXT,
        },
    }
}

#[must_use]
pub fn sanitize_themerc_hex<'a>(raw: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit) {
        trimmed
    } else {
        fallback
    }
}

fn resolve_hex<'a>(opt: Option<&'a HexColor>, fallback: &'a str) -> &'a str {
    opt.map_or(fallback, |hex| sanitize_themerc_hex(hex.as_str(), fallback))
}

#[must_use]
pub fn render_openbox_themerc(input: &StackingThemeInput) -> String {
    let d = defaults_for_mode(input.theme_mode);
    let accent = sanitize_themerc_hex(input.accent_color.as_str(), d.active_text);
    let inactive_border = resolve_hex(input.inactive_border.as_ref(), d.inactive_bg);
    let active_bg = resolve_hex(input.active_title_bg.as_ref(), d.active_bg);
    let inactive_bg = resolve_hex(input.inactive_title_bg.as_ref(), d.inactive_bg);
    let active_text = resolve_hex(input.active_text.as_ref(), d.active_text);
    let inactive_text = resolve_hex(input.inactive_text.as_ref(), d.inactive_text);
    let menu_bg = resolve_hex(input.menu_bg.as_ref(), d.menu_bg);
    let menu_text = resolve_hex(input.menu_text.as_ref(), d.menu_text);
    let osd_bg = resolve_hex(input.osd_bg.as_ref(), d.osd_bg);
    let osd_text = resolve_hex(input.osd_text.as_ref(), d.osd_text);
    let border_width = input.border_width.clamp(0, MAX_BORDER_WIDTH);
    let pad_x = input.titlebar_padding_x.clamp(0, MAX_PADDING);
    let pad_y = input.titlebar_padding_y.clamp(0, MAX_PADDING);

    let mut out = String::new();
    let _ = writeln!(out, "border.width: {border_width}");
    let _ = writeln!(out, "window.border.color: {accent}");
    let _ = writeln!(out, "window.active.border.color: {accent}");
    let _ = writeln!(out, "window.inactive.border.color: {inactive_border}");
    let _ = writeln!(out, "window.active.title.bg.color: {active_bg}");
    let _ = writeln!(out, "window.inactive.title.bg.color: {inactive_bg}");
    let _ = writeln!(out, "window.active.label.text.color: {active_text}");
    let _ = writeln!(out, "window.inactive.label.text.color: {inactive_text}");
    let _ = writeln!(
        out,
        "window.active.button.unpressed.image.color: {active_text}"
    );
    let _ = writeln!(
        out,
        "window.inactive.button.unpressed.image.color: {inactive_text}"
    );
    let _ = writeln!(out, "window.titlebar.padding.width: {pad_x}");
    let _ = writeln!(out, "window.titlebar.padding.height: {pad_y}");
    let _ = writeln!(out, "menu.items.bg.color: {menu_bg}");
    let _ = writeln!(out, "menu.items.text.color: {menu_text}");
    let _ = writeln!(out, "menu.items.active.bg.color: {accent}");
    let _ = writeln!(out, "menu.items.active.text.color: {menu_bg}");
    let _ = writeln!(out, "osd.window-switcher.bg.color: {osd_bg}");
    let _ = writeln!(out, "osd.window-switcher.border.color: {accent}");
    let _ = writeln!(
        out,
        "osd.window-switcher.item.active.border.color: {accent}"
    );
    let _ = writeln!(out, "osd.window-switcher.label.text.color: {osd_text}");
    out
}

pub fn write_labwc_themerc_override_from_input(
    output_dir: &Path,
    input: &StackingThemeInput,
) -> Result<PathBuf, CompositorError> {
    fs::create_dir_all(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    let target = output_dir.join(LABWC_THEMERC_OVERRIDE_FILENAME);
    let seq = LABWC_CONFIG_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = output_dir.join(format!(
        ".{LABWC_THEMERC_OVERRIDE_FILENAME}.tmp.{}.{seq}",
        std::process::id()
    ));
    let rendered = render_openbox_themerc(input);
    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(rendered.as_bytes())?;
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
    if let Err(source) = fs::rename(&tmp_path, &target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: target,
            source,
        });
    }
    let dir = File::open(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    dir.sync_all().map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    Ok(target)
}

pub fn ensure_labwc_themerc_override_materialized(
    output_dir: &Path,
    input: &StackingThemeInput,
) -> Result<PathBuf, CompositorError> {
    let target = output_dir.join(LABWC_THEMERC_OVERRIDE_FILENAME);
    if target.exists() {
        return Ok(target);
    }
    write_labwc_themerc_override_from_input(output_dir, input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_distinct_dark_and_light_themerc_palettes()
    -> Result<(), aether_protocol::ProtocolError> {
        let dark =
            StackingThemeInput::from_mode_and_accent(ThemeMode::Dark, HexColor::new("#7aa2f7")?);
        let light =
            StackingThemeInput::from_mode_and_accent(ThemeMode::Light, HexColor::new("#2e3440")?);
        let dark_out = render_openbox_themerc(&dark);
        let light_out = render_openbox_themerc(&light);

        assert!(dark_out.contains("window.active.title.bg.color: #1e2030"));
        assert!(dark_out.contains("window.active.label.text.color: #e5e9f0"));
        assert!(dark_out.contains("window.active.button.unpressed.image.color: #e5e9f0"));
        assert!(dark_out.contains("window.border.color: #7aa2f7"));
        assert!(dark_out.contains("menu.items.bg.color: #1a1b26"));
        assert!(dark_out.contains("osd.window-switcher.border.color: #7aa2f7"));

        assert!(light_out.contains("window.active.title.bg.color: #f4f1ea"));
        assert!(light_out.contains("window.active.label.text.color: #111827"));
        assert!(light_out.contains("window.inactive.label.text.color: #4b5563"));
        assert!(light_out.contains("menu.items.bg.color: #f8f5ef"));
        assert!(light_out.contains("osd.window-switcher.label.text.color: #111827"));
        Ok(())
    }

    #[test]
    fn sanitizes_malformed_and_injection_hex_values() {
        assert_eq!(sanitize_themerc_hex("#a1b2c3", "#000000"), "#a1b2c3");
        assert_eq!(sanitize_themerc_hex(" #AABBCC ", "#000000"), "#AABBCC");
        assert_eq!(
            sanitize_themerc_hex("#123456\nexec rm", "#111827"),
            "#111827"
        );
        assert_eq!(sanitize_themerc_hex("red", "#111827"), "#111827");
        assert_eq!(sanitize_themerc_hex("#12345", "#111827"), "#111827");
    }
}
