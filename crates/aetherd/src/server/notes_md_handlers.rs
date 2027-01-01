use std::path::PathBuf;
use std::time::Duration;

use aether_core::{
    append_markdown_task_checked, blake3_markdown_hash, default_allowed_notes_roots,
    is_relevant_gio_monitor_line, parse_markdown_tasks, read_markdown_notes_bounded,
    toggle_markdown_checkbox, validate_markdown_notes_path, write_markdown_notes_atomic,
};
use aether_protocol::{IpcEvent, IpcEventPayload};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::watch;

use crate::files_runtime::spawn_gio_monitor;

use super::ServerContext;

const NOTES_WATCH_DEBOUNCE: Duration = Duration::from_millis(180);
const MAX_IPC_MARKDOWN_RAW_BYTES: usize = 16 * 1024;

fn cancel_notes_watcher(ctx: &ServerContext) {
    if let Some(tx) = ctx
        .notes_md_watch_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        let _ = tx.send(true);
    }
}

fn record_last_hash(ctx: &ServerContext, hash: Option<[u8; 32]>) {
    *ctx.notes_md_last_hash
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = hash;
}

fn matches_last_hash(ctx: &ServerContext, hash: [u8; 32]) -> bool {
    ctx.notes_md_last_hash
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some_and(|prev| prev == hash)
}

fn truncate_raw_for_ipc(content: &str) -> String {
    if content.len() <= MAX_IPC_MARKDOWN_RAW_BYTES {
        return content.to_owned();
    }
    let mut end = MAX_IPC_MARKDOWN_RAW_BYTES;
    while end > 0 && !content.is_char_boundary(end) {
        end -= 1;
    }
    content[..end].to_owned()
}

fn build_synced_payload(path: Option<String>, content: &str) -> IpcEventPayload {
    let tasks = parse_markdown_tasks(content);
    IpcEventPayload::QuickNotesMarkdownSynced {
        path,
        tasks,
        raw: truncate_raw_for_ipc(content),
        synced: true,
        error: None,
    }
}

fn build_error_payload(path: Option<String>, error: String) -> IpcEventPayload {
    IpcEventPayload::QuickNotesMarkdownSynced {
        path,
        tasks: Vec::new(),
        raw: String::new(),
        synced: false,
        error: Some(error),
    }
}

async fn reload_and_broadcast_if_changed(ctx: &ServerContext, path: PathBuf, suppress_self: bool) {
    let path_str = path.to_string_lossy().into_owned();
    let read_path = path.clone();
    let read_res = tokio::task::spawn_blocking(move || {
        let roots = default_allowed_notes_roots();
        read_markdown_notes_bounded(&read_path, &roots)
    })
    .await;

    let payload = match read_res {
        Ok(Ok(content)) => {
            let hash = blake3_markdown_hash(&content);
            if suppress_self && matches_last_hash(ctx, hash) {
                return;
            }
            record_last_hash(ctx, Some(hash));
            build_synced_payload(Some(path_str), &content)
        }
        Ok(Err(err)) => build_error_payload(Some(path_str), err.to_string()),
        Err(err) => build_error_payload(Some(path_str), err.to_string()),
    };
    ctx.state.lock().await.broadcast_ephemeral(payload);
}

fn spawn_notes_parent_watcher(
    ctx: ServerContext,
    file_path: PathBuf,
    parent_dir: PathBuf,
    mut cancel_rx: watch::Receiver<bool>,
) {
    let target_name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .unwrap_or_default();
    tokio::spawn(async move {
        let Ok(mut child) = spawn_gio_monitor(&parent_dir) else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill().await;
            return;
        };
        let mut lines = BufReader::new(stdout).lines();
        let mut dirty = false;
        let debounce = tokio::time::sleep(NOTES_WATCH_DEBOUNCE);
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
                        Ok(Some(line)) if is_relevant_gio_monitor_line(&line)
                            && (target_name.is_empty() || line.contains(&target_name)) =>
                        {
                            dirty = true;
                            debounce.as_mut().reset(tokio::time::Instant::now() + NOTES_WATCH_DEBOUNCE);
                        }
                        Ok(Some(_)) => {}
                        _ => break,
                    }
                }
                () = &mut debounce, if dirty => {
                    dirty = false;
                    reload_and_broadcast_if_changed(&ctx, file_path.clone(), true).await;
                }
            }
        }
        let _ = child.kill().await;
    });
}

pub(super) async fn sync_notes_markdown_watcher(ctx: &ServerContext) {
    cancel_notes_watcher(ctx);
    let configured = ctx
        .state
        .lock()
        .await
        .notes_markdown_path()
        .map(str::to_owned);
    let Some(raw_path) = configured else {
        record_last_hash(ctx, None);
        return;
    };
    let validated = tokio::task::spawn_blocking(move || {
        let roots = default_allowed_notes_roots();
        validate_markdown_notes_path(&raw_path, &roots)
    })
    .await;
    let Ok(Ok(file_path)) = validated else {
        return;
    };
    if let Some(parent_dir) = file_path.parent().map(PathBuf::from)
        && parent_dir.is_dir()
    {
        let (tx, rx) = watch::channel(false);
        *ctx.notes_md_watch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(tx);
        spawn_notes_parent_watcher(ctx.clone(), file_path.clone(), parent_dir, rx);
    }
    reload_and_broadcast_if_changed(ctx, file_path, false).await;
}

