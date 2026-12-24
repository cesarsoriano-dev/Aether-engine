use std::env;
use std::path::PathBuf;

use aether_protocol::{
    GAME_KEYBOARD_LOCK_ESCAPE_CHORD, GAME_KEYBOARD_LOCK_SUBMAP, KeyboardLayout, MonitorName,
    MonitorVrrMode, PointerAccelProfile, WindowId,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    FeatureToggle, SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;

const HYPRLAND_NAME: &str = "hyprland";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HyprlandPaths {
    pub command_socket: PathBuf,
    pub event_socket: PathBuf,
}

impl HyprlandPaths {
    pub fn from_env() -> Result<Self, CompositorError> {
        let runtime_dir = read_required_env("XDG_RUNTIME_DIR")?;
        let signature = read_required_env("HYPRLAND_INSTANCE_SIGNATURE")?;
        let base = PathBuf::from(runtime_dir).join("hypr").join(signature);
        Ok(Self {
            command_socket: base.join(".socket.sock"),
            event_socket: base.join(".socket2.sock"),
        })
    }

    #[must_use]
    pub const fn new(command_socket: PathBuf, event_socket: PathBuf) -> Self {
        Self {
            command_socket,
            event_socket,
        }
    }
}

pub struct HyprlandBackend {
    paths: HyprlandPaths,
    event_reader: Option<BufReader<UnixStream>>,
}

impl HyprlandBackend {
    pub fn from_env() -> Result<Self, CompositorError> {
        Ok(Self::from_paths(HyprlandPaths::from_env()?))
    }

    #[must_use]
    pub const fn from_paths(paths: HyprlandPaths) -> Self {
        Self {
            paths,
            event_reader: None,
        }
    }

    async fn send_command_payload(&self, payload: &str) -> Result<(), CompositorError> {
        let reply = self.query_command_raw(payload).await?;

        if reply.contains("err") && !reply.starts_with("ok") {
            return Err(CompositorError::ProtocolReply {
                compositor: HYPRLAND_NAME,
                detail: reply,
            });
        }

        Ok(())
    }

    async fn query_command_raw(&self, payload: &str) -> Result<String, CompositorError> {
        let mut stream = UnixStream::connect(&self.paths.command_socket)
            .await
            .map_err(|source| CompositorError::SocketIo {
                path: self.paths.command_socket.clone(),
                source,
            })?;

        stream
            .write_all(payload.as_bytes())
            .await
            .map_err(|source| CompositorError::SocketIo {
                path: self.paths.command_socket.clone(),
                source,
            })?;

        let mut reply = String::new();
        stream
            .read_to_string(&mut reply)
            .await
            .map_err(|source| CompositorError::SocketIo {
                path: self.paths.command_socket.clone(),
                source,
            })?;
        Ok(reply)
    }

    async fn ensure_event_reader(&mut self) -> Result<&mut BufReader<UnixStream>, CompositorError> {
        if self.event_reader.is_none() {
            let stream = UnixStream::connect(&self.paths.event_socket)
                .await
                .map_err(|source| CompositorError::SocketIo {
                    path: self.paths.event_socket.clone(),
                    source,
                })?;
            self.event_reader = Some(BufReader::new(stream));
        }

        self.event_reader
            .as_mut()
            .ok_or_else(|| CompositorError::ProtocolReply {
                compositor: HYPRLAND_NAME,
                detail: "event stream unavailable".to_owned(),
            })
    }
}

impl CompositorBackend for HyprlandBackend {
    fn name(&self) -> &'static str {
        HYPRLAND_NAME
    }

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            if batch.is_empty() {
                return Ok(());
            }
            let payload = format_hyprland_batch(batch);
            self.send_command_payload(&payload).await
        })
    }

    fn apply_surgical_rule<'a>(&'a self, rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::ApplySurgicalRule(rule.clone()));
            let payload = format_hyprland_batch(&batch);
            self.send_command_payload(&payload).await
        })
    }

    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SetKeyboardLayout(layout.clone()));
            let payload = format_hyprland_batch(&batch);
            self.send_command_payload(&payload).await
        })
    }

    fn set_pointer_accel<'a>(&'a self, profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SetPointerAccel(profile));
            let payload = format_hyprland_batch(&batch);
            self.send_command_payload(&payload).await
        })
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SwitchWorkspace(id));
            let payload = format_hyprland_batch(&batch);
            self.send_command_payload(&payload).await
        })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::MoveWindowToWorkspace(id));
            let payload = format_hyprland_batch(&batch);
            self.send_command_payload(&payload).await
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async move {
            let active_ws = self.query_command_raw("j/activeworkspace").await?;
            let workspaces = self.query_command_raw("j/workspaces").await?;
            let active_win = self.query_command_raw("j/activewindow").await.ok();
            Ok(parse_hyprland_workspace_snapshot(
                &active_ws,
                &workspaces,
                active_win.as_deref(),
            ))
        })
    }

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
        Some(Box::new(Self::from_paths(self.paths.clone())))
    }

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>> {
        Box::pin(async move {
            loop {
                let mut line = String::new();
                let event_socket = self.paths.event_socket.clone();
                let bytes_read = {
                    let reader = self.ensure_event_reader().await?;
                    reader.read_line(&mut line).await.map_err(|source| {
                        CompositorError::SocketIo {
                            path: event_socket,
                            source,
                        }
                    })?
                };

                if bytes_read == 0 {
                    self.event_reader = None;
                    return Ok(None);
                }

                if let Some(event) = parse_hyprland_event_line(&line)? {
                    return Ok(Some(event));
                }
            }
        })
    }

    fn supports_game_keyboard_lock(&self) -> bool {
        true
    }

    fn set_game_keyboard_lock<'a>(&'a self, enabled: bool) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            if enabled {
                let define_cmd = format!(
                    "eval hl.define_submap(\"{GAME_KEYBOARD_LOCK_SUBMAP}\", function() hl.bind(\"{GAME_KEYBOARD_LOCK_ESCAPE_CHORD}\", hl.dsp.submap(\"reset\")) end)"
                );
                self.send_command_payload(&define_cmd).await?;
                let enter_cmd =
                    format!("eval hl.dispatch(hl.dsp.submap(\"{GAME_KEYBOARD_LOCK_SUBMAP}\"))");
                self.send_command_payload(&enter_cmd).await
            } else {
                let reset_cmd = "eval hl.dispatch(hl.dsp.submap(\"reset\"))";
                match self.send_command_payload(reset_cmd).await {
                    Ok(()) => Ok(()),
                    Err(_) => self.send_command_payload("dispatch submap reset").await,
                }
            }
        })
    }

    fn apply_gaming_display_overrides<'a>(
        &'a self,
        vrr_mode: Option<MonitorVrrMode>,
        allow_tearing: Option<bool>,
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            if vrr_mode.is_none() && allow_tearing.is_none() {
                return Ok(());
            }
            let mut misc_fields = Vec::new();
            let mut general_fields = Vec::new();
            if let Some(vrr) = vrr_mode {
                misc_fields.push(format!("vrr = {}", vrr.as_compositor_value()));
            }
            if let Some(tearing) = allow_tearing {
                general_fields.push(format!("allow_tearing = {tearing}"));
            }
            let mut sections = Vec::new();
            if !misc_fields.is_empty() {
                sections.push(format!("misc = {{ {} }}", misc_fields.join(", ")));
            }
            if !general_fields.is_empty() {
                sections.push(format!("general = {{ {} }}", general_fields.join(", ")));
            }
            let lua_payload = format!("eval hl.config({{ {} }})", sections.join(", "));
            if self.send_command_payload(&lua_payload).await.is_ok() {
                return Ok(());
            }
            let mut legacy = Vec::new();
            if let Some(vrr) = vrr_mode {
                legacy.push(format!("keyword misc:vrr {}", vrr.as_compositor_value()));
            }
            if let Some(tearing) = allow_tearing {
                legacy.push(format!("keyword general:allow_tearing {tearing}"));
            }
            let batch_payload = format!("[[BATCH]]{}", legacy.join(";"));
            self.send_command_payload(&batch_payload).await
        })
    }

    fn query_gaming_display_baseline<'a>(
        &'a self,
    ) -> BackendFuture<'a, (Option<MonitorVrrMode>, Option<bool>)> {
        Box::pin(async move {
            let vrr = self
                .query_command_raw("j/getoption misc:vrr")
                .await
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .and_then(|val| val.get("int").and_then(serde_json::Value::as_i64))
                .map(MonitorVrrMode::from_compositor_value);
            let tearing = self
                .query_command_raw("j/getoption general:allow_tearing")
                .await
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .and_then(|val| val.get("bool").and_then(serde_json::Value::as_bool));
            Ok((vrr, tearing))
        })
    }

    fn query_active_window_pid<'a>(&'a self) -> BackendFuture<'a, Option<u32>> {
        Box::pin(async move {
            let Ok(raw) = self.query_command_raw("j/activewindow").await else {
                return Ok(None);
            };
            let pid = serde_json::from_str::<serde_json::Value>(&raw)
                .ok()
                .and_then(|val| val.get("pid").and_then(serde_json::Value::as_u64))
                .and_then(|p| u32::try_from(p).ok())
                .filter(|&p| p > 0);
            Ok(pid)
        })
    }

    fn query_current_submap<'a>(&'a self) -> BackendFuture<'a, Option<String>> {
        Box::pin(async move {
            let Ok(raw) = self.query_command_raw("submap").await else {
                return Ok(None);
            };
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("default") {
                Ok(Some(String::new()))
            } else if trimmed.eq_ignore_ascii_case("unknown request") {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_owned()))
            }
        })
    }
}

