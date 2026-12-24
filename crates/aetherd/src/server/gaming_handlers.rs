use std::sync::Arc;
use std::time::Instant;

use aether_compositor::CompositorBackend;
use aether_core::{
    CliMessage, GamingTransitionAction, cli_text, current_env_cli_language, delete_gaming_profile,
    format_profile_not_found, load_gaming_profiles, parse_steam_app_id_from_class,
    read_steam_app_id_for_pid, resolve_game_profile_transition, truncate_gaming_profiles_for_ipc,
    upsert_gaming_profile,
};
use aether_protocol::{
    ActiveGameSession, GAME_KEYBOARD_LOCK_SUBMAP, GamingBaselineSnapshot, GamingProfileRule,
    GamingStatusPayload, IpcEvent, IpcEventPayload,
};
use tokio::sync::Mutex;
use tracing::{info, warn};

use crate::gaming_runtime::{
    clear_gaming_recovery_marker, gaming_lock_recovery_path, gaming_profiles_path,
    load_gaming_recovery_marker, save_gaming_profiles, save_gaming_recovery_marker,
};
use crate::state::DaemonState;

use super::ServerContext;

fn err_event(revision: u64, code: &str, message: String) -> IpcEvent {
    IpcEvent::new(
        revision,
        IpcEventPayload::Error {
            code: code.to_owned(),
            message,
        },
    )
}

pub(super) async fn hydrate_and_recover_gaming(
    state: &Arc<Mutex<DaemonState>>,
    compositor: Option<&Arc<dyn CompositorBackend>>,
) {
    let (profiles_path, recovery_path, lock_supported) = {
        let guard = state.lock().await;
        let xdg = guard.xdg_paths();
        (
            gaming_profiles_path(&xdg),
            gaming_lock_recovery_path(&xdg),
            compositor.is_some_and(|b| b.supports_game_keyboard_lock()),
        )
    };
    let loaded_profiles = load_gaming_profiles(&profiles_path);
    let stale_marker = load_gaming_recovery_marker(&recovery_path);

    if let Some(baseline) = stale_marker {
        if let Some(backend) = compositor {
            let _ = backend.set_game_keyboard_lock(false).await;
            let _ = backend
                .apply_gaming_display_overrides(baseline.vrr_mode, baseline.allow_tearing)
                .await;
        }
        clear_gaming_recovery_marker(&recovery_path);
        warn!("recovered stale gaming keyboard lock marker on startup");
    }

    let mut guard = state.lock().await;
    guard.set_gaming_profiles(loaded_profiles);
    guard.set_game_keyboard_lock_supported(lock_supported);
}

async fn reconcile_keyboard_lock_with_submap(
    state: &Arc<Mutex<DaemonState>>,
    compositor: Option<&dyn CompositorBackend>,
) {
    let was_locked = state.lock().await.game_session().keyboard_lock_active;
    if !was_locked {
        return;
    }
    let Some(backend) = compositor else {
        return;
    };
    if let Ok(Some(current_submap)) = backend.query_current_submap().await
        && current_submap != GAME_KEYBOARD_LOCK_SUBMAP
    {
        handle_submap_changed(state, &current_submap).await;
    }
}

pub(super) async fn handle_submap_changed(state: &Arc<Mutex<DaemonState>>, submap_name: &str) {
    if submap_name == GAME_KEYBOARD_LOCK_SUBMAP {
        return;
    }
    let (was_locked, recovery_path) = {
        let guard = state.lock().await;
        (
            guard.game_session().keyboard_lock_active,
            gaming_lock_recovery_path(&guard.xdg_paths()),
        )
    };
    if !was_locked {
        return;
    }
    clear_gaming_recovery_marker(&recovery_path);
    let mut guard = state.lock().await;
    let _ = guard.update_game_keyboard_lock_state(false, None);
    info!(
        submap = submap_name,
        "reconciled gaming keyboard lock after external submap exit"
    );
}

pub(super) async fn handle_get_gaming_status(ctx: &ServerContext) -> Option<IpcEvent> {
    reconcile_keyboard_lock_with_submap(&ctx.state, ctx.compositor.as_deref()).await;
    let mut guard = ctx.state.lock().await;
    let supported = ctx
        .compositor
        .as_ref()
        .is_some_and(|b| b.supports_game_keyboard_lock());
    guard.set_game_keyboard_lock_supported(supported);
    let mut profiles = guard.gaming_profiles().to_vec();
    truncate_gaming_profiles_for_ipc(&mut profiles);
    let session = guard.game_session().clone();
    Some(IpcEvent::new(
        guard.state_revision(),
        IpcEventPayload::GamingStatusReady {
            status: Box::new(GamingStatusPayload { session, profiles }),
        },
    ))
}

