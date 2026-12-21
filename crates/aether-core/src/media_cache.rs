use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use crate::error::CoreError;
use crate::gallery::render_wallpaper_thumbnail_webp;
use crate::media::ContentHash;
use crate::storage::{XdgPaths, write_atomic};

pub const DEFAULT_MEDIA_CACHE_QUOTA_BYTES: u64 = 512 * 1024 * 1024;

const MANAGED_CACHE_SUBDIRS: &[&str] = &["wallpapers", "thumbs", "palettes"];
const STALE_TEMP_FILE_AGE: Duration = Duration::from_secs(300);
const BLAKE3_HEX_LEN: usize = 64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheEvictionReport {
    pub evicted_files: usize,
    pub evicted_bytes: u64,
    pub cleaned_corrupt_files: usize,
    pub remaining_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreloadOutcome {
    CacheHit(PathBuf),
    Preloaded(PathBuf),
    Cancelled,
    Skipped,
}

#[derive(Debug, Clone)]
pub struct Blake3LruCache {
    cache_root: PathBuf,
    quota_bytes: u64,
}

#[derive(Debug)]
struct ManagedEntry {
    path: PathBuf,
    size_bytes: u64,
    modified: SystemTime,
}

impl Blake3LruCache {
    #[must_use]
    pub fn new(xdg: &XdgPaths) -> Self {
        Self::with_quota(xdg, DEFAULT_MEDIA_CACHE_QUOTA_BYTES)
    }

    #[must_use]
    pub fn with_quota(xdg: &XdgPaths, quota_bytes: u64) -> Self {
        Self {
            cache_root: xdg.cache_dir().to_path_buf(),
            quota_bytes,
        }
    }

    #[must_use]
    pub const fn quota_bytes(&self) -> u64 {
        self.quota_bytes
    }

    #[must_use]
    pub fn cache_root(&self) -> &Path {
        &self.cache_root
    }

    #[must_use]
    pub fn lookup(&self, path: &Path) -> Option<PathBuf> {
        if !self.is_managed_cache_path(path) {
            return None;
        }
        let meta = fs::symlink_metadata(path).ok()?;
        if !meta.file_type().is_file() || meta.file_type().is_symlink() || meta.len() == 0 {
            return None;
        }
        let _ = touch_entry_mtime(path, SystemTime::now());
        Some(path.to_path_buf())
    }

    pub fn store_atomic(
        &self,
        target: &Path,
        bytes: &[u8],
    ) -> Result<CacheEvictionReport, CoreError> {
        if !self.is_managed_cache_path(target) {
            return Err(CoreError::Io {
                path: target.to_path_buf(),
                source: std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "refusing to write outside managed Aether media cache directories",
                ),
            });
        }
        write_atomic(target, bytes)?;
        let _ = touch_entry_mtime(target, SystemTime::now());
        self.enforce_quota(Some(target))
    }

    pub fn enforce_quota(
        &self,
        protected_path: Option<&Path>,
    ) -> Result<CacheEvictionReport, CoreError> {
        let now = SystemTime::now();
        let mut entries = Vec::new();
        let mut cleaned_corrupt_files = 0usize;

        for subdir in MANAGED_CACHE_SUBDIRS {
            let dir_path = self.cache_root.join(subdir);
            if !dir_path.exists() {
                continue;
            }
            scan_managed_subdir(&dir_path, now, &mut entries, &mut cleaned_corrupt_files)?;
        }

        let mut total_bytes: u64 = entries.iter().map(|entry| entry.size_bytes).sum();
        if total_bytes <= self.quota_bytes {
            return Ok(CacheEvictionReport {
                evicted_files: 0,
                evicted_bytes: 0,
                cleaned_corrupt_files,
                remaining_bytes: total_bytes,
            });
        }

        entries.sort_by(|left, right| {
            left.modified
                .cmp(&right.modified)
                .then_with(|| left.path.cmp(&right.path))
        });

        let mut evicted_files = 0usize;
        let mut evicted_bytes = 0u64;

        for entry in entries {
            if total_bytes <= self.quota_bytes {
                break;
            }
            if protected_path.is_some_and(|protected| protected == entry.path.as_path()) {
                continue;
            }
            if fs::remove_file(&entry.path).is_ok() {
                total_bytes = total_bytes.saturating_sub(entry.size_bytes);
                evicted_files = evicted_files.saturating_add(1);
                evicted_bytes = evicted_bytes.saturating_add(entry.size_bytes);
            }
        }

        Ok(CacheEvictionReport {
            evicted_files,
            evicted_bytes,
            cleaned_corrupt_files,
            remaining_bytes: total_bytes,
        })
    }

    fn is_managed_cache_path(&self, path: &Path) -> bool {
        let Ok(rel) = path.strip_prefix(&self.cache_root) else {
            return false;
        };
        let mut components = rel.components();
        let Some(first) = components.next().and_then(|c| c.as_os_str().to_str()) else {
            return false;
        };
        let Some(second) = components.next().and_then(|c| c.as_os_str().to_str()) else {
            return false;
        };
        if components.next().is_some() {
            return false;
        }
        MANAGED_CACHE_SUBDIRS.contains(&first) && is_aether_blake3_filename(second)
    }
}

