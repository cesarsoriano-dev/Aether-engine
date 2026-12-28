use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};

use aether_protocol::{
    FileArchiveFormat, FileUndoState, FileUserDirs, FileVolumeInfo, MountDeviceEntry,
};

use crate::files::{FilesError, validate_fs_path};

pub const MAX_FILE_UNDO_STACK: usize = 50;

fn expand_user_dir_value(raw: &str, home: &Path) -> Option<PathBuf> {
    let unquoted = raw.trim().strip_prefix('"')?.strip_suffix('"')?;
    let unescaped = unquoted.replace("\\\"", "\"").replace("\\\\", "\\");
    let candidate = if unescaped == "$HOME" {
        home.to_path_buf()
    } else if let Some(rest) = unescaped.strip_prefix("$HOME/") {
        if rest.is_empty() || rest.contains('\0') {
            return None;
        }
        let rel = Path::new(rest);
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
        {
            return None;
        }
        home.join(rel)
    } else {
        validate_fs_path(&unescaped).ok()?
    };
    let s = candidate.to_string_lossy();
    validate_fs_path(&s).ok()
}

fn fallback_existing_dir(home: &Path, candidates: &[&str]) -> Option<String> {
    for rel in candidates {
        let candidate = home.join(rel);
        if candidate.is_dir() {
            return Some(candidate.display().to_string());
        }
    }
    None
}

fn resolve_slot(parsed: Option<PathBuf>, home: &Path, fallbacks: &[&str]) -> Option<String> {
    if let Some(path) = parsed
        && path.is_dir()
    {
        return Some(path.display().to_string());
    }
    fallback_existing_dir(home, fallbacks)
}

#[must_use]
pub fn parse_xdg_user_dirs(content: &str, home: &Path) -> FileUserDirs {
    let mut dirs = FileUserDirs {
        home: home.display().to_string(),
        ..FileUserDirs::default()
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let Some(expanded) = expand_user_dir_value(val, home) else {
            continue;
        };
        let text = expanded.display().to_string();
        match key.trim() {
            "XDG_DESKTOP_DIR" => dirs.desktop = Some(text),
            "XDG_DOWNLOAD_DIR" => dirs.downloads = Some(text),
            "XDG_DOCUMENTS_DIR" => dirs.documents = Some(text),
            "XDG_PICTURES_DIR" => dirs.pictures = Some(text),
            "XDG_MUSIC_DIR" => dirs.music = Some(text),
            "XDG_VIDEOS_DIR" => dirs.videos = Some(text),
            _ => {}
        }
    }
    dirs
}

#[must_use]
pub fn resolve_xdg_user_dirs(config_home: Option<&Path>, home: &Path) -> FileUserDirs {
    let cfg_path = config_home
        .map(|p| p.join("user-dirs.dirs"))
        .unwrap_or_else(|| home.join(".config").join("user-dirs.dirs"));
    let parsed = fs::read_to_string(&cfg_path)
        .map(|raw| parse_xdg_user_dirs(&raw, home))
        .unwrap_or_else(|_| FileUserDirs {
            home: home.display().to_string(),
            ..FileUserDirs::default()
        });
    FileUserDirs {
        home: home.display().to_string(),
        desktop: resolve_slot(
            parsed.desktop.map(PathBuf::from),
            home,
            &["Escritorio", "Desktop"],
        ),
        downloads: resolve_slot(
            parsed.downloads.map(PathBuf::from),
            home,
            &["Descargas", "Downloads"],
        ),
        documents: resolve_slot(
            parsed.documents.map(PathBuf::from),
            home,
            &["Documentos", "Documents"],
        ),
        pictures: resolve_slot(
            parsed.pictures.map(PathBuf::from),
            home,
            &["Imágenes", "Imagenes", "Pictures"],
        ),
        music: resolve_slot(
            parsed.music.map(PathBuf::from),
            home,
            &["Música", "Musica", "Music"],
        ),
        videos: resolve_slot(
            parsed.videos.map(PathBuf::from),
            home,
            &["Vídeos", "Videos"],
        ),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileUndoAction {
    CreateDir {
        path: PathBuf,
    },
    CreateFile {
        path: PathBuf,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    Trash {
        original_path: PathBuf,
        trash_id: String,
    },
    TrashBatch {
        entries: Vec<(PathBuf, String)>,
    },
    RestoreToTrash {
        paths: Vec<PathBuf>,
    },
    Move {
        moves: Vec<(PathBuf, PathBuf)>,
    },
    DuplicateCopy {
        created_paths: Vec<PathBuf>,
    },
    BatchRename {
        pairs: Vec<(PathBuf, PathBuf)>,
    },
}

impl FileUndoAction {
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::CreateDir { path } => format!("mkdir {}", short_name(path)),
            Self::CreateFile { path } => format!("touch {}", short_name(path)),
            Self::Rename { to, .. } => format!("rename {}", short_name(to)),
            Self::Trash { original_path, .. } => format!("trash {}", short_name(original_path)),
            Self::TrashBatch { entries } => format!("trash ({})", entries.len()),
            Self::RestoreToTrash { paths } => format!("restore ({})", paths.len()),
            Self::Move { moves } => format!("move ({})", moves.len()),
            Self::DuplicateCopy { created_paths } => format!("copy ({})", created_paths.len()),
            Self::BatchRename { pairs } => format!("batch rename ({})", pairs.len()),
        }
    }
}

fn short_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("/")
        .chars()
        .take(28)
        .collect()
}

