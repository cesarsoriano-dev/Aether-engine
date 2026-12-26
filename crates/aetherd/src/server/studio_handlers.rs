use aether_core::{
    load_studio_motion_config, save_studio_motion_config_atomic, studio_motion_from_payload,
    studio_motion_state_path, studio_motion_to_payload,
};
use aether_protocol::{IpcEvent, IpcEventPayload, StudioMotionPayload};

use super::ServerContext;

pub(super) async fn handle_get_studio_motion(ctx: &ServerContext) -> Option<IpcEvent> {
    let (rev, xdg) = {
        let guard = ctx.state.lock().await;
        (guard.state_revision(), guard.xdg_paths())
    };
    let path = studio_motion_state_path(&xdg);
    match load_studio_motion_config(&path) {
        Ok(cfg) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::StudioMotionChanged {
                motion: studio_motion_to_payload(&cfg),
            },
        )),
        Err(err) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_motion_load_failed".to_owned(),
                message: err.to_string(),
            },
        )),
    }
}

pub(super) async fn handle_apply_studio_motion(
    ctx: &ServerContext,
    payload: StudioMotionPayload,
) -> Option<IpcEvent> {
    let (rev, xdg) = {
        let guard = ctx.state.lock().await;
        (guard.state_revision(), guard.xdg_paths())
    };
    let config = match studio_motion_from_payload(&payload) {
        Ok(cfg) => cfg,
        Err(err) => {
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::Error {
                    code: "studio_motion_invalid".to_owned(),
                    message: err.to_string(),
                },
            ));
        }
    };
    let path = studio_motion_state_path(&xdg);
    if path.exists()
        && let Err(err) = load_studio_motion_config(&path)
    {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_motion_corrupt_refused".to_owned(),
                message: err.to_string(),
            },
        ));
    }
    if let Err(err) = save_studio_motion_config_atomic(&path, &config) {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_motion_save_failed".to_owned(),
                message: err.to_string(),
            },
        ));
    }
    let normalized = studio_motion_to_payload(&config);
    let event = IpcEvent::new(
        rev,
        IpcEventPayload::StudioMotionChanged { motion: normalized },
    );
    ctx.state.lock().await.broadcast(&event);
    Some(event)
}
