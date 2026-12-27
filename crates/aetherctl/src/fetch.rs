use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Cursor, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use aether_core::{
    CoreError, FetchProtocol, FetchProtocolOverride, FetchRendererMode, RgbColor, TerminalEnv,
    XdgPaths, resolve_fetch_protocol, select_decoder,
};
use aether_protocol::{ActiveState, IpcCommand, IpcEventPayload, IpcRequest};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use image::AnimationDecoder;
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;

use crate::client::{CliError, send_ipc_request};
use crate::fetch_v2::{
    collect_local_fetch_snapshot, combine_art_and_info_lines, encode_sixel_frame,
    fetch_user_config_path, load_fetch_user_config, render_fetch_module_lines,
    render_unicode_half_block, scale_nearest_neighbor_rgba,
};

pub const KITTY_CHUNK_SIZE: usize = 4096;

const DEFAULT_FRAME_DELAY_MS: u64 = 80;
const FETCH_IMAGE_ID: u32 = 1;
const FASTFETCH_LEFT_PADDING: usize = 30;
const KITTY_PLACE_LEFT_COL: u32 = 2;
const FALLBACK_TTY_COLS: u32 = 80;
const FALLBACK_TTY_ROWS: u32 = 24;
const TTY_SIZE_POLL_ATTEMPTS: usize = 10;
const TTY_SIZE_POLL_INTERVAL_MS: u64 = 15;
const KNOWN_SHELLS: [&str; 12] = [
    "zsh", "bash", "fish", "nu", "sh", "dash", "ash", "ksh", "tcsh", "csh", "elvish", "xonsh",
];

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
    pub static_frame: bool,
    pub protocol_override: FetchProtocolOverride,
    pub no_fastfetch: bool,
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
pub fn encode_kitty_animated_first_frame_chunks(
    frame: &FetchFrame,
    image_id: u32,
    columns: u32,
    rows: u32,
) -> Vec<String> {
    let delay = frame.delay_ms.max(16);
    let header = format!(
        "a=T,f=32,i={image_id},s={},v={},c={columns},r={rows},z={delay},q=2",
        frame.width, frame.height
    );
    encode_chunked_kitty_payload(&frame.rgba, &header)
}

#[must_use]
pub fn encode_kitty_animation_frame_chunks(frame: &FetchFrame, image_id: u32) -> Vec<String> {
    let delay = frame.delay_ms.max(16);
    let header = format!(
        "a=f,f=32,i={image_id},s={},v={},z={delay},X=1,q=2",
        frame.width, frame.height
    );
    encode_chunked_kitty_payload(&frame.rgba, &header)
}

#[must_use]
pub fn encode_kitty_animation_start_with_loops(image_id: u32, loops: u32) -> String {
    let kitty_loop_value = if loops == 0 {
        1
    } else {
        loops.saturating_add(1)
    };
    format!("\x1b_Ga=a,i={image_id},s=3,v={kitty_loop_value},q=2\x1b\\")
}

#[must_use]
pub fn build_kitty_static_sequences(
    frames: &[FetchFrame],
    image_id: u32,
    columns: u32,
    rows: u32,
) -> Vec<String> {
    let Some(first) = frames.first() else {
        return Vec::new();
    };
    encode_kitty_frame_chunks(first, image_id, columns, rows)
}

#[cfg(test)]
#[must_use]
pub fn build_kitty_in_place_sequences(
    frames: &[FetchFrame],
    image_id: u32,
    columns: u32,
    rows: u32,
) -> Vec<String> {
    build_kitty_animated_sequences(frames, image_id, columns, rows, 0)
}

