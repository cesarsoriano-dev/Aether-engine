use aether_core::{
    FocusSessionOutcome, build_pet_xp_status_payload, credit_focus_session, load_pet_xp_state,
    pet_xp_state_path, reaction_for_build_status, save_pet_xp_state_atomic, set_pet_xp_enabled,
};
use aether_protocol::{BuildStatus, FocusSessionKind, IpcEvent, IpcEventPayload, PetReaction};

use super::ServerContext;

pub(super) async fn handle_get_pet_reaction_state(ctx: &ServerContext) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let state = ctx.pet_reactions.snapshot();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::PetReactionChanged { state },
    ))
}

pub(super) async fn handle_trigger_pet_reaction(
    ctx: &ServerContext,
    reaction: PetReaction,
) -> Option<IpcEvent> {
    let transition = ctx.pet_reactions.trigger(&ctx.state, reaction).await;
    let rev = ctx.state.lock().await.state_revision();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::PetReactionChanged {
            state: transition.state,
        },
    ))
}

pub(super) async fn handle_clear_pet_reaction(
    ctx: &ServerContext,
    reaction: PetReaction,
) -> Option<IpcEvent> {
    let transition = ctx.pet_reactions.clear(&ctx.state, reaction).await;
    let rev = ctx.state.lock().await.state_revision();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::PetReactionChanged {
            state: transition.state,
        },
    ))
}

pub(super) async fn handle_build_status_pet_reaction(ctx: &ServerContext, status: &BuildStatus) {
    if let Some(reaction) = reaction_for_build_status(status) {
        let _ = ctx.pet_reactions.trigger(&ctx.state, reaction).await;
    }
}

pub(super) fn shutdown_pet_reactions(ctx: &ServerContext) {
    ctx.pet_reactions.shutdown();
}

pub(super) async fn handle_get_pet_xp_status(ctx: &ServerContext) -> Option<IpcEvent> {
    let (rev, xdg, active_pet) = {
        let guard = ctx.state.lock().await;
        (
            guard.state_revision(),
            guard.xdg_paths(),
            guard.active_theme_id().as_str().to_owned(),
        )
    };
    let path = pet_xp_state_path(&xdg);
    match load_pet_xp_state(&path) {
        Ok(xp_state) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::PetXpStatusChanged {
                status: build_pet_xp_status_payload(&xp_state, &active_pet),
            },
        )),
        Err(err) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "pet_xp_load_failed".to_owned(),
                message: err.to_string(),
            },
        )),
    }
}

pub(super) async fn handle_set_pet_xp_enabled(
    ctx: &ServerContext,
    enabled: bool,
) -> Option<IpcEvent> {
    let (rev, xdg, active_pet) = {
        let guard = ctx.state.lock().await;
        (
            guard.state_revision(),
            guard.xdg_paths(),
            guard.active_theme_id().as_str().to_owned(),
        )
    };
    let path = pet_xp_state_path(&xdg);
    let mut xp_state = match load_pet_xp_state(&path) {
        Ok(loaded) => loaded,
        Err(err) => {
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::Error {
                    code: "pet_xp_corrupt_refused".to_owned(),
                    message: err.to_string(),
                },
            ));
        }
    };
    set_pet_xp_enabled(&mut xp_state, enabled);
    if let Err(err) = save_pet_xp_state_atomic(&path, &xp_state) {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "pet_xp_save_failed".to_owned(),
                message: err.to_string(),
            },
        ));
    }
    let event = IpcEvent::new(
        rev,
        IpcEventPayload::PetXpStatusChanged {
            status: build_pet_xp_status_payload(&xp_state, &active_pet),
        },
    );
    ctx.state.lock().await.broadcast(&event);
    Some(event)
}

pub(super) async fn handle_record_focus_session_completed(
    ctx: &ServerContext,
    session_id: String,
    completed_minutes: u32,
    kind: FocusSessionKind,
) -> Option<IpcEvent> {
    let (rev, xdg, active_pet) = {
        let guard = ctx.state.lock().await;
        (
            guard.state_revision(),
            guard.xdg_paths(),
            guard.active_theme_id().as_str().to_owned(),
        )
    };
    let path = pet_xp_state_path(&xdg);
    let mut xp_state = match load_pet_xp_state(&path) {
        Ok(loaded) => loaded,
        Err(err) => {
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::Error {
                    code: "pet_xp_corrupt_refused".to_owned(),
                    message: err.to_string(),
                },
            ));
        }
    };
    let awarded = credit_focus_session(
        &mut xp_state,
        &active_pet,
        &session_id,
        FocusSessionOutcome::Completed {
            minutes: completed_minutes,
            kind,
        },
    );
    if awarded > 0
        && let Err(err) = save_pet_xp_state_atomic(&path, &xp_state)
    {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "pet_xp_save_failed".to_owned(),
                message: err.to_string(),
            },
        ));
    }
    let event = IpcEvent::new(
        rev,
        IpcEventPayload::PetXpStatusChanged {
            status: build_pet_xp_status_payload(&xp_state, &active_pet),
        },
    );
    ctx.state.lock().await.broadcast(&event);
    Some(event)
}
