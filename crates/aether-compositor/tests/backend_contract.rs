use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use aether_compositor::{
    CompositorAction, CompositorBackend, CompositorBatch, CompositorError, CompositorEvent,
    FeatureToggle, HyprlandBackend, HyprlandPaths, I3_EVENT_OUTPUT, I3_EVENT_SHUTDOWN,
    I3_EVENT_WINDOW, I3_EVENT_WORKSPACE, I3_MSG_GET_TREE, I3_MSG_GET_VERSION,
    I3_MSG_GET_WORKSPACES, I3_MSG_RUN_COMMAND, I3_MSG_SUBSCRIBE, NiriBackend, SurgicalWindowRule,
    SwayBackend, WorkspaceSnapshot, read_i3_ipc_frame, write_i3_ipc_frame,
};
use aether_protocol::{
    EffectsConfig, GeometryConfig, HexColor, KeyboardLayout, MonitorName, PointerAccelProfile,
    WindowId,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

static CONTRACT_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Result<Self, std::io::Error> {
        let seq = CONTRACT_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "aether-compositor-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct ContractHarness {
    backend: Box<dyn CompositorBackend>,
    expected_name: &'static str,
    window_id: &'static str,
    recorded_commands: Arc<Mutex<Vec<String>>>,
    kdl_fragment_path: Option<PathBuf>,
    tasks: Vec<JoinHandle<()>>,
    _tempdir: TempDirGuard,
}

impl Drop for ContractHarness {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

async fn spawn_hyprland_harness(
    fail_commands: bool,
) -> Result<ContractHarness, Box<dyn std::error::Error>> {
    let tempdir = TempDirGuard::new("hypr-contract")?;
    let cmd_sock = tempdir.path().join("hypr.sock");
    let evt_sock = tempdir.path().join("hypr2.sock");
    let cmd_listener = UnixListener::bind(&cmd_sock)?;
    let evt_listener = UnixListener::bind(&evt_sock)?;
    let recorded = Arc::new(Mutex::new(Vec::new()));

    let rec_cmd = Arc::clone(&recorded);
    let cmd_task = tokio::spawn(async move {
        while let Ok((mut stream, _)) = cmd_listener.accept().await {
            let mut buf = [0u8; 4096];
            if let Ok(len) = stream.read(&mut buf).await {
                let raw = String::from_utf8_lossy(&buf[..len]).into_owned();
                rec_cmd.lock().await.push(raw.clone());
                let reply = if fail_commands {
                    "err invalid command"
                } else if raw == "j/activeworkspace" {
                    r#"{"id":2,"name":"2"}"#
                } else if raw == "j/workspaces" {
                    r#"[{"id":4,"windows":1},{"id":1,"windows":2},{"id":3,"windows":0}]"#
                } else if raw == "j/activewindow" {
                    r#"{"class":"firefox","title":"Docs"}"#
                } else {
                    "ok"
                };
                let _ = stream.write_all(reply.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        }
    });

    let evt_task = tokio::spawn(async move {
        if let Ok((mut stream, _)) = evt_listener.accept().await {
            let events = concat!(
                "openwindow>>55a8f12c,1,ghostty,nvim\n",
                "activewindowv2>>55a8f12c\n",
                "workspacev2>>3,3\n",
                "monitoradded>>DP-1\n",
                "monitorremoved>>HDMI-A-1\n",
                "closewindow>>55a8f12c\n"
            );
            let _ = stream.write_all(events.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });

    let backend = HyprlandBackend::from_paths(HyprlandPaths::new(cmd_sock, evt_sock));
    Ok(ContractHarness {
        backend: Box::new(backend),
        expected_name: "hyprland",
        window_id: "0x55a8f12c",
        recorded_commands: recorded,
        kdl_fragment_path: None,
        tasks: vec![cmd_task, evt_task],
        _tempdir: tempdir,
    })
}

async fn spawn_niri_harness(
    fail_commands: bool,
) -> Result<ContractHarness, Box<dyn std::error::Error>> {
    let tempdir = TempDirGuard::new("niri-contract")?;
    let sock_path = tempdir.path().join("niri.sock");
    let kdl_path = tempdir.path().join("state").join("niri_aether.kdl");
    let listener = UnixListener::bind(&sock_path)?;
    let recorded = Arc::new(Mutex::new(Vec::new()));

    let rec_cmd = Arc::clone(&recorded);
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let rec_inner = Arc::clone(&rec_cmd);
            tokio::spawn(async move {
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).await.ok().unwrap_or(0) == 0 {
                    return;
                }
                let trimmed = line.trim().to_owned();
                if trimmed == "\"EventStream\"" {
                    let events = concat!(
                        r#"{"WindowOpenedOrChanged":{"window":{"id":42,"app_id":"ghostty","title":"nvim"}}}"#,
                        "\n",
                        r#"{"WindowFocusChanged":{"id":42}}"#,
                        "\n",
                        r#"{"WorkspaceActivated":{"id":103,"idx":3,"focused":true}}"#,
                        "\n",
                        r#"{"OutputAdded":{"name":"DP-1"}}"#,
                        "\n",
                        r#"{"OutputRemoved":{"name":"HDMI-A-1"}}"#,
                        "\n",
                        r#"{"WindowClosed":{"id":42}}"#,
                        "\n"
                    );
                    let mut stream = reader.into_inner();
                    let _ = stream.write_all(events.as_bytes()).await;
                    let _ = stream.shutdown().await;
                    return;
                }
                rec_inner.lock().await.push(trimmed.clone());
                let reply = if fail_commands {
                    "{\"Err\":\"mock failure\"}\n".to_owned()
                } else if trimmed == "\"Workspaces\"" {
                    concat!(
                        r#"{"Ok":{"Workspaces":["#,
                        r#"{"id":10,"idx":1,"is_active":false,"is_focused":false,"active_window_id":1},"#,
                        r#"{"id":20,"idx":2,"is_active":true,"is_focused":true,"active_window_id":2},"#,
                        r#"{"id":30,"idx":3,"is_active":false,"is_focused":false,"active_window_id":null},"#,
                        r#"{"id":40,"idx":4,"is_active":false,"is_focused":false,"active_window_id":null}"#,
                        r#"]}}"#,
                        "\n"
                    )
                    .to_owned()
                } else if trimmed == "\"Windows\"" {
                    r#"{"Ok":{"Windows":[{"id":4,"workspace_id":40,"app_id":"alacritty"}]}}"#
                        .to_owned()
                        + "\n"
                } else if trimmed == "\"FocusedWindow\"" {
                    r#"{"Ok":{"FocusedWindow":{"id":2,"app_id":"firefox","title":"Docs"}}}"#
                        .to_owned()
                        + "\n"
                } else {
                    "{\"Ok\":\"Handled\"}\n".to_owned()
                };
                let mut stream = reader.into_inner();
                let _ = stream.write_all(reply.as_bytes()).await;
                let _ = stream.shutdown().await;
            });
        }
    });

    let backend = NiriBackend::with_kdl_path(sock_path, kdl_path.clone());
    Ok(ContractHarness {
        backend: Box::new(backend),
        expected_name: "niri",
        window_id: "42",
        recorded_commands: recorded,
        kdl_fragment_path: Some(kdl_path),
        tasks: vec![server_task],
        _tempdir: tempdir,
    })
}

async fn handle_sway_mock_connection(
    mut stream: tokio::net::UnixStream,
    sock_inner: PathBuf,
    rec_inner: Arc<Mutex<Vec<String>>>,
    fail_commands: bool,
    is_swayfx: bool,
) {
    let Ok(Some(req)) = read_i3_ipc_frame(&mut stream, &sock_inner).await else {
        return;
    };
    match req.msg_type {
        I3_MSG_GET_VERSION => {
            let body = if is_swayfx {
                br#"{"human_readable":"0.4.0","variant":"swayfx"}"#.as_slice()
            } else {
                br#"{"human_readable":"1.10.1","variant":"sway"}"#.as_slice()
            };
            let _ = write_i3_ipc_frame(&mut stream, I3_MSG_GET_VERSION, body, &sock_inner).await;
        }
        I3_MSG_RUN_COMMAND => {
            if let Ok(cmd) = req.payload_str() {
                rec_inner.lock().await.push(cmd.to_owned());
            }
            let reply = if fail_commands {
                br#"[{"success":false,"error":"mock failure"}]"#.as_slice()
            } else {
                br#"[{"success":true}]"#.as_slice()
            };
            let _ = write_i3_ipc_frame(&mut stream, I3_MSG_RUN_COMMAND, reply, &sock_inner).await;
        }
        I3_MSG_GET_WORKSPACES => {
            let body = concat!(
                r#"[{"num":1,"focused":false,"representation":"H[alacritty]"},"#,
                r#"{"num":2,"focused":true,"representation":"H[firefox]"},"#,
                r#"{"num":3,"focused":false,"representation":"H[]"},"#,
                r#"{"num":4,"focused":false,"representation":"H[foot]"}]"#
            );
            let _ = write_i3_ipc_frame(
                &mut stream,
                I3_MSG_GET_WORKSPACES,
                body.as_bytes(),
                &sock_inner,
            )
            .await;
        }
        I3_MSG_GET_TREE => {
            let body = r#"{"id":1,"type":"root","nodes":[{"id":2,"type":"workspace","name":"2","nodes":[{"id":42,"type":"con","focused":true,"app_id":"firefox","name":"Docs"}]}]}"#;
            let _ = write_i3_ipc_frame(&mut stream, I3_MSG_GET_TREE, body.as_bytes(), &sock_inner)
                .await;
        }
        I3_MSG_SUBSCRIBE => {
            let _ = write_i3_ipc_frame(
                &mut stream,
                I3_MSG_SUBSCRIBE,
                br#"{"success":true}"#,
                &sock_inner,
            )
            .await;
            let events: &[(u32, &[u8])] = &[
                (
                    I3_EVENT_WINDOW,
                    br#"{"change":"new","container":{"id":42,"app_id":"ghostty","name":"nvim"}}"#,
                ),
                (
                    I3_EVENT_WINDOW,
                    br#"{"change":"focus","container":{"id":42,"app_id":"ghostty","name":"nvim"}}"#,
                ),
                (
                    I3_EVENT_WORKSPACE,
                    br#"{"change":"focus","current":{"num":3}}"#,
                ),
                (
                    I3_EVENT_OUTPUT,
                    br#"{"change":"added","output":{"name":"DP-1","active":true}}"#,
                ),
                (
                    I3_EVENT_OUTPUT,
                    br#"{"change":"removed","output":{"name":"HDMI-A-1","active":false}}"#,
                ),
                (
                    I3_EVENT_WINDOW,
                    br#"{"change":"close","container":{"id":42}}"#,
                ),
                (I3_EVENT_SHUTDOWN, br#"{"change":"exit"}"#),
            ];
            for (ev_type, payload) in events {
                let _ = write_i3_ipc_frame(&mut stream, *ev_type, payload, &sock_inner).await;
            }
        }
        _ => {}
    }
}

async fn spawn_sway_harness(
    fail_commands: bool,
    is_swayfx: bool,
) -> Result<ContractHarness, Box<dyn std::error::Error>> {
    let tempdir = TempDirGuard::new("sway-contract")?;
    let sock_path = tempdir.path().join("sway.sock");
    let listener = UnixListener::bind(&sock_path)?;
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let sock_srv = sock_path.clone();

    let rec_cmd = Arc::clone(&recorded);
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let rec_inner = Arc::clone(&rec_cmd);
            let sock_inner = sock_srv.clone();
            tokio::spawn(handle_sway_mock_connection(
                stream,
                sock_inner,
                rec_inner,
                fail_commands,
                is_swayfx,
            ));
        }
    });

    let backend = SwayBackend::from_socket_path(sock_path);
    Ok(ContractHarness {
        backend: Box::new(backend),
        expected_name: "sway",
        window_id: "42",
        recorded_commands: recorded,
        kdl_fragment_path: None,
        tasks: vec![server_task],
        _tempdir: tempdir,
    })
}

