use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use aether_protocol::{ThemeId, ThemeManifest, ThemeMode};
use serde::{Deserialize, Serialize};

use crate::color::{OklchColor, ThemePalette, derive_palette_with_overrides};
use crate::migrate::is_path_inside_git_checkout;
use crate::storage::write_atomic;
use crate::store::validate_store_theme_id;
use crate::templates::TemplateContext;

pub const ICON_FORGE_MIN_COUNT: usize = 60;
const MAX_FOLDER_TPL_BYTES: usize = 64 * 1024;
const DEFAULT_FOLDER_SVG_TPL: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <defs>
    <linearGradient id="folderBody" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{{ primary }}" stop-opacity="0.96"/>
      <stop offset="100%" stop-color="{{ primary }}" stop-opacity="0.72"/>
    </linearGradient>
    <linearGradient id="folderBack" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="{{ surface_container }}" stop-opacity="1"/>
      <stop offset="100%" stop-color="{{ primary }}" stop-opacity="0.48"/>
    </linearGradient>
  </defs>
  <path d="M6 16c0-3.3 2.7-6 6-6h13.5c1.9 0 3.7.9 4.8 2.4l2.7 3.6H52c3.3 0 6 2.7 6 6v28c0 3.3-2.7 6-6 6H12c-3.3 0-6-2.7-6-6V16z" fill="url(#folderBack)"/>
  <rect x="6" y="21" width="52" height="35" rx="6" fill="url(#folderBody)"/>
</svg>"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconCategory {
    Places,
    Mimetypes,
    Devices,
    Actions,
    Apps,
    Status,
}

