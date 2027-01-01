use std::sync::Arc;

use aether_protocol::{IpcCommand, IpcEvent, IpcEventPayload};
use zeroize::Zeroizing;

use crate::settings_runtime::dispatch_monitor_command;

use super::account_handlers::{
    handle_change_user_password, handle_clear_user_avatar, handle_get_account_profile_security,
    handle_get_terminal_fetch_hook_status, handle_set_terminal_fetch_hook, handle_set_user_avatar,
    handle_update_user_profile, handle_verify_current_password,
};
use super::audio_handlers::{
    handle_get_audio_mixer_state, handle_move_stream_to_sink, handle_set_audio_device_mute,
    handle_set_audio_device_volume, handle_set_audio_mixer_watch, handle_set_default_audio_device,
    handle_set_default_audio_volume, handle_set_rnnoise_enabled, handle_set_stream_mute,
    handle_set_stream_volume, handle_step_default_audio_volume, handle_toggle_default_audio_mute,
};
use super::clipboard_handlers::{
    handle_copy_clipboard_pin, handle_get_clipboard_pins, handle_pin_clipboard_entry,
    handle_pin_clipboard_text, handle_run_clipboard_image_ocr,
    handle_schedule_clipboard_secret_expiry, handle_unpin_clipboard_item,
};
use super::dev_hud_handlers::{
    handle_get_dev_hud_snapshot, handle_get_local_dev_ports, handle_set_dev_hud_watch,
};
use super::files_handlers::{
    ListFilesDirParams, handle_create_files_dir, handle_delete_trash_entry, handle_empty_trash,
    handle_files_create_file, handle_files_trash_batch, handle_list_files_dir, handle_list_trash,
    handle_open_file_entry, handle_open_files_window, handle_rename_file_entry,
    handle_request_quicklook, handle_restore_trash_entry, handle_set_files_watch,
    handle_toggle_files, handle_trash_file_entry,
};
use super::files_ops_handlers::{
    handle_files_batch_operate, handle_files_clipboard_paste, handle_files_clipboard_set,
    handle_files_copy_path_to_clipboard, handle_files_copy_paths, handle_files_delete_permanent,
    handle_files_duplicate, handle_files_open_with_app, handle_files_open_with_list,
};
use super::files_p2_handlers::{
    handle_files_archive_capabilities, handle_files_create_archive, handle_files_enqueue_transfer,
    handle_files_extract_archive, handle_files_get_properties, handle_files_get_user_dirs,
    handle_files_job_cancel, handle_files_job_pause, handle_files_job_resolve_conflict,
    handle_files_job_resume, handle_files_jobs_dismiss, handle_files_list_mounts,
    handle_files_mount_device, handle_files_redo, handle_files_set_permissions, handle_files_undo,
    handle_files_unmount_device,
};
use super::lockscreen_handlers::{
    handle_dismiss_auth_failure_telemetry, handle_get_lockscreen_snapshot, handle_lock_session,
    handle_lockscreen_ready, handle_record_lock_auth_failure, handle_record_lock_auth_success,
};
use super::media_widget_handlers::{
    handle_add_desktop_widget, handle_apply_theme, handle_apply_widget_layout_preset,
    handle_cancel_screenshot, handle_close_screenshot_bar, handle_commit_screenshot,
    handle_copy_pinned_screenshot, handle_open_screenshot_bar, handle_play_system_sound,
    handle_remove_desktop_widget, handle_set_audio_playback_state, handle_set_cursor_size,
    handle_set_cursor_theme, handle_set_desktop_pet_asset, handle_set_motion_preference,
    handle_set_sound_effects_mode, handle_set_widget_edit_mode, handle_set_widget_placement,
    handle_set_window_border, handle_set_zen_focus_ambient, handle_start_screenshot_session,
    handle_unpin_screenshot, handle_update_desktop_widgets_config, sync_audio_visualizer,
};
use super::net_bt_handlers::{
    handle_bluetooth_device_action, handle_bluetooth_scan, handle_cancel_network_scan,
    handle_get_bluetooth_state, handle_get_network_state, handle_get_peripheral_batteries,
    handle_get_wifi_qr, handle_open_external_manager, handle_set_tailscale_active,
    handle_toggle_bluetooth_power, handle_toggle_vpn, handle_toggle_vpn_profile,
    handle_toggle_wifi_power, handle_wifi_connect, handle_wifi_disconnect,
};
use super::notification_handlers::{
    handle_get_notification_rules, handle_remove_notification_rule,
    handle_set_notification_rule_enabled, handle_set_notification_snooze,
    handle_upsert_notification_rule, is_snooze_active, load_rules,
};
use super::session_logout::{handle_logout_session, handle_system_power_action};
use super::shell_handlers::{
    handle_add_quick_note, handle_get_advanced_telemetry, handle_get_launcher_config,
    handle_get_power_control_state, handle_get_sway_scratchpad_list, handle_get_system_details,
    handle_labwc_action, handle_mango_action, handle_move_window_to_workspace, handle_niri_action,
    handle_record_launcher_app_launch, handle_refresh_local_calendars, handle_refresh_weather,
    handle_remove_calendar_event, handle_remove_quick_note, handle_reset_launcher_modular_config,
    handle_river_action, handle_rollback_app_integration_target, handle_save_calendar_event,
    handle_save_quick_note, handle_set_bar_material_mode, handle_set_bar_position,
    handle_set_bar_style, handle_set_bar_surface_config, handle_set_battery_charge_threshold,
    handle_set_caffeine_mode, handle_set_dock_mode, handle_set_keyboard_layout,
    handle_set_launcher_modular_config, handle_set_launcher_preview_style,
    handle_set_launcher_style, handle_set_night_light, handle_set_notification_mode,
    handle_set_performance_profile, handle_set_pinned_dock_apps, handle_set_pointer_accel,
    handle_set_surface_grain, handle_set_tdp_profile, handle_set_ui_language,
    handle_set_weather_location, handle_sway_action, handle_switch_workspace,
    handle_sync_app_integration_target, handle_sync_app_integrations, handle_terminate_process,
    handle_toggle_calendar_event, handle_toggle_favorite_app, handle_toggle_pin_quick_note,
    handle_toggle_quick_note, handle_toggle_special_workspace, handle_trigger_osd,
};
use super::transport::{spawn_speculative_next_wallpaper_preload, spawn_thumbnail_warmup};
use super::{ServerContext, broadcast_ephemeral_event, map_mutation_error};

