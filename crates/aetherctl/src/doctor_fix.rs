use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use aether_core::{
    XdgPaths, inspect_app_integrations_in, precompute_missing_default_theme_thumbnails,
    sync_app_integrations_in, write_atomic,
};

use crate::client::CliError;

#[derive(Debug, Clone)]
pub struct DoctorFixOptions {
    pub dry_run: bool,
    pub assume_yes: bool,
    pub themes_dir: PathBuf,
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    pub xdg: XdgPaths,
}

impl DoctorFixOptions {
    pub fn from_env(dry_run: bool, assume_yes: bool) -> Result<Self, CliError> {
        let xdg = XdgPaths::from_env()?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let config_home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".config")))
            .unwrap_or_else(|| PathBuf::from(".config"));
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".local/share")))
            .unwrap_or_else(|| PathBuf::from(".local/share"));
        Ok(Self {
            dry_run,
            assume_yes,
            themes_dir: PathBuf::from("themes"),
            config_home,
            data_home,
            xdg,
        })
    }
}

pub fn print_doctor_fix_report(report: &DoctorFixReport, json: bool) -> Result<(), CliError> {
    if json {
        let rendered = serde_json::to_string_pretty(&report.to_json())
            .map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    let lang = aether_core::current_env_cli_language(None);
    let ok_prefix = aether_core::cli_text(lang, aether_core::CliMessage::DoctorOkPrefix);
    let hint_prefix = aether_core::cli_text(lang, aether_core::CliMessage::DoctorHintPrefix);
    for ok in &report.checks_ok {
        println!("[{ok_prefix}] {ok}");
    }
    for item in &report.planned_fixes {
        let state = report
            .applied_fixes
            .iter()
            .chain(report.skipped_fixes.iter())
            .find(|entry| entry.id == item.id)
            .map_or(item.status.as_str(), |entry| entry.status.as_str());
        println!("[{state}] {}", item.description);
    }
    for hint in &report.manual_hints {
        println!("[{hint_prefix}] {hint}");
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PlannedFix {
    pub id: String,
    pub category: String,
    pub description: String,
    pub target: String,
    pub status: String,
}

impl PlannedFix {
    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "category": self.category,
            "description": self.description,
            "target": self.target,
            "status": self.status,
        })
    }
}

#[derive(Debug, Clone)]
pub struct DoctorFixReport {
    pub dry_run: bool,
    pub checks_ok: Vec<String>,
    pub planned_fixes: Vec<PlannedFix>,
    pub applied_fixes: Vec<PlannedFix>,
    pub skipped_fixes: Vec<PlannedFix>,
    pub manual_hints: Vec<String>,
}

impl DoctorFixReport {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "dry_run": self.dry_run,
            "checks_ok": self.checks_ok,
            "planned_fixes": self.planned_fixes.iter().map(PlannedFix::to_json).collect::<Vec<_>>(),
            "applied_fixes": self.applied_fixes.iter().map(PlannedFix::to_json).collect::<Vec<_>>(),
            "skipped_fixes": self.skipped_fixes.iter().map(PlannedFix::to_json).collect::<Vec<_>>(),
            "manual_hints": self.manual_hints,
        })
    }
}

fn state_aether_dir(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir().parent().map_or_else(
        || xdg.state_generated_dir().to_path_buf(),
        Path::to_path_buf,
    )
}

