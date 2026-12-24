use std::path::Path;

use aether_core::{CliMessage, cli_text, current_env_cli_language};
use aether_protocol::{IpcCommand, IpcEvent, IpcEventPayload, IpcRequest, StreamerPrivacyConfig};

use crate::cli::StreamerCommand;
use crate::client::{CliError, send_ipc_request};
use crate::print_json;

fn format_streamer_reply(reply: &IpcEvent, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(reply);
    }
    let lang = current_env_cli_language(None);
    let yn = |v: bool| cli_text(lang, if v { CliMessage::Yes } else { CliMessage::No });
    let print_state = |active: bool, privacy: StreamerPrivacyConfig| {
        println!(
            "{}={} {}={} {}={} {}={} {}={}",
            cli_text(lang, CliMessage::StreamerLabelMode),
            yn(active),
            cli_text(lang, CliMessage::StreamerLabelMaskIps),
            yn(privacy.mask_ips),
            cli_text(lang, CliMessage::StreamerLabelSilenceNotifs),
            yn(privacy.silence_notifications),
            cli_text(lang, CliMessage::StreamerLabelHideClipboard),
            yn(privacy.hide_clipboard),
            cli_text(lang, CliMessage::StreamerLabelGuardSshDocker),
            yn(privacy.guard_ssh_docker),
        );
    };
    match &reply.payload {
        IpcEventPayload::StreamerStatusReady { active, privacy }
        | IpcEventPayload::StreamerModeChanged { active, privacy } => {
            print_state(*active, *privacy);
            Ok(())
        }
        IpcEventPayload::Error { code, message } => {
            eprintln!("{code}: {message}");
            Ok(())
        }
        _ => print_json(reply),
    }
}

pub(crate) async fn execute_streamer_command(
    socket_path: &Path,
    action: StreamerCommand,
) -> Result<(), CliError> {
    let (cmd, json) = match action {
        StreamerCommand::On { json } => (IpcCommand::SetStreamerMode { active: true }, json),
        StreamerCommand::Off { json } => (IpcCommand::SetStreamerMode { active: false }, json),
        StreamerCommand::Toggle { json } => (IpcCommand::ToggleStreamerMode, json),
        StreamerCommand::Status { json } => (IpcCommand::GetStreamerStatus, json),
    };
    let reply = send_ipc_request(socket_path, &IpcRequest::new(cmd)).await?;
    format_streamer_reply(&reply, json)
}
