use std::cmp::Ordering;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::time::{SystemTime, UNIX_EPOCH};

use aether_protocol::{
    FileBatchConflictPolicy, FileBatchFailure, FileBatchOperation, FileBatchReport, FileCopyMode,
    FileDirectorySnapshot, FileEntry, FileEntryKind, FileSortField, IpcEvent, IpcEventPayload,
    MAX_IPC_FRAME_BYTES, QuickLookKind, QuickLookPayload, TrashEntry, encode_ndjson,
};

use crate::files_ops::{delete_permanent_path, format_file_uri, next_collision_safe_path};
use crate::files_phase2::FileUndoAction;
use crate::storage::write_atomic_with_mode;

pub const MAX_FILES_DIR_ENTRIES: usize = 250;
pub const MAX_TRASH_ENTRIES: usize = 120;
pub const MAX_QUICKLOOK_TEXT_BYTES: usize = 16 * 1024;
pub const MAX_FILES_THUMB_SOURCE_BYTES: u64 = 16 * 1024 * 1024;
pub const FILES_THUMB_CACHE_QUOTA_BYTES: u64 = 128 * 1024 * 1024;
pub const FILES_THUMB_MAX_SIDE: u32 = 160;
pub const SAFE_FILES_IPC_BYTES: usize = MAX_IPC_FRAME_BYTES - 4096;

#[derive(Debug, Clone)]
pub struct ListDirOptions {
    pub show_hidden: bool,
    pub sort_by: FileSortField,
    pub descending: bool,
    pub dirs_first: bool,
    pub filter_query: Option<String>,
    pub offset: usize,
    pub limit: usize,
}

impl Default for ListDirOptions {
    fn default() -> Self {
        Self {
            show_hidden: false,
            sort_by: FileSortField::Name,
            descending: false,
            dirs_first: true,
            filter_query: None,
            offset: 0,
            limit: 0,
        }
    }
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
        volume_total_bytes: None,
        volume_avail_bytes: None,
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

#[must_use]
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < ab.len() && j < bb.len() {
        let ac = ab[i];
        let bc = bb[j];
        if ac.is_ascii_digit() && bc.is_ascii_digit() {
            let a_start = i;
            let b_start = j;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let a_digits = &ab[a_start..i];
            let b_digits = &bb[b_start..j];
            let a_nz = a_digits
                .iter()
                .position(|&c| c != b'0')
                .unwrap_or(a_digits.len());
            let b_nz = b_digits
                .iter()
                .position(|&c| c != b'0')
                .unwrap_or(b_digits.len());
            let a_sig = &a_digits[a_nz..];
            let b_sig = &b_digits[b_nz..];
            let len_ord = a_sig.len().cmp(&b_sig.len());
            if len_ord != Ordering::Equal {
                return len_ord;
            }
            let dig_ord = a_sig.cmp(b_sig);
            if dig_ord != Ordering::Equal {
                return dig_ord;
            }
            let zero_ord = a_digits.len().cmp(&b_digits.len());
            if zero_ord != Ordering::Equal {
                return zero_ord;
            }
        } else {
            let al = ac.to_ascii_lowercase();
            let bl = bc.to_ascii_lowercase();
            if al != bl {
                return al.cmp(&bl);
            }
            i += 1;
            j += 1;
        }
    }
    ab.len().cmp(&bb.len()).then_with(|| a.cmp(b))
}

