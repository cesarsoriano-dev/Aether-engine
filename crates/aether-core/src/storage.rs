//! POSIX atomic file persistence (`tmp + fsync + rename`) and strict XDG path layout.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::CoreError;
use crate::media::{ContentHash, Dimensions};

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Strict XDG Base Directory paths owned by Aether Engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XdgPaths {
    state_generated_dir: PathBuf,
    cache_dir: PathBuf,
}

impl XdgPaths {
    /// Resolves XDG paths from environment variables (`XDG_STATE_HOME`, `XDG_CACHE_HOME`, `HOME`).
    pub fn from_env() -> Result<Self, CoreError> {
        let state_root = resolve_xdg_root("XDG_STATE_HOME", ".local/state")?;
        let cache_root = resolve_xdg_root("XDG_CACHE_HOME", ".cache")?;
        Ok(Self::from_roots(state_root, cache_root))
    }

    /// Constructs XDG paths from explicit root directories (for dependency injection and tests).
    #[must_use]
    pub fn from_roots(state_root: PathBuf, cache_root: PathBuf) -> Self {
        Self {
            state_generated_dir: state_root.join("aether").join("generated"),
            cache_dir: cache_root.join("aether"),
        }
    }

    #[must_use]
    pub fn state_generated_dir(&self) -> &Path {
        &self.state_generated_dir
    }

    #[must_use]
    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Path to `$XDG_STATE_HOME/aether/generated/active_state.json`.
    #[must_use]
    pub fn active_state_path(&self) -> PathBuf {
        self.state_generated_dir.join("active_state.json")
    }

    /// Path to `$XDG_STATE_HOME/aether/generated/compositor_tokens.conf`.
    #[must_use]
    pub fn compositor_tokens_path(&self) -> PathBuf {
        self.state_generated_dir.join("compositor_tokens.conf")
    }

    /// Path to `$XDG_CACHE_HOME/aether/wallpapers/<blake3>_<WxH>.png`.
    #[must_use]
    pub fn cached_wallpaper_path(&self, hash: &ContentHash, dims: Dimensions) -> PathBuf {
        let filename = format!("{}_{}x{}.png", hash.as_str(), dims.width(), dims.height());
        self.cache_dir.join("wallpapers").join(filename)
    }

    /// Path to `$XDG_CACHE_HOME/aether/thumbs/<blake3>.webp`.
    #[must_use]
    pub fn cached_thumb_path(&self, hash: &ContentHash) -> PathBuf {
        self.cache_dir
            .join("thumbs")
            .join(format!("{}.webp", hash.as_str()))
    }

    /// Path to `$XDG_CACHE_HOME/aether/palettes/<blake3>.json`.
    #[must_use]
    pub fn cached_palette_path(&self, hash: &ContentHash) -> PathBuf {
        self.cache_dir
            .join("palettes")
            .join(format!("{}.json", hash.as_str()))
    }

    /// Path to `$XDG_CACHE_HOME/aether/sounds/<event>.wav`.
    #[must_use]
    pub fn cached_sound_path(&self, filename: &str) -> PathBuf {
        self.cache_dir.join("sounds").join(filename)
    }
}

/// Atomically writes `bytes` to `target` via sibling temp file, `fsync`, POSIX `rename`,
/// and parent directory `fsync`. Never truncates or leaves partial writes at `target`.
pub fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CoreError::Io {
        path: parent.to_path_buf(),
        source,
    })?;

    let tmp_path = build_sibling_temp_path(parent, target);
    let write_result = write_and_sync_temp_file(&tmp_path, bytes);
    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(source) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Io {
            path: target.to_path_buf(),
            source,
        });
    }

    sync_directory(parent)
}

fn resolve_xdg_root(var_name: &'static str, home_suffix: &str) -> Result<PathBuf, CoreError> {
    if let Ok(value) = env::var(var_name)
        && !value.is_empty()
    {
        return Ok(PathBuf::from(value));
    }

    let home = env::var("HOME")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or(CoreError::MissingXdgDirectory(var_name))?;
    Ok(PathBuf::from(home).join(home_suffix))
}

fn build_sibling_temp_path(parent: &Path, target: &Path) -> PathBuf {
    let base_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("aether");
    let pid = std::process::id();
    let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".{base_name}.tmp.{pid}.{seq}"))
}

fn write_and_sync_temp_file(tmp_path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(tmp_path)
        .map_err(|source| CoreError::Io {
            path: tmp_path.to_path_buf(),
            source,
        })?;

    file.write_all(bytes).map_err(|source| CoreError::Io {
        path: tmp_path.to_path_buf(),
        source,
    })?;
    file.sync_all().map_err(|source| CoreError::Io {
        path: tmp_path.to_path_buf(),
        source,
    })
}

fn sync_directory(dir: &Path) -> Result<(), CoreError> {
    let dir_handle = File::open(dir).map_err(|source| CoreError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    dir_handle.sync_all().map_err(|source| CoreError::Io {
        path: dir.to_path_buf(),
        source,
    })
}
