use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app_integrations::build_backup_path;
use crate::migrate::is_path_inside_git_checkout;
use crate::storage::write_atomic;

pub const FLATPAK_REQUIRED_FS_GRANTS: [&str; 4] = [
    "xdg-config/gtk-3.0:ro",
    "xdg-config/gtk-4.0:ro",
    "xdg-data/icons:ro",
    "xdg-data/themes:ro",
];

const FLATPAK_LEGACY_FS_GRANTS: [&str; 2] = ["~/.local/share/icons:ro", "~/.local/share/themes:ro"];

pub const FLATPAK_MANAGED_ENV_KEYS: [&str; 3] = ["GTK_THEME", "XCURSOR_THEME", "ICON_THEME"];

const AETHER_CREATED_MARKER_SUFFIX: &str = ".aether-created";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxTools {
    pub flatpak_available: bool,
    pub snap_available: bool,
}

impl SandboxTools {
    #[must_use]
    pub fn detect_from_path(path_env: &str) -> Self {
        Self {
            flatpak_available: find_binary_in_path("flatpak", path_env),
            snap_available: find_binary_in_path("snap", path_env),
        }
    }

    #[must_use]
    pub fn detect_host() -> Self {
        let path_env = env::var("PATH").unwrap_or_default();
        Self::detect_from_path(&path_env)
    }
}

fn find_binary_in_path(bin: &str, path_env: &str) -> bool {
    for dir in env::split_paths(path_env) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxThemeValues {
    pub gtk_theme: Option<String>,
    pub xcursor_theme: Option<String>,
    pub icon_theme: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlatpakOverrideStatus {
    pub available: bool,
    pub override_path: String,
    pub file_exists: bool,
    pub aether_managed_present: bool,
    pub backup_exists: bool,
    pub missing_grants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapThemeStatus {
    pub available: bool,
    pub guidance_commands: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxThemeReport {
    pub ok: bool,
    pub code: String,
    pub action: String,
    pub dry_run: bool,
    pub flatpak: FlatpakOverrideStatus,
    pub snap: SnapThemeStatus,
    pub wrote_file: bool,
    pub removed_file: bool,
    pub backup_created: Option<String>,
    pub backup_preserved_existing: bool,
    pub planned_content: Option<String>,
}

#[must_use]
pub fn default_flatpak_override_path(data_home: &Path) -> PathBuf {
    data_home.join("flatpak/overrides/global")
}

#[must_use]
pub fn snap_theme_guidance_commands() -> Vec<String> {
    vec![
        "snap connections | grep -E 'gtk-common-themes|icon-themes'".to_owned(),
        "snap connect <app>:gtk-3-themes gtk-common-themes:gtk-3-themes".to_owned(),
        "snap connect <app>:icon-themes gtk-common-themes:icon-themes".to_owned(),
    ]
}

pub fn validate_sandbox_env_value(raw: &str) -> Result<&str, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err("invalid_env_value");
    }
    if trimmed.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                ';' | '=' | '"' | '\'' | '\\' | '$' | '`' | '\n' | '\r' | '\0'
            )
    }) {
        return Err("invalid_env_value");
    }
    Ok(trimmed)
}

#[must_use]
pub fn is_broad_forbidden_flatpak_grant(token: &str) -> bool {
    let base = token.trim().split(':').next().unwrap_or_default();
    matches!(base, "home" | "host" | "host-os" | "host-etc")
}

#[derive(Debug, Default)]
struct IniSection {
    order: Vec<String>,
    entries: BTreeMap<String, String>,
}

impl IniSection {
    fn set(&mut self, key: String, val: String) {
        if !self.entries.contains_key(&key) {
            self.order.push(key.clone());
        }
        self.entries.insert(key, val);
    }

    fn remove(&mut self, key: &str) {
        self.entries.remove(key);
        self.order.retain(|k| k != key);
    }

    fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Default)]
struct IniDocument {
    section_order: Vec<String>,
    sections: BTreeMap<String, IniSection>,
}