#[derive(Debug, Default)]
pub struct FileUndoStack {
    undo: VecDeque<FileUndoAction>,
    redo: VecDeque<FileUndoAction>,
}

impl FileUndoStack {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, action: FileUndoAction) {
        self.redo.clear();
        if self.undo.len() >= MAX_FILE_UNDO_STACK {
            let _ = self.undo.pop_front();
        }
        self.undo.push_back(action);
    }

    pub fn pop_undo(&mut self) -> Option<FileUndoAction> {
        self.undo.pop_back()
    }

    pub fn pop_redo(&mut self) -> Option<FileUndoAction> {
        self.redo.pop_back()
    }

    pub fn push_redo(&mut self, action: FileUndoAction) {
        if self.redo.len() >= MAX_FILE_UNDO_STACK {
            let _ = self.redo.pop_front();
        }
        self.redo.push_back(action);
    }

    pub fn push_undo_without_clearing_redo(&mut self, action: FileUndoAction) {
        if self.undo.len() >= MAX_FILE_UNDO_STACK {
            let _ = self.undo.pop_front();
        }
        self.undo.push_back(action);
    }

    #[must_use]
    pub fn state(&self) -> FileUndoState {
        FileUndoState {
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            undo_label: self.undo.back().map(FileUndoAction::label),
            redo_label: self.redo.back().map(FileUndoAction::label),
        }
    }
}

#[must_use]
pub fn archive_extension(format: FileArchiveFormat) -> &'static str {
    match format {
        FileArchiveFormat::Zip => ".zip",
        FileArchiveFormat::TarGz => ".tar.gz",
        FileArchiveFormat::TarXz => ".tar.xz",
        FileArchiveFormat::TarZst => ".tar.zst",
        FileArchiveFormat::SevenZ => ".7z",
    }
}

#[must_use]
pub fn detect_archive_format(path: &Path) -> Option<FileArchiveFormat> {
    let lower = path.file_name()?.to_str()?.to_ascii_lowercase();
    if lower.ends_with(".tar.zst") || lower.ends_with(".tzst") {
        Some(FileArchiveFormat::TarZst)
    } else if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        Some(FileArchiveFormat::TarXz)
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Some(FileArchiveFormat::TarGz)
    } else if lower.ends_with(".zip") {
        Some(FileArchiveFormat::Zip)
    } else if lower.ends_with(".7z") {
        Some(FileArchiveFormat::SevenZ)
    } else {
        None
    }
}

pub fn validate_archive_entry_path(entry: &str) -> Result<(), FilesError> {
    let trimmed = entry.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains('\0')
        || trimmed.chars().any(char::is_control)
    {
        return Err(FilesError::InvalidPath(format!(
            "unsafe archive path: {trimmed}"
        )));
    }
    let normalized = trimmed.replace('\\', "/");
    let path = Path::new(&normalized);
    if path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
    {
        return Err(FilesError::InvalidPath(format!(
            "zip-slip blocked: {trimmed}"
        )));
    }
    Ok(())
}

