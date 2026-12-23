use std::cmp::Ordering;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aether_protocol::{
    FileDirectorySnapshot, FileEntry, FileEntryKind, FileSortField, IpcEvent, IpcEventPayload,
    MAX_IPC_FRAME_BYTES, QuickLookKind, QuickLookPayload, TrashEntry, encode_ndjson,
};

use crate::storage::write_atomic_with_mode;

pub const MAX_FILES_DIR_ENTRIES: usize = 250;
pub const MAX_TRASH_ENTRIES: usize = 120;
pub const MAX_QUICKLOOK_TEXT_BYTES: usize = 16 * 1024;
pub const MAX_FILES_THUMB_SOURCE_BYTES: u64 = 16 * 1024 * 1024;
pub const FILES_THUMB_CACHE_QUOTA_BYTES: u64 = 128 * 1024 * 1024;
pub const FILES_THUMB_MAX_SIDE: u32 = 160;
pub const SAFE_FILES_IPC_BYTES: usize = MAX_IPC_FRAME_BYTES - 4096;

#[derive(Debug, Clone, Default)]
pub struct ListDirOptions {
    pub show_hidden: bool,
    pub sort_by: FileSortField,
    pub descending: bool,
    pub filter_query: Option<String>,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum FilesError {
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("invalid entry name: {0}")]
    InvalidName(String),
    #[error("entry not found: {0}")]
    NotFound(String),
    #[error("entry already exists: {0}")]
    AlreadyExists(String),
    #[error("trash unavailable")]
    TrashUnavailable,
    #[error("io error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

fn io_err(path: &Path, source: std::io::Error) -> FilesError {
    FilesError::Io {
        path: path.display().to_string(),
        source,
    }
}

pub fn validate_single_entry_name(name: &str) -> Result<&str, FilesError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.chars().any(char::is_control)
    {
        return Err(FilesError::InvalidName(name.to_owned()));
    }
    Ok(trimmed)
}

pub fn validate_fs_path(raw: &str) -> Result<PathBuf, FilesError> {
    if raw.is_empty() || raw.chars().any(char::is_control) {
        return Err(FilesError::InvalidPath(raw.to_owned()));
    }
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err(FilesError::InvalidPath(raw.to_owned()));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(FilesError::InvalidPath(raw.to_owned()));
        }
    }
    Ok(path)
}

#[must_use]
pub fn resolve_trash_root(data_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    if let Some(raw) = data_home
        && !raw.is_empty()
    {
        return Some(PathBuf::from(raw).join("Trash"));
    }
    if let Some(raw) = home
        && !raw.is_empty()
    {
        return Some(
            PathBuf::from(raw)
                .join(".local")
                .join("share")
                .join("Trash"),
        );
    }
    None
}

#[must_use]
pub fn resolve_default_dir(home: Option<&str>) -> PathBuf {
    home.filter(|raw| !raw.is_empty())
        .map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

#[must_use]
pub fn is_image_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif"
    )
}

#[must_use]
pub fn is_relevant_gio_monitor_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("created")
        || lower.contains("deleted")
        || lower.contains("renamed")
        || lower.contains("moved")
        || lower.contains("changes done")
        || lower.contains("attribute changed")
}

#[must_use]
pub fn percent_encode_trash_path(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        let safe = byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~');
        if safe {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(hex_upper(byte >> 4));
            out.push(hex_upper(byte & 0x0f));
        }
    }
    out
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => char::from(b'0' + nibble),
        10..=15 => char::from(b'A' + (nibble - 10)),
        _ => '0',
    }
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[must_use]
pub fn percent_decode_trash_path(encoded: &str) -> Option<String> {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[idx + 1])?;
            let lo = hex_val(bytes[idx + 2])?;
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[must_use]
pub fn format_unix_iso8601_utc(unix_secs: u64) -> String {
    let days = i64::try_from(unix_secs / 86_400).unwrap_or(0);
    let secs_of_day = unix_secs % 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}")
}

#[must_use]
pub fn format_trashinfo(original_path: &Path, deletion_date_iso: &str) -> String {
    let encoded = percent_encode_trash_path(&original_path.to_string_lossy());
    format!("[Trash Info]\nPath={encoded}\nDeletionDate={deletion_date_iso}\n")
}

