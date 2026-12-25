use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub use aether_core::{
    FetchRendererMode, FetchUserConfig, parse_fetch_user_toml, unquote_toml_str,
};

use crate::fetch::FetchFrame;

const MAX_PIXEL_SCALE_DIM: u32 = 512;
const SIXEL_MAX_WIDTH: u32 = 256;
const SIXEL_MAX_HEIGHT: u32 = 192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchInfoSnapshot {
    pub os: String,
    pub kernel: String,
    pub wm: String,
    pub theme: String,
    pub shell: String,
}

#[must_use]
pub fn fetch_user_config_path() -> Option<PathBuf> {
    if let Ok(xdg_cfg) = env::var("XDG_CONFIG_HOME")
        && !xdg_cfg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg_cfg).join("aether/fetch/user.toml"));
    }
    env::var("HOME")
        .ok()
        .filter(|h| !h.trim().is_empty())
        .map(|home| PathBuf::from(home).join(".config/aether/fetch/user.toml"))
}

#[must_use]
pub fn load_fetch_user_config(path: &Path) -> FetchUserConfig {
    match fs::read_to_string(path) {
        Ok(raw) => parse_fetch_user_toml(&raw),
        Err(_) => FetchUserConfig::default(),
    }
}

#[must_use]
pub fn detect_fetch_renderer(
    requested: FetchRendererMode,
    term: Option<&str>,
    term_program: Option<&str>,
    kitty_window_id: Option<&str>,
    sixel_env: Option<&str>,
) -> FetchRendererMode {
    if requested != FetchRendererMode::Auto {
        return requested;
    }
    let term_lower = term.unwrap_or_default().to_ascii_lowercase();
    let prog_lower = term_program.unwrap_or_default().to_ascii_lowercase();
    if kitty_window_id.is_some_and(|v| !v.trim().is_empty())
        || term_lower.contains("kitty")
        || matches!(prog_lower.as_str(), "kitty" | "ghostty" | "wezterm")
    {
        return FetchRendererMode::Kitty;
    }
    if sixel_env.is_some_and(|v| v.trim() == "1" || v.eq_ignore_ascii_case("true"))
        || term_lower.contains("foot")
        || term_lower.contains("sixel")
        || term_lower.contains("mlterm")
        || matches!(prog_lower.as_str(), "foot" | "contour" | "mintty")
    {
        return FetchRendererMode::Sixel;
    }
    FetchRendererMode::HalfBlock
}

