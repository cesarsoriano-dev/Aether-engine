use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const QUARANTINE_SUBDIR: &str = "quarantine";
pub const RESTORE_SCRIPT_FILENAME: &str = "restore-previous.sh";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictSeverity {
    BlockingOverlay,
    DuplicateDaemon,
    ThemeSuite,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictItem {
    pub id: String,
    pub name: String,
    pub severity: ConflictSeverity,
    pub paths: Vec<String>,
    pub services: Vec<String>,
    pub binaries: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineMove {
    pub item_id: String,
    pub source_path: String,
    pub quarantine_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantinePlan {
    pub timestamp: String,
    pub quarantine_dir: String,
    pub moves: Vec<QuarantineMove>,
    pub services_to_mask: Vec<String>,
    pub restore_script_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictReport {
    pub quarantine_dir: String,
    pub has_conflicts: bool,
    pub blocking_count: usize,
    pub duplicate_daemon_count: usize,
    pub theme_suite_count: usize,
    pub conflicts: Vec<ConflictItem>,
    pub quarantine_plan: QuarantinePlan,
    pub restore_script: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConflictScanInput {
    pub home_dir: String,
    pub config_home: String,
    pub state_home: String,
    pub timestamp: String,
    pub existing_paths: BTreeSet<String>,
    pub active_services: BTreeSet<String>,
    pub installed_binaries: BTreeSet<String>,
}

struct SuiteSignature {
    id: &'static str,
    name: &'static str,
    home_rel_paths: &'static [&'static str],
    config_rel_paths: &'static [&'static str],
    services: &'static [&'static str],
    reason: &'static str,
}

struct ToolSignature {
    id: &'static str,
    name: &'static str,
    severity: ConflictSeverity,
    config_rel_paths: &'static [&'static str],
    services: &'static [&'static str],
    binaries: &'static [&'static str],
    reason: &'static str,
}

const SUITE_SIGNATURES: &[SuiteSignature] = &[
    SuiteSignature {
        id: "suite-hyde",
        name: "HyDE / Hyprdots",
        home_rel_paths: &[".local/share/hyde", "HyDE", "Hyprdots"],
        config_rel_paths: &["hyde", "hypr/hyde.conf"],
        services: &[],
        reason: "Rival Hyprland dotfile suite overrides session configs, themes, and keybinds.",
    },
    SuiteSignature {
        id: "suite-end4",
        name: "End-4 (illogical-impulse)",
        home_rel_paths: &[".local/share/illogical-impulse"],
        config_rel_paths: &["illogical-impulse", "ags/config.js"],
        services: &[],
        reason: "Full AGS/Quickshell desktop suite competes with Aether shell overlays and binds.",
    },
    SuiteSignature {
        id: "suite-ml4w",
        name: "ML4W",
        home_rel_paths: &[".mydotfiles", "dotfiles-versions"],
        config_rel_paths: &["ml4w", "ml4w-hyprland-settings"],
        services: &[],
        reason: "Rival Hyprland suite manages competing bars, wallpapers, and theme hooks.",
    },
    SuiteSignature {
        id: "suite-jakoolit",
        name: "JaKooLit",
        home_rel_paths: &[".config/hypr/UserScripts"],
        config_rel_paths: &["hypr/UserScripts", "hypr/configs"],
        services: &[],
        reason: "Rival Hyprland dotfile layout replaces standard session scripts and binds.",
    },
    SuiteSignature {
        id: "suite-caelestia",
        name: "Caelestia",
        home_rel_paths: &[".local/share/caelestia"],
        config_rel_paths: &["caelestia", "quickshell/caelestia"],
        services: &["caelestia.service"],
        reason: "Competing Quickshell desktop environment claims layer-shell surfaces.",
    },
    SuiteSignature {
        id: "suite-noctalia",
        name: "Noctalia",
        home_rel_paths: &[".local/share/noctalia"],
        config_rel_paths: &["noctalia", "quickshell/noctalia"],
        services: &["noctalia.service"],
        reason: "Competing Quickshell desktop shell conflicts with Aether overlays.",
    },
];