pub fn run_doctor_fix(options: &DoctorFixOptions) -> Result<DoctorFixReport, CliError> {
    let mut checks_ok = Vec::new();
    let mut planned = Vec::new();
    let mut applied = Vec::new();
    let mut skipped = Vec::new();
    let mut manual_hints = Vec::new();

    check_xdg_dirs(options, &mut checks_ok, &mut planned);
    check_onboarding_json(options, &mut checks_ok, &mut planned);
    check_broken_cursor_aliases(options, &mut checks_ok, &mut planned);
    check_app_integrations(options, &mut checks_ok, &mut planned);
    check_theme_thumbnails(options, &mut checks_ok, &mut planned);
    check_systemd_user_units(options, &mut checks_ok, &mut manual_hints);

    if options.dry_run {
        return Ok(DoctorFixReport {
            dry_run: true,
            checks_ok,
            planned_fixes: planned,
            applied_fixes: applied,
            skipped_fixes: skipped,
            manual_hints,
        });
    }

    for mut fix in planned.clone() {
        let proceed = if options.assume_yes {
            true
        } else {
            prompt_yes_no(&fix.description)?
        };
        if !proceed {
            fix.status = "skipped".to_owned();
            skipped.push(fix);
            continue;
        }
        apply_single_fix(options, &fix)?;
        fix.status = "applied".to_owned();
        applied.push(fix);
    }

    Ok(DoctorFixReport {
        dry_run: false,
        checks_ok,
        planned_fixes: planned,
        applied_fixes: applied,
        skipped_fixes: skipped,
        manual_hints,
    })
}

fn check_xdg_dirs(
    options: &DoctorFixOptions,
    checks_ok: &mut Vec<String>,
    planned: &mut Vec<PlannedFix>,
) {
    let aether_state = state_aether_dir(&options.xdg);
    let required = [
        (
            "xdg_state_generated",
            options.xdg.state_generated_dir().to_path_buf(),
        ),
        ("xdg_state_snapshots", aether_state.join("snapshots")),
        ("xdg_cache_root", options.xdg.cache_dir().to_path_buf()),
    ];
    for (id, path) in required {
        if path.is_dir() {
            checks_ok.push(format!("{id}: ok ({})", path.display()));
        } else {
            planned.push(PlannedFix {
                id: id.to_owned(),
                category: "xdg".to_owned(),
                description: format!("Create missing user directory {}", path.display()),
                target: path.display().to_string(),
                status: "planned".to_owned(),
            });
        }
    }
}

fn check_onboarding_json(
    options: &DoctorFixOptions,
    checks_ok: &mut Vec<String>,
    planned: &mut Vec<PlannedFix>,
) {
    let onboarding_path = state_aether_dir(&options.xdg).join("onboarding.json");
    if !onboarding_path.exists() {
        checks_ok.push("onboarding_json: absent (safe)".to_owned());
        return;
    }
    let valid = fs::read_to_string(&onboarding_path)
        .ok()
        .is_some_and(|raw| serde_json::from_str::<serde_json::Value>(&raw).is_ok());
    if valid {
        checks_ok.push("onboarding_json: valid JSON".to_owned());
    } else {
        planned.push(PlannedFix {
            id: "repair_onboarding_json".to_owned(),
            category: "state".to_owned(),
            description: format!(
                "Back up corrupt {} to .aether.bak and restore valid JSON",
                onboarding_path.display()
            ),
            target: onboarding_path.display().to_string(),
            status: "planned".to_owned(),
        });
    }
}

fn check_broken_cursor_aliases(
    options: &DoctorFixOptions,
    checks_ok: &mut Vec<String>,
    planned: &mut Vec<PlannedFix>,
) {
    let icons_dir = options.data_home.join("icons");
    if !icons_dir.is_dir() {
        checks_ok.push("cursor_aliases: no icons dir".to_owned());
        return;
    }
    let mut broken_count = 0usize;
    let Ok(entries) = fs::read_dir(&icons_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.starts_with("aether-") {
            continue;
        }
        let path = entry.path();
        if let Ok(meta) = fs::symlink_metadata(&path)
            && meta.file_type().is_symlink()
            && !path.exists()
        {
            broken_count = broken_count.saturating_add(1);
            planned.push(PlannedFix {
                id: format!("clean_broken_cursor:{name_str}"),
                category: "cursor".to_owned(),
                description: format!("Remove broken cursor alias symlink {}", path.display()),
                target: path.display().to_string(),
                status: "planned".to_owned(),
            });
        }
    }
    if broken_count == 0 {
        checks_ok.push("cursor_aliases: no broken aether-* symlinks".to_owned());
    }
}

