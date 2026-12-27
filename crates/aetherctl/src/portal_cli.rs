use std::path::PathBuf;

use aether_core::build_theme_portal_from_registry_path;
use clap::Subcommand;

use crate::client::CliError;

#[derive(Debug, Subcommand)]
pub enum PortalCommand {
    Build {
        #[arg(long, default_value = "themes/registry.json")]
        registry: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

pub(crate) fn execute_portal_command(action: PortalCommand) -> Result<(), CliError> {
    match action {
        PortalCommand::Build {
            registry,
            out,
            json,
        } => {
            let report = build_theme_portal_from_registry_path(&registry, &out)?;
            if json {
                let rendered = serde_json::to_string_pretty(&report)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                println!(
                    "built portal {} ({} themes: {} dark, {} light, {} bytes)",
                    report.output_path.display(),
                    report.theme_count,
                    report.dark_count,
                    report.light_count,
                    report.bytes_written
                );
            }
            Ok(())
        }
    }
}
