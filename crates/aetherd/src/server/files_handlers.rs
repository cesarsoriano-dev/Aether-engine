use std::path::PathBuf;

use aether_core::{
    FilesError, ListDirOptions, build_quicklook_payload, count_trash_entries, create_directory,
    current_unix_secs, delete_trash_entry, empty_trash, is_relevant_gio_monitor_line,
    list_directory, list_trash_entries, move_to_trash, rename_entry, restore_trash_entry,
    validate_fs_path,
};
use aether_protocol::{
    FileDirectorySnapshot, FileSortField, IpcEvent, IpcEventPayload, OverlayVisibility,
};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::watch;

use crate::files_runtime::{
    FILES_WATCH_DEBOUNCE, current_default_dir, current_trash_root, get_or_create_file_thumbnail,
    open_file_external, spawn_gio_monitor,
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

pub(super) async fn refresh_current_dir(ctx: &ServerContext, target: PathBuf) {
    let options = ctx
        .files_last_view
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    broadcast_directory_snapshot(ctx, target, options).await;
}

async fn broadcast_directory_snapshot(
    ctx: &ServerContext,
    target: PathBuf,
    options: ListDirOptions,
) {
    let xdg = ctx.state.lock().await.xdg_paths();
    let trash_root = current_trash_root();
    let fallback_path = target.display().to_string();
    let snapshot = tokio::task::spawn_blocking(move || {
        let trash_count = trash_root.as_deref().map_or(0, count_trash_entries);
        match list_directory(&target, &options, trash_count, |entry_path, _ext| {
            get_or_create_file_thumbnail(&xdg, entry_path)
        }) {
            Ok(snap) => snap,
            Err(err) => FileDirectorySnapshot {
                current_path: fallback_path,
                parent_path: target.parent().map(|p| p.display().to_string()),
                entries: Vec::new(),
                total_entries: 0,
                offset: 0,
                has_more: false,
                truncated: false,
                trash_count,
                error: Some(err.to_string()),
            },
        }
    })
    .await
    .ok();
    if let Some(snapshot) = snapshot {
        ctx.state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesDirectoryUpdated { snapshot });
    }
}

async fn broadcast_trash_list(ctx: &ServerContext) {
    let trash_root = current_trash_root();
    let entries = tokio::task::spawn_blocking(move || {
        trash_root
            .as_deref()
            .map_or_else(Vec::new, list_trash_entries)
    })
    .await
    .unwrap_or_default();
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::FilesTrashUpdated { entries });
}

pub(super) async fn handle_toggle_files(ctx: &ServerContext) -> Option<IpcEvent> {
    let event = ctx.state.lock().await.toggle_files();
    if matches!(
        event.payload,
        IpcEventPayload::FilesOverlayToggled {
            state: OverlayVisibility::Hidden
        }
    ) {
        cancel_slot(&ctx.files_watch_cancel);
    }
    None
}

pub(super) struct ListFilesDirParams {
    pub path: Option<String>,
    pub show_hidden: bool,
    pub sort_by: FileSortField,
    pub descending: bool,
    pub filter_query: Option<String>,
    pub offset: usize,
    pub limit: usize,
}

pub(super) async fn handle_list_files_dir(
    ctx: &ServerContext,
    params: ListFilesDirParams,
) -> Option<IpcEvent> {
    let resolved = match params.path.as_deref() {
        Some(raw) if !raw.is_empty() => match validate_fs_path(raw) {
            Ok(p) => p,
            Err(err) => {
                emit_action_result(ctx, Err(err)).await;
                return None;
            }
        },
        _ => current_default_dir(),
    };
    let options = ListDirOptions {
        show_hidden: params.show_hidden,
        sort_by: params.sort_by,
        descending: params.descending,
        filter_query: params.filter_query,
        offset: params.offset,
        limit: params.limit,
    };
    {
        let mut guard = ctx
            .files_last_view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = options.clone();
    }
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        broadcast_directory_snapshot(&task_ctx, resolved, options).await;
    });
    None
}

pub(super) async fn handle_set_files_watch(
    ctx: &ServerContext,
    path: Option<String>,
) -> Option<IpcEvent> {
    cancel_slot(&ctx.files_watch_cancel);
    let raw = path.filter(|s| !s.is_empty())?;
    let target = validate_fs_path(&raw).ok()?;
    if !target.is_dir() {
        return None;
    }
    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    {
        let mut slot = ctx
            .files_watch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(cancel_tx);
    }
    let task_ctx = ctx.clone();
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
                    refresh_current_dir(&task_ctx, target.clone()).await;
                }
            }
        }
        let _ = child.kill().await;
    });
    None
}

