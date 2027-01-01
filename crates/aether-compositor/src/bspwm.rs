use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use aether_protocol::{GeometryConfig, HexColor, KeyboardLayout, PointerAccelProfile, ThemeMode};
use tokio::process::Command;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    MonitorTopologyEntry, SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;
use crate::labwc_config::sanitize_themerc_hex;

const COMPOSITOR_NAME: &str = "bspwm";
const BSPC_BIN: &str = "bspc";
const BSPC_TIMEOUT: Duration = Duration::from_secs(3);
pub const BSPWM_THEME_SCRIPT_FILENAME: &str = "aether-theme.sh";
const MAX_DESKTOP_LEN: usize = 32;
const MAX_BORDER_PX: u16 = 12;
const MAX_GAP_PX: u16 = 64;
const DARK_NORMAL_HEX: &str = "#24283b";
const DARK_ACTIVE_HEX: &str = "#414868";
const DARK_PRESEL_HEX: &str = "#bb9af7";
const LIGHT_NORMAL_HEX: &str = "#cbd5e1";
const LIGHT_ACTIVE_HEX: &str = "#64748b";
const LIGHT_PRESEL_HEX: &str = "#7e22ce";
static BSPWM_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BspcCommandPlan {
    pub program: &'static str,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BspcReport {
    pub monitor: String,
    pub focused_desktop: Option<String>,
    pub occupied_desktops: Vec<String>,
    pub urgent_desktops: Vec<String>,
    pub desktops: Vec<String>,
    pub monocle: bool,
}

#[must_use]
pub fn parse_bspc_report_line(line: &str) -> Option<BspcReport> {
    let trimmed = line.trim();
    let payload = trimmed.strip_prefix('W')?;
    let mut report = BspcReport::default();
    let mut first = true;
    for token in payload.split(':') {
        if token.is_empty() {
            continue;
        }
        if first {
            first = false;
            let mon = token
                .strip_prefix('M')
                .or_else(|| token.strip_prefix('m'))
                .unwrap_or(token);
            report.monitor = mon.to_owned();
            continue;
        }
        let mut chars = token.chars();
        let prefix = chars.next()?;
        let rest = chars.as_str();
        match prefix {
            'O' => {
                report.desktops.push(rest.to_owned());
                report.occupied_desktops.push(rest.to_owned());
                report.focused_desktop = Some(rest.to_owned());
            }
            'o' => {
                report.desktops.push(rest.to_owned());
                report.occupied_desktops.push(rest.to_owned());
            }
            'F' => {
                report.desktops.push(rest.to_owned());
                report.focused_desktop = Some(rest.to_owned());
            }
            'f' => {
                report.desktops.push(rest.to_owned());
            }
            'U' => {
                report.desktops.push(rest.to_owned());
                report.occupied_desktops.push(rest.to_owned());
                report.urgent_desktops.push(rest.to_owned());
                report.focused_desktop = Some(rest.to_owned());
            }
            'u' => {
                report.desktops.push(rest.to_owned());
                report.occupied_desktops.push(rest.to_owned());
                report.urgent_desktops.push(rest.to_owned());
            }
            'L' => {
                report.monocle = rest == "M";
            }
            _ => {}
        }
    }
    (!report.monitor.is_empty()).then_some(report)
}

pub fn validate_bspwm_desktop(raw: &str) -> Result<String, CompositorError> {
    let trimmed = raw.trim();
    let valid_len = !trimmed.is_empty() && trimmed.len() <= MAX_DESKTOP_LEN;
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if valid_len && valid_chars {
        Ok(trimmed.to_owned())
    } else {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid bspwm desktop name: {raw}"),
        })
    }
}

