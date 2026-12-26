use std::path::PathBuf;

use aether_core::{
    ThemeDeltaMode, apply_theme_delta_from_local_source, build_local_theme_index,
    load_theme_file_index,
};

use crate::client::CliError;

pub(crate) struct ThemeUpdateCliOptions {
    pub theme_dir: PathBuf,
    pub source_dir: PathBuf,
    pub index_path: Option<PathBuf>,
    pub mode: ThemeDeltaMode,
    pub json: bool,
}

pub(crate) fn execute_theme_update_command(opts: ThemeUpdateCliOptions) -> Result<(), CliError> {
    let target = match opts.index_path.as_deref() {
        Some(path) => load_theme_file_index(path)?,
        None => build_local_theme_index(&opts.source_dir)?,
    };
    let report =
        apply_theme_delta_from_local_source(&opts.theme_dir, &opts.source_dir, &target, opts.mode)?;

    if opts.json {
        let rendered =
            serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }

    println!(
        "theme={} applied={} added={} modified={} removed={} unchanged={} download={}B updated={} deleted={}",
        report.plan.theme_id,
        report.applied,
        report.plan.added.len(),
        report.plan.modified.len(),
        report.plan.removed.len(),
        report.plan.unchanged_count,
        report.plan.download_bytes,
        report.files_updated,
        report.files_removed
    );
    Ok(())
}
