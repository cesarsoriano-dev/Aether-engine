use aether_core::reaction_for_build_status;
use aether_protocol::{BuildStatus, IpcEvent, IpcEventPayload, PetReaction};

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
