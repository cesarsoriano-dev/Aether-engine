mod api_cli;
mod bench_compare;
mod bench_report;
mod bundle_cli;
mod cli;
mod client;
mod commands_osd;
mod commands_session;
mod commands_system;
mod commands_theme;
mod commands_widgets;
mod cursor_build;
mod dedup_cli;
mod delta_cli;
mod demo_cli;
mod dev_commands;
mod doctor_diag;
mod doctor_fix;
mod downloader_http;
mod edition_cli;
mod fetch;
mod fetch_hook_cli;
mod fetch_v2;
mod font_cli;
mod gaming_cli;
mod icons_cli;
mod migrate_cli;
mod monitor_cli;
mod niri_cli;
mod plugin_cli;
mod portal_cli;
mod prompt_cli;
mod recorder_cli;
mod river_cli;
mod sandbox_cli;
mod scratchpad_cli;
mod screenshot;
mod share_cli;
mod store_cli;
mod streamer_cli;
mod sway_cli;
mod sync_cli;
mod tablet_cli;
mod theme_selector_tui;
mod themes_cli;
mod vault_cli;

use std::process::ExitCode;

use aether_protocol::{IpcCommand, IpcRequest};
use clap::Parser;

use crate::cli::{Cli, Command};
use crate::client::{CliError, resolve_socket_path, send_ipc_request};
use crate::commands_osd::execute_osd_command;
use crate::commands_session::{
    execute_apps_command, execute_bar_command, execute_clipboard_command, execute_dock_command,
    execute_files_command, execute_launcher_command, execute_palette_command,
    execute_screenshot_command, execute_session_command, execute_welcome_command,
};
use crate::commands_system::{
    BenchCommandArgs, execute_bench_command, execute_dnd_command, execute_keyboard_command,
    execute_language_command, execute_night_light_command, execute_settings_command,
};
use crate::commands_theme::{
    execute_sound_command, execute_theme_command, execute_wallpaper_command,
};
use crate::commands_widgets::{
    execute_cursor_command, execute_desktop_widgets_command, execute_widget_command,
};
use crate::dev_commands::{
    run_doctor, run_doctor_scan_conflicts, run_inspect, run_inspect_dev_ports,
    run_inspect_top_procs, run_notes_command, run_validate, run_vpn_status, run_vpn_toggle,
    run_watch,
};
use crate::fetch_hook_cli::{FetchCliArgs, execute_fetch_cli};
use crate::themes_cli::{run_restore, run_showcase};

#[tokio::main]
async fn main() -> ExitCode {
    let parsed = Cli::parse();
    match execute(parsed).await {
        Ok(code) => code,
        Err(err) => {
            let lang = aether_core::current_env_cli_language(None);
            eprintln!(
                "{}: {err}",
                aether_core::cli_text(lang, aether_core::CliMessage::ErrorPrefix)
            );
            ExitCode::FAILURE
        }
    }
}

async fn execute_doctor_command(
    socket_path: &std::path::Path,
    command: Command,
) -> Result<(), CliError> {
    let Command::Doctor {
        fix,
        dry_run,
        yes,
        scan_conflicts,
        json,
    } = command
    else {
        return Ok(());
    };
    if scan_conflicts {
        run_doctor_scan_conflicts()?;
    } else if fix {
        let opts =
            doctor_fix::DoctorFixOptions::from_env_with_ipc(dry_run, yes, socket_path).await?;
        let report = doctor_fix::run_doctor_fix_with_ipc(&opts, socket_path).await?;
        doctor_fix::print_doctor_fix_report(&report, json)?;
    } else {
        run_doctor(socket_path).await?;
    }
    Ok(())
}

async fn execute_status_command(socket_path: &std::path::Path) -> Result<(), CliError> {
    let reply = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
    let (edition, local_api_enabled) = match &reply.payload {
        aether_protocol::IpcEventPayload::FullStateSnapshot { state } => (
            edition_cli::resolve_active_edition(Some(state)),
            state.local_api_enabled,
        ),
        _ => (edition_cli::resolve_active_edition(None), false),
    };
    let (slug, tier) = edition_cli::edition_summary_fields(edition);
    let mut val = serde_json::to_value(&reply).map_err(aether_protocol::ProtocolError::from)?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("active_edition".to_owned(), serde_json::json!(slug));
        obj.insert("edition_tier".to_owned(), serde_json::json!(tier));
        obj.insert(
            "local_api_enabled".to_owned(),
            serde_json::json!(local_api_enabled),
        );
    }
    let rendered =
        serde_json::to_string_pretty(&val).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

