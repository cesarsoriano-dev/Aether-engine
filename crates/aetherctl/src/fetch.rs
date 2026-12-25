use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Cursor, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use aether_core::{CoreError, RgbColor, XdgPaths, select_decoder};
use aether_protocol::{ActiveState, IpcCommand, IpcEventPayload, IpcRequest};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use image::AnimationDecoder;
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;

use crate::client::{CliError, send_ipc_request};
use crate::fetch_v2::{
    FetchRendererMode, collect_local_fetch_snapshot, combine_art_and_info_lines,
    detect_fetch_renderer, encode_sixel_frame, fetch_user_config_path, load_fetch_user_config,
    render_fetch_module_lines, render_unicode_half_block, scale_nearest_neighbor_rgba,
};

pub const KITTY_CHUNK_SIZE: usize = 4096;

pub const KITTY_CLEANUP_SEQUENCE: &str = "\x1b_Ga=d,d=A,q=2\x1b\\";

const DEFAULT_FRAME_DELAY_MS: u64 = 80;
const FETCH_IMAGE_ID: u32 = 1;
const FASTFETCH_LEFT_PADDING: usize = 30;
const KITTY_PLACE_LEFT_COL: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub delay_ms: u64,
}

#[derive(Debug, Clone)]
pub struct FetchConfig {
    pub asset_path: PathBuf,
    pub loops: u32,
    pub columns: u32,
    pub rows: u32,
}

pub fn decode_fetch_frames(bytes: &[u8]) -> Result<Vec<FetchFrame>, CliError> {
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return decode_webp_frames(bytes);
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return decode_gif_frames(bytes);
    }

    let decoder = select_decoder(bytes)?;
    let rgb = decoder.decode_rgb(bytes, RgbColor::new(0, 0, 0))?;
    let mut rgba = Vec::with_capacity((rgb.pixels().len() / 3) * 4);
    for px in rgb.pixels().chunks_exact(3) {
        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }
    Ok(vec![FetchFrame {
        width: rgb.dimensions().width(),
        height: rgb.dimensions().height(),
        rgba,
        delay_ms: DEFAULT_FRAME_DELAY_MS,
    }])
}

#[must_use]
pub fn encode_kitty_frame_chunks(
    frame: &FetchFrame,
    image_id: u32,
    columns: u32,
    rows: u32,
) -> Vec<String> {
    let header = format!(
        "a=T,f=32,i={image_id},s={},v={},c={columns},r={rows},q=2",
        frame.width, frame.height
    );
    encode_chunked_kitty_payload(&frame.rgba, &header)
}

#[must_use]
pub fn encode_kitty_animation_frame_chunks(frame: &FetchFrame, image_id: u32) -> Vec<String> {
    let delay = frame.delay_ms.max(16);
    let header = format!(
        "a=f,f=32,i={image_id},s={},v={},z={delay},q=2",
        frame.width, frame.height
    );
    encode_chunked_kitty_payload(&frame.rgba, &header)
}

#[must_use]
pub fn encode_kitty_animation_start(image_id: u32) -> String {
    format!("\x1b_Ga=a,i={image_id},s=3,v=1,q=2\x1b\\")
}

#[must_use]
pub fn build_kitty_in_place_sequences(
    frames: &[FetchFrame],
    image_id: u32,
    columns: u32,
    rows: u32,
) -> Vec<String> {
    let Some(first) = frames.first() else {
        return Vec::new();
    };
    let mut sequences = encode_kitty_frame_chunks(first, image_id, columns, rows);
    if frames.len() > 1 {
        for frame in &frames[1..] {
            sequences.extend(encode_kitty_animation_frame_chunks(frame, image_id));
        }
        sequences.push(encode_kitty_animation_start(image_id));
    }
    sequences
}

fn encode_chunked_kitty_payload(rgba: &[u8], first_chunk_params: &str) -> Vec<String> {
    let encoded = BASE64_STANDARD.encode(rgba);
    let raw_chunks: Vec<&[u8]> = encoded.as_bytes().chunks(KITTY_CHUNK_SIZE).collect();
    let total = raw_chunks.len();
    let mut sequences = Vec::with_capacity(total);

    for (index, chunk_bytes) in raw_chunks.into_iter().enumerate() {
        let more = u8::from(index + 1 < total);
        let chunk = std::str::from_utf8(chunk_bytes).unwrap_or_default();
        if index == 0 {
            sequences.push(format!("\x1b_G{first_chunk_params},m={more};{chunk}\x1b\\"));
        } else {
            sequences.push(format!("\x1b_Gm={more};{chunk}\x1b\\"));
        }
    }

    sequences
}

