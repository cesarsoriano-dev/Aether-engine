use std::env;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use aether_protocol::{KeyboardLayout, MonitorName, NiriAction, PointerAccelProfile, WindowId};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    FeatureToggle, SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;
use crate::niri_kdl::{
    NiriKdlState, NiriThemeTokens, default_niri_kdl_path, write_niri_kdl_atomic,
};

const NIRI_NAME: &str = "niri";
const NIRI_SOCKET_ENV: &str = "NIRI_SOCKET";

pub struct NiriBackend {
    socket_path: PathBuf,
    kdl_path: Option<PathBuf>,
    kdl_state: Mutex<NiriKdlState>,
    blur_enabled: AtomicBool,
    event_reader: Option<BufReader<UnixStream>>,
}

impl NiriBackend {
    pub fn from_env() -> Result<Self, CompositorError> {
        let raw = env::var(NIRI_SOCKET_ENV)
            .ok()
            .filter(|value| !value.is_empty())
            .ok_or(CompositorError::MissingEnvironment(NIRI_SOCKET_ENV))?;
        Ok(Self {
            socket_path: PathBuf::from(raw),
            kdl_path: default_niri_kdl_path(),
            kdl_state: Mutex::new(NiriKdlState::new()),
            blur_enabled: AtomicBool::new(false),
            event_reader: None,
        })
    }

    #[must_use]
    pub const fn from_socket_path(socket_path: PathBuf) -> Self {
        Self {
            socket_path,
            kdl_path: None,
            kdl_state: Mutex::new(NiriKdlState::new()),
            blur_enabled: AtomicBool::new(false),
            event_reader: None,
        }
    }

    #[must_use]
    pub const fn with_kdl_path(socket_path: PathBuf, kdl_path: PathBuf) -> Self {
        Self {
            socket_path,
            kdl_path: Some(kdl_path),
            kdl_state: Mutex::new(NiriKdlState::new()),
            blur_enabled: AtomicBool::new(false),
            event_reader: None,
        }
    }

    #[must_use]
    pub fn kdl_path(&self) -> Option<&Path> {
        self.kdl_path.as_deref()
    }

    fn persist_kdl_for_batch(&self, batch: &CompositorBatch) -> Result<bool, CompositorError> {
        let mut guard = self
            .kdl_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut mutated = false;
        for action in batch.actions() {
            if guard.apply_action(action) {
                mutated = true;
            }
        }
        let blur_on = guard.effective_blur_enabled();
        self.blur_enabled.store(blur_on, Ordering::Relaxed);
        let wrote = match &self.kdl_path {
            Some(path) if mutated || !path.is_file() => {
                write_niri_kdl_atomic(path, &guard)?;
                true
            }
            _ => false,
        };
        Ok(mutated || wrote)
    }

    fn persist_kdl_for_theme(
        &self,
        tokens: &NiriThemeTokens,
        batch: &CompositorBatch,
    ) -> Result<bool, CompositorError> {
        let mut guard = self
            .kdl_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut mutated = guard.apply_theme_tokens(tokens);
        for action in batch.actions() {
            if guard.apply_action(action) {
                mutated = true;
            }
        }
        let blur_on = guard.effective_blur_enabled();
        self.blur_enabled.store(blur_on, Ordering::Relaxed);
        let wrote = match &self.kdl_path {
            Some(path) if mutated || !path.is_file() => {
                write_niri_kdl_atomic(path, &guard)?;
                true
            }
            _ => false,
        };
        Ok(mutated || wrote)
    }

    pub fn ensure_kdl_file_exists(&self) -> Result<bool, CompositorError> {
        let Some(path) = &self.kdl_path else {
            return Ok(false);
        };
        let guard = self
            .kdl_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::niri_kdl::ensure_niri_kdl_materialized(path, &guard)
    }

    async fn query_json_line(&self, line: &str) -> Result<String, CompositorError> {
        let mut stream = UnixStream::connect(&self.socket_path)
            .await
            .map_err(|source| CompositorError::SocketIo {
                path: self.socket_path.clone(),
                source,
            })?;

        stream
            .write_all(line.as_bytes())
            .await
            .map_err(|source| CompositorError::SocketIo {
                path: self.socket_path.clone(),
                source,
            })?;

        let mut reader = BufReader::new(stream);
        let mut reply = String::new();
        reader
            .read_line(&mut reply)
            .await
            .map_err(|source| CompositorError::SocketIo {
                path: self.socket_path.clone(),
                source,
            })?;

        if reply.contains("\"Err\"") {
            return Err(CompositorError::ProtocolReply {
                compositor: NIRI_NAME,
                detail: reply.trim().to_owned(),
            });
        }

        Ok(reply)
    }

