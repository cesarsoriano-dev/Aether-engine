//! Deterministic Rust engine for Wallpaper Desktop Widgets and the Animated Pet companion.
//!
//! Pure, wall-clock-free patrol kinematics (`PetPatrolEngine`) and Surgical Game Mode / Eco Mode
//! suspension evaluator guaranteeing `0 FPS` and `0%` GPU overhead when gaming or occluded.

use std::fs;
use std::path::Path;

use aether_protocol::{
    AudioPlaybackState, AudioSpectrumState, ClockQuote, ClockQuoteSource, DesktopWidgetsConfig,
    DesktopWidgetsSuspendReason, FacingDirection, GameModeState, PerformanceProfile, PetAssetPath,
    PetAssetSource, PetSpeed, ResolvedWidgetAppearance, ThemeId, ThemeWidgetsProfile,
    VisualizerStyle, WidgetKind, WidgetLayoutPreset, WidgetPlacement, WidgetStyleSource,
    WidgetToggle, WidgetVisibility, default_widget_placements,
};

use crate::error::CoreError;

/// Maximum allowed file size for a user-provided `.gif` or `.webp` desktop pet asset (16 MiB).
pub const MAX_PET_ASSET_BYTES: u64 = 16 * 1024 * 1024;

/// Normalized horizontal position (`0.0..=1.0`) and facing orientation of the animated desktop pet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetPatrolState {
    pub normalized_x: f64,
    pub direction: FacingDirection,
}

impl Default for PetPatrolState {
    fn default() -> Self {
        Self {
            normalized_x: 0.5,
            direction: FacingDirection::Right,
        }
    }
}

/// Deterministic wall-clock-free state machine advancing and bouncing the patrolling pet.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PetPatrolEngine {
    state: PetPatrolState,
}

impl PetPatrolEngine {
    /// Creates a new patrol engine clamped safely to `0.0..=1.0`.
    #[must_use]
    pub fn new(initial_x: f64, direction: FacingDirection) -> Self {
        Self {
            state: PetPatrolState {
                normalized_x: initial_x.clamp(0.0, 1.0),
                direction,
            },
        }
    }

    /// Returns the current normalized position and facing orientation.
    #[must_use]
    pub const fn state(&self) -> PetPatrolState {
        self.state
    }

    /// Advances the pet by `delta_seconds` across a monitor span (`span_px`), bouncing cleanly
    /// and flipping `FacingDirection` when reaching either edge (`0.0` or `1.0`).
    pub fn step(&mut self, delta_seconds: f64, speed: PetSpeed, span_px: f64) -> PetPatrolState {
        if !delta_seconds.is_finite()
            || !span_px.is_finite()
            || delta_seconds <= 0.0
            || span_px <= 1.0
        {
            return self.state;
        }

        let mut remaining = (f64::from(speed.px_per_sec()) * delta_seconds) / span_px;
        let mut x = self.state.normalized_x;
        let mut dir = self.state.direction;

        // Bound reflections to prevent pathological loops on huge synthetic deltas.
        let max_bounces = 8_u8;
        for _ in 0..max_bounces {
            if remaining <= f64::EPSILON {
                break;
            }
            match dir {
                FacingDirection::Right => {
                    let dist = 1.0 - x;
                    if remaining < dist {
                        x += remaining;
                        remaining = 0.0;
                    } else {
                        x = 1.0;
                        remaining -= dist;
                        dir = dir.flipped();
                    }
                }
                FacingDirection::Left => {
                    let dist = x;
                    if remaining < dist {
                        x -= remaining;
                        remaining = 0.0;
                    } else {
                        x = 0.0;
                        remaining -= dist;
                        dir = dir.flipped();
                    }
                }
            }
        }

        self.state = PetPatrolState {
            normalized_x: x.clamp(0.0, 1.0),
            direction: dir,
        };
        self.state
    }
}

/// Geometry inputs for computing a collision-free horizontal patrol corridor for the desktop pet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PatrolLaneBounds {
    pub screen_width: f64,
    pub screen_height: f64,
    pub pet_size: f64,
    pub safe_left: f64,
    pub safe_right: f64,
    pub safe_bottom: f64,
    pub dock_width: f64,
    pub dock_visible: WidgetToggle,
}

