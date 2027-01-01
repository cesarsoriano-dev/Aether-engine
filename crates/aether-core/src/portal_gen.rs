use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{HexColor, ThemeId};
use serde::{Deserialize, Serialize};

use crate::color::RgbColor;
use crate::error::CoreError;
use crate::storage::write_atomic;
use crate::theme_catalog::{RegistryThemeEntry, ThemeRegistry, load_theme_registry};

pub const PORTAL_INDEX_FILENAME: &str = "index.html";
pub const PORTAL_CATALOG_FILENAME: &str = "themes.json";
pub const PORTAL_FAMILIES: [&str; 6] = ["pixel", "nature", "cozy", "cosmic", "minimal", "art"];
const FALLBACK_SEED_HEX: &str = "#4f7cac";
const PORTAL_CATALOG_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortalBuildOptions {
    pub out_dir: PathBuf,
    pub assets_prefix: Option<String>,
    pub mascot_scan_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortalBuildReport {
    pub output_path: PathBuf,
    pub catalog_path: PathBuf,
    pub theme_count: usize,
    pub dark_count: usize,
    pub light_count: usize,
    pub mascot_count: usize,
    pub bytes_written: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalThemeEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub mode: String,
    pub family: String,
    pub harmony: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub tertiary_color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mascot_asset: Option<String>,
    pub apply_command: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalThemesCatalog {
    pub schema_version: u32,
    pub total_count: usize,
    pub dark_count: usize,
    pub light_count: usize,
    pub families: Vec<String>,
    pub themes: Vec<PortalThemeEntry>,
}

#[must_use]
pub fn classify_theme_family(id: &str) -> &'static str {
    match id {
        "pixel-arcade" | "pixel-dungeon" | "pixel-lofi" | "pixel-valley" | "gameboy-sage"
        | "cyber-bit" | "crt-phosphor" => "pixel",
        "abyssal-dive" | "aquascape" | "biolum-mycelium" | "evergreen" | "glacial"
        | "inti-andes" | "lavender-mist" | "obsidian-eden" | "polar-aurora" | "sakura-cherry"
        | "solarpunk-bloom" | "sunflower-haven" | "terracotta-dune" | "frutiger-aqua" => "nature",
        "cottage-berry" | "espresso-craft" | "lilac-dream" | "matcha-latte" | "moonlight-pearl"
        | "paleo-amber" | "peach-cloud" | "strawberry-milk" | "velvet-rose" => "cozy",
        "event-horizon" | "deep-cosmos" | "chrono-eclipse" | "synthwave-84" | "analog-dread" => {
            "cosmic"
        }
        "e-ink-paper" | "bauhaus-swiss" | "blueprint-cad" | "kernel-dev" => "minimal",
        _ => "art",
    }
}

#[must_use]
pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

#[must_use]
pub fn sanitize_css_hex(raw: &str) -> String {
    HexColor::new(raw)
        .map(|hex| hex.as_str().to_owned())
        .unwrap_or_else(|_| FALLBACK_SEED_HEX.to_owned())
}

pub fn validate_assets_prefix(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::ThemeAuditFailed(
            "assets prefix must not be empty".to_owned(),
        ));
    }
    if trimmed.starts_with('/') {
        return Err(CoreError::ThemeAuditFailed(
            "assets prefix must be a relative path".to_owned(),
        ));
    }
    let normalized = trimmed.strip_suffix('/').unwrap_or(trimmed);
    if normalized.is_empty() || normalized.contains('\\') || normalized.contains(':') {
        return Err(CoreError::ThemeAuditFailed(
            "assets prefix contains invalid characters or scheme".to_owned(),
        ));
    }
    for segment in normalized.split('/') {
        let valid_chars = !segment.is_empty()
            && segment != "."
            && segment != ".."
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
        if !valid_chars {
            return Err(CoreError::ThemeAuditFailed(
                "assets prefix must contain only safe relative POSIX segments".to_owned(),
            ));
        }
    }
    Ok(normalized.to_owned())
}

fn validate_optional_prefix(prefix: Option<&str>) -> Result<Option<String>, CoreError> {
    match prefix {
        Some(raw) => Ok(Some(validate_assets_prefix(raw)?)),
        None => Ok(None),
    }
}

fn is_regular_non_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_file())
        .unwrap_or(false)
}

fn resolve_mascot_asset(
    output_dir: Option<&Path>,
    mascot_scan_dir: Option<&Path>,
    validated_prefix: Option<&str>,
    theme_id: &str,
) -> Option<String> {
    let filename = format!("{theme_id}.webp");
    if let Some(scan_dir) = mascot_scan_dir {
        let candidate = scan_dir.join(&filename);
        if is_regular_non_symlink(&candidate) {
            return Some(match validated_prefix {
                Some(prefix) => format!("{prefix}/{filename}"),
                None => filename,
            });
        }
        return None;
    }
    let dir = output_dir?;
    let prefix = validated_prefix?;
    let candidate = dir.join(prefix).join(&filename);
    if is_regular_non_symlink(&candidate) {
        Some(format!("{prefix}/{filename}"))
    } else {
        None
    }
}

fn parse_rgb_hex(hex: &str) -> RgbColor {
    let digits = hex.strip_prefix('#').unwrap_or(hex);
    if digits.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&digits[0..2], 16),
            u8::from_str_radix(&digits[2..4], 16),
            u8::from_str_radix(&digits[4..6], 16),
        )
    {
        return RgbColor::new(r, g, b);
    }
    RgbColor::new(79, 124, 172)
}

