use std::fmt::Write as FmtWrite;
use std::path::{Path, PathBuf};

use aether_protocol::ThemeMode;

use crate::error::CoreError;
use crate::storage::write_atomic;

pub const XRESOURCES_FILENAME: &str = "aether.Xresources";
pub const ROFI_RASI_FILENAME: &str = "aether-rofi.rasi";
pub const XRESOURCES_OPT_IN_HINT: &str =
    "#include \".local/state/aether/generated/x11/aether.Xresources\"";
pub const ROFI_OPT_IN_HINT: &str =
    "@import \"~/.local/state/aether/generated/x11/aether-rofi.rasi\"";

const MAX_CURSOR_LEN: usize = 64;
const DARK_ANSI: [&str; 16] = [
    "#1a1b26", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#c0caf5",
    "#414868", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#e5e9f0",
];
const LIGHT_ANSI: [&str; 16] = [
    "#f4f1ea", "#b91c1c", "#15803d", "#b45309", "#1d4ed8", "#7e22ce", "#0e7490", "#1f2937",
    "#64748b", "#dc2626", "#16a34a", "#d97706", "#2563eb", "#9333ea", "#0891b2", "#111827",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11PaletteInput {
    pub theme_mode: ThemeMode,
    pub background: String,
    pub foreground: String,
    pub surface: String,
    pub accent: String,
    pub secondary: String,
    pub urgent: String,
    pub cursor_theme: String,
    pub cursor_size: u16,
    pub ansi: [String; 16],
}

impl X11PaletteInput {
    #[must_use]
    pub fn from_mode_and_accent(
        theme_mode: ThemeMode,
        accent: &str,
        secondary: Option<&str>,
        cursor_theme: &str,
        cursor_size: u16,
    ) -> Self {
        let (bg, fg, surface, fallback_sec, urgent, palette) = match theme_mode {
            ThemeMode::Dark => (
                "#1a1b26", "#e5e9f0", "#24283b", "#414868", "#f7768e", DARK_ANSI,
            ),
            ThemeMode::Light => (
                "#f4f1ea", "#111827", "#e6e1d6", "#64748b", "#b91c1c", LIGHT_ANSI,
            ),
        };
        let ansi = palette.map(str::to_owned);
        Self {
            theme_mode,
            background: bg.to_owned(),
            foreground: fg.to_owned(),
            surface: surface.to_owned(),
            accent: sanitize_x11_hex(accent, fallback_sec).to_owned(),
            secondary: secondary
                .map_or(fallback_sec, |s| sanitize_x11_hex(s, fallback_sec))
                .to_owned(),
            urgent: urgent.to_owned(),
            cursor_theme: sanitize_xcursor_name(cursor_theme).to_owned(),
            cursor_size: cursor_size.clamp(12, 96),
            ansi,
        }
    }
}

#[must_use]
pub fn sanitize_x11_hex<'a>(raw: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit) {
        trimmed
    } else {
        fallback
    }
}

#[must_use]
pub fn sanitize_xcursor_name(raw: &str) -> &str {
    let trimmed = raw.trim();
    let valid_len = !trimmed.is_empty() && trimmed.len() <= MAX_CURSOR_LEN;
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if valid_len && valid_chars {
        trimmed
    } else {
        "default"
    }
}

#[must_use]
pub fn render_xresources(input: &X11PaletteInput) -> String {
    let (fb_bg, fb_fg) = match input.theme_mode {
        ThemeMode::Dark => ("#1a1b26", "#e5e9f0"),
        ThemeMode::Light => ("#f4f1ea", "#111827"),
    };
    let bg = sanitize_x11_hex(&input.background, fb_bg);
    let fg = sanitize_x11_hex(&input.foreground, fb_fg);
    let surface = sanitize_x11_hex(&input.surface, fb_bg);
    let accent = sanitize_x11_hex(&input.accent, fb_fg);
    let secondary = sanitize_x11_hex(&input.secondary, surface);
    let cursor = sanitize_xcursor_name(&input.cursor_theme);
    let cursor_size = input.cursor_size.clamp(12, 96);

    let mut out = String::new();
    let _ = writeln!(out, "*.background: {bg}");
    let _ = writeln!(out, "*.foreground: {fg}");
    let _ = writeln!(out, "*.cursorColor: {accent}");
    for (idx, color) in input.ansi.iter().enumerate() {
        let fallback = if idx < 8 { fb_bg } else { fb_fg };
        let clean = sanitize_x11_hex(color, fallback);
        let _ = writeln!(out, "*.color{idx}: {clean}");
    }
    let _ = writeln!(out, "Xcursor.theme: {cursor}");
    let _ = writeln!(out, "Xcursor.size: {cursor_size}");
    let _ = writeln!(out, "aether.accent: {accent}");
    let _ = writeln!(out, "aether.accentSecondary: {secondary}");
    let _ = writeln!(out, "aether.surface: {surface}");
    out
}