impl IniDocument {
    fn parse(raw: &str) -> Self {
        let mut doc = Self::default();
        let mut current_section = String::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 3 {
                let name = trimmed[1..trimmed.len() - 1].trim().to_owned();
                doc.ensure_section(&name);
                current_section = name;
                continue;
            }
            if !current_section.is_empty()
                && let Some((k, v)) = trimmed.split_once('=')
            {
                let key = k.trim().to_owned();
                let val = v.trim().to_owned();
                if let Some(sec) = doc.sections.get_mut(&current_section) {
                    sec.set(key, val);
                }
            }
        }
        doc
    }

    fn ensure_section(&mut self, name: &str) -> &mut IniSection {
        if !self.sections.contains_key(name) {
            self.section_order.push(name.to_owned());
            self.sections.insert(name.to_owned(), IniSection::default());
        }
        self.sections.entry(name.to_owned()).or_default()
    }

    fn render(&self) -> String {
        let mut out = String::new();
        for sec_name in &self.section_order {
            let Some(sec) = self.sections.get(sec_name) else {
                continue;
            };
            if sec.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!("[{sec_name}]\n"));
            for key in &sec.order {
                if let Some(val) = sec.entries.get(key) {
                    out.push_str(&format!("{key}={val}\n"));
                }
            }
        }
        out
    }

    fn is_empty(&self) -> bool {
        self.sections.values().all(IniSection::is_empty)
    }
}

fn parse_semicolon_list(raw: &str) -> Vec<String> {
    raw.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn format_semicolon_list(items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut joined = items.join(";");
    joined.push(';');
    joined
}

pub fn merge_flatpak_override_text(
    existing: &str,
    values: &SandboxThemeValues,
) -> Result<String, &'static str> {
    let gtk = values
        .gtk_theme
        .as_deref()
        .map(validate_sandbox_env_value)
        .transpose()?;
    let cursor = values
        .xcursor_theme
        .as_deref()
        .map(validate_sandbox_env_value)
        .transpose()?;
    let icon = values
        .icon_theme
        .as_deref()
        .map(validate_sandbox_env_value)
        .transpose()?;

    let mut doc = IniDocument::parse(existing);
    let ctx = doc.ensure_section("Context");
    let mut grants = ctx
        .entries
        .get("filesystems")
        .map(|v| parse_semicolon_list(v))
        .unwrap_or_default();
    for grant in FLATPAK_REQUIRED_FS_GRANTS {
        if !is_broad_forbidden_flatpak_grant(grant) && !grants.iter().any(|g| g == grant) {
            grants.push(grant.to_owned());
        }
    }
    ctx.set("filesystems".to_owned(), format_semicolon_list(&grants));

    if gtk.is_some() || cursor.is_some() || icon.is_some() {
        let env_sec = doc.ensure_section("Environment");
        if let Some(v) = gtk {
            env_sec.set("GTK_THEME".to_owned(), v.to_owned());
        }
        if let Some(v) = cursor {
            env_sec.set("XCURSOR_THEME".to_owned(), v.to_owned());
        }
        if let Some(v) = icon {
            env_sec.set("ICON_THEME".to_owned(), v.to_owned());
        }
    }
    Ok(doc.render())
}

#[must_use]
pub fn remove_aether_flatpak_overrides(existing: &str) -> (String, bool) {
    let mut doc = IniDocument::parse(existing);
    if let Some(ctx) = doc.sections.get_mut("Context")
        && let Some(raw_fs) = ctx.entries.get("filesystems").cloned()
    {
        let remaining: Vec<String> = parse_semicolon_list(&raw_fs)
            .into_iter()
            .filter(|g| {
                !FLATPAK_REQUIRED_FS_GRANTS.contains(&g.as_str())
                    && !FLATPAK_LEGACY_FS_GRANTS.contains(&g.as_str())
            })
            .collect();
        if remaining.is_empty() {
            ctx.remove("filesystems");
        } else {
            ctx.set("filesystems".to_owned(), format_semicolon_list(&remaining));
        }
    }
    if let Some(env_sec) = doc.sections.get_mut("Environment") {
        for key in FLATPAK_MANAGED_ENV_KEYS {
            env_sec.remove(key);
        }
    }
    let empty = doc.is_empty();
    (doc.render(), empty)
}