#[must_use]
pub fn build_kitty_animated_sequences(
    frames: &[FetchFrame],
    image_id: u32,
    columns: u32,
    rows: u32,
    loops: u32,
) -> Vec<String> {
    let Some(first) = frames.first() else {
        return Vec::new();
    };
    if frames.len() <= 1 {
        return encode_kitty_frame_chunks(first, image_id, columns, rows);
    }
    let mut sequences = encode_kitty_animated_first_frame_chunks(first, image_id, columns, rows);
    for frame in &frames[1..] {
        sequences.extend(encode_kitty_animation_frame_chunks(frame, image_id));
    }
    sequences.push(encode_kitty_animation_start_with_loops(image_id, loops));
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

#[cfg(test)]
#[must_use]
pub fn is_animated_webp(bytes: &[u8]) -> bool {
    if bytes.len() < 16 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return false;
    }
    let header_len = bytes.len().min(128);
    bytes[..header_len].windows(4).any(|chunk| chunk == b"ANIM")
}

#[must_use]
pub fn effective_fetch_protocol(
    env: &TerminalEnv,
    user_renderer: FetchRendererMode,
    cli_override: FetchProtocolOverride,
    static_frame: bool,
) -> FetchProtocol {
    let combined_override = if cli_override != FetchProtocolOverride::Auto {
        cli_override
    } else {
        match user_renderer {
            FetchRendererMode::Auto => FetchProtocolOverride::Auto,
            FetchRendererMode::Kitty => {
                if env.detect_terminal() == aether_core::TerminalKind::Kitty
                    && !env.in_multiplexer()
                {
                    FetchProtocolOverride::KittyAnim
                } else {
                    FetchProtocolOverride::KittyStatic
                }
            }
            FetchRendererMode::Sixel => FetchProtocolOverride::Sixel,
            FetchRendererMode::HalfBlock => FetchProtocolOverride::HalfBlock,
        }
    };
    let resolved = resolve_fetch_protocol(env, combined_override);
    if static_frame && resolved == FetchProtocol::KittyAnimated {
        FetchProtocol::KittyStatic
    } else {
        resolved
    }
}

pub async fn run_fetch(config: &FetchConfig) -> Result<(), CliError> {
    let user_cfg = fetch_user_config_path()
        .map(|p| load_fetch_user_config(&p))
        .unwrap_or_default();
    let requested_columns = user_cfg.columns.unwrap_or(config.columns);
    let requested_rows = user_cfg.rows.unwrap_or(config.rows);
    let (tty_cols, tty_rows) = if io::stdout().is_terminal() {
        wait_for_tty_dimensions()
    } else {
        (FALLBACK_TTY_COLS, FALLBACK_TTY_ROWS)
    };
    let (columns, rows) = clamp_fetch_grid(requested_columns, requested_rows, tty_cols, tty_rows);
    let term_env = TerminalEnv::from_env();
    let protocol = effective_fetch_protocol(
        &term_env,
        user_cfg.renderer,
        config.protocol_override,
        config.static_frame,
    );

    if protocol == FetchProtocol::None {
        return run_text_only_fetch(config, &user_cfg);
    }

    let bytes = fs::read(&config.asset_path).map_err(|source| CliError::Io {
        path: config.asset_path.clone(),
        source,
    })?;
    let mut frames = decode_fetch_frames(&bytes)?;
    if user_cfg.pixel_art_mode
        && let Some(first) = frames.first_mut()
        && first.width <= 128
        && first.height <= 128
    {
        *first = scale_nearest_neighbor_rgba(first, first.width * 2, first.height * 2);
    }

    match protocol {
        FetchProtocol::KittyAnimated => {
            let sequences = build_kitty_animated_sequences(
                &frames,
                FETCH_IMAGE_ID,
                columns,
                rows,
                config.loops,
            );
            emit_graphic_with_optional_fastfetch(&sequences, rows, config.no_fastfetch)
        }
        FetchProtocol::KittyStatic => {
            let sequences = build_kitty_static_sequences(&frames, FETCH_IMAGE_ID, columns, rows);
            emit_graphic_with_optional_fastfetch(&sequences, rows, config.no_fastfetch)
        }
        FetchProtocol::Sixel => {
            let Some(first) = frames.first() else {
                return Ok(());
            };
            let seq = encode_sixel_frame(first, columns.saturating_mul(8), rows.saturating_mul(14));
            emit_graphic_with_optional_fastfetch(&[seq], rows, config.no_fastfetch)
        }
        FetchProtocol::HalfBlock => {
            let Some(first) = frames.first() else {
                return Ok(());
            };
            render_half_block_fetch(first, config, &user_cfg, columns, rows)
        }
        FetchProtocol::None => Ok(()),
    }
}

