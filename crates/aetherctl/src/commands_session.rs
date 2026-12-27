use aether_protocol::{
    BarColorSource, BarMaterialMode, BarMotionMode, BarPosition, BarScrimOpacity, BarStyle,
    BarSurfaceEffect, BarSurfaceMode, BarSurfacePercent, BarSurfaceSpec, CustomShaderId,
    DockVisibilityMode, HexColor, IpcCommand, IpcEventPayload, IpcRequest, LauncherStyle,
    OverlayVisibility,
};

use crate::cli::{
    AppsCommand, BarCommand, BarMaterialModeArg, BarPositionArg, BarStyleArg, BarSurfaceArgs,
    ClipboardCommand, DockCommand, DockModeArg, FilesCommand, LauncherCommand,
    LauncherStyleCommand, PaletteCommand, ScreenshotCommand, SessionCommand, SessionTargetArg,
    WelcomeCommand, WelcomeModeArg,
};
use crate::client::{CliError, send_ipc_request};
use crate::print_json;
use crate::screenshot::{
    ScreenshotMode, run_cancel_screenshot, run_check_screenshot_tools, run_open_screenshot_bar,
    run_screenshot,
};

pub(crate) async fn execute_session_command(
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
        SessionCommand::Logout => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::LogoutSession)).await?;
            print_json(&reply)
        }
        SessionCommand::Switch { target } => switch_session_shell(target).await,
    }
}

pub(crate) async fn execute_welcome_command(
    socket_path: &std::path::Path,
    action: WelcomeCommand,
) -> Result<(), CliError> {
    match action {
        WelcomeCommand::Open { mode } => {
            let mode_override = match mode {
                Some(WelcomeModeArg::Delta) => Some(aether_protocol::WelcomeLaunchMode::Delta),
                Some(WelcomeModeArg::Full) | None => Some(aether_protocol::WelcomeLaunchMode::Full),
            };
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::OpenWelcome { mode_override }),
            )
            .await?;
            print_json(&reply)
        }
        WelcomeCommand::Close => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetWelcomeOverlay {
                    state: OverlayVisibility::Hidden,
                }),
            )
            .await?;
            print_json(&reply)
        }
        WelcomeCommand::Complete => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::CompleteOnboarding),
            )
            .await?;
            print_json(&reply)
        }
        WelcomeCommand::Reset { version } => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ResetWelcome { version }),
            )
            .await?;
            print_json(&reply)
        }
        WelcomeCommand::Status => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
            if let IpcEventPayload::FullStateSnapshot { state } = reply.payload {
                let summary = serde_json::json!({
                    "welcome_overlay": state.welcome_overlay,
                    "onboarding_completed": state.onboarding_completed,
                    "welcome_version": state.welcome_version,
                    "welcome_launch_mode": state.welcome_launch_mode,
                    "welcome_profile_preset": state.welcome_profile_preset,
                    "preferred_file_manager": state.preferred_file_manager,
                    "preferred_terminal": state.preferred_terminal,
                    "dev_hud_repo_path": state.dev_hud_repo_path,
                });
                let rendered = serde_json::to_string_pretty(&summary)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                print_json(&reply)?;
            }
            Ok(())
        }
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

pub(crate) async fn execute_screenshot_command(
    socket_path: &std::path::Path,
    action: ScreenshotCommand,
) -> Result<(), CliError> {
    match action {
        ScreenshotCommand::Bar { mode, delay } => {
            let parsed = ScreenshotMode::parse_token(&mode);
            run_open_screenshot_bar(socket_path, parsed, delay).await
        }
        ScreenshotCommand::Cancel => run_cancel_screenshot(socket_path).await,
        ScreenshotCommand::Check => {
            run_check_screenshot_tools();
            Ok(())
        }
        ScreenshotCommand::Full { delay } => {
            run_screenshot(socket_path, ScreenshotMode::Full, delay).await
        }
        ScreenshotCommand::Region { delay } => {
            run_screenshot(socket_path, ScreenshotMode::Region, delay).await
        }
        ScreenshotCommand::Window { delay } => {
            run_screenshot(socket_path, ScreenshotMode::Window, delay).await
        }
        ScreenshotCommand::Last { delay } => {
            run_screenshot(socket_path, ScreenshotMode::Last, delay).await
        }
    }
}

