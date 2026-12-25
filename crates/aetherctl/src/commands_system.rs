use std::path::Path;
use std::process::ExitCode;

use aether_protocol::{
    ColorTemperature, IpcCommand, IpcRequest, KeyboardLayout, NightLightState, NotificationMode,
    PerformanceProfile, ProtocolError, UiLanguage,
};

use crate::bench_report::{
    BenchOptions, BenchReportFormat, render_json_report, render_markdown_report,
    run_reproducible_benchmark, write_report_output,
};
use crate::cli::{
    BenchReportArg, DndArg, KeyboardCommand, LanguageArg, LanguageCommand, ProfileArg,
    SettingsCommand,
};
use crate::client::{CliError, run_benchmark, send_ipc_request};
use crate::print_json;

pub(crate) async fn execute_language_command(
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
            LanguageArg::Ja => UiLanguage::Ja,
            LanguageArg::ZhCn => UiLanguage::ZhCn,
            LanguageArg::Ko => UiLanguage::Ko,
            LanguageArg::Ru => UiLanguage::Ru,
            LanguageArg::Pl => UiLanguage::Pl,
            LanguageArg::Tr => UiLanguage::Tr,
            LanguageArg::Ar => UiLanguage::Ar,
        },
    };
    let request = IpcRequest::new(IpcCommand::SetUiLanguage { language });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) struct BenchCommandArgs<'a> {
    pub iterations: u32,
    pub image: Option<&'a Path>,
    pub report: Option<BenchReportArg>,
    pub out: Option<&'a Path>,
    pub check_budgets: bool,
    pub shell_dir: Option<&'a Path>,
    pub offline: bool,
}

pub(crate) async fn execute_bench_command(
    socket_path: &Path,
    args: &BenchCommandArgs<'_>,
) -> Result<ExitCode, CliError> {
    if args.report.is_some() || args.out.is_some() || args.check_budgets || args.offline {
        let options = BenchOptions {
            socket_path,
            iterations: args.iterations,
            image_path: args.image,
            shell_dir: args.shell_dir,
            offline: args.offline,
        };
        let report = run_reproducible_benchmark(&options).await?;
        let format = match args.report {
            Some(BenchReportArg::Json) | None => BenchReportFormat::Json,
            Some(BenchReportArg::Markdown) => BenchReportFormat::Markdown,
        };
        let rendered = match format {
            BenchReportFormat::Json => render_json_report(&report)?,
            BenchReportFormat::Markdown => render_markdown_report(&report),
        };
        write_report_output(&rendered, args.out)?;
        if args.check_budgets && !report.all_budgets_passed {
            return Ok(ExitCode::FAILURE);
        }
        return Ok(ExitCode::SUCCESS);
    }

    let report = run_benchmark(socket_path, args.iterations, args.image).await?;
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
    Ok(ExitCode::SUCCESS)
}

pub(crate) async fn execute_settings_command(
    socket_path: &std::path::Path,
    action: SettingsCommand,
) -> Result<(), CliError> {
    let request = match action {
        SettingsCommand::Toggle => IpcRequest::new(IpcCommand::ToggleSettingsHub),
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_keyboard_command(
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

pub(crate) async fn execute_night_light_command(
    socket_path: &std::path::Path,
    target: &str,
) -> Result<(), CliError> {
    let state = parse_night_light_arg(target)?;
    let request = IpcRequest::new(IpcCommand::SetNightLight { state });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_dnd_command(
    socket_path: &std::path::Path,
    mode: DndArg,
) -> Result<(), CliError> {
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

pub(crate) async fn execute_profile_command(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;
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
}
