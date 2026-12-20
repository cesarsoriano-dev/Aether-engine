//! Dev-First CLI commands: `doctor`, `validate`, `watch`, and on-demand `inspect`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use aether_core::{XdgPaths, collect_dev_hud_snapshot};
use aether_protocol::{BuildStatus, IpcCommand, IpcRequest, ThemeManifest};
use serde_json::json;
use tokio::process::Command;

use crate::client::{CliError, send_ipc_request};

/// Runs diagnostic checks against `aetherd`, XDG paths, Qt6/Quickshell tools, and `journalctl`.
pub async fn run_doctor(socket_path: &Path) -> Result<(), CliError> {
    let daemon_online = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::Ping))
        .await
        .is_ok();
    let xdg_ok = XdgPaths::from_env().is_ok();
    let report = json!({
        "socket_path": socket_path.display().to_string(),
        "daemon_online": daemon_online,
        "xdg_paths_resolved": xdg_ok,
        "tools": {
            "quickshell": binary_available("quickshell"),
            "qmllint": binary_available("qmllint") || Path::new("/usr/lib/qt6/bin/qmllint").exists(),
            "qsb": binary_available("qsb") || Path::new("/usr/lib/qt6/bin/qsb").exists(),
            "journalctl": binary_available("journalctl"),
        }
    });
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

/// Validates a theme `manifest.json` strictly against the v2 schema (`deny_unknown_fields`).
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

/// Runs a build/developer command while reporting start and exit code to `aetherd`.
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

/// Collects an on-demand Dev HUD snapshot (local TCP ports, container sockets, and daemon state).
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
