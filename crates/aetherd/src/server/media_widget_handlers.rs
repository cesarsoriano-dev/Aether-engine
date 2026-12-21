//! IPC handlers for themes, cursors, desktop widgets, audio visualizer, motion/sound, and screenshots.

use std::path::Path;
use std::sync::Arc;

use aether_compositor::{CompositorBackend, SurgicalWindowRule};
use aether_core::validate_pet_asset_file;
use aether_protocol::{
    AnnotationOp, AudioPlaybackState, CropRect, CursorSize, CursorThemeSource,
    DesktopWidgetsConfig, EditModeState, IpcEvent, IpcEventPayload, MotionPreference,
    NotificationUrgency, PetAssetSource, ScreenshotCaptureMode, ScreenshotExportAction,
    SoundEffectsMode, SystemSoundEvent, ThemeId, WidgetKind, WidgetLayoutPreset, WidgetPlacement,
};
use tokio::sync::Mutex;

use crate::cursor_runtime::apply_cursor_live;
use crate::portals::reload_live_theme_apps;
use crate::screenshot_runtime::{capture_active_screen_to_temp, export_annotated_screenshot};
use crate::state::DaemonState;

use super::transport::{spawn_oneshot_weather_fetch, spawn_thumbnail_warmup};
use super::{ServerContext, error_event, map_mutation_error};

pub(super) async fn handle_set_motion_preference(
    ctx: &ServerContext,
    preference: MotionPreference,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_motion_preference(preference),
        guard.state_revision(),
        "set_motion_preference_failed",
    )
}

pub(super) async fn handle_set_sound_effects_mode(
    ctx: &ServerContext,
    mode: SoundEffectsMode,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_sound_effects_mode(mode),
        guard.state_revision(),
        "set_sound_effects_mode_failed",
    )
}

pub(super) async fn handle_play_system_sound(
    ctx: &ServerContext,
    event: SystemSoundEvent,
) -> Option<IpcEvent> {
    let (xdg, rev, (sound_mode, notif_mode, game_mode)) = {
        let guard = ctx.state.lock().await;
        (
            guard.xdg_paths(),
            guard.state_revision(),
            guard.sound_gating_state(),
        )
    };
    if ctx.live_reloads_enabled {
        ctx.controllers
            .lock()
            .await
            .sound
            .play_if_allowed(&xdg, event, sound_mode, notif_mode, game_mode);
    }
    Some(IpcEvent::new(rev, IpcEventPayload::Pong))
}

pub(super) async fn handle_update_desktop_widgets_config(
    ctx: &ServerContext,
    config: DesktopWidgetsConfig,
) -> Option<IpcEvent> {
    let (reply, weather_req) = {
        let mut guard = ctx.state.lock().await;
        let res = map_mutation_error(
            guard.update_desktop_widgets_config(config),
            guard.state_revision(),
            "update_desktop_widgets_failed",
        );
        (res, guard.active_weather_request())
    };
    if ctx.live_reloads_enabled
        && let Some(loc) = weather_req
    {
        spawn_oneshot_weather_fetch(Arc::clone(&ctx.state), loc);
    }
    sync_audio_visualizer(ctx).await;
    reply
}

pub(super) async fn handle_set_cursor_size(
    ctx: &ServerContext,
    size: CursorSize,
) -> Option<IpcEvent> {
    let (result, rev, target) = {
        let mut guard = ctx.state.lock().await;
        let res = guard.set_cursor_size(size);
        let rev = guard.state_revision();
        let target = guard.effective_cursor_target();
        (res, rev, target)
    };
    if ctx.live_reloads_enabled && result.is_ok() {
        apply_cursor_live(&target.0, target.1).await;
    }
    map_mutation_error(result, rev, "set_cursor_size_failed")
}

pub(super) async fn handle_set_cursor_theme(
    ctx: &ServerContext,
    source: CursorThemeSource,
) -> Option<IpcEvent> {
    let (result, rev, target) = {
        let mut guard = ctx.state.lock().await;
        let res = guard.set_cursor_theme(source);
        let rev = guard.state_revision();
        let target = guard.effective_cursor_target();
        (res, rev, target)
    };
    if ctx.live_reloads_enabled && result.is_ok() {
        apply_cursor_live(&target.0, target.1).await;
    }
    map_mutation_error(result, rev, "set_cursor_theme_failed")
}

