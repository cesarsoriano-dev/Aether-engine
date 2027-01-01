use std::path::{Path, PathBuf};

use aether_compositor::{CompositorAction, CompositorBatch, NiriTabPosition, NiriThemeTokens};
use aether_core::{
    XdgPaths, classify_wallpaper_extension, classify_wallpaper_file, inspect_app_integrations,
    rollback_app_integration_target, select_next_wallpaper_variant, sync_app_integration_target,
    sync_app_integrations,
};
use aether_protocol::{
    BarMaterialMode, CursorSize, CursorThemeSource, DayPhase, EffectiveGlassMode, EffectsConfig,
    GameModeState, GlassModeOverride, IpcEvent, IpcEventPayload, MonitorName, SafeRelativePath,
    ThemeId, WallpaperState, WallpaperTransition,
};

use crate::error::DaemonError;

use super::theme_assets::{
    read_active_theme_manifest, recompute_resolved_bar_surface, refresh_cursor_metadata,
    refresh_theme_metadata, render_and_write_theme_templates, resolve_theme_asset_abs,
    sync_monitor_wallpapers_to_theme_default,
};
const FALLBACK_BLUR_SIZE: u8 = 8;
const FALLBACK_BLUR_PASSES: u8 = 3;
use super::{DaemonState, FALLBACK_MONITOR_NAME};

impl DaemonState {
    #[must_use]
    pub fn accent_color_hex(&self) -> String {
        self.active.accent_color.as_str().to_owned()
    }

    #[must_use]
    pub fn effective_compositor_effects(&self) -> EffectsConfig {
        let mut effects = read_active_theme_manifest(&self.themes_root, &self.active.active_theme)
            .map(|manifest| manifest.effects)
            .unwrap_or(EffectsConfig {
                blur_enabled: true,
                blur_size: FALLBACK_BLUR_SIZE,
                blur_passes: FALLBACK_BLUR_PASSES,
                wallpaper_transition: None,
                screen_shader: None,
            });
        let blur_disabled = self.active.eco_mode
            || self.active.bar_material_mode == BarMaterialMode::Clean
            || self.active.glass.override_mode == GlassModeOverride::Solid
            || self.active.glass.effective_mode == EffectiveGlassMode::SolidApcaFallback;
        if blur_disabled {
            effects.blur_enabled = false;
        }
        effects
    }

