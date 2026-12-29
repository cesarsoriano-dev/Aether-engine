use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use aether_core::{AvatarCropSpec, resolve_profile_data_dir};
use aether_protocol::{
    AccountSecuritySnapshot, AvatarCropOffset, AvatarCropZoom, AvatarRingStyle, IpcEvent,
    IpcEventPayload, PasswordChangeStatus, RedactedSecret, UserProfileSettings,
};

use crate::display_backend::{DisplayBackendKind, detect_display_backend_from_env};
use crate::lockscreen::{PamSecretBuffer, detect_auth_factors_state};
use crate::password_runtime::{
    PASSWD_PTY_TIMEOUT, PamVerifyOutcome, execute_password_change, resolve_passwd_binary,
    resolve_su_binary, resolve_unix_chkpwd_binary, verify_user_password_pam,
};
use crate::profile_runtime::{
    clear_avatar_files, process_and_install_avatar, query_last_password_changed_display,
    resolve_current_username, resolve_home_dir, resolve_os_display_name, sync_dot_face_preference,
};

use super::{ServerContext, error_event};

pub(super) async fn handle_get_account_profile_security(ctx: &ServerContext) -> Option<IpcEvent> {
    let username = resolve_current_username();
    let default_display = resolve_os_display_name(&username);
    let (rev, profile, keyboard_layout, auth_failures) = {
        let guard = ctx.state.lock().await;
        (
            guard.state_revision(),
            guard.user_profile_snapshot(),
            guard.keyboard_layout_str(),
            guard.auth_failure_telemetry(),
        )
    };
    let backoff_remaining_secs = ctx
        .auth_backoff
        .lock()
        .await
        .remaining_cooldown_ms()
        .div_ceil(1_000);
    let factors = detect_auth_factors_state().await;
    let last_pw_display = query_last_password_changed_display(&username).await;

    let compositor_name = ctx.compositor.as_ref().map_or_else(
        || "Headless".to_owned(),
        |backend| format_compositor_label(backend.name()),
    );
    let display_server = match detect_display_backend_from_env() {
        Some(DisplayBackendKind::Wayland) => "Wayland".to_owned(),
        Some(DisplayBackendKind::X11) => "X11".to_owned(),
        None => "Headless".to_owned(),
    };
    let display_name = if profile.display_name.trim().is_empty() {
        default_display
    } else {
        profile.display_name.clone()
    };
    let pam_available = resolve_passwd_binary().is_some()
        && (resolve_unix_chkpwd_binary().is_some() || resolve_su_binary().is_some());

    let snapshot = AccountSecuritySnapshot {
        username,
        display_name,
        avatar_path: profile.avatar_path,
        avatar_static_path: profile.avatar_static_path,
        avatar_thumb_path: profile.avatar_thumb_path,
        avatar_is_animated: profile.avatar_is_animated,
        avatar_ring_style: profile.avatar_ring_style,
        show_avatar_on_lockscreen: profile.show_avatar_on_lockscreen,
        sync_dot_face: profile.sync_dot_face,
        compositor_name,
        display_server,
        keyboard_layout,
        pam_available,
        fingerprint_available: factors.fingerprint_available,
        fido2_available: factors.fido2_available,
        last_password_changed_display: last_pw_display,
        last_password_changed_unix: profile.last_password_changed_unix,
        failed_unlock_count: auth_failures.count,
        last_failed_unlock_unix: auth_failures.last_failed_unix.unwrap_or(0),
        backoff_remaining_secs,
    };

    Some(IpcEvent::new(
        rev,
        IpcEventPayload::AccountProfileSecurity {
            snapshot: Box::new(snapshot),
        },
    ))
}

pub(super) async fn handle_update_user_profile(
    ctx: &ServerContext,
    display_name: String,
    avatar_ring_style: AvatarRingStyle,
    show_avatar_on_lockscreen: bool,
    sync_dot_face: bool,
) -> Option<IpcEvent> {
    let clean_name = UserProfileSettings::sanitize_display_name(&display_name);
    let (result, static_path) = {
        let mut guard = ctx.state.lock().await;
        let res = guard.update_user_profile(
            clean_name,
            avatar_ring_style,
            show_avatar_on_lockscreen,
            sync_dot_face,
        );
        let static_path = guard.user_profile_snapshot().avatar_static_path;
        (res, static_path)
    };
    if let Ok(profile_dir) = resolve_profile_data_dir() {
        sync_dot_face_preference(profile_dir, resolve_home_dir(), static_path, sync_dot_face).await;
    }
    match result {
        Ok(event) => Some(event),
        Err(err) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(error_event(
                rev,
                "update_user_profile_failed",
                err.to_string(),
            ))
        }
    }
}

