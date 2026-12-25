use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

pub const RECORDER_MIN_DURATION_SECS: u32 = 5;
pub const RECORDER_DEFAULT_DURATION_SECS: u32 = 60;
pub const RECORDER_MAX_DURATION_SECS: u32 = 300;
pub const LIVE_WALLPAPER_MAX_BYTES: u64 = 150 * 1024 * 1024;
pub const DEFAULT_VAAPI_RENDER_NODE: &str = "/dev/dri/renderD128";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecorderBackend {
    GpuScreenRecorder,
    WfRecorder,
    Unavailable,
}

impl RecorderBackend {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GpuScreenRecorder => "gpu-screen-recorder",
            Self::WfRecorder => "wf-recorder",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuEncoderKind {
    Nvenc,
    Vaapi,
    Software,
}

impl GpuEncoderKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nvenc => "nvenc",
            Self::Vaapi => "vaapi",
            Self::Software => "software",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecorderLaunchPlan {
    pub backend: RecorderBackend,
    pub encoder: GpuEncoderKind,
    pub program: String,
    pub args: Vec<String>,
    pub output_path: PathBuf,
    pub target: String,
    pub max_duration_secs: u32,
}

#[must_use]
pub const fn select_recorder_backend(has_gsr: bool, has_wf_recorder: bool) -> RecorderBackend {
    if has_gsr {
        RecorderBackend::GpuScreenRecorder
    } else if has_wf_recorder {
        RecorderBackend::WfRecorder
    } else {
        RecorderBackend::Unavailable
    }
}

#[must_use]
pub const fn select_gpu_encoder(has_nvidia: bool, has_vaapi_node: bool) -> GpuEncoderKind {
    if has_nvidia {
        GpuEncoderKind::Nvenc
    } else if has_vaapi_node {
        GpuEncoderKind::Vaapi
    } else {
        GpuEncoderKind::Software
    }
}

#[must_use]
pub fn clamp_recording_duration(requested: u32) -> u32 {
    if requested == 0 {
        RECORDER_DEFAULT_DURATION_SECS
    } else {
        requested.clamp(RECORDER_MIN_DURATION_SECS, RECORDER_MAX_DURATION_SECS)
    }
}

#[must_use]
pub fn normalize_recording_target(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "region" => "region",
        "window" | "focused" => "window",
        _ => "screen",
    }
}

#[must_use]
pub fn validate_capture_geometry(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let (origin, size) = trimmed.split_once(' ')?;
    let (x, y) = origin.split_once(',')?;
    let (w, h) = size.split_once('x')?;
    let xv: u32 = x.parse().ok()?;
    let yv: u32 = y.parse().ok()?;
    let wv: u32 = w.parse().ok()?;
    let hv: u32 = h.parse().ok()?;
    if wv == 0 || hv == 0 || wv > 16_384 || hv > 16_384 {
        return None;
    }
    Some(format!("{xv},{yv} {wv}x{hv}"))
}

pub fn build_recorder_launch_plan(
    backend: RecorderBackend,
    encoder: GpuEncoderKind,
    raw_target: &str,
    geometry: Option<&str>,
    output_path: PathBuf,
    requested_duration: u32,
) -> Result<RecorderLaunchPlan, CoreError> {
    let target = normalize_recording_target(raw_target);
    let max_duration_secs = clamp_recording_duration(requested_duration);
    let safe_geom =
        match geometry {
            Some(raw) => Some(validate_capture_geometry(raw).ok_or_else(|| {
                CoreError::CatalogError(format!("invalid capture geometry '{raw}'"))
            })?),
            None => None,
        };

    let out_str = output_path.display().to_string();
    match backend {
        RecorderBackend::GpuScreenRecorder => {
            let capture_target = if target == "window" {
                "focused"
            } else {
                "screen"
            };
            let args = vec![
                "-w".to_owned(),
                capture_target.to_owned(),
                "-f".to_owned(),
                "60".to_owned(),
                "-k".to_owned(),
                "h264".to_owned(),
                "-o".to_owned(),
                out_str,
            ];
            Ok(RecorderLaunchPlan {
                backend,
                encoder,
                program: "gpu-screen-recorder".to_owned(),
                args,
                output_path,
                target: target.to_owned(),
                max_duration_secs,
            })
        }
        RecorderBackend::WfRecorder => {
            let mut args: Vec<String> = Vec::new();
            if let Some(geom) = safe_geom {
                args.push("-g".to_owned());
                args.push(geom);
            }
            match encoder {
                GpuEncoderKind::Vaapi => {
                    args.extend([
                        "-c".to_owned(),
                        "h264_vaapi".to_owned(),
                        "-d".to_owned(),
                        DEFAULT_VAAPI_RENDER_NODE.to_owned(),
                    ]);
                }
                GpuEncoderKind::Nvenc => {
                    args.extend(["-c".to_owned(), "h264_nvenc".to_owned()]);
                }
                GpuEncoderKind::Software => {
                    args.extend(["-c".to_owned(), "libx264".to_owned()]);
                }
            }
            args.push("-f".to_owned());
            args.push(out_str);
            Ok(RecorderLaunchPlan {
                backend,
                encoder,
                program: "wf-recorder".to_owned(),
                args,
                output_path,
                target: target.to_owned(),
                max_duration_secs,
            })
        }
        RecorderBackend::Unavailable => Err(CoreError::CatalogError(
            "no Wayland recorder available (install gpu-screen-recorder or wf-recorder)".to_owned(),
        )),
    }
}