pub(super) async fn dispatch_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::Ping => {
            let rev = ctx.state.lock().await.state_revision();
            Some(IpcEvent::new(rev, IpcEventPayload::Pong))
        }
        IpcCommand::GetState => Some(ctx.state.lock().await.snapshot_event()),
        IpcCommand::GetSystemMetrics => Some(ctx.state.lock().await.sample_metrics_event()),
        IpcCommand::ApplyTheme { theme_id } => handle_apply_theme(ctx, theme_id).await,
        IpcCommand::SetWallpaper { monitor, path } => {
            let apply_x11_path = path.clone();
            let (reply, candidate, is_x11, bg_hex) = {
                let mut guard = ctx.state.lock().await;
                let mon_ref = monitor.clone();
                let res = guard.set_wallpaper(monitor, path, None);
                let next_candidate = if res.is_ok() {
                    guard.next_preload_candidate_for_monitor(Some(&mon_ref))
                } else {
                    None
                };
                let active = guard.active_state();
                let x11 = active.display_backend.as_deref() == Some("x11");
                let bg = active.accent_color.as_str().to_owned();
                (
                    map_mutation_error(res, guard.state_revision(), "set_wallpaper_failed"),
                    next_candidate,
                    x11,
                    bg,
                )
            };
            if ctx.live_reloads_enabled && is_x11 {
                crate::x11_wallpaper::apply_static_x11_wallpaper_from_env(
                    Some(std::path::Path::new(apply_x11_path.as_str())),
                    &bg_hex,
                )
                .await;
            }
            spawn_speculative_next_wallpaper_preload(&ctx.preload_cancel, candidate);
            reply
        }
        IpcCommand::NextWallpaper { monitor } => {
            let (reply, candidate) = {
                let mut guard = ctx.state.lock().await;
                let mon_ref = monitor.clone();
                let res = guard.next_wallpaper(monitor);
                let next_candidate = if res.is_ok() {
                    guard.next_preload_candidate_for_monitor(mon_ref.as_ref())
                } else {
                    None
                };
                (
                    map_mutation_error(res, guard.state_revision(), "next_wallpaper_failed"),
                    next_candidate,
                )
            };
            spawn_speculative_next_wallpaper_preload(&ctx.preload_cancel, candidate);
            reply
        }
        IpcCommand::SetWallpaperTransition { transition } => {
            let mut guard = ctx.state.lock().await;
            map_mutation_error(
                guard.set_wallpaper_transition(transition),
                guard.state_revision(),
                "set_wallpaper_transition_failed",
            )
        }
        IpcCommand::SetEcoMode { enabled } => {
            let reply = {
                let mut guard = ctx.state.lock().await;
                map_mutation_error(
                    guard.set_eco_mode(enabled),
                    guard.state_revision(),
                    "set_eco_mode_failed",
                )
            };
            let _ = ctx.pet_reactions.set_eco_sleep(&ctx.state, enabled).await;
            sync_audio_visualizer(ctx).await;
            super::sync_compositor_theme(&ctx.state, ctx.compositor.as_ref()).await;
            reply
        }
        IpcCommand::SetWindowBorder { window_id, color } => {
            handle_set_window_border(&ctx.state, ctx.compositor.as_ref(), window_id, color).await
        }
        IpcCommand::RegisterWidget(widget) => {
            broadcast_ephemeral_event(&ctx.state, IpcEventPayload::WidgetUpdated(widget)).await
        }
        IpcCommand::RemoveWidget { id } => {
            broadcast_ephemeral_event(&ctx.state, IpcEventPayload::WidgetRemoved { id }).await
        }
        IpcCommand::ReportBuild(status) => {
            super::pet_handlers::handle_build_status_pet_reaction(ctx, &status).await;
            broadcast_ephemeral_event(&ctx.state, IpcEventPayload::BuildUpdated(status)).await
        }
        other => dispatch_settings_and_shell_command(other, ctx).await,
    }
}

async fn dispatch_settings_and_shell_command(
    command: IpcCommand,
    ctx: &ServerContext,
) -> Option<IpcEvent> {
    match command {
        IpcCommand::ToggleSettingsHub => {
            let _ = ctx.state.lock().await.toggle_settings_hub();
            None
        }
        IpcCommand::ToggleLauncher => {
            let _ = ctx.state.lock().await.toggle_launcher();
            None
        }
        IpcCommand::GetLauncherConfig => handle_get_launcher_config(ctx).await,
        IpcCommand::SetLauncherStyle { style } => handle_set_launcher_style(ctx, style).await,
        IpcCommand::SetLauncherPreviewStyle { style } => {
            handle_set_launcher_preview_style(ctx, style).await
        }
        IpcCommand::SetLauncherModularConfig { config } => {
            handle_set_launcher_modular_config(ctx, config).await
        }
        IpcCommand::ResetLauncherModularConfig => handle_reset_launcher_modular_config(ctx).await,
        IpcCommand::RecordLauncherAppLaunch { desktop_id } => {
            handle_record_launcher_app_launch(ctx, desktop_id).await
        }
        IpcCommand::ToggleClipboard => {
            let _ = ctx.state.lock().await.toggle_clipboard();
            None
        }
        IpcCommand::ToggleWallpaperPicker => {
            let (visible, themes_root, xdg, active_theme) = {
                let mut guard = ctx.state.lock().await;
                let _ = guard.toggle_wallpaper_picker();
                (
                    guard.wallpaper_picker_state() == aether_protocol::OverlayVisibility::Visible,
                    guard.themes_root(),
                    guard.xdg_paths(),
                    guard.active_theme_id(),
                )
            };
            if visible {
                spawn_thumbnail_warmup(Arc::clone(&ctx.state), themes_root, xdg, active_theme);
            }
            None
        }
        IpcCommand::SetKeyboardLayout { layout } => handle_set_keyboard_layout(ctx, layout).await,
        IpcCommand::SetNightLight { state } => handle_set_night_light(ctx, state).await,
        IpcCommand::SetPerformanceProfile { profile } => {
            handle_set_performance_profile(ctx, profile).await
        }
        IpcCommand::SetPointerAccel { profile } => handle_set_pointer_accel(ctx, profile).await,
        IpcCommand::SetNotificationMode { mode } => handle_set_notification_mode(ctx, mode).await,
        IpcCommand::SetCaffeineMode { mode } => handle_set_caffeine_mode(ctx, mode).await,
        IpcCommand::SetUiLanguage { language } => handle_set_ui_language(ctx, language).await,
        other => dispatch_compositor_command(other, ctx).await,
    }
}