#[must_use]
pub fn parse_trashinfo(content: &str) -> Option<(PathBuf, String)> {
    let mut in_section = false;
    let mut path_raw: Option<String> = None;
    let mut deleted_at = String::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "[Trash Info]" {
            in_section = true;
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("Path=") {
            path_raw = percent_decode_trash_path(rest);
        } else if let Some(rest) = trimmed.strip_prefix("DeletionDate=") {
            deleted_at = rest.to_owned();
        }
    }
    let decoded = path_raw?;
    let path = validate_fs_path(&decoded).ok()?;
    Some((path, deleted_at))
}

fn entry_kind_from_meta(meta: &fs::Metadata) -> FileEntryKind {
    let ft = meta.file_type();
    if ft.is_symlink() {
        FileEntryKind::Symlink
    } else if ft.is_dir() {
        FileEntryKind::Directory
    } else if ft.is_file() {
        FileEntryKind::File
    } else {
        FileEntryKind::Other
    }
}

fn modified_unix_from_meta(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|ts| ts.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn permissions_octal_from_meta(meta: &fs::Metadata) -> String {
    format!("{:o}", meta.permissions().mode() & 0o7777)
}

pub fn list_directory(
    dir: &Path,
    options: &ListDirOptions,
    trash_count: u32,
    mut thumb_lookup: impl FnMut(&Path, &str) -> Option<String>,
) -> Result<FileDirectorySnapshot, FilesError> {
    if !dir.exists() {
        return Err(FilesError::NotFound(dir.display().to_string()));
    }
    if !dir.is_dir() {
        return Err(FilesError::InvalidPath(dir.display().to_string()));
    }
    let read_dir = fs::read_dir(dir).map_err(|source| io_err(dir, source))?;
    let mut entries = Vec::new();

    for item in read_dir.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let is_hidden = name.starts_with('.');
        if is_hidden && !options.show_hidden {
            continue;
        }
        let path = item.path();
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let kind = entry_kind_from_meta(&meta);
        let ext = if kind == FileEntryKind::File {
            path.extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default()
        } else {
            String::new()
        };
        entries.push(FileEntry {
            name,
            path: path.display().to_string(),
            kind,
            size_bytes: if kind == FileEntryKind::Directory {
                0
            } else {
                meta.len()
            },
            modified_unix: modified_unix_from_meta(&meta),
            permissions_octal: permissions_octal_from_meta(&meta),
            is_hidden,
            ext,
            thumbnail_path: None,
        });
    }

    sort_file_entries(&mut entries, options);
    let (mut page, total_entries, mut has_more) = crate::files_ops::apply_filter_and_paginate(
        entries,
        options.filter_query.as_deref(),
        options.offset,
        options.limit,
    );
    for entry in &mut page {
        if entry.kind == FileEntryKind::File && is_image_extension(&entry.ext) {
            entry.thumbnail_path = thumb_lookup(Path::new(&entry.path), &entry.ext);
        }
    }

    let parent_path = dir
        .parent()
        .filter(|p| *p != dir)
        .map(|p| p.display().to_string());

    let mut snapshot = FileDirectorySnapshot {
        current_path: dir.display().to_string(),
        parent_path,
        entries: page,
        total_entries,
        offset: u32::try_from(options.offset).unwrap_or(u32::MAX),
        has_more,
        truncated: false,
        trash_count,
        error: None,
    };
    let mut truncated = false;
    if truncate_files_snapshot_for_ipc(&mut snapshot) {
        truncated = true;
        has_more = true;
    }
    snapshot.truncated = truncated;
    snapshot.has_more = has_more;
    Ok(snapshot)
}

fn sort_file_entries(entries: &mut [FileEntry], options: &ListDirOptions) {
    entries.sort_by(|a, b| {
        let a_dir = a.kind == FileEntryKind::Directory;
        let b_dir = b.kind == FileEntryKind::Directory;
        if a_dir != b_dir {
            return b_dir.cmp(&a_dir);
        }
        let ord = match options.sort_by {
            FileSortField::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            FileSortField::Size => a.size_bytes.cmp(&b.size_bytes),
            FileSortField::Modified => a.modified_unix.cmp(&b.modified_unix),
        };
        let ordered = if options.descending {
            ord.reverse()
        } else {
            ord
        };
        if ordered == Ordering::Equal {
            a.name.cmp(&b.name)
        } else {
            ordered
        }
    });
}

