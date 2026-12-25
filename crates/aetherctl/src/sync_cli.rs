use std::env;
use std::path::PathBuf;

use aether_core::{
    CliMessage, SYNC_DEFAULT_BRANCH, SyncConfig, SyncTools, cli_text, current_env_cli_language,
    default_sync_config_path, execute_sync_pull, execute_sync_push, init_sync_config,
    inspect_sync_status, load_sync_config, resolve_config_home,
};
use clap::Subcommand;

use crate::client::CliError;

#[derive(Debug, Clone, Subcommand)]
pub enum SyncCommand {
    Status {
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    Init {
        #[arg(long)]
        repo: String,
        #[arg(long)]
        recipient: String,
        #[arg(long)]
        identity: Option<PathBuf>,
        #[arg(long, default_value = SYNC_DEFAULT_BRANCH)]
        branch: String,
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    Push {
        #[arg(long)]
        repo: Option<String>,
        #[arg(long)]
        recipient: Option<String>,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    Pull {
        #[arg(long)]
        repo: Option<String>,
        #[arg(long)]
        identity: Option<PathBuf>,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
}

fn resolve_home_dir() -> PathBuf {
    env::var("HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn message_for_sync_code(action: &str, code: &str) -> CliMessage {
    match code {
        "dry_run_ready" => CliMessage::SyncDryRunReady,
        "missing_dependency" => CliMessage::SyncMissingDependency,
        "git_checkout_protected" => CliMessage::PruneGitProtected,
        "ok" => match action {
            "init" => CliMessage::SyncInitOk,
            "push" => CliMessage::SyncPushOk,
            "pull" => CliMessage::SyncPullOk,
            _ => CliMessage::SyncStatusOk,
        },
        _ => CliMessage::SyncFailed,
    }
}

fn emit_sync_report(report: &aether_core::SyncReport, json: bool) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let msg = cli_text(lang, message_for_sync_code(&report.action, &report.code)).to_owned();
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
            "[{}] action={} git={} ssh={} age={} age_keygen={} files={} blocked={} {msg}",
            report.code,
            report.action,
            report.tools.git,
            report.tools.ssh,
            report.tools.age,
            report.tools.age_keygen,
            report.files_included.len(),
            report.blocked_paths.len(),
        );
    }
    if report.ok {
        Ok(())
    } else {
        Err(CliError::Localized(msg))
    }
}

fn build_effective_push_config(
    config_path: &std::path::Path,
    repo: Option<String>,
    recipient: Option<String>,
    branch: Option<String>,
) -> SyncConfig {
    let loaded = load_sync_config(config_path);
    let r = repo
        .or_else(|| loaded.as_ref().map(|c| c.repo_url.clone()))
        .unwrap_or_else(|| "git@localhost:aether/dotfiles.git".to_owned());
    let rec = recipient
        .or_else(|| loaded.as_ref().map(|c| c.recipient.clone()))
        .unwrap_or_else(|| {
            "age1ql3z7hjy54pw3hyww5ayyfg7zqgvc7w3j2elw8zmrj2kg5sfn9aqmcac8p".to_owned()
        });
    let br = branch
        .or_else(|| loaded.as_ref().map(|c| c.branch.clone()))
        .unwrap_or_else(|| SYNC_DEFAULT_BRANCH.to_owned());
    let mut cfg = SyncConfig::new(
        r,
        br,
        rec,
        loaded.as_ref().and_then(|c| c.identity_path.clone()),
    );
    if let Some(prev) = loaded {
        cfg.allowlist = prev.allowlist;
    }
    cfg
}

pub(crate) fn execute_sync_command(action: SyncCommand) -> Result<(), CliError> {
    let config_home = resolve_config_home()?;
    let home_dir = resolve_home_dir();
    let tools = SyncTools::detect_host();

    match action {
        SyncCommand::Status { config, json } => {
            let path = config.unwrap_or_else(|| default_sync_config_path(&config_home));
            let report = inspect_sync_status(&home_dir, &path, &tools);
            emit_sync_report(&report, json)
        }
        SyncCommand::Init {
            repo,
            recipient,
            identity,
            branch,
            config,
            json,
        } => {
            let path = config.unwrap_or_else(|| default_sync_config_path(&config_home));
            let id_str = identity.map(|p| p.to_string_lossy().into_owned());
            let report = init_sync_config(&path, &repo, &branch, &recipient, id_str, &tools);
            emit_sync_report(&report, json)
        }
        SyncCommand::Push {
            repo,
            recipient,
            branch,
            config,
            dry_run,
            json,
        } => {
            let path = config.unwrap_or_else(|| default_sync_config_path(&config_home));
            let cfg = build_effective_push_config(&path, repo, recipient, branch);
            let report = execute_sync_push(&home_dir, &cfg, &tools, dry_run);
            emit_sync_report(&report, json)
        }
        SyncCommand::Pull {
            repo,
            identity,
            branch,
            config,
            dry_run,
            json,
        } => {
            let path = config.unwrap_or_else(|| default_sync_config_path(&config_home));
            let mut cfg = build_effective_push_config(&path, repo, None, branch);
            if let Some(id_path) = identity {
                cfg.identity_path = Some(id_path.to_string_lossy().into_owned());
            }
            let report = execute_sync_pull(&home_dir, &cfg, &tools, dry_run);
            emit_sync_report(&report, json)
        }
    }
}