async fn assert_shared_contract(
    harness: &ContractHarness,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(harness.backend.name(), harness.expected_name);

    let mut batch = CompositorBatch::new();
    batch.push(CompositorAction::ApplyGeometry(GeometryConfig {
        rounding: 14,
        border_size: 2,
        gaps_in: 6,
        gaps_out: 12,
    }));
    batch.push(CompositorAction::ApplyEffects(EffectsConfig {
        blur_enabled: true,
        blur_size: 8,
        blur_passes: 3,
        wallpaper_transition: None,
        screen_shader: None,
    }));
    batch.push(CompositorAction::SetActiveBorderColor(HexColor::new(
        "#34d399",
    )?));
    harness.backend.dispatch_batch(&batch).await?;

    harness
        .backend
        .set_keyboard_layout(&KeyboardLayout::new("latam")?)
        .await?;
    harness
        .backend
        .set_pointer_accel(PointerAccelProfile::Flat)
        .await?;
    harness.backend.switch_workspace(3).await?;
    harness.backend.move_window_to_workspace(2).await?;

    let rule = SurgicalWindowRule::for_window(WindowId::new(harness.window_id)?)
        .with_border_color(HexColor::new("#ff5555")?)
        .with_opacity(0.92)
        .with_floating_centered(FeatureToggle::Enabled);
    harness.backend.apply_surgical_rule(&rule).await?;

    let snapshot = harness.backend.query_workspace_snapshot().await?;
    assert_eq!(
        snapshot,
        Some(WorkspaceSnapshot {
            active_workspace: 2,
            occupied_workspaces: vec![1, 2, 4],
            active_window_class: Some("firefox".to_owned()),
        })
    );

    let mut listener = harness
        .backend
        .clone_event_listener()
        .ok_or("backend must provide an event listener")?;
    let mut streamed = Vec::new();
    while let Some(event) = listener.next_event().await? {
        streamed.push(event);
    }

    assert_eq!(
        streamed,
        vec![
            CompositorEvent::WindowOpened {
                window_id: WindowId::new(harness.window_id)?,
                class: "ghostty".to_owned(),
                title: "nvim".to_owned(),
            },
            CompositorEvent::WindowFocused {
                window_id: WindowId::new(harness.window_id)?,
            },
            CompositorEvent::WorkspaceFocused { id: 3 },
            CompositorEvent::MonitorAdded {
                monitor: MonitorName::new("DP-1")?,
            },
            CompositorEvent::MonitorRemoved {
                monitor: MonitorName::new("HDMI-A-1")?,
            },
            CompositorEvent::WindowClosed {
                window_id: WindowId::new(harness.window_id)?,
            },
        ]
    );

    let commands = harness.recorded_commands.lock().await;
    assert!(commands.len() >= 6);

    if let Some(kdl_path) = &harness.kdl_fragment_path {
        let kdl = fs::read_to_string(kdl_path)?;
        assert!(kdl.contains("gaps 6"));
        assert!(kdl.contains("left 12"));
        assert!(kdl.contains("width 2"));
        assert!(kdl.contains("geometry-corner-radius 14"));
        assert!(kdl.contains("active-color \"#34d399\""));
        assert!(kdl.contains("layout \"latam\""));
        assert!(kdl.contains("accel-profile \"flat\""));
        assert!(kdl.contains("opacity 0.92"));
        assert!(kdl.contains("active-color \"#ff5555\""));
    }

    Ok(())
}

