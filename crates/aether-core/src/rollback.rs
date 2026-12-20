//! Atomic state backup snapshots and safe rollback (`aetherctl restore`).

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

const SNAPSHOTS_SUBDIR: &str = "snapshots";

/// Copies all generated files from `$XDG_STATE_HOME/aether/generated/` atomically
/// into a named rollback snapshot directory.
pub fn create_state_snapshot(xdg: &XdgPaths, snapshot_name: &str) -> Result<PathBuf, CoreError> {
    let snapshot_root = snapshot_root_dir(xdg).join(snapshot_name);
    let generated = xdg.state_generated_dir();
    if generated.exists() {
        copy_tree_atomic(generated, &snapshot_root)?;
    } else {
        fs::create_dir_all(&snapshot_root).map_err(|source| CoreError::Io {
            path: snapshot_root.clone(),
            source,
        })?;
    }
    Ok(snapshot_root)
}

/// Restores all files from `snapshot_dir` atomically back into `$XDG_STATE_HOME/aether/generated/`.
pub fn restore_state_snapshot(xdg: &XdgPaths, snapshot_dir: &Path) -> Result<usize, CoreError> {
    if !snapshot_dir.exists() {
        return Err(CoreError::Io {
            path: snapshot_dir.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "rollback snapshot directory not found",
            ),
        });
    }
    copy_tree_atomic(snapshot_dir, xdg.state_generated_dir())
}

/// Returns the lexicographically latest snapshot directory under `$XDG_STATE_HOME/aether/snapshots/`.
pub fn find_latest_snapshot(xdg: &XdgPaths) -> Result<Option<PathBuf>, CoreError> {
    let root = snapshot_root_dir(xdg);
    if !root.exists() {
        return Ok(None);
    }

    let mut dirs: Vec<PathBuf> = fs::read_dir(&root)
        .map_err(|source| CoreError::Io {
            path: root.clone(),
            source,
        })?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    Ok(dirs.pop())
}

fn snapshot_root_dir(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(SNAPSHOTS_SUBDIR)
}

fn copy_tree_atomic(source_dir: &Path, dest_dir: &Path) -> Result<usize, CoreError> {
    let mut restored_files = 0usize;
    let entries = fs::read_dir(source_dir).map_err(|source| CoreError::Io {
        path: source_dir.to_path_buf(),
        source,
    })?;

    for item in entries {
        let entry = item.map_err(|source| CoreError::Io {
            path: source_dir.to_path_buf(),
            source,
        })?;
        let src_path = entry.path();
        let dst_path = dest_dir.join(entry.file_name());
        let file_type = entry.file_type().map_err(|source| CoreError::Io {
            path: src_path.clone(),
            source,
        })?;

        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            restored_files += copy_tree_atomic(&src_path, &dst_path)?;
        } else if file_type.is_file() {
            let bytes = fs::read(&src_path).map_err(|source| CoreError::Io {
                path: src_path.clone(),
                source,
            })?;
            write_atomic(&dst_path, &bytes)?;
            restored_files += 1;
        }
    }

    Ok(restored_files)
}
