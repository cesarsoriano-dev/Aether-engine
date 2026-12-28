use std::env;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use aether_protocol::{IpcEvent, IpcEventPayload, NotificationUrgency, SystemPowerActionKind};
use tokio::process::Command;
use tokio::time::timeout;
use tracing::{info, warn};
use zbus::Connection;

use super::{ServerContext, error_event};

const LOGOUT_COMMAND_TIMEOUT: Duration = Duration::from_secs(5);
const POWER_COMMAND_TIMEOUT: Duration = Duration::from_secs(8);
const LOGIN1_SERVICE: &str = "org.freedesktop.login1";
const LOGIN1_PATH: &str = "/org/freedesktop/login1";
const LOGIN1_MANAGER_IFACE: &str = "org.freedesktop.login1.Manager";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LogoutEnv {
    pub uwsm_finalize_varnames: Option<String>,
    pub uwsm_id: Option<String>,
    pub compositor_backend: Option<String>,
    pub hyprland_signature: Option<String>,
    pub niri_socket: Option<String>,
    pub swaysock: Option<String>,
    pub i3sock: Option<String>,
    pub xdg_current_desktop: Option<String>,
    pub xdg_session_id: Option<String>,
    pub user: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LogoutCommandPlan {
    pub strategy: &'static str,
    pub program: String,
    pub args: Vec<String>,
}

impl LogoutEnv {
    fn from_process_env(compositor_backend: Option<&str>) -> Self {
        Self {
            uwsm_finalize_varnames: env::var("UWSM_FINALIZE_VARNAMES").ok(),
            uwsm_id: env::var("UWSM_ID").ok(),
            compositor_backend: compositor_backend.map(str::to_owned),
            hyprland_signature: env::var("HYPRLAND_INSTANCE_SIGNATURE").ok(),
            niri_socket: env::var("NIRI_SOCKET").ok(),
            swaysock: env::var("SWAYSOCK").ok(),
            i3sock: env::var("I3SOCK").ok(),
            xdg_current_desktop: env::var("XDG_CURRENT_DESKTOP").ok(),
            xdg_session_id: env::var("XDG_SESSION_ID").ok(),
            user: env::var("USER").ok(),
        }
    }
}

fn non_empty_trimmed(opt: Option<&str>) -> Option<&str> {
    opt.map(str::trim).filter(|value| !value.is_empty())
}

fn is_safe_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.starts_with('-')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn detect_compositor_key(env_state: &LogoutEnv) -> Option<&'static str> {
    if let Some(backend) = non_empty_trimmed(env_state.compositor_backend.as_deref()) {
        let lower = backend.to_ascii_lowercase();
        if lower.contains("hypr") {
            return Some("hyprland");
        }
        if lower.contains("niri") {
            return Some("niri");
        }
        if lower.contains("sway") {
            return Some("sway");
        }
        if lower == "i3" || lower.contains("i3wm") {
            return Some("i3");
        }
    }
    if non_empty_trimmed(env_state.hyprland_signature.as_deref()).is_some() {
        return Some("hyprland");
    }
    if non_empty_trimmed(env_state.niri_socket.as_deref()).is_some() {
        return Some("niri");
    }
    if non_empty_trimmed(env_state.swaysock.as_deref()).is_some() {
        return Some("sway");
    }
    if non_empty_trimmed(env_state.i3sock.as_deref()).is_some() {
        return Some("i3");
    }
    if let Some(desktop) = non_empty_trimmed(env_state.xdg_current_desktop.as_deref()) {
        for token in desktop.split(':') {
            let lower = token.trim().to_ascii_lowercase();
            if lower.contains("hypr") {
                return Some("hyprland");
            }
            if lower.contains("niri") {
                return Some("niri");
            }
            if lower.contains("sway") {
                return Some("sway");
            }
            if lower == "i3" {
                return Some("i3");
            }
        }
    }
    None
}

