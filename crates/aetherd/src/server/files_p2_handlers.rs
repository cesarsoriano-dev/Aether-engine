use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{
    FileUndoAction, FilesError, current_unix_secs, move_entry_to, move_to_trash,
    resolve_xdg_user_dirs, restore_trash_entry, validate_fs_path,
};
use aether_protocol::{
    FileActionKind, FileActionReport, FileArchiveFormat, FileConflictResolution, FileJobKind,
    FileJobState, IpcEvent, IpcEventPayload,
};

use crate::files_jobs::{
    build_transfer_items, estimate_total_bytes, run_transfer_blocking, undo_action_for_transfer,
};
use crate::files_runtime::current_trash_root;
use crate::files_system::{
    apply_file_permissions, collect_file_properties, create_archive_command,
    detect_archive_capabilities, extract_archive_command, list_mount_devices, mount_device,
    unmount_device,
};

use super::ServerContext;
use super::files_handlers::refresh_current_dir;

fn home_path() -> PathBuf {
    env::var("HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

async fn emit_report(ctx: &ServerContext, report: FileActionReport) {
    let ok = report.ok;
    let error = report.error.clone();
    let mut guard = ctx.state.lock().await;
    guard.broadcast_ephemeral(IpcEventPayload::FilesActionReportReady { report });
    guard.broadcast_ephemeral(IpcEventPayload::FilesActionResult { ok, error });
}

pub(super) async fn emit_jobs(ctx: &ServerContext) {
    let jobs = ctx.files_jobs.snapshots();
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::FilesJobsUpdated { jobs });
}

pub(super) async fn emit_undo_state(ctx: &ServerContext) {
    let state = ctx
        .files_undo
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .state();
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::FilesUndoStateChanged { state });
}

pub(super) async fn record_undo_action(ctx: &ServerContext, action: FileUndoAction) {
    ctx.files_undo
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .record(action);
    emit_undo_state(ctx).await;
}

pub(super) async fn handle_files_get_user_dirs(ctx: &ServerContext) -> Option<IpcEvent> {
    let home = home_path();
    let cfg = env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let dirs = resolve_xdg_user_dirs(cfg.as_deref(), &home);
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::FilesUserDirsUpdated { dirs });
    None
}

async fn record_transfer_history(
    ctx: &ServerContext,
    sources: &[String],
    dest_path: &Path,
    cut: bool,
) {
    let eq_sources: Vec<PathBuf> = sources.iter().map(PathBuf::from).collect();
    let eq_op = if cut {
        aether_core::FileEquivalentOp::Move {
            sources: eq_sources,
            dest_dir: dest_path.to_path_buf(),
        }
    } else {
        aether_core::FileEquivalentOp::Copy {
            sources: eq_sources,
            dest_dir: dest_path.to_path_buf(),
        }
    };
    super::files_p4_handlers::record_terminal_command(
        ctx,
        if cut { "move" } else { "copy" },
        aether_core::format_equivalent_command(&eq_op),
    )
    .await;
}