/// Computed collision-free horizontal patrol corridor (`min_x..=max_x`) and vertical baseline `y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetPatrolLane {
    pub min_x: f64,
    pub max_x: f64,
    pub y: f64,
}

/// Computes a non-overlapping patrol corridor for the desktop pet so it never walks behind `AetherDock`.
/// When `dock_visible == Enabled` and sufficient free space exists to the right of the centered dock,
/// patrols cleanly in that dedicated right corridor; otherwise patrols cleanly above `safe_bottom`.
#[must_use]
pub fn compute_safe_pet_patrol_lane(bounds: PatrolLaneBounds) -> PetPatrolLane {
    let pet = bounds.pet_size.max(32.0);
    let right_limit = (bounds.screen_width - bounds.safe_right - pet).max(bounds.safe_left);
    let dock_half = bounds.dock_width.max(0.0) * 0.5;
    let dock_right_edge = (bounds.screen_width * 0.5) + dock_half + 24.0;

    if bounds.dock_visible.is_enabled() && (right_limit - dock_right_edge) >= (pet * 2.0) {
        let bottom_baseline = (bounds.screen_height - pet - 18.0).max(0.0);
        return PetPatrolLane {
            min_x: dock_right_edge,
            max_x: right_limit,
            y: bottom_baseline,
        };
    }

    let elevated_y = (bounds.screen_height - bounds.safe_bottom - pet).max(0.0);
    PetPatrolLane {
        min_x: bounds.safe_left,
        max_x: right_limit,
        y: elevated_y,
    }
}

/// Evaluates whether the desktop widgets layer should render or immediately suspend (`0 FPS`).
#[must_use]
pub const fn evaluate_widgets_runtime_state(
    config: &DesktopWidgetsConfig,
    game_mode: GameModeState,
    profile: PerformanceProfile,
    fullscreen_occluded: WidgetToggle,
) -> DesktopWidgetsSuspendReason {
    if !config.enabled.is_enabled() {
        return DesktopWidgetsSuspendReason::DisabledByUser;
    }
    if config.auto_suspend_in_gaming.is_enabled() && matches!(game_mode, GameModeState::Active) {
        return DesktopWidgetsSuspendReason::SuspendedByGameMode;
    }
    if matches!(profile, PerformanceProfile::PowerSaver) {
        return DesktopWidgetsSuspendReason::SuspendedByEcoMode;
    }
    if fullscreen_occluded.is_enabled() {
        return DesktopWidgetsSuspendReason::SuspendedByFullscreen;
    }
    DesktopWidgetsSuspendReason::Active
}

/// Evaluates whether the Zero-Idle audio spectrum reader should run or remain completely stopped.
#[must_use]
pub const fn evaluate_audio_visualizer_state(
    config: &DesktopWidgetsConfig,
    runtime_state: DesktopWidgetsSuspendReason,
    playback: AudioPlaybackState,
) -> AudioSpectrumState {
    if !config.visualizer_widget.is_enabled() {
        return AudioSpectrumState::Idle;
    }
    if !matches!(runtime_state, DesktopWidgetsSuspendReason::Active) {
        return AudioSpectrumState::Idle;
    }
    if !playback.is_playing() {
        return AudioSpectrumState::Idle;
    }
    AudioSpectrumState::Active
}

/// Validates that a local `.gif`/`.webp` pet asset exists, is a regular file, and stays within
/// `MAX_PET_ASSET_BYTES`.
pub fn validate_pet_asset_file(path: &Path) -> Result<u64, CoreError> {
    let meta = fs::metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if !meta.is_file() {
        return Err(CoreError::CorruptImage {
            format: "pet_asset",
            detail: format!("'{}' is not a regular file", path.display()),
        });
    }
    let len = meta.len();
    if len == 0 || len > MAX_PET_ASSET_BYTES {
        return Err(CoreError::CorruptImage {
            format: "pet_asset",
            detail: format!("file size {len} bytes outside 1..={MAX_PET_ASSET_BYTES}"),
        });
    }
    Ok(len)
}

