mod account_handlers;
mod audio_handlers;
mod clipboard_handlers;
mod dev_hud_handlers;
mod dispatch;
mod files_handlers;
mod files_ops_handlers;
mod files_p2_handlers;
mod files_p3_handlers;
mod files_p4_handlers;
mod gaming_handlers;
mod i3_runtime;
mod labwc_runtime;
mod lockscreen_handlers;
mod media_widget_handlers;
mod monitor_profiles_handlers;
mod net_bt_handlers;
mod notes_md_handlers;
mod notification_handlers;
mod pet_handlers;
mod process_handlers;
mod recorder_handlers;
mod scratchpad_handlers;
mod session_logout;
mod shell_handlers;
mod store_handlers;
mod streamer_handlers;
mod studio_handlers;
mod transport;
mod welcome_handlers;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use aether_compositor::CompositorBackend;
use aether_core::{XdgPaths, resolve_config_home};
use aether_protocol::{IpcEvent, IpcEventPayload};
use tokio::sync::{Mutex, Notify, watch};
use tracing::{info, warn};

use crate::error::DaemonError;
use crate::lockscreen::AuthBackoffGuard;
use crate::settings_runtime::RuntimeControllers;
use crate::state::DaemonState;

use transport::{
    bind_hardened_listener, current_process_uid, detect_compositor_backend,
    display_backend_for_compositor, handle_client, hydrate_initial_workspaces,
    register_compositor_shell_rules, spawn_compositor_event_loop, spawn_metrics_publisher,
    spawn_thumbnail_warmup, spawn_weather_refresher,
};

type FilesWatchSlots = Arc<std::sync::Mutex<Vec<(PathBuf, watch::Sender<bool>)>>>;
type FilesSearchCancelSlot = Arc<std::sync::Mutex<Option<(u64, Arc<AtomicBool>)>>>;

#[derive(Clone)]
struct ServerContext {
    state: Arc<Mutex<DaemonState>>,
    controllers: Arc<Mutex<RuntimeControllers>>,
    compositor: Option<Arc<dyn CompositorBackend>>,
    socket_path: PathBuf,
    auth_backoff: Arc<Mutex<AuthBackoffGuard>>,
    reauth_store: Arc<Mutex<crate::password_runtime::ReauthTokenStore>>,
    lockscreen_ready: Arc<Notify>,
    preload_cancel: Arc<std::sync::Mutex<Option<Arc<AtomicBool>>>>,
    screenshot_countdown_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    screenshot_capture_in_flight: crate::screenshot_runtime::CaptureInFlightFlag,
    bt_scan_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    bt_scanning: Arc<AtomicBool>,
    net_scan_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    net_scanning: Arc<AtomicBool>,
    clipboard_secret_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    clipboard_pins_path: PathBuf,
    audio_watch_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    audio_quick_queue: Arc<std::sync::Mutex<aether_core::CoalescedQuickAudioBatch>>,
    audio_quick_running: Arc<AtomicBool>,
    rnnoise_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    rnnoise_active: Arc<AtomicBool>,
    notification_rules_path: PathBuf,
    notification_snooze_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    notification_snooze_until: Arc<std::sync::atomic::AtomicU64>,
    dev_hud_watch_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    notes_md_watch_cancel: Arc<std::sync::Mutex<Option<watch::Sender<bool>>>>,
    notes_md_last_hash: Arc<std::sync::Mutex<Option<[u8; 32]>>>,
    studio_live_preview: Arc<std::sync::Mutex<Option<studio_handlers::StudioLivePreviewGuard>>>,
    files_watchers: FilesWatchSlots,
    files_search_cancel: FilesSearchCancelSlot,
    files_dup_cancel: FilesSearchCancelSlot,
    files_terminal_history: Arc<std::sync::Mutex<aether_core::FileTerminalHistory>>,
    files_last_view: Arc<std::sync::Mutex<aether_core::ListDirOptions>>,
    files_last_view_path: Arc<std::sync::Mutex<Option<PathBuf>>>,
    files_clipboard: Arc<std::sync::Mutex<aether_protocol::FileClipboardState>>,
    files_jobs: crate::files_jobs::FileJobManager,
    files_undo: Arc<std::sync::Mutex<aether_core::FileUndoStack>>,
    recorder: crate::recorder_runtime::RecorderCoordinator,
    pet_reactions: crate::pet_reactions_runtime::PetReactionCoordinator,
    owner_uid: u32,
    live_reloads_enabled: bool,
}

