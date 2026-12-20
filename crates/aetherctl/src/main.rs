//! `aetherctl` — CLI binary for Aether Engine v2.1.

mod cli;
mod client;
mod dev_commands;
mod fetch;
mod screenshot;
mod themes_cli;

use std::process::ExitCode;

use aether_protocol::{
    BarPosition, BarStyle, ColorTemperature, CursorSize, CursorThemeName, CursorThemeSource,
    DesktopWidgetsConfig, DockVisibilityMode, EditModeState, HexColor, IpcCommand, IpcEventPayload,
    IpcRequest, KeyboardLayout, MonitorName, NightLightState, NotificationMode, OsdKind,
    PerformanceProfile, PetAssetPath, PetAssetSource, PetMotionMode, ProtocolError,
    SafeRelativePath, SoundEffectsMode, SystemSoundEvent, ThemeId, UiLanguage, WidgetId,
    WidgetKind, WidgetLayoutPreset, WidgetUpdate,
};
use clap::Parser;

use crate::cli::{
    AppsCommand, BarCommand, BarPositionArg, BarStyleArg, Cli, ClipboardCommand, Command,
    CursorCommand, DesktopWidgetsCommand, DndArg, DockCommand, DockModeArg, KeyboardCommand,
    LanguageArg, LanguageCommand, LauncherCommand, OsdCommand, PetCommand, PetModeArg, ProfileArg,
    ScreenshotCommand, SessionCommand, SessionTargetArg, SettingsCommand, SoundCommand,
    SoundEventArg, SoundModeArg, ThemeCommand, WallpaperCommand, WidgetCommand,
};
use crate::client::{CliError, resolve_socket_path, run_benchmark, send_ipc_request};
use crate::dev_commands::{run_doctor, run_inspect, run_validate, run_watch};
use crate::fetch::{FetchConfig, resolve_active_fetch_asset, run_fetch};
use crate::screenshot::{ScreenshotMode, run_screenshot};
use crate::themes_cli::{
    InstallConfirmation, run_restore, run_showcase, run_theme_build, run_theme_install,
    run_theme_new,
};

#[tokio::main]
async fn main() -> ExitCode {
    let parsed = Cli::parse();
    match execute(parsed).await {
        Ok(code) => code,
        Err(err) => {
            eprintln!("aetherctl error: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn execute(cli: Cli) -> Result<ExitCode, CliError> {
    let socket_path = resolve_socket_path(cli.socket)?;

    match cli.command {
        Command::Theme { action } => execute_theme_command(&socket_path, action).await?,
        Command::Wallpaper { action } => execute_wallpaper_command(&socket_path, action).await?,
        Command::Status => {
            let reply =
                send_ipc_request(&socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
            print_json(&reply)?;
        }
        Command::Bench { iterations, image } => {
            execute_bench_command(&socket_path, iterations, image.as_deref()).await?;
        }
        Command::Fetch {
            asset,
            loops,
            columns,
            rows,
        } => {
            let asset_path = match asset {
                Some(explicit) => explicit,
                None => resolve_active_fetch_asset(&socket_path).await?,
            };
            let config = FetchConfig {
                asset_path,
                loops,
                columns,
                rows,
            };
            run_fetch(&config).await?;
        }
        Command::Doctor => run_doctor(&socket_path).await?,
        Command::Validate { manifest } => run_validate(&manifest)?,
        Command::Watch { command } => {
            let code = run_watch(&socket_path, &command).await?;
            let clamped = u8::try_from(code.clamp(0, 255)).unwrap_or(1);
            return Ok(ExitCode::from(clamped));
        }
        Command::Widget { action } => execute_widget_command(&socket_path, action).await?,
        Command::Inspect => run_inspect(&socket_path).await?,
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
        Command::Keyboard { action } => execute_keyboard_command(socket_path, action).await,
        Command::NightLight { target } => execute_night_light_command(socket_path, &target).await,
        Command::Dnd { mode } => execute_dnd_command(socket_path, mode).await,
        Command::Profile { profile } => execute_profile_command(socket_path, profile).await,
        Command::Language { action } => execute_language_command(socket_path, action).await,
        Command::Bar { action } => execute_bar_command(socket_path, action).await,
        Command::Launcher { action } => execute_launcher_command(socket_path, action).await,
        Command::Clipboard { action } => execute_clipboard_command(socket_path, action).await,
        Command::Dock { action } => execute_dock_command(socket_path, action).await,
        Command::Osd { action } => execute_osd_command(socket_path, action).await,
        Command::Sound { action } => execute_sound_command(socket_path, action).await,
        Command::Apps { action } => execute_apps_command(socket_path, action).await,
        Command::Widgets { action } => execute_desktop_widgets_command(socket_path, action).await,
        Command::Cursor { action } => execute_cursor_command(socket_path, action).await,
        Command::Session { action } => execute_session_command(socket_path, action).await,
        Command::Screenshot { action } => execute_screenshot_command(socket_path, action).await,
        _ => Ok(()),
    }
}

async fn execute_session_command(
    socket_path: &std::path::Path,
    action: SessionCommand,
) -> Result<(), CliError> {
    match action {
        SessionCommand::Toggle => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ToggleSessionOverlay),
            )
            .await?;
            print_json(&reply)
        }
        SessionCommand::Suspend => {
            let _ = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::LockSession)).await;
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            let _ = tokio::process::Command::new("systemctl")
                .arg("suspend")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .await;
            Ok(())
        }
        SessionCommand::Switch { target } => switch_session_shell(target).await,
    }
}

