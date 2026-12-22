use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

use aether_core::{XdgPaths, read_png_dimensions, render_annotated_crop, write_atomic};
use aether_protocol::{AnnotationOp, CropRect, ScreenshotExportAction, UiLanguage};
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::error::DaemonError;

pub const CAPTURE_OVERLAY_HIDE_MS: u64 = 180;
pub const MAX_ACTIVE_PINS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotCapabilities {
    pub ocr_available: bool,
    pub external_editor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenshotExportOutcome {
    Saved(PathBuf),
    Copied,
    Pinned {
        pin_path: PathBuf,
        width: u32,
        height: u32,
    },
    OcrCopied {
        char_count: usize,
        preview: String,
    },
    OcrUnavailable,
    OcrEmpty,
    EditorOpened {
        editor: String,
    },
    EditorUnavailable,
}

pub fn detect_screenshot_capabilities() -> ScreenshotCapabilities {
    let path_var = env::var("PATH").unwrap_or_default();
    detect_screenshot_capabilities_in_path(&path_var)
}

pub fn detect_screenshot_capabilities_in_path(path_var: &str) -> ScreenshotCapabilities {
    let ocr_available = find_executable_in_path("tesseract", path_var).is_some();
    let external_editor = ["satty", "swappy", "flameshot"]
        .into_iter()
        .find(|bin| find_executable_in_path(bin, path_var).is_some())
        .map(str::to_owned);
    ScreenshotCapabilities {
        ocr_available,
        external_editor,
    }
}

fn find_executable_in_path(binary: &str, path_var: &str) -> Option<PathBuf> {
    for dir in env::split_paths(path_var) {
        let candidate = dir.join(binary);
        if let Ok(meta) = fs::metadata(&candidate)
            && meta.is_file()
            && (meta.permissions().mode() & 0o111) != 0
        {
            return Some(candidate);
        }
    }
    None
}

pub fn clamp_crop_to_bounds(crop: CropRect, img_w: u32, img_h: u32) -> Option<CropRect> {
    if img_w == 0 || img_h == 0 || crop.x >= img_w || crop.y >= img_h {
        return None;
    }
    let width = crop.width.min(img_w.saturating_sub(crop.x));
    let height = crop.height.min(img_h.saturating_sub(crop.y));
    CropRect::new(crop.x, crop.y, width, height).ok()
}

pub fn load_last_region(xdg: &XdgPaths, img_w: u32, img_h: u32) -> Option<CropRect> {
    let raw = fs::read_to_string(xdg.last_screenshot_region_path()).ok()?;
    let crop: CropRect = serde_json::from_str(&raw).ok()?;
    clamp_crop_to_bounds(crop, img_w, img_h)
}

pub fn save_last_region(xdg: &XdgPaths, crop: CropRect) {
    if let Ok(encoded) = serde_json::to_vec(&crop) {
        let _ = write_atomic(&xdg.last_screenshot_region_path(), &encoded);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WindowCropGeometry {
    pub win_x: i64,
    pub win_y: i64,
    pub win_w: i64,
    pub win_h: i64,
    pub mon_x: i64,
    pub mon_y: i64,
    pub mon_w: f64,
    pub mon_h: f64,
    pub mon_scale: f64,
    pub img_w: u32,
    pub img_h: u32,
}

pub fn compute_monitor_relative_crop(geom: WindowCropGeometry) -> Option<CropRect> {
    if geom.win_w <= 0 || geom.win_h <= 0 || geom.img_w == 0 || geom.img_h == 0 {
        return None;
    }
    let safe_scale = if geom.mon_scale.is_finite() && geom.mon_scale > 0.1 {
        geom.mon_scale
    } else {
        1.0
    };
    let (scale_x, scale_y) = if geom.mon_w > 0.0 && geom.mon_h > 0.0 {
        let logical_w = geom.mon_w / safe_scale;
        let logical_h = geom.mon_h / safe_scale;
        (
            f64::from(geom.img_w) / logical_w,
            f64::from(geom.img_h) / logical_h,
        )
    } else {
        (safe_scale, safe_scale)
    };
    let rel_x = ((geom.win_x - geom.mon_x) as f64) * scale_x;
    let rel_y = ((geom.win_y - geom.mon_y) as f64) * scale_y;
    let rel_w = (geom.win_w as f64) * scale_x;
    let rel_h = (geom.win_h as f64) * scale_y;

    let max_w = f64::from(geom.img_w);
    let max_h = f64::from(geom.img_h);
    let x0 = rel_x.round().clamp(0.0, max_w);
    let y0 = rel_y.round().clamp(0.0, max_h);
    let x1 = (rel_x + rel_w).round().clamp(0.0, max_w);
    let y1 = (rel_y + rel_h).round().clamp(0.0, max_h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let x = round_to_u32(x0);
    let y = round_to_u32(y0);
    let w = round_to_u32(x1 - x0);
    let h = round_to_u32(y1 - y0);
    clamp_crop_to_bounds(CropRect::new(x, y, w, h).ok()?, geom.img_w, geom.img_h)
}

fn round_to_u32(val: f64) -> u32 {
    if !val.is_finite() || val <= 0.0 {
        return 0;
    }
    format!("{val:.0}").parse::<u32>().unwrap_or(0)
}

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

pub async fn detect_active_window_crop(img_w: u32, img_h: u32) -> Option<CropRect> {
    let win_out = Command::new("hyprctl")
        .args(["-j", "activewindow"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !win_out.status.success() {
        return None;
    }
    let win: Value = serde_json::from_slice(&win_out.stdout).ok()?;
    let at = win.get("at")?.as_array()?;
    let size = win.get("size")?.as_array()?;
    let win_x = at.first()?.as_i64()?;
    let win_y = at.get(1)?.as_i64()?;
    let win_w = size.first()?.as_i64()?;
    let win_h = size.get(1)?.as_i64()?;
    let win_mon_id = win.get("monitor").and_then(Value::as_i64);

    let mon_out = Command::new("hyprctl")
        .args(["-j", "monitors"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !mon_out.status.success() {
        return None;
    }
    let mons: Value = serde_json::from_slice(&mon_out.stdout).ok()?;
    let list = mons.as_array()?;
    let matched_mon = list
        .iter()
        .find(|m| win_mon_id.is_some() && m.get("id").and_then(Value::as_i64) == win_mon_id)
        .or_else(|| {
            list.iter()
                .find(|m| m.get("focused").and_then(Value::as_bool) == Some(true))
        })
        .or_else(|| list.first())?;

    let mon_x = matched_mon.get("x").and_then(Value::as_i64).unwrap_or(0);
    let mon_y = matched_mon.get("y").and_then(Value::as_i64).unwrap_or(0);
    let mon_w = matched_mon
        .get("width")
        .and_then(Value::as_f64)
        .unwrap_or(f64::from(img_w));
    let mon_h = matched_mon
        .get("height")
        .and_then(Value::as_f64)
        .unwrap_or(f64::from(img_h));
    let mon_scale = matched_mon
        .get("scale")
        .and_then(Value::as_f64)
        .unwrap_or(1.0);

    compute_monitor_relative_crop(WindowCropGeometry {
        win_x,
        win_y,
        win_w,
        win_h,
        mon_x,
        mon_y,
        mon_w,
        mon_h,
        mon_scale,
        img_w,
        img_h,
    })
}

pub struct ExportScreenshotRequest {
    pub session_id: u64,
    pub temp_path: PathBuf,
    pub crop: CropRect,
    pub annotations: Vec<AnnotationOp>,
    pub action: ScreenshotExportAction,
    pub ui_lang: UiLanguage,
}

pub async fn export_annotated_screenshot(
    req: ExportScreenshotRequest,
) -> Result<ScreenshotExportOutcome, DaemonError> {
    let temp_path = req.temp_path;
    let crop = req.crop;
    let annotations = req.annotations;
    let png_bytes =
        tokio::task::spawn_blocking(move || render_annotated_crop(&temp_path, crop, &annotations))
            .await
            .map_err(|err| DaemonError::Io {
                path: PathBuf::from("screenshot_render"),
                source: std::io::Error::other(err.to_string()),
            })??;

    match req.action {
        ScreenshotExportAction::CopyOnly => {
            copy_png_to_clipboard(&png_bytes).await;
            Ok(ScreenshotExportOutcome::Copied)
        }
        ScreenshotExportAction::SaveOnly => {
            let saved = save_screenshot_png(&png_bytes).await?;
            Ok(ScreenshotExportOutcome::Saved(saved))
        }
        ScreenshotExportAction::SaveAndCopy => {
            let saved = save_screenshot_png(&png_bytes).await?;
            copy_png_to_clipboard(&png_bytes).await;
            Ok(ScreenshotExportOutcome::Saved(saved))
        }
        ScreenshotExportAction::Pin => {
            let pin_path = PathBuf::from(format!("/tmp/aether-pin-{}.png", req.session_id));
            write_atomic(&pin_path, &png_bytes)?;
            Ok(ScreenshotExportOutcome::Pinned {
                pin_path,
                width: crop.width,
                height: crop.height,
            })
        }
        ScreenshotExportAction::Ocr => {
            Ok(run_ocr_tesseract(&png_bytes, req.session_id, req.ui_lang).await)
        }
        ScreenshotExportAction::OpenExternalEditor => {
            Ok(launch_external_editor(&png_bytes, req.session_id).await)
        }
    }
}

async fn save_screenshot_png(png_bytes: &[u8]) -> Result<PathBuf, DaemonError> {
    let dir = resolve_screenshots_dir().await;
    fs::create_dir_all(&dir).map_err(|source| DaemonError::Io {
        path: dir.clone(),
        source,
    })?;
    let filename = build_timestamp_filename().await;
    let dest = dir.join(filename);
    write_atomic(&dest, png_bytes)?;
    Ok(dest)
}

pub async fn copy_png_file_to_clipboard(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    copy_png_to_clipboard(&bytes).await;
    true
}

async fn run_ocr_tesseract(
    png_bytes: &[u8],
    session_id: u64,
    ui_lang: UiLanguage,
) -> ScreenshotExportOutcome {
    let caps = detect_screenshot_capabilities();
    if !caps.ocr_available {
        return ScreenshotExportOutcome::OcrUnavailable;
    }
    let tmp_path = PathBuf::from(format!("/tmp/aether-ocr-{session_id}.png"));
    if write_atomic(&tmp_path, png_bytes).is_err() {
        cleanup_temp_capture(&tmp_path);
        return ScreenshotExportOutcome::OcrEmpty;
    }
    let lang = resolve_tesseract_lang(ui_lang).await;
    let output = Command::new("tesseract")
        .arg(&tmp_path)
        .arg("stdout")
        .args(["-l", &lang])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await;
    cleanup_temp_capture(&tmp_path);

    let Ok(out) = output else {
        return ScreenshotExportOutcome::OcrUnavailable;
    };
    if !out.status.success() {
        return ScreenshotExportOutcome::OcrEmpty;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if text.is_empty() {
        return ScreenshotExportOutcome::OcrEmpty;
    }
    copy_text_to_clipboard(&text).await;
    let preview: String = text.chars().take(90).collect();
    let char_count = text.chars().count();
    ScreenshotExportOutcome::OcrCopied {
        char_count,
        preview,
    }
}

async fn resolve_tesseract_lang(ui_lang: UiLanguage) -> String {
    let preferred = match ui_lang {
        UiLanguage::EsLatam | UiLanguage::EsSpain => "spa",
        UiLanguage::De => "deu",
        UiLanguage::Fr => "fra",
        UiLanguage::It => "ita",
        UiLanguage::Pt => "por",
        UiLanguage::En | UiLanguage::Qu => "eng",
    };
    let Ok(out) = Command::new("tesseract")
        .arg("--list-langs")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
    else {
        return "eng".to_owned();
    };
    let listing = String::from_utf8_lossy(&out.stdout);
    let has_pref = listing.lines().any(|line| line.trim() == preferred);
    let has_eng = listing.lines().any(|line| line.trim() == "eng");
    if has_pref && has_eng && preferred != "eng" {
        format!("{preferred}+eng")
    } else if has_pref {
        preferred.to_owned()
    } else {
        "eng".to_owned()
    }
}

async fn launch_external_editor(png_bytes: &[u8], session_id: u64) -> ScreenshotExportOutcome {
    let path_var = env::var("PATH").unwrap_or_default();
    let has_satty = find_executable_in_path("satty", &path_var).is_some();
    let has_swappy = find_executable_in_path("swappy", &path_var).is_some();
    let has_flameshot = find_executable_in_path("flameshot", &path_var).is_some();

    if has_satty || has_swappy {
        let edit_path = PathBuf::from(format!("/tmp/aether-edit-{session_id}.png"));
        if write_atomic(&edit_path, png_bytes).is_err() {
            cleanup_temp_capture(&edit_path);
            return ScreenshotExportOutcome::EditorUnavailable;
        }
        let (bin, args): (&str, Vec<String>) = if has_satty {
            (
                "satty",
                vec!["-f".to_owned(), edit_path.to_string_lossy().into_owned()],
            )
        } else {
            (
                "swappy",
                vec!["-f".to_owned(), edit_path.to_string_lossy().into_owned()],
            )
        };
        let Ok(mut child) = Command::new(bin)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            cleanup_temp_capture(&edit_path);
            return ScreenshotExportOutcome::EditorUnavailable;
        };
        tokio::spawn(async move {
            let _ = child.wait().await;
            cleanup_temp_capture(&edit_path);
        });
        return ScreenshotExportOutcome::EditorOpened {
            editor: bin.to_owned(),
        };
    }

    if has_flameshot
        && Command::new("flameshot")
            .arg("gui")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    {
        return ScreenshotExportOutcome::EditorOpened {
            editor: "flameshot".to_owned(),
        };
    }

    ScreenshotExportOutcome::EditorUnavailable
}

pub async fn crop_png_file_in_place(
    path: &Path,
    crop: CropRect,
) -> Result<(u32, u32), DaemonError> {
    let owned_path = path.to_path_buf();
    let png_bytes =
        tokio::task::spawn_blocking(move || render_annotated_crop(&owned_path, crop, &[]))
            .await
            .map_err(|err| DaemonError::Io {
                path: PathBuf::from("screenshot_crop"),
                source: std::io::Error::other(err.to_string()),
            })??;
    write_atomic(path, &png_bytes)?;
    Ok((crop.width, crop.height))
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

    env::var("HOME")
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

async fn copy_text_to_clipboard(text: &str) {
    let Ok(mut child) = Command::new("wl-copy")
        .args(["--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes()).await;
    }
    let _ = child.wait().await;
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn compute_monitor_relative_crop_maps_scaled_window_into_bounds() {
        let crop = compute_monitor_relative_crop(WindowCropGeometry {
            win_x: 1930,
            win_y: 50,
            win_w: 800,
            win_h: 600,
            mon_x: 1920,
            mon_y: 0,
            mon_w: 2560.0,
            mon_h: 1440.0,
            mon_scale: 1.25,
            img_w: 2560,
            img_h: 1440,
        });
        assert_eq!(crop, CropRect::new(13, 63, 1000, 750).ok());
    }

    #[test]
    fn last_region_persists_atomically_and_clamps_to_capture_bounds()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let saved = CropRect::new(100, 50, 900, 600)?;
        save_last_region(&xdg, saved);

        let exact = load_last_region(&xdg, 1920, 1080);
        assert_eq!(exact, Some(saved));

        let clamped = load_last_region(&xdg, 800, 600);
        assert_eq!(clamped, CropRect::new(100, 50, 700, 550).ok());

        assert_eq!(load_last_region(&xdg, 80, 80), None);
        Ok(())
    }

    #[test]
    fn detect_capabilities_finds_executables_without_spawning()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let bin = dir.path().join("bin");
        fs::create_dir_all(&bin)?;
        let swappy = bin.join("swappy");
        fs::write(&swappy, b"#!/bin/sh\n")?;
        fs::set_permissions(&swappy, fs::Permissions::from_mode(0o755))?;
        let caps = detect_screenshot_capabilities_in_path(&bin.to_string_lossy());
        assert!(!caps.ocr_available);
        assert_eq!(caps.external_editor.as_deref(), Some("swappy"));
        Ok(())
    }
}
