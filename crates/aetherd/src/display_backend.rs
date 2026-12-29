use std::env;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::error::DaemonError;

const MAX_COMMAND_ARG_LEN: usize = 256;
const MIN_CURSOR_SIZE: u16 = 16;
const MAX_CURSOR_SIZE: u16 = 64;
pub const DISPLAY_COMMAND_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayBackendKind {
    Wayland,
    X11,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalCommandPlan {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenshotMode {
    FullScreen,
    Region { geometry: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InhibitorAction {
    Acquire { reason: String },
    Release,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorPointerSpec {
    pub theme: String,
    pub size: u16,
}

#[must_use]
pub fn detect_display_backend_kind(
    wayland_display: Option<&str>,
    x11_display: Option<&str>,
) -> Option<DisplayBackendKind> {
    if wayland_display.is_some_and(|v| !v.trim().is_empty()) {
        return Some(DisplayBackendKind::Wayland);
    }
    if x11_display.is_some_and(|v| !v.trim().is_empty()) {
        return Some(DisplayBackendKind::X11);
    }
    None
}

#[must_use]
pub fn detect_display_backend_from_env() -> Option<DisplayBackendKind> {
    let wayland = env::var("WAYLAND_DISPLAY").ok();
    let x11 = env::var("DISPLAY").ok();
    detect_display_backend_kind(wayland.as_deref(), x11.as_deref())
}

pub trait DisplayBackend: Send + Sync {
    fn kind(&self) -> DisplayBackendKind;

    fn plan_screenshot(
        &self,
        output_path: &Path,
        mode: &ScreenshotMode,
    ) -> Result<ExternalCommandPlan, DaemonError>;

    fn plan_clipboard_copy(&self, mime_type: &str) -> Result<ExternalCommandPlan, DaemonError>;

    fn plan_clipboard_paste(&self, mime_type: &str) -> Result<ExternalCommandPlan, DaemonError>;

    fn plan_idle_inhibitor(
        &self,
        action: &InhibitorAction,
    ) -> Result<ExternalCommandPlan, DaemonError>;

    fn plan_cursor_apply(
        &self,
        spec: &CursorPointerSpec,
    ) -> Result<ExternalCommandPlan, DaemonError>;
}

#[derive(Debug, Default)]
pub struct WaylandDisplayBackend;

impl DisplayBackend for WaylandDisplayBackend {
    fn kind(&self) -> DisplayBackendKind {
        DisplayBackendKind::Wayland
    }

    fn plan_screenshot(
        &self,
        output_path: &Path,
        mode: &ScreenshotMode,
    ) -> Result<ExternalCommandPlan, DaemonError> {
        let out = validate_output_path(output_path)?;
        let mut args = Vec::new();
        if let ScreenshotMode::Region { geometry } = mode {
            let safe_geom = validate_geometry_token(geometry)?;
            args.push("-g".to_owned());
            args.push(safe_geom.to_owned());
        }
        args.push(out);
        Ok(ExternalCommandPlan {
            program: "grim".to_owned(),
            args,
        })
    }

    fn plan_clipboard_copy(&self, mime_type: &str) -> Result<ExternalCommandPlan, DaemonError> {
        let safe_mime = validate_mime_token(mime_type)?;
        Ok(ExternalCommandPlan {
            program: "wl-copy".to_owned(),
            args: vec!["--type".to_owned(), safe_mime.to_owned()],
        })
    }

    fn plan_clipboard_paste(&self, mime_type: &str) -> Result<ExternalCommandPlan, DaemonError> {
        let safe_mime = validate_mime_token(mime_type)?;
        Ok(ExternalCommandPlan {
            program: "wl-paste".to_owned(),
            args: vec![
                "--no-newline".to_owned(),
                "--type".to_owned(),
                safe_mime.to_owned(),
            ],
        })
    }

    fn plan_idle_inhibitor(
        &self,
        action: &InhibitorAction,
    ) -> Result<ExternalCommandPlan, DaemonError> {
        match action {
            InhibitorAction::Acquire { reason } => {
                let safe_reason = validate_reason_token(reason)?;
                Ok(ExternalCommandPlan {
                    program: "systemd-inhibit".to_owned(),
                    args: vec![
                        "--what=idle".to_owned(),
                        "--who=aetherd".to_owned(),
                        format!("--why={safe_reason}"),
                    ],
                })
            }
            InhibitorAction::Release => Ok(ExternalCommandPlan {
                program: "xdg-screensaver".to_owned(),
                args: vec!["reset".to_owned()],
            }),
        }
    }

    fn plan_cursor_apply(
        &self,
        spec: &CursorPointerSpec,
    ) -> Result<ExternalCommandPlan, DaemonError> {
        let safe_theme = validate_cursor_theme(&spec.theme)?;
        let size = spec.size.clamp(MIN_CURSOR_SIZE, MAX_CURSOR_SIZE);
        Ok(ExternalCommandPlan {
            program: "hyprctl".to_owned(),
            args: vec![
                "setcursor".to_owned(),
                safe_theme.to_owned(),
                size.to_string(),
            ],
        })
    }
}

#[derive(Debug, Default)]
pub struct X11DisplayBackend;

impl DisplayBackend for X11DisplayBackend {
    fn kind(&self) -> DisplayBackendKind {
        DisplayBackendKind::X11
    }

    fn plan_screenshot(
        &self,
        output_path: &Path,
        mode: &ScreenshotMode,
    ) -> Result<ExternalCommandPlan, DaemonError> {
        let out = validate_output_path(output_path)?;
        let mut args = Vec::new();
        if let ScreenshotMode::Region { geometry } = mode {
            let safe_geom = validate_geometry_token(geometry)?;
            args.push("-g".to_owned());
            args.push(safe_geom.to_owned());
        }
        args.push(out);
        Ok(ExternalCommandPlan {
            program: "maim".to_owned(),
            args,
        })
    }

    fn plan_clipboard_copy(&self, mime_type: &str) -> Result<ExternalCommandPlan, DaemonError> {
        let safe_mime = validate_mime_token(mime_type)?;
        Ok(ExternalCommandPlan {
            program: "xclip".to_owned(),
            args: vec![
                "-selection".to_owned(),
                "clipboard".to_owned(),
                "-t".to_owned(),
                safe_mime.to_owned(),
            ],
        })
    }

    fn plan_clipboard_paste(&self, mime_type: &str) -> Result<ExternalCommandPlan, DaemonError> {
        let safe_mime = validate_mime_token(mime_type)?;
        Ok(ExternalCommandPlan {
            program: "xclip".to_owned(),
            args: vec![
                "-selection".to_owned(),
                "clipboard".to_owned(),
                "-o".to_owned(),
                "-t".to_owned(),
                safe_mime.to_owned(),
            ],
        })
    }

    fn plan_idle_inhibitor(
        &self,
        action: &InhibitorAction,
    ) -> Result<ExternalCommandPlan, DaemonError> {
        match action {
            InhibitorAction::Acquire { reason } => {
                let _ = validate_reason_token(reason)?;
                Ok(ExternalCommandPlan {
                    program: "xset".to_owned(),
                    args: vec!["s".to_owned(), "off".to_owned(), "-dpms".to_owned()],
                })
            }
            InhibitorAction::Release => Ok(ExternalCommandPlan {
                program: "xset".to_owned(),
                args: vec!["s".to_owned(), "on".to_owned(), "+dpms".to_owned()],
            }),
        }
    }

    fn plan_cursor_apply(
        &self,
        spec: &CursorPointerSpec,
    ) -> Result<ExternalCommandPlan, DaemonError> {
        let _ = validate_cursor_theme(&spec.theme)?;
        let _ = spec.size.clamp(MIN_CURSOR_SIZE, MAX_CURSOR_SIZE);
        Ok(ExternalCommandPlan {
            program: "xsetroot".to_owned(),
            args: vec!["-cursor_name".to_owned(), "left_ptr".to_owned()],
        })
    }
}

#[must_use]
pub fn build_display_backend(kind: DisplayBackendKind) -> Box<dyn DisplayBackend> {
    match kind {
        DisplayBackendKind::Wayland => Box::new(WaylandDisplayBackend),
        DisplayBackendKind::X11 => Box::new(X11DisplayBackend),
    }
}

pub fn missing_tool_error(program: &str) -> DaemonError {
    DaemonError::Io {
        path: Path::new(program).to_path_buf(),
        source: std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("required display tool '{program}' is not installed"),
        ),
    }
}

pub async fn execute_command_plan(
    plan: &ExternalCommandPlan,
    timeout_duration: Duration,
) -> Result<Vec<u8>, DaemonError> {
    let mut cmd = Command::new(&plan.program);
    cmd.args(&plan.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(timeout_duration, cmd.output())
        .await
        .map_err(|_| DaemonError::Io {
            path: Path::new(&plan.program).to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::TimedOut, "display command timed out"),
        })?
        .map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                missing_tool_error(&plan.program)
            } else {
                DaemonError::Io {
                    path: Path::new(&plan.program).to_path_buf(),
                    source,
                }
            }
        })?;
    if !output.status.success() {
        return Err(DaemonError::Io {
            path: Path::new(&plan.program).to_path_buf(),
            source: std::io::Error::other(format!(
                "{} exited with {}",
                plan.program, output.status
            )),
        });
    }
    Ok(output.stdout)
}

pub async fn execute_command_plan_with_stdin(
    plan: &ExternalCommandPlan,
    stdin_bytes: &[u8],
    timeout_duration: Duration,
) -> Result<(), DaemonError> {
    let mut cmd = Command::new(&plan.program);
    cmd.args(&plan.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            missing_tool_error(&plan.program)
        } else {
            DaemonError::Io {
                path: Path::new(&plan.program).to_path_buf(),
                source,
            }
        }
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(stdin_bytes)
            .await
            .map_err(|source| DaemonError::Io {
                path: Path::new(&plan.program).to_path_buf(),
                source,
            })?;
    }
    let status = tokio::time::timeout(timeout_duration, child.wait())
        .await
        .map_err(|_| DaemonError::Io {
            path: Path::new(&plan.program).to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::TimedOut, "display command timed out"),
        })?
        .map_err(|source| DaemonError::Io {
            path: Path::new(&plan.program).to_path_buf(),
            source,
        })?;
    if !status.success() {
        return Err(DaemonError::Io {
            path: Path::new(&plan.program).to_path_buf(),
            source: std::io::Error::other(format!("{} exited with {status}", plan.program)),
        });
    }
    Ok(())
}

