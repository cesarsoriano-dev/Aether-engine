use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app_integrations::build_backup_path;
use crate::storage::write_atomic;

pub const MIGRATE_MAX_INPUT_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrateSource {
    Hyprland,
    Sway,
    I3,
}

impl MigrateSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hyprland => "hyprland",
            Self::Sway => "sway",
            Self::I3 => "i3",
        }
    }
}

#[must_use]
pub fn parse_migrate_source(raw: &str) -> Option<MigrateSource> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "hyprland" | "hypr" => Some(MigrateSource::Hyprland),
        "sway" | "swayfx" => Some(MigrateSource::Sway),
        "i3" | "i3wm" => Some(MigrateSource::I3),
        _ => None,
    }
}

#[must_use]
pub fn detect_migrate_source_from_path(path: &Path) -> Option<MigrateSource> {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if lower.contains("hyprland") || lower.contains("/hypr/") {
        return Some(MigrateSource::Hyprland);
    }
    if lower.contains("/sway/") || lower.ends_with("sway.conf") {
        return Some(MigrateSource::Sway);
    }
    if lower.contains("/i3/") || lower.ends_with("i3.conf") {
        return Some(MigrateSource::I3);
    }
    None
}

#[must_use]
pub fn detect_default_migrate_input(config_home: &Path, source: MigrateSource) -> PathBuf {
    match source {
        MigrateSource::Hyprland => {
            let conf = config_home.join("hypr/hyprland.conf");
            if conf.exists() {
                return conf;
            }
            let lua = config_home.join("hypr/hyprland.lua");
            if lua.exists() {
                return lua;
            }
            conf
        }
        MigrateSource::Sway => config_home.join("sway/config"),
        MigrateSource::I3 => config_home.join("i3/config"),
    }
}