pub(super) async fn handle_upsert_gaming_profile(
    ctx: &ServerContext,
    rule: GamingProfileRule,
) -> Option<IpcEvent> {
    let (profiles_path, rev, mut profiles) = {
        let guard = ctx.state.lock().await;
        (
            gaming_profiles_path(&guard.xdg_paths()),
            guard.state_revision(),
            guard.gaming_profiles().to_vec(),
        )
    };
    if let Err(err) = upsert_gaming_profile(&mut profiles, &rule) {
        return Some(err_event(rev, "invalid_gaming_profile", err.to_string()));
    }
    if let Err(err) = save_gaming_profiles(&profiles_path, &profiles) {
        return Some(err_event(
            rev,
            "save_gaming_profile_failed",
            err.to_string(),
        ));
    }
    truncate_gaming_profiles_for_ipc(&mut profiles);
    let mut guard = ctx.state.lock().await;
    let event = guard.replace_gaming_profiles_and_broadcast(profiles);
    Some(event)
}

pub(super) async fn handle_delete_gaming_profile(
    ctx: &ServerContext,
    steam_app_id: String,
) -> Option<IpcEvent> {
    let (profiles_path, mut profiles) = {
        let guard = ctx.state.lock().await;
        (
            gaming_profiles_path(&guard.xdg_paths()),
            guard.gaming_profiles().to_vec(),
        )
    };
    let removed = delete_gaming_profile(&mut profiles, &steam_app_id);
    if !removed {
        let (rev, ui_lang) = {
            let guard = ctx.state.lock().await;
            (guard.state_revision(), guard.ui_language())
        };
        let lang = current_env_cli_language(Some(ui_lang));
        return Some(err_event(
            rev,
            "gaming_profile_not_found",
            format_profile_not_found(lang, &steam_app_id, true),
        ));
    }
    if let Err(err) = save_gaming_profiles(&profiles_path, &profiles) {
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "save_gaming_profile_failed",
            err.to_string(),
        ));
    }
    truncate_gaming_profiles_for_ipc(&mut profiles);
    let mut guard = ctx.state.lock().await;
    let event = guard.replace_gaming_profiles_and_broadcast(profiles);
    Some(event)
}

pub(super) async fn handle_set_game_keyboard_lock(
    ctx: &ServerContext,
    enabled: bool,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let (rev, ui_lang) = {
            let guard = ctx.state.lock().await;
            (guard.state_revision(), guard.ui_language())
        };
        let lang = current_env_cli_language(Some(ui_lang));
        return Some(err_event(
            rev,
            "game_keyboard_lock_unsupported",
            cli_text(lang, CliMessage::ErrMonitorBackendUnavailable).to_owned(),
        ));
    };
    if !backend.supports_game_keyboard_lock() {
        let (rev, ui_lang) = {
            let guard = ctx.state.lock().await;
            (guard.state_revision(), guard.ui_language())
        };
        let lang = current_env_cli_language(Some(ui_lang));
        return Some(err_event(
            rev,
            "game_keyboard_lock_unsupported",
            format!(
                "{} ({})",
                cli_text(lang, CliMessage::ErrGameKeyboardLockUnsupported),
                backend.name()
            ),
        ));
    }

    if enabled {
        reconcile_keyboard_lock_with_submap(&ctx.state, Some(backend.as_ref())).await;
    }
    let recovery_path = gaming_lock_recovery_path(&ctx.state.lock().await.xdg_paths());
    let started = Instant::now();
    if let Err(err) = backend.set_game_keyboard_lock(enabled).await {
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(rev, "game_keyboard_lock_failed", err.to_string()));
    }
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

    let mut guard = ctx.state.lock().await;
    if enabled {
        let baseline = guard
            .gaming_baseline()
            .cloned()
            .unwrap_or(GamingBaselineSnapshot {
                vrr_mode: None,
                allow_tearing: None,
                performance_profile: guard.performance_profile(),
                keyboard_locked: false,
            });
        let _ = save_gaming_recovery_marker(&recovery_path, &baseline);
        let ev = guard.update_game_keyboard_lock_state(true, None);
        Some(ev)
    } else {
        if !guard.game_session().active {
            clear_gaming_recovery_marker(&recovery_path);
        }
        let ev = guard.update_game_keyboard_lock_state(false, Some(elapsed_ms));
        Some(ev)
    }
}