    async fn send_json_line(&self, line: &str) -> Result<(), CompositorError> {
        let _ = self.query_json_line(line).await?;
        Ok(())
    }

    async fn ensure_event_reader(&mut self) -> Result<&mut BufReader<UnixStream>, CompositorError> {
        if self.event_reader.is_none() {
            let mut stream = UnixStream::connect(&self.socket_path)
                .await
                .map_err(|source| CompositorError::SocketIo {
                    path: self.socket_path.clone(),
                    source,
                })?;

            stream
                .write_all(b"\"EventStream\"\n")
                .await
                .map_err(|source| CompositorError::SocketIo {
                    path: self.socket_path.clone(),
                    source,
                })?;
            self.event_reader = Some(BufReader::new(stream));
        }

        self.event_reader
            .as_mut()
            .ok_or_else(|| CompositorError::ProtocolReply {
                compositor: NIRI_NAME,
                detail: "event stream unavailable".to_owned(),
            })
    }
}

impl CompositorBackend for NiriBackend {
    fn name(&self) -> &'static str {
        NIRI_NAME
    }

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            if batch.is_empty() {
                return Ok(());
            }
            let _ = self.persist_kdl_for_batch(batch)?;
            let lines = format_niri_actions(batch)?;
            for line in lines {
                self.send_json_line(&line).await?;
            }
            Ok(())
        })
    }

    fn apply_surgical_rule<'a>(&'a self, rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::ApplySurgicalRule(rule.clone()));
            self.dispatch_batch(&batch).await
        })
    }

    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SetKeyboardLayout(layout.clone()));
            self.dispatch_batch(&batch).await
        })
    }

    fn set_pointer_accel<'a>(&'a self, profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SetPointerAccel(profile));
            self.dispatch_batch(&batch).await
        })
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SwitchWorkspace(id));
            self.dispatch_batch(&batch).await
        })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::MoveWindowToWorkspace(id));
            self.dispatch_batch(&batch).await
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async move {
            let workspaces = self.query_json_line("\"Workspaces\"\n").await?;
            let windows = self.query_json_line("\"Windows\"\n").await.ok();
            let focused = self.query_json_line("\"FocusedWindow\"\n").await.ok();
            Ok(parse_niri_workspace_snapshot(
                &workspaces,
                windows.as_deref(),
                focused.as_deref(),
            ))
        })
    }

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
        Some(Box::new(Self {
            socket_path: self.socket_path.clone(),
            kdl_path: self.kdl_path.clone(),
            kdl_state: Mutex::new(NiriKdlState::new()),
            blur_enabled: AtomicBool::new(self.blur_enabled.load(Ordering::Relaxed)),
            event_reader: None,
        }))
    }

    fn dispatch_niri_action<'a>(&'a self, action: NiriAction) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut line = format_niri_action_json(action)?;
            line.push('\n');
            self.send_json_line(&line).await
        })
    }

    fn query_blur_capability<'a>(&'a self) -> BackendFuture<'a, (bool, bool)> {
        Box::pin(async move { Ok((true, self.blur_enabled.load(Ordering::Relaxed))) })
    }

    fn sync_niri_theme<'a>(
        &'a self,
        tokens: &'a NiriThemeTokens,
        batch: &'a CompositorBatch,
    ) -> BackendFuture<'a, bool> {
        Box::pin(async move {
            let changed = self.persist_kdl_for_theme(tokens, batch)?;
            if !changed {
                return Ok(false);
            }
            let mut requests = Vec::new();
            let mut reload_queued = false;
            queue_reload(&mut requests, &mut reload_queued)?;
            for line in requests {
                self.send_json_line(&line).await?;
            }
            Ok(true)
        })
    }

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>> {
        Box::pin(async move {
            loop {
                let mut line = String::new();
                let socket_path = self.socket_path.clone();
                let bytes_read = {
                    let reader = self.ensure_event_reader().await?;
                    reader.read_line(&mut line).await.map_err(|source| {
                        CompositorError::SocketIo {
                            path: socket_path,
                            source,
                        }
                    })?
                };

                if bytes_read == 0 {
                    self.event_reader = None;
                    return Ok(None);
                }

                if let Some(event) = parse_niri_event_line(&line)? {
                    return Ok(Some(event));
                }
            }
        })
    }
}

