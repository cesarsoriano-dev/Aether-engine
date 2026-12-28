use std::path::PathBuf;

use aether_core::{
    FilesError, ListDirOptions, build_quicklook_payload, count_trash_entries, create_directory,
    create_empty_file, current_unix_secs, delete_trash_entry, empty_trash, list_directory,
    list_trash_entries, move_to_trash, rename_entry, restore_trash_entry, validate_fs_path,
};
use aether_protocol::{
    FileActionKind, FileActionReport, FileDirectorySnapshot, FileSortField, IpcEvent,
    IpcEventPayload, OverlayVisibility, QuickLookKind,
};

use crate::files_phase3::probe_media_metadata;
use crate::files_runtime::{
    current_default_dir, current_trash_root, get_or_create_file_thumbnail, open_file_external,
};

use super::ServerContext;
use super::files_p3_handlers::{cancel_active_search, cancel_all_watches, replace_watch_paths};
use super::files_p4_handlers::{cancel_active_duplicates, record_terminal_command};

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

async fn emit_action_report(ctx: &ServerContext, report: FileActionReport) {
    let ok = report.ok;
    let error = report.error.clone();
    let mut guard = ctx.state.lock().await;
    guard.broadcast_ephemeral(IpcEventPayload::FilesActionReportReady { report });
    guard.broadcast_ephemeral(IpcEventPayload::FilesActionResult { ok, error });
}

pub(super) async fn refresh_current_dir(ctx: &ServerContext, target: PathBuf) {
    let options = ctx
        .files_last_view
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    broadcast_directory_snapshot(ctx, target, options, None).await;
}

async fn broadcast_directory_snapshot(
    ctx: &ServerContext,
    target: PathBuf,
    options: ListDirOptions,
    window_id: Option<u64>,
) {
    let xdg = ctx.state.lock().await.xdg_paths();
    let trash_root = current_trash_root();
    let fallback_path = target.display().to_string();
    let vol_target = target.clone();
    let volume_fut = crate::files_system::query_volume_info(&vol_target);
    let snapshot_fut = tokio::task::spawn_blocking(move || {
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
                volume_total_bytes: None,
                volume_avail_bytes: None,
                error: Some(err.to_string()),
            },
        }
    });
    let (snapshot_res, vol) = tokio::join!(snapshot_fut, volume_fut);
    if let Ok(mut snapshot) = snapshot_res {
        if let Some(info) = vol {
            snapshot.volume_total_bytes = Some(info.total_bytes);
            snapshot.volume_avail_bytes = Some(info.avail_bytes);
        }
        ctx.state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesDirectoryUpdated {
                snapshot,
                window_id,
            });
    }
}

pub(super) async fn broadcast_trash_list(ctx: &ServerContext) {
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
        cancel_all_watches(ctx);
        cancel_active_search(ctx);
        cancel_active_duplicates(ctx);
    }
    None
}

pub(super) async fn handle_open_files_window(
    ctx: &ServerContext,
    path: Option<String>,
) -> Option<IpcEvent> {
    let validated = match path.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            validate_fs_path(raw).ok().map(|p| p.display().to_string())
        }
        _ => None,
    };
    let _ = ctx.state.lock().await.open_files_window(validated);
    None
}

pub(super) struct ListFilesDirParams {
    pub path: Option<String>,
    pub show_hidden: bool,
    pub sort_by: FileSortField,
    pub descending: bool,
    pub dirs_first: bool,
    pub filter_query: Option<String>,
    pub offset: usize,
    pub limit: usize,
    pub window_id: Option<u64>,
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
        dirs_first: params.dirs_first,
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
    {
        let mut path_guard = ctx
            .files_last_view_path
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *path_guard = Some(resolved.clone());
    }
    let window_id = params.window_id;
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        broadcast_directory_snapshot(&task_ctx, resolved, options, window_id).await;
    });
    None
}

pub(super) async fn handle_set_files_watch(
    ctx: &ServerContext,
    path: Option<String>,
) -> Option<IpcEvent> {
    let paths = path
        .filter(|s| !s.is_empty())
        .into_iter()
        .collect::<Vec<_>>();
    replace_watch_paths(ctx, paths);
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
                let created_str = created.display().to_string();
                let eq =
                    aether_core::format_equivalent_command(&aether_core::FileEquivalentOp::Mkdir {
                        path: created.clone(),
                    });
                record_terminal_command(&task_ctx, "mkdir", eq).await;
                super::files_p2_handlers::record_undo_action(
                    &task_ctx,
                    aether_core::FileUndoAction::CreateDir { path: created },
                )
                .await;
                emit_action_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::CreateDir,
                        ok: true,
                        created_paths: vec![created_str],
                        moved_paths: Vec::new(),
                        skipped_paths: Vec::new(),
                        error: None,
                    },
                )
                .await;
                refresh_current_dir(&task_ctx, dir).await;
            }
            Err(err) => emit_action_result(&task_ctx, Err(err)).await,
        }
    });
    None
}