pub(super) async fn handle_files_enqueue_transfer(
    ctx: &ServerContext,
    sources: Vec<String>,
    dest_dir: String,
    cut: bool,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let items = match build_transfer_items(&sources, &dest_dir, cut) {
            Ok(list) => list,
            Err(err) => {
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Paste,
                        ok: false,
                        created_paths: Vec::new(),
                        moved_paths: Vec::new(),
                        skipped_paths: sources,
                        error: Some(err.to_string()),
                    },
                )
                .await;
                return;
            }
        };
        let src_paths: Vec<PathBuf> = items.iter().map(|i| i.src.clone()).collect();
        let dest_path = PathBuf::from(&dest_dir);
        let bytes_total = tokio::task::spawn_blocking(move || estimate_total_bytes(&src_paths))
            .await
            .unwrap_or(0);
        let label = format!("{} ({})", if cut { "move" } else { "copy" }, items.len());
        let reg = task_ctx.files_jobs.register_job(
            if cut {
                FileJobKind::Move
            } else {
                FileJobKind::Copy
            },
            label,
            u32::try_from(items.len()).unwrap_or(u32::MAX),
            bytes_total,
        );
        let job_id = reg.id;
        emit_jobs(&task_ctx).await;

        let jobs_mgr = task_ctx.files_jobs.clone();
        let handle = tokio::runtime::Handle::current();
        let notify_ctx = task_ctx.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let on_progress = move || {
                let c = notify_ctx.clone();
                handle.spawn(async move {
                    emit_jobs(&c).await;
                });
            };
            run_transfer_blocking(&reg, &jobs_mgr, items, &on_progress)
        })
        .await;

        match outcome {
            Ok(done) => {
                if let Some(undo_act) = undo_action_for_transfer(cut, &done) {
                    record_undo_action(&task_ctx, undo_act).await;
                }
                record_transfer_history(&task_ctx, &sources, &dest_path, cut).await;
                let final_state = if done.cancelled {
                    FileJobState::Cancelled
                } else if done.error.is_some() {
                    FileJobState::Failed
                } else {
                    FileJobState::Completed
                };
                task_ctx.files_jobs.finish_job(
                    job_id,
                    final_state,
                    done.error.clone(),
                    done.outputs.clone(),
                );
                emit_jobs(&task_ctx).await;
                refresh_current_dir(&task_ctx, dest_path).await;
            }
            Err(_) => {
                task_ctx.files_jobs.finish_job(
                    job_id,
                    FileJobState::Failed,
                    Some("transfer worker failed".to_owned()),
                    Vec::new(),
                );
                emit_jobs(&task_ctx).await;
            }
        }
    });
    None
}

pub(super) async fn handle_files_job_pause(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let _ = ctx.files_jobs.set_paused(id, true);
    emit_jobs(ctx).await;
    None
}

pub(super) async fn handle_files_job_resume(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let _ = ctx.files_jobs.set_paused(id, false);
    emit_jobs(ctx).await;
    None
}

pub(super) async fn handle_files_job_cancel(ctx: &ServerContext, id: u64) -> Option<IpcEvent> {
    let _ = ctx.files_jobs.cancel_job(id);
    emit_jobs(ctx).await;
    None
}

pub(super) async fn handle_files_job_resolve_conflict(
    ctx: &ServerContext,
    id: u64,
    resolution: FileConflictResolution,
    apply_to_all: bool,
) -> Option<IpcEvent> {
    let _ = ctx
        .files_jobs
        .resolve_conflict(id, resolution, apply_to_all);
    emit_jobs(ctx).await;
    None
}

pub(super) async fn handle_files_jobs_dismiss(
    ctx: &ServerContext,
    id: Option<u64>,
) -> Option<IpcEvent> {
    ctx.files_jobs.dismiss(id);
    emit_jobs(ctx).await;
    None
}

fn execute_undo_step(
    action: &FileUndoAction,
    trash_root: Option<&Path>,
) -> Result<(Option<PathBuf>, FileUndoAction), FilesError> {
    match action {
        FileUndoAction::CreateDir { path } => {
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            let tid = move_to_trash(path, trash, current_unix_secs())?;
            Ok((
                path.parent().map(PathBuf::from),
                FileUndoAction::Trash {
                    original_path: path.clone(),
                    trash_id: tid,
                },
            ))
        }
        FileUndoAction::Rename { from, to } => {
            move_entry_to(to, from)?;
            Ok((
                from.parent().map(PathBuf::from),
                FileUndoAction::Rename {
                    from: to.clone(),
                    to: from.clone(),
                },
            ))
        }
        FileUndoAction::Trash {
            original_path,
            trash_id,
        } => {
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            let restored = restore_trash_entry(trash_id, trash)?;
            Ok((
                restored.parent().map(PathBuf::from),
                FileUndoAction::Trash {
                    original_path: original_path.clone(),
                    trash_id: trash_id.clone(),
                },
            ))
        }
        FileUndoAction::Move { moves } => {
            let mut reverse = Vec::new();
            let mut refresh = None;
            for (src, dst) in moves.iter().rev() {
                move_entry_to(dst, src)?;
                if refresh.is_none() {
                    refresh = src.parent().map(PathBuf::from);
                }
                reverse.push((dst.clone(), src.clone()));
            }
            Ok((refresh, FileUndoAction::Move { moves: reverse }))
        }
        FileUndoAction::DuplicateCopy { created_paths } => {
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            let mut trashed = Vec::new();
            let mut refresh = None;
            for p in created_paths {
                if fs::symlink_metadata(p).is_ok() {
                    let tid = move_to_trash(p, trash, current_unix_secs())?;
                    if refresh.is_none() {
                        refresh = p.parent().map(PathBuf::from);
                    }
                    trashed.push((p.clone(), tid));
                }
            }
            if let Some((orig, tid)) = trashed.first() {
                Ok((
                    refresh,
                    FileUndoAction::Trash {
                        original_path: orig.clone(),
                        trash_id: tid.clone(),
                    },
                ))
            } else {
                Err(FilesError::NotFound(
                    "copied files already moved".to_owned(),
                ))
            }
        }
        FileUndoAction::BatchRename { pairs } => {
            let reverse: Vec<(PathBuf, PathBuf)> = pairs
                .iter()
                .map(|(src, dst)| (dst.clone(), src.clone()))
                .collect();
            aether_core::execute_batch_rename_pairs(&reverse)?;
            let refresh = reverse
                .first()
                .and_then(|(_, dst)| dst.parent().map(PathBuf::from));
            Ok((refresh, FileUndoAction::BatchRename { pairs: reverse }))
        }
    }
}