fn validate_bspwm_hex(raw: &str) -> Result<String, CompositorError> {
    let checked = sanitize_themerc_hex(raw, "");
    if checked.is_empty() {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid bspwm hex color: {raw}"),
        })
    } else {
        Ok(checked.to_ascii_lowercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BspwmThemeInput {
    pub theme_mode: ThemeMode,
    pub focused_border: HexColor,
    pub normal_border: Option<HexColor>,
    pub active_border: Option<HexColor>,
    pub presel_feedback: Option<HexColor>,
    pub geometry: GeometryConfig,
}

impl BspwmThemeInput {
    #[must_use]
    pub fn from_mode_and_accent(
        theme_mode: ThemeMode,
        focused_border: HexColor,
        geometry: GeometryConfig,
    ) -> Self {
        Self {
            theme_mode,
            focused_border,
            normal_border: None,
            active_border: None,
            presel_feedback: None,
            geometry,
        }
    }
}

fn config_plan(key: &str, value: String) -> BspcCommandPlan {
    BspcCommandPlan {
        program: BSPC_BIN,
        args: vec!["config".to_owned(), key.to_owned(), value],
    }
}

pub fn plan_bspwm_config_batch(
    input: &BspwmThemeInput,
) -> Result<Vec<BspcCommandPlan>, CompositorError> {
    let (def_normal, def_active, def_presel) = match input.theme_mode {
        ThemeMode::Dark => (DARK_NORMAL_HEX, DARK_ACTIVE_HEX, DARK_PRESEL_HEX),
        ThemeMode::Light => (LIGHT_NORMAL_HEX, LIGHT_ACTIVE_HEX, LIGHT_PRESEL_HEX),
    };
    let focused = validate_bspwm_hex(input.focused_border.as_str())?;
    let normal = match input.normal_border.as_ref() {
        Some(c) => validate_bspwm_hex(c.as_str())?,
        None => def_normal.to_owned(),
    };
    let active = match input.active_border.as_ref() {
        Some(c) => validate_bspwm_hex(c.as_str())?,
        None => def_active.to_owned(),
    };
    let presel = match input.presel_feedback.as_ref() {
        Some(c) => validate_bspwm_hex(c.as_str())?,
        None => def_presel.to_owned(),
    };
    let border_width = input.geometry.border_size.clamp(0, MAX_BORDER_PX);
    let window_gap = input.geometry.gaps_in.clamp(0, MAX_GAP_PX);

    Ok(vec![
        config_plan("focused_border_color", focused),
        config_plan("normal_border_color", normal),
        config_plan("active_border_color", active),
        config_plan("presel_feedback_color", presel),
        config_plan("border_width", border_width.to_string()),
        config_plan("window_gap", window_gap.to_string()),
    ])
}

pub fn render_bspwm_theme_script(input: &BspwmThemeInput) -> Result<String, CompositorError> {
    let plans = plan_bspwm_config_batch(input)?;
    let mut out = String::new();
    let _ = writeln!(out, "#!/bin/sh");
    for plan in plans {
        let _ = writeln!(out, "{} {}", plan.program, plan.args.join(" "));
    }
    Ok(out)
}

pub fn write_bspwm_theme_script_atomic(
    output_dir: &Path,
    input: &BspwmThemeInput,
) -> Result<PathBuf, CompositorError> {
    fs::create_dir_all(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    let target = output_dir.join(BSPWM_THEME_SCRIPT_FILENAME);
    let seq = BSPWM_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = output_dir.join(format!(
        ".{BSPWM_THEME_SCRIPT_FILENAME}.tmp.{}.{seq}",
        std::process::id()
    ));
    let rendered = render_bspwm_theme_script(input)?;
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

pub fn ensure_bspwm_theme_script_materialized(
    output_dir: &Path,
    input: &BspwmThemeInput,
) -> Result<PathBuf, CompositorError> {
    let target = output_dir.join(BSPWM_THEME_SCRIPT_FILENAME);
    if target.exists() {
        return Ok(target);
    }
    write_bspwm_theme_script_atomic(output_dir, input)
}

pub trait BspcTransport: Send + Sync {
    fn execute<'a>(&'a self, plan: &'a BspcCommandPlan) -> BackendFuture<'a, ()>;
}

#[derive(Debug, Default)]
pub struct SystemBspcTransport;

impl BspcTransport for SystemBspcTransport {
    fn execute<'a>(&'a self, plan: &'a BspcCommandPlan) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut cmd = Command::new(plan.program);
            cmd.args(&plan.args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            let status = tokio::time::timeout(BSPC_TIMEOUT, cmd.status())
                .await
                .map_err(|_| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: "bspc command timed out".to_owned(),
                })?
                .map_err(|err| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("bspc execution failed: {err}"),
                })?;
            if !status.success() {
                return Err(CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("bspc exited with {status}"),
                });
            }
            Ok(())
        })
    }
}

