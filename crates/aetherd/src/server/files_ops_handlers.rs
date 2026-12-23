use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{
    FilesError, copy_entry_to, current_unix_secs, delete_permanent_path, format_file_uri,
    format_text_uri_list, move_entry_to, next_collision_safe_path, paste_timestamped_filename,
    read_system_mounts, validate_fs_path, write_atomic,
};
use aether_protocol::{
    FileActionKind, FileActionReport, FileClipboardMode, FileClipboardState, IpcEvent,
    IpcEventPayload,
};

use crate::files_clipboard::{
    ClipboardPasteContent, launch_with_desktop_id, query_open_with_apps, read_clipboard_for_paste,
    write_clipboard_text, write_clipboard_uri_list,
};

use super::ServerContext;
use super::files_handlers::refresh_current_dir;
use super::files_p4_handlers::record_terminal_command;

async fn emit_report(ctx: &ServerContext, report: FileActionReport) {
    let ok = report.ok;
    let error = report.error.clone();
    let mut guard = ctx.state.lock().await;
    guard.broadcast_ephemeral(IpcEventPayload::FilesActionReportReady { report });
    guard.broadcast_ephemeral(IpcEventPayload::FilesActionResult { ok, error });
}

fn validate_paths(raw_paths: &[String]) -> (Vec<PathBuf>, Vec<String>) {
    let mut valid = Vec::new();
    let mut skipped = Vec::new();
    for raw in raw_paths {
        match validate_fs_path(raw) {
            Ok(p) => valid.push(p),
            Err(_) => skipped.push(raw.clone()),
        }
    }
    (valid, skipped)
}

fn home_dir_from_env() -> Option<PathBuf> {
    env::var("HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

pub(super) async fn handle_files_clipboard_set(
    ctx: &ServerContext,
    paths: Vec<String>,
    cut: bool,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let (valid, skipped) = validate_paths(&paths);
        if valid.is_empty() {
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::CopyPath,
                    ok: false,
                    created_paths: Vec::new(),
                    moved_paths: Vec::new(),
                    skipped_paths: skipped,
                    error: Some("no valid paths to copy".to_owned()),
                },
            )
            .await;
            return;
        }
        let uri_list = format_text_uri_list(&valid);
        let res = write_clipboard_uri_list(&uri_list).await;
        let mode = if cut {
            FileClipboardMode::Cut
        } else {
            FileClipboardMode::Copy
        };
        let state = FileClipboardState {
            mode,
            paths: valid.iter().map(|p| p.display().to_string()).collect(),
        };
        if res.is_ok() {
            {
                let mut slot = task_ctx
                    .files_clipboard
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                *slot = state.clone();
            }
            task_ctx
                .state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::FilesClipboardChanged { state });
        }
        let error = res.err().map(|e| e.to_string());
        emit_report(
            &task_ctx,
            FileActionReport {
                action: FileActionKind::CopyPath,
                ok: error.is_none(),
                created_paths: Vec::new(),
                moved_paths: Vec::new(),
                skipped_paths: skipped,
                error,
            },
        )
        .await;
    });
    None
}

async fn clear_cut_clipboard(ctx: &ServerContext) {
    let empty = FileClipboardState::default();
    let changed = {
        let mut slot = ctx
            .files_clipboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if slot.mode == FileClipboardMode::Cut && !slot.paths.is_empty() {
            *slot = empty.clone();
            true
        } else {
            false
        }
    };
    if changed {
        ctx.state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesClipboardChanged { state: empty });
    }
}

pub(super) async fn handle_files_clipboard_paste(
    ctx: &ServerContext,
    dest_dir: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let dest = match validate_fs_path(&dest_dir) {
            Ok(p) if p.is_dir() => p,
            _ => {
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Paste,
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
        let (internal_mode, internal_paths) = {
            let slot = task_ctx
                .files_clipboard
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let paths = slot.paths.iter().map(PathBuf::from).collect::<Vec<_>>();
            (slot.mode, paths)
        };
        let content = read_clipboard_for_paste(internal_mode, &internal_paths).await;
        let dest_for_refresh = dest.clone();
        let outcome = tokio::task::spawn_blocking(move || execute_paste(&dest, content)).await;
        match outcome {
            Ok(done) => {
                if !done.moved_pairs.is_empty() {
                    let eq_sources: Vec<PathBuf> =
                        done.moved_pairs.iter().map(|(s, _)| s.clone()).collect();
                    let eq = aether_core::format_equivalent_command(
                        &aether_core::FileEquivalentOp::Move {
                            sources: eq_sources,
                            dest_dir: dest_for_refresh.clone(),
                        },
                    );
                    record_terminal_command(&task_ctx, "move", eq).await;
                    super::files_p2_handlers::record_undo_action(
                        &task_ctx,
                        aether_core::FileUndoAction::Move {
                            moves: done.moved_pairs,
                        },
                    )
                    .await;
                } else if !done.created_targets.is_empty() {
                    if !done.copied_sources.is_empty() {
                        let eq = aether_core::format_equivalent_command(
                            &aether_core::FileEquivalentOp::Copy {
                                sources: done.copied_sources,
                                dest_dir: dest_for_refresh.clone(),
                            },
                        );
                        record_terminal_command(&task_ctx, "copy", eq).await;
                    }
                    super::files_p2_handlers::record_undo_action(
                        &task_ctx,
                        aether_core::FileUndoAction::DuplicateCopy {
                            created_paths: done.created_targets,
                        },
                    )
                    .await;
                }
                let should_clear_cut = !done.report.moved_paths.is_empty();
                emit_report(&task_ctx, done.report).await;
                if should_clear_cut {
                    clear_cut_clipboard(&task_ctx).await;
                }
                refresh_current_dir(&task_ctx, dest_for_refresh).await;
            }
            Err(_) => {
                emit_report(
                    &task_ctx,
                    FileActionReport {
                        action: FileActionKind::Paste,
                        ok: false,
                        created_paths: Vec::new(),
                        moved_paths: Vec::new(),
                        skipped_paths: Vec::new(),
                        error: Some("paste task failed".to_owned()),
                    },
                )
                .await;
            }
        }
    });
    None
}

