use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

use aether_core::{
    Blake3LruCache, ContentHash, FILES_THUMB_MAX_SIDE, FilesError, MAX_FILES_THUMB_SOURCE_BYTES,
    RgbColor, XdgPaths, encode_thumbnail_webp, is_image_extension, resize_rgb_simd,
    resolve_default_dir, resolve_trash_root, select_decoder, touch_entry_mtime, write_atomic,
};
use tokio::process::{Child, Command};

pub const FILES_WATCH_DEBOUNCE: Duration = Duration::from_millis(120);

#[must_use]
pub fn current_default_dir() -> PathBuf {
    let home = env::var("HOME").ok();
    resolve_default_dir(home.as_deref())
}

#[must_use]
pub fn current_trash_root() -> Option<PathBuf> {
    let data_home = env::var("XDG_DATA_HOME").ok();
    let home = env::var("HOME").ok();
    resolve_trash_root(data_home.as_deref(), home.as_deref())
}

#[must_use]
pub fn get_or_create_file_thumbnail(xdg: &XdgPaths, path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?;
    if !is_image_extension(ext) {
        return None;
    }
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FILES_THUMB_SOURCE_BYTES {
        return None;
    }
    let hash = ContentHash::from_file(path).ok()?;
    let target = xdg.cached_thumb_path(&hash);
    if target.is_file() {
        let _ = touch_entry_mtime(&target, SystemTime::now());
        return Some(target.display().to_string());
    }
    let bytes = fs::read(path).ok()?;
    let decoder = select_decoder(&bytes).ok()?;
    let backdrop = RgbColor::new(20, 22, 28);
    let decoded = decoder.decode_rgb(&bytes, backdrop).ok()?;
    let thumb_dims = decoded.dimensions().fit_within(FILES_THUMB_MAX_SIDE).ok()?;
    let thumb_rgb = resize_rgb_simd(&decoded, thumb_dims).ok()?;
    let webp = encode_thumbnail_webp(&thumb_rgb).ok()?;
    write_atomic(&target, &webp).ok()?;
    let _ = Blake3LruCache::new(xdg).enforce_quota(Some(&target));
    Some(target.display().to_string())
}

pub fn spawn_reaped_detached(
    mut cmd: std::process::Command,
    err_path: &str,
) -> Result<(), FilesError> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| FilesError::Io {
            path: err_path.to_owned(),
            source,
        })?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn spawn_gio_monitor(dir: &Path) -> std::io::Result<Child> {
    Command::new("gio")
        .args(["monitor", "-d", "--"])
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
}

pub fn open_file_external(path: &Path) -> Result<(), FilesError> {
    if !path.exists() {
        return Err(FilesError::NotFound(path.display().to_string()));
    }
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(path);
    spawn_reaped_detached(cmd, &path.display().to_string())
}
