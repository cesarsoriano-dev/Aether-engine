use std::path::Path;

use aether_protocol::{IpcCommand, IpcRequest};
use clap::Subcommand;

use crate::client::{CliError, send_ipc_request};
use crate::print_json;

#[derive(Debug, Subcommand)]
pub enum RecorderCommand {
    Status,
    Start {
        #[arg(long, default_value = "screen")]
        target: String,
        #[arg(long)]
        geometry: Option<String>,
        #[arg(long, default_value_t = 60)]
        max_secs: u32,
        #[arg(long)]
        live_wallpaper: bool,
    },
    Stop,
}

pub(crate) async fn execute_recorder_command(
    socket_path: &Path,
    action: RecorderCommand,
) -> Result<(), CliError> {
    let command = match action {
        RecorderCommand::Status => IpcCommand::GetRecorderStatus,
        RecorderCommand::Start {
            target,
            geometry,
            max_secs,
            live_wallpaper,
        } => IpcCommand::StartRecording {
            target,
            geometry,
            max_duration_secs: max_secs,
            export_live_wallpaper: live_wallpaper,
        },
        RecorderCommand::Stop => IpcCommand::StopRecording,
    };
    let reply = send_ipc_request(socket_path, &IpcRequest::new(command)).await?;
    print_json(&reply)
}
