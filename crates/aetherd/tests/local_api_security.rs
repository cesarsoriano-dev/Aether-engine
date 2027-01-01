#![forbid(unsafe_code)]

use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use aether_core::{LocalApiBearerToken, LocalApiConfig, XdgPaths};
use aether_protocol::{IpcEventPayload, ThemeId};
use aetherd::local_api_server::{LocalApiRuntimeConfig, spawn_local_api_server};
use aetherd::state::DaemonState;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{Mutex, watch};

fn sample_token() -> String {
    "aether_p092_security_test_token_0123456789abcdef".to_owned()
}

fn build_state(dir: &Path) -> Result<Arc<Mutex<DaemonState>>, Box<dyn std::error::Error>> {
    let xdg = XdgPaths::from_roots(dir.join("state"), dir.join("cache"));
    let config_home = dir.join("config");
    let themes_root = dir.join("themes");
    fs::create_dir_all(&themes_root)?;
    let state = DaemonState::load_or_default(xdg, themes_root, config_home)?;
    Ok(Arc::new(Mutex::new(state)))
}

async fn spawn_test_server(
    dir: &Path,
    max_body_bytes: usize,
    max_requests_per_minute: u32,
) -> Result<(SocketAddr, Arc<Mutex<DaemonState>>, watch::Sender<bool>), Box<dyn std::error::Error>>
{
    let state = build_state(dir)?;
    let sock = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = sock.local_addr()?.port();
    drop(sock);
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let runtime = LocalApiRuntimeConfig {
        config: LocalApiConfig {
            enabled: true,
            bind_addr: "127.0.0.1".to_owned(),
            port,
            max_body_bytes,
            max_requests_per_minute,
        },
        token: LocalApiBearerToken::new(sample_token())?,
    };
    let addr = spawn_local_api_server(runtime, Arc::clone(&state), None, shutdown_rx).await?;
    Ok((addr, state, shutdown_tx))
}

async fn send_http(addr: SocketAddr, request: &str) -> Result<String, Box<dyn std::error::Error>> {
    let mut stream = TcpStream::connect(addr).await?;
    stream.write_all(request.as_bytes()).await?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await?;
    Ok(String::from_utf8(buf)?)
}

fn masked_ws_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mask = [0x37u8, 0xfa, 0x21, 0x3d];
    let mut frame = Vec::with_capacity(6 + payload.len());
    frame.push(0x80 | (opcode & 0x0f));
    frame.push(0x80 | u8::try_from(payload.len()).unwrap_or(0));
    frame.extend_from_slice(&mask);
    for (idx, byte) in payload.iter().enumerate() {
        frame.push(byte ^ mask[idx % 4]);
    }
    frame
}