pub(super) async fn handle_files_undo(ctx: &ServerContext) -> Option<IpcEvent> {
    let popped = ctx
        .files_undo
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pop_undo();
    let Some(action) = popped else {
        emit_report(
            ctx,
            FileActionReport {
                action: FileActionKind::Rename,
                ok: false,
                created_paths: Vec::new(),
                moved_paths: Vec::new(),
                skipped_paths: Vec::new(),
                error: Some("nothing to undo".to_owned()),
            },
        )
        .await;
        emit_undo_state(ctx).await;
        return None;
    };
    let task_ctx = ctx.clone();
    let trash_root = current_trash_root();
    let res =
        tokio::task::spawn_blocking(move || execute_undo_step(&action, trash_root.as_deref()))
            .await
            .unwrap_or(Err(FilesError::TrashUnavailable));
    match res {
        Ok((refresh_dir, inverse)) => {
            task_ctx
                .files_undo
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push_redo(inverse);
            emit_undo_state(&task_ctx).await;
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::Restore,
                    ok: true,
                    created_paths: Vec::new(),
                    moved_paths: Vec::new(),
                    skipped_paths: Vec::new(),
                    error: None,
                },
            )
            .await;
            if let Some(dir) = refresh_dir {
                refresh_current_dir(&task_ctx, dir).await;
            }
        }
        Err(err) => {
            emit_undo_state(&task_ctx).await;
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::Restore,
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
    None
}

pub(super) async fn handle_files_redo(ctx: &ServerContext) -> Option<IpcEvent> {
    let popped = ctx
        .files_undo
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pop_redo();
    let Some(action) = popped else {
        emit_report(
            ctx,
            FileActionReport {
                action: FileActionKind::Rename,
                ok: false,
                created_paths: Vec::new(),
                moved_paths: Vec::new(),
                skipped_paths: Vec::new(),
                error: Some("nothing to redo".to_owned()),
            },
        )
        .await;
        emit_undo_state(ctx).await;
        return None;
    };
    let task_ctx = ctx.clone();
    let trash_root = current_trash_root();
    let res = tokio::task::spawn_blocking(move || match action {
        FileUndoAction::Trash {
            original_path,
            trash_id,
        } => {
            let trash = trash_root.ok_or(FilesError::TrashUnavailable)?;
            if original_path.exists() {
                let tid = move_to_trash(&original_path, &trash, current_unix_secs())?;
                Ok((
                    original_path.parent().map(PathBuf::from),
                    FileUndoAction::Trash {
                        original_path,
                        trash_id: tid,
                    },
                ))
            } else {
                let restored = restore_trash_entry(&trash_id, &trash)?;
                Ok((
                    restored.parent().map(PathBuf::from),
                    FileUndoAction::CreateDir { path: restored },
                ))
            }
        }
        other => execute_undo_step(&other, trash_root.as_deref()),
    })
    .await
    .unwrap_or(Err(FilesError::TrashUnavailable));
    match res {
        Ok((refresh_dir, inverse)) => {
            task_ctx
                .files_undo
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push_undo_without_clearing_redo(inverse);
            emit_undo_state(&task_ctx).await;
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::Restore,
                    ok: true,
                    created_paths: Vec::new(),
                    moved_paths: Vec::new(),
                    skipped_paths: Vec::new(),
                    error: None,
                },
            )
            .await;
            if let Some(dir) = refresh_dir {
                refresh_current_dir(&task_ctx, dir).await;
            }
        }
        Err(err) => {
            emit_undo_state(&task_ctx).await;
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::Restore,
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
    None
}

