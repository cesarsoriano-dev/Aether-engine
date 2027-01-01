use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use aether_protocol::{
    DEFAULT_TAG_COUNT, HexColor, KeyboardLayout, PointerAccelProfile, RiverTagAction,
    TagBitmaskState, ThemeMode,
};
use tokio::process::Command;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    MonitorTopologyEntry, SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;
use crate::sway_config::sanitize_sway_cursor_theme;

const COMPOSITOR_NAME: &str = "river";
const RIVERCTL_BIN: &str = "riverctl";
const RIVERCTL_TIMEOUT: Duration = Duration::from_secs(3);
pub const RIVER_THEME_SCRIPT_FILENAME: &str = "aether-theme.sh";
const MAX_LAYOUT_TOKEN_LEN: usize = 64;
const MAX_TITLE_LEN: usize = 256;
const DARK_UNFOCUSED_HEX: &str = "#414868";
const DARK_URGENT_HEX: &str = "#f7768e";
const DARK_BG_HEX: &str = "#1a1b26";
const LIGHT_UNFOCUSED_HEX: &str = "#94a3b8";
const LIGHT_URGENT_HEX: &str = "#dc2626";
const LIGHT_BG_HEX: &str = "#f4f1ea";
static RIVER_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiverctlCommandPlan {
    pub program: &'static str,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiverWorkspaceState {
    pub snapshot: WorkspaceSnapshot,
    pub focused_tags: Vec<u32>,
    pub urgent_tags: Vec<u32>,
}

#[must_use]
pub fn decode_river_tag_mask(mask: u32) -> Vec<u32> {
    let mut tags = Vec::new();
    for bit in 0..32u32 {
        if (mask & (1u32 << bit)) != 0 {
            tags.push(bit.saturating_add(1));
        }
    }
    tags
}

pub fn encode_river_tag_mask(tags: &[u32]) -> Result<u32, CompositorError> {
    let mut mask = 0u32;
    for &tag in tags {
        if !(1..=32).contains(&tag) {
            return Err(CompositorError::ProtocolReply {
                compositor: COMPOSITOR_NAME,
                detail: format!("river tag index out of range 1..=32: {tag}"),
            });
        }
        mask |= 1u32 << (tag - 1);
    }
    Ok(mask)
}

#[must_use]
pub fn decode_tag_mask(mask: u32) -> Vec<u8> {
    let mut tags = Vec::new();
    for bit in 0..32u8 {
        if (mask & (1u32 << u32::from(bit))) != 0 {
            tags.push(bit.saturating_add(1));
        }
    }
    tags
}

pub fn encode_tag_mask(tags: &[u8]) -> Result<u32, CompositorError> {
    if tags.is_empty() {
        return Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "river tag list must not be empty".to_owned(),
        });
    }
    let mut mask = 0u32;
    for &tag in tags {
        if !(1..=32).contains(&tag) {
            return Err(CompositorError::ProtocolReply {
                compositor: COMPOSITOR_NAME,
                detail: format!("river tag index out of range 1..=32: {tag}"),
            });
        }
        mask |= 1u32 << u32::from(tag - 1);
    }
    Ok(mask)
}

#[must_use]
pub fn compute_occupied_mask(view_tag_masks: &[u32]) -> u32 {
    view_tag_masks.iter().copied().fold(0u32, |acc, m| acc | m)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RiverStatusEvent {
    FocusedTags(u32),
    ViewTags(Vec<u32>),
    UrgentTags(u32),
    LayoutName(String),
    FocusedView(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiverStatusReducer {
    state: TagBitmaskState,
}

impl Default for RiverStatusReducer {
    fn default() -> Self {
        Self::new()
    }
}

impl RiverStatusReducer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: TagBitmaskState {
                focused_mask: 1,
                occupied_mask: 1,
                urgent_mask: 0,
                tag_count: DEFAULT_TAG_COUNT,
                layout_symbol: String::new(),
                layout_namespace: None,
                focused_title: None,
            },
        }
    }

    pub fn apply(&mut self, event: RiverStatusEvent) {
        match event {
            RiverStatusEvent::FocusedTags(mask) => {
                self.state.focused_mask = mask;
            }
            RiverStatusEvent::ViewTags(masks) => {
                self.state.occupied_mask = compute_occupied_mask(&masks);
            }
            RiverStatusEvent::UrgentTags(mask) => {
                self.state.urgent_mask = mask;
            }
            RiverStatusEvent::LayoutName(name) => {
                if validate_river_layout_token(&name).is_ok() {
                    self.state.layout_namespace = Some(name.clone());
                    self.state.layout_symbol = name;
                }
            }
            RiverStatusEvent::FocusedView(title) => {
                let cleaned: String = title
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(MAX_TITLE_LEN)
                    .collect();
                let trimmed = cleaned.trim();
                self.state.focused_title = (!trimmed.is_empty()).then(|| trimmed.to_owned());
            }
        }
    }

    #[must_use]
    pub fn state(&self) -> &TagBitmaskState {
        &self.state
    }
}

