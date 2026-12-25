use std::path::PathBuf;

use aether_protocol::{IpcEvent, IpcEventPayload};

use super::ServerContext;

pub(super) async fn handle_get_recorder_status(ctx: &ServerContext) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let status = ctx.recorder.status();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::RecorderStatusChanged { status },
    ))
}

pub(super) async fn handle_start_recording(
    ctx: &ServerContext,
    target: String,
    geometry: Option<String>,
    max_duration_secs: u32,
    export_live_wallpaper: bool,
) -> Option<IpcEvent> {
    let (rev, out_dir) = {
        let guard = ctx.state.lock().await;
        let dir = resolve_recordings_dir(&guard.xdg_paths());
        (guard.state_revision(), dir)
    };
    let status = ctx.recorder.start(
        std::sync::Arc::clone(&ctx.state),
        &out_dir,
        &target,
        geometry.as_deref(),
        max_duration_secs,
        export_live_wallpaper,
    );
    let event = IpcEvent::new(rev, IpcEventPayload::RecorderStatusChanged { status });
    ctx.state.lock().await.broadcast(&event);
    Some(event)
}

pub(super) async fn handle_stop_recording(ctx: &ServerContext) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let status = ctx.recorder.stop();
    let event = IpcEvent::new(rev, IpcEventPayload::RecorderStatusChanged { status });
    ctx.state.lock().await.broadcast(&event);
    Some(event)
}

pub(super) fn shutdown_recorder(ctx: &ServerContext) {
    let _ = ctx.recorder.stop();
}

fn resolve_recordings_dir(xdg: &aether_core::XdgPaths) -> PathBuf {
    xdg.state_generated_dir().join("recordings")
}
