use std::path::PathBuf;
use std::time::Duration;

use aether_core::{
    audit_studio_draft_quota, auto_fix_studio_apca, create_state_snapshot,
    export_studio_draft_package, load_studio_motion_config, save_studio_draft_theme,
    save_studio_motion_config_atomic, studio_extract_candidates_from_path,
    studio_motion_from_payload, studio_motion_state_path, studio_motion_to_payload,
};
use aether_protocol::{
    IpcEvent, IpcEventPayload, STUDIO_LIVE_PREVIEW_DEFAULT_SECS, STUDIO_LIVE_PREVIEW_MAX_SECS,
    StudioActionReportPayload, StudioLivePreviewStatePayload, StudioMotionPayload,
    StudioThemeDraft, ThemeId, ThemeMode,
};
use tokio::sync::watch;

use super::ServerContext;

#[derive(Debug)]
pub(super) struct StudioLivePreviewGuard {
    pub(super) previous_theme: ThemeId,
    pub(super) preview_theme: ThemeId,
    pub(super) cancel_tx: watch::Sender<bool>,
}

fn studio_generated_root(config_home: &std::path::Path) -> PathBuf {
    config_home.join("aether").join("themes").join("generated")
}

fn studio_default_export_dir(config_home: &std::path::Path) -> PathBuf {
    config_home.join("aether").join("exports")
}

fn clamp_preview_duration(requested: Option<u8>) -> u8 {
    requested
        .unwrap_or(STUDIO_LIVE_PREVIEW_DEFAULT_SECS)
        .clamp(1, STUDIO_LIVE_PREVIEW_MAX_SECS)
}

fn take_live_preview_guard(ctx: &ServerContext) -> Option<StudioLivePreviewGuard> {
    ctx.studio_live_preview
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

fn failed_action_report(theme_id: &str, err: impl ToString) -> StudioActionReportPayload {
    StudioActionReportPayload {
        ok: false,
        theme_id: theme_id.to_owned(),
        output_path: None,
        sha256_path: None,
        sha256_hex: None,
        file_count: 0,
        unpacked_bytes: 0,
        error: Some(err.to_string()),
    }
}

pub(super) async fn handle_get_studio_motion(ctx: &ServerContext) -> Option<IpcEvent> {
    let (rev, xdg) = {
        let guard = ctx.state.lock().await;
        (guard.state_revision(), guard.xdg_paths())
    };
    let path = studio_motion_state_path(&xdg);
    match load_studio_motion_config(&path) {
        Ok(cfg) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::StudioMotionChanged {
                motion: studio_motion_to_payload(&cfg),
            },
        )),
        Err(err) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_motion_load_failed".to_owned(),
                message: err.to_string(),
            },
        )),
    }
}

pub(super) async fn handle_apply_studio_motion(
    ctx: &ServerContext,
    payload: StudioMotionPayload,
) -> Option<IpcEvent> {
    let (rev, xdg) = {
        let guard = ctx.state.lock().await;
        (guard.state_revision(), guard.xdg_paths())
    };
    let config = match studio_motion_from_payload(&payload) {
        Ok(cfg) => cfg,
        Err(err) => {
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::Error {
                    code: "studio_motion_invalid".to_owned(),
                    message: err.to_string(),
                },
            ));
        }
    };
    let path = studio_motion_state_path(&xdg);
    if path.exists()
        && let Err(err) = load_studio_motion_config(&path)
    {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_motion_corrupt_refused".to_owned(),
                message: err.to_string(),
            },
        ));
    }
    if let Err(err) = save_studio_motion_config_atomic(&path, &config) {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_motion_save_failed".to_owned(),
                message: err.to_string(),
            },
        ));
    }
    let normalized = studio_motion_to_payload(&config);
    let event = IpcEvent::new(
        rev,
        IpcEventPayload::StudioMotionChanged { motion: normalized },
    );
    ctx.state.lock().await.broadcast(&event);
    Some(event)
}

