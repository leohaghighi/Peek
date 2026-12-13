use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use exif::{In, Reader, Tag};
use image::{DynamicImage, ImageReader};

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

/// ACES filmic tonemap + sRGB gamma for HDR / EXR images.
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
