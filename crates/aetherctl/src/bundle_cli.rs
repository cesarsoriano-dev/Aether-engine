use std::path::PathBuf;

use aether_core::{
    BundleExportRequest, BundleImportMode, BundleImportRequest, export_offline_bundle,
    import_offline_bundle_from_path,
};
use clap::Subcommand;

use crate::client::CliError;

#[derive(Debug, Subcommand)]
pub enum BundleCommand {
    Export {
        out: PathBuf,
        #[arg(long, default_value = "themes")]
        themes_dir: PathBuf,
        #[arg(long = "theme")]
        themes: Vec<String>,
        #[arg(long)]
        settings: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    Import {
        input: PathBuf,
        #[arg(long)]
        themes_dir: PathBuf,
        #[arg(long)]
        settings_out: Option<PathBuf>,
        #[arg(long)]
        sha256: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
}

pub(crate) fn execute_bundle_command(action: BundleCommand) -> Result<(), CliError> {
    match action {
        BundleCommand::Export {
            out,
            themes_dir,
            themes,
            settings,
            json,
        } => {
            let report = export_offline_bundle(&BundleExportRequest {
                themes_dir: &themes_dir,
                selected_theme_ids: &themes,
                settings_path: settings.as_deref(),
                output_path: &out,
            })?;
            if json {
                let rendered = serde_json::to_string_pretty(&report)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                println!(
                    "exported {} ({} themes, settings={}, sha256={}, blake3={})",
                    report.output_path.display(),
                    report.theme_ids.len(),
                    report.settings_included,
                    report.sha256_hex,
                    report.blake3_hex
                );
            }
            Ok(())
        }
        BundleCommand::Import {
            input,
            themes_dir,
            settings_out,
            sha256,
            dry_run,
            json,
        } => {
            let mode = if dry_run {
                BundleImportMode::DryRun
            } else {
                BundleImportMode::Apply
            };
            let report = import_offline_bundle_from_path(
                &input,
                &BundleImportRequest {
                    expected_sha256: sha256.as_deref(),
                    target_themes_dir: &themes_dir,
                    settings_out_path: settings_out.as_deref(),
                    mode,
                },
            )?;
            if json {
                let rendered = serde_json::to_string_pretty(&report)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                println!(
                    "bundle import applied={} themes={} entries={} settings_restored={}",
                    report.applied,
                    report.theme_ids.len(),
                    report.verified_entry_count,
                    report.settings_restored
                );
            }
            Ok(())
        }
    }
}