pub async fn resolve_active_fetch_asset(socket_path: &Path) -> Result<PathBuf, CliError> {
    if let Ok(reply) = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await
        && let IpcEventPayload::FullStateSnapshot { state } = reply.payload
        && let Some(path) = existing_path(state.resolved_fetch_asset.as_deref())
    {
        return Ok(path);
    }

    if let Ok(xdg) = XdgPaths::from_env()
        && let Ok(raw) = fs::read_to_string(xdg.active_state_path())
        && let Ok(state) = serde_json::from_str::<ActiveState>(&raw)
        && let Some(path) = existing_path(state.resolved_fetch_asset.as_deref())
    {
        return Ok(path);
    }

    if let Ok(env_path) = env::var("AETHER_FETCH_ASSET")
        && let Some(path) = existing_path(Some(env_path.as_str()))
    {
        return Ok(path);
    }

    Err(CliError::Io {
        path: PathBuf::from("fetch.asset"),
        source: io::Error::new(
            io::ErrorKind::NotFound,
            "active theme has no resolved fetch.asset (run `aetherctl theme apply <theme>` or pass an asset path)",
        ),
    })
}

#[must_use]
pub fn is_animated_webp(bytes: &[u8]) -> bool {
    if bytes.len() < 16 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return false;
    }
    let header_len = bytes.len().min(128);
    bytes[..header_len].windows(4).any(|chunk| chunk == b"ANIM")
}

pub async fn run_fetch(config: &FetchConfig) -> Result<(), CliError> {
    let bytes = fs::read(&config.asset_path).map_err(|source| CliError::Io {
        path: config.asset_path.clone(),
        source,
    })?;

    let user_cfg = fetch_user_config_path()
        .map(|p| load_fetch_user_config(&p))
        .unwrap_or_default();
    let columns = user_cfg.columns.unwrap_or(config.columns);
    let rows = user_cfg.rows.unwrap_or(config.rows);
    let renderer = detect_fetch_renderer(
        user_cfg.renderer,
        env::var("TERM").ok().as_deref(),
        env::var("TERM_PROGRAM").ok().as_deref(),
        env::var("KITTY_WINDOW_ID").ok().as_deref(),
        env::var("AETHER_FETCH_SIXEL").ok().as_deref(),
    );

    if renderer == FetchRendererMode::Kitty && should_use_kitty_animated_fastfetch(&bytes) {
        let mut adjusted = config.clone();
        adjusted.columns = columns;
        adjusted.rows = rows;
        return run_kitty_animated_fastfetch(&adjusted);
    }

    let mut frames = decode_fetch_frames(&bytes)?;
    let _ = config.loops;
    if user_cfg.pixel_art_mode
        && let Some(first) = frames.first_mut()
        && first.width <= 128
        && first.height <= 128
    {
        *first = scale_nearest_neighbor_rgba(first, first.width * 2, first.height * 2);
    }

    match renderer {
        FetchRendererMode::Kitty | FetchRendererMode::Auto => {
            let sequences = build_kitty_in_place_sequences(&frames, FETCH_IMAGE_ID, columns, rows);
            write_sequences_to_stdout(&sequences)
        }
        FetchRendererMode::Sixel => {
            let Some(first) = frames.first() else {
                return Ok(());
            };
            let seq = encode_sixel_frame(first, columns.saturating_mul(8), rows.saturating_mul(14));
            write_sequences_to_stdout(&[seq])
        }
        FetchRendererMode::HalfBlock => {
            let Some(first) = frames.first() else {
                return Ok(());
            };
            let art = render_unicode_half_block(first, columns, rows);
            let theme_label = config
                .asset_path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("aether");
            let snap = collect_local_fetch_snapshot(theme_label);
            let info = render_fetch_module_lines(&user_cfg, &snap);
            let combined = combine_art_and_info_lines(&art, &info);
            let mut stdout = io::stdout().lock();
            for line in &combined {
                stdout
                    .write_all(line.as_bytes())
                    .and_then(|()| stdout.write_all(b"\n"))
                    .map_err(|source| CliError::Io {
                        path: PathBuf::from("stdout"),
                        source,
                    })?;
            }
            stdout.flush().map_err(|source| CliError::Io {
                path: PathBuf::from("stdout"),
                source,
            })
        }
    }
}

