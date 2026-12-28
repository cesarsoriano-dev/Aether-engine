use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use aether_protocol::{FileClipboardMode, FileEntry};

use crate::files::{
    FilesError, format_unix_iso8601_utc, percent_decode_trash_path, percent_encode_trash_path,
    validate_fs_path,
};

pub const DEFAULT_FILES_PAGE_LIMIT: usize = 120;
pub const MAX_FILES_PAGE_LIMIT: usize = 250;

const SYSTEM_PROTECTED_ROOTS: &[&str] = &[
    "/", "/bin", "/boot", "/dev", "/etc", "/home", "/lib", "/lib64", "/media", "/mnt", "/opt",
    "/proc", "/root", "/run", "/sbin", "/srv", "/sys", "/tmp", "/usr", "/var",
];

#[must_use]
pub fn format_file_uri(path: &Path) -> String {
    format!(
        "file://{}",
        percent_encode_trash_path(&path.to_string_lossy())
    )
}

#[must_use]
pub fn format_text_uri_list(paths: &[PathBuf]) -> String {
    let mut out = String::new();
    for path in paths {
        if !path.is_absolute() || path.as_os_str().is_empty() {
            continue;
        }
        out.push_str(&format_file_uri(path));
        out.push_str("\r\n");
    }
    out
}

#[must_use]
pub fn format_gnome_copied_files(paths: &[PathBuf], cut: bool) -> String {
    let mut out = String::from(if cut { "cut" } else { "copy" });
    for path in paths {
        out.push('\n');
        out.push_str(&format_file_uri(path));
    }
    out
}

fn decode_file_uri_to_path(raw: &str) -> Option<PathBuf> {
    let stripped = raw.strip_prefix("file://")?;
    let path_part = if let Some(rest) = stripped.strip_prefix("localhost/") {
        format!("/{rest}")
    } else {
        stripped.to_owned()
    };
    let decoded = percent_decode_trash_path(&path_part)?;
    validate_fs_path(&decoded).ok()
}

#[must_use]
pub fn parse_uri_list(raw: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(path) = decode_file_uri_to_path(trimmed) {
            out.push(path);
        }
    }
    out
}

#[must_use]
pub fn parse_gnome_copied_files(raw: &str) -> Option<(FileClipboardMode, Vec<PathBuf>)> {
    let mut lines = raw.lines();
    let action = lines.next()?.trim();
    let mode = match action {
        "cut" => FileClipboardMode::Cut,
        "copy" => FileClipboardMode::Copy,
        _ => return None,
    };
    let rest: String = lines.collect::<Vec<&str>>().join("\n");
    let paths = parse_uri_list(&rest);
    if paths.is_empty() {
        return None;
    }
    Some((mode, paths))
}

#[must_use]
pub fn split_stem_and_ext(name: &str, is_dir: bool) -> (&str, &str) {
    if is_dir {
        return (name, "");
    }
    match name.rfind('.') {
        Some(idx) if idx > 0 => (&name[..idx], &name[idx..]),
        _ => (name, ""),
    }
}

#[must_use]
pub fn next_collision_safe_path(
    dest_dir: &Path,
    original_name: &str,
    is_dir: bool,
    force_copy_suffix: bool,
) -> PathBuf {
    if !force_copy_suffix {
        let direct = dest_dir.join(original_name);
        if fs::symlink_metadata(&direct).is_err() {
            return direct;
        }
    }
    let (stem, ext) = split_stem_and_ext(original_name, is_dir);
    let first = dest_dir.join(format!("{stem} (copia){ext}"));
    if fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let mut index: u32 = 2;
    loop {
        let candidate = dest_dir.join(format!("{stem} (copia {index}){ext}"));
        if fs::symlink_metadata(&candidate).is_err() {
            return candidate;
        }
        index = index.saturating_add(1);
    }
}

#[must_use]
pub fn paste_timestamped_filename(ext: &str, unix_secs: u64) -> String {
    let iso = format_unix_iso8601_utc(unix_secs);
    let compact: String = iso
        .chars()
        .filter(|ch| ch.is_ascii_digit() || *ch == 'T')
        .collect();
    let stamp = compact.replace('T', "-");
    let clean_ext = ext.trim_start_matches('.');
    format!("pasted-{stamp}.{clean_ext}")
}

fn normalize_path_lexical(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::RootDir => out.push(comp.as_os_str()),
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::Prefix(_) => return None,
        }
    }
    Some(out)
}