pub(super) async fn handle_create_files_dir(
    ctx: &ServerContext,
    parent: String,
    name: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = validate_fs_path(&parent)
            .and_then(|dir| create_directory(&dir, &name).map(|created| (dir, created)));
        match res {
            Ok((dir, created)) => {
                super::files_p2_handlers::record_undo_action(
                    &task_ctx,
                    aether_core::FileUndoAction::CreateDir { path: created },
                )
                .await;
                emit_action_result(&task_ctx, Ok(())).await;
                refresh_current_dir(&task_ctx, dir).await;
            }
            Err(err) => emit_action_result(&task_ctx, Err(err)).await,
        }
    });
    None
}

pub(super) async fn handle_rename_file_entry(
    ctx: &ServerContext,
    path: String,
    new_name: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = validate_fs_path(&path).and_then(|src| {
            let parent = src.parent().map(PathBuf::from);
            rename_entry(&src, &new_name).map(|dst| (parent, src, dst))
        });
        match res {
            Ok((parent, src, dst)) => {
                super::files_p2_handlers::record_undo_action(
                    &task_ctx,
                    aether_core::FileUndoAction::Rename { from: src, to: dst },
                )
                .await;
                emit_action_result(&task_ctx, Ok(())).await;
                if let Some(dir) = parent {
                    refresh_current_dir(&task_ctx, dir).await;
                }
            }
            Err(err) => emit_action_result(&task_ctx, Err(err)).await,
        }
    });
    None
}

pub(super) async fn handle_trash_file_entry(ctx: &ServerContext, path: String) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let trash_root = current_trash_root();
        let outcome = tokio::task::spawn_blocking(move || {
            let src = validate_fs_path(&path)?;
            let parent = src.parent().map(PathBuf::from);
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            move_to_trash(&src, &trash, current_unix_secs()).map(|tid| (parent, src, tid))
        })
        .await
        .unwrap_or(Err(FilesError::TrashUnavailable));
        match outcome {
            Ok((parent, src, trash_id)) => {
                super::files_p2_handlers::record_undo_action(
                    &task_ctx,
                    aether_core::FileUndoAction::Trash {
                        original_path: src,
                        trash_id,
                    },
                )
                .await;
                emit_action_result(&task_ctx, Ok(())).await;
                if let Some(dir) = parent {
                    refresh_current_dir(&task_ctx, dir).await;
                }
                broadcast_trash_list(&task_ctx).await;
            }
            Err(err) => emit_action_result(&task_ctx, Err(err)).await,
        }
    });
    None
}

pub(super) async fn handle_list_trash(ctx: &ServerContext) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        broadcast_trash_list(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_restore_trash_entry(
    ctx: &ServerContext,
    trash_id: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let trash_root = current_trash_root();
        let outcome = tokio::task::spawn_blocking(move || {
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            restore_trash_entry(&trash_id, &trash).map(|_| ())
        })
        .await
        .unwrap_or(Err(FilesError::TrashUnavailable));
        emit_action_result(&task_ctx, outcome).await;
        broadcast_trash_list(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_delete_trash_entry(
    ctx: &ServerContext,
    trash_id: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let trash_root = current_trash_root();
        let outcome = tokio::task::spawn_blocking(move || {
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            delete_trash_entry(&trash_id, &trash)
        })
        .await
        .unwrap_or(Err(FilesError::TrashUnavailable));
        emit_action_result(&task_ctx, outcome).await;
        broadcast_trash_list(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_empty_trash(ctx: &ServerContext) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let trash_root = current_trash_root();
        let outcome = tokio::task::spawn_blocking(move || {
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            empty_trash(&trash).map(|_| ())
        })
        .await
        .unwrap_or(Err(FilesError::TrashUnavailable));
        emit_action_result(&task_ctx, outcome).await;
        broadcast_trash_list(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_open_file_entry(ctx: &ServerContext, path: String) -> Option<IpcEvent> {
    let res = validate_fs_path(&path).and_then(|p| open_file_external(&p));
    emit_action_result(ctx, res).await;
    None
}

pub(super) async fn handle_request_quicklook(
    ctx: &ServerContext,
    path: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    let xdg = ctx.state.lock().await.xdg_paths();
    tokio::spawn(async move {
        let outcome = tokio::task::spawn_blocking(move || {
            let validated = validate_fs_path(&path)?;
            let thumb = get_or_create_file_thumbnail(&xdg, &validated);
            build_quicklook_payload(&validated, thumb)
        })
        .await;
        match outcome {
            Ok(Ok(preview)) => {
                task_ctx
                    .state
                    .lock()
                    .await
                    .broadcast_ephemeral(IpcEventPayload::FilesQuickLookReady { preview });
            }
            Ok(Err(err)) => emit_action_result(&task_ctx, Err(err)).await,
            Err(_) => {
                emit_action_result(&task_ctx, Err(FilesError::TrashUnavailable)).await;
            }
        }
    });
    None
}

pub(super) fn shutdown_files(ctx: &ServerContext) {
    cancel_slot(&ctx.files_watch_cancel);
}