fn derive_triad_hexes(seed_hex: &str) -> (String, String, String) {
    let base_rgb = parse_rgb_hex(seed_hex);
    let base_oklch = base_rgb.to_oklch();
    let secondary = RgbColor::from_oklch(base_oklch.with_hue_shift(32.0))
        .to_hex_color()
        .map(|hex| hex.as_str().to_owned())
        .unwrap_or_else(|_| FALLBACK_SEED_HEX.to_owned());
    let tertiary = RgbColor::from_oklch(base_oklch.with_hue_shift(150.0))
        .to_hex_color()
        .map(|hex| hex.as_str().to_owned())
        .unwrap_or_else(|_| FALLBACK_SEED_HEX.to_owned());
    (seed_hex.to_owned(), secondary, tertiary)
}

fn build_portal_catalog(
    registry: &ThemeRegistry,
    output_dir: Option<&Path>,
    mascot_scan_dir: Option<&Path>,
    assets_prefix: Option<&str>,
) -> Result<PortalThemesCatalog, CoreError> {
    let validated_prefix = validate_optional_prefix(assets_prefix)?;
    let mut sorted: Vec<&RegistryThemeEntry> = registry.themes.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));

    let mut themes = Vec::with_capacity(sorted.len());
    let mut light_count = 0usize;
    for entry in sorted {
        let valid_id = ThemeId::new(&entry.id)?;
        let mode = if entry.mode.eq_ignore_ascii_case("light") {
            light_count = light_count.saturating_add(1);
            "light"
        } else {
            "dark"
        };
        let family = classify_theme_family(valid_id.as_str());
        let sanitized_seed = sanitize_css_hex(&entry.seed_hex);
        let (primary_color, secondary_color, tertiary_color) = derive_triad_hexes(&sanitized_seed);
        let mascot_asset = resolve_mascot_asset(
            output_dir,
            mascot_scan_dir,
            validated_prefix.as_deref(),
            valid_id.as_str(),
        );
        let harmony = if entry.color_strategy.trim().is_empty() {
            "oklch_apca".to_owned()
        } else {
            entry.color_strategy.clone()
        };
        themes.push(PortalThemeEntry {
            apply_command: format!("aetherctl theme apply {}", valid_id.as_str()),
            id: valid_id.as_str().to_owned(),
            name: entry.name.clone(),
            author: entry.author.clone(),
            version: entry.version.clone(),
            mode: mode.to_owned(),
            family: family.to_owned(),
            harmony,
            primary_color,
            secondary_color,
            tertiary_color,
            mascot_asset,
        });
    }

    let total_count = themes.len();
    let dark_count = total_count.saturating_sub(light_count);
    Ok(PortalThemesCatalog {
        schema_version: PORTAL_CATALOG_SCHEMA_VERSION,
        total_count,
        dark_count,
        light_count,
        families: PORTAL_FAMILIES.iter().map(|f| (*f).to_owned()).collect(),
        themes,
    })
}

pub fn render_theme_portal_html(registry: &ThemeRegistry) -> Result<String, CoreError> {
    let catalog = build_portal_catalog(registry, None, None, None)?;
    Ok(render_portal_html_from_catalog(&catalog))
}

pub fn render_theme_portal_html_with_assets(
    registry: &ThemeRegistry,
    output_dir: &Path,
    assets_prefix: Option<&str>,
) -> Result<String, CoreError> {
    let catalog = build_portal_catalog(registry, Some(output_dir), None, assets_prefix)?;
    Ok(render_portal_html_from_catalog(&catalog))
}

const PORTAL_REPO_URL: &str = concat!(
    "https:",
    "/",
    "/",
    "github.com/cesarsoriano-dev/Aether-engine"
);

struct EditionQuickInstall {
    id: &'static str,
    label: &'static str,
    tier: &'static str,
    summary: &'static str,
}

const PORTAL_EDITIONS: [EditionQuickInstall; 11] = [
    EditionQuickInstall {
        id: "hyprland",
        label: "Hyprland",
        tier: "Tier 1 Full Shell",
        summary: "Floating islands bar, numeric pills, intellihide dock, cinematic springs, glass blur.",
    },
    EditionQuickInstall {
        id: "niri",
        label: "Niri",
        tier: "Tier 1 Full Shell",
        summary: "Edge ribbon bar, scrollable columns, horizontal glide, adaptive glass.",
    },
    EditionQuickInstall {
        id: "sway",
        label: "Sway/SwayFX",
        tier: "Tier 1 Full Shell",
        summary: "Compact keyboard-first bar, binding modes & layouts, auto-promotes to SwayFX glass.",
    },
    EditionQuickInstall {
        id: "river",
        label: "River",
        tier: "Tier 2 wlroots",
        summary: "32-bit multi-tag bitmasks, external layout indicator, crisp instant flat surfaces.",
    },
    EditionQuickInstall {
        id: "labwc",
        label: "LabWC",
        tier: "Tier 2 wlroots",
        summary: "Stacking panel bar, open-window taskbar, virtual desktop switcher, OKLCH themerc.",
    },
    EditionQuickInstall {
        id: "mangowc",
        label: "MangoWC",
        tier: "Tier 2 wlroots",
        summary: "Ultra-minimal tag strip (1..9 + layout glyph), master-stack bitmasks, crisp flat.",
    },
    EditionQuickInstall {
        id: "i3",
        label: "i3",
        tier: "Tier 3 Theme Bridge",
        summary: "Daemon & Theme Bridge preserving native i3bar/polybar and picom config.",
    },
    EditionQuickInstall {
        id: "bspwm",
        label: "bspwm",
        tier: "Tier 3 Theme Bridge",
        summary: "Unix-pipe Daemon & Theme Bridge with atomic bspc theme script and .Xresources.",
    },
    EditionQuickInstall {
        id: "openbox",
        label: "Openbox",
        tier: "Tier 3 Theme Bridge",
        summary: "Classic stacking Daemon & Theme Bridge with live OKLCH themerc and .Xresources.",
    },
    EditionQuickInstall {
        id: "qtile",
        label: "Qtile",
        tier: "Tier 3 Theme Bridge",
        summary: "Python-native Daemon & Theme Bridge (Wayland & X11) generating aether_palette.py.",
    },
    EditionQuickInstall {
        id: "awesome",
        label: "AwesomeWM",
        tier: "Tier 3 Theme Bridge",
        summary: "Lua-native Daemon & Theme Bridge feeding live OKLCH beautiful tables into wibox.",
    },
];

