use std::path::Path;

use aether_protocol::{
    GamingProfileRule, IpcCommand, IpcEvent, IpcEventPayload, IpcRequest, MonitorVrrMode,
    PerformanceProfile,
};

use crate::cli::{GamingCommand, GamingProfileArg, GamingVrrArg, ToggleStateArg};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;

fn format_gaming_status(reply: &IpcEvent, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(reply);
    }
    if let IpcEventPayload::GamingStatusReady { status } = &reply.payload {
        let s = &status.session;
        let restore = s
            .last_restore_ms
            .map_or_else(|| "n/a".to_owned(), |ms| format!("{ms:.3} ms"));
        println!(
            "active={} app_id={} kbd_lock={} (supported={}) escape='{}' last_restore={} profiles={}",
            s.active,
            s.steam_app_id.as_deref().unwrap_or("none"),
            s.keyboard_lock_active,
            s.keyboard_lock_supported,
            s.keyboard_lock_escape_chord,
            restore,
            status.profiles.len()
        );
        return Ok(());
    }
    print_json(reply)
}

fn format_gaming_list(reply: &IpcEvent, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(reply);
    }
    if let IpcEventPayload::GamingStatusReady { status } = &reply.payload {
        if status.profiles.is_empty() {
            println!("no gaming profiles configured");
            return Ok(());
        }
        for p in &status.profiles {
            println!(
                "{}  label='{}'  vrr={:?}  tearing={}  perf={:?}  kbd_lock={}",
                p.steam_app_id,
                p.label,
                p.vrr_mode,
                p.allow_tearing,
                p.performance_profile,
                p.keyboard_lock
            );
        }
        return Ok(());
    }
    print_json(reply)
}

pub(crate) async fn execute_gaming_command(
    socket_path: &Path,
    action: GamingCommand,
) -> Result<(), CliError> {
    match action {
        GamingCommand::Status { json } => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetGamingStatus))
                    .await?;
            format_gaming_status(&reply, json)
        }
        GamingCommand::List { json } => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetGamingStatus))
                    .await?;
            format_gaming_list(&reply, json)
        }
        GamingCommand::Set {
            app_id,
            label,
            vrr,
            tearing,
            profile,
            kbd_lock,
            ..
        } => {
            let vrr_mode = vrr.map(|v| match v {
                GamingVrrArg::Off => MonitorVrrMode::Off,
                GamingVrrArg::On => MonitorVrrMode::On,
                GamingVrrArg::Fullscreen => MonitorVrrMode::FullscreenOnly,
            });
            let performance_profile = profile.map(|p| match p {
                GamingProfileArg::PowerSaver => PerformanceProfile::PowerSaver,
                GamingProfileArg::Balanced => PerformanceProfile::Balanced,
                GamingProfileArg::Performance => PerformanceProfile::Performance,
            });
            let rule = GamingProfileRule {
                steam_app_id: app_id,
                label,
                vrr_mode,
                allow_tearing: tearing,
                performance_profile,
                keyboard_lock: kbd_lock,
            };
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::UpsertGamingProfile {
                    rule: Box::new(rule),
                }),
            )
            .await?;
            print_json(&reply)
        }
        GamingCommand::Remove { app_id, .. } => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::DeleteGamingProfile {
                    steam_app_id: app_id,
                }),
            )
            .await?;
            print_json(&reply)
        }
        GamingCommand::KbdLock { state, .. } => {
            let enabled = matches!(state, ToggleStateArg::On);
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetGameKeyboardLock { enabled }),
            )
            .await?;
            print_json(&reply)
        }
    }
}
