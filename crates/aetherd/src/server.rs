//! Hardened Unix Domain Socket IPC server (`0700`/`0600`, `SO_PEERCRED`, 64 KiB NDJSON framing).

use std::env;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use aether_compositor::{CompositorBackend, HyprlandBackend, NiriBackend, SurgicalWindowRule};
use aether_core::{
    XdgPaths, precompute_missing_thumbnails, resolve_config_home, validate_pet_asset_file,
};
use aether_protocol::{
    AnnotationOp, AudioPlaybackState, BarPosition, BarStyle, CaffeineMode, CalendarEventDraft,
    CropRect, CursorSize, CursorThemeSource, DesktopAppId, DesktopWidgetsConfig,
    DockVisibilityMode, EditModeState, IpcCommand, IpcEvent, IpcEventPayload, IpcRequest,
    KeyboardLayout, MAX_IPC_FRAME_BYTES, MotionPreference, NightLightState, NotificationMode,
    NotificationUrgency, PerformanceProfile, PetAssetSource, PointerAccelProfile, QuickNoteDraft,
    QuickNoteText, ScreenshotCaptureMode, ScreenshotExportAction, SoundEffectsMode,
    SystemSoundEvent, ThemeId, UiLanguage, WeatherLocation, WidgetKind, WidgetLayoutPreset,
    WidgetPlacement, decode_ndjson, encode_ndjson,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{Mutex, mpsc, watch};
use tracing::{debug, info, warn};

use crate::cursor_runtime::apply_cursor_live;
use crate::error::DaemonError;
use crate::portals::reload_live_theme_apps;
use crate::screenshot_runtime::{capture_active_screen_to_temp, export_annotated_screenshot};
use crate::settings_runtime::{RuntimeControllers, dispatch_monitor_command, sync_power_profile};
use crate::state::DaemonState;
use crate::weather::{WEATHER_CACHE_TTL, fetch_weather_state};

#[derive(Clone)]
struct ServerContext {
    state: Arc<Mutex<DaemonState>>,
    controllers: Arc<Mutex<RuntimeControllers>>,
    compositor: Option<Arc<dyn CompositorBackend>>,
    owner_uid: u32,
    live_reloads_enabled: bool,
}

const RUNTIME_DIR_MODE: u32 = 0o700;
const SOCKET_FILE_MODE: u32 = 0o600;
const DEFAULT_SOCKET_SUBDIR: &str = "aether";
const DEFAULT_SOCKET_FILENAME: &str = "aether.sock";

/// Controls whether `aetherd` auto-detects the running Wayland compositor or runs headless.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositorDiscovery {
    AutoDetect,
    Headless,
}

/// Runtime configuration injected into `run_server`.
#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub socket_path: PathBuf,
    pub xdg: XdgPaths,
    pub themes_root: PathBuf,
    pub config_home: PathBuf,
    pub compositor_mode: CompositorDiscovery,
}

impl DaemonConfig {
    /// Resolves default XDG runtime, state, cache, config, and themes paths from environment variables.
    pub fn from_env() -> Result<Self, DaemonError> {
        Ok(Self {
            socket_path: resolve_default_socket_path()?,
            xdg: XdgPaths::from_env()?,
            themes_root: resolve_default_themes_root(),
            config_home: resolve_config_home()?,
            compositor_mode: CompositorDiscovery::AutoDetect,
        })
    }
}

fn resolve_default_themes_root() -> PathBuf {
    if let Ok(data_home) = env::var("XDG_DATA_HOME")
        && !data_home.is_empty()
    {
        let xdg_data_themes = PathBuf::from(data_home).join("aether").join("themes");
        if xdg_data_themes.exists() {
            return xdg_data_themes;
        }
    }
    if let Ok(home) = env::var("HOME")
        && !home.is_empty()
    {
        let home_data_themes = PathBuf::from(&home)
            .join(".local")
            .join("share")
            .join("aether")
            .join("themes");
        if home_data_themes.exists() {
            return home_data_themes;
        }
    }
    if let Ok(config_home) = env::var("XDG_CONFIG_HOME")
        && !config_home.is_empty()
    {
        let xdg_themes = PathBuf::from(config_home).join("aether").join("themes");
        if xdg_themes.exists() {
            return xdg_themes;
        }
    }
    if let Ok(home) = env::var("HOME")
        && !home.is_empty()
    {
        let home_themes = PathBuf::from(home)
            .join(".config")
            .join("aether")
            .join("themes");
        if home_themes.exists() {
            return home_themes;
        }
    }
    let repo_themes = PathBuf::from("/home/lesorius/aether-engine/themes");
    if repo_themes.exists() {
        return repo_themes;
    }
    PathBuf::from("themes")
}

