use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use aether_core::{
    CoalescedQuickAudioBatch, QuickAudioCommand, apply_volume_step,
    is_relevant_pactl_subscribe_line,
};
use aether_protocol::{AudioDeviceKind, IpcEvent, IpcEventPayload, OsdKind};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::watch;

use crate::audio_mixer_runtime::{
    AUDIO_SUBSCRIBE_DEBOUNCE, move_stream_to_sink, query_audio_mixer_state,
    query_default_sink_volume_mute, set_audio_device_mute, set_audio_device_volume,
    set_default_audio_device, set_default_sink_volume_percent, set_stream_mute, set_stream_volume,
    spawn_pactl_subscribe, spawn_rnnoise_filter_chain, toggle_default_sink_mute,
};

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

pub(super) async fn broadcast_audio_mixer_state(ctx: &ServerContext) {
    let rnnoise_running = ctx.rnnoise_active.load(Ordering::SeqCst);
    let state = query_audio_mixer_state(rnnoise_running).await;
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::AudioMixerStateUpdated { state });
}

async fn emit_action_result(ctx: &ServerContext, res: Result<(), aether_core::AudioMixerError>) {
    let (ok, error) = match res {
        Ok(()) => (true, None),
        Err(err) => (false, Some(err.to_string())),
    };
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::AudioMixerActionResult { ok, error });
    broadcast_audio_mixer_state(ctx).await;
}

pub(super) async fn handle_get_audio_mixer_state(ctx: &ServerContext) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        broadcast_audio_mixer_state(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_set_audio_mixer_watch(
    ctx: &ServerContext,
    active: bool,
) -> Option<IpcEvent> {
    cancel_slot(&ctx.audio_watch_cancel);
    if !active {
        return None;
    }
    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    {
        let mut slot = ctx
            .audio_watch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(cancel_tx);
    }
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        broadcast_audio_mixer_state(&task_ctx).await;
        let Ok(mut child) = spawn_pactl_subscribe() else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill().await;
            return;
        };
        let mut lines = BufReader::new(stdout).lines();
        let mut dirty = false;
        let debounce = tokio::time::sleep(AUDIO_SUBSCRIBE_DEBOUNCE);
        tokio::pin!(debounce);

        loop {
            tokio::select! {
                changed = cancel_rx.changed() => {
                    if changed.is_err() || *cancel_rx.borrow() {
                        break;
                    }
                }
                line_res = lines.next_line() => {
                    match line_res {
                        Ok(Some(line)) if is_relevant_pactl_subscribe_line(&line) => {
                            dirty = true;
                            debounce.as_mut().reset(tokio::time::Instant::now() + AUDIO_SUBSCRIBE_DEBOUNCE);
                        }
                        Ok(Some(_)) => {}
                        _ => break,
                    }
                }
                () = &mut debounce, if dirty => {
                    dirty = false;
                    broadcast_audio_mixer_state(&task_ctx).await;
                }
            }
        }
        let _ = child.kill().await;
    });
    None
}

pub(super) async fn handle_set_audio_device_volume(
    ctx: &ServerContext,
    kind: AudioDeviceKind,
    id: u32,
    percent: u8,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = set_audio_device_volume(kind, id, percent).await;
        emit_action_result(&task_ctx, res).await;
    });
    None
}

pub(super) async fn handle_set_audio_device_mute(
    ctx: &ServerContext,
    kind: AudioDeviceKind,
    id: u32,
    muted: bool,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = set_audio_device_mute(kind, id, muted).await;
        emit_action_result(&task_ctx, res).await;
    });
    None
}

pub(super) async fn handle_set_default_audio_device(
    ctx: &ServerContext,
    kind: AudioDeviceKind,
    name: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = set_default_audio_device(kind, &name).await;
        emit_action_result(&task_ctx, res).await;
    });
    None
}

pub(super) async fn handle_set_stream_volume(
    ctx: &ServerContext,
    id: u32,
    percent: u8,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = set_stream_volume(id, percent).await;
        emit_action_result(&task_ctx, res).await;
    });
    None
}

pub(super) async fn handle_set_stream_mute(
    ctx: &ServerContext,
    id: u32,
    muted: bool,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = set_stream_mute(id, muted).await;
        emit_action_result(&task_ctx, res).await;
    });
    None
}

pub(super) async fn handle_move_stream_to_sink(
    ctx: &ServerContext,
    stream_id: u32,
    sink_name: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = move_stream_to_sink(stream_id, &sink_name).await;
        emit_action_result(&task_ctx, res).await;
    });
    None
}

