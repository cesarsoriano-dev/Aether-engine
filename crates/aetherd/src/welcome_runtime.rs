use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    default_ladspa_search_dirs, detect_installed_terminals, detect_installed_theme_ids,
    find_rnnoise_ladspa_plugin, load_theme_registry, scan_installed_file_managers,
    truncate_welcome_capabilities_for_ipc, write_atomic,
};
use aether_protocol::{
    HostCapabilityItem, HostCapabilityStatus, ThemeMode, ThemeSummary, WelcomeCapabilitiesPayload,
    WelcomeThemeEntry,
};
use tokio::process::Command;
use zbus::Connection;

use crate::dev_hud_runtime::resolve_dev_hud_repo_dir_with_override;
use crate::files_clipboard::{resolve_desktop_file, xdg_application_dirs};
use crate::files_phase3::find_executable_in_path;

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

async fn query_notification_bus_owner() -> Option<String> {
    let conn = tokio::time::timeout(PROBE_TIMEOUT, Connection::session())
        .await
        .ok()?
        .ok()?;
    let reply = tokio::time::timeout(
        PROBE_TIMEOUT,
        conn.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetNameOwner",
            &("org.freedesktop.Notifications",),
        ),
    )
    .await
    .ok()?
    .ok()?;
    let owner: String = reply.body().deserialize().ok()?;
    let pid_reply = tokio::time::timeout(
        PROBE_TIMEOUT,
        conn.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetConnectionUnixProcessID",
            &(owner.as_str(),),
        ),
    )
    .await
    .ok()?
    .ok()?;
    let pid: u32 = pid_reply.body().deserialize().ok()?;
    let comm = fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    comm.or(Some(owner))
}

async fn query_upower_reachable() -> bool {
    let Ok(Ok(conn)) = tokio::time::timeout(PROBE_TIMEOUT, Connection::system()).await else {
        return false;
    };
    tokio::time::timeout(
        PROBE_TIMEOUT,
        conn.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &("org.freedesktop.UPower",),
        ),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .and_then(|msg| msg.body().deserialize::<bool>().ok())
    .unwrap_or(false)
}