pub(super) async fn handle_studio_extract_from_wallpaper(
    ctx: &ServerContext,
    image_path: String,
    mode: Option<ThemeMode>,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let trimmed = image_path.trim().to_owned();
    if trimmed.is_empty() {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_wallpaper_missing".to_owned(),
                message: "wallpaper path is empty".to_owned(),
            },
        ));
    }
    let path = PathBuf::from(trimmed);
    let extracted =
        tokio::task::spawn_blocking(move || studio_extract_candidates_from_path(&path, mode)).await;
    match extracted {
        Ok(Ok((resolved_mode, candidates))) => {
            let event = IpcEvent::new(
                rev,
                IpcEventPayload::StudioPaletteExtracted {
                    mode: resolved_mode,
                    candidates,
                },
            );
            ctx.state.lock().await.broadcast(&event);
            Some(event)
        }
        Ok(Err(err)) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_extract_failed".to_owned(),
                message: err.to_string(),
            },
        )),
        Err(err) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_extract_join_failed".to_owned(),
                message: err.to_string(),
            },
        )),
    }
}

pub(super) async fn handle_studio_auto_fix_apca(
    ctx: &ServerContext,
    foreground_hex: String,
    surface_hex: String,
    mode: ThemeMode,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    match auto_fix_studio_apca(&foreground_hex, &surface_hex, mode) {
        Ok(status) => {
            let event = IpcEvent::new(rev, IpcEventPayload::StudioApcaEvaluated { status });
            ctx.state.lock().await.broadcast(&event);
            Some(event)
        }
        Err(err) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_apca_invalid".to_owned(),
                message: err.to_string(),
            },
        )),
    }
}

pub(super) async fn handle_studio_audit_quota(
    ctx: &ServerContext,
    draft: StudioThemeDraft,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let report = tokio::task::spawn_blocking(move || audit_studio_draft_quota(&draft)).await;
    match report {
        Ok(payload) => {
            let event = IpcEvent::new(rev, IpcEventPayload::StudioQuotaAudited { report: payload });
            ctx.state.lock().await.broadcast(&event);
            Some(event)
        }
        Err(err) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::Error {
                code: "studio_quota_failed".to_owned(),
                message: err.to_string(),
            },
        )),
    }
}

async fn execute_studio_preview_revert(ctx: &ServerContext, keep_preview: bool) -> IpcEvent {
    let active_guard = take_live_preview_guard(ctx);
    let Some(preview_guard) = active_guard else {
        let rev = ctx.state.lock().await.state_revision();
        return IpcEvent::new(
            rev,
            IpcEventPayload::StudioLivePreviewUpdated {
                state: StudioLivePreviewStatePayload {
                    active: false,
                    preview_theme_id: None,
                    previous_theme_id: None,
                    remaining_secs: 0,
                    reverted: false,
                },
            },
        );
    };

    let _ = preview_guard.cancel_tx.send(true);
    let mut state = ctx.state.lock().await;
    if !keep_preview {
        let _ = state.apply_theme(preview_guard.previous_theme.clone());
    }
    let rev = state.state_revision();
    let event = IpcEvent::new(
        rev,
        IpcEventPayload::StudioLivePreviewUpdated {
            state: StudioLivePreviewStatePayload {
                active: false,
                preview_theme_id: Some(preview_guard.preview_theme.as_str().to_owned()),
                previous_theme_id: Some(preview_guard.previous_theme.as_str().to_owned()),
                remaining_secs: 0,
                reverted: !keep_preview,
            },
        },
    );
    state.broadcast(&event);
    event
}

fn spawn_live_preview_rollback_timer(
    ctx: ServerContext,
    duration_secs: u8,
    mut cancel_rx: watch::Receiver<bool>,
) {
    tokio::spawn(async move {
        let sleep = tokio::time::sleep(Duration::from_secs(u64::from(duration_secs)));
        tokio::select! {
            () = sleep => {
                let _ = execute_studio_preview_revert(&ctx, false).await;
            }
            _ = cancel_rx.changed() => {}
        }
    });
}