pub(super) async fn handle_files_create_file(
    ctx: &ServerContext,
    dir: String,
    name: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let outcome = tokio::task::spawn_blocking(move || {
            let parent = validate_fs_path(&dir)?;
            let created = create_empty_file(&parent, &name)?;
            Ok::<(PathBuf, PathBuf), FilesError>((parent, created))
        })
        .await
        .unwrap_or(Err(FilesError::TrashUnavailable));
        match outcome {
            Ok((parent, created)) => {
                let created_str = created.display().to_string();
                let eq = aether_core::format_equivalent_command(
                    &aether_core::FileEquivalentOp::CreateFile {
                        path: created.clone(),
                    },
                );
                record_terminal_command(&task_ctx, "touch", eq).await;
                super::files_p2_handlers::record_undo_action(
                    &task_ctx,
                    aether_core::FileUndoAction::CreateFile { path: created },
                )
                .await;
                emit_action_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::CreateFile,
                        ok: true,
                        created_paths: vec![created_str],
                        moved_paths: Vec::new(),
                        skipped_paths: Vec::new(),
                        error: None,
                    },
                )
                .await;
                refresh_current_dir(&task_ctx, parent).await;
            }
            Err(err) => {
                emit_action_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::CreateFile,
                        ok: false,
                        created_paths: Vec::new(),
                        moved_paths: Vec::new(),
                        skipped_paths: Vec::new(),
                        error: Some(err.to_string()),
                    },
                )
                .await;
            }
        }
    });
    None
}

pub(super) async fn handle_files_trash_batch(
    ctx: &ServerContext,
    paths: Vec<String>,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let trash_root = current_trash_root();
        let outcome = tokio::task::spawn_blocking(move || {
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            let mut trashed = Vec::new();
            let mut moved_paths = Vec::new();
            let mut skipped_paths = Vec::new();
            let mut refresh_dir = None;
            let mut first_error = None;
            for raw in paths {
                match validate_fs_path(&raw) {
                    Ok(src) => match move_to_trash(&src, &trash, current_unix_secs()) {
                        Ok(tid) => {
                            if refresh_dir.is_none() {
                                refresh_dir = src.parent().map(PathBuf::from);
                            }
                            moved_paths.push(src.display().to_string());
                            trashed.push((src, tid));
                        }
                        Err(err) => {
                            if first_error.is_none() {
                                first_error = Some(err.to_string());
                            }
                            skipped_paths.push(raw);
                        }
                    },
                    Err(err) => {
                        if first_error.is_none() {
                            first_error = Some(err.to_string());
                        }
                        skipped_paths.push(raw);
                    }
                }
            }
            Ok::<_, FilesError>((
                refresh_dir,
                trashed,
                moved_paths,
                skipped_paths,
                first_error,
            ))
        })
        .await
        .unwrap_or(Err(FilesError::TrashUnavailable));
        match outcome {
            Ok((refresh_dir, trashed, moved_paths, skipped_paths, first_error)) => {
                let ok = first_error.is_none() && !trashed.is_empty();
                if !trashed.is_empty() {
                    let eq_paths: Vec<PathBuf> = trashed.iter().map(|(p, _)| p.clone()).collect();
                    let eq = aether_core::format_equivalent_command(
                        &aether_core::FileEquivalentOp::Trash { paths: eq_paths },
                    );
                    record_terminal_command(&task_ctx, "trash", eq).await;
                    super::files_p2_handlers::record_undo_action(
                        &task_ctx,
                        aether_core::FileUndoAction::TrashBatch { entries: trashed },
                    )
                    .await;
                }
                emit_action_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Trash,
                        ok,
                        created_paths: Vec::new(),
                        moved_paths,
                        skipped_paths,
                        error: first_error,
                    },
                )
                .await;
                if let Some(dir) = refresh_dir {
                    refresh_current_dir(&task_ctx, dir).await;
                }
                broadcast_trash_list(&task_ctx).await;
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
                let dst_str = dst.display().to_string();
                let eq = aether_core::format_equivalent_command(
                    &aether_core::FileEquivalentOp::Rename {
                        from: src.clone(),
                        to: dst.clone(),
                    },
                );
                record_terminal_command(&task_ctx, "rename", eq).await;
                super::files_p2_handlers::record_undo_action(
                    &task_ctx,
                    aether_core::FileUndoAction::Rename { from: src, to: dst },
                )
                .await;
                emit_action_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Rename,
                        ok: true,
                        created_paths: Vec::new(),
                        moved_paths: vec![dst_str],
                        skipped_paths: Vec::new(),
                        error: None,
                    },
                )
                .await;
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
                let eq =
                    aether_core::format_equivalent_command(&aether_core::FileEquivalentOp::Trash {
                        paths: vec![src.clone()],
                    });
                record_terminal_command(&task_ctx, "trash", eq).await;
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
            build_quicklook_payload(&validated, thumb).map(|p| (validated, p))
        })
        .await;
        match outcome {
            Ok(Ok((validated, mut preview))) => {
                if matches!(
                    preview.kind,
                    QuickLookKind::Image | QuickLookKind::Audio | QuickLookKind::Video
                ) {
                    preview.media_meta = probe_media_metadata(&validated).await;
                }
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
    cancel_all_watches(ctx);
    cancel_active_search(ctx);
    cancel_active_duplicates(ctx);
}
