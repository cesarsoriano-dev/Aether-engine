use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use aether_compositor::{
    CompositorBackend, CompositorEvent, FeatureToggle, HyprlandBackend, HyprlandPaths, I3Backend,
    NiriBackend, RiverBackend, SurgicalWindowRule, SwayBackend, WaylandStdBackend,
    detect_river_env, detect_wayland_std_flavor,
};
use aether_core::{
    DEFAULT_MEDIA_CACHE_QUOTA_BYTES, PreloadOutcome, XdgPaths,
    precompute_missing_default_theme_thumbnails, precompute_missing_thumbnails,
    speculative_preload_next_wallpaper,
};
use aether_protocol::{
    IpcEvent, IpcRequest, MAX_IPC_FRAME_BYTES, ThemeId, WeatherLocation, decode_ndjson,
    encode_ndjson,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{Mutex, mpsc, watch};
use tracing::debug;

use crate::error::DaemonError;
use crate::settings_runtime::RuntimeControllers;
use crate::state::DaemonState;
use crate::weather::{WEATHER_CACHE_TTL, fetch_weather_state};

use super::dispatch::dispatch_command;
use super::{RUNTIME_DIR_MODE, SOCKET_FILE_MODE, ServerContext, error_event};

pub(super) fn bind_hardened_listener(socket_path: &Path) -> Result<UnixListener, DaemonError> {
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

pub(super) fn current_process_uid() -> Result<u32, DaemonError> {
    let proc_self = Path::new("/proc/self");
    let meta = fs::metadata(proc_self).map_err(|source| DaemonError::Io {
        path: proc_self.to_path_buf(),
        source,
    })?;
    Ok(meta.uid())
}

pub(super) fn verify_peer_uid(stream: &UnixStream, expected_uid: u32) -> Result<(), DaemonError> {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CompositorKind {
    Hyprland,
    Niri,
    Sway,
    River,
    Labwc,
    Mangowc,
    I3,
    Bspwm,
    Openbox,
    Qtile,
    Awesome,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct CompositorEnvSnapshot<'a> {
    pub hypr_sig: Option<&'a str>,
    pub niri_sock: Option<&'a str>,
    pub sway_sock: Option<&'a str>,
    pub river_env: Option<&'a str>,
    pub labwc_pid: Option<&'a str>,
    pub mangowc_env: Option<&'a str>,
    pub xdg_current_desktop: Option<&'a str>,
    pub wayland_display: Option<&'a str>,
    pub i3_sock: Option<&'a str>,
    pub bspc_socket: Option<&'a str>,
    pub qtile_socket: Option<&'a str>,
    pub qtile_xephyr: Option<&'a str>,
}

fn has_non_empty(value: Option<&str>) -> bool {
    value.is_some_and(|raw| !raw.trim().is_empty())
}

fn desktop_has_token(xdg_current_desktop: Option<&str>, target: &str) -> bool {
    xdg_current_desktop.is_some_and(|raw| {
        raw.to_ascii_lowercase()
            .split(':')
            .any(|part| part.trim() == target)
    })
}

fn select_tier3_compositor(snap: &CompositorEnvSnapshot<'_>) -> Option<CompositorKind> {
    if has_non_empty(snap.i3_sock) || desktop_has_token(snap.xdg_current_desktop, "i3") {
        return Some(CompositorKind::I3);
    }
    if has_non_empty(snap.bspc_socket) || desktop_has_token(snap.xdg_current_desktop, "bspwm") {
        return Some(CompositorKind::Bspwm);
    }
    if desktop_has_token(snap.xdg_current_desktop, "openbox") {
        return Some(CompositorKind::Openbox);
    }
    if aether_compositor::detect_qtile_env(
        snap.xdg_current_desktop,
        snap.qtile_socket,
        snap.qtile_xephyr,
    ) {
        return Some(CompositorKind::Qtile);
    }
    if desktop_has_token(snap.xdg_current_desktop, "awesome") {
        return Some(CompositorKind::Awesome);
    }
    None
}

pub(super) fn select_compositor_kind_from_env(
    snap: &CompositorEnvSnapshot<'_>,
) -> Option<CompositorKind> {
    if has_non_empty(snap.hypr_sig) {
        return Some(CompositorKind::Hyprland);
    }
    if has_non_empty(snap.niri_sock) {
        return Some(CompositorKind::Niri);
    }
    if has_non_empty(snap.sway_sock) {
        return Some(CompositorKind::Sway);
    }
    if detect_river_env(snap.xdg_current_desktop, snap.river_env) {
        return Some(CompositorKind::River);
    }
    if let Some(flavor) =
        detect_wayland_std_flavor(snap.labwc_pid, snap.mangowc_env, snap.xdg_current_desktop)
    {
        match flavor {
            aether_compositor::WaylandStdFlavor::Labwc => return Some(CompositorKind::Labwc),
            aether_compositor::WaylandStdFlavor::Mangowc => return Some(CompositorKind::Mangowc),
            aether_compositor::WaylandStdFlavor::GenericWlroots => {}
        }
    }
    let is_qtile = aether_compositor::detect_qtile_env(
        snap.xdg_current_desktop,
        snap.qtile_socket,
        snap.qtile_xephyr,
    );
    if is_qtile && has_non_empty(snap.wayland_display) {
        return Some(CompositorKind::Qtile);
    }
    if has_non_empty(snap.wayland_display) {
        return None;
    }
    select_tier3_compositor(snap)
}

#[cfg(test)]
pub(super) fn select_compositor_kind(
    hypr_sig: Option<&str>,
    niri_sock: Option<&str>,
    sway_sock: Option<&str>,
    wayland_display: Option<&str>,
    i3_sock: Option<&str>,
) -> Option<CompositorKind> {
    select_compositor_kind_from_env(&CompositorEnvSnapshot {
        hypr_sig,
        niri_sock,
        sway_sock,
        wayland_display,
        i3_sock,
        ..CompositorEnvSnapshot::default()
    })
}

pub(super) fn display_backend_for_compositor(
    compositor_name: Option<&str>,
) -> Option<&'static str> {
    match compositor_name {
        Some("i3" | "bspwm" | "openbox" | "awesome") => Some("x11"),
        Some("hyprland" | "niri" | "sway" | "swayfx" | "river" | "labwc" | "mangowc") => {
            Some("wayland")
        }
        _ => match crate::display_backend::detect_display_backend_from_env() {
            Some(crate::display_backend::DisplayBackendKind::Wayland) => Some("wayland"),
            Some(crate::display_backend::DisplayBackendKind::X11) => Some("x11"),
            None => None,
        },
    }
}

pub(super) fn detect_compositor_backend() -> Option<Arc<dyn CompositorBackend>> {
    let hypr_sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok();
    let niri_sock = std::env::var("NIRI_SOCKET").ok();
    let sway_sock = std::env::var("SWAYSOCK").ok();
    let river_env = std::env::var("RIVER_ENV").ok();
    let labwc_pid = std::env::var("LABWC_PID").ok();
    let mangowc_env = std::env::var("MANGOWC").ok();
    let xdg_current_desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    let i3_sock = std::env::var("I3SOCK").ok();
    let bspc_socket = std::env::var("BSPWM_SOCKET").ok();
    let qtile_socket = std::env::var("QTILE_SOCKET").ok();
    let qtile_xephyr = std::env::var("QTILE_XEPHYR").ok();

    match select_compositor_kind_from_env(&CompositorEnvSnapshot {
        hypr_sig: hypr_sig.as_deref(),
        niri_sock: niri_sock.as_deref(),
        sway_sock: sway_sock.as_deref(),
        river_env: river_env.as_deref(),
        labwc_pid: labwc_pid.as_deref(),
        mangowc_env: mangowc_env.as_deref(),
        xdg_current_desktop: xdg_current_desktop.as_deref(),
        wayland_display: wayland_display.as_deref(),
        i3_sock: i3_sock.as_deref(),
        bspc_socket: bspc_socket.as_deref(),
        qtile_socket: qtile_socket.as_deref(),
        qtile_xephyr: qtile_xephyr.as_deref(),
    })? {
        CompositorKind::Hyprland => HyprlandBackend::from_env()
            .ok()
            .map(|b| Arc::new(b) as Arc<dyn CompositorBackend>),
        CompositorKind::Niri => NiriBackend::from_env()
            .ok()
            .map(|b| Arc::new(b) as Arc<dyn CompositorBackend>),
        CompositorKind::Sway => SwayBackend::from_env()
            .ok()
            .map(|b| Arc::new(b) as Arc<dyn CompositorBackend>),
        CompositorKind::River => RiverBackend::from_env()
            .or_else(|| {
                Some(RiverBackend::with_transport(Box::new(
                    aether_compositor::SystemRiverctlTransport,
                )))
            })
            .map(|b| Arc::new(b) as Arc<dyn CompositorBackend>),
        CompositorKind::Labwc => WaylandStdBackend::from_env()
            .or_else(|| {
                Some(WaylandStdBackend::with_transport(
                    aether_compositor::WaylandStdFlavor::Labwc,
                    Box::new(aether_compositor::UnconnectedWaylandStdTransport),
                ))
            })
            .map(|b| Arc::new(b) as Arc<dyn CompositorBackend>),
        CompositorKind::Mangowc => Some(Arc::new(aether_compositor::MangoBackend::new(Box::new(
            aether_compositor::UnconnectedMangoTransport,
        ))) as Arc<dyn CompositorBackend>),
        CompositorKind::I3 => I3Backend::from_env()
            .ok()
            .map(|b| Arc::new(b) as Arc<dyn CompositorBackend>),
        CompositorKind::Bspwm => Some(Arc::new(aether_compositor::BspwmBackend::with_transport(
            Box::new(aether_compositor::SystemBspcTransport),
        )) as Arc<dyn CompositorBackend>),
        CompositorKind::Openbox => Some(
            Arc::new(aether_compositor::OpenboxBackend::with_transport(Box::new(
                aether_compositor::SystemOpenboxTransport,
            ))) as Arc<dyn CompositorBackend>,
        ),
        CompositorKind::Qtile => Some(Arc::new(aether_compositor::QtileBackend::with_transport(
            Box::new(aether_compositor::SystemQtileTransport),
        )) as Arc<dyn CompositorBackend>),
        CompositorKind::Awesome => Some(
            Arc::new(aether_compositor::AwesomeBackend::with_transport(Box::new(
                aether_compositor::SystemAwesomeTransport,
            ))) as Arc<dyn CompositorBackend>,
        ),
    }
}

pub(super) async fn handle_client(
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

pub(super) fn spawn_oneshot_weather_fetch(
    state: Arc<Mutex<DaemonState>>,
    location: Option<WeatherLocation>,
) {
    tokio::spawn(async move {
        let result_state = fetch_weather_state(location.as_ref()).await;
        state.lock().await.apply_weather_state(result_state);
    });
}

pub(super) fn spawn_weather_refresher(
    state: Arc<Mutex<DaemonState>>,
    mut shutdown: watch::Receiver<bool>,
) {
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

pub(super) async fn hydrate_initial_workspaces(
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
    if matches!(backend.name(), "sway" | "swayfx")
        && let Ok(Some(sway_state)) = backend.query_sway_state().await
    {
        state.lock().await.set_sway_state(Some(sway_state));
    }
    if backend.name() == "labwc"
        && let Ok(Some(taskbar)) = backend.query_labwc_taskbar().await
    {
        state.lock().await.set_labwc_taskbar(Some(taskbar));
    }
    if matches!(backend.name(), "mangowc" | "river")
        && let Ok(Some(tag_state)) = backend.query_tag_bitmask_state().await
    {
        state.lock().await.set_tag_bitmask_state(Some(tag_state));
    }
}

const HYPR_LUA_SHELL_RULES_PAYLOAD: &str = "eval hl.window_rule({ name = \"aether_settings_hub\", match = { title = \"^Aether Settings Hub$\" }, float = true, center = true, border_size = 0 }); hl.window_rule({ name = \"aether_screenshot_pin\", match = { title = \"^Aether Screenshot Pin$\" }, float = true, pin = true, border_size = 0 }); hl.layer_rule({ name = \"aether_layer_blur\", match = { namespace = \"^(aether:bar|aether:picker|aether:hub|aether:popover|aether:widget-popover|aether:osd|aether:launcher|aether:dock|aether:notifications|aether:clipboard|aether:welcome|aether:screenshot-bar)$\" }, blur = true, ignore_alpha = 0.25 }); hl.layer_rule({ name = \"aether_screenshot_no_anim\", match = { namespace = \"^(aether:screenshot-bar|aether:screenshot)$\" }, no_anim = true })";
const HYPR_CLASSIC_HUB_RULES_PAYLOAD: &str = "[[BATCH]] keyword windowrule float on, match:title ^Aether Settings Hub$; keyword windowrule center on, match:title ^Aether Settings Hub$; keyword windowrule border_size 0, match:title ^Aether Settings Hub$; keyword windowrule float on, match:title ^Aether Screenshot Pin$; keyword windowrule pin on, match:title ^Aether Screenshot Pin$; keyword windowrule border_size 0, match:title ^Aether Screenshot Pin$; keyword layerrule no_anim on, match:namespace ^(aether:screenshot-bar|aether:screenshot)$";

pub(super) async fn register_compositor_shell_rules(compositor: &Arc<dyn CompositorBackend>) {
    if compositor.name() != "hyprland" {
        return;
    }
    let Ok(paths) = HyprlandPaths::from_env() else {
        return;
    };
    register_hyprland_shell_rules_on_socket(&paths.command_socket).await;
}

async fn register_hyprland_shell_rules_on_socket(socket_path: &Path) {
    let reply = send_hyprland_raw(socket_path, HYPR_LUA_SHELL_RULES_PAYLOAD).await;
    let lua_failed = match reply {
        Ok(text) => text.contains("unknown request") || text.contains("error"),
        Err(_) => true,
    };
    if lua_failed {
        let _ = send_hyprland_raw(socket_path, HYPR_CLASSIC_HUB_RULES_PAYLOAD).await;
    }
}

async fn send_hyprland_raw(socket_path: &Path, payload: &str) -> std::io::Result<String> {
    let mut stream = UnixStream::connect(socket_path).await?;
    stream.write_all(payload.as_bytes()).await?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await?;
    Ok(reply)
}

pub(super) fn spawn_compositor_event_loop(
    state: Arc<Mutex<DaemonState>>,
    controllers: Arc<Mutex<RuntimeControllers>>,
    pet_reactions: crate::pet_reactions_runtime::PetReactionCoordinator,
    live_reloads_enabled: bool,
    mut listener: Box<dyn CompositorBackend>,
    mut shutdown: watch::Receiver<bool>,
) {
    const RECONNECT_BACKOFF: std::time::Duration = std::time::Duration::from_secs(2);

    tokio::spawn(async move {
        let mut was_disconnected = false;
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
                            if was_disconnected {
                                was_disconnected = false;
                                if live_reloads_enabled {
                                    let (theme_id, cursor_theme, cursor_size, comp_name, display_backend) = {
                                        let guard = state.lock().await;
                                        let (c_theme, c_size) = guard.effective_cursor_target();
                                        let active = guard.active_state();
                                        (
                                            guard.active_theme_id(),
                                            c_theme,
                                            c_size,
                                            active.compositor,
                                            active.display_backend,
                                        )
                                    };
                                    crate::cursor_runtime::hydrate_session_cursor(
                                        theme_id,
                                        cursor_theme,
                                        cursor_size,
                                        comp_name.as_deref(),
                                        display_backend.as_deref(),
                                        Some(listener.as_ref()),
                                    )
                                    .await;
                                }
                            }
                            handle_compositor_event_live(
                                event,
                                &state,
                                &controllers,
                                &pet_reactions,
                                live_reloads_enabled,
                                listener.as_ref(),
                            )
                            .await;
                        }
                        Ok(None) | Err(_) => {
                            was_disconnected = true;
                            tokio::time::sleep(RECONNECT_BACKOFF).await;
                        }
                    }
                }
            }
        }
    });
}

