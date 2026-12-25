use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{
    OklchColor, RgbColor, TemplateContext, XdgPaths, classify_wallpaper_extension,
    classify_wallpaper_file, derive_palette_with_overrides, discover_installed_themes,
    discover_theme_wallpapers, render_all_templates, resolve_effective_pet_asset,
    resolve_effective_widget_appearance, write_rendered_templates,
};
use aether_protocol::{
    AccentMode, ActiveState, AuthFailureTelemetry, BarMaterial, BarMaterialIntensity,
    BarMaterialMode, BarPosition, BarStyle, BarSurfaceEffect, BarSurfaceMode,
    BarSurfaceResolveContext, BarSurfaceSpec, CaffeineMode, ClockQuote, CursorSize,
    CursorThemeSource, DesktopWidgetsConfig, DesktopWidgetsSuspendReason, DockVisibilityMode,
    EditModeState, GameModeState, GeometryConfig, HexColor, IPC_PROTOCOL_VERSION, KeyboardLayout,
    MonitorName, MotionPreference, NightLightState, NotificationMode, OverlayVisibility,
    PaletteHarmony, PerformanceProfile, PointerAccelProfile, RenderingStyle, SafeRelativePath,
    SettingsHubState, SoundEffectsMode, ThemeId, ThemeManifest, ThemeMode, UiLanguage,
    VisualizerStyle, WallpaperState, WallpaperTransition, WeatherFetchState, WidgetGaugeStyle,
    WidgetGlowLevel, WidgetSurfaceStyle, default_pinned_dock_apps, is_retro_pixel_art_theme_id,
    resolve_effective_bar_material, resolve_effective_bar_surface, resolve_runtime_bar_material,
};

use super::bar_surface_runtime::{discover_custom_bar_shaders_in, resolve_custom_bar_effects_dir};

use crate::cursor_runtime::{
    discover_installed_cursor_themes, resolve_effective_cursor_theme, sync_theme_bundled_cursor,
    sync_theme_cursor_aliases,
};
use crate::error::DaemonError;

use super::{DEFAULT_ACCENT_HEX, DEFAULT_THEME_ID, FALLBACK_MONITOR_NAME};

pub(super) fn refresh_theme_metadata(themes_root: &Path, xdg: &XdgPaths, active: &mut ActiveState) {
    let resolved_root = resolve_theme_root(&active.active_theme, themes_root);
    let effective_themes_base = resolved_root
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(themes_root);

    if let Ok(variants) =
        discover_theme_wallpapers(effective_themes_base, &active.active_theme, xdg)
    {
        active.available_wallpapers = variants;
    }
    if let Ok(themes) = discover_installed_themes(effective_themes_base, xdg) {
        active.available_themes = themes;
    }

    let manifest = read_active_theme_manifest(effective_themes_base, &active.active_theme);
    active.rendering_style = manifest.as_ref().map_or_else(
        || {
            if is_retro_pixel_art_theme_id(active.active_theme.as_str()) {
                RenderingStyle::PixelArt
            } else {
                RenderingStyle::Standard
            }
        },
        ThemeManifest::effective_rendering_style,
    );
    if let Some(ref parsed) = manifest {
        active.geometry = parsed.geometry.clone();
        active.mode = parsed.mode;
        if let Some(overrides) = parsed.palette_overrides.as_ref()
            && let Some(accent) = overrides
                .accents
                .as_ref()
                .and_then(|list| list.first())
                .or(overrides.primary.as_ref())
                .or(overrides.seed.as_ref())
        {
            active.accent_color = accent.clone();
        }
        if !active.wallpapers.is_empty() {
            sync_monitor_wallpapers_to_theme_default(
                effective_themes_base,
                &active.active_theme,
                parsed,
                &mut active.wallpapers,
            );
        }
    }
    sync_active_palette_tokens(manifest.as_ref(), active);
    let manifest_pet = manifest
        .as_ref()
        .and_then(|parsed| parsed.default_pet.as_ref());
    let manifest_widgets = manifest.as_ref().and_then(|parsed| parsed.widgets.as_ref());
    active.resolved_pet_asset = resolve_effective_pet_asset(
        &active.desktop_widgets.pet_widget.asset_source,
        effective_themes_base,
        &active.active_theme,
        manifest_pet,
    );
    active.resolved_fetch_asset = manifest
        .as_ref()
        .and_then(|parsed| parsed.fetch.as_ref())
        .and_then(|fetch| {
            resolve_theme_asset_abs(
                effective_themes_base,
                &active.active_theme,
                fetch.asset.as_str(),
            )
        })
        .or_else(|| active.resolved_pet_asset.clone());
    let appearance = resolve_effective_widget_appearance(&active.desktop_widgets, manifest_widgets);
    active.resolved_widget_style = appearance.surface_style;
    active.resolved_gauge_style = appearance.gauge_style;
    active.resolved_clock_quote = appearance.clock_quote;
    active.resolved_glow_level = appearance.glow_level;
    active.resolved_visualizer_style = appearance.visualizer_style;

    active.wallpaper_transition_shader = manifest
        .as_ref()
        .and_then(|parsed| {
            parsed
                .effects
                .wallpaper_transition
                .as_ref()
                .map(SafeRelativePath::as_str)
        })
        .and_then(|rel| {
            let root = resolved_root.as_deref()?;
            let candidate = root.join(rel);
            if candidate.is_file() {
                Some(
                    fs::canonicalize(&candidate)
                        .unwrap_or(candidate)
                        .to_string_lossy()
                        .into_owned(),
                )
            } else {
                None
            }
        });

    refresh_cursor_metadata(effective_themes_base, active);
    let _ = sync_resolved_bar_material(manifest.as_ref(), active);
}

