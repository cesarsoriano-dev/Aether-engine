use std::env;
use std::path::PathBuf;

use aether_protocol::{
    GAME_KEYBOARD_LOCK_ESCAPE_CHORD, GAME_KEYBOARD_LOCK_SUBMAP, KeyboardLayout, MonitorName,
    MonitorProfileOutputRule, MonitorVrrMode, PointerAccelProfile, WindowId,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    FeatureToggle, MonitorTopologyEntry, SurgicalWindowRule, WorkspaceSnapshot,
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
            let lua_payload = format_hyprland_switch_workspace_lua(id);
            if self.send_command_payload(&lua_payload).await.is_ok() {
                return Ok(());
            }
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SwitchWorkspace(id));
            let payload = format_hyprland_batch(&batch);
            self.send_command_payload(&payload).await
        })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let lua_payload = format_hyprland_move_window_to_workspace_lua(id);
            if self.send_command_payload(&lua_payload).await.is_ok() {
                return Ok(());
            }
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

    fn supports_presentation_mirror(&self) -> bool {
        true
    }

    fn query_monitor_topology<'a>(&'a self) -> BackendFuture<'a, Vec<MonitorTopologyEntry>> {
        Box::pin(async move {
            let raw = self.query_command_raw("j/monitors").await?;
            parse_hyprland_monitors_json(&raw)
        })
    }

    fn apply_monitor_outputs<'a>(
        &'a self,
        outputs: &'a [MonitorProfileOutputRule],
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            if outputs.is_empty() {
                return Ok(());
            }
            for output in outputs {
                let lua_cmd = format_hyprland_monitor_lua(output);
                if self.send_command_payload(&lua_cmd).await.is_ok() {
                    continue;
                }
                let legacy_cmd = format_hyprland_monitor_legacy(output);
                self.send_command_payload(&legacy_cmd).await?;
            }
            Ok(())
        })
    }

    fn supports_scratchpads_and_pip(&self) -> bool {
        true
    }

    fn query_clients<'a>(&'a self) -> BackendFuture<'a, Vec<crate::backend::CompositorWindowInfo>> {
        Box::pin(async move {
            let raw = self.query_command_raw("j/clients").await?;
            parse_hyprland_clients_json(&raw)
        })
    }

    fn query_active_window<'a>(
        &'a self,
    ) -> BackendFuture<'a, Option<crate::backend::CompositorWindowInfo>> {
        Box::pin(async move {
            let raw = self.query_command_raw("j/activewindow").await?;
            parse_hyprland_active_window_json(&raw)
        })
    }

    fn query_active_monitor_workarea<'a>(
        &'a self,
    ) -> BackendFuture<'a, crate::backend::CompositorWorkarea> {
        Box::pin(async move {
            let raw = self.query_command_raw("j/monitors").await?;
            parse_hyprland_workarea_json(&raw)
        })
    }

    fn toggle_special_workspace<'a>(&'a self, slug: &'a str) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let clean = sanitize_lua_string(slug);
            let lua = format!("eval hl.dispatch(hl.dsp.workspace.toggle_special(\"{clean}\"))");
            if self.send_command_payload(&lua).await.is_ok() {
                return Ok(());
            }
            let legacy = format!("dispatch togglespecialworkspace {clean}");
            self.send_command_payload(&legacy).await
        })
    }

    fn set_window_floating<'a>(
        &'a self,
        address: &'a str,
        floating: bool,
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let target = format!("address:{}", sanitize_lua_string(address));
            let action = if floating { "set" } else { "unset" };
            let lua = format!(
                "eval hl.dispatch(hl.dsp.window.float({{ window = \"{target}\", action = \"{action}\" }}))"
            );
            if self.send_command_payload(&lua).await.is_ok() {
                return Ok(());
            }
            let legacy_verb = if floating { "setfloating" } else { "settiled" };
            let legacy = format!("dispatch {legacy_verb} {target}");
            self.send_command_payload(&legacy).await
        })
    }

    fn set_window_pinned<'a>(&'a self, address: &'a str, pinned: bool) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let current = self.query_clients().await.unwrap_or_default();
            if let Some(win) = current.iter().find(|w| w.address == address)
                && win.pinned == pinned
            {
                return Ok(());
            }
            let target = format!("address:{}", sanitize_lua_string(address));
            let action = if pinned { "set" } else { "unset" };
            let lua = format!(
                "eval hl.dispatch(hl.dsp.window.pin({{ window = \"{target}\", action = \"{action}\" }}))"
            );
            if self.send_command_payload(&lua).await.is_ok() {
                return Ok(());
            }
            let legacy = format!("dispatch pin {target}");
            self.send_command_payload(&legacy).await
        })
    }

    fn apply_window_geometry<'a>(
        &'a self,
        address: &'a str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let target = format!("address:{}", sanitize_lua_string(address));
            let resize_lua = format!(
                "eval hl.dispatch(hl.dsp.window.resize({{ window = \"{target}\", x = {width}, y = {height} }}))"
            );
            let move_lua = format!(
                "eval hl.dispatch(hl.dsp.window.move({{ window = \"{target}\", x = {x}, y = {y}, relative = false }}))"
            );
            if self.send_command_payload(&resize_lua).await.is_ok()
                && self.send_command_payload(&move_lua).await.is_ok()
            {
                return Ok(());
            }
            let resize_legacy =
                format!("dispatch resizewindowpixel exact {width} {height},{target}");
            let move_legacy = format!("dispatch movewindowpixel exact {x} {y},{target}");
            self.send_command_payload(&resize_legacy).await?;
            self.send_command_payload(&move_legacy).await
        })
    }

    fn set_window_border_color<'a>(
        &'a self,
        address: &'a str,
        rgb_hex: &'a str,
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let target = format!("address:{}", sanitize_lua_string(address));
            let clean_hex: String = rgb_hex
                .trim_start_matches('#')
                .chars()
                .filter(char::is_ascii_hexdigit)
                .take(6)
                .collect();
            if clean_hex.len() != 6 {
                return Ok(());
            }
            let lua = format!(
                "eval hl.dispatch(hl.dsp.window.set_prop({{ window = \"{target}\", prop = \"activebordercolor\", value = \"rgb({clean_hex})\" }}))"
            );
            if self.send_command_payload(&lua).await.is_ok() {
                return Ok(());
            }
            let legacy = format!("dispatch setprop {target} activebordercolor rgb({clean_hex})");
            self.send_command_payload(&legacy).await
        })
    }

    fn query_blur_capability<'a>(&'a self) -> BackendFuture<'a, (bool, bool)> {
        Box::pin(async move {
            let Ok(raw) = self
                .query_command_raw("j/getoption decoration:blur:enabled")
                .await
            else {
                return Ok((true, true));
            };
            let enabled = serde_json::from_str::<serde_json::Value>(&raw)
                .ok()
                .and_then(|v| {
                    v.get("bool")
                        .and_then(serde_json::Value::as_bool)
                        .or_else(|| {
                            v.get("int")
                                .and_then(serde_json::Value::as_i64)
                                .map(|i| i != 0)
                        })
                })
                .unwrap_or(true);
            Ok((true, enabled))
        })
    }
}