struct CompositorEventSideEffects {
    hub_window_id: Option<aether_protocol::WindowId>,
    active_class: Option<Option<String>>,
    active_title: Option<String>,
    submap: Option<String>,
    monitor_hotplug: bool,
    needs_snapshot_refresh: bool,
    needs_sway_refresh: bool,
}

fn extract_event_side_effects(event: &CompositorEvent) -> CompositorEventSideEffects {
    const SETTINGS_HUB_WINDOW_TITLE: &str = "Aether Settings Hub";

    let mut out = CompositorEventSideEffects {
        hub_window_id: None,
        active_class: None,
        active_title: None,
        submap: None,
        monitor_hotplug: false,
        needs_snapshot_refresh: false,
        needs_sway_refresh: false,
    };
    match event {
        CompositorEvent::WindowOpened {
            window_id, title, ..
        } if title == SETTINGS_HUB_WINDOW_TITLE => {
            out.hub_window_id = Some(window_id.clone());
            out.needs_sway_refresh = true;
        }
        CompositorEvent::WindowOpened { .. }
        | CompositorEvent::WorkspaceCreated { .. }
        | CompositorEvent::WorkspaceDestroyed { .. }
        | CompositorEvent::WindowMovedToWorkspace { .. } => {
            out.needs_sway_refresh = true;
        }
        CompositorEvent::ActiveWindowChanged { class, title } => {
            out.active_class = Some(class.clone());
            out.active_title = Some(title.clone());
            out.needs_sway_refresh = true;
        }
        CompositorEvent::SubmapChanged { name } => {
            out.submap = Some(name.clone());
        }
        CompositorEvent::BindingModeChanged { .. } => {
            out.needs_sway_refresh = true;
        }
        CompositorEvent::MonitorAdded { .. } | CompositorEvent::MonitorRemoved { .. } => {
            out.monitor_hotplug = true;
        }
        CompositorEvent::WorkspaceFocused { .. }
        | CompositorEvent::WindowFocused { .. }
        | CompositorEvent::WindowClosed { .. } => {
            out.needs_snapshot_refresh = true;
            out.needs_sway_refresh = true;
        }
        _ => {}
    }
    out
}