pub(super) async fn handle_set_audio_playback_state(
    ctx: &ServerContext,
    playback: AudioPlaybackState,
) -> Option<IpcEvent> {
    let (desired, rev) = {
        let mut guard = ctx.state.lock().await;
        let desired = guard.set_audio_playback_state(playback);
        (desired, guard.state_revision())
    };
    if ctx.live_reloads_enabled {
        ctx.controllers
            .lock()
            .await
            .audio_visualizer
            .sync_state(desired, Arc::clone(&ctx.state))
            .await;
    }
    Some(IpcEvent::new(rev, IpcEventPayload::Pong))
}

pub(super) async fn handle_set_widget_placement(
    ctx: &ServerContext,
    placement: WidgetPlacement,
) -> Option<IpcEvent> {
    let reply = {
        let mut guard = ctx.state.lock().await;
        map_mutation_error(
            guard.set_widget_placement(placement),
            guard.state_revision(),
            "set_widget_placement_failed",
        )
    };
    sync_audio_visualizer(ctx).await;
    reply
}

pub(super) async fn handle_add_desktop_widget(
    ctx: &ServerContext,
    kind: WidgetKind,
) -> Option<IpcEvent> {
    let (reply, weather_req) = {
        let mut guard = ctx.state.lock().await;
        let res = map_mutation_error(
            guard.add_desktop_widget(kind),
            guard.state_revision(),
            "add_desktop_widget_failed",
        );
        let wreq = if matches!(kind, WidgetKind::Weather) {
            guard.mark_weather_loading();
            guard.active_weather_request()
        } else {
            None
        };
        (res, wreq)
    };
    if ctx.live_reloads_enabled
        && let Some(loc) = weather_req
    {
        spawn_oneshot_weather_fetch(Arc::clone(&ctx.state), loc);
    }
    sync_audio_visualizer(ctx).await;
    reply
}

pub(super) async fn handle_remove_desktop_widget(
    ctx: &ServerContext,
    kind: WidgetKind,
) -> Option<IpcEvent> {
    let reply = {
        let mut guard = ctx.state.lock().await;
        map_mutation_error(
            guard.remove_desktop_widget(kind),
            guard.state_revision(),
            "remove_desktop_widget_failed",
        )
    };
    sync_audio_visualizer(ctx).await;
    reply
}

pub(super) async fn handle_apply_widget_layout_preset(
    ctx: &ServerContext,
    preset: WidgetLayoutPreset,
) -> Option<IpcEvent> {
    let reply = {
        let mut guard = ctx.state.lock().await;
        map_mutation_error(
            guard.apply_widget_layout_preset(preset),
            guard.state_revision(),
            "apply_widget_preset_failed",
        )
    };
    sync_audio_visualizer(ctx).await;
    reply
}

pub(super) async fn handle_set_widget_edit_mode(
    ctx: &ServerContext,
    state: EditModeState,
) -> Option<IpcEvent> {
    let _ = ctx.state.lock().await.set_widget_edit_mode(state);
    None
}

pub(super) async fn handle_start_screenshot_session(
    ctx: &ServerContext,
    mode: ScreenshotCaptureMode,
) -> Option<IpcEvent> {
    let (session_id, rev) = {
        let mut guard = ctx.state.lock().await;
        (
            guard.allocate_screenshot_session_id(),
            guard.state_revision(),
        )
    };
    match capture_active_screen_to_temp(session_id).await {
        Ok((temp_path, width, height)) => {
            let path_str = temp_path.to_string_lossy().into_owned();
            let _ = ctx
                .state
                .lock()
                .await
                .open_screenshot_session(session_id, path_str, width, height, mode);
            None
        }
        Err(err) => Some(error_event(
            rev,
            "screenshot_capture_failed",
            err.to_string(),
        )),
    }
}