#[must_use]
pub fn format_hyprland_batch(batch: &CompositorBatch) -> String {
    let mut commands = Vec::new();
    for action in batch.actions() {
        append_action_commands(&mut commands, action);
    }

    if commands.is_empty() {
        return String::new();
    }

    format!("[[BATCH]] {}", commands.join("; "))
}

pub fn parse_hyprland_event_line(line: &str) -> Result<Option<CompositorEvent>, CompositorError> {
    let trimmed = line.trim();
    let Some((event_name, payload)) = trimmed.split_once(">>") else {
        return Ok(None);
    };

    match event_name {
        "openwindow" => parse_open_window(payload).map(Some),
        "closewindow" => Ok(Some(CompositorEvent::WindowClosed {
            window_id: WindowId::new(format_hypr_address(payload))?,
        })),
        "activewindow" => Ok(Some(parse_active_window_event(payload))),
        "activewindowv2" if !payload.is_empty() => Ok(Some(CompositorEvent::WindowFocused {
            window_id: WindowId::new(format_hypr_address(payload))?,
        })),
        "workspace" => {
            Ok(parse_positive_u32(payload).map(|id| CompositorEvent::WorkspaceFocused { id }))
        }
        "workspacev2" => {
            Ok(parse_first_csv_u32(payload).map(|id| CompositorEvent::WorkspaceFocused { id }))
        }
        "focusedmon" => {
            Ok(parse_second_csv_u32(payload).map(|id| CompositorEvent::WorkspaceFocused { id }))
        }
        "createworkspace" => {
            Ok(parse_positive_u32(payload).map(|id| CompositorEvent::WorkspaceCreated { id }))
        }
        "createworkspacev2" => {
            Ok(parse_first_csv_u32(payload).map(|id| CompositorEvent::WorkspaceCreated { id }))
        }
        "destroyworkspace" => {
            Ok(parse_positive_u32(payload).map(|id| CompositorEvent::WorkspaceDestroyed { id }))
        }
        "destroyworkspacev2" => {
            Ok(parse_first_csv_u32(payload).map(|id| CompositorEvent::WorkspaceDestroyed { id }))
        }
        "movewindow" | "movewindowv2" => {
            Ok(parse_second_csv_u32(payload)
                .map(|id| CompositorEvent::WindowMovedToWorkspace { id }))
        }
        "monitoradded" => Ok(Some(CompositorEvent::MonitorAdded {
            monitor: MonitorName::new(payload)?,
        })),
        "monitorremoved" => Ok(Some(CompositorEvent::MonitorRemoved {
            monitor: MonitorName::new(payload)?,
        })),
        "submap" => Ok(Some(CompositorEvent::SubmapChanged {
            name: payload.to_owned(),
        })),
        _ => Ok(None),
    }
}