impl IconCategory {
    #[must_use]
    pub const fn dir_name(self) -> &'static str {
        match self {
            Self::Places => "places",
            Self::Mimetypes => "mimetypes",
            Self::Devices => "devices",
            Self::Actions => "actions",
            Self::Apps => "apps",
            Self::Status => "status",
        }
    }

    #[must_use]
    pub const fn freedesktop_context(self) -> &'static str {
        match self {
            Self::Places => "Places",
            Self::Mimetypes => "MimeTypes",
            Self::Devices => "Devices",
            Self::Actions => "Actions",
            Self::Apps => "Applications",
            Self::Status => "Status",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct IconSpec {
    pub name: &'static str,
    pub category: IconCategory,
    pub glyph: &'static str,
    pub accent_role: &'static str,
}

pub const ICON_FORGE_CATALOG: [IconSpec; 64] = [
    IconSpec {
        name: "folder",
        category: IconCategory::Places,
        glyph: "",
        accent_role: "primary",
    },
    IconSpec {
        name: "folder-open",
        category: IconCategory::Places,
        glyph: "M16 32h32l-3 14H19z",
        accent_role: "primary",
    },
    IconSpec {
        name: "folder-home",
        category: IconCategory::Places,
        glyph: "M32 29l-10 8h3v9h5v-6h4v6h5v-9h3z",
        accent_role: "primary",
    },
    IconSpec {
        name: "user-home",
        category: IconCategory::Places,
        glyph: "M32 28l-11 9h3v9h6v-6h4v6h6v-9h3z",
        accent_role: "primary",
    },
    IconSpec {
        name: "user-desktop",
        category: IconCategory::Places,
        glyph: "M21 30h22v13H21zm5 16h12v2H26z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "folder-documents",
        category: IconCategory::Places,
        glyph: "M24 29h11l5 5v12H24zm10 1v5h5",
        accent_role: "primary",
    },
    IconSpec {
        name: "folder-downloads",
        category: IconCategory::Places,
        glyph: "M30 29h4v9h4l-6 7-6-7h4zm-8 16h20v2H22z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "folder-music",
        category: IconCategory::Places,
        glyph: "M29 30v12a3 3 0 1 1-2-2.8V32l11-2v10a3 3 0 1 1-2-2.8V33l-7 1.3z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "folder-pictures",
        category: IconCategory::Places,
        glyph: "M21 30h22v15H21zm3 12l5-6 4 4 3-3 4 5z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "folder-videos",
        category: IconCategory::Places,
        glyph: "M28 31l12 7-12 7z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "folder-templates",
        category: IconCategory::Places,
        glyph: "M23 30h18v15H23zm4 4h10v2H27zm0 5h7v2h-7z",
        accent_role: "primary",
    },
    IconSpec {
        name: "folder-publicshare",
        category: IconCategory::Places,
        glyph: "M25 38a3 3 0 1 1 0-0.1zm14-6a3 3 0 1 1 0-0.1zm0 12a3 3 0 1 1 0-0.1z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "user-trash",
        category: IconCategory::Places,
        glyph: "M24 31h16l-1.5 15h-13zm3-3h10v2H27z",
        accent_role: "outline",
    },
    IconSpec {
        name: "user-trash-full",
        category: IconCategory::Places,
        glyph: "M23 31h18l-2 15H25zm4-4h10v3H27zm2 7h2v9h-2zm4 0h2v9h-2z",
        accent_role: "keyword",
    },
    IconSpec {
        name: "text-plain",
        category: IconCategory::Mimetypes,
        glyph: "M20 24h24v3H20zm0 8h24v3H20zm0 8h16v3H20z",
        accent_role: "primary",
    },
    IconSpec {
        name: "text-x-script",
        category: IconCategory::Mimetypes,
        glyph: "M20 26l8 6-8 6v-3l4-3-4-3zm12 10h12v3H32z",
        accent_role: "function",
    },
    IconSpec {
        name: "text-x-rust",
        category: IconCategory::Mimetypes,
        glyph: "M32 22a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 5a5 5 0 1 1 0 10 5 5 0 0 1 0-10z",
        accent_role: "constant",
    },
    IconSpec {
        name: "text-x-python",
        category: IconCategory::Mimetypes,
        glyph: "M24 24h14v7H24zm2 10h14v7H26z",
        accent_role: "string",
    },
    IconSpec {
        name: "text-x-markdown",
        category: IconCategory::Mimetypes,
        glyph: "M19 39V25h4l5 6 5-6h4v14h-4v-8l-5 6-5-6v8z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "application-json",
        category: IconCategory::Mimetypes,
        glyph: "M25 23h-4v7l-2 2 2 2v7h4v-3h-2v-6l-1-1 1-1v-6h2zm14 0h4v7l2 2-2 2v7h-4v-3h2v-6l1-1-1-1v-6h-2z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "application-pdf",
        category: IconCategory::Mimetypes,
        glyph: "M21 24h22v16H21zm5 4h12v3H26zm0 6h8v3h-8z",
        accent_role: "keyword",
    },
    IconSpec {
        name: "application-x-archive",
        category: IconCategory::Mimetypes,
        glyph: "M29 20h6v4h-6zm0 6h6v4h-6zm0 6h6v4h-6zm-2 6h10v6H27z",
        accent_role: "constant",
    },
    IconSpec {
        name: "image-x-generic",
        category: IconCategory::Mimetypes,
        glyph: "M19 42l8-11 6 7 4-5 8 9z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "audio-x-generic",
        category: IconCategory::Mimetypes,
        glyph: "M28 24v16a4 4 0 1 1-2-3.5V26l14-3v13a4 4 0 1 1-2-3.5V27l-10 2z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "video-x-generic",
        category: IconCategory::Mimetypes,
        glyph: "M26 23l16 9-16 9z",
        accent_role: "primary",
    },
    IconSpec {
        name: "application-x-executable",
        category: IconCategory::Mimetypes,
        glyph: "M24 22h16v20H24zm5 6h6v8h-6z",
        accent_role: "function",
    },
    IconSpec {
        name: "computer",
        category: IconCategory::Devices,
        glyph: "M14 18h36v24H14zm12 26h12v4H26zm-6 4h24v3H20z",
        accent_role: "primary",
    },
    IconSpec {
        name: "drive-harddisk",
        category: IconCategory::Devices,
        glyph: "M16 22h32v20H16zm4 12h24v4H20zm22 1h3v2h-3z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "drive-removable-media",
        category: IconCategory::Devices,
        glyph: "M22 16h20v10H22zm-4 10h28v22H18zm8 6h12v3H26z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "network-wired",
        category: IconCategory::Devices,
        glyph: "M16 18h12v10H16zm20 0h12v10H36zM26 38h12v10H26zm6-10v10M22 28v5h20v-5",
        accent_role: "primary",
    },
    IconSpec {
        name: "network-wireless",
        category: IconCategory::Devices,
        glyph: "M16 28a22 22 0 0 1 32 0l-4 4a16 16 0 0 0-24 0zm6 6a14 14 0 0 1 20 0l-4 4a8 8 0 0 0-12 0zm7 6h6v6h-6z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "audio-speakers",
        category: IconCategory::Devices,
        glyph: "M18 26h8l10-8v28l-10-8h-8zm22 1a8 8 0 0 1 0 10",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "audio-headphones",
        category: IconCategory::Devices,
        glyph: "M18 34a14 14 0 0 1 28 0v10h-6V34a8 8 0 0 0-16 0v10h-6z",
        accent_role: "primary",
    },
    IconSpec {
        name: "input-keyboard",
        category: IconCategory::Devices,
        glyph: "M14 22h36v20H14zm4 4h4v4h-4zm6 0h4v4h-4zm6 0h4v4h-4zm6 0h4v4h-4zm-14 8h20v4H22z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "input-mouse",
        category: IconCategory::Devices,
        glyph: "M22 16h20v32H22zm9 4h2v8h-2z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "video-display",
        category: IconCategory::Devices,
        glyph: "M12 16h40v26H12zm14 28h12v4H26z",
        accent_role: "primary",
    },
    IconSpec {
        name: "document-new",
        category: IconCategory::Actions,
        glyph: "M30 18h4v12h12v4H34v12h-4V34H18v-4h12z",
        accent_role: "primary",
    },
    IconSpec {
        name: "document-open",
        category: IconCategory::Actions,
        glyph: "M16 26h32v20H16zm6-8h20v6H22z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "document-save",
        category: IconCategory::Actions,
        glyph: "M18 16h24l6 6v26H18zm5 3v10h16V19zm3 16h12v10H26z",
        accent_role: "primary",
    },
    IconSpec {
        name: "edit-copy",
        category: IconCategory::Actions,
        glyph: "M24 18h22v26H24zm-6 6h4v22h18v4H18z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "edit-cut",
        category: IconCategory::Actions,
        glyph: "M22 20l20 24m0-24L22 44",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "edit-paste",
        category: IconCategory::Actions,
        glyph: "M24 14h16v6H24zm-6 6h28v28H18zm6 8h16v3H24zm0 6h12v3H24z",
        accent_role: "primary",
    },
    IconSpec {
        name: "edit-delete",
        category: IconCategory::Actions,
        glyph: "M20 22h24l-2 26H22zm4-6h16v4H24z",
        accent_role: "keyword",
    },
    IconSpec {
        name: "edit-find",
        category: IconCategory::Actions,
        glyph: "M28 18a10 10 0 1 0 6.3 17.8l8.9 8.9 2.8-2.8-8.9-8.9A10 10 0 0 0 28 18zm0 4a6 6 0 1 1 0 12 6 6 0 0 1 0-12z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "view-refresh",
        category: IconCategory::Actions,
        glyph: "M32 16a16 16 0 1 1-14 8l4 2a12 12 0 1 0 10-6v5l-9-7 9-7z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "system-search",
        category: IconCategory::Actions,
        glyph: "M29 17a11 11 0 1 0 7 19.5l9 9 3-3-9-9A11 11 0 0 0 29 17zm0 4a7 7 0 1 1 0 14 7 7 0 0 1 0-14z",
        accent_role: "primary",
    },
    IconSpec {
        name: "utilities-terminal",
        category: IconCategory::Apps,
        glyph: "M18 22l10 8-10 8v-4l5-4-5-4zm14 14h14v4H32z",
        accent_role: "primary",
    },
    IconSpec {
        name: "system-file-manager",
        category: IconCategory::Apps,
        glyph: "M16 18h14l4 4h14v24H16zm6 12h20v4H22z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "web-browser",
        category: IconCategory::Apps,
        glyph: "M32 14a18 18 0 1 0 0 36 18 18 0 0 0 0-36zm-4 14l14-6-6 14-14 6z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "accessories-text-editor",
        category: IconCategory::Apps,
        glyph: "M20 44l3-11 17-17 8 8-17 17z",
        accent_role: "function",
    },
    IconSpec {
        name: "preferences-system",
        category: IconCategory::Apps,
        glyph: "M32 20a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 6a6 6 0 1 1 0 12 6 6 0 0 1 0-12z",
        accent_role: "primary",
    },
    IconSpec {
        name: "multimedia-audio-player",
        category: IconCategory::Apps,
        glyph: "M26 20v20a5 5 0 1 1-3-4.6V22l18-4v16a5 5 0 1 1-3-4.6V23l-12 2.6z",
        accent_role: "secondary",
    },
    IconSpec {
        name: "multimedia-video-player",
        category: IconCategory::Apps,
        glyph: "M24 20l20 12-20 12z",
        accent_role: "tertiary",
    },
    IconSpec {
        name: "utilities-system-monitor",
        category: IconCategory::Apps,
        glyph: "M14 34h10l5-12 6 20 5-12h10v4H43l-8 16-6-20-3 8H14z",
        accent_role: "string",
    },
    IconSpec {
        name: "applications-graphics",
        category: IconCategory::Apps,
        glyph: "M32 16a16 16 0 1 0 16 16c0-4-3-6-7-6h-5a4 4 0 0 1 0-8h8",
        accent_role: "constant",
    },
    IconSpec {
        name: "applications-development",
        category: IconCategory::Apps,
        glyph: "M24 22l-10 10 10 10v-5l-5-5 5-5zm16 0l10 10-10 10v-5l5-5-5-5z",
        accent_role: "function",
    },
    IconSpec {
        name: "battery-full",
        category: IconCategory::Status,
        glyph: "M16 22h28v20H16zm28 6h4v8h-4zm-24-2h20v12H20z",
        accent_role: "string",
    },
    IconSpec {
        name: "battery-low",
        category: IconCategory::Status,
        glyph: "M16 22h28v20H16zm28 6h4v8h-4zm-24-2h6v12h-6z",
        accent_role: "keyword",
    },
    IconSpec {
        name: "audio-volume-high",
        category: IconCategory::Status,
        glyph: "M16 26h8l10-8v28l-10-8h-8zm22-4a14 14 0 0 1 0 20",
        accent_role: "primary",
    },
    IconSpec {
        name: "audio-volume-muted",
        category: IconCategory::Status,
        glyph: "M16 26h8l10-8v28l-10-8h-8zm22 1l10 10m0-10L38 37",
        accent_role: "keyword",
    },
    IconSpec {
        name: "network-wireless-signal-excellent",
        category: IconCategory::Status,
        glyph: "M16 26a22 22 0 0 1 32 0l-4 4a16 16 0 0 0-24 0zm6 6a14 14 0 0 1 20 0l-4 4a8 8 0 0 0-12 0zm7 7h6v6h-6z",
        accent_role: "string",
    },
    IconSpec {
        name: "dialog-information",
        category: IconCategory::Status,
        glyph: "M30 20h4v4h-4zm0 8h4v16h-4z",
        accent_role: "primary",
    },
    IconSpec {
        name: "dialog-warning",
        category: IconCategory::Status,
        glyph: "M32 16l18 30H14zm-2 10h4v10h-4zm0 13h4v4h-4z",
        accent_role: "constant",
    },
    IconSpec {
        name: "dialog-error",
        category: IconCategory::Status,
        glyph: "M22 22l20 20m0-20L22 42",
        accent_role: "keyword",
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IconForgeReport {
    pub ok: bool,
    pub code: String,
    pub theme_id: String,
    pub theme_name: String,
    pub output_dir: String,
    pub dry_run: bool,
    pub icon_count: usize,
    pub categories: Vec<String>,
    pub used_theme_folder_template: bool,
    pub wrote_index_theme: bool,
    pub primary_hex: String,
    pub surface_container_hex: String,
    pub on_primary_hex: String,
    pub on_surface_hex: String,
}

#[must_use]
pub fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn validate_svg_hygiene(svg: &str) -> Result<(), &'static str> {
    let trimmed = svg.trim();
    if !trimmed.starts_with("<svg") || !trimmed.ends_with("</svg>") {
        return Err("invalid_svg_envelope");
    }
    if !trimmed.contains("xmlns=\"http://www.w3.org/2000/svg\"") {
        return Err("missing_svg_xmlns");
    }
    if trimmed.contains("{{") || trimmed.contains("}}") {
        return Err("unresolved_template_token");
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("<script") || lower.contains("javascript:") || lower.contains("xlink:href") {
        return Err("forbidden_svg_content");
    }
    let without_xmlns = lower.replace("http://www.w3.org/2000/svg", "");
    if without_xmlns.contains("http://") || without_xmlns.contains("https://") {
        return Err("external_url_forbidden");
    }
    for attr in [
        "onload=",
        "onclick=",
        "onerror=",
        "onmouseover=",
        "onfocus=",
    ] {
        if lower.contains(attr) {
            return Err("event_handler_forbidden");
        }
    }
    let open_angles = trimmed.bytes().filter(|&b| b == b'<').count();
    let close_angles = trimmed.bytes().filter(|&b| b == b'>').count();
    if open_angles == 0 || open_angles != close_angles {
        return Err("unbalanced_xml_tags");
    }
    Ok(())
}

fn role_color<'a>(ctx: &'a TemplateContext, role: &str) -> &'a str {
    match role {
        "secondary" => ctx.secondary.as_str(),
        "tertiary" => ctx.tertiary.as_str(),
        "outline" => ctx.outline.as_str(),
        "keyword" => ctx.keyword.as_str(),
        "function" => ctx.function.as_str(),
        "string" => ctx.string.as_str(),
        "constant" => ctx.constant.as_str(),
        _ => ctx.primary.as_str(),
    }
}

fn substitute_template_tokens(tpl: &str, ctx: &TemplateContext) -> String {
    let pairs = [
        ("{{ primary }}", ctx.primary.as_str()),
        ("{{primary}}", ctx.primary.as_str()),
        ("{{ surface_container }}", ctx.surface_container.as_str()),
        ("{{surface_container}}", ctx.surface_container.as_str()),
        ("{{ surface }}", ctx.surface.as_str()),
        ("{{ on_primary }}", ctx.on_primary.as_str()),
        ("{{ on_surface }}", ctx.on_surface.as_str()),
        ("{{ secondary }}", ctx.secondary.as_str()),
        ("{{ tertiary }}", ctx.tertiary.as_str()),
        ("{{ outline }}", ctx.outline.as_str()),
    ];
    let mut rendered = tpl.to_owned();
    for (needle, val) in pairs {
        rendered = rendered.replace(needle, val);
    }
    rendered
}

fn render_place_svg(folder_rendered: &str, spec: IconSpec, ctx: &TemplateContext) -> String {
    if spec.glyph.is_empty() {
        return folder_rendered.to_owned();
    }
    let badge = format!(
        "  <g fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{}\"/></g>\n</svg>",
        xml_escape(&ctx.on_primary),
        xml_escape(&ctx.on_primary),
        xml_escape(spec.glyph),
    );
    if let Some(idx) = folder_rendered.rfind("</svg>") {
        let mut out = String::with_capacity(folder_rendered.len() + badge.len());
        out.push_str(&folder_rendered[..idx]);
        out.push_str(&badge);
        return out;
    }
    folder_rendered.to_owned()
}

fn render_system_svg(spec: IconSpec, ctx: &TemplateContext) -> String {
    let accent = xml_escape(role_color(ctx, spec.accent_role));
    let bg = xml_escape(&ctx.surface_container);
    let surface = xml_escape(&ctx.surface);
    let fg = xml_escape(&ctx.on_surface);
    let outline = xml_escape(&ctx.outline);
    let title = xml_escape(spec.name);
    let glyph = xml_escape(spec.glyph);
    let is_stroke_glyph = matches!(
        spec.name,
        "edit-cut" | "audio-volume-muted" | "dialog-error"
    );
    let glyph_el = if is_stroke_glyph {
        format!(
            "<path d=\"{glyph}\" fill=\"none\" stroke=\"{accent}\" stroke-width=\"3.2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
        )
    } else {
        format!("<path d=\"{glyph}\" fill=\"{fg}\"/>")
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" width=\"64\" height=\"64\">\n  <title>{title}</title>\n  <rect x=\"6\" y=\"6\" width=\"52\" height=\"52\" rx=\"12\" fill=\"{bg}\" stroke=\"{outline}\" stroke-width=\"2\"/>\n  <rect x=\"10\" y=\"10\" width=\"44\" height=\"44\" rx=\"9\" fill=\"{surface}\" fill-opacity=\"0.65\"/>\n  <rect x=\"16\" y=\"11\" width=\"32\" height=\"3\" rx=\"1.5\" fill=\"{accent}\"/>\n  {glyph_el}\n</svg>\n"
    )
}

#[must_use]
pub fn render_index_theme(theme_id: &str, theme_name: &str) -> String {
    let safe_name = theme_name.replace(['\r', '\n'], " ");
    let dirs = [
        IconCategory::Places,
        IconCategory::Mimetypes,
        IconCategory::Devices,
        IconCategory::Actions,
        IconCategory::Apps,
        IconCategory::Status,
    ];
    let dir_list: Vec<String> = dirs
        .iter()
        .map(|c| format!("scalable/{}", c.dir_name()))
        .collect();
    let mut out = format!(
        "[Icon Theme]\nName=Aether {safe_name}\nComment=Generated by Aether Icon Forge for {theme_id}\nInherits=Papirus,Adwaita,hicolor\nExample=folder\nDirectories={}\n\n",
        dir_list.join(",")
    );
    for cat in dirs {
        out.push_str(&format!(
            "[scalable/{}]\nSize=64\nMinSize=16\nMaxSize=256\nType=Scalable\nContext={}\n\n",
            cat.dir_name(),
            cat.freedesktop_context()
        ));
    }
    out
}

fn is_unsafe_output_dir(output_dir: &Path) -> Result<(), &'static str> {
    if output_dir
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("unsafe_output_path");
    }
    if fs::symlink_metadata(output_dir)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
    {
        return Err("unsafe_output_path");
    }
    let normalized = output_dir.to_string_lossy();
    if normalized.starts_with("/usr/")
        || normalized == "/usr"
        || normalized.starts_with("/etc/")
        || normalized.starts_with("/opt/")
    {
        return Err("system_path_protected");
    }
    if is_path_inside_git_checkout(output_dir)
        || is_path_inside_git_checkout(&output_dir.join("index.theme"))
    {
        return Err("git_checkout_protected");
    }
    Ok(())
}

