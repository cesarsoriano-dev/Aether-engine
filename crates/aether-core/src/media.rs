//! Pure synchronous media pipeline: BLAKE3 hashing, decoupled decoders,
//! SIMD resizing (`fast_image_resize`), and WebP thumbnail generation.

use std::io::Cursor;

use fast_image_resize::Resizer;
use fast_image_resize::images::Image as FirImage;
use fast_image_resize::pixels::PixelType;
use image::AnimationDecoder;
use image::ImageDecoder as ImageCrateDecoder;
use image::codecs::gif::GifDecoder;
use image::codecs::webp::{WebPDecoder, WebPEncoder};
use zune_jpeg::JpegDecoder as ZuneJpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::color::{COLOR_SAMPLE_SIDE, RgbColor};
use crate::error::CoreError;

/// Upper bound per image axis to prevent memory exhaustion from malformed headers.
pub const MAX_IMAGE_DIMENSION: u32 = 16_384;

/// Maximum width/height of generated selector thumbnails (`thumbs/<blake3>.webp`).
pub const THUMBNAIL_MAX_SIDE: u32 = 320;

const RGB_CHANNELS: usize = 3;

/// Validated non-zero image or monitor dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dimensions {
    width: u32,
    height: u32,
}

impl Dimensions {
    /// Constructs validated non-zero dimensions within `MAX_IMAGE_DIMENSION`.
    pub fn new(width: u32, height: u32) -> Result<Self, CoreError> {
        let valid_width = (1..=MAX_IMAGE_DIMENSION).contains(&width);
        let valid_height = (1..=MAX_IMAGE_DIMENSION).contains(&height);
        if valid_width && valid_height {
            Ok(Self { width, height })
        } else {
            Err(CoreError::InvalidDimensions { width, height })
        }
    }

    #[must_use]
    pub const fn width(self) -> u32 {
        self.width
    }

    #[must_use]
    pub const fn height(self) -> u32 {
        self.height
    }

    /// Computes aspect-preserving thumbnail dimensions bounded by `max_side`.
    pub fn fit_within(self, max_side: u32) -> Result<Self, CoreError> {
        let longest = self.width.max(self.height);
        if longest <= max_side {
            return Ok(self);
        }

        let scale = f64::from(max_side) / f64::from(longest);
        let target_w = ((f64::from(self.width) * scale).round() as u32).max(1);
        let target_h = ((f64::from(self.height) * scale).round() as u32).max(1);
        Self::new(target_w, target_h)
    }
}

/// Owned tightly packed 8-bit RGB image buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbImage {
    dimensions: Dimensions,
    pixels: Vec<u8>,
}

impl RgbImage {
    /// Creates a validated RGB image ensuring `pixels.len() == width * height * 3`.
    pub fn new(dimensions: Dimensions, pixels: Vec<u8>) -> Result<Self, CoreError> {
        let expected = (dimensions.width() as usize)
            .checked_mul(dimensions.height() as usize)
            .and_then(|count| count.checked_mul(RGB_CHANNELS))
            .ok_or(CoreError::InvalidDimensions {
                width: dimensions.width(),
                height: dimensions.height(),
            })?;

        if pixels.len() != expected {
            return Err(CoreError::InvalidBufferLength {
                expected,
                actual: pixels.len(),
            });
        }

        Ok(Self { dimensions, pixels })
    }

    #[must_use]
    pub const fn dimensions(&self) -> Dimensions {
        self.dimensions
    }

    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

/// Lowercase hexadecimal BLAKE3 content hash value object.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContentHash(String);

impl ContentHash {
    /// Computes the BLAKE3 hash of raw asset bytes.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(blake3::hash(bytes).to_hex().to_string())
    }

    /// Computes the BLAKE3 hash of a file using a fixed streaming buffer (zero full-file heap read).
    pub fn from_file(path: &std::path::Path) -> std::io::Result<Self> {
        let mut file = std::fs::File::open(path)?;
        let mut hasher = blake3::Hasher::new();
        hasher.update_reader(&mut file)?;
        Ok(Self(hasher.finalize().to_hex().to_string()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Output of the synchronous cold-path media pipeline (ready for `spawn_blocking`).
#[derive(Debug, Clone)]
pub struct ProcessedMedia {
    pub hash: ContentHash,
    pub resized_wallpaper: RgbImage,
    pub thumbnail_webp: Vec<u8>,
    pub color_sample_128: RgbImage,
}

/// Polymorphic media decoder interface for decoupled format handling.
pub trait ImageDecoder {
    /// Short human-readable format name for typed error reporting.
    fn format_name(&self) -> &'static str;

    /// Decodes raw bytes (or the first frame for animated formats) into an opaque RGB image.
    fn decode_rgb(&self, bytes: &[u8], alpha_backdrop: RgbColor) -> Result<RgbImage, CoreError>;
}

/// Fast SIMD JPEG decoder backed by `zune-jpeg`.
pub struct JpegImageDecoder;

impl ImageDecoder for JpegImageDecoder {
    fn format_name(&self) -> &'static str {
        "jpeg"
    }

    fn decode_rgb(&self, bytes: &[u8], _alpha_backdrop: RgbColor) -> Result<RgbImage, CoreError> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = ZuneJpegDecoder::new_with_options(bytes, options);
        let pixels = decoder.decode().map_err(|err| CoreError::CorruptImage {
            format: self.format_name(),
            detail: err.to_string(),
        })?;

        let info = decoder.info().ok_or_else(|| CoreError::CorruptImage {
            format: self.format_name(),
            detail: "missing JPEG header info".to_owned(),
        })?;
        let dims = Dimensions::new(u32::from(info.width), u32::from(info.height))?;
        RgbImage::new(dims, pixels)
    }
}

/// PNG decoder with explicit alpha compositing over a base color.
pub struct PngImageDecoder;

impl ImageDecoder for PngImageDecoder {
    fn format_name(&self) -> &'static str {
        "png"
    }

    fn decode_rgb(&self, bytes: &[u8], alpha_backdrop: RgbColor) -> Result<RgbImage, CoreError> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|err| CoreError::CorruptImage {
            format: self.format_name(),
            detail: err.to_string(),
        })?;