pub(super) async fn handle_set_rnnoise_enabled(
    ctx: &ServerContext,
    enabled: bool,
) -> Option<IpcEvent> {
    cancel_slot(&ctx.rnnoise_cancel);
    ctx.rnnoise_active.store(false, Ordering::SeqCst);
    if !enabled {
        let task_ctx = ctx.clone();
        tokio::spawn(async move {
            broadcast_audio_mixer_state(&task_ctx).await;
        });
        return None;
    }

    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    let child = match spawn_rnnoise_filter_chain() {
        Ok(child) => child,
        Err(err) => {
            let task_ctx = ctx.clone();
            tokio::spawn(async move {
                emit_action_result(&task_ctx, Err(err)).await;
            });
            return None;
        }
    };
    {
        let mut slot = ctx
            .rnnoise_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(cancel_tx);
    }
    ctx.rnnoise_active.store(true, Ordering::SeqCst);
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let mut child = child;
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        broadcast_audio_mixer_state(&task_ctx).await;
        tokio::select! {
            changed = cancel_rx.changed() => {
                if changed.is_err() || *cancel_rx.borrow() {
                    let _ = child.kill().await;
                }
            }
            _ = child.wait() => {}
        }
        task_ctx.rnnoise_active.store(false, Ordering::SeqCst);
        broadcast_audio_mixer_state(&task_ctx).await;
    });
    None
}

struct QuickAudioRunningGuard(Arc<AtomicBool>);

impl Drop for QuickAudioRunningGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

async fn execute_quick_audio_batch(ctx: &ServerContext, batch: CoalescedQuickAudioBatch) {
    let mut last_err: Option<aether_core::AudioMixerError> = None;

    if batch.toggle_mute
        && let Err(err) = toggle_default_sink_mute().await
    {
        last_err = Some(err);
    }

    if let Some(target_pct) = batch.set_percent {
        if let Err(err) = set_default_sink_volume_percent(target_pct).await {
            last_err = Some(err);
        }
    } else if batch.step_percent != 0 {
        match query_default_sink_volume_mute().await {
            Ok((current_vol, _)) => {
                let clamped_delta = i8::try_from(batch.step_percent.clamp(-100, 100)).unwrap_or(0);
                let target_pct = apply_volume_step(current_vol, clamped_delta);
                if let Err(err) = set_default_sink_volume_percent(target_pct).await {
                    last_err = Some(err);
                }
            }
            Err(err) => {
                last_err = Some(err);
            }
        }
    }

    if let Ok((final_vol, final_muted)) = query_default_sink_volume_mute().await {
        ctx.state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::OsdTriggered {
                kind: OsdKind::Volume,
                value: final_vol.min(100),
                muted: final_muted,
            });
    }

    let action_result = match last_err {
        Some(err) => Err(err),
        None => Ok(()),
    };
    emit_action_result(ctx, action_result).await;
}

fn enqueue_quick_audio_command(ctx: &ServerContext, cmd: QuickAudioCommand) {
    let should_spawn = {
        let mut queue = ctx
            .audio_quick_queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        queue.push(cmd);
        ctx.audio_quick_running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    };
    if !should_spawn {
        return;
    }

    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let _running_guard = QuickAudioRunningGuard(Arc::clone(&task_ctx.audio_quick_running));
        loop {
            let next_batch = {
                let mut queue = task_ctx
                    .audio_quick_queue
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                match queue.take() {
                    Some(batch) => Some(batch),
                    None => {
                        task_ctx.audio_quick_running.store(false, Ordering::Release);
                        None
                    }
                }
            };
            let Some(batch) = next_batch else {
                break;
            };
            execute_quick_audio_batch(&task_ctx, batch).await;
        }
    });
}

pub(super) async fn handle_set_default_audio_volume(
    ctx: &ServerContext,
    percent: u8,
) -> Option<IpcEvent> {
    enqueue_quick_audio_command(ctx, QuickAudioCommand::SetPercent(percent));
    None
}

pub(super) async fn handle_step_default_audio_volume(
    ctx: &ServerContext,
    delta_percent: i8,
) -> Option<IpcEvent> {
    enqueue_quick_audio_command(ctx, QuickAudioCommand::StepPercent(delta_percent));
    None
}

pub(super) async fn handle_toggle_default_audio_mute(ctx: &ServerContext) -> Option<IpcEvent> {
    enqueue_quick_audio_command(ctx, QuickAudioCommand::ToggleMute);
    None
}

pub(super) fn shutdown_audio_mixer(ctx: &ServerContext) {
    cancel_slot(&ctx.audio_watch_cancel);
    cancel_slot(&ctx.rnnoise_cancel);
    ctx.rnnoise_active.store(false, Ordering::SeqCst);
}