fn derive_theme_palette(manifest: &ThemeManifest) -> Result<ThemePalette, &'static str> {
    let fallback_seed = match manifest.mode {
        ThemeMode::Dark => OklchColor::new(0.62, 0.14, 150.0),
        ThemeMode::Light => OklchColor::new(0.52, 0.13, 210.0),
    };
    derive_palette_with_overrides(
        fallback_seed,
        manifest.mode,
        manifest.palette_overrides.as_ref(),
    )
    .map_err(|_| "palette_derivation_failed")
}

fn read_folder_template(theme_dir: &Path) -> (String, bool) {
    let tpl_path = theme_dir.join("icons/folder.svg.tpl");
    if fs::symlink_metadata(&tpl_path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
    {
        return (DEFAULT_FOLDER_SVG_TPL.to_owned(), false);
    }
    let Ok(meta) = fs::metadata(&tpl_path) else {
        return (DEFAULT_FOLDER_SVG_TPL.to_owned(), false);
    };
    if !meta.is_file() || meta.len() as usize > MAX_FOLDER_TPL_BYTES {
        return (DEFAULT_FOLDER_SVG_TPL.to_owned(), false);
    }
    match fs::read_to_string(&tpl_path) {
        Ok(content) => (content, true),
        Err(_) => (DEFAULT_FOLDER_SVG_TPL.to_owned(), false),
    }
}

fn forge_error(theme_id: &str, output_dir: &Path, dry_run: bool, code: &str) -> IconForgeReport {
    IconForgeReport {
        ok: false,
        code: code.to_owned(),
        theme_id: theme_id.to_owned(),
        theme_name: String::new(),
        output_dir: output_dir.to_string_lossy().into_owned(),
        dry_run,
        icon_count: 0,
        categories: Vec::new(),
        used_theme_folder_template: false,
        wrote_index_theme: false,
        primary_hex: String::new(),
        surface_container_hex: String::new(),
        on_primary_hex: String::new(),
        on_surface_hex: String::new(),
    }
}

#[must_use]
pub fn default_icon_forge_output_dir(data_home: &Path, theme_id: &str) -> PathBuf {
    data_home.join("icons").join(format!("aether-{theme_id}"))
}

#[must_use]
pub fn forge_theme_icons(
    themes_root: &Path,
    theme_id: &str,
    output_dir: &Path,
    dry_run: bool,
) -> IconForgeReport {
    if !validate_store_theme_id(theme_id) {
        return forge_error(theme_id, output_dir, dry_run, "invalid_theme_id");
    }
    if let Err(code) = is_unsafe_output_dir(output_dir) {
        return forge_error(theme_id, output_dir, dry_run, code);
    }

    let theme_dir = themes_root.join(theme_id);
    let manifest_path = theme_dir.join("manifest.json");
    let Ok(raw_manifest) = fs::read_to_string(&manifest_path) else {
        return forge_error(theme_id, output_dir, dry_run, "theme_not_found");
    };
    let Ok(manifest) = serde_json::from_str::<ThemeManifest>(&raw_manifest) else {
        return forge_error(theme_id, output_dir, dry_run, "invalid_manifest");
    };
    let Ok(parsed_id) = ThemeId::new(theme_id.to_owned()) else {
        return forge_error(theme_id, output_dir, dry_run, "invalid_theme_id");
    };
    let Ok(palette) = derive_theme_palette(&manifest) else {
        return forge_error(theme_id, output_dir, dry_run, "palette_derivation_failed");
    };
    let ctx = TemplateContext::from_palette(&parsed_id, manifest.mode, &palette);
    let (raw_tpl, used_tpl) = read_folder_template(&theme_dir);
    let rendered_folder = substitute_template_tokens(&raw_tpl, &ctx);
    let base_folder = if validate_svg_hygiene(&rendered_folder).is_ok() {
        rendered_folder
    } else {
        substitute_template_tokens(DEFAULT_FOLDER_SVG_TPL, &ctx)
    };

    let mut rendered_icons = Vec::with_capacity(ICON_FORGE_CATALOG.len());
    let mut cat_set = BTreeSet::new();
    for spec in ICON_FORGE_CATALOG {
        let svg = if spec.category == IconCategory::Places {
            render_place_svg(&base_folder, spec, &ctx)
        } else {
            render_system_svg(spec, &ctx)
        };
        if validate_svg_hygiene(&svg).is_err() {
            return forge_error(theme_id, output_dir, dry_run, "svg_hygiene_failed");
        }
        cat_set.insert(spec.category.dir_name().to_owned());
        rendered_icons.push((spec, svg));
    }

    let index_content = render_index_theme(theme_id, &manifest.name);
    if !dry_run {
        for (spec, svg) in &rendered_icons {
            let dest = output_dir
                .join("scalable")
                .join(spec.category.dir_name())
                .join(format!("{}.svg", spec.name));
            if write_atomic(&dest, svg.as_bytes()).is_err() {
                return forge_error(theme_id, output_dir, false, "write_failed");
            }
        }
        if write_atomic(&output_dir.join("index.theme"), index_content.as_bytes()).is_err() {
            return forge_error(theme_id, output_dir, false, "write_failed");
        }
    }

    IconForgeReport {
        ok: true,
        code: if dry_run {
            "dry_run_ready".to_owned()
        } else {
            "ok".to_owned()
        },
        theme_id: theme_id.to_owned(),
        theme_name: manifest.name,
        output_dir: output_dir.to_string_lossy().into_owned(),
        dry_run,
        icon_count: rendered_icons.len(),
        categories: cat_set.into_iter().collect(),
        used_theme_folder_template: used_tpl,
        wrote_index_theme: !dry_run,
        primary_hex: ctx.primary,
        surface_container_hex: ctx.surface_container,
        on_primary_hex: ctx.on_primary,
        on_surface_hex: ctx.on_surface,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_fixture_theme(root: &Path, id: &str, mode: &str, seed: &str) {
        let dir = root.join(id);
        assert!(fs::create_dir_all(dir.join("icons")).is_ok());
        assert!(fs::write(dir.join("icons/folder.svg.tpl"), DEFAULT_FOLDER_SVG_TPL).is_ok());
        let manifest = format!(
            r#"{{
  "schema_version": 2,
  "id": "{id}",
  "name": "Fixture {id}",
  "author": "test",
  "version": "1.0.0",
  "mode": "{mode}",
  "color_strategy": "oklch_apca",
  "default_wallpaper": "wallpapers/01.webp",
  "palette_overrides": {{
    "seed": "{seed}",
    "harmony": "analogous"
  }},
  "geometry": {{ "rounding": 12, "border_size": 2, "gaps_in": 6, "gaps_out": 12 }},
  "physics": {{ "bezier": [0.22, 1.0, 0.36, 1.0], "duration_ms": 220 }},
  "effects": {{ "blur_enabled": true, "blur_size": 8, "blur_passes": 2 }}
}}"#
        );
        assert!(fs::write(dir.join("manifest.json"), manifest).is_ok());
    }

    #[test]
    fn catalog_contains_at_least_60_unique_icons() {
        assert!(ICON_FORGE_CATALOG.len() >= ICON_FORGE_MIN_COUNT);
        let names: BTreeSet<&str> = ICON_FORGE_CATALOG.iter().map(|s| s.name).collect();
        assert_eq!(names.len(), ICON_FORGE_CATALOG.len());
    }

    #[test]
    fn forges_dark_and_light_themes_deterministically_with_hygiene() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let themes = tmp.path().join("themes");
        write_fixture_theme(&themes, "dark-demo", "dark", "#ff7733");
        write_fixture_theme(&themes, "light-demo", "light", "#2266cc");

        let out_dark_1 = tmp.path().join("out_dark_1");
        let out_dark_2 = tmp.path().join("out_dark_2");
        let out_light = tmp.path().join("out_light");

        let r1 = forge_theme_icons(&themes, "dark-demo", &out_dark_1, false);
        let r2 = forge_theme_icons(&themes, "dark-demo", &out_dark_2, false);
        let rl = forge_theme_icons(&themes, "light-demo", &out_light, false);

        assert!(r1.ok && r2.ok && rl.ok);
        assert!(r1.icon_count >= ICON_FORGE_MIN_COUNT);
        assert!(r1.used_theme_folder_template);
        assert!(r1.wrote_index_theme);

        let idx1 = fs::read_to_string(out_dark_1.join("index.theme")).unwrap_or_default();
        let idx2 = fs::read_to_string(out_dark_2.join("index.theme")).unwrap_or_default();
        assert_eq!(idx1, idx2);
        assert!(idx1.contains("[Icon Theme]"));
        assert!(idx1.contains("scalable/places"));

        for spec in ICON_FORGE_CATALOG {
            let rel = PathBuf::from("scalable")
                .join(spec.category.dir_name())
                .join(format!("{}.svg", spec.name));
            let s1 = fs::read_to_string(out_dark_1.join(&rel)).unwrap_or_default();
            let s2 = fs::read_to_string(out_dark_2.join(&rel)).unwrap_or_default();
            let sl = fs::read_to_string(out_light.join(&rel)).unwrap_or_default();
            assert_eq!(s1, s2);
            assert!(validate_svg_hygiene(&s1).is_ok());
            assert!(validate_svg_hygiene(&sl).is_ok());
        }

        let folder_dark =
            fs::read_to_string(out_dark_1.join("scalable/places/folder.svg")).unwrap_or_default();
        assert!(folder_dark.contains(&r1.primary_hex));
        let folder_light =
            fs::read_to_string(out_light.join("scalable/places/folder.svg")).unwrap_or_default();
        assert!(folder_light.contains(&rl.primary_hex));
        assert_ne!(r1.primary_hex, rl.primary_hex);
    }

    #[test]
    fn refuses_symlink_system_path_and_git_checkout_target() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let themes = tmp.path().join("themes");
        write_fixture_theme(&themes, "dark-demo", "dark", "#ff7733");

        let sys = forge_theme_icons(&themes, "dark-demo", Path::new("/usr/share/icons/x"), false);
        assert!(!sys.ok);
        assert_eq!(sys.code, "system_path_protected");

        let repo = tmp.path().join("repo");
        assert!(fs::create_dir_all(repo.join(".git")).is_ok());
        let git_out = repo.join("themes/dark-demo/icons");
        let blocked = forge_theme_icons(&themes, "dark-demo", &git_out, false);
        assert!(!blocked.ok);
        assert_eq!(blocked.code, "git_checkout_protected");

        let real_dir = tmp.path().join("real");
        assert!(fs::create_dir_all(&real_dir).is_ok());
        let sym = tmp.path().join("sym_out");
        assert!(std::os::unix::fs::symlink(&real_dir, &sym).is_ok());
        let sym_res = forge_theme_icons(&themes, "dark-demo", &sym, false);
        assert!(!sym_res.ok);
        assert_eq!(sym_res.code, "unsafe_output_path");
    }

    #[test]
    fn svg_hygiene_rejects_script_handlers_and_leftover_tokens() {
        assert!(
            validate_svg_hygiene(
                "<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>"
            )
            .is_err()
        );
        assert!(
            validate_svg_hygiene("<svg xmlns=\"http://www.w3.org/2000/svg\" onload=\"x()\"></svg>")
                .is_err()
        );
        assert!(
            validate_svg_hygiene(
                "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect fill=\"{{ primary }}\"/></svg>"
            )
            .is_err()
        );
    }
}