pub struct BspwmBackend {
    transport: Box<dyn BspcTransport>,
    state: Mutex<WorkspaceSnapshot>,
}

impl BspwmBackend {
    #[must_use]
    pub fn with_transport(transport: Box<dyn BspcTransport>) -> Self {
        Self {
            transport,
            state: Mutex::new(WorkspaceSnapshot {
                active_workspace: 1,
                occupied_workspaces: vec![1],
                active_window_class: None,
            }),
        }
    }

    pub fn apply_report_line(&self, line: &str) -> Option<BspcReport> {
        let report = parse_bspc_report_line(line)?;
        let active = report
            .focused_desktop
            .as_deref()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(1);
        let occupied: Vec<u32> = report
            .occupied_desktops
            .iter()
            .filter_map(|s| s.parse::<u32>().ok())
            .collect();
        if let Ok(mut guard) = self.state.lock() {
            guard.active_workspace = active.max(1);
            if !occupied.is_empty() {
                guard.occupied_workspaces = occupied;
            }
        }
        Some(report)
    }

    pub async fn focus_desktop_named(&self, desktop: &str) -> Result<(), CompositorError> {
        let clean = validate_bspwm_desktop(desktop)?;
        let plan = BspcCommandPlan {
            program: BSPC_BIN,
            args: vec!["desktop".to_owned(), "-f".to_owned(), clean],
        };
        self.transport.execute(&plan).await
    }
}