async fn run_quiet_cmd(program: &str, args: &[&str]) -> bool {
    tokio::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
        .is_ok_and(|s| s.success())
}

async fn spawn_detached_in_session(cmd: &str) {
    if run_quiet_cmd("hyprctl", &["dispatch", "exec", cmd]).await {
        return;
    }
    let _ = std::process::Command::new("sh")
        .args(["-c", &format!("nohup {cmd} >/dev/null 2>&1 &")])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

async fn switch_session_shell(target: SessionTargetArg) -> Result<(), CliError> {
    match target {
        SessionTargetArg::Aether => {
            let _ = run_quiet_cmd("pkill", &["-x", "waybar"]).await;
            let _ = run_quiet_cmd("pkill", &["-x", "swww-daemon"]).await;
            let started = run_quiet_cmd(
                "systemctl",
                &["--user", "start", "aetherd.service", "aether-shell.service"],
            )
            .await;
            if !started {
                return Err(CliError::Io {
                    path: std::path::PathBuf::from("systemctl"),
                    source: std::io::Error::other(
                        "failed to start aetherd.service and aether-shell.service",
                    ),
                });
            }
            let _ = run_quiet_cmd("hyprctl", &["reload"]).await;
            println!(r#"{{"session_shell":"aether","status":"active"}}"#);
        }
        SessionTargetArg::Hyde => {
            let _ = run_quiet_cmd(
                "systemctl",
                &["--user", "stop", "aether-shell.service", "aetherd.service"],
            )
            .await;
            spawn_detached_in_session("swww-daemon").await;
            spawn_detached_in_session("waybar").await;
            let _ = run_quiet_cmd("hyprctl", &["reload"]).await;
            println!(r#"{{"session_shell":"hyde","status":"active"}}"#);
        }
    }
    Ok(())
}

async fn execute_screenshot_command(
    socket_path: &std::path::Path,
    action: ScreenshotCommand,
) -> Result<(), CliError> {
    let mode = match action {
        ScreenshotCommand::Full => ScreenshotMode::Full,
        ScreenshotCommand::Region => ScreenshotMode::Region,
    };
    run_screenshot(socket_path, mode).await
}

async fn execute_cursor_command(
    socket_path: &std::path::Path,
    action: CursorCommand,
) -> Result<(), CliError> {
    let request = match action {
        CursorCommand::Size { size } => {
            let validated = CursorSize::new(size)?;
            IpcRequest::new(IpcCommand::SetCursorSize { size: validated })
        }
        CursorCommand::Theme { name } => {
            let trimmed = name.trim();
            let source = if trimmed.eq_ignore_ascii_case("theme-default")
                || trimmed.eq_ignore_ascii_case("theme_default")
                || trimmed.eq_ignore_ascii_case("default")
            {
                CursorThemeSource::ThemeDefault
            } else {
                CursorThemeSource::CustomTheme {
                    name: CursorThemeName::new(trimmed)?,
                }
            };
            IpcRequest::new(IpcCommand::SetCursorTheme { source })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_desktop_widgets_command(
    socket_path: &std::path::Path,
    action: DesktopWidgetsCommand,
) -> Result<(), CliError> {
    match action {
        DesktopWidgetsCommand::Status => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
            if let IpcEventPayload::FullStateSnapshot { state } = reply.payload {
                let summary = serde_json::json!({
                    "runtime_state": state.desktop_widgets_state,
                    "resolved_pet_asset": state.resolved_pet_asset,
                    "config": state.desktop_widgets,
                });
                let rendered = serde_json::to_string_pretty(&summary)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                print_json(&reply)?;
            }
            Ok(())
        }
        DesktopWidgetsCommand::Toggle => {
            let mut config = fetch_desktop_widgets_config(socket_path).await?;
            config.enabled = config.enabled.toggled();
            let req = IpcRequest::new(IpcCommand::UpdateDesktopWidgetsConfig {
                config: Box::new(config),
            });
            let reply = send_ipc_request(socket_path, &req).await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Pet { action } => {
            execute_desktop_pet_command(socket_path, action).await
        }
        DesktopWidgetsCommand::Gallery => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ToggleWidgetGallery),
            )
            .await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Edit { mode } => {
            let state = if mode.trim().eq_ignore_ascii_case("off")
                || mode.trim().eq_ignore_ascii_case("done")
            {
                EditModeState::Inactive
            } else {
                EditModeState::Active
            };
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetWidgetEditMode { state }),
            )
            .await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Preset { preset } => {
            let parsed: WidgetLayoutPreset = preset.parse()?;
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ApplyWidgetLayoutPreset { preset: parsed }),
            )
            .await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Add { kind } => {
            let parsed: WidgetKind = kind.parse()?;
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::AddDesktopWidget { kind: parsed }),
            )
            .await?;
            print_json(&reply)
        }
        DesktopWidgetsCommand::Remove { kind } => {
            let parsed: WidgetKind = kind.parse()?;
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::RemoveDesktopWidget { kind: parsed }),
            )
            .await?;
            print_json(&reply)
        }
    }
}

