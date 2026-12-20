//! Pure-Rust screenshot cropping and vector/pixelate annotation rasterizer (`0 unsafe`).
//!
//! Decodes captured PNG files via `png` + `image::RgbaImage`, crops 1:1 in physical pixels,
//! applies `Pixelate` censorship blocks first, draws anti-aliased `Rectangle`, `Freehand`,
//! and directional `Arrow` overlays, and encodes the final PNG in memory.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use aether_protocol::{AnnotationOp, CropRect, HexColor, ImagePoint};
use image::{Rgba, RgbaImage};

use crate::error::CoreError;

/// Reads PNG header dimensions `(width, height)` without allocating full pixel buffers.
pub fn read_png_dimensions(path: &Path) -> Result<(u32, u32), CoreError> {
    let file = File::open(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let decoder = png::Decoder::new(BufReader::new(file));
    let reader = decoder.read_info().map_err(|err| CoreError::CorruptImage {
        format: "png",
        detail: err.to_string(),
    })?;
    let info = reader.info();
    if info.width == 0 || info.height == 0 {
        return Err(CoreError::InvalidDimensions {
            width: info.width,
            height: info.height,
        });
    }
    Ok((info.width, info.height))
}

/// Crops `source_png_path` to `crop` (physical pixels), applies `Pixelate` first followed by
/// `Rectangle`, `Freehand`, and `Arrow` annotations, and returns PNG bytes in memory.
pub fn render_annotated_crop(
    source_png_path: &Path,
    crop: CropRect,
    ops: &[AnnotationOp],
) -> Result<Vec<u8>, CoreError> {
    let source = decode_png_rgba(source_png_path)?;
    crop.validate_within(source.width(), source.height())?;

    let mut canvas = crop_rgba_region(&source, crop);

    // Phase 1: Apply mosaic censorship (`Pixelate`) before drawing highlights on top.
    for op in ops {
        if let AnnotationOp::Pixelate {
            x,
            y,
            width,
            height,
            block_size,
        } = op
        {
            apply_pixelate(&mut canvas, crop, (*x, *y, *width, *height), *block_size);
        }
    }

    // Phase 2: Draw vector annotations (`Rectangle`, `Freehand`, `Arrow`).
    for op in ops {
        match op {
            AnnotationOp::Pixelate { .. } => {}
            AnnotationOp::Rectangle {
                x,
                y,
                width,
                height,
                color,
                stroke_width,
            } => {
                let rgba = parse_hex_rgba(color);
                draw_rectangle(
                    &mut canvas,
                    crop,
                    (*x, *y, *width, *height),
                    stroke_width.value(),
                    rgba,
                );
            }
            AnnotationOp::Freehand {
                points,
                color,
                stroke_width,
            } => {
                let rgba = parse_hex_rgba(color);
                draw_freehand(&mut canvas, crop, points, stroke_width.value(), rgba);
            }
            AnnotationOp::Arrow {
                start_x,
                start_y,
                end_x,
                end_y,
                color,
                stroke_width,
            } => {
                let rgba = parse_hex_rgba(color);
                draw_arrow(
                    &mut canvas,
                    crop,
                    (*start_x, *start_y),
                    (*end_x, *end_y),
                    stroke_width.value(),
                    rgba,
                );
            }
        }
    }

    encode_png_rgba(&canvas)
}

/// Decodes a PNG file into a tightly packed `RgbaImage`.
pub fn decode_png_rgba(path: &Path) -> Result<RgbaImage, CoreError> {
    let file = File::open(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|err| CoreError::CorruptImage {
        format: "png",
        detail: err.to_string(),
    })?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|err| CoreError::CorruptImage {
            format: "png",
            detail: err.to_string(),
        })?;
    let pixels = &buf[..info.buffer_size()];
    let rgba_bytes = convert_png_frame_to_rgba(pixels, info.color_type)?;
    RgbaImage::from_raw(info.width, info.height, rgba_bytes).ok_or(CoreError::InvalidDimensions {
        width: info.width,
        height: info.height,
    })
}

