//! NDJSON IPC client and latency benchmark runner for `aetherctl`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aether_core::{
    Dimensions, RgbColor, RgbImage, encode_png, extract_palette_from_rgb, process_wallpaper_bytes,
};
use aether_protocol::{IpcCommand, IpcEvent, IpcRequest, ThemeMode, decode_ndjson, encode_ndjson};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

const DEFAULT_SOCKET_SUBDIR: &str = "aether";
const DEFAULT_SOCKET_FILENAME: &str = "aether.sock";
const BENCH_SYNTHETIC_WIDTH: u32 = 512;
const BENCH_SYNTHETIC_HEIGHT: u32 = 512;
const BENCH_TARGET_WIDTH: u32 = 1920;
const BENCH_TARGET_HEIGHT: u32 = 1080;

/// Errors produced by `aetherctl`.
#[derive(Debug, Error)]
pub enum CliError {
    /// `$XDG_RUNTIME_DIR` is missing when no `--socket` override is provided.
    #[error("missing XDG_RUNTIME_DIR environment variable (pass --socket to override)")]
    MissingRuntimeDir,

    /// I/O error communicating with `aetherd` or reading an input file.
    #[error("I/O error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Protocol validation or framing error.
    #[error(transparent)]
    Protocol(#[from] aether_protocol::ProtocolError),

    /// Core media/color pipeline error during `bench`.
    #[error(transparent)]
    Core(#[from] aether_core::CoreError),
}

/// Summary of `aetherctl bench` latency measurements.
#[derive(Debug, Clone)]
pub struct BenchReport {
    pub cold_media_and_color_ms: f64,
    pub hot_ipc_avg_ms: Option<f64>,
    pub iterations: u32,
}

/// Resolves the target Unix socket path from CLI override or `$XDG_RUNTIME_DIR`.
pub fn resolve_socket_path(override_path: Option<PathBuf>) -> Result<PathBuf, CliError> {
    if let Some(explicit) = override_path {
        return Ok(explicit);
    }

    let runtime_dir = env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or(CliError::MissingRuntimeDir)?;
    Ok(PathBuf::from(runtime_dir)
        .join(DEFAULT_SOCKET_SUBDIR)
        .join(DEFAULT_SOCKET_FILENAME))
}

/// Sends a single versioned NDJSON request to `aetherd` and returns its reply event.
pub async fn send_ipc_request(
    socket_path: &Path,
    request: &IpcRequest,
) -> Result<IpcEvent, CliError> {
    let mut stream = UnixStream::connect(socket_path)
        .await
        .map_err(|source| CliError::Io {
            path: socket_path.to_path_buf(),
            source,
        })?;

    let frame = encode_ndjson(request)?;
    stream
        .write_all(frame.as_bytes())
        .await
        .map_err(|source| CliError::Io {
            path: socket_path.to_path_buf(),
            source,
        })?;

    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    reader
        .read_line(&mut reply)
        .await
        .map_err(|source| CliError::Io {
            path: socket_path.to_path_buf(),
            source,
        })?;

    Ok(decode_ndjson(&reply)?)
}

/// Benchmarks cold-path media+OKLCH/APCA processing and hot-path IPC round-trips.
pub async fn run_benchmark(
    socket_path: &Path,
    iterations: u32,
    image_path: Option<&Path>,
) -> Result<BenchReport, CliError> {
    let image_bytes = load_or_synthesize_bench_image(image_path)?;
    let target_dims = Dimensions::new(BENCH_TARGET_WIDTH, BENCH_TARGET_HEIGHT)?;
    let backdrop = RgbColor::new(18, 22, 20);

    let cold_start = Instant::now();
    let processed = process_wallpaper_bytes(&image_bytes, target_dims, backdrop)?;
    let _palette = extract_palette_from_rgb(&processed.color_sample_128, ThemeMode::Dark)?;
    let cold_media_and_color_ms = cold_start.elapsed().as_secs_f64() * 1000.0;

    let hot_ipc_avg_ms = measure_hot_ipc_average(socket_path, iterations.max(1)).await;

    Ok(BenchReport {
        cold_media_and_color_ms,
        hot_ipc_avg_ms,
        iterations: iterations.max(1),
    })
}

fn load_or_synthesize_bench_image(image_path: Option<&Path>) -> Result<Vec<u8>, CliError> {
    if let Some(path) = image_path {
        return fs::read(path).map_err(|source| CliError::Io {
            path: path.to_path_buf(),
            source,
        });
    }

    let dims = Dimensions::new(BENCH_SYNTHETIC_WIDTH, BENCH_SYNTHETIC_HEIGHT)?;
    let pixel_count = (BENCH_SYNTHETIC_WIDTH as usize) * (BENCH_SYNTHETIC_HEIGHT as usize);
    let mut pixels = Vec::with_capacity(pixel_count * 3);
    for idx in 0..pixel_count {
        let r = ((idx % 251) as u8).saturating_add(10);
        let g = (((idx / 3) % 211) as u8).saturating_add(20);
        let b = (((idx / 7) % 197) as u8).saturating_add(15);
        pixels.extend_from_slice(&[r, g, b]);
    }

    let synthetic = RgbImage::new(dims, pixels)?;
    Ok(encode_png(&synthetic)?)
}

async fn measure_hot_ipc_average(socket_path: &Path, iterations: u32) -> Option<f64> {
    let request = IpcRequest::new(IpcCommand::GetState);
    let mut total = Duration::ZERO;
    for _ in 0..iterations {
        let start = Instant::now();
        send_ipc_request(socket_path, &request).await.ok()?;
        total += start.elapsed();
    }
    Some((total.as_secs_f64() * 1000.0) / f64::from(iterations))
}
