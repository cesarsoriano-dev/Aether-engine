use aether_protocol::{
    BarMaterialMode, BarPosition, BarStyle, BarSurfaceMode, BarSurfaceSpec, CaffeineMode,
    DesktopAppId, DockVisibilityMode, GameModeState, IpcEvent, IpcEventPayload, KeyboardLayout,
    LauncherConfigPayload, LauncherModularConfig, LauncherStyle, LauncherUsageEntry,
    LauncherUsageRankingEntry, MotionPreference, NightLightState, NotificationMode,
    PerformanceProfile, PointerAccelProfile, SoundEffectsMode, UiLanguage,
};

use crate::error::DaemonError;
use crate::pause_engine::PowerProfile;

use super::DaemonState;
use super::theme_assets::{
    recompute_resolved_bar_material, recompute_resolved_bar_surface, recompute_surface_grain,
};

impl DaemonState {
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

    #[must_use]
    pub const fn sound_gating_state(&self) -> (SoundEffectsMode, NotificationMode, GameModeState) {
        (
            self.active.sound_effects_mode,
            self.active.notification_mode,
            self.active.game_mode,
        )
    }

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
        let bar_material_changed =
            recompute_resolved_bar_material(&self.themes_root, &mut self.active);
        let bar_surface_changed =
            recompute_resolved_bar_surface(&self.themes_root, &self.config_home, &mut self.active);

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