/// Resolves `$XDG_RUNTIME_DIR/aether/aether.sock`.
pub fn resolve_default_socket_path() -> Result<PathBuf, DaemonError> {
    let runtime_dir = env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or(DaemonError::MissingRuntimeDir)?;
    Ok(PathBuf::from(runtime_dir)
        .join(DEFAULT_SOCKET_SUBDIR)
        .join(DEFAULT_SOCKET_FILENAME))
}

/// Runs the event-driven Unix socket server until `shutdown` transitions to `true`.
pub async fn run_server(
    config: DaemonConfig,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), DaemonError> {
    let expected_uid = current_process_uid()?;
    let listener = bind_hardened_listener(&config.socket_path)?;
    let state = Arc::new(Mutex::new(DaemonState::load_or_default(
        config.xdg.clone(),
        config.themes_root.clone(),
        config.config_home.clone(),
    )?));
    let initial_theme = state.lock().await.active_theme_id();
    spawn_thumbnail_warmup(
        Arc::clone(&state),
        config.themes_root,
        config.xdg,
        initial_theme,
    );
    spawn_metrics_publisher(Arc::clone(&state), shutdown.clone());
    let live_reloads_enabled = matches!(config.compositor_mode, CompositorDiscovery::AutoDetect);
    if live_reloads_enabled {
        spawn_weather_refresher(Arc::clone(&state), shutdown.clone());
    }
    let controllers = Arc::new(Mutex::new(RuntimeControllers::new()));
    let compositor = match config.compositor_mode {
        CompositorDiscovery::AutoDetect => detect_compositor_backend(),
        CompositorDiscovery::Headless => None,
    };
    if let Some(backend) = compositor.as_ref() {
        hydrate_initial_workspaces(&state, backend).await;
        if let Some(listener_backend) = backend.clone_event_listener() {
            spawn_compositor_event_loop(
                Arc::clone(&state),
                Arc::clone(&controllers),
                live_reloads_enabled,
                listener_backend,
                shutdown.clone(),
            );
        }
    }
    let ctx = ServerContext {
        state,
        controllers,
        compositor: compositor.clone(),
        owner_uid: expected_uid,
        live_reloads_enabled,
    };

    info!(
        socket = %config.socket_path.display(),
        uid = expected_uid,
        compositor = compositor.as_ref().map_or("headless", |backend| backend.name()),
        "aetherd IPC server listening"
    );

    loop {
        tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _addr)) => {
                        let client_ctx = ctx.clone();
                        tokio::spawn(async move {
                            if let Err(err) = handle_client(
                                stream,
                                expected_uid,
                                client_ctx,
                            ).await {
                                warn!(error = %err, "IPC client session ended with error");
                            }
                        });
                    }
                    Err(source) => {
                        warn!(error = %source, "failed to accept IPC client");
                    }
                }
            }
        }
    }

    ctx.controllers.lock().await.night_light.stop();
    let _ = fs::remove_file(&config.socket_path);
    info!("aetherd IPC server shut down cleanly");
    Ok(())
}

fn bind_hardened_listener(socket_path: &Path) -> Result<UnixListener, DaemonError> {
    let parent = socket_path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| DaemonError::Io {
        path: parent.to_path_buf(),
        source,
    })?;
    fs::set_permissions(parent, fs::Permissions::from_mode(RUNTIME_DIR_MODE)).map_err(
        |source| DaemonError::Io {
            path: parent.to_path_buf(),
            source,
        },
    )?;

    if socket_path.exists() {
        fs::remove_file(socket_path).map_err(|source| DaemonError::Io {
            path: socket_path.to_path_buf(),
            source,
        })?;
    }

    let listener = UnixListener::bind(socket_path).map_err(|source| DaemonError::Io {
        path: socket_path.to_path_buf(),
        source,
    })?;
    fs::set_permissions(socket_path, fs::Permissions::from_mode(SOCKET_FILE_MODE)).map_err(
        |source| DaemonError::Io {
            path: socket_path.to_path_buf(),
            source,
        },
    )?;

    Ok(listener)
}

