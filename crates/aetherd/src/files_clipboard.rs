use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    FilesError, parse_desktop_entry_meta, parse_gio_content_type, parse_gio_mime_desktop_ids,
    parse_gnome_copied_files, parse_uri_list, validate_single_entry_name,
};
use aether_protocol::{FileClipboardMode, OpenWithAppEntry};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const CLIP_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_OPEN_WITH_APPS: usize = 16;
const MAX_PASTE_IMAGE_BYTES: usize = 32 * 1024 * 1024;
const MAX_PASTE_TEXT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug)]
pub enum ClipboardPasteContent {
    Paths {
        mode: FileClipboardMode,
        paths: Vec<PathBuf>,
    },
    ImagePng(Vec<u8>),
    TextPlain(Vec<u8>),
    Empty,
}

async fn run_wl_copy(mime_type: &str, bytes: &[u8]) -> Result<(), FilesError> {
    let mut child = Command::new("wl-copy")
        .args(["--type", mime_type])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| FilesError::Io {
            path: "wl-copy".to_owned(),
            source,
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(bytes)
            .await
            .map_err(|source| FilesError::Io {
                path: "wl-copy".to_owned(),
                source,
            })?;
        drop(stdin);
    }
    let status = tokio::time::timeout(CLIP_TIMEOUT, child.wait())
        .await
        .map_err(|_| FilesError::InvalidPath("wl-copy timed out".to_owned()))?
        .map_err(|source| FilesError::Io {
            path: "wl-copy".to_owned(),
            source,
        })?;
    if !status.success() {
        return Err(FilesError::InvalidPath("wl-copy failed".to_owned()));
    }
    Ok(())
}

pub async fn write_clipboard_uri_list(uri_list: &str) -> Result<(), FilesError> {
    run_wl_copy("text/uri-list", uri_list.as_bytes()).await
}

pub async fn write_clipboard_text(text: &str) -> Result<(), FilesError> {
    run_wl_copy("text/plain;charset=utf-8", text.as_bytes()).await
}

async fn run_wl_paste(args: &[&str], max_bytes: usize) -> Option<Vec<u8>> {
    let fut = Command::new("wl-paste")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(CLIP_TIMEOUT, fut).await.ok()?.ok()?;
    if !out.status.success() || out.stdout.is_empty() || out.stdout.len() > max_bytes {
        return None;
    }
    Some(out.stdout)
}

pub async fn read_clipboard_for_paste(
    internal_mode: FileClipboardMode,
    internal_paths: &[PathBuf],
) -> ClipboardPasteContent {
    let types_raw = run_wl_paste(&["--list-types"], 64 * 1024)
        .await
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
    let offered: Vec<&str> = types_raw.lines().map(str::trim).collect();

    if offered.contains(&"x-special/gnome-copied-files")
        && let Some(raw) = run_wl_paste(
            &["--no-newline", "--type", "x-special/gnome-copied-files"],
            128 * 1024,
        )
        .await
        && let Ok(text) = String::from_utf8(raw)
        && let Some((mode, paths)) = parse_gnome_copied_files(&text)
    {
        return ClipboardPasteContent::Paths { mode, paths };
    }

    if offered.contains(&"text/uri-list")
        && let Some(raw) =
            run_wl_paste(&["--no-newline", "--type", "text/uri-list"], 128 * 1024).await
        && let Ok(text) = String::from_utf8(raw)
    {
        let paths = parse_uri_list(&text);
        if !paths.is_empty() {
            let mode = if internal_mode == FileClipboardMode::Cut && paths == internal_paths {
                FileClipboardMode::Cut
            } else {
                FileClipboardMode::Copy
            };
            return ClipboardPasteContent::Paths { mode, paths };
        }
    }

    if offered.contains(&"image/png")
        && let Some(bytes) = run_wl_paste(&["--type", "image/png"], MAX_PASTE_IMAGE_BYTES).await
    {
        return ClipboardPasteContent::ImagePng(bytes);
    }

    for mime in ["text/plain;charset=utf-8", "text/plain"] {
        if offered.contains(&mime)
            && let Some(bytes) =
                run_wl_paste(&["--no-newline", "--type", mime], MAX_PASTE_TEXT_BYTES).await
        {
            return ClipboardPasteContent::TextPlain(bytes);
        }
    }

    ClipboardPasteContent::Empty
}

