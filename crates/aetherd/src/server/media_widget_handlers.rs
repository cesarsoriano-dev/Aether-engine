use std::path::Path;
use std::sync::Arc;

use aether_compositor::{CompositorBackend, SurgicalWindowRule};
use aether_core::validate_pet_asset_file;
use aether_protocol::{
    AnnotationOp, AudioPlaybackState, CropRect, CursorSize, CursorThemeSource,
    DesktopWidgetsConfig, EditModeState, IpcEvent, IpcEventPayload, MAX_SCREENSHOT_DELAY_SECS,
    MotionPreference, NotificationUrgency, PetAssetSource, ScreenshotCaptureMode,
    ScreenshotExportAction, SoundEffectsMode, SystemSoundEvent, ThemeId, WidgetKind,
    WidgetLayoutPreset, WidgetPlacement, ZenAmbientSound,
};
use tokio::sync::{Mutex, watch};

use crate::cursor_runtime::{apply_cursor_live, hydrate_session_cursor};
use crate::portals::reload_live_theme_apps;
use crate::screenshot_runtime::{
    CAPTURE_OVERLAY_HIDE_MS, ExportScreenshotRequest, ScreenshotExportOutcome,
    capture_active_screen_to_temp, copy_png_file_to_clipboard, crop_png_file_in_place,
    detect_active_window_crop, detect_screenshot_capabilities, export_annotated_screenshot,
    load_last_region, resolve_capture_settle_ms, save_last_region_if_meaningful,
};
use crate::state::{DaemonState, OpenScreenshotSessionParams};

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
    let (xdg, rev, theme_id, (sound_mode, notif_mode, game_mode)) = {
        let guard = ctx.state.lock().await;
        (
            guard.xdg_paths(),
            guard.state_revision(),
            guard.active_theme_id(),
            guard.sound_gating_state(),
        )
    };
    if ctx.live_reloads_enabled {
        ctx.controllers
            .lock()
            .await
            .sound
            .play_for_theme_if_allowed(&crate::sound_runtime::SoundPlayRequest {
                xdg: &xdg,
                event,
                theme_id: theme_id.as_str(),
                profile_config: aether_core::AcousticProfileConfig::default(),
                sound_mode,
                notification_mode: notif_mode,
                game_mode,
            });
    }
    Some(IpcEvent::new(rev, IpcEventPayload::Pong))
}

pub(super) async fn handle_set_zen_focus_ambient(
    ctx: &ServerContext,
    sound: ZenAmbientSound,
    volume_percent: u8,
) -> Option<IpcEvent> {
    let (xdg, rev, (sound_mode, notif_mode, game_mode)) = {
        let guard = ctx.state.lock().await;
        (
            guard.xdg_paths(),
            guard.state_revision(),
            guard.sound_gating_state(),
        )
    };
    let clamped_vol = volume_percent.min(100);
    let active = ctx.controllers.lock().await.sound.set_zen_ambient(
        &crate::sound_runtime::ZenAmbientRequest {
            xdg: &xdg,
            sound,
            volume_percent: clamped_vol,
            sound_mode,
            notification_mode: notif_mode,
            game_mode,
            live_playback: ctx.live_reloads_enabled,
        },
    );
    let payload = IpcEventPayload::ZenFocusAmbientChanged {
        sound: if active { sound } else { ZenAmbientSound::Off },
        active,
        volume_percent: clamped_vol,
    };
    let event = IpcEvent::new(rev, payload);
    {
        let mut guard = ctx.state.lock().await;
        guard.set_zen_focus_active(active);
        guard.broadcast(&event);
    }
    sync_audio_visualizer(ctx).await;
    None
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
        apply_cursor_live(&target.0, target.1, ctx.compositor.as_ref()).await;
    }
    map_mutation_error(result, rev, "set_cursor_size_failed")
}

