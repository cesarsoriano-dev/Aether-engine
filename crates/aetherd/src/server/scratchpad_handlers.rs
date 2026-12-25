use aether_compositor::{CompositorWindowInfo, CompositorWorkarea};
use aether_core::cli_i18n::{CliMessage, cli_text, resolve_cli_language};
use aether_core::{
    BarInsets, PipGeometryParams, SavedPipWindowState, WorkareaRect, build_scratchpad_launch_spec,
    compute_pip_geometry, parse_pip_placement, validate_scratchpad_slug,
};
use aether_protocol::{
    IpcEvent, IpcEventPayload, PipPlacement, PipStatusPayload, ScratchpadActionPayload, UiLanguage,
};

use super::ServerContext;

fn current_lang(ui_lang: Option<UiLanguage>) -> UiLanguage {
    resolve_cli_language(
        ui_lang,
        std::env::var("LC_ALL").ok().as_deref(),
        std::env::var("LC_MESSAGES").ok().as_deref(),
        std::env::var("LANG").ok().as_deref(),
    )
}

fn to_workarea_rect(wa: CompositorWorkarea) -> (WorkareaRect, BarInsets) {
    (
        WorkareaRect {
            x: wa.x,
            y: wa.y,
            width: wa.width,
            height: wa.height,
        },
        BarInsets {
            left: wa.reserved_left,
            top: wa.reserved_top,
            right: wa.reserved_right,
            bottom: wa.reserved_bottom,
        },
    )
}

fn snapshot_to_saved(win: &CompositorWindowInfo) -> SavedPipWindowState {
    SavedPipWindowState {
        address: win.address.clone(),
        window_class: win.window_class.clone(),
        workspace: win.workspace.clone(),
        floating: win.floating,
        pinned: win.pinned,
        x: win.x,
        y: win.y,
        width: win.width,
        height: win.height,
    }
}

pub(super) async fn handle_toggle_scratchpad(
    ctx: &ServerContext,
    name: String,
) -> Option<IpcEvent> {
    let (ui_lang, revision, accent_hex) = {
        let guard = ctx.state.lock().await;
        let accent = guard
            .active_accent_hex()
            .unwrap_or_else(|| "4c9a6e".to_owned());
        (Some(guard.ui_language()), guard.state_revision(), accent)
    };
    let lang = current_lang(ui_lang);

    let Some(slug) = validate_scratchpad_slug(&name) else {
        return Some(scratchpad_event(ScratchpadEventSpec {
            revision,
            ok: false,
            name,
            workspace: String::new(),
            action: "toggle",
            spawned: false,
            themed_border_applied: false,
            code: "invalid_scratchpad_name",
            message: cli_text(lang, CliMessage::ScratchpadInvalidName).to_owned(),
        }));
    };
    let workspace_name = format!("special:{slug}");

    let Some(compositor) = ctx.compositor.as_ref() else {
        return Some(scratchpad_event(ScratchpadEventSpec {
            revision,
            ok: false,
            name: slug,
            workspace: workspace_name,
            action: "toggle",
            spawned: false,
            themed_border_applied: false,
            code: "scratchpad_unsupported",
            message: cli_text(lang, CliMessage::ScratchpadUnsupported).to_owned(),
        }));
    };
    if !compositor.supports_scratchpads_and_pip() {
        return Some(scratchpad_event(ScratchpadEventSpec {
            revision,
            ok: false,
            name: slug,
            workspace: workspace_name,
            action: "toggle",
            spawned: false,
            themed_border_applied: false,
            code: "scratchpad_unsupported",
            message: cli_text(lang, CliMessage::ScratchpadUnsupported).to_owned(),
        }));
    }

    let clients = compositor.query_clients().await.unwrap_or_default();
    let existing = clients.iter().find(|c| {
        c.workspace == workspace_name
            || c.window_class
                .as_deref()
                .is_some_and(|cls| cls.eq_ignore_ascii_case(&format!("aether-scratchpad-{slug}")))
    });

    if let Err(_err) = compositor.toggle_special_workspace(&slug).await {
        return Some(scratchpad_event(ScratchpadEventSpec {
            revision,
            ok: false,
            name: slug,
            workspace: workspace_name,
            action: "toggle",
            spawned: false,
            themed_border_applied: false,
            code: "scratchpad_failed",
            message: cli_text(lang, CliMessage::ScratchpadUnsupported).to_owned(),
        }));
    }

    let mut spawned = false;
    if existing.is_none()
        && let Some(spec) = build_scratchpad_launch_spec(&slug, None)
        && tokio::process::Command::new(&spec.program)
            .args(&spec.args)
            .spawn()
            .is_ok()
    {
        spawned = true;
    }

    let mut themed_border = false;
    if let Some(win) = existing
        && compositor
            .set_window_border_color(&win.address, &accent_hex)
            .await
            .is_ok()
    {
        themed_border = true;
    }

    Some(scratchpad_event(ScratchpadEventSpec {
        revision,
        ok: true,
        name: slug,
        workspace: workspace_name,
        action: "toggle",
        spawned,
        themed_border_applied: themed_border,
        code: "ok",
        message: cli_text(lang, CliMessage::ScratchpadToggled).to_owned(),
    }))
}

