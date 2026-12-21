//! Compositor workspace events, surgical game mode transitions, smart-pause, and eco mode.

use aether_compositor::{CompositorEvent, WorkspaceSnapshot};
use aether_core::{GameModeSignal, WindowGameClass, classify_window_game};
use aether_protocol::{GameModeState, IpcEvent, IpcEventPayload, PerformanceProfile};

use crate::error::DaemonError;
use crate::pause_engine::PowerProfile;

use super::DaemonState;

impl DaemonState {
    /// Hydrates initial workspace state from the compositor on startup without bumping revision.
    pub fn apply_workspace_snapshot(&mut self, snapshot: WorkspaceSnapshot) {
        self.active.active_workspace = snapshot.active_workspace.max(1);
        self.active.occupied_workspaces = snapshot.occupied_workspaces;
        self.ensure_active_workspace_occupied();
        self.active.active_window_class = snapshot.active_window_class;
    }

    /// Applies an incoming reactive compositor event (zero polling) and broadcasts only on change.
    pub fn apply_compositor_event(&mut self, event: CompositorEvent) {
        let mut changed = false;
        match event {
            CompositorEvent::WorkspaceFocused { id } if id > 0 => {
                if self.active.active_workspace != id {
                    self.active.active_workspace = id;
                    changed = true;
                }
                if self.ensure_active_workspace_occupied() {
                    changed = true;
                }
            }
            CompositorEvent::WorkspaceCreated { id }
            | CompositorEvent::WindowMovedToWorkspace { id }
                if id > 0 =>
            {
                if !self.active.occupied_workspaces.contains(&id) {
                    self.active.occupied_workspaces.push(id);
                    self.active.occupied_workspaces.sort_unstable();
                    changed = true;
                }
            }
            CompositorEvent::WorkspaceDestroyed { id } if id > 0 => {
                if id != self.active.active_workspace
                    && let Some(pos) = self
                        .active
                        .occupied_workspaces
                        .iter()
                        .position(|ws| *ws == id)
                {
                    self.active.occupied_workspaces.remove(pos);
                    changed = true;
                }
            }
            CompositorEvent::ActiveWindowChanged { class, .. }
                if self.active.active_window_class != class =>
            {
                let next_game_mode = class
                    .as_deref()
                    .map(|c| classify_window_game(c, None, GameModeSignal::Inactive))
                    .map_or(GameModeState::Inactive, |kind| match kind {
                        WindowGameClass::SurgicalGame => GameModeState::Active,
                        WindowGameClass::StandardApp => GameModeState::Inactive,
                    });
                self.active.active_window_class = class;
                if self.active.game_mode != next_game_mode {
                    self.active.game_mode = next_game_mode;
                    self.broadcast_game_mode_side_effects();
                }
                changed = true;
            }
            _ => {}
        }

        if changed {
            self.broadcast_workspace_state();
        }
    }

    /// Updates local workspace tracking immediately after an explicit `SwitchWorkspace` command.
    pub fn record_workspace_switch(&mut self, id: u32) -> IpcEvent {
        self.active.active_workspace = id;
        self.ensure_active_workspace_occupied();
        self.broadcast_workspace_state()
    }

    /// Updates occupied workspaces immediately after a `MoveWindowToWorkspace` command.
    pub fn record_workspace_move(&mut self, id: u32) -> IpcEvent {
        if !self.active.occupied_workspaces.contains(&id) {
            self.active.occupied_workspaces.push(id);
            self.active.occupied_workspaces.sort_unstable();
        }
        self.broadcast_workspace_state()
    }

    fn broadcast_game_mode_side_effects(&mut self) {
        let motion_changed = self.recompute_effective_motion_ms();
        let widgets_state = self.recompute_desktop_widgets_state();
        if !motion_changed && widgets_state.is_none() {
            return;
        }
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        if motion_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::MotionPreferenceChanged {
                    preference: self.active.motion_preference,
                    effective_motion_ms: self.active.effective_motion_ms,
                    game_mode: self.active.game_mode,
                },
            ));
        }
        if let Some(state) = widgets_state {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }
    }

    fn ensure_active_workspace_occupied(&mut self) -> bool {
        let active = self.active.active_workspace.max(1);
        if self.active.occupied_workspaces.contains(&active) {
            return false;
        }
        self.active.occupied_workspaces.push(active);
        self.active.occupied_workspaces.sort_unstable();
        self.active.occupied_workspaces.dedup();
        true
    }

    fn broadcast_workspace_state(&mut self) -> IpcEvent {
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WorkspaceStateChanged {
                active_workspace: self.active.active_workspace,
                occupied_workspaces: self.active.occupied_workspaces.clone(),
                active_window_class: self.active.active_window_class.clone(),
            },
        );
        self.broadcast(&event);
        event
    }

    /// Toggles Eco power profile, synchronizing `SmartPauseEngine` and broadcasting changes.
    pub fn set_eco_mode(&mut self, enabled: bool) -> Result<IpcEvent, DaemonError> {
        self.active.eco_mode = enabled;
        self.active.performance_profile = if enabled {
            PerformanceProfile::PowerSaver
        } else {
            PerformanceProfile::Balanced
        };
        let profile = if enabled {
            PowerProfile::BatteryEco
        } else {
            PowerProfile::Standard
        };
        let transitions = self.pause_engine.set_power_profile(profile);
        self.apply_wallpaper_transitions(&transitions);
        let motion_changed = self.recompute_effective_motion_ms();
        let widgets_state_changed = self.recompute_desktop_widgets_state();

        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        for transition in transitions {
            self.broadcast(&transition.into_ipc_event(rev));
        }
        if motion_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::MotionPreferenceChanged {
                    preference: self.active.motion_preference,
                    effective_motion_ms: self.active.effective_motion_ms,
                    game_mode: self.active.game_mode,
                },
            ));
        }
        if let Some(state) = widgets_state_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }

        let eco_event = IpcEvent::new(rev, IpcEventPayload::EcoModeChanged { enabled });
        self.broadcast(&eco_event);
        Ok(eco_event)
    }
}
