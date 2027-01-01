use std::sync::Arc;

use aether_protocol::{
    BarMaterialMode, BarPosition, BarStyle, BarSurfaceMode, BarSurfaceSpec, CaffeineMode,
    CalendarEventDraft, DesktopAppId, DockVisibilityMode, IpcEvent, IpcEventPayload,
    KeyboardLayout, LauncherModularConfig, LauncherStyle, NightLightState, NotificationMode,
    PerformanceProfile, PointerAccelProfile, QuickNoteDraft, QuickNoteText, SurfaceGrainPreset,
    UiLanguage, WeatherLocation,
};
use tracing::warn;

use crate::error::DaemonError;
use crate::portals::reload_live_theme_apps;
use crate::settings_runtime::sync_power_profile;

use super::media_widget_handlers::sync_audio_visualizer;
use super::transport::spawn_oneshot_weather_fetch;
use super::{ServerContext, error_event, map_mutation_error};

pub(super) async fn handle_set_bar_style(ctx: &ServerContext, style: BarStyle) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_bar_style(style),
        guard.state_revision(),
        "set_bar_style_failed",
    )
}

pub(super) async fn handle_set_bar_position(
    ctx: &ServerContext,
    position: BarPosition,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_bar_position(position),
        guard.state_revision(),
        "set_bar_position_failed",
    )
}

pub(super) async fn handle_set_bar_material_mode(
    ctx: &ServerContext,
    mode: BarMaterialMode,
) -> Option<IpcEvent> {
    let reply = {
        let mut guard = ctx.state.lock().await;
        map_mutation_error(
            guard.set_bar_material_mode(mode),
            guard.state_revision(),
            "set_bar_material_mode_failed",
        )
    };
    super::sync_compositor_theme(&ctx.state, ctx.compositor.as_ref()).await;
    reply
}

pub(super) async fn handle_set_surface_grain(
    ctx: &ServerContext,
    preset: Option<SurfaceGrainPreset>,
    opacity_milli: Option<u16>,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_surface_grain(preset, opacity_milli),
        guard.state_revision(),
        "set_surface_grain_failed",
    )
}

pub(super) async fn handle_set_bar_surface_config(
    ctx: &ServerContext,
    mode: BarSurfaceMode,
    custom: Option<BarSurfaceSpec>,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_bar_surface_config(mode, custom),
        guard.state_revision(),
        "set_bar_surface_config_failed",
    )
}

pub(super) async fn handle_add_quick_note(
    ctx: &ServerContext,
    text: QuickNoteText,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.add_quick_note(text),
        guard.state_revision(),
        "add_quick_note_failed",
    )
}

pub(super) async fn handle_save_quick_note(
    ctx: &ServerContext,
    id: Option<u64>,
    draft: QuickNoteDraft,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.save_quick_note(id, draft),
        guard.state_revision(),
        "save_quick_note_failed",
    )
}

pub(super) async fn handle_toggle_quick_note(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.toggle_quick_note(id),
        guard.state_revision(),
        "toggle_quick_note_failed",
    )
}

pub(super) async fn handle_toggle_pin_quick_note(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.toggle_pin_quick_note(id),
        guard.state_revision(),
        "toggle_pin_quick_note_failed",
    )
}

pub(super) async fn handle_remove_quick_note(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.remove_quick_note(id),
        guard.state_revision(),
        "remove_quick_note_failed",
    )
}

pub(super) async fn handle_save_calendar_event(
    ctx: &ServerContext,
    id: Option<u64>,
    draft: CalendarEventDraft,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.save_calendar_event(id, draft),
        guard.state_revision(),
        "save_calendar_event_failed",
    )
}

pub(super) async fn handle_toggle_calendar_event(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.toggle_calendar_event(id),
        guard.state_revision(),
        "toggle_calendar_event_failed",
    )
}

pub(super) async fn handle_remove_calendar_event(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.remove_calendar_event(id),
        guard.state_revision(),
        "remove_calendar_event_failed",
    )
}

pub(super) async fn handle_refresh_local_calendars(ctx: &ServerContext) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    let _ = guard.refresh_local_calendars();
    None
}