struct PasteOutcome {
    report: FileActionReport,
    moved_pairs: Vec<(PathBuf, PathBuf)>,
    copied_sources: Vec<PathBuf>,
    created_targets: Vec<PathBuf>,
}

fn execute_paste(dest: &Path, content: ClipboardPasteContent) -> PasteOutcome {
    let mut created_paths = Vec::new();
    let mut moved_paths = Vec::new();
    let mut skipped_paths = Vec::new();
    let mut moved_pairs = Vec::new();
    let mut copied_sources = Vec::new();
    let mut created_targets = Vec::new();
    let mut first_error: Option<String> = None;

    match content {
        ClipboardPasteContent::Paths { mode, paths } => {
            for src in paths {
                let Ok(meta) = fs::symlink_metadata(&src) else {
                    skipped_paths.push(src.display().to_string());
                    continue;
                };
                let Some(name) = src.file_name().and_then(|n| n.to_str()) else {
                    skipped_paths.push(src.display().to_string());
                    continue;
                };
                let is_dir = meta.is_dir() && !meta.file_type().is_symlink();
                let target = next_collision_safe_path(dest, name, is_dir, false);
                let op_res = if mode == FileClipboardMode::Cut {
                    move_entry_to(&src, &target)
                } else {
                    copy_entry_to(&src, &target)
                };
                match op_res {
                    Ok(()) => {
                        if mode == FileClipboardMode::Cut {
                            moved_paths.push(target.display().to_string());
                            moved_pairs.push((src, target));
                        } else {
                            created_paths.push(target.display().to_string());
                            copied_sources.push(src);
                            created_targets.push(target);
                        }
                    }
                    Err(err) => {
                        if first_error.is_none() {
                            first_error = Some(err.to_string());
                        }
                        skipped_paths.push(src.display().to_string());
                    }
                }
            }
        }
        ClipboardPasteContent::ImagePng(bytes) => {
            let name = paste_timestamped_filename("png", current_unix_secs());
            let target = next_collision_safe_path(dest, &name, false, false);
            match write_atomic(&target, &bytes) {
                Ok(()) => {
                    created_paths.push(target.display().to_string());
                    created_targets.push(target);
                }
                Err(err) => first_error = Some(err.to_string()),
            }
        }
        ClipboardPasteContent::TextPlain(bytes) => {
            let name = paste_timestamped_filename("txt", current_unix_secs());
            let target = next_collision_safe_path(dest, &name, false, false);
            match write_atomic(&target, &bytes) {
                Ok(()) => {
                    created_paths.push(target.display().to_string());
                    created_targets.push(target);
                }
                Err(err) => first_error = Some(err.to_string()),
            }
        }
        ClipboardPasteContent::Empty => {
            first_error = Some("clipboard is empty".to_owned());
        }
    }

    let ok = first_error.is_none() && (!created_paths.is_empty() || !moved_paths.is_empty());
    PasteOutcome {
        report: FileActionReport {
            action: FileActionKind::Paste,
            ok,
            created_paths,
            moved_paths,
            skipped_paths,
            error: first_error,
        },
        moved_pairs,
        copied_sources,
        created_targets,
    }
}