pub(super) async fn handle_set_cursor_theme(
    ctx: &ServerContext,
    source: CursorThemeSource,
) -> Option<IpcEvent> {
    let (result, rev, theme_id, target, comp_name, display_backend) = {
        let mut guard = ctx.state.lock().await;
        let res = guard.set_cursor_theme(source);
        let rev = guard.state_revision();
        let theme_id = guard.active_theme_id();
        let target = guard.effective_cursor_target();
        let active = guard.active_state();
        (
            res,
            rev,
            theme_id,
            target,
            active.compositor,
            active.display_backend,
        )
    };
    if ctx.live_reloads_enabled && result.is_ok() {
        hydrate_session_cursor(
            theme_id,
            target.0,
            target.1,
            comp_name.as_deref(),
            display_backend.as_deref(),
            ctx.compositor.as_deref(),
        )
        .await;
        if matches!(comp_name.as_deref(), Some("sway" | "swayfx")) {
            let (out_dir, input, _) = ctx.state.lock().await.sway_sync_snapshot();
            let _ = aether_compositor::write_sway_theme_conf_atomic(&out_dir, &input);
        }
        if display_backend.as_deref() == Some("x11") {
            super::sync_x11_bridges(&ctx.state).await;
        }
    }
    map_mutation_error(result, rev, "set_cursor_theme_failed")
}