fn run_text_only_fetch(
    config: &FetchConfig,
    user_cfg: &aether_core::FetchUserConfig,
) -> Result<(), CliError> {
    if !config.no_fastfetch && command_in_path("fastfetch") {
        let lines = collect_fastfetch_lines(0)?;
        return write_lines_to_stdout(&lines);
    }
    let theme_label = theme_label_from_asset(&config.asset_path);
    let snap = collect_local_fetch_snapshot(theme_label);
    let info = render_fetch_module_lines(user_cfg, &snap);
    write_lines_to_stdout(&info)
}

fn render_half_block_fetch(
    first: &FetchFrame,
    config: &FetchConfig,
    user_cfg: &aether_core::FetchUserConfig,
    columns: u32,
    rows: u32,
) -> Result<(), CliError> {
    let art = render_unicode_half_block(first, columns, rows);
    if config.no_fastfetch {
        return write_lines_to_stdout(&art);
    }
    let info = if command_in_path("fastfetch") {
        collect_fastfetch_lines(0).unwrap_or_else(|_| {
            let snap = collect_local_fetch_snapshot(theme_label_from_asset(&config.asset_path));
            render_fetch_module_lines(user_cfg, &snap)
        })
    } else {
        let snap = collect_local_fetch_snapshot(theme_label_from_asset(&config.asset_path));
        render_fetch_module_lines(user_cfg, &snap)
    };
    let combined = combine_art_and_info_lines(&art, &info);
    write_lines_to_stdout(&combined)
}

fn emit_graphic_with_optional_fastfetch(
    sequences: &[String],
    rows: u32,
    no_fastfetch: bool,
) -> Result<(), CliError> {
    if !no_fastfetch && io::stdout().is_terminal() && command_in_path("fastfetch") {
        let padded_lines = collect_padded_fastfetch_lines(rows)?;
        let line_count = u32::try_from(padded_lines.len()).unwrap_or(rows.saturating_add(1));
        write_lines_to_stdout(&padded_lines)?;
        let end_row = query_tty_cursor_row();
        let place_row = compute_kitty_place_row(end_row, line_count, rows);
        let mut stdout = io::stdout().lock();
        write!(stdout, "\x1b[{place_row};{KITTY_PLACE_LEFT_COL}H").map_err(|source| {
            CliError::Io {
                path: PathBuf::from("stdout"),
                source,
            }
        })?;
        for seq in sequences {
            stdout
                .write_all(seq.as_bytes())
                .map_err(|source| CliError::Io {
                    path: PathBuf::from("stdout"),
                    source,
                })?;
        }
        if let Some(row) = end_row {
            let _ = write!(stdout, "\x1b[{row};1H");
        } else {
            let _ = stdout.write_all(b"\n");
        }
        return stdout.flush().map_err(|source| CliError::Io {
            path: PathBuf::from("stdout"),
            source,
        });
    }
    write_sequences_to_stdout(sequences)
}

fn theme_label_from_asset(path: &Path) -> &str {
    path.parent()
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
        .unwrap_or("aether")
}

fn existing_path(raw: Option<&str>) -> Option<PathBuf> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = PathBuf::from(trimmed);
    path.is_file().then_some(path)
}

fn command_in_path(binary: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|dir| dir.join(binary).is_file())
}

