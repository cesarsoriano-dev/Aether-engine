use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DaemonError {
    #[error("missing required environment variable XDG_RUNTIME_DIR")]
    MissingRuntimeDir,

    #[error("unauthorized IPC peer uid {peer_uid} (expected {expected_uid})")]
    UnauthorizedPeer { expected_uid: u32, peer_uid: u32 },

    #[error("night light unavailable: neither 'hyprsunset' nor 'wlsunset' is installed in PATH")]
    NightLightUnavailable,

    #[error("daemon I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error(transparent)]
    Core(#[from] aether_core::CoreError),

    #[error(transparent)]
    Protocol(#[from] aether_protocol::ProtocolError),

    #[error(transparent)]
    Compositor(#[from] aether_compositor::CompositorError),
}
