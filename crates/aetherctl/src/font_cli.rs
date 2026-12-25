use std::time::Duration;

use aether_core::cli_i18n::{CliMessage, cli_text, current_env_cli_language};
use aether_core::{
    CURATED_FONTS, InstalledFontEntry, find_curated_font, match_curated_fonts,
    parse_fc_list_output, resolve_user_fonts_dir,
};
use clap::Subcommand;

use crate::client::CliError;

#[derive(Debug, Clone, Subcommand)]
pub enum FontCommand {
    List {
        #[arg(long)]
        json: bool,
    },
    Installed {
        #[arg(long)]
        nerd_only: bool,
        #[arg(long)]
        json: bool,
    },
    Status {
        #[arg(long)]
        json: bool,
    },
    Install {
        id: String,
        #[arg(long)]
        json: bool,
    },
}

async fn run_fc_list() -> Result<Vec<InstalledFontEntry>, CliError> {
    let mut cmd = tokio::process::Command::new("fc-list");
    cmd.args(["--format=%{family}|%{style}|%{file}\n"]);
    let output = tokio::time::timeout(Duration::from_secs(6), cmd.output())
        .await
        .map_err(|_| CliError::Localized(String::from("fc-list timed out")))?
        .map_err(|err| CliError::Localized(format!("fc-list unavailable: {err}")))?;
    if !output.status.success() {
        return Err(CliError::Localized(String::from("fc-list failed")));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_fc_list_output(&stdout))
}

fn print_pretty_json(value: &serde_json::Value) -> Result<(), CliError> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| CliError::Localized(format!("json encode failed: {err}")))?;
    println!("{text}");
    Ok(())
}

pub(crate) async fn execute_font_command(action: FontCommand) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    match action {
        FontCommand::List { json } => {
            let installed = run_fc_list().await.unwrap_or_default();
            let catalog = match_curated_fonts(&installed);
            if json {
                print_pretty_json(&serde_json::json!({
                    "code": "ok",
                    "total_curated": catalog.len(),
                    "installed_curated": catalog.iter().filter(|c| c.installed).count(),
                    "fonts": catalog,
                }))?;
            } else {
                for item in catalog {
                    let state = if item.installed {
                        "installed"
                    } else {
                        "available"
                    };
                    println!("{}  {}  [{}]", item.id, item.name, state);
                }
            }
            Ok(())
        }
        FontCommand::Installed { nerd_only, json } => {
            let mut installed = run_fc_list().await?;
            if nerd_only {
                installed.retain(|f| f.is_nerd_font);
            }
            if json {
                print_pretty_json(&serde_json::json!({
                    "code": "ok",
                    "total_families": installed.len(),
                    "nerd_families": installed.iter().filter(|f| f.is_nerd_font).count(),
                    "families": installed,
                }))?;
            } else {
                for fam in installed {
                    let tag = if fam.is_nerd_font { " [NF]" } else { "" };
                    println!("{}{} ({})", fam.family, tag, fam.file_count);
                }
            }
            Ok(())
        }
        FontCommand::Status { json } => {
            let installed = run_fc_list().await.unwrap_or_default();
            let catalog = match_curated_fonts(&installed);
            let user_dir = resolve_user_fonts_dir(
                std::env::var_os("XDG_DATA_HOME")
                    .map(std::path::PathBuf::from)
                    .as_deref(),
                std::env::var_os("HOME")
                    .map(std::path::PathBuf::from)
                    .as_deref(),
            );
            let installed_curated = catalog.iter().filter(|c| c.installed).count();
            let nerd_total = installed.iter().filter(|f| f.is_nerd_font).count();
            if json {
                print_pretty_json(&serde_json::json!({
                    "code": "ok",
                    "message": cli_text(lang, CliMessage::FontStatusOk),
                    "total_families": installed.len(),
                    "nerd_families": nerd_total,
                    "curated_total": CURATED_FONTS.len(),
                    "curated_installed": installed_curated,
                    "user_fonts_dir": user_dir.as_ref().map(|p| p.to_string_lossy().into_owned()),
                }))?;
            } else {
                println!(
                    "[ok] {} families={} nerd={} curated={}/{}",
                    cli_text(lang, CliMessage::FontStatusOk),
                    installed.len(),
                    nerd_total,
                    installed_curated,
                    CURATED_FONTS.len(),
                );
            }
            Ok(())
        }
        FontCommand::Install { id, json } => execute_font_install(&id, json, lang),
    }
}

fn execute_font_install(
    id: &str,
    json: bool,
    lang: aether_protocol::UiLanguage,
) -> Result<(), CliError> {
    let user_dir = resolve_user_fonts_dir(
        std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .as_deref(),
        std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .as_deref(),
    )
    .map(|p| p.to_string_lossy().into_owned());

    let Some(spec) = find_curated_font(id) else {
        let msg = cli_text(lang, CliMessage::FontUnknown).to_owned();
        if json {
            print_pretty_json(&serde_json::json!({
                "ok": false,
                "id": id,
                "code": "unknown_font",
                "message": msg,
                "fonts_dir": user_dir,
            }))?;
        }
        return Err(CliError::Localized(msg));
    };

    if spec.verified_url.is_none() || spec.verified_sha256.is_none() {
        let msg = cli_text(lang, CliMessage::FontChecksumUnavailable).to_owned();
        if json {
            print_pretty_json(&serde_json::json!({
                "ok": false,
                "id": spec.id,
                "code": "checksum_unavailable",
                "message": msg,
                "fonts_dir": user_dir,
            }))?;
        }
        return Err(CliError::Localized(msg));
    }

    let msg = cli_text(lang, CliMessage::FontInstalled).to_owned();
    if json {
        print_pretty_json(&serde_json::json!({
            "ok": true,
            "id": spec.id,
            "code": "ok",
            "message": msg,
            "fonts_dir": user_dir,
        }))?;
    }
    Ok(())
}
