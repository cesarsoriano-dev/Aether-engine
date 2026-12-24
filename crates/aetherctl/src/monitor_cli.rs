use std::path::Path;

use aether_protocol::{IpcCommand, IpcEvent, IpcEventPayload, IpcRequest, PresentationMode};

use crate::cli::{MonitorCommand, MonitorPresentModeArg, MonitorProfilesCommand};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;

fn mode_label(lang: aether_protocol::UiLanguage, mode: PresentationMode) -> &'static str {
    let msg = match mode {
        PresentationMode::Extend => aether_core::CliMessage::MonitorModeExtend,
        PresentationMode::Mirror => aether_core::CliMessage::MonitorModeMirror,
    };
    aether_core::cli_text(lang, msg)
}

fn format_monitor_status(reply: &IpcEvent, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(reply);
    }
    if let IpcEventPayload::MonitorProfilesStatusReady { status } = &reply.payload {
        let lang = aether_core::current_env_cli_language(None);
        let none_lbl = aether_core::cli_text(lang, aether_core::CliMessage::ErrNone);
        let mirror_yes_no = aether_core::cli_text(
            lang,
            if status.mirror_supported {
                aether_core::CliMessage::Yes
            } else {
                aether_core::CliMessage::No
            },
        );
        println!(
            "{}={} {}={} {}={} {}={} {}={} {}={}",
            aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelTopology),
            if status.topology_key.is_empty() {
                none_lbl
            } else {
                &status.topology_key
            },
            aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelMode),
            mode_label(lang, status.presentation_mode),
            aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelMirrorSupported),
            mirror_yes_no,
            aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelActiveProfile),
            status.active_profile_key.as_deref().unwrap_or(none_lbl),
            aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelConnected),
            status.connected.len(),
            aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelProfiles),
            status.profiles.len()
        );
        let conn_prefix =
            aether_core::cli_text(lang, aether_core::CliMessage::MonitorConnectedPrefix);
        for fp in &status.connected {
            println!(
                "  {conn_prefix}: {}  make='{}'  model='{}'  serial='{}'  edid={}",
                fp.connector, fp.make, fp.model, fp.serial, fp.edid_hash
            );
        }
        let profile_prefix =
            aether_core::cli_text(lang, aether_core::CliMessage::MonitorProfilePrefix);
        for profile in &status.profiles {
            println!(
                "  {profile_prefix}: {}  label='{}'  {}={}  outputs={}",
                profile.topology_key,
                profile.label,
                aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelMode),
                mode_label(lang, profile.presentation_mode),
                profile.outputs.len()
            );
        }
        return Ok(());
    }
    print_json(reply)
}

fn format_monitor_event(reply: &IpcEvent, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(reply);
    }
    let lang = aether_core::current_env_cli_language(None);
    let none_lbl = aether_core::cli_text(lang, aether_core::CliMessage::ErrNone);
    match &reply.payload {
        IpcEventPayload::PresentationModeChanged {
            mode,
            mirror_supported,
            active_profile_key,
        } => {
            println!(
                "{}={} {}={} {}={}",
                aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelMode),
                mode_label(lang, *mode),
                aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelMirrorSupported),
                aether_core::cli_text(
                    lang,
                    if *mirror_supported {
                        aether_core::CliMessage::Yes
                    } else {
                        aether_core::CliMessage::No
                    }
                ),
                aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelActiveProfile),
                active_profile_key.as_deref().unwrap_or(none_lbl)
            );
            Ok(())
        }
        IpcEventPayload::MonitorProfilesUpdated { profiles } => {
            println!(
                "{}={}",
                aether_core::cli_text(lang, aether_core::CliMessage::MonitorLabelProfiles),
                profiles.len()
            );
            Ok(())
        }
        IpcEventPayload::Error { code, message } => {
            eprintln!("{code}: {message}");
            Ok(())
        }
        _ => print_json(reply),
    }
}

pub(crate) async fn execute_monitor_command(
    socket_path: &Path,
    action: MonitorCommand,
) -> Result<(), CliError> {
    match action {
        MonitorCommand::Profiles { action } => match action {
            MonitorProfilesCommand::List { json } => {
                let reply = send_ipc_request(
                    socket_path,
                    &IpcRequest::new(IpcCommand::GetMonitorProfiles),
                )
                .await?;
                format_monitor_status(&reply, json)
            }
            MonitorProfilesCommand::Save { label, mode, json } => {
                let presentation_mode = mode.map(|m| match m {
                    MonitorPresentModeArg::Extend => PresentationMode::Extend,
                    MonitorPresentModeArg::Mirror => PresentationMode::Mirror,
                });
                let reply = send_ipc_request(
                    socket_path,
                    &IpcRequest::new(IpcCommand::UpsertMonitorProfile {
                        label,
                        presentation_mode,
                    }),
                )
                .await?;
                format_monitor_event(&reply, json)
            }
            MonitorProfilesCommand::Remove { topology_key, json } => {
                let reply = send_ipc_request(
                    socket_path,
                    &IpcRequest::new(IpcCommand::DeleteMonitorProfile { topology_key }),
                )
                .await?;
                format_monitor_event(&reply, json)
            }
            MonitorProfilesCommand::Apply { topology_key, json } => {
                let reply = send_ipc_request(
                    socket_path,
                    &IpcRequest::new(IpcCommand::ApplyMonitorProfile { topology_key }),
                )
                .await?;
                format_monitor_event(&reply, json)
            }
        },
        MonitorCommand::Present { mode, json } => {
            let target = match mode {
                MonitorPresentModeArg::Extend => PresentationMode::Extend,
                MonitorPresentModeArg::Mirror => PresentationMode::Mirror,
            };
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetPresentationMode { mode: target }),
            )
            .await?;
            format_monitor_event(&reply, json)
        }
    }
}