pub(super) async fn handle_set_user_avatar(
    ctx: &ServerContext,
    source_path: String,
    crop_x: AvatarCropOffset,
    crop_y: AvatarCropOffset,
    crop_zoom: AvatarCropZoom,
    pixel_art_mode: bool,
) -> Option<IpcEvent> {
    let profile_dir = match resolve_profile_data_dir() {
        Ok(dir) => dir,
        Err(err) => {
            let rev = ctx.state.lock().await.state_revision();
            return Some(error_event(
                rev,
                "avatar_profile_dir_failed",
                err.to_string(),
            ));
        }
    };
    let sync_dot_face = ctx.state.lock().await.user_profile_snapshot().sync_dot_face;
    let crop = AvatarCropSpec {
        crop_x: crop_x.as_f64(),
        crop_y: crop_y.as_f64(),
        crop_zoom: crop_zoom.as_f64(),
        pixel_art_mode,
    };

    let installed = match process_and_install_avatar(
        PathBuf::from(source_path),
        crop,
        profile_dir,
        resolve_home_dir(),
        sync_dot_face,
    )
    .await
    {
        Ok(paths) => paths,
        Err(message) => {
            let rev = ctx.state.lock().await.state_revision();
            return Some(error_event(rev, "set_user_avatar_failed", message));
        }
    };

    let mut guard = ctx.state.lock().await;
    match guard.set_user_avatar_paths(
        installed.avatar_path.to_string_lossy().into_owned(),
        installed.avatar_static_path.to_string_lossy().into_owned(),
        installed.avatar_thumb_path.to_string_lossy().into_owned(),
        installed.is_animated,
    ) {
        Ok(event) => Some(event),
        Err(err) => Some(error_event(
            guard.state_revision(),
            "set_user_avatar_failed",
            err.to_string(),
        )),
    }
}

pub(super) async fn handle_clear_user_avatar(ctx: &ServerContext) -> Option<IpcEvent> {
    if let Ok(profile_dir) = resolve_profile_data_dir() {
        let _ = clear_avatar_files(profile_dir, resolve_home_dir()).await;
    }
    let mut guard = ctx.state.lock().await;
    match guard.clear_user_avatar() {
        Ok(event) => Some(event),
        Err(err) => Some(error_event(
            guard.state_revision(),
            "clear_user_avatar_failed",
            err.to_string(),
        )),
    }
}

pub(super) async fn handle_verify_current_password(
    ctx: &ServerContext,
    current_password: RedactedSecret,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let remaining_ms = ctx.auth_backoff.lock().await.remaining_cooldown_ms();
    if remaining_ms > 0 {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::PasswordReauthVerified {
                ok: false,
                reauth_token: None,
                retry_after_secs: remaining_ms.div_ceil(1_000),
                error_code: Some("backoff_active".to_owned()),
            },
        ));
    }

    let username = resolve_current_username();
    let secret_buf = PamSecretBuffer::new(current_password.to_zeroizing().as_str().to_owned());
    let outcome = verify_user_password_pam(&username, secret_buf).await;

    match outcome {
        PamVerifyOutcome::Authenticated => {
            ctx.auth_backoff.lock().await.reset();
            let issued = ctx.reauth_store.lock().await.issue();
            match issued {
                Ok(token) => Some(IpcEvent::new(
                    rev,
                    IpcEventPayload::PasswordReauthVerified {
                        ok: true,
                        reauth_token: Some(token),
                        retry_after_secs: 0,
                        error_code: None,
                    },
                )),
                Err(_) => Some(IpcEvent::new(
                    rev,
                    IpcEventPayload::PasswordReauthVerified {
                        ok: false,
                        reauth_token: None,
                        retry_after_secs: 0,
                        error_code: Some("reauth_issue_failed".to_owned()),
                    },
                )),
            }
        }
        PamVerifyOutcome::InvalidPassword => {
            let delay = ctx.auth_backoff.lock().await.record_failure();
            Some(IpcEvent::new(
                rev,
                IpcEventPayload::PasswordReauthVerified {
                    ok: false,
                    reauth_token: None,
                    retry_after_secs: delay.as_secs(),
                    error_code: Some("invalid_current_password".to_owned()),
                },
            ))
        }
        PamVerifyOutcome::BackendUnavailable => Some(IpcEvent::new(
            rev,
            IpcEventPayload::PasswordReauthVerified {
                ok: false,
                reauth_token: None,
                retry_after_secs: 0,
                error_code: Some("backend_unavailable".to_owned()),
            },
        )),
    }
}