pub(super) async fn handle_get_system_details(ctx: &ServerContext) -> Option<IpcEvent> {
    let (rev, rx_kib_s, tx_kib_s) = {
        let guard = ctx.state.lock().await;
        (
            guard.state_revision(),
            guard.latest_metrics_rx_kib_s(),
            guard.latest_metrics_tx_kib_s(),
        )
    };
    let (top_processes, network) = tokio::join!(
        crate::details::collect_top_processes(),
        crate::details::collect_network_details(rx_kib_s, tx_kib_s),
    );
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::SystemDetails {
            top_processes,
            network,
        },
    ))
}

pub(super) async fn handle_get_advanced_telemetry(ctx: &ServerContext) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let snapshot = crate::details::collect_advanced_telemetry().await;
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::AdvancedTelemetryReady { snapshot },
    ))
}

pub(super) async fn handle_terminate_process(ctx: &ServerContext, pid: u32) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let (ok, error) = match crate::details::send_safe_sigterm(pid, ctx.owner_uid).await {
        Ok(()) => (true, None),
        Err(msg) => (false, Some(msg)),
    };
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::ProcessSignalResult { pid, ok, error },
    ))
}

fn current_power_control_payload() -> aether_protocol::PowerControlStatePayload {
    let probed = aether_core::probe_power_control_state_in(
        std::path::Path::new(aether_core::DEFAULT_POWER_SUPPLY_ROOT),
        std::path::Path::new(aether_core::DEFAULT_PLATFORM_PROFILE_PATH),
    );
    aether_protocol::PowerControlStatePayload {
        available: probed.available,
        writable: probed.writable,
        battery_name: probed.battery_name,
        current_percent: probed.current_percent,
        threshold_percent: probed.threshold_percent,
        tdp_profile: probed.tdp_profile.as_str().to_owned(),
        platform_profile_available: probed.platform_profile_available,
        platform_profile_writable: probed.platform_profile_writable,
    }
}

pub(super) async fn handle_get_power_control_state(ctx: &ServerContext) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let state = current_power_control_payload();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::PowerControlStateUpdated {
            state,
            ok: true,
            error: None,
        },
    ))
}

pub(super) async fn handle_set_battery_charge_threshold(
    ctx: &ServerContext,
    percent: u8,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let (ok, error) = match aether_core::write_battery_threshold_in(
        std::path::Path::new(aether_core::DEFAULT_POWER_SUPPLY_ROOT),
        percent,
    ) {
        Ok(_) => (true, None),
        Err(err) => (false, Some(err.to_string())),
    };
    let state = current_power_control_payload();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::PowerControlStateUpdated { state, ok, error },
    ))
}

pub(super) async fn handle_set_tdp_profile(
    ctx: &ServerContext,
    profile_raw: String,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let (ok, error) = match aether_core::TdpProfile::parse_label(&profile_raw) {
        Some(profile) => match aether_core::apply_tdp_profile_in(
            std::path::Path::new(aether_core::DEFAULT_PLATFORM_PROFILE_PATH),
            std::path::Path::new(aether_core::DEFAULT_ACPI_PLATFORM_ROOT),
            profile,
        ) {
            Ok(_) => (true, None),
            Err(err) => (false, Some(err.to_string())),
        },
        None => (false, Some(format!("unknown TDP profile: {profile_raw}"))),
    };
    let state = current_power_control_payload();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::PowerControlStateUpdated { state, ok, error },
    ))
}

pub(super) async fn handle_trigger_osd(
    ctx: &ServerContext,
    kind: aether_protocol::OsdKind,
    value: u8,
    muted: bool,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    let event = IpcEvent::new(
        guard.state_revision(),
        IpcEventPayload::OsdTriggered {
            kind,
            value: value.min(100),
            muted,
        },
    );
    guard.broadcast(&event);
    Some(event)
}

pub(super) async fn handle_set_weather_location(
    ctx: &ServerContext,
    location: Option<WeatherLocation>,
) -> Option<IpcEvent> {
    let (rev, result, target) = {
        let mut guard = ctx.state.lock().await;
        let res = guard.set_weather_location(location);
        (guard.state_revision(), res, guard.active_weather_request())
    };
    if ctx.live_reloads_enabled
        && result.is_ok()
        && let Some(loc) = target
    {
        spawn_oneshot_weather_fetch(Arc::clone(&ctx.state), loc);
    }
    map_mutation_error(result, rev, "set_weather_location_failed")
}

