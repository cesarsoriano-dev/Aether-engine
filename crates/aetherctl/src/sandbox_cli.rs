use std::env;
use std::path::PathBuf;

use aether_core::{
    CliMessage, SandboxThemeValues, SandboxTools, apply_sandbox_themes, cli_text,
    current_env_cli_language, default_flatpak_override_path, inspect_sandbox_themes,
    rollback_sandbox_themes,
};
use clap::Subcommand;

use crate::client::CliError;

#[derive(Debug, Clone, Subcommand)]
pub enum SandboxCommand {
    Status {
        #[arg(long)]
        output_dir: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    Apply {
        #[arg(long)]
        gtk_theme: Option<String>,
        #[arg(long)]
        cursor_theme: Option<String>,
        #[arg(long)]
        icon_theme: Option<String>,
        #[arg(long)]
        output_dir: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    Rollback {
        #[arg(long)]
        output_dir: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
}

fn resolve_data_home() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg);
    }
    let home = env::var("HOME").unwrap_or_else(|_| String::from("."));
    PathBuf::from(home).join(".local/share")
}

fn resolve_override_path(output_dir: Option<PathBuf>) -> PathBuf {
    match output_dir {
        Some(dir) => dir.join("global"),
        None => default_flatpak_override_path(&resolve_data_home()),
    }
}

fn message_for_sandbox_code(action: &str, code: &str) -> CliMessage {
    match code {
        "dry_run_ready" => CliMessage::SandboxDryRunReady,
        "missing_dependency" => CliMessage::SandboxMissingDependency,
        "git_checkout_protected" => CliMessage::PruneGitProtected,
        "unsafe_path" | "invalid_env_value" => CliMessage::SandboxInvalidInput,
        "ok" => match action {
            "apply" => CliMessage::SandboxApplied,
            "rollback" => CliMessage::SandboxRolledBack,
            _ => CliMessage::SandboxStatusOk,
        },
        _ => CliMessage::ErrorPrefix,
    }
}

pub(crate) fn execute_sandbox_command(action: SandboxCommand) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let tools = SandboxTools::detect_host();
    let (report, json) = match action {
        SandboxCommand::Status { output_dir, json } => {
            let path = resolve_override_path(output_dir);
            (inspect_sandbox_themes(&path, tools), json)
        }
        SandboxCommand::Apply {
            gtk_theme,
            cursor_theme,
            icon_theme,
            output_dir,
            dry_run,
            json,
        } => {
            let path = resolve_override_path(output_dir);
            let values = SandboxThemeValues {
                gtk_theme,
                xcursor_theme: cursor_theme,
                icon_theme,
            };
            (apply_sandbox_themes(&path, &values, tools, dry_run), json)
        }
        SandboxCommand::Rollback {
            output_dir,
            dry_run,
            json,
        } => {
            let path = resolve_override_path(output_dir);
            (rollback_sandbox_themes(&path, tools, dry_run), json)
        }
    };

    let msg = cli_text(lang, message_for_sandbox_code(&report.action, &report.code)).to_owned();
    if json {
        let out = serde_json::json!({
            "ok": report.ok,
            "code": report.code,
            "message": msg,
            "report": report,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&out).map_err(aether_protocol::ProtocolError::from)?
        );
    } else {
        println!(
            "[{}] action={} flatpak_bin={} snap_bin={} dry_run={} wrote={} {msg}",
            report.code,
            report.action,
            report.flatpak.available,
            report.snap.available,
            report.dry_run,
            report.wrote_file,
        );
    }

    if report.ok {
        Ok(())
    } else {
        Err(CliError::Localized(msg))
    }
}