fn current_process_uid() -> Result<u32, DaemonError> {
    let proc_self = Path::new("/proc/self");
    let meta = fs::metadata(proc_self).map_err(|source| DaemonError::Io {
        path: proc_self.to_path_buf(),
        source,
    })?;
    Ok(meta.uid())
}

fn verify_peer_uid(stream: &UnixStream, expected_uid: u32) -> Result<(), DaemonError> {
    let cred = stream.peer_cred().map_err(|source| DaemonError::Io {
        path: PathBuf::from("SO_PEERCRED"),
        source,
    })?;
    let peer_uid = cred.uid();
    if peer_uid != expected_uid {
        return Err(DaemonError::UnauthorizedPeer {
            expected_uid,
            peer_uid,
        });
    }
    Ok(())
}

fn detect_compositor_backend() -> Option<Arc<dyn CompositorBackend>> {
    if let Ok(hypr) = HyprlandBackend::from_env() {
        return Some(Arc::new(hypr));
    }
    if let Ok(niri) = NiriBackend::from_env() {
        return Some(Arc::new(niri));
    }
    None
}

async fn handle_client(
    stream: UnixStream,
    expected_uid: u32,
    ctx: ServerContext,
) -> Result<(), DaemonError> {
    verify_peer_uid(&stream, expected_uid)?;

    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let (direct_tx, mut rx): (mpsc::Sender<String>, mpsc::Receiver<String>) = {
        let mut guard = ctx.state.lock().await;
        guard.subscribe()
    };

    let writer_task = tokio::spawn(async move {
        while let Some(frame) = rx.recv().await {
            if write_half.write_all(frame.as_bytes()).await.is_err() {
                break;
            }
        }
    });

    loop {
        let maybe_line = read_bounded_ndjson_line(&mut reader).await?;
        let Some(line) = maybe_line else {
            break;
        };

        if let Some(reply) = process_raw_frame(&line, &ctx).await
            && let Ok(encoded) = encode_ndjson(&reply)
        {
            let _ = direct_tx.try_send(encoded);
        }
    }

    writer_task.abort();
    Ok(())
}

async fn read_bounded_ndjson_line<R: AsyncBufReadExt + Unpin>(
    reader: &mut R,
) -> Result<Option<String>, DaemonError> {
    let mut buffer = Vec::new();
    let max_read = (MAX_IPC_FRAME_BYTES + 1) as u64;
    let bytes_read = reader
        .take(max_read)
        .read_until(b'\n', &mut buffer)
        .await
        .map_err(|source| DaemonError::Io {
            path: PathBuf::from("ipc-stream"),
            source,
        })?;

    if bytes_read == 0 {
        return Ok(None);
    }

    let line = String::from_utf8_lossy(&buffer).into_owned();
    Ok(Some(line))
}

async fn process_raw_frame(line: &str, ctx: &ServerContext) -> Option<IpcEvent> {
    let request: IpcRequest = match decode_ndjson(line) {
        Ok(req) => req,
        Err(err) => {
            debug!(error = %err, "rejected invalid IPC frame");
            return Some(error_event(0, "invalid_frame", err.to_string()));
        }
    };

    if let Err(err) = request.validate() {
        return Some(error_event(0, "unsupported_version", err.to_string()));
    }

    dispatch_command(request.command, ctx).await
}