fn parse_app_integration_target(
    raw: &str,
) -> Result<aether_protocol::AppIntegrationTarget, CliError> {
    let normalized = raw.trim().to_ascii_lowercase().replace('-', "_");
    let quoted = format!("\"{normalized}\"");
    serde_json::from_str::<aether_protocol::AppIntegrationTarget>(&quoted).map_err(|_| {
        let lang = aether_core::current_env_cli_language(None);
        CliError::Localized(aether_core::format_unknown_app_target(lang, raw))
    })
}

pub(crate) async fn execute_apps_command(
    socket_path: &std::path::Path,
    action: AppsCommand,
) -> Result<(), CliError> {
    if let AppsCommand::Sandbox { action } = action {
        return crate::sandbox_cli::execute_sandbox_command(action);
    }
    let (request, json) = match action {
        AppsCommand::Sandbox { .. } => return Ok(()),
        AppsCommand::Status { json } => {
            (IpcRequest::new(IpcCommand::GetAppIntegrationStatus), json)
        }
        AppsCommand::Sync { target: None, json } => {
            (IpcRequest::new(IpcCommand::SyncAppIntegrations), json)
        }
        AppsCommand::Sync {
            target: Some(name),
            json,
        } => {
            let parsed = parse_app_integration_target(&name)?;
            (
                IpcRequest::new(IpcCommand::SyncAppIntegrationTarget { target: parsed }),
                json,
            )
        }
        AppsCommand::Rollback { target, json } => {
            let parsed = parse_app_integration_target(&target)?;
            (
                IpcRequest::new(IpcCommand::RollbackAppIntegrationTarget { target: parsed }),
                json,
            )
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    if !json
        && let aether_protocol::IpcEventPayload::AppIntegrationsUpdated { ref entries } =
            reply.payload
    {
        let lang = aether_core::current_env_cli_language(None);
        let opt_in_tag = aether_core::cli_text(lang, aether_core::CliMessage::AppsOptInTag);
        for entry in entries {
            let status_text = match entry.presence {
                aether_protocol::IntegrationPresence::InstalledAndLinked => {
                    aether_core::cli_text(lang, aether_core::CliMessage::AppsLinked)
                }
                aether_protocol::IntegrationPresence::InstalledPending => {
                    aether_core::cli_text(lang, aether_core::CliMessage::AppsPending)
                }
                aether_protocol::IntegrationPresence::NotInstalled => {
                    aether_core::cli_text(lang, aether_core::CliMessage::AppsNotInstalled)
                }
            };
            let flag = if entry.opt_in_only {
                format!(" {opt_in_tag}")
            } else {
                String::new()
            };
            println!(
                "{:<18} {:<16} {}{}",
                entry.target.display_name(),
                status_text,
                entry.config_path,
                flag
            );
        }
        return Ok(());
    }
    print_json(&reply)
}

pub(crate) async fn execute_launcher_command(
    socket_path: &std::path::Path,
    action: LauncherCommand,
) -> Result<(), CliError> {
    match action {
        LauncherCommand::Toggle => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::ToggleLauncher)).await?;
            print_json(&reply)
        }
        LauncherCommand::Style { action } => {
            execute_launcher_style_command(socket_path, action).await
        }
    }
}