fn render_edition_quick_install() -> String {
    let mut buttons = String::new();
    for (idx, ed) in PORTAL_EDITIONS.iter().enumerate() {
        let pressed = if idx == 0 { "true" } else { "false" };
        let safe_id = escape_html(ed.id);
        let safe_label = escape_html(ed.label);
        let safe_tier = escape_html(ed.tier);
        let safe_summary = escape_html(ed.summary);
        let _ = write!(
            buttons,
            "<button class=\"ed-pill\" type=\"button\" data-ed-id=\"{safe_id}\" data-ed-tier=\"{safe_tier}\" data-ed-summary=\"{safe_summary}\" aria-pressed=\"{pressed}\">{safe_label}</button>"
        );
    }
    let first = &PORTAL_EDITIONS[0];
    let first_id = escape_html(first.id);
    let first_tier = escape_html(first.tier);
    let first_summary = escape_html(first.summary);
    let first_cmd = format!("./install.sh --edition {first_id}");
    format!(
        "<section class=\"ed-strip\" aria-label=\"Edition quick install\">\
<div class=\"ed-pills\" role=\"group\" aria-label=\"Choose edition\">{buttons}</div>\
<div class=\"ed-detail\"><span id=\"ed-tier\" class=\"ed-tier\">{first_tier}</span>\
<span id=\"ed-summary\" class=\"ed-summary\">{first_summary}</span>\
<code id=\"ed-cmd\" class=\"ed-cmd\">{first_cmd}</code>\
<button id=\"ed-copy\" class=\"ed-copy\" type=\"button\" data-copy=\"{first_cmd}\">Copy install</button></div></section>"
    )
}