#[must_use]
pub fn parse_proc_mounts(content: &str) -> Vec<PathBuf> {
    let mut mounts = Vec::new();
    for line in content.lines() {
        if let Some(target) = line.split_whitespace().nth(1) {
            let unescaped = target.replace("\\040", " ").replace("\\011", "\t");
            let path = PathBuf::from(unescaped);
            if path.is_absolute() {
                mounts.push(path);
            }
        }
    }
    mounts
}

#[must_use]
pub fn is_protected_delete_path_with_mounts(
    path: &Path,
    home: Option<&Path>,
    mounts: &[PathBuf],
) -> bool {
    let Some(norm) = normalize_path_lexical(path) else {
        return true;
    };
    let text = norm.to_string_lossy();
    if text.is_empty() || SYSTEM_PROTECTED_ROOTS.contains(&text.as_ref()) {
        return true;
    }
    if let Some(home_dir) = home
        && let Some(home_norm) = normalize_path_lexical(home_dir)
        && norm == home_norm
    {
        return true;
    }
    mounts
        .iter()
        .any(|mount| normalize_path_lexical(mount).is_some_and(|mount_norm| mount_norm == norm))
}

#[must_use]
pub fn read_system_mounts() -> Vec<PathBuf> {
    fs::read_to_string("/proc/mounts")
        .map(|raw| parse_proc_mounts(&raw))
        .unwrap_or_default()
}

pub fn delete_permanent_path(
    path: &Path,
    home: Option<&Path>,
    mounts: &[PathBuf],
) -> Result<(), FilesError> {
    let raw = path.to_string_lossy();
    let validated = validate_fs_path(&raw)?;
    if is_protected_delete_path_with_mounts(&validated, home, mounts) {
        return Err(FilesError::InvalidPath(format!(
            "protected path: {}",
            validated.display()
        )));
    }
    let meta = fs::symlink_metadata(&validated).map_err(|source| FilesError::Io {
        path: validated.display().to_string(),
        source,
    })?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(&validated).map_err(|source| FilesError::Io {
            path: validated.display().to_string(),
            source,
        })
    } else {
        fs::remove_file(&validated).map_err(|source| FilesError::Io {
            path: validated.display().to_string(),
            source,
        })
    }
}

fn is_descendant_or_same(parent: &Path, candidate: &Path) -> bool {
    candidate == parent || candidate.starts_with(parent)
}

fn copy_symlink_preserve(src: &Path, dst: &Path) -> Result<(), FilesError> {
    let link_target = fs::read_link(src).map_err(|source| FilesError::Io {
        path: src.display().to_string(),
        source,
    })?;
    if let Err(source) = std::os::unix::fs::symlink(&link_target, dst)
        && !crate::files::is_symlink_unsupported_err(&source)
    {
        return Err(FilesError::Io {
            path: dst.display().to_string(),
            source,
        });
    }
    Ok(())
}

fn copy_dir_recursive_checked(src: &Path, dst: &Path) -> Result<(), FilesError> {
    fs::create_dir_all(dst).map_err(|source| FilesError::Io {
        path: dst.display().to_string(),
        source,
    })?;
    let iter = fs::read_dir(src).map_err(|source| FilesError::Io {
        path: src.display().to_string(),
        source,
    })?;
    for entry in iter.flatten() {
        let entry_path = entry.path();
        let target = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&entry_path).map_err(|source| FilesError::Io {
            path: entry_path.display().to_string(),
            source,
        })?;
        if meta.file_type().is_symlink() {
            copy_symlink_preserve(&entry_path, &target)?;
        } else if meta.is_dir() {
            copy_dir_recursive_checked(&entry_path, &target)?;
        } else {
            fs::copy(&entry_path, &target).map_err(|source| FilesError::Io {
                path: target.display().to_string(),
                source,
            })?;
        }
    }
    Ok(())
}

pub fn copy_entry_to(src: &Path, dst: &Path) -> Result<(), FilesError> {
    let meta = fs::symlink_metadata(src).map_err(|source| FilesError::Io {
        path: src.display().to_string(),
        source,
    })?;
    if meta.file_type().is_symlink() {
        copy_symlink_preserve(src, dst)?;
    } else if meta.is_dir() {
        if is_descendant_or_same(src, dst) {
            return Err(FilesError::InvalidPath(dst.display().to_string()));
        }
        copy_dir_recursive_checked(src, dst)?;
    } else {
        fs::copy(src, dst).map_err(|source| FilesError::Io {
            path: dst.display().to_string(),
            source,
        })?;
    }
    Ok(())
}

