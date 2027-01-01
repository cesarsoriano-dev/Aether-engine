use aether_compositor::{CompositorEvent, WorkspaceSnapshot};
use aether_core::{GameModeSignal, WindowGameClass, classify_window_game};
use aether_protocol::{
    EditionId, EditionProfile, GameModeState, IpcEvent, IpcEventPayload, PerformanceProfile,
};

use crate::error::DaemonError;
use crate::pause_engine::{MonitorActivityState, PowerProfile};

use super::DaemonState;
use super::theme_assets::{recompute_resolved_bar_material, recompute_resolved_bar_surface};

impl DaemonState {
    pub fn set_compositor_info(&mut self, compositor: Option<&str>, display_backend: Option<&str>) {
        self.active.compositor = compositor.map(str::to_owned);
        self.active.display_backend = display_backend.map(str::to_owned);
    }

    pub fn set_edition_info(
        &mut self,
        edition: Option<EditionId>,
        profile: Option<EditionProfile>,
    ) {
        self.active.active_edition = edition;
        self.active.edition_profile = profile;
    }

    pub fn set_niri_strip(&mut self, strip: Option<aether_protocol::NiriStripState>) {
        self.active.niri_strip = strip;
    }

    pub fn set_sway_state(&mut self, sway_state: Option<aether_protocol::SwayTreeState>) {
        if sway_state.as_ref().is_some_and(|s| s.is_swayfx) {
            let _ = self.promote_sway_to_swayfx();
        }
        self.active.sway_state = sway_state;
    }

    pub fn set_labwc_taskbar(&mut self, taskbar: Option<aether_protocol::LabwcTaskbarState>) {
        self.active.labwc_taskbar = taskbar;
    }