const TOOL_SIGNATURES: &[ToolSignature] = &[
    ToolSignature {
        id: "overlay-waybar",
        name: "waybar",
        severity: ConflictSeverity::BlockingOverlay,
        config_rel_paths: &["waybar"],
        services: &["waybar.service"],
        binaries: &["waybar"],
        reason: "Competing top bar overlaps Aether Bar layer-shell area.",
    },
    ToolSignature {
        id: "overlay-ags",
        name: "ags",
        severity: ConflictSeverity::BlockingOverlay,
        config_rel_paths: &["ags"],
        services: &["ags.service"],
        binaries: &["ags"],
        reason: "Competing shell framework renders overlapping bars and popovers.",
    },
    ToolSignature {
        id: "overlay-hyprpanel",
        name: "hyprpanel",
        severity: ConflictSeverity::BlockingOverlay,
        config_rel_paths: &["hyprpanel"],
        services: &["hyprpanel.service"],
        binaries: &["hyprpanel"],
        reason: "Competing panel and notification suite conflicts with Aether shell.",
    },
    ToolSignature {
        id: "overlay-eww",
        name: "eww",
        severity: ConflictSeverity::BlockingOverlay,
        config_rel_paths: &["eww"],
        services: &["eww.service"],
        binaries: &["eww"],
        reason: "Competing widget daemon overlaps Aether desktop widgets and bars.",
    },
    ToolSignature {
        id: "overlay-polybar",
        name: "polybar",
        severity: ConflictSeverity::BlockingOverlay,
        config_rel_paths: &["polybar"],
        services: &["polybar.service"],
        binaries: &["polybar"],
        reason: "Competing X11 bar overlaps Aether Bar struts.",
    },
    ToolSignature {
        id: "overlay-tint2",
        name: "tint2",
        severity: ConflictSeverity::BlockingOverlay,
        config_rel_paths: &["tint2"],
        services: &["tint2.service"],
        binaries: &["tint2"],
        reason: "Competing X11 panel overlaps Aether Bar/Dock.",
    },
    ToolSignature {
        id: "overlay-wlogout",
        name: "wlogout",
        severity: ConflictSeverity::BlockingOverlay,
        config_rel_paths: &["wlogout"],
        services: &[],
        binaries: &["wlogout"],
        reason: "Competing logout overlay duplicates AetherSessionOverlay.",
    },
    ToolSignature {
        id: "daemon-swaync",
        name: "swaync",
        severity: ConflictSeverity::DuplicateDaemon,
        config_rel_paths: &["swaync"],
        services: &["swaync.service"],
        binaries: &["swaync"],
        reason: "Claims org.freedesktop.Notifications and blocks Aether notification center.",
    },
    ToolSignature {
        id: "daemon-dunst",
        name: "dunst",
        severity: ConflictSeverity::DuplicateDaemon,
        config_rel_paths: &["dunst"],
        services: &["dunst.service"],
        binaries: &["dunst"],
        reason: "Claims org.freedesktop.Notifications and blocks Aether notifications.",
    },
    ToolSignature {
        id: "daemon-mako",
        name: "mako",
        severity: ConflictSeverity::DuplicateDaemon,
        config_rel_paths: &["mako"],
        services: &["mako.service"],
        binaries: &["mako"],
        reason: "Claims org.freedesktop.Notifications and blocks Aether notifications.",
    },
    ToolSignature {
        id: "daemon-hyprpaper",
        name: "hyprpaper",
        severity: ConflictSeverity::DuplicateDaemon,
        config_rel_paths: &["hypr/hyprpaper.conf"],
        services: &["hyprpaper.service"],
        binaries: &["hyprpaper"],
        reason: "Competing wallpaper daemon conflicts with Aether shader wallpaper layer.",
    },
    ToolSignature {
        id: "daemon-swww",
        name: "swww",
        severity: ConflictSeverity::DuplicateDaemon,
        config_rel_paths: &["swww"],
        services: &["swww.service", "swww-daemon.service"],
        binaries: &["swww", "swww-daemon"],
        reason: "Competing animated wallpaper daemon conflicts with Aether wallpaper layer.",
    },
    ToolSignature {
        id: "daemon-awww",
        name: "awww",
        severity: ConflictSeverity::DuplicateDaemon,
        config_rel_paths: &["awww"],
        services: &["awww.service", "awww-daemon.service"],
        binaries: &["awww", "awww-daemon"],
        reason: "Competing animated wallpaper daemon conflicts with Aether wallpaper layer.",
    },
    ToolSignature {
        id: "daemon-mpvpaper",
        name: "mpvpaper",
        severity: ConflictSeverity::DuplicateDaemon,
        config_rel_paths: &["mpvpaper"],
        services: &["mpvpaper.service"],
        binaries: &["mpvpaper"],
        reason: "Competing video wallpaper daemon conflicts with Aether wallpaper layer.",
    },
    ToolSignature {
        id: "daemon-hypridle",
        name: "hypridle",
        severity: ConflictSeverity::DuplicateDaemon,
        config_rel_paths: &["hypr/hypridle.conf"],
        services: &["hypridle.service"],
        binaries: &["hypridle"],
        reason: "Duplicate idle daemon conflicts with Aether lockscreen and power timing.",
    },
];