fn created_marker_path(override_path: &Path) -> PathBuf {
    let mut os = override_path.as_os_str().to_os_string();
    os.push(AETHER_CREATED_MARKER_SUFFIX);
    PathBuf::from(os)
}

fn validate_sandbox_override_path(override_path: &Path) -> Result<(), &'static str> {
    if override_path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("unsafe_path");
    }
    if fs::symlink_metadata(override_path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
    {
        return Err("unsafe_path");
    }
    if is_path_inside_git_checkout(override_path) {
        return Err("git_checkout_protected");
    }
    Ok(())
}

fn build_flatpak_status(override_path: &Path, available: bool) -> FlatpakOverrideStatus {
    let file_exists = override_path.is_file();
    let backup_exists = build_backup_path(override_path).exists();
    let content = if file_exists {
        fs::read_to_string(override_path).unwrap_or_default()
    } else {
        String::new()
    };
    let doc = IniDocument::parse(&content);
    let current_grants = doc
        .sections
        .get("Context")
        .and_then(|s| s.entries.get("filesystems"))
        .map(|v| parse_semicolon_list(v))
        .unwrap_or_default();
    let missing_grants: Vec<String> = FLATPAK_REQUIRED_FS_GRANTS
        .iter()
        .filter(|&&req| !current_grants.iter().any(|g| g == req))
        .map(|&s| s.to_owned())
        .collect();
    let aether_managed_present = file_exists && missing_grants.is_empty();
    FlatpakOverrideStatus {
        available,
        override_path: override_path.to_string_lossy().into_owned(),
        file_exists,
        aether_managed_present,
        backup_exists,
        missing_grants,
    }
}

#[must_use]
pub fn inspect_sandbox_themes(override_path: &Path, tools: SandboxTools) -> SandboxThemeReport {
    let flatpak = build_flatpak_status(override_path, tools.flatpak_available);
    let snap = SnapThemeStatus {
        available: tools.snap_available,
        guidance_commands: snap_theme_guidance_commands(),
    };
    SandboxThemeReport {
        ok: true,
        code: "ok".to_owned(),
        action: "status".to_owned(),
        dry_run: true,
        flatpak,
        snap,
        wrote_file: false,
        removed_file: false,
        backup_created: None,
        backup_preserved_existing: false,
        planned_content: None,
    }
}

fn error_sandbox_report(
    action: &str,
    code: &str,
    dry_run: bool,
    override_path: &Path,
    tools: SandboxTools,
) -> SandboxThemeReport {
    SandboxThemeReport {
        ok: false,
        code: code.to_owned(),
        action: action.to_owned(),
        dry_run,
        flatpak: build_flatpak_status(override_path, tools.flatpak_available),
        snap: SnapThemeStatus {
            available: tools.snap_available,
            guidance_commands: snap_theme_guidance_commands(),
        },
        wrote_file: false,
        removed_file: false,
        backup_created: None,
        backup_preserved_existing: false,
        planned_content: None,
    }
}