const RUNTIME_DIR_MODE: u32 = 0o700;
const SOCKET_FILE_MODE: u32 = 0o600;
const DEFAULT_SOCKET_SUBDIR: &str = "aether";
const DEFAULT_SOCKET_FILENAME: &str = "aether.sock";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositorDiscovery {
    AutoDetect,
    Headless,
}

#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub socket_path: PathBuf,
    pub xdg: XdgPaths,
    pub themes_root: PathBuf,
    pub config_home: PathBuf,
    pub compositor_mode: CompositorDiscovery,
}

impl DaemonConfig {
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

pub fn resolve_default_socket_path() -> Result<PathBuf, DaemonError> {
    let runtime_dir = env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or(DaemonError::MissingRuntimeDir)?;
    Ok(PathBuf::from(runtime_dir)
        .join(DEFAULT_SOCKET_SUBDIR)
        .join(DEFAULT_SOCKET_FILENAME))
}

async fn ensure_niri_kdl_on_boot(state: &Arc<Mutex<DaemonState>>) {
    let Some(path) = aether_compositor::default_niri_kdl_path() else {
        return;
    };
    let (tokens, batch) = state.lock().await.niri_sync_snapshot();
    let mut kdl_state = aether_compositor::NiriKdlState::new();
    let _ = kdl_state.apply_theme_tokens(&tokens);
    for action in batch.actions() {
        let _ = kdl_state.apply_action(action);
    }
    if let Err(err) = aether_compositor::ensure_niri_kdl_materialized(&path, &kdl_state) {
        warn!(error = %err, path = %path.display(), "failed to materialize niri_aether.kdl on boot");
    }
}

async fn ensure_sway_theme_conf_on_boot(state: &Arc<Mutex<DaemonState>>) {
    let (out_dir, input, _) = state.lock().await.sway_sync_snapshot();
    if let Err(err) = aether_compositor::ensure_sway_theme_conf_materialized(&out_dir, &input) {
        warn!(error = %err, path = %out_dir.display(), "failed to materialize sway/aether-theme.conf on boot");
    }
}

async fn ensure_labwc_themerc_on_boot(state: &Arc<Mutex<DaemonState>>) {
    let (out_dir, input) = state.lock().await.labwc_sync_snapshot();
    if let Err(err) =
        aether_compositor::ensure_labwc_themerc_override_materialized(&out_dir, &input)
    {
        warn!(error = %err, path = %out_dir.display(), "failed to materialize labwc/themerc-override on boot");
    }
}

async fn ensure_mangowc_theme_conf_on_boot(state: &Arc<Mutex<DaemonState>>) {
    let (out_dir, input) = state.lock().await.mangowc_sync_snapshot();
    if let Err(err) = aether_compositor::ensure_mangowc_theme_conf_materialized(&out_dir, &input) {
        warn!(error = %err, path = %out_dir.display(), "failed to materialize mangowc/aether-theme.conf on boot");
    }
}

async fn ensure_river_theme_script_on_boot(state: &Arc<Mutex<DaemonState>>) {
    let (out_dir, input, _) = state.lock().await.river_sync_snapshot();
    if let Err(err) = aether_compositor::ensure_river_theme_script_materialized(&out_dir, &input) {
        warn!(error = %err, path = %out_dir.display(), "failed to materialize river/aether-theme.sh on boot");
    }
}

pub(super) async fn sync_x11_bridges(state: &Arc<Mutex<DaemonState>>) {
    let (out_dir, input, is_x11) = {
        let guard = state.lock().await;
        let active = guard.active_state();
        let x11 = active.display_backend.as_deref() == Some("x11");
        let (cursor_theme, cursor_size) = guard.effective_cursor_target();
        let dir = guard
            .i3_sync_snapshot()
            .0
            .parent()
            .map_or_else(|| std::path::PathBuf::from("x11"), |p| p.join("x11"));
        let palette = aether_core::X11PaletteInput::from_mode_and_accent(
            active.mode,
            active.accent_color.as_str(),
            active.secondary_color.as_ref().map(|c| c.as_str()),
            &cursor_theme,
            u16::try_from(cursor_size.value()).unwrap_or(24),
        );
        (dir, palette, x11)
    };
    let xr_path = match aether_core::write_xresources_atomic(&out_dir, &input) {
        Ok(path) => Some(path),
        Err(err) => {
            warn!(error = %err, path = %out_dir.display(), "failed to write aether.Xresources");
            None
        }
    };
    if let Err(err) = aether_core::write_rofi_theme_atomic(&out_dir, &input) {
        warn!(error = %err, path = %out_dir.display(), "failed to write aether-rofi.rasi");
    }
    if is_x11 && let Some(path) = xr_path {
        let mut cmd = tokio::process::Command::new("xrdb");
        cmd.arg("-merge").arg(&path).kill_on_drop(true);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), cmd.status()).await;
    }
}