pub(super) async fn handle_commit_screenshot(
    ctx: &ServerContext,
    session_id: u64,
    crop: CropRect,
    annotations: Vec<AnnotationOp>,
    action: ScreenshotExportAction,
) -> Option<IpcEvent> {
    let (temp_path_opt, rev, xdg, gating) = {
        let guard = ctx.state.lock().await;
        (
            guard.screenshot_session_temp_path(session_id),
            guard.state_revision(),
            guard.xdg_paths(),
            guard.sound_gating_state(),
        )
    };

    let Some(temp_path) = temp_path_opt else {
        return Some(error_event(
            rev,
            "screenshot_session_missing",
            "no active screenshot session found".to_owned(),
        ));
    };

    let export_result = export_annotated_screenshot(temp_path, crop, annotations, action).await;

    // Always close session and clean up temp PNG immediately.
    {
        let mut guard = ctx.state.lock().await;
        let _ = guard.cancel_screenshot_session(session_id);
    }

    match export_result {
        Ok(saved_path) => {
            if ctx.live_reloads_enabled {
                ctx.controllers.lock().await.sound.play_if_allowed(
                    &xdg,
                    SystemSoundEvent::OverlayOpen,
                    gating.0,
                    gating.1,
                    gating.2,
                );
            }
            let body = match saved_path {
                Some(path) => path.to_string_lossy().into_owned(),
                None => "Copied to clipboard".to_owned(),
            };
            let _ = ctx.state.lock().await.record_notification(
                "Aether",
                "Screenshot ready",
                &body,
                NotificationUrgency::Normal,
            );
            None
        }
        Err(err) => Some(error_event(
            rev,
            "screenshot_export_failed",
            err.to_string(),
        )),
    }
}

pub(super) async fn sync_audio_visualizer(ctx: &ServerContext) {
    if !ctx.live_reloads_enabled {
        return;
    }
    let desired = ctx.state.lock().await.desired_audio_visualizer_state();
    ctx.controllers
        .lock()
        .await
        .audio_visualizer
        .sync_state(desired, Arc::clone(&ctx.state))
        .await;
}

pub(super) async fn handle_set_desktop_pet_asset(
    ctx: &ServerContext,
    source: PetAssetSource,
) -> Option<IpcEvent> {
    if let PetAssetSource::CustomOverride(ref asset) = source {
        let candidate = Path::new(asset.as_str());
        if candidate.exists()
            && let Err(err) = validate_pet_asset_file(candidate)
        {
            let rev = ctx.state.lock().await.state_revision();
            return Some(error_event(rev, "invalid_pet_asset", err.to_string()));
        }
    }
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_desktop_pet_asset(source),
        guard.state_revision(),
        "set_desktop_pet_asset_failed",
    )
}

pub(super) async fn handle_apply_theme(ctx: &ServerContext, theme_id: ThemeId) -> Option<IpcEvent> {
    let (themes_root, xdg, rev, gating, apply_result) = {
        let mut guard = ctx.state.lock().await;
        let res = guard.apply_theme(theme_id.clone());
        (
            guard.themes_root(),
            guard.xdg_paths(),
            guard.state_revision(),
            guard.sound_gating_state(),
            res,
        )
    };
    match apply_result {
        Ok(_) => {
            spawn_thumbnail_warmup(Arc::clone(&ctx.state), themes_root, xdg.clone(), theme_id);
            if ctx.live_reloads_enabled {
                let (cursor_theme, cursor_size) = ctx.state.lock().await.effective_cursor_target();
                apply_cursor_live(&cursor_theme, cursor_size).await;
                let _ = reload_live_theme_apps(ctx.owner_uid);
                ctx.controllers.lock().await.sound.play_if_allowed(
                    &xdg,
                    SystemSoundEvent::ThemeChanged,
                    gating.0,
                    gating.1,
                    gating.2,
                );
            }
            None
        }
        Err(err) => Some(error_event(rev, "apply_theme_failed", err.to_string())),
    }
}

pub(super) async fn handle_set_window_border(
    state: &Arc<Mutex<DaemonState>>,
    compositor: Option<&Arc<dyn CompositorBackend>>,
    window_id: aether_protocol::WindowId,
    color: aether_protocol::HexColor,
) -> Option<IpcEvent> {
    let rev = state.lock().await.state_revision();
    if let Some(backend) = compositor {
        let rule = SurgicalWindowRule::for_window(window_id).with_border_color(color);
        if let Err(err) = backend.apply_surgical_rule(&rule).await {
            return Some(error_event(rev, "compositor_error", err.to_string()));
        }
    }
    Some(IpcEvent::new(rev, IpcEventPayload::Pong))
}