pub const MAX_FILES_ARCHIVE_ENTRIES: usize = 50_000;
pub const MAX_FILES_ARCHIVE_UNCOMPRESSED_BYTES: u64 = 10 * 1024 * 1024 * 1024;
pub const MAX_FILES_ARCHIVE_COMPRESSION_RATIO: u64 = 200;
const MIN_COMPRESSED_BYTES_FOR_RATIO_CHECK: u64 = 64 * 1024;

pub fn validate_archive_listing(entries: &[String]) -> Result<(), FilesError> {
    if entries.len() > MAX_FILES_ARCHIVE_ENTRIES {
        return Err(FilesError::InvalidPath(format!(
            "archive exceeds entry limit ({} > {MAX_FILES_ARCHIVE_ENTRIES})",
            entries.len()
        )));
    }
    for entry in entries {
        validate_archive_entry_path(entry)?;
    }
    Ok(())
}

pub fn validate_archive_safety_stats(
    entry_count: usize,
    uncompressed_bytes: u64,
    compressed_bytes: u64,
) -> Result<(), FilesError> {
    if entry_count > MAX_FILES_ARCHIVE_ENTRIES {
        return Err(FilesError::InvalidPath(format!(
            "archive exceeds entry limit ({entry_count} > {MAX_FILES_ARCHIVE_ENTRIES})"
        )));
    }
    if uncompressed_bytes > MAX_FILES_ARCHIVE_UNCOMPRESSED_BYTES {
        return Err(FilesError::InvalidPath(format!(
            "archive exceeds uncompressed size limit ({uncompressed_bytes} > {MAX_FILES_ARCHIVE_UNCOMPRESSED_BYTES})"
        )));
    }
    if compressed_bytes >= MIN_COMPRESSED_BYTES_FOR_RATIO_CHECK
        && uncompressed_bytes / compressed_bytes.max(1) > MAX_FILES_ARCHIVE_COMPRESSION_RATIO
    {
        return Err(FilesError::InvalidPath(
            "archive blocked: suspicious compression ratio".to_owned(),
        ));
    }
    Ok(())
}

pub fn validate_archive_link_target(link_name: &str, link_target: &str) -> Result<(), FilesError> {
    validate_archive_entry_path(link_name)?;
    let target = link_target.trim();
    if target.is_empty() {
        return Ok(());
    }
    if target.starts_with('/') || target.starts_with('\\') || target.contains('\0') {
        return Err(FilesError::InvalidPath(format!(
            "unsafe archive link target: {target}"
        )));
    }
    let normalized = target.replace('\\', "/");
    let path = Path::new(&normalized);
    if path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
    {
        return Err(FilesError::InvalidPath(format!(
            "archive link escapes root: {link_name} -> {target}"
        )));
    }
    Ok(())
}

#[must_use]
pub fn safe_archive_member_arg(raw_name: &str) -> String {
    if raw_name.starts_with('-') || raw_name.starts_with('@') {
        format!("./{raw_name}")
    } else {
        raw_name.to_owned()
    }
}

pub fn validate_tar_verbose_links_and_size(output: &str) -> Result<u64, FilesError> {
    let mut total: u64 = 0;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 6
            && let Ok(sz) = parts[2].parse::<u64>()
        {
            total = total.saturating_add(sz);
        }
        if (trimmed.starts_with('l') || trimmed.starts_with('h'))
            && let Some((left, right)) = trimmed.split_once(" -> ")
        {
            let link_name = left.split_whitespace().last().unwrap_or("");
            validate_archive_link_target(link_name, right)?;
        } else if (trimmed.starts_with('l') || trimmed.starts_with('h'))
            && let Some((left, right)) = trimmed.split_once(" link to ")
        {
            let link_name = left.split_whitespace().last().unwrap_or("");
            validate_archive_link_target(link_name, right)?;
        }
    }
    Ok(total)
}

#[must_use]
pub fn parse_unzip_zl_uncompressed_bytes(output: &str) -> u64 {
    let mut total: u64 = 0;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Archive:")
            || trimmed.starts_with("Zip file size:")
            || trimmed.ends_with("0.0%")
            || trimmed.contains("files,")
            || trimmed.contains("file,")
        {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 9
            && let Ok(sz) = parts[3].parse::<u64>()
        {
            total = total.saturating_add(sz);
        }
    }
    total
}

