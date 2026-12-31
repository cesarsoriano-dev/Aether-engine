use std::path::Path;

use aether_protocol::{IpcCommand, IpcRequest, NiriAction};
use clap::Subcommand;

use crate::client::{CliError, send_ipc_request};
use crate::print_json;

#[derive(Debug, Clone, Copy, Subcommand)]
pub enum NiriCommand {
    Overview,
    Center,
    PresetWidth,
    MaximizeColumn,
    Tabbed,
    FocusColumn { index: u32 },
}

pub async fn execute_niri_command(
    socket_path: &Path,
    command: NiriCommand,
) -> Result<(), CliError> {
    let action = match command {
        NiriCommand::Overview => NiriAction::ToggleOverview,
        NiriCommand::Center => NiriAction::CenterColumn,
        NiriCommand::PresetWidth => NiriAction::CyclePresetColumnWidth,
        NiriCommand::MaximizeColumn => NiriAction::MaximizeColumn,
        NiriCommand::Tabbed => NiriAction::ToggleColumnTabbed,
        NiriCommand::FocusColumn { index } => NiriAction::FocusColumn { index },
    };
    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::NiriAction { action }),
    )
    .await?;
    print_json(&reply)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::{Cli, Command};

    use super::NiriCommand;

    #[test]
    fn parses_niri_subcommands() {
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "niri", "overview"]),
            Ok(Cli {
                command: Command::Niri {
                    action: NiriCommand::Overview,
                },
                ..
            })
        ));
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "niri", "focus-column", "3"]),
            Ok(Cli {
                command: Command::Niri {
                    action: NiriCommand::FocusColumn { index: 3 },
                },
                ..
            })
        ));
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "niri", "preset-width"]),
            Ok(Cli {
                command: Command::Niri {
                    action: NiriCommand::PresetWidth,
                },
                ..
            })
        ));
    }
}
