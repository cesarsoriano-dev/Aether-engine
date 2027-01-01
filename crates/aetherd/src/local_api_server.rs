use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aether_compositor::CompositorBackend;
use aether_core::{
    LocalApiBearerToken, LocalApiConfig, LocalApiError, LocalApiMethod, LocalApiRateLimiter,
    LocalApiRequestMeta, LocalApiRoute, authorize_local_api_request, validate_local_api_config,
};
use aether_protocol::ThemeId;
use base64::Engine as _;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, Semaphore, watch};
use tracing::{info, warn};
use zeroize::Zeroizing;

use crate::server::sync_compositor_theme;
use crate::state::DaemonState;

const MAX_HTTP_HEADER_BYTES: usize = 8 * 1024;
const HTTP_IO_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_WS_CLIENTS: usize = 8;
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

#[derive(Debug, Clone)]
pub struct LocalApiRuntimeConfig {
    pub config: LocalApiConfig,
    pub token: LocalApiBearerToken,
}

#[derive(Debug)]
struct ParsedHttpRequest {
    method_raw: String,
    path: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

#[derive(Clone)]
struct LocalApiService {
    config: LocalApiConfig,
    token: LocalApiBearerToken,
    limiter: Arc<std::sync::Mutex<LocalApiRateLimiter>>,
    ws_slots: Arc<Semaphore>,
    state: Arc<Mutex<DaemonState>>,
    compositor: Option<Arc<dyn CompositorBackend>>,
}

#[must_use]
pub fn load_local_api_runtime_from_config_home(
    config_home: &Path,
) -> Option<LocalApiRuntimeConfig> {
    let mut config = load_local_api_config_file(config_home).unwrap_or_default();
    if env::var("AETHER_LOCAL_API_ENABLED")
        .ok()
        .is_some_and(|v| matches!(v.trim(), "1" | "true" | "TRUE"))
    {
        config.enabled = true;
    }
    if let Ok(bind_addr) = env::var("AETHER_LOCAL_API_BIND")
        && !bind_addr.trim().is_empty()
    {
        config.bind_addr = bind_addr.trim().to_owned();
    }
    if let Ok(port_raw) = env::var("AETHER_LOCAL_API_PORT")
        && let Ok(port) = port_raw.trim().parse::<u16>()
    {
        config.port = port;
    }
    if !config.enabled {
        return None;
    }
    if validate_local_api_config(&config).is_err() {
        warn!("local API config failed loopback validation; refusing to start");
        return None;
    }
    let mut raw_token = load_local_api_token_raw(config_home)?;
    match LocalApiBearerToken::new(std::mem::take(&mut *raw_token)) {
        Ok(token) => Some(LocalApiRuntimeConfig { config, token }),
        Err(err) => {
            warn!(error = %err, "local API bearer token invalid; refusing to start");
            None
        }
    }
}

fn load_local_api_config_file(config_home: &Path) -> Option<LocalApiConfig> {
    let path = config_home.join("aether").join("local-api.json");
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<LocalApiConfig>(&raw).ok()
}

fn load_local_api_token_raw(config_home: &Path) -> Option<Zeroizing<String>> {
    if let Ok(token) = env::var("AETHER_LOCAL_API_TOKEN") {
        let token = Zeroizing::new(token);
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            return Some(Zeroizing::new(trimmed.to_owned()));
        }
    }
    let path = config_home.join("aether").join("local-api.token");
    let raw = Zeroizing::new(fs::read_to_string(path).ok()?);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(Zeroizing::new(trimmed.to_owned()))
    }
}