async fn execute_launcher_style_command(
    socket_path: &std::path::Path,
    action: LauncherStyleCommand,
) -> Result<(), CliError> {
    match action {
        LauncherStyleCommand::Get => {
            let reply =
                send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetLauncherConfig))
                    .await?;
            print_json(&reply)
        }
        LauncherStyleCommand::List => {
            for style in LauncherStyle::ALL {
                println!("{}", style.as_token());
            }
            Ok(())
        }
        LauncherStyleCommand::Set { style } => {
            let style = parse_launcher_style(&style)?;
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetLauncherStyle { style }),
            )
            .await?;
            print_json(&reply)
        }
        LauncherStyleCommand::Preview { style } => {
            let style = parse_preview_style(&style)?;
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetLauncherPreviewStyle { style }),
            )
            .await?;
            print_json(&reply)
        }
        LauncherStyleCommand::Reset => {
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ResetLauncherModularConfig),
            )
            .await?;
            print_json(&reply)
        }
    }
}

fn parse_launcher_style(raw: &str) -> Result<LauncherStyle, CliError> {
    raw.parse::<LauncherStyle>().map_err(Into::into)
}

fn parse_preview_style(raw: &str) -> Result<Option<LauncherStyle>, CliError> {
    if raw.trim().eq_ignore_ascii_case("clear") {
        Ok(None)
    } else {
        raw.parse::<LauncherStyle>().map(Some).map_err(Into::into)
    }
}