#[tokio::test]
async fn hyprland_backend_satisfies_shared_compositor_contract()
-> Result<(), Box<dyn std::error::Error>> {
    let harness = spawn_hyprland_harness(false).await?;
    assert_shared_contract(&harness).await
}

#[tokio::test]
async fn niri_backend_satisfies_shared_compositor_contract()
-> Result<(), Box<dyn std::error::Error>> {
    let harness = spawn_niri_harness(false).await?;
    assert_shared_contract(&harness).await
}

#[tokio::test]
async fn sway_backend_satisfies_shared_compositor_contract()
-> Result<(), Box<dyn std::error::Error>> {
    let vanilla = spawn_sway_harness(false, false).await?;
    assert_shared_contract(&vanilla).await?;
    let swayfx = spawn_sway_harness(false, true).await?;
    assert_shared_contract(&swayfx).await
}

#[tokio::test]
async fn sway_backend_emits_full_border_palette_and_layout_commands()
-> Result<(), Box<dyn std::error::Error>> {
    let harness = spawn_sway_harness(false, false).await?;
    let mut batch = CompositorBatch::new();
    batch.push(CompositorAction::ApplyGeometry(GeometryConfig {
        rounding: 12,
        border_size: 2,
        gaps_in: 6,
        gaps_out: 10,
    }));
    batch.push(CompositorAction::SetActiveBorderColor(HexColor::new(
        "#34d399",
    )?));
    harness.backend.dispatch_batch(&batch).await?;
    let commands = harness.recorded_commands.lock().await;
    let joined = commands.join(" || ");
    assert!(joined.contains("default_border pixel 2"));
    assert!(joined.contains("default_floating_border pixel 2"));
    assert!(joined.contains("client.focused #34d399"));
    assert!(joined.contains("client.focused_inactive"));
    assert!(joined.contains("client.unfocused"));
    assert!(joined.contains("client.urgent"));
    assert!(!joined.contains("corner_radius"));
    assert!(!joined.contains("layer_effects"));
    Ok(())
}

#[tokio::test]
async fn both_backends_propagate_protocol_errors_consistently()
-> Result<(), Box<dyn std::error::Error>> {
    let hypr = spawn_hyprland_harness(true).await?;
    let hypr_err = hypr.backend.switch_workspace(2).await;
    assert!(matches!(
        hypr_err,
        Err(CompositorError::ProtocolReply {
            compositor: "hyprland",
            ..
        })
    ));

    let niri = spawn_niri_harness(true).await?;
    let niri_err = niri.backend.switch_workspace(2).await;
    assert!(matches!(
        niri_err,
        Err(CompositorError::ProtocolReply {
            compositor: "niri",
            ..
        })
    ));

    let sway = spawn_sway_harness(true, false).await?;
    let sway_err = sway.backend.switch_workspace(2).await;
    assert!(matches!(
        sway_err,
        Err(CompositorError::ProtocolReply {
            compositor: "sway",
            ..
        })
    ));
    Ok(())
}

struct MockWaylandStdTransport {
    commands: Arc<Mutex<Vec<aether_compositor::WaylandStdCommand>>>,
    events: std::collections::VecDeque<aether_compositor::WaylandStdProtocolEvent>,
}

impl aether_compositor::WaylandStdTransport for MockWaylandStdTransport {
    fn send_command<'a>(
        &'a self,
        cmd: aether_compositor::WaylandStdCommand,
    ) -> aether_compositor::BackendFuture<'a, ()> {
        Box::pin(async move {
            self.commands.lock().await.push(cmd);
            Ok(())
        })
    }

    fn next_event<'a>(
        &'a mut self,
    ) -> aether_compositor::BackendFuture<'a, Option<aether_compositor::WaylandStdProtocolEvent>>
    {
        let next = self.events.pop_front();
        Box::pin(async move { Ok(next) })
    }

    fn clone_listener(&self) -> Option<Box<dyn aether_compositor::WaylandStdTransport>> {
        None
    }
}