pub async fn spawn_local_api_server(
    runtime: LocalApiRuntimeConfig,
    state: Arc<Mutex<DaemonState>>,
    compositor: Option<Arc<dyn CompositorBackend>>,
    mut shutdown: watch::Receiver<bool>,
) -> Result<SocketAddr, LocalApiError> {
    if !runtime.config.enabled {
        return Err(LocalApiError::Disabled);
    }
    let bind_addr = validate_local_api_config(&runtime.config)?;
    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|_| LocalApiError::NonLoopbackBind(bind_addr.to_string()))?;
    let local_addr = listener
        .local_addr()
        .map_err(|_| LocalApiError::NonLoopbackBind(bind_addr.to_string()))?;
    state.lock().await.set_local_api_enabled(true);

    let service = LocalApiService {
        config: runtime.config,
        token: runtime.token,
        limiter: Arc::new(std::sync::Mutex::new(LocalApiRateLimiter::default())),
        ws_slots: Arc::new(Semaphore::new(MAX_WS_CLIENTS)),
        state,
        compositor,
    };

    info!(addr = %local_addr, "aetherd opt-in loopback local API listening");

    tokio::spawn(async move {
        loop {
            tokio::select! {
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
                accepted = listener.accept() => {
                    if let Ok((stream, _peer)) = accepted {
                        let svc = service.clone();
                        let conn_shutdown = shutdown.clone();
                        tokio::spawn(async move {
                            handle_tcp_connection(stream, svc, conn_shutdown).await;
                        });
                    }
                }
            }
        }
        service.state.lock().await.set_local_api_enabled(false);
    });

    Ok(local_addr)
}

async fn handle_tcp_connection(
    mut stream: TcpStream,
    service: LocalApiService,
    shutdown: watch::Receiver<bool>,
) {
    let parsed = match read_http_request(&mut stream, service.config.max_body_bytes).await {
        Ok(req) => req,
        Err((status, msg)) => {
            let _ = write_json_response(&mut stream, status, &json!({ "error": msg })).await;
            return;
        }
    };

    let Some(method) = parse_method(&parsed.method_raw) else {
        let _ =
            write_json_response(&mut stream, 405, &json!({ "error": "method_not_allowed" })).await;
        return;
    };
    let clean_path = parsed
        .path
        .split('?')
        .next()
        .unwrap_or(parsed.path.as_str());
    let auth_header = parsed.headers.get("authorization").map(String::as_str);
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let route = {
        let mut limiter = service
            .limiter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        authorize_local_api_request(
            &service.config,
            &service.token,
            &mut limiter,
            &LocalApiRequestMeta {
                method,
                path: clean_path,
                authorization_header: auth_header,
                body_bytes: parsed.body.len(),
                now_unix_secs: now_unix,
            },
        )
    };

    let route = match route {
        Ok(r) => r,
        Err(err) => {
            let code = map_local_api_error_status(&err);
            let _ =
                write_json_response(&mut stream, code, &json!({ "error": err.to_string() })).await;
            return;
        }
    };

    dispatch_authorized_route(stream, service, route, method, parsed, shutdown).await;
}

async fn dispatch_authorized_route(
    mut stream: TcpStream,
    service: LocalApiService,
    route: LocalApiRoute,
    method: LocalApiMethod,
    parsed: ParsedHttpRequest,
    shutdown: watch::Receiver<bool>,
) {
    match (route, method) {
        (LocalApiRoute::Status, LocalApiMethod::Get) => {
            let snapshot = service.state.lock().await.active_state();
            let payload = json!({
                "active_edition": snapshot.active_edition,
                "active_theme": snapshot.active_theme,
                "mode": snapshot.mode,
                "compositor": snapshot.compositor,
                "local_api_enabled": true,
            });
            let _ = write_json_response(&mut stream, 200, &payload).await;
        }
        (LocalApiRoute::Theme, LocalApiMethod::Get) => {
            let snapshot = service.state.lock().await.active_state();
            let installed_themes: Vec<&str> = snapshot
                .available_themes
                .iter()
                .map(|summary| summary.id.as_str())
                .collect();
            let payload = json!({
                "active_theme": snapshot.active_theme,
                "mode": snapshot.mode,
                "accent_color": snapshot.accent_color,
                "installed_themes": installed_themes,
            });
            let _ = write_json_response(&mut stream, 200, &payload).await;
        }
        (LocalApiRoute::Theme, LocalApiMethod::Post) => {
            handle_post_theme(&mut stream, &service, &parsed.body).await;
        }
        (LocalApiRoute::WebSocket, LocalApiMethod::Get) => {
            handle_websocket_upgrade(stream, service, &parsed.headers, shutdown).await;
        }
        _ => {
            let _ =
                write_json_response(&mut stream, 405, &json!({ "error": "method_not_allowed" }))
                    .await;
        }
    }
}