pub fn format_niri_actions(batch: &CompositorBatch) -> Result<Vec<String>, CompositorError> {
    let mut requests = Vec::new();
    let mut reload_queued = false;
    for action in batch.actions() {
        append_niri_action(&mut requests, action, &mut reload_queued)?;
    }
    Ok(requests)
}

#[must_use]
pub fn parse_niri_workspace_snapshot(
    workspaces_reply: &str,
    windows_reply: Option<&str>,
    focused_window_reply: Option<&str>,
) -> Option<WorkspaceSnapshot> {
    let ws_root: Value = serde_json::from_str(workspaces_reply).ok()?;
    let ws_items = ws_root
        .get("Ok")
        .and_then(|ok| ok.get("Workspaces"))
        .and_then(Value::as_array)?;

    let mut active_workspace = 1u32;
    let mut id_to_idx = std::collections::HashMap::new();
    let mut occupied = Vec::new();

    for ws in ws_items {
        let ws_id = ws.get("id").and_then(Value::as_u64);
        let idx = ws
            .get("idx")
            .and_then(Value::as_u64)
            .or(ws_id)
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v > 0);
        let Some(idx_num) = idx else {
            continue;
        };
        if let Some(raw_id) = ws_id {
            id_to_idx.insert(raw_id, idx_num);
        }
        let is_focused = ws
            .get("is_focused")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let is_active = ws
            .get("is_active")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if is_focused || is_active {
            active_workspace = idx_num;
        }
        if ws.get("active_window_id").and_then(Value::as_u64).is_some() {
            occupied.push(idx_num);
        }
    }

    if let Some(raw_windows) = windows_reply
        && let Ok(win_root) = serde_json::from_str::<Value>(raw_windows)
        && let Some(windows) = win_root
            .get("Ok")
            .and_then(|ok| ok.get("Windows"))
            .and_then(Value::as_array)
    {
        for win in windows {
            if let Some(ws_id) = win.get("workspace_id").and_then(Value::as_u64)
                && let Some(&idx_num) = id_to_idx.get(&ws_id)
            {
                occupied.push(idx_num);
            }
        }
    }

    if !occupied.contains(&active_workspace) {
        occupied.push(active_workspace);
    }
    occupied.sort_unstable();
    occupied.dedup();

    let active_window_class = focused_window_reply
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .and_then(|root| {
            root.get("Ok")
                .and_then(|ok| ok.get("FocusedWindow"))
                .and_then(|win| win.get("app_id"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|class| !class.is_empty())
                .map(str::to_owned)
        });

    Some(WorkspaceSnapshot {
        active_workspace,
        occupied_workspaces: occupied,
        active_window_class,
    })
}

pub fn format_niri_action_json(action: NiriAction) -> Result<String, CompositorError> {
    let payload = match action {
        NiriAction::ToggleOverview => json!({ "Action": { "ToggleOverview": {} } }),
        NiriAction::FocusColumn { index } => {
            if index == 0 {
                return Err(CompositorError::ProtocolReply {
                    compositor: NIRI_NAME,
                    detail: "column index must be >= 1".to_owned(),
                });
            }
            json!({ "Action": { "FocusColumn": { "index": index } } })
        }
        NiriAction::FocusColumnLeft => json!({ "Action": { "FocusColumnLeft": {} } }),
        NiriAction::FocusColumnRight => json!({ "Action": { "FocusColumnRight": {} } }),
        NiriAction::CenterColumn => json!({ "Action": { "CenterColumn": {} } }),
        NiriAction::CyclePresetColumnWidth => {
            json!({ "Action": { "SwitchPresetColumnWidth": {} } })
        }
        NiriAction::MaximizeColumn => json!({ "Action": { "MaximizeColumn": {} } }),
        NiriAction::ToggleColumnTabbed => {
            json!({ "Action": { "ToggleColumnTabbedDisplay": {} } })
        }
        NiriAction::FocusWorkspaceUp => json!({ "Action": { "FocusWorkspaceUp": {} } }),
        NiriAction::FocusWorkspaceDown => json!({ "Action": { "FocusWorkspaceDown": {} } }),
    };
    serde_json::to_string(&payload).map_err(|err| CompositorError::ProtocolReply {
        compositor: NIRI_NAME,
        detail: err.to_string(),
    })
}