async fn query_current_xdg_dir_handler() -> Option<String> {
    let xdg_mime = find_executable_in_path("xdg-mime")?;
    let mut cmd = Command::new(xdg_mime);
    cmd.args(["query", "default", "inode/directory"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let out = tokio::time::timeout(PROBE_TIMEOUT, cmd.output())
        .await
        .ok()?
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if val.is_empty() { None } else { Some(val) }
}

fn build_notifications_capability(owner: Option<&str>) -> HostCapabilityItem {
    match owner {
        Some(proc_name) if proc_name.to_ascii_lowercase().contains("quickshell") => {
            HostCapabilityItem {
                id: "notifications".to_owned(),
                category: "notifications".to_owned(),
                status: HostCapabilityStatus::Ready,
                detail: format!("org.freedesktop.Notifications ({proc_name})"),
                hint: None,
            }
        }
        Some(other) => HostCapabilityItem {
            id: "notifications".to_owned(),
            category: "notifications".to_owned(),
            status: HostCapabilityStatus::Attention,
            detail: format!("Owned by {other}"),
            hint: Some(format!(
                "Stop {other} in your user session so Aether owns notifications"
            )),
        },
        None => HostCapabilityItem {
            id: "notifications".to_owned(),
            category: "notifications".to_owned(),
            status: HostCapabilityStatus::OptionalMissing,
            detail: "No active notification daemon detected".to_owned(),
            hint: Some("Restart aether-shell.service to register native notifications".to_owned()),
        },
    }
}

fn build_network_bt_capability(upower_ok: bool) -> HostCapabilityItem {
    let has_nm = find_executable_in_path("nmcli").is_some();
    let has_bt = find_executable_in_path("bluetoothctl").is_some();
    let has_qr = find_executable_in_path("qrencode").is_some();
    let has_wg = find_executable_in_path("wg").is_some();
    let has_ts = find_executable_in_path("tailscale").is_some();
    let mut parts = Vec::new();
    if has_nm {
        parts.push("nmcli");
    }
    if has_bt {
        parts.push("bluetoothctl");
    }
    if upower_ok {
        parts.push("UPower");
    }
    if has_qr {
        parts.push("qrencode");
    }
    if has_wg {
        parts.push("WireGuard");
    }
    if has_ts {
        parts.push("Tailscale");
    }
    let (status, hint) = if has_nm && has_bt && has_qr && upower_ok {
        (HostCapabilityStatus::Ready, None)
    } else if has_nm || has_bt {
        let mut missing = Vec::new();
        if !has_qr {
            missing.push("qrencode (Wi-Fi QR)");
        }
        if !upower_ok {
            missing.push("upower (peripheral battery)");
        }
        let hint_text = if missing.is_empty() {
            None
        } else {
            Some(format!("Optional: {}", missing.join(", ")))
        };
        (HostCapabilityStatus::OptionalMissing, hint_text)
    } else {
        (
            HostCapabilityStatus::Attention,
            Some("Install networkmanager and bluez-utils for Wi-Fi/BT popovers".to_owned()),
        )
    };
    HostCapabilityItem {
        id: "network_bt".to_owned(),
        category: "network_bt".to_owned(),
        status,
        detail: if parts.is_empty() {
            "No network/BT tools found".to_owned()
        } else {
            parts.join(" · ")
        },
        hint,
    }
}

fn build_audio_capability() -> HostCapabilityItem {
    let has_pw =
        find_executable_in_path("pactl").is_some() || find_executable_in_path("pw-dump").is_some();
    let ladspa_env = env::var("LADSPA_PATH").ok();
    let has_rnnoise =
        find_rnnoise_ladspa_plugin(&default_ladspa_search_dirs(ladspa_env.as_deref())).is_some();
    match (has_pw, has_rnnoise) {
        (true, true) => HostCapabilityItem {
            id: "audio".to_owned(),
            category: "audio".to_owned(),
            status: HostCapabilityStatus::Ready,
            detail: "PipeWire · RNNoise LADSPA".to_owned(),
            hint: None,
        },
        (true, false) => HostCapabilityItem {
            id: "audio".to_owned(),
            category: "audio".to_owned(),
            status: HostCapabilityStatus::OptionalMissing,
            detail: "PipeWire ready (RNNoise optional)".to_owned(),
            hint: Some("Install noise-suppression-for-voice for mic RNNoise".to_owned()),
        },
        (false, _) => HostCapabilityItem {
            id: "audio".to_owned(),
            category: "audio".to_owned(),
            status: HostCapabilityStatus::Attention,
            detail: "PipeWire CLI (pactl/pw-dump) not found".to_owned(),
            hint: Some("Install pipewire-pulse / wireplumber".to_owned()),
        },
    }
}

fn build_files_dev_capability() -> HostCapabilityItem {
    let has_gio = find_executable_in_path("gio").is_some();
    let has_rg = find_executable_in_path("rg").is_some();
    let has_ffprobe = find_executable_in_path("ffprobe").is_some();
    let has_archives = find_executable_in_path("tar").is_some()
        || find_executable_in_path("zstd").is_some()
        || find_executable_in_path("7z").is_some();
    let has_containers =
        find_executable_in_path("docker").is_some() || find_executable_in_path("podman").is_some();

    let mut ready = Vec::new();
    let mut optional = Vec::new();
    if has_gio {
        ready.push("gio");
    } else {
        optional.push("glib2 (gio)");
    }
    if has_rg {
        ready.push("rg");
    } else {
        optional.push("ripgrep (fast content search)");
    }
    if has_ffprobe {
        ready.push("ffprobe");
    } else {
        optional.push("ffmpeg/ffprobe (media metadata)");
    }
    if has_archives {
        ready.push("archives");
    } else {
        optional.push("tar/zstd/7z");
    }
    if has_containers {
        ready.push("containers");
    }

    let status = if has_gio && has_rg && has_ffprobe && has_archives {
        HostCapabilityStatus::Ready
    } else if has_gio {
        HostCapabilityStatus::OptionalMissing
    } else {
        HostCapabilityStatus::Attention
    };
    let hint = if optional.is_empty() {
        None
    } else {
        Some(format!("Optional: {}", optional.join(", ")))
    };

    HostCapabilityItem {
        id: "files_dev".to_owned(),
        category: "files_dev".to_owned(),
        status,
        detail: if ready.is_empty() {
            "Core tools missing".to_owned()
        } else {
            ready.join(" · ")
        },
        hint,
    }
}

fn resolve_registry_path(themes_root: &Path) -> Option<PathBuf> {
    let direct = themes_root.join("registry.json");
    if direct.is_file() {
        return Some(direct);
    }
    let fallback = PathBuf::from("/home/lesorius/aether-engine/themes/registry.json");
    if fallback.is_file() {
        return Some(fallback);
    }
    None
}

fn build_welcome_theme_catalog(
    themes_root: &Path,
    installed_summaries: &[ThemeSummary],
) -> Vec<WelcomeThemeEntry> {
    let mut installed_ids: BTreeSet<String> = detect_installed_theme_ids(themes_root);
    let mut summary_map: BTreeMap<&str, &ThemeSummary> = BTreeMap::new();
    for summary in installed_summaries {
        installed_ids.insert(summary.id.as_str().to_owned());
        summary_map.insert(summary.id.as_str(), summary);
    }

    let mut out = Vec::new();
    let mut seen = BTreeSet::new();

    if let Some(reg_path) = resolve_registry_path(themes_root)
        && let Ok(registry) = load_theme_registry(&reg_path)
    {
        for entry in registry.themes {
            let summary = summary_map.get(entry.id.as_str()).copied();
            let installed = installed_ids.contains(&entry.id);
            seen.insert(entry.id.clone());
            out.push(WelcomeThemeEntry {
                id: entry.id,
                name: summary.map_or(entry.name, |s| s.name.clone()),
                mode: summary.map_or(entry.mode, |s| {
                    if matches!(s.mode, ThemeMode::Light) {
                        "light".to_owned()
                    } else {
                        "dark".to_owned()
                    }
                }),
                seed_hex: entry.seed_hex.clone(),
                installed,
                bundle_bytes: entry.bundle_bytes,
                default_wallpaper_thumb: summary.and_then(|s| s.default_wallpaper_thumb.clone()),
                primary_color: summary
                    .and_then(|s| s.primary_color.as_ref().map(|c| c.as_str().to_owned()))
                    .or(Some(entry.seed_hex)),
                secondary_color: summary
                    .and_then(|s| s.secondary_color.as_ref().map(|c| c.as_str().to_owned())),
                tertiary_color: summary
                    .and_then(|s| s.tertiary_color.as_ref().map(|c| c.as_str().to_owned())),
            });
        }
    }

    for summary in installed_summaries {
        let id = summary.id.as_str();
        if !seen.insert(id.to_owned()) {
            continue;
        }
        let seed_hex = summary
            .primary_color
            .as_ref()
            .map_or_else(|| String::from("#64748b"), |c| c.as_str().to_owned());
        out.push(WelcomeThemeEntry {
            id: id.to_owned(),
            name: summary.name.clone(),
            mode: if matches!(summary.mode, ThemeMode::Light) {
                "light".to_owned()
            } else {
                "dark".to_owned()
            },
            seed_hex,
            installed: true,
            bundle_bytes: None,
            default_wallpaper_thumb: summary.default_wallpaper_thumb.clone(),
            primary_color: summary
                .primary_color
                .as_ref()
                .map(|c| c.as_str().to_owned()),
            secondary_color: summary
                .secondary_color
                .as_ref()
                .map(|c| c.as_str().to_owned()),
            tertiary_color: summary
                .tertiary_color
                .as_ref()
                .map(|c| c.as_str().to_owned()),
        });
    }

    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    out
}

pub fn spawn_theme_pack_install_plan(themes_root: PathBuf, theme_ids: Vec<String>) {
    if theme_ids.is_empty() {
        return;
    }
    drop(tokio::spawn(async move {
        let Some(reg_path) = resolve_registry_path(&themes_root) else {
            return;
        };
        let Ok(registry) = load_theme_registry(&reg_path) else {
            return;
        };
        let Some(aetherctl) = find_executable_in_path("aetherctl") else {
            return;
        };
        let url_by_id: BTreeMap<String, String> = registry
            .themes
            .into_iter()
            .filter_map(|t| t.download_url.map(|u| (t.id, u)))
            .collect();
        for theme_id in theme_ids {
            if !url_by_id.contains_key(&theme_id) {
                continue;
            }
            let mut cmd = Command::new(&aetherctl);
            cmd.args(["theme", "fetch", &theme_id, "--install"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            let _ = tokio::time::timeout(Duration::from_secs(120), cmd.status()).await;
        }
    }));
}

pub async fn probe_welcome_capabilities(
    configured_repo: Option<String>,
    themes_root: PathBuf,
    installed_summaries: Vec<ThemeSummary>,
) -> WelcomeCapabilitiesPayload {
    let (notif_owner, upower_ok, current_xdg_dir_handler) = tokio::join!(
        query_notification_bus_owner(),
        query_upower_reachable(),
        query_current_xdg_dir_handler()
    );

    let sync_probe = tokio::task::spawn_blocking(move || {
        let app_dirs = xdg_application_dirs();
        let file_managers = scan_installed_file_managers(&app_dirs);
        let env_term = env::var("TERMINAL").ok();
        let terminals = detect_installed_terminals(env_term.as_deref(), find_executable_in_path);
        let default_dev_repo = resolve_dev_hud_repo_dir_with_override(configured_repo.as_deref())
            .map(|p| p.display().to_string());
        let capabilities = vec![
            build_notifications_capability(notif_owner.as_deref()),
            build_network_bt_capability(upower_ok),
            build_audio_capability(),
            build_files_dev_capability(),
        ];
        let theme_catalog = build_welcome_theme_catalog(&themes_root, &installed_summaries);
        let mut payload = WelcomeCapabilitiesPayload {
            file_managers,
            terminals,
            capabilities,
            default_dev_repo,
            current_xdg_dir_handler,
            theme_catalog,
        };
        truncate_welcome_capabilities_for_ipc(&mut payload);
        payload
    })
    .await;

    sync_probe.unwrap_or_default()
}

pub fn launch_external_file_manager(desktop_id: &str) -> Result<(), String> {
    let Some(desktop_path) = resolve_desktop_file(desktop_id) else {
        return Err(format!("desktop entry not found: {desktop_id}"));
    };
    let Some(gio) = find_executable_in_path("gio") else {
        return Err("gio executable not found in PATH".to_owned());
    };
    let _child = std::process::Command::new(gio)
        .arg("launch")
        .arg(&desktop_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("failed to launch {desktop_id}: {err}"))?;
    Ok(())
}

fn user_applications_dir() -> Result<PathBuf, String> {
    if let Ok(data_home) = env::var("XDG_DATA_HOME")
        && !data_home.is_empty()
    {
        return Ok(PathBuf::from(data_home).join("applications"));
    }
    let home = env::var("HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "HOME is not set".to_owned())?;
    Ok(PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("applications"))
}

pub async fn register_aether_files_xdg_mime() -> Result<(), String> {
    let apps_dir = user_applications_dir()?;
    let desktop_path = apps_dir.join("aether-files.desktop");
    let exec_bin = find_executable_in_path("aetherctl")
        .map_or_else(|| "aetherctl".to_owned(), |p| p.display().to_string());
    let desktop_content = format!(
        "[Desktop Entry]\nType=Application\nName=AetherFiles\nComment=Aether Engine Native File Manager\nExec={exec_bin} files open\nIcon=system-file-manager\nTerminal=false\nCategories=System;FileTools;FileManager;\nMimeType=inode/directory;\nNoDisplay=true\n"
    );
    write_atomic(Path::new(&desktop_path), desktop_content.as_bytes())
        .map_err(|err| format!("failed to write aether-files.desktop: {err}"))?;

    let Some(xdg_mime) = find_executable_in_path("xdg-mime") else {
        return Err("xdg-mime not found in PATH".to_owned());
    };
    let mut cmd = Command::new(xdg_mime);
    cmd.args(["default", "aether-files.desktop", "inode/directory"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let status = tokio::time::timeout(PROBE_TIMEOUT, cmd.status())
        .await
        .map_err(|_| "xdg-mime timed out".to_owned())?
        .map_err(|err| format!("failed to execute xdg-mime: {err}"))?;
    if !status.success() {
        return Err("xdg-mime exited with non-zero status".to_owned());
    }
    Ok(())
}