pub fn truncate_files_snapshot_for_ipc(snapshot: &mut FileDirectorySnapshot) -> bool {
    let mut dropped = false;
    while !snapshot.entries.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::FilesDirectoryUpdated {
                snapshot: snapshot.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|frame| frame.len() <= SAFE_FILES_IPC_BYTES) {
            break;
        }
        let _ = snapshot.entries.pop();
        dropped = true;
    }
    if dropped {
        snapshot.truncated = true;
    }
    dropped
}

pub fn truncate_trash_entries_for_ipc(entries: &mut Vec<TrashEntry>) {
    entries.truncate(MAX_TRASH_ENTRIES);
    while !entries.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::FilesTrashUpdated {
                entries: entries.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|frame| frame.len() <= SAFE_FILES_IPC_BYTES) {
            break;
        }
        let _ = entries.pop();
    }
}

pub fn create_directory(parent: &Path, raw_name: &str) -> Result<PathBuf, FilesError> {
    let name = validate_single_entry_name(raw_name)?;
    if !parent.is_dir() {
        return Err(FilesError::NotFound(parent.display().to_string()));
    }
    let target = parent.join(name);
    if target.exists() {
        return Err(FilesError::AlreadyExists(target.display().to_string()));
    }
    fs::create_dir(&target).map_err(|source| io_err(&target, source))?;
    Ok(target)
}

#[must_use]
pub fn default_new_file_name(parent: &Path) -> String {
    let base = "new file.txt";
    if fs::symlink_metadata(parent.join(base)).is_err() {
        return base.to_owned();
    }
    for n in 2..=9999u32 {
        let candidate = format!("new file ({n}).txt");
        if fs::symlink_metadata(parent.join(&candidate)).is_err() {
            return candidate;
        }
    }
    format!("new file ({}).txt", current_unix_secs())
}

pub fn create_empty_file(parent: &Path, raw_name: &str) -> Result<PathBuf, FilesError> {
    let name = validate_single_entry_name(raw_name)?;
    if !parent.is_dir() {
        return Err(FilesError::NotFound(parent.display().to_string()));
    }
    let target = parent.join(name);
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
    {
        Ok(_) => Ok(target),
        Err(source) if source.kind() == std::io::ErrorKind::AlreadyExists => {
            Err(FilesError::AlreadyExists(target.display().to_string()))
        }
        Err(source) => Err(io_err(&target, source)),
    }
}

#[must_use]
pub fn mime_for_path_extension(path: &Path) -> Option<&'static str> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match file_name.as_str() {
        "makefile" | "gnumakefile" => return Some("text/x-makefile"),
        "dockerfile" => return Some("text/x-dockerfile"),
        "cmakelists.txt" => return Some("text/x-cmake"),
        ".env" => return Some("text/plain"),
        _ => {}
    }
    if file_name.starts_with(".env.") {
        return Some("text/plain");
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)?;
    match ext.as_str() {
        "txt" | "log" | "csv" | "tsv" | "ini" | "cfg" | "conf" | "env" => Some("text/plain"),
        "md" | "markdown" | "mdx" => Some("text/markdown"),
        "cpp" | "cc" | "cxx" => Some("text/x-c++src"),
        "hpp" | "hh" | "hxx" => Some("text/x-c++hdr"),
        "c" => Some("text/x-csrc"),
        "h" => Some("text/x-chdr"),
        "tex" | "sty" | "cls" => Some("text/x-tex"),
        "bib" => Some("text/x-bibtex"),
        "typ" => Some("text/plain"),
        "rs" => Some("text/rust"),
        "py" => Some("text/x-python"),
        "js" | "mjs" | "cjs" => Some("text/javascript"),
        "ts" | "tsx" => Some("text/typescript"),
        "qml" => Some("text/x-qml"),
        "json" => Some("application/json"),
        "toml" => Some("application/toml"),
        "yaml" | "yml" => Some("application/yaml"),
        "sh" | "bash" | "zsh" | "fish" => Some("text/x-shellscript"),
        "css" | "scss" | "sass" | "less" => Some("text/css"),
        "html" | "htm" => Some("text/html"),
        "xml" => Some("application/xml"),
        "svg" => Some("image/svg+xml"),
        "sql" => Some("application/sql"),
        "lua" => Some("text/x-lua"),
        "zig" | "nix" | "go" | "rb" | "php" | "kt" | "kts" | "cmake" => Some("text/plain"),
        "java" => Some("text/x-java"),
        _ => None,
    }
}