async fn ensure_i3_theme_conf_on_boot(state: &Arc<Mutex<DaemonState>>) {
    let (out_dir, active, effects, _) = state.lock().await.i3_sync_snapshot();
    let theme_cfg = i3_runtime::build_i3_theme_config(&active);
    let picom_cfg = i3_runtime::build_picom_config(&active, &effects);
    if !out_dir
        .join(aether_compositor::I3_THEME_CONF_FILENAME)
        .exists()
        && let Err(err) = aether_compositor::write_i3_theme_conf_atomic(&out_dir, &theme_cfg)
    {
        warn!(error = %err, path = %out_dir.display(), "failed to materialize i3/aether-theme.conf on boot");
    }
    if !out_dir
        .join(aether_compositor::PICOM_CONF_FILENAME)
        .exists()
        && let Err(err) = aether_compositor::write_picom_conf_atomic(&out_dir, &picom_cfg)
    {
        warn!(error = %err, path = %out_dir.display(), "failed to materialize i3/picom.conf on boot");
    }
}

async fn sync_tier2_theme(
    state: &Arc<Mutex<DaemonState>>,
    backend: &Arc<dyn CompositorBackend>,
) -> bool {
    match backend.name() {
        "labwc" => {
            let (out_dir, input) = state.lock().await.labwc_sync_snapshot();
            if let Err(err) =
                aether_compositor::write_labwc_themerc_override_from_input(&out_dir, &input)
            {
                warn!(error = %err, path = %out_dir.display(), "failed to write labwc/themerc-override");
                return true;
            }
            if let Err(err) = labwc_runtime::trigger_labwc_reconfigure().await {
                warn!(error = %err, "failed to reconfigure labwc");
            }
            true
        }
        "mangowc" => {
            let (out_dir, input) = state.lock().await.mangowc_sync_snapshot();
            if let Err(err) = aether_compositor::write_mangowc_theme_conf_atomic(&out_dir, &input) {
                warn!(error = %err, path = %out_dir.display(), "failed to write mangowc/aether-theme.conf");
            }
            true
        }
        "river" => {
            let (out_dir, input, batch) = state.lock().await.river_sync_snapshot();
            if let Err(err) = aether_compositor::write_river_theme_script_atomic(&out_dir, &input) {
                warn!(error = %err, path = %out_dir.display(), "failed to write river/aether-theme.sh");
            }
            if let Err(err) = backend.dispatch_batch(&batch).await {
                warn!(error = %err, "failed to sync river theme state");
            }
            true
        }
        _ => false,
    }
}