#[must_use]
pub fn sanitize_quarantine_timestamp(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | 'T' | 'Z'))
        .take(32)
        .collect();
    if cleaned.is_empty() {
        "manual-snapshot".to_owned()
    } else {
        cleaned
    }
}

#[must_use]
pub fn scan_conflicts(input: &ConflictScanInput) -> ConflictReport {
    let timestamp = sanitize_quarantine_timestamp(&input.timestamp);
    let quarantine_dir = join_clean(
        &input.state_home,
        &format!("aether/{QUARANTINE_SUBDIR}/{timestamp}"),
    );
    let mut conflicts = Vec::new();
    for sig in SUITE_SIGNATURES {
        if let Some(item) = detect_suite(sig, input) {
            conflicts.push(item);
        }
    }
    for sig in TOOL_SIGNATURES {
        if let Some(item) = detect_tool(sig, input) {
            conflicts.push(item);
        }
    }
    conflicts.sort_by(|a, b| a.severity.cmp(&b.severity).then_with(|| a.id.cmp(&b.id)));
    let blocking_count = conflicts
        .iter()
        .filter(|c| c.severity == ConflictSeverity::BlockingOverlay)
        .count();
    let duplicate_daemon_count = conflicts
        .iter()
        .filter(|c| c.severity == ConflictSeverity::DuplicateDaemon)
        .count();
    let theme_suite_count = conflicts
        .iter()
        .filter(|c| c.severity == ConflictSeverity::ThemeSuite)
        .count();
    let quarantine_plan = build_quarantine_plan(&timestamp, &quarantine_dir, &conflicts);
    let restore_script = render_restore_script(&quarantine_plan);
    let has_conflicts = !conflicts.is_empty();
    ConflictReport {
        quarantine_dir,
        has_conflicts,
        blocking_count,
        duplicate_daemon_count,
        theme_suite_count,
        conflicts,
        quarantine_plan,
        restore_script,
    }
}

