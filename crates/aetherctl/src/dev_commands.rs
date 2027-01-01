use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use aether_core::{
    XdgPaths, collect_conflict_scan_input, collect_dev_hud_snapshot, scan_conflicts,
};
use aether_protocol::{BuildStatus, IpcCommand, IpcEventPayload, IpcRequest, ThemeManifest};
use serde_json::json;
use tokio::process::Command;

use crate::client::{CliError, send_ipc_request};
use crate::doctor_diag::{
    CursorProbeContext, DoctorDiagnostics, default_index_theme_path_for,
    evaluate_doctor_diagnostics, query_notification_bus_owner_comm,
    resolve_expected_cursor_from_state, scan_running_notification_comms,
};

pub async fn run_doctor(socket_path: &Path) -> Result<(), CliError> {
    let live_state =
        match send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await {
            Ok(reply) => match reply.payload {
                IpcEventPayload::FullStateSnapshot { state } => Some(*state),
                _ => None,
            },
            Err(_) => None,
        };
    let daemon_online = live_state.is_some()
        || send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::Ping))
            .await
            .is_ok();
    let xdg = XdgPaths::from_env().ok();
    let xdg_ok = xdg.is_some();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    let x11_display = std::env::var("DISPLAY").ok();
    let diagnostics = if let Some(ref xdg_paths) = xdg {
        let home_dir = std::env::var_os("HOME").map(PathBuf::from);
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir.as_ref().map(|h| h.join(".local/share")))
            .unwrap_or_else(|| PathBuf::from(".local/share"));
        let (expected_theme, _) =
            resolve_expected_cursor_from_state(live_state.as_ref(), xdg_paths);
        let cursor_ctx = CursorProbeContext {
            expected_theme,
            index_theme_path: default_index_theme_path_for(home_dir.as_deref()),
            hyprcursor_env: std::env::var("HYPRCURSOR_THEME").ok(),
            xcursor_env: std::env::var("XCURSOR_THEME").ok(),
            home_dir,
            data_home,
        };
        let bus_owner = query_notification_bus_owner_comm().await;
        let running_comms = scan_running_notification_comms();
        Some(evaluate_doctor_diagnostics(
            socket_path,
            &cursor_ctx,
            bus_owner.as_deref(),
            &running_comms,
        ))
    } else {
        None
    };
    let mut report = build_doctor_report_json(
        socket_path,
        daemon_online,
        xdg_ok,
        wayland_display.as_deref(),
        x11_display.as_deref(),
        |bin| {
            binary_available(bin)
                || (bin == "qmllint" && Path::new("/usr/lib/qt6/bin/qmllint").exists())
                || (bin == "qsb" && Path::new("/usr/lib/qt6/bin/qsb").exists())
        },
    );
    let (active_edition, edition_tier) = crate::edition_cli::edition_summary_fields(
        crate::edition_cli::resolve_active_edition(live_state.as_ref()),
    );
    attach_edition_fields(
        &mut report,
        active_edition.as_deref(),
        edition_tier.as_deref(),
    );
    attach_tier2_diagnostics(
        &mut report,
        active_edition.as_deref(),
        edition_tier.as_deref(),
        wayland_display.as_deref(),
        binary_available,
    );
    attach_tier3_diagnostics(
        &mut report,
        active_edition.as_deref(),
        edition_tier.as_deref(),
        xdg.as_ref().map(XdgPaths::state_generated_dir),
        binary_available,
    );
    if let Some(diag) = diagnostics {
        attach_diagnostics_json(&mut report, &diag);
    }
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

fn attach_edition_fields(
    report: &mut serde_json::Value,
    active_edition: Option<&str>,
    edition_tier: Option<&str>,
) {
    if let Some(obj) = report.as_object_mut() {
        obj.insert("active_edition".to_owned(), json!(active_edition));
        obj.insert("edition_tier".to_owned(), json!(edition_tier));
    }
}