fn render_gallery_styles() -> &'static str {
    ":root{color-scheme:dark;--bg:#0b0e14;--fg:#e6edf3;--card:#141923;--border:#293241;--muted:#9aa7b8;--accent:#7aa2f7;--accent-fg:#0b0e14;--pill:#1e2636;--chip:#0f141d;--ok:#10b981;--ok-fg:#042016;--focus:#93c5fd;--shadow:0 8px 24px rgba(0,0,0,.28)}\
@media (prefers-color-scheme:light){:root:not([data-theme=\"dark\"]){color-scheme:light;--bg:#f5f1e8;--fg:#1c1917;--card:#fbf8f2;--border:#d6cfc2;--muted:#57534e;--accent:#1d4ed8;--accent-fg:#f8fafc;--pill:#ece5d7;--chip:#f1ece1;--ok:#047857;--ok-fg:#ecfdf5;--focus:#1d4ed8;--shadow:0 8px 20px rgba(28,25,23,.09)}}\
:root[data-theme=\"light\"]{color-scheme:light;--bg:#f5f1e8;--fg:#1c1917;--card:#fbf8f2;--border:#d6cfc2;--muted:#57534e;--accent:#1d4ed8;--accent-fg:#f8fafc;--pill:#ece5d7;--chip:#f1ece1;--ok:#047857;--ok-fg:#ecfdf5;--focus:#1d4ed8;--shadow:0 8px 20px rgba(28,25,23,.09)}\
:root[data-theme=\"dark\"]{color-scheme:dark;--bg:#0b0e14;--fg:#e6edf3;--card:#141923;--border:#293241;--muted:#9aa7b8;--accent:#7aa2f7;--accent-fg:#0b0e14;--pill:#1e2636;--chip:#0f141d;--ok:#10b981;--ok-fg:#042016;--focus:#93c5fd;--shadow:0 8px 24px rgba(0,0,0,.28)}\
*{box-sizing:border-box}body{margin:0;font-family:system-ui,-apple-system,sans-serif;background:var(--bg);color:var(--fg);line-height:1.45}\
header{padding:28px 24px 18px;border-bottom:1px solid var(--border);max-width:1380px;margin:0 auto}\
.head-top{display:flex;gap:16px;align-items:flex-start;justify-content:space-between;flex-wrap:wrap}\
h1{margin:0 0 6px;font-size:clamp(24px,4vw,34px);letter-spacing:-.02em}.lead{margin:0;color:var(--muted);font-size:14px}\
.head-actions{display:flex;gap:10px;align-items:center;flex-wrap:wrap}\
.repo-link,.theme-toggle{padding:8px 13px;border-radius:10px;border:1px solid var(--border);background:var(--pill);color:var(--fg);font-size:13px;font-weight:600;text-decoration:none;cursor:pointer}\
.ed-strip{margin-top:16px;padding:12px 14px;border-radius:14px;border:1px solid var(--border);background:var(--card);display:flex;flex-direction:column;gap:10px}\
.ed-pills{display:flex;gap:6px;flex-wrap:wrap}\
.ed-pill{padding:5px 10px;border-radius:999px;border:1px solid var(--border);background:var(--pill);color:var(--fg);font-size:12px;font-weight:600;cursor:pointer}\
.ed-pill[aria-pressed=\"true\"]{background:var(--accent);color:var(--accent-fg);border-color:var(--accent)}\
.ed-detail{display:flex;gap:10px;align-items:center;flex-wrap:wrap}\
.ed-tier{padding:3px 9px;border-radius:999px;background:var(--chip);border:1px solid var(--border);font-size:11px;font-weight:700;text-transform:uppercase;letter-spacing:.04em;white-space:nowrap}\
.ed-summary{color:var(--muted);font-size:12px;flex:1;min-width:200px}\
.ed-cmd{padding:5px 9px;border-radius:8px;background:var(--chip);border:1px solid var(--border);font-family:ui-monospace,SFMono-Regular,monospace;font-size:12px;white-space:nowrap}\
.ed-copy{padding:6px 11px;border-radius:8px;border:1px solid var(--border);background:var(--accent);color:var(--accent-fg);font-size:12px;font-weight:700;cursor:pointer;white-space:nowrap}\
.ed-copy.copied{background:var(--ok);border-color:var(--ok);color:var(--ok-fg)}\
.controls{margin-top:16px;display:flex;flex-direction:column;gap:12px}\
.search-row{display:flex;gap:12px;align-items:center;flex-wrap:wrap}\
input[type=search]{flex:1;min-width:220px;padding:10px 14px;border-radius:10px;border:1px solid var(--border);background:var(--card);color:var(--fg);font-size:14px}\
.filter-nav{display:flex;flex-direction:column;gap:8px}\
.filter-group{display:flex;gap:7px;flex-wrap:wrap;align-items:center}\
.filter-label{font-size:11px;font-weight:700;text-transform:uppercase;letter-spacing:.06em;color:var(--muted);min-width:52px}\
.pill{padding:6px 12px;border-radius:999px;border:1px solid var(--border);background:var(--pill);color:var(--fg);font-size:12px;cursor:pointer;font-weight:600;transition:background .15s ease,border-color .15s ease,color .15s ease}\
.pill[aria-pressed=\"true\"]{background:var(--accent);color:var(--accent-fg);border-color:var(--accent)}\
.count{color:var(--muted);font-size:13px;font-weight:600;white-space:nowrap}\
button:focus-visible,a:focus-visible,input:focus-visible{outline:2px solid var(--focus);outline-offset:2px}\
main{max-width:1380px;margin:0 auto;display:grid;grid-template-columns:repeat(auto-fill,minmax(275px,1fr));gap:16px;padding:22px 24px 48px}\
.card{background:var(--card);border:1px solid var(--border);border-radius:16px;overflow:hidden;display:flex;flex-direction:column;box-shadow:var(--shadow);transition:transform .16s ease,border-color .16s ease}\
.card:hover{transform:translateY(-2px);border-color:var(--accent)}\
.swatch{position:relative;height:118px;padding:12px;display:flex;justify-content:space-between;align-items:flex-start}\
.badges{display:flex;gap:6px;flex-wrap:wrap;max-width:65%}\
.badge{background:rgba(11,14,20,.68);color:#fff;padding:3px 9px;border-radius:999px;font-size:11px;font-weight:600;text-transform:uppercase;letter-spacing:.04em}\
.badge.fam{background:rgba(11,14,20,.48)}\
.mascot{width:84px;height:84px;object-fit:contain;align-self:flex-end;filter:drop-shadow(0 6px 12px rgba(0,0,0,.35))}\
.mascot.pixel{image-rendering:pixelated}\
.meta{padding:14px 16px 16px;display:flex;flex-direction:column;gap:9px;flex:1}\
.title-row{display:flex;justify-content:space-between;align-items:baseline;gap:8px}\
.meta h2{margin:0;font-size:17px;letter-spacing:-.01em}.harmony{font-size:11px;color:var(--muted);text-transform:uppercase;letter-spacing:.04em;white-space:nowrap}\
.sub{margin:0;color:var(--muted);font-size:12px;word-break:break-word}\
.swatches{display:flex;gap:6px;flex-wrap:wrap}\
.hex-chip{display:inline-flex;align-items:center;gap:5px;padding:4px 8px;border-radius:7px;border:1px solid var(--border);background:var(--chip);color:var(--fg);font-family:ui-monospace,SFMono-Regular,monospace;font-size:11px;cursor:pointer}\
.dot{width:10px;height:10px;border-radius:999px;border:1px solid rgba(255,255,255,.35)}\
.actions{margin-top:auto;padding-top:6px;display:flex;gap:8px;align-items:center}\
.copy-btn{flex:1;padding:8px 10px;border-radius:8px;border:1px solid var(--border);background:var(--pill);color:var(--fg);font-size:12px;font-weight:600;cursor:pointer}\
.copy-btn.copied,.hex-chip.copied{background:var(--ok);border-color:var(--ok);color:var(--ok-fg)}\
.install{padding:8px 11px;border-radius:8px;background:var(--accent);color:var(--accent-fg);text-decoration:none;font-size:12px;font-weight:700}\
.hidden{display:none}\
footer{max-width:1380px;margin:0 auto;padding:0 24px 36px;color:var(--muted);font-size:12px;display:flex;justify-content:space-between;flex-wrap:wrap;gap:8px}\
footer a{color:var(--accent);text-decoration:none}\
@media (prefers-reduced-motion:reduce){*,*::before,*::after{transition-duration:.01ms!important;animation-duration:.01ms!important;scroll-behavior:auto!important}.card:hover{transform:none}}"
}

