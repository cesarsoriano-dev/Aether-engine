use std::env;
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use fast_image_resize::images::Image as FirImage;
use fast_image_resize::pixels::PixelType;
use fast_image_resize::{FilterType, ResizeAlg, ResizeOptions, Resizer};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::{WebPDecoder, WebPEncoder};
use image::{AnimationDecoder, ImageDecoder as _};
use thiserror::Error;
use zune_jpeg::JpegDecoder as ZuneJpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::error::CoreError;
use crate::storage::write_atomic_with_mode;

pub const MAX_AVATAR_FILE_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_AVATAR_DIMENSION: u32 = 4_096;
pub const MAX_AVATAR_ANIMATION_FRAMES: usize = 180;
pub const AVATAR_OUTPUT_SIZE: u32 = 512;
pub const AVATAR_THUMB_SIZE: u32 = 128;
pub const AVATAR_ANIMATED_MAX_SIDE: u32 = 384;
pub const AVATAR_DIR_MODE: u32 = 0o700;
pub const AVATAR_FILE_MODE: u32 = 0o600;
pub const DOT_FACE_MODE: u32 = 0o644;

const MANAGED_FACE_HASH_FILE: &str = ".face.managed.blake3";
const STANDARD_BIN_DIRS: [&str; 4] = [
    "/run/current-system/sw/bin",
    "/usr/local/bin",
    "/usr/bin",
    "/bin",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarFormat {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl AvatarFormat {
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AvatarCropSpec {
    pub crop_x: f64,
    pub crop_y: f64,
    pub crop_zoom: f64,
    pub pixel_art_mode: bool,
}

impl Default for AvatarCropSpec {
    fn default() -> Self {
        Self {
            crop_x: 0.0,
            crop_y: 0.0,
            crop_zoom: 1.0,
            pixel_art_mode: false,
        }
    }
}

impl AvatarCropSpec {
    pub fn validated(self) -> Result<Self, AvatarProcessError> {
        if !self.crop_x.is_finite() || !self.crop_y.is_finite() || !self.crop_zoom.is_finite() {
            return Err(AvatarProcessError::InvalidCrop);
        }
        Ok(Self {
            crop_x: self.crop_x.clamp(-1.0, 1.0),
            crop_y: self.crop_y.clamp(-1.0, 1.0),
            crop_zoom: self.crop_zoom.clamp(1.0, 3.0),
            pixel_art_mode: self.pixel_art_mode,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ValidatedAvatarSource {
    pub format: AvatarFormat,
    pub is_animated: bool,
    pub width: u32,
    pub height: u32,
    pub frame_count: usize,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ProcessedStaticAvatar {
    pub avatar_webp: Vec<u8>,
    pub avatar_static_png: Vec<u8>,
    pub avatar_thumb_webp: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedAvatarPaths {
    pub avatar_path: PathBuf,
    pub avatar_static_path: PathBuf,
    pub avatar_thumb_path: PathBuf,
    pub is_animated: bool,
}

#[derive(Debug, Error)]
pub enum AvatarProcessError {
    #[error("invalid avatar source path: {0}")]
    InvalidPath(String),
    #[error("symlinks are rejected for avatar path: {0}")]
    SymlinkRejected(String),
    #[error("avatar source is not a regular file")]
    NotRegularFile,
    #[error("avatar file exceeds 10 MiB limit ({0} bytes)")]
    FileTooLarge(u64),
    #[error("unsupported or invalid image format")]
    UnsupportedFormat,
    #[error("image dimensions {width}x{height} exceed 4096x4096 limit")]
    DimensionsExceeded { width: u32, height: u32 },
    #[error("animation exceeds 180 frame limit")]
    TooManyFrames,
    #[error("invalid non-finite crop parameters")]
    InvalidCrop,
    #[error("failed to decode avatar image: {0}")]
    DecodeFailed(String),
    #[error("failed to encode avatar image: {0}")]
    EncodeFailed(String),
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Core(#[from] CoreError),
}

#[must_use]
pub fn detect_avatar_magic(bytes: &[u8]) -> Option<AvatarFormat> {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return Some(AvatarFormat::Png);
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some(AvatarFormat::Jpeg);
    }
    if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return Some(AvatarFormat::Gif);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(AvatarFormat::Webp);
    }
    None
}

#[must_use]
pub fn webp_has_animation_chunk(bytes: &[u8]) -> bool {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return false;
    }
    let mut offset = 12usize;
    while offset + 8 <= bytes.len() {
        let fourcc = &bytes[offset..offset + 4];
        let chunk_len = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let payload_start = offset + 8;
        if fourcc == b"ANIM" || fourcc == b"ANMF" {
            return true;
        }
        if fourcc == b"VP8X" && payload_start < bytes.len() && (bytes[payload_start] & 0x02) != 0 {
            return true;
        }
        let padded = chunk_len.saturating_add(chunk_len & 1);
        match payload_start.checked_add(padded) {
            Some(next) if next > offset => offset = next,
            _ => break,
        }
    }
    false
}

pub fn resolve_profile_data_dir() -> Result<PathBuf, CoreError> {
    if let Ok(value) = env::var("XDG_DATA_HOME")
        && !value.is_empty()
    {
        return Ok(PathBuf::from(value).join("aether").join("profile"));
    }
    let home = env::var("HOME")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or(CoreError::MissingXdgDirectory("XDG_DATA_HOME"))?;
    Ok(PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("aether")
        .join("profile"))
}

pub fn validate_and_read_avatar_file(path: &Path) -> Result<Vec<u8>, AvatarProcessError> {
    let raw_str = path.to_string_lossy();
    if raw_str.is_empty() || raw_str.chars().any(char::is_control) {
        return Err(AvatarProcessError::InvalidPath(
            "path is empty or contains control characters".to_owned(),
        ));
    }
    if !path.is_absolute() {
        return Err(AvatarProcessError::InvalidPath(
            "avatar path must be absolute".to_owned(),
        ));
    }

    let mut current = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                return Err(AvatarProcessError::InvalidPath(
                    "parent traversal rejected".to_owned(),
                ));
            }
            Component::RootDir => current.push(Path::new("/")),
            Component::Normal(part) => {
                current.push(part);
                let meta =
                    fs::symlink_metadata(&current).map_err(|source| AvatarProcessError::Io {
                        path: current.clone(),
                        source,
                    })?;
                if meta.file_type().is_symlink() {
                    return Err(AvatarProcessError::SymlinkRejected(
                        current.to_string_lossy().into_owned(),
                    ));
                }
            }
            Component::CurDir | Component::Prefix(_) => {}
        }
    }

    let meta = fs::symlink_metadata(path).map_err(|source| AvatarProcessError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if !meta.file_type().is_file() {
        return Err(AvatarProcessError::NotRegularFile);
    }
    if meta.len() > MAX_AVATAR_FILE_BYTES {
        return Err(AvatarProcessError::FileTooLarge(meta.len()));
    }

    let file = File::open(path).map_err(|source| AvatarProcessError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut bytes = Vec::with_capacity(usize::try_from(meta.len()).unwrap_or(0));
    file.take(MAX_AVATAR_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|source| AvatarProcessError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    if bytes.len() as u64 > MAX_AVATAR_FILE_BYTES {
        return Err(AvatarProcessError::FileTooLarge(bytes.len() as u64));
    }
    Ok(bytes)
}

pub fn inspect_avatar_bytes(bytes: Vec<u8>) -> Result<ValidatedAvatarSource, AvatarProcessError> {
    if bytes.is_empty() {
        return Err(AvatarProcessError::UnsupportedFormat);
    }
    if bytes.len() as u64 > MAX_AVATAR_FILE_BYTES {
        return Err(AvatarProcessError::FileTooLarge(bytes.len() as u64));
    }
    let format = detect_avatar_magic(&bytes).ok_or(AvatarProcessError::UnsupportedFormat)?;
    let (width, height, frame_count, is_animated) = match format {
        AvatarFormat::Png => inspect_png(&bytes)?,
        AvatarFormat::Jpeg => inspect_jpeg(&bytes)?,
        AvatarFormat::Gif => inspect_gif(&bytes)?,
        AvatarFormat::Webp => inspect_webp(&bytes)?,
    };
    validate_dimensions(width, height)?;
    if frame_count > MAX_AVATAR_ANIMATION_FRAMES {
        return Err(AvatarProcessError::TooManyFrames);
    }
    Ok(ValidatedAvatarSource {
        format,
        is_animated,
        width,
        height,
        frame_count,
        bytes,
    })
}

pub fn decode_avatar_first_frame_rgba(
    source: &ValidatedAvatarSource,
) -> Result<(u32, u32, Vec<u8>), AvatarProcessError> {
    match source.format {
        AvatarFormat::Png => decode_png_rgba(&source.bytes),
        AvatarFormat::Jpeg => decode_jpeg_rgba(&source.bytes),
        AvatarFormat::Gif => decode_gif_first_frame_rgba(&source.bytes),
        AvatarFormat::Webp => decode_webp_first_frame_rgba(&source.bytes),
    }
}

#[must_use]
pub fn compute_square_crop_rect(width: u32, height: u32, crop: &AvatarCropSpec) -> (u32, u32, u32) {
    let base_side = width.min(height).max(1);
    let zoom = crop.crop_zoom.clamp(1.0, 3.0);
    let side_f = (f64::from(base_side) / zoom)
        .round()
        .clamp(1.0, f64::from(base_side));
    let crop_side = (side_f as u32).clamp(1, base_side);

    let max_x = width.saturating_sub(crop_side);
    let max_y = height.saturating_sub(crop_side);
    let half_x = f64::from(max_x) / 2.0;
    let half_y = f64::from(max_y) / 2.0;
    let offset_x = (half_x + crop.crop_x.clamp(-1.0, 1.0) * half_x)
        .round()
        .clamp(0.0, f64::from(max_x)) as u32;
    let offset_y = (half_y + crop.crop_y.clamp(-1.0, 1.0) * half_y)
        .round()
        .clamp(0.0, f64::from(max_y)) as u32;
    (offset_x, offset_y, crop_side)
}

pub fn process_static_avatar(
    source: &ValidatedAvatarSource,
    crop: &AvatarCropSpec,
) -> Result<ProcessedStaticAvatar, AvatarProcessError> {
    let clean_crop = crop.validated()?;
    let (width, height, rgba) = decode_avatar_first_frame_rgba(source)?;
    validate_dimensions(width, height)?;
    let (crop_x, crop_y, crop_side) = compute_square_crop_rect(width, height, &clean_crop);
    let cropped = extract_square_rgba(width, &rgba, crop_x, crop_y, crop_side)?;
    let full_rgba = resize_rgba_square(
        crop_side,
        &cropped,
        AVATAR_OUTPUT_SIZE,
        clean_crop.pixel_art_mode,
    )?;
    let thumb_rgba = resize_rgba_square(
        crop_side,
        &cropped,
        AVATAR_THUMB_SIZE,
        clean_crop.pixel_art_mode,
    )?;

    let avatar_webp = encode_rgba_webp(AVATAR_OUTPUT_SIZE, &full_rgba)?;
    let avatar_static_png = encode_rgba_png(AVATAR_OUTPUT_SIZE, &full_rgba)?;
    let avatar_thumb_webp = encode_rgba_webp(AVATAR_THUMB_SIZE, &thumb_rgba)?;
    Ok(ProcessedStaticAvatar {
        avatar_webp,
        avatar_static_png,
        avatar_thumb_webp,
    })
}

#[must_use]
pub fn resolve_imagemagick_binary_in(search_dirs: &[PathBuf]) -> Option<(&'static str, PathBuf)> {
    for candidate_name in ["magick", "convert"] {
        for dir in search_dirs {
            let candidate = dir.join(candidate_name);
            if is_executable_file(&candidate) {
                return Some((candidate_name, candidate));
            }
        }
    }
    None
}

#[must_use]
pub fn resolve_imagemagick_binary() -> Option<(&'static str, PathBuf)> {
    let mut dirs = Vec::new();
    if let Ok(path_var) = env::var("PATH") {
        dirs.extend(env::split_paths(&path_var));
    }
    for fallback in STANDARD_BIN_DIRS {
        let path = PathBuf::from(fallback);
        if !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    resolve_imagemagick_binary_in(&dirs)
}

pub fn write_profile_outputs_atomic(
    profile_dir: &Path,
    static_png: &[u8],
    thumb_webp: &[u8],
    main_bytes: &[u8],
    main_ext: &str,
    is_animated: bool,
) -> Result<ManagedAvatarPaths, AvatarProcessError> {
    ensure_profile_dir_mode(profile_dir)?;
    let avatar_filename = match main_ext {
        "gif" => "avatar.gif",
        "png" => "avatar.png",
        _ => "avatar.webp",
    };
    for stale in ["avatar.webp", "avatar.gif", "avatar.png"] {
        if stale != avatar_filename {
            let _ = fs::remove_file(profile_dir.join(stale));
        }
    }
    let avatar_path = profile_dir.join(avatar_filename);
    let avatar_static_path = profile_dir.join("avatar_static.png");
    let avatar_thumb_path = profile_dir.join("avatar_thumb.webp");

    write_atomic_with_mode(&avatar_path, main_bytes, AVATAR_FILE_MODE)?;
    write_atomic_with_mode(&avatar_static_path, static_png, AVATAR_FILE_MODE)?;
    write_atomic_with_mode(&avatar_thumb_path, thumb_webp, AVATAR_FILE_MODE)?;

    Ok(ManagedAvatarPaths {
        avatar_path,
        avatar_static_path,
        avatar_thumb_path,
        is_animated,
    })
}

pub fn sync_dot_face_atomic(
    profile_dir: &Path,
    home_dir: &Path,
    static_png: &[u8],
) -> Result<PathBuf, AvatarProcessError> {
    ensure_profile_dir_mode(profile_dir)?;
    let target = home_dir.join(".face");
    if let Ok(meta) = fs::symlink_metadata(&target)
        && meta.file_type().is_symlink()
    {
        return Err(AvatarProcessError::SymlinkRejected(
            target.to_string_lossy().into_owned(),
        ));
    }
    write_atomic_with_mode(&target, static_png, DOT_FACE_MODE)?;
    let hash = blake3::hash(static_png).to_hex().to_string();
    write_atomic_with_mode(
        &profile_dir.join(MANAGED_FACE_HASH_FILE),
        hash.as_bytes(),
        AVATAR_FILE_MODE,
    )?;
    Ok(target)
}

pub fn clear_managed_avatar_files(
    profile_dir: &Path,
    home_dir: Option<&Path>,
) -> Result<(), AvatarProcessError> {
    for name in [
        "avatar.webp",
        "avatar.gif",
        "avatar.png",
        "avatar_static.png",
        "avatar_thumb.webp",
    ] {
        let candidate = profile_dir.join(name);
        if candidate.exists() {
            let _ = fs::remove_file(candidate);
        }
    }
    let marker_path = profile_dir.join(MANAGED_FACE_HASH_FILE);
    if let Some(home) = home_dir
        && let Ok(expected_hash) = fs::read_to_string(&marker_path)
    {
        let face_path = home.join(".face");
        if let Ok(meta) = fs::symlink_metadata(&face_path)
            && meta.file_type().is_file()
            && let Ok(face_bytes) = fs::read(&face_path)
        {
            let actual_hash = blake3::hash(&face_bytes).to_hex().to_string();
            if actual_hash == expected_hash.trim() {
                let _ = fs::remove_file(&face_path);
            }
        }
    }
    if marker_path.exists() {
        let _ = fs::remove_file(marker_path);
    }
    Ok(())
}

fn ensure_profile_dir_mode(profile_dir: &Path) -> Result<(), AvatarProcessError> {
    fs::create_dir_all(profile_dir).map_err(|source| AvatarProcessError::Io {
        path: profile_dir.to_path_buf(),
        source,
    })?;
    fs::set_permissions(profile_dir, fs::Permissions::from_mode(AVATAR_DIR_MODE)).map_err(
        |source| AvatarProcessError::Io {
            path: profile_dir.to_path_buf(),
            source,
        },
    )
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), AvatarProcessError> {
    if width == 0 || height == 0 || width > MAX_AVATAR_DIMENSION || height > MAX_AVATAR_DIMENSION {
        return Err(AvatarProcessError::DimensionsExceeded { width, height });
    }
    Ok(())
}

fn inspect_png(bytes: &[u8]) -> Result<(u32, u32, usize, bool), AvatarProcessError> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let reader = decoder
        .read_info()
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let info = reader.info();
    Ok((info.width, info.height, 1, false))
}

fn inspect_jpeg(bytes: &[u8]) -> Result<(u32, u32, usize, bool), AvatarProcessError> {
    let mut decoder = ZuneJpegDecoder::new(bytes);
    decoder
        .decode_headers()
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let info = decoder
        .info()
        .ok_or_else(|| AvatarProcessError::DecodeFailed("missing JPEG header".to_owned()))?;
    Ok((u32::from(info.width), u32::from(info.height), 1, false))
}

fn inspect_gif(bytes: &[u8]) -> Result<(u32, u32, usize, bool), AvatarProcessError> {
    let decoder = GifDecoder::new(Cursor::new(bytes))
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let (width, height) = decoder.dimensions();
    validate_dimensions(width, height)?;
    let mut count = 0usize;
    for frame in decoder.into_frames() {
        frame.map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
        count += 1;
        if count > MAX_AVATAR_ANIMATION_FRAMES {
            return Err(AvatarProcessError::TooManyFrames);
        }
    }
    if count == 0 {
        return Err(AvatarProcessError::DecodeFailed(
            "GIF has zero frames".to_owned(),
        ));
    }
    Ok((width, height, count, count > 1))
}

fn inspect_webp(bytes: &[u8]) -> Result<(u32, u32, usize, bool), AvatarProcessError> {
    let decoder = WebPDecoder::new(Cursor::new(bytes))
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let (width, height) = decoder.dimensions();
    validate_dimensions(width, height)?;
    let anim_hint = decoder.has_animation() || webp_has_animation_chunk(bytes);
    if !anim_hint {
        return Ok((width, height, 1, false));
    }
    let mut count = 0usize;
    for frame in decoder.into_frames() {
        frame.map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
        count += 1;
        if count > MAX_AVATAR_ANIMATION_FRAMES {
            return Err(AvatarProcessError::TooManyFrames);
        }
    }
    if count == 0 {
        return Err(AvatarProcessError::DecodeFailed(
            "animated WebP has zero frames".to_owned(),
        ));
    }
    Ok((width, height, count, count > 1))
}

fn decode_png_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), AvatarProcessError> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let mut buffer = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let raw = &buffer[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => rgb_to_rgba(raw),
        png::ColorType::Grayscale => gray_to_rgba(raw),
        png::ColorType::GrayscaleAlpha => gray_alpha_to_rgba(raw),
        png::ColorType::Indexed => {
            return Err(AvatarProcessError::DecodeFailed(
                "unexpanded indexed PNG".to_owned(),
            ));
        }
    };
    Ok((info.width, info.height, rgba))
}

fn decode_jpeg_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), AvatarProcessError> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = ZuneJpegDecoder::new_with_options(bytes, options);
    let rgb = decoder
        .decode()
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let info = decoder
        .info()
        .ok_or_else(|| AvatarProcessError::DecodeFailed("missing JPEG info".to_owned()))?;
    Ok((
        u32::from(info.width),
        u32::from(info.height),
        rgb_to_rgba(&rgb),
    ))
}

fn decode_gif_first_frame_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), AvatarProcessError> {
    let decoder = GifDecoder::new(Cursor::new(bytes))
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let first = decoder
        .into_frames()
        .next()
        .ok_or_else(|| AvatarProcessError::DecodeFailed("empty GIF".to_owned()))?
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let buf = first.into_buffer();
    Ok((buf.width(), buf.height(), buf.into_raw()))
}

fn decode_webp_first_frame_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), AvatarProcessError> {
    let decoder = WebPDecoder::new(Cursor::new(bytes))
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    if decoder.has_animation() {
        let first = decoder
            .into_frames()
            .next()
            .ok_or_else(|| AvatarProcessError::DecodeFailed("empty animated WebP".to_owned()))?
            .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
        let buf = first.into_buffer();
        return Ok((buf.width(), buf.height(), buf.into_raw()));
    }
    let (width, height) = decoder.dimensions();
    let color_type = decoder.color_type();
    let total_bytes = usize::try_from(decoder.total_bytes())
        .map_err(|_| AvatarProcessError::DecodeFailed("WebP buffer overflow".to_owned()))?;
    let mut raw = vec![0u8; total_bytes];
    decoder
        .read_image(&mut raw)
        .map_err(|err| AvatarProcessError::DecodeFailed(err.to_string()))?;
    let rgba = match color_type {
        image::ColorType::Rgba8 => raw,
        image::ColorType::Rgb8 => rgb_to_rgba(&raw),
        other => {
            return Err(AvatarProcessError::DecodeFailed(format!(
                "unsupported WebP color type {other:?}"
            )));
        }
    };
    Ok((width, height, rgba))
}

fn extract_square_rgba(
    src_width: u32,
    rgba: &[u8],
    crop_x: u32,
    crop_y: u32,
    crop_side: u32,
) -> Result<Vec<u8>, AvatarProcessError> {
    let row_bytes = (crop_side as usize)
        .checked_mul(4)
        .ok_or_else(|| AvatarProcessError::DecodeFailed("crop overflow".to_owned()))?;
    let total = row_bytes
        .checked_mul(crop_side as usize)
        .ok_or_else(|| AvatarProcessError::DecodeFailed("crop overflow".to_owned()))?;
    let mut out = vec![0u8; total];
    let src_stride = (src_width as usize)
        .checked_mul(4)
        .ok_or_else(|| AvatarProcessError::DecodeFailed("stride overflow".to_owned()))?;
    for row in 0..crop_side {
        let src_row_start = ((crop_y + row) as usize)
            .checked_mul(src_stride)
            .and_then(|base| base.checked_add((crop_x as usize).saturating_mul(4)))
            .ok_or_else(|| AvatarProcessError::DecodeFailed("crop out of bounds".to_owned()))?;
        let src_row_end = src_row_start
            .checked_add(row_bytes)
            .ok_or_else(|| AvatarProcessError::DecodeFailed("crop out of bounds".to_owned()))?;
        let dst_start = (row as usize) * row_bytes;
        let dst_end = dst_start + row_bytes;
        let slice = rgba
            .get(src_row_start..src_row_end)
            .ok_or_else(|| AvatarProcessError::DecodeFailed("crop out of bounds".to_owned()))?;
        out[dst_start..dst_end].copy_from_slice(slice);
    }
    Ok(out)
}

fn resize_rgba_square(
    src_side: u32,
    src_rgba: &[u8],
    dst_side: u32,
    pixel_art_mode: bool,
) -> Result<Vec<u8>, AvatarProcessError> {
    if src_side == dst_side {
        return Ok(src_rgba.to_vec());
    }
    let src = FirImage::from_vec_u8(src_side, src_side, src_rgba.to_vec(), PixelType::U8x4)
        .map_err(|err| AvatarProcessError::EncodeFailed(err.to_string()))?;
    let mut dst = FirImage::new(dst_side, dst_side, PixelType::U8x4);
    let alg = if pixel_art_mode {
        ResizeAlg::Nearest
    } else {
        ResizeAlg::Convolution(FilterType::Lanczos3)
    };
    let options = ResizeOptions::new().resize_alg(alg);
    let mut resizer = Resizer::new();
    resizer
        .resize(&src, &mut dst, &options)
        .map_err(|err| AvatarProcessError::EncodeFailed(err.to_string()))?;
    Ok(dst.into_vec())
}

fn encode_rgba_png(side: u32, rgba: &[u8]) -> Result<Vec<u8>, AvatarProcessError> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, side, side);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|err| AvatarProcessError::EncodeFailed(err.to_string()))?;
        writer
            .write_image_data(rgba)
            .map_err(|err| AvatarProcessError::EncodeFailed(err.to_string()))?;
    }
    Ok(out)
}