async fn dispatch_compositor_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::SwitchWorkspace { id } => handle_switch_workspace(ctx, id).await,
        IpcCommand::MoveWindowToWorkspace { id } => handle_move_window_to_workspace(ctx, id).await,
        IpcCommand::ToggleSpecialWorkspace { name } => {
            handle_toggle_special_workspace(ctx, name).await
        }
        IpcCommand::NiriAction { action } => handle_niri_action(ctx, action).await,
        IpcCommand::SwayAction { action } => handle_sway_action(ctx, action).await,
        IpcCommand::GetSwayScratchpadList => handle_get_sway_scratchpad_list(ctx).await,
        IpcCommand::LabwcAction { action } => handle_labwc_action(ctx, action).await,
        IpcCommand::RiverAction { action } => handle_river_action(ctx, action).await,
        IpcCommand::MangoAction { action } => handle_mango_action(ctx, action).await,
        other => dispatch_shell_and_widgets_command(other, ctx).await,
    }
}

async fn dispatch_shell_and_widgets_command(
    command: IpcCommand,
    ctx: &ServerContext,
) -> Option<IpcEvent> {
    match command {
        IpcCommand::ToggleFavoriteApp { app_id } => handle_toggle_favorite_app(ctx, app_id).await,
        IpcCommand::SetPinnedDockApps { apps } => handle_set_pinned_dock_apps(ctx, apps).await,
        IpcCommand::SetDockMode { mode } => handle_set_dock_mode(ctx, mode).await,
        IpcCommand::SetMotionPreference { preference } => {
            handle_set_motion_preference(ctx, preference).await
        }
        IpcCommand::SetSoundEffectsMode { mode } => handle_set_sound_effects_mode(ctx, mode).await,
        IpcCommand::PlaySystemSound { event } => handle_play_system_sound(ctx, event).await,
        IpcCommand::SetZenFocusAmbient {
            sound,
            volume_percent,
        } => handle_set_zen_focus_ambient(ctx, sound, volume_percent).await,
        IpcCommand::SyncAppIntegrations => handle_sync_app_integrations(ctx).await,
        IpcCommand::SyncAppIntegrationTarget { target } => {
            handle_sync_app_integration_target(ctx, target).await
        }
        IpcCommand::RollbackAppIntegrationTarget { target } => {
            handle_rollback_app_integration_target(ctx, target).await
        }
        IpcCommand::GetAppIntegrationStatus => {
            Some(ctx.state.lock().await.app_integration_status_event())
        }
        IpcCommand::UpdateDesktopWidgetsConfig { config } => {
            handle_update_desktop_widgets_config(ctx, *config).await
        }
        IpcCommand::SetDesktopPetAsset { source } => {
            handle_set_desktop_pet_asset(ctx, source).await
        }
        IpcCommand::LockSession => handle_lock_session(ctx).await,
        IpcCommand::LogoutSession => handle_logout_session(ctx).await,
        IpcCommand::SystemPowerAction { action } => handle_system_power_action(ctx, action).await,
        IpcCommand::LockscreenReady => handle_lockscreen_ready(ctx).await,
        IpcCommand::GetLockscreenSnapshot => handle_get_lockscreen_snapshot(ctx).await,
        IpcCommand::RecordLockAuthFailure => handle_record_lock_auth_failure(ctx).await,
        IpcCommand::RecordLockAuthSuccess => handle_record_lock_auth_success(ctx).await,
        IpcCommand::DismissAuthFailureTelemetry => handle_dismiss_auth_failure_telemetry(ctx).await,
        other => dispatch_bar_notes_weather_command(other, ctx).await,
    }
}

async fn dispatch_bar_notes_weather_command(
    command: IpcCommand,
    ctx: &ServerContext,
) -> Option<IpcEvent> {
    match command {
        IpcCommand::SetBarStyle { style } => handle_set_bar_style(ctx, style).await,
        IpcCommand::SetBarPosition { position } => handle_set_bar_position(ctx, position).await,
        IpcCommand::SetBarMaterialMode { mode } => handle_set_bar_material_mode(ctx, mode).await,
        IpcCommand::SetBarSurfaceConfig { mode, custom } => {
            handle_set_bar_surface_config(ctx, mode, custom.map(|boxed| *boxed)).await
        }
        IpcCommand::SetSurfaceGrain {
            preset,
            opacity_milli,
        } => handle_set_surface_grain(ctx, preset, opacity_milli).await,
        IpcCommand::AddQuickNote { text } => handle_add_quick_note(ctx, text).await,
        IpcCommand::SaveQuickNote { id, draft } => handle_save_quick_note(ctx, id, draft).await,
        IpcCommand::ToggleQuickNote { id } => handle_toggle_quick_note(ctx, id).await,
        IpcCommand::TogglePinQuickNote { id } => handle_toggle_pin_quick_note(ctx, id).await,
        IpcCommand::RemoveQuickNote { id } => handle_remove_quick_note(ctx, id).await,
        IpcCommand::SaveCalendarEvent { id, draft } => {
            handle_save_calendar_event(ctx, id, draft).await
        }
        IpcCommand::ToggleCalendarEvent { id } => handle_toggle_calendar_event(ctx, id).await,
        IpcCommand::RemoveCalendarEvent { id } => handle_remove_calendar_event(ctx, id).await,
        IpcCommand::RefreshLocalCalendars => handle_refresh_local_calendars(ctx).await,
        IpcCommand::TriggerOsd { kind, value, muted } => {
            handle_trigger_osd(ctx, kind, value, muted).await
        }
        IpcCommand::SetWeatherLocation { location } => {
            handle_set_weather_location(ctx, location).await
        }
        IpcCommand::RefreshWeather => handle_refresh_weather(ctx).await,
        IpcCommand::RecordNotification {
            app_name,
            summary,
            body,
            urgency,
        } => {
            let rules = load_rules(&ctx.notification_rules_path);
            let snooze = is_snooze_active(ctx);
            let _ = ctx.state.lock().await.record_notification_with_rules(
                &app_name, &summary, &body, urgency, snooze, &rules,
            );
            None
        }
        IpcCommand::DismissNotificationHistoryItem { id } => {
            let _ = ctx.state.lock().await.dismiss_notification_history_item(id);
            None
        }
        IpcCommand::ClearNotificationHistory => {
            let _ = ctx.state.lock().await.clear_notification_history();
            None
        }
        IpcCommand::MarkNotificationsRead => {
            let _ = ctx.state.lock().await.mark_notifications_read();
            None
        }
        other => dispatch_telemetry_power_command(other, ctx).await,
    }
}