pub fn validate_7z_slt_safety(output: &str) -> Result<u64, FilesError> {
    let mut past_sep = false;
    let mut cur_path = String::new();
    let mut total: u64 = 0;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("----------") {
            past_sep = true;
            continue;
        }
        if !past_sep {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("Path = ") {
            cur_path = rest.to_owned();
        } else if let Some(rest) = trimmed.strip_prefix("Size = ")
            && let Ok(sz) = rest.parse::<u64>()
        {
            total = total.saturating_add(sz);
        } else if let Some(rest) = trimmed.strip_prefix("Symbolic Link = ")
            && !rest.is_empty()
        {
            validate_archive_link_target(&cur_path, rest)?;
        } else if let Some(rest) = trimmed.strip_prefix("Hard Link = ")
            && !rest.is_empty()
        {
            validate_archive_link_target(&cur_path, rest)?;
        }
    }
    Ok(total)
}

#[must_use]
pub fn should_wrap_extraction_in_subdir(entries: &[String]) -> bool {
    let mut roots = HashSet::new();
    for raw in entries {
        let trimmed = raw.trim().trim_start_matches("./");
        if trimmed.is_empty() {
            continue;
        }
        let first = trimmed.split(['/', '\\']).next().unwrap_or("");
        if !first.is_empty() {
            roots.insert(first);
            if roots.len() > 1 {
                return true;
            }
        }
    }
    false
}

#[must_use]
pub fn parse_tar_list_output(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

#[must_use]
pub fn parse_unzip_l_output(output: &str) -> Vec<String> {
    parse_tar_list_output(output)
}

#[must_use]
pub fn parse_7z_slt_output(output: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut past_sep = false;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("----------") {
            past_sep = true;
            continue;
        }
        if !past_sep {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("Path = ")
            && !rest.is_empty()
        {
            entries.push(rest.to_owned());
        }
    }
    entries
}

pub fn parse_octal_permissions(raw: &str) -> Result<u32, FilesError> {
    let clean = raw.trim().trim_start_matches("0o");
    if clean.is_empty() || clean.len() > 4 || !clean.chars().all(|ch| matches!(ch, '0'..='7')) {
        return Err(FilesError::InvalidName(format!(
            "invalid octal mode: {raw}"
        )));
    }
    let val = u32::from_str_radix(clean, 8)
        .map_err(|_| FilesError::InvalidName(format!("invalid octal mode: {raw}")))?;
    if val > 0o777 {
        return Err(FilesError::InvalidName(format!(
            "special permission bits rejected: {raw}"
        )));
    }
    Ok(val)
}

#[must_use]
pub fn format_permissions_rwx(mode: u32) -> String {
    let bits = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ];
    bits.iter()
        .map(|(mask, ch)| if mode & mask != 0 { *ch } else { '-' })
        .collect()
}

#[must_use]
pub fn parse_df_bytes_output(output: &str) -> Option<FileVolumeInfo> {
    let line = output.lines().nth(1)?.trim();
    let mut parts = line.split_whitespace();
    let total_bytes = parts.next()?.parse::<u64>().ok()?;
    let avail_bytes = parts.next()?.parse::<u64>().ok()?;
    let target: String = parts.collect::<Vec<&str>>().join(" ");
    if target.is_empty() {
        return None;
    }
    Some(FileVolumeInfo {
        total_bytes,
        avail_bytes,
        mount_point: target,
    })
}