pub fn move_entry_to(src: &Path, dst: &Path) -> Result<(), FilesError> {
    let meta = fs::symlink_metadata(src).map_err(|source| FilesError::Io {
        path: src.display().to_string(),
        source,
    })?;
    if meta.is_dir() && !meta.file_type().is_symlink() && is_descendant_or_same(src, dst) {
        return Err(FilesError::InvalidPath(dst.display().to_string()));
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_entry_to(src, dst)?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(src).map_err(|source| FilesError::Io {
            path: src.display().to_string(),
            source,
        })?;
    } else {
        fs::remove_file(src).map_err(|source| FilesError::Io {
            path: src.display().to_string(),
            source,
        })?;
    }
    Ok(())
}

#[must_use]
pub fn apply_filter_and_paginate(
    entries: Vec<FileEntry>,
    filter_query: Option<&str>,
    offset: usize,
    limit: usize,
) -> (Vec<FileEntry>, u32, bool) {
    let needle = filter_query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let filtered: Vec<FileEntry> = match needle {
        Some(q) => entries
            .into_iter()
            .filter(|entry| entry.name.to_lowercase().contains(&q))
            .collect(),
        None => entries,
    };
    let total = u32::try_from(filtered.len()).unwrap_or(u32::MAX);
    let effective_limit = if limit == 0 {
        DEFAULT_FILES_PAGE_LIMIT
    } else {
        limit.min(MAX_FILES_PAGE_LIMIT)
    };
    let start = offset.min(filtered.len());
    let end = start.saturating_add(effective_limit).min(filtered.len());
    let has_more = end < filtered.len();
    let page = filtered
        .into_iter()
        .skip(start)
        .take(effective_limit)
        .collect();
    (page, total, has_more)
}

#[must_use]
pub fn parse_gio_content_type(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("standard::content-type:") {
            let mime = rest.trim();
            if !mime.is_empty() {
                return Some(mime.to_owned());
            }
        }
    }
    None
}

#[must_use]
pub fn parse_gio_mime_desktop_ids(output: &str) -> Vec<(String, bool)> {
    let mut seen = HashSet::new();
    let mut ordered = Vec::new();
    let mut default_id: Option<String> = None;

    for (line_idx, line) in output.lines().enumerate() {
        let trimmed = line.trim();
        for token in trimmed.split_whitespace() {
            let clean = token.trim_matches(|ch: char| matches!(ch, ',' | ';' | '"' | '\''));
            if !clean.ends_with(".desktop") || clean.contains('/') || clean.contains('\\') {
                continue;
            }
            if line_idx == 0 && default_id.is_none() {
                default_id = Some(clean.to_owned());
            }
            if seen.insert(clean.to_owned()) {
                ordered.push(clean.to_owned());
            }
        }
    }

    ordered
        .into_iter()
        .map(|id| {
            let is_default = default_id.as_deref() == Some(id.as_str());
            (id, is_default)
        })
        .collect()
}

#[must_use]
pub fn parse_desktop_entry_meta(content: &str) -> (Option<String>, Option<String>) {
    let mut in_main = false;
    let mut name: Option<String> = None;
    let mut icon: Option<String> = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_main = trimmed == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        if name.is_none()
            && let Some(val) = trimmed.strip_prefix("Name=")
        {
            let clean = val.trim();
            if !clean.is_empty() {
                name = Some(clean.to_owned());
            }
        }
        if icon.is_none()
            && let Some(val) = trimmed.strip_prefix("Icon=")
        {
            let clean = val.trim();
            if !clean.is_empty() {
                icon = Some(clean.to_owned());
            }
        }
    }
    (name, icon)
}

#[cfg(test)]
mod tests {
    use aether_protocol::FileEntryKind;
    use tempfile::tempdir;

    use super::*;

    fn mk_entry(name: &str) -> FileEntry {
        FileEntry {
            name: name.to_owned(),
            path: format!("/tmp/{name}"),
            kind: FileEntryKind::File,
            size_bytes: 10,
            modified_unix: 1,
            permissions_octal: "644".to_owned(),
            is_hidden: name.starts_with('.'),
            ext: String::new(),
            thumbnail_path: None,
        }
    }

    #[test]
    fn formats_and_parses_uri_list_and_gnome_clipboard_with_utf8() {
        let p1 = PathBuf::from("/home/user/Mi Carpeta/hola mundo.txt");
        let p2 = PathBuf::from("/home/user/café.png");
        let uri_list = format_text_uri_list(&[p1.clone(), p2.clone()]);
        assert_eq!(parse_uri_list(&uri_list), vec![p1.clone(), p2.clone()]);

        let gnome_cut = format_gnome_copied_files(&[p1.clone(), p2.clone()], true);
        assert_eq!(
            parse_gnome_copied_files(&gnome_cut),
            Some((FileClipboardMode::Cut, vec![p1, p2]))
        );
    }