async fn dispatch_telemetry_power_command(
    command: IpcCommand,
    ctx: &ServerContext,
) -> Option<IpcEvent> {
    match command {
        IpcCommand::GetSystemDetails => handle_get_system_details(ctx).await,
        IpcCommand::GetAdvancedTelemetry => handle_get_advanced_telemetry(ctx).await,
        IpcCommand::TerminateProcess { pid } => handle_terminate_process(ctx, pid).await,
        IpcCommand::GetPowerControlState => handle_get_power_control_state(ctx).await,
        IpcCommand::SetBatteryChargeThreshold { percent } => {
            handle_set_battery_charge_threshold(ctx, percent).await
        }
        IpcCommand::SetTdpProfile { profile } => handle_set_tdp_profile(ctx, profile).await,
        IpcCommand::GetRecorderStatus => {
            super::recorder_handlers::handle_get_recorder_status(ctx).await
        }
        IpcCommand::StartRecording {
            target,
            geometry,
            max_duration_secs,
            export_live_wallpaper,
        } => {
            super::recorder_handlers::handle_start_recording(
                ctx,
                target,
                geometry,
                max_duration_secs,
                export_live_wallpaper,
            )
            .await
        }
        IpcCommand::StopRecording => super::recorder_handlers::handle_stop_recording(ctx).await,
        IpcCommand::GetPetReactionState => {
            super::pet_handlers::handle_get_pet_reaction_state(ctx).await
        }
        IpcCommand::TriggerPetReaction { reaction } => {
            super::pet_handlers::handle_trigger_pet_reaction(ctx, reaction).await
        }
        IpcCommand::ClearPetReaction { reaction } => {
            super::pet_handlers::handle_clear_pet_reaction(ctx, reaction).await
        }
        IpcCommand::GetPetXpStatus => super::pet_handlers::handle_get_pet_xp_status(ctx).await,
        IpcCommand::SetPetXpEnabled { enabled } => {
            super::pet_handlers::handle_set_pet_xp_enabled(ctx, enabled).await
        }
        IpcCommand::RecordFocusSessionCompleted {
            session_id,
            completed_minutes,
            kind,
        } => {
            super::pet_handlers::handle_record_focus_session_completed(
                ctx,
                session_id,
                completed_minutes,
                kind,
            )
            .await
        }
        other => dispatch_studio_command(other, ctx).await,
    }
}

async fn dispatch_studio_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::GetStudioMotion => super::studio_handlers::handle_get_studio_motion(ctx).await,
        IpcCommand::ApplyStudioMotion { motion } => {
            super::studio_handlers::handle_apply_studio_motion(ctx, motion).await
        }
        IpcCommand::StudioExtractFromWallpaper { image_path, mode } => {
            super::studio_handlers::handle_studio_extract_from_wallpaper(ctx, image_path, mode)
                .await
        }
        IpcCommand::StudioAutoFixApca {
            foreground_hex,
            surface_hex,
            mode,
        } => {
            super::studio_handlers::handle_studio_auto_fix_apca(
                ctx,
                foreground_hex,
                surface_hex,
                mode,
            )
            .await
        }
        IpcCommand::StudioAuditQuota { draft } => {
            super::studio_handlers::handle_studio_audit_quota(ctx, *draft).await
        }
        IpcCommand::StudioLivePreviewStart {
            draft,
            duration_secs,
        } => {
            super::studio_handlers::handle_studio_live_preview_start(ctx, *draft, duration_secs)
                .await
        }
        IpcCommand::StudioLivePreviewKeep => {
            super::studio_handlers::handle_studio_live_preview_revert(ctx, true).await
        }
        IpcCommand::StudioLivePreviewRevert { keep_preview } => {
            super::studio_handlers::handle_studio_live_preview_revert(ctx, keep_preview).await
        }
        IpcCommand::StudioSaveLocal { draft } => {
            super::studio_handlers::handle_studio_save_local(ctx, *draft).await
        }
        IpcCommand::StudioExportPackage { draft, out_dir } => {
            super::studio_handlers::handle_studio_export_package(ctx, *draft, out_dir).await
        }
        other => dispatch_studio_and_widget_layout_command(other, ctx).await,
    }
}

async fn dispatch_studio_and_widget_layout_command(
    command: IpcCommand,
    ctx: &ServerContext,
) -> Option<IpcEvent> {
    match command {
        IpcCommand::SetCursorSize { size } => handle_set_cursor_size(ctx, size).await,
        IpcCommand::SetCursorTheme { source } => handle_set_cursor_theme(ctx, source).await,
        IpcCommand::SetAudioPlaybackState { state } => {
            handle_set_audio_playback_state(ctx, state).await
        }
        IpcCommand::SetWidgetPlacement { placement } => {
            handle_set_widget_placement(ctx, placement).await
        }
        IpcCommand::AddDesktopWidget { kind } => handle_add_desktop_widget(ctx, kind).await,
        IpcCommand::RemoveDesktopWidget { kind } => handle_remove_desktop_widget(ctx, kind).await,
        IpcCommand::ApplyWidgetLayoutPreset { preset } => {
            handle_apply_widget_layout_preset(ctx, preset).await
        }
        IpcCommand::SetWidgetEditMode { state } => handle_set_widget_edit_mode(ctx, state).await,
        IpcCommand::ToggleWidgetGallery => {
            let _ = ctx.state.lock().await.toggle_widget_gallery();
            None
        }
        IpcCommand::ToggleSessionOverlay => {
            let _ = ctx.state.lock().await.toggle_session_overlay();
            None
        }
        IpcCommand::OpenScreenshotBar { mode, delay_secs } => {
            handle_open_screenshot_bar(ctx, mode, delay_secs).await
        }
        IpcCommand::CloseScreenshotBar => handle_close_screenshot_bar(ctx).await,
        IpcCommand::StartScreenshotSession { mode, delay_secs } => {
            handle_start_screenshot_session(ctx, mode, delay_secs).await
        }
        IpcCommand::CommitScreenshot {
            session_id,
            crop,
            annotations,
            action,
        } => handle_commit_screenshot(ctx, session_id, crop, annotations, action).await,
        IpcCommand::CancelScreenshot { session_id } => {
            handle_cancel_screenshot(ctx, session_id).await
        }
        IpcCommand::UnpinScreenshot { pin_id } => handle_unpin_screenshot(ctx, pin_id).await,
        IpcCommand::CopyPinnedScreenshot { pin_id } => {
            handle_copy_pinned_screenshot(ctx, pin_id).await
        }
        cmd @ (IpcCommand::RefreshMonitors
        | IpcCommand::ApplyMonitorConfig { .. }
        | IpcCommand::ConfirmMonitorConfig
        | IpcCommand::RevertMonitorConfig) => {
            dispatch_monitor_command(cmd, Arc::clone(&ctx.state)).await
        }
        other => dispatch_welcome_command(other, ctx).await,
    }
}