fn validate_river_layout_token(raw: &str) -> Result<&str, CompositorError> {
    let trimmed = raw.trim();
    let valid_len = !trimmed.is_empty() && trimmed.len() <= MAX_LAYOUT_TOKEN_LEN;
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'));
    if valid_len && valid_chars {
        Ok(trimmed)
    } else {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid river layout token: {raw}"),
        })
    }
}

pub fn plan_border_color_urgent(color: &HexColor) -> Result<RiverctlCommandPlan, CompositorError> {
    let value = format_river_hex_color(color)?;
    Ok(RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args: vec!["border-color-urgent".to_owned(), value],
    })
}

#[must_use]
pub fn plan_xcursor_theme(theme: &str, size: u16) -> RiverctlCommandPlan {
    let clean_theme = sanitize_sway_cursor_theme(theme);
    let clean_size = size.clamp(12, 96);
    RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args: vec![
            "xcursor-theme".to_owned(),
            clean_theme.to_owned(),
            clean_size.to_string(),
        ],
    }
}

pub fn plan_river_action(action: RiverTagAction) -> Result<RiverctlCommandPlan, CompositorError> {
    let args = match action {
        RiverTagAction::SetFocusedTags { mask } if mask != 0 => {
            vec!["set-focused-tags".to_owned(), mask.to_string()]
        }
        RiverTagAction::ToggleFocusedTags { mask } if mask != 0 => {
            vec!["toggle-focused-tags".to_owned(), mask.to_string()]
        }
        RiverTagAction::SetViewTags { mask } if mask != 0 => {
            vec!["set-view-tags".to_owned(), mask.to_string()]
        }
        RiverTagAction::ToggleViewTags { mask } if mask != 0 => {
            vec!["toggle-view-tags".to_owned(), mask.to_string()]
        }
        RiverTagAction::SendLayoutCmd { namespace, command } => {
            let ns = validate_river_layout_token(&namespace)?.to_owned();
            let cmd = validate_river_layout_token(&command)?.to_owned();
            vec!["send-layout-cmd".to_owned(), ns, cmd]
        }
        _ => {
            return Err(CompositorError::ProtocolReply {
                compositor: COMPOSITOR_NAME,
                detail: "river tag bitmask must be non-zero".to_owned(),
            });
        }
    };
    Ok(RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiverThemeInput {
    pub theme_mode: ThemeMode,
    pub focused_color: HexColor,
    pub unfocused_color: Option<HexColor>,
    pub urgent_color: Option<HexColor>,
    pub background_color: Option<HexColor>,
    pub border_width: u16,
    pub cursor_theme: String,
    pub cursor_size: u16,
}

impl RiverThemeInput {
    #[must_use]
    pub fn from_mode_and_accent(
        theme_mode: ThemeMode,
        focused_color: HexColor,
        border_width: u16,
        cursor_theme: String,
        cursor_size: u16,
    ) -> Self {
        Self {
            theme_mode,
            focused_color,
            unfocused_color: None,
            urgent_color: None,
            background_color: None,
            border_width,
            cursor_theme,
            cursor_size,
        }
    }
}

fn format_hex_or_default(opt: Option<&HexColor>, fallback: &str) -> String {
    opt.and_then(|c| format_river_hex_color(c).ok())
        .unwrap_or_else(|| {
            let body = fallback.trim_start_matches('#');
            format!("0x{}", body.to_ascii_lowercase())
        })
}

#[must_use]
pub fn render_river_theme_script(input: &RiverThemeInput) -> String {
    let (default_unfocused, default_urgent, default_bg) = match input.theme_mode {
        ThemeMode::Dark => (DARK_UNFOCUSED_HEX, DARK_URGENT_HEX, DARK_BG_HEX),
        ThemeMode::Light => (LIGHT_UNFOCUSED_HEX, LIGHT_URGENT_HEX, LIGHT_BG_HEX),
    };
    let focused = format_hex_or_default(Some(&input.focused_color), default_unfocused);
    let unfocused = format_hex_or_default(input.unfocused_color.as_ref(), default_unfocused);
    let urgent = format_hex_or_default(input.urgent_color.as_ref(), default_urgent);
    let bg = format_hex_or_default(input.background_color.as_ref(), default_bg);
    let width = input.border_width.clamp(0, 12);
    let cursor = sanitize_sway_cursor_theme(&input.cursor_theme);
    let cursor_size = input.cursor_size.clamp(12, 96);

    let mut out = String::new();
    let _ = writeln!(out, "#!/bin/sh");
    let _ = writeln!(out, "riverctl border-color-focused {focused}");
    let _ = writeln!(out, "riverctl border-color-unfocused {unfocused}");
    let _ = writeln!(out, "riverctl border-color-urgent {urgent}");
    let _ = writeln!(out, "riverctl background-color {bg}");
    let _ = writeln!(out, "riverctl border-width {width}");
    let _ = writeln!(out, "riverctl xcursor-theme {cursor} {cursor_size}");
    out
}

pub fn write_river_theme_script_atomic(
    output_dir: &Path,
    input: &RiverThemeInput,
) -> Result<PathBuf, CompositorError> {
    fs::create_dir_all(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    let target = output_dir.join(RIVER_THEME_SCRIPT_FILENAME);
    let seq = RIVER_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = output_dir.join(format!(
        ".{RIVER_THEME_SCRIPT_FILENAME}.tmp.{}.{seq}",
        std::process::id()
    ));
    let rendered = render_river_theme_script(input);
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

pub fn ensure_river_theme_script_materialized(
    output_dir: &Path,
    input: &RiverThemeInput,
) -> Result<PathBuf, CompositorError> {
    let target = output_dir.join(RIVER_THEME_SCRIPT_FILENAME);
    if target.exists() {
        return Ok(target);
    }
    write_river_theme_script_atomic(output_dir, input)
}

#[must_use]
pub fn map_river_status_to_workspaces(
    focused_mask: u32,
    occupied_mask: u32,
    urgent_mask: u32,
) -> RiverWorkspaceState {
    let focused_tags = decode_river_tag_mask(focused_mask);
    let urgent_tags = decode_river_tag_mask(urgent_mask);
    let mut occupied_workspaces = decode_river_tag_mask(occupied_mask | focused_mask | urgent_mask);
    let active_workspace = focused_tags.first().copied().unwrap_or(1);
    if occupied_workspaces.is_empty() {
        occupied_workspaces.push(active_workspace);
    }
    RiverWorkspaceState {
        snapshot: WorkspaceSnapshot {
            active_workspace,
            occupied_workspaces,
            active_window_class: None,
        },
        focused_tags,
        urgent_tags,
    }
}

pub fn format_river_hex_color(hex: &HexColor) -> Result<String, CompositorError> {
    let raw = hex.as_str().trim();
    let stripped = raw.strip_prefix('#').unwrap_or(raw);
    if stripped.len() != 6 || !stripped.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid river border hex color: {raw}"),
        });
    }
    Ok(format!("0x{}", stripped.to_ascii_lowercase()))
}

pub fn plan_set_focused_tags(tags: &[u32]) -> Result<RiverctlCommandPlan, CompositorError> {
    let mask = encode_river_tag_mask(tags)?;
    Ok(RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args: vec!["set-focused-tags".to_owned(), mask.to_string()],
    })
}

