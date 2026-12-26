use std::path::PathBuf;

use aether_core::{analyze_theme_dedup, apply_dedup_plan_to_output};

use crate::client::CliError;

pub(crate) struct ThemeDedupCliOptions {
    pub theme_dir: PathBuf,
    pub output_dir: Option<PathBuf>,
    pub dry_run: bool,
    pub json: bool,
}

pub(crate) fn execute_theme_dedup_command(opts: ThemeDedupCliOptions) -> Result<(), CliError> {
    let plan = analyze_theme_dedup(&opts.theme_dir)?;
    let applied = if !opts.dry_run
        && let Some(out_dir) = opts.output_dir.as_deref()
    {
        Some(apply_dedup_plan_to_output(&opts.theme_dir, out_dir, &plan)?)
    } else {
        None
    };

    if opts.json {
        let payload = serde_json::json!({
            "plan": plan,
            "dry_run": opts.dry_run || applied.is_none(),
            "applied": applied,
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }

    println!(
        "theme={} files={} unique={} dup_saved={}B codec_est_saved={}B total_est_saved={}B quota={}B/{}files",
        plan.theme_id,
        plan.file_count,
        plan.unique_file_count,
        plan.duplicate_bytes_saved,
        plan.estimated_codec_bytes_saved,
        plan.estimated_total_bytes_saved,
        plan.quota_max_bytes,
        plan.quota_max_files
    );
    if let Some(report) = applied {
        println!(
            "wrote {} unique files ({} deduplicated refs) -> {}",
            report.unique_files_written,
            report.deduplicated_references,
            report.manifest_path.display()
        );
    }
    Ok(())
}