async fn execute_notes_subcommand(
    socket_path: &std::path::Path,
    action: cli::NotesCommand,
) -> Result<(), CliError> {
    let (cmd, json) = match action {
        cli::NotesCommand::List { json } => (IpcCommand::GetState, json),
        cli::NotesCommand::Toggle { line, json } => {
            (IpcCommand::ToggleQuickNoteTask { line_index: line }, json)
        }
        cli::NotesCommand::Add { text, json } => (IpcCommand::AddQuickNoteTask { text }, json),
        cli::NotesCommand::Link { path, json } => {
            (IpcCommand::SetQuickNotesFilePath { path: Some(path) }, json)
        }
        cli::NotesCommand::Unlink { json } => {
            (IpcCommand::SetQuickNotesFilePath { path: None }, json)
        }
    };
    run_notes_command(socket_path, cmd, json).await
}

async fn execute_vpn_subcommand(
    socket_path: &std::path::Path,
    action: cli::VpnCommand,
) -> Result<(), CliError> {
    match action {
        cli::VpnCommand::Status { json } => run_vpn_status(socket_path, json).await,
        cli::VpnCommand::Up {
            target,
            backend,
            json,
        } => {
            let kind = match backend {
                cli::VpnBackendArg::Nm => aether_protocol::VpnBackendKind::NetworkManager,
                cli::VpnBackendArg::Tailscale => aether_protocol::VpnBackendKind::Tailscale,
            };
            run_vpn_toggle(socket_path, kind, target, true, json).await
        }
        cli::VpnCommand::Down {
            target,
            backend,
            json,
        } => {
            let kind = match backend {
                cli::VpnBackendArg::Nm => aether_protocol::VpnBackendKind::NetworkManager,
                cli::VpnBackendArg::Tailscale => aether_protocol::VpnBackendKind::Tailscale,
            };
            run_vpn_toggle(socket_path, kind, target, false, json).await
        }
    }
}

async fn execute(cli: Cli) -> Result<ExitCode, CliError> {
    let socket_path = resolve_socket_path(cli.socket)?;

    match cli.command {
        Command::Theme { action } => execute_theme_command(&socket_path, action).await?,
        Command::Wallpaper { action } => execute_wallpaper_command(&socket_path, action).await?,
        Command::Status { json: _ } => execute_status_command(&socket_path).await?,
        Command::Bench {
            iterations,
            image,
            report,
            out,
            check_budgets,
            shell_dir,
            offline,
            compare,
        } => {
            let args = BenchCommandArgs {
                iterations,
                image: image.as_deref(),
                report,
                out: out.as_deref(),
                check_budgets,
                shell_dir: shell_dir.as_deref(),
                offline,
                compare,
            };
            return execute_bench_command(&socket_path, &args).await;
        }
        Command::Fetch {
            action,
            asset,
            loops,
            columns,
            rows,
            static_frame,
            protocol,
            no_fastfetch,
        } => {
            execute_fetch_cli(
                &socket_path,
                FetchCliArgs {
                    action,
                    asset,
                    loops,
                    columns,
                    rows,
                    static_frame,
                    protocol,
                    no_fastfetch,
                },
            )
            .await?;
        }
        cmd @ Command::Doctor { .. } => execute_doctor_command(&socket_path, cmd).await?,
        Command::Validate { manifest } => run_validate(&manifest)?,
        Command::Watch { command } => {
            let code = run_watch(&socket_path, &command).await?;
            let clamped = u8::try_from(code.clamp(0, 255)).unwrap_or(1);
            return Ok(ExitCode::from(clamped));
        }
        Command::Widget { action } => execute_widget_command(&socket_path, action).await?,
        Command::Inspect { action } => match action {
            None => run_inspect(&socket_path).await?,
            Some(cli::InspectCommand::TopProcs { limit, json }) => {
                run_inspect_top_procs(&socket_path, limit, json).await?;
            }
            Some(cli::InspectCommand::DevPorts { json }) => {
                run_inspect_dev_ports(&socket_path, json).await?;
            }
        },
        Command::Vpn { action } => execute_vpn_subcommand(&socket_path, action).await?,
        Command::Notes { action } => execute_notes_subcommand(&socket_path, action).await?,
        Command::Showcase => run_showcase(&socket_path).await?,
        Command::Restore { snapshot } => run_restore(snapshot.as_deref())?,
        Command::Lock => {
            let reply =
                send_ipc_request(&socket_path, &IpcRequest::new(IpcCommand::LockSession)).await?;
            print_json(&reply)?;
        }
        Command::TogglePicker => {
            let reply = send_ipc_request(
                &socket_path,
                &IpcRequest::new(IpcCommand::ToggleWallpaperPicker),
            )
            .await?;
            print_json(&reply)?;
        }
        other => execute_runtime_command(&socket_path, other).await?,
    }

    Ok(ExitCode::SUCCESS)
}

