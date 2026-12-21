use aether_protocol::{
    IpcCommand, IpcRequest, MonitorName, SafeRelativePath, SoundEffectsMode, SystemSoundEvent,
    ThemeId, WallpaperTransition,
};

use crate::cli::{SoundCommand, SoundEventArg, SoundModeArg, ThemeCommand, WallpaperCommand};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;
use crate::themes_cli::{
    InstallConfirmation, ThemeInstallOptions, ThemeVerifyOptions, run_theme_audit, run_theme_build,
    run_theme_install, run_theme_keygen, run_theme_new, run_theme_sign, run_theme_verify,
};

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
        ThemeCommand::Build {
            theme_dir,
            output,
            sign_key,
        } => {
            run_theme_build(&theme_dir, output.as_deref(), sign_key.as_deref())?;
        }
        ThemeCommand::Install {
            source,
            sha256,
            target_dir,
            confirm_install,
            signature,
            pubkey,
            pubkey_file,
            allow_unsigned,
        } => {
            let confirmation = if confirm_install {
                InstallConfirmation::Preconfirmed
            } else {
                InstallConfirmation::PromptUser
            };
            let options = ThemeInstallOptions {
                source: &source,
                expected_sha256: &sha256,
                target_themes_dir: &target_dir,
                confirmation,
                signature_path: signature.as_deref(),
                pubkey_inline: pubkey.as_deref(),
                pubkey_file: pubkey_file.as_deref(),
                allow_unsigned,
            };
            run_theme_install(&options)?;
        }
        ThemeCommand::Keygen {
            secret_out,
            public_out,
        } => {
            run_theme_keygen(&secret_out, &public_out)?;
        }
        ThemeCommand::Sign { file, key, output } => {
            run_theme_sign(&file, key.as_deref(), output.as_deref())?;
        }
        ThemeCommand::Verify {
            file,
            signature,
            pubkey,
            pubkey_file,
            sha256,
        } => {
            let options = ThemeVerifyOptions {
                file: &file,
                signature_path: signature.as_deref(),
                pubkey_inline: pubkey.as_deref(),
                pubkey_file: pubkey_file.as_deref(),
                expected_sha256: sha256.as_deref(),
            };
            run_theme_verify(&options)?;
        }
        ThemeCommand::Audit { theme_dir } => {
            run_theme_audit(&theme_dir)?;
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
        WallpaperCommand::Transition { mode } => {
            IpcRequest::new(IpcCommand::SetWallpaperTransition {
                transition: mode.parse::<WallpaperTransition>()?,
            })
        }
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
    fn parses_wallpaper_transition_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "wallpaper", "transition", "eclipse_iris"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Wallpaper {
                    action: WallpaperCommand::Transition { .. }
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

    #[test]
    fn parses_theme_security_and_audit_subcommands() {
        let keygen = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "keygen",
            "--secret-out",
            "/tmp/test.key",
            "--public-out",
            "/tmp/test.pub",
        ]);
        assert!(matches!(
            keygen,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Keygen { .. }
                },
                ..
            })
        ));

        let sign = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "sign",
            "themes/registry.json",
            "--key",
            "/tmp/test.key",
        ]);
        assert!(matches!(
            sign,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Sign { .. }
                },
                ..
            })
        ));

        let verify = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "verify",
            "themes/registry.json",
            "--pubkey-file",
            "/tmp/test.pub",
        ]);
        assert!(matches!(
            verify,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Verify { .. }
                },
                ..
            })
        ));

        let audit = Cli::try_parse_from(["aetherctl", "theme", "audit", "themes/evergreen"]);
        assert!(matches!(
            audit,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Audit { .. }
                },
                ..
            })
        ));

        let install_unsigned = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "install",
            "evergreen.aether.tar.zst",
            "--sha256",
            "0000000000000000000000000000000000000000000000000000000000000000",
            "--allow-unsigned",
        ]);
        assert!(matches!(
            install_unsigned,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Install {
                        allow_unsigned: true,
                        ..
                    }
                },
                ..
            })
        ));
    }
}