pub fn resolve_migrate_dry_run(dry_run: bool, apply: bool) -> Result<bool, &'static str> {
    if dry_run && apply {
        return Err("contradictory_flags");
    }
    Ok(!apply)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigratedEntryKind {
    Keybind,
    Autostart,
    Env,
    Monitor,
    Geometry,
    Workspace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigratedEntry {
    pub line_number: usize,
    pub kind: MigratedEntryKind,
    pub key: String,
    pub value: String,
    pub redacted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnmappedLine {
    pub line_number: usize,
    pub raw: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrateGeometrySummary {
    pub gaps_in: Option<i32>,
    pub gaps_out: Option<i32>,
    pub border_size: Option<i32>,
    pub rounding: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrateReport {
    pub ok: bool,
    pub code: String,
    pub source: MigrateSource,
    pub input_path: String,
    pub output_path: String,
    pub dry_run: bool,
    pub wrote_output: bool,
    pub backup_created: Option<String>,
    pub backup_preserved_existing: bool,
    pub entries: Vec<MigratedEntry>,
    pub geometry: MigrateGeometrySummary,
    pub unmapped_lines: Vec<UnmappedLine>,
    pub warnings: Vec<String>,
    pub rendered_snippet: String,
}

fn has_parent_traversal(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

fn is_symlink_path(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

fn canonicalize_deepest_existing_ancestor(abs: &Path) -> PathBuf {
    let mut tail = Vec::new();
    let mut cur = abs;
    while !cur.exists() {
        let Some(name) = cur.file_name() else {
            return abs.to_path_buf();
        };
        tail.push(name.to_os_string());
        let Some(parent) = cur.parent() else {
            return abs.to_path_buf();
        };
        cur = parent;
    }
    let mut resolved = cur.canonicalize().unwrap_or_else(|_| cur.to_path_buf());
    for seg in tail.into_iter().rev() {
        resolved.push(seg);
    }
    resolved
}

#[must_use]
pub fn is_path_inside_git_checkout(path: &Path) -> bool {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };
    let resolved = canonicalize_deepest_existing_ancestor(&abs);
    let mut cur: Option<&Path> = Some(resolved.as_path());
    for _ in 0..16 {
        let Some(dir) = cur else {
            break;
        };
        if dir.as_os_str().is_empty() {
            break;
        }
        let git_entry = dir.join(".git");
        if let Ok(meta) = fs::symlink_metadata(&git_entry)
            && (meta.is_dir() || meta.is_file())
        {
            return true;
        }
        cur = dir.parent();
    }
    false
}

fn is_sensitive_env_key(key: &str) -> bool {
    let upper = key.trim().to_ascii_uppercase();
    [
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "API_KEY",
        "PRIVATE_KEY",
        "CREDENTIAL",
        "AUTH",
    ]
    .iter()
    .any(|needle| upper.contains(needle))
}

fn sanitize_env_value(raw: &str) -> (String, String, bool) {
    let parts: Vec<&str> = raw.splitn(2, ',').collect();
    if parts.len() == 2 {
        let k = parts[0].trim();
        let v = parts[1].trim();
        if is_sensitive_env_key(k) {
            return (k.to_owned(), "<redacted>".to_owned(), true);
        }
        return (k.to_owned(), v.to_owned(), false);
    }
    let eq_parts: Vec<&str> = raw.splitn(2, '=').collect();
    if eq_parts.len() == 2 {
        let k = eq_parts[0].trim();
        let v = eq_parts[1].trim();
        if is_sensitive_env_key(k) {
            return (k.to_owned(), "<redacted>".to_owned(), true);
        }
        return (k.to_owned(), v.to_owned(), false);
    }
    (raw.trim().to_owned(), String::new(), false)
}

fn push_entry(
    entries: &mut Vec<MigratedEntry>,
    line_number: usize,
    kind: MigratedEntryKind,
    key: String,
    value: String,
    redacted: bool,
) {
    entries.push(MigratedEntry {
        line_number,
        kind,
        key,
        value,
        redacted,
    });
}

fn try_parse_hyprland_geometry(
    line_number: usize,
    section: &str,
    key: &str,
    val: &str,
    entries: &mut Vec<MigratedEntry>,
    geometry: &mut MigrateGeometrySummary,
) -> bool {
    let in_general = section.is_empty() || section == "general";
    let in_decor = section.is_empty() || section == "decoration";
    match key {
        "gaps_in" | "general:gaps_in" if in_general => {
            geometry.gaps_in = val.parse::<i32>().ok().or(geometry.gaps_in);
            push_entry(
                entries,
                line_number,
                MigratedEntryKind::Geometry,
                "gaps_in".to_owned(),
                val.to_owned(),
                false,
            );
            true
        }
        "gaps_out" | "general:gaps_out" if in_general => {
            geometry.gaps_out = val.parse::<i32>().ok().or(geometry.gaps_out);
            push_entry(
                entries,
                line_number,
                MigratedEntryKind::Geometry,
                "gaps_out".to_owned(),
                val.to_owned(),
                false,
            );
            true
        }
        "border_size" | "general:border_size" if in_general => {
            geometry.border_size = val.parse::<i32>().ok().or(geometry.border_size);
            push_entry(
                entries,
                line_number,
                MigratedEntryKind::Geometry,
                "border_size".to_owned(),
                val.to_owned(),
                false,
            );
            true
        }
        "rounding" | "decoration:rounding" if in_decor => {
            geometry.rounding = val.parse::<i32>().ok().or(geometry.rounding);
            push_entry(
                entries,
                line_number,
                MigratedEntryKind::Geometry,
                "rounding".to_owned(),
                val.to_owned(),
                false,
            );
            true
        }
        _ => false,
    }
}

fn parse_hyprland_line(
    line_number: usize,
    trimmed: &str,
    section: &mut String,
    entries: &mut Vec<MigratedEntry>,
    geometry: &mut MigrateGeometrySummary,
    unmapped: &mut Vec<UnmappedLine>,
    warnings: &mut Vec<String>,
) {
    if trimmed.ends_with('{') {
        let head = trimmed.trim_end_matches('{').trim();
        if !head.is_empty() {
            *section = head.to_ascii_lowercase();
        }
        return;
    }
    if trimmed == "}" {
        section.clear();
        return;
    }
    let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
        unmapped.push(UnmappedLine {
            line_number,
            raw: trimmed.to_owned(),
        });
        return;
    };
    let key = raw_key.trim().to_ascii_lowercase();
    let val = raw_val.trim();
    if try_parse_hyprland_geometry(line_number, section, &key, val, entries, geometry) {
        return;
    }
    match key.as_str() {
        "bind" | "bindm" | "binde" | "bindl" | "bindel" | "bindr" => {
            push_entry(
                entries,
                line_number,
                MigratedEntryKind::Keybind,
                key,
                val.to_owned(),
                false,
            );
        }
        "exec-once" | "exec" => {
            push_entry(
                entries,
                line_number,
                MigratedEntryKind::Autostart,
                key,
                val.to_owned(),
                false,
            );
        }
        "env" => {
            let (env_k, env_v, redacted) = sanitize_env_value(val);
            if redacted {
                warnings.push(format!("sensitive_env_redacted:{env_k}"));
            }
            push_entry(
                entries,
                line_number,
                MigratedEntryKind::Env,
                env_k,
                env_v,
                redacted,
            );
        }
        "monitor" => {
            push_entry(
                entries,
                line_number,
                MigratedEntryKind::Monitor,
                key,
                val.to_owned(),
                false,
            );
        }
        _ => unmapped.push(UnmappedLine {
            line_number,
            raw: trimmed.to_owned(),
        }),
    }
}

fn parse_sway_i3_line(
    line_number: usize,
    trimmed: &str,
    entries: &mut Vec<MigratedEntry>,
    geometry: &mut MigrateGeometrySummary,
    unmapped: &mut Vec<UnmappedLine>,
) {
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let head = parts.next().unwrap_or_default().to_ascii_lowercase();
    let rest = parts.next().unwrap_or_default().trim();
    match head.as_str() {
        "bindsym" => {
            entries.push(MigratedEntry {
                line_number,
                kind: MigratedEntryKind::Keybind,
                key: "bindsym".to_owned(),
                value: rest.to_owned(),
                redacted: false,
            });
        }
        "exec" | "exec_always" => {
            entries.push(MigratedEntry {
                line_number,
                kind: MigratedEntryKind::Autostart,
                key: head,
                value: rest.to_owned(),
                redacted: false,
            });
        }
        "gaps" => {
            let mut sub = rest.split_whitespace();
            let scope = sub.next().unwrap_or_default().to_ascii_lowercase();
            let val_str = sub.next().unwrap_or_default();
            if scope == "inner" {
                if let Ok(n) = val_str.parse::<i32>() {
                    geometry.gaps_in = Some(n);
                }
                entries.push(MigratedEntry {
                    line_number,
                    kind: MigratedEntryKind::Geometry,
                    key: "gaps_in".to_owned(),
                    value: val_str.to_owned(),
                    redacted: false,
                });
            } else if scope == "outer" {
                if let Ok(n) = val_str.parse::<i32>() {
                    geometry.gaps_out = Some(n);
                }
                entries.push(MigratedEntry {
                    line_number,
                    kind: MigratedEntryKind::Geometry,
                    key: "gaps_out".to_owned(),
                    value: val_str.to_owned(),
                    redacted: false,
                });
            } else {
                unmapped.push(UnmappedLine {
                    line_number,
                    raw: trimmed.to_owned(),
                });
            }
        }
        "default_border" => {
            let border_px = rest
                .split_whitespace()
                .last()
                .and_then(|tok| tok.parse::<i32>().ok());
            if let Some(px) = border_px {
                geometry.border_size = Some(px);
            }
            entries.push(MigratedEntry {
                line_number,
                kind: MigratedEntryKind::Geometry,
                key: "border_size".to_owned(),
                value: rest.to_owned(),
                redacted: false,
            });
        }
        "output" => {
            entries.push(MigratedEntry {
                line_number,
                kind: MigratedEntryKind::Monitor,
                key: "output".to_owned(),
                value: rest.to_owned(),
                redacted: false,
            });
        }
        "workspace" => {
            entries.push(MigratedEntry {
                line_number,
                kind: MigratedEntryKind::Workspace,
                key: "workspace".to_owned(),
                value: rest.to_owned(),
                redacted: false,
            });
        }
        _ => {
            unmapped.push(UnmappedLine {
                line_number,
                raw: trimmed.to_owned(),
            });
        }
    }
}

fn render_migrated_snippet(
    source: MigrateSource,
    geometry: &MigrateGeometrySummary,
    entries: &[MigratedEntry],
    unmapped_count: usize,
) -> String {
    let mut out = String::new();
    out.push_str("[aether_migration]\n");
    out.push_str(&format!("source = \"{}\"\n", source.as_str()));
    out.push_str(&format!("mapped_entries = {}\n", entries.len()));
    out.push_str(&format!("unmapped_lines = {unmapped_count}\n\n"));

    out.push_str("[geometry]\n");
    if let Some(v) = geometry.gaps_in {
        out.push_str(&format!("gaps_in = {v}\n"));
    }
    if let Some(v) = geometry.gaps_out {
        out.push_str(&format!("gaps_out = {v}\n"));
    }
    if let Some(v) = geometry.border_size {
        out.push_str(&format!("border_size = {v}\n"));
    }
    if let Some(v) = geometry.rounding {
        out.push_str(&format!("rounding = {v}\n"));
    }
    out.push('\n');

    for entry in entries {
        if entry.kind == MigratedEntryKind::Geometry {
            continue;
        }
        let tag = match entry.kind {
            MigratedEntryKind::Keybind => "keybind",
            MigratedEntryKind::Autostart => "autostart",
            MigratedEntryKind::Env => "env",
            MigratedEntryKind::Monitor => "monitor",
            MigratedEntryKind::Workspace => "workspace",
            MigratedEntryKind::Geometry => "geometry",
        };
        out.push_str(&format!("{tag} = {} => {}\n", entry.key, entry.value));
    }
    out
}

#[must_use]
pub fn parse_config_text(
    source: MigrateSource,
    content: &str,
) -> (
    Vec<MigratedEntry>,
    MigrateGeometrySummary,
    Vec<UnmappedLine>,
    Vec<String>,
    String,
) {
    let mut entries = Vec::new();
    let mut geometry = MigrateGeometrySummary::default();
    let mut unmapped = Vec::new();
    let mut warnings = Vec::new();
    let mut section = String::new();

    for (idx, raw_line) in content.lines().enumerate() {
        let line_number = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        match source {
            MigrateSource::Hyprland => parse_hyprland_line(
                line_number,
                trimmed,
                &mut section,
                &mut entries,
                &mut geometry,
                &mut unmapped,
                &mut warnings,
            ),
            MigrateSource::Sway | MigrateSource::I3 => {
                parse_sway_i3_line(
                    line_number,
                    trimmed,
                    &mut entries,
                    &mut geometry,
                    &mut unmapped,
                );
            }
        }
    }
    let snippet = render_migrated_snippet(source, &geometry, &entries, unmapped.len());
    (entries, geometry, unmapped, warnings, snippet)
}

fn error_report(
    source: MigrateSource,
    input_path: &Path,
    output_path: &Path,
    dry_run: bool,
    code: &str,
    warning: Option<String>,
) -> MigrateReport {
    MigrateReport {
        ok: false,
        code: code.to_owned(),
        source,
        input_path: input_path.to_string_lossy().into_owned(),
        output_path: output_path.to_string_lossy().into_owned(),
        dry_run,
        wrote_output: false,
        backup_created: None,
        backup_preserved_existing: false,
        entries: Vec::new(),
        geometry: MigrateGeometrySummary::default(),
        unmapped_lines: Vec::new(),
        warnings: warning.into_iter().collect(),
        rendered_snippet: String::new(),
    }
}

fn write_migrated_with_backup(
    output_path: &Path,
    rendered_snippet: &str,
) -> Result<(Option<String>, bool), &'static str> {
    if is_path_inside_git_checkout(output_path) {
        return Err("git_checkout_protected");
    }
    let mut backup_created = None;
    let mut backup_preserved_existing = false;
    if output_path.exists() {
        let backup_path = build_backup_path(output_path);
        if backup_path.exists() {
            backup_preserved_existing = true;
        } else if fs::copy(output_path, &backup_path).is_ok() {
            backup_created = Some(backup_path.to_string_lossy().into_owned());
        } else {
            return Err("backup_failed");
        }
    }
    write_atomic(output_path, rendered_snippet.as_bytes()).map_err(|_| "write_failed")?;
    Ok((backup_created, backup_preserved_existing))
}

fn read_validated_input(
    source: MigrateSource,
    input_path: &Path,
    output_path: &Path,
) -> Result<String, (&'static str, Option<String>)> {
    if has_parent_traversal(input_path)
        || has_parent_traversal(output_path)
        || is_symlink_path(input_path)
        || is_symlink_path(output_path)
    {
        return Err(("unsafe_path", None));
    }
    if source == MigrateSource::Hyprland
        && input_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lua"))
    {
        return Err((
            "unsupported_lua_manual_review",
            Some("hyprland_lua_detected_manual_review_required".to_owned()),
        ));
    }
    let meta = fs::metadata(input_path).map_err(|_| ("input_not_found", None))?;
    if !meta.is_file() || meta.len() as usize > MIGRATE_MAX_INPUT_BYTES {
        return Err(("input_too_large_or_invalid", None));
    }
    fs::read_to_string(input_path).map_err(|_| ("input_read_failed", None))
}

#[must_use]
pub fn execute_dotfile_migration(
    source: MigrateSource,
    input_path: &Path,
    output_path: &Path,
    dry_run: bool,
) -> MigrateReport {
    let content = match read_validated_input(source, input_path, output_path) {
        Ok(c) => c,
        Err((code, warn)) => {
            return error_report(source, input_path, output_path, dry_run, code, warn);
        }
    };

    let (entries, geometry, unmapped_lines, warnings, rendered_snippet) =
        parse_config_text(source, &content);

    let (code, wrote_output, backup_created, backup_preserved_existing) = if dry_run {
        ("dry_run_ready", false, None, false)
    } else {
        match write_migrated_with_backup(output_path, &rendered_snippet) {
            Ok((bak, preserved)) => ("ok", true, bak, preserved),
            Err(err_code) => {
                return error_report(source, input_path, output_path, false, err_code, None);
            }
        }
    };

    MigrateReport {
        ok: true,
        code: code.to_owned(),
        source,
        input_path: input_path.to_string_lossy().into_owned(),
        output_path: output_path.to_string_lossy().into_owned(),
        dry_run,
        wrote_output,
        backup_created,
        backup_preserved_existing,
        entries,
        geometry,
        unmapped_lines,
        warnings,
        rendered_snippet,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_hyprland_conf_with_geometry_env_redaction_and_unmapped_lines() {
        let sample = r#"
general {
    gaps_in = 6
    gaps_out = 12
    border_size = 2
}
decoration {
    rounding = 14
}
env = XCURSOR_SIZE,24
env = GITHUB_API_KEY,super-secret-value
exec-once = waybar
bind = SUPER, Return, exec, kitty
monitor = eDP-1,1920x1080@60,0x0,1
misc_custom_directive = keep_in_unmapped
"#;
        let (entries, geom, unmapped, warnings, snippet) =
            parse_config_text(MigrateSource::Hyprland, sample);
        assert_eq!(geom.gaps_in, Some(6));
        assert_eq!(geom.gaps_out, Some(12));
        assert_eq!(geom.border_size, Some(2));
        assert_eq!(geom.rounding, Some(14));
        assert!(entries.iter().any(|e| e.kind == MigratedEntryKind::Keybind));
        assert!(entries.iter().any(|e| e.kind == MigratedEntryKind::Monitor));
        assert!(
            entries
                .iter()
                .any(|e| e.kind == MigratedEntryKind::Env && e.redacted)
        );
        assert!(!snippet.contains("super-secret-value"));
        assert!(snippet.contains("<redacted>"));
        assert!(warnings.iter().any(|w| w.contains("GITHUB_API_KEY")));
        assert_eq!(unmapped.len(), 1);
        assert!(unmapped[0].raw.contains("misc_custom_directive"));
    }

    #[test]
    fn detects_hyprland_lua_cleanly_without_mutation() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let lua_path = tmp.path().join("hyprland.lua");
        let out_path = tmp.path().join("migrated.conf");
        assert!(fs::write(&lua_path, "hl.config({})\n").is_ok());
        let report = execute_dotfile_migration(MigrateSource::Hyprland, &lua_path, &out_path, true);
        assert!(!report.ok);
        assert_eq!(report.code, "unsupported_lua_manual_review");
        assert!(!out_path.exists());
    }

    #[test]
    fn parses_sway_and_i3_configs_and_preserves_unmapped_lines() {
        let sway_cfg = r#"
set $mod Mod4
gaps inner 8
gaps outer 16
default_border pixel 2
bindsym $mod+Return exec foot
exec_always mako
output eDP-1 scale 1
workspace 1 output eDP-1
bar {
"#;
        let (entries, geom, unmapped, _, _) = parse_config_text(MigrateSource::Sway, sway_cfg);
        assert_eq!(geom.gaps_in, Some(8));
        assert_eq!(geom.gaps_out, Some(16));
        assert_eq!(geom.border_size, Some(2));
        assert_eq!(entries.len(), 7);
        assert_eq!(unmapped.len(), 2);

        let (i3_entries, _, _, _, _) = parse_config_text(MigrateSource::I3, sway_cfg);
        assert_eq!(i3_entries.len(), 7);
    }

    #[test]
    fn apply_writes_atomically_and_preserves_first_aether_bak() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let input = tmp.path().join("hyprland.conf");
        let output = tmp.path().join("migrated.conf");
        assert!(fs::write(&input, "bind = SUPER, Q, killactive\n").is_ok());
        assert!(fs::write(&output, "ORIGINAL_CONTENT").is_ok());

        let first = execute_dotfile_migration(MigrateSource::Hyprland, &input, &output, false);
        assert!(first.ok);
        assert_eq!(first.code, "ok");
        assert!(first.wrote_output);
        assert!(first.backup_created.is_some());
        assert!(!first.backup_preserved_existing);
        let bak_path = build_backup_path(&output);
        assert_eq!(
            fs::read_to_string(&bak_path).unwrap_or_default(),
            "ORIGINAL_CONTENT"
        );

        let second = execute_dotfile_migration(MigrateSource::Hyprland, &input, &output, false);
        assert!(second.ok);
        assert!(second.backup_created.is_none());
        assert!(second.backup_preserved_existing);
        assert_eq!(
            fs::read_to_string(&bak_path).unwrap_or_default(),
            "ORIGINAL_CONTENT"
        );
    }

    #[test]
    fn rejects_traversal_symlink_and_git_checkout_output() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let input = tmp.path().join("sway.conf");
        assert!(fs::write(&input, "gaps inner 4\n").is_ok());

        let traversal = execute_dotfile_migration(
            MigrateSource::Sway,
            &input,
            Path::new("../escape.conf"),
            true,
        );
        assert!(!traversal.ok);
        assert_eq!(traversal.code, "unsafe_path");

        let link = tmp.path().join("link.conf");
        assert!(std::os::unix::fs::symlink(&input, &link).is_ok());
        let sym = execute_dotfile_migration(
            MigrateSource::Sway,
            &link,
            &tmp.path().join("out.conf"),
            true,
        );
        assert!(!sym.ok);
        assert_eq!(sym.code, "unsafe_path");

        let repo = tmp.path().join("repo");
        assert!(fs::create_dir_all(repo.join(".git")).is_ok());
        let git_out = repo.join("migrated.conf");
        let blocked = execute_dotfile_migration(MigrateSource::Sway, &input, &git_out, false);
        assert!(!blocked.ok);
        assert_eq!(blocked.code, "git_checkout_protected");
        assert!(!git_out.exists());
    }

    #[test]
    fn rejects_contradictory_dry_run_and_apply_flags() {
        assert_eq!(resolve_migrate_dry_run(false, false), Ok(true));
        assert_eq!(resolve_migrate_dry_run(true, false), Ok(true));
        assert_eq!(resolve_migrate_dry_run(false, true), Ok(false));
        assert_eq!(
            resolve_migrate_dry_run(true, true),
            Err("contradictory_flags")
        );
    }

    #[test]
    fn detects_relative_path_inside_current_git_checkout() {
        assert!(is_path_inside_git_checkout(Path::new(
            "themes/pixel-lofi/icons"
        )));
    }

    #[test]
    fn blocks_symlinked_parent_dir_pointing_into_git_checkout() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let fake_repo = tmp.path().join("fake-repo");
        let inside_dir = fake_repo.join("themes/demo");
        assert!(fs::create_dir_all(fake_repo.join(".git")).is_ok());
        assert!(fs::create_dir_all(&inside_dir).is_ok());

        let outside_parent = tmp.path().join("outside");
        assert!(fs::create_dir_all(&outside_parent).is_ok());
        let parent_link = outside_parent.join("linked-parent");
        assert!(std::os::unix::fs::symlink(&inside_dir, &parent_link).is_ok());

        let non_existent_leaf = parent_link.join("nested/new-output/index.theme");
        assert!(is_path_inside_git_checkout(&non_existent_leaf));

        let safe_path = outside_parent.join("normal-dir/new-output/index.theme");
        assert!(!is_path_inside_git_checkout(&safe_path));
    }
}
