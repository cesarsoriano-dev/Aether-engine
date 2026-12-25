use std::path::Path;

use aether_protocol::{IpcCommand, IpcEventPayload, IpcRequest};
use clap::Subcommand;

use crate::client::{CliError, send_ipc_request};
use crate::print_json;

#[derive(Debug, Clone, Subcommand)]
pub enum ScratchpadCommand {
    Toggle {
        name: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum PipCommand {
    Toggle {
        #[arg(long)]
        json: bool,
    },
    Corner {
        placement: String,
        #[arg(long)]
        json: bool,
    },
    Status {
        #[arg(long)]
        json: bool,
    },
}

pub(crate) async fn execute_scratchpad_command(
    socket_path: &Path,
    action: ScratchpadCommand,
) -> Result<(), CliError> {
    match action {
        ScratchpadCommand::Toggle { name, json } => {
            let req = IpcRequest::new(IpcCommand::ToggleScratchpad { name });
            let ev = send_ipc_request(socket_path, &req).await?;
            let mut failed_msg = None;
            if let IpcEventPayload::ScratchpadActionCompleted { ref payload } = ev.payload {
                if json {
                    print_json(&ev)?;
                } else {
                    println!(
                        "[{}] {} ({})",
                        payload.code, payload.message, payload.workspace
                    );
                }
                if !payload.ok {
                    failed_msg = Some(payload.message.clone());
                }
            } else {
                print_json(&ev)?;
            }
            if let Some(msg) = failed_msg {
                return Err(CliError::Localized(msg));
            }
            Ok(())
        }
    }
}

pub(crate) async fn execute_pip_command(
    socket_path: &Path,
    action: PipCommand,
) -> Result<(), CliError> {
    let (cmd, json) = match action {
        PipCommand::Toggle { json } => (IpcCommand::ToggleSmartPip, json),
        PipCommand::Corner { placement, json } => (IpcCommand::SetPipPlacement { placement }, json),
        PipCommand::Status { json } => (IpcCommand::GetPipStatus, json),
    };
    let req = IpcRequest::new(cmd);
    let ev = send_ipc_request(socket_path, &req).await?;
    let mut failed_msg = None;
    if let IpcEventPayload::PipStatusReady { ref status } = ev.payload {
        if json {
            print_json(&ev)?;
        } else {
            println!(
                "[{}] active={} placement={} supported={} {}",
                status.code,
                status.active,
                status.placement.as_str(),
                status.supported,
                status.message
            );
        }
        if status.code != "ok" {
            failed_msg = Some(status.message.clone());
        }
    } else {
        print_json(&ev)?;
    }
    if let Some(msg) = failed_msg {
        return Err(CliError::Localized(msg));
    }
    Ok(())
}
