use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{HexColor, ThemeId};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::write_atomic;
use crate::theme_catalog::{RegistryThemeEntry, ThemeRegistry, load_theme_registry};

pub const PORTAL_INDEX_FILENAME: &str = "index.html";
pub const PORTAL_CATALOG_FILENAME: &str = "themes.json";
const FALLBACK_SEED_HEX: &str = "#4f7cac";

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
    pub seed_hex: String,
    pub swatch_css: String,
    pub install_command: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mascot_src: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalThemesCatalog {
    pub schema_version: u32,
    pub theme_count: usize,
    pub dark_count: usize,
    pub light_count: usize,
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

fn sanitize_assets_prefix(prefix: Option<&str>) -> Option<String> {
    let trimmed = prefix?.trim().trim_matches('/');
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '\'' | ';' | ':' | '?' | '#'))
    {
        return None;
    }
    Some(trimmed.to_owned())
}

fn resolve_mascot_src(
    output_dir: &Path,
    assets_prefix: Option<&str>,
    theme_id: &str,
) -> Option<String> {
    let prefix = sanitize_assets_prefix(assets_prefix)?;
    let filename = format!("{theme_id}.webp");
    let candidate = output_dir.join(&prefix).join(&filename);
    if candidate.is_file() {
        Some(format!("{prefix}/{filename}"))
    } else {
        None
    }
}

fn build_portal_catalog(
    registry: &ThemeRegistry,
    output_dir: Option<&Path>,
    assets_prefix: Option<&str>,
) -> Result<PortalThemesCatalog, CoreError> {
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
        let seed_hex = sanitize_css_hex(&entry.seed_hex);
        let swatch_css = if mode == "light" {
            format!("linear-gradient(135deg, {seed_hex}, oklch(0.95 0.03 260))")
        } else {
            format!("linear-gradient(135deg, {seed_hex}, oklch(0.16 0.03 265))")
        };
        let mascot_src =
            output_dir.and_then(|dir| resolve_mascot_src(dir, assets_prefix, valid_id.as_str()));
        themes.push(PortalThemeEntry {
            install_command: format!("aetherctl theme apply {}", valid_id.as_str()),
            id: valid_id.as_str().to_owned(),
            name: entry.name.clone(),
            author: entry.author.clone(),
            version: entry.version.clone(),
            mode: mode.to_owned(),
            family: family.to_owned(),
            seed_hex,
            swatch_css,
            mascot_src,
        });
    }

    let theme_count = themes.len();
    let dark_count = theme_count.saturating_sub(light_count);
    Ok(PortalThemesCatalog {
        schema_version: 1,
        theme_count,
        dark_count,
        light_count,
        themes,
    })
}

pub fn render_theme_portal_html(registry: &ThemeRegistry) -> Result<String, CoreError> {
    let catalog = build_portal_catalog(registry, None, None)?;
    Ok(render_portal_html_from_catalog(&catalog))
}

pub fn render_theme_portal_html_with_assets(
    registry: &ThemeRegistry,
    output_dir: &Path,
    assets_prefix: Option<&str>,
) -> Result<String, CoreError> {
    let catalog = build_portal_catalog(registry, Some(output_dir), assets_prefix)?;
    Ok(render_portal_html_from_catalog(&catalog))
}