/// Resolves the effective desktop pet asset path without `bool` flags:
/// - `PetAssetSource::CustomOverride(path)` always returns the user's custom path.
/// - `PetAssetSource::ThemeDefault` resolves `themes/<active_theme>/<default_pet>` if present
///   on disk, returning `None` (built-in adaptive sprite fallback) when absent.
#[must_use]
pub fn resolve_effective_pet_asset(
    source: &PetAssetSource,
    themes_root: &Path,
    active_theme: &ThemeId,
    manifest_default_pet: Option<&PetAssetPath>,
) -> Option<String> {
    match source {
        PetAssetSource::CustomOverride(custom) => Some(custom.as_str().to_owned()),
        PetAssetSource::ThemeDefault => {
            let rel = manifest_default_pet?;
            if rel.as_str().starts_with('/') {
                return None;
            }
            let candidate = themes_root.join(active_theme.as_str()).join(rel.as_str());
            if candidate.is_file() {
                let canonical = fs::canonicalize(&candidate).unwrap_or(candidate);
                Some(canonical.to_string_lossy().into_owned())
            } else {
                None
            }
        }
    }
}

/// Resolves effective widget surface style, gauge style, clock quote, and glow level
/// combining the active theme's `ThemeWidgetsProfile` with any explicit user `CustomOverride`.
#[must_use]
pub fn resolve_effective_widget_appearance(
    config: &DesktopWidgetsConfig,
    theme_profile: Option<&ThemeWidgetsProfile>,
) -> ResolvedWidgetAppearance {
    let default_profile = ThemeWidgetsProfile::default();
    let profile = theme_profile.unwrap_or(&default_profile);

    let (surface_style, gauge_style, glow_level) = match config.style_source {
        WidgetStyleSource::ThemeDefault => (
            profile.surface_style,
            profile.gauge_style,
            profile.accent_glow,
        ),
        WidgetStyleSource::CustomOverride {
            surface_style,
            gauge_style,
            accent_glow,
        } => (surface_style, gauge_style, accent_glow),
    };

    let clock_quote = match &config.clock_widget.quote_source {
        ClockQuoteSource::ThemeDefault => profile.default_quote.clone().unwrap_or_default(),
        ClockQuoteSource::CustomOverride(custom) => custom.clone(),
    };

    let raw_visualizer = match config.visualizer_style {
        VisualizerStyle::ThemeDefault => profile.visualizer_style,
        custom => custom,
    };
    let visualizer_style = raw_visualizer.resolve_for_surface(surface_style);

    ResolvedWidgetAppearance {
        surface_style,
        gauge_style,
        clock_quote: if clock_quote.as_str().is_empty()
            && matches!(
                config.clock_widget.quote_source,
                ClockQuoteSource::ThemeDefault
            ) {
            ClockQuote::default()
        } else {
            clock_quote
        },
        glow_level,
        visualizer_style,
    }
}

/// Builds the curated 10-widget normalized placements list for a [`WidgetLayoutPreset`].
#[must_use]
pub fn build_widget_layout_preset(preset: WidgetLayoutPreset) -> Vec<WidgetPlacement> {
    let mut base = default_widget_placements();
    match preset {
        WidgetLayoutPreset::AetherClassic => base,
        WidgetLayoutPreset::MinimalFocus => {
            for placement in &mut base {
                placement.visibility = match placement.kind {
                    WidgetKind::Clock => {
                        placement.x_permille = 1000;
                        placement.y_permille = 0;
                        WidgetVisibility::Visible
                    }
                    WidgetKind::MediaPlayer => {
                        placement.x_permille = 0;
                        placement.y_permille = 0;
                        WidgetVisibility::Visible
                    }
                    WidgetKind::FocusTimer => {
                        placement.x_permille = 0;
                        placement.y_permille = 290;
                        WidgetVisibility::Visible
                    }
                    _ => WidgetVisibility::Hidden,
                };
            }
            base
        }
        WidgetLayoutPreset::SystemMonitor => {
            for placement in &mut base {
                placement.visibility = match placement.kind {
                    WidgetKind::SystemHardware => {
                        placement.x_permille = 0;
                        placement.y_permille = 0;
                        WidgetVisibility::Visible
                    }
                    WidgetKind::NetworkMonitor => {
                        placement.x_permille = 0;
                        placement.y_permille = 300;
                        WidgetVisibility::Visible
                    }
                    WidgetKind::AudioVisualizer => {
                        placement.x_permille = 0;
                        placement.y_permille = 560;
                        WidgetVisibility::Visible
                    }
                    WidgetKind::Calendar => {
                        placement.x_permille = 1000;
                        placement.y_permille = 0;
                        WidgetVisibility::Visible
                    }
                    WidgetKind::QuickNotes => {
                        placement.x_permille = 1000;
                        placement.y_permille = 410;
                        WidgetVisibility::Visible
                    }
                    _ => WidgetVisibility::Hidden,
                };
            }
            base
        }
        WidgetLayoutPreset::CleanCanvas => {
            for placement in &mut base {
                placement.visibility = if matches!(placement.kind, WidgetKind::Clock) {
                    placement.x_permille = 1000;
                    placement.y_permille = 0;
                    WidgetVisibility::Visible
                } else {
                    WidgetVisibility::Hidden
                };
            }
            base
        }
    }
}

