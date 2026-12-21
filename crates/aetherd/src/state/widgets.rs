//! Desktop widgets layout, edit mode, follow-theme styling, animated pet, and audio visualizer state.

use aether_core::{
    apply_widget_layout_preset, evaluate_audio_visualizer_state, evaluate_widgets_runtime_state,
    resolve_effective_pet_asset, resolve_effective_widget_appearance, set_widget_visibility,
    sync_placements_from_toggles, upsert_widget_placement,
};
use aether_protocol::{
    AudioPlaybackState, AudioSpectrumState, DesktopWidgetsConfig, DesktopWidgetsSuspendReason,
    EditModeState, IpcEvent, IpcEventPayload, OverlayVisibility, PetAssetSource,
    ResolvedWidgetAppearance, WidgetKind, WidgetLayoutPreset, WidgetPlacement, WidgetToggle,
    WidgetVisibility,
};

use crate::error::DaemonError;

use super::DaemonState;
use super::theme_assets::read_active_theme_manifest;

impl DaemonState {
    pub(super) fn exit_widget_edit_mode_if_active(&mut self) {
        if self.active.widget_edit_mode == EditModeState::Active {
            self.active.widget_edit_mode = EditModeState::Inactive;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WidgetEditModeChanged {
                    state: EditModeState::Inactive,
                },
            );
            self.broadcast(&event);
        }
    }

    /// Toggles the native Widget Gallery modal overlay with mutual exclusion.
    pub fn toggle_widget_gallery(&mut self) -> IpcEvent {
        let next_state = self.active.widget_gallery.toggled();
        self.active.widget_gallery = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WidgetGalleryToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Activates or deactivates desktop widget drag-and-drop edit mode with mutual exclusion.
    pub fn set_widget_edit_mode(&mut self, state: EditModeState) -> IpcEvent {
        self.active.widget_edit_mode = state;
        if state.is_active() {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WidgetEditModeChanged { state },
        );
        self.broadcast(&event);
        event
    }

    /// Updates a single desktop widget's normalized coordinates/scale/visibility and persists atomically.
    pub fn set_widget_placement(
        &mut self,
        placement: WidgetPlacement,
    ) -> Result<IpcEvent, DaemonError> {
        upsert_widget_placement(&mut self.active.desktop_widgets, placement);
        self.broadcast_mutated_desktop_widgets()
    }

    /// Makes a native desktop widget visible on the desktop canvas and persists atomically.
    pub fn add_desktop_widget(&mut self, kind: WidgetKind) -> Result<IpcEvent, DaemonError> {
        self.active.desktop_widgets.enabled = WidgetToggle::Enabled;
        set_widget_visibility(
            &mut self.active.desktop_widgets,
            kind,
            WidgetVisibility::Visible,
        );
        self.broadcast_mutated_desktop_widgets()
    }

    /// Hides a native desktop widget from the desktop canvas while keeping its coordinates.
    pub fn remove_desktop_widget(&mut self, kind: WidgetKind) -> Result<IpcEvent, DaemonError> {
        set_widget_visibility(
            &mut self.active.desktop_widgets,
            kind,
            WidgetVisibility::Hidden,
        );
        self.broadcast_mutated_desktop_widgets()
    }

    /// Applies one of the 4 curated desktop widget layout presets and persists atomically.
    pub fn apply_widget_layout_preset(
        &mut self,
        preset: WidgetLayoutPreset,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.desktop_widgets.enabled = WidgetToggle::Enabled;
        apply_widget_layout_preset(&mut self.active.desktop_widgets, preset);
        self.broadcast_mutated_desktop_widgets()
    }

    fn broadcast_mutated_desktop_widgets(&mut self) -> Result<IpcEvent, DaemonError> {
        self.refresh_resolved_widgets_state();
        let next_runtime_state = self.recompute_desktop_widgets_state();
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let event = IpcEvent::new(
            rev,
            IpcEventPayload::DesktopWidgetsConfigChanged {
                config: Box::new(self.active.desktop_widgets.clone()),
                resolved_pet_asset: self.active.resolved_pet_asset.clone(),
                resolved_appearance: self.current_resolved_appearance(),
            },
        );
        self.broadcast(&event);
        if let Some(state) = next_runtime_state {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }
        Ok(event)
    }

    /// Updates persisted wallpaper desktop widget settings and recomputes suspension state.
    pub fn update_desktop_widgets_config(
        &mut self,
        config: DesktopWidgetsConfig,
    ) -> Result<IpcEvent, DaemonError> {
        let mut synced = config;
        sync_placements_from_toggles(&mut synced);
        self.active.desktop_widgets = synced.clone();
        self.refresh_resolved_widgets_state();
        let next_runtime_state = self.recompute_desktop_widgets_state();
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let event = IpcEvent::new(
            rev,
            IpcEventPayload::DesktopWidgetsConfigChanged {
                config: Box::new(synced),
                resolved_pet_asset: self.active.resolved_pet_asset.clone(),
                resolved_appearance: self.current_resolved_appearance(),
            },
        );
        self.broadcast(&event);
        if let Some(state) = next_runtime_state {
            self.broadcast(&IpcEvent::new(
                rev,
                IpcEventPayload::DesktopWidgetsRuntimeStateChanged { state },
            ));
        }
        Ok(event)
    }

    /// Updates the desktop pet asset source (`ThemeDefault` or `CustomOverride`).
    pub fn set_desktop_pet_asset(
        &mut self,
        source: PetAssetSource,
    ) -> Result<IpcEvent, DaemonError> {
        let mut config = self.active.desktop_widgets.clone();
        config.pet_widget.asset_source = source;
        self.update_desktop_widgets_config(config)
    }

    /// Returns the currently resolved desktop pet asset path (if any).
    #[must_use]
    pub fn resolved_pet_asset(&self) -> Option<&str> {
        self.active.resolved_pet_asset.as_deref()
    }

    pub(super) fn current_resolved_appearance(&self) -> ResolvedWidgetAppearance {
        ResolvedWidgetAppearance {
            surface_style: self.active.resolved_widget_style,
            gauge_style: self.active.resolved_gauge_style,
            clock_quote: self.active.resolved_clock_quote.clone(),
            glow_level: self.active.resolved_glow_level,
            visualizer_style: self.active.resolved_visualizer_style,
        }
    }

    pub(super) fn refresh_resolved_widgets_state(&mut self) {
        let manifest = read_active_theme_manifest(&self.themes_root, &self.active.active_theme);
        let manifest_pet = manifest.as_ref().and_then(|m| m.default_pet.as_ref());
        let manifest_widgets = manifest.as_ref().and_then(|m| m.widgets.as_ref());
        self.active.resolved_pet_asset = resolve_effective_pet_asset(
            &self.active.desktop_widgets.pet_widget.asset_source,
            &self.themes_root,
            &self.active.active_theme,
            manifest_pet,
        );
        let appearance =
            resolve_effective_widget_appearance(&self.active.desktop_widgets, manifest_widgets);
        self.active.resolved_widget_style = appearance.surface_style;
        self.active.resolved_gauge_style = appearance.gauge_style;
        self.active.resolved_clock_quote = appearance.clock_quote;
        self.active.resolved_glow_level = appearance.glow_level;
        self.active.resolved_visualizer_style = appearance.visualizer_style;
    }

    /// Updates MPRIS playback state reported by the shell and returns the desired Zero-Idle visualizer state.
    pub fn set_audio_playback_state(&mut self, state: AudioPlaybackState) -> AudioSpectrumState {
        self.audio_playback = state;
        self.desired_audio_visualizer_state()
    }

    /// Evaluates whether the Zero-Idle audio visualizer subprocess should be active right now.
    #[must_use]
    pub const fn desired_audio_visualizer_state(&self) -> AudioSpectrumState {
        evaluate_audio_visualizer_state(
            &self.active.desktop_widgets,
            self.active.desktop_widgets_state,
            self.audio_playback,
        )
    }

    /// Returns the current computed runtime state for wallpaper desktop widgets.
    #[must_use]
    pub const fn desktop_widgets_state(&self) -> DesktopWidgetsSuspendReason {
        self.active.desktop_widgets_state
    }

    pub(super) fn recompute_desktop_widgets_state(
        &mut self,
    ) -> Option<DesktopWidgetsSuspendReason> {
        let next = evaluate_widgets_runtime_state(
            &self.active.desktop_widgets,
            self.active.game_mode,
            self.active.performance_profile,
            WidgetToggle::Disabled,
        );
        if next != self.active.desktop_widgets_state {
            self.active.desktop_widgets_state = next;
            return Some(next);
        }
        None
    }

    pub(super) fn recompute_effective_motion_ms(&mut self) -> bool {
        let next = self
            .active
            .motion_preference
            .effective_duration_ms(self.active.game_mode, self.active.performance_profile);
        if next != self.active.effective_motion_ms {
            self.active.effective_motion_ms = next;
            return true;
        }
        false
    }
}