#[must_use]
pub fn resolve_real_shell_name_from_ancestors(
    ancestor_comms: &[&str],
    shell_env: Option<&str>,
) -> String {
    for raw in ancestor_comms {
        let cleaned = raw.trim().trim_start_matches('-').to_ascii_lowercase();
        if KNOWN_SHELLS.contains(&cleaned.as_str()) {
            return cleaned;
        }
    }
    if let Some(base) = shell_env
        .and_then(|s| Path::new(s.trim()).file_name())
        .and_then(|n| n.to_str())
    {
        let cleaned = base.trim().trim_start_matches('-').to_ascii_lowercase();
        if !cleaned.is_empty() && cleaned != "aetherctl" {
            return cleaned;
        }
    }
    "sh".to_owned()
}

#[must_use]
pub fn detect_real_shell_name() -> String {
    let ancestors = collect_proc_ancestor_comms(6);
    let refs: Vec<&str> = ancestors.iter().map(String::as_str).collect();
    resolve_real_shell_name_from_ancestors(&refs, env::var("SHELL").ok().as_deref())
}

#[must_use]
pub fn detect_real_shell_label() -> String {
    let shell_name = detect_real_shell_name();
    match query_shell_version(&shell_name) {
        Some(ver) => format!("{shell_name} {ver}"),
        None => shell_name,
    }
}

#[must_use]
pub fn extract_shell_version_token(output: &str) -> Option<String> {
    let first_line = output.lines().next().unwrap_or_default();
    for raw_word in first_line.split_whitespace() {
        let trimmed = raw_word.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '.');
        let core = trimmed.split(['(', '-', '+']).next().unwrap_or_default();
        let dot_count = core.chars().filter(|&ch| ch == '.').count();
        if dot_count >= 1
            && core.chars().all(|ch| ch.is_ascii_digit() || ch == '.')
            && core.starts_with(|ch: char| ch.is_ascii_digit())
        {
            return Some(core.to_owned());
        }
    }
    None
}

#[must_use]
pub fn patch_fastfetch_shell_line(line: &str, real_shell_display: &str) -> String {
    let Some(idx) = line.find("aetherctl") else {
        return line.to_owned();
    };
    if idx > 0 && line.as_bytes().get(idx - 1) == Some(&b'/') {
        return line.to_owned();
    }
    let after_name = &line[idx + "aetherctl".len()..];
    let version_skip = match after_name.strip_prefix(' ') {
        Some(rest) => {
            let token_len = rest
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            if token_len > 0 && rest[..token_len].contains('.') {
                1 + token_len
            } else {
                0
            }
        }
        None => 0,
    };
    let mut patched = String::with_capacity(line.len() + real_shell_display.len());
    patched.push_str(&line[..idx]);
    patched.push_str(real_shell_display);
    patched.push_str(&after_name[version_skip..]);
    patched
}

fn collect_proc_ancestor_comms(max_hops: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut pid = read_proc_ppid(std::process::id());
    for _ in 0..max_hops {
        let Some(current) = pid else {
            break;
        };
        if current <= 1 {
            break;
        }
        if let Ok(comm) = fs::read_to_string(format!("/proc/{current}/comm")) {
            let trimmed = comm.trim().to_owned();
            if !trimmed.is_empty() {
                out.push(trimmed);
            }
        }
        pid = read_proc_ppid(current);
    }
    out
}

fn read_proc_ppid(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let close_paren = stat.rfind(')')?;
    let rest = stat.get(close_paren + 2..)?;
    let mut fields = rest.split_whitespace();
    let _state = fields.next()?;
    fields.next()?.parse::<u32>().ok()
}

fn query_shell_version(shell_name: &str) -> Option<String> {
    if !KNOWN_SHELLS.contains(&shell_name) {
        return None;
    }
    let output = Command::new(shell_name)
        .arg("--version")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    extract_shell_version_token(&stdout)
}