pub(crate) fn xdg_application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(data_home) = env::var("XDG_DATA_HOME")
        && !data_home.is_empty()
    {
        dirs.push(PathBuf::from(data_home).join("applications"));
    } else if let Ok(home) = env::var("HOME")
        && !home.is_empty()
    {
        dirs.push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("applications"),
        );
    }
    dirs.push(PathBuf::from("/usr/local/share/applications"));
    dirs.push(PathBuf::from("/usr/share/applications"));
    dirs
}

#[must_use]
pub fn resolve_desktop_file(desktop_id: &str) -> Option<PathBuf> {
    let valid = validate_single_entry_name(desktop_id).ok()?;
    if !valid.ends_with(".desktop") {
        return None;
    }
    for dir in xdg_application_dirs() {
        let candidate = dir.join(valid);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

async fn run_gio_c(args: &[&str], path_arg: Option<&Path>) -> Option<String> {
    let mut cmd = Command::new("gio");
    cmd.env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if let Some(p) = path_arg {
        cmd.arg(p);
    }
    let out = tokio::time::timeout(CLIP_TIMEOUT, cmd.output())
        .await
        .ok()?
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

pub async fn query_open_with_apps(path: &Path) -> (String, Vec<OpenWithAppEntry>) {
    let raw_mime = run_gio_c(&["info", "-a", "standard::content-type"], Some(path))
        .await
        .and_then(|out| parse_gio_content_type(&out));
    let mime = match raw_mime.as_deref() {
        Some("application/x-zerosize" | "application/octet-stream") | None => {
            aether_core::mime_for_path_extension(path)
                .map(str::to_owned)
                .or(raw_mime)
                .unwrap_or_else(|| "application/octet-stream".to_owned())
        }
        Some(detected) => detected.to_owned(),
    };

    let mime_out = run_gio_c(&["mime", &mime], None).await.unwrap_or_default();
    let mut ids = parse_gio_mime_desktop_ids(&mime_out);
    if ids.is_empty()
        && (mime.starts_with("text/")
            || matches!(
                mime.as_str(),
                "application/json"
                    | "application/toml"
                    | "application/yaml"
                    | "application/xml"
                    | "application/sql"
            ))
    {
        let fallback_out = run_gio_c(&["mime", "text/plain"], None)
            .await
            .unwrap_or_default();
        ids = parse_gio_mime_desktop_ids(&fallback_out);
    }
    let mut apps = Vec::new();
    for (desktop_id, is_default) in ids.into_iter().take(MAX_OPEN_WITH_APPS) {
        let mut name = desktop_id
            .strip_suffix(".desktop")
            .unwrap_or(&desktop_id)
            .to_owned();
        let mut icon = None;
        if let Some(desktop_path) = resolve_desktop_file(&desktop_id)
            && let Ok(content) = fs::read_to_string(&desktop_path)
        {
            let (parsed_name, parsed_icon) = parse_desktop_entry_meta(&content);
            if let Some(n) = parsed_name {
                name = n;
            }
            icon = parsed_icon;
        }
        apps.push(OpenWithAppEntry {
            desktop_id,
            name,
            icon,
            is_default,
        });
    }
    (mime, apps)
}

pub fn launch_with_desktop_id(path: &Path, desktop_id: &str) -> Result<(), FilesError> {
    if !path.exists() {
        return Err(FilesError::NotFound(path.display().to_string()));
    }
    let desktop_path = resolve_desktop_file(desktop_id)
        .ok_or_else(|| FilesError::NotFound(desktop_id.to_owned()))?;
    let _child = std::process::Command::new("gio")
        .arg("launch")
        .arg(&desktop_path)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| FilesError::Io {
            path: desktop_id.to_owned(),
            source,
        })?;
    Ok(())
}
