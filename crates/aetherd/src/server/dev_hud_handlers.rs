use aether_protocol::{IpcEvent, IpcEventPayload};
use tokio::sync::watch;
use tokio::time::MissedTickBehavior;

use crate::dev_hud_runtime::{DEV_HUD_REFRESH_INTERVAL, collect_dev_hud_payload_for_repo};

use super::ServerContext;

fn cancel_slot(slot_mutex: &std::sync::Mutex<Option<watch::Sender<bool>>>) {
    if let Some(tx) = slot_mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        let _ = tx.send(true);
    }
}

pub(super) async fn broadcast_dev_hud_snapshot(ctx: &ServerContext) {
    let (configured, streamer_active, privacy) = {
        let guard = ctx.state.lock().await;
        (
            guard.dev_hud_repo_path().map(str::to_owned),
            guard.streamer_mode(),
            guard.streamer_privacy(),
        )
    };
    let raw_snapshot = collect_dev_hud_payload_for_repo(configured.as_deref()).await;
    let snapshot = if streamer_active {
        aether_core::redact_dev_hud_payload(&raw_snapshot, privacy)
    } else {
        raw_snapshot
    };
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::DevHudSnapshotUpdated { snapshot });
}

pub(super) async fn handle_get_dev_hud_snapshot(ctx: &ServerContext) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        broadcast_dev_hud_snapshot(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_set_dev_hud_watch(
    ctx: &ServerContext,
    active: bool,
) -> Option<IpcEvent> {
    cancel_slot(&ctx.dev_hud_watch_cancel);
    if !active {
        return None;
    }
    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    {
        let mut slot = ctx
            .dev_hud_watch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(cancel_tx);
    }
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        broadcast_dev_hud_snapshot(&task_ctx).await;
        let mut interval = tokio::time::interval(DEV_HUD_REFRESH_INTERVAL);
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        interval.tick().await;
        loop {
            tokio::select! {
                changed = cancel_rx.changed() => {
                    if changed.is_err() || *cancel_rx.borrow() {
                        break;
                    }
                }
                _ = interval.tick() => {
                    let suspended = task_ctx.state.lock().await.is_dev_hud_polling_suspended();
                    if !suspended {
                        broadcast_dev_hud_snapshot(&task_ctx).await;
                    }
                }
            }
        }
    });
    None
}

pub(super) async fn handle_get_local_dev_ports(
    ctx: &ServerContext,
    custom_ports: Vec<u16>,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let ports =
        tokio::task::spawn_blocking(move || aether_core::collect_local_dev_ports(&custom_ports))
            .await
            .unwrap_or_default();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::LocalDevPortsSnapshot { ports },
    ))
}

pub(super) fn shutdown_dev_hud(ctx: &ServerContext) {
    cancel_slot(&ctx.dev_hud_watch_cancel);
}
