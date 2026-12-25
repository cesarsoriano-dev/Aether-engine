use std::sync::Arc;

use aether_protocol::{IpcEvent, IpcEventPayload, SystemSoundEvent};
use tracing::{info, warn};

use crate::lockscreen::{
    LOCKSCREEN_COLD_START_WATCHDOG, LockscreenSupervisor, QuickshellLockscreenSpawner,
    remove_lockscreen_payload, resolve_lockscreen_qml_paths, write_lockscreen_payload_atomic,
};

use super::media_widget_handlers::handle_play_system_sound;
use super::{ServerContext, map_mutation_error};

pub(super) async fn handle_lock_session(ctx: &ServerContext) -> Option<IpcEvent> {
    let _ = handle_play_system_sound(ctx, SystemSoundEvent::SessionLock).await;
    let backoff_remaining_ms = ctx.auth_backoff.lock().await.remaining_cooldown_ms();
    let detected_factors = crate::lockscreen::detect_auth_factors_state().await;

    let payload = {
        let mut guard = ctx.state.lock().await;
        guard.hide_all_overlays_for_lock();
        let mut snapshot = guard.lockscreen_public_payload(backoff_remaining_ms);
        snapshot.auth_factors = detected_factors;
        guard.broadcast_ephemeral(IpcEventPayload::SessionLocked);
        snapshot
    };

    let state_file = match write_lockscreen_payload_atomic(&ctx.socket_path, &payload) {
        Ok(path) => path,
        Err(err) => {
            warn!(error = %err, "failed to write public lockscreen snapshot");
            return None;
        }
    };

    if ctx.live_reloads_enabled {
        let (primary_qml, failsafe_qml) = resolve_lockscreen_qml_paths();
        let socket_path = ctx.socket_path.clone();
        let ready_notify = Arc::clone(&ctx.lockscreen_ready);
        tokio::spawn(async move {
            let spawner = QuickshellLockscreenSpawner::with_runtime(
                primary_qml,
                failsafe_qml,
                state_file,
                socket_path,
                ready_notify,
            );
            let supervisor =
                LockscreenSupervisor::with_timeout(spawner, LOCKSCREEN_COLD_START_WATCHDOG);
            match supervisor.activate().await {
                Ok(outcome) => {
                    info!(
                        mode = ?outcome.mode,
                        elapsed_ms = outcome.elapsed.as_millis(),
                        "isolated lockscreen active"
                    );
                }
                Err(err) => {
                    warn!(error = %err, "isolated lockscreen supervisor failed");
                }
            }
        });
    }

    None
}

pub(super) async fn handle_lockscreen_ready(ctx: &ServerContext) -> Option<IpcEvent> {
    ctx.lockscreen_ready.notify_waiters();
    None
}

pub(super) async fn handle_get_lockscreen_snapshot(ctx: &ServerContext) -> Option<IpcEvent> {
    let backoff_remaining_ms = ctx.auth_backoff.lock().await.remaining_cooldown_ms();
    let detected_factors = crate::lockscreen::detect_auth_factors_state().await;
    let guard = ctx.state.lock().await;
    let mut payload = guard.lockscreen_public_payload(backoff_remaining_ms);
    payload.auth_factors = detected_factors;
    Some(aether_protocol::IpcEvent::new(
        guard.state_revision(),
        IpcEventPayload::LockscreenSnapshot {
            payload: Box::new(payload),
        },
    ))
}

pub(super) async fn handle_record_lock_auth_failure(ctx: &ServerContext) -> Option<IpcEvent> {
    let delay = ctx.auth_backoff.lock().await.record_failure();
    let remaining_ms = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
    let mut guard = ctx.state.lock().await;
    let rev = guard.state_revision();
    let result = guard.record_lock_auth_failure(remaining_ms);
    drop(guard);
    map_mutation_error(result, rev, "lock_auth_failure_error")
}

pub(super) async fn handle_record_lock_auth_success(ctx: &ServerContext) -> Option<IpcEvent> {
    ctx.auth_backoff.lock().await.reset();
    remove_lockscreen_payload(&ctx.socket_path);
    let mut guard = ctx.state.lock().await;
    let _ = guard.record_lock_auth_success();
    None
}

pub(super) async fn handle_dismiss_auth_failure_telemetry(ctx: &ServerContext) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    let rev = guard.state_revision();
    let result = guard.dismiss_auth_failure_telemetry();
    drop(guard);
    map_mutation_error(result, rev, "dismiss_auth_telemetry_error")
}