pub(super) async fn handle_files_archive_capabilities(ctx: &ServerContext) -> Option<IpcEvent> {
    let capabilities = detect_archive_capabilities();
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::FilesArchiveCapabilitiesReady { capabilities });
    None
}

pub(super) async fn handle_files_create_archive(
    ctx: &ServerContext,
    sources: Vec<String>,
    dest_dir: String,
    archive_name: String,
    format: FileArchiveFormat,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let valid_dest = match validate_fs_path(&dest_dir) {
            Ok(p) if p.is_dir() => p,
            _ => {
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Duplicate,
                        ok: false,
                        created_paths: Vec::new(),
                        moved_paths: Vec::new(),
                        skipped_paths: vec![dest_dir],
                        error: Some("invalid destination directory".to_owned()),
                    },
                )
                .await;
                return;
            }
        };
        let valid_sources: Vec<PathBuf> = sources
            .iter()
            .filter_map(|raw| validate_fs_path(raw).ok())
            .collect();
        let reg = task_ctx.files_jobs.register_job(
            FileJobKind::Archive,
            format!("archive {archive_name}"),
            u32::try_from(valid_sources.len()).unwrap_or(0),
            0,
        );
        task_ctx.files_jobs.update_snapshot(reg.id, |snap| {
            snap.state = FileJobState::Running;
        });
        emit_jobs(&task_ctx).await;

        match create_archive_command(&valid_sources, &valid_dest, &archive_name, format).await {
            Ok(out_path) => {
                let out_str = out_path.display().to_string();
                task_ctx.files_jobs.finish_job(
                    reg.id,
                    FileJobState::Completed,
                    None,
                    vec![out_str.clone()],
                );
                emit_jobs(&task_ctx).await;
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Duplicate,
                        ok: true,
                        created_paths: vec![out_str],
                        moved_paths: Vec::new(),
                        skipped_paths: Vec::new(),
                        error: None,
                    },
                )
                .await;
                refresh_current_dir(&task_ctx, valid_dest).await;
            }
            Err(err) => {
                task_ctx.files_jobs.finish_job(
                    reg.id,
                    FileJobState::Failed,
                    Some(err.to_string()),
                    Vec::new(),
                );
                emit_jobs(&task_ctx).await;
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Duplicate,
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

pub(super) async fn handle_files_extract_archive(
    ctx: &ServerContext,
    path: String,
    dest_dir: Option<String>,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let Ok(archive_path) = validate_fs_path(&path) else {
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::Paste,
                    ok: false,
                    created_paths: Vec::new(),
                    moved_paths: Vec::new(),
                    skipped_paths: vec![path.clone()],
                    error: Some(FilesError::InvalidPath(path).to_string()),
                },
            )
            .await;
            return;
        };
        let target_dir = match dest_dir.as_deref() {
            Some(raw) if !raw.is_empty() => validate_fs_path(raw).ok(),
            _ => archive_path.parent().map(PathBuf::from),
        };
        let Some(dest) = target_dir.filter(|p| p.is_dir()) else {
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::Paste,
                    ok: false,
                    created_paths: Vec::new(),
                    moved_paths: Vec::new(),
                    skipped_paths: Vec::new(),
                    error: Some("invalid destination directory".to_owned()),
                },
            )
            .await;
            return;
        };
        let label = archive_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archive")
            .to_owned();
        let reg = task_ctx.files_jobs.register_job(
            FileJobKind::Extract,
            format!("extract {label}"),
            1,
            0,
        );
        task_ctx.files_jobs.update_snapshot(reg.id, |snap| {
            snap.state = FileJobState::Running;
        });
        emit_jobs(&task_ctx).await;

        match extract_archive_command(&archive_path, &dest).await {
            Ok(out_dir) => {
                task_ctx.files_jobs.finish_job(
                    reg.id,
                    FileJobState::Completed,
                    None,
                    vec![out_dir.display().to_string()],
                );
                emit_jobs(&task_ctx).await;
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Paste,
                        ok: true,
                        created_paths: vec![out_dir.display().to_string()],
                        moved_paths: Vec::new(),
                        skipped_paths: Vec::new(),
                        error: None,
                    },
                )
                .await;
                refresh_current_dir(&task_ctx, dest).await;
            }
            Err(err) => {
                task_ctx.files_jobs.finish_job(
                    reg.id,
                    FileJobState::Failed,
                    Some(err.to_string()),
                    Vec::new(),
                );
                emit_jobs(&task_ctx).await;
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Paste,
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

pub(super) async fn handle_files_get_properties(
    ctx: &ServerContext,
    path: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let Ok(validated) = validate_fs_path(&path) else {
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::Open,
                    ok: false,
                    created_paths: Vec::new(),
                    moved_paths: Vec::new(),
                    skipped_paths: Vec::new(),
                    error: Some(FilesError::InvalidPath(path).to_string()),
                },
            )
            .await;
            return;
        };
        match collect_file_properties(&validated).await {
            Ok(properties) => {
                task_ctx
                    .state
                    .lock()
                    .await
                    .broadcast_ephemeral(IpcEventPayload::FilesPropertiesReady { properties });
            }
            Err(err) => {
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Open,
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

pub(super) async fn handle_files_set_permissions(
    ctx: &ServerContext,
    path: String,
    mode_octal: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = tokio::task::spawn_blocking(move || {
            let validated = validate_fs_path(&path)?;
            apply_file_permissions(&validated, &mode_octal)?;
            Ok::<PathBuf, FilesError>(validated)
        })
        .await
        .unwrap_or(Err(FilesError::TrashUnavailable));
        match res {
            Ok(validated) => {
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Rename,
                        ok: true,
                        created_paths: Vec::new(),
                        moved_paths: Vec::new(),
                        skipped_paths: Vec::new(),
                        error: None,
                    },
                )
                .await;
                if let Ok(properties) = collect_file_properties(&validated).await {
                    task_ctx
                        .state
                        .lock()
                        .await
                        .broadcast_ephemeral(IpcEventPayload::FilesPropertiesReady { properties });
                }
                if let Some(parent) = validated.parent() {
                    refresh_current_dir(&task_ctx, parent.to_path_buf()).await;
                }
            }
            Err(err) => {
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Rename,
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

pub(super) async fn handle_files_list_mounts(ctx: &ServerContext) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let (mounts, udisks_available) = list_mount_devices().await;
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesMountsUpdated {
                mounts,
                udisks_available,
            });
    });
    None
}

