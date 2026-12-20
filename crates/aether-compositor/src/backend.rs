//! Polymorphic `CompositorBackend` trait and compositor-agnostic domain types.

use std::future::Future;
use std::pin::Pin;

use aether_protocol::{
    EffectsConfig, GeometryConfig, HexColor, KeyboardLayout, MonitorName, PointerAccelProfile,
    WindowId,
};

use crate::error::CompositorError;

/// Explicit toggle state avoiding bare `bool` flag parameters in public APIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureToggle {
    Enabled,
    Disabled,
}

/// Initial or hydrated workspace & active window snapshot queried from the compositor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSnapshot {
    pub active_workspace: u32,
    pub occupied_workspaces: Vec<u32>,
    pub active_window_class: Option<String>,
}

/// Compositor-agnostic event emitted by Wayland compositors (Hyprland / Niri).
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
}

/// Surgical runtime override applied transiently to a single window (`WindowId`)
/// without rewriting global compositor configuration files.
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
    /// Starts a surgical rule targeting `window_id` with no overrides set.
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

    /// Sets a transient active border color (e.g., SSH/root visual guard).
    #[must_use]
    pub fn with_border_color(mut self, color: HexColor) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Enables or disables centered floating mode for windowed games.
    #[must_use]
    pub const fn with_floating_centered(mut self, toggle: FeatureToggle) -> Self {
        self.floating_centered = Some(toggle);
        self
    }

    /// Forces an explicit window opacity (e.g., `1.0` for games).
    #[must_use]
    pub const fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity_override = Some(opacity);
        self
    }

    /// Enables or disables compositor blur on this window.
    #[must_use]
    pub const fn with_blur(mut self, toggle: FeatureToggle) -> Self {
        self.blur_override = Some(toggle);
        self
    }

    /// Enables or disables immediate tearing on this window.
    #[must_use]
    pub const fn with_tearing(mut self, toggle: FeatureToggle) -> Self {
        self.tearing_override = Some(toggle);
        self
    }
}

/// Atomic compositor update operation dispatched inside a `CompositorBatch`.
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

/// Ordered collection of compositor actions dispatched together in a single IPC round-trip.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompositorBatch {
    actions: Vec<CompositorAction>,
}

impl CompositorBatch {
    /// Creates an empty batch.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            actions: Vec::new(),
        }
    }

    /// Appends an action to the batch.
    pub fn push(&mut self, action: CompositorAction) {
        self.actions.push(action);
    }

    /// Returns the queued actions in dispatch order.
    #[must_use]
    pub fn actions(&self) -> &[CompositorAction] {
        &self.actions
    }

    /// Returns true when the batch contains no actions.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }
}

/// Boxed future alias enabling dyn-compatible async trait objects (`Box<dyn CompositorBackend>`).
pub type BackendFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, CompositorError>> + Send + 'a>>;

/// Polymorphic backend interface implemented by Hyprland and Niri adapters.
pub trait CompositorBackend: Send + Sync {
    /// Returns the short compositor identifier (`"hyprland"`, `"niri"`).
    fn name(&self) -> &'static str;

    /// Dispatches a batch of visual/geometry updates in a single IPC transaction.
    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()>;

    /// Applies a surgical runtime override to a single window without reloading config.
    fn apply_surgical_rule<'a>(&'a self, rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()>;

    /// Applies an XKB keyboard layout dynamically across the compositor input devices.
    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()>;

    /// Applies the pointer acceleration profile (`Adaptive` or `Flat`) dynamically.
    fn set_pointer_accel<'a>(&'a self, profile: PointerAccelProfile) -> BackendFuture<'a, ()>;

    /// Switches the active workspace by positive integer identifier.
    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()>;

    /// Moves the currently focused window to workspace `id`.
    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()>;

    /// Queries the compositor once for initial workspace and active window hydration.
    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>>;

    /// Spawns a separate event-stream listener handle without sharing command socket state.
    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>>;

    /// Awaits the next compositor event from the reactive event socket (zero polling).
    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>>;
}
