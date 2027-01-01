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

const COMPOSITOR_NAME: &str = "awesome";
const AWESOME_CLIENT_BIN: &str = "awesome-client";
const AWESOME_TIMEOUT: Duration = Duration::from_secs(3);
pub const AWESOME_THEME_LUA_FILENAME: &str = "aether_theme.lua";
pub const AWESOME_SIGNAL_EXPR: &str = "awesome.emit_signal('aether::theme_updated')";
pub const AWESOME_RESTART_EXPR: &str = "awesome.restart()";
const MAX_TOKEN_LEN: usize = 64;
const MAX_PATH_LEN: usize = 512;
static AWESOME_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AwesomeThemeInput {
    pub theme_id: String,
    pub theme_mode: ThemeMode,
    pub accent: HexColor,
    pub border_width: u16,
    pub useless_gap: u16,
    pub wallpaper_path: Option<String>,
}

impl AwesomeThemeInput {
    #[must_use]
    pub fn from_mode_and_accent(theme_id: &str, theme_mode: ThemeMode, accent: HexColor) -> Self {
        Self {
            theme_id: theme_id.to_owned(),
            theme_mode,
            accent,
            border_width: 2,
            useless_gap: 6,
            wallpaper_path: None,
        }
    }
}

fn validate_awesome_hex(raw: &str) -> Result<String, CompositorError> {
    let clean = sanitize_themerc_hex(raw, "");
    if clean.is_empty() {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid awesome hex color: {raw}"),
        })
    } else {
        Ok(clean.to_ascii_lowercase())
    }
}

fn validate_safe_id(raw: &str) -> Result<String, CompositorError> {
    let trimmed = raw.trim();
    let valid_len = !trimmed.is_empty() && trimmed.len() <= MAX_TOKEN_LEN;
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if valid_len && valid_chars {
        Ok(trimmed.to_owned())
    } else {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "invalid awesome theme_id token".to_owned(),
        })
    }
}

fn validate_safe_wallpaper_path(raw: &str) -> Result<String, CompositorError> {
    let trimmed = raw.trim();
    let valid_len = !trimmed.is_empty() && trimmed.len() <= MAX_PATH_LEN;
    let safe_chars = trimmed
        .bytes()
        .all(|b| !b.is_ascii_control() && !matches!(b, b'"' | b'\'' | b'\\' | b'`' | b'$'));
    let no_traversal = !trimmed.contains("..");
    if valid_len && safe_chars && no_traversal {
        Ok(trimmed.to_owned())
    } else {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "invalid awesome wallpaper path token".to_owned(),
        })
    }
}

struct AwesomeModeColors {
    bg_normal: &'static str,
    bg_minimize: &'static str,
    bg_urgent: &'static str,
    surface: &'static str,
    fg_normal: &'static str,
    fg_focus: &'static str,
    fg_urgent: &'static str,
    border_normal: &'static str,
    border_marked: &'static str,
}

fn mode_colors(mode: ThemeMode) -> AwesomeModeColors {
    match mode {
        ThemeMode::Dark => AwesomeModeColors {
            bg_normal: "#1a1b26",
            bg_minimize: "#16161e",
            bg_urgent: "#f7768e",
            surface: "#24283b",
            fg_normal: "#c0caf5",
            fg_focus: "#1a1b26",
            fg_urgent: "#1a1b26",
            border_normal: "#414868",
            border_marked: "#bb9af7",
        },
        ThemeMode::Light => AwesomeModeColors {
            bg_normal: "#f4f1ea",
            bg_minimize: "#e6e1d6",
            bg_urgent: "#b91c1c",
            surface: "#e6e1d6",
            fg_normal: "#111827",
            fg_focus: "#ffffff",
            fg_urgent: "#ffffff",
            border_normal: "#94a3b8",
            border_marked: "#7e22ce",
        },
    }
}