#[must_use]
pub fn parse_stty_size(raw: &str) -> Option<(u32, u32)> {
    let mut parts = raw.split_whitespace();
    let rows = parts.next()?.parse::<u32>().ok()?;
    let cols = parts.next()?.parse::<u32>().ok()?;
    Some((cols, rows))
}

#[must_use]
pub fn clamp_fetch_grid(
    requested_cols: u32,
    requested_rows: u32,
    term_cols: u32,
    term_rows: u32,
) -> (u32, u32) {
    let safe_cols = if term_cols == 0 {
        FALLBACK_TTY_COLS
    } else {
        term_cols
    };
    let safe_rows = if term_rows == 0 {
        FALLBACK_TTY_ROWS
    } else {
        term_rows
    };
    let max_art_cols = safe_cols.saturating_sub(4).max(12);
    let max_art_rows = safe_rows.saturating_sub(2).max(8);
    (
        requested_cols.clamp(8, max_art_cols),
        requested_rows.clamp(6, max_art_rows),
    )
}

fn wait_for_tty_dimensions() -> (u32, u32) {
    for attempt in 0..TTY_SIZE_POLL_ATTEMPTS {
        if let Some(raw) = run_stty(&["size"])
            && let Some((cols, rows)) = parse_stty_size(&raw)
            && cols > 0
            && rows > 0
        {
            return (cols, rows);
        }
        if attempt + 1 < TTY_SIZE_POLL_ATTEMPTS {
            std::thread::sleep(std::time::Duration::from_millis(TTY_SIZE_POLL_INTERVAL_MS));
        }
    }
    (FALLBACK_TTY_COLS, FALLBACK_TTY_ROWS)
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
    top.min(max_top).max(1)
}

fn resolve_generated_fastfetch_config() -> Option<PathBuf> {
    let xdg = XdgPaths::from_env().ok()?;
    let candidate = xdg.state_generated_dir().join("fastfetch.jsonc");
    candidate.is_file().then_some(candidate)
}

fn collect_fastfetch_lines(left_padding: usize) -> Result<Vec<String>, CliError> {
    let mut cmd = Command::new("fastfetch");
    if let Some(cfg_path) = resolve_generated_fastfetch_config() {
        cmd.arg("--config").arg(cfg_path);
    }
    cmd.args(["--logo", "none", "--pipe", "false"]);
    if left_padding > 0 {
        cmd.args(["--logo-padding-left", &left_padding.to_string()]);
    }
    let output = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|source| CliError::Io {
            path: PathBuf::from("fastfetch"),
            source,
        })?;

    let raw = String::from_utf8_lossy(&output.stdout);
    let real_shell = detect_real_shell_label();
    let pad = " ".repeat(left_padding);
    let lines = raw
        .lines()
        .map(|line| {
            let fixed = patch_fastfetch_shell_line(line, &real_shell);
            if left_padding == 0 || fixed.starts_with(&pad) {
                fixed
            } else {
                format!("{pad}{fixed}")
            }
        })
        .collect();
    Ok(lines)
}