#[must_use]
pub fn parse_hyprland_workspace_snapshot(
    active_workspace_json: &str,
    workspaces_json: &str,
    active_window_json: Option<&str>,
) -> Option<WorkspaceSnapshot> {
    let active_val: serde_json::Value = serde_json::from_str(active_workspace_json).ok()?;
    let active_id = active_val
        .get("id")
        .and_then(serde_json::Value::as_i64)
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id > 0)
        .unwrap_or(1);

    let mut occupied: Vec<u32> = serde_json::from_str::<serde_json::Value>(workspaces_json)
        .ok()
        .and_then(|val| val.as_array().cloned())
        .map(|items| {
            items
                .into_iter()
                .filter_map(|item| {
                    let id = item.get("id").and_then(serde_json::Value::as_i64)?;
                    let windows = item
                        .get("windows")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(1);
                    if id > 0 && windows > 0 {
                        u32::try_from(id).ok()
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    if !occupied.contains(&active_id) {
        occupied.push(active_id);
    }
    occupied.sort_unstable();
    occupied.dedup();

    let active_window_class = active_window_json
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
        .and_then(|val| {
            val.get("class")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_owned)
        });

    Some(WorkspaceSnapshot {
        active_workspace: active_id,
        occupied_workspaces: occupied,
        active_window_class,
    })
}

fn append_action_commands(commands: &mut Vec<String>, action: &CompositorAction) {
    match action {
        CompositorAction::ApplyGeometry(geometry) => {
            commands.push(format!("keyword decoration:rounding {}", geometry.rounding));
            commands.push(format!(
                "keyword general:border_size {}",
                geometry.border_size
            ));
            commands.push(format!("keyword general:gaps_in {}", geometry.gaps_in));
            commands.push(format!("keyword general:gaps_out {}", geometry.gaps_out));
        }
        CompositorAction::ApplyEffects(effects) => {
            let blur_flag = if effects.blur_enabled {
                "true"
            } else {
                "false"
            };
            commands.push(format!("keyword decoration:blur:enabled {blur_flag}"));
            commands.push(format!(
                "keyword decoration:blur:size {}",
                effects.blur_size
            ));
            commands.push(format!(
                "keyword decoration:blur:passes {}",
                effects.blur_passes
            ));
        }
        CompositorAction::SetActiveBorderColor(color) => {
            let rgb_hex = color.as_str().trim_start_matches('#');
            commands.push(format!("keyword general:col.active_border rgb({rgb_hex})"));
        }
        CompositorAction::SetKeyboardLayout(layout) => {
            commands.push(format!("keyword input:kb_layout {}", layout.as_str()));
        }
        CompositorAction::SetPointerAccel(profile) => {
            commands.push(format!(
                "keyword input:accel_profile {}",
                profile.as_compositor_token()
            ));
        }
        CompositorAction::SwitchWorkspace(id) => {
            commands.push(format!("dispatch workspace {id}"));
        }
        CompositorAction::MoveWindowToWorkspace(id) => {
            commands.push(format!("dispatch movetoworkspace {id}"));
        }
        CompositorAction::ApplySurgicalRule(rule) => {
            append_surgical_rule_commands(commands, rule);
        }
    }
}

fn append_surgical_rule_commands(commands: &mut Vec<String>, rule: &SurgicalWindowRule) {
    let target = format!("address:{}", rule.window_id.as_str());

    if let Some(color) = &rule.border_color {
        let rgb_hex = color.as_str().trim_start_matches('#');
        commands.push(format!(
            "dispatch setprop {target} activebordercolor rgb({rgb_hex})"
        ));
    }
    if let Some(FeatureToggle::Enabled) = rule.floating_centered {
        commands.push(format!("dispatch setfloating {target}"));
        commands.push("dispatch centerwindow".to_owned());
    }
    if let Some(opacity) = rule.opacity_override {
        commands.push(format!("dispatch setprop {target} alpha {opacity:.2}"));
    }
    if let Some(blur) = rule.blur_override {
        let flag = toggle_as_digit(blur);
        commands.push(format!("dispatch setprop {target} noblur {flag}"));
    }
    if let Some(tearing) = rule.tearing_override {
        let flag = match tearing {
            FeatureToggle::Enabled => 1,
            FeatureToggle::Disabled => 0,
        };
        commands.push(format!("dispatch setprop {target} immediate {flag}"));
    }
}

fn toggle_as_digit(toggle: FeatureToggle) -> u8 {
    match toggle {
        FeatureToggle::Enabled => 0,
        FeatureToggle::Disabled => 1,
    }
}

fn parse_open_window(payload: &str) -> Result<CompositorEvent, CompositorError> {
    let mut parts = payload.splitn(4, ',');
    let address = parts
        .next()
        .ok_or_else(|| CompositorError::InvalidEventLine {
            compositor: HYPRLAND_NAME,
            line: payload.to_owned(),
        })?;
    let _workspace = parts.next();
    let class = parts.next().unwrap_or_default().to_owned();
    let title = parts.next().unwrap_or_default().to_owned();

    Ok(CompositorEvent::WindowOpened {
        window_id: WindowId::new(format_hypr_address(address))?,
        class,
        title,
    })
}

fn format_hypr_address(raw: &str) -> String {
    if raw.starts_with("0x") {
        raw.to_owned()
    } else {
        format!("0x{raw}")
    }
}

fn read_required_env(name: &'static str) -> Result<String, CompositorError> {
    env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or(CompositorError::MissingEnvironment(name))
}

fn parse_active_window_event(payload: &str) -> CompositorEvent {
    let (raw_class, raw_title) = payload.split_once(',').unwrap_or((payload, ""));
    let class = raw_class.trim();
    CompositorEvent::ActiveWindowChanged {
        class: (!class.is_empty()).then(|| class.to_owned()),
        title: raw_title.to_owned(),
    }
}

fn parse_positive_u32(raw: &str) -> Option<u32> {
    raw.trim().parse::<u32>().ok().filter(|id| *id > 0)
}

fn parse_first_csv_u32(payload: &str) -> Option<u32> {
    payload.split(',').next().and_then(parse_positive_u32)
}

fn parse_second_csv_u32(payload: &str) -> Option<u32> {
    payload.split(',').nth(1).and_then(parse_positive_u32)
}

#[cfg(test)]
mod submap_event_tests {
    use super::*;

    #[test]
    fn parses_hyprland_submap_events() -> Result<(), CompositorError> {
        assert_eq!(
            parse_hyprland_event_line("submap>>aether_game_lock\n")?,
            Some(CompositorEvent::SubmapChanged {
                name: "aether_game_lock".to_owned()
            })
        );
        assert_eq!(
            parse_hyprland_event_line("submap>>\n")?,
            Some(CompositorEvent::SubmapChanged {
                name: String::new()
            })
        );
        Ok(())
    }
}