#[must_use]
pub fn apply_sandbox_themes(
    override_path: &Path,
    values: &SandboxThemeValues,
    tools: SandboxTools,
    dry_run: bool,
) -> SandboxThemeReport {
    if let Err(code) = validate_sandbox_override_path(override_path) {
        return error_sandbox_report("apply", code, dry_run, override_path, tools);
    }
    let existing = if override_path.is_file() {
        fs::read_to_string(override_path).unwrap_or_default()
    } else {
        String::new()
    };
    let merged = match merge_flatpak_override_text(&existing, values) {
        Ok(text) => text,
        Err(code) => return error_sandbox_report("apply", code, dry_run, override_path, tools),
    };

    if dry_run {
        return SandboxThemeReport {
            ok: true,
            code: "dry_run_ready".to_owned(),
            action: "apply".to_owned(),
            dry_run: true,
            flatpak: build_flatpak_status(override_path, tools.flatpak_available),
            snap: SnapThemeStatus {
                available: tools.snap_available,
                guidance_commands: snap_theme_guidance_commands(),
            },
            wrote_file: false,
            removed_file: false,
            backup_created: None,
            backup_preserved_existing: false,
            planned_content: Some(merged),
        };
    }

    if !tools.flatpak_available {
        return error_sandbox_report("apply", "missing_dependency", false, override_path, tools);
    }

    let mut backup_created = None;
    let mut backup_preserved_existing = false;
    let existed_before = override_path.exists();
    if existed_before {
        let bak = build_backup_path(override_path);
        if bak.exists() {
            backup_preserved_existing = true;
        } else if fs::copy(override_path, &bak).is_ok() {
            backup_created = Some(bak.to_string_lossy().into_owned());
        } else {
            return error_sandbox_report("apply", "backup_failed", false, override_path, tools);
        }
    }

    if write_atomic(override_path, merged.as_bytes()).is_err() {
        return error_sandbox_report("apply", "write_failed", false, override_path, tools);
    }
    if !existed_before {
        let marker = created_marker_path(override_path);
        let _ = write_atomic(&marker, b"aether-created\n");
    }

    SandboxThemeReport {
        ok: true,
        code: "ok".to_owned(),
        action: "apply".to_owned(),
        dry_run: false,
        flatpak: build_flatpak_status(override_path, tools.flatpak_available),
        snap: SnapThemeStatus {
            available: tools.snap_available,
            guidance_commands: snap_theme_guidance_commands(),
        },
        wrote_file: true,
        removed_file: false,
        backup_created,
        backup_preserved_existing,
        planned_content: Some(merged),
    }
}