pub(super) async fn handle_refresh_weather(ctx: &ServerContext) -> Option<IpcEvent> {
    let (rev, target) = {
        let mut guard = ctx.state.lock().await;
        let req = guard.active_weather_request();
        if req.is_some() {
            guard.mark_weather_loading();
        }
        (guard.state_revision(), req)
    };
    if ctx.live_reloads_enabled
        && let Some(loc) = target
    {
        spawn_oneshot_weather_fetch(Arc::clone(&ctx.state), loc);
    }
    Some(IpcEvent::new(rev, IpcEventPayload::Pong))
}

pub(super) async fn handle_sync_app_integrations(ctx: &ServerContext) -> Option<IpcEvent> {
    let result = {
        let mut guard = ctx.state.lock().await;
        let rev = guard.state_revision();
        (rev, guard.sync_apps())
    };
    if ctx.live_reloads_enabled && result.1.is_ok() {
        let _ = reload_live_theme_apps(ctx.owner_uid);
    }
    map_mutation_error(result.1, result.0, "sync_app_integrations_failed")
}

pub(super) async fn handle_sync_app_integration_target(
    ctx: &ServerContext,
    target: aether_protocol::AppIntegrationTarget,
) -> Option<IpcEvent> {
    let result = {
        let mut guard = ctx.state.lock().await;
        let rev = guard.state_revision();
        (rev, guard.sync_app_target(target))
    };
    if ctx.live_reloads_enabled && result.1.is_ok() {
        let _ = reload_live_theme_apps(ctx.owner_uid);
    }
    map_mutation_error(result.1, result.0, "sync_app_target_failed")
}

pub(super) async fn handle_rollback_app_integration_target(
    ctx: &ServerContext,
    target: aether_protocol::AppIntegrationTarget,
) -> Option<IpcEvent> {
    let result = {
        let mut guard = ctx.state.lock().await;
        let rev = guard.state_revision();
        (rev, guard.rollback_app_target(target))
    };
    map_mutation_error(result.1, result.0, "rollback_app_target_failed")
}

pub(super) async fn handle_set_keyboard_layout(
    ctx: &ServerContext,
    layout: KeyboardLayout,
) -> Option<IpcEvent> {
    if let Some(backend) = ctx.compositor.as_ref()
        && let Err(err) = backend.set_keyboard_layout(&layout).await
    {
        warn!(error = %err, layout = layout.as_str(), "compositor keyboard layout dispatch failed");
    }
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_keyboard_layout(layout),
        guard.state_revision(),
        "set_keyboard_layout_failed",
    )
}

pub(super) async fn handle_set_night_light(
    ctx: &ServerContext,
    target: NightLightState,
) -> Option<IpcEvent> {
    let apply_result = ctx.controllers.lock().await.night_light.apply(target);
    if let Err(err) = apply_result {
        let rev = ctx.state.lock().await.state_revision();
        let code = match err {
            DaemonError::NightLightUnavailable => "night_light_unavailable",
            _ => "set_night_light_failed",
        };
        return Some(error_event(rev, code, err.to_string()));
    }
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_night_light(target),
        guard.state_revision(),
        "set_night_light_failed",
    )
}

pub(super) async fn handle_set_performance_profile(
    ctx: &ServerContext,
    profile: PerformanceProfile,
) -> Option<IpcEvent> {
    sync_power_profile(profile).await;
    let reply = {
        let mut guard = ctx.state.lock().await;
        map_mutation_error(
            guard.set_performance_profile(profile),
            guard.state_revision(),
            "set_performance_profile_failed",
        )
    };
    let _ = ctx
        .pet_reactions
        .set_eco_sleep(
            &ctx.state,
            matches!(profile, PerformanceProfile::PowerSaver),
        )
        .await;
    sync_audio_visualizer(ctx).await;
    reply
}

pub(super) async fn handle_set_pointer_accel(
    ctx: &ServerContext,
    profile: PointerAccelProfile,
) -> Option<IpcEvent> {
    if let Some(backend) = ctx.compositor.as_ref()
        && let Err(err) = backend.set_pointer_accel(profile).await
    {
        warn!(error = %err, profile = profile.as_compositor_token(), "compositor pointer accel dispatch failed");
    }
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_pointer_accel(profile),
        guard.state_revision(),
        "set_pointer_accel_failed",
    )
}

