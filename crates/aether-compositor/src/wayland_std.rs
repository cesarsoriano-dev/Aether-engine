use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{
    GeometryConfig, HexColor, KeyboardLayout, LabwcTaskbarState, LabwcWindowAction,
    PointerAccelProfile, ToplevelWindowItem, WindowId,
};

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    CompositorWindowInfo, MonitorTopologyEntry, SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;

pub const LABWC_THEMERC_OVERRIDE_FILENAME: &str = "themerc-override";
pub const EXT_WORKSPACE_STATE_ACTIVE: u32 = 1;
pub const EXT_WORKSPACE_STATE_URGENT: u32 = 2;
pub const EXT_WORKSPACE_STATE_HIDDEN: u32 = 4;
static LABWC_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaylandStdFlavor {
    Labwc,
    Mangowc,
    GenericWlroots,
}

impl WaylandStdFlavor {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Labwc => "labwc",
            Self::Mangowc => "mangowc",
            Self::GenericWlroots => "wlroots",
        }
    }
}

fn non_empty(value: Option<&str>) -> bool {
    value.is_some_and(|raw| !raw.trim().is_empty())
}

#[must_use]
pub fn detect_wayland_std_flavor(
    labwc_pid: Option<&str>,
    mangowc_env: Option<&str>,
    xdg_current_desktop: Option<&str>,
) -> Option<WaylandStdFlavor> {
    if non_empty(labwc_pid) {
        return Some(WaylandStdFlavor::Labwc);
    }
    if non_empty(mangowc_env) {
        return Some(WaylandStdFlavor::Mangowc);
    }
    let desktop = xdg_current_desktop?.to_ascii_lowercase();
    let mut fallback_wlroots = false;
    for part in desktop.split(':') {
        let token = part.trim();
        if token == "labwc" {
            return Some(WaylandStdFlavor::Labwc);
        }
        if token == "mangowc" || token == "mango" {
            return Some(WaylandStdFlavor::Mangowc);
        }
        if token == "wlroots" || token == "dwl" {
            fallback_wlroots = true;
        }
    }
    fallback_wlroots.then_some(WaylandStdFlavor::GenericWlroots)
}

