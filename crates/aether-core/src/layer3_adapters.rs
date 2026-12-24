use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const MAX_PROFILES_INI_BYTES: usize = 64 * 1024;
pub const MAX_OBSIDIAN_JSON_BYTES: usize = 256 * 1024;
pub const FIREFOX_STYLESHEET_HINT: &str =
    "Enable toolkit.legacyUserProfileCustomizations.stylesheets in about:config";
pub const OBSIDIAN_SNIPPET_HINT: &str =
    "Enable the aether CSS snippet in Obsidian Appearance settings";
pub const STARSHIP_OPT_IN_HINT: &str =
    "Opt-in only: run `aetherctl apps sync starship` to link ~/.config/starship.toml";

fn read_capped_utf8(path: &Path, limit: usize) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take((limit as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .ok()?;
    if buf.len() > limit {
        return None;
    }
    String::from_utf8(buf).ok()
}

fn has_unsafe_path_component(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return true;
    }
    Path::new(trimmed)
        .components()
        .any(|c| matches!(c, Component::ParentDir))
}

fn resolve_profile_candidate(
    raw_path: &str,
    is_relative: bool,
    base_dir: &Path,
) -> Option<PathBuf> {
    if has_unsafe_path_component(raw_path) {
        return None;
    }
    let candidate = Path::new(raw_path.trim());
    if is_relative {
        if candidate.is_absolute() {
            return None;
        }
        Some(base_dir.join(candidate))
    } else if candidate.is_absolute() {
        Some(candidate.to_path_buf())
    } else {
        None
    }
}

#[must_use]
pub fn parse_firefox_profiles_ini(content: &str, base_dir: &Path) -> Option<PathBuf> {
    let mut install_default: Option<String> = None;
    let mut current_section = String::new();
    let mut cur_path: Option<String> = None;
    let mut cur_relative = true;
    let mut cur_default = false;
    let mut flagged_default: Option<PathBuf> = None;
    let mut first_profile: Option<PathBuf> = None;

    let flush_profile = |section: &str,
                         path: &mut Option<String>,
                         rel: &mut bool,
                         is_def: &mut bool,
                         flagged: &mut Option<PathBuf>,
                         first: &mut Option<PathBuf>| {
        if section.starts_with("Profile")
            && let Some(raw) = path.take()
            && let Some(resolved) = resolve_profile_candidate(&raw, *rel, base_dir)
        {
            if *is_def && flagged.is_none() {
                *flagged = Some(resolved.clone());
            }
            if first.is_none() {
                *first = Some(resolved);
            }
        }
        *path = None;
        *rel = true;
        *is_def = false;
    };

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            flush_profile(
                &current_section,
                &mut cur_path,
                &mut cur_relative,
                &mut cur_default,
                &mut flagged_default,
                &mut first_profile,
            );
            current_section = section.trim().to_owned();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if current_section.starts_with("Install") && key.eq_ignore_ascii_case("Default") {
            if install_default.is_none() && !has_unsafe_path_component(val) {
                install_default = Some(val.to_owned());
            }
        } else if current_section.starts_with("Profile") {
            if key.eq_ignore_ascii_case("Path") {
                cur_path = Some(val.to_owned());
            } else if key.eq_ignore_ascii_case("IsRelative") {
                cur_relative = val != "0";
            } else if key.eq_ignore_ascii_case("Default") {
                cur_default = val == "1";
            }
        }
    }
    flush_profile(
        &current_section,
        &mut cur_path,
        &mut cur_relative,
        &mut cur_default,
        &mut flagged_default,
        &mut first_profile,
    );

    if let Some(install_rel) = install_default {
        let as_path = Path::new(&install_rel);
        let candidate = if as_path.is_absolute() {
            as_path.to_path_buf()
        } else {
            base_dir.join(as_path)
        };
        return Some(candidate);
    }

    flagged_default.or(first_profile)
}

#[must_use]
pub fn parse_obsidian_vault_path(content: &str) -> Option<PathBuf> {
    let parsed: serde_json::Value = serde_json::from_str(content).ok()?;
    let vaults = parsed.get("vaults")?.as_object()?;
    let mut first_valid: Option<PathBuf> = None;

    for entry in vaults.values() {
        let Some(raw) = entry.get("path").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if has_unsafe_path_component(raw) {
            continue;
        }
        let path = PathBuf::from(raw.trim());
        if !path.is_absolute() {
            continue;
        }
        if entry
            .get("open")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            return Some(path);
        }
        if first_valid.is_none() {
            first_valid = Some(path);
        }
    }

    first_valid
}

#[must_use]
pub fn resolve_mozilla_userchrome_target(
    config_home: &Path,
    home_dir: Option<&Path>,
    is_zen: bool,
) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if is_zen {
        if let Some(home) = home_dir {
            candidates.push(home.join(".zen"));
        }
        candidates.push(config_home.join("zen"));
    } else {
        if let Some(home) = home_dir {
            candidates.push(home.join(".mozilla").join("firefox"));
        }
        candidates.push(config_home.join("mozilla").join("firefox"));
    }

    for base in candidates {
        let ini_path = base.join("profiles.ini");
        let Some(raw) = read_capped_utf8(&ini_path, MAX_PROFILES_INI_BYTES) else {
            continue;
        };
        let Some(profile_dir) = parse_firefox_profiles_ini(&raw, &base) else {
            continue;
        };
        if profile_dir.is_dir() {
            return Some(profile_dir.join("chrome").join("userChrome.css"));
        }
    }
    None
}

#[must_use]
pub fn resolve_obsidian_snippet_target(config_home: &Path) -> Option<PathBuf> {
    let cfg_path = config_home.join("obsidian").join("obsidian.json");
    let raw = read_capped_utf8(&cfg_path, MAX_OBSIDIAN_JSON_BYTES)?;
    let vault = parse_obsidian_vault_path(&raw)?;
    if vault.is_dir() {
        Some(vault.join(".obsidian").join("snippets").join("aether.css"))
    } else {
        None
    }
}

pub(crate) fn home_dir_from_config_home(config_home: &Path) -> Option<PathBuf> {
    let name = config_home.file_name().and_then(|n| n.to_str());
    if name == Some(".config") {
        config_home.parent().map(Path::to_path_buf)
    } else {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}