pub(super) async fn handle_set_notification_mode(
    ctx: &ServerContext,
    mode: NotificationMode,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_notification_mode(mode),
        guard.state_revision(),
        "set_notification_mode_failed",
    )
}

pub(super) async fn handle_set_caffeine_mode(
    ctx: &ServerContext,
    mode: CaffeineMode,
) -> Option<IpcEvent> {
    ctx.controllers.lock().await.caffeine.apply(mode).await;
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_caffeine_mode(mode),
        guard.state_revision(),
        "set_caffeine_mode_failed",
    )
}

const MAX_WORKSPACE_ID: u32 = 99;

pub(super) async fn handle_switch_workspace(ctx: &ServerContext, id: u32) -> Option<IpcEvent> {
    if id == 0 || id > MAX_WORKSPACE_ID {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "invalid_workspace",
            format!("workspace id must be within 1..={MAX_WORKSPACE_ID}"),
        ));
    }
    if let Some(backend) = ctx.compositor.as_ref()
        && let Err(err) = backend.switch_workspace(id).await
    {
        warn!(error = %err, workspace = id, "compositor switch_workspace failed");
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(rev, "switch_workspace_failed", err.to_string()));
    }
    let _ = ctx.state.lock().await.record_workspace_switch(id);
    None
}

pub(super) async fn handle_niri_action(
    ctx: &ServerContext,
    action: aether_protocol::NiriAction,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "unsupported_capability",
            "niri_action requires an active Niri compositor".to_owned(),
        ));
    };
    if let Err(err) = backend.dispatch_niri_action(action).await {
        let code = match err {
            aether_compositor::CompositorError::UnsupportedCapability { .. } => {
                "unsupported_capability"
            }
            _ => "niri_action_failed",
        };
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(rev, code, err.to_string()));
    }
    None
}

pub(super) async fn handle_sway_action(
    ctx: &ServerContext,
    action: aether_protocol::SwayAction,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "unsupported_capability",
            "sway_action requires an active Sway compositor".to_owned(),
        ));
    };
    if let Err(err) = backend.dispatch_sway_action(action).await {
        let code = match err {
            aether_compositor::CompositorError::UnsupportedCapability { .. } => {
                "unsupported_capability"
            }
            _ => "sway_action_failed",
        };
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(rev, code, err.to_string()));
    }
    None
}

pub(super) async fn handle_labwc_action(
    ctx: &ServerContext,
    action: aether_protocol::LabwcWindowAction,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "unsupported_capability",
            "labwc_action requires an active LabWC compositor".to_owned(),
        ));
    };
    if let Err(err) = backend.dispatch_labwc_action(action).await {
        let code = match err {
            aether_compositor::CompositorError::UnsupportedCapability { .. } => {
                "unsupported_capability"
            }
            _ => "labwc_action_failed",
        };
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(rev, code, err.to_string()));
    }
    None
}

pub(super) async fn handle_mango_action(
    ctx: &ServerContext,
    action: aether_protocol::MangoAction,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "unsupported_capability",
            "mango_action requires an active MangoWC compositor".to_owned(),
        ));
    };
    if let Err(err) = backend.dispatch_mango_action(action).await {
        let code = match err {
            aether_compositor::CompositorError::UnsupportedCapability { .. } => {
                "unsupported_capability"
            }
            _ => "mango_action_failed",
        };
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(rev, code, err.to_string()));
    }
    None
}

pub(super) async fn handle_river_action(
    ctx: &ServerContext,
    action: aether_protocol::RiverTagAction,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "unsupported_capability",
            "river_action requires an active River compositor".to_owned(),
        ));
    };
    if let Err(err) = backend.dispatch_river_action(action).await {
        let code = match err {
            aether_compositor::CompositorError::UnsupportedCapability { .. } => {
                "unsupported_capability"
            }
            _ => "river_action_failed",
        };
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(rev, code, err.to_string()));
    }
    None
}