#[must_use]
pub fn scale_nearest_neighbor_rgba(
    frame: &FetchFrame,
    target_width: u32,
    target_height: u32,
) -> FetchFrame {
    let dst_w = target_width.clamp(1, MAX_PIXEL_SCALE_DIM);
    let dst_h = target_height.clamp(1, MAX_PIXEL_SCALE_DIM);
    if frame.width == 0 || frame.height == 0 || frame.rgba.len() < 4 {
        return FetchFrame {
            width: dst_w,
            height: dst_h,
            rgba: vec![0u8; (dst_w as usize) * (dst_h as usize) * 4],
            delay_ms: frame.delay_ms,
        };
    }

    let mut rgba = Vec::with_capacity((dst_w as usize) * (dst_h as usize) * 4);
    let src_w = u64::from(frame.width);
    let src_h = u64::from(frame.height);
    let dw = u64::from(dst_w);
    let dh = u64::from(dst_h);

    for y in 0..dh {
        let sy = ((y * src_h) / dh).min(src_h.saturating_sub(1)) as usize;
        for x in 0..dw {
            let sx = ((x * src_w) / dw).min(src_w.saturating_sub(1)) as usize;
            let idx = (sy * (frame.width as usize) + sx) * 4;
            if let Some(px) = frame.rgba.get(idx..idx + 4) {
                rgba.extend_from_slice(px);
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }

    FetchFrame {
        width: dst_w,
        height: dst_h,
        rgba,
        delay_ms: frame.delay_ms,
    }
}

#[must_use]
pub fn render_unicode_half_block(frame: &FetchFrame, columns: u32, rows: u32) -> Vec<String> {
    let cols = columns.clamp(2, 160);
    let out_rows = rows.clamp(1, 80);
    let scaled = scale_nearest_neighbor_rgba(frame, cols, out_rows.saturating_mul(2));
    let w = scaled.width as usize;
    let mut lines = Vec::with_capacity(out_rows as usize);

    for r in 0..(out_rows as usize) {
        let mut line = String::with_capacity(w * 24);
        let top_y = r * 2;
        let bot_y = top_y + 1;
        for x in 0..w {
            let top_i = (top_y * w + x) * 4;
            let bot_i = (bot_y * w + x) * 4;
            let top = scaled.rgba.get(top_i..top_i + 4).unwrap_or(&[0, 0, 0, 0]);
            let bot = scaled.rgba.get(bot_i..bot_i + 4).unwrap_or(&[0, 0, 0, 0]);
            if top[3] < 16 && bot[3] < 16 {
                line.push_str("\x1b[0m ");
            } else if bot[3] < 16 {
                line.push_str(&format!("\x1b[0;38;2;{};{};{}m▀", top[0], top[1], top[2]));
            } else if top[3] < 16 {
                line.push_str(&format!("\x1b[0;38;2;{};{};{}m▄", bot[0], bot[1], bot[2]));
            } else {
                line.push_str(&format!(
                    "\x1b[38;2;{};{};{};48;2;{};{};{}m▀",
                    top[0], top[1], top[2], bot[0], bot[1], bot[2]
                ));
            }
        }
        line.push_str("\x1b[0m");
        lines.push(line);
    }
    lines
}

#[must_use]
pub fn encode_sixel_frame(frame: &FetchFrame, max_width: u32, max_height: u32) -> String {
    let target_w = frame.width.clamp(1, max_width.clamp(1, SIXEL_MAX_WIDTH));
    let target_h = frame.height.clamp(1, max_height.clamp(1, SIXEL_MAX_HEIGHT));
    let scaled = scale_nearest_neighbor_rgba(frame, target_w, target_h);
    let w = scaled.width as usize;
    let h = scaled.height as usize;

    let mut out = String::with_capacity(w * h);
    out.push_str("\x1bPq");
    out.push_str(&format!("\"1;1;{w};{h}"));

    let mut used = [false; 216];
    let mut indices = vec![0u8; w * h];
    for (i, slot) in indices.iter_mut().enumerate() {
        let base = i * 4;
        let r = scaled.rgba.get(base).copied().unwrap_or(0);
        let g = scaled.rgba.get(base + 1).copied().unwrap_or(0);
        let b = scaled.rgba.get(base + 2).copied().unwrap_or(0);
        let a = scaled.rgba.get(base + 3).copied().unwrap_or(255);
        if a < 16 {
            *slot = 255;
        } else {
            let idx = quantize_rgb_216(r, g, b);
            used[idx as usize] = true;
            *slot = idx;
        }
    }

    for (idx, is_used) in used.iter().enumerate() {
        if *is_used {
            let (r, g, b) = sixel_palette_rgb_percent(idx);
            out.push_str(&format!("#{idx};2;{r};{g};{b}"));
        }
    }

    for band_y in (0..h).step_by(6) {
        encode_sixel_band(&indices, w, h, band_y, &mut out);
        if band_y + 6 < h {
            out.push('-');
        }
    }
    out.push_str("\x1b\\");
    out
}

fn encode_sixel_band(indices: &[u8], w: usize, h: usize, band_y: usize, out: &mut String) {
    let mut band_colors = [false; 216];
    let band_end = (band_y + 6).min(h);
    for y in band_y..band_end {
        for x in 0..w {
            let c = indices[y * w + x];
            if c < 216 {
                band_colors[c as usize] = true;
            }
        }
    }
    let mut first_in_band = true;
    for (color_idx, present) in band_colors.iter().enumerate() {
        if !*present {
            continue;
        }
        if !first_in_band {
            out.push('$');
        }
        first_in_band = false;
        out.push_str(&format!("#{color_idx}"));
        encode_sixel_color_row(indices, w, band_y, band_end, color_idx as u8, out);
    }
}

fn encode_sixel_color_row(
    indices: &[u8],
    w: usize,
    band_y: usize,
    band_end: usize,
    target: u8,
    out: &mut String,
) {
    for x in 0..w {
        let mut bits = 0u8;
        for (dy, y) in (band_y..band_end).enumerate() {
            if indices[y * w + x] == target {
                bits |= 1u8 << dy;
            }
        }
        out.push(char::from(0x3F + bits));
    }
}

fn quantize_rgb_216(r: u8, g: u8, b: u8) -> u8 {
    let rq = ((u16::from(r) * 5 + 127) / 255) as u8;
    let gq = ((u16::from(g) * 5 + 127) / 255) as u8;
    let bq = ((u16::from(b) * 5 + 127) / 255) as u8;
    rq * 36 + gq * 6 + bq
}

fn sixel_palette_rgb_percent(idx: usize) -> (usize, usize, usize) {
    let rq = (idx / 36) % 6;
    let gq = (idx / 6) % 6;
    let bq = idx % 6;
    (rq * 20, gq * 20, bq * 20)
}

#[must_use]
pub fn collect_local_fetch_snapshot(theme: &str) -> FetchInfoSnapshot {
    let os = fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|raw| {
            raw.lines()
                .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                .map(unquote_toml_str)
        })
        .unwrap_or_else(|| "Linux".to_owned());
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|_| "unknown".to_owned());
    let wm = env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| env::var("DESKTOP_SESSION"))
        .unwrap_or_else(|_| "Wayland".to_owned());
    let shell = env::var("SHELL")
        .ok()
        .and_then(|p| {
            Path::new(&p)
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "sh".to_owned());
    FetchInfoSnapshot {
        os,
        kernel,
        wm,
        theme: theme.to_owned(),
        shell,
    }
}