pub(crate) fn resolve_logout_command<F>(
    env_state: &LogoutEnv,
    binary_exists: F,
) -> LogoutCommandPlan
where
    F: Fn(&str) -> bool,
{
    let is_uwsm = non_empty_trimmed(env_state.uwsm_finalize_varnames.as_deref()).is_some()
        || non_empty_trimmed(env_state.uwsm_id.as_deref()).is_some();
    if is_uwsm && binary_exists("uwsm") {
        return LogoutCommandPlan {
            strategy: "uwsm",
            program: String::from("uwsm"),
            args: vec![String::from("stop")],
        };
    }

    match detect_compositor_key(env_state) {
        Some("hyprland") if binary_exists("hyprctl") => {
            return LogoutCommandPlan {
                strategy: "hyprland",
                program: String::from("hyprctl"),
                args: vec![String::from("dispatch"), String::from("exit")],
            };
        }
        Some("niri") if binary_exists("niri") => {
            return LogoutCommandPlan {
                strategy: "niri",
                program: String::from("niri"),
                args: vec![
                    String::from("msg"),
                    String::from("action"),
                    String::from("quit"),
                    String::from("--skip-confirmation"),
                ],
            };
        }
        Some("sway") if binary_exists("swaymsg") => {
            return LogoutCommandPlan {
                strategy: "sway",
                program: String::from("swaymsg"),
                args: vec![String::from("exit")],
            };
        }
        Some("i3") if binary_exists("i3-msg") => {
            return LogoutCommandPlan {
                strategy: "i3",
                program: String::from("i3-msg"),
                args: vec![String::from("exit")],
            };
        }
        _ => {}
    }

    if let Some(session_id) = non_empty_trimmed(env_state.xdg_session_id.as_deref())
        && is_safe_identifier(session_id)
    {
        return LogoutCommandPlan {
            strategy: "loginctl_session",
            program: String::from("loginctl"),
            args: vec![String::from("terminate-session"), session_id.to_owned()],
        };
    }

    if let Some(user) = non_empty_trimmed(env_state.user.as_deref())
        && is_safe_identifier(user)
    {
        return LogoutCommandPlan {
            strategy: "loginctl_user",
            program: String::from("loginctl"),
            args: vec![String::from("terminate-user"), user.to_owned()],
        };
    }

    LogoutCommandPlan {
        strategy: "loginctl_self",
        program: String::from("loginctl"),
        args: vec![String::from("terminate-session"), String::from("self")],
    }
}

fn binary_in_path(name: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|dir| {
        let candidate = dir.join(name);
        Path::new(&candidate).is_file()
    })
}

