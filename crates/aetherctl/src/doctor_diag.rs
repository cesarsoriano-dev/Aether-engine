use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    DEFAULT_FALLBACK_CURSOR_THEME, XdgPaths, format_default_index_theme,
    sanitize_cursor_theme_token,
};
use aether_protocol::{ActiveState, CursorThemeSource};
use tokio::process::Command;

pub const RUNTIME_DIR_EXPECTED_MODE: u32 = 0o700;
pub const RUNTIME_SOCKET_EXPECTED_MODE: u32 = 0o600;
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const CONFLICTING_NOTIFICATION_DAEMONS: &[(&str, &str)] = &[
    ("dunst", "dunst.service"),
    ("swaync", "swaync.service"),
    ("mako", "mako.service"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorBootHealth {
    pub expected_theme: String,
    pub index_theme_inherits: Option<String>,
    pub index_theme_matches: bool,
    pub hyprcursor_env: Option<String>,
    pub xcursor_env: Option<String>,
    pub env_matches: bool,
    pub cursor_dir_exists: bool,
    pub healthy: bool,
}

impl CursorBootHealth {
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "expected_theme": self.expected_theme,
            "index_theme_inherits": self.index_theme_inherits,
            "index_theme_matches": self.index_theme_matches,
            "hyprcursor_env": self.hyprcursor_env,
            "xcursor_env": self.xcursor_env,
            "env_matches": self.env_matches,
            "cursor_dir_exists": self.cursor_dir_exists,
            "healthy": self.healthy,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePermissionsHealth {
    pub runtime_dir: String,
    pub runtime_dir_mode: Option<String>,
    pub runtime_dir_ok: bool,
    pub socket_path: String,
    pub socket_mode: Option<String>,
    pub socket_ok: bool,
    pub healthy: bool,
}

impl RuntimePermissionsHealth {
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "runtime_dir": self.runtime_dir,
            "runtime_dir_mode": self.runtime_dir_mode,
            "runtime_dir_ok": self.runtime_dir_ok,
            "socket_path": self.socket_path,
            "socket_mode": self.socket_mode,
            "socket_ok": self.socket_ok,
            "healthy": self.healthy,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationConflict {
    pub daemon: String,
    pub unit: String,
    pub source: String,
    pub mask_command: String,
}

impl NotificationConflict {
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "daemon": self.daemon,
            "unit": self.unit,
            "source": self.source,
            "mask_command": self.mask_command,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationHealth {
    pub bus_owner: Option<String>,
    pub conflicts: Vec<NotificationConflict>,
    pub healthy: bool,
}

impl NotificationHealth {
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "bus_owner": self.bus_owner,
            "conflicts": self.conflicts.iter().map(NotificationConflict::to_json).collect::<Vec<_>>(),
            "healthy": self.healthy,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorDiagnostics {
    pub cursor_boot: CursorBootHealth,
    pub runtime_permissions: RuntimePermissionsHealth,
    pub notifications: NotificationHealth,
}

impl DoctorDiagnostics {
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "cursor_boot": self.cursor_boot.to_json(),
            "runtime_permissions": self.runtime_permissions.to_json(),
            "notifications": self.notifications.to_json(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct CursorProbeContext {
    pub expected_theme: String,
    pub index_theme_path: Option<PathBuf>,
    pub hyprcursor_env: Option<String>,
    pub xcursor_env: Option<String>,
    pub home_dir: Option<PathBuf>,
    pub data_home: PathBuf,
}

#[must_use]
pub fn parse_index_theme_inherits(content: &str) -> Option<String> {
    let mut in_icon_section = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_icon_section = trimmed == "[Icon Theme]";
            continue;
        }
        if !in_icon_section {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=')
            && key.trim() == "Inherits"
        {
            let first = value.split(',').next().map(str::trim).unwrap_or_default();
            if !first.is_empty() {
                return Some(first.to_owned());
            }
        }
    }
    None
}

#[must_use]
pub fn evaluate_cursor_boot_health(
    expected_theme: &str,
    index_theme_content: Option<&str>,
    hyprcursor_env: Option<&str>,
    xcursor_env: Option<&str>,
    cursor_dir_exists: bool,
) -> CursorBootHealth {
    let expected = sanitize_cursor_theme_token(expected_theme);
    let inherits = index_theme_content.and_then(parse_index_theme_inherits);
    let index_theme_matches = inherits.as_deref() == Some(expected.as_str());
    let hypr = non_empty_trimmed(hyprcursor_env);
    let xcur = non_empty_trimmed(xcursor_env);
    let env_matches =
        hypr.as_deref() == Some(expected.as_str()) && xcur.as_deref() == Some(expected.as_str());
    let healthy = index_theme_matches && env_matches && cursor_dir_exists;
    CursorBootHealth {
        expected_theme: expected,
        index_theme_inherits: inherits,
        index_theme_matches,
        hyprcursor_env: hypr,
        xcursor_env: xcur,
        env_matches,
        cursor_dir_exists,
        healthy,
    }
}

#[must_use]
pub fn evaluate_runtime_permissions(
    socket_path: &Path,
    dir_mode: Option<u32>,
    socket_mode: Option<u32>,
) -> RuntimePermissionsHealth {
    let runtime_dir = socket_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .display()
        .to_string();
    let dir_masked = dir_mode.map(|mode| mode & 0o777);
    let sock_masked = socket_mode.map(|mode| mode & 0o777);
    let runtime_dir_ok = dir_masked.is_none_or(|mode| mode == RUNTIME_DIR_EXPECTED_MODE);
    let socket_ok = sock_masked.is_none_or(|mode| mode == RUNTIME_SOCKET_EXPECTED_MODE);
    RuntimePermissionsHealth {
        runtime_dir,
        runtime_dir_mode: dir_masked.map(|mode| format!("{mode:04o}")),
        runtime_dir_ok,
        socket_path: socket_path.display().to_string(),
        socket_mode: sock_masked.map(|mode| format!("{mode:04o}")),
        socket_ok,
        healthy: runtime_dir_ok && socket_ok,
    }
}

#[must_use]
pub fn classify_notification_conflicts(
    bus_owner: Option<&str>,
    running_comms: &[String],
) -> NotificationHealth {
    let normalized_owner = non_empty_trimmed(bus_owner);
    let mut conflicts = Vec::new();
    for &(daemon, unit) in CONFLICTING_NOTIFICATION_DAEMONS {
        let owns_bus = normalized_owner.as_deref().is_some_and(|owner| {
            owner.eq_ignore_ascii_case(daemon) || owner.to_ascii_lowercase().contains(daemon)
        });
        let process_running = running_comms
            .iter()
            .any(|comm| comm.trim().eq_ignore_ascii_case(daemon));
        if owns_bus || process_running {
            let source = if owns_bus {
                "dbus_owner".to_owned()
            } else {
                "running_process".to_owned()
            };
            conflicts.push(NotificationConflict {
                daemon: daemon.to_owned(),
                unit: unit.to_owned(),
                source,
                mask_command: format!("systemctl --user mask --now {unit}"),
            });
        }
    }
    let healthy = conflicts.is_empty();
    NotificationHealth {
        bus_owner: normalized_owner,
        conflicts,
        healthy,
    }
}

#[must_use]
pub fn default_index_theme_path_for(home_dir: Option<&Path>) -> Option<PathBuf> {
    home_dir.map(|home| home.join(".icons/default/index.theme"))
}

#[must_use]
pub fn expected_index_theme_content(expected_theme: &str) -> String {
    format_default_index_theme(expected_theme)
}

#[must_use]
pub fn cursor_theme_dir_exists(
    theme_name: &str,
    home_dir: Option<&Path>,
    data_home: &Path,
) -> bool {
    let safe_theme = sanitize_cursor_theme_token(theme_name);
    let mut roots = vec![data_home.join("icons")];
    if let Some(home) = home_dir {
        roots.push(home.join(".icons"));
    }
    roots.push(PathBuf::from("/usr/share/icons"));
    roots
        .into_iter()
        .any(|root| root.join(&safe_theme).is_dir())
}

#[must_use]
pub fn read_unix_mode(path: &Path) -> Option<u32> {
    fs::metadata(path)
        .ok()
        .map(|meta| meta.permissions().mode() & 0o777)
}

#[must_use]
pub fn is_safe_runtime_dir_to_chmod(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    if matches!(
        dir.to_str(),
        Some("/" | "/tmp" | "/var/tmp" | "/run" | "/home")
    ) {
        return false;
    }
    true
}

#[must_use]
pub fn resolve_expected_cursor_from_state(
    live_state: Option<&ActiveState>,
    xdg: &XdgPaths,
) -> (String, CursorThemeSource) {
    if let Some(state) = live_state {
        let resolved = sanitize_cursor_theme_token(&state.resolved_cursor_theme);
        return (resolved, state.cursor_theme_source.clone());
    }
    if let Ok(raw) = fs::read_to_string(xdg.active_state_path())
        && let Ok(state) = serde_json::from_str::<ActiveState>(&raw)
    {
        let resolved = sanitize_cursor_theme_token(&state.resolved_cursor_theme);
        return (resolved, state.cursor_theme_source);
    }
    (
        DEFAULT_FALLBACK_CURSOR_THEME.to_owned(),
        CursorThemeSource::ThemeDefault,
    )
}

#[must_use]
pub fn scan_running_notification_comms() -> Vec<String> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(entry.path().join("comm")) {
            let comm = raw.trim();
            if CONFLICTING_NOTIFICATION_DAEMONS
                .iter()
                .any(|&(daemon, _)| comm.eq_ignore_ascii_case(daemon))
            {
                let owned = comm.to_owned();
                if !found.contains(&owned) {
                    found.push(owned);
                }
            }
        }
    }
    found.sort();
    found
}

pub async fn query_notification_bus_owner_comm() -> Option<String> {
    let owner = call_busctl_string(&[
        "--user",
        "--json=short",
        "call",
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "GetNameOwner",
        "s",
        "org.freedesktop.Notifications",
    ])
    .await?;
    let pid = call_busctl_u32(&[
        "--user",
        "--json=short",
        "call",
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "GetConnectionUnixProcessID",
        "s",
        owner.as_str(),
    ])
    .await;
    if let Some(pid_num) = pid
        && let Ok(comm) = fs::read_to_string(format!("/proc/{pid_num}/comm"))
    {
        let trimmed = comm.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_owned());
        }
    }
    Some(owner)
}

#[must_use]
pub fn evaluate_doctor_diagnostics(
    socket_path: &Path,
    cursor: &CursorProbeContext,
    bus_owner: Option<&str>,
    running_comms: &[String],
) -> DoctorDiagnostics {
    let index_content = cursor
        .index_theme_path
        .as_deref()
        .and_then(|path| fs::read_to_string(path).ok());
    let dir_exists = cursor_theme_dir_exists(
        &cursor.expected_theme,
        cursor.home_dir.as_deref(),
        &cursor.data_home,
    );
    let cursor_boot = evaluate_cursor_boot_health(
        &cursor.expected_theme,
        index_content.as_deref(),
        cursor.hyprcursor_env.as_deref(),
        cursor.xcursor_env.as_deref(),
        dir_exists,
    );
    let dir_mode = socket_path.parent().and_then(read_unix_mode);
    let socket_mode = read_unix_mode(socket_path);
    let runtime_permissions = evaluate_runtime_permissions(socket_path, dir_mode, socket_mode);
    let notifications = classify_notification_conflicts(bus_owner, running_comms);
    DoctorDiagnostics {
        cursor_boot,
        runtime_permissions,
        notifications,
    }
}

fn non_empty_trimmed(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|val| !val.is_empty())
        .map(ToOwned::to_owned)
}

async fn run_busctl_json(args: &[&str]) -> Option<serde_json::Value> {
    let mut cmd = Command::new("busctl");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(PROBE_TIMEOUT, cmd.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}

async fn call_busctl_string(args: &[&str]) -> Option<String> {
    let json = run_busctl_json(args).await?;
    json.get("data")
        .and_then(serde_json::Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(serde_json::Value::as_str)
        .map(ToOwned::to_owned)
}

async fn call_busctl_u32(args: &[&str]) -> Option<u32> {
    let json = run_busctl_json(args).await?;
    json.get("data")
        .and_then(serde_json::Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_boot_health_distinguishes_healthy_and_degraded_states() {
        let valid_ini = "[Icon Theme]\nName=Default\nInherits=Bibata-Modern-Ice\n";
        let healthy = evaluate_cursor_boot_health(
            "Bibata-Modern-Ice",
            Some(valid_ini),
            Some("Bibata-Modern-Ice"),
            Some("Bibata-Modern-Ice"),
            true,
        );
        assert!(healthy.healthy);
        assert!(healthy.index_theme_matches);
        assert!(healthy.env_matches);
        assert!(healthy.cursor_dir_exists);

        let degraded = evaluate_cursor_boot_health(
            "Bibata-Modern-Ice",
            Some("[Icon Theme]\nInherits=Adwaita\n"),
            None,
            Some("Adwaita"),
            false,
        );
        assert!(!degraded.healthy);
        assert!(!degraded.index_theme_matches);
        assert!(!degraded.env_matches);
        assert!(!degraded.cursor_dir_exists);
        assert_eq!(degraded.index_theme_inherits.as_deref(), Some("Adwaita"));
    }

    #[test]
    fn runtime_permissions_and_notification_conflicts_are_classified_cleanly() {
        let sock = Path::new("/run/user/1000/aether/aetherd.sock");
        let ok = evaluate_runtime_permissions(sock, Some(0o700), Some(0o600));
        assert!(ok.healthy);
        assert_eq!(ok.runtime_dir_mode.as_deref(), Some("0700"));
        assert_eq!(ok.socket_mode.as_deref(), Some("0600"));

        let bad = evaluate_runtime_permissions(sock, Some(0o755), Some(0o666));
        assert!(!bad.healthy);
        assert!(!bad.runtime_dir_ok);
        assert!(!bad.socket_ok);

        let conflicts = classify_notification_conflicts(
            Some("dunst"),
            &["swaync".to_owned(), "mako".to_owned()],
        );
        assert!(!conflicts.healthy);
        assert_eq!(conflicts.conflicts.len(), 3);
        assert_eq!(
            conflicts.conflicts[0].mask_command,
            "systemctl --user mask --now dunst.service"
        );
        assert_eq!(
            conflicts.conflicts[1].mask_command,
            "systemctl --user mask --now swaync.service"
        );
        assert_eq!(
            conflicts.conflicts[2].mask_command,
            "systemctl --user mask --now mako.service"
        );

        let clean = classify_notification_conflicts(Some("quickshell"), &[]);
        assert!(clean.healthy);
        assert!(clean.conflicts.is_empty());
    }
}
