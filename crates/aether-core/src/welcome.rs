use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::PathBuf;

use aether_protocol::{
    DetectedDesktopApp, IpcEvent, IpcEventPayload, PreferredFileManager, PreferredTerminal,
    WelcomeCapabilitiesPayload, WelcomeLaunchMode, WelcomeProfilePreset, encode_ndjson,
};

use crate::files::validate_single_entry_name;
use crate::files_phase3::{TERMINAL_FALLBACK_ORDER, resolve_terminal_candidate};

pub const SAFE_WELCOME_IPC_BYTES: usize = 58_000;
const MAX_DETECTED_FILE_MANAGERS: usize = 16;

const PRIORITIZED_FILE_MANAGERS: &[&str] = &[
    "org.kde.dolphin.desktop",
    "thunar.desktop",
    "org.gnome.nautilus.desktop",
    "nemo.desktop",
    "pcmanfm-qt.desktop",
    "pcmanfm.desktop",
    "caja-folder-handler.desktop",
    "caja.desktop",
    "spacefm.desktop",
    "ranger.desktop",
    "yazi.desktop",
];

const EXCLUDED_DIR_HANDLER_TOKENS: &[&str] = &[
    "lapce",
    "dev.lapce.lapce",
    "code",
    "code-oss",
    "vscodium",
    "zed",
    "kate",
    "kwrite",
    "sublime",
    "nvim",
    "neovim",
    "emacs",
    "jetbrains",
    "atom",
    "geany",
    "helix",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WelcomeProfileTargets {
    pub eco_mode: bool,
    pub enable_dev_hud: bool,
    pub files_git_default: bool,
    pub disable_heavy_widgets: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileManagerLaunchPlan {
    NativeAetherFiles { fallback_from: Option<String> },
    ExternalDesktop { desktop_id: String, name: String },
}

#[must_use]
pub const fn resolve_welcome_launch_mode(
    welcome_version: u32,
    current_schema_version: u32,
) -> WelcomeLaunchMode {
    if welcome_version == 0 {
        WelcomeLaunchMode::Full
    } else if welcome_version < current_schema_version {
        WelcomeLaunchMode::Delta
    } else {
        WelcomeLaunchMode::Hidden
    }
}

#[must_use]
pub const fn resolve_welcome_profile_preset(preset: WelcomeProfilePreset) -> WelcomeProfileTargets {
    match preset {
        WelcomeProfilePreset::Eco => WelcomeProfileTargets {
            eco_mode: true,
            enable_dev_hud: false,
            files_git_default: false,
            disable_heavy_widgets: true,
        },
        WelcomeProfilePreset::Daily => WelcomeProfileTargets {
            eco_mode: false,
            enable_dev_hud: false,
            files_git_default: true,
            disable_heavy_widgets: false,
        },
        WelcomeProfilePreset::Developer => WelcomeProfileTargets {
            eco_mode: false,
            enable_dev_hud: true,
            files_git_default: true,
            disable_heavy_widgets: false,
        },
    }
}

fn is_self_aether_files_desktop(desktop_id: &str, name: &str) -> bool {
    let id_l = desktop_id.to_ascii_lowercase();
    let name_l = name.to_ascii_lowercase();
    id_l.contains("aether-files")
        || id_l.contains("aetherfiles")
        || name_l.contains("aetherfiles")
        || name_l.contains("aether files")
}

fn token_matches_desktop_segment(haystack: &str, token: &str) -> bool {
    let h = haystack.to_ascii_lowercase();
    let t = token.to_ascii_lowercase();
    if h == t {
        return true;
    }
    h.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '.')
        .any(|part| part == t || part.split('.').any(|seg| seg == t))
        || h.split(['.', '-', '_', ' ']).any(|seg| seg == t)
}

fn is_excluded_directory_handler(desktop_id: &str, name: &str) -> bool {
    let id_stem = desktop_id.strip_suffix(".desktop").unwrap_or(desktop_id);
    EXCLUDED_DIR_HANDLER_TOKENS.iter().any(|token| {
        token_matches_desktop_segment(id_stem, token) || token_matches_desktop_segment(name, token)
    })
}

fn is_safe_theme_id_token(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && validate_single_entry_name(trimmed).is_ok()
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[must_use]
pub fn compute_theme_install_plan(
    installed_ids: &BTreeSet<String>,
    selected_ids: &[String],
    active_theme_id: Option<&str>,
) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut plan = Vec::new();

    if let Some(active) = active_theme_id.map(str::trim)
        && is_safe_theme_id_token(active)
        && !installed_ids.contains(active)
        && seen.insert(active.to_owned())
    {
        plan.push(active.to_owned());
    }

    for candidate in selected_ids {
        let trimmed = candidate.trim();
        if !is_safe_theme_id_token(trimmed) {
            continue;
        }
        if installed_ids.contains(trimmed) {
            continue;
        }
        if seen.insert(trimmed.to_owned()) {
            plan.push(trimmed.to_owned());
        }
    }

    plan
}

#[must_use]
pub fn parse_desktop_file_for_directory_handler(
    desktop_id: &str,
    raw: &str,
) -> Option<DetectedDesktopApp> {
    let valid_id = validate_single_entry_name(desktop_id).ok()?;
    if !valid_id.ends_with(".desktop") {
        return None;
    }
    let mut in_entry = false;
    let mut entry_type: Option<&str> = None;
    let mut name: Option<String> = None;
    let mut icon_name: Option<String> = None;
    let mut has_exec = false;
    let mut has_dir_mime = false;
    let mut has_categories = false;
    let mut has_file_manager_category = false;
    let mut no_display = false;
    let mut hidden = false;

    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Type" => entry_type = Some(val),
            "Name" if name.is_none() && !val.is_empty() => name = Some(val.to_owned()),
            "Icon" if icon_name.is_none() && !val.is_empty() => icon_name = Some(val.to_owned()),
            "Exec" if !val.is_empty() => has_exec = true,
            "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            "Categories" if !val.is_empty() => {
                has_categories = true;
                has_file_manager_category = val
                    .split(';')
                    .any(|token| token.trim().eq_ignore_ascii_case("FileManager"));
            }
            "MimeType" => {
                has_dir_mime = val
                    .split(';')
                    .any(|token| token.trim().eq_ignore_ascii_case("inode/directory"));
            }
            _ => {}
        }
    }

    if entry_type != Some("Application") || !has_exec || !has_dir_mime || no_display || hidden {
        return None;
    }
    if has_categories && !has_file_manager_category {
        return None;
    }
    let resolved_name = name.unwrap_or_else(|| {
        valid_id
            .strip_suffix(".desktop")
            .unwrap_or(valid_id)
            .to_owned()
    });
    if is_self_aether_files_desktop(valid_id, &resolved_name)
        || is_excluded_directory_handler(valid_id, &resolved_name)
    {
        return None;
    }
    Some(DetectedDesktopApp {
        desktop_id: valid_id.to_owned(),
        name: resolved_name,
        icon_name,
    })
}