fn render_theme_card(entry: &PortalThemeEntry) -> String {
    let safe_id = escape_html(&entry.id);
    let safe_name = escape_html(&entry.name);
    let safe_author = escape_html(&entry.author);
    let safe_version = escape_html(&entry.version);
    let safe_mode = escape_html(&entry.mode);
    let safe_family = escape_html(&entry.family);
    let safe_harmony = escape_html(&entry.harmony);
    let safe_primary = sanitize_css_hex(&entry.primary_color);
    let safe_secondary = sanitize_css_hex(&entry.secondary_color);
    let safe_tertiary = sanitize_css_hex(&entry.tertiary_color);
    let safe_cmd = escape_html(&entry.apply_command);
    let search_blob = escape_html(
        &format!(
            "{} {} {} {} {} {}",
            entry.id, entry.name, entry.author, entry.mode, entry.family, entry.harmony
        )
        .to_ascii_lowercase(),
    );
    let install_href = concat!("aether:", "/", "/install/");
    let pixel_cls = if entry.family == "pixel" {
        " pixel"
    } else {
        ""
    };
    let mascot_html = if let Some(src) = entry.mascot_asset.as_deref() {
        let safe_src = escape_html(src);
        format!(
            "<img class=\"mascot{pixel_cls}\" src=\"{safe_src}\" alt=\"{safe_name} mascot\" loading=\"lazy\" decoding=\"async\" width=\"84\" height=\"84\">"
        )
    } else {
        String::new()
    };
    format!(
        "<article class=\"card mode-{safe_mode}\" data-mode=\"{safe_mode}\" data-family=\"{safe_family}\" data-search=\"{search_blob}\">\
<div class=\"swatch\" style=\"background:linear-gradient(135deg,{safe_primary} 0%,{safe_secondary} 58%,{safe_tertiary} 100%)\">\
<div class=\"badges\"><span class=\"badge\">{safe_mode}</span><span class=\"badge fam\">{safe_family}</span></div>{mascot_html}</div>\
<div class=\"meta\"><div class=\"title-row\"><h2>{safe_name}</h2><span class=\"harmony\">{safe_harmony}</span></div>\
<p class=\"sub\">{safe_id} · v{safe_version} · {safe_author}</p>\
<div class=\"swatches\" aria-label=\"Palette swatches\">\
<button class=\"hex-chip\" type=\"button\" data-copy=\"{safe_primary}\" aria-label=\"Copy {safe_primary}\"><span class=\"dot\" style=\"background:{safe_primary}\"></span>{safe_primary}</button>\
<button class=\"hex-chip\" type=\"button\" data-copy=\"{safe_secondary}\" aria-label=\"Copy {safe_secondary}\"><span class=\"dot\" style=\"background:{safe_secondary}\"></span>{safe_secondary}</button>\
<button class=\"hex-chip\" type=\"button\" data-copy=\"{safe_tertiary}\" aria-label=\"Copy {safe_tertiary}\"><span class=\"dot\" style=\"background:{safe_tertiary}\"></span>{safe_tertiary}</button>\
</div>\
<div class=\"actions\"><button class=\"copy-btn\" type=\"button\" data-copy=\"{safe_cmd}\" data-cmd=\"{safe_cmd}\">Copy command</button>\
<a class=\"install\" href=\"{install_href}{safe_id}\">Apply</a></div></div></article>\n"
    )
}

fn render_portal_cards(catalog: &PortalThemesCatalog) -> String {
    let mut cards = String::new();
    for entry in &catalog.themes {
        let _ = write!(cards, "{}", render_theme_card(entry));
    }
    cards
}

fn render_gallery_script(total: usize) -> String {
    format!(
        "(function(){{\
var root=document.documentElement,toggle=document.getElementById('theme-toggle'),q=document.getElementById('q'),cnt=document.getElementById('count'),\
modePills=Array.prototype.slice.call(document.querySelectorAll('[data-mode-filter]')),\
famPills=Array.prototype.slice.call(document.querySelectorAll('[data-family-filter]')),\
edPills=Array.prototype.slice.call(document.querySelectorAll('[data-ed-id]')),\
edTier=document.getElementById('ed-tier'),edSummary=document.getElementById('ed-summary'),\
edCmd=document.getElementById('ed-cmd'),edCopy=document.getElementById('ed-copy'),\
cards=Array.prototype.slice.call(document.querySelectorAll('.card')),\
activeMode='all',activeFamily='all',total={total};\
function isLight(){{var t=root.getAttribute('data-theme');if(t==='light')return true;if(t==='dark')return false;return window.matchMedia&&window.matchMedia('(prefers-color-scheme: light)').matches;}}\
function syncToggle(){{if(!toggle)return;var light=isLight();toggle.setAttribute('aria-pressed',light?'true':'false');toggle.textContent=light?'Obsidian':'Parchment';}}\
if(toggle){{syncToggle();toggle.addEventListener('click',function(){{root.setAttribute('data-theme',isLight()?'dark':'light');syncToggle();}});}}\
function apply(){{\
var term=(q.value||'').toLowerCase().trim(),shown=0;\
cards.forEach(function(c){{\
var okM=activeMode==='all'||c.getAttribute('data-mode')===activeMode;\
var okF=activeFamily==='all'||c.getAttribute('data-family')===activeFamily;\
var okT=!term||(c.getAttribute('data-search')||'').indexOf(term)!==-1;\
var vis=okM&&okF&&okT;c.classList.toggle('hidden',!vis);if(vis)shown++;\
}});cnt.textContent='Showing '+shown+' / '+total+' themes';}}\
function bindGroup(pills,attr,setter){{pills.forEach(function(p){{p.addEventListener('click',function(){{var val=p.getAttribute(attr)||'all';setter(val);pills.forEach(function(x){{x.setAttribute('aria-pressed',x===p?'true':'false');}});apply();}});}});}}\
bindGroup(modePills,'data-mode-filter',function(v){{activeMode=v;}});\
bindGroup(famPills,'data-family-filter',function(v){{activeFamily=v;}});\
edPills.forEach(function(p){{p.addEventListener('click',function(){{\
var id=p.getAttribute('data-ed-id')||'hyprland',cmd='./install.sh --edition '+id;\
edPills.forEach(function(x){{x.setAttribute('aria-pressed',x===p?'true':'false');}});\
if(edTier)edTier.textContent=p.getAttribute('data-ed-tier')||'';\
if(edSummary)edSummary.textContent=p.getAttribute('data-ed-summary')||'';\
if(edCmd)edCmd.textContent=cmd;\
if(edCopy)edCopy.setAttribute('data-copy',cmd);}});}});\
q.addEventListener('input',apply);\
function copyText(text,onDone){{\
if(navigator.clipboard&&navigator.clipboard.writeText){{navigator.clipboard.writeText(text).then(onDone).catch(function(){{fallbackCopy(text,onDone);}});return;}}\
fallbackCopy(text,onDone);}}\
function fallbackCopy(text,onDone){{\
var ta=document.createElement('textarea');ta.value=text;ta.setAttribute('readonly','');ta.style.position='fixed';ta.style.opacity='0';\
document.body.appendChild(ta);ta.select();try{{document.execCommand('copy');onDone();}}catch(_e){{}}document.body.removeChild(ta);}}\
document.addEventListener('click',function(e){{\
var b=e.target&&e.target.closest?e.target.closest('[data-copy]'):null;if(!b)return;\
var val=b.getAttribute('data-copy')||'';if(!val)return;\
copyText(val,function(){{var old=b.textContent;b.textContent='Copied!';b.classList.add('copied');setTimeout(function(){{b.textContent=old;b.classList.remove('copied');}},1400);}});\
}});}})();"
    )
}