async fn execute_runtime_command(
    socket_path: &std::path::Path,
    command: Command,
) -> Result<(), CliError> {
    match command {
        Command::Settings { action } => execute_settings_command(socket_path, action).await,
        Command::Studio => {
            let reply = send_ipc_request(
                socket_path,
                &aether_protocol::IpcRequest::new(aether_protocol::IpcCommand::ToggleSettingsHub),
            )
            .await?;
            print_json(&reply)
        }
        Command::Api { action } => api_cli::execute_api_command(socket_path, action).await,
        Command::Plugin { action } => plugin_cli::execute_plugin_command(action),
        Command::Keyboard { action } => execute_keyboard_command(socket_path, action).await,
        Command::NightLight { target } => execute_night_light_command(socket_path, &target).await,
        Command::Dnd { mode } => execute_dnd_command(socket_path, mode).await,
        Command::Profile { action } => {
            vault_cli::execute_profile_subcommand(socket_path, action).await
        }
        Command::Language { action } => execute_language_command(socket_path, action).await,
        Command::Bar { action, surface } => execute_bar_command(socket_path, action, surface).await,
        Command::Launcher { action } => execute_launcher_command(socket_path, action).await,
        Command::Palette { action } => execute_palette_command(socket_path, action).await,
        Command::Files { action } => execute_files_command(socket_path, action).await,
        Command::Clipboard { action } => execute_clipboard_command(socket_path, action).await,
        Command::Dock { action } => execute_dock_command(socket_path, action).await,
        Command::Osd { action } => execute_osd_command(socket_path, action).await,
        Command::Sound { action } => execute_sound_command(socket_path, action).await,
        Command::Apps { action } => execute_apps_command(socket_path, action).await,
        Command::Widgets { action } => execute_desktop_widgets_command(socket_path, action).await,
        Command::Cursor { action } => execute_cursor_command(socket_path, action).await,
        Command::Session { action } => execute_session_command(socket_path, action).await,
        Command::Screenshot { action } => execute_screenshot_command(socket_path, action).await,
        Command::Welcome { action } => execute_welcome_command(socket_path, action).await,
        other => execute_feature_command(socket_path, other).await,
    }
}