pub(super) async fn handle_studio_live_preview_start(
    ctx: &ServerContext,
    draft: StudioThemeDraft,
    duration_secs: Option<u8>,
) -> Option<IpcEvent> {
    let duration = clamp_preview_duration(duration_secs);
    let (config_home, xdg, current_theme, rev) = {
        let guard = ctx.state.lock().await;
        (
            guard.config_home_dir().to_path_buf(),
            guard.xdg_paths(),
            guard.active_theme_id(),
            guard.state_revision(),
        )
    };
    let generated_root = studio_generated_root(&config_home);
    let saved =
        tokio::task::spawn_blocking(move || save_studio_draft_theme(&draft, &generated_root)).await;
    let saved_report = match saved {
        Ok(Ok(report)) => report,
        Ok(Err(err)) => {
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::Error {
                    code: "studio_preview_stage_failed".to_owned(),
                    message: err.to_string(),
                },
            ));
        }
        Err(err) => {
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::Error {
                    code: "studio_preview_join_failed".to_owned(),
                    message: err.to_string(),
                },
            ));
        }
    };

    let preview_theme = match ThemeId::new(saved_report.theme_id.as_str()) {
        Ok(id) => id,
        Err(err) => {
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::Error {
                    code: "studio_preview_invalid_id".to_owned(),
                    message: err.to_string(),
                },
            ));
        }
    };

    let previous_theme = if let Some(existing) = take_live_preview_guard(ctx) {
        let _ = existing.cancel_tx.send(true);
        existing.previous_theme
    } else {
        let _ = create_state_snapshot(&xdg, "studio-live-preview");
        current_theme
    };

    let (cancel_tx, cancel_rx) = watch::channel(false);
    *ctx.studio_live_preview
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(StudioLivePreviewGuard {
        previous_theme: previous_theme.clone(),
        preview_theme: preview_theme.clone(),
        cancel_tx,
    });

    let event = {
        let mut guard = ctx.state.lock().await;
        if let Err(err) = guard.apply_theme(preview_theme.clone()) {
            drop(guard);
            let _ = take_live_preview_guard(ctx);
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::Error {
                    code: "studio_preview_apply_failed".to_owned(),
                    message: err.to_string(),
                },
            ));
        }
        let next_rev = guard.state_revision();
        let ev = IpcEvent::new(
            next_rev,
            IpcEventPayload::StudioLivePreviewUpdated {
                state: StudioLivePreviewStatePayload {
                    active: true,
                    preview_theme_id: Some(preview_theme.as_str().to_owned()),
                    previous_theme_id: Some(previous_theme.as_str().to_owned()),
                    remaining_secs: duration,
                    reverted: false,
                },
            },
        );
        guard.broadcast(&ev);
        ev
    };

    spawn_live_preview_rollback_timer(ctx.clone(), duration, cancel_rx);
    Some(event)
}

pub(super) async fn handle_studio_live_preview_revert(
    ctx: &ServerContext,
    keep_preview: bool,
) -> Option<IpcEvent> {
    Some(execute_studio_preview_revert(ctx, keep_preview).await)
}

pub(super) async fn handle_studio_save_local(
    ctx: &ServerContext,
    draft: StudioThemeDraft,
) -> Option<IpcEvent> {
    let (config_home, rev) = {
        let guard = ctx.state.lock().await;
        (
            guard.config_home_dir().to_path_buf(),
            guard.state_revision(),
        )
    };
    let theme_id_hint = draft.theme_id.clone();
    let generated_root = studio_generated_root(&config_home);
    let saved =
        tokio::task::spawn_blocking(move || save_studio_draft_theme(&draft, &generated_root)).await;
    let report = match saved {
        Ok(Ok(report)) => report,
        Ok(Err(err)) => failed_action_report(&theme_id_hint, err),
        Err(err) => failed_action_report(&theme_id_hint, err),
    };
    let event = IpcEvent::new(rev, IpcEventPayload::StudioSaved { report });
    ctx.state.lock().await.broadcast(&event);
    Some(event)
}