fn attach_tier2_diagnostics<F>(
    report: &mut serde_json::Value,
    active_edition: Option<&str>,
    edition_tier: Option<&str>,
    wayland_display: Option<&str>,
    has_tool: F,
) where
    F: Fn(&str) -> bool,
{
    let is_tier2 = matches!(
        active_edition,
        Some("aether-labwc" | "aether-mangowc" | "aether-river")
    );
    if !is_tier2 {
        return;
    }
    let wlr_layer_shell_ready =
        wayland_display.is_some_and(|v| !v.trim().is_empty()) && has_tool("quickshell");
    if let Some(obj) = report.as_object_mut() {
        obj.insert(
            "tier2_diagnostics".to_owned(),
            json!({
                "active_edition": active_edition,
                "edition_tier": edition_tier,
                "wlr_layer_shell_ready": wlr_layer_shell_ready,
                "helpers": {
                    "labwc": has_tool("labwc"),
                    "mmsg": has_tool("mmsg"),
                    "riverctl": has_tool("riverctl"),
                    "rivertile": has_tool("rivertile"),
                    "quickshell": has_tool("quickshell"),
                }
            }),
        );
    }
}

fn tier3_bridge_rel_path(active_edition: &str) -> Option<&'static str> {
    match active_edition {
        "aether-i3" => Some("i3/aether-theme.conf"),
        "aether-bspwm" => Some("bspwm/aether-theme.sh"),
        "aether-openbox" => Some("openbox/Aether/openbox-3/themerc"),
        "aether-qtile" => Some("qtile/aether_palette.py"),
        "aether-awesome" => Some("awesome/aether_theme.lua"),
        _ => None,
    }
}

fn attach_tier3_diagnostics<F>(
    report: &mut serde_json::Value,
    active_edition: Option<&str>,
    edition_tier: Option<&str>,
    generated_root: Option<&Path>,
    has_tool: F,
) where
    F: Fn(&str) -> bool,
{
    let Some(slug) = active_edition else {
        return;
    };
    let Some(rel_path) = tier3_bridge_rel_path(slug) else {
        return;
    };
    let full_path = generated_root.map(|root| root.join(rel_path));
    let bridge_exists = full_path.as_ref().is_some_and(|p| p.is_file());
    let bridge_non_empty = full_path
        .as_ref()
        .and_then(|p| fs::metadata(p).ok())
        .is_some_and(|m| m.len() > 0);
    if let Some(obj) = report.as_object_mut() {
        obj.insert(
            "tier3_diagnostics".to_owned(),
            json!({
                "active_edition": slug,
                "edition_tier": edition_tier,
                "requires_wayland_shell": false,
                "bridge_path": rel_path,
                "bridge_exists": bridge_exists,
                "bridge_non_empty": bridge_non_empty,
                "helpers": {
                    "i3-msg": has_tool("i3-msg"),
                    "picom": has_tool("picom"),
                    "bspc": has_tool("bspc"),
                    "sxhkd": has_tool("sxhkd"),
                    "openbox": has_tool("openbox"),
                    "qtile": has_tool("qtile"),
                    "awesome-client": has_tool("awesome-client"),
                    "xrdb": has_tool("xrdb"),
                    "feh": has_tool("feh"),
                    "xwallpaper": has_tool("xwallpaper"),
                    "maim": has_tool("maim"),
                    "xclip": has_tool("xclip"),
                    "i3lock-color": has_tool("i3lock-color"),
                    "i3lock": has_tool("i3lock"),
                }
            }),
        );
    }
}

fn attach_diagnostics_json(report: &mut serde_json::Value, diag: &DoctorDiagnostics) {
    if let Some(obj) = report.as_object_mut() {
        obj.insert("cursor_boot".to_owned(), diag.cursor_boot.to_json());
        obj.insert(
            "runtime_permissions".to_owned(),
            diag.runtime_permissions.to_json(),
        );
        obj.insert("notifications".to_owned(), diag.notifications.to_json());
    }
}