pub fn rename_entry(path: &Path, raw_new_name: &str) -> Result<PathBuf, FilesError> {
    let new_name = validate_single_entry_name(raw_new_name)?;
    if fs::symlink_metadata(path).is_err() {
        return Err(FilesError::NotFound(path.display().to_string()));
    }
    let parent = path
        .parent()
        .ok_or_else(|| FilesError::InvalidPath(path.display().to_string()))?;
    let target = parent.join(new_name);
    if target.exists() {
        return Err(FilesError::AlreadyExists(target.display().to_string()));
    }
    fs::rename(path, &target).map_err(|source| io_err(&target, source))?;
    Ok(target)
}

fn ensure_trash_dirs(trash_root: &Path) -> Result<(PathBuf, PathBuf), FilesError> {
    let files_dir = trash_root.join("files");
    let info_dir = trash_root.join("info");
    fs::create_dir_all(&files_dir).map_err(|source| io_err(&files_dir, source))?;
    fs::create_dir_all(&info_dir).map_err(|source| io_err(&info_dir, source))?;
    Ok((files_dir, info_dir))
}

fn unique_trash_id(files_dir: &Path, info_dir: &Path, base_name: &str) -> String {
    let mut candidate = base_name.to_owned();
    let mut counter: u32 = 1;
    while files_dir.join(&candidate).exists()
        || info_dir.join(format!("{candidate}.trashinfo")).exists()
    {
        candidate = format!("{base_name}.{counter}");
        counter = counter.saturating_add(1);
    }
    candidate
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        let ft = entry.file_type()?;
        if ft.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn move_across_fs(src: &Path, dst: &Path) -> Result<(), FilesError> {
    let meta = fs::symlink_metadata(src).map_err(|source| io_err(src, source))?;
    if meta.is_dir() {
        copy_dir_recursive(src, dst).map_err(|source| io_err(dst, source))?;
        fs::remove_dir_all(src).map_err(|source| io_err(src, source))?;
    } else {
        fs::copy(src, dst).map_err(|source| io_err(dst, source))?;
        fs::remove_file(src).map_err(|source| io_err(src, source))?;
    }
    Ok(())
}

pub fn move_to_trash(
    target: &Path,
    trash_root: &Path,
    now_unix: u64,
) -> Result<String, FilesError> {
    if fs::symlink_metadata(target).is_err() {
        return Err(FilesError::NotFound(target.display().to_string()));
    }
    let base_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| FilesError::InvalidPath(target.display().to_string()))?;
    let (files_dir, info_dir) = ensure_trash_dirs(trash_root)?;
    let trash_id = unique_trash_id(&files_dir, &info_dir, base_name);
    let info_path = info_dir.join(format!("{trash_id}.trashinfo"));
    let dest_path = files_dir.join(&trash_id);
    let iso = format_unix_iso8601_utc(now_unix);
    let info_content = format_trashinfo(target, &iso);
    write_atomic_with_mode(&info_path, info_content.as_bytes(), 0o600)
        .map_err(|err| FilesError::InvalidPath(err.to_string()))?;

    if let Err(_rename_err) = fs::rename(target, &dest_path)
        && let Err(copy_err) = move_across_fs(target, &dest_path)
    {
        let _ = fs::remove_file(&info_path);
        return Err(copy_err);
    }
    Ok(trash_id)
}