impl CompositorBackend for BspwmBackend {
    fn name(&self) -> &'static str {
        COMPOSITOR_NAME
    }

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            for action in batch.actions() {
                match action {
                    CompositorAction::ApplyGeometry(geom) => {
                        let bw = config_plan(
                            "border_width",
                            geom.border_size.clamp(0, MAX_BORDER_PX).to_string(),
                        );
                        let gap = config_plan(
                            "window_gap",
                            geom.gaps_in.clamp(0, MAX_GAP_PX).to_string(),
                        );
                        self.transport.execute(&bw).await?;
                        self.transport.execute(&gap).await?;
                    }
                    CompositorAction::SetActiveBorderColor(hex) => {
                        let color = validate_bspwm_hex(hex.as_str())?;
                        let plan = config_plan("focused_border_color", color);
                        self.transport.execute(&plan).await?;
                    }
                    CompositorAction::SwitchWorkspace(id) => {
                        self.switch_workspace(*id).await?;
                    }
                    CompositorAction::MoveWindowToWorkspace(id) => {
                        self.move_window_to_workspace(*id).await?;
                    }
                    CompositorAction::ApplyEffects(_)
                    | CompositorAction::SetKeyboardLayout(_)
                    | CompositorAction::SetPointerAccel(_)
                    | CompositorAction::ApplySurgicalRule(_) => {}
                }
            }
            Ok(())
        })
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
            let desktop = format!("^{id}");
            let plan = BspcCommandPlan {
                program: BSPC_BIN,
                args: vec!["desktop".to_owned(), "-f".to_owned(), desktop],
            };
            self.transport.execute(&plan).await
        })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let desktop = format!("^{id}");
            let plan = BspcCommandPlan {
                program: BSPC_BIN,
                args: vec!["node".to_owned(), "-d".to_owned(), desktop],
            };
            self.transport.execute(&plan).await
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async move {
            Ok(Some(self.state.lock().map(|g| g.clone()).unwrap_or(
                WorkspaceSnapshot {
                    active_workspace: 1,
                    occupied_workspaces: vec![1],
                    active_window_class: None,
                },
            )))
        })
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
    use std::sync::Arc;

    use super::*;

    struct RecordingBspc {
        plans: Arc<Mutex<Vec<BspcCommandPlan>>>,
    }

    impl BspcTransport for RecordingBspc {
        fn execute<'a>(&'a self, plan: &'a BspcCommandPlan) -> BackendFuture<'a, ()> {
            let owned = plan.clone();
            Box::pin(async move {
                if let Ok(mut g) = self.plans.lock() {
                    g.push(owned);
                }
                Ok(())
            })
        }
    }

    #[test]
    fn parses_bspc_subscribe_report_line() {
        let line = "WMeDP-1:O1:o2:f3:u4:LM:TT:G";
        let report = parse_bspc_report_line(line);
        assert_eq!(
            report,
            Some(BspcReport {
                monitor: "eDP-1".to_owned(),
                focused_desktop: Some("1".to_owned()),
                occupied_desktops: vec!["1".to_owned(), "2".to_owned(), "4".to_owned()],
                urgent_desktops: vec!["4".to_owned()],
                desktops: vec![
                    "1".to_owned(),
                    "2".to_owned(),
                    "3".to_owned(),
                    "4".to_owned()
                ],
                monocle: true,
            })
        );
        assert!(parse_bspc_report_line("invalid").is_none());
    }

    #[test]
    fn plans_bspwm_config_batch_from_theme() -> Result<(), CompositorError> {
        let input = BspwmThemeInput::from_mode_and_accent(
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
            GeometryConfig {
                rounding: 0,
                border_size: 2,
                gaps_in: 8,
                gaps_out: 12,
            },
        );
        let plans = plan_bspwm_config_batch(&input)?;
        assert_eq!(plans.len(), 6);
        assert_eq!(
            plans[0].args,
            vec!["config", "focused_border_color", "#7aa2f7"]
        );
        assert_eq!(
            plans[1].args,
            vec!["config", "normal_border_color", "#24283b"]
        );
        assert_eq!(
            plans[3].args,
            vec!["config", "presel_feedback_color", "#bb9af7"]
        );
        assert_eq!(plans[4].args, vec!["config", "border_width", "2"]);
        assert_eq!(plans[5].args, vec!["config", "window_gap", "8"]);
        Ok(())
    }

    #[test]
    fn rejects_invalid_desktop_names_and_hex_colors() {
        assert!(validate_bspwm_desktop("1").is_ok());
        assert!(validate_bspwm_desktop("dev_1").is_ok());
        assert!(validate_bspwm_desktop("1;rm -rf /").is_err());
        assert!(validate_bspwm_desktop("").is_err());
        assert!(validate_bspwm_hex("#7aa2f7").is_ok());
        assert!(validate_bspwm_hex("not-a-color").is_err());
    }

    #[test]
    fn renders_bspwm_theme_script_safely() -> Result<(), CompositorError> {
        let input = BspwmThemeInput::from_mode_and_accent(
            ThemeMode::Light,
            HexColor::new("#1d4ed8")?,
            GeometryConfig {
                rounding: 0,
                border_size: 3,
                gaps_in: 6,
                gaps_out: 10,
            },
        );
        let script = render_bspwm_theme_script(&input)?;
        assert!(script.starts_with("#!/bin/sh\n"));
        assert!(script.contains("bspc config focused_border_color #1d4ed8"));
        assert!(script.contains("bspc config normal_border_color #cbd5e1"));
        assert!(script.contains("bspc config border_width 3"));
        assert!(script.contains("bspc config window_gap 6"));
        Ok(())
    }

    #[tokio::test]
    async fn bspwm_backend_dispatches_desktop_node_and_batch_plans() -> Result<(), CompositorError>
    {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let backend = BspwmBackend::with_transport(Box::new(RecordingBspc {
            plans: Arc::clone(&recorded),
        }));
        assert_eq!(backend.name(), "bspwm");
        assert!(backend.apply_report_line("WMDVI-1:f1:O3:LT").is_some());
        assert_eq!(
            backend
                .query_workspace_snapshot()
                .await?
                .map(|s| s.active_workspace),
            Some(3)
        );
        backend.switch_workspace(2).await?;
        backend.move_window_to_workspace(4).await?;
        backend.focus_desktop_named("web").await?;
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::SetActiveBorderColor(HexColor::new(
            "#34d399",
        )?));
        backend.dispatch_batch(&batch).await?;

        let list = recorded.lock().map(|g| g.clone()).unwrap_or_default();
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].args, vec!["desktop", "-f", "^2"]);
        assert_eq!(list[1].args, vec!["node", "-d", "^4"]);
        assert_eq!(list[2].args, vec!["desktop", "-f", "web"]);
        assert_eq!(
            list[3].args,
            vec!["config", "focused_border_color", "#34d399"]
        );
        Ok(())
    }
}