async fn handle_compositor_event_live(
    event: CompositorEvent,
    state: &Arc<Mutex<DaemonState>>,
    controllers: &Arc<Mutex<RuntimeControllers>>,
    pet_reactions: &crate::pet_reactions_runtime::PetReactionCoordinator,
    live_reloads_enabled: bool,
    listener: &dyn CompositorBackend,
) {
    let mut fx = extract_event_side_effects(&event);
    let mut gate_input = {
        let mut guard = state.lock().await;
        guard.apply_compositor_event(event);
        guard.audio_gate_input()
    };
    if fx.needs_snapshot_refresh
        && let Ok(Some(snapshot)) = listener.query_workspace_snapshot().await
    {
        let mut guard = state.lock().await;
        if let Some(next_class) = guard.apply_workspace_snapshot_live(snapshot) {
            fx.active_class = Some(next_class);
        }
        gate_input = guard.audio_gate_input();
    }
    if fx.needs_sway_refresh
        && matches!(listener.name(), "sway" | "swayfx")
        && let Ok(Some(sway_state)) = listener.query_sway_state().await
    {
        let mut guard = state.lock().await;
        let _ = guard.apply_sway_state_live(sway_state);
    }
    if listener.name() == "labwc"
        && let Ok(Some(taskbar)) = listener.query_labwc_taskbar().await
    {
        let mut guard = state.lock().await;
        let _ = guard.apply_labwc_taskbar_live(taskbar);
    }
    if matches!(listener.name(), "mangowc" | "river")
        && let Ok(Some(tag_state)) = listener.query_tag_bitmask_state().await
    {
        let mut guard = state.lock().await;
        let _ = guard.apply_tag_bitmask_state_live(tag_state);
    }
    if !live_reloads_enabled {
        return;
    }
    dispatch_compositor_live_side_effects(
        fx,
        gate_input,
        state,
        controllers,
        pet_reactions,
        listener,
    )
    .await;
}

