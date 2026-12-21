use aether_protocol::{
    BarMaterialMode, BarPosition, BarStyle, DockVisibilityMode, IpcCommand, IpcEventPayload,
    IpcRequest, OverlayVisibility,
};

use crate::cli::{
    AppsCommand, BarCommand, BarMaterialModeArg, BarPositionArg, BarStyleArg, ClipboardCommand,
    DockCommand, DockModeArg, LauncherCommand, ScreenshotCommand, SessionCommand, SessionTargetArg,
    WelcomeCommand,
};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;
use crate::screenshot::{ScreenshotMode, run_screenshot};

pub(crate) async fn execute_session_command(
    socket_path: &std::path::Path,
    action: SessionCommand,
) -> Result<(), CliError> {
    match action {
        SessionCommand::Toggle => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ToggleSessionOverlay),
            )
            .await?;
            print_json(&reply)
        }
        SessionCommand::Suspend => {
            let _ = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::LockSession)).await;
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            let _ = tokio::process::Command::new("systemctl")
                .arg("suspend")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .await;
            Ok(())
        }
        SessionCommand::Switch { target } => switch_session_shell(target).await,
    }
}

pub(crate) async fn execute_welcome_command(
    socket_path: &std::path::Path,
    action: WelcomeCommand,
) -> Result<(), CliError> {
    match action {
        WelcomeCommand::Open => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetWelcomeOverlay {
                    state: OverlayVisibility::Visible,
                }),
            )
            .await?;
            print_json(&reply)
        }
        WelcomeCommand::Close => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetWelcomeOverlay {
                    state: OverlayVisibility::Hidden,
                }),
            )
            .await?;
            print_json(&reply)
        }
        WelcomeCommand::Complete => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::CompleteOnboarding),
            )
            .await?;
            print_json(&reply)
        }
        WelcomeCommand::Status => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
            if let IpcEventPayload::FullStateSnapshot { state } = reply.payload {
                let summary = serde_json::json!({
                    "welcome_overlay": state.welcome_overlay,
                    "onboarding_completed": state.onboarding_completed,
                });
                let rendered = serde_json::to_string_pretty(&summary)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                print_json(&reply)?;
            }
            Ok(())
        }
    }
}

async fn run_quiet_cmd(program: &str, args: &[&str]) -> bool {
    tokio::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
        .is_ok_and(|s| s.success())
}

