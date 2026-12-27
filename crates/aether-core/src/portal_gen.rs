use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{HexColor, ThemeId};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::write_atomic;
use crate::theme_catalog::{RegistryThemeEntry, ThemeRegistry, load_theme_registry};

pub const PORTAL_INDEX_FILENAME: &str = "index.html";
const FALLBACK_SEED_HEX: &str = "#4f7cac";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortalBuildReport {
    pub output_path: PathBuf,
    pub theme_count: usize,
    pub dark_count: usize,
    pub light_count: usize,
    pub bytes_written: usize,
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

pub fn render_theme_portal_html(registry: &ThemeRegistry) -> Result<String, CoreError> {
    let mut sorted: Vec<&RegistryThemeEntry> = registry.themes.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));

    let mut cards = String::new();
    for entry in &sorted {
        let valid_id = ThemeId::new(&entry.id)?;
        let safe_id = escape_html(valid_id.as_str());
        let safe_name = escape_html(&entry.name);
        let safe_author = escape_html(&entry.author);
        let safe_version = escape_html(&entry.version);
        let safe_mode = if entry.mode.eq_ignore_ascii_case("light") {
            "light"
        } else {
            "dark"
        };
        let safe_hex = sanitize_css_hex(&entry.seed_hex);
        let search_blob = escape_html(
            &format!(
                "{} {} {} {}",
                valid_id.as_str(),
                entry.name,
                entry.author,
                safe_mode
            )
            .to_ascii_lowercase(),
        );
        let install_href = format!("aether://install/{safe_id}");
        let _ = writeln!(
            cards,
            "<article class=\"card mode-{safe_mode}\" data-mode=\"{safe_mode}\" data-search=\"{search_blob}\">\
<div class=\"swatch\" style=\"--accent:{safe_hex}\"><span class=\"badge\">{safe_mode}</span></div>\
<div class=\"meta\"><h2>{safe_name}</h2><p class=\"sub\">{safe_id} · v{safe_version} · {safe_author}</p>\
<a class=\"install\" href=\"{install_href}\">Install via aether://</a></div></article>"
        );
    }

    let total = sorted.len();
    let html = format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Aether Engine Theme Store ({total})</title>\
<style>\
:root{{--bg:#0f1117;--fg:#e6edf3;--card:#161b22;--border:#30363d;--muted:#9da7b3}}\
body{{margin:0;font-family:system-ui,sans-serif;background:var(--bg);color:var(--fg)}}\
header{{padding:24px;border-bottom:1px solid var(--border);display:flex;gap:12px;flex-wrap:wrap;align-items:center}}\
input,select{{padding:8px 12px;border-radius:8px;border:1px solid var(--border);background:var(--card);color:var(--fg)}}\
main{{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px;padding:24px}}\
.card{{background:var(--card);border:1px solid var(--border);border-radius:14px;overflow:hidden}}\
.card.mode-light{{--card-tint:#f6f8fa}}\
.swatch{{height:88px;background:linear-gradient(135deg,var(--accent),#111827);padding:10px}}\
.badge{{background:rgba(0,0,0,0.55);color:#fff;padding:3px 8px;border-radius:999px;font-size:12px}}\
.meta{{padding:14px}}.meta h2{{margin:0 0 6px;font-size:18px}}.sub{{margin:0 0 12px;color:var(--muted);font-size:13px}}\
.install{{display:inline-block;padding:8px 12px;border-radius:8px;background:#238636;color:#fff;text-decoration:none;font-weight:600}}\
.hidden{{display:none}}\
</style></head><body>\
<header><h1>Aether Engine Store</h1>\
<label for=\"q\">Search</label><input id=\"q\" type=\"search\" placeholder=\"Filter themes...\" aria-label=\"Filter themes\">\
<label for=\"mode\">Mode</label><select id=\"mode\" aria-label=\"Filter mode\"><option value=\"all\">All ({total})</option><option value=\"dark\">Dark</option><option value=\"light\">Light</option></select>\
</header><main id=\"grid\">{cards}</main>\
<script>\
(function(){{\
var q=document.getElementById('q');var m=document.getElementById('mode');\
var cards=Array.prototype.slice.call(document.querySelectorAll('.card'));\
function apply(){{\
var term=(q.value||'').toLowerCase().trim();var mode=m.value;\
cards.forEach(function(c){{\
var okMode=mode==='all'||c.getAttribute('data-mode')===mode;\
var okText=!term||(c.getAttribute('data-search')||'').indexOf(term)!==-1;\
c.classList.toggle('hidden',!(okMode&&okText));\
}});\
}}\
q.addEventListener('input',apply);m.addEventListener('change',apply);\
}})();\
</script></body></html>\n"
    );
    Ok(html)
}

pub fn build_theme_portal_site(
    registry: &ThemeRegistry,
    output_dir: &Path,
) -> Result<PortalBuildReport, CoreError> {
    if let Ok(meta) = fs::symlink_metadata(output_dir)
        && meta.file_type().is_symlink()
    {
        return Err(CoreError::ThemeAuditFailed(
            "portal output directory must not be a symlink".to_owned(),
        ));
    }
    let output_path = output_dir.join(PORTAL_INDEX_FILENAME);
    if let Ok(meta) = fs::symlink_metadata(&output_path)
        && meta.file_type().is_symlink()
    {
        return Err(CoreError::ThemeAuditFailed(
            "portal index.html target must not be a symlink".to_owned(),
        ));
    }

    let html = render_theme_portal_html(registry)?;
    write_atomic(&output_path, html.as_bytes())?;

    let light_count = registry
        .themes
        .iter()
        .filter(|t| t.mode.eq_ignore_ascii_case("light"))
        .count();
    let theme_count = registry.themes.len();
    let dark_count = theme_count.saturating_sub(light_count);

    Ok(PortalBuildReport {
        output_path,
        theme_count,
        dark_count,
        light_count,
        bytes_written: html.len(),
    })
}

pub fn build_theme_portal_from_registry_path(
    registry_path: &Path,
    output_dir: &Path,
) -> Result<PortalBuildReport, CoreError> {
    let registry = load_theme_registry(registry_path)?;
    build_theme_portal_site(&registry, output_dir)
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
    fn builds_valid_portal_html_atomically_with_aether_install_links()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let out_dir = tmp.path().join("portal");
        let reg = sample_registry("Evergreen", "cesar", "#4c9a6e");
        let report = build_theme_portal_site(&reg, &out_dir)?;

        assert_eq!(report.theme_count, 2);
        assert_eq!(report.dark_count, 1);
        assert_eq!(report.light_count, 1);
        let html = fs::read_to_string(&report.output_path)?;
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("href=\"aether://install/evergreen\""));
        assert!(html.contains("href=\"aether://install/bauhaus-swiss\""));
        let entries: Vec<_> = fs::read_dir(&out_dir)?.collect();
        assert_eq!(entries.len(), 1);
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
        assert!(html.contains("--accent:#4f7cac"));
        Ok(())
    }
}