fn validate_output_path(path: &Path) -> Result<String, DaemonError> {
    let text = path
        .to_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= MAX_COMMAND_ARG_LEN)
        .ok_or_else(|| DaemonError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid screenshot output path",
            ),
        })?;
    if text.chars().any(char::is_control) {
        return Err(DaemonError::Io {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "control character in screenshot output path",
            ),
        });
    }
    Ok(text.to_owned())
}

fn validate_geometry_token(geometry: &str) -> Result<&str, DaemonError> {
    let trimmed = geometry.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 64
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'x' | b'+' | b'-' | b',' | b' '));
    if valid {
        Ok(trimmed)
    } else {
        Err(invalid_input("invalid capture geometry"))
    }
}

fn validate_mime_token(mime: &str) -> Result<&str, DaemonError> {
    let trimmed = mime.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 96
        && trimmed.contains('/')
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'+' | b'.' | b'_'));
    if valid {
        Ok(trimmed)
    } else {
        Err(invalid_input("invalid MIME type"))
    }
}

fn validate_reason_token(reason: &str) -> Result<&str, DaemonError> {
    let trimmed = reason.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || trimmed.chars().any(char::is_control) {
        return Err(invalid_input("invalid inhibitor reason"));
    }
    Ok(trimmed)
}

fn validate_cursor_theme(theme: &str) -> Result<&str, DaemonError> {
    let trimmed = theme.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 64
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    if valid {
        Ok(trimmed)
    } else {
        Err(invalid_input("invalid cursor theme name"))
    }
}

