use std::env;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use aether_protocol::{IpcEvent, IpcEventPayload};
use tokio::process::Command;
use tokio::time::timeout;
use tracing::{info, warn};

use super::{ServerContext, error_event};

const LOGOUT_COMMAND_TIMEOUT: Duration = Duration::from_secs(5);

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
            Some(error_event(
                rev,
                "logout_failed",
                if stderr.is_empty() {
                    format!("logout command '{}' failed", plan.program)
                } else {
                    stderr
                },
            ))
        }
        Ok(Err(err)) => {
            warn!(
                strategy = plan.strategy,
                program = %plan.program,
                error = %err,
                "failed to spawn logout command"
            );
            Some(error_event(
                rev,
                "logout_spawn_failed",
                format!("failed to execute '{}': {err}", plan.program),
            ))
        }
        Err(_) => {
            warn!(
                strategy = plan.strategy,
                program = %plan.program,
                "logout command timed out"
            );
            Some(error_event(
                rev,
                "logout_timeout",
                format!("logout command '{}' timed out", plan.program),
            ))
        }
    }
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
}
