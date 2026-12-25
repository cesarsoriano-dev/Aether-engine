use aether_protocol::{
    AssetQualityProfile, EffectiveGlassMode, GlassModeOverride, IpcEvent, IpcEventPayload,
    OverlayVisibility, ThemeSummary,
};

use super::DaemonState;
use super::theme_assets::refresh_theme_metadata;

impl DaemonState {
    #[must_use]
    pub fn store_catalog_inputs(&self) -> (std::path::PathBuf, Vec<ThemeSummary>, String, u64) {
        (
            self.themes_root.clone(),
            self.active.available_themes.clone(),
            self.active.active_theme.as_str().to_owned(),
            self.active.state_revision,
        )
    }

    #[must_use]
    pub fn store_cache_dir(&self) -> std::path::PathBuf {
        self.xdg.cache_dir().to_path_buf()
    }

    #[must_use]
    pub const fn asset_quality_profile(&self) -> AssetQualityProfile {
        self.active.asset_quality
    }

    #[must_use]
    pub fn installed_theme_count(&self) -> u32 {
        self.active.available_themes.len() as u32
    }

    pub fn set_asset_quality_profile(
        &mut self,
        profile: AssetQualityProfile,
    ) -> Result<u64, crate::error::DaemonError> {
        self.active.asset_quality = profile;
        self.bump_and_persist()?;
        Ok(self.active.state_revision)
    }

    #[must_use]
    pub const fn glass_mode_override(&self) -> GlassModeOverride {
        self.active.glass.override_mode
    }

    #[must_use]
    pub const fn is_eco_mode(&self) -> bool {
        self.active.eco_mode
    }

    pub fn set_glass_mode(
        &mut self,
        override_mode: GlassModeOverride,
        effective_mode: EffectiveGlassMode,
    ) -> Result<u64, crate::error::DaemonError> {
        self.active.glass.override_mode = override_mode;
        self.active.glass.effective_mode = effective_mode;
        self.bump_and_persist()?;
        Ok(self.active.state_revision)
    }

    pub fn sync_effective_glass_mode(&mut self, effective_mode: EffectiveGlassMode) {
        self.active.glass.effective_mode = effective_mode;
    }

    pub fn toggle_store(&mut self) -> IpcEvent {
        let next = match self.active.store_overlay {
            OverlayVisibility::Visible => OverlayVisibility::Hidden,
            OverlayVisibility::Hidden => OverlayVisibility::Visible,
        };
        self.set_store_overlay(next)
    }

    pub fn set_store_overlay(&mut self, state: OverlayVisibility) -> IpcEvent {
        self.active.store_overlay = state;
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::StoreToggled { state },
        );
        self.broadcast(&event);
        event
    }

    pub fn refresh_themes_after_store_change(&mut self) -> u64 {
        refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let snapshot = self.snapshot_event();
        self.broadcast(&snapshot);
        self.active.state_revision
    }
}
