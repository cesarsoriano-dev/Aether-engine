use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{StoreThemeItem, ThemeMode, ThemeSummary};

use crate::theme_catalog::{detect_installed_theme_ids, load_theme_registry};

pub const STORE_MAX_PAGE_SIZE: u32 = 30;
pub const STORE_DEFAULT_PAGE_SIZE: u32 = 24;
pub const STORE_MAX_ID_LEN: usize = 64;
const OFFICIAL_AUTHORS: &[&str] = &["cesarsoriano-dev", "aether-engine", "aether"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreDeleteError {
    InvalidThemeId,
    ActiveThemeProtected,
    PathEscapeBlocked,
    GitCheckoutProtected,
    NotInstalled,
    Io(String),
}

impl StoreDeleteError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidThemeId => "invalid_theme_id",
            Self::ActiveThemeProtected => "active_theme_protected",
            Self::PathEscapeBlocked => "path_escape_blocked",
            Self::GitCheckoutProtected => "git_checkout_protected",
            Self::NotInstalled => "not_installed",
            Self::Io(_) => "delete_failed",
        }
    }
}

#[must_use]
pub fn validate_store_theme_id(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > STORE_MAX_ID_LEN {
        return false;
    }
    if trimmed.starts_with('.') || trimmed.starts_with('-') || trimmed.ends_with('-') {
        return false;
    }
    if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
        return false;
    }
    trimmed
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn safe_resolve_theme_dir(
    themes_root: &Path,
    theme_id: &str,
) -> Result<PathBuf, StoreDeleteError> {
    if !validate_store_theme_id(theme_id) {
        return Err(StoreDeleteError::InvalidThemeId);
    }
    let canonical_root = themes_root
        .canonicalize()
        .map_err(|err| StoreDeleteError::Io(err.to_string()))?;
    let candidate = canonical_root.join(theme_id);
    let meta = match fs::symlink_metadata(&candidate) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(StoreDeleteError::NotInstalled);
        }
        Err(err) => return Err(StoreDeleteError::Io(err.to_string())),
    };
    if meta.file_type().is_symlink() {
        return Err(StoreDeleteError::PathEscapeBlocked);
    }
    if !meta.is_dir() {
        return Err(StoreDeleteError::NotInstalled);
    }
    let canonical_target = candidate
        .canonicalize()
        .map_err(|err| StoreDeleteError::Io(err.to_string()))?;
    if canonical_target.parent() != Some(canonical_root.as_path()) {
        return Err(StoreDeleteError::PathEscapeBlocked);
    }
    if !canonical_target.join("manifest.json").is_file() {
        return Err(StoreDeleteError::NotInstalled);
    }
    Ok(canonical_target)
}

pub fn delete_installed_theme_safe(
    themes_root: &Path,
    theme_id: &str,
    active_theme_id: &str,
) -> Result<PathBuf, StoreDeleteError> {
    if !validate_store_theme_id(theme_id) {
        return Err(StoreDeleteError::InvalidThemeId);
    }
    if theme_id == active_theme_id {
        return Err(StoreDeleteError::ActiveThemeProtected);
    }
    if crate::prune::is_git_repo_themes_dir(themes_root) {
        return Err(StoreDeleteError::GitCheckoutProtected);
    }
    let resolved = safe_resolve_theme_dir(themes_root, theme_id)?;
    fs::remove_dir_all(&resolved).map_err(|err| StoreDeleteError::Io(err.to_string()))?;
    Ok(resolved)
}

#[must_use]
pub fn classify_store_source(author: &str) -> &'static str {
    let lower = author.trim().to_ascii_lowercase();
    if OFFICIAL_AUTHORS.iter().any(|known| *known == lower) {
        "official"
    } else {
        "community"
    }
}

#[must_use]
pub fn resolve_theme_thumbnail_path(themes_root: &Path, theme_id: &str) -> Option<String> {
    if !validate_store_theme_id(theme_id) {
        return None;
    }
    let preview = themes_root.join(theme_id).join("preview.webp");
    let meta = fs::symlink_metadata(&preview).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let canonical_root = themes_root.canonicalize().ok()?;
    let canonical_preview = preview.canonicalize().ok()?;
    if !canonical_preview.starts_with(&canonical_root) {
        return None;
    }
    Some(canonical_preview.to_string_lossy().into_owned())
}

#[must_use]
pub fn measure_theme_dir_bytes(path: &Path) -> u64 {
    let mut total: u64 = 0;
    let mut stack = vec![path.to_path_buf()];
    let mut visited: usize = 0;
    while let Some(dir) = stack.pop() {
        if visited >= 256 {
            break;
        }
        visited += 1;
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let entry_path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&entry_path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            } else if meta.is_dir() {
                stack.push(entry_path);
            }
        }
    }
    total
}

