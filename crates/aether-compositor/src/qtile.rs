use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use aether_protocol::{HexColor, KeyboardLayout, PointerAccelProfile, ThemeMode};
use tokio::process::Command;

use crate::backend::{
    BackendFuture, CompositorBackend, CompositorBatch, CompositorEvent, MonitorTopologyEntry,
    SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;
use crate::labwc_config::sanitize_themerc_hex;

const COMPOSITOR_NAME: &str = "qtile";
const QTILE_BIN: &str = "qtile";
const QTILE_TIMEOUT: Duration = Duration::from_secs(3);
pub const QTILE_PALETTE_PY_FILENAME: &str = "aether_palette.py";
const MAX_TOKEN_LEN: usize = 64;
const MAX_GROUP_ID: u32 = 32;
static QTILE_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtileThemeInput {
    pub theme_id: String,
    pub theme_mode: ThemeMode,
    pub accent: HexColor,
    pub accent_alt: Option<HexColor>,
    pub border_width: u16,
    pub margin_px: u16,
    pub font_family: String,
    pub cursor_theme: String,
    pub cursor_size: u16,
}

impl QtileThemeInput {
    #[must_use]
    pub fn from_mode_and_accent(theme_id: &str, theme_mode: ThemeMode, accent: HexColor) -> Self {
        Self {
            theme_id: theme_id.to_owned(),
            theme_mode,
            accent,
            accent_alt: None,
            border_width: 2,
            margin_px: 6,
            font_family: "sans".to_owned(),
            cursor_theme: "default".to_owned(),
            cursor_size: 24,
        }
    }
}

fn validate_safe_text_token(raw: &str, field: &str) -> Result<String, CompositorError> {
    let trimmed = raw.trim();
    let valid_len = !trimmed.is_empty() && trimmed.len() <= MAX_TOKEN_LEN;
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b' '));
    if valid_len && valid_chars {
        Ok(trimmed.to_owned())
    } else {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid qtile {field} token"),
        })
    }
}

fn validate_qtile_hex(raw: &str) -> Result<String, CompositorError> {
    let clean = sanitize_themerc_hex(raw, "");
    if clean.is_empty() {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid qtile hex color: {raw}"),
        })
    } else {
        Ok(clean.to_ascii_lowercase())
    }
}

struct QtileModeColors {
    bg: &'static str,
    surface: &'static str,
    surface_alt: &'static str,
    fg: &'static str,
    fg_muted: &'static str,
    accent_alt: &'static str,
    border_normal: &'static str,
    urgent: &'static str,
    success: &'static str,
    warning: &'static str,
    error: &'static str,
}

fn mode_colors(mode: ThemeMode) -> QtileModeColors {
    match mode {
        ThemeMode::Dark => QtileModeColors {
            bg: "#1a1b26",
            surface: "#24283b",
            surface_alt: "#2f334d",
            fg: "#e5e9f0",
            fg_muted: "#9aa5ce",
            accent_alt: "#bb9af7",
            border_normal: "#414868",
            urgent: "#f7768e",
            success: "#9ece6a",
            warning: "#e0af68",
            error: "#f7768e",
        },
        ThemeMode::Light => QtileModeColors {
            bg: "#f4f1ea",
            surface: "#e6e1d6",
            surface_alt: "#d8d1c2",
            fg: "#111827",
            fg_muted: "#4b5563",
            accent_alt: "#7e22ce",
            border_normal: "#94a3b8",
            urgent: "#b91c1c",
            success: "#15803d",
            warning: "#b45309",
            error: "#b91c1c",
        },
    }
}