fn render_portal_cards(catalog: &PortalThemesCatalog) -> String {
    let mut cards = String::new();
    for entry in &catalog.themes {
        let safe_id = escape_html(&entry.id);
        let safe_name = escape_html(&entry.name);
        let safe_author = escape_html(&entry.author);
        let safe_version = escape_html(&entry.version);
        let safe_mode = escape_html(&entry.mode);
        let safe_family = escape_html(&entry.family);
        let safe_hex = sanitize_css_hex(&entry.seed_hex);
        let safe_cmd = escape_html(&entry.install_command);
        let search_blob = escape_html(
            &format!(
                "{} {} {} {} {}",
                entry.id, entry.name, entry.author, entry.mode, entry.family
            )
            .to_ascii_lowercase(),
        );
        let install_href = format!("aether://install/{safe_id}");
        let pixel_cls = if entry.family == "pixel" {
            " pixel"
        } else {
            ""
        };
        let mascot_html = if let Some(src) = entry.mascot_src.as_deref() {
            let safe_src = escape_html(src);
            format!(
                "<img class=\"mascot{pixel_cls}\" src=\"{safe_src}\" alt=\"{safe_name} mascot\" loading=\"lazy\" decoding=\"async\" width=\"84\" height=\"84\">"
            )
        } else {
            String::new()
        };
        let bg_end = if entry.mode == "light" {
            "oklch(0.95 0.03 260)"
        } else {
            "oklch(0.16 0.03 265)"
        };
        let _ = writeln!(
            cards,
            "<article class=\"card mode-{safe_mode}\" data-mode=\"{safe_mode}\" data-family=\"{safe_family}\" data-search=\"{search_blob}\">\
<div class=\"swatch\" style=\"background:linear-gradient(135deg,{safe_hex},{bg_end})\">\
<div class=\"badges\"><span class=\"badge\">{safe_mode}</span><span class=\"badge fam\">{safe_family}</span></div>{mascot_html}</div>\
<div class=\"meta\"><h2>{safe_name}</h2><p class=\"sub\">{safe_id} · v{safe_version} · {safe_author}</p>\
<div class=\"actions\"><button class=\"copy-btn\" type=\"button\" data-cmd=\"{safe_cmd}\">Copy command</button>\
<a class=\"install\" href=\"{install_href}\">aether://</a></div></div></article>"
        );
    }
    cards
}