#[tokio::test]
async fn labwc_wayland_std_reduces_workspace_toplevel_events_and_writes_themerc_override()
-> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{
        EXT_WORKSPACE_STATE_ACTIVE, ExtWorkspaceEvent, ForeignToplevelEvent, WaylandStdBackend,
        WaylandStdCommand, WaylandStdFlavor, WaylandStdProtocolEvent,
    };

    let commands = Arc::new(Mutex::new(Vec::new()));
    let events = std::collections::VecDeque::from([
        WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::GroupCreated {
            group_id: "g0".to_owned(),
        }),
        WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceCreated {
            id: "ws-1".to_owned(),
            group_id: "g0".to_owned(),
        }),
        WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceName {
            id: "ws-1".to_owned(),
            name: "1".to_owned(),
        }),
        WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceCreated {
            id: "ws-2".to_owned(),
            group_id: "g0".to_owned(),
        }),
        WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceName {
            id: "ws-2".to_owned(),
            name: "2".to_owned(),
        }),
        WaylandStdProtocolEvent::Workspace(ExtWorkspaceEvent::WorkspaceState {
            id: "ws-2".to_owned(),
            state_mask: EXT_WORKSPACE_STATE_ACTIVE,
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Created {
            handle: "101".to_owned(),
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::AppId {
            handle: "101".to_owned(),
            app_id: "foot".to_owned(),
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Title {
            handle: "101".to_owned(),
            title: "Shell".to_owned(),
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Activated {
            handle: "101".to_owned(),
            active: true,
        }),
    ]);

    let mut backend = WaylandStdBackend::with_transport(
        WaylandStdFlavor::Labwc,
        Box::new(MockWaylandStdTransport {
            commands: Arc::clone(&commands),
            events,
        }),
    );
    assert_eq!(backend.name(), "labwc");
    assert_eq!(
        backend.next_event().await?,
        Some(CompositorEvent::WorkspaceCreated { id: 1 })
    );
    assert_eq!(
        backend.next_event().await?,
        Some(CompositorEvent::WorkspaceCreated { id: 2 })
    );
    assert_eq!(
        backend.next_event().await?,
        Some(CompositorEvent::WorkspaceFocused { id: 2 })
    );
    assert_eq!(
        backend.next_event().await?,
        Some(CompositorEvent::ActiveWindowChanged {
            class: Some("foot".to_owned()),
            title: "Shell".to_owned(),
        })
    );
    let snap = backend.current_snapshot();
    assert_eq!(snap.active_workspace, 2);
    assert_eq!(snap.occupied_workspaces, vec![1, 2]);
    assert_eq!(snap.active_window_class.as_deref(), Some("foot"));

    backend.switch_workspace(3).await?;
    assert_eq!(
        commands.lock().await.as_slice(),
        &[WaylandStdCommand::ActivateWorkspace { id: 3 }]
    );
    Ok(())
}

#[test]
fn labwc_writes_isolated_themerc_override_atomically() -> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{
        LABWC_THEMERC_OVERRIDE_FILENAME, LabwcThemeConfig, write_labwc_themerc_override_atomic,
    };

    let tmp = TempDirGuard::new("labwc-themerc")?;
    let rc_xml = tmp.path().join("rc.xml");
    fs::write(&rc_xml, b"<labwc_config/>")?;
    let out_dir = tmp.path().join("generated/labwc");
    let cfg = LabwcThemeConfig {
        border_width: 2,
        active_border: HexColor::new("#7aa2f7")?,
        inactive_border: HexColor::new("#414868")?,
        active_title_bg: HexColor::new("#1a1b26")?,
        inactive_title_bg: HexColor::new("#16161e")?,
        active_text: HexColor::new("#c0caf5")?,
        inactive_text: HexColor::new("#565f89")?,
        titlebar_padding_x: 10,
        titlebar_padding_y: 6,
    };
    let written = write_labwc_themerc_override_atomic(&out_dir, &cfg)?;
    assert_eq!(written, out_dir.join(LABWC_THEMERC_OVERRIDE_FILENAME));
    let text = fs::read_to_string(&written)?;
    assert!(text.contains("border.width: 2"));
    assert!(text.contains("window.active.border.color: #7aa2f7"));
    assert_eq!(fs::read(&rc_xml)?, b"<labwc_config/>");
    Ok(())
}

#[tokio::test]
async fn mangowc_wayland_std_parses_dwl_ipc_tags_and_tracks_active_toplevel()
-> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{
        ForeignToplevelEvent, WaylandStdBackend, WaylandStdFlavor, WaylandStdProtocolEvent,
        parse_dwl_ipc_tag_line,
    };

    let tag_ev = parse_dwl_ipc_tag_line("DP-1 tags 13 4 0").ok_or_else(|| {
        CompositorError::ProtocolReply {
            compositor: "mangowc",
            detail: "expected valid dwl tag line".to_owned(),
        }
    })?;
    let commands = Arc::new(Mutex::new(Vec::new()));
    let events = std::collections::VecDeque::from([
        WaylandStdProtocolEvent::DwlTag(tag_ev),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Created {
            handle: "202".to_owned(),
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::AppId {
            handle: "202".to_owned(),
            app_id: "kitty".to_owned(),
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Activated {
            handle: "202".to_owned(),
            active: true,
        }),
    ]);

    let mut backend = WaylandStdBackend::with_transport(
        WaylandStdFlavor::Mangowc,
        Box::new(MockWaylandStdTransport { commands, events }),
    );
    assert_eq!(backend.name(), "mangowc");
    assert_eq!(
        backend.next_event().await?,
        Some(CompositorEvent::WorkspaceFocused { id: 3 })
    );
    let snap = backend.current_snapshot();
    assert_eq!(snap.active_workspace, 3);
    assert_eq!(snap.occupied_workspaces, vec![1, 3, 4]);
    assert_eq!(
        backend.next_event().await?,
        Some(CompositorEvent::ActiveWindowChanged {
            class: Some("kitty".to_owned()),
            title: String::new(),
        })
    );
    assert!(backend.move_window_to_workspace(2).await.is_err());
    Ok(())
}

struct MockRiverctlTransport {
    plans: Arc<Mutex<Vec<aether_compositor::RiverctlCommandPlan>>>,
}