struct GamingApplyParams {
    steam_app_id: Option<String>,
    profile_label: Option<String>,
    vrr_mode: Option<aether_protocol::MonitorVrrMode>,
    allow_tearing: Option<bool>,
    performance_profile: Option<aether_protocol::PerformanceProfile>,
    keyboard_lock: Option<bool>,
    capture_baseline: bool,
}

async fn apply_gaming_profile_action(
    state: &Arc<Mutex<DaemonState>>,
    compositor: Option<&dyn CompositorBackend>,
    window_class: Option<&str>,
    recovery_path: &std::path::Path,
    perf_now: aether_protocol::PerformanceProfile,
    params: GamingApplyParams,
) {
    let baseline = if params.capture_baseline {
        let (vrr, tearing) = if let Some(backend) = compositor {
            backend
                .query_gaming_display_baseline()
                .await
                .unwrap_or((None, None))
        } else {
            (None, None)
        };
        Some(GamingBaselineSnapshot {
            vrr_mode: vrr,
            allow_tearing: tearing,
            performance_profile: perf_now,
            keyboard_locked: false,
        })
    } else {
        None
    };

    let mut lock_active = false;
    if let Some(backend) = compositor {
        let _ = backend
            .apply_gaming_display_overrides(params.vrr_mode, params.allow_tearing)
            .await;
        if let Some(want_lock) = params.keyboard_lock
            && backend.supports_game_keyboard_lock()
            && backend.set_game_keyboard_lock(want_lock).await.is_ok()
        {
            lock_active = want_lock;
        }
    }

    let mut guard = state.lock().await;
    if let Some(ref base) = baseline {
        guard.set_gaming_baseline(Some(base.clone()));
        if lock_active || params.vrr_mode.is_some() || params.allow_tearing.is_some() {
            let _ = save_gaming_recovery_marker(recovery_path, base);
        }
    }
    if let Some(target_perf) = params.performance_profile {
        let _ = guard.set_performance_profile(target_perf);
    }
    let session = ActiveGameSession {
        active: true,
        steam_app_id: params.steam_app_id,
        window_class: window_class.map(str::to_owned),
        profile_label: params.profile_label,
        keyboard_lock_active: lock_active,
        keyboard_lock_supported: compositor
            .is_some_and(CompositorBackend::supports_game_keyboard_lock),
        applied_vrr: params.vrr_mode,
        applied_allow_tearing: params.allow_tearing.unwrap_or(false),
        applied_performance_profile: params.performance_profile,
        last_restore_ms: guard.game_session().last_restore_ms,
        ..ActiveGameSession::default()
    };
    let _ = guard.set_game_session_and_broadcast(session);
}

async fn restore_gaming_baseline_action(
    state: &Arc<Mutex<DaemonState>>,
    compositor: Option<&dyn CompositorBackend>,
    recovery_path: &std::path::Path,
    baseline: GamingBaselineSnapshot,
) {
    let started = Instant::now();
    if let Some(backend) = compositor {
        let _ = backend.set_game_keyboard_lock(false).await;
        let _ = backend
            .apply_gaming_display_overrides(baseline.vrr_mode, baseline.allow_tearing)
            .await;
    }
    let restore_ms = started.elapsed().as_secs_f64() * 1000.0;
    clear_gaming_recovery_marker(recovery_path);
    let mut guard = state.lock().await;
    let _ = guard.set_performance_profile(baseline.performance_profile);
    guard.set_gaming_baseline(None);
    let session = ActiveGameSession {
        active: false,
        keyboard_lock_active: false,
        keyboard_lock_supported: compositor
            .is_some_and(CompositorBackend::supports_game_keyboard_lock),
        last_restore_ms: Some(restore_ms),
        ..ActiveGameSession::default()
    };
    let _ = guard.set_game_session_and_broadcast(session);
    info!(restore_ms, "restored pre-game baseline cleanly");
}

