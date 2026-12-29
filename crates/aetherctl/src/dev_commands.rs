use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use aether_core::{XdgPaths, collect_dev_hud_snapshot};
use aether_protocol::{BuildStatus, IpcCommand, IpcRequest, ThemeManifest};
use serde_json::json;
use tokio::process::Command;

use crate::client::{CliError, send_ipc_request};

pub async fn run_doctor(socket_path: &Path) -> Result<(), CliError> {
    let daemon_online = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::Ping))
        .await
        .is_ok();
    let xdg_ok = XdgPaths::from_env().is_ok();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    let x11_display = std::env::var("DISPLAY").ok();
    let report = build_doctor_report_json(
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
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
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
            "labwc": has_tool("labwc"),
            "mangowc": has_tool("mangowc"),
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
}