pub fn parse_niri_event_line(line: &str) -> Result<Option<CompositorEvent>, CompositorError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let parsed: Value =
        serde_json::from_str(trimmed).map_err(|_| CompositorError::InvalidEventLine {
            compositor: NIRI_NAME,
            line: trimmed.to_owned(),
        })?;

    if let Some(opened) = parsed.get("WindowOpenedOrChanged") {
        return parse_niri_window_opened(opened);
    }
    if let Some(closed) = parsed.get("WindowClosed")
        && let Some(id) = closed.get("id").and_then(Value::as_u64)
    {
        return Ok(Some(CompositorEvent::WindowClosed {
            window_id: WindowId::new(id.to_string())?,
        }));
    }
    if let Some(focus) = parsed.get("WindowFocusChanged")
        && let Some(id) = focus.get("id").and_then(Value::as_u64)
    {
        return Ok(Some(CompositorEvent::WindowFocused {
            window_id: WindowId::new(id.to_string())?,
        }));
    }
    if let Some(ws) = parsed.get("WorkspaceActivated")
        && let Some(id) = ws
            .get("idx")
            .or_else(|| ws.get("id"))
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .filter(|value| *value > 0)
    {
        return Ok(Some(CompositorEvent::WorkspaceFocused { id }));
    }
    if let Some(output) = parsed.get("OutputAdded")
        && let Some(name) = output.get("name").and_then(Value::as_str)
    {
        return Ok(Some(CompositorEvent::MonitorAdded {
            monitor: MonitorName::new(name)?,
        }));
    }
    if let Some(overview) = parsed.get("OverviewOpenedOrClosed")
        && let Some(is_open) = overview.get("is_open").and_then(Value::as_bool)
    {
        return Ok(Some(CompositorEvent::OverviewChanged { is_open }));
    }
    if let Some(output) = parsed.get("OutputRemoved")
        && let Some(name) = output.get("name").and_then(Value::as_str)
    {
        return Ok(Some(CompositorEvent::MonitorRemoved {
            monitor: MonitorName::new(name)?,
        }));
    }

    Ok(None)
}

fn append_niri_action(
    requests: &mut Vec<String>,
    action: &CompositorAction,
    reload_queued: &mut bool,
) -> Result<(), CompositorError> {
    match action {
        CompositorAction::ApplyGeometry(_)
        | CompositorAction::ApplyEffects(_)
        | CompositorAction::SetActiveBorderColor(_)
        | CompositorAction::SetKeyboardLayout(_)
        | CompositorAction::SetPointerAccel(_) => queue_reload(requests, reload_queued),
        CompositorAction::SwitchWorkspace(id) => push_json_line(
            requests,
            &json!({ "Action": { "FocusWorkspace": { "reference": { "Index": id } } } }),
        ),
        CompositorAction::MoveWindowToWorkspace(id) => push_json_line(
            requests,
            &json!({
                "Action": {
                    "MoveWindowToWorkspace": {
                        "window_id": null,
                        "reference": { "Index": id },
                        "focus": true
                    }
                }
            }),
        ),
        CompositorAction::ApplySurgicalRule(rule) => {
            append_niri_surgical_rule(requests, rule, reload_queued)
        }
    }
}

fn append_niri_surgical_rule(
    requests: &mut Vec<String>,
    rule: &SurgicalWindowRule,
    reload_queued: &mut bool,
) -> Result<(), CompositorError> {
    let parsed_id = rule.window_id.as_str().parse::<u64>().ok();
    match (rule.floating_centered, parsed_id) {
        (Some(FeatureToggle::Enabled), Some(id_num)) => {
            push_json_line(
                requests,
                &json!({ "Action": { "MoveWindowToFloating": { "id": id_num } } }),
            )?;
        }
        (Some(FeatureToggle::Disabled), Some(id_num)) => {
            push_json_line(
                requests,
                &json!({ "Action": { "MoveWindowToTiling": { "id": id_num } } }),
            )?;
        }
        (Some(_), None) => {
            queue_reload(requests, reload_queued)?;
        }
        (None, _) => {}
    }

    if rule.border_color.is_some() || rule.opacity_override.is_some() {
        queue_reload(requests, reload_queued)?;
    }

    Ok(())
}

fn queue_reload(
    requests: &mut Vec<String>,
    reload_queued: &mut bool,
) -> Result<(), CompositorError> {
    if *reload_queued {
        return Ok(());
    }
    *reload_queued = true;
    push_json_line(requests, &json!({ "Action": { "LoadConfigFile": {} } }))
}