async fn sync_tier3_theme(
    state: &Arc<Mutex<DaemonState>>,
    backend: &Arc<dyn CompositorBackend>,
) -> bool {
    let (base_dir, active, effects, cursor_theme, cursor_size, batch) = {
        let guard = state.lock().await;
        let (i3_dir, active, effects, batch) = guard.i3_sync_snapshot();
        let gen_dir = i3_dir.parent().map_or_else(
            || std::path::PathBuf::from("."),
            std::path::Path::to_path_buf,
        );
        let (c_theme, c_size) = guard.effective_cursor_target();
        (
            gen_dir,
            active,
            effects,
            c_theme,
            u16::try_from(c_size.value()).unwrap_or(24),
            batch,
        )
    };
    match backend.name() {
        "bspwm" => {
            let input = aether_compositor::BspwmThemeInput::from_mode_and_accent(
                active.mode,
                active.accent_color.clone(),
                active.geometry.clone(),
            );
            let _ =
                aether_compositor::write_bspwm_theme_script_atomic(&base_dir.join("bspwm"), &input);
            sync_x11_bridges(state).await;
            true
        }
        "openbox" => {
            let input = aether_compositor::StackingThemeInput::from_mode_and_accent(
                active.mode,
                active.accent_color.clone(),
            );
            let dir = base_dir.join("openbox");
            let _ = aether_compositor::write_openbox_themerc_atomic(&dir, &input);
            let _ = aether_compositor::write_openbox_picom_atomic(
                &dir,
                &active.geometry,
                &effects,
                active.eco_mode,
            );
            let _ = backend.dispatch_batch(&batch).await;
            sync_x11_bridges(state).await;
            true
        }
        "qtile" => {
            let mut input = aether_compositor::QtileThemeInput::from_mode_and_accent(
                active.active_theme.as_str(),
                active.mode,
                active.accent_color.clone(),
            );
            input.border_width = active.geometry.border_size;
            input.margin_px = active.geometry.gaps_in;
            input.cursor_theme = cursor_theme;
            input.cursor_size = cursor_size;
            let _ =
                aether_compositor::write_qtile_palette_py_atomic(&base_dir.join("qtile"), &input);
            let _ = backend.dispatch_batch(&batch).await;
            if active.display_backend.as_deref() == Some("x11") {
                sync_x11_bridges(state).await;
            }
            true
        }
        "awesome" => {
            let mut input = aether_compositor::AwesomeThemeInput::from_mode_and_accent(
                active.active_theme.as_str(),
                active.mode,
                active.accent_color.clone(),
            );
            input.border_width = active.geometry.border_size;
            input.useless_gap = active.geometry.gaps_in;
            input.wallpaper_path = active
                .wallpapers
                .values()
                .next()
                .map(|w| w.path.as_str().to_owned());
            let _ = aether_compositor::write_awesome_theme_lua_atomic(
                &base_dir.join("awesome"),
                &input,
            );
            let _ = backend.dispatch_batch(&batch).await;
            sync_x11_bridges(state).await;
            true
        }
        _ => false,
    }
}