fn invalid_input(detail: &str) -> DaemonError {
    DaemonError::Io {
        path: std::path::PathBuf::from("display_backend"),
        source: std::io::Error::new(std::io::ErrorKind::InvalidInput, detail),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    struct MockDisplayBackend;

    impl DisplayBackend for MockDisplayBackend {
        fn kind(&self) -> DisplayBackendKind {
            DisplayBackendKind::X11
        }

        fn plan_screenshot(
            &self,
            output_path: &Path,
            _mode: &ScreenshotMode,
        ) -> Result<ExternalCommandPlan, DaemonError> {
            Ok(ExternalCommandPlan {
                program: "mock-shot".to_owned(),
                args: vec![output_path.to_string_lossy().into_owned()],
            })
        }

        fn plan_clipboard_copy(&self, mime_type: &str) -> Result<ExternalCommandPlan, DaemonError> {
            Ok(ExternalCommandPlan {
                program: "mock-copy".to_owned(),
                args: vec![mime_type.to_owned()],
            })
        }

        fn plan_clipboard_paste(
            &self,
            mime_type: &str,
        ) -> Result<ExternalCommandPlan, DaemonError> {
            Ok(ExternalCommandPlan {
                program: "mock-paste".to_owned(),
                args: vec![mime_type.to_owned()],
            })
        }

        fn plan_idle_inhibitor(
            &self,
            _action: &InhibitorAction,
        ) -> Result<ExternalCommandPlan, DaemonError> {
            Ok(ExternalCommandPlan {
                program: "mock-inhibit".to_owned(),
                args: Vec::new(),
            })
        }

        fn plan_cursor_apply(
            &self,
            spec: &CursorPointerSpec,
        ) -> Result<ExternalCommandPlan, DaemonError> {
            Ok(ExternalCommandPlan {
                program: "mock-cursor".to_owned(),
                args: vec![spec.theme.clone(), spec.size.to_string()],
            })
        }
    }

    #[test]
    fn detection_prefers_wayland_over_x11() {
        assert_eq!(
            detect_display_backend_kind(Some("wayland-1"), Some(":0")),
            Some(DisplayBackendKind::Wayland)
        );
        assert_eq!(
            detect_display_backend_kind(Some("   "), Some(":0")),
            Some(DisplayBackendKind::X11)
        );
        assert_eq!(detect_display_backend_kind(None, None), None);
    }

    #[test]
    fn builds_wayland_and_x11_command_plans_without_shelling_out() -> Result<(), DaemonError> {
        let out = PathBuf::from("/tmp/shot.png");
        let wayland = build_display_backend(DisplayBackendKind::Wayland);
        assert_eq!(wayland.kind(), DisplayBackendKind::Wayland);
        let wl_shot = wayland.plan_screenshot(
            &out,
            &ScreenshotMode::Region {
                geometry: "10,20 300x200".to_owned(),
            },
        )?;
        assert_eq!(wl_shot.program, "grim");
        assert_eq!(wl_shot.args, vec!["-g", "10,20 300x200", "/tmp/shot.png"]);
        assert_eq!(
            wayland.plan_clipboard_copy("text/plain")?.program,
            "wl-copy"
        );
        assert_eq!(
            wayland
                .plan_idle_inhibitor(&InhibitorAction::Acquire {
                    reason: "gaming".to_owned()
                })?
                .program,
            "systemd-inhibit"
        );

        let x11 = build_display_backend(DisplayBackendKind::X11);
        assert_eq!(x11.kind(), DisplayBackendKind::X11);
        let x_shot = x11.plan_screenshot(&out, &ScreenshotMode::FullScreen)?;
        assert_eq!(x_shot.program, "maim");
        assert_eq!(x_shot.args, vec!["/tmp/shot.png"]);
        let x_copy = x11.plan_clipboard_copy("image/png")?;
        assert_eq!(x_copy.program, "xclip");
        assert_eq!(
            x_copy.args,
            vec!["-selection", "clipboard", "-t", "image/png"]
        );
        let x_inh = x11.plan_idle_inhibitor(&InhibitorAction::Acquire {
            reason: "video".to_owned(),
        })?;
        assert_eq!(x_inh.program, "xset");
        assert_eq!(x_inh.args, vec!["s", "off", "-dpms"]);
        let x_cur = x11.plan_cursor_apply(&CursorPointerSpec {
            theme: "aether-evergreen".to_owned(),
            size: 24,
        })?;
        assert_eq!(x_cur.program, "xsetroot");
        Ok(())
    }

    #[test]
    fn enforces_trait_contract_and_rejects_unsafe_tokens() -> Result<(), DaemonError> {
        let mock: Box<dyn DisplayBackend> = Box::new(MockDisplayBackend);
        assert_eq!(
            mock.plan_clipboard_paste("text/plain")?.program,
            "mock-paste"
        );
        assert_eq!(
            mock.plan_cursor_apply(&CursorPointerSpec {
                theme: "aether".to_owned(),
                size: 32,
            })?
            .args,
            vec!["aether", "32"]
        );

        let x11 = X11DisplayBackend;
        assert!(x11.plan_clipboard_copy("invalid_mime").is_err());
        assert!(
            x11.plan_cursor_apply(&CursorPointerSpec {
                theme: "bad;theme".to_owned(),
                size: 24,
            })
            .is_err()
        );
        assert!(
            x11.plan_screenshot(
                Path::new("/tmp/a.png"),
                &ScreenshotMode::Region {
                    geometry: "10x10;id".to_owned()
                }
            )
            .is_err()
        );
        Ok(())
    }

    #[tokio::test]
    async fn returns_structured_not_found_error_for_missing_binary() {
        let missing = ExternalCommandPlan {
            program: "aether-nonexistent-x11-tool-xyz".to_owned(),
            args: Vec::new(),
        };
        let err = execute_command_plan(&missing, Duration::from_millis(200)).await;
        assert!(matches!(
            err,
            Err(DaemonError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound
        ));
    }
}
