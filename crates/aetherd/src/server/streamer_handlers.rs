use aether_protocol::{IpcEvent, IpcEventPayload};

use super::{ServerContext, map_mutation_error};

pub(super) async fn handle_get_streamer_status(ctx: &ServerContext) -> Option<IpcEvent> {
    let guard = ctx.state.lock().await;
    Some(IpcEvent::new(
        guard.state_revision(),
        IpcEventPayload::StreamerStatusReady {
            active: guard.streamer_mode(),
            privacy: guard.streamer_privacy(),
        },
    ))
}

pub(super) async fn handle_set_streamer_mode(
    ctx: &ServerContext,
    active: bool,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    let rev = guard.state_revision();
    map_mutation_error(
        guard.set_streamer_mode_active(active),
        rev,
        "set_streamer_mode_failed",
    )
}

pub(super) async fn handle_toggle_streamer_mode(ctx: &ServerContext) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    let rev = guard.state_revision();
    let next = !guard.streamer_mode();
    map_mutation_error(
        guard.set_streamer_mode_active(next),
        rev,
        "toggle_streamer_mode_failed",
    )
}

pub(super) async fn handle_update_streamer_privacy_config(
    ctx: &ServerContext,
    config: aether_protocol::StreamerPrivacyConfig,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    let rev = guard.state_revision();
    map_mutation_error(
        guard.update_streamer_privacy(config),
        rev,
        "update_streamer_privacy_failed",
    )
}