async fn execute_feature_command(
    socket_path: &std::path::Path,
    command: Command,
) -> Result<(), CliError> {
    match command {
        Command::Edition { action } => {
            edition_cli::execute_edition_command(socket_path, action).await
        }
        Command::Niri { action } => niri_cli::execute_niri_command(socket_path, action).await,
        Command::Sway { action } => sway_cli::execute_sway_command(socket_path, action).await,
        Command::River { action } => river_cli::execute_river_command(socket_path, action).await,
        Command::Gaming { action } => gaming_cli::execute_gaming_command(socket_path, action).await,
        Command::Monitor { action } => {
            monitor_cli::execute_monitor_command(socket_path, action).await
        }
        Command::Streamer { action } => {
            streamer_cli::execute_streamer_command(socket_path, action).await
        }
        Command::Store { action } => store_cli::execute_store_command(socket_path, action).await,
        Command::Scratchpad { action } => {
            scratchpad_cli::execute_scratchpad_command(socket_path, action).await
        }
        Command::Pip { action } => scratchpad_cli::execute_pip_command(socket_path, action).await,
        Command::Font { action } => font_cli::execute_font_command(action).await,
        Command::Prompt { action } => prompt_cli::execute_prompt_command(socket_path, action).await,
        Command::Demo {
            themes,
            count,
            interval_ms,
            overlay_preview,
            safe,
            dry_run,
            json,
        } => {
            let opts = demo_cli::DemoCliOptions {
                themes,
                count,
                interval_ms,
                overlay_preview,
                safe,
                dry_run,
                json,
            };
            demo_cli::execute_demo_command(socket_path, opts).await
        }
        Command::Migrate {
            from,
            input,
            output,
            dry_run,
            apply,
            json,
        } => {
            let opts = migrate_cli::MigrateCliOptions {
                from,
                input,
                output,
                dry_run,
                apply,
                json,
            };
            migrate_cli::execute_migrate_command(opts)
        }
        Command::Icons { action } => icons_cli::execute_icons_command(action),
        Command::Sync { action } => sync_cli::execute_sync_command(action),
        Command::Tablet { action } => tablet_cli::execute_tablet_command(action),
        Command::Recorder { action } => {
            recorder_cli::execute_recorder_command(socket_path, action).await
        }
        Command::Bundle { action } => bundle_cli::execute_bundle_command(action),
        Command::Share { action } => share_cli::execute_share_command(action),
        Command::Portal { action } => portal_cli::execute_portal_command(action),
        _ => Ok(()),
    }
}