fn render_portal_html_from_catalog(catalog: &PortalThemesCatalog) -> String {
    let styles = render_gallery_styles();
    let edition_strip = render_edition_quick_install();
    let cards = render_portal_cards(catalog);
    let total = catalog.total_count;
    let dark = catalog.dark_count;
    let light = catalog.light_count;
    let script = render_gallery_script(total);
    let repo_url = PORTAL_REPO_URL;
    format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Aether Engine — {total} Native Themes</title>\
<style>{styles}</style></head><body>\
<header><div class=\"head-top\"><div><h1>Aether Engine — {total} Native Themes</h1>\
<p class=\"lead\">{dark} Dark · {light} Light · Pure OKLCH/APCA palettes, animated WebP mascots &amp; zero external dependencies.</p></div>\
<div class=\"head-actions\"><button id=\"theme-toggle\" class=\"theme-toggle\" type=\"button\" aria-pressed=\"false\" aria-label=\"Toggle dark or light gallery surface\">Parchment</button>\
<a class=\"repo-link\" href=\"{repo_url}\" rel=\"noopener noreferrer\">GitHub</a></div></div>\
{edition_strip}\
<div class=\"controls\"><div class=\"search-row\">\
<input id=\"q\" type=\"search\" placeholder=\"Search by theme name, id, family, or harmony...\" aria-label=\"Search themes\">\
<span id=\"count\" class=\"count\" aria-live=\"polite\">Showing {total} / {total} themes</span></div>\
<nav class=\"filter-nav\" aria-label=\"Theme filters\">\
<div class=\"filter-group\" role=\"group\" aria-label=\"Mode filters\"><span class=\"filter-label\">Mode</span>\
<button class=\"pill\" type=\"button\" data-mode-filter=\"all\" aria-pressed=\"true\">All ({total})</button>\
<button class=\"pill\" type=\"button\" data-mode-filter=\"dark\" aria-pressed=\"false\">Dark ({dark})</button>\
<button class=\"pill\" type=\"button\" data-mode-filter=\"light\" aria-pressed=\"false\">Light ({light})</button></div>\
<div class=\"filter-group\" role=\"group\" aria-label=\"Family filters\"><span class=\"filter-label\">Family</span>\
<button class=\"pill\" type=\"button\" data-family-filter=\"all\" aria-pressed=\"true\">All</button>\
<button class=\"pill\" type=\"button\" data-family-filter=\"pixel\" aria-pressed=\"false\">Pixel</button>\
<button class=\"pill\" type=\"button\" data-family-filter=\"nature\" aria-pressed=\"false\">Nature</button>\
<button class=\"pill\" type=\"button\" data-family-filter=\"cozy\" aria-pressed=\"false\">Cozy</button>\
<button class=\"pill\" type=\"button\" data-family-filter=\"cosmic\" aria-pressed=\"false\">Cosmic</button>\
<button class=\"pill\" type=\"button\" data-family-filter=\"minimal\" aria-pressed=\"false\">Minimal</button>\
<button class=\"pill\" type=\"button\" data-family-filter=\"art\" aria-pressed=\"false\">Art</button></div></nav></div></header>\
<main id=\"grid\">{cards}</main>\
<footer><span>Generated by <code>aetherctl portal build</code> · <a href=\"themes.json\">themes.json</a></span>\
<span>Zero-Idle Linux Desktop Engine</span></footer>\
<script>{script}</script></body></html>\n"
    )
}

fn ensure_not_symlink(path: &Path, label: &str) -> Result<(), CoreError> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(CoreError::ThemeAuditFailed(format!(
            "{label} must not be a symlink"
        )));
    }
    Ok(())
}

pub fn build_theme_portal_site(
    registry: &ThemeRegistry,
    output_dir: &Path,
) -> Result<PortalBuildReport, CoreError> {
    build_theme_portal_site_with_assets(registry, output_dir, None)
}