pub(super) async fn handle_active_window_gaming_transition(
    state: &Arc<Mutex<DaemonState>>,
    compositor: Option<&dyn CompositorBackend>,
    window_class: Option<&str>,
) {
    let mut detected_app_id = parse_steam_app_id_from_class(window_class.unwrap_or(""));
    if detected_app_id.is_none()
        && let Some(backend) = compositor
        && let Ok(Some(pid)) = backend.query_active_window_pid().await
    {
        detected_app_id = tokio::task::spawn_blocking(move || read_steam_app_id_for_pid(pid))
            .await
            .ok()
            .flatten();
    }

    let (action, recovery_path, perf_now, prev_lock_active) = {
        let guard = state.lock().await;
        let action = resolve_game_profile_transition(
            guard.game_session(),
            guard.gaming_baseline(),
            detected_app_id.as_deref(),
            guard.gaming_profiles(),
        );
        (
            action,
            gaming_lock_recovery_path(&guard.xdg_paths()),
            guard.performance_profile(),
            guard.game_session().keyboard_lock_active,
        )
    };

    match action {
        GamingTransitionAction::Unchanged if prev_lock_active && detected_app_id.is_none() => {
            let started = Instant::now();
            if let Some(backend) = compositor {
                let _ = backend.set_game_keyboard_lock(false).await;
            }
            let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
            clear_gaming_recovery_marker(&recovery_path);
            let mut guard = state.lock().await;
            let _ = guard.update_game_keyboard_lock_state(false, Some(elapsed_ms));
        }
        GamingTransitionAction::Unchanged => {}
        GamingTransitionAction::Apply {
            steam_app_id,
            profile_label,
            vrr_mode,
            allow_tearing,
            performance_profile,
            keyboard_lock,
            capture_baseline,
        } => {
            apply_gaming_profile_action(
                state,
                compositor,
                window_class,
                &recovery_path,
                perf_now,
                GamingApplyParams {
                    steam_app_id,
                    profile_label,
                    vrr_mode,
                    allow_tearing,
                    performance_profile,
                    keyboard_lock,
                    capture_baseline,
                },
            )
            .await;
        }
        GamingTransitionAction::Restore { baseline } => {
            restore_gaming_baseline_action(state, compositor, &recovery_path, baseline).await;
        }
    }
}

pub(super) async fn shutdown_gaming(ctx: &ServerContext) {
    let (needs_unlock, baseline, recovery_path) = {
        let guard = ctx.state.lock().await;
        (
            guard.game_session().keyboard_lock_active || guard.game_session().active,
            guard.gaming_baseline().cloned(),
            gaming_lock_recovery_path(&guard.xdg_paths()),
        )
    };
    if needs_unlock || baseline.is_some() {
        if let Some(backend) = ctx.compositor.as_ref() {
            let _ = backend.set_game_keyboard_lock(false).await;
            if let Some(ref base) = baseline {
                let _ = backend
                    .apply_gaming_display_overrides(base.vrr_mode, base.allow_tearing)
                    .await;
            }
        }
        clear_gaming_recovery_marker(&recovery_path);
        let mut guard = ctx.state.lock().await;
        if let Some(base) = baseline {
            let _ = guard.set_performance_profile(base.performance_profile);
            guard.set_gaming_baseline(None);
        }
        let _ = guard.update_game_keyboard_lock_state(false, None);
    }
}

#[cfg(test)]
mod submap_tests {
    use aether_core::XdgPaths;
    use aether_protocol::{MonitorVrrMode, PerformanceProfile};
    use tempfile::tempdir;

    use super::*;

    #[tokio::test]
    async fn external_submap_exit_clears_lock_while_keeping_game_baseline()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let recovery_path = gaming_lock_recovery_path(&xdg);
        let mut daemon = DaemonState::load_or_default(
            xdg.clone(),
            dir.path().join("themes"),
            dir.path().join("cfg"),
        )?;
        let baseline = GamingBaselineSnapshot {
            vrr_mode: Some(MonitorVrrMode::Off),
            allow_tearing: Some(false),
            performance_profile: PerformanceProfile::Balanced,
            keyboard_locked: false,
        };
        save_gaming_recovery_marker(&recovery_path, &baseline)?;
        daemon.set_gaming_baseline(Some(baseline.clone()));
        let _ = daemon.set_game_session_and_broadcast(ActiveGameSession {
            active: true,
            steam_app_id: Some("730".to_owned()),
            keyboard_lock_active: true,
            applied_vrr: Some(MonitorVrrMode::FullscreenOnly),
            ..ActiveGameSession::default()
        });
        let state = Arc::new(Mutex::new(daemon));

        handle_submap_changed(&state, GAME_KEYBOARD_LOCK_SUBMAP).await;
        assert!(state.lock().await.game_session().keyboard_lock_active);
        assert!(recovery_path.is_file());

        handle_submap_changed(&state, "").await;
        let guard = state.lock().await;
        assert!(!guard.game_session().keyboard_lock_active);
        assert!(guard.game_session().active);
        assert_eq!(guard.game_session().steam_app_id.as_deref(), Some("730"));
        assert_eq!(
            guard.game_session().applied_vrr,
            Some(MonitorVrrMode::FullscreenOnly)
        );
        assert_eq!(guard.gaming_baseline(), Some(&baseline));
        assert!(!recovery_path.exists());
        Ok(())
    }
}
