use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use aether_core::{
    XdgPaths, inspect_app_integrations_in, precompute_missing_default_theme_thumbnails,
    sync_app_integrations_in, write_atomic,
};
use aether_protocol::{CursorThemeSource, IpcCommand, IpcEventPayload, IpcRequest};

use crate::client::{CliError, send_ipc_request};
use crate::doctor_diag::{
    CursorProbeContext, DoctorDiagnostics, RUNTIME_DIR_EXPECTED_MODE, RUNTIME_SOCKET_EXPECTED_MODE,
    default_index_theme_path_for, evaluate_doctor_diagnostics, expected_index_theme_content,
    is_safe_runtime_dir_to_chmod, query_notification_bus_owner_comm,
    resolve_expected_cursor_from_state, scan_running_notification_comms,
};

#[derive(Debug, Clone)]
pub struct DoctorFixOptions {
    pub dry_run: bool,
    pub assume_yes: bool,
    pub themes_dir: PathBuf,
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    pub home_dir: Option<PathBuf>,
    pub socket_path: Option<PathBuf>,
    pub daemon_online: bool,
    pub expected_cursor_theme: String,
    pub cursor_theme_source: CursorThemeSource,
    pub hyprcursor_env: Option<String>,
    pub xcursor_env: Option<String>,
    pub notification_bus_owner: Option<String>,
    pub running_notification_comms: Vec<String>,
    pub xdg: XdgPaths,
}