    #[test]
    fn formats_rfc2483_uri_list_escaping_reserved_and_ignoring_invalid_paths() {
        let special = PathBuf::from("/home/user/100% #a?b&c (1) ñ.pdf");
        let plain = PathBuf::from("/home/user/ok_file-2.0~.txt");
        let rel = PathBuf::from("relative/path.txt");
        let empty = PathBuf::new();
        let uri_list = format_text_uri_list(&[special.clone(), empty, rel, plain.clone()]);
        assert_eq!(
            uri_list,
            "file:///home/user/100%25%20%23a%3Fb%26c%20%281%29%20%C3%B1.pdf\r\nfile:///home/user/ok_file-2.0~.txt\r\n"
        );
        assert_eq!(parse_uri_list(&uri_list), vec![special, plain]);
    }

    #[test]
    fn generates_collision_safe_names_for_files_dotfiles_and_dirs()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let photo = dir.path().join("photo.png");
        fs::write(&photo, b"1")?;
        assert_eq!(
            next_collision_safe_path(dir.path(), "photo.png", false, false),
            dir.path().join("photo (copia).png")
        );
        fs::write(dir.path().join("photo (copia).png"), b"2")?;
        assert_eq!(
            next_collision_safe_path(dir.path(), "photo.png", false, false),
            dir.path().join("photo (copia 2).png")
        );

        let env_file = dir.path().join(".env");
        fs::write(&env_file, b"A=1")?;
        assert_eq!(
            next_collision_safe_path(dir.path(), ".env", false, true),
            dir.path().join(".env (copia)")
        );

        assert_eq!(
            next_collision_safe_path(dir.path(), "folder.v1", true, true),
            dir.path().join("folder.v1 (copia)")
        );
        assert_eq!(
            paste_timestamped_filename("png", 1_700_000_000),
            "pasted-20231114-221320.png"
        );
        Ok(())
    }

    #[test]
    fn filters_case_insensitively_and_paginates() {
        let items = vec![
            mk_entry("Alpha.txt"),
            mk_entry("beta.rs"),
            mk_entry("ALPHA_2.md"),
            mk_entry("alpha3.toml"),
        ];
        let (page1, total, has_more) =
            apply_filter_and_paginate(items.clone(), Some("alpha"), 0, 2);
        assert_eq!(total, 3);
        assert!(has_more);
        assert_eq!(page1.len(), 2);

        let (page2, total2, has_more2) = apply_filter_and_paginate(items, Some("alpha"), 2, 2);
        assert_eq!(total2, 3);
        assert!(!has_more2);
        assert_eq!(page2.len(), 1);
        assert_eq!(page2[0].name, "alpha3.toml");
    }

    #[test]
    fn rejects_permanent_delete_on_protected_and_traversal_paths() {
        let home = PathBuf::from("/home/tester");
        let mounts = vec![PathBuf::from("/mnt/data")];
        assert!(delete_permanent_path(Path::new("/"), Some(&home), &mounts).is_err());
        assert!(delete_permanent_path(&home, Some(&home), &mounts).is_err());
        assert!(delete_permanent_path(Path::new("/mnt/data"), Some(&home), &mounts).is_err());
        assert!(
            delete_permanent_path(Path::new("/home/tester/../etc"), Some(&home), &mounts).is_err()
        );
        assert!(!is_protected_delete_path_with_mounts(
            Path::new("/home/tester/tmp/demo.txt"),
            Some(&home),
            &mounts
        ));
    }

    #[test]
    fn parses_gio_mime_and_desktop_entry_locale_independently() {
        let mime_out = "Default application for 'text/plain': org.gnome.TextEditor.desktop\nRegistered applications:\n\tHelix.desktop\n\torg.gnome.TextEditor.desktop\n";
        let apps = parse_gio_mime_desktop_ids(mime_out);
        assert_eq!(
            apps,
            vec![
                ("org.gnome.TextEditor.desktop".to_owned(), true),
                ("Helix.desktop".to_owned(), false),
            ]
        );
        let desktop = "[Desktop Entry]\nName=Text Editor\nIcon=org.gnome.TextEditor\n[Desktop Action new]\nName=Ignored\n";
        assert_eq!(
            parse_desktop_entry_meta(desktop),
            (
                Some("Text Editor".to_owned()),
                Some("org.gnome.TextEditor".to_owned())
            )
        );
    }
}