pub(super) fn sync_resolved_bar_material(
    manifest: Option<&ThemeManifest>,
    active: &mut ActiveState,
) -> bool {
    let explicit = manifest.and_then(|parsed| parsed.bar_material);
    let intensity = manifest
        .and_then(|parsed| parsed.bar_material_intensity)
        .unwrap_or_default();
    let theme_material = resolve_effective_bar_material(
        active.active_theme.as_str(),
        explicit,
        active.rendering_style,
    );
    let resolved = resolve_runtime_bar_material(
        theme_material,
        active.bar_material_mode,
        active.eco_mode,
        active.game_mode,
    );
    let changed =
        active.resolved_bar_material != resolved || active.bar_material_intensity != intensity;
    active.resolved_bar_material = resolved;
    active.bar_material_intensity = intensity;
    changed
}

pub(super) fn recompute_resolved_bar_material(
    themes_root: &Path,
    active: &mut ActiveState,
) -> bool {
    let resolved_root = resolve_theme_root(&active.active_theme, themes_root);
    let effective_base = resolved_root
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(themes_root);
    let manifest = read_active_theme_manifest(effective_base, &active.active_theme);
    sync_resolved_bar_material(manifest.as_ref(), active)
}

pub(super) fn recompute_resolved_bar_surface(
    themes_root: &Path,
    config_home: &Path,
    active: &mut ActiveState,
) -> bool {
    let resolved_root = resolve_theme_root(&active.active_theme, themes_root);
    let effective_base = resolved_root
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(themes_root);
    let manifest = read_active_theme_manifest(effective_base, &active.active_theme);

    let fx_dir = resolve_custom_bar_effects_dir(config_home);
    let discovered = discover_custom_bar_shaders_in(&fx_dir);
    let available_ids: Vec<_> = discovered.iter().map(|(id, _)| id.clone()).collect();

    let resolved = resolve_effective_bar_surface(&BarSurfaceResolveContext {
        theme_id: active.active_theme.as_str(),
        manifest_spec: manifest.as_ref().and_then(|m| m.bar_surface.as_ref()),
        legacy_material: manifest.as_ref().and_then(|m| m.bar_material),
        rendering_style: active.rendering_style,
        user_mode: active.bar_surface_mode,
        user_custom_spec: &active.custom_bar_surface,
        available_custom_shaders: &available_ids,
        eco_mode: active.eco_mode,
        game_mode: active.game_mode,
    });

    let resolved_custom_path = if resolved.effect == BarSurfaceEffect::CustomShader {
        resolved.custom_shader_id.as_ref().and_then(|target_id| {
            discovered
                .iter()
                .find(|(id, _)| id == target_id)
                .map(|(_, path)| path.to_string_lossy().into_owned())
        })
    } else {
        None
    };

    let legacy_material = resolved.effect.to_legacy_material();
    let legacy_intensity =
        BarMaterialIntensity::new(resolved.intensity.percent()).unwrap_or_default();
    let legacy_mode = if active.bar_surface_mode == BarSurfaceMode::Clean {
        BarMaterialMode::Clean
    } else {
        BarMaterialMode::Theme
    };

    let changed = active.resolved_bar_surface != resolved
        || active.resolved_custom_bar_shader_path != resolved_custom_path
        || active.available_custom_bar_shaders != available_ids
        || active.resolved_bar_material != legacy_material
        || active.bar_material_intensity != legacy_intensity
        || active.bar_material_mode != legacy_mode;

    active.resolved_bar_surface = resolved;
    active.resolved_custom_bar_shader_path = resolved_custom_path;
    active.available_custom_bar_shaders = available_ids;
    active.resolved_bar_material = legacy_material;
    active.bar_material_intensity = legacy_intensity;
    active.bar_material_mode = legacy_mode;
    changed
}