#[must_use]
pub fn detect_wayland_std_flavor_from_env() -> Option<WaylandStdFlavor> {
    let labwc_pid = env::var("LABWC_PID").ok();
    let mangowc = env::var("MANGOWC").ok();
    let desktop = env::var("XDG_CURRENT_DESKTOP").ok();
    detect_wayland_std_flavor(labwc_pid.as_deref(), mangowc.as_deref(), desktop.as_deref())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtWorkspaceEvent {
    GroupCreated { group_id: String },
    WorkspaceCreated { id: String, group_id: String },
    WorkspaceCoordinates { id: String, coordinates: Vec<u32> },
    WorkspaceName { id: String, name: String },
    WorkspaceState { id: String, state_mask: u32 },
    WorkspaceRemoved { id: String },
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForeignToplevelEvent {
    Created {
        handle: String,
    },
    AppId {
        handle: String,
        app_id: String,
    },
    Title {
        handle: String,
        title: String,
    },
    Activated {
        handle: String,
        active: bool,
    },
    StateChanged {
        handle: String,
        minimized: bool,
        maximized: bool,
        fullscreen: bool,
    },
    Closed {
        handle: String,
    },
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DwlIpcTagEvent {
    pub monitor: String,
    pub occupied_mask: u32,
    pub active_mask: u32,
    pub urgent_mask: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaylandStdProtocolEvent {
    Workspace(ExtWorkspaceEvent),
    Toplevel(ForeignToplevelEvent),
    DwlTag(DwlIpcTagEvent),
}

#[must_use]
pub fn parse_dwl_ipc_tag_line(line: &str) -> Option<DwlIpcTagEvent> {
    let mut parts = line.split_whitespace();
    let monitor = parts.next()?.trim();
    if monitor.is_empty() {
        return None;
    }
    let kind = parts.next()?;
    if kind != "tags" {
        return None;
    }
    let occupied_mask = parts.next()?.parse::<u32>().ok()?;
    let active_mask = parts.next()?.parse::<u32>().ok()?;
    let urgent_mask = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    Some(DwlIpcTagEvent {
        monitor: monitor.to_owned(),
        occupied_mask,
        active_mask,
        urgent_mask,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TrackedWorkspace {
    group_id: String,
    name: String,
    numeric_id: Option<u32>,
    state_mask: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TrackedToplevel {
    app_id: String,
    title: String,
    active: bool,
    is_minimized: bool,
    is_maximized: bool,
    is_fullscreen: bool,
}

pub type WaylandStdStateReducer = WaylandStdState;

#[derive(Debug, Clone, Default)]
pub struct WaylandStdState {
    groups: Vec<String>,
    workspaces: BTreeMap<String, TrackedWorkspace>,
    toplevels: BTreeMap<String, TrackedToplevel>,
    focused_handle: Option<String>,
    active_workspace_id: u32,
    occupied_workspaces: Vec<u32>,
}

impl WaylandStdState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            active_workspace_id: 1,
            ..Self::default()
        }
    }

    pub fn apply_event(&mut self, event: WaylandStdProtocolEvent) -> Option<CompositorEvent> {
        match event {
            WaylandStdProtocolEvent::Workspace(ev) => self.apply_workspace_event(ev),
            WaylandStdProtocolEvent::Toplevel(ev) => self.apply_toplevel_event(ev),
            WaylandStdProtocolEvent::DwlTag(ev) => self.apply_dwl_tag_event(ev),
        }
    }

    fn apply_workspace_event(&mut self, ev: ExtWorkspaceEvent) -> Option<CompositorEvent> {
        match ev {
            ExtWorkspaceEvent::GroupCreated { group_id } => {
                if !self.groups.contains(&group_id) {
                    self.groups.push(group_id);
                }
                None
            }
            ExtWorkspaceEvent::WorkspaceCreated { id, group_id } => {
                self.workspaces
                    .entry(id)
                    .or_insert_with(|| TrackedWorkspace {
                        group_id,
                        ..TrackedWorkspace::default()
                    });
                None
            }
            ExtWorkspaceEvent::WorkspaceCoordinates { id, coordinates } => {
                if let Some(ws) = self.workspaces.get_mut(&id)
                    && let Some(first) = coordinates.first().copied()
                {
                    ws.numeric_id = Some(first.saturating_add(1));
                }
                None
            }
            ExtWorkspaceEvent::WorkspaceName { id, name } => {
                let parsed = name.trim().parse::<u32>().ok().filter(|n| *n > 0);
                if let Some(ws) = self.workspaces.get_mut(&id) {
                    ws.name = name;
                    if let Some(num) = parsed {
                        ws.numeric_id = Some(num);
                    }
                }
                self.recompute_occupied();
                parsed.map(|id| CompositorEvent::WorkspaceCreated { id })
            }
            ExtWorkspaceEvent::WorkspaceState { id, state_mask } => {
                let numeric = if let Some(ws) = self.workspaces.get_mut(&id) {
                    ws.state_mask = state_mask;
                    ws.numeric_id
                } else {
                    None
                };
                self.recompute_occupied();
                let num = numeric?;
                if (state_mask & EXT_WORKSPACE_STATE_ACTIVE) != 0 {
                    self.active_workspace_id = num;
                    return Some(CompositorEvent::WorkspaceFocused { id: num });
                }
                None
            }
            ExtWorkspaceEvent::WorkspaceRemoved { id } => {
                let removed = self.workspaces.remove(&id);
                self.recompute_occupied();
                removed
                    .and_then(|ws| ws.numeric_id)
                    .map(|id| CompositorEvent::WorkspaceDestroyed { id })
            }
            ExtWorkspaceEvent::Done => None,
        }
    }

    fn apply_toplevel_event(&mut self, ev: ForeignToplevelEvent) -> Option<CompositorEvent> {
        match ev {
            ForeignToplevelEvent::Created { handle } => {
                self.toplevels.entry(handle).or_default();
                None
            }
            ForeignToplevelEvent::AppId { handle, app_id } => {
                let is_focused = self.focused_handle.as_deref() == Some(handle.as_str());
                let title = {
                    let entry = self.toplevels.get_mut(&handle)?;
                    entry.app_id = app_id.clone();
                    entry.title.clone()
                };
                if is_focused {
                    return Some(CompositorEvent::ActiveWindowChanged {
                        class: (!app_id.trim().is_empty()).then_some(app_id),
                        title,
                    });
                }
                None
            }
            ForeignToplevelEvent::Title { handle, title } => {
                let is_focused = self.focused_handle.as_deref() == Some(handle.as_str());
                let class = {
                    let entry = self.toplevels.get_mut(&handle)?;
                    entry.title = title.clone();
                    (!entry.app_id.trim().is_empty()).then(|| entry.app_id.clone())
                };
                if is_focused {
                    return Some(CompositorEvent::ActiveWindowChanged { class, title });
                }
                None
            }
            ForeignToplevelEvent::Activated { handle, active } => {
                let (class, title) = {
                    let entry = self.toplevels.get_mut(&handle)?;
                    entry.active = active;
                    (
                        (!entry.app_id.trim().is_empty()).then(|| entry.app_id.clone()),
                        entry.title.clone(),
                    )
                };
                if active {
                    self.focused_handle = Some(handle);
                    return Some(CompositorEvent::ActiveWindowChanged { class, title });
                }
                if self.focused_handle.as_deref() == Some(handle.as_str()) {
                    self.focused_handle = None;
                }
                None
            }
            ForeignToplevelEvent::StateChanged {
                handle,
                minimized,
                maximized,
                fullscreen,
            } => {
                let entry = self.toplevels.get_mut(&handle)?;
                entry.is_minimized = minimized;
                entry.is_maximized = maximized;
                entry.is_fullscreen = fullscreen;
                None
            }
            ForeignToplevelEvent::Closed { handle } => {
                self.toplevels.remove(&handle);
                if self.focused_handle.as_deref() == Some(handle.as_str()) {
                    self.focused_handle = None;
                }
                let window_id = WindowId::new(handle).ok()?;
                Some(CompositorEvent::WindowClosed { window_id })
            }
            ForeignToplevelEvent::Done => None,
        }
    }

    fn apply_dwl_tag_event(&mut self, ev: DwlIpcTagEvent) -> Option<CompositorEvent> {
        let mut occupied = Vec::new();
        for bit in 0..32u32 {
            if (ev.occupied_mask & (1u32 << bit)) != 0 || (ev.active_mask & (1u32 << bit)) != 0 {
                occupied.push(bit.saturating_add(1));
            }
        }
        if !occupied.is_empty() {
            self.occupied_workspaces = occupied;
        }
        let active_bit = (0..32u32).find(|bit| (ev.active_mask & (1u32 << bit)) != 0)?;
        let active_id = active_bit.saturating_add(1);
        self.active_workspace_id = active_id;
        Some(CompositorEvent::WorkspaceFocused { id: active_id })
    }

    fn recompute_occupied(&mut self) {
        let mut ids: Vec<u32> = self
            .workspaces
            .values()
            .filter_map(|ws| {
                let is_active = (ws.state_mask & EXT_WORKSPACE_STATE_ACTIVE) != 0;
                let is_hidden = (ws.state_mask & EXT_WORKSPACE_STATE_HIDDEN) != 0;
                if is_active || !is_hidden {
                    ws.numeric_id
                } else {
                    None
                }
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            ids.push(self.active_workspace_id.max(1));
        }
        self.occupied_workspaces = ids;
    }

    #[must_use]
    pub fn snapshot(&self) -> WorkspaceSnapshot {
        let active_window_class = self
            .focused_handle
            .as_deref()
            .and_then(|h| self.toplevels.get(h))
            .filter(|t| !t.app_id.trim().is_empty())
            .map(|t| t.app_id.clone());
        let mut occupied = self.occupied_workspaces.clone();
        if occupied.is_empty() {
            occupied.push(self.active_workspace_id.max(1));
        }
        WorkspaceSnapshot {
            active_workspace: self.active_workspace_id.max(1),
            occupied_workspaces: occupied,
            active_window_class,
        }
    }

    #[must_use]
    pub fn windows(&self) -> Vec<CompositorWindowInfo> {
        let active_ws = self.active_workspace_id.max(1).to_string();
        self.toplevels
            .iter()
            .map(|(handle, t)| CompositorWindowInfo {
                address: handle.clone(),
                window_class: (!t.app_id.trim().is_empty()).then(|| t.app_id.clone()),
                title: t.title.clone(),
                workspace: active_ws.clone(),
                floating: false,
                pinned: false,
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            })
            .collect()
    }

    #[must_use]
    pub fn labwc_taskbar_state(&self) -> LabwcTaskbarState {
        let active_ws = self.active_workspace_id.max(1);
        let active_ws_label = active_ws.to_string();
        let windows = self
            .toplevels
            .iter()
            .map(|(handle, t)| ToplevelWindowItem {
                handle_id: handle.clone(),
                app_id: t.app_id.clone(),
                title: t.title.clone(),
                is_active: t.active || self.focused_handle.as_deref() == Some(handle.as_str()),
                is_minimized: t.is_minimized,
                is_maximized: t.is_maximized,
                is_fullscreen: t.is_fullscreen,
                workspace_id: Some(active_ws_label.clone()),
            })
            .collect();
        let (desktop_count, desktop_names) = self.collect_desktop_metadata();
        LabwcTaskbarState {
            windows,
            desktop_count,
            active_desktop: u16::try_from(active_ws).unwrap_or(u16::MAX),
            desktop_names,
        }
    }

    fn collect_desktop_metadata(&self) -> (u16, Vec<String>) {
        if self.workspaces.is_empty() {
            return (1, Vec::new());
        }
        let mut entries: Vec<(u32, String)> = self
            .workspaces
            .iter()
            .map(|(id, ws)| {
                let order = ws.numeric_id.unwrap_or(u32::MAX);
                let label = if ws.name.trim().is_empty() {
                    ws.numeric_id
                        .map_or_else(|| id.clone(), |num| num.to_string())
                } else {
                    ws.name.clone()
                };
                (order, label)
            })
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let count = u16::try_from(entries.len()).unwrap_or(u16::MAX).max(1);
        let names = entries.into_iter().map(|(_, label)| label).collect();
        (count, names)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabwcThemeConfig {
    pub border_width: u16,
    pub active_border: HexColor,
    pub inactive_border: HexColor,
    pub active_title_bg: HexColor,
    pub inactive_title_bg: HexColor,
    pub active_text: HexColor,
    pub inactive_text: HexColor,
    pub titlebar_padding_x: u16,
    pub titlebar_padding_y: u16,
}

#[must_use]
pub fn default_labwc_generated_dir() -> Option<PathBuf> {
    if let Ok(state_home) = env::var("XDG_STATE_HOME")
        && !state_home.is_empty()
    {
        return Some(
            PathBuf::from(state_home)
                .join("aether")
                .join("generated")
                .join("labwc"),
        );
    }
    let home = env::var("HOME").ok().filter(|v| !v.is_empty())?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("aether")
            .join("generated")
            .join("labwc"),
    )
}

#[must_use]
pub fn render_labwc_themerc_override(cfg: &LabwcThemeConfig) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "border.width: {}", cfg.border_width);
    let _ = writeln!(
        out,
        "window.active.border.color: {}",
        cfg.active_border.as_str()
    );
    let _ = writeln!(
        out,
        "window.inactive.border.color: {}",
        cfg.inactive_border.as_str()
    );
    let _ = writeln!(
        out,
        "window.active.title.bg.color: {}",
        cfg.active_title_bg.as_str()
    );
    let _ = writeln!(
        out,
        "window.inactive.title.bg.color: {}",
        cfg.inactive_title_bg.as_str()
    );
    let _ = writeln!(
        out,
        "window.active.label.text.color: {}",
        cfg.active_text.as_str()
    );
    let _ = writeln!(
        out,
        "window.inactive.label.text.color: {}",
        cfg.inactive_text.as_str()
    );
    let _ = writeln!(
        out,
        "window.active.button.unpressed.image.color: {}",
        cfg.active_text.as_str()
    );
    let _ = writeln!(
        out,
        "window.inactive.button.unpressed.image.color: {}",
        cfg.inactive_text.as_str()
    );
    let _ = writeln!(
        out,
        "window.titlebar.padding.width: {}",
        cfg.titlebar_padding_x
    );
    let _ = writeln!(
        out,
        "window.titlebar.padding.height: {}",
        cfg.titlebar_padding_y
    );
    out
}

pub fn write_labwc_themerc_override_atomic(
    output_dir: &Path,
    cfg: &LabwcThemeConfig,
) -> Result<PathBuf, CompositorError> {
    fs::create_dir_all(output_dir).map_err(|source| CompositorError::SocketIo {
        path: output_dir.to_path_buf(),
        source,
    })?;
    let target = output_dir.join(LABWC_THEMERC_OVERRIDE_FILENAME);
    let seq = LABWC_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = output_dir.join(format!(
        ".{LABWC_THEMERC_OVERRIDE_FILENAME}.tmp.{}.{seq}",
        std::process::id()
    ));
    let rendered = render_labwc_themerc_override(cfg);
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
pub enum WaylandStdCommand {
    ActivateWorkspace { id: u32 },
    FocusToplevel { handle_id: String },
    ToggleToplevelMinimize { handle_id: String },
    ToggleToplevelMaximize { handle_id: String },
    CloseToplevel { handle_id: String },
    ApplyGeometry(GeometryConfig),
    SetBorderColor(HexColor),
    SetKeyboardLayout(KeyboardLayout),
    SetPointerAccel(PointerAccelProfile),
}

pub trait WaylandStdTransport: Send + Sync {
    fn send_command<'a>(&'a self, cmd: WaylandStdCommand) -> BackendFuture<'a, ()>;

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<WaylandStdProtocolEvent>>;

    fn clone_listener(&self) -> Option<Box<dyn WaylandStdTransport>>;
}

#[derive(Debug, Default)]
pub struct UnconnectedWaylandStdTransport;

impl WaylandStdTransport for UnconnectedWaylandStdTransport {
    fn send_command<'a>(&'a self, _cmd: WaylandStdCommand) -> BackendFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<WaylandStdProtocolEvent>> {
        Box::pin(async { Ok(None) })
    }

    fn clone_listener(&self) -> Option<Box<dyn WaylandStdTransport>> {
        None
    }
}

pub struct WaylandStdBackend {
    flavor: WaylandStdFlavor,
    transport: Box<dyn WaylandStdTransport>,
    state: Mutex<WaylandStdState>,
}

impl WaylandStdBackend {
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let flavor = detect_wayland_std_flavor_from_env()?;
        Some(Self::with_transport(
            flavor,
            Box::new(UnconnectedWaylandStdTransport),
        ))
    }

    #[must_use]
    pub fn with_transport(
        flavor: WaylandStdFlavor,
        transport: Box<dyn WaylandStdTransport>,
    ) -> Self {
        Self {
            flavor,
            transport,
            state: Mutex::new(WaylandStdState::new()),
        }
    }

    #[must_use]
    pub const fn flavor(&self) -> WaylandStdFlavor {
        self.flavor
    }

    #[must_use]
    pub fn current_snapshot(&self) -> WorkspaceSnapshot {
        self.state
            .lock()
            .map(|guard| guard.snapshot())
            .unwrap_or(WorkspaceSnapshot {
                active_workspace: 1,
                occupied_workspaces: vec![1],
                active_window_class: None,
            })
    }

    #[must_use]
    pub fn current_labwc_taskbar(&self) -> LabwcTaskbarState {
        self.state
            .lock()
            .map(|guard| guard.labwc_taskbar_state())
            .unwrap_or_default()
    }

    pub async fn focus_toplevel(&self, handle_id: String) -> Result<(), CompositorError> {
        self.transport
            .send_command(WaylandStdCommand::FocusToplevel { handle_id })
            .await
    }

    pub async fn toggle_toplevel_minimize(&self, handle_id: String) -> Result<(), CompositorError> {
        self.transport
            .send_command(WaylandStdCommand::ToggleToplevelMinimize { handle_id })
            .await
    }

    pub async fn toggle_toplevel_maximize(&self, handle_id: String) -> Result<(), CompositorError> {
        self.transport
            .send_command(WaylandStdCommand::ToggleToplevelMaximize { handle_id })
            .await
    }

    pub async fn close_toplevel(&self, handle_id: String) -> Result<(), CompositorError> {
        self.transport
            .send_command(WaylandStdCommand::CloseToplevel { handle_id })
            .await
    }
}

impl CompositorBackend for WaylandStdBackend {
    fn name(&self) -> &'static str {
        self.flavor.as_str()
    }

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            for action in batch.actions() {
                let cmd = match action {
                    CompositorAction::ApplyGeometry(geom) => {
                        Some(WaylandStdCommand::ApplyGeometry(geom.clone()))
                    }
                    CompositorAction::SetActiveBorderColor(hex) => {
                        Some(WaylandStdCommand::SetBorderColor(hex.clone()))
                    }
                    CompositorAction::SetKeyboardLayout(layout) => {
                        Some(WaylandStdCommand::SetKeyboardLayout(layout.clone()))
                    }
                    CompositorAction::SetPointerAccel(profile) => {
                        Some(WaylandStdCommand::SetPointerAccel(*profile))
                    }
                    CompositorAction::SwitchWorkspace(id) => {
                        Some(WaylandStdCommand::ActivateWorkspace { id: *id })
                    }
                    CompositorAction::ApplyEffects(_)
                    | CompositorAction::MoveWindowToWorkspace(_)
                    | CompositorAction::ApplySurgicalRule(_) => None,
                };
                if let Some(command) = cmd {
                    self.transport.send_command(command).await?;
                }
            }
            Ok(())
        })
    }

    fn apply_surgical_rule<'a>(&'a self, _rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()> {
        let compositor = self.name();
        Box::pin(async move {
            Err(CompositorError::UnsupportedCapability {
                compositor,
                capability: "surgical_window_rule",
            })
        })
    }

    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            self.transport
                .send_command(WaylandStdCommand::SetKeyboardLayout(layout.clone()))
                .await
        })
    }

    fn set_pointer_accel<'a>(&'a self, profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            self.transport
                .send_command(WaylandStdCommand::SetPointerAccel(profile))
                .await
        })
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            self.transport
                .send_command(WaylandStdCommand::ActivateWorkspace { id })
                .await
        })
    }

    fn move_window_to_workspace<'a>(&'a self, _id: u32) -> BackendFuture<'a, ()> {
        let compositor = self.name();
        Box::pin(async move {
            Err(CompositorError::ProtocolReply {
                compositor,
                detail: "window workspace move unsupported via standard Wayland protocol"
                    .to_owned(),
            })
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async move { Ok(Some(self.current_snapshot())) })
    }

    fn query_clients<'a>(&'a self) -> BackendFuture<'a, Vec<CompositorWindowInfo>> {
        Box::pin(async move {
            Ok(self
                .state
                .lock()
                .map(|guard| guard.windows())
                .unwrap_or_default())
        })
    }

    fn query_active_window<'a>(&'a self) -> BackendFuture<'a, Option<CompositorWindowInfo>> {
        Box::pin(async move {
            let snap = self.current_snapshot();
            let class = snap.active_window_class;
            Ok(self.state.lock().ok().and_then(|guard| {
                let handle = guard.focused_handle.as_deref()?;
                let t = guard.toplevels.get(handle)?;
                Some(CompositorWindowInfo {
                    address: handle.to_owned(),
                    window_class: class,
                    title: t.title.clone(),
                    workspace: snap.active_workspace.to_string(),
                    floating: false,
                    pinned: false,
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                })
            }))
        })
    }

    fn query_monitor_topology<'a>(&'a self) -> BackendFuture<'a, Vec<MonitorTopologyEntry>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn dispatch_labwc_action<'a>(&'a self, action: LabwcWindowAction) -> BackendFuture<'a, ()> {
        let compositor = self.name();
        Box::pin(async move {
            if let Err(detail) = action.validate() {
                return Err(CompositorError::ProtocolReply {
                    compositor,
                    detail: detail.to_owned(),
                });
            }
            match action {
                LabwcWindowAction::Focus { handle_id } => self.focus_toplevel(handle_id).await,
                LabwcWindowAction::ToggleMinimize { handle_id } => {
                    self.toggle_toplevel_minimize(handle_id).await
                }
                LabwcWindowAction::ToggleMaximize { handle_id } => {
                    self.toggle_toplevel_maximize(handle_id).await
                }
                LabwcWindowAction::Close { handle_id } => self.close_toplevel(handle_id).await,
                LabwcWindowAction::SwitchDesktop { index } => {
                    self.switch_workspace(u32::from(index)).await
                }
            }
        })
    }

    fn query_labwc_taskbar<'a>(&'a self) -> BackendFuture<'a, Option<LabwcTaskbarState>> {
        Box::pin(async move {
            if self.flavor == WaylandStdFlavor::Labwc {
                Ok(Some(self.current_labwc_taskbar()))
            } else {
                Ok(None)
            }
        })
    }

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
        self.transport.clone_listener().map(|listener| {
            Box::new(Self::with_transport(self.flavor, listener)) as Box<dyn CompositorBackend>
        })
    }

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>> {
        Box::pin(async move {
            loop {
                let Some(proto_ev) = self.transport.next_event().await? else {
                    return Ok(None);
                };
                let reduced = self
                    .state
                    .lock()
                    .ok()
                    .and_then(|mut guard| guard.apply_event(proto_ev));
                if let Some(ev) = reduced {
                    return Ok(Some(ev));
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Arc;

    use super::*;

    struct MockTransport {
        commands: Arc<Mutex<Vec<WaylandStdCommand>>>,
        events: VecDeque<WaylandStdProtocolEvent>,
    }

    impl WaylandStdTransport for MockTransport {
        fn send_command<'a>(&'a self, cmd: WaylandStdCommand) -> BackendFuture<'a, ()> {
            let commands = Arc::clone(&self.commands);
            Box::pin(async move {
                if let Ok(mut guard) = commands.lock() {
                    guard.push(cmd);
                }
                Ok(())
            })
        }

        fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<WaylandStdProtocolEvent>> {
            let next = self.events.pop_front();
            Box::pin(async move { Ok(next) })
        }

        fn clone_listener(&self) -> Option<Box<dyn WaylandStdTransport>> {
            None
        }
    }

    fn drain_commands(commands: &Arc<Mutex<Vec<WaylandStdCommand>>>) -> Vec<WaylandStdCommand> {
        commands.lock().map(|g| g.clone()).unwrap_or_default()
    }

    #[test]
    fn toplevel_lifecycle_reduces_into_labwc_taskbar_state() {
        let mut reducer = WaylandStdStateReducer::new();
        assert_eq!(
            reducer.apply_event(WaylandStdProtocolEvent::Toplevel(
                ForeignToplevelEvent::Created {
                    handle: "wl-1".to_owned(),
                },
            )),
            None
        );
        reducer.apply_event(WaylandStdProtocolEvent::Toplevel(
            ForeignToplevelEvent::AppId {
                handle: "wl-1".to_owned(),
                app_id: "foot".to_owned(),
            },
        ));
        reducer.apply_event(WaylandStdProtocolEvent::Toplevel(
            ForeignToplevelEvent::Title {
                handle: "wl-1".to_owned(),
                title: "Shell".to_owned(),
            },
        ));
        reducer.apply_event(WaylandStdProtocolEvent::Toplevel(
            ForeignToplevelEvent::StateChanged {
                handle: "wl-1".to_owned(),
                minimized: true,
                maximized: false,
                fullscreen: false,
            },
        ));
        let minimized = reducer.labwc_taskbar_state();
        assert_eq!(minimized.windows.len(), 1);
        assert!(minimized.windows[0].is_minimized);
        assert!(!minimized.windows[0].is_active);
        assert_eq!(minimized.windows[0].app_id, "foot");
        assert_eq!(minimized.windows[0].title, "Shell");

        let activated = reducer.apply_event(WaylandStdProtocolEvent::Toplevel(
            ForeignToplevelEvent::Activated {
                handle: "wl-1".to_owned(),
                active: true,
            },
        ));
        assert_eq!(
            activated,
            Some(CompositorEvent::ActiveWindowChanged {
                class: Some("foot".to_owned()),
                title: "Shell".to_owned(),
            })
        );
        assert!(reducer.labwc_taskbar_state().windows[0].is_active);

        let closed = reducer.apply_event(WaylandStdProtocolEvent::Toplevel(
            ForeignToplevelEvent::Closed {
                handle: "wl-1".to_owned(),
            },
        ));
        assert!(matches!(closed, Some(CompositorEvent::WindowClosed { .. })));
        assert!(reducer.labwc_taskbar_state().windows.is_empty());
    }

    #[tokio::test]
    async fn ext_workspace_switching_and_removal_update_snapshot() -> Result<(), CompositorError> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let events = VecDeque::from([
            WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::GroupCreated {
                group_id: "g1".to_owned(),
            }),
            WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceCreated {
                id: "w1".to_owned(),
                group_id: "g1".to_owned(),
            }),
            WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceName {
                id: "w1".to_owned(),
                name: "1".to_owned(),
            }),
            WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceCreated {
                id: "w2".to_owned(),
                group_id: "g1".to_owned(),
            }),
            WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceCoordinates {
                id: "w2".to_owned(),
                coordinates: vec![1],
            }),
            WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceState {
                id: "w2".to_owned(),
                state_mask: EXT_WORKSPACE_STATE_ACTIVE,
            }),
            WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceRemoved {
                id: "w1".to_owned(),
            }),
        ]);
        let mut backend = WaylandStdBackend::with_transport(
            WaylandStdFlavor::GenericWlroots,
            Box::new(MockTransport { commands, events }),
        );
        assert_eq!(
            backend.next_event().await?,
            Some(CompositorEvent::WorkspaceCreated { id: 1 })
        );
        assert_eq!(
            backend.next_event().await?,
            Some(CompositorEvent::WorkspaceFocused { id: 2 })
        );
        assert_eq!(backend.current_snapshot().active_workspace, 2);
        assert_eq!(backend.current_labwc_taskbar().desktop_count, 2);
        assert_eq!(
            backend.next_event().await?,
            Some(CompositorEvent::WorkspaceDestroyed { id: 1 })
        );
        let taskbar = backend.current_labwc_taskbar();
        assert_eq!(taskbar.desktop_count, 1);
        assert_eq!(taskbar.active_desktop, 2);
        assert_eq!(taskbar.desktop_names, vec!["2".to_owned()]);
        Ok(())
    }

    #[test]
    fn detects_labwc_mangowc_generic_wlroots_and_none() {
        assert_eq!(
            detect_wayland_std_flavor(Some("42"), None, Some("Hyprland")),
            Some(WaylandStdFlavor::Labwc)
        );
        assert_eq!(
            detect_wayland_std_flavor(None, Some("1"), None),
            Some(WaylandStdFlavor::Mangowc)
        );
        assert_eq!(
            detect_wayland_std_flavor(None, None, Some("wlroots:dwl")),
            Some(WaylandStdFlavor::GenericWlroots)
        );
        assert_eq!(
            detect_wayland_std_flavor(None, None, Some("wlroots:MangoWC")),
            Some(WaylandStdFlavor::Mangowc)
        );
        assert_eq!(WaylandStdFlavor::GenericWlroots.as_str(), "wlroots");
        assert_eq!(
            detect_wayland_std_flavor(None, None, Some("dwl")),
            Some(WaylandStdFlavor::GenericWlroots)
        );
        assert_eq!(
            detect_wayland_std_flavor(None, None, Some("Hyprland")),
            None
        );
    }

    #[tokio::test]
    async fn toplevel_commands_dispatch_and_surgical_rule_reports_unsupported()
    -> Result<(), CompositorError> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&commands);
        let backend = WaylandStdBackend::with_transport(
            WaylandStdFlavor::Labwc,
            Box::new(MockTransport {
                commands,
                events: VecDeque::new(),
            }),
        );
        backend.focus_toplevel("wl-7".to_owned()).await?;
        backend.toggle_toplevel_minimize("wl-7".to_owned()).await?;
        backend.toggle_toplevel_maximize("wl-7".to_owned()).await?;
        backend.close_toplevel("wl-7".to_owned()).await?;
        assert_eq!(
            drain_commands(&recorded),
            vec![
                WaylandStdCommand::FocusToplevel {
                    handle_id: "wl-7".to_owned(),
                },
                WaylandStdCommand::ToggleToplevelMinimize {
                    handle_id: "wl-7".to_owned(),
                },
                WaylandStdCommand::ToggleToplevelMaximize {
                    handle_id: "wl-7".to_owned(),
                },
                WaylandStdCommand::CloseToplevel {
                    handle_id: "wl-7".to_owned(),
                },
            ]
        );
        let rule = SurgicalWindowRule::for_window(WindowId::new("wl-7")?);
        let err = backend.apply_surgical_rule(&rule).await;
        assert!(matches!(
            err,
            Err(CompositorError::UnsupportedCapability {
                compositor: "labwc",
                capability: "surgical_window_rule",
            })
        ));
        Ok(())
    }

    #[tokio::test]
    async fn disconnect_returns_ok_none_cleanly() -> Result<(), CompositorError> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let events = VecDeque::from([
            WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Created {
                handle: "wl-9".to_owned(),
            }),
            WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Done),
        ]);
        let mut backend = WaylandStdBackend::with_transport(
            WaylandStdFlavor::Mangowc,
            Box::new(MockTransport { commands, events }),
        );
        assert_eq!(backend.next_event().await?, None);
        assert_eq!(backend.current_snapshot().active_workspace, 1);
        Ok(())
    }

    #[tokio::test]
    async fn dispatches_all_labwc_window_actions_and_rejects_invalid_handles()
    -> Result<(), CompositorError> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&commands);
        let backend = WaylandStdBackend::with_transport(
            WaylandStdFlavor::Labwc,
            Box::new(MockTransport {
                commands,
                events: VecDeque::new(),
            }),
        );
        backend
            .dispatch_labwc_action(LabwcWindowAction::Focus {
                handle_id: "wl-1".to_owned(),
            })
            .await?;
        backend
            .dispatch_labwc_action(LabwcWindowAction::ToggleMinimize {
                handle_id: "wl-1".to_owned(),
            })
            .await?;
        backend
            .dispatch_labwc_action(LabwcWindowAction::ToggleMaximize {
                handle_id: "wl-1".to_owned(),
            })
            .await?;
        backend
            .dispatch_labwc_action(LabwcWindowAction::Close {
                handle_id: "wl-1".to_owned(),
            })
            .await?;
        backend
            .dispatch_labwc_action(LabwcWindowAction::SwitchDesktop { index: 3 })
            .await?;
        assert_eq!(
            drain_commands(&recorded),
            vec![
                WaylandStdCommand::FocusToplevel {
                    handle_id: "wl-1".to_owned(),
                },
                WaylandStdCommand::ToggleToplevelMinimize {
                    handle_id: "wl-1".to_owned(),
                },
                WaylandStdCommand::ToggleToplevelMaximize {
                    handle_id: "wl-1".to_owned(),
                },
                WaylandStdCommand::CloseToplevel {
                    handle_id: "wl-1".to_owned(),
                },
                WaylandStdCommand::ActivateWorkspace { id: 3 },
            ]
        );
        let bad = backend
            .dispatch_labwc_action(LabwcWindowAction::Focus {
                handle_id: "bad handle".to_owned(),
            })
            .await;
        assert!(matches!(
            bad,
            Err(CompositorError::ProtocolReply {
                compositor: "labwc",
                ..
            })
        ));
        Ok(())
    }
}