fn collect_lsblk_devices(value: &serde_json::Value, out: &mut Vec<MountDeviceEntry>) {
    let Some(arr) = value.as_array() else {
        return;
    };
    for node in arr {
        let dev_type = node
            .get("type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let fstype = node
            .get("fstype")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let name = node
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned();
        let mount_point = node
            .get("mountpoint")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty() && *s != "[SWAP]")
            .map(ToOwned::to_owned);
        let removable = node
            .get("rm")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
            || node
                .get("hotplug")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
        let is_system_root = matches!(
            mount_point.as_deref(),
            Some("/" | "/boot" | "/boot/efi" | "/home" | "/var" | "/usr")
        );
        let is_swap = fstype.as_deref() == Some("swap");
        if (dev_type == "part" || (dev_type == "disk" && fstype.is_some()))
            && !name.is_empty()
            && !is_swap
            && !is_system_root
            && (removable || mount_point.is_some() || fstype.is_some())
            && (removable
                || mount_point.as_deref().is_some_and(|m| {
                    m.starts_with("/run/media") || m.starts_with("/media") || m.starts_with("/mnt")
                }))
        {
            let label = node
                .get("label")
                .and_then(serde_json::Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(&name)
                .to_owned();
            let uuid = node
                .get("uuid")
                .and_then(serde_json::Value::as_str)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            let size_bytes = node
                .get("size")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            out.push(MountDeviceEntry {
                device_path: format!("/dev/{name}"),
                name,
                label,
                uuid,
                fstype,
                size_bytes,
                mount_point,
                removable,
                total_bytes: None,
                avail_bytes: None,
            });
        }
        if let Some(children) = node.get("children") {
            collect_lsblk_devices(children, out);
        }
    }
}

#[must_use]
pub fn parse_lsblk_json(raw: &str) -> Vec<MountDeviceEntry> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(devices) = val.get("blockdevices") {
        collect_lsblk_devices(devices, &mut out);
    }
    out
}