#[tokio::test]
async fn enforces_auth_routes_methods_body_cap_and_rate_limits()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let (addr, _state, shutdown_tx) = spawn_test_server(dir.path(), 128, 4).await?;
    let token = sample_token();

    let missing_auth =
        send_http(addr, "GET /v1/status HTTP/1.1\r\nHost: localhost\r\n\r\n").await?;
    assert!(missing_auth.starts_with("HTTP/1.1 401"));

    let wrong_auth = send_http(
        addr,
        "GET /v1/status HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer wrong_token_01234567890123456789\r\n\r\n",
    )
    .await?;
    assert!(wrong_auth.starts_with("HTTP/1.1 401"));
    assert!(!wrong_auth.contains(&token));

    let ok_status = send_http(
        addr,
        &format!(
            "GET /v1/status HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\n\r\n"
        ),
    )
    .await?;
    assert!(ok_status.starts_with("HTTP/1.1 200"));
    assert!(ok_status.contains("\"local_api_enabled\":true"));
    assert!(!ok_status.contains(&token));

    let bad_slug_body = r#"{"theme_id":"../escape"}"#;
    let bad_slug = send_http(
        addr,
        &format!(
            "POST /v1/theme HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{bad_slug_body}",
            bad_slug_body.len()
        ),
    )
    .await?;
    assert!(bad_slug.starts_with("HTTP/1.1 400"));

    let valid_slug_body = r#"{"theme_id":"obsidian-eden"}"#;
    let valid_slug = send_http(
        addr,
        &format!(
            "POST /v1/theme HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{valid_slug_body}",
            valid_slug_body.len()
        ),
    )
    .await?;
    assert!(valid_slug.starts_with("HTTP/1.1 200"));
    assert!(valid_slug.contains("\"active_theme\":\"obsidian-eden\""));

    let disallowed_route = send_http(
        addr,
        &format!(
            "GET /v1/admin HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\n\r\n"
        ),
    )
    .await?;
    assert!(disallowed_route.starts_with("HTTP/1.1 404"));

    let disallowed_method = send_http(
        addr,
        &format!(
            "DELETE /v1/status HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\n\r\n"
        ),
    )
    .await?;
    assert!(disallowed_method.starts_with("HTTP/1.1 405"));

    let oversized = send_http(
        addr,
        &format!(
            "POST /v1/theme HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nContent-Length: 512\r\n\r\n"
        ),
    )
    .await?;
    assert!(oversized.starts_with("HTTP/1.1 413"));

    let rate_limited = send_http(
        addr,
        &format!(
            "GET /v1/status HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\n\r\n"
        ),
    )
    .await?;
    assert!(rate_limited.starts_with("HTTP/1.1 429"));

    let _ = shutdown_tx.send(true);
    Ok(())
}

#[tokio::test]
async fn websocket_streams_only_sanitized_events_and_handles_ping_close()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let (addr, state, shutdown_tx) = spawn_test_server(dir.path(), 4096, 20).await?;
    let token = sample_token();

    let mut stream = TcpStream::connect(addr).await?;
    let handshake = format!(
        "GET /v1/ws HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\nAuthorization: Bearer {token}\r\n\r\n"
    );
    stream.write_all(handshake.as_bytes()).await?;
    let mut head = [0u8; 256];
    let n = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut head)).await??;
    let head_str = String::from_utf8_lossy(&head[..n]);
    assert!(head_str.starts_with("HTTP/1.1 101"));

    {
        let mut guard = state.lock().await;
        guard.broadcast_ephemeral(IpcEventPayload::EcoModeChanged { enabled: true });
        guard.broadcast_ephemeral(IpcEventPayload::ThemeApplied {
            theme_id: ThemeId::new("catppuccin-mocha")?,
        });
    }

    let mut frame_buf = [0u8; 512];
    let fn_len =
        tokio::time::timeout(Duration::from_secs(2), stream.read(&mut frame_buf)).await??;
    assert!(fn_len >= 2);
    assert_eq!(frame_buf[0] & 0x0f, 0x1);
    let payload_len = usize::from(frame_buf[1] & 0x7f);
    let text = String::from_utf8(frame_buf[2..2 + payload_len].to_vec())?;
    assert!(text.contains("\"event\":\"theme_changed\""));
    assert!(text.contains("\"theme_id\":\"catppuccin-mocha\""));
    assert!(!text.contains("eco_mode_changed"));

    stream.write_all(&masked_ws_frame(0x9, b"hi")).await?;
    let mut pong_buf = [0u8; 64];
    let pn = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut pong_buf)).await??;
    assert!(pn >= 4);
    assert_eq!(pong_buf[0] & 0x0f, 0xA);
    assert_eq!(&pong_buf[2..4], b"hi");

    stream.write_all(&masked_ws_frame(0x8, &[])).await?;
    let mut close_buf = [0u8; 64];
    let cn = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut close_buf)).await??;
    assert!(cn >= 2);
    assert_eq!(close_buf[0] & 0x0f, 0x8);

    let _ = shutdown_tx.send(true);
    Ok(())
}