fn push_json_line(requests: &mut Vec<String>, value: &Value) -> Result<(), CompositorError> {
    let mut line = serde_json::to_string(value).map_err(|err| CompositorError::ProtocolReply {
        compositor: NIRI_NAME,
        detail: err.to_string(),
    })?;
    line.push('\n');
    requests.push(line);
    Ok(())
}

fn parse_niri_window_opened(opened: &Value) -> Result<Option<CompositorEvent>, CompositorError> {
    let Some(window) = opened.get("window") else {
        return Ok(None);
    };
    let Some(id) = window.get("id").and_then(Value::as_u64) else {
        return Ok(None);
    };
    let class = window
        .get("app_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let title = window
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    Ok(Some(CompositorEvent::WindowOpened {
        window_id: WindowId::new(id.to_string())?,
        class,
        title,
    }))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use aether_protocol::EffectsConfig;

    use super::*;

    fn unique_dir(label: &str) -> Result<PathBuf, CompositorError> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        Ok(env::temp_dir().join(format!(
            "aether-niri-{label}-{}-{nanos}",
            std::process::id()
        )))
    }

    #[test]
    fn formats_all_niri_actions_as_object_maps_and_rejects_zero_index()
    -> Result<(), CompositorError> {
        let cases = [
            (
                NiriAction::ToggleOverview,
                r#"{"Action":{"ToggleOverview":{}}}"#,
            ),
            (
                NiriAction::FocusColumn { index: 3 },
                r#"{"Action":{"FocusColumn":{"index":3}}}"#,
            ),
            (
                NiriAction::FocusColumnLeft,
                r#"{"Action":{"FocusColumnLeft":{}}}"#,
            ),
            (
                NiriAction::FocusColumnRight,
                r#"{"Action":{"FocusColumnRight":{}}}"#,
            ),
            (
                NiriAction::CenterColumn,
                r#"{"Action":{"CenterColumn":{}}}"#,
            ),
            (
                NiriAction::CyclePresetColumnWidth,
                r#"{"Action":{"SwitchPresetColumnWidth":{}}}"#,
            ),
            (
                NiriAction::MaximizeColumn,
                r#"{"Action":{"MaximizeColumn":{}}}"#,
            ),
            (
                NiriAction::ToggleColumnTabbed,
                r#"{"Action":{"ToggleColumnTabbedDisplay":{}}}"#,
            ),
            (
                NiriAction::FocusWorkspaceUp,
                r#"{"Action":{"FocusWorkspaceUp":{}}}"#,
            ),
            (
                NiriAction::FocusWorkspaceDown,
                r#"{"Action":{"FocusWorkspaceDown":{}}}"#,
            ),
        ];
        for (action, expected) in cases {
            let encoded = format_niri_action_json(action)?;
            assert_eq!(encoded, expected);
        }
        assert!(format_niri_action_json(NiriAction::FocusColumn { index: 0 }).is_err());
        Ok(())
    }

    #[tokio::test]
    async fn non_niri_backend_returns_unsupported_capability_for_niri_action() {
        let sway =
            crate::sway::SwayBackend::from_socket_path(PathBuf::from("/nonexistent/sway.sock"));
        let res = sway.dispatch_niri_action(NiriAction::ToggleOverview).await;
        assert!(matches!(
            res,
            Err(CompositorError::UnsupportedCapability {
                compositor: "sway",
                capability: "niri_action",
            })
        ));
    }

    #[tokio::test]
    async fn creates_new_kdl_fragment_atomically_and_reports_blur() -> Result<(), CompositorError> {
        let dir = unique_dir("kdl")?;
        let kdl_path = dir.join("state").join("aether").join("niri_aether.kdl");
        let backend =
            NiriBackend::with_kdl_path(PathBuf::from("/nonexistent/niri.sock"), kdl_path.clone());
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplyEffects(EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        }));
        assert!(backend.persist_kdl_for_batch(&batch)?);
        assert!(kdl_path.is_file());
        let entries = fs::read_dir(kdl_path.parent().unwrap_or_else(|| Path::new(".")))
            .map_err(|source| CompositorError::SocketIo {
                path: dir.clone(),
                source,
            })?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        assert_eq!(entries.len(), 1);
        assert_eq!(backend.query_blur_capability().await?, (true, true));
        batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplyEffects(EffectsConfig {
            blur_enabled: false,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        }));
        assert!(backend.persist_kdl_for_batch(&batch)?);
        assert!(!backend.persist_kdl_for_batch(&batch)?);
        assert_eq!(backend.query_blur_capability().await?, (true, false));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
