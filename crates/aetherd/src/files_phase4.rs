use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use aether_core::{compute_blake3_hex, parse_df_bytes_output, parse_git_status_for_dir};
use aether_protocol::{FileGitStatusPayload, FileHashPayload};
use tokio::process::Command;

use crate::files_phase3::find_executable_in_path;

const GIT_TIMEOUT: Duration = Duration::from_secs(2);
const SHA256_TIMEOUT: Duration = Duration::from_secs(10);

fn non_repo_status(dir: &Path) -> FileGitStatusPayload {
    FileGitStatusPayload {
        dir: dir.display().to_string(),
        is_repo: false,
        branch: String::new(),
        dirty_count: 0,
        untracked_count: 0,
        entries: Vec::new(),
        truncated: false,
    }
}

pub async fn read_git_status_for_dir(dir: &Path) -> FileGitStatusPayload {
    let Some(git_bin) = find_executable_in_path("git") else {
        return non_repo_status(dir);
    };
    let mut rev_cmd = Command::new(&git_bin);
    rev_cmd
        .args(["-C"])
        .arg(dir)
        .args(["rev-parse", "--show-toplevel"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let Ok(Ok(rev_out)) = tokio::time::timeout(GIT_TIMEOUT, rev_cmd.output()).await else {
        return non_repo_status(dir);
    };
    if !rev_out.status.success() {
        return non_repo_status(dir);
    }
    let root_str = String::from_utf8_lossy(&rev_out.stdout).trim().to_owned();
    if root_str.is_empty() {
        return non_repo_status(dir);
    }
    let repo_root = PathBuf::from(&root_str);

    let mut st_cmd = Command::new(&git_bin);
    st_cmd
        .args(["-C"])
        .arg(&repo_root)
        .args(["status", "--porcelain=v2", "--branch", "-unormal"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let Ok(Ok(st_out)) = tokio::time::timeout(GIT_TIMEOUT, st_cmd.output()).await else {
        return non_repo_status(dir);
    };
    if !st_out.status.success() {
        return non_repo_status(dir);
    }
    let target_canon = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let root_canon = fs::canonicalize(&repo_root).unwrap_or(repo_root);
    let text = String::from_utf8_lossy(&st_out.stdout);
    let mut payload = parse_git_status_for_dir(&root_canon, &target_canon, &text);
    payload.dir = dir.display().to_string();
    payload
}

pub async fn dest_free_bytes(dest_dir: &Path) -> Option<u64> {
    let mut probe = dest_dir.to_path_buf();
    while !probe.exists() {
        probe = probe.parent()?.to_path_buf();
    }
    let mut cmd = Command::new("df");
    cmd.env("LC_ALL", "C")
        .args(["-B1", "--output=size,avail,target"])
        .arg(&probe)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(GIT_TIMEOUT, cmd.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_df_bytes_output(&text).map(|v| v.avail_bytes)
}

pub async fn compute_sha256_via_system(path: &Path) -> Option<String> {
    let bin = find_executable_in_path("sha256sum")?;
    let mut cmd = Command::new(bin);
    cmd.arg("--")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(SHA256_TIMEOUT, cmd.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&output.stdout);
    let hex = line.split_whitespace().next()?.trim();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

pub async fn compute_file_hashes(path: PathBuf) -> FileHashPayload {
    let display = path.display().to_string();
    let Ok(meta) = fs::metadata(&path) else {
        return FileHashPayload {
            path: display,
            blake3: String::new(),
            sha256: None,
            size_bytes: 0,
            error: Some("file not found".to_owned()),
        };
    };
    if !meta.is_file() {
        return FileHashPayload {
            path: display,
            blake3: String::new(),
            sha256: None,
            size_bytes: 0,
            error: Some("path is not a regular file".to_owned()),
        };
    }
    let b3_path = path.clone();
    let blake3_res = tokio::task::spawn_blocking(move || compute_blake3_hex(&b3_path)).await;
    let blake3 = match blake3_res {
        Ok(Ok(hex)) => hex,
        Ok(Err(err)) => {
            return FileHashPayload {
                path: display,
                blake3: String::new(),
                sha256: None,
                size_bytes: meta.len(),
                error: Some(err.to_string()),
            };
        }
        Err(_) => {
            return FileHashPayload {
                path: display,
                blake3: String::new(),
                sha256: None,
                size_bytes: meta.len(),
                error: Some("hash worker failed".to_owned()),
            };
        }
    };
    let sha256 = compute_sha256_via_system(&path).await;
    FileHashPayload {
        path: display,
        blake3,
        sha256,
        size_bytes: meta.len(),
        error: None,
    }
}
