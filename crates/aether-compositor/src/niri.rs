//! Niri backend adapter over `$NIRI_SOCKET` JSON IPC.

use std::env;
use std::path::PathBuf;

use aether_protocol::{KeyboardLayout, MonitorName, PointerAccelProfile, WindowId};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    FeatureToggle, SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;

const NIRI_NAME: &str = "niri";
const NIRI_SOCKET_ENV: &str = "NIRI_SOCKET";

/// Async Niri compositor adapter implementing `CompositorBackend`.
pub struct NiriBackend {
    socket_path: PathBuf,
    event_reader: Option<BufReader<UnixStream>>,
}

impl NiriBackend {
    /// Creates a backend using `$NIRI_SOCKET` from the current session environment.
    pub fn from_env() -> Result<Self, CompositorError> {
        let raw = env::var(NIRI_SOCKET_ENV)
            .ok()
            .filter(|value| !value.is_empty())
            .ok_or(CompositorError::MissingEnvironment(NIRI_SOCKET_ENV))?;
        Ok(Self::from_socket_path(PathBuf::from(raw)))
    }

    /// Creates a backend with an injected Unix socket path.
    #[must_use]
    pub const fn from_socket_path(socket_path: PathBuf) -> Self {
        Self {
            socket_path,
            event_reader: None,
        }
    }

    async fn send_json_line(&self, line: &str) -> Result<(), CompositorError> {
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
            let lines = format_niri_actions(&batch)?;
            for line in lines {
                self.send_json_line(&line).await?;
            }
            Ok(())
        })
    }

    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SetKeyboardLayout(layout.clone()));
            let lines = format_niri_actions(&batch)?;
            for line in lines {
                self.send_json_line(&line).await?;
            }
            Ok(())
        })
    }

    fn set_pointer_accel<'a>(&'a self, profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SetPointerAccel(profile));
            let lines = format_niri_actions(&batch)?;
            for line in lines {
                self.send_json_line(&line).await?;
            }
            Ok(())
        })
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::SwitchWorkspace(id));
            let lines = format_niri_actions(&batch)?;
            for line in lines {
                self.send_json_line(&line).await?;
            }
            Ok(())
        })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::MoveWindowToWorkspace(id));
            let lines = format_niri_actions(&batch)?;
            for line in lines {
                self.send_json_line(&line).await?;
            }
            Ok(())
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async move { Ok(None) })
    }

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
        Some(Box::new(Self::from_socket_path(self.socket_path.clone())))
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

/// Serializes a `CompositorBatch` into Niri JSON-line IPC requests.
pub fn format_niri_actions(batch: &CompositorBatch) -> Result<Vec<String>, CompositorError> {
    let mut requests = Vec::new();
    for action in batch.actions() {
        append_niri_action(&mut requests, action)?;
    }
    Ok(requests)
}

/// Parses a single JSON line from Niri's `EventStream` into a `CompositorEvent`.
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
    if let Some(output) = parsed.get("OutputAdded")
        && let Some(name) = output.get("name").and_then(Value::as_str)
    {
        return Ok(Some(CompositorEvent::MonitorAdded {
            monitor: MonitorName::new(name)?,
        }));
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
) -> Result<(), CompositorError> {
    match action {
        CompositorAction::ApplyGeometry(_)
        | CompositorAction::ApplyEffects(_)
        | CompositorAction::SetActiveBorderColor(_)
        | CompositorAction::SetKeyboardLayout(_)
        | CompositorAction::SetPointerAccel(_) => {
            // Niri loads visual and input tokens from generated KDL config; trigger clean reload.
            push_json_line(requests, &json!({ "Action": "LoadConfigFile" }))
        }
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
            if let Some(FeatureToggle::Enabled) = rule.floating_centered {
                let id_num: u64 = rule.window_id.as_str().parse().map_err(|_| {
                    CompositorError::ProtocolReply {
                        compositor: NIRI_NAME,
                        detail: format!("non-numeric Niri window id '{}'", rule.window_id),
                    }
                })?;
                push_json_line(
                    requests,
                    &json!({ "Action": { "MoveWindowToFloating": { "id": id_num } } }),
                )?;
            }
            Ok(())
        }
    }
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