fn is_x11_without_wayland(wayland_display: Option<&str>, x11_display: Option<&str>) -> bool {
    let has_wayland = wayland_display.is_some_and(|v| !v.trim().is_empty());
    let has_x11 = x11_display.is_some_and(|v| !v.trim().is_empty());
    !has_wayland && has_x11
}

fn build_doctor_report_json<F>(
    socket_path: &Path,
    daemon_online: bool,
    xdg_ok: bool,
    wayland_display: Option<&str>,
    x11_display: Option<&str>,
    has_tool: F,
) -> serde_json::Value
where
    F: Fn(&str) -> bool,
{
    let x11_active = is_x11_without_wayland(wayland_display, x11_display);
    let mut report = json!({
        "socket_path": socket_path.display().to_string(),
        "daemon_online": daemon_online,
        "xdg_paths_resolved": xdg_ok,
        "display_backend": if x11_active { "x11" } else if wayland_display.is_some_and(|v| !v.trim().is_empty()) { "wayland" } else { "headless" },
        "tools": {
            "quickshell": has_tool("quickshell"),
            "qmllint": has_tool("qmllint"),
            "qsb": has_tool("qsb"),
            "journalctl": has_tool("journalctl"),
        },
        "wayland_compositor_tools": {
            "riverctl": has_tool("riverctl"),
            "rivertile": has_tool("rivertile"),
            "labwc": has_tool("labwc"),
            "mangowc": has_tool("mangowc"),
            "mmsg": has_tool("mmsg"),
        }
    });
    if x11_active && let Some(obj) = report.as_object_mut() {
        obj.insert(
            "x11_tools".to_owned(),
            json!({
                "i3-msg": has_tool("i3-msg"),
                "picom": has_tool("picom"),
                "maim": has_tool("maim"),
                "xclip": has_tool("xclip"),
                "i3lock-color": has_tool("i3lock-color"),
                "i3lock": has_tool("i3lock"),
            }),
        );
    }
    report
}

pub fn run_doctor_scan_conflicts() -> Result<(), CliError> {
    let home_dir = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir.join(".config"));
    let state_home = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir.join(".local/state"));
    let input = collect_conflict_scan_input(&home_dir, &config_home, &state_home);
    let report = scan_conflicts(&input);
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub fn run_validate(manifest_path: &Path) -> Result<(), CliError> {
    let raw = fs::read_to_string(manifest_path).map_err(|source| CliError::Io {
        path: manifest_path.to_path_buf(),
        source,
    })?;
    let manifest = ThemeManifest::from_json_str(&raw)?;
    println!(
        "valid manifest v{}: id={} mode={:?}",
        manifest.schema_version, manifest.id, manifest.mode
    );
    Ok(())
}

pub async fn run_watch(socket_path: &Path, command_args: &[String]) -> Result<i32, CliError> {
    let Some((program, rest)) = command_args.split_first() else {
        return Err(CliError::Io {
            path: PathBuf::from("watch"),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "watch requires a command to execute",
            ),
        });
    };

    let display_cmd = command_args.join(" ");
    let start_req = IpcRequest::new(IpcCommand::ReportBuild(BuildStatus::Running {
        command: display_cmd.clone(),
    }));
    let _ = send_ipc_request(socket_path, &start_req).await;

    let status = Command::new(program)
        .args(rest)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .await
        .map_err(|source| CliError::Io {
            path: PathBuf::from(program),
            source,
        })?;

    let exit_code = status.code().unwrap_or(1);
    let finish_req = IpcRequest::new(IpcCommand::ReportBuild(BuildStatus::Finished {
        command: display_cmd,
        exit_code,
    }));
    let _ = send_ipc_request(socket_path, &finish_req).await;

    Ok(exit_code)
}

