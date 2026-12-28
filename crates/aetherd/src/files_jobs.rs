use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

use aether_core::{FileUndoAction, FilesError, next_collision_safe_path, validate_fs_path};
use aether_protocol::{
    FileConflictPrompt, FileConflictResolution, FileJobKind, FileJobSnapshot, FileJobState,
};
use tokio::sync::{oneshot, watch};

pub const MAX_RETAINED_FILE_JOBS: usize = 12;
const COPY_CHUNK_BYTES: usize = 64 * 1024;
const PROGRESS_THROTTLE: Duration = Duration::from_millis(100);

struct JobControl {
    pause_tx: watch::Sender<bool>,
    cancel_flag: Arc<AtomicBool>,
    conflict_tx: Option<oneshot::Sender<(FileConflictResolution, bool)>>,
}

#[derive(Default)]
struct JobStore {
    next_id: u64,
    snapshots: Vec<FileJobSnapshot>,
    controls: HashMap<u64, JobControl>,
}

#[derive(Clone, Default)]
pub struct FileJobManager {
    inner: Arc<Mutex<JobStore>>,
}

pub struct RegisteredJob {
    pub id: u64,
    pub pause_rx: watch::Receiver<bool>,
    pub cancel_flag: Arc<AtomicBool>,
}

pub struct TransferWorkItem {
    pub src: PathBuf,
    pub dest_dir: PathBuf,
    pub cut: bool,
}

#[derive(Debug, Default)]
pub struct TransferRunOutcome {
    pub outputs: Vec<String>,
    pub moves: Vec<(PathBuf, PathBuf)>,
    pub cancelled: bool,
    pub error: Option<String>,
}

impl FileJobManager {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_job(
        &self,
        kind: FileJobKind,
        label: String,
        items_total: u32,
        bytes_total: u64,
    ) -> RegisteredJob {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.next_id = guard.next_id.saturating_add(1);
        let id = guard.next_id;
        let (pause_tx, pause_rx) = watch::channel(false);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        guard.snapshots.push(FileJobSnapshot {
            id,
            kind,
            state: FileJobState::Queued,
            label,
            bytes_done: 0,
            bytes_total,
            items_done: 0,
            items_total,
            speed_bytes_per_sec: 0,
            conflict: None,
            error: None,
            output_paths: Vec::new(),
        });
        while guard.snapshots.len() > MAX_RETAINED_FILE_JOBS {
            if let Some(pos) = guard.snapshots.iter().position(|j| {
                matches!(
                    j.state,
                    FileJobState::Completed | FileJobState::Cancelled | FileJobState::Failed
                )
            }) {
                let _ = guard.snapshots.remove(pos);
            } else {
                break;
            }
        }
        guard.controls.insert(
            id,
            JobControl {
                pause_tx,
                cancel_flag: Arc::clone(&cancel_flag),
                conflict_tx: None,
            },
        );
        RegisteredJob {
            id,
            pause_rx,
            cancel_flag,
        }
    }