fn collect_padded_fastfetch_lines(min_image_rows: u32) -> Result<Vec<String>, CliError> {
    let mut lines = collect_fastfetch_lines(FASTFETCH_LEFT_PADDING)?;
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

fn write_lines_to_stdout(lines: &[String]) -> Result<(), CliError> {
    let mut stdout = io::stdout().lock();
    for line in lines {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_frames() -> Vec<FetchFrame> {
        vec![
            FetchFrame {
                width: 2,
                height: 2,
                rgba: vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0],
                delay_ms: 80,
            },
            FetchFrame {
                width: 2,
                height: 2,
                rgba: vec![0, 0, 0, 0, 255, 255, 0, 255, 0, 255, 255, 255, 0, 0, 0, 0],
                delay_ms: 90,
            },
        ]
    }

    #[test]
    fn ghostty_static_sequences_emit_only_frame_zero_and_zero_animation_controls() {
        let frames = sample_frames();
        let seqs = build_kitty_static_sequences(&frames, 1, 26, 14);
        assert!(!seqs.is_empty());
        assert!(seqs[0].contains("a=T,f=32,i=1,s=2,v=2,c=26,r=14,q=2"));
        assert!(!seqs.iter().any(|s| s.contains("a=f")));
        assert!(!seqs.iter().any(|s| s.contains("a=a")));
    }

    #[test]
    fn kitty_animated_sequences_set_replace_composition_mode_and_loop_count() {
        let frames = sample_frames();
        let seqs = build_kitty_animated_sequences(&frames, 1, 26, 14, 2);
        assert!(
            seqs.iter()
                .any(|s| s.contains("a=T,f=32,i=1,s=2,v=2,c=26,r=14,z=80,q=2"))
        );
        assert!(
            seqs.iter()
                .any(|s| s.contains("a=f,f=32,i=1,s=2,v=2,z=90,X=1,q=2"))
        );
        assert!(seqs.iter().any(|s| s.contains("a=a,i=1,s=3,v=3,q=2")));

        let inf = build_kitty_animated_sequences(&frames, 1, 26, 14, 0);
        assert!(inf.iter().any(|s| s.contains("a=a,i=1,s=3,v=1,q=2")));
    }

    #[test]
    fn real_shell_resolution_never_returns_aetherctl_and_patches_fastfetch_line() {
        assert_eq!(
            resolve_real_shell_name_from_ancestors(&["aetherctl", "zsh"], Some("/usr/bin/bash")),
            "zsh"
        );
        assert_eq!(
            resolve_real_shell_name_from_ancestors(&["aetherctl"], Some("/usr/bin/fish")),
            "fish"
        );
        assert_eq!(
            resolve_real_shell_name_from_ancestors(
                &["aetherctl"],
                Some("/usr/local/bin/aetherctl")
            ),
            "sh"
        );
        assert_eq!(
            extract_shell_version_token("zsh 5.9.3 (x86_64-pc-linux-gnu)"),
            Some("5.9.3".to_owned())
        );
        assert_eq!(
            extract_shell_version_token("GNU bash, version 5.3.20(1)-release"),
            Some("5.3.20".to_owned())
        );

        let ansi_line = "  \x1b[32mShell\x1b[0m: aetherctl 0.1.0";
        assert_eq!(
            patch_fastfetch_shell_line(ansi_line, "zsh 5.9.3"),
            "  \x1b[32mShell\x1b[0m: zsh 5.9.3"
        );
        let unchanged = "  \x1b[32mTerminal\x1b[0m: ghostty 1.1.0";
        assert_eq!(
            patch_fastfetch_shell_line(unchanged, "zsh 5.9.3"),
            unchanged
        );
    }

    #[test]
    fn static_flag_downgrades_kitty_animated_to_kitty_static() {
        let kitty = TerminalEnv {
            term: Some("xterm-kitty".to_owned()),
            kitty_window_id: Some("1".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(
            effective_fetch_protocol(
                &kitty,
                FetchRendererMode::Auto,
                FetchProtocolOverride::Auto,
                true
            ),
            FetchProtocol::KittyStatic
        );
    }

    #[test]
    fn zero_pty_dimensions_fallback_safely_and_place_row_is_always_at_least_one() {
        assert_eq!(parse_stty_size("24 80\n"), Some((80, 24)));
        assert_eq!(parse_stty_size("0 0\n"), Some((0, 0)));
        assert_eq!(clamp_fetch_grid(26, 14, 0, 0), (26, 14));
        assert_eq!(clamp_fetch_grid(26, 14, 20, 12), (16, 10));
        assert_eq!(compute_kitty_place_row(Some(16), 18, 14), 1);
        assert_eq!(compute_kitty_place_row(None, 18, 14), 1);
        assert_eq!(compute_kitty_place_row(Some(30), 16, 14), 14);
    }
}
