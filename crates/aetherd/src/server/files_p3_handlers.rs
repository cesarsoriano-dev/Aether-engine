use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use aether_core::{
    BatchRenameSpec, FileSearchFilter, FileUndoAction, FilesError, build_batch_rename_preview,
    dedupe_watch_paths, execute_batch_rename_pairs, is_relevant_gio_monitor_line,
    search_files_walk, validate_fs_path,
};
use aether_protocol::{IpcEvent, IpcEventPayload};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::watch;

use crate::files_phase3::run_ripgrep_search;
use crate::files_runtime::{FILES_WATCH_DEBOUNCE, spawn_gio_monitor};

use super::ServerContext;
use super::files_handlers::refresh_current_dir;
use super::files_p2_handlers::record_undo_action;

pub(super) fn cancel_all_watches(ctx: &ServerContext) {
    let entries = std::mem::take(
        &mut *ctx
            .files_watchers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    for (_, tx) in entries {
        let _ = tx.send(true);
    }
}

pub(super) fn cancel_active_search(ctx: &ServerContext) {
    if let Some((_, flag)) = ctx
        .files_search_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        flag.store(true, Ordering::SeqCst);
    }
}

fn spawn_dir_watcher(ctx: ServerContext, target: PathBuf, mut cancel_rx: watch::Receiver<bool>) {
    tokio::spawn(async move {
        let Ok(mut child) = spawn_gio_monitor(&target) else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill().await;
            return;
        };
        let mut lines = BufReader::new(stdout).lines();
        let mut dirty = false;
        let debounce = tokio::time::sleep(FILES_WATCH_DEBOUNCE);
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
                        Ok(Some(line)) if is_relevant_gio_monitor_line(&line) => {
                            dirty = true;
                            debounce.as_mut().reset(tokio::time::Instant::now() + FILES_WATCH_DEBOUNCE);
                        }
                        Ok(Some(_)) => {}
                        _ => break,
                    }
                }
                () = &mut debounce, if dirty => {
                    dirty = false;
                    refresh_current_dir(&ctx, target.clone()).await;
                }
            }
        }
        let _ = child.kill().await;
    });
}

pub(super) fn replace_watch_paths(ctx: &ServerContext, raw_paths: Vec<String>) {
    let mut valid = Vec::new();
    for raw in raw_paths {
        if raw.is_empty() {
            continue;
        }
        if let Ok(p) = validate_fs_path(&raw)
            && p.is_dir()
        {
            valid.push(p);
        }
    }
    let desired = dedupe_watch_paths(&valid);
    let mut to_spawn = Vec::new();
    let mut to_cancel = Vec::new();
    {
        let mut guard = ctx
            .files_watchers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut retained = Vec::new();
        for (path, tx) in guard.drain(..) {
            if desired.contains(&path) {
                retained.push((path, tx));
            } else {
                to_cancel.push(tx);
            }
        }
        for path in desired {
            if !retained.iter().any(|(existing, _)| existing == &path) {
                let (tx, rx) = watch::channel(false);
                retained.push((path.clone(), tx));
                to_spawn.push((path, rx));
            }
        }
        *guard = retained;
    }
    for tx in to_cancel {
        let _ = tx.send(true);
    }
    for (path, rx) in to_spawn {
        spawn_dir_watcher(ctx.clone(), path, rx);
    }
}

pub(super) async fn handle_set_files_watches(
    ctx: &ServerContext,
    paths: Vec<String>,
) -> Option<IpcEvent> {
    replace_watch_paths(ctx, paths);
    None
}

async fn emit_action_result(ctx: &ServerContext, res: Result<(), FilesError>) {
    let (ok, error) = match res {
        Ok(()) => (true, None),
        Err(err) => (false, Some(err.to_string())),
    };
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::FilesActionResult { ok, error });
}