async fn dispatch_welcome_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::SetWelcomeOverlay { state } => {
            Some(ctx.state.lock().await.set_welcome_overlay(state))
        }
        IpcCommand::CompleteOnboarding => {
            let mut guard = ctx.state.lock().await;
            map_mutation_error(
                guard.complete_onboarding(),
                guard.state_revision(),
                "complete_onboarding_failed",
            )
        }
        IpcCommand::GetWelcomeCapabilities => {
            super::welcome_handlers::handle_get_welcome_capabilities(ctx).await
        }
        IpcCommand::OpenWelcome { mode_override } => {
            super::welcome_handlers::handle_open_welcome(ctx, mode_override).await
        }
        IpcCommand::DismissWelcome { target_version } => {
            super::welcome_handlers::handle_dismiss_welcome(ctx, target_version).await
        }
        IpcCommand::ResetWelcome { version } => {
            super::welcome_handlers::handle_reset_welcome(ctx, version).await
        }
        IpcCommand::ApplyWelcomeSetup { setup } => {
            super::welcome_handlers::handle_apply_welcome_setup(ctx, *setup).await
        }
        IpcCommand::OpenPreferredFileManager => {
            super::welcome_handlers::handle_open_preferred_file_manager(ctx).await
        }
        IpcCommand::SetDefaultApps {
            preferred_file_manager,
            preferred_terminal,
            register_xdg_mime,
        } => {
            super::welcome_handlers::handle_set_default_apps(
                ctx,
                preferred_file_manager,
                preferred_terminal,
                register_xdg_mime,
            )
            .await
        }
        IpcCommand::GetGamingStatus => super::gaming_handlers::handle_get_gaming_status(ctx).await,
        IpcCommand::UpsertGamingProfile { rule } => {
            super::gaming_handlers::handle_upsert_gaming_profile(ctx, *rule).await
        }
        IpcCommand::DeleteGamingProfile { steam_app_id } => {
            super::gaming_handlers::handle_delete_gaming_profile(ctx, steam_app_id).await
        }
        IpcCommand::SetGameKeyboardLock { enabled } => {
            super::gaming_handlers::handle_set_game_keyboard_lock(ctx, enabled).await
        }
        IpcCommand::GetMonitorProfiles => {
            super::monitor_profiles_handlers::handle_get_monitor_profiles(ctx).await
        }
        IpcCommand::UpsertMonitorProfile {
            label,
            presentation_mode,
        } => {
            super::monitor_profiles_handlers::handle_upsert_monitor_profile(
                ctx,
                label,
                presentation_mode,
            )
            .await
        }
        IpcCommand::DeleteMonitorProfile { topology_key } => {
            super::monitor_profiles_handlers::handle_delete_monitor_profile(ctx, topology_key).await
        }
        IpcCommand::ApplyMonitorProfile { topology_key } => {
            super::monitor_profiles_handlers::handle_apply_monitor_profile(ctx, topology_key).await
        }
        IpcCommand::SetPresentationMode { mode } => {
            super::monitor_profiles_handlers::handle_set_presentation_mode(ctx, mode).await
        }
        IpcCommand::GetStreamerStatus => {
            super::streamer_handlers::handle_get_streamer_status(ctx).await
        }
        IpcCommand::SetStreamerMode { active } => {
            super::streamer_handlers::handle_set_streamer_mode(ctx, active).await
        }
        IpcCommand::ToggleStreamerMode => {
            super::streamer_handlers::handle_toggle_streamer_mode(ctx).await
        }
        IpcCommand::UpdateStreamerPrivacyConfig { config } => {
            super::streamer_handlers::handle_update_streamer_privacy_config(ctx, config).await
        }
        other => dispatch_store_command(other, ctx).await,
    }
}

async fn dispatch_store_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::ToggleStore => Some(ctx.state.lock().await.toggle_store()),
        IpcCommand::SetStoreOverlay { state } => {
            Some(ctx.state.lock().await.set_store_overlay(state))
        }
        IpcCommand::GetStoreCatalog {
            page,
            page_size,
            filter_mode,
            filter_installed,
            filter_source,
            query,
        } => {
            super::store_handlers::handle_get_store_catalog(
                ctx,
                page,
                page_size,
                filter_mode,
                filter_installed,
                filter_source,
                query,
            )
            .await
        }
        IpcCommand::RemoveInstalledTheme { theme_id } => {
            super::store_handlers::handle_remove_installed_theme(ctx, theme_id).await
        }
        IpcCommand::InstallStoreTheme { theme_id } => {
            super::store_handlers::handle_install_store_theme(ctx, theme_id).await
        }
        IpcCommand::PruneThemes { policy, dry_run } => {
            super::store_handlers::handle_prune_themes(ctx, policy, dry_run).await
        }
        IpcCommand::ToggleScratchpad { name } => {
            super::scratchpad_handlers::handle_toggle_scratchpad(ctx, name).await
        }
        IpcCommand::ToggleSmartPip => {
            super::scratchpad_handlers::handle_toggle_smart_pip(ctx).await
        }
        IpcCommand::SetPipPlacement { placement } => {
            super::scratchpad_handlers::handle_set_pip_placement(ctx, placement).await
        }
        IpcCommand::GetPipStatus => super::scratchpad_handlers::handle_get_pip_status(ctx).await,
        IpcCommand::GetAssetQualityProfile => {
            super::store_handlers::handle_get_asset_quality_profile(ctx).await
        }
        IpcCommand::SetAssetQualityProfile { profile } => {
            super::store_handlers::handle_set_asset_quality_profile(ctx, profile).await
        }
        IpcCommand::GetGlassStatus => super::store_handlers::handle_get_glass_status(ctx).await,
        IpcCommand::SetGlassModeOverride { mode } => {
            super::store_handlers::handle_set_glass_mode_override(ctx, mode).await
        }
        other => dispatch_net_bt_command(other, ctx).await,
    }
}