pub fn plan_toggle_focused_tags(tags: &[u32]) -> Result<RiverctlCommandPlan, CompositorError> {
    let mask = encode_river_tag_mask(tags)?;
    Ok(RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args: vec!["toggle-focused-tags".to_owned(), mask.to_string()],
    })
}

pub fn plan_border_color_focused(color: &HexColor) -> Result<RiverctlCommandPlan, CompositorError> {
    let value = format_river_hex_color(color)?;
    Ok(RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args: vec!["border-color-focused".to_owned(), value],
    })
}

pub fn plan_border_color_unfocused(
    color: &HexColor,
) -> Result<RiverctlCommandPlan, CompositorError> {
    let value = format_river_hex_color(color)?;
    Ok(RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args: vec!["border-color-unfocused".to_owned(), value],
    })
}

pub fn plan_background_color(color: &HexColor) -> Result<RiverctlCommandPlan, CompositorError> {
    let value = format_river_hex_color(color)?;
    Ok(RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args: vec!["background-color".to_owned(), value],
    })
}

pub fn plan_river_border_width(width: u16) -> RiverctlCommandPlan {
    RiverctlCommandPlan {
        program: RIVERCTL_BIN,
        args: vec!["border-width".to_owned(), width.to_string()],
    }
}

pub fn detect_river_env(xdg_current_desktop: Option<&str>, river_env: Option<&str>) -> bool {
    if river_env.is_some_and(|v| !v.trim().is_empty()) {
        return true;
    }
    xdg_current_desktop.is_some_and(|raw| {
        raw.to_ascii_lowercase()
            .split(':')
            .any(|part| part.trim() == "river")
    })
}