fn encode_rgba_webp(side: u32, rgba: &[u8]) -> Result<Vec<u8>, AvatarProcessError> {
    let mut out = Vec::new();
    let encoder = WebPEncoder::new_lossless(&mut out);
    encoder
        .encode(rgba, side, side, image::ExtendedColorType::Rgba8)
        .map_err(|err| AvatarProcessError::EncodeFailed(err.to_string()))?;
    Ok(out)
}

fn rgb_to_rgba(rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity((rgb.len() / 3) * 4);
    for px in rgb.chunks_exact(3) {
        out.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }
    out
}

fn gray_to_rgba(gray: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(gray.len() * 4);
    for &v in gray {
        out.extend_from_slice(&[v, v, v, 255]);
    }
    out
}

fn gray_alpha_to_rgba(ga: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity((ga.len() / 2) * 4);
    for px in ga.chunks_exact(2) {
        out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
    }
    out
}

fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use tempfile::tempdir;

    use super::*;

    fn build_test_png_with_exif_chunk(
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, AvatarProcessError> {
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for y in 0..height {
            for x in 0..width {
                let idx = ((y * width + x) * 4) as usize;
                rgba[idx] = (x % 255) as u8;
                rgba[idx + 1] = (y % 255) as u8;
                rgba[idx + 2] = 180;
                rgba[idx + 3] = 255;
            }
        }
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .add_text_chunk("EXIF_GPS".to_owned(), "LAT=40.7128,LON=-74.0060".to_owned())
                .map_err(|err| AvatarProcessError::EncodeFailed(err.to_string()))?;
            let mut writer = encoder
                .write_header()
                .map_err(|err| AvatarProcessError::EncodeFailed(err.to_string()))?;
            writer
                .write_image_data(&rgba)
                .map_err(|err| AvatarProcessError::EncodeFailed(err.to_string()))?;
        }
        Ok(out)
    }

    fn build_two_frame_gif() -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = image::codecs::gif::GifEncoder::new(&mut out);
        let frame1 = image::Frame::new(image::RgbaImage::from_pixel(
            16,
            16,
            image::Rgba([220, 40, 40, 255]),
        ));
        let frame2 = image::Frame::new(image::RgbaImage::from_pixel(
            16,
            16,
            image::Rgba([40, 220, 40, 255]),
        ));
        let _ = enc.encode_frames(vec![frame1, frame2]);
        drop(enc);
        out
    }

    #[test]
    fn processes_static_png_strips_exif_and_generates_webp_and_thumb()
    -> Result<(), Box<dyn std::error::Error>> {
        let raw_png = build_test_png_with_exif_chunk(80, 60)?;
        assert!(raw_png.windows(8).any(|w| w == b"EXIF_GPS"));

        let validated = inspect_avatar_bytes(raw_png)?;
        assert_eq!(validated.format, AvatarFormat::Png);
        assert!(!validated.is_animated);
        assert_eq!(validated.frame_count, 1);

        let crop = AvatarCropSpec {
            crop_x: 0.25,
            crop_y: -0.1,
            crop_zoom: 1.5,
            pixel_art_mode: false,
        };
        let processed = process_static_avatar(&validated, &crop)?;
        assert_eq!(
            detect_avatar_magic(&processed.avatar_webp),
            Some(AvatarFormat::Webp)
        );
        assert_eq!(
            detect_avatar_magic(&processed.avatar_static_png),
            Some(AvatarFormat::Png)
        );
        assert_eq!(
            detect_avatar_magic(&processed.avatar_thumb_webp),
            Some(AvatarFormat::Webp)
        );
        assert!(
            !processed
                .avatar_static_png
                .windows(8)
                .any(|w| w == b"EXIF_GPS")
        );
        assert!(!processed.avatar_webp.windows(8).any(|w| w == b"EXIF_GPS"));

        let png_info = inspect_avatar_bytes(processed.avatar_static_png)?;
        assert_eq!(
            (png_info.width, png_info.height),
            (AVATAR_OUTPUT_SIZE, AVATAR_OUTPUT_SIZE)
        );
        let thumb_info = inspect_avatar_bytes(processed.avatar_thumb_webp)?;
        assert_eq!(
            (thumb_info.width, thumb_info.height),
            (AVATAR_THUMB_SIZE, AVATAR_THUMB_SIZE)
        );
        Ok(())
    }

    #[test]
    fn detects_animated_gif_and_extracts_frame_zero_without_imagemagick()
    -> Result<(), Box<dyn std::error::Error>> {
        let gif_bytes = build_two_frame_gif();
        let validated = inspect_avatar_bytes(gif_bytes)?;
        assert_eq!(validated.format, AvatarFormat::Gif);
        assert!(validated.is_animated);
        assert_eq!(validated.frame_count, 2);

        let processed = process_static_avatar(
            &validated,
            &AvatarCropSpec {
                pixel_art_mode: true,
                ..AvatarCropSpec::default()
            },
        )?;
        assert_eq!(
            detect_avatar_magic(&processed.avatar_static_png),
            Some(AvatarFormat::Png)
        );
        assert_eq!(
            detect_avatar_magic(&processed.avatar_thumb_webp),
            Some(AvatarFormat::Webp)
        );
        Ok(())
    }

    #[test]
    fn rejects_svg_symlinks_invalid_magic_and_oversized_inputs()
    -> Result<(), Box<dyn std::error::Error>> {
        assert!(matches!(
            inspect_avatar_bytes(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>".to_vec()),
            Err(AvatarProcessError::UnsupportedFormat)
        ));
        assert!(matches!(
            inspect_avatar_bytes(b"<!DOCTYPE html><html></html>".to_vec()),
            Err(AvatarProcessError::UnsupportedFormat)
        ));
        let oversized = vec![0u8; (MAX_AVATAR_FILE_BYTES as usize) + 1];
        assert!(matches!(
            inspect_avatar_bytes(oversized),
            Err(AvatarProcessError::FileTooLarge(_))
        ));

        let dir = tempdir()?;
        let real_file = dir.path().join("real.png");
        fs::write(&real_file, build_test_png_with_exif_chunk(16, 16)?)?;
        let link_file = dir.path().join("link.png");
        symlink(&real_file, &link_file)?;
        assert!(matches!(
            validate_and_read_avatar_file(&link_file),
            Err(AvatarProcessError::SymlinkRejected(_))
        ));
        Ok(())
    }

    #[test]
    fn writes_atomic_profile_and_syncs_and_clears_managed_dot_face()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let profile_dir = dir.path().join("data/aether/profile");
        let home_dir = dir.path().join("home");
        fs::create_dir_all(&home_dir)?;

        let raw_png = build_test_png_with_exif_chunk(32, 32)?;
        let validated = inspect_avatar_bytes(raw_png)?;
        let processed = process_static_avatar(&validated, &AvatarCropSpec::default())?;

        let paths = write_profile_outputs_atomic(
            &profile_dir,
            &processed.avatar_static_png,
            &processed.avatar_thumb_webp,
            &processed.avatar_webp,
            "webp",
            false,
        )?;
        assert!(paths.avatar_path.exists());
        assert!(paths.avatar_static_path.exists());
        assert!(paths.avatar_thumb_path.exists());
        let dir_mode = fs::metadata(&profile_dir)?.permissions().mode() & 0o777;
        assert_eq!(dir_mode, AVATAR_DIR_MODE);

        let face = sync_dot_face_atomic(&profile_dir, &home_dir, &processed.avatar_static_png)?;
        assert!(face.exists());

        clear_managed_avatar_files(&profile_dir, Some(&home_dir))?;
        assert!(!paths.avatar_path.exists());
        assert!(!face.exists());

        fs::write(&face, b"user-owned-custom-face")?;
        clear_managed_avatar_files(&profile_dir, Some(&home_dir))?;
        assert!(face.exists());
        Ok(())
    }

    #[test]
    fn resolves_imagemagick_preferring_magick_over_convert()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir_a = tempdir()?;
        let dir_b = tempdir()?;
        let convert_path = dir_a.path().join("convert");
        let magick_path = dir_b.path().join("magick");
        fs::write(&convert_path, b"#!/bin/sh\nexit 0\n")?;
        fs::set_permissions(&convert_path, fs::Permissions::from_mode(0o755))?;
        fs::write(&magick_path, b"#!/bin/sh\nexit 0\n")?;
        fs::set_permissions(&magick_path, fs::Permissions::from_mode(0o755))?;

        let found = resolve_imagemagick_binary_in(&[
            dir_a.path().to_path_buf(),
            dir_b.path().to_path_buf(),
        ]);
        assert_eq!(found, Some(("magick", magick_path)));

        let only_convert = resolve_imagemagick_binary_in(&[dir_a.path().to_path_buf()]);
        assert_eq!(only_convert, Some(("convert", convert_path)));
        Ok(())
    }
}
