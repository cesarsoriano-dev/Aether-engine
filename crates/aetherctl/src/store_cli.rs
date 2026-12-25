use std::path::Path;

use aether_core::cli_i18n::{CliMessage, cli_text, current_env_cli_language};
use aether_core::format_bytes_human;
use aether_protocol::{
    CachePruneSummary, IpcCommand, IpcEvent, IpcEventPayload, IpcRequest, OverlayVisibility,
    ThemePruneAction, ThemePrunePolicy, ThemePruneReport,
};
use clap::Subcommand;

use crate::client::{CliError, send_ipc_request};
use crate::print_json;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ThemePruneCliOptions {
    pub max_total_mib: Option<u64>,
    pub keep_recent: u32,
    pub older_than_days: Option<u32>,
    pub no_keep_favorites: bool,
    pub include_cache: bool,
    pub dry_run: bool,
    pub apply: bool,
    pub json: bool,
}

pub(crate) fn resolve_prune_dry_run(dry_run: bool, apply: bool) -> Result<bool, &'static str> {
    if dry_run && apply {
        return Err("contradictory_flags");
    }
    Ok(!apply)
}

#[derive(Debug, Clone, Subcommand)]
pub enum ThemeQualityCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    Set {
        profile: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum ThemeGlassCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    Set {
        mode: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum StoreCommand {
    Toggle,
    Open,
    Close,
    List {
        #[arg(long, default_value_t = 0)]
        page: u32,
        #[arg(long, default_value_t = 24)]
        page_size: u32,
        #[arg(long)]
        mode: Option<String>,
        #[arg(long)]
        installed: Option<String>,
        #[arg(long)]
        source: Option<String>,
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

pub(crate) async fn execute_store_command(
    socket_path: &Path,
    action: StoreCommand,
) -> Result<(), CliError> {
    let cmd = match &action {
        StoreCommand::Toggle => IpcCommand::ToggleStore,
        StoreCommand::Open => IpcCommand::SetStoreOverlay {
            state: OverlayVisibility::Visible,
        },
        StoreCommand::Close => IpcCommand::SetStoreOverlay {
            state: OverlayVisibility::Hidden,
        },
        StoreCommand::List {
            page,
            page_size,
            mode,
            installed,
            source,
            query,
            ..
        } => IpcCommand::GetStoreCatalog {
            page: *page,
            page_size: *page_size,
            filter_mode: mode.clone(),
            filter_installed: installed.clone(),
            filter_source: source.clone(),
            query: query.clone(),
        },
    };
    let request = IpcRequest::new(cmd);
    let event = send_ipc_request(socket_path, &request).await?;
    match action {
        StoreCommand::List { json: true, .. } => {
            print_json(&event)?;
        }
        StoreCommand::List { json: false, .. } => {
            if let IpcEventPayload::StoreCatalogReady {
                items,
                total_matching,
                total_catalog,
                installed_count,
                ..
            } = event.payload
            {
                println!("store={installed_count}/{total_catalog} matching={total_matching}");
                for item in items {
                    let flag = if item.is_active {
                        "active"
                    } else if item.installed {
                        "installed"
                    } else {
                        "available"
                    };
                    println!("{}  {}  {}  {}", item.id, item.mode, item.source, flag);
                }
            }
        }
        _ => {
            print_json(&event)?;
        }
    }
    Ok(())
}

pub(crate) async fn execute_theme_remove_command(
    socket_path: &Path,
    theme_id: String,
    json: bool,
) -> Result<(), CliError> {
    let request = IpcRequest::new(IpcCommand::RemoveInstalledTheme { theme_id });
    let event = send_ipc_request(socket_path, &request).await?;
    let mut failed = false;
    if let IpcEventPayload::StoreActionCompleted { ref outcome } = event.payload {
        failed = !outcome.ok;
        if json {
            print_json(&event)?;
        } else {
            println!("[{}] {}", outcome.code, outcome.message);
        }
    } else {
        print_json(&event)?;
    }
    if failed {
        return Err(CliError::Localized(String::from("theme removal refused")));
    }
    Ok(())
}

pub(crate) async fn execute_theme_prune_command(
    socket_path: &Path,
    opts: ThemePruneCliOptions,
) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let effective_dry_run = match resolve_prune_dry_run(opts.dry_run, opts.apply) {
        Ok(val) => val,
        Err(code) => {
            let msg = cli_text(lang, CliMessage::PruneContradictoryFlags).to_owned();
            if opts.json {
                let err_event = IpcEvent::new(
                    0,
                    IpcEventPayload::ThemePruneCompleted {
                        report: ThemePruneReport {
                            ok: false,
                            code: code.to_owned(),
                            message: msg.clone(),
                            dry_run: true,
                            active_theme: String::new(),
                            total_themes_scanned: 0,
                            total_bytes_before: 0,
                            projected_bytes_after: 0,
                            reclaimable_theme_bytes: 0,
                            reclaimed_theme_bytes: 0,
                            prune_count: 0,
                            keep_count: 0,
                            quota_bytes: None,
                            quota_exceeded_by_protected: false,
                            remaining_over_quota_bytes: 0,
                            decisions_truncated: false,
                            decisions: Vec::new(),
                            cache: CachePruneSummary::default(),
                        },
                    },
                );
                print_json(&err_event)?;
            }
            return Err(CliError::Localized(msg));
        }
    };

    let policy = ThemePrunePolicy {
        max_total_mib: opts.max_total_mib,
        keep_recent: opts.keep_recent,
        older_than_days: opts.older_than_days,
        keep_favorites: !opts.no_keep_favorites,
        include_cache: opts.include_cache,
        now_unix: None,
    };
    let request = IpcRequest::new(IpcCommand::PruneThemes {
        policy,
        dry_run: effective_dry_run,
    });
    let event = send_ipc_request(socket_path, &request).await?;
    let mut failed_msg: Option<String> = None;
    if let IpcEventPayload::ThemePruneCompleted { ref report } = event.payload {
        if opts.json {
            print_json(&event)?;
        } else {
            print_human_prune_report(report);
        }
        if !report.ok {
            failed_msg = Some(report.message.clone());
        }
    } else {
        print_json(&event)?;
    }
    if let Some(msg) = failed_msg {
        return Err(CliError::Localized(msg));
    }
    Ok(())
}

fn print_human_prune_report(report: &ThemePruneReport) {
    println!("[{}] {}", report.code, report.message);
    println!(
        "active={} scanned={} prune={} keep={} before={} after={} reclaimable={}",
        report.active_theme,
        report.total_themes_scanned,
        report.prune_count,
        report.keep_count,
        format_bytes_human(report.total_bytes_before),
        format_bytes_human(report.projected_bytes_after),
        format_bytes_human(report.reclaimable_theme_bytes),
    );
    if report.quota_exceeded_by_protected {
        println!(
            "quota_exceeded_by_protected=true remaining_over_quota={}",
            format_bytes_human(report.remaining_over_quota_bytes)
        );
    }
    if report.cache.included {
        println!(
            "cache orphan_thumbs={} ({}) stale_temp={} ({}) skipped_unsafe={} reclaimed={}",
            report.cache.orphan_thumb_files,
            format_bytes_human(report.cache.orphan_thumb_bytes),
            report.cache.stale_temp_files,
            format_bytes_human(report.cache.stale_temp_bytes),
            report.cache.skipped_unsafe_entries,
            format_bytes_human(report.cache.reclaimed_bytes),
        );
    }
    for dec in &report.decisions {
        if dec.action == ThemePruneAction::Prune {
            println!(
                "  prune  {}  ({})",
                dec.id,
                format_bytes_human(dec.size_bytes)
            );
        }
    }
}

pub(crate) async fn execute_theme_quality_command(
    socket_path: &Path,
    action: ThemeQualityCommand,
) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let (cmd, json) = match action {
        ThemeQualityCommand::Status { json } => (IpcCommand::GetAssetQualityProfile, json),
        ThemeQualityCommand::Set { profile, json } => {
            let Some(parsed) = aether_core::parse_asset_quality_profile(&profile) else {
                let msg = cli_text(lang, CliMessage::QualityInvalidProfile).to_owned();
                return Err(CliError::Localized(msg));
            };
            (IpcCommand::SetAssetQualityProfile { profile: parsed }, json)
        }
    };
    let ev = send_ipc_request(socket_path, &IpcRequest::new(cmd)).await?;
    if json {
        print_json(&ev)?;
        return Ok(());
    }
    match &ev.payload {
        IpcEventPayload::AssetQualityProfileReady { status }
        | IpcEventPayload::AssetQualityProfileChanged { status } => {
            println!(
                "[{}] profile={} max={}x{} target_mib={} est_catalog_mib={} themes={}",
                status.code,
                status.profile.as_str(),
                status.max_width_px,
                status.max_height_px,
                status.target_theme_mib,
                status.estimated_catalog_mib,
                status.installed_theme_count
            );
        }
        _ => print_json(&ev)?,
    }
    Ok(())
}

pub(crate) async fn execute_theme_glass_command(
    socket_path: &Path,
    action: ThemeGlassCommand,
) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let (cmd, json) = match action {
        ThemeGlassCommand::Status { json } => (IpcCommand::GetGlassStatus, json),
        ThemeGlassCommand::Set { mode, json } => {
            let Some(parsed) = aether_core::parse_glass_mode_override(&mode) else {
                let msg = cli_text(lang, CliMessage::GlassInvalidMode).to_owned();
                return Err(CliError::Localized(msg));
            };
            (IpcCommand::SetGlassModeOverride { mode: parsed }, json)
        }
    };
    let ev = send_ipc_request(socket_path, &IpcRequest::new(cmd)).await?;
    if json {
        print_json(&ev)?;
        return Ok(());
    }
    match &ev.payload {
        IpcEventPayload::GlassStatusReady { status }
        | IpcEventPayload::GlassModeChanged { status } => {
            println!(
                "[{}] override={} effective={} blur_supported={} blur_enabled={} sw_renderer={} eco={} alpha={}/{}/{}/{}/{}/{}",
                status.code,
                status.override_mode.as_str(),
                status.effective_mode.as_str(),
                status.compositor_supports_blur,
                status.blur_enabled,
                status.software_renderer,
                status.eco_mode,
                status.alpha.surface_top_pct,
                status.alpha.surface_bottom_pct,
                status.alpha.popover_top_pct,
                status.alpha.popover_bottom_pct,
                status.alpha.bar_bg_pct,
                status.alpha.pill_bg_pct,
            );
        }
        _ => print_json(&ev)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::resolve_prune_dry_run;
    use crate::cli::{Cli, Command, ThemeCommand};
    use clap::Parser;

    #[test]
    fn resolves_dry_run_default_and_rejects_contradictory_flags() {
        assert_eq!(resolve_prune_dry_run(false, false), Ok(true));
        assert_eq!(resolve_prune_dry_run(true, false), Ok(true));
        assert_eq!(resolve_prune_dry_run(false, true), Ok(false));
        assert_eq!(
            resolve_prune_dry_run(true, true),
            Err("contradictory_flags")
        );
    }

    #[test]
    fn parses_theme_prune_flags() {
        let cli = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "prune",
            "--max-total-mib",
            "500",
            "--keep-recent",
            "3",
            "--older-than-days",
            "30",
            "--no-keep-favorites",
            "--include-cache",
            "--dry-run",
            "--json",
        ]);
        assert!(matches!(
            cli.map(|p| p.command),
            Ok(Command::Theme {
                action: ThemeCommand::Prune {
                    max_total_mib: Some(500),
                    keep_recent: 3,
                    older_than_days: Some(30),
                    no_keep_favorites: true,
                    include_cache: true,
                    dry_run: true,
                    apply: false,
                    json: true,
                }
            })
        ));
    }
}