pub fn render_awesome_beautiful_lua(input: &AwesomeThemeInput) -> Result<String, CompositorError> {
    let theme_id = validate_safe_id(&input.theme_id)?;
    let accent = validate_awesome_hex(input.accent.as_str())?;
    let m = mode_colors(input.theme_mode);
    let mode_str = match input.theme_mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    };
    let wallpaper_lua = match input.wallpaper_path.as_deref() {
        Some(raw) => format!("\"{}\"", validate_safe_wallpaper_path(raw)?),
        None => "nil".to_owned(),
    };
    let border_width = input.border_width.clamp(0, 12);
    let useless_gap = input.useless_gap.clamp(0, 64);

    let mut out = String::new();
    let _ = writeln!(out, "return {{");
    let _ = writeln!(out, "    bg_normal = \"{}\",", m.bg_normal);
    let _ = writeln!(out, "    bg_focus = \"{accent}\",");
    let _ = writeln!(out, "    bg_urgent = \"{}\",", m.bg_urgent);
    let _ = writeln!(out, "    bg_minimize = \"{}\",", m.bg_minimize);
    let _ = writeln!(out, "    fg_normal = \"{}\",", m.fg_normal);
    let _ = writeln!(out, "    fg_focus = \"{}\",", m.fg_focus);
    let _ = writeln!(out, "    fg_urgent = \"{}\",", m.fg_urgent);
    let _ = writeln!(out, "    border_width = {border_width},");
    let _ = writeln!(out, "    border_normal = \"{}\",", m.border_normal);
    let _ = writeln!(out, "    border_focus = \"{accent}\",");
    let _ = writeln!(out, "    border_marked = \"{}\",", m.border_marked);
    let _ = writeln!(out, "    useless_gap = {useless_gap},");
    let _ = writeln!(out, "    wallpaper = {wallpaper_lua},");
    let _ = writeln!(out, "    aether_meta = {{");
    let _ = writeln!(out, "        id = \"{theme_id}\",");
    let _ = writeln!(out, "        mode = \"{mode_str}\",");
    let _ = writeln!(out, "        accent = \"{accent}\",");
    let _ = writeln!(out, "        surface = \"{}\",", m.surface);
    let _ = writeln!(out, "    }},");
    let _ = writeln!(out, "}}");
    Ok(out)
}

pub fn write_awesome_theme_lua_atomic(
    output_dir: &Path,
    input: &AwesomeThemeInput,
) -> Result<PathBuf, CompositorError> {
    fs::create_dir_all(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    let target = output_dir.join(AWESOME_THEME_LUA_FILENAME);
    let seq = AWESOME_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = output_dir.join(format!(
        ".{AWESOME_THEME_LUA_FILENAME}.tmp.{}.{seq}",
        std::process::id()
    ));
    let rendered = render_awesome_beautiful_lua(input)?;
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
pub struct AwesomeClientPlan {
    pub program: &'static str,
    pub expr: &'static str,
}

#[must_use]
pub const fn plan_awesome_signal() -> AwesomeClientPlan {
    AwesomeClientPlan {
        program: AWESOME_CLIENT_BIN,
        expr: AWESOME_SIGNAL_EXPR,
    }
}

#[must_use]
pub const fn plan_awesome_restart() -> AwesomeClientPlan {
    AwesomeClientPlan {
        program: AWESOME_CLIENT_BIN,
        expr: AWESOME_RESTART_EXPR,
    }
}

pub trait AwesomeTransport: Send + Sync {
    fn execute<'a>(&'a self, plan: AwesomeClientPlan) -> BackendFuture<'a, ()>;
}

#[derive(Debug, Default)]
pub struct SystemAwesomeTransport;

impl AwesomeTransport for SystemAwesomeTransport {
    fn execute<'a>(&'a self, plan: AwesomeClientPlan) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut cmd = Command::new(plan.program);
            cmd.arg(plan.expr)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            let status = tokio::time::timeout(AWESOME_TIMEOUT, cmd.status())
                .await
                .map_err(|_| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: "awesome-client timed out".to_owned(),
                })?
                .map_err(|err| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("awesome-client execution failed: {err}"),
                })?;
            if !status.success() {
                return Err(CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("awesome-client exited with {status}"),
                });
            }
            Ok(())
        })
    }
}

pub struct AwesomeBackend {
    transport: Box<dyn AwesomeTransport>,
}

impl AwesomeBackend {
    #[must_use]
    pub fn with_transport(transport: Box<dyn AwesomeTransport>) -> Self {
        Self { transport }
    }

    pub async fn sync_theme(
        &self,
        output_dir: &Path,
        input: &AwesomeThemeInput,
        restart: bool,
    ) -> Result<PathBuf, CompositorError> {
        let path = write_awesome_theme_lua_atomic(output_dir, input)?;
        let plan = if restart {
            plan_awesome_restart()
        } else {
            plan_awesome_signal()
        };
        self.transport.execute(plan).await?;
        Ok(path)
    }
}