    #[must_use]
    pub fn snapshots(&self) -> Vec<FileJobSnapshot> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshots
            .clone()
    }

    pub fn update_snapshot(&self, id: u64, mutator: impl FnOnce(&mut FileJobSnapshot)) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entry) = guard.snapshots.iter_mut().find(|j| j.id == id) {
            mutator(entry);
        }
    }

    pub fn finish_job(
        &self,
        id: u64,
        state: FileJobState,
        error: Option<String>,
        outputs: Vec<String>,
    ) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = guard.controls.remove(&id);
        if let Some(entry) = guard.snapshots.iter_mut().find(|j| j.id == id) {
            entry.state = state;
            entry.conflict = None;
            entry.speed_bytes_per_sec = 0;
            entry.error = error;
            entry.output_paths = outputs;
        }
    }

    pub fn set_paused(&self, id: u64, paused: bool) -> bool {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(ctrl) = guard.controls.get(&id) else {
            return false;
        };
        let _ = ctrl.pause_tx.send(paused);
        if let Some(entry) = guard.snapshots.iter_mut().find(|j| j.id == id)
            && matches!(entry.state, FileJobState::Running | FileJobState::Paused)
        {
            entry.state = if paused {
                FileJobState::Paused
            } else {
                FileJobState::Running
            };
            entry.speed_bytes_per_sec = 0;
        }
        true
    }

    pub fn cancel_job(&self, id: u64) -> bool {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(ctrl) = guard.controls.get_mut(&id) else {
            return false;
        };
        ctrl.cancel_flag.store(true, Ordering::SeqCst);
        let _ = ctrl.pause_tx.send(false);
        if let Some(tx) = ctrl.conflict_tx.take() {
            let _ = tx.send((FileConflictResolution::Skip, false));
        }
        true
    }

    pub fn install_conflict_waiter(
        &self,
        id: u64,
        prompt: FileConflictPrompt,
    ) -> Option<oneshot::Receiver<(FileConflictResolution, bool)>> {
        let (tx, rx) = oneshot::channel();
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let ctrl = guard.controls.get_mut(&id)?;
        ctrl.conflict_tx = Some(tx);
        if let Some(entry) = guard.snapshots.iter_mut().find(|j| j.id == id) {
            entry.state = FileJobState::Conflict;
            entry.conflict = Some(prompt);
            entry.speed_bytes_per_sec = 0;
        }
        Some(rx)
    }

    pub fn resolve_conflict(
        &self,
        id: u64,
        resolution: FileConflictResolution,
        apply_to_all: bool,
    ) -> bool {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(ctrl) = guard.controls.get_mut(&id) else {
            return false;
        };
        let Some(tx) = ctrl.conflict_tx.take() else {
            return false;
        };
        if let Some(entry) = guard.snapshots.iter_mut().find(|j| j.id == id) {
            entry.state = FileJobState::Running;
            entry.conflict = None;
        }
        tx.send((resolution, apply_to_all)).is_ok()
    }

    pub fn dismiss(&self, id: Option<u64>) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.snapshots.retain(|job| {
            let terminal = matches!(
                job.state,
                FileJobState::Completed | FileJobState::Cancelled | FileJobState::Failed
            );
            if !terminal {
                return true;
            }
            match id {
                Some(target) => job.id != target,
                None => false,
            }
        });
    }

    pub fn cancel_all(&self) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for ctrl in guard.controls.values_mut() {
            ctrl.cancel_flag.store(true, Ordering::SeqCst);
            let _ = ctrl.pause_tx.send(false);
            if let Some(tx) = ctrl.conflict_tx.take() {
                let _ = tx.send((FileConflictResolution::Skip, false));
            }
        }
    }
}

fn meta_mtime_unix(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|ts| ts.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

#[must_use]
pub fn estimate_total_bytes(sources: &[PathBuf]) -> u64 {
    let mut total: u64 = 0;
    for src in sources {
        total = total.saturating_add(estimate_path_bytes(src, 0));
    }
    total
}

fn estimate_path_bytes(path: &Path, depth: u32) -> u64 {
    if depth > 16 {
        return 0;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_dir() && !meta.file_type().is_symlink() {
        let Ok(iter) = fs::read_dir(path) else {
            return 0;
        };
        let mut sum: u64 = 0;
        for entry in iter.flatten() {
            sum = sum.saturating_add(estimate_path_bytes(&entry.path(), depth + 1));
        }
        sum
    } else {
        meta.len()
    }
}

pub fn build_transfer_items(
    raw_sources: &[String],
    raw_dest: &str,
    cut: bool,
) -> Result<Vec<TransferWorkItem>, FilesError> {
    let dest = validate_fs_path(raw_dest)?;
    if !dest.is_dir() {
        return Err(FilesError::NotFound(dest.display().to_string()));
    }
    let mut items = Vec::new();
    for raw in raw_sources {
        let src = validate_fs_path(raw)?;
        if fs::symlink_metadata(&src).is_ok() {
            items.push(TransferWorkItem {
                src,
                dest_dir: dest.clone(),
                cut,
            });
        }
    }
    if items.is_empty() {
        return Err(FilesError::NotFound("no valid source paths".to_owned()));
    }
    Ok(items)
}

fn wait_if_paused(pause_rx: &watch::Receiver<bool>, cancel_flag: &AtomicBool) {
    while *pause_rx.borrow() && !cancel_flag.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(40));
    }
}

struct CopyProgressCtx<'a> {
    job_id: u64,
    manager: &'a FileJobManager,
    pause_rx: &'a watch::Receiver<bool>,
    cancel_flag: &'a AtomicBool,
    bytes_done: &'a mut u64,
    started: Instant,
    last_emit: &'a mut Instant,
    on_progress: &'a dyn Fn(),
}

