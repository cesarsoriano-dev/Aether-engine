use std::path::Path;
use std::time::{Duration, Instant};

use crate::display_backend::DisplayBackendKind;
use crate::error::DaemonError;

use super::{LOCKSCREEN_WATCHDOG_TIMEOUT, SpawnFuture};

pub const I3LOCK_COLOR_BIN: &str = "i3lock-color";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockscreenBackendKind {
    WaylandExtSessionLock,
    X11I3LockColor,
}

#[must_use]
pub const fn select_lockscreen_backend_kind(display: DisplayBackendKind) -> LockscreenBackendKind {
    match display {
        DisplayBackendKind::Wayland => LockscreenBackendKind::WaylandExtSessionLock,
        DisplayBackendKind::X11 => LockscreenBackendKind::X11I3LockColor,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct I3LockColorPalette {
    pub background_hex: String,
    pub ring_hex: String,
    pub inside_hex: String,
    pub text_hex: String,
    pub key_highlight_hex: String,
    pub wrong_hex: String,
    pub verify_hex: String,
}

impl Default for I3LockColorPalette {
    fn default() -> Self {
        Self {
            background_hex: "1a1b26".to_owned(),
            ring_hex: "7aa2f7cc".to_owned(),
            inside_hex: "1a1b26cc".to_owned(),
            text_hex: "c0caf5ff".to_owned(),
            key_highlight_hex: "9ece6aff".to_owned(),
            wrong_hex: "f7768eff".to_owned(),
            verify_hex: "7dcfffff".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct I3LockColorPlan {
    pub program: &'static str,
    pub args: Vec<String>,
}

pub fn sanitize_i3lock_hex(raw: &str) -> Result<String, DaemonError> {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let valid_len = stripped.len() == 6 || stripped.len() == 8;
    let valid_hex = stripped.bytes().all(|b| b.is_ascii_hexdigit());
    if !valid_len || !valid_hex {
        return Err(invalid_lock_input("invalid i3lock-color hex token"));
    }
    Ok(stripped.to_ascii_lowercase())
}

pub fn build_i3lock_color_plan(
    palette: &I3LockColorPalette,
    wallpaper_path: Option<&Path>,
) -> Result<I3LockColorPlan, DaemonError> {
    let bg = sanitize_i3lock_hex(&palette.background_hex)?;
    let ring = sanitize_i3lock_hex(&palette.ring_hex)?;
    let inside = sanitize_i3lock_hex(&palette.inside_hex)?;
    let text = sanitize_i3lock_hex(&palette.text_hex)?;
    let key_hl = sanitize_i3lock_hex(&palette.key_highlight_hex)?;
    let wrong = sanitize_i3lock_hex(&palette.wrong_hex)?;
    let verify = sanitize_i3lock_hex(&palette.verify_hex)?;

    let mut args = vec![
        "--nofork".to_owned(),
        "--clock".to_owned(),
        "--indicator".to_owned(),
        format!("--color={bg}"),
        format!("--ring-color={ring}"),
        format!("--inside-color={inside}"),
        format!("--time-color={text}"),
        format!("--date-color={text}"),
        format!("--keyhl-color={key_hl}"),
        format!("--wrong-color={wrong}"),
        format!("--verif-color={verify}"),
        format!("--ringwrong-color={wrong}"),
        format!("--ringver-color={verify}"),
        "--line-uses-inside".to_owned(),
        "--radius=110".to_owned(),
        "--ring-width=8".to_owned(),
    ];

    if let Some(path) = wallpaper_path {
        let safe = validate_wallpaper_arg(path)?;
        args.push("--fill".to_owned());
        args.push(format!("--image={safe}"));
    }

    Ok(I3LockColorPlan {
        program: I3LOCK_COLOR_BIN,
        args,
    })
}

fn validate_wallpaper_arg(path: &Path) -> Result<String, DaemonError> {
    let raw = path
        .to_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 256)
        .ok_or_else(|| invalid_lock_input("invalid lockscreen wallpaper path"))?;
    if raw.starts_with('-')
        || raw.contains('\0')
        || raw
            .chars()
            .any(|c| c.is_control() || matches!(c, ';' | '`' | '$'))
    {
        return Err(invalid_lock_input(
            "unsafe character in lockscreen wallpaper path",
        ));
    }
    Ok(raw.to_owned())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum X11LockOutcomeKind {
    PrimaryI3LockColor,
    FailSafeFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct X11LockOutcome {
    pub backend: LockscreenBackendKind,
    pub mode: X11LockOutcomeKind,
    pub elapsed: Duration,
}

pub trait X11LockRunner: Send + Sync {
    fn spawn_i3lock_color<'a>(&'a self, plan: &'a I3LockColorPlan) -> SpawnFuture<'a>;

    fn spawn_failsafe<'a>(&'a self) -> SpawnFuture<'a>;
}

pub async fn activate_x11_lockscreen<R: X11LockRunner>(
    runner: &R,
    plan: &I3LockColorPlan,
    watchdog_timeout: Duration,
) -> Result<X11LockOutcome, DaemonError> {
    let started = Instant::now();
    let result = tokio::time::timeout(watchdog_timeout, runner.spawn_i3lock_color(plan)).await;
    match result {
        Ok(Ok(())) => Ok(X11LockOutcome {
            backend: LockscreenBackendKind::X11I3LockColor,
            mode: X11LockOutcomeKind::PrimaryI3LockColor,
            elapsed: started.elapsed(),
        }),
        Ok(Err(_)) | Err(_) => {
            runner.spawn_failsafe().await?;
            Ok(X11LockOutcome {
                backend: LockscreenBackendKind::X11I3LockColor,
                mode: X11LockOutcomeKind::FailSafeFallback,
                elapsed: started.elapsed(),
            })
        }
    }
}

pub async fn activate_x11_lockscreen_default<R: X11LockRunner>(
    runner: &R,
    plan: &I3LockColorPlan,
) -> Result<X11LockOutcome, DaemonError> {
    activate_x11_lockscreen(runner, plan, LOCKSCREEN_WATCHDOG_TIMEOUT).await
}

fn invalid_lock_input(detail: &str) -> DaemonError {
    DaemonError::Io {
        path: std::path::PathBuf::from("x11_lock"),
        source: std::io::Error::new(std::io::ErrorKind::InvalidInput, detail),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    struct FailingX11Runner;

    impl X11LockRunner for FailingX11Runner {
        fn spawn_i3lock_color<'a>(&'a self, _plan: &'a I3LockColorPlan) -> SpawnFuture<'a> {
            Box::pin(async { Err(invalid_lock_input("i3lock-color missing")) })
        }

        fn spawn_failsafe<'a>(&'a self) -> SpawnFuture<'a> {
            Box::pin(async { Ok(()) })
        }
    }

    struct HangingX11Runner;

    impl X11LockRunner for HangingX11Runner {
        fn spawn_i3lock_color<'a>(&'a self, _plan: &'a I3LockColorPlan) -> SpawnFuture<'a> {
            Box::pin(async {
                tokio::time::sleep(Duration::from_secs(5)).await;
                Ok(())
            })
        }

        fn spawn_failsafe<'a>(&'a self) -> SpawnFuture<'a> {
            Box::pin(async { Ok(()) })
        }
    }

    #[test]
    fn selects_wayland_or_x11_lockscreen_from_display_backend() {
        assert_eq!(
            select_lockscreen_backend_kind(DisplayBackendKind::Wayland),
            LockscreenBackendKind::WaylandExtSessionLock
        );
        assert_eq!(
            select_lockscreen_backend_kind(DisplayBackendKind::X11),
            LockscreenBackendKind::X11I3LockColor
        );
    }

    #[test]
    fn builds_sanitized_i3lock_color_argv_and_rejects_injection() -> Result<(), DaemonError> {
        let palette = I3LockColorPalette {
            background_hex: "#1A1B26".to_owned(),
            ..I3LockColorPalette::default()
        };
        let plan = build_i3lock_color_plan(&palette, Some(Path::new("/home/user/wp.png")))?;
        assert_eq!(plan.program, I3LOCK_COLOR_BIN);
        assert!(plan.args.contains(&"--color=1a1b26".to_owned()));
        assert!(plan.args.contains(&"--image=/home/user/wp.png".to_owned()));
        assert!(
            plan.args
                .iter()
                .all(|a| !a.contains(';') && !a.contains('$'))
        );

        let bad_hex = I3LockColorPalette {
            ring_hex: "ff0000;id".to_owned(),
            ..I3LockColorPalette::default()
        };
        assert!(build_i3lock_color_plan(&bad_hex, None).is_err());

        let bad_path = PathBuf::from("/tmp/wp.png;whoami");
        assert!(build_i3lock_color_plan(&palette, Some(&bad_path)).is_err());
        Ok(())
    }

    #[tokio::test]
    async fn triggers_failsafe_under_500ms_on_spawn_error_and_timeout() -> Result<(), DaemonError> {
        let plan = build_i3lock_color_plan(&I3LockColorPalette::default(), None)?;
        let err_outcome = activate_x11_lockscreen_default(&FailingX11Runner, &plan).await?;
        assert_eq!(err_outcome.mode, X11LockOutcomeKind::FailSafeFallback);
        assert!(err_outcome.elapsed < LOCKSCREEN_WATCHDOG_TIMEOUT);

        let timeout_outcome =
            activate_x11_lockscreen(&HangingX11Runner, &plan, Duration::from_millis(60)).await?;
        assert_eq!(timeout_outcome.mode, X11LockOutcomeKind::FailSafeFallback);
        assert!(timeout_outcome.elapsed < LOCKSCREEN_WATCHDOG_TIMEOUT);
        Ok(())
    }
}