pub(super) async fn handle_logout_session(ctx: &ServerContext) -> Option<IpcEvent> {
    let compositor_name = ctx.compositor.as_ref().map(|backend| backend.name());
    let env_state = LogoutEnv::from_process_env(compositor_name);
    let plan = resolve_logout_command(&env_state, binary_in_path);

    let rev = {
        let mut guard = ctx.state.lock().await;
        guard.hide_all_overlays_for_lock();
        guard.state_revision()
    };

    if !ctx.live_reloads_enabled {
        return Some(IpcEvent::new(rev, IpcEventPayload::Pong));
    }

    info!(
        strategy = plan.strategy,
        program = %plan.program,
        "executing compositor-aware logout command"
    );

    let mut cmd = Command::new(&plan.program);
    cmd.args(&plan.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    match timeout(LOGOUT_COMMAND_TIMEOUT, cmd.output()).await {
        Ok(Ok(output)) if output.status.success() => {
            Some(IpcEvent::new(rev, IpcEventPayload::Pong))
        }
        Ok(Ok(output)) => {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            warn!(
                strategy = plan.strategy,
                program = %plan.program,
                code = ?output.status.code(),
                stderr = %stderr,
                "logout command returned non-zero status"
            );
            let msg = if stderr.is_empty() {
                format!("logout command '{}' failed", plan.program)
            } else {
                stderr
            };
            notify_session_error(ctx, "Aether Session", &msg).await;
            Some(error_event(rev, "logout_failed", msg))
        }
        Ok(Err(err)) => {
            warn!(
                strategy = plan.strategy,
                program = %plan.program,
                error = %err,
                "failed to spawn logout command"
            );
            let msg = format!("failed to execute '{}': {err}", plan.program);
            notify_session_error(ctx, "Aether Session", &msg).await;
            Some(error_event(rev, "logout_spawn_failed", msg))
        }
        Err(_) => {
            warn!(
                strategy = plan.strategy,
                program = %plan.program,
                "logout command timed out"
            );
            let msg = format!("logout command '{}' timed out", plan.program);
            notify_session_error(ctx, "Aether Session", &msg).await;
            Some(error_event(rev, "logout_timeout", msg))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SystemPowerCommandPlan {
    pub verb: &'static str,
    pub program: String,
    pub args: Vec<String>,
}

pub(crate) const fn power_action_verb(action: SystemPowerActionKind) -> &'static str {
    match action {
        SystemPowerActionKind::Suspend => "suspend",
        SystemPowerActionKind::Reboot => "reboot",
        SystemPowerActionKind::PowerOff => "poweroff",
    }
}

pub(crate) const fn power_action_can_method(action: SystemPowerActionKind) -> &'static str {
    match action {
        SystemPowerActionKind::Suspend => "CanSuspend",
        SystemPowerActionKind::Reboot => "CanReboot",
        SystemPowerActionKind::PowerOff => "CanPowerOff",
    }
}

pub(crate) fn resolve_system_power_command<F>(
    action: SystemPowerActionKind,
    binary_exists: F,
) -> Option<SystemPowerCommandPlan>
where
    F: Fn(&str) -> bool,
{
    let verb = power_action_verb(action);
    if binary_exists("systemctl") {
        return Some(SystemPowerCommandPlan {
            verb,
            program: String::from("systemctl"),
            args: vec![verb.to_owned()],
        });
    }
    if binary_exists("loginctl") {
        return Some(SystemPowerCommandPlan {
            verb,
            program: String::from("loginctl"),
            args: vec![verb.to_owned()],
        });
    }
    None
}

pub(crate) fn classify_logind_can_reply(
    action: SystemPowerActionKind,
    reply: &str,
) -> Result<(), String> {
    let trimmed = reply.trim().to_ascii_lowercase();
    match trimmed.as_str() {
        "yes" | "challenge" => Ok(()),
        "no" | "na" => {
            let msg = match action {
                SystemPowerActionKind::Suspend => {
                    "Suspend unavailable: systemd sleep.target/suspend.target is masked or unsupported on this host".to_owned()
                }
                SystemPowerActionKind::Reboot => {
                    "Reboot unavailable: systemd-logind denied or disabled reboot".to_owned()
                }
                SystemPowerActionKind::PowerOff => {
                    "Power off unavailable: systemd-logind denied or disabled poweroff".to_owned()
                }
            };
            Err(msg)
        }
        _ => Ok(()),
    }
}

async fn query_logind_can_action(action: SystemPowerActionKind) -> Option<String> {
    let conn = Connection::system().await.ok()?;
    let reply = conn
        .call_method(
            Some(LOGIN1_SERVICE),
            LOGIN1_PATH,
            Some(LOGIN1_MANAGER_IFACE),
            power_action_can_method(action),
            &(),
        )
        .await
        .ok()?;
    reply.body().deserialize::<String>().ok()
}

async fn notify_session_error(ctx: &ServerContext, summary: &str, body: &str) {
    let mut guard = ctx.state.lock().await;
    let _ = guard.record_notification("Aether", summary, body, NotificationUrgency::Critical);
}

pub(super) async fn handle_system_power_action(
    ctx: &ServerContext,
    action: SystemPowerActionKind,
) -> Option<IpcEvent> {
    let rev = {
        let mut guard = ctx.state.lock().await;
        guard.hide_all_overlays_for_lock();
        guard.state_revision()
    };

    let Some(plan) = resolve_system_power_command(action, binary_in_path) else {
        let msg = format!(
            "cannot execute '{}': neither systemctl nor loginctl found in PATH",
            power_action_verb(action)
        );
        notify_session_error(ctx, "Aether Power", &msg).await;
        return Some(error_event(rev, "power_action_unavailable", msg));
    };

    if !ctx.live_reloads_enabled {
        return Some(IpcEvent::new(rev, IpcEventPayload::Pong));
    }

    if let Some(can_reply) = query_logind_can_action(action).await
        && let Err(reason) = classify_logind_can_reply(action, &can_reply)
    {
        warn!(
            verb = plan.verb,
            can_reply = %can_reply,
            "systemd-logind reports power action unavailable"
        );
        notify_session_error(ctx, "Aether Power", &reason).await;
        return Some(error_event(rev, "power_action_unavailable", reason));
    }

    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        info!(
            verb = plan.verb,
            program = %plan.program,
            "executing system power command"
        );
        let mut cmd = Command::new(&plan.program);
        cmd.args(&plan.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        match timeout(POWER_COMMAND_TIMEOUT, cmd.output()).await {
            Ok(Ok(output)) if output.status.success() => {}
            Ok(Ok(output)) => {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
                warn!(
                    verb = plan.verb,
                    program = %plan.program,
                    code = ?output.status.code(),
                    stderr = %stderr,
                    "system power command failed"
                );
                let msg = if stderr.is_empty() {
                    format!("{} {} failed", plan.program, plan.verb)
                } else {
                    stderr
                };
                notify_session_error(&task_ctx, "Aether Power", &msg).await;
                let mut guard = task_ctx.state.lock().await;
                guard.broadcast_ephemeral(IpcEventPayload::Error {
                    code: "power_action_failed".to_owned(),
                    message: msg,
                });
            }
            Ok(Err(err)) => {
                warn!(
                    verb = plan.verb,
                    program = %plan.program,
                    error = %err,
                    "failed to spawn system power command"
                );
                let msg = format!("failed to execute '{}': {err}", plan.program);
                notify_session_error(&task_ctx, "Aether Power", &msg).await;
                let mut guard = task_ctx.state.lock().await;
                guard.broadcast_ephemeral(IpcEventPayload::Error {
                    code: "power_action_failed".to_owned(),
                    message: msg,
                });
            }
            Err(_) => {
                warn!(
                    verb = plan.verb,
                    program = %plan.program,
                    "system power command timed out"
                );
                let msg = format!("{} {} timed out", plan.program, plan.verb);
                notify_session_error(&task_ctx, "Aether Power", &msg).await;
                let mut guard = task_ctx.state.lock().await;
                guard.broadcast_ephemeral(IpcEventPayload::Error {
                    code: "power_action_timeout".to_owned(),
                    message: msg,
                });
            }
        }
    });

    Some(IpcEvent::new(rev, IpcEventPayload::Pong))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_env() -> LogoutEnv {
        LogoutEnv {
            uwsm_finalize_varnames: None,
            uwsm_id: None,
            compositor_backend: None,
            hyprland_signature: None,
            niri_socket: None,
            swaysock: None,
            i3sock: None,
            xdg_current_desktop: None,
            xdg_session_id: None,
            user: None,
        }
    }

    #[test]
    fn prefers_uwsm_stop_when_uwsm_session_and_binary_present() {
        let mut env_state = empty_env();
        env_state.uwsm_finalize_varnames = Some(String::from("WAYLAND_DISPLAY"));
        env_state.compositor_backend = Some(String::from("hyprland"));

        let plan = resolve_logout_command(&env_state, |bin| matches!(bin, "uwsm" | "hyprctl"));
        assert_eq!(plan.strategy, "uwsm");
        assert_eq!(plan.program, "uwsm");
        assert_eq!(plan.args, vec!["stop"]);
    }

    #[test]
    fn falls_back_to_compositor_when_uwsm_binary_missing() {
        let mut env_state = empty_env();
        env_state.uwsm_id = Some(String::from("hyprland.desktop"));
        env_state.hyprland_signature = Some(String::from("abc123"));

        let plan = resolve_logout_command(&env_state, |bin| bin == "hyprctl");
        assert_eq!(plan.strategy, "hyprland");
        assert_eq!(plan.program, "hyprctl");
        assert_eq!(plan.args, vec!["dispatch", "exit"]);
    }

    #[test]
    fn resolves_niri_sway_and_i3_logout_commands() {
        let mut niri_env = empty_env();
        niri_env.compositor_backend = Some(String::from("niri"));
        let niri_plan = resolve_logout_command(&niri_env, |bin| bin == "niri");
        assert_eq!(niri_plan.strategy, "niri");
        assert_eq!(niri_plan.program, "niri");
        assert_eq!(
            niri_plan.args,
            vec!["msg", "action", "quit", "--skip-confirmation"]
        );

        let mut sway_env = empty_env();
        sway_env.swaysock = Some(String::from("/run/user/1000/sway-ipc.sock"));
        let sway_plan = resolve_logout_command(&sway_env, |bin| bin == "swaymsg");
        assert_eq!(sway_plan.strategy, "sway");
        assert_eq!(sway_plan.program, "swaymsg");
        assert_eq!(sway_plan.args, vec!["exit"]);

        let mut i3_env = empty_env();
        i3_env.i3sock = Some(String::from("/run/user/1000/i3/ipc-socket"));
        let i3_plan = resolve_logout_command(&i3_env, |bin| bin == "i3-msg");
        assert_eq!(i3_plan.strategy, "i3");
        assert_eq!(i3_plan.program, "i3-msg");
        assert_eq!(i3_plan.args, vec!["exit"]);
    }

    #[test]
    fn falls_back_to_loginctl_session_then_user_and_rejects_unsafe_ids() {
        let mut sid_env = empty_env();
        sid_env.xdg_session_id = Some(String::from("2"));
        sid_env.user = Some(String::from("lesorius"));
        let sid_plan = resolve_logout_command(&sid_env, |_| false);
        assert_eq!(sid_plan.strategy, "loginctl_session");
        assert_eq!(sid_plan.program, "loginctl");
        assert_eq!(sid_plan.args, vec!["terminate-session", "2"]);

        let mut bad_sid_env = empty_env();
        bad_sid_env.xdg_session_id = Some(String::from("--force;rm"));
        bad_sid_env.user = Some(String::from("lesorius"));
        let user_plan = resolve_logout_command(&bad_sid_env, |_| false);
        assert_eq!(user_plan.strategy, "loginctl_user");
        assert_eq!(user_plan.args, vec!["terminate-user", "lesorius"]);

        let self_plan = resolve_logout_command(&empty_env(), |_| false);
        assert_eq!(self_plan.strategy, "loginctl_self");
        assert_eq!(self_plan.args, vec!["terminate-session", "self"]);
    }

    #[test]
    fn resolves_system_power_commands_with_systemctl_then_loginctl() {
        let suspend =
            resolve_system_power_command(SystemPowerActionKind::Suspend, |bin| bin == "systemctl");
        assert_eq!(
            suspend,
            Some(SystemPowerCommandPlan {
                verb: "suspend",
                program: String::from("systemctl"),
                args: vec![String::from("suspend")],
            })
        );

        let poweroff =
            resolve_system_power_command(SystemPowerActionKind::PowerOff, |bin| bin == "loginctl");
        assert_eq!(
            poweroff,
            Some(SystemPowerCommandPlan {
                verb: "poweroff",
                program: String::from("loginctl"),
                args: vec![String::from("poweroff")],
            })
        );

        let missing = resolve_system_power_command(SystemPowerActionKind::Reboot, |_| false);
        assert!(missing.is_none());
    }

    #[test]
    fn classifies_logind_can_power_replies() {
        assert!(classify_logind_can_reply(SystemPowerActionKind::PowerOff, "yes").is_ok());
        assert!(classify_logind_can_reply(SystemPowerActionKind::Reboot, "challenge").is_ok());
        let suspend_no = classify_logind_can_reply(SystemPowerActionKind::Suspend, "no");
        assert!(suspend_no.is_err());
        if let Err(reason) = suspend_no {
            assert!(reason.contains("suspend.target"));
        }
        assert!(classify_logind_can_reply(SystemPowerActionKind::PowerOff, "na").is_err());
    }
}