#[must_use]
pub fn build_live_wallpaper_webp_args(
    input_video: &Path,
    output_tmp_webp: &Path,
    fps: u8,
    max_width: u16,
) -> Vec<String> {
    let safe_fps = fps.clamp(10, 30);
    let safe_w = max_width.clamp(640, 1920);
    let filter = format!("fps={safe_fps},scale={safe_w}:-1:flags=lanczos");
    vec![
        "-y".to_owned(),
        "-i".to_owned(),
        input_video.display().to_string(),
        "-vf".to_owned(),
        filter,
        "-vcodec".to_owned(),
        "libwebp".to_owned(),
        "-lossless".to_owned(),
        "0".to_owned(),
        "-compression_level".to_owned(),
        "4".to_owned(),
        "-q:v".to_owned(),
        "72".to_owned(),
        "-loop".to_owned(),
        "0".to_owned(),
        "-an".to_owned(),
        "-vsync".to_owned(),
        "0".to_owned(),
        output_tmp_webp.display().to_string(),
    ]
}

pub fn validate_live_wallpaper_size(path: &Path) -> Result<u64, CoreError> {
    let meta = fs::metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let size = meta.len();
    if size == 0 || size > LIVE_WALLPAPER_MAX_BYTES {
        return Err(CoreError::CatalogError(format!(
            "live wallpaper WebP size {size} bytes exceeds theme limit ({LIVE_WALLPAPER_MAX_BYTES} bytes)"
        )));
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_backends_encoders_and_builds_safe_launch_plans()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            select_recorder_backend(true, true),
            RecorderBackend::GpuScreenRecorder
        );
        assert_eq!(
            select_recorder_backend(false, true),
            RecorderBackend::WfRecorder
        );
        assert_eq!(
            select_recorder_backend(false, false),
            RecorderBackend::Unavailable
        );
        assert_eq!(select_gpu_encoder(true, true), GpuEncoderKind::Nvenc);
        assert_eq!(select_gpu_encoder(false, true), GpuEncoderKind::Vaapi);
        assert_eq!(select_gpu_encoder(false, false), GpuEncoderKind::Software);

        assert_eq!(
            validate_capture_geometry("100,200 1280x720").as_deref(),
            Some("100,200 1280x720")
        );
        assert_eq!(validate_capture_geometry("0,0 100x100; rm -rf /"), None);

        let wf_plan = build_recorder_launch_plan(
            RecorderBackend::WfRecorder,
            GpuEncoderKind::Vaapi,
            "region",
            Some("10,20 1920x1080"),
            PathBuf::from("/tmp/out.mp4"),
            999,
        )?;
        assert_eq!(wf_plan.program, "wf-recorder");
        assert_eq!(wf_plan.max_duration_secs, RECORDER_MAX_DURATION_SECS);
        assert!(wf_plan.args.contains(&"h264_vaapi".to_owned()));
        assert!(wf_plan.args.contains(&"10,20 1920x1080".to_owned()));

        let gsr_plan = build_recorder_launch_plan(
            RecorderBackend::GpuScreenRecorder,
            GpuEncoderKind::Nvenc,
            "window",
            None,
            PathBuf::from("/tmp/out.mp4"),
            0,
        )?;
        assert_eq!(gsr_plan.program, "gpu-screen-recorder");
        assert_eq!(gsr_plan.max_duration_secs, RECORDER_DEFAULT_DURATION_SECS);
        assert!(gsr_plan.args.contains(&"focused".to_owned()));

        let webp_args = build_live_wallpaper_webp_args(
            Path::new("/tmp/in.mp4"),
            Path::new("/tmp/out.tmp.webp"),
            24,
            1920,
        );
        assert!(webp_args.contains(&"libwebp".to_owned()));
        assert!(webp_args.contains(&"fps=24,scale=1920:-1:flags=lanczos".to_owned()));

        let tmp = tempfile::tempdir()?;
        let ok_file = tmp.path().join("ok.webp");
        fs::write(&ok_file, b"RIFF0000WEBP")?;
        assert_eq!(validate_live_wallpaper_size(&ok_file)?, 12);
        Ok(())
    }
}