pub async fn run_inspect(socket_path: &Path) -> Result<(), CliError> {
    let hud = collect_dev_hud_snapshot();
    let daemon_state = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState))
        .await
        .ok();
    let report = json!({
        "dev_hud": hud,
        "daemon_state": daemon_state,
    });
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub async fn run_inspect_top_procs(
    socket_path: &Path,
    limit: u8,
    json: bool,
) -> Result<(), CliError> {
    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::GetTopProcesses { limit }),
    )
    .await?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    if let aether_protocol::IpcEventPayload::TopProcessesSnapshot {
        top_cpu, top_mem, ..
    } = reply.payload
    {
        println!("Top CPU:");
        for entry in &top_cpu {
            let mark = if entry.protected { " [protected]" } else { "" };
            println!(
                "  {:>6}  {:<24} {:>5.1}%  {:>7.1} MiB{}",
                entry.pid,
                entry.name,
                entry.cpu_percent_tenths as f64 / 10.0,
                entry.rss_kib as f64 / 1024.0,
                mark
            );
        }
        println!("Top Memory:");
        for entry in &top_mem {
            let mark = if entry.protected { " [protected]" } else { "" };
            println!(
                "  {:>6}  {:<24} {:>7.1} MiB  {:>5.1}%{}",
                entry.pid,
                entry.name,
                entry.rss_kib as f64 / 1024.0,
                entry.cpu_percent_tenths as f64 / 10.0,
                mark
            );
        }
        return Ok(());
    }
    let rendered =
        serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub async fn run_inspect_dev_ports(socket_path: &Path, json: bool) -> Result<(), CliError> {
    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::GetDevPowerSnapshot),
    )
    .await?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    if let aether_protocol::IpcEventPayload::DevPowerSnapshotUpdated { snapshot } = reply.payload {
        if snapshot.active_dev_ports.is_empty() {
            println!("No active developer ports.");
            return Ok(());
        }
        for port in &snapshot.active_dev_ports {
            let owner = match (&port.process_name, port.pid) {
                (Some(name), Some(pid)) => format!(" ({name} pid={pid})"),
                _ => String::new(),
            };
            println!("  {}:{}{}", port.bind_addr, port.port, owner);
        }
        return Ok(());
    }
    let rendered =
        serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub async fn run_vpn_status(socket_path: &Path, json: bool) -> Result<(), CliError> {
    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::GetDevPowerSnapshot),
    )
    .await?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    if let aether_protocol::IpcEventPayload::DevPowerSnapshotUpdated { snapshot } = reply.payload {
        println!("Power profile: {}", snapshot.power_profile);
        if snapshot.vpn_connections.is_empty() {
            println!("VPN connections: none");
            return Ok(());
        }
        for conn in &snapshot.vpn_connections {
            let state = if conn.active { "up" } else { "down" };
            println!(
                "  [{:?}] {} ({}) - {}",
                conn.backend, conn.name, conn.id, state
            );
        }
        return Ok(());
    }
    let rendered =
        serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub async fn run_vpn_toggle(
    socket_path: &Path,
    backend: aether_protocol::VpnBackendKind,
    target: String,
    enable: bool,
    json: bool,
) -> Result<(), CliError> {
    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::ToggleVpnWithBackend {
            backend,
            target,
            enable,
        }),
    )
    .await?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    if let aether_protocol::IpcEventPayload::DevPowerSnapshotUpdated { snapshot } = reply.payload {
        println!("Power profile: {}", snapshot.power_profile);
        for conn in &snapshot.vpn_connections {
            let state = if conn.active { "up" } else { "down" };
            println!("  [{:?}] {} - {}", conn.backend, conn.name, state);
        }
        return Ok(());
    }
    let rendered =
        serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub async fn run_notes_command(
    socket_path: &Path,
    cmd: IpcCommand,
    json: bool,
) -> Result<(), CliError> {
    let reply = send_ipc_request(socket_path, &IpcRequest::new(cmd)).await?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    if let aether_protocol::IpcEventPayload::QuickNotesMarkdownSynced {
        path,
        tasks,
        synced,
        error,
        ..
    } = reply.payload
    {
        if let Some(err) = error {
            println!("Notes sync error: {err}");
            return Ok(());
        }
        let header = path.unwrap_or_else(|| "(unlinked)".to_owned());
        println!("{header} [synced={synced}]");
        for task in &tasks {
            let mark = if task.checked { "x" } else { " " };
            println!(
                "  {:>3}: [{}] {}{}",
                task.line_index, mark, task.indent, task.text
            );
        }
        return Ok(());
    }
    let rendered =
        serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

fn binary_available(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| dir.join(name).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_report_includes_x11_tools_only_without_wayland() {
        let sock = Path::new("/tmp/aether.sock");
        let x11_report = build_doctor_report_json(sock, true, true, None, Some(":0"), |tool| {
            matches!(tool, "i3-msg" | "picom" | "xclip" | "i3lock")
        });
        assert_eq!(x11_report["display_backend"], "x11");
        let x11_tools = &x11_report["x11_tools"];
        assert_eq!(x11_tools["i3-msg"], true);
        assert_eq!(x11_tools["picom"], true);
        assert_eq!(x11_tools["maim"], false);
        assert_eq!(x11_tools["xclip"], true);
        assert_eq!(x11_tools["i3lock-color"], false);
        assert_eq!(x11_tools["i3lock"], true);

        let wayland_report =
            build_doctor_report_json(sock, true, true, Some("wayland-1"), Some(":0"), |_| true);
        assert_eq!(wayland_report["display_backend"], "wayland");
        assert!(wayland_report.get("x11_tools").is_none());
    }

    #[test]
    fn doctor_report_attaches_diagnostics_schema_without_dropping_existing_keys() {
        let sock = Path::new("/run/user/1000/aether/aetherd.sock");
        let mut report =
            build_doctor_report_json(sock, false, true, Some("wayland-1"), None, |_| true);
        let diag = crate::doctor_diag::DoctorDiagnostics {
            cursor_boot: crate::doctor_diag::evaluate_cursor_boot_health(
                "Adwaita",
                Some("[Icon Theme]\nInherits=Adwaita\n"),
                Some("Adwaita"),
                Some("Adwaita"),
                true,
            ),
            runtime_permissions: crate::doctor_diag::evaluate_runtime_permissions(
                sock,
                Some(0o700),
                Some(0o600),
            ),
            notifications: crate::doctor_diag::classify_notification_conflicts(Some("mako"), &[]),
        };
        attach_edition_fields(&mut report, Some("aether-hy"), Some("tier1_full_wayland"));
        attach_diagnostics_json(&mut report, &diag);

        assert_eq!(report["daemon_online"], false);
        assert_eq!(report["xdg_paths_resolved"], true);
        assert_eq!(report["active_edition"], "aether-hy");
        assert_eq!(report["edition_tier"], "tier1_full_wayland");
        assert_eq!(report["cursor_boot"]["healthy"], true);
        assert_eq!(report["cursor_boot"]["expected_theme"], "Adwaita");
        assert_eq!(report["runtime_permissions"]["healthy"], true);
        assert_eq!(report["runtime_permissions"]["runtime_dir_mode"], "0700");
        assert_eq!(report["runtime_permissions"]["socket_mode"], "0600");
        assert_eq!(report["notifications"]["healthy"], false);
        assert_eq!(
            report["notifications"]["conflicts"][0]["mask_command"],
            "systemctl --user mask --now mako.service"
        );
    }

    #[test]
    fn doctor_report_includes_tier2_diagnostics_only_for_tier2_editions() {
        let sock = Path::new("/tmp/aether.sock");
        for slug in ["aether-labwc", "aether-mangowc", "aether-river"] {
            let mut report =
                build_doctor_report_json(sock, true, true, Some("wayland-1"), None, |tool| {
                    matches!(tool, "labwc" | "mmsg" | "riverctl" | "quickshell")
                });
            attach_edition_fields(&mut report, Some(slug), Some("tier2_wlroots_wayland"));
            attach_tier2_diagnostics(
                &mut report,
                Some(slug),
                Some("tier2_wlroots_wayland"),
                Some("wayland-1"),
                |tool| matches!(tool, "labwc" | "mmsg" | "riverctl" | "quickshell"),
            );
            let t2 = &report["tier2_diagnostics"];
            assert_eq!(t2["active_edition"], slug);
            assert_eq!(t2["edition_tier"], "tier2_wlroots_wayland");
            assert_eq!(t2["wlr_layer_shell_ready"], true);
            assert_eq!(t2["helpers"]["labwc"], true);
            assert_eq!(t2["helpers"]["mmsg"], true);
            assert_eq!(t2["helpers"]["riverctl"], true);
            assert_eq!(t2["helpers"]["rivertile"], false);
        }

        let mut hy = build_doctor_report_json(sock, true, true, Some("wayland-1"), None, |_| true);
        attach_edition_fields(&mut hy, Some("aether-hy"), Some("tier1_full_wayland"));
        attach_tier2_diagnostics(
            &mut hy,
            Some("aether-hy"),
            Some("tier1_full_wayland"),
            Some("wayland-1"),
            |_| true,
        );
        assert!(hy.get("tier2_diagnostics").is_none());
    }

    #[test]
    fn doctor_report_includes_tier3_bridge_health_for_tier3_editions()
    -> Result<(), Box<dyn std::error::Error>> {
        let sock = Path::new("/tmp/aether.sock");
        let tmp_dir = std::env::temp_dir().join(format!("aether-t3-doctor-{}", std::process::id()));
        let i3_bridge = tmp_dir.join("i3/aether-theme.conf");
        if let Some(parent) = i3_bridge.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&i3_bridge, b"default_border pixel 2\n")?;

        let mut i3 = build_doctor_report_json(sock, true, true, None, Some(":0"), |tool| {
            matches!(tool, "i3-msg" | "picom" | "xrdb" | "maim" | "xclip")
        });
        attach_tier3_diagnostics(
            &mut i3,
            Some("aether-i3"),
            Some("tier3_theme_bridge"),
            Some(&tmp_dir),
            |tool| matches!(tool, "i3-msg" | "picom" | "xrdb" | "maim" | "xclip"),
        );
        let t3 = &i3["tier3_diagnostics"];
        assert_eq!(t3["active_edition"], "aether-i3");
        assert_eq!(t3["requires_wayland_shell"], false);
        assert_eq!(t3["bridge_path"], "i3/aether-theme.conf");
        assert_eq!(t3["bridge_exists"], true);
        assert_eq!(t3["bridge_non_empty"], true);
        assert_eq!(t3["helpers"]["i3-msg"], true);
        assert_eq!(t3["helpers"]["xrdb"], true);

        let mut qtile = build_doctor_report_json(sock, true, true, None, Some(":0"), |_| false);
        attach_tier3_diagnostics(
            &mut qtile,
            Some("aether-qtile"),
            Some("tier3_theme_bridge"),
            Some(&tmp_dir),
            |_| false,
        );
        assert_eq!(qtile["tier3_diagnostics"]["bridge_exists"], false);
        assert_eq!(qtile["tier3_diagnostics"]["bridge_non_empty"], false);

        let mut hy = build_doctor_report_json(sock, true, true, Some("wayland-1"), None, |_| true);
        attach_tier3_diagnostics(
            &mut hy,
            Some("aether-hy"),
            Some("tier1_full_wayland"),
            Some(&tmp_dir),
            |_| true,
        );
        assert!(hy.get("tier3_diagnostics").is_none());
        let _ = fs::remove_dir_all(&tmp_dir);
        Ok(())
    }
}
