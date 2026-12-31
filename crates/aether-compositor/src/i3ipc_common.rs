use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::time::timeout;

use crate::backend::{CompositorWindowInfo, WorkspaceSnapshot};
use crate::error::CompositorError;

pub const I3_IPC_MAGIC: &[u8; 6] = b"i3-ipc";
pub const I3_IPC_HEADER_LEN: usize = 14;
pub const I3_IPC_EVENT_MASK: u32 = 0x8000_0000;
pub const MAX_I3_IPC_PAYLOAD_BYTES: usize = 4 * 1024 * 1024;
pub const DEFAULT_I3_IPC_TIMEOUT: Duration = Duration::from_secs(5);

pub const I3_MSG_RUN_COMMAND: u32 = 0;
pub const I3_MSG_GET_WORKSPACES: u32 = 1;
pub const I3_MSG_SUBSCRIBE: u32 = 2;
pub const I3_MSG_GET_OUTPUTS: u32 = 3;
pub const I3_MSG_GET_TREE: u32 = 4;
pub const I3_MSG_GET_MARKS: u32 = 5;
pub const I3_MSG_GET_BAR_CONFIG: u32 = 6;
pub const I3_MSG_GET_VERSION: u32 = 7;
pub const I3_MSG_GET_BINDING_MODES: u32 = 8;
pub const I3_MSG_GET_CONFIG: u32 = 9;
pub const I3_MSG_SEND_TICK: u32 = 10;
pub const I3_MSG_GET_BINDING_STATE: u32 = 12;
pub const I3_MSG_GET_INPUTS: u32 = 100;
pub const I3_MSG_GET_SEATS: u32 = 101;

pub const I3_EVENT_WORKSPACE: u32 = I3_IPC_EVENT_MASK;
pub const I3_EVENT_OUTPUT: u32 = I3_IPC_EVENT_MASK | 1;
pub const I3_EVENT_MODE: u32 = I3_IPC_EVENT_MASK | 2;
pub const I3_EVENT_WINDOW: u32 = I3_IPC_EVENT_MASK | 3;
pub const I3_EVENT_SHUTDOWN: u32 = I3_IPC_EVENT_MASK | 6;
pub const I3_EVENT_TICK: u32 = I3_IPC_EVENT_MASK | 7;
pub const SWAY_EVENT_INPUT: u32 = I3_IPC_EVENT_MASK | 21;

