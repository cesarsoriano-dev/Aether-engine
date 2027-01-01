use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aether_protocol::MonitorName;

use crate::pause_engine::{
    MonitorActivityState, PowerProfile, SessionLockState, SmartPauseEngine, WallpaperPlayback,
};

pub const X11_EGL_WALLPAPER_BIN: &str = "aether-x11-wallpaper";
pub const MAX_X11_WALLPAPER_FPS: u32 = 60;
pub const DEFAULT_X11_WALLPAPER_FPS: u32 = 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum X11WallpaperGameMode {
    #[default]
    Inactive,
    Active,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum X11WallpaperRenderState {
    Playing {
        target_fps: u32,
    },
    #[default]
    PausedZeroIdle,
}

impl X11WallpaperRenderState {
    #[must_use]
    pub const fn target_fps(self) -> u32 {
        match self {
            Self::Playing { target_fps } => target_fps,
            Self::PausedZeroIdle => 0,
        }
    }

    #[must_use]
    pub const fn is_zero_idle(self) -> bool {
        matches!(self, Self::PausedZeroIdle)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11WallpaperPlan {
    pub display: String,
    pub asset_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub target_fps: u32,
    pub program: &'static str,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum X11WallpaperError {
    #[error("missing DISPLAY environment variable")]
    MissingDisplay,
    #[error("invalid X11 wallpaper asset path: {0}")]
    InvalidAssetPath(String),
    #[error("invalid X11 wallpaper dimensions")]
    InvalidDimensions,
    #[error("X11 root wallpaper backend failed: {0}")]
    BackendFailed(String),
}

pub fn build_x11_wallpaper_plan(
    display: Option<&str>,
    asset_path: &Path,
    width: u32,
    height: u32,
    target_fps: u32,
) -> Result<X11WallpaperPlan, X11WallpaperError> {
    let clean_display = display
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .ok_or(X11WallpaperError::MissingDisplay)?;
    if width == 0 || height == 0 {
        return Err(X11WallpaperError::InvalidDimensions);
    }
    let asset_str = asset_path
        .to_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 256)
        .ok_or_else(|| X11WallpaperError::InvalidAssetPath("invalid asset path".to_owned()))?;
    if asset_str.starts_with('-')
        || asset_str.contains('\0')
        || asset_str.chars().any(char::is_control)
    {
        return Err(X11WallpaperError::InvalidAssetPath(
            "unsafe character in wallpaper asset path".to_owned(),
        ));
    }
    let clamped_fps = target_fps.clamp(1, MAX_X11_WALLPAPER_FPS);
    let args = vec![
        "--display".to_owned(),
        clean_display.to_owned(),
        "--egl-root".to_owned(),
        "--geometry".to_owned(),
        format!("{width}x{height}"),
        "--fps".to_owned(),
        clamped_fps.to_string(),
        "--asset".to_owned(),
        asset_str.to_owned(),
    ];
    Ok(X11WallpaperPlan {
        display: clean_display.to_owned(),
        asset_path: asset_path.to_path_buf(),
        width,
        height,
        target_fps: clamped_fps,
        program: X11_EGL_WALLPAPER_BIN,
        args,
    })
}

pub trait X11RootWallpaperBackend: Send {
    fn apply_render_state(
        &mut self,
        monitor: &MonitorName,
        state: X11WallpaperRenderState,
    ) -> Result<(), X11WallpaperError>;

    fn clear_root(&mut self) -> Result<(), X11WallpaperError>;
}

pub struct X11WallpaperController<B: X11RootWallpaperBackend> {
    backend: B,
    pause_engine: SmartPauseEngine,
    game_mode: X11WallpaperGameMode,
    target_fps: u32,
    applied: BTreeMap<MonitorName, X11WallpaperRenderState>,
}

impl<B: X11RootWallpaperBackend> X11WallpaperController<B> {
    #[must_use]
    pub fn new(backend: B, target_fps: u32) -> Self {
        Self {
            backend,
            pause_engine: SmartPauseEngine::new(),
            game_mode: X11WallpaperGameMode::Inactive,
            target_fps: target_fps.clamp(1, MAX_X11_WALLPAPER_FPS),
            applied: BTreeMap::new(),
        }
    }

    pub fn register_monitor(&mut self, monitor: MonitorName) -> Result<(), X11WallpaperError> {
        let _ = self.pause_engine.register_monitor(monitor.clone());
        self.sync_monitor(&monitor)
    }

    pub fn set_monitor_activity(
        &mut self,
        monitor: MonitorName,
        activity: MonitorActivityState,
    ) -> Result<(), X11WallpaperError> {
        let _ = self
            .pause_engine
            .set_monitor_activity(monitor.clone(), activity);
        self.sync_monitor(&monitor)
    }

    pub fn set_power_profile(&mut self, profile: PowerProfile) -> Result<(), X11WallpaperError> {
        let _ = self.pause_engine.set_power_profile(profile);
        self.sync_all_monitors()
    }

    pub fn set_session_lock(&mut self, lock: SessionLockState) -> Result<(), X11WallpaperError> {
        let _ = self.pause_engine.set_session_lock(lock);
        self.sync_all_monitors()
    }

    pub fn set_game_mode(&mut self, mode: X11WallpaperGameMode) -> Result<(), X11WallpaperError> {
        self.game_mode = mode;
        self.sync_all_monitors()
    }

    #[must_use]
    pub fn effective_render_state(&self, monitor: &MonitorName) -> X11WallpaperRenderState {
        if matches!(self.game_mode, X11WallpaperGameMode::Active) {
            return X11WallpaperRenderState::PausedZeroIdle;
        }
        match self.pause_engine.effective_playback(monitor) {
            WallpaperPlayback::Playing => X11WallpaperRenderState::Playing {
                target_fps: self.target_fps,
            },
            WallpaperPlayback::Paused => X11WallpaperRenderState::PausedZeroIdle,
        }
    }

    #[must_use]
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    fn sync_all_monitors(&mut self) -> Result<(), X11WallpaperError> {
        let monitors: Vec<MonitorName> = self.applied.keys().cloned().collect();
        for monitor in monitors {
            self.sync_monitor(&monitor)?;
        }
        Ok(())
    }

    fn sync_monitor(&mut self, monitor: &MonitorName) -> Result<(), X11WallpaperError> {
        let desired = self.effective_render_state(monitor);
        if self.applied.get(monitor) == Some(&desired) {
            return Ok(());
        }
        self.backend.apply_render_state(monitor, desired)?;
        self.applied.insert(monitor.clone(), desired);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11StaticWallpaperPlan {
    pub program: &'static str,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticWallpaperPlanOutcome {
    Planned(X11StaticWallpaperPlan),
    SkippedAnimated,
    NoToolAvailable,
}

fn sanitize_solid_hex(raw: &str) -> Result<String, X11WallpaperError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit) {
        Ok(trimmed.to_ascii_lowercase())
    } else {
        Err(X11WallpaperError::InvalidDimensions)
    }
}

fn is_animated_webm(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("webm"))
}

fn validate_static_wallpaper_path(path: &Path) -> Result<bool, X11WallpaperError> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| X11WallpaperError::InvalidDimensions)?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(X11WallpaperError::InvalidDimensions);
    }
    Ok(is_animated_webm(path))
}