pub fn build_theme_portal_with_options(
    registry: &ThemeRegistry,
    options: &PortalBuildOptions,
) -> Result<PortalBuildReport, CoreError> {
    let output_dir = &options.out_dir;
    ensure_not_symlink(output_dir, "portal output directory")?;
    let output_path = output_dir.join(PORTAL_INDEX_FILENAME);
    let catalog_path = output_dir.join(PORTAL_CATALOG_FILENAME);
    ensure_not_symlink(&output_path, "portal index.html target")?;
    ensure_not_symlink(&catalog_path, "portal themes.json target")?;

    let catalog = build_portal_catalog(
        registry,
        Some(output_dir),
        options.mascot_scan_dir.as_deref(),
        options.assets_prefix.as_deref(),
    )?;
    let html = render_portal_html_from_catalog(&catalog);
    let catalog_json =
        serde_json::to_vec_pretty(&catalog).map_err(aether_protocol::ProtocolError::from)?;

    write_atomic(&output_path, html.as_bytes())?;
    write_atomic(&catalog_path, &catalog_json)?;

    let mascot_count = catalog
        .themes
        .iter()
        .filter(|entry| entry.mascot_asset.is_some())
        .count();

    Ok(PortalBuildReport {
        output_path,
        catalog_path,
        theme_count: catalog.total_count,
        dark_count: catalog.dark_count,
        light_count: catalog.light_count,
        mascot_count,
        bytes_written: html.len().saturating_add(catalog_json.len()),
    })
}

pub fn build_theme_portal_site_with_assets(
    registry: &ThemeRegistry,
    output_dir: &Path,
    assets_prefix: Option<&str>,
) -> Result<PortalBuildReport, CoreError> {
    let options = PortalBuildOptions {
        out_dir: output_dir.to_path_buf(),
        assets_prefix: assets_prefix.map(str::to_owned),
        mascot_scan_dir: None,
    };
    build_theme_portal_with_options(registry, &options)
}

pub fn build_theme_portal_from_registry_with_options(
    registry_path: &Path,
    options: &PortalBuildOptions,
) -> Result<PortalBuildReport, CoreError> {
    let registry = load_theme_registry(registry_path)?;
    build_theme_portal_with_options(&registry, options)
}

pub fn build_theme_portal_from_registry_path(
    registry_path: &Path,
    output_dir: &Path,
) -> Result<PortalBuildReport, CoreError> {
    build_theme_portal_from_registry_path_with_assets(registry_path, output_dir, None)
}