pub(super) async fn sync_compositor_theme(
    state: &Arc<Mutex<DaemonState>>,
    compositor: Option<&Arc<dyn CompositorBackend>>,
) {
    let Some(backend) = compositor else {
        return;
    };
    if sync_tier2_theme(state, backend).await || sync_tier3_theme(state, backend).await {
        return;
    }
    if backend.name() == "i3" {
        let (output_dir, active, effects, batch) = state.lock().await.i3_sync_snapshot();
        let theme_cfg = i3_runtime::build_i3_theme_config(&active);
        let picom_cfg = i3_runtime::build_picom_config(&active, &effects);
        let Ok(owner_uid) = current_process_uid() else {
            return;
        };
        let runner = i3_runtime::SystemPicomReloadRunner;
        if let Err(err) = i3_runtime::sync_i3_theme_and_picom(i3_runtime::I3SyncRequest {
            output_dir: &output_dir,
            theme_cfg: &theme_cfg,
            picom_cfg: &picom_cfg,
            batch: &batch,
            backend: backend.as_ref(),
            proc_dir: std::path::Path::new("/proc"),
            owner_uid,
            reload_runner: &runner,
        })
        .await
        {
            warn!(error = %err, "failed to sync i3 theme and picom state");
        }
        let wall_path = active
            .wallpapers
            .values()
            .next()
            .map(|w| std::path::PathBuf::from(w.path.as_str()));
        crate::x11_wallpaper::apply_static_x11_wallpaper_from_env(
            wall_path.as_deref(),
            active.accent_color.as_str(),
        )
        .await;
        sync_x11_bridges(state).await;
        return;
    }
    if backend.name() == "niri" {
        let (tokens, batch) = state.lock().await.niri_sync_snapshot();
        if let Err(err) = backend.sync_niri_theme(&tokens, &batch).await {
            warn!(error = %err, "failed to sync niri theme state");
        }
        return;
    }
    if backend.name() != "sway" {
        return;
    }
    let (out_dir, input, batch) = state.lock().await.sway_sync_snapshot();
    if let Err(err) = aether_compositor::write_sway_theme_conf_atomic(&out_dir, &input) {
        warn!(error = %err, path = %out_dir.display(), "failed to write sway/aether-theme.conf");
    }
    if let Err(err) = backend.dispatch_batch(&batch).await {
        warn!(error = %err, "failed to sync compositor theme state");
    }
}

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
    let clipboard_pins_path =
        crate::clipboard_runtime::resolve_clipboard_pins_path(config.xdg.state_generated_dir());
    let notification_rules_path =
        notification_handlers::resolve_rules_path(config.xdg.state_generated_dir());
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
    let pet_reactions = crate::pet_reactions_runtime::PetReactionCoordinator::new();
    let compositor = initialize_compositor(
        config.compositor_mode,
        live_reloads_enabled,
        &state,
        &controllers,
        &pet_reactions,
        &shutdown,
    )
    .await;
    gaming_handlers::hydrate_and_recover_gaming(&state, compositor.as_ref()).await;
    monitor_profiles_handlers::hydrate_monitor_profiles(&state, compositor.as_ref()).await;
    let ctx = build_server_context(ServerContextInit {
        state,
        controllers,
        compositor: compositor.clone(),
        socket_path: config.socket_path.clone(),
        clipboard_pins_path,
        notification_rules_path,
        pet_reactions,
        owner_uid: expected_uid,
        live_reloads_enabled,
    });
    notes_md_handlers::sync_notes_markdown_watcher(&ctx).await;
    if let Some(local_api_runtime) =
        crate::local_api_server::load_local_api_runtime_from_config_home(&config.config_home)
        && let Err(err) = crate::local_api_server::spawn_local_api_server(
            local_api_runtime,
            Arc::clone(&ctx.state),
            ctx.compositor.clone(),
            shutdown.clone(),
        )
        .await
    {
        warn!(error = %err, "failed to start opt-in local API listener");
    }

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

    shutdown_background_tasks(&ctx).await;
    let _ = fs::remove_file(&config.socket_path);
    info!("aetherd IPC server shut down cleanly");
    Ok(())
}