impl aether_compositor::RiverctlTransport for MockRiverctlTransport {
    fn execute<'a>(
        &'a self,
        plan: &'a aether_compositor::RiverctlCommandPlan,
    ) -> aether_compositor::BackendFuture<'a, ()> {
        let owned = plan.clone();
        Box::pin(async move {
            self.plans.lock().await.push(owned);
            Ok(())
        })
    }
}

#[tokio::test]
async fn river_backend_maps_bitmasks_and_dispatches_batch_commands()
-> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{
        RiverBackend, decode_river_tag_mask, encode_river_tag_mask, map_river_status_to_workspaces,
    };

    let recorded = Arc::new(Mutex::new(Vec::new()));
    let backend = RiverBackend::with_transport(Box::new(MockRiverctlTransport {
        plans: Arc::clone(&recorded),
    }));
    assert_eq!(backend.name(), "river");

    let mask = encode_river_tag_mask(&[2, 5])?;
    assert_eq!(decode_river_tag_mask(mask), vec![2, 5]);
    assert!(encode_river_tag_mask(&[0]).is_err());
    assert!(encode_river_tag_mask(&[33]).is_err());

    let mapped = map_river_status_to_workspaces(mask, 0b0001, 0b1000);
    assert_eq!(mapped.snapshot.occupied_workspaces, vec![1, 2, 4, 5]);
    assert_eq!(mapped.urgent_tags, vec![4]);

    let mut batch = CompositorBatch::new();
    batch.push(CompositorAction::ApplyGeometry(GeometryConfig {
        rounding: 10,
        border_size: 2,
        gaps_in: 6,
        gaps_out: 10,
    }));
    batch.push(CompositorAction::SetActiveBorderColor(HexColor::new(
        "#34d399",
    )?));
    batch.push(CompositorAction::SwitchWorkspace(3));
    backend.dispatch_batch(&batch).await?;

    let plans = recorded.lock().await;
    assert_eq!(plans.len(), 3);
    assert_eq!(plans[0].args, vec!["border-width", "2"]);
    assert_eq!(plans[1].args, vec!["border-color-focused", "0x34d399"]);
    assert_eq!(plans[2].args, vec!["set-focused-tags", "4"]);
    Ok(())
}