pub fn touch_entry_mtime(path: &Path, timestamp: SystemTime) -> Result<(), CoreError> {
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.set_modified(timestamp)
        .map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })
}

pub fn speculative_preload_next_wallpaper(
    next_wallpaper_path: &Path,
    xdg: &XdgPaths,
    quota_bytes: u64,
    cancel: &AtomicBool,
) -> PreloadOutcome {
    if cancel.load(Ordering::Relaxed) {
        return PreloadOutcome::Cancelled;
    }

    let Ok(meta) = fs::symlink_metadata(next_wallpaper_path) else {
        return PreloadOutcome::Skipped;
    };
    if !meta.file_type().is_file() || meta.file_type().is_symlink() {
        return PreloadOutcome::Skipped;
    }

    let Ok(hash) = ContentHash::from_file(next_wallpaper_path) else {
        return PreloadOutcome::Skipped;
    };
    if cancel.load(Ordering::Relaxed) {
        return PreloadOutcome::Cancelled;
    }

    let cache = Blake3LruCache::with_quota(xdg, quota_bytes);
    let thumb_path = xdg.cached_thumb_path(&hash);
    if let Some(hit) = cache.lookup(&thumb_path) {
        return PreloadOutcome::CacheHit(hit);
    }

    let Some(webp_bytes) = render_wallpaper_thumbnail_webp(next_wallpaper_path) else {
        return PreloadOutcome::Skipped;
    };
    if cancel.load(Ordering::Relaxed) {
        return PreloadOutcome::Cancelled;
    }

    match cache.store_atomic(&thumb_path, &webp_bytes) {
        Ok(_) => PreloadOutcome::Preloaded(thumb_path),
        Err(_) => PreloadOutcome::Skipped,
    }
}

fn scan_managed_subdir(
    dir_path: &Path,
    now: SystemTime,
    entries: &mut Vec<ManagedEntry>,
    cleaned_corrupt_files: &mut usize,
) -> Result<(), CoreError> {
    let read_dir = fs::read_dir(dir_path).map_err(|source| CoreError::Io {
        path: dir_path.to_path_buf(),
        source,
    })?;

    for item in read_dir {
        let entry = item.map_err(|source| CoreError::Io {
            path: dir_path.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.file_type().is_file() || meta.file_type().is_symlink() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);

        if is_orphan_temp_file(name) {
            let age = now.duration_since(modified).unwrap_or_default();
            if age >= STALE_TEMP_FILE_AGE && fs::remove_file(&path).is_ok() {
                *cleaned_corrupt_files = cleaned_corrupt_files.saturating_add(1);
            }
            continue;
        }

        if !is_aether_blake3_filename(name) {
            continue;
        }

        if meta.len() == 0 {
            if fs::remove_file(&path).is_ok() {
                *cleaned_corrupt_files = cleaned_corrupt_files.saturating_add(1);
            }
            continue;
        }

        entries.push(ManagedEntry {
            path,
            size_bytes: meta.len(),
            modified,
        });
    }

    Ok(())
}

fn is_orphan_temp_file(file_name: &str) -> bool {
    file_name.starts_with('.') && file_name.contains(".tmp.")
}

fn is_aether_blake3_filename(file_name: &str) -> bool {
    if file_name.len() <= BLAKE3_HEX_LEN + 1 {
        return false;
    }
    let bytes = file_name.as_bytes();
    if !bytes[..BLAKE3_HEX_LEN]
        .iter()
        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return false;
    }
    let suffix = &file_name[BLAKE3_HEX_LEN..];
    suffix == ".webp" || suffix == ".json" || (suffix.starts_with('_') && suffix.ends_with(".png"))
}