async fn initialize_compositor(
    mode: CompositorDiscovery,
    live_reloads_enabled: bool,
    state: &Arc<Mutex<DaemonState>>,
    controllers: &Arc<Mutex<RuntimeControllers>>,
    pet_reactions: &crate::pet_reactions_runtime::PetReactionCoordinator,
    shutdown: &watch::Receiver<bool>,
) -> Option<Arc<dyn CompositorBackend>> {
    let compositor = match mode {
        CompositorDiscovery::AutoDetect => detect_compositor_backend(),
        CompositorDiscovery::Headless => None,
    };
    let comp_name = compositor.as_ref().map(|backend| backend.name());
    let display_kind = display_backend_for_compositor(comp_name);
    let env_snapshot = aether_core::EditionEnvSnapshot::from_process_env();
    let active_edition = aether_core::resolve_edition_from_env(&env_snapshot).or_else(|| {
        comp_name.and_then(|name| match name {
            "hyprland" => Some(aether_protocol::EditionId::Hyprland),
            "niri" => Some(aether_protocol::EditionId::Niri),
            "sway" => Some(aether_protocol::EditionId::Sway),
            "swayfx" => Some(aether_protocol::EditionId::SwayFx),
            "river" => Some(aether_protocol::EditionId::River),
            "labwc" => Some(aether_protocol::EditionId::Labwc),
            "mangowc" => Some(aether_protocol::EditionId::Mangowc),
            "i3" => Some(aether_protocol::EditionId::I3),
            "bspwm" => Some(aether_protocol::EditionId::Bspwm),
            "openbox" => Some(aether_protocol::EditionId::Openbox),
            "qtile" => Some(aether_protocol::EditionId::Qtile),
            "awesome" => Some(aether_protocol::EditionId::Awesome),
            _ => None,
        })
    });
    let edition_profile = active_edition.map(aether_core::profile_for_edition);
    {
        let mut guard = state.lock().await;
        guard.set_compositor_info(comp_name, display_kind);
        guard.set_edition_info(active_edition, edition_profile);
    }
    if live_reloads_enabled && comp_name == Some("niri") {
        ensure_niri_kdl_on_boot(state).await;
    }
    if live_reloads_enabled && matches!(comp_name, Some("sway" | "swayfx")) {
        ensure_sway_theme_conf_on_boot(state).await;
    }
    if live_reloads_enabled && comp_name == Some("labwc") {
        ensure_labwc_themerc_on_boot(state).await;
    }
    if live_reloads_enabled && comp_name == Some("mangowc") {
        ensure_mangowc_theme_conf_on_boot(state).await;
    }
    if live_reloads_enabled && comp_name == Some("river") {
        ensure_river_theme_script_on_boot(state).await;
    }
    if live_reloads_enabled && comp_name == Some("i3") {
        ensure_i3_theme_conf_on_boot(state).await;
    }
    if let Some(backend) = compositor.as_ref() {
        hydrate_initial_workspaces(state, backend).await;
        if live_reloads_enabled {
            register_compositor_shell_rules(backend).await;
            sync_compositor_theme(state, compositor.as_ref()).await;
            let (theme_id, cursor_theme, cursor_size, display_backend) = {
                let guard = state.lock().await;
                let (c_theme, c_size) = guard.effective_cursor_target();
                let active = guard.active_state();
                (
                    guard.active_theme_id(),
                    c_theme,
                    c_size,
                    active.display_backend,
                )
            };
            crate::cursor_runtime::hydrate_session_cursor(
                theme_id,
                cursor_theme,
                cursor_size,
                comp_name,
                display_backend.as_deref(),
                Some(backend.as_ref()),
            )
            .await;
        }
        if let Some(listener_backend) = backend.clone_event_listener() {
            spawn_compositor_event_loop(
                Arc::clone(state),
                Arc::clone(controllers),
                pet_reactions.clone(),
                live_reloads_enabled,
                listener_backend,
                shutdown.clone(),
            );
        }
    }
    compositor
}

struct ServerContextInit {
    state: Arc<Mutex<DaemonState>>,
    controllers: Arc<Mutex<RuntimeControllers>>,
    compositor: Option<Arc<dyn CompositorBackend>>,
    socket_path: PathBuf,
    clipboard_pins_path: PathBuf,
    notification_rules_path: PathBuf,
    pet_reactions: crate::pet_reactions_runtime::PetReactionCoordinator,
    owner_uid: u32,
    live_reloads_enabled: bool,
}

