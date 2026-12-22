use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

pub const DEFAULT_ESTIMATED_THEME_BYTES: u64 = 16 * 1024 * 1024;
const UNPACKED_ESTIMATE_NUMERATOR: u64 = 125;
const UNPACKED_ESTIMATE_DENOMINATOR: u64 = 100;

const ESSENTIALS_PACK_IDS: &[&str] = &[
    "evergreen",
    "biolum-mycelium",
    "glacial",
    "sakura-cherry",
    "synthwave-84",
];

const CYBER_SYNTH_PACK_IDS: &[&str] = &[
    "acid-mandala",
    "chroma-flow",
    "crt-phosphor",
    "cyber-bit",
    "deep-cosmos",
    "event-horizon",
    "prog-prism",
    "synthwave-84",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeRegistry {
    pub registry_version: u32,
    pub themes: Vec<RegistryThemeEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryThemeEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub mode: String,
    pub seed_hex: String,
    pub color_strategy: String,
    pub manifest_path: String,
    pub default_wallpaper: String,
    #[serde(default)]
    pub shaders_auditable_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_pet: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetch_asset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_blake3: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_url: Option<String>,
}

impl RegistryThemeEntry {
    #[must_use]
    pub fn estimated_download_bytes(&self) -> u64 {
        self.bundle_bytes.unwrap_or(DEFAULT_ESTIMATED_THEME_BYTES)
    }

    #[must_use]
    pub fn estimated_unpacked_bytes(&self) -> u64 {
        self.estimated_download_bytes()
            .saturating_mul(UNPACKED_ESTIMATE_NUMERATOR)
            / UNPACKED_ESTIMATE_DENOMINATOR
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePackSpec {
    pub id: String,
    pub label: String,
    pub description: String,
    pub theme_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskEstimate {
    pub selected_count: usize,
    pub already_installed_count: usize,
    pub pending_install_count: usize,
    pub download_bytes: u64,
    pub estimated_unpacked_bytes: u64,
    pub installed_saved_bytes: u64,
}

pub fn load_theme_registry(path: &Path) -> Result<ThemeRegistry, CoreError> {
    let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_theme_registry_str(&raw)
}

pub fn parse_theme_registry_str(raw: &str) -> Result<ThemeRegistry, CoreError> {
    let registry: ThemeRegistry = serde_json::from_str(raw)
        .map_err(|err| CoreError::CatalogError(format!("invalid registry.json: {err}")))?;
    if registry.themes.is_empty() {
        return Err(CoreError::CatalogError(
            "registry.json contains no themes".to_owned(),
        ));
    }
    Ok(registry)
}

#[must_use]
pub fn build_theme_packs(registry: &ThemeRegistry) -> Vec<ThemePackSpec> {
    let all_ids: Vec<String> = registry.themes.iter().map(|t| t.id.clone()).collect();
    let known: BTreeSet<&str> = registry.themes.iter().map(|t| t.id.as_str()).collect();

    let essentials = filter_curated(ESSENTIALS_PACK_IDS, &known);
    let pixel_art: Vec<String> = registry
        .themes
        .iter()
        .filter(|t| aether_protocol::is_retro_pixel_art_theme_id(&t.id))
        .map(|t| t.id.clone())
        .collect();
    let cyber_synth = filter_curated(CYBER_SYNTH_PACK_IDS, &known);
    let dark_editorial: Vec<String> = registry
        .themes
        .iter()
        .filter(|t| t.mode.eq_ignore_ascii_case("dark"))
        .map(|t| t.id.clone())
        .collect();
    let light_paper: Vec<String> = registry
        .themes
        .iter()
        .filter(|t| t.mode.eq_ignore_ascii_case("light"))
        .map(|t| t.id.clone())
        .collect();

    vec![
        ThemePackSpec {
            id: "essentials".to_owned(),
            label: "Essentials (5)".to_owned(),
            description: "Curated starter pack covering organic, icy, pastel, and synth styles."
                .to_owned(),
            theme_ids: essentials,
        },
        ThemePackSpec {
            id: "dark-editorial".to_owned(),
            label: format!("Dark Editorial ({})", dark_editorial.len()),
            description: "All dark themes calibrated with APCA contrast.".to_owned(),
            theme_ids: dark_editorial,
        },
        ThemePackSpec {
            id: "light-paper".to_owned(),
            label: format!("Light & Paper ({})", light_paper.len()),
            description: "All bright daylight, washi, and pastel themes.".to_owned(),
            theme_ids: light_paper,
        },
        ThemePackSpec {
            id: "pixel-art".to_owned(),
            label: format!("Pixel Art Retro ({})", pixel_art.len()),
            description: "All 6 native crisp pixel-art themes.".to_owned(),
            theme_ids: pixel_art,
        },
        ThemePackSpec {
            id: "cyber-synth".to_owned(),
            label: format!("Cyber & Synth ({})", cyber_synth.len()),
            description: "High-chroma neon, CRT, cosmic, and progressive themes.".to_owned(),
            theme_ids: cyber_synth,
        },
        ThemePackSpec {
            id: "all-50".to_owned(),
            label: format!("Complete Catalog ({})", all_ids.len()),
            description: "Every theme available in registry.json.".to_owned(),
            theme_ids: all_ids,
        },
    ]
}

pub fn resolve_pack_theme_ids(
    registry: &ThemeRegistry,
    pack_id: &str,
) -> Result<Vec<String>, CoreError> {
    let normalized = pack_id.trim().to_ascii_lowercase();
    for pack in build_theme_packs(registry) {
        if pack.id == normalized {
            return Ok(pack.theme_ids);
        }
    }
    Err(CoreError::CatalogError(format!(
        "unknown theme pack '{pack_id}'"
    )))
}

#[must_use]
pub fn detect_installed_theme_ids(themes_dir: &Path) -> BTreeSet<String> {
    let mut installed = BTreeSet::new();
    let Ok(entries) = fs::read_dir(themes_dir) else {
        return installed;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir()
            && path.join("manifest.json").is_file()
            && let Some(name) = path.file_name().and_then(|s| s.to_str())
        {
            installed.insert(name.to_owned());
        }
    }
    installed
}

#[must_use]
pub fn estimate_selection_disk_usage(
    registry: &ThemeRegistry,
    selected_ids: &[String],
    installed_ids: &BTreeSet<String>,
) -> DiskEstimate {
    let by_id: BTreeMap<&str, &RegistryThemeEntry> = registry
        .themes
        .iter()
        .map(|entry| (entry.id.as_str(), entry))
        .collect();
    let unique: BTreeSet<&str> = selected_ids.iter().map(String::as_str).collect();

    let mut estimate = DiskEstimate::default();
    for id in unique {
        let Some(entry) = by_id.get(id) else {
            continue;
        };
        estimate.selected_count = estimate.selected_count.saturating_add(1);
        let dl = entry.estimated_download_bytes();
        let unpacked = entry.estimated_unpacked_bytes();
        if installed_ids.contains(id) {
            estimate.already_installed_count = estimate.already_installed_count.saturating_add(1);
            estimate.installed_saved_bytes = estimate.installed_saved_bytes.saturating_add(dl);
        } else {
            estimate.pending_install_count = estimate.pending_install_count.saturating_add(1);
            estimate.download_bytes = estimate.download_bytes.saturating_add(dl);
            estimate.estimated_unpacked_bytes =
                estimate.estimated_unpacked_bytes.saturating_add(unpacked);
        }
    }
    estimate
}

#[must_use]
pub fn format_bytes_human(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

fn filter_curated(ids: &[&str], known: &BTreeSet<&str>) -> Vec<String> {
    ids.iter()
        .copied()
        .filter(|id| known.contains(id))
        .map(str::to_owned)
        .collect()
}
