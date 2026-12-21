//! Theme, wallpaper, and system sound effects CLI commands.

use aether_protocol::{
    IpcCommand, IpcRequest, MonitorName, SafeRelativePath, SoundEffectsMode, SystemSoundEvent,
    ThemeId,
};

use crate::cli::{SoundCommand, SoundEventArg, SoundModeArg, ThemeCommand, WallpaperCommand};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;
use crate::themes_cli::{InstallConfirmation, run_theme_build, run_theme_install, run_theme_new};

pub(crate) async fn execute_sound_command(
    socket_path: &std::path::Path,
    action: SoundCommand,
) -> Result<(), CliError> {
    let request = match action {
        SoundCommand::Play { event } => {
            let mapped = match event {
                SoundEventArg::Startup => SystemSoundEvent::SessionStartup,
                SoundEventArg::Shutdown => SystemSoundEvent::SessionShutdown,
                SoundEventArg::Lock => SystemSoundEvent::SessionLock,
                SoundEventArg::Volume => SystemSoundEvent::VolumeTick,
                SoundEventArg::Theme => SystemSoundEvent::ThemeChanged,
                SoundEventArg::Overlay => SystemSoundEvent::OverlayOpen,
            };
            IpcRequest::new(IpcCommand::PlaySystemSound { event: mapped })
        }
        SoundCommand::Mode { mode } => {
            let mapped = match mode {
                SoundModeArg::On => SoundEffectsMode::Enabled,
                SoundModeArg::Off => SoundEffectsMode::Muted,
            };
            IpcRequest::new(IpcCommand::SetSoundEffectsMode { mode: mapped })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_theme_command(
    socket_path: &std::path::Path,
    action: ThemeCommand,
) -> Result<(), CliError> {
    match action {
        ThemeCommand::Apply { theme_id } => {
            let request = IpcRequest::new(IpcCommand::ApplyTheme {
                theme_id: ThemeId::new(theme_id)?,
            });
            let reply = send_ipc_request(socket_path, &request).await?;
            print_json(&reply)?;
        }
        ThemeCommand::New { theme_id, output } => {
            run_theme_new(&theme_id, &output)?;
        }
        ThemeCommand::Build { theme_dir, output } => {
            run_theme_build(&theme_dir, output.as_deref())?;
        }
        ThemeCommand::Install {
            source,
            sha256,
            target_dir,
            confirm_install,
        } => {
            let mode = if confirm_install {
                InstallConfirmation::Preconfirmed
            } else {
                InstallConfirmation::PromptUser
            };
            run_theme_install(&source, &sha256, &target_dir, mode)?;
        }
    }
    Ok(())
}

pub(crate) async fn execute_wallpaper_command(
    socket_path: &std::path::Path,
    action: WallpaperCommand,
) -> Result<(), CliError> {
    let request = match action {
        WallpaperCommand::Set { monitor, path } => IpcRequest::new(IpcCommand::SetWallpaper {
            monitor: MonitorName::new(monitor)?,
            path: SafeRelativePath::new(path)?,
        }),
        WallpaperCommand::Next { monitor } => IpcRequest::new(IpcCommand::NextWallpaper {
            monitor: monitor.map(MonitorName::new).transpose()?,
        }),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::{
        Cli, Command, SoundCommand, SoundEventArg, SoundModeArg, ThemeCommand, WallpaperCommand,
    };

    #[test]
    fn parses_theme_apply_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "theme", "apply", "evergreen"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Apply { .. }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_wallpaper_set_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "wallpaper", "set", "DP-1", "lluvia.jpg"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Wallpaper {
                    action: WallpaperCommand::Set { .. }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_wallpaper_next_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "wallpaper", "next", "--monitor", "DP-1"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Wallpaper {
                    action: WallpaperCommand::Next { monitor: Some(_) }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_sound_play_startup_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "sound", "play", "startup"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Sound {
                    action: SoundCommand::Play {
                        event: SoundEventArg::Startup
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_sound_mode_off_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "sound", "mode", "off"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Sound {
                    action: SoundCommand::Mode {
                        mode: SoundModeArg::Off
                    }
                },
                ..
            })
        ));
    }
}