fn check_app_integrations(
    options: &DoctorFixOptions,
    checks_ok: &mut Vec<String>,
    planned: &mut Vec<PlannedFix>,
) {
    let path_env = std::env::var("PATH").unwrap_or_default();
    let entries = inspect_app_integrations_in(&options.config_home, &options.xdg, &path_env);
    let pending = entries
        .iter()
        .filter(|entry| format!("{:?}", entry.presence) == "InstalledPending")
        .count();
    if pending == 0 {
        checks_ok.push("app_integrations: all detected apps linked".to_owned());
    } else {
        planned.push(PlannedFix {
            id: "sync_app_integrations".to_owned(),
            category: "apps".to_owned(),
            description: format!(
                "Synchronize {pending} pending app integration(s) with .aether.bak backups"
            ),
            target: options.config_home.display().to_string(),
            status: "planned".to_owned(),
        });
    }
}

fn check_theme_thumbnails(
    options: &DoctorFixOptions,
    checks_ok: &mut Vec<String>,
    planned: &mut Vec<PlannedFix>,
) {
    if !options.themes_dir.is_dir() {
        return;
    }
    let has_manifests = fs::read_dir(&options.themes_dir)
        .ok()
        .is_some_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.path().join("manifest.json").is_file())
        });
    if !has_manifests {
        return;
    }
    checks_ok.push(format!(
        "themes_dir: present ({})",
        options.themes_dir.display()
    ));
    if options.dry_run {
        planned.push(PlannedFix {
            id: "precompute_theme_thumbs".to_owned(),
            category: "themes".to_owned(),
            description: "Ensure missing theme cover thumbnails are precomputed in cache"
                .to_owned(),
            target: options.xdg.cache_dir().display().to_string(),
            status: "planned".to_owned(),
        });
        return;
    }
    if let Ok(generated) =
        precompute_missing_default_theme_thumbnails(&options.themes_dir, &options.xdg)
    {
        if generated > 0 {
            planned.push(PlannedFix {
                id: "precompute_theme_thumbs".to_owned(),
                category: "themes".to_owned(),
                description: format!(
                    "Precomputed {generated} missing theme cover thumbnail(s) in cache"
                ),
                target: options.xdg.cache_dir().display().to_string(),
                status: "ok".to_owned(),
            });
        } else {
            checks_ok.push("theme_thumbnails: all cover thumbnails present".to_owned());
        }
    }
}

fn check_systemd_user_units(
    options: &DoctorFixOptions,
    checks_ok: &mut Vec<String>,
    manual_hints: &mut Vec<String>,
) {
    let systemd_dir = options.config_home.join("systemd/user");
    for unit in ["aetherd.service", "aether-shell.service"] {
        let path = systemd_dir.join(unit);
        if path.is_file() {
            checks_ok.push(format!("systemd_unit: {unit} present"));
        } else {
            manual_hints.push(format!(
                "Missing user unit {unit}: run './packaging/aether-setup.sh --apply --skip-build' to install it."
            ));
        }
    }
}