pub fn render_qtile_palette_py(input: &QtileThemeInput) -> Result<String, CompositorError> {
    let theme_id = validate_safe_text_token(&input.theme_id, "theme_id")?;
    let font_family = validate_safe_text_token(&input.font_family, "font_family")?;
    let cursor_theme = validate_safe_text_token(&input.cursor_theme, "cursor_theme")?;
    let accent = validate_qtile_hex(input.accent.as_str())?;
    let m = mode_colors(input.theme_mode);
    let accent_alt = match input.accent_alt.as_ref() {
        Some(c) => validate_qtile_hex(c.as_str())?,
        None => m.accent_alt.to_owned(),
    };
    let mode_str = match input.theme_mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    };
    let border_width = input.border_width.clamp(0, 12);
    let margin_px = input.margin_px.clamp(0, 64);
    let cursor_size = input.cursor_size.clamp(12, 96);

    let mut out = String::new();
    let _ = writeln!(out, "from __future__ import annotations");
    let _ = writeln!(out);
    let _ = writeln!(out, "THEME_ID: str = \"{theme_id}\"");
    let _ = writeln!(out, "THEME_MODE: str = \"{mode_str}\"");
    let _ = writeln!(out, "BORDER_WIDTH: int = {border_width}");
    let _ = writeln!(out, "MARGIN_PX: int = {margin_px}");
    let _ = writeln!(out, "FONT_FAMILY: str = \"{font_family}\"");
    let _ = writeln!(out, "CURSOR_THEME: str = \"{cursor_theme}\"");
    let _ = writeln!(out, "CURSOR_SIZE: int = {cursor_size}");
    let _ = writeln!(out);
    let _ = writeln!(out, "PALETTE: dict[str, str] = {{");
    let _ = writeln!(out, "    \"bg\": \"{}\",", m.bg);
    let _ = writeln!(out, "    \"surface\": \"{}\",", m.surface);
    let _ = writeln!(out, "    \"surface_alt\": \"{}\",", m.surface_alt);
    let _ = writeln!(out, "    \"fg\": \"{}\",", m.fg);
    let _ = writeln!(out, "    \"fg_muted\": \"{}\",", m.fg_muted);
    let _ = writeln!(out, "    \"accent\": \"{accent}\",");
    let _ = writeln!(out, "    \"accent_alt\": \"{accent_alt}\",");
    let _ = writeln!(out, "    \"border_focus\": \"{accent}\",");
    let _ = writeln!(out, "    \"border_normal\": \"{}\",", m.border_normal);
    let _ = writeln!(out, "    \"urgent\": \"{}\",", m.urgent);
    let _ = writeln!(out, "    \"success\": \"{}\",", m.success);
    let _ = writeln!(out, "    \"warning\": \"{}\",", m.warning);
    let _ = writeln!(out, "    \"error\": \"{}\",", m.error);
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "LAYOUT_THEME: dict[str, object] = {{");
    let _ = writeln!(out, "    \"border_width\": BORDER_WIDTH,");
    let _ = writeln!(out, "    \"margin\": MARGIN_PX,");
    let _ = writeln!(out, "    \"border_focus\": PALETTE[\"border_focus\"],");
    let _ = writeln!(out, "    \"border_normal\": PALETTE[\"border_normal\"],");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "WIDGET_DEFAULTS: dict[str, object] = {{");
    let _ = writeln!(out, "    \"font\": FONT_FAMILY,");
    let _ = writeln!(out, "    \"foreground\": PALETTE[\"fg\"],");
    let _ = writeln!(out, "    \"background\": PALETTE[\"bg\"],");
    let _ = writeln!(out, "}}");
    Ok(out)
}

pub fn write_qtile_palette_py_atomic(
    output_dir: &Path,
    input: &QtileThemeInput,
) -> Result<PathBuf, CompositorError> {
    fs::create_dir_all(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    let target = output_dir.join(QTILE_PALETTE_PY_FILENAME);
    let seq = QTILE_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = output_dir.join(format!(
        ".{QTILE_PALETTE_PY_FILENAME}.tmp.{}.{seq}",
        std::process::id()
    ));
    let rendered = render_qtile_palette_py(input)?;
    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(rendered.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(source) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: tmp_path,
            source,
        });
    }
    if let Err(source) = fs::rename(&tmp_path, &target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: target,
            source,
        });
    }
    let dir = File::open(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    dir.sync_all().map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    Ok(target)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtileCmdPlan {
    pub program: &'static str,
    pub args: Vec<String>,
}

#[must_use]
pub fn plan_qtile_reload() -> QtileCmdPlan {
    QtileCmdPlan {
        program: QTILE_BIN,
        args: vec![
            "cmd-obj".to_owned(),
            "-o".to_owned(),
            "cmd".to_owned(),
            "-f".to_owned(),
            "reload_config".to_owned(),
        ],
    }
}

pub fn plan_qtile_switch_group(group_id: u32) -> Result<QtileCmdPlan, CompositorError> {
    if group_id == 0 || group_id > MAX_GROUP_ID {
        return Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("qtile group id out of range 1..={MAX_GROUP_ID}: {group_id}"),
        });
    }
    Ok(QtileCmdPlan {
        program: QTILE_BIN,
        args: vec![
            "cmd-obj".to_owned(),
            "-o".to_owned(),
            "group".to_owned(),
            group_id.to_string(),
            "-f".to_owned(),
            "toscreen".to_owned(),
        ],
    })
}

#[must_use]
pub fn detect_qtile_env(
    xdg_current_desktop: Option<&str>,
    qtile_socket: Option<&str>,
    qtile_xephyr: Option<&str>,
) -> bool {
    if qtile_socket.is_some_and(|v| !v.trim().is_empty())
        || qtile_xephyr.is_some_and(|v| !v.trim().is_empty())
    {
        return true;
    }
    xdg_current_desktop.is_some_and(|raw| {
        raw.to_ascii_lowercase()
            .split(':')
            .any(|part| part.trim() == "qtile")
    })
}

pub trait QtileTransport: Send + Sync {
    fn execute<'a>(&'a self, plan: &'a QtileCmdPlan) -> BackendFuture<'a, ()>;
}

#[derive(Debug, Default)]
pub struct SystemQtileTransport;

impl QtileTransport for SystemQtileTransport {
    fn execute<'a>(&'a self, plan: &'a QtileCmdPlan) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut cmd = Command::new(plan.program);
            cmd.args(&plan.args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            let status = tokio::time::timeout(QTILE_TIMEOUT, cmd.status())
                .await
                .map_err(|_| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: "qtile cmd-obj timed out".to_owned(),
                })?
                .map_err(|err| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("qtile execution failed: {err}"),
                })?;
            if !status.success() {
                return Err(CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("qtile exited with {status}"),
                });
            }
            Ok(())
        })
    }
}