#[tokio::test]
async fn niri_mock_socket_tracks_overview_and_dispatches_niri_actions()
-> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::NiriStripReducer;
    use aether_protocol::NiriAction;

    let tempdir = TempDirGuard::new("niri-tier1")?;
    let sock_path = tempdir.path().join("niri.sock");
    let listener = UnixListener::bind(&sock_path)?;
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let rec_cmd = Arc::clone(&recorded);

    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let rec_inner = Arc::clone(&rec_cmd);
            tokio::spawn(async move {
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).await.ok().unwrap_or(0) == 0 {
                    return;
                }
                let trimmed = line.trim().to_owned();
                if trimmed == "\"EventStream\"" {
                    let events = concat!(
                        r#"{"OverviewOpenedOrClosed":{"is_open":true}}"#,
                        "\n",
                        r#"{"OverviewOpenedOrClosed":{"is_open":false}}"#,
                        "\n"
                    );
                    let mut stream = reader.into_inner();
                    let _ = stream.write_all(events.as_bytes()).await;
                    let _ = stream.shutdown().await;
                    return;
                }
                rec_inner.lock().await.push(trimmed);
                let mut stream = reader.into_inner();
                let _ = stream.write_all(b"{\"Ok\":\"Handled\"}\n").await;
                let _ = stream.shutdown().await;
            });
        }
    });

    let backend = NiriBackend::from_socket_path(sock_path);
    backend
        .dispatch_niri_action(NiriAction::ToggleOverview)
        .await?;
    backend
        .dispatch_niri_action(NiriAction::FocusColumn { index: 2 })
        .await?;
    backend
        .dispatch_niri_action(NiriAction::ToggleColumnTabbed)
        .await?;
    backend
        .dispatch_niri_action(NiriAction::CenterColumn)
        .await?;

    let mut listener_backend = backend
        .clone_event_listener()
        .ok_or("niri backend must provide an event listener")?;
    assert_eq!(
        listener_backend.next_event().await?,
        Some(CompositorEvent::OverviewChanged { is_open: true })
    );
    assert_eq!(
        listener_backend.next_event().await?,
        Some(CompositorEvent::OverviewChanged { is_open: false })
    );

    let sent = recorded.lock().await;
    assert_eq!(
        sent.as_slice(),
        &[
            r#"{"Action":{"ToggleOverview":{}}}"#.to_owned(),
            r#"{"Action":{"FocusColumn":{"index":2}}}"#.to_owned(),
            r#"{"Action":{"ToggleColumnTabbedDisplay":{}}}"#.to_owned(),
            r#"{"Action":{"CenterColumn":{}}}"#.to_owned(),
        ]
    );

    let workspaces_json = r#"{"Workspaces":[{"id":1,"idx":1,"is_active":true,"is_focused":true,"active_window_id":10},{"id":2,"idx":2,"is_active":false,"is_focused":false,"active_window_id":null}]}"#;
    let windows_json = r#"{"Windows":[{"id":10,"workspace_id":1,"app_id":"kitty","is_floating":false,"is_focused":true,"layout":{"pos_in_scrolling_layout":[1,1],"tile_size":[900.0,1000.0]}},{"id":11,"workspace_id":1,"app_id":"firefox","is_floating":false,"is_focused":false,"layout":{"pos_in_scrolling_layout":[2,1],"tile_size":[900.0,1000.0]}},{"id":12,"workspace_id":1,"app_id":"code","is_floating":false,"is_focused":false,"layout":{"pos_in_scrolling_layout":[2,2],"tile_size":[900.0,1000.0]}}]}"#;
    let mut reducer = NiriStripReducer::from_snapshots(workspaces_json, windows_json, false);
    let strip = reducer.reduce_strip_state();
    assert_eq!(strip.active_columns.len(), 2);
    assert_eq!(strip.active_columns[0].window_count, 1);
    assert_eq!(strip.active_columns[1].window_count, 2);
    assert!(!strip.overview_open);
    assert!(reducer.apply_event_json_line(r#"{"OverviewOpenedOrClosed":{"is_open":true}}"#));
    assert!(reducer.reduce_strip_state().overview_open);

    server_task.abort();
    Ok(())
}

#[tokio::test]
async fn hyprland_mock_socket_tracks_activespecial_events() -> Result<(), Box<dyn std::error::Error>>
{
    let tempdir = TempDirGuard::new("hypr-special")?;
    let cmd_sock = tempdir.path().join("hypr.sock");
    let evt_sock = tempdir.path().join("hypr2.sock");
    let _cmd_listener = UnixListener::bind(&cmd_sock)?;
    let evt_listener = UnixListener::bind(&evt_sock)?;

    let evt_task = tokio::spawn(async move {
        if let Ok((mut stream, _)) = evt_listener.accept().await {
            let events = concat!(
                "activespecial>>special:magic,DP-1\n",
                "activespecialv2>>scratch,eDP-1\n",
                "activespecial>>,DP-1\n"
            );
            let _ = stream.write_all(events.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });

    let backend = HyprlandBackend::from_paths(HyprlandPaths::new(cmd_sock, evt_sock));
    let mut listener = backend
        .clone_event_listener()
        .ok_or("hyprland backend must provide an event listener")?;
    assert_eq!(
        listener.next_event().await?,
        Some(CompositorEvent::SpecialWorkspaceChanged {
            name: Some("magic".to_owned()),
        })
    );
    assert_eq!(
        listener.next_event().await?,
        Some(CompositorEvent::SpecialWorkspaceChanged {
            name: Some("scratch".to_owned()),
        })
    );
    assert_eq!(
        listener.next_event().await?,
        Some(CompositorEvent::SpecialWorkspaceChanged { name: None })
    );

    evt_task.abort();
    Ok(())
}

async fn handle_sway_tier1_mock_conn(
    mut stream: tokio::net::UnixStream,
    sock_inner: PathBuf,
    rec_inner: Arc<Mutex<Vec<String>>>,
) {
    use aether_compositor::{I3_EVENT_MODE, I3_MSG_GET_BINDING_STATE};
    let Ok(Some(req)) = read_i3_ipc_frame(&mut stream, &sock_inner).await else {
        return;
    };
    match req.msg_type {
        I3_MSG_GET_VERSION => {
            let body = br#"{"human_readable":"1.12","variant":"sway"}"#;
            let _ = write_i3_ipc_frame(&mut stream, I3_MSG_GET_VERSION, body, &sock_inner).await;
        }
        I3_MSG_GET_WORKSPACES => {
            let body = br#"[{"num":1,"name":"1:code","focused":true,"visible":true,"urgent":true,"output":"DP-1"}]"#;
            let _ = write_i3_ipc_frame(&mut stream, I3_MSG_GET_WORKSPACES, body, &sock_inner).await;
        }
        I3_MSG_GET_TREE => {
            let body = br#"{"id":1,"type":"root","layout":"splith","nodes":[{"id":2,"type":"output","name":"__i3","layout":"output","nodes":[{"id":3,"type":"workspace","name":"__i3_scratch","layout":"splith","nodes":[],"floating_nodes":[{"id":77,"type":"floating_con","app_id":"foot","name":"term","marks":["sp"]}]}]},{"id":10,"type":"con","layout":"tabbed","nodes":[{"id":11,"type":"con","focused":true,"app_id":"kitty","name":"nvim","marks":["dev"]}]}]}"#;
            let _ = write_i3_ipc_frame(&mut stream, I3_MSG_GET_TREE, body, &sock_inner).await;
        }
        I3_MSG_GET_BINDING_STATE => {
            let body = br#"{"name":"resize"}"#;
            let _ =
                write_i3_ipc_frame(&mut stream, I3_MSG_GET_BINDING_STATE, body, &sock_inner).await;
        }
        I3_MSG_RUN_COMMAND => {
            if let Ok(cmd) = req.payload_str() {
                rec_inner.lock().await.push(cmd.to_owned());
            }
            let _ = write_i3_ipc_frame(
                &mut stream,
                I3_MSG_RUN_COMMAND,
                br#"[{"success":true}]"#,
                &sock_inner,
            )
            .await;
        }
        I3_MSG_SUBSCRIBE => {
            let _ = write_i3_ipc_frame(
                &mut stream,
                I3_MSG_SUBSCRIBE,
                br#"{"success":true}"#,
                &sock_inner,
            )
            .await;
            let _ = write_i3_ipc_frame(
                &mut stream,
                I3_EVENT_MODE,
                br#"{"change":"resize"}"#,
                &sock_inner,
            )
            .await;
            let _ = write_i3_ipc_frame(
                &mut stream,
                I3_EVENT_MODE,
                br#"{"change":"default"}"#,
                &sock_inner,
            )
            .await;
            let _ = write_i3_ipc_frame(
                &mut stream,
                I3_EVENT_SHUTDOWN,
                br#"{"change":"exit"}"#,
                &sock_inner,
            )
            .await;
        }
        _ => {}
    }
}

#[tokio::test]
async fn sway_mock_i3_ipc_tracks_mode_tree_actions_and_config_isolation()
-> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{SwayThemeConfigInput, render_sway_theme_conf};
    use aether_protocol::{SwayAction, SwayContainerLayout, SwayLayoutTarget};

    let tempdir = TempDirGuard::new("sway-tier1")?;
    let sock_path = tempdir.path().join("sway.sock");
    let listener = UnixListener::bind(&sock_path)?;
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let sock_srv = sock_path.clone();
    let rec_cmd = Arc::clone(&recorded);

    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(handle_sway_tier1_mock_conn(
                stream,
                sock_srv.clone(),
                Arc::clone(&rec_cmd),
            ));
        }
    });

    let backend = SwayBackend::from_socket_path(sock_path);
    let sway_state = backend
        .query_sway_state()
        .await?
        .ok_or("expected sway_state from SwayBackend")?;
    assert_eq!(sway_state.binding_mode, "resize");
    assert_eq!(sway_state.focused_layout, SwayContainerLayout::Tabbed);
    assert_eq!(sway_state.focused_marks, vec!["dev"]);
    assert_eq!(sway_state.scratchpad_count, 1);
    assert!(!sway_state.is_swayfx);
    assert_eq!(sway_state.workspaces.len(), 1);
    assert!(sway_state.workspaces[0].urgent);

    backend
        .dispatch_sway_action(SwayAction::SetLayout {
            target: SwayLayoutTarget::Tabbed,
        })
        .await?;
    backend
        .dispatch_sway_action(SwayAction::FocusParent)
        .await?;
    backend
        .dispatch_sway_action(SwayAction::ExitBindingMode)
        .await?;

    let mut listener_backend = backend
        .clone_event_listener()
        .ok_or("sway backend must provide an event listener")?;
    assert_eq!(
        listener_backend.next_event().await?,
        Some(CompositorEvent::BindingModeChanged {
            mode: "resize".to_owned(),
        })
    );
    assert_eq!(
        listener_backend.next_event().await?,
        Some(CompositorEvent::BindingModeChanged {
            mode: "default".to_owned(),
        })
    );

    assert_eq!(
        recorded.lock().await.as_slice(),
        &[
            "layout tabbed".to_owned(),
            "focus parent".to_owned(),
            "mode \"default\"".to_owned(),
        ]
    );

    let vanilla_input = SwayThemeConfigInput::default_dark(HexColor::new("#7aa2f7")?);
    let vanilla_conf = render_sway_theme_conf(&vanilla_input);
    assert!(!vanilla_conf.contains("corner_radius"));
    assert!(!vanilla_conf.contains("blur"));
    assert!(!vanilla_conf.contains("shadows"));
    assert!(!vanilla_conf.contains("layer_effects"));

    let mut fx_input = vanilla_input;
    fx_input.is_swayfx = true;
    let fx_conf = render_sway_theme_conf(&fx_input);
    assert!(fx_conf.contains("corner_radius 8"));
    assert!(fx_conf.contains("blur enable"));
    assert!(fx_conf.contains("shadows enable"));
    assert!(fx_conf.contains("layer_effects \"quickshell\""));

    server_task.abort();
    Ok(())
}