async fn dispatch_net_bt_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::GetBluetoothState => handle_get_bluetooth_state(ctx).await,
        IpcCommand::ToggleBluetoothPower { powered } => {
            handle_toggle_bluetooth_power(ctx, powered).await
        }
        IpcCommand::BluetoothScan { enable } => handle_bluetooth_scan(ctx, enable).await,
        IpcCommand::BluetoothConnect { mac } => {
            handle_bluetooth_device_action(ctx, mac, "connect").await
        }
        IpcCommand::BluetoothDisconnect { mac } => {
            handle_bluetooth_device_action(ctx, mac, "disconnect").await
        }
        IpcCommand::BluetoothPair { mac } => handle_bluetooth_device_action(ctx, mac, "pair").await,
        IpcCommand::BluetoothRemove { mac } => {
            handle_bluetooth_device_action(ctx, mac, "remove").await
        }
        IpcCommand::GetNetworkState { rescan } => handle_get_network_state(ctx, rescan).await,
        IpcCommand::CancelNetworkScan => handle_cancel_network_scan(ctx).await,
        IpcCommand::ToggleWifiPower { enabled } => handle_toggle_wifi_power(ctx, enabled).await,
        IpcCommand::WifiConnect { ssid, password } => {
            handle_wifi_connect(ctx, ssid, password.map(Zeroizing::new)).await
        }
        IpcCommand::WifiDisconnect { iface_or_ssid } => {
            handle_wifi_disconnect(ctx, iface_or_ssid).await
        }
        IpcCommand::GetWifiQr { ssid } => handle_get_wifi_qr(ctx, ssid).await,
        IpcCommand::ToggleVpnProfile { id, enable } => {
            handle_toggle_vpn_profile(ctx, id, enable).await
        }
        IpcCommand::ToggleVpn { target } => handle_toggle_vpn(ctx, target).await,
        IpcCommand::GetDevPowerSnapshot => handle_get_dev_power_snapshot(ctx).await,
        IpcCommand::ToggleVpnWithBackend {
            backend,
            target,
            enable,
        } => handle_toggle_vpn_with_backend(ctx, backend, target, enable).await,
        IpcCommand::GetLocalDevPorts { ports } => handle_get_local_dev_ports(ctx, ports).await,
        IpcCommand::SetTailscaleActive { enable } => handle_set_tailscale_active(ctx, enable).await,
        IpcCommand::GetPeripheralBatteries => handle_get_peripheral_batteries(ctx).await,
        IpcCommand::OpenExternalManager { manager } => {
            handle_open_external_manager(ctx, manager).await
        }
        other => dispatch_clipboard_and_palette_command(other, ctx).await,
    }
}

async fn dispatch_clipboard_and_palette_command(
    command: IpcCommand,
    ctx: &ServerContext,
) -> Option<IpcEvent> {
    match command {
        IpcCommand::ToggleCommandPalette => {
            let _ = ctx.state.lock().await.toggle_command_palette();
            None
        }
        IpcCommand::GetClipboardPins => handle_get_clipboard_pins(ctx).await,
        IpcCommand::PinClipboardEntry { cliphist_id } => {
            handle_pin_clipboard_entry(ctx, cliphist_id).await
        }
        IpcCommand::PinClipboardText { text, label } => {
            handle_pin_clipboard_text(ctx, text, label).await
        }
        IpcCommand::UnpinClipboardItem { id } => handle_unpin_clipboard_item(ctx, id).await,
        IpcCommand::CopyClipboardPin { id } => handle_copy_clipboard_pin(ctx, id).await,
        IpcCommand::RunClipboardImageOcr { cliphist_id } => {
            handle_run_clipboard_image_ocr(ctx, cliphist_id).await
        }
        IpcCommand::ScheduleClipboardSecretExpiry { seconds } => {
            handle_schedule_clipboard_secret_expiry(ctx, seconds).await
        }
        other => dispatch_audio_mixer_command(other, ctx).await,
    }
}

async fn dispatch_audio_mixer_command(
    command: IpcCommand,
    ctx: &ServerContext,
) -> Option<IpcEvent> {
    match command {
        IpcCommand::GetAudioMixerState => handle_get_audio_mixer_state(ctx).await,
        IpcCommand::SetAudioMixerWatch { active } => {
            handle_set_audio_mixer_watch(ctx, active).await
        }
        IpcCommand::SetAudioDeviceVolume { kind, id, percent } => {
            handle_set_audio_device_volume(ctx, kind, id, percent).await
        }
        IpcCommand::SetAudioDeviceMute { kind, id, muted } => {
            handle_set_audio_device_mute(ctx, kind, id, muted).await
        }
        IpcCommand::SetDefaultAudioDevice { kind, name } => {
            handle_set_default_audio_device(ctx, kind, name).await
        }
        IpcCommand::SetStreamVolume { id, percent } => {
            handle_set_stream_volume(ctx, id, percent).await
        }
        IpcCommand::SetStreamMute { id, muted } => handle_set_stream_mute(ctx, id, muted).await,
        IpcCommand::MoveStreamToSink {
            stream_id,
            sink_name,
        } => handle_move_stream_to_sink(ctx, stream_id, sink_name).await,
        IpcCommand::SetRnnoiseEnabled { enabled } => handle_set_rnnoise_enabled(ctx, enabled).await,
        IpcCommand::SetDefaultAudioVolume { percent } => {
            handle_set_default_audio_volume(ctx, percent).await
        }
        IpcCommand::StepDefaultAudioVolume { delta_percent } => {
            handle_step_default_audio_volume(ctx, delta_percent).await
        }
        IpcCommand::ToggleDefaultAudioMute => handle_toggle_default_audio_mute(ctx).await,
        IpcCommand::GetNotificationRules => handle_get_notification_rules(ctx).await,
        IpcCommand::UpsertNotificationRule {
            app_filter,
            keyword,
            action,
        } => handle_upsert_notification_rule(ctx, app_filter, keyword, action).await,
        IpcCommand::RemoveNotificationRule { id } => handle_remove_notification_rule(ctx, id).await,
        IpcCommand::SetNotificationRuleEnabled { id, enabled } => {
            handle_set_notification_rule_enabled(ctx, id, enabled).await
        }
        IpcCommand::DismissNotificationGroup { app_name } => {
            let _ = ctx.state.lock().await.dismiss_notification_group(&app_name);
            None
        }
        IpcCommand::SetNotificationSnooze { minutes } => {
            handle_set_notification_snooze(ctx, minutes).await
        }
        IpcCommand::SetRegionalFormat { settings } => {
            let mut guard = ctx.state.lock().await;
            map_mutation_error(
                guard.set_regional_format(settings),
                guard.state_revision(),
                "set_regional_format_failed",
            )
        }
        IpcCommand::GetDevHudSnapshot => handle_get_dev_hud_snapshot(ctx).await,
        IpcCommand::SetDevHudWatch { active } => handle_set_dev_hud_watch(ctx, active).await,
        other => dispatch_files_command(other, ctx).await,
    }
}