#[must_use]
pub fn rollback_sandbox_themes(
    override_path: &Path,
    tools: SandboxTools,
    dry_run: bool,
) -> SandboxThemeReport {
    if let Err(code) = validate_sandbox_override_path(override_path) {
        return error_sandbox_report("rollback", code, dry_run, override_path, tools);
    }
    if !override_path.is_file() {
        return SandboxThemeReport {
            ok: true,
            code: if dry_run { "dry_run_ready" } else { "ok" }.to_owned(),
            action: "rollback".to_owned(),
            dry_run,
            flatpak: build_flatpak_status(override_path, tools.flatpak_available),
            snap: SnapThemeStatus {
                available: tools.snap_available,
                guidance_commands: snap_theme_guidance_commands(),
            },
            wrote_file: false,
            removed_file: false,
            backup_created: None,
            backup_preserved_existing: false,
            planned_content: Some(String::new()),
        };
    }

    let existing = fs::read_to_string(override_path).unwrap_or_default();
    let (cleaned, is_empty) = remove_aether_flatpak_overrides(&existing);
    let marker = created_marker_path(override_path);
    let should_remove_file = is_empty && marker.exists();

    if dry_run {
        return SandboxThemeReport {
            ok: true,
            code: "dry_run_ready".to_owned(),
            action: "rollback".to_owned(),
            dry_run: true,
            flatpak: build_flatpak_status(override_path, tools.flatpak_available),
            snap: SnapThemeStatus {
                available: tools.snap_available,
                guidance_commands: snap_theme_guidance_commands(),
            },
            wrote_file: false,
            removed_file: should_remove_file,
            backup_created: None,
            backup_preserved_existing: false,
            planned_content: Some(cleaned),
        };
    }

    let (wrote_file, removed_file) = if should_remove_file {
        let _ = fs::remove_file(override_path);
        let _ = fs::remove_file(&marker);
        (false, true)
    } else {
        if write_atomic(override_path, cleaned.as_bytes()).is_err() {
            return error_sandbox_report("rollback", "write_failed", false, override_path, tools);
        }
        (true, false)
    };

    SandboxThemeReport {
        ok: true,
        code: "ok".to_owned(),
        action: "rollback".to_owned(),
        dry_run: false,
        flatpak: build_flatpak_status(override_path, tools.flatpak_available),
        snap: SnapThemeStatus {
            available: tools.snap_available,
            guidance_commands: snap_theme_guidance_commands(),
        },
        wrote_file,
        removed_file,
        backup_created: None,
        backup_preserved_existing: false,
        planned_content: Some(cleaned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn both_present() -> SandboxTools {
        SandboxTools {
            flatpak_available: true,
            snap_available: true,
        }
    }

    fn none_present() -> SandboxTools {
        SandboxTools {
            flatpak_available: false,
            snap_available: false,
        }
    }

    #[test]
    fn preserves_unrelated_sections_is_idempotent_and_forbids_broad_grants() {
        let initial = "[Context]\nshared=network;ipc;\nfilesystems=xdg-download:ro;\n\n[Session Bus Policy]\norg.freedesktop.Notifications=talk\n\n[Environment]\nCUSTOM_VAR=keep_me\n";
        let values = SandboxThemeValues {
            gtk_theme: Some("Aether-Dark".to_owned()),
            xcursor_theme: Some("Bibata-Modern-Ice".to_owned()),
            icon_theme: Some("aether-pixel-lofi".to_owned()),
        };

        let merged1 = merge_flatpak_override_text(initial, &values).unwrap_or_default();
        let merged2 = merge_flatpak_override_text(&merged1, &values).unwrap_or_default();
        assert_eq!(merged1, merged2);
        assert!(merged1.contains("[Session Bus Policy]\norg.freedesktop.Notifications=talk"));
        assert!(merged1.contains("shared=network;ipc;"));
        assert!(merged1.contains("xdg-download:ro"));
        assert!(merged1.contains("xdg-config/gtk-3.0:ro"));
        assert!(merged1.contains("xdg-config/gtk-4.0:ro"));
        assert!(merged1.contains("CUSTOM_VAR=keep_me"));
        assert!(merged1.contains("GTK_THEME=Aether-Dark"));
        for grant in FLATPAK_REQUIRED_FS_GRANTS {
            assert!(!is_broad_forbidden_flatpak_grant(grant));
        }
        assert!(is_broad_forbidden_flatpak_grant("home"));
        assert!(is_broad_forbidden_flatpak_grant("host:ro"));
    }

    #[test]
    fn rejects_newline_and_semicolon_injection_in_theme_values() {
        let bad_nl = SandboxThemeValues {
            gtk_theme: Some("ok\n[Context]\nfilesystems=host".to_owned()),
            ..SandboxThemeValues::default()
        };
        assert!(merge_flatpak_override_text("", &bad_nl).is_err());

        let bad_semi = SandboxThemeValues {
            xcursor_theme: Some("cursor;evil".to_owned()),
            ..SandboxThemeValues::default()
        };
        assert!(merge_flatpak_override_text("", &bad_semi).is_err());
    }

    #[test]
    fn preserves_first_write_bak_and_rolls_back_without_wiping_manual_edits() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let path = default_flatpak_override_path(tmp.path());
        assert!(fs::create_dir_all(path.parent().unwrap_or(tmp.path())).is_ok());
        assert!(fs::write(&path, "[Context]\nfilesystems=xdg-music:ro;\n").is_ok());

        let vals = SandboxThemeValues {
            gtk_theme: Some("Aether".to_owned()),
            ..SandboxThemeValues::default()
        };
        let r1 = apply_sandbox_themes(&path, &vals, both_present(), false);
        assert!(r1.ok && r1.wrote_file && r1.backup_created.is_some());
        let bak = build_backup_path(&path);
        assert_eq!(
            fs::read_to_string(&bak).unwrap_or_default(),
            "[Context]\nfilesystems=xdg-music:ro;\n"
        );

        let r2 = apply_sandbox_themes(&path, &vals, both_present(), false);
        assert!(r2.ok && r2.backup_preserved_existing && r2.backup_created.is_none());

        let mut updated = fs::read_to_string(&path).unwrap_or_default();
        updated.push_str("\n[Environment]\nUSER_LATER_VAR=stay\n");
        assert!(fs::write(&path, updated).is_ok());

        let rb = rollback_sandbox_themes(&path, both_present(), false);
        assert!(rb.ok && !rb.removed_file);
        let after = fs::read_to_string(&path).unwrap_or_default();
        assert!(after.contains("xdg-music:ro"));
        assert!(after.contains("USER_LATER_VAR=stay"));
        assert!(!after.contains("xdg-config/gtk-3.0:ro"));
        assert!(!after.contains("GTK_THEME="));
    }

    #[test]
    fn newly_created_override_is_removed_cleanly_on_rollback() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let path = default_flatpak_override_path(tmp.path());
        let vals = SandboxThemeValues {
            gtk_theme: Some("Aether".to_owned()),
            ..SandboxThemeValues::default()
        };
        let applied = apply_sandbox_themes(&path, &vals, both_present(), false);
        assert!(applied.ok && path.is_file());

        let rb = rollback_sandbox_themes(&path, both_present(), false);
        assert!(rb.ok && rb.removed_file);
        assert!(!path.exists());
    }

    #[test]
    fn fails_closed_on_missing_dependency_symlink_and_git_checkout() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let path = default_flatpak_override_path(tmp.path());
        let vals = SandboxThemeValues::default();

        let missing = apply_sandbox_themes(&path, &vals, none_present(), false);
        assert!(!missing.ok);
        assert_eq!(missing.code, "missing_dependency");
        assert!(!path.exists());

        let dry = apply_sandbox_themes(&path, &vals, none_present(), true);
        assert!(dry.ok && dry.code == "dry_run_ready" && !path.exists());

        let repo = tmp.path().join("repo");
        assert!(fs::create_dir_all(repo.join(".git")).is_ok());
        let git_target = repo.join("flatpak/overrides/global");
        let blocked = apply_sandbox_themes(&git_target, &vals, both_present(), false);
        assert!(!blocked.ok && blocked.code == "git_checkout_protected");

        let real = tmp.path().join("real_file");
        assert!(fs::write(&real, "").is_ok());
        let sym = tmp.path().join("sym_global");
        assert!(std::os::unix::fs::symlink(&real, &sym).is_ok());
        let sym_res = apply_sandbox_themes(&sym, &vals, both_present(), false);
        assert!(!sym_res.ok && sym_res.code == "unsafe_path");
    }

    #[test]
    fn applies_xdg_data_grants_and_rolls_back_both_new_and_legacy_grants() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let path = default_flatpak_override_path(tmp.path());
        assert!(fs::create_dir_all(path.parent().unwrap_or(tmp.path())).is_ok());
        assert!(
            fs::write(
                &path,
                "[Context]\nfilesystems=xdg-music:ro;~/.local/share/icons:ro;~/.local/share/themes:ro;\n",
            )
            .is_ok()
        );

        let vals = SandboxThemeValues {
            icon_theme: Some("aether-pixel-lofi".to_owned()),
            ..SandboxThemeValues::default()
        };
        let applied = apply_sandbox_themes(&path, &vals, both_present(), false);
        assert!(applied.ok && applied.wrote_file);
        let merged = fs::read_to_string(&path).unwrap_or_default();
        assert!(merged.contains("xdg-data/icons:ro"));
        assert!(merged.contains("xdg-data/themes:ro"));

        let rb = rollback_sandbox_themes(&path, both_present(), false);
        assert!(rb.ok && !rb.removed_file);
        let after = fs::read_to_string(&path).unwrap_or_default();
        assert!(after.contains("xdg-music:ro"));
        assert!(!after.contains("xdg-data/icons:ro"));
        assert!(!after.contains("xdg-data/themes:ro"));
        assert!(!after.contains("~/.local/share/icons:ro"));
        assert!(!after.contains("~/.local/share/themes:ro"));
    }
}