#[must_use]
pub fn detect_river_from_env() -> bool {
    let desktop = env::var("XDG_CURRENT_DESKTOP").ok();
    let river_marker = env::var("RIVER_ENV").ok();
    detect_river_env(desktop.as_deref(), river_marker.as_deref())
}

pub trait RiverctlTransport: Send + Sync {
    fn execute<'a>(&'a self, plan: &'a RiverctlCommandPlan) -> BackendFuture<'a, ()>;
}

#[derive(Debug, Default)]
pub struct SystemRiverctlTransport;

impl RiverctlTransport for SystemRiverctlTransport {
    fn execute<'a>(&'a self, plan: &'a RiverctlCommandPlan) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut cmd = Command::new(plan.program);
            cmd.args(&plan.args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            let status = tokio::time::timeout(RIVERCTL_TIMEOUT, cmd.status())
                .await
                .map_err(|_| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: "riverctl command timed out".to_owned(),
                })?
                .map_err(|err| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("riverctl execution failed: {err}"),
                })?;
            if !status.success() {
                return Err(CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("riverctl exited with {status}"),
                });
            }
            Ok(())
        })
    }
}

pub struct RiverBackend {
    transport: Box<dyn RiverctlTransport>,
    state: Mutex<RiverWorkspaceState>,
    status: Mutex<RiverStatusReducer>,
}

impl RiverBackend {
    #[must_use]
    pub fn from_env() -> Option<Self> {
        detect_river_from_env().then(|| Self::with_transport(Box::new(SystemRiverctlTransport)))
    }

    #[must_use]
    pub fn with_transport(transport: Box<dyn RiverctlTransport>) -> Self {
        Self {
            transport,
            state: Mutex::new(map_river_status_to_workspaces(1, 1, 0)),
            status: Mutex::new(RiverStatusReducer::new()),
        }
    }

    pub fn update_status(&self, focused_mask: u32, occupied_mask: u32, urgent_mask: u32) {
        let next = map_river_status_to_workspaces(focused_mask, occupied_mask, urgent_mask);
        if let Ok(mut guard) = self.state.lock() {
            *guard = next;
        }
        if let Ok(mut guard) = self.status.lock() {
            guard.apply(RiverStatusEvent::FocusedTags(focused_mask));
            guard.apply(RiverStatusEvent::ViewTags(vec![occupied_mask]));
            guard.apply(RiverStatusEvent::UrgentTags(urgent_mask));
        }
    }

    pub fn apply_status_event(&self, event: RiverStatusEvent) {
        if let Ok(mut guard) = self.status.lock() {
            guard.apply(event);
        }
    }