async fn dispatch_files_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::ToggleFiles => handle_toggle_files(ctx).await,
        IpcCommand::OpenFilesWindow { path } => handle_open_files_window(ctx, path).await,
        IpcCommand::ListFilesDir {
            path,
            show_hidden,
            sort_by,
            descending,
            dirs_first,
            filter_query,
            offset,
            limit,
            window_id,
        } => {
            handle_list_files_dir(
                ctx,
                ListFilesDirParams {
                    path,
                    show_hidden,
                    sort_by,
                    descending,
                    dirs_first,
                    filter_query,
                    offset,
                    limit,
                    window_id,
                },
            )
            .await
        }
        IpcCommand::FilesClipboardSet { paths, cut } => {
            handle_files_clipboard_set(ctx, paths, cut).await
        }
        IpcCommand::FilesClipboardPaste { dest_dir } => {
            handle_files_clipboard_paste(ctx, dest_dir).await
        }
        IpcCommand::FilesDuplicate { paths } => handle_files_duplicate(ctx, paths).await,
        IpcCommand::FilesDeletePermanent { paths } => {
            handle_files_delete_permanent(ctx, paths).await
        }
        IpcCommand::FilesOpenWithList { path } => handle_files_open_with_list(ctx, path).await,
        IpcCommand::FilesOpenWithApp { path, desktop_id } => {
            handle_files_open_with_app(ctx, path, desktop_id).await
        }
        IpcCommand::SetFilesWatch { path } => handle_set_files_watch(ctx, path).await,
        IpcCommand::CreateFilesDir { parent, name } => {
            handle_create_files_dir(ctx, parent, name).await
        }
        IpcCommand::FilesCreateFile { dir, name } => handle_files_create_file(ctx, dir, name).await,
        IpcCommand::RenameFileEntry { path, new_name } => {
            handle_rename_file_entry(ctx, path, new_name).await
        }
        IpcCommand::TrashFileEntry { path } => handle_trash_file_entry(ctx, path).await,
        IpcCommand::FilesTrashBatch { paths } => handle_files_trash_batch(ctx, paths).await,
        IpcCommand::ListTrash => handle_list_trash(ctx).await,
        IpcCommand::RestoreTrashEntry { trash_id } => {
            handle_restore_trash_entry(ctx, trash_id).await
        }
        IpcCommand::DeleteTrashEntry { trash_id } => handle_delete_trash_entry(ctx, trash_id).await,
        IpcCommand::EmptyTrash => handle_empty_trash(ctx).await,
        IpcCommand::OpenFileEntry { path } => handle_open_file_entry(ctx, path).await,
        IpcCommand::RequestQuickLook { path } => handle_request_quicklook(ctx, path).await,
        other => dispatch_files_batch_command(other, ctx).await,
    }
}

async fn dispatch_files_batch_command(
    command: IpcCommand,
    ctx: &ServerContext,
) -> Option<IpcEvent> {
    match command {
        IpcCommand::FilesCopyPathToClipboard { path, as_uri } => {
            handle_files_copy_path_to_clipboard(ctx, path, as_uri).await
        }
        IpcCommand::FilesCopyPaths {
            paths,
            mode,
            base_dir,
        } => handle_files_copy_paths(ctx, paths, mode, base_dir).await,
        IpcCommand::FilesBatchOperate {
            operation,
            sources,
            dest_dir,
            policy,
            apply_to_all,
        } => {
            handle_files_batch_operate(ctx, operation, sources, dest_dir, policy, apply_to_all)
                .await
        }
        other => dispatch_files_p2_command(other, ctx).await,
    }
}

async fn dispatch_files_p2_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::FilesGetUserDirs => handle_files_get_user_dirs(ctx).await,
        IpcCommand::FilesEnqueueTransfer {
            sources,
            dest_dir,
            cut,
        } => handle_files_enqueue_transfer(ctx, sources, dest_dir, cut).await,
        IpcCommand::FilesJobPause { id } => handle_files_job_pause(ctx, id).await,
        IpcCommand::FilesJobResume { id } => handle_files_job_resume(ctx, id).await,
        IpcCommand::FilesJobCancel { id } => handle_files_job_cancel(ctx, id).await,
        IpcCommand::FilesJobResolveConflict {
            id,
            resolution,
            apply_to_all,
        } => handle_files_job_resolve_conflict(ctx, id, resolution, apply_to_all).await,
        IpcCommand::FilesJobsDismiss { id } => handle_files_jobs_dismiss(ctx, id).await,
        IpcCommand::FilesUndo => handle_files_undo(ctx).await,
        IpcCommand::FilesRedo => handle_files_redo(ctx).await,
        IpcCommand::FilesArchiveCapabilities => handle_files_archive_capabilities(ctx).await,
        IpcCommand::FilesCreateArchive {
            sources,
            dest_dir,
            archive_name,
            format,
        } => handle_files_create_archive(ctx, sources, dest_dir, archive_name, format).await,
        IpcCommand::FilesExtractArchive { path, dest_dir } => {
            handle_files_extract_archive(ctx, path, dest_dir).await
        }
        IpcCommand::FilesGetProperties { path } => handle_files_get_properties(ctx, path).await,
        IpcCommand::FilesSetPermissions {
            path,
            mode_octal,
            recursive,
        } => handle_files_set_permissions(ctx, path, mode_octal, recursive).await,
        IpcCommand::FilesListMounts => handle_files_list_mounts(ctx).await,
        IpcCommand::FilesMountDevice { device_or_uuid } => {
            handle_files_mount_device(ctx, device_or_uuid).await
        }
        IpcCommand::FilesUnmountDevice { target, eject } => {
            handle_files_unmount_device(ctx, target, eject).await
        }
        other => dispatch_files_p3_command(other, ctx).await,
    }
}

async fn dispatch_files_p3_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    use super::files_p3_handlers::{
        handle_files_batch_rename_apply, handle_files_batch_rename_preview,
        handle_files_open_terminal, handle_files_search_cancel, handle_files_search_start,
        handle_set_files_watches,
    };
    match command {
        IpcCommand::SetFilesWatches { paths } => handle_set_files_watches(ctx, paths).await,
        IpcCommand::FilesSearchStart {
            request_id,
            root_dir,
            query,
            content_mode,
            extensions,
            min_bytes,
            max_bytes,
            modified_after_epoch,
            include_hidden,
            offset,
            limit,
        } => {
            let filter = aether_core::FileSearchFilter {
                request_id,
                query,
                content_mode,
                extensions,
                min_bytes,
                max_bytes,
                modified_after_epoch,
                include_hidden,
                offset: usize::try_from(offset).unwrap_or(0),
                limit: usize::try_from(limit).unwrap_or(0),
            };
            handle_files_search_start(ctx, root_dir, filter).await
        }
        IpcCommand::FilesSearchCancel { request_id } => {
            handle_files_search_cancel(ctx, request_id).await
        }
        IpcCommand::FilesBatchRenamePreview {
            dir,
            paths,
            find,
            replace,
            prefix,
            suffix,
            start_index,
            pad_width,
            case_sensitive,
        } => {
            let spec = aether_core::BatchRenameSpec {
                find,
                replace,
                prefix,
                suffix,
                start_index,
                pad_width,
                case_sensitive,
            };
            handle_files_batch_rename_preview(ctx, dir, paths, spec).await
        }
        IpcCommand::FilesBatchRenameApply {
            dir,
            paths,
            find,
            replace,
            prefix,
            suffix,
            start_index,
            pad_width,
            case_sensitive,
        } => {
            let spec = aether_core::BatchRenameSpec {
                find,
                replace,
                prefix,
                suffix,
                start_index,
                pad_width,
                case_sensitive,
            };
            handle_files_batch_rename_apply(ctx, dir, paths, spec).await
        }
        IpcCommand::FilesOpenTerminal { dir } => handle_files_open_terminal(ctx, dir).await,
        other => dispatch_files_p4_command(other, ctx).await,
    }
}