fn copy_file_chunked(
    src: &Path,
    dst: &Path,
    ctx: &mut CopyProgressCtx<'_>,
) -> Result<bool, FilesError> {
    let parent = dst
        .parent()
        .ok_or_else(|| FilesError::InvalidPath(dst.display().to_string()))?;
    let temp_name = format!(".aether-part-{}-{}", std::process::id(), ctx.job_id);
    let temp_path = parent.join(temp_name);
    let mut reader = File::open(src).map_err(|source| FilesError::Io {
        path: src.display().to_string(),
        source,
    })?;
    let mut writer = File::create(&temp_path).map_err(|source| FilesError::Io {
        path: temp_path.display().to_string(),
        source,
    })?;
    let mut buf = vec![0u8; COPY_CHUNK_BYTES];
    loop {
        if ctx.cancel_flag.load(Ordering::SeqCst) {
            drop(writer);
            let _ = fs::remove_file(&temp_path);
            return Ok(true);
        }
        wait_if_paused(ctx.pause_rx, ctx.cancel_flag);
        if ctx.cancel_flag.load(Ordering::SeqCst) {
            drop(writer);
            let _ = fs::remove_file(&temp_path);
            return Ok(true);
        }
        let read_n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(source) => {
                drop(writer);
                let _ = fs::remove_file(&temp_path);
                return Err(FilesError::Io {
                    path: src.display().to_string(),
                    source,
                });
            }
        };
        if read_n == 0 {
            break;
        }
        if let Err(source) = writer.write_all(&buf[..read_n]) {
            drop(writer);
            let _ = fs::remove_file(&temp_path);
            return Err(FilesError::Io {
                path: temp_path.display().to_string(),
                source,
            });
        }
        *ctx.bytes_done = ctx
            .bytes_done
            .saturating_add(u64::try_from(read_n).unwrap_or(0));
        if ctx.last_emit.elapsed() >= PROGRESS_THROTTLE {
            let elapsed_ms = ctx.started.elapsed().as_millis().max(50);
            let speed =
                u64::try_from(u128::from(*ctx.bytes_done).saturating_mul(1000) / elapsed_ms)
                    .unwrap_or(u64::MAX);
            let done_val = *ctx.bytes_done;
            ctx.manager.update_snapshot(ctx.job_id, |snap| {
                snap.bytes_done = done_val;
                snap.speed_bytes_per_sec = speed;
            });
            *ctx.last_emit = Instant::now();
            (ctx.on_progress)();
        }
    }
    let _ = writer.sync_all();
    drop(writer);
    if let Err(source) = fs::rename(&temp_path, dst) {
        let _ = fs::remove_file(&temp_path);
        return Err(FilesError::Io {
            path: dst.display().to_string(),
            source,
        });
    }
    Ok(false)
}

fn copy_dir_chunked(
    src: &Path,
    dst: &Path,
    ctx: &mut CopyProgressCtx<'_>,
) -> Result<bool, FilesError> {
    fs::create_dir_all(dst).map_err(|source| FilesError::Io {
        path: dst.display().to_string(),
        source,
    })?;
    let iter = fs::read_dir(src).map_err(|source| FilesError::Io {
        path: src.display().to_string(),
        source,
    })?;
    for entry in iter.flatten() {
        if ctx.cancel_flag.load(Ordering::SeqCst) {
            return Ok(true);
        }
        let child_src = entry.path();
        let child_dst = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&child_src).map_err(|source| FilesError::Io {
            path: child_src.display().to_string(),
            source,
        })?;
        let cancelled = if meta.file_type().is_symlink() {
            let link_target = fs::read_link(&child_src).map_err(|source| FilesError::Io {
                path: child_src.display().to_string(),
                source,
            })?;
            if let Err(source) = std::os::unix::fs::symlink(&link_target, &child_dst)
                && !aether_core::is_symlink_unsupported_err(&source)
            {
                return Err(FilesError::Io {
                    path: child_dst.display().to_string(),
                    source,
                });
            }
            false
        } else if meta.is_dir() {
            copy_dir_chunked(&child_src, &child_dst, ctx)?
        } else {
            copy_file_chunked(&child_src, &child_dst, ctx)?
        };
        if cancelled {
            return Ok(true);
        }
    }
    Ok(false)
}

