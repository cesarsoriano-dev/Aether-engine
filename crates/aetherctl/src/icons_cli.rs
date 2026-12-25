use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{
    CliMessage, ICON_FORGE_CATALOG, cli_text, current_env_cli_language,
    default_icon_forge_output_dir, forge_theme_icons,
};
use clap::Subcommand;

use crate::client::CliError;

#[derive(Debug, Clone, Subcommand)]
pub enum IconsCommand {
    Forge {
        theme: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        themes_dir: Option<PathBuf>,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    ListSpec {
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

fn resolve_themes_root(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir;
    }
    let local = PathBuf::from("themes");
    if local.is_dir() {
        return local;
    }
    resolve_data_home().join("aether/themes")
}

fn collect_all_theme_ids(themes_root: &Path) -> Vec<String> {
    let mut ids = Vec::new();
    let Ok(entries) = fs::read_dir(themes_root) else {
        return ids;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir()
            && path.join("manifest.json").is_file()
            && let Some(name) = entry.file_name().to_str()
        {
            ids.push(name.to_owned());
        }
    }
    ids.sort();
    ids
}

fn message_for_forge_code(code: &str) -> CliMessage {
    match code {
        "dry_run_ready" => CliMessage::IconsForgeDryRunReady,
        "ok" => CliMessage::IconsForgeCompleted,
        "git_checkout_protected" => CliMessage::PruneGitProtected,
        "unsafe_output_path" | "system_path_protected" => CliMessage::IconsUnsafeOutput,
        "theme_not_found" => CliMessage::IconsThemeNotFound,
        _ => CliMessage::ErrorPrefix,
    }
}

fn execute_list_spec(json: bool) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let msg = cli_text(lang, CliMessage::IconsSpecListed);
    if json {
        let out = serde_json::json!({
            "ok": true,
            "code": "ok",
            "count": ICON_FORGE_CATALOG.len(),
            "message": msg,
            "icons": ICON_FORGE_CATALOG.as_slice(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&out).map_err(aether_protocol::ProtocolError::from)?
        );
    } else {
        println!("[ok] count={} {msg}", ICON_FORGE_CATALOG.len());
    }
    Ok(())
}

fn execute_forge_single(
    themes_root: &Path,
    theme_id: &str,
    output_dir: &Path,
    dry_run: bool,
    json: bool,
) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let report = forge_theme_icons(themes_root, theme_id, output_dir, dry_run);
    let msg = cli_text(lang, message_for_forge_code(&report.code)).to_owned();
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
            "[{}] theme={} icons={} output={} dry_run={} {msg}",
            report.code, report.theme_id, report.icon_count, report.output_dir, report.dry_run
        );
    }
    if report.ok {
        Ok(())
    } else {
        Err(CliError::Localized(msg))
    }
}

pub(crate) fn execute_icons_command(action: IconsCommand) -> Result<(), CliError> {
    match action {
        IconsCommand::ListSpec { json } => execute_list_spec(json),
        IconsCommand::Forge {
            theme,
            all,
            themes_dir,
            output,
            dry_run,
            json,
        } => {
            let lang = current_env_cli_language(None);
            let themes_root = resolve_themes_root(themes_dir);
            let data_home = resolve_data_home();

            if !all {
                let Some(theme_id) = theme else {
                    let msg = cli_text(lang, CliMessage::IconsThemeNotFound).to_owned();
                    return Err(CliError::Localized(msg));
                };
                let out_dir =
                    output.unwrap_or_else(|| default_icon_forge_output_dir(&data_home, &theme_id));
                return execute_forge_single(&themes_root, &theme_id, &out_dir, dry_run, json);
            }

            let theme_ids = collect_all_theme_ids(&themes_root);
            let mut reports = Vec::with_capacity(theme_ids.len());
            let mut all_ok = !theme_ids.is_empty();
            for id in &theme_ids {
                let target_dir = match &output {
                    Some(base) => base.join(format!("aether-{id}")),
                    None => default_icon_forge_output_dir(&data_home, id),
                };
                let rep = forge_theme_icons(&themes_root, id, &target_dir, dry_run);
                if !rep.ok {
                    all_ok = false;
                }
                reports.push(rep);
            }
            let code = if !all_ok {
                "forge_failed"
            } else if dry_run {
                "dry_run_ready"
            } else {
                "ok"
            };
            let msg = cli_text(lang, message_for_forge_code(code)).to_owned();
            if json {
                let out = serde_json::json!({
                    "ok": all_ok,
                    "code": code,
                    "themes_processed": reports.len(),
                    "message": msg,
                    "reports": reports,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out)
                        .map_err(aether_protocol::ProtocolError::from)?
                );
            } else {
                println!("[{code}] themes_processed={} {msg}", reports.len());
            }
            if all_ok {
                Ok(())
            } else {
                Err(CliError::Localized(msg))
            }
        }
    }
}