    #[must_use]
    pub fn compositor_theme_batch(&self) -> CompositorBatch {
        let effects = self.effective_compositor_effects();
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplyGeometry(
            self.active.geometry.clone(),
        ));
        batch.push(CompositorAction::ApplyEffects(effects));
        batch.push(CompositorAction::SetActiveBorderColor(
            self.active.accent_color.clone(),
        ));
        batch
    }

    #[must_use]
    pub fn niri_theme_tokens(&self) -> NiriThemeTokens {
        let profile = self.active.edition_profile.as_ref();
        NiriThemeTokens {
            theme_mode: self.active.mode,
            active_color: Some(self.active.accent_color.clone()),
            secondary_color: self.active.secondary_color.clone(),
            inactive_color: None,
            urgent_color: None,
            tab_position: NiriTabPosition::Left,
            surface_philosophy: profile
                .map_or(aether_protocol::SurfacePhilosophy::AdaptiveGlass, |p| {
                    p.surface
                }),
            eco_mode: self.active.eco_mode,
            blur_supported: profile.is_none_or(|p| p.capabilities.blur),
        }
    }

    #[must_use]
    pub fn niri_sync_snapshot(&self) -> (NiriThemeTokens, CompositorBatch) {
        (self.niri_theme_tokens(), self.compositor_theme_batch())
    }

    #[must_use]
    pub fn sway_sync_snapshot(
        &self,
    ) -> (
        std::path::PathBuf,
        aether_compositor::SwayThemeConfigInput,
        CompositorBatch,
    ) {
        let out_dir = self.xdg.state_generated_dir().join("sway");
        let effects = self.effective_compositor_effects();
        let batch = self.compositor_theme_batch();
        let (cursor_theme, cursor_size) = self.effective_cursor_target();
        let is_swayfx = self.active.sway_state.as_ref().is_some_and(|s| s.is_swayfx)
            || self.active.active_edition == Some(aether_protocol::EditionId::SwayFx);
        let solid_glass = self.active.bar_material_mode == BarMaterialMode::Clean
            || self.active.glass.override_mode == GlassModeOverride::Solid
            || self.active.glass.effective_mode == EffectiveGlassMode::SolidApcaFallback;
        let input = aether_compositor::SwayThemeConfigInput {
            theme_mode: self.active.mode,
            accent_color: self.active.accent_color.clone(),
            secondary_color: self.active.secondary_color.clone(),
            geometry: self.active.geometry.clone(),
            effects,
            cursor_theme,
            cursor_size: u16::try_from(cursor_size.value()).unwrap_or(24),
            is_swayfx,
            eco_mode: self.active.eco_mode,
            solid_glass,
        };
        (out_dir, input, batch)
    }

    #[must_use]
    pub fn i3_sync_snapshot(
        &self,
    ) -> (
        std::path::PathBuf,
        aether_protocol::ActiveState,
        EffectsConfig,
        CompositorBatch,
    ) {
        let out_dir = self.xdg.state_generated_dir().join("i3");
        let effects = self.effective_compositor_effects();
        let batch = self.compositor_theme_batch();
        (out_dir, self.active.clone(), effects, batch)
    }

    #[must_use]
    pub fn labwc_sync_snapshot(
        &self,
    ) -> (std::path::PathBuf, aether_compositor::StackingThemeInput) {
        let out_dir = self.xdg.state_generated_dir().join("labwc");
        let mut input = aether_compositor::StackingThemeInput::from_mode_and_accent(
            self.active.mode,
            self.active.accent_color.clone(),
        );
        input.border_width = self.active.geometry.border_size;
        (out_dir, input)
    }

    #[must_use]
    pub fn mangowc_sync_snapshot(
        &self,
    ) -> (std::path::PathBuf, aether_compositor::MangoThemeInput) {
        let out_dir = self.xdg.state_generated_dir().join("mangowc");
        let input = aether_compositor::MangoThemeInput::from_mode_and_focus(
            self.active.mode,
            self.active.accent_color.clone(),
            self.active.geometry.clone(),
        );
        (out_dir, input)
    }

    #[must_use]
    pub fn river_sync_snapshot(
        &self,
    ) -> (
        std::path::PathBuf,
        aether_compositor::RiverThemeInput,
        CompositorBatch,
    ) {
        let out_dir = self.xdg.state_generated_dir().join("river");
        let (cursor_theme, cursor_size) = self.effective_cursor_target();
        let input = aether_compositor::RiverThemeInput::from_mode_and_accent(
            self.active.mode,
            self.active.accent_color.clone(),
            self.active.geometry.border_size,
            cursor_theme,
            u16::try_from(cursor_size.value()).unwrap_or(24),
        );
        let batch = self.compositor_theme_batch();
        (out_dir, input, batch)
    }

    pub fn notify_thumbnails_warmed(&mut self, theme_id: &ThemeId) {
        if self.active.active_theme != *theme_id {
            return;
        }
        refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        if self.bump_and_persist().is_ok() {
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WallpapersGalleryUpdated {
                    theme_id: theme_id.clone(),
                    wallpapers: self.active.available_wallpapers.clone(),
                },
            );
            self.broadcast(&event);
        }
    }

    pub fn apply_theme(&mut self, theme_id: ThemeId) -> Result<IpcEvent, DaemonError> {
        self.active.active_theme = theme_id.clone();
        refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        let _ =
            recompute_resolved_bar_surface(&self.themes_root, &self.config_home, &mut self.active);
        if let Some(manifest) =
            read_active_theme_manifest(&self.themes_root, &self.active.active_theme)
        {
            sync_monitor_wallpapers_to_theme_default(
                &self.themes_root,
                &self.active.active_theme,
                &manifest,
                &mut self.active.wallpapers,
            );
        }
        let _ = render_and_write_theme_templates(&self.themes_root, &self.xdg, &self.active);
        self.active.app_integrations = inspect_app_integrations(&self.config_home, &self.xdg);
        self.bump_and_persist()?;
        let rev = self.active.state_revision;
        let event = IpcEvent::new(rev, IpcEventPayload::ThemeApplied { theme_id });
        self.broadcast(&event);
        self.broadcast(&IpcEvent::new(
            rev,
            IpcEventPayload::DesktopWidgetsConfigChanged {
                config: Box::new(self.active.desktop_widgets.clone()),
                resolved_pet_asset: self.active.resolved_pet_asset.clone(),
                resolved_appearance: self.current_resolved_appearance(),
            },
        ));
        Ok(event)
    }

    pub fn set_wallpaper(
        &mut self,
        monitor: MonitorName,
        path: SafeRelativePath,
        blake3_hash: Option<String>,
    ) -> Result<IpcEvent, DaemonError> {
        self.pause_engine.register_monitor(monitor.clone());
        let resolved_path =
            resolve_theme_asset_abs(&self.themes_root, &self.active.active_theme, path.as_str());
        let kind = resolved_path.as_deref().map(Path::new).map_or_else(
            || classify_wallpaper_extension(path.as_str()),
            classify_wallpaper_file,
        );
        let paused = matches!(
            self.pause_engine.effective_playback(&monitor),
            crate::pause_engine::WallpaperPlayback::Paused
        );
        let wallpaper = WallpaperState {
            path,
            resolved_path,
            kind,
            blake3_hash,
            paused,
        };
        self.active
            .wallpapers
            .insert(monitor.clone(), wallpaper.clone());
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WallpaperUpdated { monitor, wallpaper },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn next_wallpaper(
        &mut self,
        monitor: Option<MonitorName>,
    ) -> Result<IpcEvent, DaemonError> {
        if self.active.available_wallpapers.is_empty() {
            refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        }

        let explicit_target = monitor.is_some();
        let target_monitor = match monitor {
            Some(explicit) => explicit,
            None => self
                .active
                .wallpapers
                .keys()
                .next()
                .cloned()
                .unwrap_or(MonitorName::new(FALLBACK_MONITOR_NAME)?),
        };

        let current_path = self
            .active
            .wallpapers
            .get(&target_monitor)
            .map(|state| &state.path);
        let next_variant =
            select_next_wallpaper_variant(&self.active.available_wallpapers, current_path)
                .cloned()
                .ok_or_else(|| aether_core::CoreError::Io {
                    path: self
                        .themes_root
                        .join(self.active.active_theme.as_str())
                        .join("wallpapers"),
                    source: std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "active theme has no wallpaper variants to rotate",
                    ),
                })?;

        if explicit_target {
            return self.set_wallpaper(target_monitor, next_variant.path, None);
        }

        let mut monitors: Vec<MonitorName> = self.active.wallpapers.keys().cloned().collect();
        let Some(last_monitor) = monitors.pop() else {
            return self.set_wallpaper(target_monitor, next_variant.path, None);
        };
        for mon in monitors {
            let _ = self.set_wallpaper(mon, next_variant.path.clone(), None)?;
        }
        self.set_wallpaper(last_monitor, next_variant.path, None)
    }

    pub fn apply_day_phase_wallpaper(
        &mut self,
        phase: DayPhase,
    ) -> Result<Option<IpcEvent>, DaemonError> {
        let Some(manifest) =
            read_active_theme_manifest(&self.themes_root, &self.active.active_theme)
        else {
            return Ok(None);
        };
        let Some(dynamic_cfg) = manifest.dynamic_wallpapers.as_ref() else {
            return Ok(None);
        };
        if dynamic_cfg.is_empty() {
            return Ok(None);
        }
        let target_path = manifest.resolve_wallpaper_for_phase(phase).clone();
        let monitors: Vec<MonitorName> = if self.active.wallpapers.is_empty() {
            vec![MonitorName::new(FALLBACK_MONITOR_NAME)?]
        } else {
            self.active.wallpapers.keys().cloned().collect()
        };

        let mut last_event = None;
        for monitor in monitors {
            let already_active = self
                .active
                .wallpapers
                .get(&monitor)
                .is_some_and(|w| w.path == target_path);
            if !already_active {
                last_event = Some(self.set_wallpaper(monitor, target_path.clone(), None)?);
            }
        }
        Ok(last_event)
    }

    #[must_use]
    pub fn next_preload_candidate_for_monitor(
        &self,
        monitor: Option<&MonitorName>,
    ) -> Option<(PathBuf, XdgPaths)> {
        if self.active.eco_mode || self.active.game_mode == GameModeState::Active {
            return None;
        }
        if self.active.available_wallpapers.len() < 2 {
            return None;
        }
        let current_path = match monitor {
            Some(mon) => self.active.wallpapers.get(mon).map(|wp| &wp.path),
            None => self.active.wallpapers.values().next().map(|wp| &wp.path),
        };
        let next_variant =
            select_next_wallpaper_variant(&self.active.available_wallpapers, current_path)?;
        if current_path.is_some_and(|cur| cur == &next_variant.path) {
            return None;
        }
        let resolved = next_variant.resolved_path.as_deref().map(PathBuf::from)?;
        Some((resolved, self.xdg.clone()))
    }

    pub fn app_integration_status_event(&mut self) -> IpcEvent {
        let entries = inspect_app_integrations(&self.config_home, &self.xdg);
        self.active.app_integrations = entries.clone();
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::AppIntegrationsUpdated { entries },
        )
    }

    pub fn sync_apps(&mut self) -> Result<IpcEvent, DaemonError> {
        render_and_write_theme_templates(&self.themes_root, &self.xdg, &self.active)?;
        let entries = sync_app_integrations(&self.config_home, &self.xdg)?;
        self.active.app_integrations = entries.clone();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::AppIntegrationsUpdated { entries },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn sync_app_target(
        &mut self,
        target: aether_protocol::AppIntegrationTarget,
    ) -> Result<IpcEvent, DaemonError> {
        render_and_write_theme_templates(&self.themes_root, &self.xdg, &self.active)?;
        let entries = sync_app_integration_target(&self.config_home, &self.xdg, target)?;
        self.active.app_integrations = entries.clone();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::AppIntegrationsUpdated { entries },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn rollback_app_target(
        &mut self,
        target: aether_protocol::AppIntegrationTarget,
    ) -> Result<IpcEvent, DaemonError> {
        let entries = rollback_app_integration_target(&self.config_home, &self.xdg, target)?;
        self.active.app_integrations = entries.clone();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::AppIntegrationsUpdated { entries },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn set_wallpaper_transition(
        &mut self,
        transition: WallpaperTransition,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.wallpaper_transition = transition;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WallpaperTransitionChanged { transition },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn set_cursor_size(&mut self, size: CursorSize) -> Result<IpcEvent, DaemonError> {
        self.active.cursor_size = size;
        refresh_cursor_metadata(&self.themes_root, &mut self.active);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CursorConfigChanged {
                size: self.active.cursor_size,
                source: self.active.cursor_theme_source.clone(),
                resolved_theme: self.active.resolved_cursor_theme.clone(),
                available_themes: self.active.available_cursor_themes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn set_cursor_theme(&mut self, source: CursorThemeSource) -> Result<IpcEvent, DaemonError> {
        self.active.cursor_theme_source = source;
        refresh_cursor_metadata(&self.themes_root, &mut self.active);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CursorConfigChanged {
                size: self.active.cursor_size,
                source: self.active.cursor_theme_source.clone(),
                resolved_theme: self.active.resolved_cursor_theme.clone(),
                available_themes: self.active.available_cursor_themes.clone(),
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    #[must_use]
    pub fn effective_cursor_target(&self) -> (String, CursorSize) {
        (
            self.active.resolved_cursor_theme.clone(),
            self.active.cursor_size,
        )
    }
}