    pub fn apply_labwc_taskbar_live(&mut self, next: aether_protocol::LabwcTaskbarState) -> bool {
        if self.active.labwc_taskbar.as_ref() == Some(&next) {
            return false;
        }
        self.active.labwc_taskbar = Some(next.clone());
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::LabwcTaskbarChanged { state: next },
        ));
        true
    }

    pub fn set_tag_bitmask_state(&mut self, state: Option<aether_protocol::TagBitmaskState>) {
        self.active.tag_bitmask_state = state;
    }

    pub fn apply_tag_bitmask_state_live(&mut self, next: aether_protocol::TagBitmaskState) -> bool {
        if self.active.tag_bitmask_state.as_ref() == Some(&next) {
            return false;
        }
        self.active.tag_bitmask_state = Some(next.clone());
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::TagBitmaskStateChanged { state: next },
        ));
        true
    }

    pub fn promote_sway_to_swayfx(&mut self) -> bool {
        if self.active.active_edition != Some(EditionId::Sway) {
            return false;
        }
        self.active.active_edition = Some(EditionId::SwayFx);
        self.active.edition_profile = Some(aether_core::profile_for_edition(EditionId::SwayFx));
        true
    }

    pub fn apply_sway_state_live(&mut self, next: aether_protocol::SwayTreeState) -> bool {
        if next.is_swayfx {
            let _ = self.promote_sway_to_swayfx();
        }
        if self.active.sway_state.as_ref() == Some(&next) {
            return false;
        }
        self.active.sway_state = Some(next.clone());
        let rev = self.active.state_revision.saturating_add(1);
        self.active.state_revision = rev;
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::SwayStateChanged { state: next },
        ));
        true
    }

    pub fn set_local_api_enabled(&mut self, enabled: bool) {
        self.active.local_api_enabled = enabled;
    }

    pub fn apply_workspace_snapshot(&mut self, snapshot: WorkspaceSnapshot) {
        self.active.active_workspace = snapshot.active_workspace.max(1);
        self.active.occupied_workspaces = snapshot.occupied_workspaces;
        self.ensure_active_workspace_occupied();
        self.active.active_window_class = snapshot.active_window_class;
        self.sync_monitor_occlusion(false);
    }

    pub fn apply_workspace_snapshot_live(
        &mut self,
        snapshot: WorkspaceSnapshot,
    ) -> Option<Option<String>> {
        let mut changed = false;
        let next_ws = snapshot.active_workspace.max(1);
        if self.active.active_workspace != next_ws {
            self.active.active_workspace = next_ws;
            changed = true;
        }
        if self.active.occupied_workspaces != snapshot.occupied_workspaces {
            self.active.occupied_workspaces = snapshot.occupied_workspaces;
            changed = true;
        }
        if self.ensure_active_workspace_occupied() {
            changed = true;
        }
        let mut class_update = None;
        if self.active.active_window_class != snapshot.active_window_class {
            let next_game_mode = snapshot
                .active_window_class
                .as_deref()
                .map(|c| classify_window_game(c, None, GameModeSignal::Inactive))
                .map_or(GameModeState::Inactive, |kind| match kind {
                    WindowGameClass::SurgicalGame => GameModeState::Active,
                    WindowGameClass::StandardApp => GameModeState::Inactive,
                });
            self.active.active_window_class = snapshot.active_window_class.clone();
            if self.active.game_mode != next_game_mode {
                self.active.game_mode = next_game_mode;
                self.broadcast_game_mode_side_effects();
            }
            self.sync_monitor_occlusion(true);
            class_update = Some(snapshot.active_window_class);
            changed = true;
        }
        if changed {
            self.broadcast_workspace_state();
        }
        class_update
    }

    fn sync_monitor_occlusion(&mut self, broadcast: bool) {
        let activity = if self.active.game_mode == GameModeState::Active {
            MonitorActivityState::FullscreenOrGame
        } else if self
            .active
            .active_window_class
            .as_deref()
            .is_some_and(|c| !c.trim().is_empty())
        {
            MonitorActivityState::OpaqueOccluded
        } else {
            MonitorActivityState::VisibleDesktop
        };
        for monitor in self.active.wallpapers.keys() {
            let _ = self.pause_engine.register_monitor(monitor.clone());
        }
        let transitions = self.pause_engine.set_all_monitors_activity(activity);
        if transitions.is_empty() {
            return;
        }
        self.apply_wallpaper_transitions(&transitions);
        if broadcast {
            let rev = self.active.state_revision.saturating_add(1);
            self.active.state_revision = rev;
            for transition in transitions {
                self.broadcast(&transition.into_ipc_event(rev));
            }
        }
    }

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
            CompositorEvent::SpecialWorkspaceChanged { name } => {
                let next_active = name.is_some();
                if self.active.special_workspace_active != next_active
                    || self.active.special_workspace_name != name
                {
                    self.active.special_workspace_active = next_active;
                    self.active.special_workspace_name = name;
                    changed = true;
                }
            }
            CompositorEvent::BindingModeChanged { mode } => {
                let mut next = self.active.sway_state.clone().unwrap_or_default();
                if next.binding_mode != mode {
                    next.binding_mode = mode;
                    let _ = self.apply_sway_state_live(next);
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
                self.sync_monitor_occlusion(true);
                changed = true;
            }
            _ => {}
        }

        if changed {
            self.broadcast_workspace_state();
        }
    }

    pub fn record_workspace_switch(&mut self, id: u32) -> IpcEvent {
        self.active.active_workspace = id;
        self.ensure_active_workspace_occupied();
        self.broadcast_workspace_state()
    }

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
        let bar_material_changed =
            recompute_resolved_bar_material(&self.themes_root, &mut self.active);
        let bar_surface_changed =
            recompute_resolved_bar_surface(&self.themes_root, &self.config_home, &mut self.active);
        if !motion_changed
            && widgets_state.is_none()
            && !bar_material_changed
            && !bar_surface_changed
        {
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
        if bar_material_changed || bar_surface_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::BarMaterialChanged {
                    mode: self.active.bar_material_mode,
                    resolved_material: self.active.resolved_bar_material,
                    intensity: self.active.bar_material_intensity,
                },
            ));
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::BarSurfaceChanged {
                    mode: self.active.bar_surface_mode,
                    custom: Box::new(self.active.custom_bar_surface.clone()),
                    resolved: Box::new(self.active.resolved_bar_surface.clone()),
                    resolved_custom_shader_path: self
                        .active
                        .resolved_custom_bar_shader_path
                        .clone(),
                    available_custom_shaders: self.active.available_custom_bar_shaders.clone(),
                },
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
                special_workspace_active: self.active.special_workspace_active,
                special_workspace_name: self.active.special_workspace_name.clone(),
                special_workspace_window_count: self.active.special_workspace_window_count,
            },
        );
        self.broadcast(&event);
        event
    }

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
        let bar_material_changed =
            recompute_resolved_bar_material(&self.themes_root, &mut self.active);
        let bar_surface_changed =
            recompute_resolved_bar_surface(&self.themes_root, &self.config_home, &mut self.active);

        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        for transition in transitions {
            self.broadcast(&transition.into_ipc_event(rev));
        }
        if bar_material_changed || bar_surface_changed {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::BarMaterialChanged {
                    mode: self.active.bar_material_mode,
                    resolved_material: self.active.resolved_bar_material,
                    intensity: self.active.bar_material_intensity,
                },
            ));
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::BarSurfaceChanged {
                    mode: self.active.bar_surface_mode,
                    custom: Box::new(self.active.custom_bar_surface.clone()),
                    resolved: Box::new(self.active.resolved_bar_surface.clone()),
                    resolved_custom_shader_path: self
                        .active
                        .resolved_custom_bar_shader_path
                        .clone(),
                    available_custom_shaders: self.active.available_custom_bar_shaders.clone(),
                },
            ));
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

        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::PerformanceProfileChanged {
                profile: self.active.performance_profile,
            },
        ));
        let eco_event = IpcEvent::new(rev, IpcEventPayload::EcoModeChanged { enabled });
        self.broadcast(&eco_event);
        Ok(eco_event)
    }
}