fn file_manager_priority(desktop_id: &str) -> usize {
    let lower = desktop_id.to_ascii_lowercase();
    PRIORITIZED_FILE_MANAGERS
        .iter()
        .position(|known| *known == lower)
        .unwrap_or(PRIORITIZED_FILE_MANAGERS.len())
}

#[must_use]
pub fn scan_installed_file_managers(app_dirs: &[PathBuf]) -> Vec<DetectedDesktopApp> {
    let mut seen_ids = HashSet::new();
    let mut seen_names = HashSet::new();
    let mut found = Vec::new();

    for dir in app_dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("desktop"))
            .collect();
        paths.sort();

        for path in paths {
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if seen_ids.contains(file_name) {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            let Some(app) = parse_desktop_file_for_directory_handler(file_name, &raw) else {
                continue;
            };
            let name_key = app.name.to_ascii_lowercase();
            if seen_names.contains(&name_key) {
                continue;
            }
            seen_ids.insert(app.desktop_id.clone());
            seen_names.insert(name_key);
            found.push(app);
        }
    }

    found.sort_by(|a, b| {
        file_manager_priority(&a.desktop_id)
            .cmp(&file_manager_priority(&b.desktop_id))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
    });
    found.truncate(MAX_DETECTED_FILE_MANAGERS);
    found
}