fn existing_path(raw: Option<&str>) -> Option<PathBuf> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = PathBuf::from(trimmed);
    path.is_file().then_some(path)
}

fn should_use_kitty_animated_fastfetch(bytes: &[u8]) -> bool {
    if !is_animated_webp(bytes) || !io::stdout().is_terminal() {
        return false;
    }
    let is_kitty = env::var("TERM")
        .map(|term| term == "xterm-kitty")
        .unwrap_or(false)
        || env::var_os("KITTY_WINDOW_ID").is_some();
    let has_kitten = command_in_path("kitten");
    let has_fastfetch = command_in_path("fastfetch");
    has_fastfetch && has_kitten && (is_kitty || has_kitten)
}

fn command_in_path(binary: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|dir| dir.join(binary).is_file())
}

fn run_kitty_animated_fastfetch(config: &FetchConfig) -> Result<(), CliError> {
    let padded_lines = collect_padded_fastfetch_lines(config.rows)?;
    let line_count = u32::try_from(padded_lines.len()).unwrap_or(config.rows.saturating_add(1));

    {
        let mut stdout = io::stdout().lock();
        for line in &padded_lines {
            stdout
                .write_all(line.as_bytes())
                .and_then(|()| stdout.write_all(b"\n"))
                .map_err(|source| CliError::Io {
                    path: PathBuf::from("stdout"),
                    source,
                })?;
        }
        stdout.flush().map_err(|source| CliError::Io {
            path: PathBuf::from("stdout"),
            source,
        })?;
    }

    let end_row = query_tty_cursor_row();
    let place_row = compute_kitty_place_row(end_row, line_count, config.rows);
    let place_arg = format!(
        "{}x{}@{}x{place_row}",
        config.columns, config.rows, KITTY_PLACE_LEFT_COL
    );

    let status = Command::new("kitten")
        .args(["icat", "--stdin=no", "--place", &place_arg, "--loop", "-1"])
        .arg(&config.asset_path)
        .stdin(Stdio::null())
        .status()
        .map_err(|source| CliError::Io {
            path: PathBuf::from("kitten"),
            source,
        })?;

    if let Some(row) = end_row {
        let mut stdout = io::stdout().lock();
        let _ = write!(stdout, "\x1b[{row};1H");
        let _ = stdout.flush();
    }

    if !status.success() {
        return Err(CliError::Io {
            path: PathBuf::from("kitten"),
            source: io::Error::other(format!("kitten icat exited with status {status}")),
        });
    }
    Ok(())
}

#[must_use]
pub fn compute_kitty_place_row(
    end_row_1based: Option<u32>,
    line_count: u32,
    image_rows: u32,
) -> u32 {
    let Some(end_row) = end_row_1based else {
        return 1;
    };
    let top = end_row.saturating_sub(line_count);
    let max_top = end_row.saturating_sub(image_rows.saturating_add(1));
    top.min(max_top)
}

