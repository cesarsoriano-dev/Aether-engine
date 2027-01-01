use std::path::Path;

use aether_protocol::{IpcCommand, IpcRequest, RiverTagAction};
use clap::Subcommand;

use crate::client::{CliError, send_ipc_request};
use crate::print_json;

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum RiverCommand {
    FocusTags { mask: u32 },
    ToggleTags { mask: u32 },
    LayoutCmd { namespace: String, command: String },
}

pub fn build_river_action(command: RiverCommand) -> Result<RiverTagAction, String> {
    let action = match command {
        RiverCommand::FocusTags { mask } => RiverTagAction::SetFocusedTags { mask },
        RiverCommand::ToggleTags { mask } => RiverTagAction::ToggleFocusedTags { mask },
        RiverCommand::LayoutCmd { namespace, command } => {
            RiverTagAction::SendLayoutCmd { namespace, command }
        }
    };
    action.validate().map_err(str::to_owned)?;
    Ok(action)
}

pub async fn execute_river_command(
    socket_path: &Path,
    command: RiverCommand,
) -> Result<(), CliError> {
    let action = build_river_action(command).map_err(|detail| CliError::Io {
        path: socket_path.to_path_buf(),
        source: std::io::Error::new(std::io::ErrorKind::InvalidInput, detail),
    })?;
    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::RiverAction { action }),
    )
    .await?;
    print_json(&reply)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::{Cli, Command};

    use super::{RiverCommand, build_river_action};

    #[test]
    fn parses_and_validates_river_subcommands() {
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "river", "focus-tags", "5"]),
            Ok(Cli {
                command: Command::River {
                    action: RiverCommand::FocusTags { mask: 5 },
                },
                ..
            })
        ));
        assert!(matches!(
            Cli::try_parse_from(["aetherctl", "river", "toggle-tags", "2"]),
            Ok(Cli {
                command: Command::River {
                    action: RiverCommand::ToggleTags { mask: 2 },
                },
                ..
            })
        ));
        assert!(matches!(
            Cli::try_parse_from([
                "aetherctl",
                "river",
                "layout-cmd",
                "rivertile",
                "main-count+1",
            ]),
            Ok(Cli {
                command: Command::River {
                    action: RiverCommand::LayoutCmd { .. },
                },
                ..
            })
        ));
        assert!(build_river_action(RiverCommand::FocusTags { mask: 0 }).is_err());
        assert!(build_river_action(RiverCommand::ToggleTags { mask: 0 }).is_err());
        assert!(
            build_river_action(RiverCommand::LayoutCmd {
                namespace: "river;rm".to_owned(),
                command: "next".to_owned(),
            })
            .is_err()
        );
        assert!(
            build_river_action(RiverCommand::LayoutCmd {
                namespace: "rivertile".to_owned(),
                command: "main-location top".to_owned(),
            })
            .is_ok()
        );
    }
}