pub(crate) async fn execute_palette_command(
    socket_path: &std::path::Path,
    action: PaletteCommand,
) -> Result<(), CliError> {
    let request = match action {
        PaletteCommand::Toggle => IpcRequest::new(IpcCommand::ToggleCommandPalette),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_files_command(
    socket_path: &std::path::Path,
    action: FilesCommand,
) -> Result<(), CliError> {
    let request = match action {
        FilesCommand::Toggle => IpcRequest::new(IpcCommand::ToggleFiles),
        FilesCommand::Open => IpcRequest::new(IpcCommand::OpenPreferredFileManager),
        FilesCommand::New { path } => IpcRequest::new(IpcCommand::OpenFilesWindow { path }),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_clipboard_command(
    socket_path: &std::path::Path,
    action: ClipboardCommand,
) -> Result<(), CliError> {
    let request = match action {
        ClipboardCommand::Toggle => IpcRequest::new(IpcCommand::ToggleClipboard),
        ClipboardCommand::Pins => IpcRequest::new(IpcCommand::GetClipboardPins),
        ClipboardCommand::Pin { text, label } => {
            IpcRequest::new(IpcCommand::PinClipboardText { text, label })
        }
        ClipboardCommand::Unpin { id } => IpcRequest::new(IpcCommand::UnpinClipboardItem { id }),
        ClipboardCommand::Ocr { cliphist_id } => {
            IpcRequest::new(IpcCommand::RunClipboardImageOcr { cliphist_id })
        }
        ClipboardCommand::GuardSecret { seconds, force } => {
            if !force && !detect_secret_mime_on_clipboard().await {
                println!(r#"{{"secret_detected":false}}"#);
                return Ok(());
            }
            IpcRequest::new(IpcCommand::ScheduleClipboardSecretExpiry { seconds })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

async fn detect_secret_mime_on_clipboard() -> bool {
    let Ok(output) = tokio::process::Command::new("wl-paste")
        .arg("--list-types")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .await
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.trim().to_ascii_lowercase())
        .any(|line| line == "x-kde-passwordmanagerhint")
}

pub(crate) async fn execute_dock_command(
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

pub(crate) async fn execute_bar_command(
    socket_path: &std::path::Path,
    action: Option<BarCommand>,
    surface: BarSurfaceArgs,
) -> Result<(), CliError> {
    if let Some(sub) = action {
        return execute_bar_subcommand(socket_path, sub).await;
    }
    if !surface.has_any() {
        return print_available_bar_effects(socket_path).await;
    }
    execute_bar_surface_flags(socket_path, surface).await
}

async fn execute_bar_subcommand(
    socket_path: &std::path::Path,
    sub: BarCommand,
) -> Result<(), CliError> {
    match sub {
        BarCommand::Style { style } => {
            let mapped = match style {
                BarStyleArg::Islands => BarStyle::FloatingIslands,
                BarStyleArg::Full => BarStyle::FullGlass,
                BarStyleArg::Minimal => BarStyle::MinimalPill,
            };
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetBarStyle { style: mapped }),
            )
            .await?;
            print_json(&reply)
        }
        BarCommand::Position { position } => {
            let mapped = match position {
                BarPositionArg::Top => BarPosition::Top,
                BarPositionArg::Left => BarPosition::Left,
                BarPositionArg::Right => BarPosition::Right,
            };
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetBarPosition { position: mapped }),
            )
            .await?;
            print_json(&reply)
        }
        BarCommand::Material { mode } => {
            let mapped = match mode {
                BarMaterialModeArg::Theme => BarMaterialMode::Theme,
                BarMaterialModeArg::Clean => BarMaterialMode::Clean,
            };
            let reply = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetBarMaterialMode { mode: mapped }),
            )
            .await?;
            print_json(&reply)
        }
        BarCommand::Effects => print_available_bar_effects(socket_path).await,
    }
}

async fn execute_bar_surface_flags(
    socket_path: &std::path::Path,
    surface: BarSurfaceArgs,
) -> Result<(), CliError> {
    let current_state = match send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState))
        .await?
        .payload
    {
        IpcEventPayload::FullStateSnapshot { state } => Some(*state),
        _ => None,
    };

    let mut spec = current_state
        .as_ref()
        .map_or_else(BarSurfaceSpec::default, |s| {
            if s.bar_surface_mode == BarSurfaceMode::Custom {
                s.custom_bar_surface.clone()
            } else {
                s.resolved_bar_surface.clone()
            }
        });

    let touched_custom = apply_surface_args_to_spec(&surface, &mut spec)?;
    let target_mode = if let Some(ref raw_mode) = surface.surface_mode {
        raw_mode.parse::<BarSurfaceMode>()?
    } else if touched_custom {
        BarSurfaceMode::Custom
    } else {
        current_state
            .as_ref()
            .map_or(BarSurfaceMode::Theme, |s| s.bar_surface_mode)
    };

    let request = IpcRequest::new(IpcCommand::SetBarSurfaceConfig {
        mode: target_mode,
        custom: if touched_custom || target_mode == BarSurfaceMode::Custom {
            Some(Box::new(spec))
        } else {
            None
        },
    });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

fn apply_surface_args_to_spec(
    surface: &BarSurfaceArgs,
    spec: &mut BarSurfaceSpec,
) -> Result<bool, CliError> {
    let mut touched = false;
    if let Some(ref eff) = surface.effect {
        spec.effect = eff.parse::<BarSurfaceEffect>()?;
        touched = true;
    }
    if let Some(ref custom_id) = surface.custom_shader {
        spec.custom_shader_id = Some(CustomShaderId::new(custom_id)?);
        spec.effect = BarSurfaceEffect::CustomShader;
        touched = true;
    }
    if let Some(intensity) = surface.intensity {
        spec.intensity = BarSurfacePercent::new(intensity)?;
        touched = true;
    }
    if let Some(scrim) = surface.scrim {
        spec.scrim_opacity = BarScrimOpacity::new(scrim)?;
        touched = true;
    }
    if let Some(glow) = surface.glow {
        spec.border_glow = BarSurfacePercent::new(glow)?;
        touched = true;
    }
    if let Some(ref src) = surface.color_source {
        spec.color_source = src.parse::<BarColorSource>()?;
        touched = true;
    }
    if let Some(ref hex_a) = surface.color_a {
        spec.custom_primary = Some(HexColor::new(hex_a)?);
        touched = true;
    }
    if let Some(ref hex_b) = surface.color_b {
        spec.custom_secondary = Some(HexColor::new(hex_b)?);
        touched = true;
    }
    if let Some(ref motion) = surface.motion {
        spec.motion = motion.parse::<BarMotionMode>()?;
        touched = true;
    }
    if let Some(seed) = surface.seed {
        spec.seed = seed;
        touched = true;
    }
    Ok(touched)
}

async fn print_available_bar_effects(socket_path: &std::path::Path) -> Result<(), CliError> {
    let custom_shaders: Vec<String> =
        match send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await {
            Ok(ev) => match ev.payload {
                IpcEventPayload::FullStateSnapshot { state } => state
                    .available_custom_bar_shaders
                    .into_iter()
                    .map(String::from)
                    .collect(),
                _ => Vec::new(),
            },
            Err(_) => Vec::new(),
        };

    let builtins: Vec<serde_json::Value> = BarSurfaceEffect::ALL_BUILTINS
        .iter()
        .map(|eff| {
            serde_json::json!({
                "id": eff.as_str(),
                "category": eff.category(),
            })
        })
        .collect();
    let output = serde_json::json!({
        "builtin_effects": builtins,
        "custom_shaders": custom_shaders,
        "custom_shader_dir": "$XDG_CONFIG_HOME/aether/bar-effects/*.frag.qsb",
    });
    let rendered =
        serde_json::to_string_pretty(&output).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;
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
    fn parses_launcher_style_subcommands() {
        let set = Cli::try_parse_from(["aetherctl", "launcher", "style", "set", "modular"]);
        assert!(matches!(
            set,
            Ok(Cli {
                command: Command::Launcher {
                    action: LauncherCommand::Style {
                        action: LauncherStyleCommand::Set { ref style }
                    }
                },
                ..
            }) if style == "modular"
        ));

        let preview = Cli::try_parse_from(["aetherctl", "launcher", "style", "preview", "clear"]);
        assert!(matches!(
            preview,
            Ok(Cli {
                command: Command::Launcher {
                    action: LauncherCommand::Style {
                        action: LauncherStyleCommand::Preview { ref style }
                    }
                },
                ..
            }) if style == "clear"
        ));

        for sub in ["get", "list", "reset"] {
            assert!(Cli::try_parse_from(["aetherctl", "launcher", "style", sub]).is_ok());
        }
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
    fn parses_apps_sync_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "apps", "sync"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Apps {
                    action: AppsCommand::Sync {
                        target: None,
                        json: false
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
                    action: Some(BarCommand::Style {
                        style: BarStyleArg::Full
                    }),
                    ..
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
                    action: Some(BarCommand::Position {
                        position: BarPositionArg::Left
                    }),
                    ..
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_bar_material_clean_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "bar", "material", "clean"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Bar {
                    action: Some(BarCommand::Material {
                        mode: BarMaterialModeArg::Clean
                    }),
                    ..
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_bar_universal_surface_flags_and_effects_subcommand() {
        let fx = Cli::try_parse_from([
            "aetherctl",
            "bar",
            "--effect",
            "ember_fire",
            "--color-source",
            "native",
            "--intensity",
            "70",
            "--scrim",
            "82",
            "--glow",
            "65",
            "--motion",
            "ambient",
            "--seed",
            "99",
        ]);
        assert!(matches!(
            fx,
            Ok(Cli {
                command: Command::Bar {
                    action: None,
                    surface: BarSurfaceArgs {
                        effect: Some(_),
                        color_source: Some(_),
                        intensity: Some(70),
                        scrim: Some(82),
                        glow: Some(65),
                        motion: Some(_),
                        seed: Some(99),
                        ..
                    }
                },
                ..
            })
        ));

        let list = Cli::try_parse_from(["aetherctl", "bar", "effects"]);
        assert!(matches!(
            list,
            Ok(Cli {
                command: Command::Bar {
                    action: Some(BarCommand::Effects),
                    ..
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
    fn parses_session_logout_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "session", "logout"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Session {
                    action: SessionCommand::Logout
                },
                ..
            })
        ));
    }
}