fn parse_window_value(v: &serde_json::Value) -> Option<crate::backend::CompositorWindowInfo> {
    let address = v.get("address")?.as_str()?.trim();
    if address.is_empty() {
        return None;
    }
    let at = v.get("at").and_then(|a| a.as_array());
    let size = v.get("size").and_then(|a| a.as_array());
    let ws = v
        .get("workspace")
        .and_then(|w| w.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("")
        .to_owned();
    Some(crate::backend::CompositorWindowInfo {
        address: address.to_owned(),
        window_class: v
            .get("class")
            .and_then(|c| c.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        title: v
            .get("title")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_owned(),
        workspace: ws,
        floating: v
            .get("floating")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        pinned: v
            .get("pinned")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        x: at
            .and_then(|a| a.first())
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
        y: at
            .and_then(|a| a.get(1))
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
        width: size
            .and_then(|a| a.first())
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
        height: size
            .and_then(|a| a.get(1))
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
    })
}

fn parse_hyprland_clients_json(
    raw: &str,
) -> Result<Vec<crate::backend::CompositorWindowInfo>, CompositorError> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| CompositorError::ProtocolReply {
            compositor: "hyprland",
            detail: format!("invalid clients JSON: {err}"),
        })?;
    let mut out = Vec::new();
    if let Some(arr) = val.as_array() {
        for item in arr {
            if let Some(info) = parse_window_value(item) {
                out.push(info);
            }
        }
    }
    Ok(out)
}