        let mut buffer = vec![0u8; reader.output_buffer_size()];
        let info = reader
            .next_frame(&mut buffer)
            .map_err(|err| CoreError::CorruptImage {
                format: self.format_name(),
                detail: err.to_string(),
            })?;

        let dims = Dimensions::new(info.width, info.height)?;
        let raw = &buffer[..info.buffer_size()];
        let rgb = match info.color_type {
            png::ColorType::Rgb => raw.to_vec(),
            png::ColorType::Rgba => composite_rgba_over_backdrop(raw, alpha_backdrop),
            png::ColorType::Grayscale => expand_gray_to_rgb(raw),
            png::ColorType::GrayscaleAlpha => {
                composite_gray_alpha_over_backdrop(raw, alpha_backdrop)
            }
            png::ColorType::Indexed => {
                return Err(CoreError::CorruptImage {
                    format: self.format_name(),
                    detail: "unexpected unexpanded indexed PNG".to_owned(),
                });
            }
        };

        RgbImage::new(dims, rgb)
    }
}

/// WebP decoder extracting the static image or first animated frame into RGB.
pub struct WebpImageDecoder;

impl ImageDecoder for WebpImageDecoder {
    fn format_name(&self) -> &'static str {
        "webp"
    }

    fn decode_rgb(&self, bytes: &[u8], alpha_backdrop: RgbColor) -> Result<RgbImage, CoreError> {
        let decoder =
            WebPDecoder::new(Cursor::new(bytes)).map_err(|err| CoreError::CorruptImage {
                format: self.format_name(),
                detail: err.to_string(),
            })?;

        let (width, height) = decoder.dimensions();
        let dims = Dimensions::new(width, height)?;
        let color_type = decoder.color_type();
        let mut raw = vec![0u8; decoder.total_bytes() as usize];
        decoder
            .read_image(&mut raw)
            .map_err(|err| CoreError::CorruptImage {
                format: self.format_name(),
                detail: err.to_string(),
            })?;

        let rgb = match color_type {
            image::ColorType::Rgb8 => raw,
            image::ColorType::Rgba8 => composite_rgba_over_backdrop(&raw, alpha_backdrop),
            other => {
                return Err(CoreError::CorruptImage {
                    format: self.format_name(),
                    detail: format!("unsupported WebP color type: {other:?}"),
                });
            }
        };

        RgbImage::new(dims, rgb)
    }
}

/// GIF decoder extracting the first frame with alpha compositing over a base color.
pub struct GifFirstFrameDecoder;

impl ImageDecoder for GifFirstFrameDecoder {
    fn format_name(&self) -> &'static str {
        "gif"
    }

    fn decode_rgb(&self, bytes: &[u8], alpha_backdrop: RgbColor) -> Result<RgbImage, CoreError> {
        let decoder =
            GifDecoder::new(Cursor::new(bytes)).map_err(|err| CoreError::CorruptImage {
                format: self.format_name(),
                detail: err.to_string(),
            })?;

        let first_frame = decoder
            .into_frames()
            .next()
            .ok_or_else(|| CoreError::CorruptImage {
                format: self.format_name(),
                detail: "GIF contains zero frames".to_owned(),
            })?
            .map_err(|err| CoreError::CorruptImage {
                format: self.format_name(),
                detail: err.to_string(),
            })?;

        let rgba = first_frame.into_buffer();
        let dims = Dimensions::new(rgba.width(), rgba.height())?;
        let rgb = composite_rgba_over_backdrop(rgba.as_raw(), alpha_backdrop);
        RgbImage::new(dims, rgb)
    }
}

