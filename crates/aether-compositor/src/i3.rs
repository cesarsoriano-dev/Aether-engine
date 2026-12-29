use std::path::PathBuf;

use aether_protocol::{
    GeometryConfig, KeyboardLayout, MonitorName, MonitorProfileOutputRule, MonitorVrrMode,
    PointerAccelProfile, WindowId,
};
use serde::Deserialize;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    CompositorWindowInfo, FeatureToggle, MonitorTopologyEntry, SurgicalWindowRule,
    WorkspaceSnapshot,
};
use crate::error::CompositorError;
use crate::i3ipc_common::{
    I3_EVENT_MODE, I3_EVENT_OUTPUT, I3_EVENT_SHUTDOWN, I3_EVENT_WINDOW, I3_EVENT_WORKSPACE,
    I3_MSG_GET_OUTPUTS, I3_MSG_GET_TREE, I3_MSG_GET_WORKSPACES, I3IpcClient, I3IpcEventStream,
    I3IpcFrame, RawI3TreeNode, RawI3Workspace, build_i3_workspace_snapshot,
    collect_i3_tree_windows, find_i3_scratchpad_target, resolve_i3_ipc_socket_from_env,
};

const COMPOSITOR_NAME: &str = "i3";

pub trait I3CommandTransport: Send + Sync {
    fn run_command<'a>(&'a self, command: &'a str) -> BackendFuture<'a, ()>;
}

struct SocketI3Transport {
    client: I3IpcClient,
}

impl I3CommandTransport for SocketI3Transport {
    fn run_command<'a>(&'a self, command: &'a str) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            self.client
                .run_command(command)
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))
        })
    }
}

pub fn validate_i3_token(raw: &str) -> Result<&str, CompositorError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "invalid empty or oversized i3 command argument".to_owned(),
        });
    }
    if trimmed.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                ';' | ',' | '"' | '\'' | '\\' | '$' | '`' | '\n' | '\r' | '\0'
            )
    }) {
        return Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "unsafe characters rejected in i3 command argument".to_owned(),
        });
    }
    Ok(trimmed)
}

fn validate_i3_con_id(raw: &str) -> Result<u64, CompositorError> {
    raw.trim()
        .parse::<u64>()
        .map_err(|_| CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid numeric i3 con_id '{raw}'"),
        })
}

#[must_use]
pub fn format_i3_geometry(geometry: &GeometryConfig) -> String {
    [
        format!("gaps inner all set {}", geometry.gaps_in),
        format!("gaps outer all set {}", geometry.gaps_out),
        format!("default_border pixel {}", geometry.border_size),
    ]
    .join("; ")
}

pub fn format_i3_surgical_rule(rule: &SurgicalWindowRule) -> Result<Vec<String>, CompositorError> {
    let con_id = validate_i3_con_id(rule.window_id.as_str())?;
    let mut commands = Vec::new();
    if let Some(toggle) = rule.floating_centered {
        match toggle {
            FeatureToggle::Enabled => {
                commands.push(format!(
                    "[con_id={con_id}] floating enable, move position center"
                ));
            }
            FeatureToggle::Disabled => {
                commands.push(format!("[con_id={con_id}] floating disable"));
            }
        }
    }
    if rule.border_color.is_some() && commands.is_empty() {
        commands.push(format!("[con_id={con_id}] border pixel 2"));
    }
    Ok(commands)
}