async fn handle_post_theme(stream: &mut TcpStream, service: &LocalApiService, body: &[u8]) {
    let parsed: serde_json::Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => {
            let _ =
                write_json_response(stream, 400, &json!({ "error": "invalid_json_body" })).await;
            return;
        }
    };
    let Some(raw_theme_id) = parsed.get("theme_id").and_then(serde_json::Value::as_str) else {
        let _ = write_json_response(stream, 400, &json!({ "error": "missing_theme_id" })).await;
        return;
    };
    let theme_id = match ThemeId::new(raw_theme_id.trim()) {
        Ok(id) => id,
        Err(err) => {
            let _ = write_json_response(stream, 400, &json!({ "error": err.to_string() })).await;
            return;
        }
    };

    let apply_res = service.state.lock().await.apply_theme(theme_id.clone());
    match apply_res {
        Ok(_) => {
            sync_compositor_theme(&service.state, service.compositor.as_ref()).await;
            let _ = write_json_response(
                stream,
                200,
                &json!({ "ok": true, "active_theme": theme_id.as_str() }),
            )
            .await;
        }
        Err(err) => {
            let _ = write_json_response(stream, 500, &json!({ "error": err.to_string() })).await;
        }
    }
}

async fn write_ws_frame_with_timeout(stream: &mut TcpStream, opcode: u8, payload: &[u8]) -> bool {
    let frame = encode_ws_frame(opcode, payload);
    tokio::time::timeout(HTTP_IO_TIMEOUT, async {
        stream.write_all(&frame).await?;
        stream.flush().await
    })
    .await
    .is_ok_and(|res| res.is_ok())
}

fn filter_ws_public_event(line: &str) -> Option<String> {
    let envelope: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let payload = envelope.get("payload")?;
    let kind = payload.get("type")?.as_str()?;
    let revision = envelope.get("revision").and_then(serde_json::Value::as_u64);
    let sanitized = match kind {
        "theme_applied" => {
            let theme_id = payload.get("theme_id")?.as_str()?;
            json!({
                "event": "theme_changed",
                "revision": revision,
                "theme_id": theme_id,
            })
        }
        "edition_changed" => json!({
            "event": "edition_changed",
            "revision": revision,
            "edition": payload.get("edition"),
        }),
        "workspace_state_changed" => json!({
            "event": "workspace_changed",
            "revision": revision,
            "active_workspace": payload.get("active_workspace"),
            "occupied_workspaces": payload.get("occupied_workspaces"),
        }),
        _ => return None,
    };
    serde_json::to_string(&sanitized).ok()
}

fn decode_ws_control_payload(buf: &[u8]) -> Option<(u8, Vec<u8>)> {
    if buf.len() < 2 {
        return None;
    }
    let opcode = buf[0] & 0x0f;
    let masked = (buf[1] & 0x80) != 0;
    let payload_len = usize::from(buf[1] & 0x7f);
    if payload_len > 125 {
        return Some((opcode, Vec::new()));
    }
    let header_len = if masked { 6 } else { 2 };
    if buf.len() < header_len + payload_len {
        return None;
    }
    let mut payload = Vec::with_capacity(payload_len);
    for idx in 0..payload_len {
        let raw = buf[header_len + idx];
        let byte = if masked {
            raw ^ buf[2 + (idx % 4)]
        } else {
            raw
        };
        payload.push(byte);
    }
    Some((opcode, payload))
}