fn sort_file_entries(entries: &mut [FileEntry], options: &ListDirOptions) {
    entries.sort_by(|a, b| {
        if options.dirs_first {
            let a_dir = a.kind == FileEntryKind::Directory;
            let b_dir = b.kind == FileEntryKind::Directory;
            if a_dir != b_dir {
                return b_dir.cmp(&a_dir);
            }
        }
        let ord = match options.sort_by {
            FileSortField::Name => natural_cmp(&a.name, &b.name),
            FileSortField::Size => a.size_bytes.cmp(&b.size_bytes),
            FileSortField::Modified => a.modified_unix.cmp(&b.modified_unix),
            FileSortField::Type => a
                .ext
                .cmp(&b.ext)
                .then_with(|| natural_cmp(&a.name, &b.name)),
        };
        let ordered = if options.descending {
            ord.reverse()
        } else {
            ord
        };
        if ordered == Ordering::Equal {
            natural_cmp(&a.name, &b.name).then_with(|| a.name.cmp(&b.name))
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
                window_id: Some(u64::MAX),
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

pub fn is_symlink_unsupported_err(err: &std::io::Error) -> bool {
    matches!(err.raw_os_error(), Some(1 | 22 | 38 | 95))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let child_src = entry.path();
        let target = dst.join(entry.file_name());
        let ft = fs::symlink_metadata(&child_src)?.file_type();
        if ft.is_symlink() {
            let link_target = fs::read_link(&child_src)?;
            if let Err(err) = std::os::unix::fs::symlink(&link_target, &target)
                && !is_symlink_unsupported_err(&err)
            {
                return Err(err);
            }
        } else if ft.is_dir() {
            copy_dir_recursive(&child_src, &target)?;
        } else {
            fs::copy(&child_src, &target)?;
        }
    }
    Ok(())
}

fn move_across_fs(src: &Path, dst: &Path) -> Result<(), FilesError> {
    let meta = fs::symlink_metadata(src).map_err(|source| io_err(src, source))?;
    if meta.file_type().is_symlink() {
        let link_target = fs::read_link(src).map_err(|source| io_err(src, source))?;
        std::os::unix::fs::symlink(&link_target, dst).map_err(|source| io_err(dst, source))?;
        fs::remove_file(src).map_err(|source| io_err(src, source))?;
    } else if meta.is_dir() {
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
    let home_dir = std::env::var_os("HOME").map(PathBuf::from);
    let mounts = crate::files_ops::read_system_mounts();
    if crate::files_ops::is_protected_delete_path_with_mounts(target, home_dir.as_deref(), &mounts)
    {
        return Err(FilesError::InvalidPath(format!(
            "protected path cannot be trashed: {}",
            target.display()
        )));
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
        let oversized = meta.len() > MAX_FILES_THUMB_SOURCE_BYTES;
        let mut payload = quicklook_stub(
            path,
            name,
            &meta,
            QuickLookKind::Image,
            format!("image/{ext}"),
            if oversized { None } else { thumbnail_path },
        );
        payload.truncated = oversized;
        return Ok(payload);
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
pub fn format_paths_for_clipboard(
    paths: &[PathBuf],
    mode: FileCopyMode,
    base_dir: Option<&Path>,
) -> String {
    let mut lines = Vec::with_capacity(paths.len());
    for path in paths {
        let text = match mode {
            FileCopyMode::Absolute => path.display().to_string(),
            FileCopyMode::Name => path
                .file_name()
                .and_then(|name| name.to_str())
                .map_or_else(|| path.display().to_string(), str::to_owned),
            FileCopyMode::Relative => base_dir
                .and_then(|base| path.strip_prefix(base).ok())
                .filter(|rel| !rel.as_os_str().is_empty())
                .map_or_else(
                    || path.display().to_string(),
                    |rel| rel.display().to_string(),
                ),
            FileCopyMode::Uri => format_file_uri(path),
        };
        lines.push(text);
    }
    lines.join("\n")
}

pub struct BatchOperationRequest<'a> {
    pub operation: FileBatchOperation,
    pub sources: &'a [PathBuf],
    pub dest_dir: Option<&'a Path>,
    pub policy: FileBatchConflictPolicy,
    pub apply_to_all: bool,
    pub trash_root: Option<&'a Path>,
    pub now_unix: u64,
    pub home_dir: Option<&'a Path>,
}

pub struct BatchOperationOutcome {
    pub report: FileBatchReport,
    pub undo_action: Option<FileUndoAction>,
    pub refresh_dirs: Vec<PathBuf>,
}

static BATCH_TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_sibling_path(parent: &Path, name: &str) -> PathBuf {
    let seq = BATCH_TEMP_SEQ.fetch_add(1, AtomicOrdering::Relaxed);
    parent.join(format!(
        ".aether-tmp-batch-{}-{seq}-{name}",
        std::process::id()
    ))
}

fn atomic_copy_entry(src: &Path, dst: &Path) -> Result<(), FilesError> {
    let meta = fs::symlink_metadata(src).map_err(|source| io_err(src, source))?;
    let parent = dst
        .parent()
        .ok_or_else(|| FilesError::InvalidPath(dst.display().to_string()))?;
    let name = dst
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| FilesError::InvalidPath(dst.display().to_string()))?;
    let temp = temp_sibling_path(parent, name);
    let result = if meta.is_dir() && !meta.file_type().is_symlink() {
        copy_dir_recursive(src, &temp).map_err(|source| io_err(&temp, source))
    } else {
        let mut reader = File::open(src).map_err(|source| io_err(src, source))?;
        let mut writer = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|source| io_err(&temp, source))?;
        std::io::copy(&mut reader, &mut writer)
            .and_then(|_| writer.sync_all())
            .map(|_| ())
            .map_err(|source| io_err(&temp, source))
    };
    if let Err(err) = result {
        let _ = remove_path_any(&temp);
        return Err(err);
    }
    if let Err(source) = fs::rename(&temp, dst) {
        let _ = remove_path_any(&temp);
        return Err(io_err(dst, source));
    }
    Ok(())
}

fn atomic_move_entry(src: &Path, dst: &Path) -> Result<(), FilesError> {
    let meta = fs::symlink_metadata(src).map_err(|source| io_err(src, source))?;
    if meta.is_dir() && !meta.file_type().is_symlink() && (dst == src || dst.starts_with(src)) {
        return Err(FilesError::InvalidPath(dst.display().to_string()));
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    atomic_copy_entry(src, dst)?;
    remove_path_any(src)
}

struct BatchConflictTracker {
    policy: FileBatchConflictPolicy,
    apply_to_all: bool,
    used_once: bool,
}

impl BatchConflictTracker {
    fn new(policy: FileBatchConflictPolicy, apply_to_all: bool) -> Self {
        Self {
            policy,
            apply_to_all,
            used_once: false,
        }
    }

    fn next_policy(&mut self) -> Option<FileBatchConflictPolicy> {
        if self.apply_to_all || !self.used_once {
            self.used_once = true;
            Some(self.policy)
        } else {
            None
        }
    }
}

enum TargetPlan {
    Use(PathBuf),
    Skip,
}

fn plan_batch_target(
    src: &Path,
    dest_dir: &Path,
    name: &str,
    is_dir: bool,
    moving: bool,
    tracker: &mut BatchConflictTracker,
) -> Result<TargetPlan, FilesError> {
    let direct = dest_dir.join(name);
    if fs::symlink_metadata(&direct).is_err() {
        return Ok(TargetPlan::Use(direct));
    }
    let Some(policy) = tracker.next_policy() else {
        return Err(FilesError::AlreadyExists(direct.display().to_string()));
    };
    match policy {
        FileBatchConflictPolicy::Skip => Ok(TargetPlan::Skip),
        FileBatchConflictPolicy::Rename => {
            if moving && direct == src {
                return Ok(TargetPlan::Skip);
            }
            Ok(TargetPlan::Use(next_collision_safe_path(
                dest_dir, name, is_dir, true,
            )))
        }
        FileBatchConflictPolicy::Overwrite => {
            if direct == src || (is_dir && src.starts_with(&direct)) {
                return Ok(TargetPlan::Skip);
            }
            remove_path_any(&direct)?;
            Ok(TargetPlan::Use(direct))
        }
    }
}

#[derive(Default)]
struct BatchAccumulator {
    completed: Vec<String>,
    skipped: Vec<String>,
    failures: Vec<FileBatchFailure>,
    moved: Vec<(PathBuf, PathBuf)>,
    created: Vec<PathBuf>,
    trashed: Vec<(PathBuf, String)>,
    refresh_dirs: Vec<PathBuf>,
}

impl BatchAccumulator {
    fn push_refresh(&mut self, dir: Option<&Path>) {
        if let Some(path) = dir
            && path.is_dir()
            && !self.refresh_dirs.iter().any(|existing| existing == path)
        {
            self.refresh_dirs.push(path.to_path_buf());
        }
    }

    fn fail(&mut self, path: &Path, err: impl ToString) {
        self.failures.push(FileBatchFailure {
            path: path.display().to_string(),
            error: err.to_string(),
        });
    }
}

fn run_batch_transfer(
    src: &Path,
    meta: &fs::Metadata,
    dest_dir: &Path,
    operation: FileBatchOperation,
    tracker: &mut BatchConflictTracker,
    acc: &mut BatchAccumulator,
) -> Result<(), FilesError> {
    let Some(name) = src.file_name().and_then(|n| n.to_str()) else {
        return Err(FilesError::InvalidPath(src.display().to_string()));
    };
    let is_dir = meta.is_dir() && !meta.file_type().is_symlink();
    let moving = operation == FileBatchOperation::Move;
    if moving && is_dir && (dest_dir == src || dest_dir.starts_with(src)) {
        return Err(FilesError::InvalidPath(dest_dir.display().to_string()));
    }
    let target = match plan_batch_target(src, dest_dir, name, is_dir, moving, tracker)? {
        TargetPlan::Use(path) => path,
        TargetPlan::Skip => {
            acc.skipped.push(src.display().to_string());
            return Ok(());
        }
    };
    if moving {
        atomic_move_entry(src, &target)?;
        acc.moved.push((src.to_path_buf(), target.clone()));
        acc.push_refresh(src.parent());
    } else {
        atomic_copy_entry(src, &target)?;
        acc.created.push(target.clone());
    }
    acc.completed.push(target.display().to_string());
    acc.push_refresh(Some(dest_dir));
    Ok(())
}

fn process_batch_source(
    req: &BatchOperationRequest<'_>,
    src: &Path,
    tracker: &mut BatchConflictTracker,
    acc: &mut BatchAccumulator,
) {
    let Ok(meta) = fs::symlink_metadata(src) else {
        acc.fail(src, FilesError::NotFound(src.display().to_string()));
        return;
    };
    let result = match req.operation {
        FileBatchOperation::Move | FileBatchOperation::Copy => req
            .dest_dir
            .filter(|dest| dest.is_dir())
            .ok_or_else(|| FilesError::NotFound("destination directory".to_owned()))
            .and_then(|dest| run_batch_transfer(src, &meta, dest, req.operation, tracker, acc)),
        FileBatchOperation::Trash => req
            .trash_root
            .ok_or(FilesError::TrashUnavailable)
            .and_then(|root| move_to_trash(src, root, req.now_unix))
            .map(|trash_id| {
                acc.trashed.push((src.to_path_buf(), trash_id));
                acc.completed.push(src.display().to_string());
                acc.push_refresh(src.parent());
            }),
        FileBatchOperation::DeletePermanent => {
            let mounts = crate::files_ops::read_system_mounts();
            delete_permanent_path(src, req.home_dir, &mounts).map(|()| {
                acc.completed.push(src.display().to_string());
                acc.push_refresh(src.parent());
            })
        }
    };
    if let Err(err) = result {
        acc.fail(src, err);
    }
}

fn undo_for_batch(operation: FileBatchOperation, acc: &BatchAccumulator) -> Option<FileUndoAction> {
    match operation {
        FileBatchOperation::Move if !acc.moved.is_empty() => Some(FileUndoAction::Move {
            moves: acc.moved.clone(),
        }),
        FileBatchOperation::Copy if !acc.created.is_empty() => {
            Some(FileUndoAction::DuplicateCopy {
                created_paths: acc.created.clone(),
            })
        }
        FileBatchOperation::Trash if !acc.trashed.is_empty() => Some(FileUndoAction::TrashBatch {
            entries: acc.trashed.clone(),
        }),
        _ => None,
    }
}

#[must_use]
pub fn execute_batch_operation(req: &BatchOperationRequest<'_>) -> BatchOperationOutcome {
    let mut tracker = BatchConflictTracker::new(req.policy, req.apply_to_all);
    let mut acc = BatchAccumulator::default();
    for src in req.sources {
        process_batch_source(req, src, &mut tracker, &mut acc);
    }
    let undo_action = undo_for_batch(req.operation, &acc);
    let ok = acc.failures.is_empty() && !acc.completed.is_empty();
    let refreshed_dir = acc
        .refresh_dirs
        .first()
        .map(|path| path.display().to_string());
    let report = FileBatchReport {
        operation: req.operation,
        ok,
        completed_paths: acc.completed.clone(),
        skipped_paths: acc.skipped.clone(),
        failures: acc.failures,
        refreshed_dir,
        can_undo: undo_action.is_some(),
    };
    BatchOperationOutcome {
        report,
        undo_action,
        refresh_dirs: acc.refresh_dirs,
    }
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

    #[test]
    fn formats_clipboard_path_modes_for_single_and_multiple_paths() {
        let base = Path::new("/home/user/docs");
        let paths = vec![base.join("a.txt"), base.join("sub/b c.md")];
        assert_eq!(
            format_paths_for_clipboard(&paths, FileCopyMode::Absolute, Some(base)),
            "/home/user/docs/a.txt\n/home/user/docs/sub/b c.md"
        );
        assert_eq!(
            format_paths_for_clipboard(&paths, FileCopyMode::Name, Some(base)),
            "a.txt\nb c.md"
        );
        assert_eq!(
            format_paths_for_clipboard(&paths, FileCopyMode::Relative, Some(base)),
            "a.txt\nsub/b c.md"
        );
        assert_eq!(
            format_paths_for_clipboard(&paths, FileCopyMode::Uri, Some(base)),
            "file:///home/user/docs/a.txt\nfile:///home/user/docs/sub/b%20c.md"
        );
    }

    #[test]
    fn batch_copy_applies_conflict_policies_and_reports_partial_failures()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempdir()?;
        let src_dir = tmp.path().join("src");
        let dest_dir = tmp.path().join("dest");
        fs::create_dir_all(&src_dir)?;
        fs::create_dir_all(&dest_dir)?;
        let a = src_dir.join("a.txt");
        fs::write(&a, b"new")?;
        fs::write(dest_dir.join("a.txt"), b"old")?;

        let rename = execute_batch_operation(&BatchOperationRequest {
            operation: FileBatchOperation::Copy,
            sources: std::slice::from_ref(&a),
            dest_dir: Some(&dest_dir),
            policy: FileBatchConflictPolicy::Rename,
            apply_to_all: true,
            trash_root: None,
            now_unix: 0,
            home_dir: None,
        });
        assert!(rename.report.ok);
        assert!(dest_dir.join("a (copia).txt").is_file());

        let overwrite = execute_batch_operation(&BatchOperationRequest {
            operation: FileBatchOperation::Copy,
            sources: std::slice::from_ref(&a),
            dest_dir: Some(&dest_dir),
            policy: FileBatchConflictPolicy::Overwrite,
            apply_to_all: true,
            trash_root: None,
            now_unix: 0,
            home_dir: None,
        });
        assert!(overwrite.report.ok);
        assert_eq!(fs::read(dest_dir.join("a.txt"))?, b"new");

        let skip = execute_batch_operation(&BatchOperationRequest {
            operation: FileBatchOperation::Move,
            sources: &[a.clone(), src_dir.join("missing.txt")],
            dest_dir: Some(&dest_dir),
            policy: FileBatchConflictPolicy::Skip,
            apply_to_all: true,
            trash_root: None,
            now_unix: 0,
            home_dir: None,
        });
        assert!(!skip.report.ok);
        assert_eq!(skip.report.skipped_paths, vec![a.display().to_string()]);
        assert_eq!(skip.report.failures.len(), 1);
        assert!(a.is_file());
        assert!(skip.undo_action.is_none());
        Ok(())
    }

    #[test]
    fn batch_move_and_trash_produce_bounded_undo_actions() -> Result<(), Box<dyn std::error::Error>>
    {
        let tmp = tempdir()?;
        let src_dir = tmp.path().join("src");
        let dest_dir = tmp.path().join("dest");
        let trash_root = tmp.path().join("Trash");
        fs::create_dir_all(&src_dir)?;
        fs::create_dir_all(&dest_dir)?;
        let file = src_dir.join("move.txt");
        fs::write(&file, b"payload")?;

        let moved = execute_batch_operation(&BatchOperationRequest {
            operation: FileBatchOperation::Move,
            sources: std::slice::from_ref(&file),
            dest_dir: Some(&dest_dir),
            policy: FileBatchConflictPolicy::Rename,
            apply_to_all: true,
            trash_root: None,
            now_unix: 0,
            home_dir: None,
        });
        assert!(moved.report.can_undo);
        assert!(matches!(
            moved.undo_action,
            Some(FileUndoAction::Move { .. })
        ));
        assert!(!file.exists());

        let moved_file = dest_dir.join("move.txt");
        let trashed = execute_batch_operation(&BatchOperationRequest {
            operation: FileBatchOperation::Trash,
            sources: &[moved_file],
            dest_dir: None,
            policy: FileBatchConflictPolicy::Skip,
            apply_to_all: true,
            trash_root: Some(&trash_root),
            now_unix: 1_700_000_000,
            home_dir: None,
        });
        assert!(trashed.report.ok);
        assert!(matches!(
            trashed.undo_action,
            Some(FileUndoAction::TrashBatch { .. })
        ));
        assert_eq!(count_trash_entries(&trash_root), 1);
        Ok(())
    }

    #[test]
    fn oversized_image_quicklook_is_truncated_without_thumbnail()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let image = dir.path().join("huge.png");
        let file = File::create(&image)?;
        file.set_len(MAX_FILES_THUMB_SOURCE_BYTES + 1)?;
        drop(file);
        let ql = build_quicklook_payload(&image, Some("/tmp/thumb.webp".to_owned()))?;
        assert_eq!(ql.kind, QuickLookKind::Image);
        assert!(ql.truncated);
        assert!(ql.thumbnail_path.is_none());
        Ok(())
    }

    #[test]
    fn natural_sort_handles_huge_numbers_type_sort_and_dirs_first() {
        assert_eq!(natural_cmp("file2.txt", "file10.txt"), Ordering::Less);
        assert_eq!(natural_cmp("img001.png", "img1.png"), Ordering::Greater);
        assert_eq!(
            natural_cmp(
                "item99999999999999999999999999999.txt",
                "item100000000000000000000000000000.txt"
            ),
            Ordering::Less
        );

        let mut list = vec![
            FileEntry {
                name: "z.rs".to_owned(),
                path: "/t/z.rs".to_owned(),
                kind: FileEntryKind::File,
                size_bytes: 1,
                modified_unix: 1,
                permissions_octal: "0644".to_owned(),
                is_hidden: false,
                ext: "rs".to_owned(),
                thumbnail_path: None,
            },
            FileEntry {
                name: "a_dir".to_owned(),
                path: "/t/a_dir".to_owned(),
                kind: FileEntryKind::Directory,
                size_bytes: 0,
                modified_unix: 1,
                permissions_octal: "0755".to_owned(),
                is_hidden: false,
                ext: String::new(),
                thumbnail_path: None,
            },
            FileEntry {
                name: "b.md".to_owned(),
                path: "/t/b.md".to_owned(),
                kind: FileEntryKind::File,
                size_bytes: 1,
                modified_unix: 1,
                permissions_octal: "0644".to_owned(),
                is_hidden: false,
                ext: "md".to_owned(),
                thumbnail_path: None,
            },
        ];
        sort_file_entries(
            &mut list,
            &ListDirOptions {
                sort_by: FileSortField::Type,
                dirs_first: false,
                ..ListDirOptions::default()
            },
        );
        assert_eq!(list[0].name, "a_dir");
        assert_eq!(list[1].name, "b.md");
        assert_eq!(list[2].name, "z.rs");
    }

    #[test]
    fn large_unicode_directory_stays_under_ndjson_limit() -> Result<(), FilesError> {
        let dir = tempdir().map_err(|e| io_err(Path::new("/tmp"), e))?;
        for i in 0..1050usize {
            let name = format!("archivo_{i:04}_café_ñ.txt");
            fs::write(dir.path().join(name), b"x").map_err(|e| io_err(dir.path(), e))?;
        }
        let snap = list_directory(
            dir.path(),
            &ListDirOptions {
                limit: 250,
                ..ListDirOptions::default()
            },
            0,
            |_, _| None,
        )?;
        assert_eq!(snap.total_entries, 1050);
        assert!(snap.has_more);
        let wire = serde_json::to_vec(&snap).map_err(|e| FilesError::InvalidPath(e.to_string()))?;
        assert!(wire.len() <= 64 * 1024);
        Ok(())
    }

    #[test]
    fn move_to_trash_blocks_root_and_copy_preserves_symlinks() -> Result<(), FilesError> {
        let dir = tempdir().map_err(|e| io_err(Path::new("/tmp"), e))?;
        let trash = dir.path().join("trash");
        assert!(move_to_trash(Path::new("/"), &trash, 100).is_err());

        let src_dir = dir.path().join("src");
        let dst_dir = dir.path().join("dst");
        fs::create_dir_all(&src_dir).map_err(|e| io_err(&src_dir, e))?;
        let broken_link = src_dir.join("broken_ln");
        std::os::unix::fs::symlink("missing_target", &broken_link)
            .map_err(|e| io_err(&broken_link, e))?;
        crate::files_ops::copy_entry_to(&src_dir, &dst_dir)?;
        let copied_target =
            fs::read_link(dst_dir.join("broken_ln")).map_err(|e| io_err(&dst_dir, e))?;
        assert_eq!(copied_target, PathBuf::from("missing_target"));
        Ok(())
    }
}