pub fn format_i3_batch(batch: &CompositorBatch) -> Result<Vec<String>, CompositorError> {
    let mut commands = Vec::new();
    for action in batch.actions() {
        match action {
            CompositorAction::ApplyGeometry(geom) => {
                commands.push(format_i3_geometry(geom));
            }
            CompositorAction::SetActiveBorderColor(hex) => {
                let c = validate_i3_token(hex.as_str())?;
                commands.push(format!("client.focused {c} {c} #ffffff {c} {c}"));
            }
            CompositorAction::SwitchWorkspace(id) => {
                commands.push(format!("workspace number {id}"));
            }
            CompositorAction::MoveWindowToWorkspace(id) => {
                commands.push(format!("move container to workspace number {id}"));
            }
            CompositorAction::ApplySurgicalRule(rule) => {
                commands.extend(format_i3_surgical_rule(rule)?);
            }
            CompositorAction::ApplyEffects(_)
            | CompositorAction::SetKeyboardLayout(_)
            | CompositorAction::SetPointerAccel(_) => {}
        }
    }
    Ok(commands)
}

#[derive(Debug, Deserialize)]
struct RawI3Rect {
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
}

#[derive(Debug, Deserialize)]
struct RawI3Output {
    name: String,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    rect: Option<RawI3Rect>,
}

#[derive(Debug, Deserialize)]
struct RawI3WorkspaceEvent {
    #[serde(default)]
    change: String,
    #[serde(default)]
    current: Option<RawI3EventNum>,
}

#[derive(Debug, Deserialize)]
struct RawI3EventNum {
    #[serde(default)]
    num: i32,
}

#[derive(Debug, Deserialize)]
struct RawI3WindowEvent {
    #[serde(default)]
    change: String,
    #[serde(default)]
    container: Option<RawI3WindowContainer>,
}

#[derive(Debug, Deserialize)]
struct RawI3WindowContainer {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    window_properties: Option<RawI3WindowProps>,
}

#[derive(Debug, Deserialize)]
struct RawI3WindowProps {
    #[serde(default)]
    class: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawI3OutputEvent {
    #[serde(default)]
    change: String,
}

#[derive(Debug, Deserialize)]
struct RawI3ModeEvent {
    #[serde(default)]
    change: String,
}

pub fn parse_i3_outputs_json(raw_json: &str) -> Result<Vec<MonitorTopologyEntry>, CompositorError> {
    let outputs: Vec<RawI3Output> =
        serde_json::from_str(raw_json).map_err(|err| CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid i3 outputs JSON: {err}"),
        })?;
    let entries = outputs
        .into_iter()
        .filter(|out| out.active && !out.name.is_empty())
        .map(|out| {
            let rect = out.rect.unwrap_or(RawI3Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            });
            MonitorTopologyEntry {
                connector: out.name.clone(),
                make: "x11".to_owned(),
                model: out.name.clone(),
                serial: String::new(),
                output: MonitorProfileOutputRule {
                    connector: out.name,
                    width: rect.width,
                    height: rect.height,
                    refresh_rate_mhz: 60_000,
                    scale_hundredths: 100,
                    x: rect.x,
                    y: rect.y,
                    enabled: true,
                    vrr_mode: MonitorVrrMode::Off,
                    mirror_of: None,
                },
            }
        })
        .collect();
    Ok(entries)
}

pub fn parse_i3_event_frame(
    frame: &I3IpcFrame,
) -> Result<Option<CompositorEvent>, CompositorError> {
    let payload = frame
        .payload_str()
        .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
    match frame.msg_type {
        I3_EVENT_WORKSPACE => parse_i3_workspace_event(payload),
        I3_EVENT_WINDOW => parse_i3_window_event(payload),
        I3_EVENT_MODE => {
            let ev: RawI3ModeEvent =
                serde_json::from_str(payload).map_err(|_| CompositorError::InvalidEventLine {
                    compositor: COMPOSITOR_NAME,
                    line: payload.to_owned(),
                })?;
            Ok(Some(CompositorEvent::SubmapChanged { name: ev.change }))
        }
        I3_EVENT_OUTPUT => {
            let ev: RawI3OutputEvent =
                serde_json::from_str(payload).map_err(|_| CompositorError::InvalidEventLine {
                    compositor: COMPOSITOR_NAME,
                    line: payload.to_owned(),
                })?;
            let monitor = MonitorName::new("x11-output")?;
            if ev.change.eq_ignore_ascii_case("removed") {
                Ok(Some(CompositorEvent::MonitorRemoved { monitor }))
            } else {
                Ok(Some(CompositorEvent::MonitorAdded { monitor }))
            }
        }
        _ => Ok(None),
    }
}