pub(super) fn refresh_cursor_metadata(themes_root: &Path, active: &mut ActiveState) {
    let resolved_root = resolve_theme_root(&active.active_theme, themes_root);
    let effective_base = resolved_root
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(themes_root);
    let manifest = read_active_theme_manifest(effective_base, &active.active_theme);
    let manifest_cursor = manifest
        .as_ref()
        .and_then(|parsed| parsed.default_cursor.as_ref());
    let tinted = sync_theme_bundled_cursor(
        resolved_root.as_deref(),
        &active.active_theme,
        active.accent_color.as_str(),
    );
    let _ = sync_theme_cursor_aliases(effective_base);
    let mut installed = discover_installed_cursor_themes();
    if let Some(ref tinted_name) = tinted
        && !installed.iter().any(|item| item == tinted_name)
    {
        installed.push(tinted_name.clone());
        installed.sort();
    }
    let keep_previous = matches!(active.cursor_theme_source, CursorThemeSource::ThemeDefault)
        && tinted.is_none()
        && manifest_cursor.is_none()
        && !active.resolved_cursor_theme.is_empty();
    if !keep_previous {
        active.resolved_cursor_theme = resolve_effective_cursor_theme(
            &active.cursor_theme_source,
            manifest_cursor,
            tinted.as_deref(),
            &installed,
        );
    }
    active.available_cursor_themes = installed;
}