/// Selects the appropriate `ImageDecoder` implementation from file magic bytes.
pub fn select_decoder(bytes: &[u8]) -> Result<Box<dyn ImageDecoder>, CoreError> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok(Box::new(JpegImageDecoder));
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(Box::new(PngImageDecoder));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(Box::new(WebpImageDecoder));
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Ok(Box::new(GifFirstFrameDecoder));
    }
    Err(CoreError::UnsupportedMediaFormat)
}

/// Executes the complete synchronous cold-path media pipeline:
/// BLAKE3 hash -> polymorphic decode -> SIMD monitor resize -> WebP thumbnail -> 128x128 sample.
pub fn process_wallpaper_bytes(
    bytes: &[u8],
    monitor_resolution: Dimensions,
    alpha_backdrop: RgbColor,
) -> Result<ProcessedMedia, CoreError> {
    let hash = ContentHash::from_bytes(bytes);
    let decoder = select_decoder(bytes)?;
    let decoded = decoder.decode_rgb(bytes, alpha_backdrop)?;

    let resized_wallpaper = resize_rgb_simd(&decoded, monitor_resolution)?;
    let thumb_dims = decoded.dimensions().fit_within(THUMBNAIL_MAX_SIDE)?;
    let thumb_rgb = resize_rgb_simd(&decoded, thumb_dims)?;
    let thumbnail_webp = encode_thumbnail_webp(&thumb_rgb)?;
    let sample_dims = Dimensions::new(COLOR_SAMPLE_SIDE, COLOR_SAMPLE_SIDE)?;
    let color_sample_128 = resize_rgb_simd(&decoded, sample_dims)?;

    Ok(ProcessedMedia {
        hash,
        resized_wallpaper,
        thumbnail_webp,
        color_sample_128,
    })
}

/// Resizes an `RgbImage` using SIMD-accelerated `fast_image_resize`.
pub fn resize_rgb_simd(source: &RgbImage, target: Dimensions) -> Result<RgbImage, CoreError> {
    if source.dimensions() == target {
        return Ok(source.clone());
    }

    let src_image = FirImage::from_vec_u8(
        source.dimensions().width(),
        source.dimensions().height(),
        source.pixels().to_vec(),
        PixelType::U8x3,
    )
    .map_err(|err| CoreError::ResizeFailed(err.to_string()))?;

    let mut dst_image = FirImage::new(target.width(), target.height(), PixelType::U8x3);
    let mut resizer = Resizer::new();
    resizer
        .resize(&src_image, &mut dst_image, None)
        .map_err(|err| CoreError::ResizeFailed(err.to_string()))?;

    RgbImage::new(target, dst_image.into_vec())
}

/// Encodes an `RgbImage` into a lossless WebP byte vector (`thumbs/<blake3>.webp`).
pub fn encode_thumbnail_webp(image: &RgbImage) -> Result<Vec<u8>, CoreError> {
    let mut output = Vec::new();
    let encoder = WebPEncoder::new_lossless(&mut output);
    encoder
        .encode(
            image.pixels(),
            image.dimensions().width(),
            image.dimensions().height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    Ok(output)
}

/// Encodes an `RgbImage` into a PNG byte vector (`wallpapers/<blake3>_<WxH>.png`).
pub fn encode_png(image: &RgbImage) -> Result<Vec<u8>, CoreError> {
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(
            &mut output,
            image.dimensions().width(),
            image.dimensions().height(),
        );
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
        writer
            .write_image_data(image.pixels())
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    }
    Ok(output)
}

fn composite_rgba_over_backdrop(rgba: &[u8], backdrop: RgbColor) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((rgba.len() / 4) * RGB_CHANNELS);
    for px in rgba.chunks_exact(4) {
        let alpha = u16::from(px[3]);
        let inv_alpha = 255 - alpha;
        rgb.push(((u16::from(px[0]) * alpha + u16::from(backdrop.red) * inv_alpha) / 255) as u8);
        rgb.push(((u16::from(px[1]) * alpha + u16::from(backdrop.green) * inv_alpha) / 255) as u8);
        rgb.push(((u16::from(px[2]) * alpha + u16::from(backdrop.blue) * inv_alpha) / 255) as u8);
    }
    rgb
}

fn expand_gray_to_rgb(gray: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(gray.len() * RGB_CHANNELS);
    for &luma in gray {
        rgb.extend_from_slice(&[luma, luma, luma]);
    }
    rgb
}

fn composite_gray_alpha_over_backdrop(gray_alpha: &[u8], backdrop: RgbColor) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((gray_alpha.len() / 2) * RGB_CHANNELS);
    for px in gray_alpha.chunks_exact(2) {
        let luma = u16::from(px[0]);
        let alpha = u16::from(px[1]);
        let inv_alpha = 255 - alpha;
        rgb.push(((luma * alpha + u16::from(backdrop.red) * inv_alpha) / 255) as u8);
        rgb.push(((luma * alpha + u16::from(backdrop.green) * inv_alpha) / 255) as u8);
        rgb.push(((luma * alpha + u16::from(backdrop.blue) * inv_alpha) / 255) as u8);
    }
    rgb
}