pub(super) async fn handle_set_audio_playback_state(
    ctx: &ServerContext,
    playback: AudioPlaybackState,
) -> Option<IpcEvent> {
    let (prev, gate_input, rev) = {
        let mut guard = ctx.state.lock().await;
        let prev = guard.audio_playback_state();
        let _ = guard.set_audio_playback_state(playback);
        (prev, guard.audio_gate_input(), guard.state_revision())
    };
    if let Some(reaction) = aether_core::reaction_for_audio_playback_transition(prev, playback) {
        let _ = ctx.pet_reactions.trigger(&ctx.state, reaction).await;
    }
    if ctx.live_reloads_enabled {
        ctx.controllers
            .lock()
            .await
            .audio_visualizer
            .sync_gate(gate_input, Arc::clone(&ctx.state))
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

fn cancel_pending_screenshot_countdown(ctx: &ServerContext) -> bool {
    let mut slot = ctx
        .screenshot_countdown_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(sender) = slot.take() {
        let _ = sender.send(true);
        return true;
    }
    false
}

pub(super) async fn handle_open_screenshot_bar(
    ctx: &ServerContext,
    mode: ScreenshotCaptureMode,
    delay_secs: u8,
) -> Option<IpcEvent> {
    if ctx.screenshot_capture_in_flight.is_active() {
        return None;
    }
    let was_counting = cancel_pending_screenshot_countdown(ctx);
    let mut guard = ctx.state.lock().await;
    if was_counting {
        guard.broadcast_ephemeral(IpcEventPayload::ScreenshotCountdownUpdated {
            remaining_secs: 0,
            mode,
        });
    }
    if guard.has_active_screenshot_session() {
        let _ = guard.cancel_screenshot_session(0);
    }
    guard.broadcast_ephemeral(IpcEventPayload::ScreenshotBarOpened {
        mode,
        delay_secs: delay_secs.min(MAX_SCREENSHOT_DELAY_SECS),
    });
    None
}

pub(super) async fn handle_close_screenshot_bar(ctx: &ServerContext) -> Option<IpcEvent> {
    let was_counting = cancel_pending_screenshot_countdown(ctx);
    let mut guard = ctx.state.lock().await;
    if was_counting {
        guard.broadcast_ephemeral(IpcEventPayload::ScreenshotCountdownUpdated {
            remaining_secs: 0,
            mode: ScreenshotCaptureMode::RegionEditor,
        });
    }
    guard.broadcast_ephemeral(IpcEventPayload::ScreenshotBarClosed);
    None
}

async fn capture_and_open_screenshot_session(
    ctx: &ServerContext,
    mode: ScreenshotCaptureMode,
) -> Option<IpcEvent> {
    let (session_id, rev, xdg) = {
        let mut guard = ctx.state.lock().await;
        (
            guard.allocate_screenshot_session_id(),
            guard.state_revision(),
            guard.xdg_paths(),
        )
    };
    match capture_active_screen_to_temp(session_id).await {
        Ok((temp_path, mut width, mut height)) => {
            let initial_crop = match mode {
                ScreenshotCaptureMode::ActiveWindow => {
                    if let Some(win_crop) = detect_active_window_crop(width, height).await
                        && let Ok((cw, ch)) = crop_png_file_in_place(&temp_path, win_crop).await
                    {
                        width = cw;
                        height = ch;
                    }
                    None
                }
                ScreenshotCaptureMode::LastRegion => load_last_region(&xdg, width, height),
                ScreenshotCaptureMode::RegionEditor | ScreenshotCaptureMode::FullScreenPreview => {
                    None
                }
            };
            let caps = detect_screenshot_capabilities();
            let path_str = temp_path.to_string_lossy().into_owned();
            let _ = ctx
                .state
                .lock()
                .await
                .open_screenshot_session(OpenScreenshotSessionParams {
                    session_id,
                    image_path: path_str,
                    image_width: width,
                    image_height: height,
                    mode,
                    initial_crop,
                    ocr_available: caps.ocr_available,
                    external_editor: caps.external_editor,
                });
            None
        }
        Err(err) => {
            let _ = ctx.state.lock().await.record_notification(
                "Aether",
                "Capture unavailable",
                "Install grim (or enable xdg-desktop-portal)",
                NotificationUrgency::Normal,
            );
            Some(error_event(
                rev,
                "screenshot_capture_failed",
                err.to_string(),
            ))
        }
    }
}

pub(super) async fn handle_start_screenshot_session(
    ctx: &ServerContext,
    mode: ScreenshotCaptureMode,
    delay_secs: u8,
) -> Option<IpcEvent> {
    if ctx.screenshot_capture_in_flight.is_active() {
        return None;
    }
    let _ = cancel_pending_screenshot_countdown(ctx);
    {
        let mut guard = ctx.state.lock().await;
        if guard.has_active_screenshot_session() {
            let _ = guard.cancel_screenshot_session(0);
        }
    }

    let capped_delay = delay_secs.min(MAX_SCREENSHOT_DELAY_SECS);
    if capped_delay == 0 {
        let _capture_guard = ctx.screenshot_capture_in_flight.try_acquire()?;
        ctx.state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::ScreenshotBarClosed);
        let settle_ms = resolve_capture_settle_ms(true, CAPTURE_OVERLAY_HIDE_MS);
        tokio::time::sleep(std::time::Duration::from_millis(settle_ms)).await;
        return capture_and_open_screenshot_session(ctx, mode).await;
    }

    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    {
        let mut slot = ctx
            .screenshot_countdown_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(cancel_tx);
    }

    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let mut remaining = capped_delay;
        while remaining > 0 {
            task_ctx.state.lock().await.broadcast_ephemeral(
                IpcEventPayload::ScreenshotCountdownUpdated {
                    remaining_secs: remaining,
                    mode,
                },
            );
            tokio::select! {
                changed = cancel_rx.changed() => {
                    if changed.is_err() || *cancel_rx.borrow() {
                        return;
                    }
                }
                () = tokio::time::sleep(std::time::Duration::from_secs(1)) => {}
            }
            remaining = remaining.saturating_sub(1);
        }

        {
            let mut slot = task_ctx
                .screenshot_countdown_cancel
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *slot = None;
        }
        let Some(_capture_guard) = task_ctx.screenshot_capture_in_flight.try_acquire() else {
            let mut guard = task_ctx.state.lock().await;
            guard.broadcast_ephemeral(IpcEventPayload::ScreenshotCountdownUpdated {
                remaining_secs: 0,
                mode,
            });
            guard.broadcast_ephemeral(IpcEventPayload::ScreenshotBarClosed);
            return;
        };
        {
            let mut guard = task_ctx.state.lock().await;
            guard.broadcast_ephemeral(IpcEventPayload::ScreenshotCountdownUpdated {
                remaining_secs: 0,
                mode,
            });
            guard.broadcast_ephemeral(IpcEventPayload::ScreenshotBarClosed);
        }
        let settle_ms = resolve_capture_settle_ms(true, CAPTURE_OVERLAY_HIDE_MS);
        tokio::time::sleep(std::time::Duration::from_millis(settle_ms)).await;
        if let Some(err_event) = capture_and_open_screenshot_session(&task_ctx, mode).await {
            let mut guard = task_ctx.state.lock().await;
            guard.broadcast(&err_event);
        }
    });
    None
}