fn parse_hyprland_active_window_json(
    raw: &str,
) -> Result<Option<crate::backend::CompositorWindowInfo>, CompositorError> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| CompositorError::ProtocolReply {
            compositor: "hyprland",
            detail: format!("invalid activewindow JSON: {err}"),
        })?;
    Ok(parse_window_value(&val))
}

fn parse_hyprland_workarea_json(
    raw: &str,
) -> Result<crate::backend::CompositorWorkarea, CompositorError> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| CompositorError::ProtocolReply {
            compositor: "hyprland",
            detail: format!("invalid monitors JSON: {err}"),
        })?;
    let arr = val
        .as_array()
        .ok_or_else(|| CompositorError::ProtocolReply {
            compositor: "hyprland",
            detail: "monitors JSON was not an array".to_owned(),
        })?;
    let chosen = arr
        .iter()
        .find(|m| m.get("focused").and_then(serde_json::Value::as_bool) == Some(true))
        .or_else(|| arr.first())
        .ok_or_else(|| CompositorError::ProtocolReply {
            compositor: "hyprland",
            detail: "no monitors reported".to_owned(),
        })?;
    let res = chosen.get("reserved").and_then(|r| r.as_array());
    Ok(crate::backend::CompositorWorkarea {
        x: chosen
            .get("x")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
        y: chosen
            .get("y")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
        width: chosen
            .get("width")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(1920) as i32,
        height: chosen
            .get("height")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(1080) as i32,
        reserved_left: res
            .and_then(|a| a.first())
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
        reserved_top: res
            .and_then(|a| a.get(1))
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
        reserved_right: res
            .and_then(|a| a.get(2))
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
        reserved_bottom: res
            .and_then(|a| a.get(3))
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0) as i32,
    })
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
        "activespecial" | "activespecialv2" => Ok(Some(parse_active_special_event(payload))),
        _ => Ok(None),
    }
}

#[must_use]
pub fn parse_active_special_event(payload: &str) -> CompositorEvent {
    let raw = payload.split(',').next().unwrap_or_default().trim();
    let cleaned = raw.strip_prefix("special:").unwrap_or(raw).trim();
    let name = if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_owned())
    };
    CompositorEvent::SpecialWorkspaceChanged { name }
}

#[must_use]
pub fn parse_hyprland_special_workspace_counts(workspaces_json: &str) -> (Option<String>, u16) {
    let Ok(serde_json::Value::Array(items)) =
        serde_json::from_str::<serde_json::Value>(workspaces_json)
    else {
        return (None, 0);
    };
    let mut name: Option<String> = None;
    let mut total: u16 = 0;
    for item in items {
        let id = item
            .get("id")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0);
        let raw_name = item
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        if id >= 0 && !raw_name.starts_with("special:") {
            continue;
        }
        let windows = item
            .get("windows")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u16::try_from(v).ok())
            .unwrap_or(0);
        if windows == 0 {
            continue;
        }
        total = total.saturating_add(windows);
        if name.is_none() {
            let trimmed = raw_name.strip_prefix("special:").unwrap_or(raw_name).trim();
            if !trimmed.is_empty() {
                name = Some(trimmed.to_owned());
            }
        }
    }
    (name, total)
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

fn parse_monitor_vrr_field(val: &serde_json::Value) -> MonitorVrrMode {
    match val.get("vrr") {
        Some(serde_json::Value::Bool(true)) => MonitorVrrMode::On,
        Some(serde_json::Value::Number(n)) => {
            MonitorVrrMode::from_compositor_value(n.as_i64().unwrap_or(0))
        }
        _ => MonitorVrrMode::Off,
    }
}

fn rounded_scaled_u32(value: f64, factor: f64, min: f64, max: f64) -> Option<u32> {
    let clamped = value.clamp(min, max);
    format!("{:.0}", clamped * factor).parse::<u32>().ok()
}