pub struct QtileBackend {
    transport: Box<dyn QtileTransport>,
}

impl QtileBackend {
    #[must_use]
    pub fn with_transport(transport: Box<dyn QtileTransport>) -> Self {
        Self { transport }
    }

    pub async fn sync_palette(
        &self,
        output_dir: &Path,
        input: &QtileThemeInput,
    ) -> Result<PathBuf, CompositorError> {
        let path = write_qtile_palette_py_atomic(output_dir, input)?;
        self.transport.execute(&plan_qtile_reload()).await?;
        Ok(path)
    }
}

impl CompositorBackend for QtileBackend {
    fn name(&self) -> &'static str {
        COMPOSITOR_NAME
    }

    fn dispatch_batch<'a>(&'a self, _batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        let plan = plan_qtile_reload();
        Box::pin(async move { self.transport.execute(&plan).await })
    }

    fn apply_surgical_rule<'a>(&'a self, _rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()> {
        Box::pin(async {
            Err(CompositorError::UnsupportedCapability {
                compositor: COMPOSITOR_NAME,
                capability: "surgical_window_rule",
            })
        })
    }

    fn set_keyboard_layout<'a>(&'a self, _layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn set_pointer_accel<'a>(&'a self, _profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let plan = plan_qtile_switch_group(id)?;
            self.transport.execute(&plan).await
        })
    }

    fn move_window_to_workspace<'a>(&'a self, _id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async {
            Err(CompositorError::UnsupportedCapability {
                compositor: COMPOSITOR_NAME,
                capability: "move_window_to_workspace",
            })
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async { Ok(None) })
    }

    fn query_monitor_topology<'a>(&'a self) -> BackendFuture<'a, Vec<MonitorTopologyEntry>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
        None
    }

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>> {
        Box::pin(async { Ok(None) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_dark_and_light_qtile_palette_modules() -> Result<(), CompositorError> {
        let dark = render_qtile_palette_py(&QtileThemeInput::from_mode_and_accent(
            "tokyo-night",
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
        ))?;
        let light = render_qtile_palette_py(&QtileThemeInput::from_mode_and_accent(
            "e-ink-paper",
            ThemeMode::Light,
            HexColor::new("#1d4ed8")?,
        ))?;
        assert!(dark.contains("THEME_MODE: str = \"dark\""));
        assert!(dark.contains("\"accent\": \"#7aa2f7\""));
        assert!(dark.contains("LAYOUT_THEME: dict[str, object]"));
        assert!(dark.contains("WIDGET_DEFAULTS: dict[str, object]"));
        assert!(light.contains("THEME_MODE: str = \"light\""));
        assert!(light.contains("\"bg\": \"#f4f1ea\""));
        Ok(())
    }

    #[test]
    fn rejects_code_injection_in_theme_or_font_tokens() -> Result<(), CompositorError> {
        let mut bad_theme = QtileThemeInput::from_mode_and_accent(
            "evil\"; import os; #",
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
        );
        assert!(render_qtile_palette_py(&bad_theme).is_err());
        bad_theme.theme_id = "ok-theme".to_owned();
        bad_theme.font_family = "sans\n__import__('os')".to_owned();
        assert!(render_qtile_palette_py(&bad_theme).is_err());
        Ok(())
    }

    #[test]
    fn plans_qtile_cmd_obj_reload_and_group_switch() -> Result<(), CompositorError> {
        assert_eq!(
            plan_qtile_reload().args,
            vec!["cmd-obj", "-o", "cmd", "-f", "reload_config"]
        );
        assert_eq!(
            plan_qtile_switch_group(3)?.args,
            vec!["cmd-obj", "-o", "group", "3", "-f", "toscreen"]
        );
        assert!(plan_qtile_switch_group(0).is_err());
        assert!(plan_qtile_switch_group(99).is_err());
        Ok(())
    }

    #[test]
    fn detects_qtile_on_wayland_and_x11() {
        assert!(detect_qtile_env(Some("qtile"), None, None));
        assert!(detect_qtile_env(Some("wlroots:Qtile"), None, None));
        assert!(detect_qtile_env(None, Some("/tmp/qtile.sock"), None));
        assert!(detect_qtile_env(None, None, Some("1")));
        assert!(!detect_qtile_env(Some("Hyprland"), None, None));
    }

    #[test]
    fn generated_palette_passes_python_py_compile() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("aether-qtile-test-{}", std::process::id()));
        let input = QtileThemeInput::from_mode_and_accent(
            "tokyo-night",
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
        );
        let path = write_qtile_palette_py_atomic(&dir, &input)?;
        let status = std::process::Command::new("python3")
            .arg("-m")
            .arg("py_compile")
            .arg(&path)
            .status()?;
        let _ = fs::remove_dir_all(&dir);
        assert!(status.success());
        Ok(())
    }
}