async fn dispatch_compositor_live_side_effects(
    fx: CompositorEventSideEffects,
    gate_input: aether_core::AudioGateInput,
    state: &Arc<Mutex<DaemonState>>,
    controllers: &Arc<Mutex<RuntimeControllers>>,
    pet_reactions: &crate::pet_reactions_runtime::PetReactionCoordinator,
    listener: &dyn CompositorBackend,
) {
    if fx.monitor_hotplug {
        super::monitor_profiles_handlers::handle_monitor_hotplug_event(state, listener).await;
    }
    if let Some(name) = fx.submap {
        super::gaming_handlers::handle_submap_changed(state, &name).await;
    }
    if let Some(next_class) = fx.active_class {
        super::gaming_handlers::handle_active_window_gaming_transition(
            state,
            Some(listener),
            next_class.as_deref(),
        )
        .await;
    }
    if let Some(title) = fx.active_title
        && let Some(reaction) = aether_core::reaction_for_window_title(&title)
    {
        let _ = pet_reactions.trigger(state, reaction).await;
    }
    if let Some(window_id) = fx.hub_window_id {
        let rule = SurgicalWindowRule::for_window(window_id)
            .with_floating_centered(FeatureToggle::Enabled);
        if let Err(err) = listener.apply_surgical_rule(&rule).await {
            debug!(error = %err, "failed to float and center Aether Settings Hub");
        }
    }
    controllers
        .lock()
        .await
        .audio_visualizer
        .sync_gate(gate_input, Arc::clone(state))
        .await;
}