#[must_use]
pub fn render_restore_script(plan: &QuarantinePlan) -> String {
    let mut out = String::new();
    out.push_str("#!/usr/bin/env bash\n");
    out.push_str("set -euo pipefail\n");
    out.push_str("umask 077\n");
    out.push('\n');
    for service in &plan.services_to_mask {
        let quoted = shell_quote(service);
        out.push_str(&format!(
            "systemctl --user unmask -- {quoted} >/dev/null 2>&1 || true\n"
        ));
        out.push_str(&format!(
            "systemctl --user enable --now -- {quoted} >/dev/null 2>&1 || true\n"
        ));
    }
    if !plan.services_to_mask.is_empty() && !plan.moves.is_empty() {
        out.push('\n');
    }
    for entry in &plan.moves {
        let src = shell_quote(&entry.quarantine_path);
        let dst = shell_quote(&entry.source_path);
        let parent = Path::new(&entry.source_path)
            .parent()
            .map_or_else(|| ".".to_owned(), |p| p.display().to_string());
        let parent_quoted = shell_quote(&parent);
        out.push_str(&format!("if [ -e {src} ] || [ -L {src} ]; then\n"));
        out.push_str(&format!("  mkdir -p -- {parent_quoted}\n"));
        out.push_str(&format!("  mv -n -- {src} {dst}\n"));
        out.push_str("fi\n");
    }
    out
}

#[must_use]
pub fn collect_conflict_scan_input(
    home_dir: &Path,
    config_home: &Path,
    state_home: &Path,
) -> ConflictScanInput {
    let mut existing_paths = BTreeSet::new();
    let mut active_services = BTreeSet::new();
    let mut installed_binaries = BTreeSet::new();
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let path_dirs: Vec<PathBuf> = std::env::split_paths(&path_var).collect();

    for sig in SUITE_SIGNATURES {
        for rel in sig.home_rel_paths {
            let full = home_dir.join(rel);
            if path_exists_or_symlink(&full) {
                existing_paths.insert(full.display().to_string());
            }
        }
        for rel in sig.config_rel_paths {
            let full = config_home.join(rel);
            if path_exists_or_symlink(&full) {
                existing_paths.insert(full.display().to_string());
            }
        }
        probe_systemd_units(config_home, sig.services, &mut active_services);
    }

    for sig in TOOL_SIGNATURES {
        for rel in sig.config_rel_paths {
            let full = config_home.join(rel);
            if path_exists_or_symlink(&full) {
                existing_paths.insert(full.display().to_string());
            }
        }
        probe_systemd_units(config_home, sig.services, &mut active_services);
        for bin in sig.binaries {
            if path_dirs.iter().any(|dir| dir.join(bin).is_file()) {
                installed_binaries.insert((*bin).to_owned());
            }
        }
    }

    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    ConflictScanInput {
        home_dir: home_dir.display().to_string(),
        config_home: config_home.display().to_string(),
        state_home: state_home.display().to_string(),
        timestamp: format!("{unix_secs}"),
        existing_paths,
        active_services,
        installed_binaries,
    }
}

fn detect_suite(sig: &SuiteSignature, input: &ConflictScanInput) -> Option<ConflictItem> {
    let mut paths = Vec::new();
    for rel in sig.home_rel_paths {
        let candidate = join_clean(&input.home_dir, rel);
        if input.existing_paths.contains(&candidate) && !paths.contains(&candidate) {
            paths.push(candidate);
        }
    }
    for rel in sig.config_rel_paths {
        let candidate = join_clean(&input.config_home, rel);
        if input.existing_paths.contains(&candidate) && !paths.contains(&candidate) {
            paths.push(candidate);
        }
    }
    let services: Vec<String> = sig
        .services
        .iter()
        .filter(|svc| input.active_services.contains(**svc))
        .map(|svc| (*svc).to_owned())
        .collect();
    if paths.is_empty() && services.is_empty() {
        return None;
    }
    paths.sort();
    Some(ConflictItem {
        id: sig.id.to_owned(),
        name: sig.name.to_owned(),
        severity: ConflictSeverity::ThemeSuite,
        paths,
        services,
        binaries: Vec::new(),
        reason: sig.reason.to_owned(),
    })
}