pub(super) async fn handle_get_sway_scratchpad_list(ctx: &ServerContext) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "unsupported_capability",
            "sway_scratchpad_list requires an active Sway compositor".to_owned(),
        ));
    };
    match backend.query_sway_scratchpad_list().await {
        Ok(entries) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(IpcEvent::new(
                rev,
                IpcEventPayload::SwayScratchpadList { entries },
            ))
        }
        Err(err) => {
            let code = match err {
                aether_compositor::CompositorError::UnsupportedCapability { .. } => {
                    "unsupported_capability"
                }
                _ => "sway_scratchpad_query_failed",
            };
            let rev = ctx.state.lock().await.state_revision();
            Some(error_event(rev, code, err.to_string()))
        }
    }
}

pub(super) async fn handle_toggle_special_workspace(
    ctx: &ServerContext,
    name: Option<String>,
) -> Option<IpcEvent> {
    let raw = name.as_deref().unwrap_or("magic");
    let slug = match aether_protocol::ipc::validate_special_workspace_name(raw) {
        Ok(valid) => valid,
        Err(err) => {
            let rev = ctx.state.lock().await.state_revision();
            return Some(error_event(
                rev,
                "invalid_special_workspace",
                err.to_string(),
            ));
        }
    };
    if let Some(backend) = ctx.compositor.as_ref()
        && let Err(err) = backend.toggle_special_workspace(&slug).await
    {
        warn!(error = %err, special = %slug, "compositor toggle_special_workspace failed");
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "toggle_special_workspace_failed",
            err.to_string(),
        ));
    }
    None
}

pub(super) async fn handle_move_window_to_workspace(
    ctx: &ServerContext,
    id: u32,
) -> Option<IpcEvent> {
    if id == 0 || id > MAX_WORKSPACE_ID {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "invalid_workspace",
            format!("workspace id must be within 1..={MAX_WORKSPACE_ID}"),
        ));
    }
    if let Some(backend) = ctx.compositor.as_ref()
        && let Err(err) = backend.move_window_to_workspace(id).await
    {
        warn!(error = %err, workspace = id, "compositor move_window_to_workspace failed");
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "move_window_to_workspace_failed",
            err.to_string(),
        ));
    }
    let _ = ctx.state.lock().await.record_workspace_move(id);
    None
}

pub(super) async fn handle_set_ui_language(
    ctx: &ServerContext,
    language: UiLanguage,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_ui_language(language),
        guard.state_revision(),
        "set_ui_language_failed",
    )
}

pub(super) async fn handle_toggle_favorite_app(
    ctx: &ServerContext,
    app_id: DesktopAppId,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.toggle_favorite_app(app_id),
        guard.state_revision(),
        "toggle_favorite_app_failed",
    )
}

pub(super) async fn handle_set_pinned_dock_apps(
    ctx: &ServerContext,
    apps: Vec<DesktopAppId>,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_pinned_dock_apps(apps),
        guard.state_revision(),
        "set_pinned_dock_apps_failed",
    )
}

pub(super) async fn handle_set_dock_mode(
    ctx: &ServerContext,
    mode: DockVisibilityMode,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_dock_mode(mode),
        guard.state_revision(),
        "set_dock_mode_failed",
    )
}

pub(super) async fn handle_get_launcher_config(ctx: &ServerContext) -> Option<IpcEvent> {
    Some(ctx.state.lock().await.launcher_config_event())
}

pub(super) async fn handle_set_launcher_style(
    ctx: &ServerContext,
    style: LauncherStyle,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_launcher_style(style),
        guard.state_revision(),
        "set_launcher_style_failed",
    )
}

pub(super) async fn handle_set_launcher_preview_style(
    ctx: &ServerContext,
    style: Option<LauncherStyle>,
) -> Option<IpcEvent> {
    let _ = ctx.state.lock().await.set_launcher_preview_style(style);
    None
}

pub(super) async fn handle_set_launcher_modular_config(
    ctx: &ServerContext,
    config: LauncherModularConfig,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_launcher_modular_config(config),
        guard.state_revision(),
        "set_launcher_modular_config_failed",
    )
}

pub(super) async fn handle_reset_launcher_modular_config(ctx: &ServerContext) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.reset_launcher_modular_config(),
        guard.state_revision(),
        "reset_launcher_modular_config_failed",
    )
}

pub(super) async fn handle_record_launcher_app_launch(
    ctx: &ServerContext,
    desktop_id: DesktopAppId,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.record_launcher_app_launch(desktop_id),
        guard.state_revision(),
        "record_launcher_app_launch_failed",
    )
}