pub(super) async fn handle_change_user_password(
    ctx: &ServerContext,
    reauth_token: RedactedSecret,
    current_password: RedactedSecret,
    new_password: RedactedSecret,
    confirm_password: RedactedSecret,
) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let remaining_ms = ctx.auth_backoff.lock().await.remaining_cooldown_ms();
    if remaining_ms > 0 {
        ctx.reauth_store.lock().await.clear();
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::PasswordChangeResult {
                status: PasswordChangeStatus::BackoffActive {
                    retry_after_secs: remaining_ms.div_ceil(1_000),
                },
            },
        ));
    }

    let token_valid = ctx
        .reauth_store
        .lock()
        .await
        .consume_if_valid(&reauth_token);
    if !token_valid {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::PasswordChangeResult {
                status: PasswordChangeStatus::ReauthExpired,
            },
        ));
    }

    let Some(passwd_bin) = resolve_passwd_binary() else {
        return Some(IpcEvent::new(
            rev,
            IpcEventPayload::PasswordChangeResult {
                status: PasswordChangeStatus::BackendUnavailable,
            },
        ));
    };

    let username = resolve_current_username();
    let cur_secret = current_password.to_zeroizing();
    let new_secret = new_password.to_zeroizing();
    let conf_secret = confirm_password.to_zeroizing();

    let status = execute_password_change(
        &passwd_bin,
        &username,
        &cur_secret,
        &new_secret,
        &conf_secret,
        PASSWD_PTY_TIMEOUT,
    )
    .await;

    match &status {
        PasswordChangeStatus::PasswordChanged => {
            ctx.auth_backoff.lock().await.reset();
            let now_unix = current_unix_secs();
            let _ = ctx
                .state
                .lock()
                .await
                .record_password_changed_unix(now_unix);
        }
        PasswordChangeStatus::InvalidCurrentPassword => {
            let _ = ctx.auth_backoff.lock().await.record_failure();
        }
        PasswordChangeStatus::PolicyRejected { .. }
        | PasswordChangeStatus::ImmutableUserDatabase
        | PasswordChangeStatus::BackoffActive { .. }
        | PasswordChangeStatus::ReauthExpired
        | PasswordChangeStatus::BackendUnavailable
        | PasswordChangeStatus::BackendError { .. } => {}
    }

    let latest_rev = ctx.state.lock().await.state_revision();
    Some(IpcEvent::new(
        latest_rev,
        IpcEventPayload::PasswordChangeResult { status },
    ))
}

fn format_compositor_label(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "hyprland" => "Hyprland".to_owned(),
        "niri" => "Niri".to_owned(),
        "sway" => "Sway".to_owned(),
        "swayfx" => "SwayFX".to_owned(),
        "river" => "River".to_owned(),
        "labwc" => "LabWC".to_owned(),
        "mangowc" => "MangoWC".to_owned(),
        "i3" => "i3".to_owned(),
        other => other.to_owned(),
    }
}

fn current_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

pub(super) async fn handle_get_terminal_fetch_hook_status(ctx: &ServerContext) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let result = tokio::task::spawn_blocking(|| {
        let paths = aether_core::ShellHookPaths::from_env()?;
        Ok::<_, aether_core::CoreError>(aether_core::inspect_shell_hooks(&paths))
    })
    .await;
    match result {
        Ok(Ok(status)) => Some(IpcEvent::new(
            rev,
            IpcEventPayload::TerminalFetchHookStatus { status },
        )),
        Ok(Err(err)) => Some(error_event(
            rev,
            "terminal_hook_status_failed",
            err.to_string(),
        )),
        Err(err) => Some(error_event(
            rev,
            "terminal_hook_status_failed",
            err.to_string(),
        )),
    }
}

pub(super) async fn handle_set_terminal_fetch_hook(
    ctx: &ServerContext,
    enabled: bool,
    shell: aether_protocol::ShellHookTarget,
) -> Option<IpcEvent> {
    let result = tokio::task::spawn_blocking(move || {
        let paths = aether_core::ShellHookPaths::from_env()?;
        if enabled {
            aether_core::install_shell_hook(&paths, shell)
        } else {
            aether_core::uninstall_shell_hook(&paths, shell)
        }
    })
    .await;
    match result {
        Ok(Ok(status)) => {
            let mut guard = ctx.state.lock().await;
            let event = IpcEvent::new(
                guard.state_revision(),
                IpcEventPayload::TerminalFetchHookStatus { status },
            );
            guard.broadcast(&event);
            Some(event)
        }
        Ok(Err(err)) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(error_event(
                rev,
                "terminal_hook_update_failed",
                err.to_string(),
            ))
        }
        Err(err) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(error_event(
                rev,
                "terminal_hook_update_failed",
                err.to_string(),
            ))
        }
    }
}