fn detect_tool(sig: &ToolSignature, input: &ConflictScanInput) -> Option<ConflictItem> {
    let mut paths = Vec::new();
    for rel in sig.config_rel_paths {
        let candidate = join_clean(&input.config_home, rel);
        if input.existing_paths.contains(&candidate) {
            paths.push(candidate);
        }
    }
    let services: Vec<String> = sig
        .services
        .iter()
        .filter(|svc| input.active_services.contains(**svc))
        .map(|svc| (*svc).to_owned())
        .collect();
    let binaries: Vec<String> = sig
        .binaries
        .iter()
        .filter(|bin| input.installed_binaries.contains(**bin))
        .map(|bin| (*bin).to_owned())
        .collect();
    if paths.is_empty() && services.is_empty() && binaries.is_empty() {
        return None;
    }
    paths.sort();
    Some(ConflictItem {
        id: sig.id.to_owned(),
        name: sig.name.to_owned(),
        severity: sig.severity,
        paths,
        services,
        binaries,
        reason: sig.reason.to_owned(),
    })
}

fn build_quarantine_plan(
    timestamp: &str,
    quarantine_dir: &str,
    conflicts: &[ConflictItem],
) -> QuarantinePlan {
    let mut seen_paths = BTreeSet::new();
    let mut services_set = BTreeSet::new();
    let mut moves = Vec::new();
    for item in conflicts {
        for svc in &item.services {
            services_set.insert(svc.clone());
        }
        for path in &item.paths {
            if !seen_paths.insert(path.clone()) {
                continue;
            }
            let rel_leaf = safe_quarantine_leaf(path);
            let quarantine_path = join_clean(quarantine_dir, &format!("{}/{rel_leaf}", item.id));
            moves.push(QuarantineMove {
                item_id: item.id.clone(),
                source_path: path.clone(),
                quarantine_path,
            });
        }
    }
    let restore_script_path = join_clean(quarantine_dir, RESTORE_SCRIPT_FILENAME);
    QuarantinePlan {
        timestamp: timestamp.to_owned(),
        quarantine_dir: quarantine_dir.to_owned(),
        moves,
        services_to_mask: services_set.into_iter().collect(),
        restore_script_path,
    }
}

fn safe_quarantine_leaf(source_path: &str) -> String {
    let trimmed = source_path.trim_start_matches('/');
    let replaced: String = trimmed
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if replaced.is_empty() {
        "item".to_owned()
    } else {
        replaced
    }
}

fn join_clean(base: &str, rel: &str) -> String {
    let b = base.trim_end_matches('/');
    let r = rel.trim_start_matches('/');
    if b.is_empty() {
        format!("/{r}")
    } else {
        format!("{b}/{r}")
    }
}

fn shell_quote(raw: &str) -> String {
    let escaped = raw.replace('\'', "'\"'\"'");
    format!("'{escaped}'")
}