async fn handle_websocket_upgrade(
    mut stream: TcpStream,
    service: LocalApiService,
    headers: &BTreeMap<String, String>,
    mut shutdown: watch::Receiver<bool>,
) {
    let Some(ws_key) = headers.get("sec-websocket-key") else {
        let _ = write_json_response(&mut stream, 400, &json!({ "error": "missing_ws_key" })).await;
        return;
    };
    let Ok(_permit) = Arc::clone(&service.ws_slots).try_acquire_owned() else {
        let _ = write_json_response(&mut stream, 429, &json!({ "error": "ws_client_limit" })).await;
        return;
    };
    let accept = compute_ws_accept(ws_key.trim());
    let handshake = format!(
        "HTTP/1.1 101 Switching Protocols\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    let handshake_ok = tokio::time::timeout(HTTP_IO_TIMEOUT, async {
        stream.write_all(handshake.as_bytes()).await?;
        stream.flush().await
    })
    .await
    .is_ok_and(|res| res.is_ok());
    if !handshake_ok {
        return;
    }

    let (_tx_handle, mut rx) = service.state.lock().await.subscribe();
    drop(_tx_handle);
    let mut read_buf = [0u8; 256];
    loop {
        tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    let _ = write_ws_frame_with_timeout(&mut stream, 0x8, &[]).await;
                    break;
                }
            }
            maybe_line = rx.recv() => {
                let Some(line) = maybe_line else {
                    break;
                };
                if let Some(sanitized) = filter_ws_public_event(&line)
                    && !write_ws_frame_with_timeout(&mut stream, 0x1, sanitized.as_bytes()).await
                {
                    break;
                }
            }
            read_res = stream.read(&mut read_buf) => {
                match read_res {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let Some((opcode, payload)) = decode_ws_control_payload(&read_buf[..n]) else {
                            continue;
                        };
                        match opcode {
                            0x8 => {
                                let _ = write_ws_frame_with_timeout(&mut stream, 0x8, &[]).await;
                                break;
                            }
                            0x9 if !write_ws_frame_with_timeout(&mut stream, 0xA, &payload).await => {
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedRequestHead {
    method_raw: String,
    path: String,
    headers: BTreeMap<String, String>,
    content_len: usize,
}

fn parse_request_head(
    head: &[u8],
    max_body_bytes: usize,
) -> Result<ParsedRequestHead, (u16, &'static str)> {
    let head_str = std::str::from_utf8(head).map_err(|_| (400, "invalid_utf8"))?;
    let mut lines = head_str.split("\r\n");
    let req_line = lines.next().ok_or((400, "missing_request_line"))?;
    let mut parts = req_line.split_whitespace();
    let method_raw = parts.next().ok_or((400, "missing_method"))?.to_owned();
    let path = parts.next().ok_or((400, "missing_path"))?.to_owned();
    let version = parts.next().ok_or((400, "missing_http_version"))?;
    if !matches!(version, "HTTP/1.0" | "HTTP/1.1") || parts.next().is_some() {
        return Err((400, "invalid_request_line"));
    }

    let mut headers = BTreeMap::new();
    let mut content_len: Option<usize> = None;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            return Err((400, "malformed_header"));
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        if key == "transfer-encoding" {
            return Err((400, "unsupported_transfer_encoding"));
        }
        if key == "content-length" {
            let parsed_len = val
                .parse::<usize>()
                .map_err(|_| (400, "invalid_content_length"))?;
            if let Some(prev) = content_len
                && prev != parsed_len
            {
                return Err((400, "conflicting_content_length"));
            }
            content_len = Some(parsed_len);
        }
        headers.insert(key, val.to_owned());
    }

    let len = content_len.unwrap_or(0);
    if len > max_body_bytes {
        return Err((413, "payload_too_large"));
    }
    Ok(ParsedRequestHead {
        method_raw,
        path,
        headers,
        content_len: len,
    })
}

async fn read_http_request(
    stream: &mut TcpStream,
    max_body_bytes: usize,
) -> Result<ParsedHttpRequest, (u16, &'static str)> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let header_end = loop {
        if let Some(pos) = find_header_end(&buf) {
            break pos;
        }
        if buf.len() >= MAX_HTTP_HEADER_BYTES {
            return Err((431, "headers_too_large"));
        }
        let n = tokio::time::timeout(HTTP_IO_TIMEOUT, stream.read(&mut chunk))
            .await
            .map_err(|_| (408, "request_timeout"))?
            .map_err(|_| (400, "read_error"))?;
        if n == 0 {
            return Err((400, "incomplete_request"));
        }
        buf.extend_from_slice(&chunk[..n]);
    };

    let head = parse_request_head(&buf[..header_end], max_body_bytes)?;

    let mut body = buf[header_end + 4..].to_vec();
    while body.len() < head.content_len {
        let n = tokio::time::timeout(HTTP_IO_TIMEOUT, stream.read(&mut chunk))
            .await
            .map_err(|_| (408, "body_timeout"))?
            .map_err(|_| (400, "body_read_error"))?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
        if body.len() > max_body_bytes {
            return Err((413, "payload_too_large"));
        }
    }
    body.truncate(head.content_len);

    Ok(ParsedHttpRequest {
        method_raw: head.method_raw,
        path: head.path,
        headers: head.headers,
        body,
    })
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_method(raw: &str) -> Option<LocalApiMethod> {
    match raw {
        "GET" => Some(LocalApiMethod::Get),
        "POST" => Some(LocalApiMethod::Post),
        _ => None,
    }
}

const fn map_local_api_error_status(err: &LocalApiError) -> u16 {
    match err {
        LocalApiError::Unauthorized => 401,
        LocalApiError::RouteNotAllowed(_) => 404,
        LocalApiError::MethodNotAllowed(_) => 405,
        LocalApiError::PayloadTooLarge { .. } => 413,
        LocalApiError::RateLimited => 429,
        LocalApiError::Disabled
        | LocalApiError::NonLoopbackBind(_)
        | LocalApiError::InvalidPort(_)
        | LocalApiError::InvalidToken(_) => 403,
    }
}

async fn write_json_response(
    stream: &mut TcpStream,
    status: u16,
    body: &serde_json::Value,
) -> std::io::Result<()> {
    let payload = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        _ => "Internal Server Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n",
        payload.len()
    );
    tokio::time::timeout(HTTP_IO_TIMEOUT, async {
        stream.write_all(head.as_bytes()).await?;
        stream.write_all(&payload).await?;
        stream.flush().await
    })
    .await
    .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "http_write_timeout"))?
}