pub(super) fn shutdown_notes_markdown_watcher(ctx: &ServerContext) {
    cancel_notes_watcher(ctx);
}

pub(super) async fn handle_set_quick_notes_file_path(
    ctx: &ServerContext,
    raw_path: Option<String>,
) -> Option<IpcEvent> {
    let cleaned = raw_path
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty());

    let Some(candidate) = cleaned else {
        cancel_notes_watcher(ctx);
        record_last_hash(ctx, None);
        let rev = {
            let mut guard = ctx.state.lock().await;
            let _ = guard.set_notes_markdown_path(None);
            guard.state_revision()
        };
        let payload = IpcEventPayload::QuickNotesMarkdownSynced {
            path: None,
            tasks: Vec::new(),
            raw: String::new(),
            synced: false,
            error: None,
        };
        ctx.state.lock().await.broadcast_ephemeral(payload.clone());
        return Some(IpcEvent::new(rev, payload));
    };

    let validate_input = candidate.clone();
    let validated = tokio::task::spawn_blocking(move || {
        let roots = default_allowed_notes_roots();
        let path = validate_markdown_notes_path(&validate_input, &roots)?;
        let content = if path.exists() {
            read_markdown_notes_bounded(&path, &roots)?
        } else {
            let _ = write_markdown_notes_atomic(&path, "", &roots)?;
            String::new()
        };
        Ok::<_, aether_core::MarkdownNotesError>((path, content))
    })
    .await;

    let rev = ctx.state.lock().await.state_revision();
    match validated {
        Ok(Ok((path, content))) => {
            let path_str = path.to_string_lossy().into_owned();
            record_last_hash(ctx, Some(blake3_markdown_hash(&content)));
            let new_rev = {
                let mut guard = ctx.state.lock().await;
                let _ = guard.set_notes_markdown_path(Some(path_str.clone()));
                guard.state_revision()
            };
            cancel_notes_watcher(ctx);
            if let Some(parent_dir) = path.parent().map(PathBuf::from)
                && parent_dir.is_dir()
            {
                let (tx, rx) = watch::channel(false);
                *ctx.notes_md_watch_cancel
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(tx);
                spawn_notes_parent_watcher(ctx.clone(), path, parent_dir, rx);
            }
            let payload = build_synced_payload(Some(path_str), &content);
            ctx.state.lock().await.broadcast_ephemeral(payload.clone());
            Some(IpcEvent::new(new_rev, payload))
        }
        Ok(Err(err)) => Some(IpcEvent::new(
            rev,
            build_error_payload(Some(candidate), err.to_string()),
        )),
        Err(err) => Some(IpcEvent::new(
            rev,
            build_error_payload(Some(candidate), err.to_string()),
        )),
    }
}

async fn mutate_notes_markdown_file<F>(ctx: &ServerContext, mutator: F) -> Option<IpcEvent>
where
    F: FnOnce(&str) -> Result<String, String> + Send + 'static,
{
    let (rev, configured) = {
        let guard = ctx.state.lock().await;
        (
            guard.state_revision(),
            guard.notes_markdown_path().map(str::to_owned),
        )
    };
    let Some(path_str) = configured else {
        return Some(IpcEvent::new(
            rev,
            build_error_payload(None, "no markdown notes file configured".to_owned()),
        ));
    };
    let path_for_io = PathBuf::from(&path_str);
    let pre_hash = ctx.notes_md_last_hash.clone();
    let outcome = tokio::task::spawn_blocking(move || {
        let roots = default_allowed_notes_roots();
        let current = if path_for_io.exists() {
            read_markdown_notes_bounded(&path_for_io, &roots).map_err(|e| e.to_string())?
        } else {
            String::new()
        };
        let next = mutator(&current)?;
        let expected_hash = blake3_markdown_hash(&next);
        *pre_hash
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(expected_hash);
        let hash =
            write_markdown_notes_atomic(&path_for_io, &next, &roots).map_err(|e| e.to_string())?;
        Ok::<_, String>((next, hash))
    })
    .await;

    match outcome {
        Ok(Ok((next, hash))) => {
            record_last_hash(ctx, Some(hash));
            let payload = build_synced_payload(Some(path_str), &next);
            ctx.state.lock().await.broadcast_ephemeral(payload.clone());
            Some(IpcEvent::new(rev, payload))
        }
        Ok(Err(err)) => Some(IpcEvent::new(rev, build_error_payload(Some(path_str), err))),
        Err(err) => Some(IpcEvent::new(
            rev,
            build_error_payload(Some(path_str), err.to_string()),
        )),
    }
}

pub(super) async fn handle_toggle_quick_note_task(
    ctx: &ServerContext,
    line_index: usize,
) -> Option<IpcEvent> {
    mutate_notes_markdown_file(ctx, move |current| {
        toggle_markdown_checkbox(current, line_index)
            .ok_or_else(|| format!("line {line_index} is not a markdown checkbox task"))
    })
    .await
}

pub(super) async fn handle_add_quick_note_task(
    ctx: &ServerContext,
    text: String,
) -> Option<IpcEvent> {
    mutate_notes_markdown_file(ctx, move |current| {
        append_markdown_task_checked(current, &text).map_err(|err| err.to_string())
    })
    .await
}

pub(super) async fn handle_save_quick_notes_markdown_raw(
    ctx: &ServerContext,
    content: String,
) -> Option<IpcEvent> {
    mutate_notes_markdown_file(ctx, move |_| Ok(content)).await
}
