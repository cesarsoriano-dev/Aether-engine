use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aether_core::{XdgPaths, read_png_dimensions, render_annotated_crop, write_atomic};
use aether_protocol::{AnnotationOp, CropRect, ScreenshotExportAction, UiLanguage};
use serde_json::Value;
use tokio::process::Command;

use crate::error::DaemonError;

pub const CAPTURE_OVERLAY_HIDE_MS: u64 = 250;
pub const MAX_CAPTURE_OVERLAY_HIDE_MS: u64 = 500;
pub const GRIM_CAPTURE_TIMEOUT: Duration = Duration::from_secs(10);
pub const MAX_ACTIVE_PINS: usize = 8;

#[derive(Clone, Default)]
pub struct CaptureInFlightFlag(Arc<AtomicBool>);

impl CaptureInFlightFlag {
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn try_acquire(&self) -> Option<CaptureInFlightGuard> {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| CaptureInFlightGuard(Arc::clone(&self.0)))
    }
}

pub struct CaptureInFlightGuard(Arc<AtomicBool>);

impl Drop for CaptureInFlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[must_use]
pub const fn resolve_capture_settle_ms(bar_possibly_visible: bool, settle_ms: u64) -> u64 {
    if !bar_possibly_visible {
        return 0;
    }
    if settle_ms > MAX_CAPTURE_OVERLAY_HIDE_MS {
        MAX_CAPTURE_OVERLAY_HIDE_MS
    } else {
        settle_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotCapabilities {
    pub grim_available: bool,
    pub slurp_available: bool,
    pub clipboard_available: bool,
    pub ocr_available: bool,
    pub external_editor: Option<String>,
    pub external_editors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenshotExportOutcome {
    Saved(PathBuf),
    SavedCopyFailed(PathBuf),
    Copied,
    ClipboardUnavailable,
    Pinned {
        pin_path: PathBuf,
        width: u32,
        height: u32,
    },
    OcrCopied {
        char_count: usize,
        preview: String,
    },
    OcrClipboardUnavailable {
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
    let grim_available = find_executable_in_path("grim", path_var).is_some();
    let slurp_available = find_executable_in_path("slurp", path_var).is_some();
    let clipboard_available = find_executable_in_path("wl-copy", path_var).is_some();
    let ocr_available = find_executable_in_path("tesseract", path_var).is_some();
    let external_editors: Vec<String> = ["satty", "swappy", "flameshot"]
        .into_iter()
        .filter(|bin| find_executable_in_path(bin, path_var).is_some())
        .map(str::to_owned)
        .collect();
    let external_editor = external_editors.first().cloned();
    ScreenshotCapabilities {
        grim_available,
        slurp_available,
        clipboard_available,
        ocr_available,
        external_editor,
        external_editors,
    }
}

pub(crate) fn find_executable_in_path(binary: &str, path_var: &str) -> Option<PathBuf> {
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

pub fn save_last_region_if_meaningful(xdg: &XdgPaths, crop: CropRect, img_w: u32, img_h: u32) {
    let has_existing = xdg.last_screenshot_region_path().is_file();
    if should_update_last_region(crop, img_w, img_h, has_existing) {
        save_last_region(xdg, crop);
    }
}

pub const fn should_update_last_region(
    crop: CropRect,
    img_w: u32,
    img_h: u32,
    has_existing: bool,
) -> bool {
    let is_subregion = crop.x > 0 || crop.y > 0 || crop.width < img_w || crop.height < img_h;
    is_subregion || !has_existing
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
    if crate::display_backend::detect_display_backend_from_env()
        == Some(crate::display_backend::DisplayBackendKind::X11)
    {
        let backend = crate::display_backend::build_display_backend(
            crate::display_backend::DisplayBackendKind::X11,
        );
        let plan = backend.plan_screenshot(
            &temp_path,
            &crate::display_backend::ScreenshotMode::FullScreen,
        )?;
        crate::display_backend::execute_command_plan(&plan, GRIM_CAPTURE_TIMEOUT)
            .await
            .inspect_err(|_| cleanup_temp_capture(&temp_path))?;
        let (width, height) = read_png_dimensions(&temp_path)?;
        return Ok((temp_path, width, height));
    }
    let focused_output = detect_focused_output().await;

    let grim_ok = try_capture_with_grim(&temp_path, focused_output.as_deref()).await;
    if !grim_ok {
        let portal_ok = try_capture_with_xdg_portal(&temp_path, session_id).await;
        if !portal_ok {
            cleanup_temp_capture(&temp_path);
            return Err(DaemonError::Io {
                path: temp_path,
                source: std::io::Error::other(
                    "capture unavailable: install grim (or enable xdg-desktop-portal)",
                ),
            });
        }
    }

    let (width, height) = read_png_dimensions(&temp_path)?;
    Ok((temp_path, width, height))
}

async fn try_capture_with_grim(temp_path: &Path, output_name: Option<&str>) -> bool {
    if let Some(name) = output_name
        && run_grim_command(Some(name), temp_path).await
    {
        return true;
    }

    run_grim_command(None, temp_path).await
}

async fn run_grim_command(output_name: Option<&str>, temp_path: &Path) -> bool {
    let mut cmd = Command::new("grim");
    if let Some(name) = output_name {
        cmd.args(["-o", name]);
    }
    cmd.arg(temp_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    matches!(
        tokio::time::timeout(GRIM_CAPTURE_TIMEOUT, cmd.status()).await,
        Ok(Ok(status)) if status.success() && temp_path.is_file()
    )
}

pub fn parse_portal_screenshot_uri(monitor_output: &str) -> Option<PathBuf> {
    let idx = monitor_output.find("file://")?;
    let tail = &monitor_output[idx + "file://".len()..];
    let end = tail
        .find(['\'', '"', ',', ')', '}', '\n', '\r'])
        .unwrap_or(tail.len());
    let encoded = &tail[..end];
    if encoded.is_empty() {
        return None;
    }
    let decoded = percent_decode_path(encoded);
    Some(PathBuf::from(decoded))
}

fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_nibble(ch: u8) -> Option<u8> {
    match ch {
        b'0'..=b'9' => Some(ch - b'0'),
        b'a'..=b'f' => Some(ch - b'a' + 10),
        b'A'..=b'F' => Some(ch - b'A' + 10),
        _ => None,
    }
}

async fn try_capture_with_xdg_portal(temp_path: &Path, session_id: u64) -> bool {
    let token = format!("aether_shot_{session_id}");
    let mut monitor = match Command::new("gdbus")
        .args([
            "monitor",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return false,
    };

    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    let options = format!("{{'handle_token': <'{token}'>, 'interactive': <false>}}");
    let call_ok = matches!(
        tokio::time::timeout(
            GRIM_CAPTURE_TIMEOUT,
            Command::new("gdbus")
                .args([
                    "call",
                    "--session",
                    "--dest",
                    "org.freedesktop.portal.Desktop",
                    "--object-path",
                    "/org/freedesktop/portal/desktop",
                    "--method",
                    "org.freedesktop.portal.Screenshot.Screenshot",
                    "",
                    &options,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .status(),
        )
        .await,
        Ok(Ok(status)) if status.success()
    );
    if !call_ok {
        let _ = monitor.kill().await;
        return false;
    }

    let Some(stdout) = monitor.stdout.take() else {
        let _ = monitor.kill().await;
        return false;
    };

    let wait_result = tokio::time::timeout(std::time::Duration::from_secs(12), async move {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if line.contains("file://")
                && let Some(src_path) = parse_portal_screenshot_uri(&line)
            {
                return Some(src_path);
            }
        }
        None
    })
    .await;

    let _ = monitor.kill().await;
    let Ok(Some(src_path)) = wait_result else {
        return false;
    };
    let copied = fs::copy(&src_path, temp_path).is_ok();
    if src_path.starts_with("/tmp") || src_path.to_string_lossy().contains("Screenshot") {
        let _ = fs::remove_file(&src_path);
    }
    copied && temp_path.is_file()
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
            if copy_png_to_clipboard(&png_bytes).await {
                Ok(ScreenshotExportOutcome::Copied)
            } else {
                Ok(ScreenshotExportOutcome::ClipboardUnavailable)
            }
        }
        ScreenshotExportAction::SaveOnly => {
            let saved = save_screenshot_png(&png_bytes).await?;
            Ok(ScreenshotExportOutcome::Saved(saved))
        }
        ScreenshotExportAction::SaveAndCopy => {
            let saved = save_screenshot_png(&png_bytes).await?;
            if copy_png_to_clipboard(&png_bytes).await {
                Ok(ScreenshotExportOutcome::Saved(saved))
            } else {
                Ok(ScreenshotExportOutcome::SavedCopyFailed(saved))
            }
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
    copy_png_to_clipboard(&bytes).await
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
    let preview: String = text.chars().take(90).collect();
    let char_count = text.chars().count();
    if copy_text_to_clipboard(&text).await {
        ScreenshotExportOutcome::OcrCopied {
            char_count,
            preview,
        }
    } else {
        ScreenshotExportOutcome::OcrClipboardUnavailable { preview }
    }
}

pub(crate) async fn resolve_tesseract_lang(ui_lang: UiLanguage) -> String {
    let preferred = match ui_lang {
        UiLanguage::EsLatam | UiLanguage::EsSpain => "spa",
        UiLanguage::De => "deu",
        UiLanguage::Fr => "fra",
        UiLanguage::It => "ita",
        UiLanguage::Pt => "por",
        UiLanguage::Ja => "jpn",
        UiLanguage::ZhCn => "chi_sim",
        UiLanguage::Ko => "kor",
        UiLanguage::Ru => "rus",
        UiLanguage::Pl => "pol",
        UiLanguage::Tr => "tur",
        UiLanguage::Ar => "ara",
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

async fn detect_focused_output() -> Option<String> {
    if let Some(hypr_out) = detect_focused_hyprland_output().await {
        return Some(hypr_out);
    }
    detect_focused_niri_output().await
}

async fn detect_focused_niri_output() -> Option<String> {
    let output = Command::new("niri")
        .args(["msg", "-j", "focused-output"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let parsed: Value = serde_json::from_slice(&output.stdout).ok()?;
    parsed
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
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

async fn copy_png_to_clipboard(png_bytes: &[u8]) -> bool {
    let kind = crate::display_backend::detect_display_backend_from_env()
        .unwrap_or(crate::display_backend::DisplayBackendKind::Wayland);
    let backend = crate::display_backend::build_display_backend(kind);
    let Ok(plan) = backend.plan_clipboard_copy("image/png") else {
        return false;
    };
    crate::display_backend::execute_command_plan_with_stdin(
        &plan,
        png_bytes,
        crate::display_backend::DISPLAY_COMMAND_TIMEOUT,
    )
    .await
    .is_ok()
}

pub(crate) async fn copy_text_to_clipboard(text: &str) -> bool {
    let kind = crate::display_backend::detect_display_backend_from_env()
        .unwrap_or(crate::display_backend::DisplayBackendKind::Wayland);
    let backend = crate::display_backend::build_display_backend(kind);
    let Ok(plan) = backend.plan_clipboard_copy("text/plain;charset=utf-8") else {
        return false;
    };
    crate::display_backend::execute_command_plan_with_stdin(
        &plan,
        text.as_bytes(),
        crate::display_backend::DISPLAY_COMMAND_TIMEOUT,
    )
    .await
    .is_ok()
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
        assert!(!caps.grim_available);
        assert!(!caps.clipboard_available);
        assert_eq!(caps.external_editor.as_deref(), Some("swappy"));
        assert_eq!(caps.external_editors, vec!["swappy".to_owned()]);
        Ok(())
    }

    #[test]
    fn parses_portal_screenshot_file_uri_and_decodes_spaces() {
        let raw = "('/org/freedesktop/portal/desktop/request/1_2/t', {'response': <uint32 0>, 'results': <{'uri': <'file:///tmp/My%20Shot.png'>}>})";
        assert_eq!(
            parse_portal_screenshot_uri(raw),
            Some(PathBuf::from("/tmp/My Shot.png"))
        );
    }

    #[test]
    fn last_region_never_clobbered_by_full_screen_when_subregion_exists()
    -> Result<(), Box<dyn std::error::Error>> {
        let full = CropRect::new(0, 0, 1920, 1080)?;
        let sub = CropRect::new(100, 100, 400, 300)?;
        assert!(should_update_last_region(full, 1920, 1080, false));
        assert!(!should_update_last_region(full, 1920, 1080, true));
        assert!(should_update_last_region(sub, 1920, 1080, true));
        Ok(())
    }

    #[test]
    fn capture_in_flight_flag_blocks_overlap_and_releases_on_drop() {
        let flag = CaptureInFlightFlag::new();
        assert!(!flag.is_active());
        let first = flag.try_acquire();
        assert!(first.is_some());
        assert!(flag.is_active());
        assert!(flag.try_acquire().is_none());
        drop(first);
        assert!(!flag.is_active());
        let second = flag.try_acquire();
        assert!(second.is_some());
        assert!(flag.is_active());
        drop(second);
        assert!(!flag.is_active());
    }

    #[test]
    fn resolve_capture_settle_ms_bounds_and_skips_when_hidden() {
        assert_eq!(resolve_capture_settle_ms(false, CAPTURE_OVERLAY_HIDE_MS), 0);
        assert_eq!(
            resolve_capture_settle_ms(true, CAPTURE_OVERLAY_HIDE_MS),
            CAPTURE_OVERLAY_HIDE_MS
        );
        assert_eq!(
            resolve_capture_settle_ms(true, MAX_CAPTURE_OVERLAY_HIDE_MS + 1000),
            MAX_CAPTURE_OVERLAY_HIDE_MS
        );
        let settle = resolve_capture_settle_ms(true, CAPTURE_OVERLAY_HIDE_MS);
        assert!((200..=MAX_CAPTURE_OVERLAY_HIDE_MS).contains(&settle));
    }
}
