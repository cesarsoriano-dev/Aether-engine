use std::env;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;

use aether_protocol::{HexColor, KeyboardLayout, PointerAccelProfile};
use tokio::process::Command;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    MonitorTopologyEntry, SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;

const COMPOSITOR_NAME: &str = "river";
const RIVERCTL_BIN: &str = "riverctl";
const RIVERCTL_TIMEOUT: Duration = Duration::from_secs(3);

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
        }
    }

    pub fn update_status(&self, focused_mask: u32, occupied_mask: u32, urgent_mask: u32) {
        let next = map_river_status_to_workspaces(focused_mask, occupied_mask, urgent_mask);
        if let Ok(mut guard) = self.state.lock() {
            *guard = next;
        }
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
}