fn parse_single_hyprland_monitor(item: &serde_json::Value) -> Option<MonitorTopologyEntry> {
    let connector = item
        .get("name")
        .and_then(serde_json::Value::as_str)?
        .trim()
        .to_owned();
    if connector.is_empty() {
        return None;
    }
    let make = item
        .get("make")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    let model = item
        .get("model")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    let serial = item
        .get("serial")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    let width = item
        .get("width")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let height = item
        .get("height")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let hz = item
        .get("refreshRate")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(60.0);
    let refresh_rate_mhz = rounded_scaled_u32(hz, 1000.0, 1.0, 1000.0).unwrap_or(60_000);
    let scale = item
        .get("scale")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(1.0);
    let scale_hundredths = rounded_scaled_u32(scale, 100.0, 0.25, 10.0)
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(100);
    let x = item
        .get("x")
        .and_then(serde_json::Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0);
    let y = item
        .get("y")
        .and_then(serde_json::Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0);
    let disabled = item
        .get("disabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let mirror_of = item
        .get("mirrorOf")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none"))
        .map(str::to_owned);
    let vrr_mode = parse_monitor_vrr_field(item);

    Some(MonitorTopologyEntry {
        connector: connector.clone(),
        make,
        model,
        serial,
        output: MonitorProfileOutputRule {
            connector,
            width,
            height,
            refresh_rate_mhz,
            scale_hundredths,
            x,
            y,
            enabled: !disabled,
            vrr_mode,
            mirror_of,
        },
    })
}

pub fn parse_hyprland_monitors_json(
    raw: &str,
) -> Result<Vec<MonitorTopologyEntry>, CompositorError> {
    let parsed: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| CompositorError::ProtocolReply {
            compositor: HYPRLAND_NAME,
            detail: format!("invalid monitors JSON: {err}"),
        })?;
    let Some(items) = parsed.as_array() else {
        return Err(CompositorError::ProtocolReply {
            compositor: HYPRLAND_NAME,
            detail: "expected JSON array for monitors".to_owned(),
        });
    };
    Ok(items
        .iter()
        .filter_map(parse_single_hyprland_monitor)
        .collect())
}

fn sanitize_lua_string(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect()
}

#[must_use]
pub fn format_hyprland_monitor_lua(output: &MonitorProfileOutputRule) -> String {
    let connector = sanitize_lua_string(&output.connector);
    if !output.enabled {
        return format!("eval hl.monitor({{ output = \"{connector}\", disabled = true }})");
    }
    let hz_tenths = output.refresh_rate_mhz / 100;
    let hz_whole = hz_tenths / 10;
    let hz_frac = hz_tenths % 10;
    let scale_whole = output.scale_hundredths / 100;
    let scale_frac = output.scale_hundredths % 100;
    let mut fields = vec![
        format!("output = \"{connector}\""),
        format!(
            "mode = \"{}x{}@{hz_whole}.{hz_frac}\"",
            output.width, output.height
        ),
        format!("position = \"{}x{}\"", output.x, output.y),
        format!("scale = {scale_whole}.{scale_frac:02}"),
        format!("vrr = {}", output.vrr_mode.as_compositor_value()),
    ];
    if let Some(ref primary) = output.mirror_of {
        let clean_primary = sanitize_lua_string(primary);
        if !clean_primary.is_empty() {
            fields.push(format!("mirror = \"{clean_primary}\""));
        }
    }
    format!("eval hl.monitor({{ {} }})", fields.join(", "))
}

#[must_use]
pub fn format_hyprland_monitor_legacy(output: &MonitorProfileOutputRule) -> String {
    let connector = sanitize_lua_string(&output.connector);
    if !output.enabled {
        return format!("keyword monitor {connector},disable");
    }
    let hz_tenths = output.refresh_rate_mhz / 100;
    let hz_whole = hz_tenths / 10;
    let hz_frac = hz_tenths % 10;
    let scale_whole = output.scale_hundredths / 100;
    let scale_frac = output.scale_hundredths % 100;
    let mut rule = format!(
        "keyword monitor {connector},{}x{}@{hz_whole}.{hz_frac},{}x{},{scale_whole}.{scale_frac:02}",
        output.width, output.height, output.x, output.y
    );
    if let Some(ref primary) = output.mirror_of {
        let clean_primary = sanitize_lua_string(primary);
        if !clean_primary.is_empty() {
            rule.push_str(",mirror,");
            rule.push_str(&clean_primary);
        }
    }
    rule.push_str(",vrr,");
    rule.push_str(&output.vrr_mode.as_compositor_value().to_string());
    rule
}