async fn dispatch_command(command: IpcCommand, ctx: &ServerContext) -> Option<IpcEvent> {
    match command {
        IpcCommand::Ping => {
            let rev = ctx.state.lock().await.state_revision();
            Some(IpcEvent::new(rev, IpcEventPayload::Pong))
        }
        IpcCommand::GetState => Some(ctx.state.lock().await.snapshot_event()),
        IpcCommand::GetSystemMetrics => Some(ctx.state.lock().await.sample_metrics_event()),
        IpcCommand::ApplyTheme { theme_id } => handle_apply_theme(ctx, theme_id).await,
        IpcCommand::SetWallpaper { monitor, path } => {
            let mut guard = ctx.state.lock().await;
            map_mutation_error(
                guard.set_wallpaper(monitor, path, None),
                guard.state_revision(),
                "set_wallpaper_failed",
            )
        }
        IpcCommand::NextWallpaper { monitor } => {
            let mut guard = ctx.state.lock().await;
            map_mutation_error(
                guard.next_wallpaper(monitor),
                guard.state_revision(),
                "next_wallpaper_failed",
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
            sync_audio_visualizer(ctx).await;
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
        IpcCommand::SwitchWorkspace { id } => handle_switch_workspace(ctx, id).await,
        IpcCommand::MoveWindowToWorkspace { id } => handle_move_window_to_workspace(ctx, id).await,
        IpcCommand::SetUiLanguage { language } => handle_set_ui_language(ctx, language).await,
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
        IpcCommand::SyncAppIntegrations => handle_sync_app_integrations(ctx).await,
        IpcCommand::GetAppIntegrationStatus => {
            Some(ctx.state.lock().await.app_integration_status_event())
        }
        IpcCommand::UpdateDesktopWidgetsConfig { config } => {
            handle_update_desktop_widgets_config(ctx, *config).await
        }
        IpcCommand::SetDesktopPetAsset { source } => {
            handle_set_desktop_pet_asset(ctx, source).await
        }
        IpcCommand::LockSession => {
            let _ = handle_play_system_sound(ctx, SystemSoundEvent::SessionLock).await;
            let mut guard = ctx.state.lock().await;
            info!("LockSession requested (native ext-session-lock-v1 via AetherLockScreen)");
            guard.broadcast_ephemeral(IpcEventPayload::SessionLocked);
            None
        }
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
        IpcCommand::GetSystemDetails => handle_get_system_details(ctx).await,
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
            let _ = ctx
                .state
                .lock()
                .await
                .record_notification(&app_name, &summary, &body, urgency);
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
        IpcCommand::StartScreenshotSession { mode } => {
            handle_start_screenshot_session(ctx, mode).await
        }
        IpcCommand::CommitScreenshot {
            session_id,
            crop,
            annotations,
            action,
        } => handle_commit_screenshot(ctx, session_id, crop, annotations, action).await,
        IpcCommand::CancelScreenshot { session_id } => {
            let _ = ctx.state.lock().await.cancel_screenshot_session(session_id);
            None
        }
        cmd @ (IpcCommand::RefreshMonitors
        | IpcCommand::ApplyMonitorConfig { .. }
        | IpcCommand::ConfirmMonitorConfig
        | IpcCommand::RevertMonitorConfig) => {
            dispatch_monitor_command(cmd, Arc::clone(&ctx.state)).await
        }
        _ => None,
    }
}

async fn handle_set_bar_style(ctx: &ServerContext, style: BarStyle) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_bar_style(style),
        guard.state_revision(),
        "set_bar_style_failed",
    )
}

async fn handle_set_bar_position(ctx: &ServerContext, position: BarPosition) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_bar_position(position),
        guard.state_revision(),
        "set_bar_position_failed",
    )
}

async fn handle_add_quick_note(ctx: &ServerContext, text: QuickNoteText) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.add_quick_note(text),
        guard.state_revision(),
        "add_quick_note_failed",
    )
}

async fn handle_save_quick_note(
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

async fn handle_toggle_quick_note(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.toggle_quick_note(id),
        guard.state_revision(),
        "toggle_quick_note_failed",
    )
}

async fn handle_toggle_pin_quick_note(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.toggle_pin_quick_note(id),
        guard.state_revision(),
        "toggle_pin_quick_note_failed",
    )
}

async fn handle_remove_quick_note(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.remove_quick_note(id),
        guard.state_revision(),
        "remove_quick_note_failed",
    )
}

async fn handle_save_calendar_event(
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

async fn handle_toggle_calendar_event(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.toggle_calendar_event(id),
        guard.state_revision(),
        "toggle_calendar_event_failed",
    )
}

async fn handle_remove_calendar_event(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.remove_calendar_event(id),
        guard.state_revision(),
        "remove_calendar_event_failed",
    )
}