pub fn plan_static_x11_wallpaper(
    image_path: Option<&Path>,
    bg_hex: &str,
    has_xwallpaper: bool,
    has_feh: bool,
    has_xsetroot: bool,
) -> Result<StaticWallpaperPlanOutcome, X11WallpaperError> {
    let solid = sanitize_solid_hex(bg_hex)?;
    if let Some(path) = image_path {
        if validate_static_wallpaper_path(path)? {
            return Ok(StaticWallpaperPlanOutcome::SkippedAnimated);
        }
        let path_str = path
            .to_str()
            .ok_or(X11WallpaperError::InvalidDimensions)?
            .to_owned();
        if has_xwallpaper {
            return Ok(StaticWallpaperPlanOutcome::Planned(
                X11StaticWallpaperPlan {
                    program: "xwallpaper",
                    args: vec!["--zoom".to_owned(), path_str],
                },
            ));
        }
        if has_feh {
            return Ok(StaticWallpaperPlanOutcome::Planned(
                X11StaticWallpaperPlan {
                    program: "feh",
                    args: vec!["--no-fehbg".to_owned(), "--bg-fill".to_owned(), path_str],
                },
            ));
        }
    }
    if has_xsetroot {
        return Ok(StaticWallpaperPlanOutcome::Planned(
            X11StaticWallpaperPlan {
                program: "xsetroot",
                args: vec!["-solid".to_owned(), solid],
            },
        ));
    }
    Ok(StaticWallpaperPlanOutcome::NoToolAvailable)
}