pub(super) fn spawn_metrics_publisher(
    state: Arc<Mutex<DaemonState>>,
    mut shutdown: watch::Receiver<bool>,
) {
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

pub(super) fn spawn_thumbnail_warmup(
    state: Arc<Mutex<DaemonState>>,
    themes_root: PathBuf,
    xdg: XdgPaths,
    theme_id: ThemeId,
) {
    tokio::spawn(async move {
        let warmup_theme = theme_id.clone();
        let generated = tokio::task::spawn_blocking(move || {
            let active_count =
                precompute_missing_thumbnails(&themes_root, &warmup_theme, &xdg).unwrap_or(0);
            let default_count =
                precompute_missing_default_theme_thumbnails(&themes_root, &xdg).unwrap_or(0);
            active_count.saturating_add(default_count)
        })
        .await;

        if let Ok(count) = generated
            && count > 0
        {
            debug!(theme = %theme_id, count, "precomputed missing wallpaper thumbnails");
            let mut guard = state.lock().await;
            guard.notify_thumbnails_warmed(&theme_id);
        }
    });
}

pub(super) fn spawn_speculative_next_wallpaper_preload(
    preload_slot: &Arc<std::sync::Mutex<Option<Arc<AtomicBool>>>>,
    candidate: Option<(PathBuf, XdgPaths)>,
) {
    let next_cancel = candidate.as_ref().map(|_| Arc::new(AtomicBool::new(false)));
    {
        let mut slot = preload_slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(previous) = std::mem::replace(&mut *slot, next_cancel.clone()) {
            previous.store(true, Ordering::Relaxed);
        }
    }

    let (Some((next_path, xdg)), Some(cancel)) = (candidate, next_cancel) else {
        return;
    };

    tokio::spawn(async move {
        let path_for_log = next_path.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            speculative_preload_next_wallpaper(
                &next_path,
                &xdg,
                DEFAULT_MEDIA_CACHE_QUOTA_BYTES,
                &cancel,
            )
        })
        .await;

        if let Ok(PreloadOutcome::Preloaded(_)) = outcome {
            debug!(wallpaper = %path_for_log.display(), "speculatively preloaded next wallpaper thumbnail");
        }
    });
}

