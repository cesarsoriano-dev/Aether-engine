use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{
    DEFAULT_TAG_COUNT, GeometryConfig, HexColor, KeyboardLayout, MangoAction, PointerAccelProfile,
    TagBitmaskState, ThemeMode,
};

use crate::backend::{
    BackendFuture, CompositorBackend, CompositorBatch, CompositorEvent, CompositorWindowInfo,
    MonitorTopologyEntry, SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;
use crate::labwc_config::sanitize_themerc_hex;
use crate::wayland_std::{
    UnconnectedWaylandStdTransport, WaylandStdBackend, WaylandStdFlavor, parse_dwl_ipc_tag_line,
};

pub const MANGOWC_THEME_CONF_FILENAME: &str = "aether-theme.conf";
const MAX_LAYOUT_SYMBOL_LEN: usize = 16;
const MAX_TITLE_LEN: usize = 256;
const MAX_GAP_PX: u16 = 64;
const MAX_BORDER_PX: u16 = 12;
const DARK_BORDER_HEX: &str = "#414868";
const DARK_URGENT_HEX: &str = "#f7768e";
const LIGHT_BORDER_HEX: &str = "#94a3b8";
const LIGHT_URGENT_HEX: &str = "#dc2626";
static MANGO_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MangoStatusEvent {
    Tags {
        occupied_mask: u32,
        focused_mask: u32,
        urgent_mask: u32,
    },
    Layout {
        symbol: String,
    },
    Title {
        title: String,
    },
}

fn is_safe_layout_symbol(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && trimmed.len() <= MAX_LAYOUT_SYMBOL_LEN
        && trimmed.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    '[' | ']' | '<' | '>' | '=' | '-' | '_' | '|' | '/' | '+' | '@' | ':'
                )
        })
}

