//! Typed error definitions for `aether-core`.

use std::path::PathBuf;

use thiserror::Error;

/// Errors produced by `aether-core` color, media, and storage subsystems.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Image or monitor dimensions are zero or exceed safety limits.
    #[error("invalid image dimensions {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },

    /// Pixel buffer length does not match `width * height * channels`.
    #[error("invalid RGB buffer length: expected {expected} bytes, got {actual} bytes")]
    InvalidBufferLength { expected: usize, actual: usize },

    /// Input bytes did not match any supported image signature (JPG, PNG, WebP, GIF).
    #[error("unsupported or unrecognized media format")]
    UnsupportedMediaFormat,

    /// Image decoder rejected corrupt or truncated input.
    #[error("corrupt {format} image: {detail}")]
    CorruptImage {
        format: &'static str,
        detail: String,
    },

    /// SIMD image resize operation failed.
    #[error("SIMD resize failed: {0}")]
    ResizeFailed(String),

    /// Image encoding failed (PNG or WebP thumbnail).
    #[error("image encode failed: {0}")]
    EncodeFailed(String),

    /// In-memory MiniJinja template compilation or rendering failed.
    #[error("template render failed for '{target}': {detail}")]
    TemplateRender {
        target: &'static str,
        detail: String,
    },

    /// Invalid `aether://install/<theme>` URI format.
    #[error("invalid aether URI '{0}': expected aether://install/<theme-id>")]
    InvalidAetherUri(String),

    /// Streaming SHA-256 digest mismatch before archive extraction.
    #[error("SHA-256 mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },

    /// Archive violated Zip-Slip, Zip-Bomb, or symlink security quotas before touching disk.
    #[error("blocked unsafe theme archive: {0}")]
    UnsafeThemeArchive(String),

    /// Required XDG base directory could not be resolved from environment variables.
    #[error("cannot resolve XDG directory: missing {0}")]
    MissingXdgDirectory(&'static str),

    /// Filesystem I/O operation failed.
    #[error("I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Protocol type validation error.
    #[error(transparent)]
    Protocol(#[from] aether_protocol::ProtocolError),
}