#[cfg(test)]
mod compositor_detection_tests {
    use super::*;

    #[test]
    fn wayland_indicators_always_beat_i3_socket() {
        assert_eq!(
            select_compositor_kind(Some("sig"), None, None, None, Some("/tmp/i3.sock")),
            Some(CompositorKind::Hyprland)
        );
        assert_eq!(
            select_compositor_kind(
                None,
                Some("/tmp/niri.sock"),
                None,
                None,
                Some("/tmp/i3.sock")
            ),
            Some(CompositorKind::Niri)
        );
        assert_eq!(
            select_compositor_kind(
                None,
                None,
                Some("/tmp/sway.sock"),
                None,
                Some("/tmp/i3.sock")
            ),
            Some(CompositorKind::Sway)
        );
        assert_eq!(
            select_compositor_kind(None, None, None, Some("wayland-1"), Some("/tmp/i3.sock")),
            None
        );
    }

    #[test]
    fn selects_i3_only_when_wayland_env_absent_or_whitespace() {
        assert_eq!(
            select_compositor_kind(
                Some("  "),
                Some(""),
                Some("	"),
                Some("   "),
                Some("/tmp/i3.sock"),
            ),
            Some(CompositorKind::I3)
        );
        assert_eq!(
            select_compositor_kind(None, None, None, None, Some("   ")),
            None
        );
        assert_eq!(select_compositor_kind(None, None, None, None, None), None);
    }