fn path_exists_or_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn probe_systemd_units(
    config_home: &Path,
    services: &[&str],
    active_services: &mut BTreeSet<String>,
) {
    let user_dir = config_home.join("systemd/user");
    let wants_dirs = [
        user_dir.join("default.target.wants"),
        user_dir.join("graphical-session.target.wants"),
    ];
    for svc in services {
        let unit_file = user_dir.join(svc);
        let in_wants = wants_dirs
            .iter()
            .any(|dir| path_exists_or_symlink(&dir.join(svc)));
        if path_exists_or_symlink(&unit_file) || in_wants {
            active_services.insert((*svc).to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input() -> ConflictScanInput {
        ConflictScanInput {
            home_dir: "/home/tester".to_owned(),
            config_home: "/home/tester/.config".to_owned(),
            state_home: "/home/tester/.local/state".to_owned(),
            timestamp: "20261231T150000Z".to_owned(),
            existing_paths: BTreeSet::new(),
            active_services: BTreeSet::new(),
            installed_binaries: BTreeSet::new(),
        }
    }

    #[test]
    fn detects_all_known_rival_dotfile_suites() {
        let mut input = base_input();
        for path in [
            "/home/tester/.config/hyde",
            "/home/tester/.local/share/illogical-impulse",
            "/home/tester/.config/ml4w",
            "/home/tester/.config/hypr/UserScripts",
            "/home/tester/.config/caelestia",
            "/home/tester/.config/noctalia",
        ] {
            input.existing_paths.insert(path.to_owned());
        }
        let report = scan_conflicts(&input);
        assert!(report.has_conflicts);
        assert_eq!(report.theme_suite_count, 6);
        assert_eq!(report.blocking_count, 0);
        assert_eq!(report.duplicate_daemon_count, 0);
        for name in [
            "HyDE / Hyprdots",
            "End-4 (illogical-impulse)",
            "ML4W",
            "JaKooLit",
            "Caelestia",
            "Noctalia",
        ] {
            assert!(report.conflicts.iter().any(|item| item.name == name));
        }
    }

    #[test]
    fn classifies_blocking_overlays_and_duplicate_daemons() {
        let mut input = base_input();
        input.installed_binaries.insert("waybar".to_owned());
        input.installed_binaries.insert("wlogout".to_owned());
        input.installed_binaries.insert("awww".to_owned());
        input.active_services.insert("dunst.service".to_owned());
        input
            .existing_paths
            .insert("/home/tester/.config/waybar".to_owned());
        input
            .existing_paths
            .insert("/home/tester/.config/swaync".to_owned());

        let report = scan_conflicts(&input);
        assert_eq!(report.blocking_count, 2);
        assert_eq!(report.duplicate_daemon_count, 3);
        assert!(
            report
                .quarantine_plan
                .services_to_mask
                .contains(&"dunst.service".to_owned())
        );
        assert!(
            report
                .quarantine_plan
                .quarantine_dir
                .contains(".local/state/aether/quarantine/20261231T150000Z")
        );
        assert!(
            report
                .conflicts
                .iter()
                .any(|c| c.name == "waybar" && c.severity == ConflictSeverity::BlockingOverlay)
        );
        assert!(
            report
                .conflicts
                .iter()
                .any(|c| c.name == "awww" && c.severity == ConflictSeverity::DuplicateDaemon)
        );
    }

    #[test]
    fn reports_zero_conflicts_on_clean_host() {
        let input = base_input();
        let report = scan_conflicts(&input);
        assert!(!report.has_conflicts);
        assert_eq!(report.blocking_count, 0);
        assert_eq!(report.duplicate_daemon_count, 0);
        assert_eq!(report.theme_suite_count, 0);
        assert!(report.conflicts.is_empty());
        assert!(report.quarantine_plan.moves.is_empty());
        assert!(report.quarantine_plan.services_to_mask.is_empty());
    }

    #[test]
    fn renders_reversible_restore_script_without_destructive_rm() {
        let plan = QuarantinePlan {
            timestamp: "20261231T150000Z".to_owned(),
            quarantine_dir: "/home/test'user/.local/state/aether/quarantine/20261231T150000Z"
                .to_owned(),
            moves: vec![QuarantineMove {
                item_id: "overlay-waybar".to_owned(),
                source_path: "/home/test'user/.config/waybar".to_owned(),
                quarantine_path: "/home/test'user/.local/state/aether/quarantine/20261231T150000Z/overlay-waybar/home_test_user_.config_waybar".to_owned(),
            }],
            services_to_mask: vec!["dunst.service".to_owned(), "swaync.service".to_owned()],
            restore_script_path: "/home/test'user/.local/state/aether/quarantine/20261231T150000Z/restore-previous.sh".to_owned(),
        };
        let script = render_restore_script(&plan);
        assert!(script.starts_with("#!/usr/bin/env bash\nset -euo pipefail\n"));
        assert!(script.contains("systemctl --user unmask -- 'dunst.service'"));
        assert!(script.contains("systemctl --user enable --now -- 'swaync.service'"));
        assert!(script.contains("mv -n -- "));
        assert!(script.contains("test'\"'\"'user"));
        let forbidden = format!("{}{}", "rm", " -rf");
        assert!(!script.contains(&forbidden));
    }
}