#[must_use]
pub fn resolve_theme_root(theme_id: &ThemeId, configured_themes_dir: &Path) -> Option<PathBuf> {
    let mut candidates = vec![configured_themes_dir.join(theme_id.as_str())];
    if let Ok(xdg_cfg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg_cfg.is_empty()
    {
        candidates.push(
            PathBuf::from(xdg_cfg)
                .join("aether")
                .join("themes")
                .join(theme_id.as_str()),
        );
    }
    if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME")
        && !xdg_data.is_empty()
    {
        candidates.push(
            PathBuf::from(xdg_data)
                .join("aether")
                .join("themes")
                .join(theme_id.as_str()),
        );
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.is_empty()
    {
        let home_path = PathBuf::from(home);
        candidates.push(
            home_path
                .join(".config")
                .join("aether")
                .join("themes")
                .join(theme_id.as_str()),
        );
        candidates.push(
            home_path
                .join(".local")
                .join("share")
                .join("aether")
                .join("themes")
                .join(theme_id.as_str()),
        );
    }

    for candidate in candidates {
        if candidate.is_dir() {
            return Some(fs::canonicalize(&candidate).unwrap_or(candidate));
        }
    }
    None
}

pub(super) fn resolve_theme_asset_abs(
    configured_themes_dir: &Path,
    theme_id: &ThemeId,
    relative_path: &str,
) -> Option<String> {
    let theme_root = resolve_theme_root(theme_id, configured_themes_dir)?;
    let candidate = theme_root.join(relative_path);
    if candidate.is_file() {
        let canonical = fs::canonicalize(&candidate).unwrap_or(candidate);
        return Some(canonical.to_string_lossy().into_owned());
    }
    None
}

pub(super) fn read_active_theme_manifest(
    themes_root: &Path,
    theme_id: &ThemeId,
) -> Option<ThemeManifest> {
    let manifest_path = themes_root.join(theme_id.as_str()).join("manifest.json");
    let raw = fs::read_to_string(&manifest_path).ok()?;
    ThemeManifest::from_json_str(&raw).ok()
}

pub(super) fn sync_monitor_wallpapers_to_theme_default(
    themes_root: &Path,
    theme_id: &ThemeId,
    manifest: &ThemeManifest,
    wallpapers: &mut BTreeMap<MonitorName, WallpaperState>,
) {
    let default_kind = classify_wallpaper_extension(manifest.default_wallpaper.as_str());
    let has_valid_current = !wallpapers.is_empty()
        && wallpapers.values().all(|wp| {
            themes_root
                .join(theme_id.as_str())
                .join(wp.path.as_str())
                .exists()
        });
    if has_valid_current {
        for wp in wallpapers.values_mut() {
            wp.resolved_path = resolve_theme_asset_abs(themes_root, theme_id, wp.path.as_str());
            wp.kind = wp.resolved_path.as_deref().map(Path::new).map_or_else(
                || classify_wallpaper_extension(wp.path.as_str()),
                classify_wallpaper_file,
            );
        }
        return;
    }
    let resolved_default =
        resolve_theme_asset_abs(themes_root, theme_id, manifest.default_wallpaper.as_str());
    let resolved_kind = resolved_default
        .as_deref()
        .map(Path::new)
        .map_or(default_kind, classify_wallpaper_file);
    if wallpapers.is_empty() {
        if let Ok(mon) = MonitorName::new(FALLBACK_MONITOR_NAME) {
            wallpapers.insert(
                mon,
                WallpaperState {
                    path: manifest.default_wallpaper.clone(),
                    resolved_path: resolved_default,
                    kind: resolved_kind,
                    blake3_hash: None,
                    paused: false,
                },
            );
        }
    } else {
        for wp in wallpapers.values_mut() {
            wp.path = manifest.default_wallpaper.clone();
            wp.resolved_path = resolved_default.clone();
            wp.kind = resolved_kind;
            wp.blake3_hash = None;
        }
    }
}

pub(super) fn load_persisted_state(xdg: &XdgPaths) -> Option<ActiveState> {
    let raw = fs::read_to_string(xdg.active_state_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

const fn default_geometry() -> GeometryConfig {
    GeometryConfig {
        rounding: 16,
        border_size: 2,
        gaps_in: 6,
        gaps_out: 12,
    }
}

pub(super) fn default_active_state() -> Result<ActiveState, DaemonError> {
    Ok(ActiveState {
        protocol_version: IPC_PROTOCOL_VERSION,
        state_revision: 0,
        active_theme: ThemeId::new(DEFAULT_THEME_ID)?,
        mode: ThemeMode::Dark,
        rendering_style: RenderingStyle::Standard,
        accent_color: HexColor::new(DEFAULT_ACCENT_HEX)?,
        secondary_color: None,
        tertiary_color: None,
        palette_harmony: PaletteHarmony::Analogous,
        accents: Vec::new(),
        accent_slots: Vec::new(),
        accent_text_slots: Vec::new(),
        accent_mode: AccentMode::Mono,
        geometry: default_geometry(),
        wallpapers: BTreeMap::new(),
        available_wallpapers: Vec::new(),
        available_themes: Vec::new(),
        eco_mode: false,
        serial_ports: Vec::new(),
        keyboard_layout: KeyboardLayout::default(),
        night_light: NightLightState::Disabled,
        performance_profile: PerformanceProfile::Balanced,
        pointer_accel: PointerAccelProfile::Adaptive,
        notification_mode: NotificationMode::Normal,
        caffeine_mode: CaffeineMode::Inactive,
        settings_hub: SettingsHubState::Hidden,
        active_workspace: 1,
        occupied_workspaces: vec![1],
        active_window_class: None,
        ui_language: UiLanguage::EsLatam,
        launcher: OverlayVisibility::Hidden,
        command_palette: OverlayVisibility::Hidden,
        clipboard: OverlayVisibility::Hidden,
        files_overlay: OverlayVisibility::Hidden,
        wallpaper_picker: OverlayVisibility::Hidden,
        session_overlay: OverlayVisibility::Hidden,
        screenshot_session: None,
        widget_gallery: OverlayVisibility::Hidden,
        widget_edit_mode: EditModeState::Inactive,
        favorite_apps: Vec::new(),
        pinned_dock_apps: default_pinned_dock_apps(),
        dock_mode: DockVisibilityMode::IntelliHide,
        motion_preference: MotionPreference::Full,
        effective_motion_ms: MotionPreference::FULL_DURATION_MS,
        sound_effects_mode: SoundEffectsMode::Enabled,
        game_mode: GameModeState::Inactive,
        app_integrations: Vec::new(),
        desktop_widgets: DesktopWidgetsConfig::default(),
        desktop_widgets_state: DesktopWidgetsSuspendReason::Active,
        resolved_pet_asset: None,
        resolved_fetch_asset: None,
        resolved_widget_style: WidgetSurfaceStyle::LuminousGlass,
        resolved_gauge_style: WidgetGaugeStyle::RadialArc,
        resolved_clock_quote: ClockQuote::default(),
        resolved_glow_level: WidgetGlowLevel::Subtle,
        resolved_visualizer_style: VisualizerStyle::LiquidWave,
        cursor_size: CursorSize::default(),
        cursor_theme_source: CursorThemeSource::ThemeDefault,
        resolved_cursor_theme: String::from("default"),
        available_cursor_themes: Vec::new(),
        wallpaper_transition_shader: None,
        wallpaper_transition: WallpaperTransition::Auto,
        bar_style: BarStyle::FloatingIslands,
        bar_position: BarPosition::Top,
        bar_material_mode: BarMaterialMode::Theme,
        resolved_bar_material: BarMaterial::GlassClean,
        bar_material_intensity: BarMaterialIntensity::default(),
        bar_surface_mode: BarSurfaceMode::Theme,
        custom_bar_surface: BarSurfaceSpec::default(),
        resolved_bar_surface: BarSurfaceSpec::default(),
        resolved_custom_bar_shader_path: None,
        available_custom_bar_shaders: Vec::new(),
        quick_notes: Vec::new(),
        calendar_events: Vec::new(),
        weather: None,
        weather_state: WeatherFetchState::Loading,
        notifications: Vec::new(),
        unread_notifications: 0,
        auth_failures: AuthFailureTelemetry::default(),
        welcome_overlay: OverlayVisibility::Hidden,
        onboarding_completed: false,
        welcome_version: 0,
        welcome_launch_mode: aether_protocol::WelcomeLaunchMode::Hidden,
        welcome_profile_preset: aether_protocol::WelcomeProfilePreset::Daily,
        preferred_file_manager: aether_protocol::PreferredFileManager::AetherFiles,
        preferred_terminal: aether_protocol::PreferredTerminal::Auto,
        dev_hud_repo_path: None,
        gaming_profiles: Vec::new(),
        game_session: aether_protocol::ActiveGameSession::default(),
        monitor_profiles: Vec::new(),
        presentation_mode: aether_protocol::PresentationMode::Extend,
        active_monitor_profile_key: None,
        streamer_mode: false,
        streamer_privacy: aether_protocol::StreamerPrivacyConfig::default(),
        store_overlay: OverlayVisibility::Hidden,
        asset_quality: aether_protocol::AssetQualityProfile::Ultra,
        glass: aether_protocol::GlassRuntimeState::default(),
        regional_format: aether_protocol::RegionalFormatSettings::default(),
    })
}

pub(super) fn render_and_write_theme_templates(
    themes_root: &Path,
    xdg: &XdgPaths,
    active: &ActiveState,
) -> Result<(), DaemonError> {
    let resolved_root = resolve_theme_root(&active.active_theme, themes_root);
    let effective_base = resolved_root
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(themes_root);
    let manifest = read_active_theme_manifest(effective_base, &active.active_theme);
    let overrides = manifest
        .as_ref()
        .and_then(|parsed| parsed.palette_overrides.as_ref());
    let seed = hex_to_oklch(&active.accent_color).unwrap_or(OklchColor::new(0.58, 0.13, 150.0));
    let palette = derive_palette_with_overrides(seed, active.mode, overrides)?;
    let ctx = TemplateContext::from_palette(&active.active_theme, active.mode, &palette)
        .with_fetch_asset(active.resolved_fetch_asset.as_deref());
    let rendered = render_all_templates(&ctx)?;
    write_rendered_templates(xdg, &rendered)?;
    Ok(())
}

fn sync_active_palette_tokens(manifest: Option<&ThemeManifest>, active: &mut ActiveState) {
    let palette_overrides = manifest.and_then(|parsed| parsed.palette_overrides.as_ref());
    active.palette_harmony = palette_overrides.map_or(PaletteHarmony::Analogous, |ov| ov.harmony);
    let seed = hex_to_oklch(&active.accent_color).unwrap_or(OklchColor::new(0.58, 0.13, 150.0));
    if let Ok(derived) = derive_palette_with_overrides(seed, active.mode, palette_overrides) {
        active.secondary_color = Some(derived.material.secondary);
        active.tertiary_color = Some(derived.material.tertiary);
        active.accents = derived.material.accents;
        active.accent_slots = derived.material.accent_slots;
        active.accent_text_slots = derived.material.accent_text_slots;
        active.accent_mode = derived.material.accent_mode;
    }
}

fn hex_to_oklch(color: &HexColor) -> Option<OklchColor> {
    let digits = color.as_str().trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
    let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
    let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
    Some(RgbColor::new(r, g, b).to_oklch())
}