    #[test]
    fn maps_compositor_name_to_display_backend() {
        assert_eq!(display_backend_for_compositor(Some("i3")), Some("x11"));
        assert_eq!(
            display_backend_for_compositor(Some("hyprland")),
            Some("wayland")
        );
        assert_eq!(
            display_backend_for_compositor(Some("niri")),
            Some("wayland")
        );
        assert_eq!(
            display_backend_for_compositor(Some("sway")),
            Some("wayland")
        );
        assert_eq!(
            display_backend_for_compositor(Some("labwc")),
            Some("wayland")
        );
        assert_eq!(
            display_backend_for_compositor(Some("mangowc")),
            Some("wayland")
        );
    }

    #[test]
    fn orders_labwc_and_mangowc_below_primary_wayland_and_above_i3() {
        assert_eq!(
            select_compositor_kind_from_env(&CompositorEnvSnapshot {
                sway_sock: Some("/tmp/sway.sock"),
                labwc_pid: Some("1234"),
                i3_sock: Some("/tmp/i3.sock"),
                ..CompositorEnvSnapshot::default()
            }),
            Some(CompositorKind::Sway)
        );
        assert_eq!(
            select_compositor_kind_from_env(&CompositorEnvSnapshot {
                labwc_pid: Some("1234"),
                i3_sock: Some("/tmp/i3.sock"),
                ..CompositorEnvSnapshot::default()
            }),
            Some(CompositorKind::Labwc)
        );
        assert_eq!(
            select_compositor_kind_from_env(&CompositorEnvSnapshot {
                xdg_current_desktop: Some("wlroots:MangoWC"),
                i3_sock: Some("/tmp/i3.sock"),
                ..CompositorEnvSnapshot::default()
            }),
            Some(CompositorKind::Mangowc)
        );
        assert_eq!(
            select_compositor_kind_from_env(&CompositorEnvSnapshot {
                xdg_current_desktop: Some("river"),
                labwc_pid: Some("99"),
                i3_sock: Some("/tmp/i3.sock"),
                ..CompositorEnvSnapshot::default()
            }),
            Some(CompositorKind::River)
        );
        assert_eq!(
            display_backend_for_compositor(Some("river")),
            Some("wayland")
        );
    }
}