/// Ensures `config.placements` contains all 10 native `WidgetKind`s without duplicates.
pub fn ensure_all_widget_placements(config: &mut DesktopWidgetsConfig) {
    let defaults = default_widget_placements();
    for fallback in defaults {
        if !config.placements.iter().any(|p| p.kind == fallback.kind) {
            config.placements.push(fallback);
        }
    }
}

/// Synchronizes legacy per-widget `WidgetToggle` fields from `config.placements`.
pub fn sync_toggles_from_placements(config: &mut DesktopWidgetsConfig) {
    for placement in &config.placements {
        let toggle = placement.visibility.as_toggle();
        match placement.kind {
            WidgetKind::Clock => config.clock_widget.enabled = toggle,
            WidgetKind::SystemHardware => config.hardware_widget.enabled = toggle,
            WidgetKind::MediaPlayer => config.media_widget = toggle,
            WidgetKind::NetworkMonitor => config.network_widget = toggle,
            WidgetKind::AudioVisualizer => config.visualizer_widget = toggle,
            WidgetKind::Weather => config.weather_widget = toggle,
            WidgetKind::QuickNotes => config.notes_widget = toggle,
            WidgetKind::Calendar => config.calendar_widget = toggle,
            WidgetKind::FocusTimer => config.focus_timer_widget = toggle,
            WidgetKind::ThemePet => config.pet_widget.enabled = toggle,
        }
    }
}

/// Synchronizes `config.placements` visibility from individual `WidgetToggle` fields.
pub fn sync_placements_from_toggles(config: &mut DesktopWidgetsConfig) {
    ensure_all_widget_placements(config);
    for placement in &mut config.placements {
        let enabled = match placement.kind {
            WidgetKind::Clock => config.clock_widget.enabled.is_enabled(),
            WidgetKind::SystemHardware => config.hardware_widget.enabled.is_enabled(),
            WidgetKind::MediaPlayer => config.media_widget.is_enabled(),
            WidgetKind::NetworkMonitor => config.network_widget.is_enabled(),
            WidgetKind::AudioVisualizer => config.visualizer_widget.is_enabled(),
            WidgetKind::Weather => config.weather_widget.is_enabled(),
            WidgetKind::QuickNotes => config.notes_widget.is_enabled(),
            WidgetKind::Calendar => config.calendar_widget.is_enabled(),
            WidgetKind::FocusTimer => config.focus_timer_widget.is_enabled(),
            WidgetKind::ThemePet => config.pet_widget.enabled.is_enabled(),
        };
        placement.visibility = if enabled {
            WidgetVisibility::Visible
        } else {
            WidgetVisibility::Hidden
        };
    }
}

/// Applies one of the 4 curated [`WidgetLayoutPreset`] layouts atomically.
pub fn apply_widget_layout_preset(config: &mut DesktopWidgetsConfig, preset: WidgetLayoutPreset) {
    config.active_preset = preset;
    config.placements = build_widget_layout_preset(preset);
    sync_toggles_from_placements(config);
}

