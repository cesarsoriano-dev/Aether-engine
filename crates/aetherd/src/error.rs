//! Typed error definitions for `aetherd`.

use std::path::PathBuf;

use thiserror::Error;

/// Errors produced by the `aetherd` daemon runtime and IPC server.
#[derive(Debug, Error)]
pub enum DaemonError {
    /// `$XDG_RUNTIME_DIR` is missing or empty.
    #[error("missing required environment variable XDG_RUNTIME_DIR")]
    MissingRuntimeDir,

    /// Connecting Unix socket peer UID does not match the daemon owner UID.
    #[error("unauthorized IPC peer uid {peer_uid} (expected {expected_uid})")]
    UnauthorizedPeer { expected_uid: u32, peer_uid: u32 },

    /// Neither `hyprsunset` nor `wlsunset` was found in `$PATH`.
    #[error("night light unavailable: neither 'hyprsunset' nor 'wlsunset' is installed in PATH")]
    NightLightUnavailable,

    /// Filesystem or Unix socket I/O error.
    #[error("daemon I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Core color/media/storage error.
    #[error(transparent)]
    Core(#[from] aether_core::CoreError),

    /// Protocol framing or validation error.
    #[error(transparent)]
    Protocol(#[from] aether_protocol::ProtocolError),

    /// Compositor IPC dispatch error.
    #[error(transparent)]
    Compositor(#[from] aether_compositor::CompositorError),
}