fn encode_ws_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let len = payload.len();
    let mut frame = Vec::with_capacity(len + 10);
    frame.push(0x80 | (opcode & 0x0f));
    if len <= 125 {
        frame.push(len as u8);
    } else if len <= u16::MAX as usize {
        frame.push(126);
        frame.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        frame.push(127);
        frame.extend_from_slice(&(len as u64).to_be_bytes());
    }
    frame.extend_from_slice(payload);
    frame
}

fn compute_ws_accept(sec_websocket_key: &str) -> String {
    let mut input = Vec::with_capacity(sec_websocket_key.len() + WS_GUID.len());
    input.extend_from_slice(sec_websocket_key.as_bytes());
    input.extend_from_slice(WS_GUID.as_bytes());
    let digest = sha1_digest(&input);
    base64::engine::general_purpose::STANDARD.encode(digest)
}

fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (idx, word) in block.chunks_exact(4).enumerate() {
            w[idx] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC_u32),
                _ => (b ^ c ^ d, 0xCA62_C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (idx, word) in h.iter().enumerate() {
        out[idx * 4..idx * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use aether_core::XdgPaths;
    use tempfile::tempdir;

    use super::*;

    fn test_token_raw() -> String {
        "aether_local_api_secret_token_0123456789".to_owned()
    }

    fn build_state(dir: &Path) -> Result<Arc<Mutex<DaemonState>>, Box<dyn std::error::Error>> {
        let xdg = XdgPaths::from_roots(dir.join("state"), dir.join("cache"));
        let config_home = dir.join("config");
        let themes_root = dir.join("themes");
        fs::create_dir_all(&themes_root)?;
        let state = DaemonState::load_or_default(xdg, themes_root, config_home)?;
        Ok(Arc::new(Mutex::new(state)))
    }

    fn pick_ephemeral_loopback_port() -> Result<u16, Box<dyn std::error::Error>> {
        let sock = std::net::TcpListener::bind("127.0.0.1:0")?;
        Ok(sock.local_addr()?.port())
    }

    async fn send_raw_http(
        addr: SocketAddr,
        request: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let mut stream = TcpStream::connect(addr).await?;
        stream.write_all(request.as_bytes()).await?;
        let mut out = Vec::new();
        stream.read_to_end(&mut out).await?;
        Ok(String::from_utf8(out)?)
    }

    #[tokio::test]
    async fn disabled_and_non_loopback_configs_fail_closed()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let state = build_state(dir.path())?;
        let (_tx, rx) = watch::channel(false);
        let token = LocalApiBearerToken::new(test_token_raw())?;

        let disabled_res = spawn_local_api_server(
            LocalApiRuntimeConfig {
                config: LocalApiConfig::default(),
                token: token.clone(),
            },
            Arc::clone(&state),
            None,
            rx.clone(),
        )
        .await;
        assert_eq!(disabled_res, Err(LocalApiError::Disabled));
        assert!(!state.lock().await.active_state().local_api_enabled);

        let non_loopback = LocalApiConfig {
            enabled: true,
            bind_addr: "0.0.0.0".to_owned(),
            ..LocalApiConfig::default()
        };
        let non_loopback_res = spawn_local_api_server(
            LocalApiRuntimeConfig {
                config: non_loopback,
                token,
            },
            Arc::clone(&state),
            None,
            rx,
        )
        .await;
        assert!(matches!(
            non_loopback_res,
            Err(LocalApiError::NonLoopbackBind(_))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn serves_status_theme_rate_limit_and_ws_with_bearer_auth()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let state = build_state(dir.path())?;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let port = pick_ephemeral_loopback_port()?;
        let raw_token = test_token_raw();
        let runtime = LocalApiRuntimeConfig {
            config: LocalApiConfig {
                enabled: true,
                bind_addr: "127.0.0.1".to_owned(),
                port,
                max_body_bytes: 4096,
                max_requests_per_minute: 4,
            },
            token: LocalApiBearerToken::new(raw_token.clone())?,
        };
        let addr = spawn_local_api_server(runtime, Arc::clone(&state), None, shutdown_rx).await?;
        assert!(state.lock().await.active_state().local_api_enabled);

        let unauth =
            send_raw_http(addr, "GET /v1/status HTTP/1.1\r\nHost: localhost\r\n\r\n").await?;
        assert!(unauth.starts_with("HTTP/1.1 401"));

        let status_req = format!(
            "GET /v1/status HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {raw_token}\r\n\r\n"
        );
        let status_resp = send_raw_http(addr, &status_req).await?;
        assert!(status_resp.starts_with("HTTP/1.1 200"));
        let status_json_str = status_resp
            .split_once("\r\n\r\n")
            .map(|(_, body)| body)
            .ok_or("missing status body")?;
        let status_json: serde_json::Value = serde_json::from_str(status_json_str)?;
        let status_obj = status_json
            .as_object()
            .ok_or("status payload must be object")?;
        assert_eq!(status_obj.len(), 5);
        assert_eq!(
            status_obj.get("local_api_enabled"),
            Some(&serde_json::json!(true))
        );
        assert!(status_obj.contains_key("active_edition"));
        assert!(status_obj.contains_key("active_theme"));
        assert!(status_obj.contains_key("mode"));
        assert!(status_obj.contains_key("compositor"));
        assert!(!status_resp.contains(&raw_token));

        let body = r#"{"theme_id":"nord-aurora"}"#;
        let post_req = format!(
            "POST /v1/theme HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {raw_token}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let post_resp = send_raw_http(addr, &post_req).await?;
        assert!(post_resp.starts_with("HTTP/1.1 200"));
        assert!(post_resp.contains("\"active_theme\":\"nord-aurora\""));

        let get_theme = format!(
            "GET /v1/theme HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {raw_token}\r\n\r\n"
        );
        let theme_resp = send_raw_http(addr, &get_theme).await?;
        assert!(theme_resp.starts_with("HTTP/1.1 200"));
        assert!(theme_resp.contains("nord-aurora"));
        assert!(theme_resp.contains("\"installed_themes\""));

        let mut ws_stream = TcpStream::connect(addr).await?;
        let ws_req = format!(
            "GET /v1/ws HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\nAuthorization: Bearer {raw_token}\r\n\r\n"
        );
        ws_stream.write_all(ws_req.as_bytes()).await?;
        let mut ws_head = [0u8; 256];
        let n = ws_stream.read(&mut ws_head).await?;
        let head_str = String::from_utf8_lossy(&ws_head[..n]);
        assert!(head_str.starts_with("HTTP/1.1 101"));
        assert!(head_str.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));
        drop(ws_stream);

        let rate_limited = send_raw_http(addr, &status_req).await?;
        assert!(rate_limited.starts_with("HTTP/1.1 429"));

        let _ = shutdown_tx.send(true);
        Ok(())
    }

    #[test]
    fn rejects_malformed_http_request_lines_headers_and_oversized_bodies() {
        assert_eq!(
            parse_request_head(b"GET /v1/status", 128),
            Err((400, "missing_http_version"))
        );
        assert_eq!(
            parse_request_head(b"GET /v1/status HTTP/1.1 EXTRA", 128),
            Err((400, "invalid_request_line"))
        );
        assert_eq!(
            parse_request_head(b"GET /v1/status HTTP/1.1\r\nBadHeaderNoColon", 128),
            Err((400, "malformed_header"))
        );
        assert_eq!(
            parse_request_head(
                b"POST /v1/theme HTTP/1.1\r\nTransfer-Encoding: chunked",
                128
            ),
            Err((400, "unsupported_transfer_encoding"))
        );
        assert_eq!(
            parse_request_head(b"POST /v1/theme HTTP/1.1\r\nContent-Length: nope", 128),
            Err((400, "invalid_content_length"))
        );
        assert_eq!(
            parse_request_head(
                b"POST /v1/theme HTTP/1.1\r\nContent-Length: 4\r\nContent-Length: 8",
                128
            ),
            Err((400, "conflicting_content_length"))
        );
        assert_eq!(
            parse_request_head(b"POST /v1/theme HTTP/1.1\r\nContent-Length: 256", 128),
            Err((413, "payload_too_large"))
        );
    }

    #[test]
    fn redacts_bearer_token_in_debug_and_error_responses() -> Result<(), Box<dyn std::error::Error>>
    {
        let raw_token = test_token_raw();
        let token = LocalApiBearerToken::new(raw_token.clone())?;
        let runtime = LocalApiRuntimeConfig {
            config: LocalApiConfig {
                enabled: true,
                ..LocalApiConfig::default()
            },
            token: token.clone(),
        };
        let token_dbg = format!("{token:?}");
        let runtime_dbg = format!("{runtime:?}");
        assert!(token_dbg.contains("REDACTED"));
        assert!(!token_dbg.contains(&raw_token));
        assert!(!runtime_dbg.contains(&raw_token));

        let weak = "too-short-secret";
        let weak_err = LocalApiBearerToken::new(weak.to_owned())
            .err()
            .ok_or("weak token must fail validation")?;
        assert!(!weak_err.to_string().contains(weak));
        Ok(())
    }
}