fn render_portal_html_from_catalog(catalog: &PortalThemesCatalog) -> String {
    let cards = render_portal_cards(catalog);
    let total = catalog.theme_count;
    let dark = catalog.dark_count;
    let light = catalog.light_count;
    format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Aether Engine — {total} Native Themes</title>\
<style>\
:root{{--bg:#0b0e14;--fg:#e6edf3;--card:#141923;--border:#293241;--muted:#94a3b8;--accent:#7aa2f7;--pill:#1e2636;--ok:#10b981}}\
*{{box-sizing:border-box}}body{{margin:0;font-family:system-ui,-apple-system,sans-serif;background:var(--bg);color:var(--fg);line-height:1.4}}\
header{{padding:28px 24px 18px;border-bottom:1px solid var(--border);max-width:1360px;margin:0 auto}}\
h1{{margin:0 0 6px;font-size:clamp(24px,4vw,34px);letter-spacing:-.02em}}.lead{{margin:0 0 18px;color:var(--muted);font-size:15px}}\
.controls{{display:flex;gap:12px;flex-wrap:wrap;align-items:center}}\
input[type=search]{{flex:1;min-width:220px;padding:10px 14px;border-radius:10px;border:1px solid var(--border);background:var(--card);color:var(--fg);font-size:14px}}\
.pills{{display:flex;gap:8px;flex-wrap:wrap}}\
.pill{{padding:7px 13px;border-radius:999px;border:1px solid var(--border);background:var(--pill);color:var(--fg);font-size:13px;cursor:pointer;font-weight:500}}\
.pill.active{{background:var(--accent);color:#0b0e14;border-color:var(--accent)}}\
main{{max-width:1360px;margin:0 auto;display:grid;grid-template-columns:repeat(auto-fill,minmax(265px,1fr));gap:16px;padding:22px 24px 48px}}\
.card{{background:var(--card);border:1px solid var(--border);border-radius:16px;overflow:hidden;display:flex;flex-direction:column}}\
.swatch{{position:relative;height:112px;padding:12px;display:flex;justify-content:space-between;align-items:flex-start}}\
.badges{{display:flex;gap:6px;flex-wrap:wrap}}\
.badge{{background:rgba(11,14,20,.65);color:#fff;padding:3px 9px;border-radius:999px;font-size:11px;text-transform:uppercase;letter-spacing:.04em}}\
.badge.fam{{background:rgba(11,14,20,.45)}}\
.mascot{{width:84px;height:84px;object-fit:contain;align-self:flex-end;filter:drop-shadow(0 6px 12px rgba(0,0,0,.35))}}\
.mascot.pixel{{image-rendering:pixelated}}\
.meta{{padding:14px 16px 16px;display:flex;flex-direction:column;gap:8px;flex:1}}\
.meta h2{{margin:0;font-size:17px}}.sub{{margin:0;color:var(--muted);font-size:12px;word-break:break-word}}\
.actions{{margin-top:auto;padding-top:6px;display:flex;gap:8px;align-items:center}}\
.copy-btn{{flex:1;padding:8px 10px;border-radius:8px;border:1px solid var(--border);background:var(--pill);color:var(--fg);font-size:12px;font-weight:600;cursor:pointer}}\
.copy-btn.copied{{background:var(--ok);border-color:var(--ok);color:#042016}}\
.install{{padding:8px 11px;border-radius:8px;background:var(--accent);color:#0b0e14;text-decoration:none;font-size:12px;font-weight:700}}\
.hidden{{display:none}}.count{{color:var(--muted);font-size:13px;margin-left:auto}}\
footer{{max-width:1360px;margin:0 auto;padding:0 24px 36px;color:var(--muted);font-size:12px;display:flex;justify-content:space-between;flex-wrap:wrap;gap:8px}}\
footer a{{color:var(--accent);text-decoration:none}}\
</style></head><body>\
<header><h1>Aether Engine — {total} Native Themes</h1>\
<p class=\"lead\">{dark} Dark · {light} Light · Pure OKLCH/APCA palettes, animated mascots &amp; zero external dependencies.</p>\
<div class=\"controls\">\
<input id=\"q\" type=\"search\" placeholder=\"Search by name, id, author, or family...\" aria-label=\"Search themes\">\
<div class=\"pills\" role=\"group\" aria-label=\"Filter themes\">\
<button class=\"pill active\" type=\"button\" data-filter=\"all\">All ({total})</button>\
<button class=\"pill\" type=\"button\" data-filter=\"dark\">Dark</button>\
<button class=\"pill\" type=\"button\" data-filter=\"light\">Light</button>\
<button class=\"pill\" type=\"button\" data-filter=\"pixel\">Pixel</button>\
<button class=\"pill\" type=\"button\" data-filter=\"nature\">Nature</button>\
<button class=\"pill\" type=\"button\" data-filter=\"cozy\">Cozy</button>\
<button class=\"pill\" type=\"button\" data-filter=\"cosmic\">Cosmic</button>\
<button class=\"pill\" type=\"button\" data-filter=\"minimal\">Minimal</button>\
<button class=\"pill\" type=\"button\" data-filter=\"art\">Art</button>\
</div><span id=\"count\" class=\"count\">{total} shown</span></div></header>\
<main id=\"grid\">{cards}</main>\
<footer><span>Generated by <code>aetherctl portal build</code> · <a href=\"themes.json\">themes.json</a></span>\
<span>Zero-Idle Linux Desktop Engine</span></footer>\
<script>(function(){{\
var q=document.getElementById('q'),cnt=document.getElementById('count'),pills=Array.prototype.slice.call(document.querySelectorAll('.pill')),cards=Array.prototype.slice.call(document.querySelectorAll('.card')),active='all';\
function apply(){{\
var term=(q.value||'').toLowerCase().trim(),shown=0;\
cards.forEach(function(c){{\
var okFilter=active==='all'||c.getAttribute('data-mode')===active||c.getAttribute('data-family')===active;\
var okText=!term||(c.getAttribute('data-search')||'').indexOf(term)!==-1;\
var vis=okFilter&&okText;c.classList.toggle('hidden',!vis);if(vis)shown++;\
}});cnt.textContent=shown+' shown';}}\
pills.forEach(function(p){{p.addEventListener('click',function(){{active=p.getAttribute('data-filter')||'all';pills.forEach(function(x){{x.classList.toggle('active',x===p)}});apply();}});}});\
q.addEventListener('input',apply);\
document.addEventListener('click',function(e){{\
var b=e.target;if(!b||!b.classList||!b.classList.contains('copy-btn'))return;\
var cmd=b.getAttribute('data-cmd')||'';if(!navigator.clipboard||!cmd)return;\
navigator.clipboard.writeText(cmd).then(function(){{var old=b.textContent;b.textContent='Copied!';b.classList.add('copied');setTimeout(function(){{b.textContent=old;b.classList.remove('copied');}},1400);}}).catch(function(){{}});\
}});}})();</script></body></html>\n"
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

pub fn build_theme_portal_site_with_assets(
    registry: &ThemeRegistry,
    output_dir: &Path,
    assets_prefix: Option<&str>,
) -> Result<PortalBuildReport, CoreError> {
    ensure_not_symlink(output_dir, "portal output directory")?;
    let output_path = output_dir.join(PORTAL_INDEX_FILENAME);
    let catalog_path = output_dir.join(PORTAL_CATALOG_FILENAME);
    ensure_not_symlink(&output_path, "portal index.html target")?;
    ensure_not_symlink(&catalog_path, "portal themes.json target")?;

    let catalog = build_portal_catalog(registry, Some(output_dir), assets_prefix)?;
    let html = render_portal_html_from_catalog(&catalog);
    let catalog_json =
        serde_json::to_vec_pretty(&catalog).map_err(aether_protocol::ProtocolError::from)?;

    write_atomic(&output_path, html.as_bytes())?;
    write_atomic(&catalog_path, &catalog_json)?;

    let mascot_count = catalog
        .themes
        .iter()
        .filter(|entry| entry.mascot_src.is_some())
        .count();

    Ok(PortalBuildReport {
        output_path,
        catalog_path,
        theme_count: catalog.theme_count,
        dark_count: catalog.dark_count,
        light_count: catalog.light_count,
        mascot_count,
        bytes_written: html.len().saturating_add(catalog_json.len()),
    })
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
    let registry = load_theme_registry(registry_path)?;
    build_theme_portal_site_with_assets(&registry, output_dir, assets_prefix)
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
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("data-family=\"pixel\""));
        assert!(html.contains("data-family=\"nature\""));
        assert!(html.contains("data-family=\"minimal\""));
        assert!(html.contains("mascot pixel"));
        assert!(html.contains("assets/demos/mascots/pixel-lofi.webp"));
        assert!(html.contains("data-cmd=\"aetherctl theme apply evergreen\""));
        assert!(html.contains("href=\"aether://install/evergreen\""));

        let catalog: PortalThemesCatalog =
            serde_json::from_slice(&fs::read(&report.catalog_path)?)?;
        assert_eq!(catalog.theme_count, 3);
        assert!(
            catalog
                .themes
                .iter()
                .any(|t| t.id == "pixel-lofi" && t.mascot_src.is_some())
        );
        Ok(())
    }

    #[test]
    fn escapes_xss_script_payloads_and_sanitizes_css_seed() -> Result<(), Box<dyn std::error::Error>>
    {
        let reg = sample_registry(
            "<script>alert('xss')</script>",
            "\"onload=\"evil()",
            "#000;background:url(javascript:alert(1))",
        );
        let html = render_theme_portal_html(&reg)?;
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;"));
        assert!(html.contains("&quot;onload=&quot;evil()"));
        assert!(html.contains("linear-gradient(135deg,#4f7cac,"));
        assert_eq!(classify_theme_family("pixel-dungeon"), "pixel");
        assert_eq!(classify_theme_family("event-horizon"), "cosmic");
        assert_eq!(classify_theme_family("matcha-latte"), "cozy");
        assert_eq!(classify_theme_family("e-ink-paper"), "minimal");
        assert_eq!(classify_theme_family("kintsugi-lacquer"), "art");
        Ok(())
    }
}