#[tokio::test]
async fn tier2_labwc_lifecycle_and_dark_light_themerc() -> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{
        ForeignToplevelEvent, StackingThemeInput, WaylandStdBackend, WaylandStdFlavor,
        WaylandStdProtocolEvent, render_openbox_themerc,
    };
    use aether_protocol::{LabwcWindowAction, ThemeMode};

    let commands = Arc::new(Mutex::new(Vec::new()));
    let events = std::collections::VecDeque::from([
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Created {
            handle: "tl-1".to_owned(),
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::AppId {
            handle: "tl-1".to_owned(),
            app_id: "firefox".to_owned(),
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Title {
            handle: "tl-1".to_owned(),
            title: "Docs".to_owned(),
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::StateChanged {
            handle: "tl-1".to_owned(),
            minimized: true,
            maximized: false,
            fullscreen: false,
        }),
        WaylandStdProtocolEvent::Toplevel(ForeignToplevelEvent::Activated {
            handle: "tl-1".to_owned(),
            active: true,
        }),
    ]);
    let mut backend = WaylandStdBackend::with_transport(
        WaylandStdFlavor::Labwc,
        Box::new(MockWaylandStdTransport {
            commands: Arc::clone(&commands),
            events,
        }),
    );
    let _ = backend.next_event().await?;
    let tb = backend
        .query_labwc_taskbar()
        .await?
        .ok_or("expected labwc taskbar")?;
    assert_eq!(tb.windows.len(), 1);
    assert!(tb.windows[0].is_minimized);
    assert!(tb.windows[0].is_active);
    backend
        .dispatch_labwc_action(LabwcWindowAction::Focus {
            handle_id: "tl-1".to_owned(),
        })
        .await?;
    let dark = render_openbox_themerc(&StackingThemeInput::from_mode_and_accent(
        ThemeMode::Dark,
        HexColor::new("#7aa2f7")?,
    ));
    let light = render_openbox_themerc(&StackingThemeInput::from_mode_and_accent(
        ThemeMode::Light,
        HexColor::new("#2e3440")?,
    ));
    assert!(dark.contains("window.active.title.bg.color: #1e2030"));
    assert!(light.contains("window.active.title.bg.color: #f4f1ea"));
    Ok(())
}

#[test]
fn tier2_mangowc_tags_layouts_and_theme_conf() -> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{
        MangoBackend, MangoThemeInput, UnconnectedMangoTransport, render_mangowc_theme_conf,
    };
    use aether_protocol::ThemeMode;

    let backend = MangoBackend::new(Box::new(UnconnectedMangoTransport));
    let _ = backend.apply_status_line("eDP-1 tags 13 5 4");
    let _ = backend.apply_status_line("eDP-1 layout []=");
    let _ = backend.apply_status_line("eDP-1 title foot");
    let state = backend.current_tag_state();
    assert_eq!(state.occupied_mask, 13);
    assert_eq!(state.focused_mask, 5);
    assert_eq!(state.urgent_mask, 4);
    assert_eq!(state.layout_symbol, "[]=");
    assert_eq!(state.focused_title.as_deref(), Some("foot"));

    let conf = render_mangowc_theme_conf(&MangoThemeInput::from_mode_and_focus(
        ThemeMode::Dark,
        HexColor::new("#7aa2f7")?,
        GeometryConfig {
            rounding: 4,
            border_size: 2,
            gaps_in: 4,
            gaps_out: 8,
        },
    ));
    assert!(conf.contains("focuscolor=0x7aa2f7ff"));
    assert!(conf.contains("borderpx=2"));
    Ok(())
}

#[tokio::test]
async fn tier2_river_union_bitmask_urgent_and_theme_plans() -> Result<(), Box<dyn std::error::Error>>
{
    use aether_compositor::{
        RiverBackend, RiverStatusEvent, RiverThemeInput, plan_border_color_urgent,
        plan_xcursor_theme, render_river_theme_script,
    };
    use aether_protocol::{RiverTagAction, ThemeMode};

    let recorded = Arc::new(Mutex::new(Vec::new()));
    let backend = RiverBackend::with_transport(Box::new(MockRiverctlTransport {
        plans: Arc::clone(&recorded),
    }));
    backend.apply_status_event(RiverStatusEvent::FocusedTags(0b0101));
    backend.apply_status_event(RiverStatusEvent::UrgentTags(0b0010));
    let tag_state = backend
        .query_tag_bitmask_state()
        .await?
        .ok_or("expected tag bitmask state")?;
    assert_eq!(tag_state.focused_mask, 0b0101);
    assert_eq!(tag_state.urgent_mask, 0b0010);

    backend
        .dispatch_river_action(RiverTagAction::ToggleFocusedTags { mask: 0b0010 })
        .await?;
    let urgent = plan_border_color_urgent(&HexColor::new("#f7768e")?)?;
    assert_eq!(urgent.args, vec!["border-color-urgent", "0xf7768e"]);
    let cursor = plan_xcursor_theme("Adwaita", 24);
    assert_eq!(cursor.args, vec!["xcursor-theme", "Adwaita", "24"]);
    let script = render_river_theme_script(&RiverThemeInput::from_mode_and_accent(
        ThemeMode::Dark,
        HexColor::new("#7aa2f7")?,
        2,
        "Adwaita".to_owned(),
        24,
    ));
    assert!(script.contains("riverctl border-color-focused 0x7aa2f7"));
    assert!(script.contains("riverctl xcursor-theme Adwaita 24"));
    Ok(())
}