fn parse_i3_workspace_event(payload: &str) -> Result<Option<CompositorEvent>, CompositorError> {
    let ev: RawI3WorkspaceEvent =
        serde_json::from_str(payload).map_err(|_| CompositorError::InvalidEventLine {
            compositor: COMPOSITOR_NAME,
            line: payload.to_owned(),
        })?;
    let Some(num) = ev.current.and_then(|c| u32::try_from(c.num).ok()) else {
        return Ok(None);
    };
    match ev.change.as_str() {
        "focus" => Ok(Some(CompositorEvent::WorkspaceFocused { id: num })),
        "init" => Ok(Some(CompositorEvent::WorkspaceCreated { id: num })),
        "empty" => Ok(Some(CompositorEvent::WorkspaceDestroyed { id: num })),
        _ => Ok(None),
    }
}

fn parse_i3_window_event(payload: &str) -> Result<Option<CompositorEvent>, CompositorError> {
    let ev: RawI3WindowEvent =
        serde_json::from_str(payload).map_err(|_| CompositorError::InvalidEventLine {
            compositor: COMPOSITOR_NAME,
            line: payload.to_owned(),
        })?;
    let Some(con) = ev.container else {
        return Ok(None);
    };
    let class = con
        .window_properties
        .as_ref()
        .and_then(|p| p.class.as_deref())
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let title = con.name.unwrap_or_default();
    let window_id = WindowId::new(con.id.to_string())?;
    match ev.change.as_str() {
        "new" => Ok(Some(CompositorEvent::WindowOpened {
            window_id,
            class: class.unwrap_or_default(),
            title,
        })),
        "close" => Ok(Some(CompositorEvent::WindowClosed { window_id })),
        "focus" | "title" => Ok(Some(CompositorEvent::ActiveWindowChanged { class, title })),
        _ => Ok(None),
    }
}

pub struct I3Backend {
    client: Option<I3IpcClient>,
    transport: Box<dyn I3CommandTransport>,
    event_stream: Option<I3IpcEventStream>,
}

impl I3Backend {
    pub fn from_env() -> Result<Self, CompositorError> {
        let path = resolve_i3_ipc_socket_from_env("I3SOCK")
            .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
        Ok(Self::from_socket_path(path))
    }

    #[must_use]
    pub fn from_socket_path(socket_path: PathBuf) -> Self {
        let client = I3IpcClient::new(socket_path);
        let transport = Box::new(SocketI3Transport {
            client: client.clone(),
        });
        Self {
            client: Some(client),
            transport,
            event_stream: None,
        }
    }

    #[must_use]
    pub fn with_transport(transport: Box<dyn I3CommandTransport>) -> Self {
        Self {
            client: None,
            transport,
            event_stream: None,
        }
    }
}

