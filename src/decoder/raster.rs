use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use exif::{In, Reader, Tag};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageReader, RgbaImage};

pub fn decode_raster(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let orientation = read_exif_orientation(path).unwrap_or(1);

    let reader = ImageReader::open(path)
        .map_err(|e| format!("Failed to open file: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Failed to detect format: {e}"))?;

    let mut img = reader
        .decode()
        .map_err(|e| format!("Failed to decode image: {e}"))?;

    img = apply_orientation(img, orientation);

    let (width, height, rgba8) = match img {
        DynamicImage::ImageRgb32F(buf) => {
            let (w, h) = buf.dimensions();
            let pixels = tonemap_rgb32f(buf.as_raw());
            (w, h, pixels)
        }
        DynamicImage::ImageRgba32F(buf) => {
            let (w, h) = buf.dimensions();
            let pixels = tonemap_rgba32f(buf.as_raw());
            (w, h, pixels)
        }
        other => {
            let rgba = other.to_rgba8();
            let (w, h) = rgba.dimensions();
            (w, h, rgba.into_raw())
        }
    };

    Ok((width, height, rgba8))
}

/// Rotates an RGBA8 buffer 90 degrees clockwise (cw = true) or counter-clockwise (cw = false).
pub fn rotate_rgba8(width: u32, height: u32, rgba8: &[u8], cw: bool) -> (u32, u32, Vec<u8>) {
    let w = width as usize;
    let h = height as usize;
    let mut out = vec![0u8; w * h * 4];

    if cw {
        for y in 0..h {
            for x in 0..w {
                let src = (y * w + x) * 4;
                let dst_x = h - 1 - y;
                let dst_y = x;
                let dst = (dst_y * h + dst_x) * 4;
                out[dst..dst + 4].copy_from_slice(&rgba8[src..src + 4]);
            }
        }
    } else {
        for y in 0..h {
            for x in 0..w {
                let src = (y * w + x) * 4;
                let dst_x = y;
                let dst_y = w - 1 - x;
                let dst = (dst_y * h + dst_x) * 4;
                out[dst..dst + 4].copy_from_slice(&rgba8[src..src + 4]);
            }
        }
    }

    (height, width, out)
}

/// Saves an RGBA8 buffer back to disk in its original format when writable.
pub fn save_rotated_image(path: &Path, width: u32, height: u32, rgba8: &[u8]) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    let Some(buf) = RgbaImage::from_raw(width, height, rgba8.to_vec()) else {
        return Err("Invalid image buffer".to_string());
    };

    match ext.as_str() {
        "jpg" | "jpeg" => {
            let rgb = DynamicImage::ImageRgba8(buf).to_rgb8();
            let mut file = File::create(path).map_err(|e| format!("Save failed: {e}"))?;
            let encoder = JpegEncoder::new_with_quality(&mut file, 95);
            rgb.write_with_encoder(encoder)
                .map_err(|e| format!("JPEG encode failed: {e}"))?;
            Ok(())
        }
        "png" | "bmp" | "tga" | "ico" | "webp" | "tif" | "tiff" => {
            buf.save(path).map_err(|e| format!("Save failed: {e}"))?;
            Ok(())
        }
        _ => Err("Read-only format (rotated in view only)".to_string()),
    }
}

fn read_exif_orientation(path: &Path) -> Option<u32> {
    let file = File::open(path).ok()?;
    let mut buf_reader = BufReader::new(file);
    let exif = Reader::new().read_from_container(&mut buf_reader).ok()?;
    let field = exif.get_field(Tag::Orientation, In::PRIMARY)?;
    field.value.get_uint(0)
}

fn apply_orientation(img: DynamicImage, orientation: u32) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

#[inline]
fn aces_tonemap_channel(x: f32) -> u8 {
    let x = x.max(0.0);
    let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    let srgb = mapped.clamp(0.0, 1.0).powf(1.0 / 2.2);
    (srgb * 255.0 + 0.5) as u8
}

fn tonemap_rgb32f(raw: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity((raw.len() / 3) * 4);
    for chunk in raw.chunks_exact(3) {
        out.push(aces_tonemap_channel(chunk[0]));
        out.push(aces_tonemap_channel(chunk[1]));
        out.push(aces_tonemap_channel(chunk[2]));
        out.push(255);
    }
    out
}

fn tonemap_rgba32f(raw: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    for chunk in raw.chunks_exact(4) {
        out.push(aces_tonemap_channel(chunk[0]));
        out.push(aces_tonemap_channel(chunk[1]));
        out.push(aces_tonemap_channel(chunk[2]));
        out.push((chunk[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    }
    out
}