#[cfg(test)]
mod shell_rule_registration_tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn registers_lua_window_and_layer_rules_and_falls_back_on_classic_hyprland()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let sock = dir.path().join("hypr.sock");
        let listener = UnixListener::bind(&sock)?;

        let server = tokio::spawn(async move {
            let mut received = Vec::new();
            for reply in ["unknown request", "ok"] {
                if let Ok((mut stream, _)) = listener.accept().await {
                    let mut buf = vec![0u8; 4096];
                    if let Ok(n) = stream.read(&mut buf).await {
                        received.push(String::from_utf8_lossy(&buf[..n]).into_owned());
                    }
                    let _ = stream.write_all(reply.as_bytes()).await;
                }
            }
            received
        });

        register_hyprland_shell_rules_on_socket(&sock).await;
        let received = server.await?;
        assert_eq!(received.len(), 2);
        assert!(received[0].starts_with("eval hl.window_rule"));
        assert!(received[0].contains("^Aether Settings Hub$"));
        assert!(received[0].contains("aether_screenshot_no_anim"));
        assert!(received[0].contains("no_anim = true"));
        assert!(
            received[1].contains("keyword windowrule float on, match:title ^Aether Settings Hub$")
        );
        assert!(received[1].contains(
            "keyword layerrule no_anim on, match:namespace ^(aether:screenshot-bar|aether:screenshot)$"
        ));
        Ok(())
    }

    #[test]
    fn resolves_full_eleven_edition_detection_waterfall() {
        let qtile_wayland = CompositorEnvSnapshot {
            wayland_display: Some("wayland-1"),
            xdg_current_desktop: Some("qtile:i3"),
            i3_sock: Some("/tmp/i3.sock"),
            ..CompositorEnvSnapshot::default()
        };
        assert_eq!(
            select_compositor_kind_from_env(&qtile_wayland),
            Some(CompositorKind::Qtile)
        );

        let i3_over_bspwm = CompositorEnvSnapshot {
            i3_sock: Some("/tmp/i3.sock"),
            bspc_socket: Some("/tmp/bspwm.sock"),
            xdg_current_desktop: Some("openbox:qtile:awesome"),
            ..CompositorEnvSnapshot::default()
        };
        assert_eq!(
            select_compositor_kind_from_env(&i3_over_bspwm),
            Some(CompositorKind::I3)
        );

        let bspwm = CompositorEnvSnapshot {
            i3_sock: None,
            ..i3_over_bspwm
        };
        assert_eq!(
            select_compositor_kind_from_env(&bspwm),
            Some(CompositorKind::Bspwm)
        );

        let openbox = CompositorEnvSnapshot {
            bspc_socket: None,
            ..bspwm
        };
        assert_eq!(
            select_compositor_kind_from_env(&openbox),
            Some(CompositorKind::Openbox)
        );

        let qtile_x11 = CompositorEnvSnapshot {
            xdg_current_desktop: Some("qtile:awesome"),
            ..openbox
        };
        assert_eq!(
            select_compositor_kind_from_env(&qtile_x11),
            Some(CompositorKind::Qtile)
        );

        let awesome = CompositorEnvSnapshot {
            xdg_current_desktop: Some("awesome"),
            ..qtile_x11
        };
        assert_eq!(
            select_compositor_kind_from_env(&awesome),
            Some(CompositorKind::Awesome)
        );
    }

    #[test]
    fn maps_tier3_compositor_names_to_x11_display_backend() {
        for name in ["i3", "bspwm", "openbox", "awesome"] {
            assert_eq!(display_backend_for_compositor(Some(name)), Some("x11"));
        }
        for name in [
            "hyprland", "niri", "sway", "swayfx", "river", "labwc", "mangowc",
        ] {
            assert_eq!(display_backend_for_compositor(Some(name)), Some("wayland"));
        }
    }
}