fn remove_src_entry(src: &Path, is_dir: bool) -> Result<(), FilesError> {
    if is_dir {
        fs::remove_dir_all(src).map_err(|source| FilesError::Io {
            path: src.display().to_string(),
            source,
        })
    } else {
        fs::remove_file(src).map_err(|source| FilesError::Io {
            path: src.display().to_string(),
            source,
        })
    }
}

enum ConflictDecision {
    Proceed(PathBuf),
    Skip,
    Cancelled,
    Failed(String),
}

struct ConflictCtx<'a> {
    reg: &'a RegisteredJob,
    manager: &'a FileJobManager,
    remembered: &'a mut Option<FileConflictResolution>,
    on_progress: &'a (dyn Fn() + Sync + Send),
}

struct TransferLoopCtx<'a> {
    reg: &'a RegisteredJob,
    manager: &'a FileJobManager,
    remembered: &'a mut Option<FileConflictResolution>,
    bytes_done: &'a mut u64,
    started: Instant,
    last_emit: &'a mut Instant,
    on_progress: &'a (dyn Fn() + Sync + Send),
}

enum ItemStep {
    Done,
    Skip,
    Stop,
}

fn resolve_conflict_target(
    item: &TransferWorkItem,
    src_meta: &fs::Metadata,
    name: &str,
    is_dir: bool,
    ctx: &mut ConflictCtx<'_>,
) -> ConflictDecision {
    let target = item.dest_dir.join(name);
    if fs::symlink_metadata(&target).is_err() {
        return ConflictDecision::Proceed(target);
    }
    let resolution = if let Some(saved) = *ctx.remembered {
        saved
    } else {
        let dst_meta = fs::symlink_metadata(&target).ok();
        let prompt = FileConflictPrompt {
            source_path: item.src.display().to_string(),
            dest_path: target.display().to_string(),
            name: name.to_owned(),
            source_size: src_meta.len(),
            dest_size: dst_meta.as_ref().map_or(0, fs::Metadata::len),
            source_modified_unix: meta_mtime_unix(src_meta),
            dest_modified_unix: dst_meta.as_ref().map_or(0, meta_mtime_unix),
        };
        let Some(rx) = ctx.manager.install_conflict_waiter(ctx.reg.id, prompt) else {
            return ConflictDecision::Cancelled;
        };
        (ctx.on_progress)();
        match rx.blocking_recv() {
            Ok((res, apply_all)) => {
                if apply_all {
                    *ctx.remembered = Some(res);
                }
                res
            }
            Err(_) => return ConflictDecision::Cancelled,
        }
    };
    if ctx.reg.cancel_flag.load(Ordering::SeqCst) {
        return ConflictDecision::Cancelled;
    }
    match resolution {
        FileConflictResolution::Skip => ConflictDecision::Skip,
        FileConflictResolution::KeepBoth => {
            ConflictDecision::Proceed(next_collision_safe_path(&item.dest_dir, name, is_dir, true))
        }
        FileConflictResolution::Replace => {
            if target == item.src {
                return ConflictDecision::Skip;
            }
            if let Ok(existing) = fs::symlink_metadata(&target) {
                let existing_dir = existing.is_dir() && !existing.file_type().is_symlink();
                if let Err(err) = remove_src_entry(&target, existing_dir) {
                    return ConflictDecision::Failed(err.to_string());
                }
            }
            ConflictDecision::Proceed(target)
        }
    }
}