pub(super) async fn handle_get_pip_status(ctx: &ServerContext) -> Option<IpcEvent> {
    let (ui_lang, revision, mut pip_store) = {
        let guard = ctx.state.lock().await;
        (
            Some(guard.ui_language()),
            guard.state_revision(),
            guard.pip_store_clone(),
        )
    };
    let lang = current_lang(ui_lang);
    let supported = ctx
        .compositor
        .as_ref()
        .is_some_and(|c| c.supports_scratchpads_and_pip());

    if supported
        && let Some(compositor) = ctx.compositor.as_ref()
        && let Ok(clients) = compositor.query_clients().await
    {
        let addrs: Vec<String> = clients.iter().map(|c| c.address.clone()).collect();
        pip_store.prune_vanished(&addrs);
        ctx.state.lock().await.set_pip_store(pip_store.clone());
    }

    let active_state = pip_store.active_state();
    Some(IpcEvent::new(
        revision,
        IpcEventPayload::PipStatusReady {
            status: PipStatusPayload {
                active: active_state.is_some(),
                placement: pip_store.placement(),
                window_address: active_state.map(|s| s.address.clone()),
                window_class: active_state.and_then(|s| s.window_class.clone()),
                supported,
                code: "ok".to_owned(),
                message: cli_text(
                    lang,
                    if active_state.is_some() {
                        CliMessage::PipEnabled
                    } else {
                        CliMessage::PipDisabled
                    },
                )
                .to_owned(),
            },
        },
    ))
}

pub(super) async fn handle_set_pip_placement(
    ctx: &ServerContext,
    placement_raw: String,
) -> Option<IpcEvent> {
    let (ui_lang, revision) = {
        let guard = ctx.state.lock().await;
        (Some(guard.ui_language()), guard.state_revision())
    };
    let lang = current_lang(ui_lang);
    let Some(placement) = parse_pip_placement(&placement_raw) else {
        return Some(IpcEvent::new(
            revision,
            IpcEventPayload::PipStatusReady {
                status: PipStatusPayload {
                    active: false,
                    placement: PipPlacement::BottomRight,
                    window_address: None,
                    window_class: None,
                    supported: ctx
                        .compositor
                        .as_ref()
                        .is_some_and(|c| c.supports_scratchpads_and_pip()),
                    code: "invalid_pip_placement".to_owned(),
                    message: cli_text(lang, CliMessage::PipInvalidPlacement).to_owned(),
                },
            },
        ));
    };

    let mut pip_store = ctx.state.lock().await.pip_store_clone();
    pip_store.set_placement(placement);
    if let Some(active_addr) = pip_store.active_address().map(str::to_owned)
        && let Some(compositor) = ctx.compositor.as_ref()
        && compositor.supports_scratchpads_and_pip()
        && let Ok(wa) = compositor.query_active_monitor_workarea().await
    {
        let (rect, insets) = to_workarea_rect(wa);
        let target = compute_pip_geometry(
            rect,
            insets,
            PipGeometryParams {
                placement,
                ..PipGeometryParams::default()
            },
        );
        let _ = compositor
            .apply_window_geometry(
                &active_addr,
                target.x,
                target.y,
                target.width,
                target.height,
            )
            .await;
    }
    ctx.state.lock().await.set_pip_store(pip_store);
    handle_get_pip_status(ctx).await
}

