use std::time::Duration;

use aether_protocol::{IpcEvent, IpcEventPayload};
use tokio::sync::watch;

use crate::clipboard_runtime::{
    MAX_PIN_TEXT_BYTES, add_pin, clamp_secret_expiry_secs, clear_wayland_clipboard,
    decode_cliphist_bytes, find_pin_content, hashes_match_for_expiry, list_pins,
    read_clipboard_hash, remove_pin, run_cliphist_image_ocr,
};
use crate::screenshot_runtime::copy_text_to_clipboard;

use super::ServerContext;

fn cancel_previous_secret_expiry(ctx: &ServerContext) {
    if let Some(tx) = ctx
        .clipboard_secret_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        let _ = tx.send(true);
    }
}

pub(super) async fn handle_get_clipboard_pins(ctx: &ServerContext) -> Option<IpcEvent> {
    let pins = list_pins(&ctx.clipboard_pins_path);
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::ClipboardPinsUpdated { pins });
    None
}

pub(super) async fn handle_pin_clipboard_entry(
    ctx: &ServerContext,
    cliphist_id: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let Ok(bytes) = decode_cliphist_bytes(&cliphist_id).await else {
            return;
        };
        if bytes.len() > MAX_PIN_TEXT_BYTES {
            return;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            return;
        };
        if let Ok(pins) = add_pin(&task_ctx.clipboard_pins_path, &text, None) {
            task_ctx
                .state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::ClipboardPinsUpdated { pins });
        }
    });
    None
}

pub(super) async fn handle_pin_clipboard_text(
    ctx: &ServerContext,
    text: String,
    label: Option<String>,
) -> Option<IpcEvent> {
    match add_pin(&ctx.clipboard_pins_path, &text, label.as_deref()) {
        Ok(pins) => {
            ctx.state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::ClipboardPinsUpdated { pins });
            None
        }
        Err(msg) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(super::error_event(rev, "clipboard_pin_failed", msg))
        }
    }
}

pub(super) async fn handle_unpin_clipboard_item(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    match remove_pin(&ctx.clipboard_pins_path, id) {
        Ok(pins) => {
            ctx.state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::ClipboardPinsUpdated { pins });
            None
        }
        Err(msg) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(super::error_event(rev, "clipboard_unpin_failed", msg))
        }
    }
}

pub(super) async fn handle_copy_clipboard_pin(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let content = find_pin_content(&ctx.clipboard_pins_path, id)?;
    tokio::spawn(async move {
        let _ = copy_text_to_clipboard(&content).await;
    });
    None
}

pub(super) async fn handle_run_clipboard_image_ocr(
    ctx: &ServerContext,
    cliphist_id: String,
) -> Option<IpcEvent> {
    let ui_lang = ctx.state.lock().await.ui_language();
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let (ok, text, error) = match run_cliphist_image_ocr(&cliphist_id, ui_lang).await {
            Ok(recognized) => (true, recognized, None),
            Err(err) => (false, String::new(), Some(err)),
        };
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::ClipboardOcrResult {
                cliphist_id,
                ok,
                text,
                error,
            });
    });
    None
}

pub(super) async fn handle_schedule_clipboard_secret_expiry(
    ctx: &ServerContext,
    seconds: u32,
) -> Option<IpcEvent> {
    let secs = clamp_secret_expiry_secs(seconds);
    cancel_previous_secret_expiry(ctx);
    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    {
        let mut slot = ctx
            .clipboard_secret_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(cancel_tx);
    }

    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::ClipboardSecretExpiryScheduled { seconds: secs });

    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let captured_hash = read_clipboard_hash().await;
        let sleep = tokio::time::sleep(Duration::from_secs(u64::from(secs)));
        tokio::pin!(sleep);
        let cancelled = tokio::select! {
            changed = cancel_rx.changed() => changed.is_err() || *cancel_rx.borrow(),
            () = &mut sleep => false,
        };
        if cancelled {
            return;
        }
        let current_hash = read_clipboard_hash().await;
        let cleared = if hashes_match_for_expiry(captured_hash.as_deref(), current_hash.as_deref())
        {
            clear_wayland_clipboard().await
        } else {
            false
        };
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::ClipboardSecretExpired { cleared });
    });
    None
}