#[must_use]
pub fn resolve_preferred_file_manager_target(
    pref: &PreferredFileManager,
    installed_check: impl Fn(&str) -> bool,
) -> FileManagerLaunchPlan {
    match pref {
        PreferredFileManager::AetherFiles => FileManagerLaunchPlan::NativeAetherFiles {
            fallback_from: None,
        },
        PreferredFileManager::External { desktop_id, name } => {
            let valid = validate_single_entry_name(desktop_id)
                .ok()
                .filter(|id| id.ends_with(".desktop") && !is_self_aether_files_desktop(id, name));
            if let Some(clean_id) = valid
                && installed_check(clean_id)
            {
                FileManagerLaunchPlan::ExternalDesktop {
                    desktop_id: clean_id.to_owned(),
                    name: if name.trim().is_empty() {
                        clean_id
                            .strip_suffix(".desktop")
                            .unwrap_or(clean_id)
                            .to_owned()
                    } else {
                        name.trim().to_owned()
                    },
                }
            } else {
                FileManagerLaunchPlan::NativeAetherFiles {
                    fallback_from: Some(if name.trim().is_empty() {
                        desktop_id.clone()
                    } else {
                        name.trim().to_owned()
                    }),
                }
            }
        }
    }
}

#[must_use]
pub fn validate_preferred_terminal(
    pref: &PreferredTerminal,
    env_terminal: Option<&str>,
    path_lookup: impl Fn(&str) -> Option<PathBuf>,
) -> Option<(String, PathBuf)> {
    match pref {
        PreferredTerminal::Command { command } => {
            let trimmed = command.trim();
            if !trimmed.is_empty()
                && let Some(found) = resolve_terminal_candidate(Some(trimmed), &path_lookup)
            {
                return Some(found);
            }
            resolve_terminal_candidate(env_terminal, &path_lookup)
        }
        PreferredTerminal::Auto => resolve_terminal_candidate(env_terminal, &path_lookup),
    }
}

#[must_use]
pub fn detect_installed_terminals(
    env_terminal: Option<&str>,
    path_lookup: impl Fn(&str) -> Option<PathBuf>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if let Some((name, _)) = resolve_terminal_candidate(env_terminal, &path_lookup)
        && seen.insert(name.to_ascii_lowercase())
    {
        out.push(name);
    }

    for candidate in TERMINAL_FALLBACK_ORDER {
        if path_lookup(candidate).is_some() && seen.insert((*candidate).to_owned()) {
            out.push((*candidate).to_owned());
        }
    }
    out
}

