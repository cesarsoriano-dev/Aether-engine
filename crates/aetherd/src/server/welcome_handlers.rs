use aether_core::{
    FileManagerLaunchPlan, compute_theme_install_plan, detect_installed_theme_ids,
    resolve_preferred_file_manager_target,
};
use aether_protocol::{
    IpcEvent, IpcEventPayload, PreferredFileManager, PreferredTerminal, ThemeId, WelcomeLaunchMode,
    WelcomeSetupPatch,
};

use crate::files_clipboard::resolve_desktop_file;
use crate::welcome_runtime::{
    launch_external_file_manager, probe_welcome_capabilities, register_aether_files_xdg_mime,
    spawn_theme_pack_install_plan,
};

use super::ServerContext;

fn map_err_event(revision: u64, code: &str, message: String) -> IpcEvent {
    IpcEvent::new(
        revision,
        IpcEventPayload::Error {
            code: code.to_owned(),
            message,
        },
    )
}

pub(super) async fn handle_get_welcome_capabilities(ctx: &ServerContext) -> Option<IpcEvent> {
    let (configured_repo, themes_root, installed_summaries) = {
        let guard = ctx.state.lock().await;
        (
            guard.dev_hud_repo_path().map(str::to_owned),
            guard.themes_root(),
            guard.available_themes().to_vec(),
        )
    };
    let capabilities =
        probe_welcome_capabilities(configured_repo, themes_root, installed_summaries).await;
    let payload = IpcEventPayload::WelcomeCapabilitiesReady {
        capabilities: Box::new(capabilities),
    };
    let revision = {
        let mut guard = ctx.state.lock().await;
        guard.broadcast_ephemeral(payload.clone());
        guard.state_revision()
    };
    Some(IpcEvent::new(revision, payload))
}

pub(super) async fn handle_open_welcome(
    ctx: &ServerContext,
    mode_override: Option<WelcomeLaunchMode>,
) -> Option<IpcEvent> {
    Some(ctx.state.lock().await.open_welcome(mode_override))
}

pub(super) async fn handle_dismiss_welcome(
    ctx: &ServerContext,
    target_version: u32,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    match guard.dismiss_welcome(target_version) {
        Ok(event) => Some(event),
        Err(err) => Some(map_err_event(
            guard.state_revision(),
            "dismiss_welcome_failed",
            err.to_string(),
        )),
    }
}

pub(super) async fn handle_reset_welcome(ctx: &ServerContext, version: u32) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    match guard.reset_welcome(version) {
        Ok(event) => Some(event),
        Err(err) => Some(map_err_event(
            guard.state_revision(),
            "reset_welcome_failed",
            err.to_string(),
        )),
    }
}

pub(super) async fn handle_apply_welcome_setup(
    ctx: &ServerContext,
    setup: WelcomeSetupPatch,
) -> Option<IpcEvent> {
    let should_register_mime = setup.register_xdg_mime
        && matches!(
            setup.preferred_file_manager,
            Some(PreferredFileManager::AetherFiles) | None
        );
    let (themes_root, installed_ids) = {
        let guard = ctx.state.lock().await;
        let root = guard.themes_root();
        let mut ids = detect_installed_theme_ids(&root);
        for summary in guard.available_themes() {
            ids.insert(summary.id.as_str().to_owned());
        }
        (root, ids)
    };
    let pending_install = compute_theme_install_plan(
        &installed_ids,
        &setup.selected_theme_packs,
        setup.active_theme_id.as_deref(),
    );
    let active_theme_to_apply = setup
        .active_theme_id
        .as_deref()
        .filter(|id| installed_ids.contains(*id))
        .and_then(|id| ThemeId::new(id).ok());

    let res = {
        let mut guard = ctx.state.lock().await;
        if let Some(theme_id) = active_theme_to_apply {
            let _ = guard.apply_theme(theme_id);
        }
        guard
            .apply_welcome_setup(&setup)
            .map_err(|err| (guard.state_revision(), err.to_string()))
    };
    let event = match res {
        Ok(ev) => ev,
        Err((rev, msg)) => return Some(map_err_event(rev, "apply_welcome_setup_failed", msg)),
    };
    if !pending_install.is_empty() {
        spawn_theme_pack_install_plan(themes_root, pending_install);
    }
    if should_register_mime {
        let _ = register_aether_files_xdg_mime().await;
    }
    Some(event)
}

pub(super) async fn handle_set_default_apps(
    ctx: &ServerContext,
    preferred_file_manager: PreferredFileManager,
    preferred_terminal: PreferredTerminal,
    register_xdg_mime: bool,
) -> Option<IpcEvent> {
    let should_register_mime =
        register_xdg_mime && matches!(preferred_file_manager, PreferredFileManager::AetherFiles);
    let res = {
        let mut guard = ctx.state.lock().await;
        guard
            .set_default_apps(preferred_file_manager, preferred_terminal)
            .map_err(|err| (guard.state_revision(), err.to_string()))
    };
    let event = match res {
        Ok(ev) => ev,
        Err((rev, msg)) => return Some(map_err_event(rev, "set_default_apps_failed", msg)),
    };
    if should_register_mime {
        let _ = register_aether_files_xdg_mime().await;
    }
    Some(event)
}

pub(super) async fn handle_open_preferred_file_manager(ctx: &ServerContext) -> Option<IpcEvent> {
    let pref = ctx.state.lock().await.preferred_file_manager().clone();
    let plan =
        resolve_preferred_file_manager_target(&pref, |id| resolve_desktop_file(id).is_some());
    let payload = match plan {
        FileManagerLaunchPlan::NativeAetherFiles { fallback_from } => {
            let _ = ctx.state.lock().await.ensure_files_visible();
            let fallback_triggered = fallback_from.is_some();
            let notice = fallback_from
                .map(|missing| format!("{missing} unavailable; opened AetherFiles instead"));
            IpcEventPayload::PreferredFileManagerLaunched {
                used_aether_files: true,
                launched_app: "AetherFiles".to_owned(),
                fallback_triggered,
                notice,
            }
        }
        FileManagerLaunchPlan::ExternalDesktop { desktop_id, name } => {
            match launch_external_file_manager(&desktop_id) {
                Ok(()) => IpcEventPayload::PreferredFileManagerLaunched {
                    used_aether_files: false,
                    launched_app: name,
                    fallback_triggered: false,
                    notice: None,
                },
                Err(err) => {
                    let _ = ctx.state.lock().await.ensure_files_visible();
                    IpcEventPayload::PreferredFileManagerLaunched {
                        used_aether_files: true,
                        launched_app: "AetherFiles".to_owned(),
                        fallback_triggered: true,
                        notice: Some(format!("{name} failed ({err}); opened AetherFiles")),
                    }
                }
            }
        }
    };
    let revision = {
        let mut guard = ctx.state.lock().await;
        guard.broadcast_ephemeral(payload.clone());
        guard.state_revision()
    };
    Some(IpcEvent::new(revision, payload))
}
