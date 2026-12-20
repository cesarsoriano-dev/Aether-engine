//! Typed error definitions for `aether-compositor`.

use std::path::PathBuf;

use thiserror::Error;

/// Errors produced while communicating with a Wayland compositor IPC socket.
#[derive(Debug, Error)]
pub enum CompositorError {
    /// Required compositor environment variable is missing or empty.
    #[error("missing compositor environment variable '{0}'")]
    MissingEnvironment(&'static str),

    /// Unix socket I/O failure against the compositor IPC endpoint.
    #[error("compositor socket I/O error at '{}': {source}", path.display())]
    SocketIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Compositor returned an error reply or malformed JSON payload.
    #[error("{compositor} IPC error: {detail}")]
    ProtocolReply {
        compositor: &'static str,
        detail: String,
    },

    /// Event stream line could not be decoded into a valid domain event.
    #[error("invalid {compositor} event line '{line}'")]
    InvalidEventLine {
        compositor: &'static str,
        line: String,
    },

    /// Shared protocol type validation error.
    #[error(transparent)]
    Protocol(#[from] aether_protocol::ProtocolError),
}