struct MockBspc(Arc<Mutex<Vec<Vec<String>>>>);
impl aether_compositor::BspcTransport for MockBspc {
    fn execute<'a>(
        &'a self,
        plan: &'a aether_compositor::BspcCommandPlan,
    ) -> aether_compositor::BackendFuture<'a, ()> {
        let args = plan.args.clone();
        Box::pin(async move {
            self.0.lock().await.push(args);
            Ok(())
        })
    }
}

struct MockOpenbox(Arc<std::sync::atomic::AtomicUsize>);
impl aether_compositor::OpenboxTransport for MockOpenbox {
    fn reconfigure<'a>(&'a self) -> aether_compositor::BackendFuture<'a, ()> {
        let c = Arc::clone(&self.0);
        Box::pin(async move {
            c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        })
    }
}

struct MockQtile(Arc<Mutex<Vec<Vec<String>>>>);
impl aether_compositor::QtileTransport for MockQtile {
    fn execute<'a>(
        &'a self,
        plan: &'a aether_compositor::QtileCmdPlan,
    ) -> aether_compositor::BackendFuture<'a, ()> {
        let args = plan.args.clone();
        Box::pin(async move {
            self.0.lock().await.push(args);
            Ok(())
        })
    }
}

struct MockAwesome(Arc<std::sync::atomic::AtomicUsize>);
impl aether_compositor::AwesomeTransport for MockAwesome {
    fn execute<'a>(
        &'a self,
        _plan: aether_compositor::AwesomeClientPlan,
    ) -> aether_compositor::BackendFuture<'a, ()> {
        let c = Arc::clone(&self.0);
        Box::pin(async move {
            c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        })
    }
}

#[tokio::test]
async fn tier3_i3_bspwm_openbox_contract_offline() -> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{
        BspwmBackend, BspwmThemeInput, I3ClientColors, I3ThemeConfig, OpenboxBackend,
        StackingThemeInput, render_bspwm_theme_script, render_i3_theme_conf,
        render_openbox_themerc,
    };
    use aether_protocol::ThemeMode;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let accent = HexColor::new("#7aa2f7")?;
    let i3_colors = I3ClientColors {
        border: accent.clone(),
        background: accent.clone(),
        text: HexColor::new("#e5e9f0")?,
        indicator: accent.clone(),
        child_border: accent.clone(),
    };
    let i3_conf = render_i3_theme_conf(&I3ThemeConfig {
        geometry: GeometryConfig {
            rounding: 0,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 10,
        },
        focused: i3_colors.clone(),
        focused_inactive: i3_colors.clone(),
        unfocused: i3_colors.clone(),
        urgent: i3_colors,
    });
    assert!(i3_conf.contains("default_border pixel 2"));

    let bspc_log = Arc::new(Mutex::new(Vec::new()));
    let bspwm = BspwmBackend::with_transport(Box::new(MockBspc(Arc::clone(&bspc_log))));
    assert_eq!(bspwm.name(), "bspwm");
    bspwm.switch_workspace(2).await?;
    assert_eq!(bspc_log.lock().await[0], vec!["desktop", "-f", "^2"]);
    assert!(
        render_bspwm_theme_script(&BspwmThemeInput::from_mode_and_accent(
            ThemeMode::Dark,
            accent.clone(),
            GeometryConfig {
                rounding: 0,
                border_size: 2,
                gaps_in: 6,
                gaps_out: 10,
            },
        ))?
        .contains("bspc config focused_border_color #7aa2f7")
    );

    let ob_count = Arc::new(AtomicUsize::new(0));
    let openbox = OpenboxBackend::with_transport(Box::new(MockOpenbox(Arc::clone(&ob_count))));
    assert_eq!(openbox.name(), "openbox");
    openbox.dispatch_batch(&CompositorBatch::new()).await?;
    assert_eq!(ob_count.load(Ordering::Relaxed), 1);
    assert!(
        render_openbox_themerc(&StackingThemeInput::from_mode_and_accent(
            ThemeMode::Light,
            accent,
        ))
        .contains("window.active.title.bg.color: #f4f1ea")
    );
    Ok(())
}

#[tokio::test]
async fn tier3_qtile_awesome_contract_offline() -> Result<(), Box<dyn std::error::Error>> {
    use aether_compositor::{
        AwesomeBackend, AwesomeThemeInput, QtileBackend, QtileThemeInput,
        render_awesome_beautiful_lua, render_qtile_palette_py,
    };
    use aether_protocol::ThemeMode;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let accent = HexColor::new("#7aa2f7")?;
    let qtile_log = Arc::new(Mutex::new(Vec::new()));
    let qtile = QtileBackend::with_transport(Box::new(MockQtile(Arc::clone(&qtile_log))));
    assert_eq!(qtile.name(), "qtile");
    qtile.switch_workspace(3).await?;
    assert_eq!(
        qtile_log.lock().await[0],
        vec!["cmd-obj", "-o", "group", "3", "-f", "toscreen"]
    );
    assert!(
        render_qtile_palette_py(&QtileThemeInput::from_mode_and_accent(
            "obsidian-eden",
            ThemeMode::Dark,
            accent.clone(),
        ))?
        .contains("THEME_MODE: str = \"dark\"")
    );

    let aw_count = Arc::new(AtomicUsize::new(0));
    let awesome = AwesomeBackend::with_transport(Box::new(MockAwesome(Arc::clone(&aw_count))));
    assert_eq!(awesome.name(), "awesome");
    awesome.dispatch_batch(&CompositorBatch::new()).await?;
    assert_eq!(aw_count.load(Ordering::Relaxed), 1);
    assert!(
        render_awesome_beautiful_lua(&AwesomeThemeInput::from_mode_and_accent(
            "e-ink-paper",
            ThemeMode::Light,
            accent,
        ))?
        .contains("bg_normal = \"#f4f1ea\"")
    );
    Ok(())
}