pub(super) async fn handle_files_duplicate(
    ctx: &ServerContext,
    paths: Vec<String>,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let (valid, mut skipped_paths) = validate_paths(&paths);
        let eq_sources = valid.clone();
        let refresh_dir = valid.first().and_then(|p| p.parent()).map(PathBuf::from);
        let report = tokio::task::spawn_blocking(move || {
            let mut created_paths = Vec::new();
            let mut first_error: Option<String> = None;
            for src in valid {
                let Ok(meta) = fs::symlink_metadata(&src) else {
                    skipped_paths.push(src.display().to_string());
                    continue;
                };
                let (Some(parent), Some(name)) =
                    (src.parent(), src.file_name().and_then(|n| n.to_str()))
                else {
                    skipped_paths.push(src.display().to_string());
                    continue;
                };
                let is_dir = meta.is_dir() && !meta.file_type().is_symlink();
                let target = next_collision_safe_path(parent, name, is_dir, true);
                match copy_entry_to(&src, &target) {
                    Ok(()) => created_paths.push(target.display().to_string()),
                    Err(err) => {
                        if first_error.is_none() {
                            first_error = Some(err.to_string());
                        }
                        skipped_paths.push(src.display().to_string());
                    }
                }
            }
            FileActionReport {
                action: FileActionKind::Duplicate,
                ok: first_error.is_none() && !created_paths.is_empty(),
                created_paths,
                moved_paths: Vec::new(),
                skipped_paths,
                error: first_error,
            }
        })
        .await;
        if let Ok(rep) = report {
            if !rep.created_paths.is_empty() {
                if let Some(dir) = refresh_dir.as_ref() {
                    let eq = aether_core::format_equivalent_command(
                        &aether_core::FileEquivalentOp::Copy {
                            sources: eq_sources,
                            dest_dir: dir.clone(),
                        },
                    );
                    record_terminal_command(&task_ctx, "duplicate", eq).await;
                }
                super::files_p2_handlers::record_undo_action(
                    &task_ctx,
                    aether_core::FileUndoAction::DuplicateCopy {
                        created_paths: rep.created_paths.iter().map(PathBuf::from).collect(),
                    },
                )
                .await;
            }
            emit_report(&task_ctx, rep).await;
            if let Some(dir) = refresh_dir {
                refresh_current_dir(&task_ctx, dir).await;
            }
        }
    });
    None
}

pub(super) async fn handle_files_delete_permanent(
    ctx: &ServerContext,
    paths: Vec<String>,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let home = home_dir_from_env();
        let refresh_dir = paths
            .first()
            .and_then(|raw| validate_fs_path(raw).ok())
            .and_then(|p| p.parent().map(PathBuf::from));
        let report = tokio::task::spawn_blocking(move || {
            let mounts = read_system_mounts();
            let mut deleted = Vec::new();
            let mut skipped_paths = Vec::new();
            let mut first_error: Option<String> = None;
            for raw in paths {
                let candidate = PathBuf::from(&raw);
                match delete_permanent_path(&candidate, home.as_deref(), &mounts) {
                    Ok(()) => deleted.push(raw),
                    Err(err) => {
                        if first_error.is_none() {
                            first_error = Some(err.to_string());
                        }
                        skipped_paths.push(raw);
                    }
                }
            }
            FileActionReport {
                action: FileActionKind::DeletePermanent,
                ok: first_error.is_none() && !deleted.is_empty(),
                created_paths: Vec::new(),
                moved_paths: deleted,
                skipped_paths,
                error: first_error,
            }
        })
        .await;
        if let Ok(rep) = report {
            let had_deletes = !rep.moved_paths.is_empty();
            if had_deletes {
                let eq = aether_core::format_equivalent_command(
                    &aether_core::FileEquivalentOp::DeletePermanent {
                        paths: rep.moved_paths.iter().map(PathBuf::from).collect(),
                    },
                );
                record_terminal_command(&task_ctx, "rm", eq).await;
            }
            emit_report(&task_ctx, rep).await;
            if had_deletes
                && let Some(dir) = refresh_dir
                && dir.is_dir()
            {
                refresh_current_dir(&task_ctx, dir).await;
            }
        }
    });
    None
}

pub(super) async fn handle_files_copy_path_to_clipboard(
    ctx: &ServerContext,
    path: String,
    as_uri: bool,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let res = match validate_fs_path(&path) {
            Ok(p) => {
                let text = if as_uri {
                    format_file_uri(&p)
                } else {
                    p.display().to_string()
                };
                write_clipboard_text(&text).await
            }
            Err(err) => Err(err),
        };
        let error = res.err().map(|e| e.to_string());
        emit_report(
            &task_ctx,
            FileActionReport {
                action: FileActionKind::CopyPath,
                ok: error.is_none(),
                created_paths: Vec::new(),
                moved_paths: Vec::new(),
                skipped_paths: Vec::new(),
                error,
            },
        )
        .await;
    });
    None
}

pub(super) async fn handle_files_open_with_list(
    ctx: &ServerContext,
    path: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let Ok(validated) = validate_fs_path(&path) else {
            emit_report(
                &task_ctx,
                FileActionReport {
                    action: FileActionKind::OpenWith,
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
        let (mime_type, apps) = query_open_with_apps(&validated).await;
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesOpenWithAppsReady {
                path: validated.display().to_string(),
                mime_type,
                apps,
            });
    });
    None
}

pub(super) async fn handle_files_open_with_app(
    ctx: &ServerContext,
    path: String,
    desktop_id: String,
) -> Option<IpcEvent> {
    let res = validate_fs_path(&path).and_then(|p| launch_with_desktop_id(&p, &desktop_id));
    let error = res.err().map(|e| e.to_string());
    emit_report(
        ctx,
        FileActionReport {
            action: FileActionKind::OpenWith,
            ok: error.is_none(),
            created_paths: Vec::new(),
            moved_paths: Vec::new(),
            skipped_paths: Vec::new(),
            error,
        },
    )
    .await;
    None
}