#[must_use]
pub fn count_trash_entries(trash_root: &Path) -> u32 {
    let info_dir = trash_root.join("info");
    let Ok(read_dir) = fs::read_dir(&info_dir) else {
        return 0;
    };
    let count = read_dir
        .flatten()
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e == "trashinfo")
        })
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[must_use]
pub fn list_trash_entries(trash_root: &Path) -> Vec<TrashEntry> {
    let info_dir = trash_root.join("info");
    let files_dir = trash_root.join("files");
    let Ok(read_dir) = fs::read_dir(&info_dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let info_path = item.path();
        if info_path.extension().and_then(|e| e.to_str()) != Some("trashinfo") {
            continue;
        }
        let Some(trash_id) = info_path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(ToOwned::to_owned)
        else {
            continue;
        };
        let Ok(raw_info) = fs::read_to_string(&info_path) else {
            continue;
        };
        let Some((original_path, deleted_at)) = parse_trashinfo(&raw_info) else {
            continue;
        };
        let stored_path = files_dir.join(&trash_id);
        let (kind, size_bytes) =
            fs::symlink_metadata(&stored_path).map_or((FileEntryKind::Other, 0), |meta| {
                let kind = entry_kind_from_meta(&meta);
                let size = if kind == FileEntryKind::Directory {
                    0
                } else {
                    meta.len()
                };
                (kind, size)
            });
        let file_name = original_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&trash_id)
            .to_owned();
        entries.push(TrashEntry {
            trash_id,
            original_path: original_path.display().to_string(),
            file_name,
            deleted_at,
            size_bytes,
            kind,
        });
    }
    entries.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
    truncate_trash_entries_for_ipc(&mut entries);
    entries
}

pub fn restore_trash_entry(trash_id: &str, trash_root: &Path) -> Result<PathBuf, FilesError> {
    let valid_id = validate_single_entry_name(trash_id)?;
    let info_path = trash_root
        .join("info")
        .join(format!("{valid_id}.trashinfo"));
    let stored_path = trash_root.join("files").join(valid_id);
    if !info_path.exists() || fs::symlink_metadata(&stored_path).is_err() {
        return Err(FilesError::NotFound(valid_id.to_owned()));
    }
    let raw_info = fs::read_to_string(&info_path).map_err(|source| io_err(&info_path, source))?;
    let (original_path, _deleted_at) =
        parse_trashinfo(&raw_info).ok_or_else(|| FilesError::InvalidPath(valid_id.to_owned()))?;
    if original_path.exists() {
        return Err(FilesError::AlreadyExists(
            original_path.display().to_string(),
        ));
    }
    if let Some(parent) = original_path.parent() {
        fs::create_dir_all(parent).map_err(|source| io_err(parent, source))?;
    }
    if let Err(_rename_err) = fs::rename(&stored_path, &original_path) {
        move_across_fs(&stored_path, &original_path)?;
    }
    let _ = fs::remove_file(&info_path);
    Ok(original_path)
}

fn remove_path_any(path: &Path) -> Result<(), FilesError> {
    let meta = fs::symlink_metadata(path).map_err(|source| io_err(path, source))?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path).map_err(|source| io_err(path, source))
    } else {
        fs::remove_file(path).map_err(|source| io_err(path, source))
    }
}

pub fn delete_trash_entry(trash_id: &str, trash_root: &Path) -> Result<(), FilesError> {
    let valid_id = validate_single_entry_name(trash_id)?;
    let info_path = trash_root
        .join("info")
        .join(format!("{valid_id}.trashinfo"));
    let stored_path = trash_root.join("files").join(valid_id);
    if !info_path.exists() && fs::symlink_metadata(&stored_path).is_err() {
        return Err(FilesError::NotFound(valid_id.to_owned()));
    }
    if fs::symlink_metadata(&stored_path).is_ok() {
        remove_path_any(&stored_path)?;
    }
    if info_path.exists() {
        fs::remove_file(&info_path).map_err(|source| io_err(&info_path, source))?;
    }
    Ok(())
}