fn apply_single_fix(options: &DoctorFixOptions, fix: &PlannedFix) -> Result<(), CliError> {
    if fix.category == "xdg" {
        let path = Path::new(&fix.target);
        fs::create_dir_all(path).map_err(|source| CliError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        return Ok(());
    }

    if fix.id == "repair_onboarding_json" {
        let path = Path::new(&fix.target);
        if path.exists() {
            let backup = PathBuf::from(format!("{}.aether.bak", path.display()));
            fs::copy(path, &backup).map_err(|source| CliError::Io {
                path: backup,
                source,
            })?;
        }
        write_atomic(path, br#"{"onboarding_completed":false}"#)?;
        return Ok(());
    }

    if fix.id.starts_with("clean_broken_cursor:") {
        let path = Path::new(&fix.target);
        if let Ok(meta) = fs::symlink_metadata(path)
            && meta.file_type().is_symlink()
            && !path.exists()
        {
            fs::remove_file(path).map_err(|source| CliError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        }
        return Ok(());
    }

    if fix.id == "sync_app_integrations" {
        let path_env = std::env::var("PATH").unwrap_or_default();
        let _ = sync_app_integrations_in(&options.config_home, &options.xdg, &path_env)?;
        return Ok(());
    }

    Ok(())
}

fn prompt_yes_no(description: &str) -> Result<bool, CliError> {
    print!("[doctor --fix] Apply '{description}'? [y/N]: ");
    io::stdout().flush().map_err(|source| CliError::Io {
        path: PathBuf::from("stdout"),
        source,
    })?;
    let mut line = String::new();
    let _ = io::stdin()
        .read_line(&mut line)
        .map_err(|source| CliError::Io {
            path: PathBuf::from("stdin"),
            source,
        })?;
    let normalized = line.trim().to_ascii_lowercase();
    Ok(matches!(
        normalized.as_str(),
        "y" | "yes" | "s" | "si" | "sí"
    ))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use aether_core::XdgPaths;

    use super::{DoctorFixOptions, run_doctor_fix};
    use crate::client::CliError;

    static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn make_temp_env() -> Result<(PathBuf, DoctorFixOptions), CliError> {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("aether-doctor-fix-{}-{seq}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let state = root.join("state");
        let cache = root.join("cache");
        let config = root.join("config");
        let data = root.join("data");
        fs::create_dir_all(state.join("aether")).map_err(|source| CliError::Io {
            path: state.join("aether"),
            source,
        })?;
        fs::create_dir_all(data.join("icons")).map_err(|source| CliError::Io {
            path: data.join("icons"),
            source,
        })?;

        let opts = DoctorFixOptions {
            dry_run: true,
            assume_yes: true,
            themes_dir: root.join("no-themes"),
            config_home: config,
            data_home: data,
            xdg: XdgPaths::from_roots(state, cache),
        };
        Ok((root, opts))
    }

    #[test]
    fn dry_run_plans_repairs_without_mutating_and_yes_is_idempotent() -> Result<(), CliError> {
        let (root, mut opts) = make_temp_env()?;
        let onboarding = super::state_aether_dir(&opts.xdg).join("onboarding.json");
        fs::write(&onboarding, b"{not-json").map_err(|source| CliError::Io {
            path: onboarding.clone(),
            source,
        })?;
        let broken_link = opts.data_home.join("icons/aether-broken");
        symlink("/nonexistent/cursor/target", &broken_link).map_err(|source| CliError::Io {
            path: broken_link.clone(),
            source,
        })?;

        let dry = run_doctor_fix(&opts)?;
        assert!(dry.dry_run);
        assert!(dry.applied_fixes.is_empty());
        assert!(
            dry.planned_fixes
                .iter()
                .any(|f| f.id == "repair_onboarding_json")
        );
        assert!(
            dry.planned_fixes
                .iter()
                .any(|f| f.id == "clean_broken_cursor:aether-broken")
        );
        assert!(!opts.xdg.state_generated_dir().exists());

        opts.dry_run = false;
        let applied = run_doctor_fix(&opts)?;
        assert!(!applied.applied_fixes.is_empty());
        assert!(opts.xdg.state_generated_dir().is_dir());
        assert!(PathBuf::from(format!("{}.aether.bak", onboarding.display())).is_file());
        let fixed_json = fs::read_to_string(&onboarding).map_err(|source| CliError::Io {
            path: onboarding.clone(),
            source,
        })?;
        assert!(serde_json::from_str::<serde_json::Value>(&fixed_json).is_ok());
        assert!(fs::symlink_metadata(&broken_link).is_err());

        let second = run_doctor_fix(&opts)?;
        assert!(
            !second
                .planned_fixes
                .iter()
                .any(|f| f.id == "repair_onboarding_json"
                    || f.category == "xdg"
                    || f.category == "cursor")
        );

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
