use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use aether_core::{
    FilesError, current_unix_secs, find_duplicates_blake3, simulate_transfer_plan, validate_fs_path,
};
use aether_protocol::{IpcEvent, IpcEventPayload};

use crate::files_phase4::{compute_file_hashes, dest_free_bytes, read_git_status_for_dir};

use super::ServerContext;

pub(super) fn cancel_active_duplicates(ctx: &ServerContext) {
    if let Some((_, flag)) = ctx
        .files_dup_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        flag.store(true, Ordering::SeqCst);
    }
}

pub(super) async fn record_terminal_command(ctx: &ServerContext, label: &str, command: String) {
    let entries = {
        let mut guard = ctx
            .files_terminal_history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.record(label, command, current_unix_secs());
        guard.snapshot()
    };
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::FilesTerminalHistoryUpdated { entries });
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

pub(super) async fn handle_files_simulate_transfer(
    ctx: &ServerContext,
    paths: Vec<String>,
    dest_dir: String,
    is_move: bool,
) -> Option<IpcEvent> {
    let dest = match validate_fs_path(&dest_dir) {
        Ok(p) => p,
        Err(err) => {
            emit_action_result(ctx, Err(err)).await;
            return None;
        }
    };
    let mut validated_sources = Vec::new();
    for raw in paths {
        match validate_fs_path(&raw) {
            Ok(p) => validated_sources.push(p),
            Err(err) => {
                emit_action_result(ctx, Err(err)).await;
                return None;
            }
        }
    }
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let free_bytes = dest_free_bytes(&dest).await;
        let simulation = tokio::task::spawn_blocking(move || {
            simulate_transfer_plan(&validated_sources, &dest, is_move, free_bytes)
        })
        .await
        .unwrap_or_default();
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesTransferSimulationReady { simulation });
    });
    None
}

pub(super) async fn handle_files_get_git_status(
    ctx: &ServerContext,
    dir: String,
) -> Option<IpcEvent> {
    let target = match validate_fs_path(&dir) {
        Ok(p) if p.is_dir() => p,
        _ => return None,
    };
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let status = read_git_status_for_dir(&target).await;
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesGitStatusReady { status });
    });
    None
}

pub(super) async fn handle_files_compute_hash(
    ctx: &ServerContext,
    path: String,
) -> Option<IpcEvent> {
    let validated = match validate_fs_path(&path) {
        Ok(p) => p,
        Err(err) => {
            emit_action_result(ctx, Err(err)).await;
            return None;
        }
    };
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let hash = compute_file_hashes(validated).await;
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesHashReady { hash });
    });
    None
}

pub(super) async fn handle_files_find_duplicates_start(
    ctx: &ServerContext,
    request_id: u64,
    root_dir: String,
    include_hidden: bool,
    min_bytes: Option<u64>,
) -> Option<IpcEvent> {
    cancel_active_duplicates(ctx);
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
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut slot = ctx
            .files_dup_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some((request_id, Arc::clone(&cancel_flag)));
    }
    let task_ctx = ctx.clone();
    let min_eff = min_bytes.unwrap_or(1);
    tokio::spawn(async move {
        let c = Arc::clone(&cancel_flag);
        let duplicates = tokio::task::spawn_blocking(move || {
            find_duplicates_blake3(request_id, &root, include_hidden, min_eff, &c)
        })
        .await
        .unwrap_or_default();
        {
            let mut slot = task_ctx
                .files_dup_cancel
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if slot.as_ref().is_some_and(|(id, _)| *id == request_id) {
                *slot = None;
            }
        }
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::FilesDuplicatesFound { duplicates });
    });
    None
}

pub(super) async fn handle_files_find_duplicates_cancel(
    ctx: &ServerContext,
    request_id: u64,
) -> Option<IpcEvent> {
    let mut slot = ctx
        .files_dup_cancel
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

pub(super) async fn handle_files_get_terminal_history(ctx: &ServerContext) -> Option<IpcEvent> {
    let entries = ctx
        .files_terminal_history
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .snapshot();
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::FilesTerminalHistoryUpdated { entries });
    None
}