#[must_use]
pub fn render_rofi_theme_rasi(input: &X11PaletteInput) -> String {
    let (fb_bg, fb_fg) = match input.theme_mode {
        ThemeMode::Dark => ("#1a1b26", "#e5e9f0"),
        ThemeMode::Light => ("#f4f1ea", "#111827"),
    };
    let bg = sanitize_x11_hex(&input.background, fb_bg);
    let fg = sanitize_x11_hex(&input.foreground, fb_fg);
    let surface = sanitize_x11_hex(&input.surface, fb_bg);
    let accent = sanitize_x11_hex(&input.accent, fb_fg);
    let border_col = sanitize_x11_hex(&input.secondary, accent);
    let urgent = sanitize_x11_hex(&input.urgent, accent);

    let mut out = String::new();
    let _ = writeln!(out, "* {{");
    let _ = writeln!(out, "    bg: {bg};");
    let _ = writeln!(out, "    fg: {fg};");
    let _ = writeln!(out, "    surface: {surface};");
    let _ = writeln!(out, "    accent: {accent};");
    let _ = writeln!(out, "    border-col: {border_col};");
    let _ = writeln!(out, "    urgent: {urgent};");
    let _ = writeln!(out, "    background-color: @bg;");
    let _ = writeln!(out, "    text-color: @fg;");
    let _ = writeln!(out, "}}");
    out
}

pub fn write_xresources_atomic(
    output_dir: &Path,
    input: &X11PaletteInput,
) -> Result<PathBuf, CoreError> {
    let target = output_dir.join(XRESOURCES_FILENAME);
    write_atomic(&target, render_xresources(input).as_bytes())?;
    Ok(target)
}

pub fn write_rofi_theme_atomic(
    output_dir: &Path,
    input: &X11PaletteInput,
) -> Result<PathBuf, CoreError> {
    let target = output_dir.join(ROFI_RASI_FILENAME);
    write_atomic(&target, render_rofi_theme_rasi(input).as_bytes())?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_xresources_with_ansi_0_to_15_and_xcursor() {
        let input = X11PaletteInput::from_mode_and_accent(
            ThemeMode::Dark,
            "#7aa2f7",
            Some("#bb9af7"),
            "Bibata-Modern-Ice",
            24,
        );
        let text = render_xresources(&input);
        assert!(text.contains("*.background: #1a1b26"));
        assert!(text.contains("*.foreground: #e5e9f0"));
        assert!(text.contains("*.cursorColor: #7aa2f7"));
        for idx in 0..16 {
            assert!(text.contains(&format!("*.color{idx}: #")));
        }
        assert!(text.contains("Xcursor.theme: Bibata-Modern-Ice"));
        assert!(text.contains("Xcursor.size: 24"));
        assert!(text.contains("aether.accent: #7aa2f7"));
        assert!(text.contains("aether.accentSecondary: #bb9af7"));
    }

    #[test]
    fn renders_rofi_rasi_tokens_for_dark_and_light_themes() {
        let dark =
            X11PaletteInput::from_mode_and_accent(ThemeMode::Dark, "#7aa2f7", None, "default", 24);
        let light =
            X11PaletteInput::from_mode_and_accent(ThemeMode::Light, "#1d4ed8", None, "default", 24);
        let d_rasi = render_rofi_theme_rasi(&dark);
        let l_rasi = render_rofi_theme_rasi(&light);
        assert!(d_rasi.contains("bg: #1a1b26;"));
        assert!(d_rasi.contains("fg: #e5e9f0;"));
        assert!(d_rasi.contains("accent: #7aa2f7;"));
        assert!(l_rasi.contains("bg: #f4f1ea;"));
        assert!(l_rasi.contains("fg: #111827;"));
        assert!(l_rasi.contains("border-col: #64748b;"));
    }

    #[test]
    fn sanitizes_malformed_hex_and_cursor_tokens() {
        assert_eq!(sanitize_x11_hex("#abcdef", "#000000"), "#abcdef");
        assert_eq!(sanitize_x11_hex("bad\nvalue", "#111827"), "#111827");
        assert_eq!(sanitize_xcursor_name("bad;cursor"), "default");
        assert_eq!(sanitize_xcursor_name("Adwaita"), "Adwaita");
    }

    #[test]
    fn writes_xresources_and_rofi_atomically_to_isolated_dir() -> Result<(), CoreError> {
        let dir = tempfile::tempdir().map_err(|source| CoreError::Io {
            path: PathBuf::from("tempdir"),
            source,
        })?;
        let input =
            X11PaletteInput::from_mode_and_accent(ThemeMode::Light, "#1d4ed8", None, "Adwaita", 24);
        let xr = write_xresources_atomic(dir.path(), &input)?;
        let rasi = write_rofi_theme_atomic(dir.path(), &input)?;
        assert!(xr.ends_with(XRESOURCES_FILENAME));
        assert!(rasi.ends_with(ROFI_RASI_FILENAME));
        assert!(xr.is_file());
        assert!(rasi.is_file());
        Ok(())
    }
}