#[cfg(test)]
mod tests {
    use aether_compositor::WorkspaceSnapshot;
    use aether_core::XdgPaths;
    use tempfile::tempdir;

    use crate::state::DaemonState;

    #[test]
    fn live_workspace_snapshot_clears_active_window_on_empty_workspace()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let config_home = dir.path().join("config");
        let themes_root = dir.path().join("themes");
        std::fs::create_dir_all(&themes_root)?;
        let mut state = DaemonState::load_or_default(xdg, themes_root, config_home)?;

        let occupied = state.apply_workspace_snapshot_live(WorkspaceSnapshot {
            active_workspace: 1,
            occupied_workspaces: vec![1],
            active_window_class: Some("kitty".to_owned()),
        });
        assert_eq!(occupied, Some(Some("kitty".to_owned())));
        assert_eq!(
            state.active_state().active_window_class.as_deref(),
            Some("kitty")
        );

        let cleared = state.apply_workspace_snapshot_live(WorkspaceSnapshot {
            active_workspace: 2,
            occupied_workspaces: vec![1, 2],
            active_window_class: None,
        });
        assert_eq!(cleared, Some(None));
        assert_eq!(state.active_state().active_workspace, 2);
        assert!(state.active_state().active_window_class.is_none());
        Ok(())
    }

    #[test]
    fn sway_state_broadcasts_are_diff_guarded_and_track_mode_transitions()
    -> Result<(), Box<dyn std::error::Error>> {
        use aether_compositor::CompositorEvent;
        use aether_protocol::{IpcEventPayload, SwayContainerLayout, SwayTreeState};

        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let config_home = dir.path().join("config");
        let themes_root = dir.path().join("themes");
        std::fs::create_dir_all(&themes_root)?;
        let mut state = DaemonState::load_or_default(xdg, themes_root, config_home)?;
        let (_sub_id, mut rx) = state.subscribe();

        let base = SwayTreeState {
            binding_mode: "default".to_owned(),
            focused_layout: SwayContainerLayout::SplitH,
            focused_marks: vec!["dev".to_owned()],
            workspaces: Vec::new(),
            scratchpad_count: 1,
            is_swayfx: false,
        };
        assert!(state.apply_sway_state_live(base.clone()));
        assert!(!state.apply_sway_state_live(base));
        let ev1: aether_protocol::IpcEvent = aether_protocol::decode_ndjson(&rx.try_recv()?)?;
        assert!(matches!(
            ev1.payload,
            IpcEventPayload::SwayStateChanged { .. }
        ));
        assert!(rx.try_recv().is_err());

        state.apply_compositor_event(CompositorEvent::BindingModeChanged {
            mode: "resize".to_owned(),
        });
        assert_eq!(
            state
                .active_state()
                .sway_state
                .as_ref()
                .map(|s| s.binding_mode.as_str()),
            Some("resize")
        );
        let ev2: aether_protocol::IpcEvent = aether_protocol::decode_ndjson(&rx.try_recv()?)?;
        assert!(matches!(
            ev2.payload,
            IpcEventPayload::SwayStateChanged { state } if state.binding_mode == "resize"
        ));

        state.apply_compositor_event(CompositorEvent::BindingModeChanged {
            mode: "default".to_owned(),
        });
        let ev3: aether_protocol::IpcEvent = aether_protocol::decode_ndjson(&rx.try_recv()?)?;
        assert!(matches!(
            ev3.payload,
            IpcEventPayload::SwayStateChanged { state } if state.binding_mode == "default"
        ));
        Ok(())
    }

    #[test]
    fn active_state_deserializes_without_sway_state_field() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let config_home = dir.path().join("config");
        let themes_root = dir.path().join("themes");
        std::fs::create_dir_all(&themes_root)?;
        let state = DaemonState::load_or_default(xdg, themes_root, config_home)?;
        let mut json = serde_json::to_value(state.active_state())?;
        if let Some(map) = json.as_object_mut() {
            map.remove("sway_state");
        }
        let decoded: aether_protocol::ActiveState = serde_json::from_value(json)?;
        assert!(decoded.sway_state.is_none());
        Ok(())
    }

    #[test]
    fn promotes_sway_edition_to_swayfx_when_detected() -> Result<(), Box<dyn std::error::Error>> {
        use aether_protocol::{EditionId, MotionLanguage, SurfacePhilosophy, SwayTreeState};

        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let config_home = dir.path().join("config");
        let themes_root = dir.path().join("themes");
        std::fs::create_dir_all(&themes_root)?;
        let mut state = DaemonState::load_or_default(xdg, themes_root, config_home)?;
        state.set_edition_info(
            Some(EditionId::Sway),
            Some(aether_core::profile_for_edition(EditionId::Sway)),
        );
        state.set_sway_state(Some(SwayTreeState {
            is_swayfx: true,
            ..SwayTreeState::default()
        }));
        let active = state.active_state();
        assert_eq!(active.active_edition, Some(EditionId::SwayFx));
        let profile = active
            .edition_profile
            .as_ref()
            .ok_or("expected promoted edition_profile")?;
        assert_eq!(profile.surface, SurfacePhilosophy::GlassBlur);
        assert_eq!(profile.motion, MotionLanguage::SubtleFade);
        assert!(profile.capabilities.blur);
        assert!(active.sway_state.as_ref().is_some_and(|s| s.is_swayfx));
        assert!(!state.promote_sway_to_swayfx());
        Ok(())
    }

    #[test]
    fn resolves_labwc_edition_and_diff_guards_taskbar_updates()
    -> Result<(), Box<dyn std::error::Error>> {
        let env = aether_core::EditionEnvSnapshot {
            xdg_current_desktop: Some("labwc".to_owned()),
            ..aether_core::EditionEnvSnapshot::default()
        };
        assert_eq!(
            aether_core::resolve_edition_from_env(&env),
            Some(aether_protocol::EditionId::Labwc)
        );
        let dir = tempfile::tempdir()?;
        let xdg =
            aether_core::XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let config_home = dir.path().join("config");
        let themes_root = dir.path().join("themes");
        std::fs::create_dir_all(&themes_root)?;
        let mut state = DaemonState::load_or_default(xdg, themes_root, config_home)?;
        let taskbar = aether_protocol::LabwcTaskbarState {
            desktop_count: 3,
            active_desktop: 1,
            desktop_names: vec!["1".to_owned(), "2".to_owned(), "3".to_owned()],
            windows: Vec::new(),
        };
        assert!(state.apply_labwc_taskbar_live(taskbar.clone()));
        assert!(!state.apply_labwc_taskbar_live(taskbar.clone()));
        assert_eq!(state.active_state().labwc_taskbar, Some(taskbar));
        Ok(())
    }
}