impl CompositorBackend for AwesomeBackend {
    fn name(&self) -> &'static str {
        COMPOSITOR_NAME
    }

    fn dispatch_batch<'a>(&'a self, _batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        self.transport.execute(plan_awesome_signal())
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

    fn switch_workspace<'a>(&'a self, _id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async {
            Err(CompositorError::UnsupportedCapability {
                compositor: COMPOSITOR_NAME,
                capability: "switch_workspace",
            })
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
    use std::sync::{Arc, Mutex};

    use super::*;

    struct RecordingAwesome {
        calls: Arc<Mutex<Vec<&'static str>>>,
    }

    impl AwesomeTransport for RecordingAwesome {
        fn execute<'a>(&'a self, plan: AwesomeClientPlan) -> BackendFuture<'a, ()> {
            Box::pin(async move {
                if let Ok(mut g) = self.calls.lock() {
                    g.push(plan.expr);
                }
                Ok(())
            })
        }
    }

    #[test]
    fn renders_dark_and_light_awesome_beautiful_tables() -> Result<(), CompositorError> {
        let dark = render_awesome_beautiful_lua(&AwesomeThemeInput::from_mode_and_accent(
            "tokyo-night",
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
        ))?;
        let light = render_awesome_beautiful_lua(&AwesomeThemeInput::from_mode_and_accent(
            "e-ink-paper",
            ThemeMode::Light,
            HexColor::new("#1d4ed8")?,
        ))?;
        assert!(dark.contains("bg_normal = \"#1a1b26\""));
        assert!(dark.contains("bg_focus = \"#7aa2f7\""));
        assert!(dark.contains("aether_meta = {"));
        assert!(light.contains("bg_normal = \"#f4f1ea\""));
        assert!(light.contains("fg_normal = \"#111827\""));
        Ok(())
    }

    #[test]
    fn rejects_lua_injection_in_id_and_wallpaper_path() -> Result<(), CompositorError> {
        let mut bad_id = AwesomeThemeInput::from_mode_and_accent(
            "x\", os.execute(\"id\") --",
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
        );
        assert!(render_awesome_beautiful_lua(&bad_id).is_err());
        bad_id.theme_id = "ok-theme".to_owned();
        bad_id.wallpaper_path = Some("/tmp/\"..os.execute('id')".to_owned());
        assert!(render_awesome_beautiful_lua(&bad_id).is_err());
        bad_id.wallpaper_path = Some("/tmp/../etc/passwd".to_owned());
        assert!(render_awesome_beautiful_lua(&bad_id).is_err());
        Ok(())
    }

    #[test]
    fn plans_fixed_safe_awesome_client_expressions() {
        assert_eq!(plan_awesome_signal().program, "awesome-client");
        assert_eq!(
            plan_awesome_signal().expr,
            "awesome.emit_signal('aether::theme_updated')"
        );
        assert_eq!(plan_awesome_restart().expr, "awesome.restart()");
    }

    #[tokio::test]
    async fn sync_theme_writes_isolated_lua_and_emits_signal() -> Result<(), CompositorError> {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = AwesomeBackend::with_transport(Box::new(RecordingAwesome {
            calls: Arc::clone(&calls),
        }));
        let dir = std::env::temp_dir().join(format!("aether-awesome-test-{}", std::process::id()));
        let input = AwesomeThemeInput::from_mode_and_accent(
            "tokyo-night",
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
        );
        let path = backend.sync_theme(&dir, &input, false).await?;
        assert!(path.ends_with(AWESOME_THEME_LUA_FILENAME));
        assert!(path.is_file());
        assert_eq!(
            calls.lock().map(|g| g.clone()).unwrap_or_default(),
            vec![AWESOME_SIGNAL_EXPR]
        );
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn generated_lua_passes_luac_if_installed() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("aether-luac-test-{}", std::process::id()));
        let input = AwesomeThemeInput::from_mode_and_accent(
            "tokyo-night",
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
        );
        let path = write_awesome_theme_lua_atomic(&dir, &input)?;
        if let Ok(output) = std::process::Command::new("luac")
            .arg("-p")
            .arg(&path)
            .output()
        {
            let _ = fs::remove_dir_all(&dir);
            assert!(output.status.success());
        } else {
            let _ = fs::remove_dir_all(&dir);
        }
        Ok(())
    }
}