async fn spawn_detached_in_session(cmd: &str) {
    if run_quiet_cmd("hyprctl", &["dispatch", "exec", cmd]).await {
        return;
    }
    let _ = std::process::Command::new("sh")
        .args(["-c", &format!("nohup {cmd} >/dev/null 2>&1 &")])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

async fn switch_session_shell(target: SessionTargetArg) -> Result<(), CliError> {
    match target {
        SessionTargetArg::Aether => {
            let _ = run_quiet_cmd("pkill", &["-x", "waybar"]).await;
            let _ = run_quiet_cmd("pkill", &["-x", "swww-daemon"]).await;
            let started = run_quiet_cmd(
                "systemctl",
                &["--user", "start", "aetherd.service", "aether-shell.service"],
            )
            .await;
            if !started {
                return Err(CliError::Io {
                    path: std::path::PathBuf::from("systemctl"),
                    source: std::io::Error::other(
                        "failed to start aetherd.service and aether-shell.service",
                    ),
                });
            }
            let _ = run_quiet_cmd("hyprctl", &["reload"]).await;
            println!(r#"{{"session_shell":"aether","status":"active"}}"#);
        }
        SessionTargetArg::Hyde => {
            let _ = run_quiet_cmd(
                "systemctl",
                &["--user", "stop", "aether-shell.service", "aetherd.service"],
            )
            .await;
            spawn_detached_in_session("swww-daemon").await;
            spawn_detached_in_session("waybar").await;
            let _ = run_quiet_cmd("hyprctl", &["reload"]).await;
            println!(r#"{{"session_shell":"hyde","status":"active"}}"#);
        }
    }
    Ok(())
}

pub(crate) async fn execute_screenshot_command(
    socket_path: &std::path::Path,
    action: ScreenshotCommand,
) -> Result<(), CliError> {
    let mode = match action {
        ScreenshotCommand::Full => ScreenshotMode::Full,
        ScreenshotCommand::Region => ScreenshotMode::Region,
    };
    run_screenshot(socket_path, mode).await
}

pub(crate) async fn execute_apps_command(
    socket_path: &std::path::Path,
    action: AppsCommand,
) -> Result<(), CliError> {
    let request = match action {
        AppsCommand::Status => IpcRequest::new(IpcCommand::GetAppIntegrationStatus),
        AppsCommand::Sync => IpcRequest::new(IpcCommand::SyncAppIntegrations),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_launcher_command(
    socket_path: &std::path::Path,
    action: LauncherCommand,
) -> Result<(), CliError> {
    let request = match action {
        LauncherCommand::Toggle => IpcRequest::new(IpcCommand::ToggleLauncher),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_clipboard_command(
    socket_path: &std::path::Path,
    action: ClipboardCommand,
) -> Result<(), CliError> {
    let request = match action {
        ClipboardCommand::Toggle => IpcRequest::new(IpcCommand::ToggleClipboard),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_dock_command(
    socket_path: &std::path::Path,
    action: DockCommand,
) -> Result<(), CliError> {
    let mode = match action {
        DockCommand::Mode { mode } => match mode {
            DockModeArg::Always => DockVisibilityMode::AlwaysVisible,
            DockModeArg::Intellihide => DockVisibilityMode::IntelliHide,
            DockModeArg::Disabled => DockVisibilityMode::Disabled,
        },
    };
    let request = IpcRequest::new(IpcCommand::SetDockMode { mode });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_bar_command(
    socket_path: &std::path::Path,
    action: BarCommand,
) -> Result<(), CliError> {
    let request = match action {
        BarCommand::Style { style } => {
            let mapped = match style {
                BarStyleArg::Islands => BarStyle::FloatingIslands,
                BarStyleArg::Full => BarStyle::FullGlass,
                BarStyleArg::Minimal => BarStyle::MinimalPill,
            };
            IpcRequest::new(IpcCommand::SetBarStyle { style: mapped })
        }
        BarCommand::Position { position } => {
            let mapped = match position {
                BarPositionArg::Top => BarPosition::Top,
                BarPositionArg::Left => BarPosition::Left,
                BarPositionArg::Right => BarPosition::Right,
            };
            IpcRequest::new(IpcCommand::SetBarPosition { position: mapped })
        }
        BarCommand::Material { mode } => {
            let mapped = match mode {
                BarMaterialModeArg::Theme => BarMaterialMode::Theme,
                BarMaterialModeArg::Clean => BarMaterialMode::Clean,
            };
            IpcRequest::new(IpcCommand::SetBarMaterialMode { mode: mapped })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;
    #[test]
    fn parses_launcher_toggle_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "launcher", "toggle"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Launcher {
                    action: LauncherCommand::Toggle
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_dock_mode_intellihide_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "dock", "mode", "intellihide"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Dock {
                    action: DockCommand::Mode {
                        mode: DockModeArg::Intellihide
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_apps_sync_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "apps", "sync"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Apps {
                    action: AppsCommand::Sync
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_bar_style_full_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "bar", "style", "full"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Bar {
                    action: BarCommand::Style {
                        style: BarStyleArg::Full
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_bar_position_left_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "bar", "position", "left"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Bar {
                    action: BarCommand::Position {
                        position: BarPositionArg::Left
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_bar_material_clean_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "bar", "material", "clean"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Bar {
                    action: BarCommand::Material {
                        mode: BarMaterialModeArg::Clean
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_clipboard_toggle_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "clipboard", "toggle"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Clipboard {
                    action: ClipboardCommand::Toggle
                },
                ..
            })
        ));
    }
}