/// Inserts or updates a single widget's normalized placement and synchronizes its toggle.
pub fn upsert_widget_placement(config: &mut DesktopWidgetsConfig, placement: WidgetPlacement) {
    ensure_all_widget_placements(config);
    if let Some(existing) = config
        .placements
        .iter_mut()
        .find(|item| item.kind == placement.kind)
    {
        *existing = placement;
    } else {
        config.placements.push(placement);
    }
    sync_toggles_from_placements(config);
}

/// Shows or hides a single native widget by [`WidgetKind`] while preserving its coordinates.
pub fn set_widget_visibility(
    config: &mut DesktopWidgetsConfig,
    kind: WidgetKind,
    visibility: WidgetVisibility,
) {
    ensure_all_widget_placements(config);
    if let Some(existing) = config.placements.iter_mut().find(|item| item.kind == kind) {
        existing.visibility = visibility;
    }
    sync_toggles_from_placements(config);
}

#[cfg(test)]
mod visualizer_tests {
    use super::*;

    #[test]
    fn visualizer_remains_idle_when_audio_is_stopped() {
        let config = DesktopWidgetsConfig::default();
        let state = evaluate_audio_visualizer_state(
            &config,
            DesktopWidgetsSuspendReason::Active,
            AudioPlaybackState::Stopped,
        );
        assert_eq!(state, AudioSpectrumState::Idle);
    }

    #[test]
    fn visualizer_suspends_to_idle_when_surgical_game_mode_is_active() {
        let config = DesktopWidgetsConfig::default();
        let widgets_state = evaluate_widgets_runtime_state(
            &config,
            GameModeState::Active,
            PerformanceProfile::Balanced,
            WidgetToggle::Disabled,
        );
        let state =
            evaluate_audio_visualizer_state(&config, widgets_state, AudioPlaybackState::Playing);
        assert_eq!(state, AudioSpectrumState::Idle);
    }

    #[test]
    fn visualizer_activates_when_enabled_active_and_playing() {
        let config = DesktopWidgetsConfig::default();
        let state = evaluate_audio_visualizer_state(
            &config,
            DesktopWidgetsSuspendReason::Active,
            AudioPlaybackState::Playing,
        );
        assert_eq!(state, AudioSpectrumState::Active);
    }

    #[test]
    fn preset_aether_classic_contains_all_ten_native_widgets() {
        let placements = build_widget_layout_preset(WidgetLayoutPreset::AetherClassic);
        assert_eq!(placements.len(), WidgetKind::ALL.len());
    }

    #[test]
    fn preset_minimal_focus_shows_only_clock_media_and_focus_timer() {
        let visible: Vec<WidgetKind> = build_widget_layout_preset(WidgetLayoutPreset::MinimalFocus)
            .into_iter()
            .filter(|p| p.visibility.is_visible())
            .map(|p| p.kind)
            .collect();
        assert_eq!(
            visible,
            vec![
                WidgetKind::MediaPlayer,
                WidgetKind::Clock,
                WidgetKind::FocusTimer,
            ]
        );
    }

    #[test]
    fn preset_system_monitor_shows_five_telemetry_and_productivity_widgets() {
        let visible: Vec<WidgetKind> =
            build_widget_layout_preset(WidgetLayoutPreset::SystemMonitor)
                .into_iter()
                .filter(|p| p.visibility.is_visible())
                .map(|p| p.kind)
                .collect();
        assert_eq!(
            visible,
            vec![
                WidgetKind::SystemHardware,
                WidgetKind::NetworkMonitor,
                WidgetKind::AudioVisualizer,
                WidgetKind::QuickNotes,
                WidgetKind::Calendar,
            ]
        );
    }

    #[test]
    fn preset_clean_canvas_shows_only_clock_widget() {
        let visible: Vec<WidgetKind> = build_widget_layout_preset(WidgetLayoutPreset::CleanCanvas)
            .into_iter()
            .filter(|p| p.visibility.is_visible())
            .map(|p| p.kind)
            .collect();
        assert_eq!(visible, vec![WidgetKind::Clock]);
    }
}