pub(super) async fn handle_toggle_smart_pip(ctx: &ServerContext) -> Option<IpcEvent> {
    let (ui_lang, revision, mut pip_store) = {
        let guard = ctx.state.lock().await;
        (
            Some(guard.ui_language()),
            guard.state_revision(),
            guard.pip_store_clone(),
        )
    };
    let lang = current_lang(ui_lang);
    let Some(compositor) = ctx.compositor.as_ref() else {
        return Some(pip_error_event(
            revision,
            pip_store.placement(),
            false,
            "pip_unsupported",
            cli_text(lang, CliMessage::PipUnsupported),
        ));
    };
    if !compositor.supports_scratchpads_and_pip() {
        return Some(pip_error_event(
            revision,
            pip_store.placement(),
            false,
            "pip_unsupported",
            cli_text(lang, CliMessage::PipUnsupported),
        ));
    }

    let Ok(Some(active_win)) = compositor.query_active_window().await else {
        return Some(pip_error_event(
            revision,
            pip_store.placement(),
            true,
            "no_active_window",
            cli_text(lang, CliMessage::PipNoActiveWindow),
        ));
    };

    if let Some(saved) = pip_store.take_restore(&active_win.address) {
        let _ = compositor
            .set_window_pinned(&saved.address, saved.pinned)
            .await;
        let _ = compositor
            .set_window_floating(&saved.address, saved.floating)
            .await;
        if saved.floating {
            let _ = compositor
                .apply_window_geometry(&saved.address, saved.x, saved.y, saved.width, saved.height)
                .await;
        }
        ctx.state.lock().await.set_pip_store(pip_store);
        return handle_get_pip_status(ctx).await;
    }

    let wa = compositor
        .query_active_monitor_workarea()
        .await
        .unwrap_or(CompositorWorkarea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            reserved_left: 0,
            reserved_top: 40,
            reserved_right: 0,
            reserved_bottom: 48,
        });
    let (rect, insets) = to_workarea_rect(wa);
    let target = compute_pip_geometry(
        rect,
        insets,
        PipGeometryParams {
            placement: pip_store.placement(),
            ..PipGeometryParams::default()
        },
    );
    let saved = snapshot_to_saved(&active_win);
    let _ = compositor
        .set_window_floating(&active_win.address, true)
        .await;
    let _ = compositor
        .apply_window_geometry(
            &active_win.address,
            target.x,
            target.y,
            target.width,
            target.height,
        )
        .await;
    let _ = compositor
        .set_window_pinned(&active_win.address, true)
        .await;
    pip_store.record_enter(saved);
    ctx.state.lock().await.set_pip_store(pip_store);
    handle_get_pip_status(ctx).await
}

struct ScratchpadEventSpec {
    revision: u64,
    ok: bool,
    name: String,
    workspace: String,
    action: &'static str,
    spawned: bool,
    themed_border_applied: bool,
    code: &'static str,
    message: String,
}

fn scratchpad_event(spec: ScratchpadEventSpec) -> IpcEvent {
    IpcEvent::new(
        spec.revision,
        IpcEventPayload::ScratchpadActionCompleted {
            payload: ScratchpadActionPayload {
                ok: spec.ok,
                name: spec.name,
                workspace: spec.workspace,
                action: spec.action.to_owned(),
                spawned: spec.spawned,
                themed_border_applied: spec.themed_border_applied,
                code: spec.code.to_owned(),
                message: spec.message,
            },
        },
    )
}

fn pip_error_event(
    revision: u64,
    placement: PipPlacement,
    supported: bool,
    code: &str,
    message: &str,
) -> IpcEvent {
    IpcEvent::new(
        revision,
        IpcEventPayload::PipStatusReady {
            status: PipStatusPayload {
                active: false,
                placement,
                window_address: None,
                window_class: None,
                supported,
                code: code.to_owned(),
                message: message.to_owned(),
            },
        },
    )
}
