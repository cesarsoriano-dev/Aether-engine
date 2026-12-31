use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CompositorError {
    #[error("missing compositor environment variable '{0}'")]
    MissingEnvironment(&'static str),

    #[error("compositor socket I/O error at '{}': {source}", path.display())]
    SocketIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("{compositor} IPC error: {detail}")]
    ProtocolReply {
        compositor: &'static str,
        detail: String,
    },

    #[error("invalid {compositor} event line '{line}'")]
    InvalidEventLine {
        compositor: &'static str,
        line: String,
    },

    #[error("capability '{capability}' unsupported on {compositor}")]
    UnsupportedCapability {
        compositor: &'static str,
        capability: &'static str,
    },

    #[error(transparent)]
    Protocol(#[from] aether_protocol::ProtocolError),
}
