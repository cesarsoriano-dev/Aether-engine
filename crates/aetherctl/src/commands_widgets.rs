//! Cursor, desktop widgets/pet, and external bar widget CLI commands.

use aether_protocol::{
    CursorSize, CursorThemeName, CursorThemeSource, DesktopWidgetsConfig, EditModeState, HexColor,
    IpcCommand, IpcEventPayload, IpcRequest, PetAssetPath, PetAssetSource, PetMotionMode, WidgetId,
    WidgetKind, WidgetLayoutPreset, WidgetUpdate,
};

use crate::cli::{CursorCommand, DesktopWidgetsCommand, PetCommand, PetModeArg, WidgetCommand};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;

pub(crate) async fn execute_cursor_command(
    socket_path: &std::path::Path,
    action: CursorCommand,
) -> Result<(), CliError> {
    let request = match action {
        CursorCommand::Size { size } => {
            let validated = CursorSize::new(size)?;
            IpcRequest::new(IpcCommand::SetCursorSize { size: validated })
        }
        CursorCommand::Theme { name } => {
            let trimmed = name.trim();
            let source = if trimmed.eq_ignore_ascii_case("theme-default")
                || trimmed.eq_ignore_ascii_case("theme_default")
                || trimmed.eq_ignore_ascii_case("default")
            {
                CursorThemeSource::ThemeDefault
            } else {
                CursorThemeSource::CustomTheme {
                    name: CursorThemeName::new(trimmed)?,
                }
            };
            IpcRequest::new(IpcCommand::SetCursorTheme { source })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_desktop_widgets_command(
    socket_path: &std::path::Path,
    action: DesktopWidgetsCommand,
) -> Result<(), CliError> {
    match action {
        DesktopWidgetsCommand::Status => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
            if let IpcEventPayload::FullStateSnapshot { state } = reply.payload {
                let summary = serde_json::json!({
                    "runtime_state": state.desktop_widgets_state,
                    "resolved_pet_asset": state.resolved_pet_asset,
                    "config": state.desktop_widgets,
                });
                let rendered = serde_json::to_string_pretty(&summary)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                print_json(&reply)?;
            }
            Ok(())
        }
        DesktopWidgetsCommand::Toggle => {
            let mut config = fetch_desktop_widgets_config(socket_path).await?;
            config.enabled = config.enabled.toggled();
            let req = IpcRequest::new(IpcCommand::UpdateDesktopWidgetsConfig {
                config: Box::new(config),
            });
            let reply = send_ipc_request(socket_path, &req).await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Pet { action } => {
            execute_desktop_pet_command(socket_path, action).await
        }
        DesktopWidgetsCommand::Gallery => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ToggleWidgetGallery),
            )
            .await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Edit { mode } => {
            let state = if mode.trim().eq_ignore_ascii_case("off")
                || mode.trim().eq_ignore_ascii_case("done")
            {
                EditModeState::Inactive
            } else {
                EditModeState::Active
            };
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetWidgetEditMode { state }),
            )
            .await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Preset { preset } => {
            let parsed: WidgetLayoutPreset = preset.parse()?;
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ApplyWidgetLayoutPreset { preset: parsed }),
            )
            .await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Add { kind } => {
            let parsed: WidgetKind = kind.parse()?;
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::AddDesktopWidget { kind: parsed }),
            )
            .await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Remove { kind } => {
            let parsed: WidgetKind = kind.parse()?;
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::RemoveDesktopWidget { kind: parsed }),
            )
            .await?;
            print_json(&reply)
        }
    }
}

async fn execute_desktop_pet_command(
    socket_path: &std::path::Path,
    action: PetCommand,
) -> Result<(), CliError> {
    let request = match action {
        PetCommand::Set { path } => {
            let trimmed = path.trim();
            let source = if trimmed.eq_ignore_ascii_case("clear")
                || trimmed.eq_ignore_ascii_case("none")
                || trimmed.is_empty()
            {
                PetAssetSource::ThemeDefault
            } else {
                PetAssetSource::CustomOverride(PetAssetPath::new(trimmed)?)
            };
            IpcRequest::new(IpcCommand::SetDesktopPetAsset { source })
        }
        PetCommand::ThemeDefault => IpcRequest::new(IpcCommand::SetDesktopPetAsset {
            source: PetAssetSource::ThemeDefault,
        }),
        PetCommand::Mode { mode } => {
            let mut config = fetch_desktop_widgets_config(socket_path).await?;
            config.pet_widget.motion_mode = match mode {
                PetModeArg::Static => PetMotionMode::Static,
                PetModeArg::Patrol => PetMotionMode::PatrolBottom,
                PetModeArg::Wallpaper => PetMotionMode::PatrolWallpaper,
            };
            IpcRequest::new(IpcCommand::UpdateDesktopWidgetsConfig {
                config: Box::new(config),
            })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn fetch_desktop_widgets_config(
    socket_path: &std::path::Path,
) -> Result<DesktopWidgetsConfig, CliError> {
    let reply = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
    match reply.payload {
        IpcEventPayload::FullStateSnapshot { state } => Ok(state.desktop_widgets),
        _ => Ok(DesktopWidgetsConfig::default()),
    }
}

pub(crate) async fn execute_widget_command(
    socket_path: &std::path::Path,
    action: WidgetCommand,
) -> Result<(), CliError> {
    let request = match action {
        WidgetCommand::Register {
            id,
            label,
            tooltip,
            accent,
        } => {
            let accent_color = accent.map(HexColor::new).transpose()?;
            IpcRequest::new(IpcCommand::RegisterWidget(WidgetUpdate {
                id: WidgetId::new(id)?,
                label,
                tooltip,
                accent: accent_color,
            }))
        }
        WidgetCommand::Remove { id } => IpcRequest::new(IpcCommand::RemoveWidget {
            id: WidgetId::new(id)?,
        }),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::{Cli, Command, DesktopWidgetsCommand, PetCommand, PetModeArg, WidgetCommand};

    #[test]
    fn parses_widget_register_subcommand() {
        let parsed = Cli::try_parse_from([
            "aetherctl",
            "widget",
            "register",
            "py-cpu",
            "CPU 4%",
            "--accent",
            "#4c9a6e",
        ]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widget {
                    action: WidgetCommand::Register { .. }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_status_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "widgets", "status"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Status
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_toggle_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "widgets", "toggle"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Toggle
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_pet_set_subcommand() {
        let parsed = Cli::try_parse_from([
            "aetherctl",
            "widgets",
            "pet",
            "set",
            "/home/lesorius/cat.webp",
        ]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Pet {
                        action: PetCommand::Set { .. }
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_pet_mode_patrol_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "widgets", "pet", "mode", "patrol"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Pet {
                        action: PetCommand::Mode {
                            mode: PetModeArg::Patrol
                        }
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_pet_theme_default_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "widgets", "pet", "theme-default"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Pet {
                        action: PetCommand::ThemeDefault
                    }
                },
                ..
            })
        ));
    }
}