    #[must_use]
    pub fn current_tag_state(&self) -> TagBitmaskState {
        self.status
            .lock()
            .map(|guard| guard.state().clone())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn workspace_state(&self) -> RiverWorkspaceState {
        self.state
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_else(|_| map_river_status_to_workspaces(1, 1, 0))
    }

    pub async fn apply_theme_colors(
        &self,
        focused: &HexColor,
        unfocused: &HexColor,
        background: &HexColor,
    ) -> Result<(), CompositorError> {
        let plans = [
            plan_border_color_focused(focused)?,
            plan_border_color_unfocused(unfocused)?,
            plan_background_color(background)?,
        ];
        for plan in &plans {
            self.transport.execute(plan).await?;
        }
        Ok(())
    }
}

impl CompositorBackend for RiverBackend {
    fn name(&self) -> &'static str {
        COMPOSITOR_NAME
    }

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            for action in batch.actions() {
                match action {
                    CompositorAction::ApplyGeometry(geom) => {
                        let plan = plan_river_border_width(geom.border_size);
                        self.transport.execute(&plan).await?;
                    }
                    CompositorAction::SetActiveBorderColor(hex) => {
                        let plan = plan_border_color_focused(hex)?;
                        self.transport.execute(&plan).await?;
                    }
                    CompositorAction::SwitchWorkspace(id) => {
                        let plan = plan_set_focused_tags(&[*id])?;
                        self.transport.execute(&plan).await?;
                    }
                    CompositorAction::MoveWindowToWorkspace(id) => {
                        let mask = encode_river_tag_mask(&[*id])?;
                        let plan = RiverctlCommandPlan {
                            program: RIVERCTL_BIN,
                            args: vec!["set-view-tags".to_owned(), mask.to_string()],
                        };
                        self.transport.execute(&plan).await?;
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
        Box::pin(async { Ok(()) })
    }

    fn set_keyboard_layout<'a>(&'a self, _layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn set_pointer_accel<'a>(&'a self, _profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let plan = plan_set_focused_tags(&[id])?;
            self.transport.execute(&plan).await?;
            self.update_status(
                encode_river_tag_mask(&[id])?,
                self.workspace_state()
                    .snapshot
                    .occupied_workspaces
                    .iter()
                    .fold(0u32, |acc, &t| {
                        acc | encode_river_tag_mask(&[t]).unwrap_or(0)
                    }),
                0,
            );
            Ok(())
        })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mask = encode_river_tag_mask(&[id])?;
            let plan = RiverctlCommandPlan {
                program: RIVERCTL_BIN,
                args: vec!["set-view-tags".to_owned(), mask.to_string()],
            };
            self.transport.execute(&plan).await
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async move { Ok(Some(self.workspace_state().snapshot)) })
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

    fn dispatch_river_action<'a>(&'a self, action: RiverTagAction) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let plan = plan_river_action(action)?;
            self.transport.execute(&plan).await
        })
    }

    fn query_tag_bitmask_state<'a>(&'a self) -> BackendFuture<'a, Option<TagBitmaskState>> {
        Box::pin(async move { Ok(Some(self.current_tag_state())) })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    struct RecordingRiverTransport {
        plans: Arc<Mutex<Vec<RiverctlCommandPlan>>>,
    }

    impl RiverctlTransport for RecordingRiverTransport {
        fn execute<'a>(&'a self, plan: &'a RiverctlCommandPlan) -> BackendFuture<'a, ()> {
            let owned = plan.clone();
            Box::pin(async move {
                if let Ok(mut guard) = self.plans.lock() {
                    guard.push(owned);
                }
                Ok(())
            })
        }
    }

    #[test]
    fn encodes_decodes_multi_tag_bitmasks_and_rejects_invalid_tags() -> Result<(), CompositorError>
    {
        let mask = encode_river_tag_mask(&[1, 3, 5, 32])?;
        assert_eq!(decode_river_tag_mask(mask), vec![1, 3, 5, 32]);
        assert!(encode_river_tag_mask(&[0]).is_err());
        assert!(encode_river_tag_mask(&[33]).is_err());

        let mapped = map_river_status_to_workspaces(0b0101, 0b0011, 0b1000);
        assert_eq!(mapped.focused_tags, vec![1, 3]);
        assert_eq!(mapped.urgent_tags, vec![4]);
        assert_eq!(mapped.snapshot.active_workspace, 1);
        assert_eq!(mapped.snapshot.occupied_workspaces, vec![1, 2, 3, 4]);
        Ok(())
    }

    #[tokio::test]
    async fn plans_and_dispatches_riverctl_theme_and_tag_commands() -> Result<(), CompositorError> {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let backend = RiverBackend::with_transport(Box::new(RecordingRiverTransport {
            plans: Arc::clone(&recorded),
        }));
        let focused = HexColor::new("#7aa2f7")?;
        let unfocused = HexColor::new("#414868")?;
        let bg = HexColor::new("#1a1b26")?;
        backend
            .apply_theme_colors(&focused, &unfocused, &bg)
            .await?;
        backend.switch_workspace(4).await?;
        let toggle = plan_toggle_focused_tags(&[2, 4])?;
        assert_eq!(toggle.args, vec!["toggle-focused-tags", "10"]);

        let list = recorded.lock().map(|g| g.clone()).unwrap_or_default();
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].args, vec!["border-color-focused", "0x7aa2f7"]);
        assert_eq!(list[1].args, vec!["border-color-unfocused", "0x414868"]);
        assert_eq!(list[2].args, vec!["background-color", "0x1a1b26"]);
        assert_eq!(list[3].args, vec!["set-focused-tags", "8"]);
        Ok(())
    }

    #[test]
    fn encodes_and_decodes_u8_tag_masks() -> Result<(), CompositorError> {
        let mask = encode_tag_mask(&[1, 4, 9, 32])?;
        assert_eq!(decode_tag_mask(mask), vec![1, 4, 9, 32]);
        assert!(encode_tag_mask(&[]).is_err());
        assert!(encode_tag_mask(&[0]).is_err());
        assert!(encode_tag_mask(&[33]).is_err());
        Ok(())
    }

    #[test]
    fn folds_occupied_mask_across_multiple_views() {
        assert_eq!(compute_occupied_mask(&[]), 0);
        assert_eq!(compute_occupied_mask(&[0b0001, 0b0100, 0b0110]), 0b0111);
    }

    #[test]
    fn reducer_tracks_urgent_layout_and_title() {
        let mut reducer = RiverStatusReducer::new();
        reducer.apply(RiverStatusEvent::FocusedTags(0b0010));
        reducer.apply(RiverStatusEvent::ViewTags(vec![0b0011, 0b1000]));
        reducer.apply(RiverStatusEvent::UrgentTags(0b0100));
        reducer.apply(RiverStatusEvent::LayoutName("rivertile".to_owned()));
        reducer.apply(RiverStatusEvent::FocusedView("  foot — cargo\n".to_owned()));
        let s = reducer.state();
        assert_eq!(s.focused_mask, 0b0010);
        assert_eq!(s.occupied_mask, 0b1011);
        assert_eq!(s.urgent_mask, 0b0100);
        assert_eq!(s.layout_namespace.as_deref(), Some("rivertile"));
        assert_eq!(s.layout_symbol, "rivertile");
        assert_eq!(s.focused_title.as_deref(), Some("foot — cargo"));
    }

    #[test]
    fn renders_river_theme_script_and_urgent_color() -> Result<(), CompositorError> {
        let input = RiverThemeInput::from_mode_and_accent(
            ThemeMode::Dark,
            HexColor::new("#7aa2f7")?,
            2,
            "Bibata-Modern-Ice".to_owned(),
            24,
        );
        let script = render_river_theme_script(&input);
        assert!(script.starts_with("#!/bin/sh\n"));
        assert!(script.contains("riverctl border-color-focused 0x7aa2f7"));
        assert!(script.contains("riverctl border-color-unfocused 0x414868"));
        assert!(script.contains("riverctl border-color-urgent 0xf7768e"));
        assert!(script.contains("riverctl background-color 0x1a1b26"));
        assert!(script.contains("riverctl border-width 2"));
        assert!(script.contains("riverctl xcursor-theme Bibata-Modern-Ice 24"));
        let urgent = plan_border_color_urgent(&HexColor::new("#f7768e")?)?;
        assert_eq!(urgent.args, vec!["border-color-urgent", "0xf7768e"]);
        assert_eq!(
            plan_xcursor_theme("bad;name", 200).args,
            vec!["xcursor-theme", "default", "96"]
        );
        Ok(())
    }

    #[test]
    fn rejects_injection_in_layout_commands() -> Result<(), CompositorError> {
        let ok = plan_river_action(RiverTagAction::SendLayoutCmd {
            namespace: "rivertile".to_owned(),
            command: "main-count+1".to_owned(),
        })?;
        assert_eq!(
            ok.args,
            vec!["send-layout-cmd", "rivertile", "main-count+1"]
        );
        assert!(
            plan_river_action(RiverTagAction::SendLayoutCmd {
                namespace: "river;rm".to_owned(),
                command: "next".to_owned(),
            })
            .is_err()
        );
        assert!(
            plan_river_action(RiverTagAction::SendLayoutCmd {
                namespace: "rivertile".to_owned(),
                command: "$(id)".to_owned(),
            })
            .is_err()
        );
        assert!(plan_river_action(RiverTagAction::SetFocusedTags { mask: 0 }).is_err());
        Ok(())
    }

    #[test]
    fn detects_river_edition_from_env() {
        assert!(detect_river_env(Some("river"), None));
        assert!(detect_river_env(Some("wlroots:River"), None));
        assert!(detect_river_env(None, Some("1")));
        assert!(!detect_river_env(Some("Hyprland"), None));
    }
}