#[derive(Debug, Error)]
pub enum I3IpcError {
    #[error("missing environment variable '{0}'")]
    MissingEnv(&'static str),

    #[error("invalid i3-ipc magic header: {0:?}")]
    BadMagic([u8; 6]),

    #[error("i3-ipc payload length {length} exceeds maximum {max} bytes")]
    PayloadTooLarge { length: usize, max: usize },

    #[error("truncated i3-ipc frame")]
    TruncatedFrame,

    #[error("invalid UTF-8 in i3-ipc payload")]
    InvalidUtf8,

    #[error("invalid JSON in i3-ipc payload: {0}")]
    InvalidJson(String),

    #[error("i3-ipc command rejected: {0}")]
    CommandRejected(String),

    #[error("i3-ipc request timed out")]
    Timeout,

    #[error("i3-ipc socket I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl I3IpcError {
    #[must_use]
    pub fn into_compositor_error(self, compositor: &'static str) -> CompositorError {
        match self {
            Self::MissingEnv(var) => CompositorError::MissingEnvironment(var),
            Self::Io { path, source } => CompositorError::SocketIo { path, source },
            other => CompositorError::ProtocolReply {
                compositor,
                detail: other.to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct I3IpcFrame {
    pub msg_type: u32,
    pub payload: Vec<u8>,
}

impl I3IpcFrame {
    #[must_use]
    pub const fn is_event(&self) -> bool {
        (self.msg_type & I3_IPC_EVENT_MASK) != 0
    }

    #[must_use]
    pub const fn event_kind(&self) -> Option<u32> {
        if self.is_event() {
            Some(self.msg_type & !I3_IPC_EVENT_MASK)
        } else {
            None
        }
    }

    pub fn payload_str(&self) -> Result<&str, I3IpcError> {
        std::str::from_utf8(&self.payload).map_err(|_| I3IpcError::InvalidUtf8)
    }

    pub fn parse_json<T: DeserializeOwned>(&self) -> Result<T, I3IpcError> {
        let text = self.payload_str()?;
        serde_json::from_str(text).map_err(|err| I3IpcError::InvalidJson(err.to_string()))
    }
}

pub fn encode_i3_ipc_frame(msg_type: u32, payload: &[u8]) -> Result<Vec<u8>, I3IpcError> {
    if payload.len() > MAX_I3_IPC_PAYLOAD_BYTES {
        return Err(I3IpcError::PayloadTooLarge {
            length: payload.len(),
            max: MAX_I3_IPC_PAYLOAD_BYTES,
        });
    }
    let payload_len = u32::try_from(payload.len()).map_err(|_| I3IpcError::PayloadTooLarge {
        length: payload.len(),
        max: MAX_I3_IPC_PAYLOAD_BYTES,
    })?;
    let mut out = Vec::with_capacity(I3_IPC_HEADER_LEN + payload.len());
    out.extend_from_slice(I3_IPC_MAGIC);
    out.extend_from_slice(&payload_len.to_le_bytes());
    out.extend_from_slice(&msg_type.to_le_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

pub fn decode_i3_ipc_header(header: &[u8; I3_IPC_HEADER_LEN]) -> Result<(usize, u32), I3IpcError> {
    let mut magic = [0u8; 6];
    magic.copy_from_slice(&header[0..6]);
    if &magic != I3_IPC_MAGIC {
        return Err(I3IpcError::BadMagic(magic));
    }
    let len_bytes = [header[6], header[7], header[8], header[9]];
    let type_bytes = [header[10], header[11], header[12], header[13]];
    let payload_len = u32::from_le_bytes(len_bytes) as usize;
    let msg_type = u32::from_le_bytes(type_bytes);
    if payload_len > MAX_I3_IPC_PAYLOAD_BYTES {
        return Err(I3IpcError::PayloadTooLarge {
            length: payload_len,
            max: MAX_I3_IPC_PAYLOAD_BYTES,
        });
    }
    Ok((payload_len, msg_type))
}

pub fn decode_i3_ipc_frame(bytes: &[u8]) -> Result<I3IpcFrame, I3IpcError> {
    if bytes.len() < I3_IPC_HEADER_LEN {
        return Err(I3IpcError::TruncatedFrame);
    }
    let mut header = [0u8; I3_IPC_HEADER_LEN];
    header.copy_from_slice(&bytes[..I3_IPC_HEADER_LEN]);
    let (payload_len, msg_type) = decode_i3_ipc_header(&header)?;
    let expected_total = I3_IPC_HEADER_LEN.saturating_add(payload_len);
    if bytes.len() < expected_total {
        return Err(I3IpcError::TruncatedFrame);
    }
    Ok(I3IpcFrame {
        msg_type,
        payload: bytes[I3_IPC_HEADER_LEN..expected_total].to_vec(),
    })
}

pub async fn write_i3_ipc_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    msg_type: u32,
    payload: &[u8],
    path: &Path,
) -> Result<(), I3IpcError> {
    let encoded = encode_i3_ipc_frame(msg_type, payload)?;
    writer
        .write_all(&encoded)
        .await
        .map_err(|source| I3IpcError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    writer.flush().await.map_err(|source| I3IpcError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

pub async fn read_i3_ipc_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
    path: &Path,
) -> Result<Option<I3IpcFrame>, I3IpcError> {
    let mut header = [0u8; I3_IPC_HEADER_LEN];
    let mut read_so_far = 0usize;
    while read_so_far < I3_IPC_HEADER_LEN {
        let n = reader
            .read(&mut header[read_so_far..])
            .await
            .map_err(|source| I3IpcError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if n == 0 {
            if read_so_far == 0 {
                return Ok(None);
            }
            return Err(I3IpcError::TruncatedFrame);
        }
        read_so_far += n;
    }

    let (payload_len, msg_type) = decode_i3_ipc_header(&header)?;
    let mut payload = vec![0u8; payload_len];
    if payload_len > 0 {
        reader.read_exact(&mut payload).await.map_err(|source| {
            if source.kind() == io::ErrorKind::UnexpectedEof {
                I3IpcError::TruncatedFrame
            } else {
                I3IpcError::Io {
                    path: path.to_path_buf(),
                    source,
                }
            }
        })?;
    }
    Ok(Some(I3IpcFrame { msg_type, payload }))
}

#[derive(Debug, Deserialize)]
struct CommandOutcomeEntry {
    success: bool,
    #[serde(default)]
    error: Option<String>,
}

pub fn validate_run_command_reply(payload: &[u8]) -> Result<(), I3IpcError> {
    let text = std::str::from_utf8(payload).map_err(|_| I3IpcError::InvalidUtf8)?;
    let entries: Vec<CommandOutcomeEntry> =
        serde_json::from_str(text).map_err(|err| I3IpcError::InvalidJson(err.to_string()))?;
    if entries.is_empty() {
        return Err(I3IpcError::CommandRejected(
            "empty command reply array".to_owned(),
        ));
    }
    for (idx, entry) in entries.iter().enumerate() {
        if !entry.success {
            let detail = entry
                .error
                .clone()
                .unwrap_or_else(|| format!("command segment {idx} failed"));
            return Err(I3IpcError::CommandRejected(detail));
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct SubscribeReply {
    success: bool,
}

pub fn resolve_i3_ipc_socket_from_env(var: &'static str) -> Result<PathBuf, I3IpcError> {
    let raw = env::var(var)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or(I3IpcError::MissingEnv(var))?;
    Ok(PathBuf::from(raw))
}

#[derive(Debug, Clone)]
pub struct I3IpcClient {
    socket_path: PathBuf,
    timeout_duration: Duration,
}

impl I3IpcClient {
    #[must_use]
    pub const fn new(socket_path: PathBuf) -> Self {
        Self {
            socket_path,
            timeout_duration: DEFAULT_I3_IPC_TIMEOUT,
        }
    }

    #[must_use]
    pub const fn with_timeout(socket_path: PathBuf, timeout_duration: Duration) -> Self {
        Self {
            socket_path,
            timeout_duration,
        }
    }

    #[must_use]
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub async fn request(&self, msg_type: u32, payload: &[u8]) -> Result<I3IpcFrame, I3IpcError> {
        let fut = async {
            let mut stream = UnixStream::connect(&self.socket_path)
                .await
                .map_err(|source| I3IpcError::Io {
                    path: self.socket_path.clone(),
                    source,
                })?;
            write_i3_ipc_frame(&mut stream, msg_type, payload, &self.socket_path).await?;
            let frame = read_i3_ipc_frame(&mut stream, &self.socket_path).await?;
            frame.ok_or(I3IpcError::TruncatedFrame)
        };
        timeout(self.timeout_duration, fut)
            .await
            .map_err(|_| I3IpcError::Timeout)?
    }

    pub async fn request_json<T: DeserializeOwned>(
        &self,
        msg_type: u32,
        payload: &[u8],
    ) -> Result<T, I3IpcError> {
        let frame = self.request(msg_type, payload).await?;
        frame.parse_json()
    }

    pub async fn run_command(&self, command: &str) -> Result<(), I3IpcError> {
        let frame = self.request(I3_MSG_RUN_COMMAND, command.as_bytes()).await?;
        validate_run_command_reply(&frame.payload)
    }

    pub async fn subscribe(&self, events: &[&str]) -> Result<I3IpcEventStream, I3IpcError> {
        let payload =
            serde_json::to_vec(events).map_err(|err| I3IpcError::InvalidJson(err.to_string()))?;
        let fut = async {
            let mut stream = UnixStream::connect(&self.socket_path)
                .await
                .map_err(|source| I3IpcError::Io {
                    path: self.socket_path.clone(),
                    source,
                })?;
            write_i3_ipc_frame(&mut stream, I3_MSG_SUBSCRIBE, &payload, &self.socket_path).await?;
            let reply = read_i3_ipc_frame(&mut stream, &self.socket_path)
                .await?
                .ok_or(I3IpcError::TruncatedFrame)?;
            let parsed: SubscribeReply = reply.parse_json()?;
            if !parsed.success {
                return Err(I3IpcError::CommandRejected(
                    "event subscription rejected".to_owned(),
                ));
            }
            Ok(I3IpcEventStream {
                stream,
                socket_path: self.socket_path.clone(),
            })
        };
        timeout(self.timeout_duration, fut)
            .await
            .map_err(|_| I3IpcError::Timeout)?
    }
}

pub struct I3IpcEventStream {
    stream: UnixStream,
    socket_path: PathBuf,
}

impl I3IpcEventStream {
    pub async fn next_frame(&mut self) -> Result<Option<I3IpcFrame>, I3IpcError> {
        read_i3_ipc_frame(&mut self.stream, &self.socket_path).await
    }
}

#[derive(Debug, Deserialize)]
pub struct RawI3Workspace {
    pub num: i32,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub representation: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawI3TreeRect {
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub width: i32,
    #[serde(default)]
    pub height: i32,
}

#[derive(Debug, Deserialize)]
pub struct RawI3TreeWindowProps {
    #[serde(default)]
    pub class: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawI3TreeNode {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "type", default)]
    pub node_type: String,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub sticky: bool,
    #[serde(default)]
    pub app_id: Option<String>,
    #[serde(default)]
    pub window_properties: Option<RawI3TreeWindowProps>,
    #[serde(default)]
    pub rect: Option<RawI3TreeRect>,
    #[serde(default)]
    pub nodes: Vec<RawI3TreeNode>,
    #[serde(default)]
    pub floating_nodes: Vec<RawI3TreeNode>,
}

#[must_use]
pub fn tree_node_class(node: &RawI3TreeNode) -> Option<String> {
    node.app_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .or_else(|| {
            node.window_properties
                .as_ref()
                .and_then(|p| p.class.as_deref())
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned)
        })
}

#[must_use]
pub fn find_i3_scratchpad_target(
    node: &RawI3TreeNode,
    current_workspace: &str,
    target: &str,
) -> Option<(u64, bool)> {
    let workspace = if node.node_type == "workspace" {
        node.name.as_deref().unwrap_or(current_workspace)
    } else {
        current_workspace
    };
    if node.id > 0 && tree_node_class(node).is_some_and(|class| class.eq_ignore_ascii_case(target))
    {
        return Some((node.id, workspace == "__i3_scratch"));
    }
    for child in node.nodes.iter().chain(node.floating_nodes.iter()) {
        if let Some(found) = find_i3_scratchpad_target(child, workspace, target) {
            return Some(found);
        }
    }
    None
}

pub fn collect_i3_tree_windows(
    node: &RawI3TreeNode,
    current_workspace: &str,
    floating: bool,
    out: &mut Vec<CompositorWindowInfo>,
    focused_class: &mut Option<String>,
    focused_window: &mut Option<CompositorWindowInfo>,
) {
    let ws = if node.node_type == "workspace" {
        node.name.as_deref().unwrap_or(current_workspace)
    } else {
        current_workspace
    };
    let is_leaf = node.nodes.is_empty()
        && node.floating_nodes.is_empty()
        && matches!(node.node_type.as_str(), "con" | "floating_con");
    if is_leaf && node.id > 0 {
        let class = tree_node_class(node);
        let rect = node.rect.as_ref();
        let info = CompositorWindowInfo {
            address: node.id.to_string(),
            window_class: class.clone(),
            title: node.name.clone().unwrap_or_default(),
            workspace: ws.to_owned(),
            floating: floating || node.node_type == "floating_con",
            pinned: node.sticky,
            x: rect.map_or(0, |r| r.x),
            y: rect.map_or(0, |r| r.y),
            width: rect.map_or(0, |r| r.width),
            height: rect.map_or(0, |r| r.height),
        };
        if node.focused {
            *focused_class = class;
            *focused_window = Some(info.clone());
        }
        out.push(info);
    }
    for child in &node.nodes {
        collect_i3_tree_windows(child, ws, floating, out, focused_class, focused_window);
    }
    for child in &node.floating_nodes {
        collect_i3_tree_windows(child, ws, true, out, focused_class, focused_window);
    }
}

#[must_use]
pub fn build_i3_workspace_snapshot(
    workspaces: &[RawI3Workspace],
    active_window_class: Option<String>,
) -> WorkspaceSnapshot {
    let mut active_workspace = 1u32;
    let mut occupied = Vec::new();
    for ws in workspaces {
        let Ok(num) = u32::try_from(ws.num) else {
            continue;
        };
        if num == 0 {
            continue;
        }
        if ws.focused {
            active_workspace = num;
        }
        let has_content = ws
            .representation
            .as_deref()
            .is_none_or(|r| !r.trim().is_empty() && r.trim() != "H[]" && r.trim() != "V[]");
        if ws.focused || has_content {
            occupied.push(num);
        }
    }
    occupied.sort_unstable();
    occupied.dedup();
    if occupied.is_empty() {
        occupied.push(active_workspace);
    }
    WorkspaceSnapshot {
        active_workspace,
        occupied_workspaces: occupied,
        active_window_class,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use tokio::net::UnixListener;

    use super::*;

    static I3_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempSockDir(PathBuf);

    impl TempSockDir {
        fn new(tag: &str) -> Result<Self, io::Error> {
            let id = I3_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir()
                .join(format!("aether-i3ipc-{tag}-{}-{id}", std::process::id()));
            fs::create_dir_all(&dir)?;
            Ok(Self(dir))
        }

        fn sock(&self) -> PathBuf {
            self.0.join("ipc.sock")
        }
    }

    impl Drop for TempSockDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn encodes_and_decodes_empty_normal_and_event_frames() -> Result<(), I3IpcError> {
        let empty = encode_i3_ipc_frame(I3_MSG_GET_WORKSPACES, b"")?;
        let dec_empty = decode_i3_ipc_frame(&empty)?;
        assert_eq!(dec_empty.msg_type, I3_MSG_GET_WORKSPACES);
        assert!(!dec_empty.is_event());
        assert!(dec_empty.payload.is_empty());

        let evt = encode_i3_ipc_frame(I3_EVENT_WINDOW, br#"{"change":"new"}"#)?;
        let dec_evt = decode_i3_ipc_frame(&evt)?;
        assert!(dec_evt.is_event());
        assert_eq!(dec_evt.event_kind(), Some(3));
        assert_eq!(dec_evt.payload_str()?, r#"{"change":"new"}"#);
        Ok(())
    }

    #[test]
    fn rejects_bad_magic_oversized_header_truncated_and_invalid_utf8() {
        let bad = [b'x', b'y', b'z', b'0', b'0', b'0', 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(matches!(
            decode_i3_ipc_header(&bad),
            Err(I3IpcError::BadMagic(_))
        ));

        let huge_len = (MAX_I3_IPC_PAYLOAD_BYTES as u32 + 1).to_le_bytes();
        let mut oversized = [0u8; I3_IPC_HEADER_LEN];
        oversized[0..6].copy_from_slice(I3_IPC_MAGIC);
        oversized[6..10].copy_from_slice(&huge_len);
        assert!(matches!(
            decode_i3_ipc_header(&oversized),
            Err(I3IpcError::PayloadTooLarge { .. })
        ));

        let trunc = b"i3-ipc\x05\x00\x00\x00\x00\x00\x00\x00ab";
        assert!(matches!(
            decode_i3_ipc_frame(trunc),
            Err(I3IpcError::TruncatedFrame)
        ));

        let bad_utf8 = I3IpcFrame {
            msg_type: I3_MSG_RUN_COMMAND,
            payload: vec![0xff, 0xfe],
        };
        assert!(matches!(
            bad_utf8.payload_str(),
            Err(I3IpcError::InvalidUtf8)
        ));
    }

    #[tokio::test]
    async fn loopback_command_reply_and_partial_failure_detection()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempSockDir::new("cmd")?;
        let sock = dir.sock();
        let listener = UnixListener::bind(&sock)?;
        let sock_for_srv = sock.clone();

        let server = tokio::spawn(async move {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept().await
                    && let Ok(Some(req)) = read_i3_ipc_frame(&mut stream, &sock_for_srv).await
                {
                    let cmd = req.payload_str().unwrap_or_default();
                    let reply: &[u8] = if cmd.contains("fail") {
                        br#"[{"success":true},{"success":false,"error":"bad token"}]"#
                    } else {
                        br#"[{"success":true},{"success":true}]"#
                    };
                    let _ =
                        write_i3_ipc_frame(&mut stream, I3_MSG_RUN_COMMAND, reply, &sock_for_srv)
                            .await;
                }
            }
        });

        let client = I3IpcClient::new(sock);
        client.run_command("gaps inner all set 6").await?;
        let err = client.run_command("fail command").await;
        assert!(matches!(err, Err(I3IpcError::CommandRejected(msg)) if msg.contains("bad token")));
        server.await?;
        Ok(())
    }

    #[tokio::test]
    async fn loopback_event_subscription_preserves_event_bit_and_streams_multi_chunk()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempSockDir::new("evt")?;
        let sock = dir.sock();
        let listener = UnixListener::bind(&sock)?;
        let sock_for_srv = sock.clone();

        let server = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await
                && let Ok(Some(req)) = read_i3_ipc_frame(&mut stream, &sock_for_srv).await
            {
                assert_eq!(req.msg_type, I3_MSG_SUBSCRIBE);
                let _ = write_i3_ipc_frame(
                    &mut stream,
                    I3_MSG_SUBSCRIBE,
                    br#"{"success":true}"#,
                    &sock_for_srv,
                )
                .await;

                let frame1 = encode_i3_ipc_frame(
                    I3_EVENT_WORKSPACE,
                    br#"{"change":"focus","current":{"num":3}}"#,
                )
                .unwrap_or_default();
                let split = 9.min(frame1.len());
                let _ = stream.write_all(&frame1[..split]).await;
                let _ = stream.flush().await;
                let _ = stream.write_all(&frame1[split..]).await;

                let _ = write_i3_ipc_frame(
                    &mut stream,
                    I3_EVENT_SHUTDOWN,
                    br#"{"change":"exit"}"#,
                    &sock_for_srv,
                )
                .await;
                let _ = stream.shutdown().await;
            }
        });

        let client = I3IpcClient::new(sock);
        let mut events = client.subscribe(&["workspace", "shutdown"]).await?;

        let first = events.next_frame().await?;
        assert!(matches!(first, Some(ref f) if f.msg_type == I3_EVENT_WORKSPACE && f.is_event()));
        let second = events.next_frame().await?;
        assert!(matches!(second, Some(ref f) if f.msg_type == I3_EVENT_SHUTDOWN && f.is_event()));
        let eof = events.next_frame().await?;
        assert!(eof.is_none());

        server.await?;
        Ok(())
    }
}