pub fn empty_trash(trash_root: &Path) -> Result<u32, FilesError> {
    let mut removed: u32 = 0;
    for sub in ["files", "info"] {
        let dir = trash_root.join(sub);
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        for item in read_dir.flatten() {
            if remove_path_any(&item.path()).is_ok() && sub == "info" {
                removed = removed.saturating_add(1);
            }
        }
    }
    Ok(removed)
}

fn quicklook_stub(
    path: &Path,
    name: String,
    meta: &fs::Metadata,
    kind: QuickLookKind,
    mime_hint: String,
    thumbnail_path: Option<String>,
) -> QuickLookPayload {
    QuickLookPayload {
        path: path.display().to_string(),
        name,
        kind,
        size_bytes: if kind == QuickLookKind::Directory {
            0
        } else {
            meta.len()
        },
        modified_unix: modified_unix_from_meta(meta),
        permissions_octal: permissions_octal_from_meta(meta),
        mime_hint,
        text_preview: None,
        thumbnail_path,
        truncated: false,
        language: None,
        media_meta: None,
    }
}

pub fn build_quicklook_payload(
    path: &Path,
    thumbnail_path: Option<String>,
) -> Result<QuickLookPayload, FilesError> {
    let meta = fs::symlink_metadata(path).map_err(|source| io_err(path, source))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_owned();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if meta.is_dir() {
        return Ok(quicklook_stub(
            path,
            name,
            &meta,
            QuickLookKind::Directory,
            "inode/directory".to_owned(),
            None,
        ));
    }
    if is_image_extension(&ext) {
        return Ok(quicklook_stub(
            path,
            name,
            &meta,
            QuickLookKind::Image,
            format!("image/{ext}"),
            thumbnail_path,
        ));
    }
    if crate::files_phase3::is_video_extension(&ext) {
        return Ok(quicklook_stub(
            path,
            name,
            &meta,
            QuickLookKind::Video,
            format!("video/{ext}"),
            thumbnail_path,
        ));
    }
    if crate::files_phase3::is_audio_extension(&ext) {
        return Ok(quicklook_stub(
            path,
            name,
            &meta,
            QuickLookKind::Audio,
            format!("audio/{ext}"),
            None,
        ));
    }

    let file = File::open(path).map_err(|source| io_err(path, source))?;
    let mut buf =
        Vec::with_capacity(MAX_QUICKLOOK_TEXT_BYTES.min(usize::try_from(meta.len()).unwrap_or(0)));
    let _ = file
        .take(u64::try_from(MAX_QUICKLOOK_TEXT_BYTES).unwrap_or(16_384))
        .read_to_end(&mut buf)
        .map_err(|source| io_err(path, source))?;
    if buf.contains(&0) {
        let mime = if ext.is_empty() {
            "application/octet-stream".to_owned()
        } else {
            format!("application/{ext}")
        };
        return Ok(quicklook_stub(
            path,
            name,
            &meta,
            QuickLookKind::Binary,
            mime,
            None,
        ));
    }
    let truncated = meta.len() > u64::try_from(buf.len()).unwrap_or(0);
    let kind = crate::files_phase3::classify_quicklook_kind(path, false, false);
    let mime = mime_for_path_extension(path).map_or_else(
        || {
            if ext.is_empty() {
                "text/plain".to_owned()
            } else {
                format!("text/{ext}")
            }
        },
        str::to_owned,
    );
    let mut payload = quicklook_stub(path, name, &meta, kind, mime, None);
    payload.text_preview = Some(String::from_utf8_lossy(&buf).into_owned());
    payload.truncated = truncated;
    payload.language = crate::files_phase3::detect_quicklook_language(path).map(str::to_owned);
    Ok(payload)
}