fn build_server_context(init: ServerContextInit) -> ServerContext {
    ServerContext {
        state: init.state,
        controllers: init.controllers,
        compositor: init.compositor,
        socket_path: init.socket_path,
        auth_backoff: Arc::new(Mutex::new(AuthBackoffGuard::new())),
        reauth_store: Arc::new(Mutex::new(crate::password_runtime::ReauthTokenStore::new())),
        lockscreen_ready: Arc::new(Notify::new()),
        preload_cancel: Arc::new(std::sync::Mutex::new(None)),
        screenshot_countdown_cancel: Arc::new(std::sync::Mutex::new(None)),
        screenshot_capture_in_flight: crate::screenshot_runtime::CaptureInFlightFlag::new(),
        bt_scan_cancel: Arc::new(std::sync::Mutex::new(None)),
        bt_scanning: Arc::new(AtomicBool::new(false)),
        net_scan_cancel: Arc::new(std::sync::Mutex::new(None)),
        net_scanning: Arc::new(AtomicBool::new(false)),
        clipboard_secret_cancel: Arc::new(std::sync::Mutex::new(None)),
        clipboard_pins_path: init.clipboard_pins_path,
        audio_watch_cancel: Arc::new(std::sync::Mutex::new(None)),
        audio_quick_queue: Arc::new(std::sync::Mutex::new(
            aether_core::CoalescedQuickAudioBatch::default(),
        )),
        audio_quick_running: Arc::new(AtomicBool::new(false)),
        rnnoise_cancel: Arc::new(std::sync::Mutex::new(None)),
        rnnoise_active: Arc::new(AtomicBool::new(false)),
        notification_rules_path: init.notification_rules_path,
        notification_snooze_cancel: Arc::new(std::sync::Mutex::new(None)),
        notification_snooze_until: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        dev_hud_watch_cancel: Arc::new(std::sync::Mutex::new(None)),
        notes_md_watch_cancel: Arc::new(std::sync::Mutex::new(None)),
        notes_md_last_hash: Arc::new(std::sync::Mutex::new(None)),
        studio_live_preview: Arc::new(std::sync::Mutex::new(None)),
        files_watchers: Arc::new(std::sync::Mutex::new(Vec::new())),
        files_search_cancel: Arc::new(std::sync::Mutex::new(None)),
        files_dup_cancel: Arc::new(std::sync::Mutex::new(None)),
        files_terminal_history: Arc::new(std::sync::Mutex::new(
            aether_core::FileTerminalHistory::new(),
        )),
        files_last_view: Arc::new(std::sync::Mutex::new(aether_core::ListDirOptions::default())),
        files_last_view_path: Arc::new(std::sync::Mutex::new(None)),
        files_clipboard: Arc::new(std::sync::Mutex::new(
            aether_protocol::FileClipboardState::default(),
        )),
        files_jobs: crate::files_jobs::FileJobManager::new(),
        files_undo: Arc::new(std::sync::Mutex::new(aether_core::FileUndoStack::new())),
        recorder: crate::recorder_runtime::RecorderCoordinator::new(),
        pet_reactions: init.pet_reactions,
        owner_uid: init.owner_uid,
        live_reloads_enabled: init.live_reloads_enabled,
    }
}

async fn shutdown_background_tasks(ctx: &ServerContext) {
    if let Some(tx) = ctx
        .clipboard_secret_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        let _ = tx.send(true);
    }
    audio_handlers::shutdown_audio_mixer(ctx);
    dev_hud_handlers::shutdown_dev_hud(ctx);
    notes_md_handlers::shutdown_notes_markdown_watcher(ctx);
    files_handlers::shutdown_files(ctx);
    files_p2_handlers::shutdown_files_jobs(ctx);
    notification_handlers::shutdown_notification_snooze(ctx);
    gaming_handlers::shutdown_gaming(ctx).await;
    recorder_handlers::shutdown_recorder(ctx);
    pet_handlers::shutdown_pet_reactions(ctx);
    shutdown_net_bt(ctx).await;
    ctx.controllers.lock().await.sound.stop_zen_ambient();
    ctx.controllers.lock().await.night_light.stop();
}

async fn shutdown_net_bt(ctx: &ServerContext) {
    if ctx
        .net_scanning
        .swap(false, std::sync::atomic::Ordering::SeqCst)
        && let Some(tx) = ctx
            .net_scan_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    {
        let _ = tx.send(true);
    }
    if ctx
        .bt_scanning
        .swap(false, std::sync::atomic::Ordering::SeqCst)
    {
        if let Some(tx) = ctx
            .bt_scan_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            let _ = tx.send(true);
        }
        crate::net_bt_runtime::stop_bluetooth_scan_command().await;
    }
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

fn error_event(state_revision: u64, code: &str, message: String) -> IpcEvent {
    IpcEvent::new(
        state_revision,
        IpcEventPayload::Error {
            code: code.to_owned(),
            message,
        },
    )
}