        let event = IpcEvent::new(rev, IpcEventPayload::PerformanceProfileChanged { profile });
        self.broadcast(&event);
        Ok(event)
    }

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

    pub fn set_surface_grain(
        &mut self,
        preset: Option<aether_protocol::SurfaceGrainPreset>,
        opacity_milli: Option<u16>,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.surface_grain_override = preset;
        self.active.surface_grain_opacity_override_milli = opacity_milli.map(|m| m.min(60));
        recompute_surface_grain(&self.themes_root, &mut self.active);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SurfaceGrainChanged {
                surface_grain: self.active.surface_grain,
                surface_grain_opacity_milli: self.active.surface_grain_opacity_milli,
                override_preset: self.active.surface_grain_override,
                override_opacity_milli: self.active.surface_grain_opacity_override_milli,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn set_bar_material_mode(
        &mut self,
        mode: BarMaterialMode,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.bar_material_mode = mode;
        self.active.bar_surface_mode = match mode {
            BarMaterialMode::Clean => BarSurfaceMode::Clean,
            BarMaterialMode::Theme => BarSurfaceMode::Theme,
        };
        let _ = recompute_resolved_bar_material(&self.themes_root, &mut self.active);
        let _ =
            recompute_resolved_bar_surface(&self.themes_root, &self.config_home, &mut self.active);
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let event = IpcEvent::new(
            rev,
            IpcEventPayload::BarMaterialChanged {
                mode: self.active.bar_material_mode,
                resolved_material: self.active.resolved_bar_material,
                intensity: self.active.bar_material_intensity,
            },
        );
        self.broadcast(&event);
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::BarSurfaceChanged {
                mode: self.active.bar_surface_mode,
                custom: Box::new(self.active.custom_bar_surface.clone()),
                resolved: Box::new(self.active.resolved_bar_surface.clone()),
                resolved_custom_shader_path: self.active.resolved_custom_bar_shader_path.clone(),
                available_custom_shaders: self.active.available_custom_bar_shaders.clone(),
            },
        ));
        Ok(event)
    }

    pub fn set_bar_surface_config(
        &mut self,
        mode: BarSurfaceMode,
        custom: Option<BarSurfaceSpec>,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.bar_surface_mode = mode;
        if let Some(spec) = custom {
            self.active.custom_bar_surface = spec;
        }
        let _ =
            recompute_resolved_bar_surface(&self.themes_root, &self.config_home, &mut self.active);
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let event = IpcEvent::new(
            rev,
            IpcEventPayload::BarSurfaceChanged {
                mode: self.active.bar_surface_mode,
                custom: Box::new(self.active.custom_bar_surface.clone()),
                resolved: Box::new(self.active.resolved_bar_surface.clone()),
                resolved_custom_shader_path: self.active.resolved_custom_bar_shader_path.clone(),
                available_custom_shaders: self.active.available_custom_bar_shaders.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn set_ui_language(&mut self, language: UiLanguage) -> Result<IpcEvent, DaemonError> {
        self.active.ui_language = language;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::UiLanguageChanged { language },
        );
        self.broadcast(&event);
        let eff = aether_core::resolve_regional_format(language, self.active.regional_format);
        let reg_event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::RegionalFormatChanged {
                settings: self.active.regional_format,
                effective_time_format: eff.time_format,
                effective_temp_unit: eff.temp_unit,
                effective_week_start: eff.week_start,
            },
        );
        self.broadcast(&reg_event);
        Ok(event)
    }

    pub fn set_regional_format(
        &mut self,
        settings: aether_protocol::RegionalFormatSettings,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.regional_format = settings;
        self.bump_and_persist()?;
        let eff = aether_core::resolve_regional_format(self.active.ui_language, settings);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::RegionalFormatChanged {
                settings,
                effective_time_format: eff.time_format,
                effective_temp_unit: eff.temp_unit,
                effective_week_start: eff.week_start,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    #[must_use]
    pub fn user_profile_snapshot(&self) -> aether_protocol::UserProfileSettings {
        self.active.user_profile.clone()
    }

    #[must_use]
    pub fn keyboard_layout_str(&self) -> String {
        self.active.keyboard_layout.as_str().to_owned()
    }

    #[must_use]
    pub const fn auth_failure_telemetry(&self) -> aether_protocol::AuthFailureTelemetry {
        self.active.auth_failures
    }

    pub fn update_user_profile(
        &mut self,
        display_name: String,
        avatar_ring_style: aether_protocol::AvatarRingStyle,
        show_avatar_on_lockscreen: bool,
        sync_dot_face: bool,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.user_profile.display_name = display_name;
        self.active.user_profile.avatar_ring_style = avatar_ring_style;
        self.active.user_profile.show_avatar_on_lockscreen = show_avatar_on_lockscreen;
        self.active.user_profile.sync_dot_face = sync_dot_face;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::UserProfileUpdated {
                profile: Box::new(self.active.user_profile.clone()),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn set_user_avatar_paths(
        &mut self,
        avatar_path: String,
        avatar_static_path: String,
        avatar_thumb_path: String,
        avatar_is_animated: bool,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.user_profile.avatar_path = Some(avatar_path);
        self.active.user_profile.avatar_static_path = Some(avatar_static_path);
        self.active.user_profile.avatar_thumb_path = Some(avatar_thumb_path);
        self.active.user_profile.avatar_is_animated = avatar_is_animated;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::UserProfileUpdated {
                profile: Box::new(self.active.user_profile.clone()),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn clear_user_avatar(&mut self) -> Result<IpcEvent, DaemonError> {
        self.active.user_profile.avatar_path = None;
        self.active.user_profile.avatar_static_path = None;
        self.active.user_profile.avatar_thumb_path = None;
        self.active.user_profile.avatar_is_animated = false;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::UserProfileUpdated {
                profile: Box::new(self.active.user_profile.clone()),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn record_password_changed_unix(&mut self, unix_secs: i64) -> Result<(), DaemonError> {
        self.active.user_profile.last_password_changed_unix = Some(unix_secs);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::UserProfileUpdated {
                profile: Box::new(self.active.user_profile.clone()),
            },
        );
        self.broadcast(&event);
        Ok(())
    }

    #[must_use]
    pub fn launcher_config_payload(&self) -> LauncherConfigPayload {
        LauncherConfigPayload {
            style: self.active.launcher_style,
            preview_style: self.preview_launcher_style,
            modular: self.active.launcher_modular_config.clone(),
        }
    }

    #[must_use]
    pub fn launcher_config_event(&self) -> IpcEvent {
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LauncherConfigReady {
                config: self.launcher_config_payload(),
            },
        )
    }

    pub fn set_launcher_style(&mut self, style: LauncherStyle) -> Result<IpcEvent, DaemonError> {
        self.active.launcher_style = style;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LauncherConfigChanged {
                config: self.launcher_config_payload(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    #[must_use]
    pub fn set_launcher_preview_style(&mut self, style: Option<LauncherStyle>) -> IpcEvent {
        self.preview_launcher_style = style;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LauncherConfigChanged {
                config: self.launcher_config_payload(),
            },
        );
        self.broadcast(&event);
        event
    }

    pub fn set_launcher_modular_config(
        &mut self,
        config: LauncherModularConfig,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.launcher_modular_config =
            aether_core::normalize_launcher_modular_config(&config);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LauncherConfigChanged {
                config: self.launcher_config_payload(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn reset_launcher_modular_config(&mut self) -> Result<IpcEvent, DaemonError> {
        self.active.launcher_modular_config = LauncherModularConfig::default();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LauncherConfigChanged {
                config: self.launcher_config_payload(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn record_launcher_app_launch(
        &mut self,
        desktop_id: DesktopAppId,
    ) -> Result<IpcEvent, DaemonError> {
        let path = self
            .xdg
            .state_generated_dir()
            .join(aether_core::LAUNCHER_USAGE_FILENAME);
        let mut store = aether_core::LauncherUsageStore::load(&path)?;
        let _ = store.record(desktop_id.as_str(), unix_now());
        store.persist(&path)?;
        let recents = usage_ranking(store.top_by_recency(LAUNCHER_USAGE_RANKING_LIMIT));
        let frequent = usage_ranking(store.top_by_frequency(LAUNCHER_USAGE_RANKING_LIMIT));
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LauncherUsageUpdated { recents, frequent },
        );
        self.broadcast(&event);
        Ok(event)
    }
}

const LAUNCHER_USAGE_RANKING_LIMIT: usize = 50;

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| i64::try_from(duration.as_secs()).unwrap_or(0))
}

fn usage_ranking(entries: Vec<(String, LauncherUsageEntry)>) -> Vec<LauncherUsageRankingEntry> {
    entries
        .into_iter()
        .filter_map(|(id, entry)| {
            DesktopAppId::new(id)
                .ok()
                .map(|desktop_id| LauncherUsageRankingEntry {
                    desktop_id,
                    count: entry.count,
                    last_launched_unix: entry.last_launched_unix,
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_protocol::LauncherModularBlockId;

    fn temp_state(tmp: &tempfile::TempDir) -> Result<DaemonState, DaemonError> {
        let xdg =
            aether_core::XdgPaths::from_roots(tmp.path().join("state"), tmp.path().join("cache"));
        DaemonState::load_or_default(xdg, tmp.path().join("themes"), tmp.path().join("config"))
    }

    fn tempdir() -> Result<tempfile::TempDir, DaemonError> {
        tempfile::tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })
    }

    fn fixture_io(source: std::io::Error) -> DaemonError {
        DaemonError::Io {
            path: std::path::PathBuf::from("launcher-usage-fixture"),
            source,
        }
    }

    #[test]
    fn set_launcher_style_persists_and_updates_payload() -> Result<(), DaemonError> {
        let tmp = tempdir()?;
        let mut state = temp_state(&tmp)?;
        let before = state.state_revision();
        let event = state.set_launcher_style(aether_protocol::LauncherStyle::Spotlight)?;
        assert_eq!(
            state.launcher_config_payload().style,
            aether_protocol::LauncherStyle::Spotlight
        );
        assert_eq!(event.state_revision, before + 1);
        assert_eq!(state.state_revision(), before + 1);
        Ok(())
    }

    #[test]
    fn preview_style_is_memory_only_and_does_not_persist() -> Result<(), DaemonError> {
        let tmp = tempdir()?;
        let mut state = temp_state(&tmp)?;
        let before = state.state_revision();
        let _ = state.set_launcher_preview_style(Some(aether_protocol::LauncherStyle::Carousel));
        assert_eq!(
            state.launcher_config_payload().preview_style,
            Some(aether_protocol::LauncherStyle::Carousel)
        );
        assert_eq!(
            state.launcher_config_payload().style,
            aether_protocol::LauncherStyle::Classic
        );
        assert_eq!(state.state_revision(), before);
        Ok(())
    }

    #[test]
    fn modular_config_normalizes_and_reset_restores_defaults() -> Result<(), DaemonError> {
        let tmp = tempdir()?;
        let mut state = temp_state(&tmp)?;
        let config = aether_protocol::LauncherModularConfig {
            blocks: vec![aether_protocol::LauncherModularBlockConfig::new(
                LauncherModularBlockId::System,
                true,
                aether_protocol::LauncherBlockSize::List,
            )],
        };
        let _ = state.set_launcher_modular_config(config)?;
        assert_eq!(
            state.launcher_config_payload().modular.blocks.len(),
            LauncherModularBlockId::ALL.len()
        );

        let _ = state.reset_launcher_modular_config()?;
        assert_eq!(
            state.launcher_config_payload().modular,
            aether_protocol::LauncherModularConfig::default()
        );
        Ok(())
    }

    #[test]
    fn record_launch_persists_usage_file() -> Result<(), DaemonError> {
        let tmp = tempdir()?;
        let mut state = temp_state(&tmp)?;
        let desktop_id = aether_protocol::DesktopAppId::new("firefox")?;
        let _ = state.record_launcher_app_launch(desktop_id)?;
        let path = state
            .xdg
            .state_generated_dir()
            .join(aether_core::LAUNCHER_USAGE_FILENAME);
        let store = aether_core::LauncherUsageStore::load(&path)?;
        assert_eq!(store.entries["firefox"].count, 1);
        Ok(())
    }

    #[test]
    fn record_launch_refuses_to_overwrite_corrupt_usage_file() -> Result<(), DaemonError> {
        let tmp = tempdir()?;
        let mut state = temp_state(&tmp)?;
        let path = state
            .xdg
            .state_generated_dir()
            .join(aether_core::LAUNCHER_USAGE_FILENAME);
        let parent = path.parent().ok_or_else(|| DaemonError::Io {
            path: path.clone(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidInput, "missing parent"),
        })?;
        std::fs::create_dir_all(parent).map_err(fixture_io)?;
        let corrupt = b"{ definitely not valid json";
        std::fs::write(&path, corrupt).map_err(fixture_io)?;

        let desktop_id = aether_protocol::DesktopAppId::new("firefox")?;
        assert!(state.record_launcher_app_launch(desktop_id).is_err());
        assert_eq!(std::fs::read(&path).map_err(fixture_io)?, corrupt);
        Ok(())
    }
}