#[must_use]
pub fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn validates_single_entry_names_against_traversal() {
        assert!(validate_single_entry_name("notes.md").is_ok());
        assert!(validate_single_entry_name("").is_err());
        assert!(validate_single_entry_name(".").is_err());
        assert!(validate_single_entry_name("..").is_err());
        assert!(validate_single_entry_name("a/b").is_err());
        assert!(validate_single_entry_name("bad\0name").is_err());
    }

    #[test]
    fn trashinfo_roundtrip_and_iso_utc_format() {
        let iso = format_unix_iso8601_utc(1_700_000_000);
        assert_eq!(iso, "2023-11-14T22:13:20");
        let orig = PathBuf::from("/home/user/Mis Fotos/hola mundo.png");
        let info = format_trashinfo(&orig, &iso);
        let parsed = parse_trashinfo(&info);
        assert_eq!(parsed, Some((orig, iso)));
    }

    #[test]
    fn trash_move_collision_list_restore_and_empty() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let work = dir.path().join("work");
        let trash = dir.path().join("Trash");
        fs::create_dir_all(&work)?;
        let f1 = work.join("demo.txt");
        fs::write(&f1, b"first")?;
        let id1 = move_to_trash(&f1, &trash, 1_700_000_000)?;
        assert_eq!(id1, "demo.txt");
        assert!(!f1.exists());

        fs::write(&f1, b"second")?;
        let id2 = move_to_trash(&f1, &trash, 1_700_000_010)?;
        assert_eq!(id2, "demo.txt.1");
        assert_eq!(count_trash_entries(&trash), 2);

        let listed = list_trash_entries(&trash);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].trash_id, "demo.txt.1");

        let restored = restore_trash_entry(&id1, &trash)?;
        assert_eq!(restored, f1);
        assert_eq!(fs::read(&f1)?, b"first");
        assert_eq!(count_trash_entries(&trash), 1);

        let emptied = empty_trash(&trash)?;
        assert_eq!(emptied, 1);
        assert_eq!(count_trash_entries(&trash), 0);
        Ok(())
    }

    #[test]
    fn directory_listing_sorts_dirs_first_and_respects_hidden()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        fs::write(dir.path().join("b.txt"), b"bb")?;
        fs::write(dir.path().join("a.txt"), b"a")?;
        fs::write(dir.path().join(".hidden"), b"h")?;
        fs::create_dir(dir.path().join("zdir"))?;

        let snap = list_directory(
            dir.path(),
            &ListDirOptions {
                show_hidden: false,
                sort_by: FileSortField::Name,
                descending: false,
                ..ListDirOptions::default()
            },
            0,
            |_, _| None,
        )?;
        let names: Vec<&str> = snap.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["zdir", "a.txt", "b.txt"]);

        let with_hidden = list_directory(
            dir.path(),
            &ListDirOptions {
                show_hidden: true,
                sort_by: FileSortField::Size,
                descending: true,
                ..ListDirOptions::default()
            },
            0,
            |_, _| None,
        )?;
        assert_eq!(with_hidden.entries.len(), 4);
        assert_eq!(with_hidden.entries[0].name, "zdir");
        assert_eq!(with_hidden.entries[1].name, "b.txt");
        Ok(())
    }

    #[test]
    fn quicklook_distinguishes_text_and_binary() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let code = dir.path().join("hello.rs");
        fs::write(&code, b"fn main() {}\n")?;
        let ql_code = build_quicklook_payload(&code, None)?;
        assert_eq!(ql_code.kind, QuickLookKind::Code);
        assert_eq!(ql_code.language.as_deref(), Some("rust"));
        assert_eq!(ql_code.text_preview.as_deref(), Some("fn main() {}\n"));

        let txt = dir.path().join("notes.txt");
        fs::write(&txt, b"hello\n")?;
        let ql_txt = build_quicklook_payload(&txt, None)?;
        assert_eq!(ql_txt.kind, QuickLookKind::Text);

        let bin = dir.path().join("blob.bin");
        fs::write(&bin, [0u8, 1, 2, 3])?;
        let ql_bin = build_quicklook_payload(&bin, None)?;
        assert_eq!(ql_bin.kind, QuickLookKind::Binary);
        assert!(ql_bin.text_preview.is_none());
        Ok(())
    }

    #[test]
    fn gio_monitor_filter_matches_relevant_events() {
        assert!(is_relevant_gio_monitor_line("/tmp/a: /tmp/a/x: created"));
        assert!(is_relevant_gio_monitor_line("/tmp/a: /tmp/a/x: deleted"));
        assert!(!is_relevant_gio_monitor_line("monitoring /tmp/a"));
    }

    #[test]
    fn default_new_file_name_disambiguates_collisions() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        assert_eq!(default_new_file_name(dir.path()), "new file.txt");
        let first = create_empty_file(dir.path(), "new file.txt")?;
        assert!(first.is_file());
        assert_eq!(default_new_file_name(dir.path()), "new file (2).txt");
        let second = create_empty_file(dir.path(), "new file (2).txt")?;
        assert!(second.is_file());
        assert_eq!(default_new_file_name(dir.path()), "new file (3).txt");
        Ok(())
    }

    #[test]
    fn create_empty_file_preserves_extensions_and_rejects_collisions()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let cpp = create_empty_file(dir.path(), "main.cpp")?;
        assert_eq!(cpp.file_name().and_then(|n| n.to_str()), Some("main.cpp"));
        let tex = create_empty_file(dir.path(), "paper.tex")?;
        assert_eq!(tex.file_name().and_then(|n| n.to_str()), Some("paper.tex"));
        let env_file = create_empty_file(dir.path(), ".env")?;
        assert_eq!(env_file.file_name().and_then(|n| n.to_str()), Some(".env"));
        assert!(matches!(
            create_empty_file(dir.path(), "main.cpp"),
            Err(FilesError::AlreadyExists(_))
        ));
        assert!(matches!(
            create_empty_file(dir.path(), "../escape.cpp"),
            Err(FilesError::InvalidName(_))
        ));
        assert!(matches!(
            create_empty_file(dir.path(), "sub/file.tex"),
            Err(FilesError::InvalidName(_))
        ));
        let ql_cpp = build_quicklook_payload(&cpp, None)?;
        assert_eq!(ql_cpp.kind, QuickLookKind::Code);
        assert_eq!(ql_cpp.language.as_deref(), Some("cpp"));
        assert_eq!(ql_cpp.mime_hint, "text/x-c++src");

        let ql_tex = build_quicklook_payload(&tex, None)?;
        assert_eq!(ql_tex.kind, QuickLookKind::Code);
        assert_eq!(ql_tex.language.as_deref(), Some("latex"));
        assert_eq!(ql_tex.mime_hint, "text/x-tex");
        Ok(())
    }

    #[test]
    fn rename_extension_adapts_quicklook_format_and_mime() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempdir()?;
        let created = create_empty_file(dir.path(), "new file.txt")?;
        let ql_txt = build_quicklook_payload(&created, None)?;
        assert_eq!(ql_txt.kind, QuickLookKind::Text);
        assert_eq!(ql_txt.mime_hint, "text/plain");

        let as_cpp = rename_entry(&created, "main.cpp")?;
        let ql_cpp = build_quicklook_payload(&as_cpp, None)?;
        assert_eq!(ql_cpp.kind, QuickLookKind::Code);
        assert_eq!(ql_cpp.language.as_deref(), Some("cpp"));
        assert_eq!(ql_cpp.mime_hint, "text/x-c++src");

        let as_tex = rename_entry(&as_cpp, "thesis.tex")?;
        let ql_tex = build_quicklook_payload(&as_tex, None)?;
        assert_eq!(ql_tex.kind, QuickLookKind::Code);
        assert_eq!(ql_tex.language.as_deref(), Some("latex"));
        assert_eq!(ql_tex.mime_hint, "text/x-tex");

        let as_md = rename_entry(&as_tex, "README.md")?;
        let ql_md = build_quicklook_payload(&as_md, None)?;
        assert_eq!(ql_md.kind, QuickLookKind::Markdown);
        assert_eq!(ql_md.mime_hint, "text/markdown");
        Ok(())
    }

    #[test]
    fn create_file_undo_stack_and_equivalent_command_work() {
        let mut stack = crate::FileUndoStack::new();
        let target = PathBuf::from("/tmp/my docs/paper.tex");
        stack.record(crate::FileUndoAction::CreateFile {
            path: target.clone(),
        });
        assert!(stack.state().can_undo);
        assert_eq!(stack.state().undo_label.as_deref(), Some("touch paper.tex"));
        let cmd =
            crate::format_equivalent_command(&crate::FileEquivalentOp::CreateFile { path: target });
        assert_eq!(cmd, "touch -- '/tmp/my docs/paper.tex'");
    }
}
