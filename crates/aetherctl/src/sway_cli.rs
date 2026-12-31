use std::path::Path;

use aether_protocol::{IpcCommand, IpcRequest, SwayAction, SwayLayoutTarget};
use clap::{Subcommand, ValueEnum};

use crate::client::{CliError, send_ipc_request};
use crate::print_json;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SwayLayoutArg {
    H,
    V,
    Toggle,
    Tabbed,
    Stacking,
}

impl From<SwayLayoutArg> for SwayLayoutTarget {
    fn from(value: SwayLayoutArg) -> Self {
        match value {
            SwayLayoutArg::H => Self::SplitH,
            SwayLayoutArg::V => Self::SplitV,
            SwayLayoutArg::Toggle => Self::ToggleSplit,
            SwayLayoutArg::Tabbed => Self::Tabbed,
            SwayLayoutArg::Stacking => Self::Stacking,
        }
    }
}

#[derive(Debug, Clone, Copy, Subcommand)]
pub enum SwayCommand {
    Layout { target: SwayLayoutArg },
    FocusParent,
    Scratchpad,
    ExitMode,
}

pub async fn execute_sway_command(
    socket_path: &Path,
    command: SwayCommand,
) -> Result<(), CliError> {
    let action = match command {
        SwayCommand::Layout { target } => SwayAction::SetLayout {
            target: target.into(),
        },
        SwayCommand::FocusParent => SwayAction::FocusParent,
        SwayCommand::Scratchpad => SwayAction::ScratchpadShowAny,
        SwayCommand::ExitMode => SwayAction::ExitBindingMode,
    };
    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::SwayAction { action }),
    )
    .await?;
    print_json(&reply)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::{Cli, Command};

    use super::{SwayCommand, SwayLayoutArg};

    #[test]
    fn parses_sway_subcommands() {
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "sway", "layout", "tabbed"]),
            Ok(Cli {
                command: Command::Sway {
                    action: SwayCommand::Layout {
                        target: SwayLayoutArg::Tabbed,
                    },
                },
                ..
            })
        ));
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "sway", "layout", "toggle"]),
            Ok(Cli {
                command: Command::Sway {
                    action: SwayCommand::Layout {
                        target: SwayLayoutArg::Toggle,
                    },
                },
                ..
            })
        ));
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "sway", "focus-parent"]),
            Ok(Cli {
                command: Command::Sway {
                    action: SwayCommand::FocusParent,
                },
                ..
            })
        ));
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "sway", "scratchpad"]),
            Ok(Cli {
                command: Command::Sway {
                    action: SwayCommand::Scratchpad,
                },
                ..
            })
        ));
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "sway", "exit-mode"]),
            Ok(Cli {
                command: Command::Sway {
                    action: SwayCommand::ExitMode,
                },
                ..
            })
        ));
    }
}
