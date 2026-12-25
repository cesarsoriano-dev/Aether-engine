use std::path::Path;
use std::time::Duration;

use aether_core::{
    CliMessage, DemoAction, DemoPlan, DemoPlanRequest, DemoRestorePlan, build_demo_plan, cli_text,
    current_env_cli_language, parse_theme_list_arg,
};
use aether_protocol::{IpcCommand, IpcEventPayload, IpcRequest, ThemeId};

use crate::client::{CliError, send_ipc_request};

pub(crate) struct DemoCliOptions {
    pub themes: Option<String>,
    pub count: usize,
    pub interval_ms: u64,
    pub overlay_preview: bool,
    pub safe: bool,
    pub dry_run: bool,
    pub json: bool,
}

async fn fetch_initial_state(socket_path: &Path) -> Result<(String, Vec<String>, bool), CliError> {
    let reply = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
    if let IpcEventPayload::FullStateSnapshot { state } = reply.payload {
        let available: Vec<String> = state
            .available_themes
            .into_iter()
            .map(|t| t.id.as_str().to_owned())
            .collect();
        return Ok((
            state.active_theme.as_str().to_owned(),
            available,
            state.streamer_mode,
        ));
    }
    Ok((String::new(), Vec::new(), false))
}

async fn restore_demo_state(socket_path: &Path, restore: &DemoRestorePlan) -> (bool, bool) {
    let mut theme_ok = true;
    if !restore.restore_theme.is_empty() {
        match ThemeId::new(restore.restore_theme.clone()) {
            Ok(theme_id) => {
                let req = IpcRequest::new(IpcCommand::ApplyTheme { theme_id });
                if send_ipc_request(socket_path, &req).await.is_err() {
                    theme_ok = false;
                }
            }
            Err(_) => theme_ok = false,
        }
    }
    let mut streamer_ok = true;
    if let Some(active) = restore.restore_streamer_mode {
        let req = IpcRequest::new(IpcCommand::SetStreamerMode { active });
        if send_ipc_request(socket_path, &req).await.is_err() {
            streamer_ok = false;
        }
    }
    (theme_ok, streamer_ok)
}

async fn execute_single_action(socket_path: &Path, action: &DemoAction) -> Result<bool, CliError> {
    match action {
        DemoAction::EnableStreamerMode => {
            let _ = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::SetStreamerMode { active: true }),
            )
            .await?;
            Ok(false)
        }
        DemoAction::ApplyTheme { theme_id } => {
            let parsed = ThemeId::new(theme_id.clone())?;
            let _ = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ApplyTheme { theme_id: parsed }),
            )
            .await?;
            Ok(false)
        }
        DemoAction::ToggleOverlay { .. } => {
            let _ = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ToggleCommandPalette),
            )
            .await?;
            Ok(false)
        }
        DemoAction::Wait { duration_ms } => {
            tokio::select! {
                () = tokio::time::sleep(Duration::from_millis(*duration_ms)) => Ok(false),
                _ = tokio::signal::ctrl_c() => Ok(true),
            }
        }
        DemoAction::RestoreTheme { .. } | DemoAction::RestoreStreamerMode { .. } => Ok(false),
    }
}

async fn run_live_steps(socket_path: &Path, plan: &DemoPlan) -> (usize, bool, Option<CliError>) {
    let mut steps_executed: usize = 0;
    let mut interrupted = false;
    let mut step_error: Option<CliError> = None;

    for step in &plan.steps {
        if matches!(
            step.action,
            DemoAction::RestoreTheme { .. } | DemoAction::RestoreStreamerMode { .. }
        ) {
            continue;
        }
        match execute_single_action(socket_path, &step.action).await {
            Ok(true) => {
                interrupted = true;
                break;
            }
            Ok(false) => {
                steps_executed = steps_executed.saturating_add(1);
            }
            Err(err) => {
                step_error = Some(err);
                break;
            }
        }
    }
    (steps_executed, interrupted, step_error)
}

fn emit_demo_dry_run(plan: &DemoPlan, msg: &str, json: bool) -> Result<(), CliError> {
    if json {
        let out = serde_json::json!({
            "ok": true,
            "code": "dry_run_ready",
            "dry_run": true,
            "message": msg,
            "plan": plan,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&out).map_err(aether_protocol::ProtocolError::from)?
        );
    } else {
        println!(
            "[dry_run_ready] themes={} interval_ms={} steps={} safe={} restore_theme={}",
            plan.selected_themes.join(","),
            plan.clamped_interval_ms,
            plan.steps.len(),
            plan.safe_streamer_mode,
            plan.restore.restore_theme,
        );
    }
    Ok(())
}

pub(crate) async fn execute_demo_command(
    socket_path: &Path,
    opts: DemoCliOptions,
) -> Result<(), CliError> {
    let lang = current_env_cli_language(None);
    let (initial_theme, available_themes, initial_streamer_mode) =
        fetch_initial_state(socket_path).await?;
    let requested_themes = opts
        .themes
        .as_deref()
        .map(parse_theme_list_arg)
        .unwrap_or_default();

    let plan = build_demo_plan(&DemoPlanRequest {
        available_themes,
        requested_themes,
        initial_theme,
        initial_streamer_mode,
        max_steps: opts.count,
        interval_ms: opts.interval_ms,
        include_overlay_preview: opts.overlay_preview,
        safe_streamer_mode: opts.safe,
    });

    if !plan.ok {
        let msg = cli_text(lang, CliMessage::DemoNoThemes).to_owned();
        if opts.json {
            let out = serde_json::json!({
                "ok": false,
                "code": plan.code,
                "message": msg,
                "plan": plan,
            });
            println!(
                "{}",
                serde_json::to_string_pretty(&out).map_err(aether_protocol::ProtocolError::from)?
            );
        }
        return Err(CliError::Localized(msg));
    }

    if opts.dry_run {
        let msg = cli_text(lang, CliMessage::DemoDryRunReady);
        return emit_demo_dry_run(&plan, msg, opts.json);
    }

    let (steps_executed, interrupted, step_error) = run_live_steps(socket_path, &plan).await;
    let (theme_restored, streamer_restored) = restore_demo_state(socket_path, &plan.restore).await;
    let restored_ok = theme_restored && streamer_restored;

    if let Some(err) = step_error {
        return Err(err);
    }

    let (code, msg_key) = if !restored_ok {
        ("restore_failed", CliMessage::DemoRestoreFailed)
    } else if interrupted {
        ("interrupted_restored", CliMessage::DemoInterruptedRestored)
    } else {
        ("ok", CliMessage::DemoCompleted)
    };
    let msg = cli_text(lang, msg_key).to_owned();

    if opts.json {
        let out = serde_json::json!({
            "ok": restored_ok,
            "code": code,
            "dry_run": false,
            "interrupted": interrupted,
            "steps_executed": steps_executed,
            "restored_theme": plan.restore.restore_theme,
            "restored_streamer_mode": plan.restore.restore_streamer_mode,
            "message": msg,
            "plan": plan,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&out).map_err(aether_protocol::ProtocolError::from)?
        );
    } else {
        println!(
            "[{code}] steps={steps_executed} restored_theme={} interrupted={interrupted} {msg}",
            plan.restore.restore_theme
        );
    }

    if restored_ok {
        Ok(())
    } else {
        Err(CliError::Localized(msg))
    }
}