fn collect_padded_fastfetch_lines(min_image_rows: u32) -> Result<Vec<String>, CliError> {
    let output = Command::new("fastfetch")
        .args([
            "--logo",
            "none",
            "--logo-padding-left",
            "30",
            "--pipe",
            "false",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|source| CliError::Io {
            path: PathBuf::from("fastfetch"),
            source,
        })?;

    let raw = String::from_utf8_lossy(&output.stdout);
    let pad = " ".repeat(FASTFETCH_LEFT_PADDING);
    let mut lines: Vec<String> = raw
        .lines()
        .map(|line| {
            if line.starts_with(&pad) {
                line.to_owned()
            } else {
                format!("{pad}{line}")
            }
        })
        .collect();

    let min_lines = usize::try_from(min_image_rows.saturating_add(2)).unwrap_or(16);
    while lines.len() < min_lines {
        lines.push(String::new());
    }
    Ok(lines)
}

fn query_tty_cursor_row() -> Option<u32> {
    let mut tty = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .ok()?;
    let saved_mode = run_stty(&["-g"])?;
    let _ = run_stty(&["raw", "-echo", "min", "0", "time", "2"])?;

    let write_ok = tty.write_all(b"\x1b[6n").and_then(|()| tty.flush()).is_ok();
    let mut buf = [0u8; 32];
    let mut len = 0usize;
    if write_ok {
        while len < buf.len() {
            match tty.read(&mut buf[len..len + 1]) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    len += n;
                    if buf[len - 1] == b'R' {
                        break;
                    }
                }
            }
        }
    }

    let _ = run_stty(&[saved_mode.trim()]);
    parse_csi_cursor_row(&buf[..len])
}

fn run_stty(args: &[&str]) -> Option<String> {
    let tty_in = OpenOptions::new().read(true).open("/dev/tty").ok()?;
    let output = Command::new("stty")
        .args(args)
        .stdin(Stdio::from(tty_in))
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

#[must_use]
pub fn parse_csi_cursor_row(response: &[u8]) -> Option<u32> {
    let text = std::str::from_utf8(response).ok()?;
    let body = text.strip_prefix("\x1b[")?.strip_suffix('R')?;
    let (row_str, _) = body.split_once(';')?;
    row_str.parse::<u32>().ok()
}

fn write_sequences_to_stdout(sequences: &[String]) -> Result<(), CliError> {
    let mut stdout = io::stdout().lock();
    for seq in sequences {
        stdout
            .write_all(seq.as_bytes())
            .map_err(|source| CliError::Io {
                path: PathBuf::from("stdout"),
                source,
            })?;
    }
    stdout.write_all(b"\n").map_err(|source| CliError::Io {
        path: PathBuf::from("stdout"),
        source,
    })?;
    stdout.flush().map_err(|source| CliError::Io {
        path: PathBuf::from("stdout"),
        source,
    })
}

#[allow(dead_code)]
fn emit_cleanup() {
    let mut stdout = io::stdout().lock();
    let _ = stdout.write_all(KITTY_CLEANUP_SEQUENCE.as_bytes());
    let _ = stdout.flush();
}

fn decode_webp_frames(bytes: &[u8]) -> Result<Vec<FetchFrame>, CliError> {
    let decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(|err| CoreError::CorruptImage {
        format: "webp",
        detail: err.to_string(),
    })?;

    let mut frames = Vec::new();
    for item in decoder.into_frames() {
        let frame = item.map_err(|err| CoreError::CorruptImage {
            format: "webp",
            detail: err.to_string(),
        })?;
        frames.push(convert_image_frame(frame));
    }

    if frames.is_empty() {
        return Err(CoreError::CorruptImage {
            format: "webp",
            detail: "WebP contains zero frames".to_owned(),
        }
        .into());
    }
    Ok(frames)
}

fn decode_gif_frames(bytes: &[u8]) -> Result<Vec<FetchFrame>, CliError> {
    let decoder = GifDecoder::new(Cursor::new(bytes)).map_err(|err| CoreError::CorruptImage {
        format: "gif",
        detail: err.to_string(),
    })?;

    let mut frames = Vec::new();
    for item in decoder.into_frames() {
        let frame = item.map_err(|err| CoreError::CorruptImage {
            format: "gif",
            detail: err.to_string(),
        })?;
        frames.push(convert_image_frame(frame));
    }

    if frames.is_empty() {
        return Err(CoreError::CorruptImage {
            format: "gif",
            detail: "GIF contains zero frames".to_owned(),
        }
        .into());
    }
    Ok(frames)
}

fn convert_image_frame(frame: image::Frame) -> FetchFrame {
    let (numer, denom) = frame.delay().numer_denom_ms();
    let delay_ms = numer
        .checked_div(denom)
        .map_or(DEFAULT_FRAME_DELAY_MS, |ms| u64::from(ms).max(16));
    let buffer = frame.into_buffer();
    FetchFrame {
        width: buffer.width(),
        height: buffer.height(),
        rgba: buffer.into_raw(),
        delay_ms,
    }
}
