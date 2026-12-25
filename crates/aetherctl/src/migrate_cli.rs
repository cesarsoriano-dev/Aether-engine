use std::path::PathBuf;

use aether_core::{
    CliMessage, MigrateSource, cli_text, current_env_cli_language, detect_default_migrate_input,
    detect_migrate_source_from_path, execute_dotfile_migration, parse_migrate_source,
    resolve_config_home, resolve_migrate_dry_run,
};

use crate::client::CliError;

pub(crate) struct MigrateCliOptions {
    pub from: Option<String>,
    pub input: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub dry_run: bool,
    pub apply: bool,
    pub json: bool,
}

fn emit_migrate_error(code: &str, message: &str, json: bool) -> Result<(), CliError> {
    if json {
        let out = serde_json::json!({
            "ok": false,
            "code": code,
            "message": message,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&out).map_err(aether_protocol::ProtocolError::from)?
        );
    }
    Err(CliError::Localized(message.to_owned()))
}

fn resolve_source(
    from: Option<&str>,
    input: Option<&PathBuf>,
    config_home: &std::path::Path,
) -> Result<MigrateSource, &'static str> {
    if let Some(raw) = from {
        return parse_migrate_source(raw).ok_or("invalid_source");
    }
    if let Some(path) = input
        && let Some(detected) = detect_migrate_source_from_path(path)
    {
        return Ok(detected);
    }
    for candidate in [
        MigrateSource::Hyprland,
        MigrateSource::Sway,
        MigrateSource::I3,
    ] {
        let path = detect_default_migrate_input(config_home, candidate);
        if path.exists() {
            return Ok(candidate);
        }
    }
    Ok(MigrateSource::Hyprland)
}

fn message_for_code(code: &str) -> CliMessage {
    match code {
        "dry_run_ready" => CliMessage::MigrateDryRunReady,
        "ok" => CliMessage::MigrateCompleted,
        "unsupported_lua_manual_review" => CliMessage::MigrateUnsupportedLua,
        "unsafe_path" => CliMessage::MigrateUnsafePath,
        "git_checkout_protected" => CliMessage::PruneGitProtected,
        _ => CliMessage::ErrorPrefix,
    }
}

pub(crate) fn execute_migrate_command(opts: MigrateCliOptions) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let dry_run = match resolve_migrate_dry_run(opts.dry_run, opts.apply) {
        Ok(v) => v,
        Err(code) => {
            let msg = cli_text(lang, CliMessage::MigrateContradictoryFlags);
            return emit_migrate_error(code, msg, opts.json);
        }
    };

    let config_home = resolve_config_home()?;
    let source = match resolve_source(opts.from.as_deref(), opts.input.as_ref(), &config_home) {
        Ok(s) => s,
        Err(code) => {
            let msg = cli_text(lang, CliMessage::MigrateInvalidSource);
            return emit_migrate_error(code, msg, opts.json);
        }
    };

    let input_path = opts
        .input
        .unwrap_or_else(|| detect_default_migrate_input(&config_home, source));
    let output_path = opts.output.unwrap_or_else(|| {
        config_home
            .join("aether")
            .join(format!("migrated-{}.conf", source.as_str()))
    });

    let report = execute_dotfile_migration(source, &input_path, &output_path, dry_run);
    let msg = cli_text(lang, message_for_code(&report.code)).to_owned();

    if opts.json {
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
            "[{}] source={} mapped={} unmapped={} dry_run={} wrote={} {msg}",
            report.code,
            report.source.as_str(),
            report.entries.len(),
            report.unmapped_lines.len(),
            report.dry_run,
            report.wrote_output,
        );
    }

    if report.ok {
        Ok(())
    } else {
        Err(CliError::Localized(msg))
    }
}
