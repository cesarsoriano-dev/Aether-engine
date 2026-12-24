use std::future::Future;
use std::pin::Pin;

use aether_protocol::{
    EffectsConfig, GeometryConfig, HexColor, KeyboardLayout, MonitorName, MonitorProfileOutputRule,
    MonitorVrrMode, PointerAccelProfile, WindowId,
};

use crate::error::CompositorError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureToggle {
    Enabled,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSnapshot {
    pub active_workspace: u32,
    pub occupied_workspaces: Vec<u32>,
    pub active_window_class: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorTopologyEntry {
    pub connector: String,
    pub make: String,
    pub model: String,
    pub serial: String,
    pub output: MonitorProfileOutputRule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompositorEvent {
    WindowOpened {
        window_id: WindowId,
        class: String,
        title: String,
    },
    WindowClosed {
        window_id: WindowId,
    },
    WindowFocused {
        window_id: WindowId,
    },
    ActiveWindowChanged {
        class: Option<String>,
        title: String,
    },
    WorkspaceFocused {
        id: u32,
    },
    WorkspaceCreated {
        id: u32,
    },
    WorkspaceDestroyed {
        id: u32,
    },
    WindowMovedToWorkspace {
        id: u32,
    },
    MonitorAdded {
        monitor: MonitorName,
    },
    MonitorRemoved {
        monitor: MonitorName,
    },
    SubmapChanged {
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurgicalWindowRule {
    pub window_id: WindowId,
    pub border_color: Option<HexColor>,
    pub floating_centered: Option<FeatureToggle>,
    pub opacity_override: Option<f32>,
    pub blur_override: Option<FeatureToggle>,
    pub tearing_override: Option<FeatureToggle>,
}

impl SurgicalWindowRule {
    #[must_use]
    pub const fn for_window(window_id: WindowId) -> Self {
        Self {
            window_id,
            border_color: None,
            floating_centered: None,
            opacity_override: None,
            blur_override: None,
            tearing_override: None,
        }
    }

    #[must_use]
    pub fn with_border_color(mut self, color: HexColor) -> Self {
        self.border_color = Some(color);
        self
    }

    #[must_use]
    pub const fn with_floating_centered(mut self, toggle: FeatureToggle) -> Self {
        self.floating_centered = Some(toggle);
        self
    }

    #[must_use]
    pub const fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity_override = Some(opacity);
        self
    }

    #[must_use]
    pub const fn with_blur(mut self, toggle: FeatureToggle) -> Self {
        self.blur_override = Some(toggle);
        self
    }

    #[must_use]
    pub const fn with_tearing(mut self, toggle: FeatureToggle) -> Self {
        self.tearing_override = Some(toggle);
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompositorAction {
    ApplyGeometry(GeometryConfig),
    ApplyEffects(EffectsConfig),
    SetActiveBorderColor(HexColor),
    SetKeyboardLayout(KeyboardLayout),
    SetPointerAccel(PointerAccelProfile),
    SwitchWorkspace(u32),
    MoveWindowToWorkspace(u32),
    ApplySurgicalRule(SurgicalWindowRule),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompositorBatch {
    actions: Vec<CompositorAction>,
}

impl CompositorBatch {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            actions: Vec::new(),
        }
    }

    pub fn push(&mut self, action: CompositorAction) {
        self.actions.push(action);
    }

    #[must_use]
    pub fn actions(&self) -> &[CompositorAction] {
        &self.actions
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }
}

pub type BackendFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, CompositorError>> + Send + 'a>>;

pub trait CompositorBackend: Send + Sync {
    fn name(&self) -> &'static str;

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()>;

    fn apply_surgical_rule<'a>(&'a self, rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()>;

    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()>;

    fn set_pointer_accel<'a>(&'a self, profile: PointerAccelProfile) -> BackendFuture<'a, ()>;

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()>;

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()>;

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>>;

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>>;

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>>;

    fn supports_game_keyboard_lock(&self) -> bool {
        false
    }

    fn set_game_keyboard_lock<'a>(&'a self, _enabled: bool) -> BackendFuture<'a, ()> {
        let compositor = self.name();
        Box::pin(async move {
            Err(CompositorError::ProtocolReply {
                compositor,
                detail: "game keyboard lock unsupported on this compositor".to_owned(),
            })
        })
    }

    fn apply_gaming_display_overrides<'a>(
        &'a self,
        _vrr_mode: Option<MonitorVrrMode>,
        _allow_tearing: Option<bool>,
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move { Ok(()) })
    }

    fn query_gaming_display_baseline<'a>(
        &'a self,
    ) -> BackendFuture<'a, (Option<MonitorVrrMode>, Option<bool>)> {
        Box::pin(async move { Ok((None, None)) })
    }

    fn query_active_window_pid<'a>(&'a self) -> BackendFuture<'a, Option<u32>> {
        Box::pin(async move { Ok(None) })
    }

    fn query_current_submap<'a>(&'a self) -> BackendFuture<'a, Option<String>> {
        Box::pin(async move { Ok(None) })
    }

    fn supports_presentation_mirror(&self) -> bool {
        false
    }

    fn query_monitor_topology<'a>(&'a self) -> BackendFuture<'a, Vec<MonitorTopologyEntry>> {
        Box::pin(async move { Ok(Vec::new()) })
    }

    fn apply_monitor_outputs<'a>(
        &'a self,
        _outputs: &'a [MonitorProfileOutputRule],
    ) -> BackendFuture<'a, ()> {
        let compositor = self.name();
        Box::pin(async move {
            Err(CompositorError::ProtocolReply {
                compositor,
                detail: "monitor output configuration unsupported on this compositor".to_owned(),
            })
        })
    }
}