fn transfer_single_item(
    item: &TransferWorkItem,
    ctx: &mut TransferLoopCtx<'_>,
    outcome: &mut TransferRunOutcome,
) -> ItemStep {
    let Ok(src_meta) = fs::symlink_metadata(&item.src) else {
        return ItemStep::Skip;
    };
    let Some(name) = item.src.file_name().and_then(|n| n.to_str()) else {
        return ItemStep::Skip;
    };
    let is_dir = src_meta.is_dir() && !src_meta.file_type().is_symlink();
    let initial_target = item.dest_dir.join(name);

    if is_dir && (initial_target == item.src || initial_target.starts_with(&item.src)) {
        outcome.error = Some(format!(
            "cannot transfer directory into itself: {}",
            item.src.display()
        ));
        return ItemStep::Stop;
    }

    let mut conflict_ctx = ConflictCtx {
        reg: ctx.reg,
        manager: ctx.manager,
        remembered: ctx.remembered,
        on_progress: ctx.on_progress,
    };
    let target = match resolve_conflict_target(item, &src_meta, name, is_dir, &mut conflict_ctx) {
        ConflictDecision::Proceed(path) => path,
        ConflictDecision::Skip => return ItemStep::Skip,
        ConflictDecision::Cancelled => {
            outcome.cancelled = true;
            return ItemStep::Stop;
        }
        ConflictDecision::Failed(err) => {
            outcome.error = Some(err);
            return ItemStep::Stop;
        }
    };

    if item.cut && fs::rename(&item.src, &target).is_ok() {
        outcome.outputs.push(target.display().to_string());
        outcome.moves.push((item.src.clone(), target));
        return ItemStep::Done;
    }

    let mut copy_ctx = CopyProgressCtx {
        job_id: ctx.reg.id,
        manager: ctx.manager,
        pause_rx: &ctx.reg.pause_rx,
        cancel_flag: &ctx.reg.cancel_flag,
        bytes_done: ctx.bytes_done,
        started: ctx.started,
        last_emit: ctx.last_emit,
        on_progress: ctx.on_progress,
    };
    let res = if is_dir {
        copy_dir_chunked(&item.src, &target, &mut copy_ctx)
    } else {
        copy_file_chunked(&item.src, &target, &mut copy_ctx)
    };
    match res {
        Ok(true) => {
            if is_dir {
                let _ = fs::remove_dir_all(&target);
            }
            outcome.cancelled = true;
            ItemStep::Stop
        }
        Ok(false) => {
            if item.cut
                && let Err(err) = remove_src_entry(&item.src, is_dir)
            {
                outcome.error = Some(err.to_string());
                return ItemStep::Stop;
            }
            outcome.outputs.push(target.display().to_string());
            if item.cut {
                outcome.moves.push((item.src.clone(), target));
            }
            ItemStep::Done
        }
        Err(err) => {
            outcome.error = Some(err.to_string());
            ItemStep::Stop
        }
    }
}

pub fn run_transfer_blocking(
    reg: &RegisteredJob,
    manager: &FileJobManager,
    items: Vec<TransferWorkItem>,
    on_progress: &(dyn Fn() + Sync + Send),
) -> TransferRunOutcome {
    let mut outcome = TransferRunOutcome::default();
    let mut bytes_done: u64 = 0;
    let started = Instant::now();
    let mut last_emit = Instant::now();
    let mut remembered_resolution: Option<FileConflictResolution> = None;

    manager.update_snapshot(reg.id, |snap| {
        snap.state = FileJobState::Running;
    });
    on_progress();

    let mut loop_ctx = TransferLoopCtx {
        reg,
        manager,
        remembered: &mut remembered_resolution,
        bytes_done: &mut bytes_done,
        started,
        last_emit: &mut last_emit,
        on_progress,
    };

    for (idx, item) in items.iter().enumerate() {
        if loop_ctx.reg.cancel_flag.load(Ordering::SeqCst) {
            outcome.cancelled = true;
            break;
        }
        wait_if_paused(&loop_ctx.reg.pause_rx, &loop_ctx.reg.cancel_flag);
        if loop_ctx.reg.cancel_flag.load(Ordering::SeqCst) {
            outcome.cancelled = true;
            break;
        }
        match transfer_single_item(item, &mut loop_ctx, &mut outcome) {
            ItemStep::Done => {
                let done_items = u32::try_from(idx + 1).unwrap_or(u32::MAX);
                let done_bytes = *loop_ctx.bytes_done;
                loop_ctx.manager.update_snapshot(loop_ctx.reg.id, |snap| {
                    snap.items_done = done_items;
                    snap.bytes_done = done_bytes;
                });
                (loop_ctx.on_progress)();
            }
            ItemStep::Skip => {}
            ItemStep::Stop => break,
        }
    }

    outcome
}

#[must_use]
pub fn undo_action_for_transfer(cut: bool, outcome: &TransferRunOutcome) -> Option<FileUndoAction> {
    if outcome.cancelled || outcome.error.is_some() {
        return None;
    }
    if cut && !outcome.moves.is_empty() {
        Some(FileUndoAction::Move {
            moves: outcome.moves.clone(),
        })
    } else if !cut && !outcome.outputs.is_empty() {
        Some(FileUndoAction::DuplicateCopy {
            created_paths: outcome.outputs.iter().map(PathBuf::from).collect(),
        })
    } else {
        None
    }
}