fn sanitize_title(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(MAX_TITLE_LEN)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[must_use]
pub fn parse_mangowc_status_line(line: &str) -> Option<MangoStatusEvent> {
    if let Some(tag_ev) = parse_dwl_ipc_tag_line(line) {
        return Some(MangoStatusEvent::Tags {
            occupied_mask: tag_ev.occupied_mask,
            focused_mask: tag_ev.active_mask,
            urgent_mask: tag_ev.urgent_mask,
        });
    }
    let mut parts = line.splitn(3, char::is_whitespace);
    let monitor = parts.next()?.trim();
    if monitor.is_empty() {
        return None;
    }
    let kind = parts.next()?.trim();
    let rest = parts.next()?.trim();
    match kind {
        "layout" => is_safe_layout_symbol(rest).then(|| MangoStatusEvent::Layout {
            symbol: rest.to_owned(),
        }),
        "title" => Some(MangoStatusEvent::Title {
            title: sanitize_title(rest),
        }),
        _ => None,
    }
}

pub fn apply_mangowc_status_event(state: &mut TagBitmaskState, ev: MangoStatusEvent) {
    match ev {
        MangoStatusEvent::Tags {
            occupied_mask,
            focused_mask,
            urgent_mask,
        } => {
            state.occupied_mask = occupied_mask;
            state.focused_mask = focused_mask;
            state.urgent_mask = urgent_mask;
            if state.tag_count == 0 {
                state.tag_count = DEFAULT_TAG_COUNT;
            }
        }
        MangoStatusEvent::Layout { symbol } => {
            state.layout_symbol = symbol;
        }
        MangoStatusEvent::Title { title } => {
            state.focused_title = (!title.is_empty()).then_some(title);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MangoThemeInput {
    pub theme_mode: ThemeMode,
    pub focus_color: HexColor,
    pub border_color: Option<HexColor>,
    pub urgent_color: Option<HexColor>,
    pub geometry: GeometryConfig,
}

impl MangoThemeInput {
    #[must_use]
    pub fn from_mode_and_focus(
        theme_mode: ThemeMode,
        focus_color: HexColor,
        geometry: GeometryConfig,
    ) -> Self {
        Self {
            theme_mode,
            focus_color,
            border_color: None,
            urgent_color: None,
            geometry,
        }
    }
}

fn format_mango_rgba(hex: &str, fallback: &str) -> String {
    let clean = sanitize_themerc_hex(hex, fallback);
    let body = clean.trim_start_matches('#');
    format!("0x{body}ff")
}

#[must_use]
pub fn render_mangowc_theme_conf(input: &MangoThemeInput) -> String {
    let (default_border, default_urgent) = match input.theme_mode {
        ThemeMode::Dark => (DARK_BORDER_HEX, DARK_URGENT_HEX),
        ThemeMode::Light => (LIGHT_BORDER_HEX, LIGHT_URGENT_HEX),
    };
    let focus_rgba = format_mango_rgba(input.focus_color.as_str(), default_border);
    let border_rgba = input.border_color.as_ref().map_or_else(
        || format_mango_rgba(default_border, default_border),
        |c| format_mango_rgba(c.as_str(), default_border),
    );
    let urgent_rgba = input.urgent_color.as_ref().map_or_else(
        || format_mango_rgba(default_urgent, default_urgent),
        |c| format_mango_rgba(c.as_str(), default_urgent),
    );
    let border_px = input.geometry.border_size.clamp(0, MAX_BORDER_PX);
    let gap_in = input.geometry.gaps_in.clamp(0, MAX_GAP_PX);
    let gap_out = input.geometry.gaps_out.clamp(0, MAX_GAP_PX);

    let mut out = String::new();
    let _ = writeln!(out, "borderpx={border_px}");
    let _ = writeln!(out, "gappih={gap_in}");
    let _ = writeln!(out, "gappiv={gap_in}");
    let _ = writeln!(out, "gappoh={gap_out}");
    let _ = writeln!(out, "gappov={gap_out}");
    let _ = writeln!(out, "bordercolor={border_rgba}");
    let _ = writeln!(out, "focuscolor={focus_rgba}");
    let _ = writeln!(out, "urgentcolor={urgent_rgba}");
    out
}

pub fn write_mangowc_theme_conf_atomic(
    output_dir: &Path,
    input: &MangoThemeInput,
) -> Result<PathBuf, CompositorError> {
    fs::create_dir_all(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    let target = output_dir.join(MANGOWC_THEME_CONF_FILENAME);
    let seq = MANGO_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = output_dir.join(format!(
        ".{MANGOWC_THEME_CONF_FILENAME}.tmp.{}.{seq}",
        std::process::id()
    ));
    let rendered = render_mangowc_theme_conf(input);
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

pub fn ensure_mangowc_theme_conf_materialized(
    output_dir: &Path,
    input: &MangoThemeInput,
) -> Result<PathBuf, CompositorError> {
    let target = output_dir.join(MANGOWC_THEME_CONF_FILENAME);
    if target.exists() {
        return Ok(target);
    }
    write_mangowc_theme_conf_atomic(output_dir, input)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MangoCommandPlan {
    pub argv: Vec<String>,
}

pub fn plan_mango_action(action: MangoAction) -> Result<MangoCommandPlan, CompositorError> {
    if let Err(detail) = action.validate() {
        return Err(CompositorError::ProtocolReply {
            compositor: "mangowc",
            detail: detail.to_owned(),
        });
    }
    let argv = match action {
        MangoAction::ViewTag { mask } => vec!["mmsg".to_owned(), "-t".to_owned(), mask.to_string()],
        MangoAction::ToggleTag { mask } => vec![
            "mmsg".to_owned(),
            "-d".to_owned(),
            format!("toggleview,{mask}"),
        ],
        MangoAction::CycleLayout => vec![
            "mmsg".to_owned(),
            "-d".to_owned(),
            "switch_layout".to_owned(),
        ],
        MangoAction::FocusStackNext => vec![
            "mmsg".to_owned(),
            "-d".to_owned(),
            "focusstack,next".to_owned(),
        ],
        MangoAction::FocusStackPrev => vec![
            "mmsg".to_owned(),
            "-d".to_owned(),
            "focusstack,prev".to_owned(),
        ],
    };
    Ok(MangoCommandPlan { argv })
}

pub trait MangoTransport: Send + Sync {
    fn execute<'a>(&'a self, plan: MangoCommandPlan) -> BackendFuture<'a, ()>;
}

#[derive(Debug, Default)]
pub struct UnconnectedMangoTransport;

impl MangoTransport for UnconnectedMangoTransport {
    fn execute<'a>(&'a self, _plan: MangoCommandPlan) -> BackendFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}

pub struct MangoBackend {
    inner: WaylandStdBackend,
    transport: Box<dyn MangoTransport>,
    tag_state: Mutex<TagBitmaskState>,
}

impl MangoBackend {
    #[must_use]
    pub fn new(transport: Box<dyn MangoTransport>) -> Self {
        Self {
            inner: WaylandStdBackend::with_transport(
                WaylandStdFlavor::Mangowc,
                Box::new(UnconnectedWaylandStdTransport),
            ),
            transport,
            tag_state: Mutex::new(TagBitmaskState::default()),
        }
    }

    pub fn apply_status_line(&self, line: &str) -> Option<MangoStatusEvent> {
        let ev = parse_mangowc_status_line(line)?;
        if let Ok(mut guard) = self.tag_state.lock() {
            apply_mangowc_status_event(&mut guard, ev.clone());
        }
        Some(ev)
    }

    #[must_use]
    pub fn current_tag_state(&self) -> TagBitmaskState {
        self.tag_state.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl CompositorBackend for MangoBackend {
    fn name(&self) -> &'static str {
        "mangowc"
    }

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        self.inner.dispatch_batch(batch)
    }

    fn apply_surgical_rule<'a>(&'a self, rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()> {
        self.inner.apply_surgical_rule(rule)
    }

    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        self.inner.set_keyboard_layout(layout)
    }

    fn set_pointer_accel<'a>(&'a self, profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        self.inner.set_pointer_accel(profile)
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        let mask = 1u32.checked_shl(id.saturating_sub(1)).unwrap_or(1);
        self.dispatch_mango_action(MangoAction::ViewTag { mask })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        self.inner.move_window_to_workspace(id)
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        self.inner.query_workspace_snapshot()
    }

    fn query_clients<'a>(&'a self) -> BackendFuture<'a, Vec<CompositorWindowInfo>> {
        self.inner.query_clients()
    }

    fn query_active_window<'a>(&'a self) -> BackendFuture<'a, Option<CompositorWindowInfo>> {
        self.inner.query_active_window()
    }

    fn query_monitor_topology<'a>(&'a self) -> BackendFuture<'a, Vec<MonitorTopologyEntry>> {
        self.inner.query_monitor_topology()
    }

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
        self.inner.clone_event_listener()
    }

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>> {
        self.inner.next_event()
    }

    fn dispatch_mango_action<'a>(&'a self, action: MangoAction) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let plan = plan_mango_action(action)?;
            self.transport.execute(plan).await
        })
    }

    fn query_tag_bitmask_state<'a>(&'a self) -> BackendFuture<'a, Option<TagBitmaskState>> {
        Box::pin(async move { Ok(Some(self.current_tag_state())) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dwl_tag_mask_into_tag_bitmask_state() {
        let mut state = TagBitmaskState::default();
        let ev = parse_mangowc_status_line("eDP-1 tags 5 1 2");
        assert_eq!(
            ev,
            Some(MangoStatusEvent::Tags {
                occupied_mask: 5,
                focused_mask: 1,
                urgent_mask: 2,
            })
        );
        if let Some(parsed) = ev {
            apply_mangowc_status_event(&mut state, parsed);
        }
        assert_eq!(state.occupied_mask, 5);
        assert_eq!(state.focused_mask, 1);
        assert_eq!(state.urgent_mask, 2);
        assert_eq!(state.tag_count, DEFAULT_TAG_COUNT);
    }

    #[test]
    fn extracts_layout_symbols_and_sanitized_title() {
        let mut state = TagBitmaskState::default();
        for sym in ["[]=", "><>", "[M]", "T", "S"] {
            let ev = parse_mangowc_status_line(&format!("DP-1 layout {sym}"));
            assert_eq!(
                ev,
                Some(MangoStatusEvent::Layout {
                    symbol: sym.to_owned(),
                })
            );
            if let Some(parsed) = ev {
                apply_mangowc_status_event(&mut state, parsed);
            }
            assert_eq!(state.layout_symbol, sym);
        }
        let title_ev = parse_mangowc_status_line("DP-1 title foot — nvim");
        if let Some(parsed) = title_ev {
            apply_mangowc_status_event(&mut state, parsed);
        }
        assert_eq!(state.focused_title.as_deref(), Some("foot — nvim"));
    }

    #[test]
    fn renders_mangowc_theme_conf_with_rgba_tokens() -> Result<(), aether_protocol::ProtocolError> {
        let input = MangoThemeInput::from_mode_and_focus(
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
            GeometryConfig {
                rounding: 8,
                border_size: 2,
                gaps_in: 6,
                gaps_out: 12,
            },
        );
        let conf = render_mangowc_theme_conf(&input);
        assert!(conf.contains("borderpx=2"));
        assert!(conf.contains("gappih=6"));
        assert!(conf.contains("gappiv=6"));
        assert!(conf.contains("gappoh=12"));
        assert!(conf.contains("gappov=12"));
        assert!(conf.contains("focuscolor=0x7aa2f7ff"));
        assert!(conf.contains("bordercolor=0x414868ff"));
        assert!(conf.contains("urgentcolor=0xf7768eff"));
        Ok(())
    }

    #[test]
    fn rejects_invalid_layout_and_status_tokens() {
        assert_eq!(parse_mangowc_status_line("DP-1 layout $(evil)"), None);
        assert_eq!(parse_mangowc_status_line("DP-1 layout a;rm"), None);
        assert_eq!(parse_mangowc_status_line("DP-1 unknown foo"), None);
        assert_eq!(parse_mangowc_status_line("   "), None);
    }

    #[test]
    fn plans_all_mango_actions_and_rejects_zero_mask() -> Result<(), CompositorError> {
        assert_eq!(
            plan_mango_action(MangoAction::ViewTag { mask: 0b100 })?.argv,
            vec!["mmsg", "-t", "4"]
        );
        assert_eq!(
            plan_mango_action(MangoAction::ToggleTag { mask: 0b10 })?.argv,
            vec!["mmsg", "-d", "toggleview,2"]
        );
        assert_eq!(
            plan_mango_action(MangoAction::CycleLayout)?.argv,
            vec!["mmsg", "-d", "switch_layout"]
        );
        assert_eq!(
            plan_mango_action(MangoAction::FocusStackNext)?.argv,
            vec!["mmsg", "-d", "focusstack,next"]
        );
        assert_eq!(
            plan_mango_action(MangoAction::FocusStackPrev)?.argv,
            vec!["mmsg", "-d", "focusstack,prev"]
        );
        assert!(plan_mango_action(MangoAction::ViewTag { mask: 0 }).is_err());
        Ok(())
    }
}
