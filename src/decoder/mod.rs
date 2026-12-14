mod psd_decode;
pub mod raster;
mod svg;
pub mod video;
pub mod wic;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use winit::event_loop::EventLoopProxy;

use crate::app::AppEvent;

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub rgba8: Arc<Vec<u8>>,
    pub generation: u64,
    pub pts_secs: f64,
}

#[derive(Debug, Clone)]
pub struct ThumbnailData {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct DecodeError {
    pub path: PathBuf,
    pub message: String,
    pub generation: u64,
}

pub struct DecoderPool {
    active_generation: Arc<AtomicU64>,
    proxy: EventLoopProxy<AppEvent>,
    thumb_pool: rayon::ThreadPool,
}

impl DecoderPool {
    pub fn new(proxy: EventLoopProxy<AppEvent>) -> Self {
        let thumb_pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .expect("Failed to create thumbnail thread pool");
        Self {
            active_generation: Arc::new(AtomicU64::new(0)),
            proxy,
            thumb_pool,
        }
    }

    pub fn next_generation(&self) -> u64 {
        self.active_generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn current_generation(&self) -> u64 {
        self.active_generation.load(Ordering::Acquire)
    }

    pub fn request_decode(
        &self,
        path: PathBuf,
        generation: u64,
        is_prefetch: bool,
        custom_ffmpeg: Option<String>,
    ) {
        if video::is_video_file(&path) {
            return;
        }

        let active_gen = Arc::clone(&self.active_generation);
        let proxy = self.proxy.clone();

        rayon::spawn(move || {
            if !is_prefetch && active_gen.load(Ordering::Acquire) > generation + 2 {
                return;
            }

            match decode_file(&path, custom_ffmpeg.as_deref()) {
                Ok((width, height, rgba8)) => {
                    let _ = proxy.send_event(AppEvent::ImageDecoded(DecodedImage {
                        path,
                        width,
                        height,
                        rgba8: Arc::new(rgba8),
                        generation,
                        pts_secs: 0.0,
                    }));
                }
                Err(message) => {
                    let _ = proxy.send_event(AppEvent::DecodeFailed(DecodeError {
                        path,
                        message,
                        generation,
                    }));
                }
            }
        });
    }

    pub fn request_thumbnail(&self, path: PathBuf, custom_ffmpeg: Option<String>) {
        let proxy = self.proxy.clone();
        self.thumb_pool.spawn(move || {
            let decoded = if video::is_video_file(&path) {
                video::extract_video_thumbnail(&path, 128, 96, custom_ffmpeg.as_deref())
            } else {
                decode_file(&path, custom_ffmpeg.as_deref())
                    .map(|(w, h, rgba)| downscale_rgba8(w, h, &rgba, 128, 96))
            };

            if let Ok((tw, th, thumb_rgba)) = decoded {
                let _ = proxy.send_event(AppEvent::ThumbnailDecoded(ThumbnailData {
                    path,
                    width: tw,
                    height: th,
                    rgba8: thumb_rgba,
                }));
            }
        });
    }
}

fn decode_file(path: &Path, custom_ffmpeg: Option<&str>) -> Result<(u32, u32, Vec<u8>), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "svg" => svg::decode_svg(path),
        "psd" => psd_decode::decode_psd(path),
        _ => raster::decode_raster(path)
            .or_else(|_| wic::decode_with_wic(path))
            .or_else(|wic_err| {
                video::decode_image_via_ffmpeg(path, custom_ffmpeg).map_err(|_| wic_err)
            }),
    }
}

pub fn downscale_rgba8(
    width: u32,
    height: u32,
    rgba8: &[u8],
    max_w: u32,
    max_h: u32,
) -> (u32, u32, Vec<u8>) {
    if width <= max_w && height <= max_h {
        return (width, height, rgba8.to_vec());
    }
    let scale = (max_w as f32 / width as f32).min(max_h as f32 / height as f32);
    let new_w = ((width as f32 * scale).round() as u32).max(1);
    let new_h = ((height as f32 * scale).round() as u32).max(1);

    let Some(img) = image::RgbaImage::from_raw(width, height, rgba8.to_vec()) else {
        return (width, height, rgba8.to_vec());
    };
    let resized = image::imageops::thumbnail(&img, new_w, new_h);
    (new_w, new_h, resized.into_raw())
}