async fn dispatch_files_p4_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    use super::files_p4_handlers::{
        handle_files_compute_hash, handle_files_find_duplicates_cancel,
        handle_files_find_duplicates_start, handle_files_get_git_status,
        handle_files_get_terminal_history, handle_files_simulate_transfer,
    };
    match command {
        IpcCommand::FilesSimulateTransfer {
            paths,
            dest_dir,
            is_move,
        } => handle_files_simulate_transfer(ctx, paths, dest_dir, is_move).await,
        IpcCommand::FilesGetGitStatus { dir } => handle_files_get_git_status(ctx, dir).await,
        IpcCommand::FilesComputeHash { path } => handle_files_compute_hash(ctx, path).await,
        IpcCommand::FilesFindDuplicatesStart {
            request_id,
            root_dir,
            include_hidden,
            min_bytes,
        } => {
            handle_files_find_duplicates_start(ctx, request_id, root_dir, include_hidden, min_bytes)
                .await
        }
        IpcCommand::FilesFindDuplicatesCancel { request_id } => {
            handle_files_find_duplicates_cancel(ctx, request_id).await
        }
        IpcCommand::FilesGetTerminalHistory => handle_files_get_terminal_history(ctx).await,
        IpcCommand::GetDdcDisplays => {
            let state = crate::ddcci_runtime::detect_ddc_displays().await;
            let rev = ctx.state.lock().await.state_revision();
            Some(IpcEvent::new(
                rev,
                IpcEventPayload::DdcDisplaysState { state },
            ))
        }
        IpcCommand::SetDdcBrightness {
            display_index,
            percent,
        } => {
            let rev = ctx.state.lock().await.state_revision();
            match crate::ddcci_runtime::set_ddc_brightness(display_index, percent).await {
                Ok(applied) => {
                    let payload = IpcEventPayload::OsdTriggered {
                        kind: aether_protocol::OsdKind::ExternalBrightness,
                        value: applied,
                        muted: false,
                    };
                    broadcast_ephemeral_event(&ctx.state, payload.clone()).await;
                    Some(IpcEvent::new(rev, payload))
                }
                Err(message) => Some(IpcEvent::new(
                    rev,
                    IpcEventPayload::Error {
                        code: "ddc_brightness_failed".to_owned(),
                        message,
                    },
                )),
            }
        }
        other => dispatch_account_command(other, ctx).await,
    }
}

async fn dispatch_account_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::GetAccountProfileSecurity => handle_get_account_profile_security(ctx).await,
        IpcCommand::UpdateUserProfile {
            display_name,
            avatar_ring_style,
            show_avatar_on_lockscreen,
            sync_dot_face,
        } => {
            handle_update_user_profile(
                ctx,
                display_name,
                avatar_ring_style,
                show_avatar_on_lockscreen,
                sync_dot_face,
            )
            .await
        }
        IpcCommand::SetUserAvatar {
            source_path,
            crop_x,
            crop_y,
            crop_zoom,
            pixel_art_mode,
        } => {
            handle_set_user_avatar(ctx, source_path, crop_x, crop_y, crop_zoom, pixel_art_mode)
                .await
        }
        IpcCommand::ClearUserAvatar => handle_clear_user_avatar(ctx).await,
        IpcCommand::VerifyCurrentPassword { current_password } => {
            handle_verify_current_password(ctx, current_password).await
        }
        IpcCommand::ChangeUserPassword {
            reauth_token,
            current_password,
            new_password,
            confirm_password,
        } => {
            handle_change_user_password(
                ctx,
                reauth_token,
                current_password,
                new_password,
                confirm_password,
            )
            .await
        }
        IpcCommand::GetTerminalFetchHookStatus => handle_get_terminal_fetch_hook_status(ctx).await,
        IpcCommand::SetTerminalFetchHook { enabled, shell } => {
            handle_set_terminal_fetch_hook(ctx, enabled, shell).await
        }
        IpcCommand::GetTopProcesses { limit } => {
            super::process_handlers::handle_get_top_processes(ctx, limit).await
        }
        IpcCommand::SignalProcess { pid, force_kill } => {
            super::process_handlers::handle_signal_process(ctx, pid, force_kill).await
        }
        other => dispatch_notes_md_command(other, ctx).await,
    }
}

async fn dispatch_notes_md_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::ToggleQuickNoteTask { line_index } => {
            super::notes_md_handlers::handle_toggle_quick_note_task(ctx, line_index).await
        }
        IpcCommand::AddQuickNoteTask { text } => {
            super::notes_md_handlers::handle_add_quick_note_task(ctx, text).await
        }
        IpcCommand::SetQuickNotesFilePath { path } => {
            super::notes_md_handlers::handle_set_quick_notes_file_path(ctx, path).await
        }
        IpcCommand::SaveQuickNotesMarkdownRaw { content } => {
            super::notes_md_handlers::handle_save_quick_notes_markdown_raw(ctx, content).await
        }
        _ => None,
    }
}

async fn handle_get_dev_power_snapshot(ctx: &ServerContext) -> Option<IpcEvent> {
    let (rev, fallback) = {
        let guard = ctx.state.lock().await;
        (
            guard.state_revision(),
            guard.performance_profile().as_dbus_profile().to_owned(),
        )
    };
    let snapshot =
        crate::dev_control_runtime::collect_dev_power_snapshot(ctx.owner_uid, &fallback).await;
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::DevPowerSnapshotUpdated { snapshot },
    ))
}

async fn handle_toggle_vpn_with_backend(
    ctx: &ServerContext,
    backend: aether_protocol::VpnBackendKind,
    target: String,
    enable: bool,
) -> Option<IpcEvent> {
    let (rev, fallback) = {
        let guard = ctx.state.lock().await;
        (
            guard.state_revision(),
            guard.performance_profile().as_dbus_profile().to_owned(),
        )
    };
    match crate::dev_control_runtime::execute_vpn_toggle(
        backend,
        &target,
        enable,
        ctx.owner_uid,
        &fallback,
    )
    .await
    {
        Ok(snapshot) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::DevPowerSnapshotUpdated { snapshot },
        )),
        Err(msg) => Some(super::error_event(rev, "vpn_toggle_failed", msg)),
    }
}