pub async fn execute_static_x11_wallpaper(
    plan: &X11StaticWallpaperPlan,
) -> Result<(), std::io::Error> {
    let mut cmd = tokio::process::Command::new(plan.program);
    cmd.args(&plan.args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let status = tokio::time::timeout(std::time::Duration::from_secs(3), cmd.status())
        .await
        .map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::TimedOut, "x11 wallpaper timed out")
        })??;
    if !status.success() {
        return Err(std::io::Error::other(format!(
            "{} exited with {status}",
            plan.program
        )));
    }
    Ok(())
}

fn tool_in_path(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| dir.join(name).is_file())
}

pub async fn apply_static_x11_wallpaper_from_env(image_path: Option<&Path>, bg_hex: &str) {
    let outcome = plan_static_x11_wallpaper(
        image_path,
        bg_hex,
        tool_in_path("xwallpaper"),
        tool_in_path("feh"),
        tool_in_path("xsetroot"),
    );
    match outcome {
        Ok(StaticWallpaperPlanOutcome::Planned(plan)) => {
            if let Err(err) = execute_static_x11_wallpaper(&plan).await {
                tracing::warn!(error = %err, program = plan.program, "static X11 wallpaper apply failed");
            }
        }
        Ok(StaticWallpaperPlanOutcome::SkippedAnimated) => {
            tracing::debug!("animated .webm skipped by static X11 wallpaper runtime");
        }
        Ok(StaticWallpaperPlanOutcome::NoToolAvailable) => {
            tracing::debug!("no static X11 wallpaper binary found (xwallpaper/feh/xsetroot)");
        }
        Err(_) => {
            tracing::warn!("rejected invalid static X11 wallpaper input");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockRootBackend {
        events: Vec<(String, X11WallpaperRenderState)>,
    }

    impl X11RootWallpaperBackend for MockRootBackend {
        fn apply_render_state(
            &mut self,
            monitor: &MonitorName,
            state: X11WallpaperRenderState,
        ) -> Result<(), X11WallpaperError> {
            self.events.push((monitor.as_str().to_owned(), state));
            Ok(())
        }

        fn clear_root(&mut self) -> Result<(), X11WallpaperError> {
            self.events.clear();
            Ok(())
        }
    }

    #[test]
    fn pauses_to_zero_fps_on_fullscreen_eco_and_gamemode_then_resumes()
    -> Result<(), Box<dyn std::error::Error>> {
        let dp1 = MonitorName::new("DP-1")?;
        let mut controller =
            X11WallpaperController::new(MockRootBackend::default(), DEFAULT_X11_WALLPAPER_FPS);

        controller.register_monitor(dp1.clone())?;
        assert_eq!(controller.effective_render_state(&dp1).target_fps(), 30);

        controller.set_monitor_activity(dp1.clone(), MonitorActivityState::FullscreenOrGame)?;
        assert!(controller.effective_render_state(&dp1).is_zero_idle());
        assert_eq!(controller.effective_render_state(&dp1).target_fps(), 0);

        controller.set_monitor_activity(dp1.clone(), MonitorActivityState::VisibleDesktop)?;
        assert_eq!(controller.effective_render_state(&dp1).target_fps(), 30);

        controller.set_power_profile(PowerProfile::BatteryEco)?;
        assert!(controller.effective_render_state(&dp1).is_zero_idle());

        controller.set_power_profile(PowerProfile::Standard)?;
        assert_eq!(controller.effective_render_state(&dp1).target_fps(), 30);

        controller.set_game_mode(X11WallpaperGameMode::Active)?;
        assert_eq!(controller.effective_render_state(&dp1).target_fps(), 0);

        controller.set_game_mode(X11WallpaperGameMode::Inactive)?;
        assert_eq!(controller.effective_render_state(&dp1).target_fps(), 30);

        controller.set_game_mode(X11WallpaperGameMode::Inactive)?;
        assert_eq!(controller.backend().events.len(), 7);
        Ok(())
    }

    #[test]
    fn degrades_gracefully_without_display_or_valid_dimensions() {
        let missing = build_x11_wallpaper_plan(None, Path::new("/tmp/wp.webm"), 1920, 1080, 30);
        assert_eq!(missing, Err(X11WallpaperError::MissingDisplay));

        let blank =
            build_x11_wallpaper_plan(Some("   "), Path::new("/tmp/wp.webm"), 1920, 1080, 30);
        assert_eq!(blank, Err(X11WallpaperError::MissingDisplay));

        let zero_dim = build_x11_wallpaper_plan(Some(":0"), Path::new("/tmp/wp.webm"), 0, 1080, 30);
        assert_eq!(zero_dim, Err(X11WallpaperError::InvalidDimensions));
    }

    #[test]
    fn builds_egl_root_plan_with_clamped_fps() -> Result<(), X11WallpaperError> {
        let plan =
            build_x11_wallpaper_plan(Some(":0"), Path::new("/opt/wp.webm"), 1920, 1080, 120)?;
        assert_eq!(plan.program, X11_EGL_WALLPAPER_BIN);
        assert_eq!(plan.target_fps, MAX_X11_WALLPAPER_FPS);
        assert!(plan.args.contains(&"--egl-root".to_owned()));
        Ok(())
    }

    #[test]
    fn static_wallpaper_prefers_xwallpaper_then_feh_then_xsetroot() -> Result<(), X11WallpaperError>
    {
        let tmp = tempfile::tempdir().map_err(|_| X11WallpaperError::InvalidDimensions)?;
        let img = tmp.path().join("wall.png");
        std::fs::write(&img, b"png").map_err(|_| X11WallpaperError::InvalidDimensions)?;

        let p1 = plan_static_x11_wallpaper(Some(&img), "#1a1b26", true, true, true)?;
        assert!(matches!(
            p1,
            StaticWallpaperPlanOutcome::Planned(ref plan) if plan.program == "xwallpaper" && plan.args[0] == "--zoom"
        ));
        let p2 = plan_static_x11_wallpaper(Some(&img), "#1a1b26", false, true, true)?;
        assert!(matches!(
            p2,
            StaticWallpaperPlanOutcome::Planned(ref plan) if plan.program == "feh" && plan.args[0] == "--no-fehbg"
        ));
        let p3 = plan_static_x11_wallpaper(Some(&img), "#1a1b26", false, false, true)?;
        assert!(matches!(
            p3,
            StaticWallpaperPlanOutcome::Planned(ref plan) if plan.program == "xsetroot" && plan.args == vec!["-solid", "#1a1b26"]
        ));
        Ok(())
    }

    #[test]
    fn static_wallpaper_skips_animated_webm_cleanly() -> Result<(), X11WallpaperError> {
        let tmp = tempfile::tempdir().map_err(|_| X11WallpaperError::InvalidDimensions)?;
        let webm = tmp.path().join("loop.webm");
        std::fs::write(&webm, b"webm").map_err(|_| X11WallpaperError::InvalidDimensions)?;
        let res = plan_static_x11_wallpaper(Some(&webm), "#1a1b26", true, true, true)?;
        assert_eq!(res, StaticWallpaperPlanOutcome::SkippedAnimated);
        Ok(())
    }

    #[test]
    fn static_wallpaper_rejects_symlinks_and_missing_paths() {
        let missing = Path::new("/nonexistent/aether-wall.png");
        assert!(plan_static_x11_wallpaper(Some(missing), "#1a1b26", true, true, true).is_err());
        #[cfg(unix)]
        if let Ok(tmp) = tempfile::tempdir() {
            let real = tmp.path().join("real.png");
            let link = tmp.path().join("link.png");
            if std::fs::write(&real, b"png").is_ok()
                && std::os::unix::fs::symlink(&real, &link).is_ok()
            {
                assert!(
                    plan_static_x11_wallpaper(Some(&link), "#1a1b26", true, true, true).is_err()
                );
            }
        }
    }

    #[test]
    fn static_wallpaper_rejects_invalid_solid_hex_fallback() {
        assert!(plan_static_x11_wallpaper(None, "red;rm", false, false, true).is_err());
        assert!(plan_static_x11_wallpaper(None, "#12345", false, false, true).is_err());
    }

    #[test]
    fn static_wallpaper_reports_unavailable_when_all_tools_missing() -> Result<(), X11WallpaperError>
    {
        let res = plan_static_x11_wallpaper(None, "#1a1b26", false, false, false)?;
        assert_eq!(res, StaticWallpaperPlanOutcome::NoToolAvailable);
        Ok(())
    }
}