pub(super) async fn handle_studio_export_package(
    ctx: &ServerContext,
    draft: StudioThemeDraft,
    out_dir: Option<String>,
) -> Option<IpcEvent> {
    let (config_home, rev) = {
        let guard = ctx.state.lock().await;
        (
            guard.config_home_dir().to_path_buf(),
            guard.state_revision(),
        )
    };
    let theme_id_hint = draft.theme_id.clone();
    let generated_root = studio_generated_root(&config_home);
    let target_out = out_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| studio_default_export_dir(&config_home), PathBuf::from);
    let exported = tokio::task::spawn_blocking(move || {
        export_studio_draft_package(&draft, &generated_root, &target_out)
    })
    .await;
    let report = match exported {
        Ok(Ok(report)) => report,
        Ok(Err(err)) => failed_action_report(&theme_id_hint, err),
        Err(err) => failed_action_report(&theme_id_hint, err),
    };
    let event = IpcEvent::new(rev, IpcEventPayload::StudioExported { report });
    ctx.state.lock().await.broadcast(&event);
    Some(event)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64};

    use aether_core::XdgPaths;
    use aether_protocol::{
        PanelTransitionPreset, STUDIO_APCA_PASS_TENTHS, StudioPaletteVariant, SurfaceGrainPreset,
    };
    use tempfile::tempdir;
    use tokio::sync::{Mutex, Notify};

    use super::*;
    use crate::lockscreen::AuthBackoffGuard;
    use crate::password_runtime::ReauthTokenStore;
    use crate::settings_runtime::RuntimeControllers;
    use crate::state::DaemonState;

    const SAMPLE_PNG_8X8: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 8, 0, 0, 0, 8, 8, 2,
        0, 0, 0, 75, 109, 41, 220, 0, 0, 0, 17, 73, 68, 65, 84, 120, 156, 99, 144, 11, 106, 192,
        138, 24, 134, 150, 4, 0, 89, 161, 60, 1, 210, 198, 126, 200, 0, 0, 0, 0, 73, 69, 78, 68,
        174, 66, 96, 130,
    ];

    fn build_test_ctx(dir: &std::path::Path) -> Result<ServerContext, Box<dyn std::error::Error>> {
        let xdg = XdgPaths::from_roots(dir.join("state"), dir.join("cache"));
        let config_home = dir.join("config");
        let themes_root = config_home.join("aether").join("themes");
        fs::create_dir_all(&themes_root)?;
        let state = DaemonState::load_or_default(xdg, themes_root, config_home)?;
        Ok(ServerContext {
            state: Arc::new(Mutex::new(state)),
            controllers: Arc::new(Mutex::new(RuntimeControllers::new())),
            compositor: None,
            socket_path: dir.join("aether.sock"),
            auth_backoff: Arc::new(Mutex::new(AuthBackoffGuard::default())),
            reauth_store: Arc::new(Mutex::new(ReauthTokenStore::default())),
            lockscreen_ready: Arc::new(Notify::new()),
            preload_cancel: Arc::new(std::sync::Mutex::new(None)),
            screenshot_countdown_cancel: Arc::new(std::sync::Mutex::new(None)),
            screenshot_capture_in_flight: Default::default(),
            bt_scan_cancel: Arc::new(std::sync::Mutex::new(None)),
            bt_scanning: Arc::new(AtomicBool::new(false)),
            net_scan_cancel: Arc::new(std::sync::Mutex::new(None)),
            net_scanning: Arc::new(AtomicBool::new(false)),
            clipboard_secret_cancel: Arc::new(std::sync::Mutex::new(None)),
            clipboard_pins_path: dir.join("pins.json"),
            audio_watch_cancel: Arc::new(std::sync::Mutex::new(None)),
            audio_quick_queue: Arc::new(std::sync::Mutex::new(
                aether_core::CoalescedQuickAudioBatch::default(),
            )),
            audio_quick_running: Arc::new(AtomicBool::new(false)),
            rnnoise_cancel: Arc::new(std::sync::Mutex::new(None)),
            rnnoise_active: Arc::new(AtomicBool::new(false)),
            notification_rules_path: dir.join("rules.json"),
            notification_snooze_cancel: Arc::new(std::sync::Mutex::new(None)),
            notification_snooze_until: Arc::new(AtomicU64::new(0)),
            dev_hud_watch_cancel: Arc::new(std::sync::Mutex::new(None)),
            notes_md_watch_cancel: Arc::new(std::sync::Mutex::new(None)),
            notes_md_last_hash: Arc::new(std::sync::Mutex::new(None)),
            studio_live_preview: Arc::new(std::sync::Mutex::new(None)),
            files_watchers: Arc::new(std::sync::Mutex::new(Vec::new())),
            files_search_cancel: Arc::new(std::sync::Mutex::new(None)),
            files_dup_cancel: Arc::new(std::sync::Mutex::new(None)),
            files_terminal_history: Arc::new(std::sync::Mutex::new(
                aether_core::FileTerminalHistory::default(),
            )),
            files_last_view: Arc::new(
                std::sync::Mutex::new(aether_core::ListDirOptions::default()),
            ),
            files_last_view_path: Arc::new(std::sync::Mutex::new(None)),
            files_clipboard: Arc::new(std::sync::Mutex::new(
                aether_protocol::FileClipboardState::default(),
            )),
            files_jobs: crate::files_jobs::FileJobManager::new(),
            files_undo: Arc::new(std::sync::Mutex::new(aether_core::FileUndoStack::default())),
            recorder: crate::recorder_runtime::RecorderCoordinator::new(),
            pet_reactions: crate::pet_reactions_runtime::PetReactionCoordinator::new(),
            owner_uid: 1000,
            live_reloads_enabled: false,
        })
    }

    fn sample_draft(wallpaper_path: &std::path::Path) -> StudioThemeDraft {
        StudioThemeDraft {
            name: "Aurora Studio".to_owned(),
            theme_id: "aurora-studio".to_owned(),
            mode: ThemeMode::Dark,
            wallpaper_path: wallpaper_path.to_string_lossy().into_owned(),
            live_wallpaper_path: None,
            pet_path: None,
            fetch_path: None,
            reuse_pet_for_fetch: false,
            pixel_art: false,
            variant: StudioPaletteVariant::Balanced,
            seed_hex: String::new(),
            primary_hex: String::new(),
            surface_hex: String::new(),
            foreground_hex: String::new(),
            panel_transition: PanelTransitionPreset::HoloScan,
            surface_grain: SurfaceGrainPreset::FilmSubtle,
            audio_profile: "crystal_bell".to_owned(),
        }
    }

    #[tokio::test]
    async fn studio_ipc_extract_apca_quota_save_and_export_roundtrip()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let ctx = build_test_ctx(dir.path())?;
        let wp = dir.path().join("cover.png");
        fs::write(&wp, SAMPLE_PNG_8X8)?;

        let extracted = handle_studio_extract_from_wallpaper(
            &ctx,
            wp.to_string_lossy().into_owned(),
            Some(ThemeMode::Dark),
        )
        .await
        .ok_or("missing extract event")?;
        match extracted.payload {
            IpcEventPayload::StudioPaletteExtracted { mode, candidates } => {
                assert_eq!(mode, ThemeMode::Dark);
                assert_eq!(candidates.len(), 3);
                assert!(
                    candidates
                        .iter()
                        .all(|c| c.apca_lc_tenths >= STUDIO_APCA_PASS_TENTHS)
                );
            }
            other => return Err(format!("unexpected event: {other:?}").into()),
        }

        let apca = handle_studio_auto_fix_apca(
            &ctx,
            "#30343a".to_owned(),
            "#181b20".to_owned(),
            ThemeMode::Dark,
        )
        .await
        .ok_or("missing apca event")?;
        match apca.payload {
            IpcEventPayload::StudioApcaEvaluated { status } => {
                assert!(status.passes);
                assert!(status.fixed);
                assert!(status.apca_lc_tenths >= STUDIO_APCA_PASS_TENTHS);
            }
            other => return Err(format!("unexpected apca event: {other:?}").into()),
        }

        let draft = sample_draft(&wp);
        let quota = handle_studio_audit_quota(&ctx, draft.clone())
            .await
            .ok_or("missing quota event")?;
        match quota.payload {
            IpcEventPayload::StudioQuotaAudited { report } => {
                assert!(report.within_budget);
                assert_eq!(report.symlink_count, 0);
            }
            other => return Err(format!("unexpected quota event: {other:?}").into()),
        }

        let saved = handle_studio_save_local(&ctx, draft.clone())
            .await
            .ok_or("missing save event")?;
        match saved.payload {
            IpcEventPayload::StudioSaved { report } => {
                assert!(report.ok);
                assert_eq!(report.theme_id, "aurora-studio");
            }
            other => return Err(format!("unexpected save event: {other:?}").into()),
        }

        let out_dir = dir.path().join("exports");
        let exported =
            handle_studio_export_package(&ctx, draft, Some(out_dir.to_string_lossy().into_owned()))
                .await
                .ok_or("missing export event")?;
        match exported.payload {
            IpcEventPayload::StudioExported { report } => {
                assert!(report.ok);
                let archive = report.output_path.ok_or("missing archive path")?;
                let sha = report.sha256_path.ok_or("missing sha path")?;
                assert!(PathBuf::from(archive).is_file());
                assert!(PathBuf::from(sha).is_file());
            }
            other => return Err(format!("unexpected export event: {other:?}").into()),
        }
        Ok(())
    }

    #[tokio::test]
    async fn studio_live_preview_auto_reverts_after_timeout()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let ctx = build_test_ctx(dir.path())?;
        let wp = dir.path().join("preview.png");
        fs::write(&wp, SAMPLE_PNG_8X8)?;
        let draft = sample_draft(&wp);

        let started = handle_studio_live_preview_start(&ctx, draft, Some(1))
            .await
            .ok_or("missing preview start event")?;
        match started.payload {
            IpcEventPayload::StudioLivePreviewUpdated { state } => {
                assert!(state.active);
                assert_eq!(state.preview_theme_id.as_deref(), Some("aurora-studio"));
                assert_eq!(state.previous_theme_id.as_deref(), Some("evergreen"));
                assert_eq!(state.remaining_secs, 1);
            }
            other => return Err(format!("unexpected preview start: {other:?}").into()),
        }
        assert_eq!(
            ctx.state.lock().await.active_theme_id().as_str(),
            "aurora-studio"
        );

        tokio::time::sleep(Duration::from_millis(1_250)).await;
        assert_eq!(
            ctx.state.lock().await.active_theme_id().as_str(),
            "evergreen"
        );
        assert!(take_live_preview_guard(&ctx).is_none());
        Ok(())
    }

    #[tokio::test]
    async fn studio_live_preview_keep_cancels_auto_revert() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempdir()?;
        let ctx = build_test_ctx(dir.path())?;
        let wp = dir.path().join("keep.png");
        fs::write(&wp, SAMPLE_PNG_8X8)?;
        let draft = sample_draft(&wp);

        let _ = handle_studio_live_preview_start(&ctx, draft, Some(1)).await;
        let kept = handle_studio_live_preview_revert(&ctx, true)
            .await
            .ok_or("missing keep event")?;
        match kept.payload {
            IpcEventPayload::StudioLivePreviewUpdated { state } => {
                assert!(!state.active);
                assert!(!state.reverted);
            }
            other => return Err(format!("unexpected keep event: {other:?}").into()),
        }

        tokio::time::sleep(Duration::from_millis(1_200)).await;
        assert_eq!(
            ctx.state.lock().await.active_theme_id().as_str(),
            "aurora-studio"
        );
        Ok(())
    }

    #[tokio::test]
    async fn studio_extract_rejects_symlink_wallpaper_fail_closed()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let ctx = build_test_ctx(dir.path())?;
        let real_wp = dir.path().join("real.png");
        fs::write(&real_wp, SAMPLE_PNG_8X8)?;
        let link_wp = dir.path().join("link.png");
        std::os::unix::fs::symlink(&real_wp, &link_wp)?;

        let event = handle_studio_extract_from_wallpaper(
            &ctx,
            link_wp.to_string_lossy().into_owned(),
            Some(ThemeMode::Dark),
        )
        .await
        .ok_or("missing extract error event")?;
        assert!(matches!(event.payload, IpcEventPayload::Error { .. }));
        Ok(())
    }

    #[tokio::test]
    async fn studio_save_rejects_symlink_wallpaper_fail_closed()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let ctx = build_test_ctx(dir.path())?;
        let real_wp = dir.path().join("real.png");
        fs::write(&real_wp, SAMPLE_PNG_8X8)?;
        let link_wp = dir.path().join("link.png");
        std::os::unix::fs::symlink(&real_wp, &link_wp)?;
        let draft = sample_draft(&link_wp);

        let event = handle_studio_save_local(&ctx, draft)
            .await
            .ok_or("missing save event")?;
        match event.payload {
            IpcEventPayload::StudioSaved { report } => {
                assert!(!report.ok);
                assert!(report.error.is_some());
            }
            IpcEventPayload::Error { .. } => {}
            other => return Err(format!("unexpected save event: {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn studio_ipc_commands_support_serde_default_fields() -> Result<(), Box<dyn std::error::Error>>
    {
        let keep_cmd: aether_protocol::IpcCommand =
            serde_json::from_str(r#"{"type":"studio_live_preview_keep"}"#)?;
        assert!(matches!(
            keep_cmd,
            aether_protocol::IpcCommand::StudioLivePreviewKeep
        ));
        let revert_cmd: aether_protocol::IpcCommand =
            serde_json::from_str(r#"{"type":"studio_live_preview_revert"}"#)?;
        assert!(matches!(
            revert_cmd,
            aether_protocol::IpcCommand::StudioLivePreviewRevert {
                keep_preview: false
            }
        ));
        let preview_state: StudioLivePreviewStatePayload =
            serde_json::from_str(r#"{"active":false}"#)?;
        assert!(!preview_state.active);
        assert!(!preview_state.reverted);
        Ok(())
    }
}
