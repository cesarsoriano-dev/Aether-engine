use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid image dimensions {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },

    #[error("invalid RGB buffer length: expected {expected} bytes, got {actual} bytes")]
    InvalidBufferLength { expected: usize, actual: usize },

    #[error("unsupported or unrecognized media format")]
    UnsupportedMediaFormat,

    #[error("corrupt {format} image: {detail}")]
    CorruptImage {
        format: &'static str,
        detail: String,
    },

    #[error("SIMD resize failed: {0}")]
    ResizeFailed(String),

    #[error("image encode failed: {0}")]
    EncodeFailed(String),

    #[error("template render failed for '{target}': {detail}")]
    TemplateRender {
        target: &'static str,
        detail: String,
    },

    #[error("invalid aether URI '{0}': expected aether://install/<theme-id>")]
    InvalidAetherUri(String),

    #[error("SHA-256 mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },

    #[error("BLAKE3 mismatch: expected {expected}, got {actual}")]
    Blake3Mismatch { expected: String, actual: String },

    #[error("download failed: {0}")]
    DownloadFailed(String),

    #[error("theme catalog error: {0}")]
    CatalogError(String),

    #[error("blocked unsafe theme archive: {0}")]
    UnsafeThemeArchive(String),

    #[error("invalid Ed25519 public key: {0}")]
    InvalidPublicKey(String),

    #[error("invalid Ed25519 private key: {0}")]
    InvalidPrivateKey(String),

    #[error("invalid Ed25519 signature format: {0}")]
    InvalidSignatureFormat(String),

    #[error("missing Ed25519 signature: {0}")]
    MissingSignature(String),

    #[error("Ed25519 signature verification failed: {0}")]
    SignatureVerificationFailed(String),

    #[error(
        "no trusted Ed25519 public key configured (provide --pubkey/--pubkey-file, set AETHER_DEV_PUBLIC_KEY, or pass --allow-unsigned in dev mode)"
    )]
    NoTrustedPublicKeyConfigured,

    #[error("theme audit failed: {0}")]
    ThemeAuditFailed(String),

    #[error("cannot resolve XDG directory: missing {0}")]
    MissingXdgDirectory(&'static str),

    #[error("I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error(transparent)]
    Protocol(#[from] aether_protocol::ProtocolError),
}
