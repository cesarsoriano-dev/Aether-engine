use std::path::Path;

use aether_protocol::{IpcCommand, IpcEvent, IpcEventPayload, IpcRequest, PresentationMode};

use crate::cli::{MonitorCommand, MonitorPresentModeArg, MonitorProfilesCommand};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;

fn format_monitor_status(reply: &IpcEvent, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(reply);
    }
    if let IpcEventPayload::MonitorProfilesStatusReady { status } = &reply.payload {
        println!(
            "topology={} mode={:?} mirror_supported={} active_profile={} connected={} profiles={}",
            if status.topology_key.is_empty() {
                "none"
            } else {
                &status.topology_key
            },
            status.presentation_mode,
            status.mirror_supported,
            status.active_profile_key.as_deref().unwrap_or("none"),
            status.connected.len(),
            status.profiles.len()
        );
        for fp in &status.connected {
            println!(
                "  connected: {}  make='{}'  model='{}'  serial='{}'  edid={}",
                fp.connector, fp.make, fp.model, fp.serial, fp.edid_hash
            );
        }
        for profile in &status.profiles {
            println!(
                "  profile: {}  label='{}'  mode={:?}  outputs={}",
                profile.topology_key,
                profile.label,
                profile.presentation_mode,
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
    match &reply.payload {
        IpcEventPayload::PresentationModeChanged {
            mode,
            mirror_supported,
            active_profile_key,
        } => {
            println!(
                "presentation_mode={mode:?} mirror_supported={mirror_supported} active_profile={}",
                active_profile_key.as_deref().unwrap_or("none")
            );
            Ok(())
        }
        IpcEventPayload::MonitorProfilesUpdated { profiles } => {
            println!("profiles={}", profiles.len());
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