impl CompositorBackend for I3Backend {
    fn name(&self) -> &'static str {
        COMPOSITOR_NAME
    }

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let commands = format_i3_batch(batch)?;
            for cmd in commands {
                self.transport.run_command(&cmd).await?;
            }
            Ok(())
        })
    }

    fn apply_surgical_rule<'a>(&'a self, rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let commands = format_i3_surgical_rule(rule)?;
            for cmd in commands {
                self.transport.run_command(&cmd).await?;
            }
            Ok(())
        })
    }

    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let _ = validate_i3_token(layout.as_str())?;
            Ok(())
        })
    }

    fn set_pointer_accel<'a>(&'a self, _profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async move { Ok(()) })
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let cmd = format!("workspace number {id}");
            self.transport.run_command(&cmd).await
        })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let cmd = format!("move container to workspace number {id}");
            self.transport.run_command(&cmd).await
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async move {
            let Some(client) = self.client.as_ref() else {
                return Ok(None);
            };
            let workspaces: Vec<RawI3Workspace> = client
                .request_json(I3_MSG_GET_WORKSPACES, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let mut active_window_class = None;
            if let Ok(tree) = client
                .request_json::<RawI3TreeNode>(I3_MSG_GET_TREE, b"")
                .await
            {
                let mut windows = Vec::new();
                let mut focused_win = None;
                collect_i3_tree_windows(
                    &tree,
                    "",
                    false,
                    &mut windows,
                    &mut active_window_class,
                    &mut focused_win,
                );
            }
            Ok(Some(build_i3_workspace_snapshot(
                &workspaces,
                active_window_class,
            )))
        })
    }

    fn supports_scratchpads_and_pip(&self) -> bool {
        true
    }

    fn query_clients<'a>(&'a self) -> BackendFuture<'a, Vec<CompositorWindowInfo>> {
        Box::pin(async move {
            let Some(client) = self.client.as_ref() else {
                return Ok(Vec::new());
            };
            let tree: RawI3TreeNode = client
                .request_json(I3_MSG_GET_TREE, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let mut windows = Vec::new();
            let mut focused_class = None;
            let mut focused_win = None;
            collect_i3_tree_windows(
                &tree,
                "",
                false,
                &mut windows,
                &mut focused_class,
                &mut focused_win,
            );
            Ok(windows)
        })
    }

    fn query_active_window<'a>(&'a self) -> BackendFuture<'a, Option<CompositorWindowInfo>> {
        Box::pin(async move {
            let Some(client) = self.client.as_ref() else {
                return Ok(None);
            };
            let tree: RawI3TreeNode = client
                .request_json(I3_MSG_GET_TREE, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let mut windows = Vec::new();
            let mut focused_class = None;
            let mut focused_win = None;
            collect_i3_tree_windows(
                &tree,
                "",
                false,
                &mut windows,
                &mut focused_class,
                &mut focused_win,
            );
            Ok(focused_win)
        })
    }

    fn toggle_special_workspace<'a>(&'a self, slug: &'a str) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let safe = validate_i3_token(slug)?;
            let Some(client) = self.client.as_ref() else {
                return Ok(());
            };
            let target = format!("aether-scratchpad-{safe}");
            let tree: RawI3TreeNode = client
                .request_json(I3_MSG_GET_TREE, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            if let Some((con_id, hidden)) = find_i3_scratchpad_target(&tree, "", &target) {
                let command = if hidden {
                    format!("[con_id={con_id}] scratchpad show")
                } else {
                    format!("[con_id={con_id}] move scratchpad")
                };
                self.transport.run_command(&command).await?;
            }
            Ok(())
        })
    }

    fn set_window_floating<'a>(
        &'a self,
        address: &'a str,
        floating: bool,
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let con_id = validate_i3_con_id(address)?;
            let action = if floating { "enable" } else { "disable" };
            let cmd = format!("[con_id={con_id}] floating {action}");
            self.transport.run_command(&cmd).await
        })
    }

    fn query_monitor_topology<'a>(&'a self) -> BackendFuture<'a, Vec<MonitorTopologyEntry>> {
        Box::pin(async move {
            let Some(client) = self.client.as_ref() else {
                return Ok(Vec::new());
            };
            let frame = client
                .request(I3_MSG_GET_OUTPUTS, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let text = frame
                .payload_str()
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            parse_i3_outputs_json(text)
        })
    }

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
        self.client.as_ref().map(|c| {
            Box::new(Self::from_socket_path(c.socket_path().to_path_buf()))
                as Box<dyn CompositorBackend>
        })
    }

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>> {
        Box::pin(async move {
            if self.event_stream.is_none() {
                let Some(client) = self.client.as_ref() else {
                    return Ok(None);
                };
                let stream = client
                    .subscribe(&["workspace", "window", "output", "mode", "shutdown"])
                    .await
                    .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
                self.event_stream = Some(stream);
            }
            let Some(stream) = self.event_stream.as_mut() else {
                return Ok(None);
            };
            loop {
                let frame_result = stream
                    .next_frame()
                    .await
                    .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME));
                match frame_result {
                    Err(err) => {
                        self.event_stream = None;
                        return Err(err);
                    }
                    Ok(None) => {
                        self.event_stream = None;
                        return Ok(None);
                    }
                    Ok(Some(frame)) if frame.msg_type == I3_EVENT_SHUTDOWN => {
                        self.event_stream = None;
                        return Ok(None);
                    }
                    Ok(Some(frame)) => {
                        if let Some(ev) = parse_i3_event_frame(&frame)? {
                            return Ok(Some(ev));
                        }
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::{Arc, Mutex};

    use aether_protocol::{EffectsConfig, HexColor};

    use crate::i3_config::{
        I3ClientColors, I3ThemeConfig, PicomBackendKind, PicomConfig, PicomToggle,
        write_i3_theme_conf_atomic, write_picom_conf_atomic,
    };
    use crate::i3ipc_common::{I3_MSG_RUN_COMMAND, decode_i3_ipc_frame, encode_i3_ipc_frame};

    use super::*;

    struct RecordingTransport {
        commands: Arc<Mutex<Vec<String>>>,
    }

    impl I3CommandTransport for RecordingTransport {
        fn run_command<'a>(&'a self, command: &'a str) -> BackendFuture<'a, ()> {
            let owned = command.to_owned();
            Box::pin(async move {
                if let Ok(mut list) = self.commands.lock() {
                    list.push(owned);
                }
                Ok(())
            })
        }
    }

    fn sample_colors(hex: &str) -> Result<I3ClientColors, CompositorError> {
        let c = HexColor::new(hex)?;
        Ok(I3ClientColors {
            border: c.clone(),
            background: c.clone(),
            text: HexColor::new("#ffffff")?,
            indicator: c.clone(),
            child_border: c,
        })
    }

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn renders_and_writes_isolated_i3_and_picom_configs_atomically()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir_path = std::env::temp_dir().join(format!(
            "aether-i3-config-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir_all(&dir_path)?;
        let tmp = TempDirGuard(dir_path);
        let unrelated = tmp.0.join("config");
        fs::write(&unrelated, b"user personal i3 config\n")?;

        let theme_cfg = I3ThemeConfig {
            geometry: GeometryConfig {
                rounding: 14,
                border_size: 2,
                gaps_in: 6,
                gaps_out: 12,
            },
            focused: sample_colors("#7aa2f7")?,
            focused_inactive: sample_colors("#414868")?,
            unfocused: sample_colors("#24283b")?,
            urgent: sample_colors("#f7768e")?,
        };
        let i3_path = write_i3_theme_conf_atomic(&tmp.0, &theme_cfg)?;
        let i3_text = fs::read_to_string(&i3_path)?;
        assert!(i3_text.contains("default_border pixel 2"));
        assert!(i3_text.contains("gaps inner 6"));
        assert!(i3_text.contains("client.focused #7aa2f7"));

        let picom_cfg = PicomConfig {
            backend: PicomBackendKind::Glx,
            vsync: PicomToggle::Enabled,
            shadows: PicomToggle::Enabled,
            ..PicomConfig::from_theme(
                &theme_cfg.geometry,
                &EffectsConfig {
                    blur_enabled: true,
                    blur_size: 8,
                    blur_passes: 3,
                    wallpaper_transition: None,
                    screen_shader: None,
                },
            )
        };
        let picom_path = write_picom_conf_atomic(&tmp.0, &picom_cfg)?;
        let picom_text = fs::read_to_string(&picom_path)?;
        assert!(picom_text.contains("backend = \"glx\";"));
        assert!(picom_text.contains("vsync = true;"));
        assert!(picom_text.contains("corner-radius = 14;"));
        assert!(picom_text.contains("blur-strength = 8;"));

        assert_eq!(fs::read(&unrelated)?, b"user personal i3 config\n");
        Ok(())
    }

    #[test]
    fn roundtrips_i3_ipc_header_and_payload_framing() -> Result<(), Box<dyn std::error::Error>> {
        let payload = b"workspace number 3";
        let raw = encode_i3_ipc_frame(I3_MSG_RUN_COMMAND, payload)?;
        assert_eq!(&raw[0..6], b"i3-ipc");
        let decoded = decode_i3_ipc_frame(&raw)?;
        assert_eq!(decoded.msg_type, I3_MSG_RUN_COMMAND);
        assert_eq!(decoded.payload, payload);
        Ok(())
    }

    #[tokio::test]
    async fn dispatches_batch_and_workspace_commands_over_mock_transport()
    -> Result<(), CompositorError> {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let backend = I3Backend::with_transport(Box::new(RecordingTransport {
            commands: Arc::clone(&recorded),
        }));
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplyGeometry(GeometryConfig {
            rounding: 10,
            border_size: 2,
            gaps_in: 4,
            gaps_out: 8,
        }));
        batch.push(CompositorAction::SetActiveBorderColor(HexColor::new(
            "#34d399",
        )?));
        batch.push(CompositorAction::ApplySurgicalRule(
            SurgicalWindowRule::for_window(WindowId::new("99")?)
                .with_floating_centered(FeatureToggle::Enabled),
        ));
        backend.dispatch_batch(&batch).await?;
        backend.switch_workspace(5).await?;

        let list = recorded.lock().map(|g| g.clone()).unwrap_or_default();
        assert_eq!(list.len(), 4);
        assert!(list[0].contains("gaps inner all set 4"));
        assert!(list[1].contains("client.focused #34d399"));
        assert!(list[2].contains("[con_id=99] floating enable"));
        assert_eq!(list[3], "workspace number 5");
        Ok(())
    }

    #[tokio::test]
    async fn dispatches_floating_move_and_window_focus_events() -> Result<(), CompositorError> {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let backend = I3Backend::with_transport(Box::new(RecordingTransport {
            commands: Arc::clone(&recorded),
        }));
        backend.move_window_to_workspace(3).await?;
        backend.set_window_floating("42", true).await?;
        backend.set_window_floating("42", false).await?;

        let list = recorded.lock().map(|g| g.clone()).unwrap_or_default();
        assert_eq!(
            list,
            vec![
                "move container to workspace number 3",
                "[con_id=42] floating enable",
                "[con_id=42] floating disable",
            ]
        );

        let focus_frame = I3IpcFrame {
            msg_type: I3_EVENT_WINDOW,
            payload: br#"{"change":"focus","container":{"id":42,"name":"Terminal","window_properties":{"class":"Alacritty"}}}"#.to_vec(),
        };
        assert_eq!(
            parse_i3_event_frame(&focus_frame)?,
            Some(CompositorEvent::ActiveWindowChanged {
                class: Some("Alacritty".to_owned()),
                title: "Terminal".to_owned(),
            })
        );

        let ws_frame = I3IpcFrame {
            msg_type: I3_EVENT_WORKSPACE,
            payload: br#"{"change":"focus","current":{"num":7}}"#.to_vec(),
        };
        assert_eq!(
            parse_i3_event_frame(&ws_frame)?,
            Some(CompositorEvent::WorkspaceFocused { id: 7 })
        );
        Ok(())
    }

    #[test]
    fn builds_i3_snapshot_and_scratchpad_lookup_from_tree() -> Result<(), serde_json::Error> {
        let workspaces: Vec<RawI3Workspace> = serde_json::from_str(
            r#"[
                {"num":0,"focused":false},
                {"num":1,"focused":false},
                {"num":3,"focused":true}
            ]"#,
        )?;
        let tree: RawI3TreeNode = serde_json::from_str(
            r#"{
                "id": 1, "type": "root", "nodes": [
                    {"id": 2, "type": "workspace", "name": "__i3_scratch", "floating_nodes": [
                        {"id": 55, "type": "floating_con", "name": "Scratch", "window_properties": {"class": "aether-scratchpad-notes"}}
                    ]},
                    {"id": 3, "type": "workspace", "name": "3", "nodes": [
                        {"id": 88, "type": "con", "focused": true, "name": "Editor", "window_properties": {"class": "Neovide"}}
                    ]}
                ]
            }"#,
        )?;
        let mut windows = Vec::new();
        let mut focused_class = None;
        let mut focused_win = None;
        collect_i3_tree_windows(
            &tree,
            "",
            false,
            &mut windows,
            &mut focused_class,
            &mut focused_win,
        );
        let snapshot = build_i3_workspace_snapshot(&workspaces, focused_class);
        assert_eq!(snapshot.active_workspace, 3);
        assert_eq!(snapshot.occupied_workspaces, vec![1, 3]);
        assert_eq!(snapshot.active_window_class.as_deref(), Some("Neovide"));
        assert_eq!(
            find_i3_scratchpad_target(&tree, "", "aether-scratchpad-notes"),
            Some((55, true))
        );
        assert_eq!(windows.len(), 2);
        Ok(())
    }

    #[tokio::test]
    async fn recovers_cleanly_after_i3_event_stream_disconnect()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::i3ipc_common::{I3_MSG_SUBSCRIBE, read_i3_ipc_frame, write_i3_ipc_frame};
        use std::path::Path;
        use tokio::net::UnixListener;

        let dir_path = std::env::temp_dir().join(format!(
            "aether-i3-reconnect-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir_all(&dir_path)?;
        let _tmp = TempDirGuard(dir_path.clone());
        let sock_path = dir_path.join("i3.sock");
        let listener = UnixListener::bind(&sock_path)?;

        let server = tokio::spawn(async move {
            let (mut s1, _) = listener.accept().await?;
            let _ = read_i3_ipc_frame(&mut s1, Path::new("test")).await?;
            let p = Path::new("test");
            write_i3_ipc_frame(&mut s1, I3_MSG_SUBSCRIBE, br#"{"success":true}"#, p).await?;
            let ev1 = br#"{"change":"focus","current":{"num":2}}"#;
            write_i3_ipc_frame(&mut s1, I3_EVENT_WORKSPACE, ev1, p).await?;
            write_i3_ipc_frame(&mut s1, I3_EVENT_SHUTDOWN, br#"{"change":"restart"}"#, p).await?;
            drop(s1);

            let (mut s2, _) = listener.accept().await?;
            let _ = read_i3_ipc_frame(&mut s2, p).await?;
            write_i3_ipc_frame(&mut s2, I3_MSG_SUBSCRIBE, br#"{"success":true}"#, p).await?;
            let ev2 = br#"{"change":"focus","current":{"num":4}}"#;
            write_i3_ipc_frame(&mut s2, I3_EVENT_WORKSPACE, ev2, p).await?;
            Ok::<(), Box<dyn std::error::Error + Send + Sync>>(())
        });

        let mut backend = I3Backend::from_socket_path(sock_path);
        let first = backend.next_event().await?;
        assert_eq!(first, Some(CompositorEvent::WorkspaceFocused { id: 2 }));
        let disconnected = backend.next_event().await?;
        assert_eq!(disconnected, None);
        let recovered = backend.next_event().await?;
        assert_eq!(recovered, Some(CompositorEvent::WorkspaceFocused { id: 4 }));
        server
            .await?
            .map_err(|err| CompositorError::ProtocolReply {
                compositor: COMPOSITOR_NAME,
                detail: err.to_string(),
            })?;
        Ok(())
    }
}