#[must_use]
pub fn render_fetch_module_lines(
    config: &FetchUserConfig,
    snapshot: &FetchInfoSnapshot,
) -> Vec<String> {
    let sym = &config.accent_symbol;
    let mut lines = Vec::new();
    for module in &config.modules {
        match module.as_str() {
            "os" => lines.push(format!("{sym} OS      {}", snapshot.os)),
            "kernel" => lines.push(format!("{sym} Kernel  {}", snapshot.kernel)),
            "wm" => lines.push(format!("{sym} WM      {}", snapshot.wm)),
            "theme" => lines.push(format!("{sym} Theme   {}", snapshot.theme)),
            "shell" => lines.push(format!("{sym} Shell   {}", snapshot.shell)),
            "separator" => lines.push("────────────────────────".to_owned()),
            _ => {}
        }
    }
    lines
}

#[must_use]
pub fn combine_art_and_info_lines(art_lines: &[String], info_lines: &[String]) -> Vec<String> {
    let total = art_lines.len().max(info_lines.len());
    let mut combined = Vec::with_capacity(total);
    for idx in 0..total {
        let left = art_lines.get(idx).map(String::as_str).unwrap_or("");
        let right = info_lines.get(idx).map(String::as_str).unwrap_or("");
        if right.is_empty() {
            combined.push(left.to_owned());
        } else if left.is_empty() {
            combined.push(format!("  {right}"));
        } else {
            combined.push(format!("{left}  {right}"));
        }
    }
    combined
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_user_toml_with_comments_and_backwards_compatible_defaults() {
        let toml_raw = r#"
[fetch]
# custom modules template
modules = ["os", "theme", "wm"]
pixel_art_mode = true
renderer = "half_block"
columns = 24
rows = 12
accent_symbol = "●"
unknown_future_key = "ignored"
"#;
        let cfg = parse_fetch_user_toml(toml_raw);
        assert_eq!(cfg.modules, vec!["os", "theme", "wm"]);
        assert!(cfg.pixel_art_mode);
        assert_eq!(cfg.renderer, FetchRendererMode::HalfBlock);
        assert_eq!(cfg.columns, Some(24));
        assert_eq!(cfg.rows, Some(12));
        assert_eq!(cfg.accent_symbol, "●");

        let empty = parse_fetch_user_toml("");
        assert_eq!(empty, FetchUserConfig::default());
    }

    #[test]
    fn nearest_neighbor_preserves_exact_pixel_art_colors_without_blending() {
        let frame = FetchFrame {
            width: 2,
            height: 2,
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
            ],
            delay_ms: 80,
        };
        let scaled = scale_nearest_neighbor_rgba(&frame, 4, 4);
        assert_eq!(scaled.width, 4);
        assert_eq!(scaled.height, 4);
        assert_eq!(&scaled.rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&scaled.rgba[4..8], &[255, 0, 0, 255]);
        assert_eq!(&scaled.rgba[8..12], &[0, 255, 0, 255]);
        assert_eq!(&scaled.rgba[12..16], &[0, 255, 0, 255]);
    }

    #[test]
    fn detects_kitty_sixel_and_unicode_half_block_fallback_cleanly() {
        assert_eq!(
            detect_fetch_renderer(
                FetchRendererMode::Auto,
                Some("xterm-kitty"),
                None,
                None,
                None
            ),
            FetchRendererMode::Kitty
        );
        assert_eq!(
            detect_fetch_renderer(FetchRendererMode::Auto, Some("foot"), None, None, None),
            FetchRendererMode::Sixel
        );
        assert_eq!(
            detect_fetch_renderer(
                FetchRendererMode::Auto,
                Some("xterm-256color"),
                Some("alacritty"),
                None,
                None
            ),
            FetchRendererMode::HalfBlock
        );
        assert_eq!(
            detect_fetch_renderer(
                FetchRendererMode::Sixel,
                Some("xterm-kitty"),
                None,
                Some("1"),
                None
            ),
            FetchRendererMode::Sixel
        );
    }

    #[test]
    fn renders_half_block_ansi_and_sixel_sequences_with_module_lines() {
        let frame = FetchFrame {
            width: 2,
            height: 2,
            rgba: vec![
                200, 100, 50, 255, 10, 20, 30, 255, 40, 80, 120, 255, 0, 0, 0, 0,
            ],
            delay_ms: 80,
        };
        let half = render_unicode_half_block(&frame, 2, 1);
        assert_eq!(half.len(), 1);
        assert!(half[0].contains("\x1b[38;2;200;100;50;48;2;40;80;120m▀"));
        assert!(half[0].ends_with("\x1b[0m"));

        let sixel = encode_sixel_frame(&frame, 2, 2);
        assert!(sixel.starts_with("\x1bPq\"1;1;2;2"));
        assert!(sixel.ends_with("\x1b\\"));

        let cfg = FetchUserConfig::default();
        let snap = FetchInfoSnapshot {
            os: "Arch Linux".to_owned(),
            kernel: "6.12".to_owned(),
            wm: "Hyprland".to_owned(),
            theme: "evergreen".to_owned(),
            shell: "zsh".to_owned(),
        };
        let lines = render_fetch_module_lines(&cfg, &snap);
        assert_eq!(lines.len(), 5);
        assert!(lines[3].contains("evergreen"));
        let combined = combine_art_and_info_lines(&half, &lines);
        assert_eq!(combined.len(), 5);
    }
}