impl DoctorFixOptions {
    pub async fn from_env_with_ipc(
        dry_run: bool,
        assume_yes: bool,
        socket_path: &Path,
    ) -> Result<Self, CliError> {
        let xdg = XdgPaths::from_env()?;
        let home_dir = std::env::var_os("HOME").map(PathBuf::from);
        let config_home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir.as_ref().map(|h| h.join(".config")))
            .unwrap_or_else(|| PathBuf::from(".config"));
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir.as_ref().map(|h| h.join(".local/share")))
            .unwrap_or_else(|| PathBuf::from(".local/share"));
        let live_state =
            match send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await {
                Ok(reply) => match reply.payload {
                    IpcEventPayload::FullStateSnapshot { state } => Some(*state),
                    _ => None,
                },
                Err(_) => None,
            };
        let daemon_online = live_state.is_some();
        let (expected_cursor_theme, cursor_theme_source) =
            resolve_expected_cursor_from_state(live_state.as_ref(), &xdg);
        let notification_bus_owner = query_notification_bus_owner_comm().await;
        let running_notification_comms = scan_running_notification_comms();
        Ok(Self {
            dry_run,
            assume_yes,
            themes_dir: PathBuf::from("themes"),
            config_home,
            data_home,
            home_dir,
            socket_path: Some(socket_path.to_path_buf()),
            daemon_online,
            expected_cursor_theme,
            cursor_theme_source,
            hyprcursor_env: std::env::var("HYPRCURSOR_THEME").ok(),
            xcursor_env: std::env::var("XCURSOR_THEME").ok(),
            notification_bus_owner,
            running_notification_comms,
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
    pub diagnostics: Option<DoctorDiagnostics>,
}

impl DoctorFixReport {
    pub fn to_json(&self) -> serde_json::Value {
        let mut obj = serde_json::json!({
            "dry_run": self.dry_run,
            "checks_ok": self.checks_ok,
            "planned_fixes": self.planned_fixes.iter().map(PlannedFix::to_json).collect::<Vec<_>>(),
            "applied_fixes": self.applied_fixes.iter().map(PlannedFix::to_json).collect::<Vec<_>>(),
            "skipped_fixes": self.skipped_fixes.iter().map(PlannedFix::to_json).collect::<Vec<_>>(),
            "manual_hints": self.manual_hints,
        });
        if let Some(diag) = &self.diagnostics
            && let Some(map) = obj.as_object_mut()
        {
            map.insert("diagnostics".to_owned(), diag.to_json());
        }
        obj
    }
}

fn state_aether_dir(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir().parent().map_or_else(
        || xdg.state_generated_dir().to_path_buf(),
        Path::to_path_buf,
    )
}

fn collect_doctor_fix_plan(
    options: &DoctorFixOptions,
) -> (
    Vec<String>,
    Vec<PlannedFix>,
    Vec<String>,
    Option<DoctorDiagnostics>,
) {
    let mut checks_ok = Vec::new();
    let mut planned = Vec::new();
    let mut manual_hints = Vec::new();

    check_xdg_dirs(options, &mut checks_ok, &mut planned);
    check_onboarding_json(options, &mut checks_ok, &mut planned);
    check_broken_cursor_aliases(options, &mut checks_ok, &mut planned);
    let diagnostics = build_diagnostics(options);
    if let Some(ref diag) = diagnostics {
        check_cursor_boot_health(
            options,
            diag,
            &mut checks_ok,
            &mut planned,
            &mut manual_hints,
        );
        check_runtime_permissions(diag, &mut checks_ok, &mut planned);
        check_notification_conflicts(diag, &mut checks_ok, &mut manual_hints);
    }
    check_app_integrations(options, &mut checks_ok, &mut planned);
    check_theme_thumbnails(options, &mut checks_ok, &mut planned);
    check_systemd_user_units(options, &mut checks_ok, &mut manual_hints);

    (checks_ok, planned, manual_hints, diagnostics)
}

#[cfg(test)]
pub fn run_doctor_fix(options: &DoctorFixOptions) -> Result<DoctorFixReport, CliError> {
    let (checks_ok, planned, manual_hints, diagnostics) = collect_doctor_fix_plan(options);
    let mut applied = Vec::new();
    let mut skipped = Vec::new();

    if options.dry_run {
        return Ok(DoctorFixReport {
            dry_run: true,
            checks_ok,
            planned_fixes: planned,
            applied_fixes: applied,
            skipped_fixes: skipped,
            manual_hints,
            diagnostics,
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
        diagnostics,
    })
}

pub async fn run_doctor_fix_with_ipc(
    options: &DoctorFixOptions,
    socket_path: &Path,
) -> Result<DoctorFixReport, CliError> {
    let (checks_ok, planned, manual_hints, diagnostics) = collect_doctor_fix_plan(options);
    let mut applied = Vec::new();
    let mut skipped = Vec::new();

    if options.dry_run {
        return Ok(DoctorFixReport {
            dry_run: true,
            checks_ok,
            planned_fixes: planned,
            applied_fixes: applied,
            skipped_fixes: skipped,
            manual_hints,
            diagnostics,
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
        if fix.id == "hydrate_cursor_boot" && options.daemon_online {
            let req = IpcRequest::new(IpcCommand::SetCursorTheme {
                source: options.cursor_theme_source.clone(),
            });
            if send_ipc_request(socket_path, &req).await.is_err() {
                apply_single_fix(options, &fix)?;
            }
        } else {
            apply_single_fix(options, &fix)?;
        }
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
        diagnostics,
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

fn build_diagnostics(options: &DoctorFixOptions) -> Option<DoctorDiagnostics> {
    let socket_path = options.socket_path.as_deref()?;
    let cursor_ctx = CursorProbeContext {
        expected_theme: options.expected_cursor_theme.clone(),
        index_theme_path: default_index_theme_path_for(options.home_dir.as_deref()),
        hyprcursor_env: options.hyprcursor_env.clone(),
        xcursor_env: options.xcursor_env.clone(),
        home_dir: options.home_dir.clone(),
        data_home: options.data_home.clone(),
    };
    Some(evaluate_doctor_diagnostics(
        socket_path,
        &cursor_ctx,
        options.notification_bus_owner.as_deref(),
        &options.running_notification_comms,
    ))
}

fn check_cursor_boot_health(
    options: &DoctorFixOptions,
    diag: &DoctorDiagnostics,
    checks_ok: &mut Vec<String>,
    planned: &mut Vec<PlannedFix>,
    manual_hints: &mut Vec<String>,
) {
    let cursor = &diag.cursor_boot;
    if cursor.healthy {
        checks_ok.push(format!(
            "cursor_boot: ok (theme={}, env synced, directory present)",
            cursor.expected_theme
        ));
        return;
    }
    if !cursor.cursor_dir_exists {
        manual_hints.push(format!(
            "Cursor theme directory '{}' not found under XDG_DATA_HOME/icons, ~/.icons, or /usr/share/icons.",
            cursor.expected_theme
        ));
    }
    let needs_index_write = !cursor.index_theme_matches;
    let needs_live_hydration = !cursor.env_matches && options.daemon_online;
    if needs_index_write || needs_live_hydration {
        let target = default_index_theme_path_for(options.home_dir.as_deref()).map_or_else(
            || cursor.expected_theme.clone(),
            |p| p.display().to_string(),
        );
        let description = if options.daemon_online {
            format!(
                "Re-hydrate cursor '{}' over IPC and sync ~/.icons/default/index.theme",
                cursor.expected_theme
            )
        } else {
            format!(
                "Write default cursor theme '{}' atomically to {target}",
                cursor.expected_theme
            )
        };
        planned.push(PlannedFix {
            id: "hydrate_cursor_boot".to_owned(),
            category: "cursor".to_owned(),
            description,
            target,
            status: "planned".to_owned(),
        });
    } else if !cursor.env_matches {
        manual_hints.push(format!(
            "Export HYPRCURSOR_THEME={} and XCURSOR_THEME={} or restart aetherd.service to sync session environment.",
            cursor.expected_theme, cursor.expected_theme
        ));
    }
}

fn check_runtime_permissions(
    diag: &DoctorDiagnostics,
    checks_ok: &mut Vec<String>,
    planned: &mut Vec<PlannedFix>,
) {
    let perm = &diag.runtime_permissions;
    if perm.runtime_dir_ok {
        checks_ok.push(format!(
            "runtime_dir_permissions: ok ({})",
            perm.runtime_dir_mode.as_deref().unwrap_or("absent")
        ));
    } else if is_safe_runtime_dir_to_chmod(Path::new(&perm.runtime_dir)) {
        planned.push(PlannedFix {
            id: "chmod_runtime_dir".to_owned(),
            category: "security".to_owned(),
            description: format!(
                "Restrict runtime directory {} permissions from {} to 0700",
                perm.runtime_dir,
                perm.runtime_dir_mode.as_deref().unwrap_or("unknown")
            ),
            target: perm.runtime_dir.clone(),
            status: "planned".to_owned(),
        });
    }
    if perm.socket_ok {
        checks_ok.push(format!(
            "runtime_socket_permissions: ok ({})",
            perm.socket_mode.as_deref().unwrap_or("absent")
        ));
    } else {
        planned.push(PlannedFix {
            id: "chmod_runtime_socket".to_owned(),
            category: "security".to_owned(),
            description: format!(
                "Restrict runtime socket {} permissions from {} to 0600",
                perm.socket_path,
                perm.socket_mode.as_deref().unwrap_or("unknown")
            ),
            target: perm.socket_path.clone(),
            status: "planned".to_owned(),
        });
    }
}

fn check_notification_conflicts(
    diag: &DoctorDiagnostics,
    checks_ok: &mut Vec<String>,
    manual_hints: &mut Vec<String>,
) {
    if diag.notifications.healthy {
        checks_ok.push("notifications: no conflicting notification daemons detected".to_owned());
        return;
    }
    for conflict in &diag.notifications.conflicts {
        manual_hints.push(format!(
            "Conflicting notification daemon '{}' ({}): run '{}'",
            conflict.daemon, conflict.source, conflict.mask_command
        ));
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

    if fix.id == "hydrate_cursor_boot" {
        if let Some(index_path) = default_index_theme_path_for(options.home_dir.as_deref()) {
            let content = expected_index_theme_content(&options.expected_cursor_theme);
            write_atomic(&index_path, content.as_bytes())?;
        }
        return Ok(());
    }

    if fix.id == "chmod_runtime_dir" {
        let path = Path::new(&fix.target);
        if is_safe_runtime_dir_to_chmod(path) {
            let perms = fs::Permissions::from_mode(RUNTIME_DIR_EXPECTED_MODE);
            fs::set_permissions(path, perms).map_err(|source| CliError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        }
        return Ok(());
    }

    if fix.id == "chmod_runtime_socket" {
        let path = Path::new(&fix.target);
        if path.exists() {
            let perms = fs::Permissions::from_mode(RUNTIME_SOCKET_EXPECTED_MODE);
            fs::set_permissions(path, perms).map_err(|source| CliError::Io {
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

        let runtime_dir = root.join("runtime/aether");
        fs::create_dir_all(&runtime_dir).map_err(|source| CliError::Io {
            path: runtime_dir.clone(),
            source,
        })?;
        let opts = DoctorFixOptions {
            dry_run: true,
            assume_yes: true,
            themes_dir: root.join("no-themes"),
            config_home: config,
            data_home: data,
            home_dir: Some(root.join("home")),
            socket_path: Some(runtime_dir.join("aetherd.sock")),
            daemon_online: false,
            expected_cursor_theme: aether_core::DEFAULT_FALLBACK_CURSOR_THEME.to_owned(),
            cursor_theme_source: super::CursorThemeSource::ThemeDefault,
            hyprcursor_env: Some(aether_core::DEFAULT_FALLBACK_CURSOR_THEME.to_owned()),
            xcursor_env: Some(aether_core::DEFAULT_FALLBACK_CURSOR_THEME.to_owned()),
            notification_bus_owner: None,
            running_notification_comms: Vec::new(),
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

    fn setup_degraded_cursor_and_runtime(
        opts: &mut DoctorFixOptions,
    ) -> Result<(PathBuf, PathBuf, PathBuf), CliError> {
        use std::os::unix::fs::PermissionsExt;

        let home = opts.home_dir.clone().ok_or_else(|| CliError::Io {
            path: PathBuf::from("home"),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "missing home"),
        })?;
        let index_path = home.join(".icons/default/index.theme");
        let parent = index_path.parent().ok_or_else(|| CliError::Io {
            path: index_path.clone(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "missing parent"),
        })?;
        fs::create_dir_all(parent).map_err(|source| CliError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
        fs::write(&index_path, b"[Icon Theme]\nInherits=WrongTheme\n").map_err(|source| {
            CliError::Io {
                path: index_path.clone(),
                source,
            }
        })?;
        let sock_path = opts.socket_path.clone().ok_or_else(|| CliError::Io {
            path: PathBuf::from("socket"),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "missing socket"),
        })?;
        let runtime_dir = sock_path
            .parent()
            .ok_or_else(|| CliError::Io {
                path: sock_path.clone(),
                source: std::io::Error::new(std::io::ErrorKind::NotFound, "missing runtime dir"),
            })?
            .to_path_buf();
        fs::write(&sock_path, b"").map_err(|source| CliError::Io {
            path: sock_path.clone(),
            source,
        })?;
        fs::set_permissions(&runtime_dir, fs::Permissions::from_mode(0o755)).map_err(|source| {
            CliError::Io {
                path: runtime_dir.clone(),
                source,
            }
        })?;
        fs::set_permissions(&sock_path, fs::Permissions::from_mode(0o644)).map_err(|source| {
            CliError::Io {
                path: sock_path.clone(),
                source,
            }
        })?;
        opts.expected_cursor_theme = "Bibata-Modern-Ice".to_owned();
        opts.hyprcursor_env = Some("Bibata-Modern-Ice".to_owned());
        opts.xcursor_env = Some("Bibata-Modern-Ice".to_owned());
        opts.notification_bus_owner = Some("dunst".to_owned());
        let cursor_dir = opts.data_home.join("icons/Bibata-Modern-Ice");
        fs::create_dir_all(&cursor_dir).map_err(|source| CliError::Io {
            path: cursor_dir,
            source,
        })?;
        Ok((index_path, runtime_dir, sock_path))
    }

    fn read_mode(path: &std::path::Path) -> Result<u32, CliError> {
        use std::os::unix::fs::PermissionsExt;

        let meta = fs::metadata(path).map_err(|source| CliError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(meta.permissions().mode() & 0o777)
    }

    #[test]
    fn doctor_fix_dry_run_is_non_mutating_and_reports_conflicts() -> Result<(), CliError> {
        let (root, mut opts) = make_temp_env()?;
        let (index_path, runtime_dir, _) = setup_degraded_cursor_and_runtime(&mut opts)?;
        let dry = run_doctor_fix(&opts)?;
        assert!(dry.dry_run);
        assert!(dry.applied_fixes.is_empty());
        for expected_id in [
            "hydrate_cursor_boot",
            "chmod_runtime_dir",
            "chmod_runtime_socket",
        ] {
            assert!(dry.planned_fixes.iter().any(|f| f.id == expected_id));
        }
        assert!(
            dry.manual_hints
                .iter()
                .any(|h| h.contains("systemctl --user mask --now dunst.service"))
        );
        let unchanged = fs::read_to_string(&index_path).map_err(|source| CliError::Io {
            path: index_path,
            source,
        })?;
        assert!(unchanged.contains("WrongTheme"));
        assert_eq!(read_mode(&runtime_dir)?, 0o755);
        let dry_json = dry.to_json();
        assert_eq!(dry_json["diagnostics"]["cursor_boot"]["healthy"], false);
        assert_eq!(
            dry_json["diagnostics"]["runtime_permissions"]["healthy"],
            false
        );
        assert_eq!(dry_json["diagnostics"]["notifications"]["healthy"], false);
        let _ = fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn doctor_fix_repairs_cursor_index_and_runtime_modes_non_destructively() -> Result<(), CliError>
    {
        let (root, mut opts) = make_temp_env()?;
        let (index_path, runtime_dir, sock_path) = setup_degraded_cursor_and_runtime(&mut opts)?;
        opts.dry_run = false;
        let applied = run_doctor_fix(&opts)?;
        for expected_id in [
            "hydrate_cursor_boot",
            "chmod_runtime_dir",
            "chmod_runtime_socket",
        ] {
            assert!(applied.applied_fixes.iter().any(|f| f.id == expected_id));
        }
        let updated = fs::read_to_string(&index_path).map_err(|source| CliError::Io {
            path: index_path,
            source,
        })?;
        assert_eq!(updated, "[Icon Theme]\nInherits=Bibata-Modern-Ice\n");
        assert_eq!(read_mode(&runtime_dir)?, 0o700);
        assert_eq!(read_mode(&sock_path)?, 0o600);
        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
