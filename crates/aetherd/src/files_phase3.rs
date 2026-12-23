use std::env;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use aether_core::{
    FileSearchFilter, FilesError, MAX_FILES_SEARCH_DEPTH, MAX_FILES_SEARCH_RESULTS,
    normalize_search_extensions, paginate_search_results, parse_ffprobe_json, parse_rg_json_line,
};
use aether_protocol::{FileSearchResultsPayload, QuickLookMediaMeta};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

const FFPROBE_TIMEOUT: Duration = Duration::from_secs(2);

#[must_use]
pub fn find_executable_in_path(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if let Ok(meta) = candidate.metadata()
            && meta.is_file()
            && (meta.permissions().mode() & 0o111) != 0
        {
            return Some(candidate);
        }
    }
    None
}

pub async fn probe_media_metadata(path: &Path) -> Option<QuickLookMediaMeta> {
    let ffprobe = find_executable_in_path("ffprobe")?;
    let mut cmd = Command::new(ffprobe);
    cmd.args([
        "-v",
        "quiet",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
    ])
    .arg(path)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    let output = tokio::time::timeout(FFPROBE_TIMEOUT, cmd.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_ffprobe_json(&text)
}

pub async fn run_ripgrep_search(
    root: &Path,
    filter: &FileSearchFilter,
    cancel_flag: &Arc<AtomicBool>,
) -> Option<FileSearchResultsPayload> {
    let rg = find_executable_in_path("rg")?;
    let query = filter.query.trim();
    if query.is_empty() {
        return None;
    }
    let norm_exts = normalize_search_extensions(&filter.extensions);
    let mut cmd = Command::new(rg);
    cmd.args([
        "--json",
        "--fixed-strings",
        "--ignore-case",
        "--no-messages",
        "--max-count",
        "3",
        "--max-filesize",
        "2M",
        "--max-depth",
        &MAX_FILES_SEARCH_DEPTH.to_string(),
    ]);
    if filter.include_hidden {
        cmd.arg("--hidden");
    }
    cmd.arg("--").arg(query).arg(root);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let mut lines = BufReader::new(stdout).lines();
    let mut matches = Vec::new();
    let mut hit_limit = false;
    let mut cancelled = false;

    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            cancelled = true;
            let _ = child.kill().await;
            break;
        }
        let Ok(line_opt) = lines.next_line().await else {
            break;
        };
        let Some(line) = line_opt else {
            break;
        };
        if let Some(m) = parse_rg_json_line(&line, root, filter, &norm_exts) {
            matches.push(m);
            if matches.len() >= MAX_FILES_SEARCH_RESULTS {
                hit_limit = true;
                let _ = child.kill().await;
                break;
            }
        }
    }
    let _ = child.wait().await;
    Some(paginate_search_results(
        root, filter, matches, hit_limit, cancelled, true, None,
    ))
}

pub fn open_terminal_in_dir(dir: &Path) -> Result<String, FilesError> {
    open_terminal_in_dir_with_pref(dir, &aether_protocol::PreferredTerminal::Auto)
}

pub fn open_terminal_in_dir_with_pref(
    dir: &Path,
    pref: &aether_protocol::PreferredTerminal,
) -> Result<String, FilesError> {
    if !dir.exists() {
        return Err(FilesError::NotFound(dir.display().to_string()));
    }
    if !dir.is_dir() {
        return Err(FilesError::InvalidPath(dir.display().to_string()));
    }
    let env_term = env::var("TERMINAL").ok();
    let Some((name, bin)) = aether_core::validate_preferred_terminal(
        pref,
        env_term.as_deref(),
        find_executable_in_path,
    ) else {
        return Err(FilesError::InvalidName(
            "no supported terminal emulator found".to_owned(),
        ));
    };
    let _child = std::process::Command::new(bin)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| FilesError::Io {
            path: dir.display().to_string(),
            source,
        })?;
    Ok(name)
}