pub(crate) fn print_json(event: &aether_protocol::IpcEvent) -> Result<(), CliError> {
    let rendered =
        serde_json::to_string_pretty(event).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    #[test]
    fn parses_status_json_flag_and_i3_state_without_wayland_fields() {
        let parsed = Cli::try_parse_from(["aetherctl", "status", "--json"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Status { json: true },
                ..
            })
        ));
        let raw = serde_json::json!({
            "protocol_version": aether_protocol::IPC_PROTOCOL_VERSION,
            "state_revision": 1,
            "active_theme": "evergreen",
            "mode": "dark",
            "accent_color": "#4c9a6e",
            "wallpapers": {},
            "compositor": "i3",
            "display_backend": "x11"
        });
        let state: Result<aether_protocol::ActiveState, _> = serde_json::from_value(raw);
        assert!(state.is_ok());
        if let Ok(state) = state {
            assert_eq!(state.compositor.as_deref(), Some("i3"));
            assert_eq!(state.display_backend.as_deref(), Some("x11"));
        }
    }

    #[test]
    fn resolves_explicit_socket_override() {
        let explicit = PathBuf::from("/tmp/custom-aether.sock");
        let resolved = resolve_socket_path(Some(explicit.clone()));
        assert!(matches!(resolved, Ok(path) if path == explicit));
    }

    #[test]
    fn parses_fetch_subcommand_with_defaults() {
        let parsed = Cli::try_parse_from(["aetherctl", "fetch", "logo.webp"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Fetch {
                    action: None,
                    asset: Some(_),
                    loops: 1,
                    columns: 26,
                    rows: 14,
                    static_frame: false,
                    protocol: crate::cli::FetchProtocolArg::Auto,
                    no_fastfetch: false,
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_fetch_subcommand_without_asset_argument() {
        let parsed = Cli::try_parse_from(["aetherctl", "fetch"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Fetch {
                    action: None,
                    asset: None,
                    ..
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_fetch_protocol_flags_and_hook_subcommands() {
        let flags = Cli::try_parse_from([
            "aetherctl",
            "fetch",
            "--static",
            "--protocol",
            "kitty-static",
            "--no-fastfetch",
            "--loops",
            "0",
        ]);
        assert!(matches!(
            flags,
            Ok(Cli {
                command: Command::Fetch {
                    action: None,
                    static_frame: true,
                    protocol: crate::cli::FetchProtocolArg::KittyStatic,
                    no_fastfetch: true,
                    loops: 0,
                    ..
                },
                ..
            })
        ));

        let hook_status = Cli::try_parse_from(["aetherctl", "fetch", "hook", "status", "--json"]);
        assert!(matches!(
            hook_status,
            Ok(Cli {
                command: Command::Fetch {
                    action: Some(crate::cli::FetchSubcommand::Hook {
                        action: crate::cli::FetchHookCommand::Status { json: true }
                    }),
                    ..
                },
                ..
            })
        ));

        let hook_install =
            Cli::try_parse_from(["aetherctl", "fetch", "hook", "install", "--shell", "zsh"]);
        assert!(matches!(
            hook_install,
            Ok(Cli {
                command: Command::Fetch {
                    action: Some(crate::cli::FetchSubcommand::Hook {
                        action: crate::cli::FetchHookCommand::Install {
                            shell: crate::cli::FetchShellArg::Zsh
                        }
                    }),
                    ..
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_toggle_picker_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "toggle-picker"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::TogglePicker,
                ..
            })
        ));
    }

    #[test]
    fn kitty_fetch_helpers_detect_animated_webp_and_compute_row() {
        let animated_header = b"RIFF\x24\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x00\x00\x00\x00ANIM";
        let static_header = b"RIFF\x24\x00\x00\x00WEBPVP8 \x0a\x00\x00\x00";
        assert!(crate::fetch::is_animated_webp(animated_header));
        assert!(!crate::fetch::is_animated_webp(static_header));
        assert_eq!(crate::fetch::parse_csi_cursor_row(b"\x1b[24;1R"), Some(24));
        assert_eq!(crate::fetch::compute_kitty_place_row(Some(17), 16, 14), 1);
        assert_eq!(crate::fetch::compute_kitty_place_row(Some(24), 16, 14), 8);
    }

    #[test]
    fn kitty_graphics_encoder_splits_large_frame_into_chunks() {
        let frame = crate::fetch::FetchFrame {
            width: 64,
            height: 64,
            rgba: vec![255u8; 64 * 64 * 4],
            delay_ms: 80,
        };
        let chunks = crate::fetch::encode_kitty_frame_chunks(&frame, 1, 28, 14);
        assert!(
            chunks.len() > 1
                && chunks[0].contains("m=1;")
                && chunks.last().is_some_and(|c| c.contains("m=0;"))
        );
    }

    #[test]
    fn kitty_in_place_animation_emits_transmit_frame_and_start_sequences() {
        let frames = vec![
            crate::fetch::FetchFrame {
                width: 4,
                height: 4,
                rgba: vec![255u8; 4 * 4 * 4],
                delay_ms: 50,
            },
            crate::fetch::FetchFrame {
                width: 4,
                height: 4,
                rgba: vec![128u8; 4 * 4 * 4],
                delay_ms: 50,
            },
        ];
        let sequences = crate::fetch::build_kitty_in_place_sequences(&frames, 1, 28, 14);
        assert!(
            sequences.len() == 3
                && sequences[0].contains("a=T,")
                && sequences[1].contains("a=f,")
                && sequences[2] == "\x1b_Ga=a,i=1,s=3,v=1,q=2\x1b\\"
        );
    }

    #[test]
    fn kitty_in_place_animation_frame_uses_a_equals_f_without_cursor_advance() {
        let frame = crate::fetch::FetchFrame {
            width: 4,
            height: 4,
            rgba: vec![64u8; 4 * 4 * 4],
            delay_ms: 75,
        };
        let seqs = crate::fetch::encode_kitty_animation_frame_chunks(&frame, 1);
        assert!(seqs.len() == 1 && seqs[0].contains("a=f,f=32,i=1,s=4,v=4,z=75,X=1,q=2"));
    }

    #[test]
    fn parses_watch_subcommand_with_trailing_args() {
        let parsed = Cli::try_parse_from(["aetherctl", "watch", "--", "cargo", "test"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Watch { .. },
                ..
            })
        ));
    }

    #[test]
    fn parses_bench_report_and_welcome_subcommands() {
        let bench = Cli::try_parse_from([
            "aetherctl",
            "bench",
            "--report",
            "markdown",
            "--check-budgets",
            "--offline",
        ]);
        assert!(matches!(
            bench,
            Ok(Cli {
                command: Command::Bench {
                    report: Some(crate::cli::BenchReportArg::Markdown),
                    check_budgets: true,
                    offline: true,
                    ..
                },
                ..
            })
        ));

        for sub in ["open", "close", "complete", "status"] {
            let parsed = Cli::try_parse_from(["aetherctl", "welcome", sub]);
            assert!(matches!(
                parsed,
                Ok(Cli {
                    command: Command::Welcome { .. },
                    ..
                })
            ));
        }
    }
}