pub fn build_theme_portal_from_registry_path_with_assets(
    registry_path: &Path,
    output_dir: &Path,
    assets_prefix: Option<&str>,
) -> Result<PortalBuildReport, CoreError> {
    let options = PortalBuildOptions {
        out_dir: output_dir.to_path_buf(),
        assets_prefix: assets_prefix.map(str::to_owned),
        mascot_scan_dir: None,
    };
    build_theme_portal_from_registry_with_options(registry_path, &options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_registry(name: &str, author: &str, seed: &str) -> ThemeRegistry {
        ThemeRegistry {
            registry_version: 1,
            themes: vec![
                RegistryThemeEntry {
                    id: "evergreen".to_owned(),
                    name: name.to_owned(),
                    author: author.to_owned(),
                    version: "1.0.0".to_owned(),
                    mode: "dark".to_owned(),
                    seed_hex: seed.to_owned(),
                    color_strategy: "oklch_apca".to_owned(),
                    manifest_path: "themes/evergreen/manifest.json".to_owned(),
                    default_wallpaper: "wallpapers/main.webp".to_owned(),
                    shaders_auditable_only: true,
                    default_pet: None,
                    fetch_asset: None,
                    bundle_bytes: None,
                    bundle_sha256: None,
                    bundle_blake3: None,
                    download_url: None,
                    signature_url: None,
                },
                RegistryThemeEntry {
                    id: "pixel-lofi".to_owned(),
                    name: "Pixel Lo-Fi".to_owned(),
                    author: "aether".to_owned(),
                    version: "1.0.0".to_owned(),
                    mode: "dark".to_owned(),
                    seed_hex: "#e11d48".to_owned(),
                    color_strategy: "oklch_apca".to_owned(),
                    manifest_path: "themes/pixel-lofi/manifest.json".to_owned(),
                    default_wallpaper: "wallpapers/main.webp".to_owned(),
                    shaders_auditable_only: true,
                    default_pet: None,
                    fetch_asset: None,
                    bundle_bytes: None,
                    bundle_sha256: None,
                    bundle_blake3: None,
                    download_url: None,
                    signature_url: None,
                },
                RegistryThemeEntry {
                    id: "bauhaus-swiss".to_owned(),
                    name: "Bauhaus Swiss".to_owned(),
                    author: "aether".to_owned(),
                    version: "1.0.0".to_owned(),
                    mode: "light".to_owned(),
                    seed_hex: "#e11d48".to_owned(),
                    color_strategy: "oklch_apca".to_owned(),
                    manifest_path: "themes/bauhaus-swiss/manifest.json".to_owned(),
                    default_wallpaper: "wallpapers/main.webp".to_owned(),
                    shaders_auditable_only: true,
                    default_pet: None,
                    fetch_asset: None,
                    bundle_bytes: None,
                    bundle_sha256: None,
                    bundle_blake3: None,
                    download_url: None,
                    signature_url: None,
                },
            ],
        }
    }

    #[test]
    fn builds_portal_html_and_themes_json_with_assets_and_families()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let out_dir = tmp.path().join("portal");
        let mascots = out_dir.join("assets/demos/mascots");
        fs::create_dir_all(&mascots)?;
        fs::write(mascots.join("pixel-lofi.webp"), b"RIFF")?;

        let reg = sample_registry("Evergreen", "cesar", "#4c9a6e");
        let report =
            build_theme_portal_site_with_assets(&reg, &out_dir, Some("assets/demos/mascots"))?;

        assert_eq!(report.theme_count, 3);
        assert_eq!(report.dark_count, 2);
        assert_eq!(report.light_count, 1);
        assert_eq!(report.mascot_count, 1);

        let html = fs::read_to_string(&report.output_path)?;
        for expected in [
            "<!DOCTYPE html>",
            "data-mode-filter=\"dark\"",
            "data-family-filter=\"pixel\"",
            "aria-pressed=\"true\"",
            "loading=\"lazy\"",
            "decoding=\"async\"",
            "data-family=\"pixel\"",
            "data-family=\"nature\"",
            "data-family=\"minimal\"",
            "mascot pixel",
            "assets/demos/mascots/pixel-lofi.webp",
            "data-cmd=\"aetherctl theme apply evergreen\"",
            concat!("href=\"aether:", "/", "/install/evergreen\""),
            "Showing 3 / 3 themes",
            "prefers-reduced-motion:reduce",
            "id=\"theme-toggle\"",
            "github.com/cesarsoriano-dev/Aether-engine",
            "class=\"harmony\"",
            "class=\"hex-chip\"",
            "data-ed-id=\"hyprland\"",
            "data-ed-id=\"awesome\"",
            "Tier 1 Full Shell",
            "Tier 2 wlroots",
            "Tier 3 Theme Bridge",
            "./install.sh --edition hyprland",
        ] {
            assert!(html.contains(expected), "missing {expected}");
        }

        let catalog: PortalThemesCatalog =
            serde_json::from_slice(&fs::read(&report.catalog_path)?)?;
        assert_eq!(catalog.schema_version, PORTAL_CATALOG_SCHEMA_VERSION);
        assert_eq!(catalog.total_count, 3);
        assert_eq!(catalog.dark_count, 2);
        assert_eq!(catalog.light_count, 1);
        assert_eq!(catalog.families.len(), 6);
        assert!(catalog.themes.iter().any(|t| {
            t.id == "pixel-lofi"
                && t.mascot_asset.as_deref() == Some("assets/demos/mascots/pixel-lofi.webp")
                && t.apply_command == "aetherctl theme apply pixel-lofi"
                && t.harmony == "oklch_apca"
                && t.primary_color.starts_with('#')
                && t.secondary_color.starts_with('#')
                && t.tertiary_color.starts_with('#')
        }));
        Ok(())
    }

    #[test]
    fn escapes_xss_script_payloads_and_sanitizes_css_seed() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut reg = sample_registry(
            "<script>alert('xss')</script>",
            "\"onload=\"evil()",
            "#000;background:url(javascript:alert(1))",
        );
        reg.themes[0].color_strategy = "<img src=x onerror=alert(2)>".to_owned();
        let html = render_theme_portal_html(&reg)?;
        assert!(!html.contains("<script>alert"));
        assert!(!html.contains("<img src=x onerror="));
        assert!(html.contains("&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;"));
        assert!(html.contains("&quot;onload=&quot;evil()"));
        assert!(html.contains("&lt;img src=x onerror=alert(2)&gt;"));
        assert!(html.contains("linear-gradient(135deg,#4f7cac 0%,"));
        assert!(!html.contains("innerHTML"));
        Ok(())
    }

    #[test]
    fn rejects_invalid_assets_prefixes() {
        let https_prefix = concat!("https:", "/", "/", "evil.example/mascots");
        let double_slash = concat!("assets/", "/mascots");
        for bad in [
            "",
            "   ",
            "/etc/passwd",
            "../mascots",
            "assets/../secret",
            "javascript:alert(1)",
            https_prefix,
            "assets\\mascots",
            double_slash,
            "./mascots",
        ] {
            assert!(validate_assets_prefix(bad).is_err(), "should reject {bad}");
        }
        assert_eq!(
            validate_assets_prefix("assets/demos/mascots/").ok(),
            Some("assets/demos/mascots".to_owned())
        );
    }

    #[test]
    fn classifies_all_official_themes_deterministically() -> Result<(), Box<dyn std::error::Error>>
    {
        let registry_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/registry.json");
        let registry = load_theme_registry(&registry_path)?;
        assert_eq!(registry.themes.len(), 53);
        for entry in &registry.themes {
            let fam = classify_theme_family(&entry.id);
            assert!(PORTAL_FAMILIES.contains(&fam));
            assert_eq!(fam, classify_theme_family(&entry.id));
        }
        Ok(())
    }

    #[test]
    fn resolves_mascots_from_scan_dir_and_skips_symlinks() -> Result<(), Box<dyn std::error::Error>>
    {
        let tmp = tempfile::tempdir()?;
        let out_dir = tmp.path().join("portal");
        let scan_dir = tmp.path().join("mascots");
        fs::create_dir_all(&scan_dir)?;
        fs::write(scan_dir.join("pixel-lofi.webp"), b"RIFF")?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            scan_dir.join("pixel-lofi.webp"),
            scan_dir.join("evergreen.webp"),
        )?;

        let reg = sample_registry("Evergreen", "cesar", "#4c9a6e");
        let options = PortalBuildOptions {
            out_dir,
            assets_prefix: Some("demos/mascots".to_owned()),
            mascot_scan_dir: Some(scan_dir),
        };
        let report = build_theme_portal_with_options(&reg, &options)?;
        let catalog: PortalThemesCatalog =
            serde_json::from_slice(&fs::read(&report.catalog_path)?)?;
        let pixel = catalog
            .themes
            .iter()
            .find(|t| t.id == "pixel-lofi")
            .ok_or("missing pixel-lofi")?;
        let evergreen = catalog
            .themes
            .iter()
            .find(|t| t.id == "evergreen")
            .ok_or("missing evergreen")?;
        assert_eq!(
            pixel.mascot_asset.as_deref(),
            Some("demos/mascots/pixel-lofi.webp")
        );
        #[cfg(unix)]
        assert!(evergreen.mascot_asset.is_none());
        let _ = evergreen;
        Ok(())
    }
}
