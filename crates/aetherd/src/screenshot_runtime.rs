use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

use aether_core::{read_png_dimensions, render_annotated_crop};
use aether_protocol::{AnnotationOp, CropRect, ScreenshotExportAction};
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::error::DaemonError;

pub async fn capture_active_screen_to_temp(
    session_id: u64,
) -> Result<(PathBuf, u32, u32), DaemonError> {
    let temp_path = PathBuf::from(format!("/tmp/aether-capture-{session_id}.png"));
    let focused_output = detect_focused_hyprland_output().await;

    let mut grim = Command::new("grim");
    if let Some(ref output_name) = focused_output {
        grim.args(["-o", output_name]);
    }
    let status = grim
        .arg(&temp_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map_err(|source| DaemonError::Io {
            path: PathBuf::from("grim"),
            source,
        })?;

    if !status.success() {
        let fallback_status = Command::new("grim")
            .arg(&temp_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map_err(|source| DaemonError::Io {
                path: PathBuf::from("grim"),
                source,
            })?;
        if !fallback_status.success() {
            cleanup_temp_capture(&temp_path);
            return Err(DaemonError::Io {
                path: temp_path,
                source: std::io::Error::other("grim failed to capture Wayland output"),
            });
        }
    }

    let (width, height) = read_png_dimensions(&temp_path)?;
    Ok((temp_path, width, height))
}

pub async fn export_annotated_screenshot(
    temp_path: PathBuf,
    crop: CropRect,
    annotations: Vec<AnnotationOp>,
    action: ScreenshotExportAction,
) -> Result<Option<PathBuf>, DaemonError> {
    let png_bytes =
        tokio::task::spawn_blocking(move || render_annotated_crop(&temp_path, crop, &annotations))
            .await
            .map_err(|err| DaemonError::Io {
                path: PathBuf::from("screenshot_render"),
                source: std::io::Error::other(err.to_string()),
            })??;

    let mut saved_path = None;
    if matches!(
        action,
        ScreenshotExportAction::SaveOnly | ScreenshotExportAction::SaveAndCopy
    ) {
        let dir = resolve_screenshots_dir().await;
        fs::create_dir_all(&dir).map_err(|source| DaemonError::Io {
            path: dir.clone(),
            source,
        })?;
        let filename = build_timestamp_filename().await;
        let dest = dir.join(filename);
        fs::write(&dest, &png_bytes).map_err(|source| DaemonError::Io {
            path: dest.clone(),
            source,
        })?;
        saved_path = Some(dest);
    }

    if matches!(
        action,
        ScreenshotExportAction::CopyOnly | ScreenshotExportAction::SaveAndCopy
    ) {
        copy_png_to_clipboard(&png_bytes).await;
    }

    Ok(saved_path)
}

pub fn cleanup_temp_capture(path: &Path) {
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

async fn detect_focused_hyprland_output() -> Option<String> {
    let output = Command::new("hyprctl")
        .args(["-j", "monitors"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let parsed: Value = serde_json::from_slice(&output.stdout).ok()?;
    let monitors = parsed.as_array()?;
    for monitor in monitors {
        if monitor.get("focused").and_then(Value::as_bool) == Some(true)
            && let Some(name) = monitor.get("name").and_then(Value::as_str)
            && !name.is_empty()
        {
            return Some(name.to_owned());
        }
    }
    monitors
        .first()
        .and_then(|m| m.get("name"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

async fn resolve_screenshots_dir() -> PathBuf {
    if let Ok(output) = Command::new("xdg-user-dir")
        .arg("PICTURES")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        && output.status.success()
    {
        let raw = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !raw.is_empty() {
            return PathBuf::from(raw).join("Screenshots");
        }
    }

    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("Pictures")
        .join("Screenshots")
}

async fn build_timestamp_filename() -> String {
    if let Ok(output) = Command::new("date")
        .arg("+%Y%m%d_%H%M%S")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        && output.status.success()
    {
        let stamp = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !stamp.is_empty() {
            return format!("aether_{stamp}.png");
        }
    }
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("aether_{epoch}.png")
}

async fn copy_png_to_clipboard(png_bytes: &[u8]) {
    let Ok(mut child) = Command::new("wl-copy")
        .args(["--type", "image/png"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(png_bytes).await;
    }
    let _ = child.wait().await;
}