pub(super) async fn handle_cancel_screenshot(
    ctx: &ServerContext,
    session_id: u64,
) -> Option<IpcEvent> {
    let was_counting = cancel_pending_screenshot_countdown(ctx);
    let mut guard = ctx.state.lock().await;
    if was_counting {
        guard.broadcast_ephemeral(IpcEventPayload::ScreenshotCountdownUpdated {
            remaining_secs: 0,
            mode: ScreenshotCaptureMode::RegionEditor,
        });
    }
    guard.broadcast_ephemeral(IpcEventPayload::ScreenshotBarClosed);
    let _ = guard.cancel_screenshot_session(session_id);
    None
}

pub(super) async fn handle_unpin_screenshot(ctx: &ServerContext, pin_id: u64) -> Option<IpcEvent> {
    let _ = ctx.state.lock().await.remove_pinned_screenshot(pin_id);
    None
}

pub(super) async fn handle_copy_pinned_screenshot(
    ctx: &ServerContext,
    pin_id: u64,
) -> Option<IpcEvent> {
    let path_opt = ctx.state.lock().await.pinned_screenshot_path(pin_id);
    let path = path_opt?;
    if copy_png_file_to_clipboard(&path).await {
        let _ = ctx.state.lock().await.record_notification(
            "Aether",
            "Screenshot ready",
            "Copied to clipboard",
            NotificationUrgency::Normal,
        );
    } else {
        let _ = ctx.state.lock().await.record_notification(
            "Aether",
            "Clipboard unavailable",
            "Install wl-copy to copy screenshots",
            NotificationUrgency::Normal,
        );
    }
    None
}

fn format_screenshot_notification(
    outcome: &ScreenshotExportOutcome,
) -> Option<(&'static str, &'static str, String)> {
    let msg = match outcome {
        ScreenshotExportOutcome::Saved(path) => (
            "Aether",
            "Screenshot ready",
            path.to_string_lossy().into_owned(),
        ),
        ScreenshotExportOutcome::SavedCopyFailed(path) => (
            "Aether",
            "Screenshot saved (copy skipped)",
            format!("Saved {} (install wl-copy for clipboard)", path.display()),
        ),
        ScreenshotExportOutcome::Copied => (
            "Aether",
            "Screenshot ready",
            "Copied to clipboard".to_owned(),
        ),
        ScreenshotExportOutcome::ClipboardUnavailable => (
            "Aether",
            "Clipboard unavailable",
            "Install wl-copy to copy screenshots".to_owned(),
        ),
        ScreenshotExportOutcome::OcrCopied {
            char_count,
            preview,
        } => (
            "Aether OCR",
            "Text copied to clipboard",
            format!("{char_count} chars: {preview}"),
        ),
        ScreenshotExportOutcome::OcrClipboardUnavailable { preview } => (
            "Aether OCR",
            "Text detected (copy skipped)",
            format!("Install wl-copy to copy text: {preview}"),
        ),
        ScreenshotExportOutcome::OcrUnavailable => (
            "Aether OCR",
            "OCR unavailable",
            "Install tesseract to enable local OCR".to_owned(),
        ),
        ScreenshotExportOutcome::OcrEmpty => (
            "Aether OCR",
            "No text detected",
            "Try selecting a sharper region with text".to_owned(),
        ),
        ScreenshotExportOutcome::EditorOpened { editor } => (
            "Aether",
            "External editor",
            format!("Opened capture in {editor}"),
        ),
        ScreenshotExportOutcome::EditorUnavailable => (
            "Aether",
            "External editor unavailable",
            "Install satty, swappy, or flameshot".to_owned(),
        ),
        ScreenshotExportOutcome::Pinned { .. } => return None,
    };
    Some(msg)
}