pub fn truncate_welcome_capabilities_for_ipc(payload: &mut WelcomeCapabilitiesPayload) {
    loop {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::WelcomeCapabilitiesReady {
                capabilities: Box::new(payload.clone()),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|frame| frame.len() <= SAFE_WELCOME_IPC_BYTES) {
            break;
        }
        if payload.file_managers.len() > 2 {
            let _ = payload.file_managers.pop();
        } else if payload
            .theme_catalog
            .iter()
            .any(|t| t.default_wallpaper_thumb.is_some())
        {
            for entry in &mut payload.theme_catalog {
                entry.default_wallpaper_thumb = None;
            }
        } else if payload.theme_catalog.len() > 10 {
            let _ = payload.theme_catalog.pop();
        } else if payload.capabilities.len() > 4 {
            let _ = payload.capabilities.pop();
        } else if payload.terminals.len() > 2 {
            let _ = payload.terminals.pop();
        } else {
            for item in &mut payload.capabilities {
                item.hint = None;
                if item.detail.len() > 80 {
                    item.detail.truncate(80);
                }
            }
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use aether_protocol::{CURRENT_WELCOME_VERSION, HostCapabilityItem, HostCapabilityStatus};
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn resolves_versioned_welcome_launch_modes() {
        assert_eq!(
            resolve_welcome_launch_mode(0, CURRENT_WELCOME_VERSION),
            WelcomeLaunchMode::Full
        );
        assert_eq!(
            resolve_welcome_launch_mode(1, CURRENT_WELCOME_VERSION),
            WelcomeLaunchMode::Delta
        );
        assert_eq!(
            resolve_welcome_launch_mode(2, CURRENT_WELCOME_VERSION),
            WelcomeLaunchMode::Hidden
        );
        assert_eq!(
            resolve_welcome_launch_mode(5, CURRENT_WELCOME_VERSION),
            WelcomeLaunchMode::Hidden
        );
    }

    #[test]
    fn parses_valid_inode_directory_desktop_files_and_excludes_self() {
        let dolphin = "\
[Desktop Entry]
Type=Application
Name=Dolphin
Exec=dolphin %u
Icon=system-file-manager
MimeType=inode/directory;application/x-directory;
";
        let parsed = parse_desktop_file_for_directory_handler("org.kde.dolphin.desktop", dolphin);
        assert_eq!(
            parsed,
            Some(DetectedDesktopApp {
                desktop_id: "org.kde.dolphin.desktop".to_owned(),
                name: "Dolphin".to_owned(),
                icon_name: Some("system-file-manager".to_owned()),
            })
        );

        let hidden = "[Desktop Entry]\nType=Application\nName=HiddenFM\nExec=fm\nMimeType=inode/directory;\nNoDisplay=true\n";
        assert!(parse_desktop_file_for_directory_handler("hidden.desktop", hidden).is_none());

        let self_app = "[Desktop Entry]\nType=Application\nName=AetherFiles\nExec=aetherctl files toggle\nMimeType=inode/directory;\n";
        assert!(
            parse_desktop_file_for_directory_handler("aether-files.desktop", self_app).is_none()
        );
    }

    #[test]
    fn scans_deduplicates_and_prioritizes_installed_file_managers()
    -> Result<(), Box<dyn std::error::Error>> {
        let user_dir = tempdir()?;
        let sys_dir = tempdir()?;
        fs::write(
            sys_dir.path().join("thunar.desktop"),
            "[Desktop Entry]\nType=Application\nName=Thunar\nExec=thunar %F\nMimeType=inode/directory;\n",
        )?;
        fs::write(
            sys_dir.path().join("org.kde.dolphin.desktop"),
            "[Desktop Entry]\nType=Application\nName=Dolphin\nExec=dolphin %u\nMimeType=inode/directory;\n",
        )?;
        fs::write(
            user_dir.path().join("thunar.desktop"),
            "[Desktop Entry]\nType=Application\nName=Thunar\nExec=thunar --custom %F\nMimeType=inode/directory;\n",
        )?;
        fs::write(
            sys_dir.path().join("firefox.desktop"),
            "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox %u\nMimeType=text/html;\n",
        )?;

        let found = scan_installed_file_managers(&[
            user_dir.path().to_path_buf(),
            sys_dir.path().to_path_buf(),
        ]);
        let ids: Vec<&str> = found.iter().map(|a| a.desktop_id.as_str()).collect();
        assert_eq!(ids, vec!["org.kde.dolphin.desktop", "thunar.desktop"]);
        Ok(())
    }

    #[test]
    fn preferred_file_manager_falls_back_when_external_missing() {
        let missing = PreferredFileManager::External {
            desktop_id: "org.kde.dolphin.desktop".to_owned(),
            name: "Dolphin".to_owned(),
        };
        assert_eq!(
            resolve_preferred_file_manager_target(&missing, |_| false),
            FileManagerLaunchPlan::NativeAetherFiles {
                fallback_from: Some("Dolphin".to_owned())
            }
        );
        assert_eq!(
            resolve_preferred_file_manager_target(&missing, |id| id == "org.kde.dolphin.desktop"),
            FileManagerLaunchPlan::ExternalDesktop {
                desktop_id: "org.kde.dolphin.desktop".to_owned(),
                name: "Dolphin".to_owned()
            }
        );
    }

    #[test]
    fn profile_presets_and_terminal_validation_work() {
        let eco = resolve_welcome_profile_preset(WelcomeProfilePreset::Eco);
        assert!(eco.eco_mode && eco.disable_heavy_widgets && !eco.enable_dev_hud);

        let dev = resolve_welcome_profile_preset(WelcomeProfilePreset::Developer);
        assert!(!dev.eco_mode && dev.enable_dev_hud && dev.files_git_default);

        let lookup = |name: &str| match name {
            "kitty" => Some(PathBuf::from("/usr/bin/kitty")),
            "foot" => Some(PathBuf::from("/usr/bin/foot")),
            _ => None,
        };
        let pref = PreferredTerminal::Command {
            command: "foot".to_owned(),
        };
        let resolved = validate_preferred_terminal(&pref, Some("kitty"), lookup);
        assert_eq!(
            resolved,
            Some(("foot".to_owned(), PathBuf::from("/usr/bin/foot")))
        );

        let detected = detect_installed_terminals(Some("kitty"), lookup);
        assert_eq!(detected, vec!["kitty".to_owned(), "foot".to_owned()]);
    }

    #[test]
    fn truncates_oversized_welcome_capabilities_under_ipc_budget() {
        let mut payload = WelcomeCapabilitiesPayload {
            file_managers: (0..120)
                .map(|i| DetectedDesktopApp {
                    desktop_id: format!("fm-{i:03}.desktop"),
                    name: format!("File Manager {i} {}", "x".repeat(400)),
                    icon_name: Some("folder".to_owned()),
                })
                .collect(),
            terminals: vec!["kitty".to_owned(), "alacritty".to_owned()],
            capabilities: (0..40)
                .map(|i| HostCapabilityItem {
                    id: format!("cap_{i}"),
                    category: "dev".to_owned(),
                    status: HostCapabilityStatus::Ready,
                    detail: "d".repeat(500),
                    hint: Some("h".repeat(300)),
                })
                .collect(),
            default_dev_repo: Some("/home/user/aether-engine".to_owned()),
            current_xdg_dir_handler: Some("thunar.desktop".to_owned()),
            theme_catalog: Vec::new(),
        };
        truncate_welcome_capabilities_for_ipc(&mut payload);
        let event = IpcEvent::new(
            1,
            IpcEventPayload::WelcomeCapabilitiesReady {
                capabilities: Box::new(payload),
            },
        );
        let encoded = encode_ndjson(&event).ok();
        assert!(encoded.is_some_and(|b| b.len() <= SAFE_WELCOME_IPC_BYTES));
    }

    #[test]
    fn excludes_editors_and_ides_while_keeping_file_managers() {
        let lapce = "\
[Desktop Entry]
Type=Application
Name=Lapce
Exec=lapce %F
Categories=Development;IDE;
MimeType=text/plain;inode/directory;
";
        assert!(
            parse_desktop_file_for_directory_handler("dev.lapce.lapce.desktop", lapce).is_none()
        );

        let vscode = "\
[Desktop Entry]
Type=Application
Name=Visual Studio Code
Exec=code %F
Categories=Utility;TextEditor;Development;IDE;
MimeType=text/plain;inode/directory;
";
        assert!(parse_desktop_file_for_directory_handler("code.desktop", vscode).is_none());

        let kate = "\
[Desktop Entry]
Type=Application
Name=Kate
Exec=kate %U
MimeType=text/plain;inode/directory;
";
        assert!(parse_desktop_file_for_directory_handler("org.kde.kate.desktop", kate).is_none());

        let dolphin = "\
[Desktop Entry]
Type=Application
Name=Dolphin
Exec=dolphin %u
Categories=Qt;KDE;System;FileTools;FileManager;
MimeType=inode/directory;
";
        assert!(
            parse_desktop_file_for_directory_handler("org.kde.dolphin.desktop", dolphin).is_some()
        );

        let thunar = "\
[Desktop Entry]
Type=Application
Name=Thunar File Manager
Exec=thunar %F
Categories=System;Core;GTK;FileTools;FileManager;
MimeType=inode/directory;
";
        assert!(parse_desktop_file_for_directory_handler("thunar.desktop", thunar).is_some());

        let yazi = "\
[Desktop Entry]
Type=Application
Name=Yazi
Exec=yazi %u
MimeType=inode/directory;
";
        assert!(parse_desktop_file_for_directory_handler("yazi.desktop", yazi).is_some());
    }

    #[test]
    fn computes_deduplicated_theme_install_plan_with_active_first() {
        let installed: BTreeSet<String> = ["pixel-lofi", "bauhaus-swiss"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let selected = vec![
            "pixel-lofi".to_owned(),
            "evergreen".to_owned(),
            "evergreen".to_owned(),
            "../evil".to_owned(),
            "glacial".to_owned(),
            "bauhaus-swiss".to_owned(),
        ];
        let plan = compute_theme_install_plan(&installed, &selected, Some("abyssal-dive"));
        assert_eq!(
            plan,
            vec![
                "abyssal-dive".to_owned(),
                "evergreen".to_owned(),
                "glacial".to_owned(),
            ]
        );
    }
}