async fn handle_get_system_details(ctx: &ServerContext) -> Option<IpcEvent> {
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

async fn handle_trigger_osd(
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

async fn handle_set_weather_location(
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

async fn handle_refresh_weather(ctx: &ServerContext) -> Option<IpcEvent> {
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

fn spawn_oneshot_weather_fetch(state: Arc<Mutex<DaemonState>>, location: Option<WeatherLocation>) {
    tokio::spawn(async move {
        let result_state = fetch_weather_state(location.as_ref()).await;
        state.lock().await.apply_weather_state(result_state);
    });
}

fn spawn_weather_refresher(state: Arc<Mutex<DaemonState>>, mut shutdown: watch::Receiver<bool>) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(WEATHER_CACHE_TTL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
                _ = ticker.tick() => {
                    let target = state.lock().await.active_weather_request();
                    if let Some(loc) = target {
                        let result_state = fetch_weather_state(loc.as_ref()).await;
                        state.lock().await.apply_weather_state(result_state);
                    }
                }
            }
        }
    });
}

async fn handle_set_motion_preference(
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

async fn handle_set_sound_effects_mode(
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

async fn handle_play_system_sound(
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

async fn handle_update_desktop_widgets_config(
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

async fn handle_set_cursor_size(ctx: &ServerContext, size: CursorSize) -> Option<IpcEvent> {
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

async fn handle_set_cursor_theme(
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

async fn handle_set_audio_playback_state(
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

async fn handle_set_widget_placement(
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

async fn handle_add_desktop_widget(ctx: &ServerContext, kind: WidgetKind) -> Option<IpcEvent> {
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

async fn handle_remove_desktop_widget(ctx: &ServerContext, kind: WidgetKind) -> Option<IpcEvent> {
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

async fn handle_apply_widget_layout_preset(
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

async fn handle_set_widget_edit_mode(
    ctx: &ServerContext,
    state: EditModeState,
) -> Option<IpcEvent> {
    let _ = ctx.state.lock().await.set_widget_edit_mode(state);
    None
}

async fn handle_start_screenshot_session(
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

async fn handle_commit_screenshot(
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

async fn sync_audio_visualizer(ctx: &ServerContext) {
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

async fn handle_set_desktop_pet_asset(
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

async fn handle_sync_app_integrations(ctx: &ServerContext) -> Option<IpcEvent> {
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

async fn handle_set_keyboard_layout(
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

async fn handle_set_night_light(ctx: &ServerContext, target: NightLightState) -> Option<IpcEvent> {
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

async fn handle_set_performance_profile(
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
    sync_audio_visualizer(ctx).await;
    reply
}

async fn handle_set_pointer_accel(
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

async fn handle_set_notification_mode(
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

async fn handle_set_caffeine_mode(ctx: &ServerContext, mode: CaffeineMode) -> Option<IpcEvent> {
    ctx.controllers.lock().await.caffeine.apply(mode).await;
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_caffeine_mode(mode),
        guard.state_revision(),
        "set_caffeine_mode_failed",
    )
}

async fn handle_switch_workspace(ctx: &ServerContext, id: u32) -> Option<IpcEvent> {
    if id == 0 {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "invalid_workspace",
            "workspace id must be >= 1".to_owned(),
        ));
    }
    if let Some(backend) = ctx.compositor.as_ref()
        && let Err(err) = backend.switch_workspace(id).await
    {
        warn!(error = %err, workspace = id, "compositor switch_workspace failed");
    }
    let _ = ctx.state.lock().await.record_workspace_switch(id);
    None
}

async fn handle_move_window_to_workspace(ctx: &ServerContext, id: u32) -> Option<IpcEvent> {
    if id == 0 {
        let rev = ctx.state.lock().await.state_revision();
        return Some(error_event(
            rev,
            "invalid_workspace",
            "workspace id must be >= 1".to_owned(),
        ));
    }
    if let Some(backend) = ctx.compositor.as_ref()
        && let Err(err) = backend.move_window_to_workspace(id).await
    {
        warn!(error = %err, workspace = id, "compositor move_window_to_workspace failed");
    }
    let _ = ctx.state.lock().await.record_workspace_move(id);
    None
}

async fn handle_set_ui_language(ctx: &ServerContext, language: UiLanguage) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_ui_language(language),
        guard.state_revision(),
        "set_ui_language_failed",
    )
}

async fn handle_toggle_favorite_app(ctx: &ServerContext, app_id: DesktopAppId) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.toggle_favorite_app(app_id),
        guard.state_revision(),
        "toggle_favorite_app_failed",
    )
}

async fn handle_set_pinned_dock_apps(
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

async fn handle_set_dock_mode(ctx: &ServerContext, mode: DockVisibilityMode) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    map_mutation_error(
        guard.set_dock_mode(mode),
        guard.state_revision(),
        "set_dock_mode_failed",
    )
}

async fn hydrate_initial_workspaces(
    state: &Arc<Mutex<DaemonState>>,
    backend: &Arc<dyn CompositorBackend>,
) {
    match backend.query_workspace_snapshot().await {
        Ok(Some(snapshot)) => {
            state.lock().await.apply_workspace_snapshot(snapshot);
        }
        Ok(None) => {}
        Err(err) => {
            debug!(error = %err, "initial compositor workspace hydration skipped");
        }
    }
}

fn spawn_compositor_event_loop(
    state: Arc<Mutex<DaemonState>>,
    controllers: Arc<Mutex<RuntimeControllers>>,
    live_reloads_enabled: bool,
    mut listener: Box<dyn CompositorBackend>,
    mut shutdown: watch::Receiver<bool>,
) {
    const RECONNECT_BACKOFF: std::time::Duration = std::time::Duration::from_secs(2);

    tokio::spawn(async move {
        loop {
            tokio::select! {
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
                next = listener.next_event() => {
                    match next {
                        Ok(Some(event)) => {
                            let desired = {
                                let mut guard = state.lock().await;
                                guard.apply_compositor_event(event);
                                guard.desired_audio_visualizer_state()
                            };
                            if live_reloads_enabled {
                                controllers
                                    .lock()
                                    .await
                                    .audio_visualizer
                                    .sync_state(desired, Arc::clone(&state))
                                    .await;
                            }
                        }
                        Ok(None) | Err(_) => {
                            tokio::time::sleep(RECONNECT_BACKOFF).await;
                        }
                    }
                }
            }
        }
    });
}

async fn handle_apply_theme(ctx: &ServerContext, theme_id: ThemeId) -> Option<IpcEvent> {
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

async fn handle_set_window_border(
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

async fn broadcast_ephemeral_event(
    state: &Arc<Mutex<DaemonState>>,
    payload: IpcEventPayload,
) -> Option<IpcEvent> {
    let mut guard = state.lock().await;
    let event = IpcEvent::new(guard.state_revision(), payload);
    guard.broadcast(&event);
    None
}

fn map_mutation_error(
    result: Result<IpcEvent, DaemonError>,
    rev: u64,
    code: &str,
) -> Option<IpcEvent> {
    match result {
        Ok(_) => None,
        Err(err) => Some(error_event(rev, code, err.to_string())),
    }
}

fn spawn_metrics_publisher(state: Arc<Mutex<DaemonState>>, mut shutdown: watch::Receiver<bool>) {
    const METRICS_INTERVAL: std::time::Duration = std::time::Duration::from_secs(3);

    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(METRICS_INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
                _ = ticker.tick() => {
                    let mut guard = state.lock().await;
                    if guard.has_subscribers() {
                        guard.broadcast_metrics_if_changed();
                    }
                }
            }
        }
    });
}

fn spawn_thumbnail_warmup(
    state: Arc<Mutex<DaemonState>>,
    themes_root: PathBuf,
    xdg: XdgPaths,
    theme_id: ThemeId,
) {
    tokio::spawn(async move {
        let warmup_theme = theme_id.clone();
        let generated = tokio::task::spawn_blocking(move || {
            precompute_missing_thumbnails(&themes_root, &warmup_theme, &xdg)
        })
        .await;

        if let Ok(Ok(count)) = generated
            && count > 0
        {
            debug!(theme = %theme_id, count, "precomputed missing wallpaper thumbnails");
            let mut guard = state.lock().await;
            guard.notify_thumbnails_warmed(&theme_id);
        }
    });
}

fn error_event(state_revision: u64, code: &str, message: String) -> IpcEvent {
    IpcEvent::new(
        state_revision,
        IpcEventPayload::Error {
            code: code.to_owned(),
            message,
        },
    )
}
