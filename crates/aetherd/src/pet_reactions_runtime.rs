use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aether_core::{PetReactionEngine, PetReactionTransition};
use aether_protocol::{IpcEvent, IpcEventPayload, PetReaction, PetReactionStatePayload};
use tokio::sync::{Mutex as AsyncMutex, watch};

use crate::state::DaemonState;

#[derive(Clone)]
pub struct PetReactionCoordinator {
    epoch: Instant,
    engine: Arc<Mutex<PetReactionEngine>>,
    deadline_cancel: Arc<Mutex<Option<watch::Sender<bool>>>>,
}

impl Default for PetReactionCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl PetReactionCoordinator {
    #[must_use]
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
            engine: Arc::new(Mutex::new(PetReactionEngine::new())),
            deadline_cancel: Arc::new(Mutex::new(None)),
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    #[must_use]
    pub fn snapshot(&self) -> PetReactionStatePayload {
        let now = self.now_ms();
        self.engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshot(now)
    }

    pub async fn trigger(
        &self,
        state: &Arc<AsyncMutex<DaemonState>>,
        reaction: PetReaction,
    ) -> PetReactionTransition {
        let now = self.now_ms();
        let transition = self
            .engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .trigger(reaction, now);
        self.apply_transition(state, transition).await
    }

    pub async fn set_eco_sleep(
        &self,
        state: &Arc<AsyncMutex<DaemonState>>,
        active: bool,
    ) -> PetReactionTransition {
        let now = self.now_ms();
        let transition = {
            let mut guard = self
                .engine
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if active {
                guard.enter_eco_sleep(now)
            } else {
                guard.exit_eco_sleep(now)
            }
        };
        self.apply_transition(state, transition).await
    }

    pub async fn clear(
        &self,
        state: &Arc<AsyncMutex<DaemonState>>,
        reaction: PetReaction,
    ) -> PetReactionTransition {
        let now = self.now_ms();
        let transition = self
            .engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear_reaction(reaction, now);
        self.apply_transition(state, transition).await
    }

    pub fn shutdown(&self) {
        self.cancel_deadline_task();
    }

    async fn apply_transition(
        &self,
        state: &Arc<AsyncMutex<DaemonState>>,
        transition: PetReactionTransition,
    ) -> PetReactionTransition {
        if transition.changed {
            self.rearm_deadline_if_needed(Arc::clone(state), transition.next_deadline_ms);
            let mut guard = state.lock().await;
            let event = IpcEvent::new(
                guard.state_revision(),
                IpcEventPayload::PetReactionChanged {
                    state: transition.state.clone(),
                },
            );
            guard.broadcast(&event);
        }
        transition
    }

    fn cancel_deadline_task(&self) {
        if let Some(tx) = self
            .deadline_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            let _ = tx.send(true);
        }
    }

    fn rearm_deadline_if_needed(&self, state: Arc<AsyncMutex<DaemonState>>, delay_ms: Option<u64>) {
        self.cancel_deadline_task();
        let Some(wait_ms) = delay_ms else {
            return;
        };
        let (tx, mut rx) = watch::channel(false);
        *self
            .deadline_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(tx);

        let coord = self.clone();
        tokio::spawn(async move {
            let sleep_fut = tokio::time::sleep(Duration::from_millis(wait_ms));
            tokio::select! {
                _ = sleep_fut => {
                    let now = coord.now_ms();
                    let expired = coord
                        .engine
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .expire_if_due(now);
                    if expired.changed {
                        let mut guard = state.lock().await;
                        let event = IpcEvent::new(
                            guard.state_revision(),
                            IpcEventPayload::PetReactionChanged {
                                state: expired.state,
                            },
                        );
                        guard.broadcast(&event);
                    }
                }
                _ = rx.changed() => {}
            }
        });
    }
}