async fn notify_screenshot_outcome(ctx: &ServerContext, outcome: ScreenshotExportOutcome) {
    if let ScreenshotExportOutcome::Pinned {
        pin_path,
        width,
        height,
    } = outcome
    {
        let _ = ctx
            .state
            .lock()
            .await
            .register_pinned_screenshot(pin_path, width, height);
        return;
    }
    if let Some((app, summary, body)) = format_screenshot_notification(&outcome) {
        let _ = ctx.state.lock().await.record_notification(
            app,
            summary,
            &body,
            NotificationUrgency::Normal,
        );
    }
}

pub(super) async fn handle_commit_screenshot(
    ctx: &ServerContext,
    session_id: u64,
    crop: CropRect,
    annotations: Vec<AnnotationOp>,
    action: ScreenshotExportAction,
) -> Option<IpcEvent> {
    let (session_dims, temp_path_opt, rev, xdg, gating, ui_lang) = {
        let guard = ctx.state.lock().await;
        (
            guard.screenshot_session_dimensions(session_id),
            guard.screenshot_session_temp_path(session_id),
            guard.state_revision(),
            guard.xdg_paths(),
            guard.sound_gating_state(),
            guard.ui_language(),
        )
    };

    let Some(temp_path) = temp_path_opt else {
        return Some(error_event(
            rev,
            "screenshot_session_missing",
            "no active screenshot session found".to_owned(),
        ));
    };

    let export_result = export_annotated_screenshot(ExportScreenshotRequest {
        session_id,
        temp_path,
        crop,
        annotations,
        action,
        ui_lang,
    })
    .await;

    {
        let mut guard = ctx.state.lock().await;
        let _ = guard.cancel_screenshot_session(session_id);
    }

    match export_result {
        Ok(outcome) => {
            if let Some((img_w, img_h)) = session_dims {
                save_last_region_if_meaningful(&xdg, crop, img_w, img_h);
            }
            if ctx.live_reloads_enabled {
                ctx.controllers.lock().await.sound.play_if_allowed(
                    &xdg,
                    SystemSoundEvent::OverlayOpen,
                    gating.0,
                    gating.1,
                    gating.2,
                );
            }
            notify_screenshot_outcome(ctx, outcome).await;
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
    let gate_input = ctx.state.lock().await.audio_gate_input();
    ctx.controllers
        .lock()
        .await
        .audio_visualizer
        .sync_gate(gate_input, Arc::clone(&ctx.state))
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
                super::sync_compositor_theme(&ctx.state, ctx.compositor.as_ref()).await;
                let (cursor_theme, cursor_size, accent_hex) = {
                    let guard = ctx.state.lock().await;
                    let (ct, cs) = guard.effective_cursor_target();
                    (ct, cs, guard.accent_color_hex())
                };
                apply_cursor_live(&cursor_theme, cursor_size, ctx.compositor.as_ref()).await;
                let _ = reload_live_theme_apps(ctx.owner_uid);
                tokio::spawn(async move {
                    let _ = crate::rgb_runtime::dispatch_theme_rgb_sync(&accent_hex).await;
                });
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
