use std::path::Path;

use aether_protocol::{
    GamingProfileRule, IpcCommand, IpcEvent, IpcEventPayload, IpcRequest, MonitorVrrMode,
    PerformanceProfile,
};

use crate::cli::{GamingCommand, GamingProfileArg, GamingVrrArg, ToggleStateArg};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;

fn bool_label(lang: aether_protocol::UiLanguage, value: bool) -> &'static str {
    let msg = if value {
        aether_core::CliMessage::Yes
    } else {
        aether_core::CliMessage::No
    };
    aether_core::cli_text(lang, msg)
}

fn format_gaming_status(reply: &IpcEvent, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(reply);
    }
    if let IpcEventPayload::GamingStatusReady { status } = &reply.payload {
        let lang = aether_core::current_env_cli_language(None);
        let s = &status.session;
        let none_lbl = aether_core::cli_text(lang, aether_core::CliMessage::ErrNone);
        let restore = s.last_restore_ms.map_or_else(
            || aether_core::cli_text(lang, aether_core::CliMessage::ErrNotAvailable).to_owned(),
            |ms| format!("{ms:.3} ms"),
        );
        println!(
            "{}={} {}={} {}={} ({}={}) {}='{}' {}={} {}={}",
            aether_core::cli_text(lang, aether_core::CliMessage::GamingStatusLabelActive),
            bool_label(lang, s.active),
            aether_core::cli_text(lang, aether_core::CliMessage::GamingStatusLabelApp),
            s.steam_app_id.as_deref().unwrap_or(none_lbl),
            aether_core::cli_text(lang, aether_core::CliMessage::GamingStatusLabelLock),
            bool_label(lang, s.keyboard_lock_active),
            aether_core::cli_text(lang, aether_core::CliMessage::GamingStatusLabelSupported),
            bool_label(lang, s.keyboard_lock_supported),
            aether_core::cli_text(lang, aether_core::CliMessage::GamingStatusLabelEscape),
            s.keyboard_lock_escape_chord,
            aether_core::cli_text(lang, aether_core::CliMessage::GamingStatusLabelRestore),
            restore,
            aether_core::cli_text(lang, aether_core::CliMessage::GamingStatusLabelProfiles),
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
        let lang = aether_core::current_env_cli_language(None);
        if status.profiles.is_empty() {
            println!(
                "{}",
                aether_core::cli_text(lang, aether_core::CliMessage::GamingNoProfiles)
            );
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
        GamingCommand::HdrVrr {
            monitor,
            hdr,
            vrr,
            app_id,
            json,
        } => run_gaming_hdr_vrr(&monitor, hdr, vrr, app_id, json),
    }
}

fn run_gaming_hdr_vrr(
    monitor: &str,
    hdr: Option<ToggleStateArg>,
    vrr: Option<GamingVrrArg>,
    app_id: Option<String>,
    json: bool,
) -> Result<(), CliError> {
    let xdg = aether_core::XdgPaths::from_env()?;
    let path = aether_core::gaming_hdr_vrr_state_path(&xdg);
    let mut states = aether_core::load_hdr_vrr_states(&path);
    let hdr_bool = hdr.map(|h| matches!(h, ToggleStateArg::On));
    let vrr_mode = vrr.map(|v| match v {
        GamingVrrArg::Off => MonitorVrrMode::Off,
        GamingVrrArg::On => MonitorVrrMode::On,
        GamingVrrArg::Fullscreen => MonitorVrrMode::FullscreenOnly,
    });
    let updated =
        aether_core::upsert_hdr_vrr_state(&mut states, monitor, hdr_bool, vrr_mode, app_id)?;
    aether_core::save_hdr_vrr_states_atomic(&path, &states)?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&updated).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        println!(
            "monitor={} hdr={} vrr={:?} app={}",
            updated.monitor,
            updated.hdr_enabled,
            updated.vrr_mode,
            updated.steam_app_id.as_deref().unwrap_or("global")
        );
    }
    Ok(())
}