fn format_hyprland_switch_workspace_lua(id: u32) -> String {
    format!("eval hl.dispatch(hl.dsp.focus({{ workspace = {id} }}))")
}

fn format_hyprland_move_window_to_workspace_lua(id: u32) -> String {
    format!("eval hl.dispatch(hl.dsp.window.move({{ workspace = {id} }}))")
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

    #[test]
    fn parses_hyprland_activespecial_events_and_counts() -> Result<(), CompositorError> {
        assert_eq!(
            parse_hyprland_event_line("activespecial>>special:magic,DP-1\n")?,
            Some(CompositorEvent::SpecialWorkspaceChanged {
                name: Some("magic".to_owned())
            })
        );
        assert_eq!(
            parse_hyprland_event_line("activespecialv2>>scratch,eDP-1\n")?,
            Some(CompositorEvent::SpecialWorkspaceChanged {
                name: Some("scratch".to_owned())
            })
        );
        assert_eq!(
            parse_hyprland_event_line("activespecial>>,DP-1\n")?,
            Some(CompositorEvent::SpecialWorkspaceChanged { name: None })
        );
        let ws_json =
            r#"[{"id":1,"name":"1","windows":2},{"id":-99,"name":"special:magic","windows":3}]"#;
        let (name, count) = parse_hyprland_special_workspace_counts(ws_json);
        assert_eq!(name.as_deref(), Some("magic"));
        assert_eq!(count, 3);
        Ok(())
    }

    #[test]
    fn parses_hyprland_monitors_json_and_formats_rules() -> Result<(), CompositorError> {
        let sample = r#"[
            {
                "name": "eDP-1",
                "make": "BOE",
                "model": "0x0C29",
                "serial": "0x00000067",
                "width": 1920,
                "height": 1080,
                "refreshRate": 144.002,
                "scale": 1,
                "x": 0,
                "y": 0,
                "disabled": false,
                "mirrorOf": "none",
                "vrr": false
            },
            {
                "name": "HDMI-A-1",
                "make": "LG",
                "model": "C2",
                "serial": "SER-1",
                "width": 2560,
                "height": 1440,
                "refreshRate": 60.0,
                "scale": 1.25,
                "x": 1920,
                "y": 0,
                "disabled": false,
                "mirrorOf": "eDP-1",
                "vrr": 2
            }
        ]"#;
        let entries = parse_hyprland_monitors_json(sample)?;
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].make, "BOE");
        assert_eq!(entries[0].output.refresh_rate_mhz, 144_002);
        assert_eq!(entries[0].output.mirror_of, None);
        assert_eq!(entries[1].output.scale_hundredths, 125);
        assert_eq!(entries[1].output.mirror_of.as_deref(), Some("eDP-1"));
        assert_eq!(entries[1].output.vrr_mode, MonitorVrrMode::FullscreenOnly);

        let lua_mirror = format_hyprland_monitor_lua(&entries[1].output);
        assert!(lua_mirror.contains("output = \"HDMI-A-1\""));
        assert!(lua_mirror.contains("mode = \"2560x1440@60.0\""));
        assert!(lua_mirror.contains("scale = 1.25"));
        assert!(lua_mirror.contains("mirror = \"eDP-1\""));
        assert!(lua_mirror.contains("vrr = 2"));

        let legacy = format_hyprland_monitor_legacy(&entries[1].output);
        assert!(
            legacy
                .contains("keyword monitor HDMI-A-1,2560x1440@60.0,1920x0,1.25,mirror,eDP-1,vrr,2")
        );
        Ok(())
    }

    #[test]
    fn formats_lua_workspace_dispatch_commands() {
        assert_eq!(
            format_hyprland_switch_workspace_lua(11),
            "eval hl.dispatch(hl.dsp.focus({ workspace = 11 }))"
        );
        assert_eq!(
            format_hyprland_move_window_to_workspace_lua(20),
            "eval hl.dispatch(hl.dsp.window.move({ workspace = 20 }))"
        );
    }
}
