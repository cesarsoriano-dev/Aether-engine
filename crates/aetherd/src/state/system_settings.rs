//! Dock, favorites, motion/sound preferences, keyboard, night light, profiles, bar, and language.

use aether_protocol::{
    BarPosition, BarStyle, CaffeineMode, DesktopAppId, DockVisibilityMode, GameModeState, IpcEvent,
    IpcEventPayload, KeyboardLayout, MotionPreference, NightLightState, NotificationMode,
    PerformanceProfile, PointerAccelProfile, SoundEffectsMode, UiLanguage,
};

use crate::error::DaemonError;
use crate::pause_engine::PowerProfile;

use super::DaemonState;

impl DaemonState {
    /// Toggles a `DesktopAppId` in `favorite_apps`, persists atomically, and broadcasts changes.
    pub fn toggle_favorite_app(&mut self, app_id: DesktopAppId) -> Result<IpcEvent, DaemonError> {
        if let Some(pos) = self
            .active
            .favorite_apps
            .iter()
            .position(|existing| *existing == app_id)
        {
            self.active.favorite_apps.remove(pos);
        } else {
            self.active.favorite_apps.push(app_id);
        }
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::FavoriteAppsChanged {
                apps: self.active.favorite_apps.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Replaces the ordered pinned dock apps list (deduplicated), persists atomically, and broadcasts.
    pub fn set_pinned_dock_apps(
        &mut self,
        apps: Vec<DesktopAppId>,
    ) -> Result<IpcEvent, DaemonError> {
        let mut deduped = Vec::with_capacity(apps.len());
        for app in apps {
            if !deduped.contains(&app) {
                deduped.push(app);
            }
        }
        self.active.pinned_dock_apps = deduped;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::PinnedDockAppsChanged {
                apps: self.active.pinned_dock_apps.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates `DockVisibilityMode`, persists atomically, and broadcasts changes.
    pub fn set_dock_mode(&mut self, mode: DockVisibilityMode) -> Result<IpcEvent, DaemonError> {
        self.active.dock_mode = mode;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::DockModeChanged { mode },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates UI motion preference, recomputes `effective_motion_ms`, persists, and broadcasts.
    pub fn set_motion_preference(
        &mut self,
        preference: MotionPreference,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.motion_preference = preference;
        self.recompute_effective_motion_ms();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::MotionPreferenceChanged {
                preference,
                effective_motion_ms: self.active.effective_motion_ms,
                game_mode: self.active.game_mode,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates system sound effects mode, persists atomically, and broadcasts changes.
    pub fn set_sound_effects_mode(
        &mut self,
        mode: SoundEffectsMode,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.sound_effects_mode = mode;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SoundEffectsModeChanged { mode },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Returns the tuple of gating states required by `SoundRuntime::play_if_allowed`.
    #[must_use]
    pub const fn sound_gating_state(&self) -> (SoundEffectsMode, NotificationMode, GameModeState) {
        (
            self.active.sound_effects_mode,
            self.active.notification_mode,
            self.active.game_mode,
        )
    }

    /// Persists the active XKB keyboard layout atomically and broadcasts the change.
    pub fn set_keyboard_layout(&mut self, layout: KeyboardLayout) -> Result<IpcEvent, DaemonError> {
        self.active.keyboard_layout = layout.clone();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::KeyboardLayoutChanged { layout },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists the active night-light state atomically and broadcasts the change.
    pub fn set_night_light(&mut self, state: NightLightState) -> Result<IpcEvent, DaemonError> {
        self.active.night_light = state;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::NightLightChanged { state },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists `PerformanceProfile`, syncs `SmartPauseEngine` Eco mode, and broadcasts changes.
    pub fn set_performance_profile(
        &mut self,
        profile: PerformanceProfile,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.performance_profile = profile;
        let eco_enabled = matches!(profile, PerformanceProfile::PowerSaver);
        self.active.eco_mode = eco_enabled;

        let pause_profile = if eco_enabled {
            PowerProfile::BatteryEco
        } else {
            PowerProfile::Standard
        };
        let transitions = self.pause_engine.set_power_profile(pause_profile);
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

        let event = IpcEvent::new(rev, IpcEventPayload::PerformanceProfileChanged { profile });
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists pointer acceleration profile atomically and broadcasts the change.
    pub fn set_pointer_accel(
        &mut self,
        profile: PointerAccelProfile,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.pointer_accel = profile;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::PointerAccelChanged { profile },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists notification mode (`Normal` / `DoNotDisturb`) atomically and broadcasts the change.
    pub fn set_notification_mode(
        &mut self,
        mode: NotificationMode,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.notification_mode = mode;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::NotificationModeChanged { mode },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists manual Caffeine mode atomically and broadcasts the change.
    pub fn set_caffeine_mode(&mut self, mode: CaffeineMode) -> Result<IpcEvent, DaemonError> {
        self.active.caffeine_mode = mode;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CaffeineModeChanged { mode },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates `BarStyle` (`FloatingIslands`, `FullGlass`, `MinimalPill`), persists, and broadcasts.
    pub fn set_bar_style(&mut self, style: BarStyle) -> Result<IpcEvent, DaemonError> {
        self.active.bar_style = style;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::BarLayoutChanged {
                style: self.active.bar_style,
                position: self.active.bar_position,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Updates `BarPosition` (`Top`, `Left`, `Right`), persists, and broadcasts.
    pub fn set_bar_position(&mut self, position: BarPosition) -> Result<IpcEvent, DaemonError> {
        self.active.bar_position = position;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::BarLayoutChanged {
                style: self.active.bar_style,
                position: self.active.bar_position,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    /// Persists the active UI localization language atomically and broadcasts the change.
    pub fn set_ui_language(&mut self, language: UiLanguage) -> Result<IpcEvent, DaemonError> {
        self.active.ui_language = language;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::UiLanguageChanged { language },
        );
        self.broadcast(&event);
        Ok(event)
    }
}