/// Encodes an `RgbaImage` to PNG bytes in memory.
pub fn encode_png_rgba(img: &RgbaImage) -> Result<Vec<u8>, CoreError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, img.width(), img.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    writer
        .write_image_data(img.as_raw())
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    drop(writer);
    Ok(out)
}

fn convert_png_frame_to_rgba(
    pixels: &[u8],
    color_type: png::ColorType,
) -> Result<Vec<u8>, CoreError> {
    match color_type {
        png::ColorType::Rgba => Ok(pixels.to_vec()),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((pixels.len() / 3) * 4);
            for rgb in pixels.chunks_exact(3) {
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            Ok(out)
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((pixels.len() / 2) * 4);
            for ga in pixels.chunks_exact(2) {
                out.extend_from_slice(&[ga[0], ga[0], ga[0], ga[1]]);
            }
            Ok(out)
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(pixels.len() * 4);
            for &g in pixels {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            Ok(out)
        }
        png::ColorType::Indexed => Err(CoreError::CorruptImage {
            format: "png",
            detail: "unexpected unexpanded indexed PNG frame".to_owned(),
        }),
    }
}

fn crop_rgba_region(source: &RgbaImage, crop: CropRect) -> RgbaImage {
    let mut out = RgbaImage::new(crop.width, crop.height);
    for dy in 0..crop.height {
        for dx in 0..crop.width {
            let pixel = *source.get_pixel(crop.x + dx, crop.y + dy);
            out.put_pixel(dx, dy, pixel);
        }
    }
    out
}

fn apply_pixelate(
    canvas: &mut RgbaImage,
    crop: CropRect,
    rect: (u32, u32, u32, u32),
    block_size: u8,
) {
    let (rx, ry, rw, rh) = rect;
    let x0 = rx.saturating_sub(crop.x).min(canvas.width());
    let y0 = ry.saturating_sub(crop.y).min(canvas.height());
    let x1 = rx
        .saturating_add(rw)
        .saturating_sub(crop.x)
        .min(canvas.width());
    let y1 = ry
        .saturating_add(rh)
        .saturating_sub(crop.y)
        .min(canvas.height());
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    let step = u32::from(block_size.max(4));
    let mut by = y0;
    while by < y1 {
        let cell_h = (y1 - by).min(step);
        let mut bx = x0;
        while bx < x1 {
            let cell_w = (x1 - bx).min(step);
            let avg = average_block_rgba(canvas, bx, by, cell_w, cell_h);
            fill_block_rgba(canvas, bx, by, cell_w, cell_h, avg);
            bx = bx.saturating_add(step);
        }
        by = by.saturating_add(step);
    }
}

fn average_block_rgba(img: &RgbaImage, bx: u32, by: u32, w: u32, h: u32) -> Rgba<u8> {
    let (mut sr, mut sg, mut sb, mut sa, mut count) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for py in by..(by + h) {
        for px in bx..(bx + w) {
            let p = img.get_pixel(px, py).0;
            sr += u64::from(p[0]);
            sg += u64::from(p[1]);
            sb += u64::from(p[2]);
            sa += u64::from(p[3]);
            count += 1;
        }
    }
    let denom = count.max(1);
    Rgba([
        u8::try_from(sr / denom).unwrap_or(0),
        u8::try_from(sg / denom).unwrap_or(0),
        u8::try_from(sb / denom).unwrap_or(0),
        u8::try_from(sa / denom).unwrap_or(255),
    ])
}

fn fill_block_rgba(img: &mut RgbaImage, bx: u32, by: u32, w: u32, h: u32, color: Rgba<u8>) {
    for py in by..(by + h) {
        for px in bx..(bx + w) {
            img.put_pixel(px, py, color);
        }
    }
}

fn draw_rectangle(
    canvas: &mut RgbaImage,
    crop: CropRect,
    rect: (u32, u32, u32, u32),
    stroke: u8,
    color: Rgba<u8>,
) {
    let (rx, ry, rw, rh) = rect;
    if rw == 0 || rh == 0 {
        return;
    }
    let x0 = f64::from(rx) - f64::from(crop.x);
    let y0 = f64::from(ry) - f64::from(crop.y);
    let x1 = x0 + f64::from(rw);
    let y1 = y0 + f64::from(rh);
    let radius = f64::from(stroke) * 0.5;

    draw_thick_segment(canvas, (x0, y0), (x1, y0), radius, color);
    draw_thick_segment(canvas, (x1, y0), (x1, y1), radius, color);
    draw_thick_segment(canvas, (x1, y1), (x0, y1), radius, color);
    draw_thick_segment(canvas, (x0, y1), (x0, y0), radius, color);
}

fn draw_freehand(
    canvas: &mut RgbaImage,
    crop: CropRect,
    points: &[ImagePoint],
    stroke: u8,
    color: Rgba<u8>,
) {
    let radius = f64::from(stroke) * 0.5;
    if let Some(first) = points.first()
        && points.len() == 1
    {
        let p = (
            f64::from(first.x) - f64::from(crop.x),
            f64::from(first.y) - f64::from(crop.y),
        );
        draw_filled_disc(canvas, p.0, p.1, radius, color);
        return;
    }
    for pair in points.windows(2) {
        let p0 = (
            f64::from(pair[0].x) - f64::from(crop.x),
            f64::from(pair[0].y) - f64::from(crop.y),
        );
        let p1 = (
            f64::from(pair[1].x) - f64::from(crop.x),
            f64::from(pair[1].y) - f64::from(crop.y),
        );
        draw_thick_segment(canvas, p0, p1, radius, color);
    }
}

fn draw_arrow(
    canvas: &mut RgbaImage,
    crop: CropRect,
    start: (u32, u32),
    end: (u32, u32),
    stroke: u8,
    color: Rgba<u8>,
) {
    let sx = f64::from(start.0) - f64::from(crop.x);
    let sy = f64::from(start.1) - f64::from(crop.y);
    let ex = f64::from(end.0) - f64::from(crop.x);
    let ey = f64::from(end.1) - f64::from(crop.y);
    let dx = ex - sx;
    let dy = ey - sy;
    let len = dx.hypot(dy);
    if len < 1.0 {
        return;
    }

    let ux = dx / len;
    let uy = dy / len;
    let head_len = (f64::from(stroke) * 4.2).max(14.0).min(len * 0.65);
    let head_half_w = head_len * 0.52;

    let base_x = ex - ux * head_len;
    let base_y = ey - uy * head_len;
    let shaft_end_x = ex - ux * (head_len * 0.72);
    let shaft_end_y = ey - uy * (head_len * 0.72);

    draw_thick_segment(
        canvas,
        (sx, sy),
        (shaft_end_x, shaft_end_y),
        f64::from(stroke) * 0.5,
        color,
    );

    // Perpendicular unit vector (-uy, ux) for triangular arrowhead wings.
    let wing1 = (base_x - uy * head_half_w, base_y + ux * head_half_w);
    let wing2 = (base_x + uy * head_half_w, base_y - ux * head_half_w);
    fill_triangle(canvas, (ex, ey), wing1, wing2, color);
}

fn draw_thick_segment(
    canvas: &mut RgbaImage,
    p0: (f64, f64),
    p1: (f64, f64),
    radius: f64,
    color: Rgba<u8>,
) {
    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let dist = dx.hypot(dy);
    let steps = (dist * 2.0).ceil().max(1.0);
    let max_steps = u32::try_from(format!("{steps:.0}").parse::<u64>().unwrap_or(1)).unwrap_or(1);
    for i in 0..=max_steps {
        let t = f64::from(i) / f64::from(max_steps);
        let cx = p0.0 + dx * t;
        let cy = p0.1 + dy * t;
        draw_filled_disc(canvas, cx, cy, radius, color);
    }
}

fn draw_filled_disc(canvas: &mut RgbaImage, cx: f64, cy: f64, radius: f64, color: Rgba<u8>) {
    let w = canvas.width();
    let h = canvas.height();
    let pad = radius + 1.0;
    let min_x = clamp_coord_to_u32((cx - pad).floor(), w);
    let max_x = clamp_coord_to_u32((cx + pad).ceil(), w);
    let min_y = clamp_coord_to_u32((cy - pad).floor(), h);
    let max_y = clamp_coord_to_u32((cy + pad).ceil(), h);

    for py in min_y..max_y {
        for px in min_x..max_x {
            let d = (f64::from(px) - cx).hypot(f64::from(py) - cy);
            if d <= radius + 0.5 {
                let coverage =
                    ((radius + 0.5 - d).clamp(0.0, 1.0)) * (f64::from(color.0[3]) / 255.0);
                blend_pixel(canvas, px, py, color, coverage);
            }
        }
    }
}

fn fill_triangle(
    canvas: &mut RgbaImage,
    a: (f64, f64),
    b: (f64, f64),
    c: (f64, f64),
    color: Rgba<u8>,
) {
    let w = canvas.width();
    let h = canvas.height();
    let min_x = clamp_coord_to_u32(a.0.min(b.0).min(c.0).floor(), w);
    let max_x = clamp_coord_to_u32(a.0.max(b.0).max(c.0).ceil() + 1.0, w);
    let min_y = clamp_coord_to_u32(a.1.min(b.1).min(c.1).floor(), h);
    let max_y = clamp_coord_to_u32(a.1.max(b.1).max(c.1).ceil() + 1.0, h);

    let area = edge_cross(a, b, c);
    if area.abs() < 1e-6 {
        return;
    }

    for py in min_y..max_y {
        for px in min_x..max_x {
            let pt = (f64::from(px) + 0.5, f64::from(py) + 0.5);
            let w0 = edge_cross(b, c, pt);
            let w1 = edge_cross(c, a, pt);
            let w2 = edge_cross(a, b, pt);
            let inside = if area > 0.0 {
                w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
            } else {
                w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
            };
            if inside {
                blend_pixel(canvas, px, py, color, f64::from(color.0[3]) / 255.0);
            }
        }
    }
}

fn edge_cross(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn blend_pixel(canvas: &mut RgbaImage, x: u32, y: u32, src: Rgba<u8>, alpha: f64) {
    if alpha <= 0.0 {
        return;
    }
    let dst = canvas.get_pixel(x, y).0;
    let inv = 1.0 - alpha;
    let r = (f64::from(src.0[0]) * alpha + f64::from(dst[0]) * inv).round();
    let g = (f64::from(src.0[1]) * alpha + f64::from(dst[1]) * inv).round();
    let b = (f64::from(src.0[2]) * alpha + f64::from(dst[2]) * inv).round();
    canvas.put_pixel(
        x,
        y,
        Rgba([
            clamp_f64_to_u8(r),
            clamp_f64_to_u8(g),
            clamp_f64_to_u8(b),
            255,
        ]),
    );
}

fn clamp_coord_to_u32(val: f64, max: u32) -> u32 {
    if val <= 0.0 {
        return 0;
    }
    if val >= f64::from(max) {
        return max;
    }
    format!("{val:.0}").parse::<u32>().unwrap_or(0).min(max)
}

fn clamp_f64_to_u8(val: f64) -> u8 {
    let clamped = val.clamp(0.0, 255.0);
    format!("{clamped:.0}").parse::<u8>().unwrap_or(0)
}

fn parse_hex_rgba(hex: &HexColor) -> Rgba<u8> {
    let bytes = hex.as_str().trim_start_matches('#').as_bytes();
    if bytes.len() < 6 {
        return Rgba([52, 211, 153, 255]);
    }
    let r = parse_hex_byte(bytes[0], bytes[1]);
    let g = parse_hex_byte(bytes[2], bytes[3]);
    let b = parse_hex_byte(bytes[4], bytes[5]);
    let a = if bytes.len() >= 8 {
        parse_hex_byte(bytes[6], bytes[7])
    } else {
        255
    };
    Rgba([r, g, b, a])
}

const fn parse_hex_byte(hi: u8, lo: u8) -> u8 {
    (hex_val(hi) << 4) | hex_val(lo)
}

const fn hex_val(ch: u8) -> u8 {
    match ch {
        b'0'..=b'9' => ch - b'0',
        b'a'..=b'f' => ch - b'a' + 10,
        b'A'..=b'F' => ch - b'A' + 10,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use aether_protocol::AnnotationStrokeWidth;
    use tempfile::tempdir;

    use super::*;

    fn write_sample_png(path: &Path, img: &RgbaImage) -> Result<(), Box<dyn std::error::Error>> {
        let bytes = encode_png_rgba(img)?;
        fs::write(path, bytes)?;
        Ok(())
    }

    #[test]
    fn pixelate_produces_uniform_mosaic_block() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let src_path = dir.path().join("src.png");
        let mut img = RgbaImage::new(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                let v = if (x + y) % 2 == 0 { 200 } else { 40 };
                img.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        write_sample_png(&src_path, &img)?;

        let crop = CropRect::new(0, 0, 32, 32)?;
        let op = AnnotationOp::Pixelate {
            x: 0,
            y: 0,
            width: 16,
            height: 16,
            block_size: 16,
        };
        let out_bytes = render_annotated_crop(&src_path, crop, &[op])?;
        let out_path = dir.path().join("out.png");
        fs::write(&out_path, out_bytes)?;
        let decoded = decode_png_rgba(&out_path)?;
        assert_eq!(decoded.get_pixel(0, 0), decoded.get_pixel(15, 15));
        Ok(())
    }

    #[test]
    fn rectangle_paints_requested_color_on_border() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let src_path = dir.path().join("src.png");
        let img = RgbaImage::from_pixel(64, 64, Rgba([10, 10, 10, 255]));
        write_sample_png(&src_path, &img)?;

        let crop = CropRect::new(0, 0, 64, 64)?;
        let op = AnnotationOp::Rectangle {
            x: 10,
            y: 10,
            width: 40,
            height: 40,
            color: HexColor::new("#f87171")?,
            stroke_width: AnnotationStrokeWidth::new(4)?,
        };
        let out_bytes = render_annotated_crop(&src_path, crop, &[op])?;
        let out_path = dir.path().join("out.png");
        fs::write(&out_path, out_bytes)?;
        let decoded = decode_png_rgba(&out_path)?;
        assert_eq!(decoded.get_pixel(20, 10), &Rgba([0xf8, 0x71, 0x71, 255]));
        Ok(())
    }

    #[test]
    fn arrow_paints_requested_color_at_arrowhead() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let src_path = dir.path().join("src.png");
        let img = RgbaImage::from_pixel(80, 80, Rgba([10, 10, 10, 255]));
        write_sample_png(&src_path, &img)?;

        let crop = CropRect::new(0, 0, 80, 80)?;
        let op = AnnotationOp::Arrow {
            start_x: 10,
            start_y: 40,
            end_x: 60,
            end_y: 40,
            color: HexColor::new("#34d399")?,
            stroke_width: AnnotationStrokeWidth::new(4)?,
        };
        let out_bytes = render_annotated_crop(&src_path, crop, &[op])?;
        let out_path = dir.path().join("out.png");
        fs::write(&out_path, out_bytes)?;
        let decoded = decode_png_rgba(&out_path)?;
        assert_eq!(decoded.get_pixel(52, 40), &Rgba([0x34, 0xd3, 0x99, 255]));
        Ok(())
    }
}