async fn execute_desktop_pet_command(
    socket_path: &std::path::Path,
    action: PetCommand,
) -> Result<(), CliError> {
    let request = match action {
        PetCommand::Set { path } => {
            let trimmed = path.trim();
            let source = if trimmed.eq_ignore_ascii_case("clear")
                || trimmed.eq_ignore_ascii_case("none")
                || trimmed.is_empty()
            {
                PetAssetSource::ThemeDefault
            } else {
                PetAssetSource::CustomOverride(PetAssetPath::new(trimmed)?)
            };
            IpcRequest::new(IpcCommand::SetDesktopPetAsset { source })
        }
        PetCommand::ThemeDefault => IpcRequest::new(IpcCommand::SetDesktopPetAsset {
            source: PetAssetSource::ThemeDefault,
        }),
        PetCommand::Mode { mode } => {
            let mut config = fetch_desktop_widgets_config(socket_path).await?;
            config.pet_widget.motion_mode = match mode {
                PetModeArg::Static => PetMotionMode::Static,
                PetModeArg::Patrol => PetMotionMode::PatrolBottom,
                PetModeArg::Wallpaper => PetMotionMode::PatrolWallpaper,
            };
            IpcRequest::new(IpcCommand::UpdateDesktopWidgetsConfig {
                config: Box::new(config),
            })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn fetch_desktop_widgets_config(
    socket_path: &std::path::Path,
) -> Result<DesktopWidgetsConfig, CliError> {
    let reply = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
    match reply.payload {
        IpcEventPayload::FullStateSnapshot { state } => Ok(state.desktop_widgets),
        _ => Ok(DesktopWidgetsConfig::default()),
    }
}

async fn execute_sound_command(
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

async fn execute_apps_command(
    socket_path: &std::path::Path,
    action: AppsCommand,
) -> Result<(), CliError> {
    let request = match action {
        AppsCommand::Status => IpcRequest::new(IpcCommand::GetAppIntegrationStatus),
        AppsCommand::Sync => IpcRequest::new(IpcCommand::SyncAppIntegrations),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_launcher_command(
    socket_path: &std::path::Path,
    action: LauncherCommand,
) -> Result<(), CliError> {
    let request = match action {
        LauncherCommand::Toggle => IpcRequest::new(IpcCommand::ToggleLauncher),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_clipboard_command(
    socket_path: &std::path::Path,
    action: ClipboardCommand,
) -> Result<(), CliError> {
    let request = match action {
        ClipboardCommand::Toggle => IpcRequest::new(IpcCommand::ToggleClipboard),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_dock_command(
    socket_path: &std::path::Path,
    action: DockCommand,
) -> Result<(), CliError> {
    let mode = match action {
        DockCommand::Mode { mode } => match mode {
            DockModeArg::Always => DockVisibilityMode::AlwaysVisible,
            DockModeArg::Intellihide => DockVisibilityMode::IntelliHide,
            DockModeArg::Disabled => DockVisibilityMode::Disabled,
        },
    };
    let request = IpcRequest::new(IpcCommand::SetDockMode { mode });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_language_command(
    socket_path: &std::path::Path,
    action: LanguageCommand,
) -> Result<(), CliError> {
    let language = match action {
        LanguageCommand::Set { language } => match language {
            LanguageArg::EsLatam => UiLanguage::EsLatam,
            LanguageArg::EsSpain => UiLanguage::EsSpain,
            LanguageArg::Qu => UiLanguage::Qu,
            LanguageArg::En => UiLanguage::En,
            LanguageArg::De => UiLanguage::De,
            LanguageArg::Pt => UiLanguage::Pt,
            LanguageArg::Fr => UiLanguage::Fr,
            LanguageArg::It => UiLanguage::It,
        },
    };
    let request = IpcRequest::new(IpcCommand::SetUiLanguage { language });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_bar_command(
    socket_path: &std::path::Path,
    action: BarCommand,
) -> Result<(), CliError> {
    let request = match action {
        BarCommand::Style { style } => {
            let mapped = match style {
                BarStyleArg::Islands => BarStyle::FloatingIslands,
                BarStyleArg::Full => BarStyle::FullGlass,
                BarStyleArg::Minimal => BarStyle::MinimalPill,
            };
            IpcRequest::new(IpcCommand::SetBarStyle { style: mapped })
        }
        BarCommand::Position { position } => {
            let mapped = match position {
                BarPositionArg::Top => BarPosition::Top,
                BarPositionArg::Left => BarPosition::Left,
                BarPositionArg::Right => BarPosition::Right,
            };
            IpcRequest::new(IpcCommand::SetBarPosition { position: mapped })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_bench_command(
    socket_path: &std::path::Path,
    iterations: u32,
    image: Option<&std::path::Path>,
) -> Result<(), CliError> {
    let report = run_benchmark(socket_path, iterations, image).await?;
    println!(
        "cold_path_media_oklch_ms={:.2}",
        report.cold_media_and_color_ms
    );
    match report.hot_ipc_avg_ms {
        Some(avg_ms) => {
            println!(
                "hot_path_ipc_avg_ms={avg_ms:.3} (iterations={})",
                report.iterations
            );
        }
        None => {
            println!("hot_path_ipc_avg_ms=daemon_offline");
        }
    }
    Ok(())
}

async fn execute_settings_command(
    socket_path: &std::path::Path,
    action: SettingsCommand,
) -> Result<(), CliError> {
    let request = match action {
        SettingsCommand::Toggle => IpcRequest::new(IpcCommand::ToggleSettingsHub),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_keyboard_command(
    socket_path: &std::path::Path,
    action: KeyboardCommand,
) -> Result<(), CliError> {
    let request = match action {
        KeyboardCommand::Set { layout } => IpcRequest::new(IpcCommand::SetKeyboardLayout {
            layout: KeyboardLayout::new(layout)?,
        }),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_night_light_command(
    socket_path: &std::path::Path,
    target: &str,
) -> Result<(), CliError> {
    let state = parse_night_light_arg(target)?;
    let request = IpcRequest::new(IpcCommand::SetNightLight { state });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_dnd_command(socket_path: &std::path::Path, mode: DndArg) -> Result<(), CliError> {
    let notification_mode = match mode {
        DndArg::On => NotificationMode::DoNotDisturb,
        DndArg::Off => NotificationMode::Normal,
    };
    let request = IpcRequest::new(IpcCommand::SetNotificationMode {
        mode: notification_mode,
    });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn execute_profile_command(
    socket_path: &std::path::Path,
    profile: ProfileArg,
) -> Result<(), CliError> {
    let target = match profile {
        ProfileArg::Eco => PerformanceProfile::PowerSaver,
        ProfileArg::Balanced => PerformanceProfile::Balanced,
        ProfileArg::Performance => PerformanceProfile::Performance,
    };
    let request = IpcRequest::new(IpcCommand::SetPerformanceProfile { profile: target });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

fn parse_night_light_arg(raw: &str) -> Result<NightLightState, ProtocolError> {
    if raw.eq_ignore_ascii_case("off") {
        return Ok(NightLightState::Disabled);
    }
    let kelvin = raw
        .parse::<u16>()
        .map_err(|_| ProtocolError::InvalidColorTemperature(0))?;
    Ok(NightLightState::Enabled(ColorTemperature::new(kelvin)?))
}

async fn execute_theme_command(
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

async fn execute_wallpaper_command(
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

async fn execute_widget_command(
    socket_path: &std::path::Path,
    action: WidgetCommand,
) -> Result<(), CliError> {
    let request = match action {
        WidgetCommand::Register {
            id,
            label,
            tooltip,
            accent,
        } => {
            let accent_color = accent.map(HexColor::new).transpose()?;
            IpcRequest::new(IpcCommand::RegisterWidget(WidgetUpdate {
                id: WidgetId::new(id)?,
                label,
                tooltip,
                accent: accent_color,
            }))
        }
        WidgetCommand::Remove { id } => IpcRequest::new(IpcCommand::RemoveWidget {
            id: WidgetId::new(id)?,
        }),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

fn print_json(event: &aether_protocol::IpcEvent) -> Result<(), CliError> {
    let rendered =
        serde_json::to_string_pretty(event).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

fn format_wpctl_step(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('+') {
        return format!("{rest}+");
    }
    if let Some(rest) = trimmed.strip_prefix('-') {
        return format!("{rest}-");
    }
    trimmed.to_owned()
}

fn format_brightnessctl_step(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('-') {
        return format!("{rest}-");
    }
    trimmed.to_owned()
}

fn parse_wpctl_volume(output: &str) -> (u8, bool) {
    let muted = output.contains("[MUTED]");
    let val = output
        .split_whitespace()
        .nth(1)
        .and_then(|tok| tok.parse::<f32>().ok())
        .unwrap_or(0.0);
    let pct = (val * 100.0).round().clamp(0.0, 100.0) as u8;
    (pct, muted)
}

fn parse_brightnessctl_m(output: &str) -> u8 {
    output
        .lines()
        .next()
        .and_then(|line| line.split(',').nth(3))
        .and_then(|field| field.trim_end_matches('%').parse::<u8>().ok())
        .unwrap_or(0)
        .min(100)
}

async fn execute_osd_command(
    socket_path: &std::path::Path,
    action: OsdCommand,
) -> Result<(), CliError> {
    let (kind, value, muted) = match action {
        OsdCommand::Volume { value } => {
            if value.eq_ignore_ascii_case("toggle") {
                let _ = tokio::process::Command::new("wpctl")
                    .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                    .status()
                    .await;
            } else {
                let arg = format_wpctl_step(&value);
                let _ = tokio::process::Command::new("wpctl")
                    .args(["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", &arg])
                    .status()
                    .await;
            }
            let out = tokio::process::Command::new("wpctl")
                .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
                .output()
                .await
                .ok();
            let text = out
                .as_ref()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            let (pct, is_muted) = parse_wpctl_volume(&text);
            (OsdKind::Volume, pct, is_muted)
        }
        OsdCommand::Brightness { value } => {
            let arg = format_brightnessctl_step(&value);
            let _ = tokio::process::Command::new("brightnessctl")
                .args(["set", &arg])
                .stdout(std::process::Stdio::null())
                .status()
                .await;
            let out = tokio::process::Command::new("brightnessctl")
                .args(["-m"])
                .output()
                .await
                .ok();
            let text = out
                .as_ref()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            (OsdKind::Brightness, parse_brightnessctl_m(&text), false)
        }
    };

    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::TriggerOsd { kind, value, muted }),
    )
    .await?;
    print_json(&reply)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use clap::Parser;

    use crate::cli::{
        AppsCommand, BarCommand, BarPositionArg, BarStyleArg, Cli, ClipboardCommand, Command,
        DesktopWidgetsCommand, DndArg, DockCommand, DockModeArg, KeyboardCommand, LanguageArg,
        LanguageCommand, LauncherCommand, PetCommand, PetModeArg, ProfileArg, SettingsCommand,
        SoundCommand, SoundEventArg, SoundModeArg, ThemeCommand, WallpaperCommand, WidgetCommand,
    };
    use crate::client::resolve_socket_path;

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
                    asset: Some(_),
                    loops: 1,
                    columns: 26,
                    rows: 14,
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
                command: Command::Fetch { asset: None, .. },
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
        assert!(seqs.len() == 1 && seqs[0].contains("a=f,f=32,i=1,s=4,v=4,z=75,q=2"));
    }

    #[test]
    fn parses_widget_register_subcommand() {
        let parsed = Cli::try_parse_from([
            "aetherctl",
            "widget",
            "register",
            "py-cpu",
            "CPU 4%",
            "--accent",
            "#4c9a6e",
        ]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widget {
                    action: WidgetCommand::Register { .. }
                },
                ..
            })
        ));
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
    fn parses_settings_toggle_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "settings", "toggle"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Settings {
                    action: SettingsCommand::Toggle
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_keyboard_set_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "keyboard", "set", "latam"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Keyboard {
                    action: KeyboardCommand::Set { .. }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_night_light_kelvin_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "night-light", "3400"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::NightLight { ref target },
                ..
            }) if target == "3400"
        ));
    }

    #[test]
    fn parses_dnd_on_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "dnd", "on"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Dnd { mode: DndArg::On },
                ..
            })
        ));
    }

    #[test]
    fn parses_profile_eco_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "profile", "eco"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Profile {
                    profile: ProfileArg::Eco
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_language_set_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "language", "set", "fr"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Language {
                    action: LanguageCommand::Set {
                        language: LanguageArg::Fr
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_launcher_toggle_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "launcher", "toggle"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Launcher {
                    action: LauncherCommand::Toggle
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_dock_mode_intellihide_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "dock", "mode", "intellihide"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Dock {
                    action: DockCommand::Mode {
                        mode: DockModeArg::Intellihide
                    }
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
    fn parses_apps_sync_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "apps", "sync"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Apps {
                    action: AppsCommand::Sync
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_status_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "widgets", "status"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Status
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_toggle_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "widgets", "toggle"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Toggle
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_pet_set_subcommand() {
        let parsed = Cli::try_parse_from([
            "aetherctl",
            "widgets",
            "pet",
            "set",
            "/home/lesorius/cat.webp",
        ]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Pet {
                        action: PetCommand::Set { .. }
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_pet_mode_patrol_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "widgets", "pet", "mode", "patrol"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Pet {
                        action: PetCommand::Mode {
                            mode: PetModeArg::Patrol
                        }
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_widgets_pet_theme_default_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "widgets", "pet", "theme-default"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Widgets {
                    action: DesktopWidgetsCommand::Pet {
                        action: PetCommand::ThemeDefault
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_bar_style_full_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "bar", "style", "full"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Bar {
                    action: BarCommand::Style {
                        style: BarStyleArg::Full
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_bar_position_left_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "bar", "position", "left"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Bar {
                    action: BarCommand::Position {
                        position: BarPositionArg::Left
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_language_set_quechua_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "language", "set", "qu"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Language {
                    action: LanguageCommand::Set {
                        language: LanguageArg::Qu
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_clipboard_toggle_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "clipboard", "toggle"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Clipboard {
                    action: ClipboardCommand::Toggle
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_osd_volume_and_parsers() {
        let parsed = Cli::try_parse_from(["aetherctl", "osd", "volume", "+5%"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Osd {
                    action: crate::OsdCommand::Volume { ref value }
                },
                ..
            }) if value == "+5%"
        ));
        assert_eq!(crate::parse_wpctl_volume("Volume: 0.65\n"), (65, false));
        assert_eq!(
            crate::parse_wpctl_volume("Volume: 0.40 [MUTED]\n"),
            (40, true)
        );
        assert_eq!(
            crate::parse_brightnessctl_m("amdgpu_bl1,backlight,128,50%,255\n"),
            50
        );
    }
}