pub fn validate_device_or_uuid(raw: &str) -> Result<&str, FilesError> {
    let clean = raw.trim();
    if clean.is_empty()
        || clean.chars().any(char::is_control)
        || clean.contains("..")
        || clean.starts_with('-')
    {
        return Err(FilesError::InvalidPath(raw.to_owned()));
    }
    if clean.starts_with("/dev/")
        || clean
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Ok(clean);
    }
    Err(FilesError::InvalidPath(raw.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spanish_xdg_user_dirs_and_rejects_traversal() {
        let home = Path::new("/home/lesorius");
        let raw = "\
# comment\n\
XDG_DESKTOP_DIR=\"$HOME/Escritorio\"\n\
XDG_DOWNLOAD_DIR=\"$HOME/Descargas\"\n\
XDG_DOCUMENTS_DIR=\"$HOME/Documentos\"\n\
XDG_PICTURES_DIR=\"$HOME/Imágenes\"\n\
XDG_MUSIC_DIR=\"$HOME/../escape\"\n\
XDG_VIDEOS_DIR=\"relative/path\"\n";
        let dirs = parse_xdg_user_dirs(raw, home);
        assert_eq!(dirs.desktop.as_deref(), Some("/home/lesorius/Escritorio"));
        assert_eq!(dirs.downloads.as_deref(), Some("/home/lesorius/Descargas"));
        assert_eq!(dirs.documents.as_deref(), Some("/home/lesorius/Documentos"));
        assert_eq!(dirs.pictures.as_deref(), Some("/home/lesorius/Imágenes"));
        assert!(dirs.music.is_none());
        assert!(dirs.videos.is_none());
    }

    #[test]
    fn undo_redo_stack_is_bounded_and_preserves_order() {
        let mut stack = FileUndoStack::new();
        for i in 0..55u32 {
            stack.record(FileUndoAction::CreateDir {
                path: PathBuf::from(format!("/tmp/d{i}")),
            });
        }
        assert!(stack.state().can_undo);
        assert!(!stack.state().can_redo);
        let top = stack.pop_undo();
        assert_eq!(
            top,
            Some(FileUndoAction::CreateDir {
                path: PathBuf::from("/tmp/d54")
            })
        );
        if let Some(a) = top {
            stack.push_redo(a);
        }
        assert!(stack.state().can_redo);
        let mut count = 1usize;
        while stack.pop_undo().is_some() {
            count += 1;
        }
        assert_eq!(count, MAX_FILE_UNDO_STACK);
    }

    #[test]
    fn blocks_zip_slip_paths_and_detects_multi_root_archives() {
        assert!(validate_archive_entry_path("src/main.rs").is_ok());
        assert!(validate_archive_entry_path("/etc/passwd").is_err());
        assert!(validate_archive_entry_path("../evil.sh").is_err());
        assert!(validate_archive_entry_path("foo/../../bar").is_err());
        assert!(should_wrap_extraction_in_subdir(&[
            "a.txt".to_owned(),
            "b.txt".to_owned()
        ]));
        assert!(!should_wrap_extraction_in_subdir(&[
            "pkg/a.txt".to_owned(),
            "pkg/b.txt".to_owned()
        ]));
    }

    #[test]
    fn parses_7z_slt_listing_cleanly() {
        let sample = "\
7-Zip 24.00\n\
----------\n\
Path = folder/a.txt\n\
Size = 12\n\
Path = ../evil\n";
        let entries = parse_7z_slt_output(sample);
        assert_eq!(entries, vec!["folder/a.txt", "../evil"]);
        assert!(validate_archive_listing(&entries).is_err());
    }

    #[test]
    fn validates_octal_permissions_and_formats_rwx() {
        assert_eq!(parse_octal_permissions("0644").ok(), Some(0o644));
        assert_eq!(parse_octal_permissions("755").ok(), Some(0o755));
        assert!(parse_octal_permissions("4755").is_err());
        assert!(parse_octal_permissions("999").is_err());
        assert_eq!(format_permissions_rwx(0o755), "rwxr-xr-x");
        assert_eq!(format_permissions_rwx(0o600), "rw-------");
    }

    #[test]
    fn parses_df_and_lsblk_json_and_validates_device_ids() {
        let df_out = "1B-blocks Avail Mounted on\n1000 400 /home\n";
        assert_eq!(
            parse_df_bytes_output(df_out),
            Some(FileVolumeInfo {
                total_bytes: 1000,
                avail_bytes: 400,
                mount_point: "/home".to_owned(),
            })
        );
        let lsblk = r#"{
            "blockdevices": [
                {"name": "nvme0n1p2", "type": "part", "fstype": "btrfs", "size": 5000, "mountpoint": "/", "rm": false, "hotplug": false},
                {"name": "sda1", "type": "part", "label": "USB", "uuid": "ABCD-1234", "fstype": "vfat", "size": 8000, "mountpoint": null, "rm": true, "hotplug": true}
            ]
        }"#;
        let mounts = parse_lsblk_json(lsblk);
        assert_eq!(mounts.len(), 1);
        assert_eq!(mounts[0].device_path, "/dev/sda1");
        assert_eq!(mounts[0].label, "USB");
        assert!(validate_device_or_uuid("/dev/sda1").is_ok());
        assert!(validate_device_or_uuid("ABCD-1234").is_ok());
        assert!(validate_device_or_uuid("--bad").is_err());
    }

    #[test]
    fn validates_archive_bomb_limits_links_and_safe_member_args() {
        assert_eq!(safe_archive_member_arg("-rf"), "./-rf");
        assert_eq!(safe_archive_member_arg("@list.txt"), "./@list.txt");
        assert_eq!(safe_archive_member_arg("normal.txt"), "normal.txt");

        assert!(validate_archive_safety_stats(10, 1024, 128).is_ok());
        assert!(validate_archive_safety_stats(MAX_FILES_ARCHIVE_ENTRIES + 1, 1024, 128).is_err());
        assert!(
            validate_archive_safety_stats(1, MAX_FILES_ARCHIVE_UNCOMPRESSED_BYTES + 1, 1024)
                .is_err()
        );
        assert!(validate_archive_safety_stats(1, 200 * 1024 * 1024, 128 * 1024).is_err());

        assert!(validate_archive_link_target("a/link", "../secret").is_err());
        assert!(validate_archive_link_target("a/link", "/etc/passwd").is_err());
        assert!(validate_archive_link_target("a/link", "sub/ok.txt").is_ok());

        let bad_tar = "lrwxrwxrwx 0/0 0 2026-01-01 00:00 escape -> ../../etc/shadow\n";
        assert!(validate_tar_verbose_links_and_size(bad_tar).is_err());
        let ok_tar = "-rw-r--r-- 0/0 4096 2026-01-01 00:00 dir/file.txt\n";
        assert_eq!(validate_tar_verbose_links_and_size(ok_tar).ok(), Some(4096));

        let bad_7z = "----------\nPath = badlink\nSize = 0\nSymbolic Link = /etc/passwd\n";
        assert!(validate_7z_slt_safety(bad_7z).is_err());
        let ok_7z = "----------\nPath = dir/a.txt\nSize = 2048\n";
        assert_eq!(validate_7z_slt_safety(ok_7z).ok(), Some(2048));
    }
}