pub(super) async fn handle_files_mount_device(
    ctx: &ServerContext,
    device_or_uuid: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = mount_device(&device_or_uuid).await;
        let error = res.err().map(|e| e.to_string());
        emit_report(
            &task_ctx,
            FileActionReport {
                action: FileActionKind::Open,
                ok: error.is_none(),
                created_paths: Vec::new(),
                moved_paths: Vec::new(),
                skipped_paths: Vec::new(),
                error,
            },
        )
        .await;
        let (mounts, udisks_available) = list_mount_devices().await;
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesMountsUpdated {
                mounts,
                udisks_available,
            });
    });
    None
}

pub(super) async fn handle_files_unmount_device(
    ctx: &ServerContext,
    target: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = unmount_device(&target).await;
        let error = res.err().map(|e| e.to_string());
        emit_report(
            &task_ctx,
            FileActionReport {
                action: FileActionKind::Open,
                ok: error.is_none(),
                created_paths: Vec::new(),
                moved_paths: Vec::new(),
                skipped_paths: Vec::new(),
                error,
            },
        )
        .await;
        let (mounts, udisks_available) = list_mount_devices().await;
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesMountsUpdated {
                mounts,
                udisks_available,
            });
    });
    None
}

pub(super) fn shutdown_files_jobs(ctx: &ServerContext) {
    ctx.files_jobs.cancel_all();
}