#[must_use]
pub fn resolve_store_registry_path(themes_root: &Path) -> Option<PathBuf> {
    let direct = themes_root.join("registry.json");
    if direct.is_file() {
        return Some(direct);
    }
    let repo_fallback = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("themes")
        .join("registry.json");
    if repo_fallback.is_file() {
        return Some(repo_fallback);
    }
    None
}

#[must_use]
pub fn build_store_catalog(
    themes_root: &Path,
    installed_summaries: &[ThemeSummary],
    active_theme_id: &str,
    include_sizes: bool,
) -> Vec<StoreThemeItem> {
    let mut installed_ids: BTreeSet<String> = detect_installed_theme_ids(themes_root);
    let mut summary_map: BTreeMap<&str, &ThemeSummary> = BTreeMap::new();
    for summary in installed_summaries {
        installed_ids.insert(summary.id.as_str().to_owned());
        summary_map.insert(summary.id.as_str(), summary);
    }

    let mut out = Vec::new();
    let mut seen = BTreeSet::new();

    if let Some(reg_path) = resolve_store_registry_path(themes_root)
        && let Ok(registry) = load_theme_registry(&reg_path)
    {
        for entry in registry.themes {
            let id = entry.id;
            if !validate_store_theme_id(&id) {
                continue;
            }
            let summary = summary_map.get(id.as_str()).copied();
            let installed = installed_ids.contains(&id);
            let is_active = id == active_theme_id;
            let installed_bytes = if installed && include_sizes {
                safe_resolve_theme_dir(themes_root, &id)
                    .ok()
                    .map(|p| measure_theme_dir_bytes(&p))
            } else {
                None
            };
            let thumbnail_path = if installed {
                resolve_theme_thumbnail_path(themes_root, &id)
            } else {
                None
            };
            let source = classify_store_source(&entry.author).to_owned();
            seen.insert(id.clone());
            out.push(StoreThemeItem {
                id,
                name: summary.map_or(entry.name, |s| s.name.clone()),
                author: entry.author,
                mode: summary.map_or(entry.mode, |s| mode_label(s.mode).to_owned()),
                seed_hex: entry.seed_hex.clone(),
                primary_color: summary
                    .and_then(|s| s.primary_color.as_ref().map(|c| c.as_str().to_owned()))
                    .or(Some(entry.seed_hex)),
                secondary_color: summary
                    .and_then(|s| s.secondary_color.as_ref().map(|c| c.as_str().to_owned())),
                tertiary_color: summary
                    .and_then(|s| s.tertiary_color.as_ref().map(|c| c.as_str().to_owned())),
                installed,
                is_active,
                removable: installed && !is_active,
                source,
                bundle_bytes: entry.bundle_bytes,
                installed_bytes,
                thumbnail_path,
                has_download_url: entry.download_url.is_some(),
            });
        }
    }

    push_local_only_themes(
        themes_root,
        installed_summaries,
        active_theme_id,
        include_sizes,
        &mut seen,
        &mut out,
    );

    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

fn push_local_only_themes(
    themes_root: &Path,
    installed_summaries: &[ThemeSummary],
    active_theme_id: &str,
    include_sizes: bool,
    seen: &mut BTreeSet<String>,
    out: &mut Vec<StoreThemeItem>,
) {
    for summary in installed_summaries {
        let id = summary.id.as_str();
        if !validate_store_theme_id(id) || !seen.insert(id.to_owned()) {
            continue;
        }
        let is_active = id == active_theme_id;
        let installed_bytes = if include_sizes {
            safe_resolve_theme_dir(themes_root, id)
                .ok()
                .map(|p| measure_theme_dir_bytes(&p))
        } else {
            None
        };
        let seed_hex = summary
            .primary_color
            .as_ref()
            .map_or_else(|| String::from("#64748b"), |c| c.as_str().to_owned());
        out.push(StoreThemeItem {
            id: id.to_owned(),
            name: summary.name.clone(),
            author: String::from("local"),
            mode: mode_label(summary.mode).to_owned(),
            seed_hex: seed_hex.clone(),
            primary_color: Some(seed_hex),
            secondary_color: summary
                .secondary_color
                .as_ref()
                .map(|c| c.as_str().to_owned()),
            tertiary_color: summary
                .tertiary_color
                .as_ref()
                .map(|c| c.as_str().to_owned()),
            installed: true,
            is_active,
            removable: !is_active,
            source: String::from("community"),
            bundle_bytes: None,
            installed_bytes,
            thumbnail_path: resolve_theme_thumbnail_path(themes_root, id),
            has_download_url: false,
        });
    }
}

#[derive(Debug, Clone, Default)]
pub struct StoreQuery<'a> {
    pub page: u32,
    pub page_size: u32,
    pub filter_mode: Option<&'a str>,
    pub filter_installed: Option<&'a str>,
    pub filter_source: Option<&'a str>,
    pub query: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorePage {
    pub items: Vec<StoreThemeItem>,
    pub total_matching: u32,
    pub total_catalog: u32,
    pub installed_count: u32,
    pub page: u32,
    pub page_size: u32,
}

#[must_use]
pub fn filter_and_paginate_store(all: &[StoreThemeItem], q: &StoreQuery<'_>) -> StorePage {
    let total_catalog = all.len() as u32;
    let installed_count = all.iter().filter(|i| i.installed).count() as u32;
    let mode_filter = normalize_filter(q.filter_mode);
    let inst_filter = normalize_filter(q.filter_installed);
    let src_filter = normalize_filter(q.filter_source);
    let text_query = q
        .query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let filtered: Vec<&StoreThemeItem> = all
        .iter()
        .filter(|item| {
            if let Some(m) = mode_filter.as_deref()
                && !item.mode.eq_ignore_ascii_case(m)
            {
                return false;
            }
            if let Some(inst) = inst_filter.as_deref() {
                if inst == "installed" && !item.installed {
                    return false;
                }
                if inst == "available" && item.installed {
                    return false;
                }
            }
            if let Some(src) = src_filter.as_deref()
                && !item.source.eq_ignore_ascii_case(src)
            {
                return false;
            }
            if let Some(ref needle) = text_query {
                let hay_match = item.id.to_ascii_lowercase().contains(needle)
                    || item.name.to_ascii_lowercase().contains(needle)
                    || item.author.to_ascii_lowercase().contains(needle)
                    || item.mode.to_ascii_lowercase().contains(needle);
                if !hay_match {
                    return false;
                }
            }
            true
        })
        .collect();

    let total_matching = filtered.len() as u32;
    let page_size = if q.page_size == 0 {
        STORE_DEFAULT_PAGE_SIZE
    } else {
        q.page_size.min(STORE_MAX_PAGE_SIZE)
    };
    let max_page = if total_matching == 0 {
        0
    } else {
        (total_matching - 1) / page_size
    };
    let page = q.page.min(max_page);
    let start = (page as usize).saturating_mul(page_size as usize);
    let items = filtered
        .into_iter()
        .skip(start)
        .take(page_size as usize)
        .cloned()
        .collect();

    StorePage {
        items,
        total_matching,
        total_catalog,
        installed_count,
        page,
        page_size,
    }
}

fn normalize_filter(raw: Option<&str>) -> Option<String> {
    let val = raw?.trim().to_ascii_lowercase();
    if val.is_empty() || val == "all" {
        None
    } else {
        Some(val)
    }
}

const fn mode_label(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_fake_theme(root: &Path, id: &str) {
        let dir = root.join(id);
        assert!(fs::create_dir_all(&dir).is_ok());
        assert!(fs::write(dir.join("manifest.json"), r#"{"id":"x"}"#).is_ok());
        assert!(fs::write(dir.join("preview.webp"), vec![0u8; 1024]).is_ok());
    }

    #[test]
    fn refuses_deleting_active_theme() {
        let tmp = match tempdir() {
            Ok(t) => t,
            Err(e) => {
                assert!(e.to_string().is_empty());
                return;
            }
        };
        write_fake_theme(tmp.path(), "alpha-theme");
        let err = delete_installed_theme_safe(tmp.path(), "alpha-theme", "alpha-theme");
        assert_eq!(err, Err(StoreDeleteError::ActiveThemeProtected));
        assert!(tmp.path().join("alpha-theme").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_traversal_and_symlink_escape() {
        let tmp = match tempdir() {
            Ok(t) => t,
            Err(e) => {
                assert!(e.to_string().is_empty());
                return;
            }
        };
        let outside = match tempdir() {
            Ok(t) => t,
            Err(e) => {
                assert!(e.to_string().is_empty());
                return;
            }
        };
        write_fake_theme(outside.path(), "victim");
        let link = tmp.path().join("evil-link");
        assert!(std::os::unix::fs::symlink(outside.path().join("victim"), &link).is_ok());

        assert_eq!(
            delete_installed_theme_safe(tmp.path(), "../outside", "active"),
            Err(StoreDeleteError::InvalidThemeId)
        );
        assert_eq!(
            delete_installed_theme_safe(tmp.path(), "a/b", "active"),
            Err(StoreDeleteError::InvalidThemeId)
        );
        assert_eq!(
            delete_installed_theme_safe(tmp.path(), "evil-link", "active"),
            Err(StoreDeleteError::PathEscapeBlocked)
        );
        assert!(outside.path().join("victim").is_dir());
        assert!(resolve_theme_thumbnail_path(tmp.path(), "evil-link").is_none());
    }

    #[test]
    fn deletes_inactive_installed_theme_and_reports_missing() {
        let tmp = match tempdir() {
            Ok(t) => t,
            Err(e) => {
                assert!(e.to_string().is_empty());
                return;
            }
        };
        write_fake_theme(tmp.path(), "keep-me");
        write_fake_theme(tmp.path(), "drop-me");
        assert!(delete_installed_theme_safe(tmp.path(), "drop-me", "keep-me").is_ok());
        assert!(!tmp.path().join("drop-me").exists());
        assert_eq!(
            delete_installed_theme_safe(tmp.path(), "drop-me", "keep-me"),
            Err(StoreDeleteError::NotInstalled)
        );
    }

    #[test]
    fn refuses_deleting_inside_git_dir_or_worktree_file() {
        let (Ok(repo), Ok(wt)) = (tempdir(), tempdir()) else {
            return;
        };
        assert!(fs::create_dir_all(repo.path().join(".git")).is_ok());
        let repo_themes = repo.path().join("themes");
        write_fake_theme(&repo_themes, "active-one");
        write_fake_theme(&repo_themes, "victim-one");
        assert_eq!(
            delete_installed_theme_safe(&repo_themes, "victim-one", "active-one"),
            Err(StoreDeleteError::GitCheckoutProtected)
        );
        assert!(repo_themes.join("victim-one").is_dir());

        assert!(fs::write(wt.path().join(".git"), "gitdir: /somewhere/worktree\n").is_ok());
        let wt_themes = wt.path().join("themes");
        write_fake_theme(&wt_themes, "active-one");
        write_fake_theme(&wt_themes, "victim-one");
        assert_eq!(
            delete_installed_theme_safe(&wt_themes, "victim-one", "active-one"),
            Err(StoreDeleteError::GitCheckoutProtected)
        );
        assert!(wt_themes.join("victim-one").is_dir());
    }

    #[test]
    fn filters_paginates_and_stays_under_ndjson_budget() {
        let sample: Vec<StoreThemeItem> = (0..50)
            .map(|i| StoreThemeItem {
                id: format!("theme-{i:02}"),
                name: format!("Theme {i:02}"),
                author: if i % 2 == 0 {
                    "cesarsoriano-dev".to_owned()
                } else {
                    "community-dev".to_owned()
                },
                mode: if i % 3 == 0 {
                    "light".to_owned()
                } else {
                    "dark".to_owned()
                },
                seed_hex: "#4c9a6e".to_owned(),
                primary_color: Some("#4c9a6e".to_owned()),
                secondary_color: Some("#2d6a4f".to_owned()),
                tertiary_color: Some("#95d5b2".to_owned()),
                installed: i < 30,
                is_active: i == 0,
                removable: i > 0 && i < 30,
                source: if i % 2 == 0 {
                    "official".to_owned()
                } else {
                    "community".to_owned()
                },
                bundle_bytes: Some(12_000_000),
                installed_bytes: if i < 30 { Some(14_000_000) } else { None },
                thumbnail_path: Some(format!("/home/user/themes/theme-{i:02}/preview.webp")),
                has_download_url: i >= 30,
            })
            .collect();

        let page = filter_and_paginate_store(
            &sample,
            &StoreQuery {
                page: 0,
                page_size: 30,
                filter_mode: Some("dark"),
                filter_installed: Some("installed"),
                filter_source: Some("community"),
                query: None,
            },
        );
        assert!(
            page.items
                .iter()
                .all(|it| it.mode == "dark" && it.installed && it.source == "community")
        );

        let full_page = filter_and_paginate_store(
            &sample,
            &StoreQuery {
                page: 0,
                page_size: 99,
                ..StoreQuery::default()
            },
        );
        assert_eq!(full_page.page_size, STORE_MAX_PAGE_SIZE);
        assert_eq!(full_page.items.len(), STORE_MAX_PAGE_SIZE as usize);
        let serialized = serde_json::to_string(&full_page.items).unwrap_or_default();
        assert!(serialized.len() < 60 * 1024, "len={}", serialized.len());
    }
}