pub(super) async fn handle_files_search_start(
    ctx: &ServerContext,
    root_dir: String,
    filter: FileSearchFilter,
) -> Option<IpcEvent> {
    cancel_active_search(ctx);
    let root = match validate_fs_path(&root_dir) {
        Ok(p) if p.is_dir() => p,
        Ok(p) => {
            emit_action_result(ctx, Err(FilesError::InvalidPath(p.display().to_string()))).await;
            return None;
        }
        Err(err) => {
            emit_action_result(ctx, Err(err)).await;
            return None;
        }
    };
    let req_id = filter.request_id;
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut slot = ctx
            .files_search_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some((req_id, Arc::clone(&cancel_flag)));
    }
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let results = if filter.content_mode && !filter.query.trim().is_empty() {
            if let Some(rg_res) = run_ripgrep_search(&root, &filter, &cancel_flag).await {
                rg_res
            } else {
                let f = filter.clone();
                let r = root.clone();
                let c = Arc::clone(&cancel_flag);
                tokio::task::spawn_blocking(move || search_files_walk(&r, &f, &c))
                    .await
                    .unwrap_or_default()
            }
        } else {
            let f = filter.clone();
            let r = root.clone();
            let c = Arc::clone(&cancel_flag);
            tokio::task::spawn_blocking(move || search_files_walk(&r, &f, &c))
                .await
                .unwrap_or_default()
        };
        {
            let mut slot = task_ctx
                .files_search_cancel
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if slot.as_ref().is_some_and(|(id, _)| *id == req_id) {
                *slot = None;
            }
        }
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesSearchResults { results });
    });
    None
}

pub(super) async fn handle_files_search_cancel(
    ctx: &ServerContext,
    request_id: u64,
) -> Option<IpcEvent> {
    let mut slot = ctx
        .files_search_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if slot
        .as_ref()
        .is_some_and(|(id, _)| *id == request_id || request_id == 0)
        && let Some((_, flag)) = slot.take()
    {
        flag.store(true, Ordering::SeqCst);
    }
    None
}

pub(super) async fn handle_files_batch_rename_preview(
    ctx: &ServerContext,
    dir: String,
    paths: Vec<String>,
    spec: BatchRenameSpec,
) -> Option<IpcEvent> {
    let dir_path = match validate_fs_path(&dir) {
        Ok(p) if p.is_dir() => p,
        Ok(p) => {
            emit_action_result(ctx, Err(FilesError::InvalidPath(p.display().to_string()))).await;
            return None;
        }
        Err(err) => {
            emit_action_result(ctx, Err(err)).await;
            return None;
        }
    };
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let preview = tokio::task::spawn_blocking(move || {
            build_batch_rename_preview(&dir_path, &paths, &spec)
        })
        .await
        .unwrap_or_default();
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesBatchRenamePreviewReady { preview });
    });
    None
}

pub(super) async fn handle_files_batch_rename_apply(
    ctx: &ServerContext,
    dir: String,
    paths: Vec<String>,
    spec: BatchRenameSpec,
) -> Option<IpcEvent> {
    let dir_path = match validate_fs_path(&dir) {
        Ok(p) if p.is_dir() => p,
        Ok(p) => {
            emit_action_result(ctx, Err(FilesError::InvalidPath(p.display().to_string()))).await;
            return None;
        }
        Err(err) => {
            emit_action_result(ctx, Err(err)).await;
            return None;
        }
    };
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let dir_for_refresh = dir_path.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let preview = build_batch_rename_preview(&dir_path, &paths, &spec);
            if !preview.can_apply {
                return Err(FilesError::InvalidName(
                    "batch rename preview has conflicts or no changes".to_owned(),
                ));
            }
            let pairs: Vec<(PathBuf, PathBuf)> = preview
                .entries
                .into_iter()
                .filter(|e| e.old_name != e.new_name)
                .map(|e| (PathBuf::from(e.path), dir_path.join(e.new_name)))
                .collect();
            execute_batch_rename_pairs(&pairs)?;
            Ok(pairs)
        })
        .await
        .unwrap_or(Err(FilesError::TrashUnavailable));

        match outcome {
            Ok(pairs) => {
                let eq = aether_core::format_equivalent_command(
                    &aether_core::FileEquivalentOp::BatchRename {
                        pairs: pairs.clone(),
                    },
                );
                super::files_p4_handlers::record_terminal_command(&task_ctx, "batch rename", eq)
                    .await;
                record_undo_action(&task_ctx, FileUndoAction::BatchRename { pairs }).await;
                emit_action_result(&task_ctx, Ok(())).await;
                refresh_current_dir(&task_ctx, dir_for_refresh).await;
            }
            Err(err) => emit_action_result(&task_ctx, Err(err)).await,
        }
    });
    None
}

pub(super) async fn handle_files_open_terminal(
    ctx: &ServerContext,
    dir: String,
) -> Option<IpcEvent> {
    let pref = ctx.state.lock().await.preferred_terminal().clone();
    let res = validate_fs_path(&dir)
        .and_then(|p| crate::files_phase3::open_terminal_in_dir_with_pref(&p, &pref).map(|_| ()));
    emit_action_result(ctx, res).await;
    None
}
