use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::cache::{CacheEntry, ThreeSlotCache};
use crate::config::AppConfig;
use crate::decoder::raster::{rotate_rgba8, save_rotated_image};
use crate::decoder::video::{delete_internal_ffmpeg, extract_video_frame_at_size, is_video_file, verify_ffmpeg, VideoSession};
use crate::decoder::{DecodeError, DecodedImage, DecoderPool, ThumbnailData};
use crate::directory::{scan_directory, DirectoryListing};
use crate::platform::{apply_win11_style, locate_in_explorer, open_with_dialog};
use crate::renderer::{HudAction, HudInfo, Renderer};
use crate::updater::{check_github_updates_async, download_ffmpeg_async};
use crate::viewport::{Viewport, ZoomMode};

const TOAST_DURATION_SECS: u64 = 2;

#[derive(Debug)]
pub enum AppEvent {
    ImageDecoded(DecodedImage),
    VideoFrame(DecodedImage),
    ThumbnailDecoded(ThumbnailData),
    DecodeFailed(DecodeError),
    DirectoryScanned(DirectoryListing),
    Toast(String),
    SettingsStatus(String),
    ApplyUpdateAndRestart,
}

pub struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    proxy: EventLoopProxy<AppEvent>,
    decoder: DecoderPool,
    cache: ThreeSlotCache,
    viewport: Viewport,
    config: AppConfig,

    video_session: Option<VideoSession>,
    video_initialized_size: bool,
    video_pts: f64,
    scrub_was_paused: Option<bool>,
    last_scrub_spawn: Instant,

    initial_path: Option<PathBuf>,
    files: Vec<PathBuf>,
    current_index: usize,
    active_generation: u64,
    error_message: Option<String>,
    toast: Option<(String, Instant)>,

    thumbnails: HashMap<PathBuf, egui::TextureHandle>,
    thumb_requested: HashSet<PathBuf>,
    pending_ui_scale: f32,
    last_images_only: bool,
    settings_open: bool,
    settings_status: Option<String>,
    save_tx: Sender<(PathBuf, u32, u32, Arc<Vec<u8>>)>,

    cursor_pos: [f32; 2],
    modifiers: ModifiersState,
    dragging: bool,
    last_drag_pos: [f32; 2],
    last_click_time: Instant,
    last_activity: Instant,
    context_menu_pos: Option<[f32; 2]>,
}

impl App {
    pub fn new(initial_path: Option<PathBuf>, proxy: EventLoopProxy<AppEvent>) -> Self {
        let decoder = DecoderPool::new(proxy.clone());
        let config = AppConfig::load();
        let pending_ui_scale = config.ui_scale;
        let last_images_only = config.images_only;
        let (save_tx, save_rx) = mpsc::channel::<(PathBuf, u32, u32, Arc<Vec<u8>>)>();
        let save_proxy = proxy.clone();
        std::thread::spawn(move || {
            while let Ok((path, w, h, pixels)) = save_rx.recv() {
                let msg = match save_rotated_image(&path, w, h, &pixels) {
                    Ok(()) => "Rotated & saved".to_string(),
                    Err(e) => e,
                };
                let _ = save_proxy.send_event(AppEvent::Toast(msg));
            }
        });

        Self {
            window: None,
            renderer: None,
            proxy,
            decoder,
            cache: ThreeSlotCache::new(),
            viewport: Viewport::new(),
            config,
            video_session: None,
            video_initialized_size: false,
            video_pts: 0.0,
            scrub_was_paused: None,
            last_scrub_spawn: Instant::now() - Duration::from_secs(1),
            initial_path,
            files: Vec::new(),
            current_index: 0,
            active_generation: 0,
            error_message: None,
            toast: None,
            thumbnails: HashMap::new(),
            thumb_requested: HashSet::new(),
            pending_ui_scale,
            last_images_only,
            settings_open: false,
            settings_status: None,
            save_tx,
            cursor_pos: [0.0, 0.0],
            modifiers: ModifiersState::empty(),
            dragging: false,
            last_drag_pos: [0.0, 0.0],
            last_click_time: Instant::now() - Duration::from_secs(5),
            last_activity: Instant::now(),
            context_menu_pos: None,
        }
    }

    fn stop_video(&mut self) {
        if let Some(mut session) = self.video_session.take() {
            session.stop();
        }
        self.video_initialized_size = false;
        self.video_pts = 0.0;
        self.scrub_was_paused = None;
    }

    fn start_current_media(
        &mut self,
        path: PathBuf,
        generation: u64,
        start_secs: f64,
        start_paused: bool,
    ) {
        self.stop_video();
        let custom_ff = self.config.custom_ffmpeg_path.clone();
        if is_video_file(&path) {
            match VideoSession::start(
                path,
                start_secs,
                start_paused,
                self.config.video_volume,
                self.config.video_muted,
                generation,
                custom_ff.as_deref(),
                self.proxy.clone(),
            ) {
                Ok(session) => {
                    self.video_session = Some(session);
                }
                Err(msg) => {
                    self.error_message = Some(msg);
                }
            }
        } else {
            self.decoder
                .request_decode(path, generation, false, custom_ff);
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        self.stop_video();
        self.cache.clear();
        self.thumbnails.clear();
        self.thumb_requested.clear();
        self.files = vec![path.clone()];
        self.current_index = 0;
        self.error_message = None;
        self.context_menu_pos = None;

        let generation = self.decoder.next_generation();
        self.active_generation = generation;
        self.update_viewport_inset();
        self.start_current_media(path.clone(), generation, 0.0, false);

        if let Some(window) = &self.window {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Peek");
            window.set_title(&format!("{name} — Peek"));
            window.request_redraw();
        }

        let proxy = self.proxy.clone();
        let images_only = self.config.images_only;
        rayon::spawn(move || {
            if let Some(listing) = scan_directory(&path, images_only) {
                let _ = proxy.send_event(AppEvent::DirectoryScanned(listing));
            }
        });
    }

    fn rescan_directory(&mut self) {
        let Some(curr) = self.current_path().map(Path::to_path_buf) else {
            return;
        };
        let proxy = self.proxy.clone();
        let images_only = self.config.images_only;
        rayon::spawn(move || {
            if let Some(listing) = scan_directory(&curr, images_only) {
                let _ = proxy.send_event(AppEvent::DirectoryScanned(listing));
            }
        });
    }

    fn current_path(&self) -> Option<&Path> {
        self.files.get(self.current_index).map(PathBuf::as_path)
    }

    fn prev_path(&self) -> Option<&Path> {
        if self.files.len() <= 1 {
            return None;
        }
        let idx = if self.current_index == 0 {
            self.files.len() - 1
        } else {
            self.current_index - 1
        };
        self.files.get(idx).map(PathBuf::as_path)
    }

    fn next_path(&self) -> Option<&Path> {
        if self.files.len() <= 1 {
            return None;
        }
        let idx = (self.current_index + 1) % self.files.len();
        self.files.get(idx).map(PathBuf::as_path)
    }

    fn jump_to(&mut self, target_index: usize) {
        if target_index >= self.files.len() || target_index == self.current_index {
            return;
        }
        self.stop_video();
        self.error_message = None;
        self.context_menu_pos = None;
        self.current_index = target_index;
        self.cache.clear();

        let generation = self.decoder.next_generation();
        self.active_generation = generation;
        self.update_viewport_inset();
        if let Some(curr) = self.current_path().map(Path::to_path_buf) {
            self.start_current_media(curr.clone(), generation, 0.0, false);
            if let Some(window) = &self.window {
                let name = curr.file_name().and_then(|n| n.to_str()).unwrap_or("Peek");
                window.set_title(&format!("{name} — Peek"));
                window.request_redraw();
            }
        }
        self.prefetch_neighbors(generation);
        if self.config.carousel_open {
            self.request_carousel_thumbnails();
        }
    }

    fn step(&mut self, forward: bool) {
        if self.files.len() <= 1 {
            return;
        }
        self.stop_video();
        self.error_message = None;
        self.context_menu_pos = None;
        let generation = self.decoder.next_generation();
        self.active_generation = generation;

        if forward {
            self.current_index = (self.current_index + 1) % self.files.len();
            self.cache.step_forward();
        } else {
            self.current_index = if self.current_index == 0 {
                self.files.len() - 1
            } else {
                self.current_index - 1
            };
            self.cache.step_backward();
        }

        self.update_viewport_inset();
        if let Some(curr) = self.current_path().map(Path::to_path_buf) {
            if is_video_file(&curr) {
                self.cache.current = None;
                self.start_current_media(curr, generation, 0.0, false);
            } else if let Some(entry) = &self.cache.current {
                self.viewport
                    .set_image_size(entry.gpu_image.width, entry.gpu_image.height);
            } else {
                self.start_current_media(curr, generation, 0.0, false);
            }
        }

        self.prefetch_neighbors(generation);
        if self.config.carousel_open {
            self.request_carousel_thumbnails();
        }

        if let Some(window) = &self.window {
            let name = self
                .current_path()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("Peek");
            window.set_title(&format!("{name} — Peek"));
            window.request_redraw();
        }
    }

    fn prefetch_neighbors(&self, generation: u64) {
        let custom_ff = self.config.custom_ffmpeg_path.clone();
        if let Some(next) = self.next_path() {
            if !self.cache.contains(next) && !is_video_file(next) {
                self.decoder
                    .request_decode(next.to_path_buf(), generation, true, custom_ff.clone());
            }
        }
        if let Some(prev) = self.prev_path() {
            if !self.cache.contains(prev) && !is_video_file(prev) {
                self.decoder
                    .request_decode(prev.to_path_buf(), generation, true, custom_ff);
            }
        }
    }

    fn update_viewport_inset(&mut self) {
        let inset_px = if self.config.fit_above_ui {
            let scale = self
                .window
                .as_ref()
                .map(|w| w.scale_factor() as f32 * self.config.ui_scale)
                .unwrap_or(self.config.ui_scale);
            let is_video = self.current_path().is_some_and(is_video_file);
            let logical_h = if self.config.carousel_open {
                if is_video { 184.0 } else { 158.0 }
            } else if is_video {
                114.0
            } else {
                88.0
            };
            logical_h * scale
        } else {
            0.0
        };
        self.viewport.set_bottom_inset(inset_px);
    }

    fn request_carousel_thumbnails(&mut self) {
        if self.files.is_empty() {
            return;
        }
        let start = self.current_index.saturating_sub(6);
        let end = (self.current_index + 6).min(self.files.len() - 1);
        self.request_thumbnail_range(start, end);
    }

    fn request_thumbnail_range(&mut self, start: usize, end: usize) {
        if self.files.is_empty() {
            return;
        }
        let start = start.min(self.files.len() - 1);
        let end = end.min(self.files.len() - 1);
        if start > end {
            return;
        }
        let custom_ff = self.config.custom_ffmpeg_path.clone();
        for path in &self.files[start..=end] {
            if self.thumbnails.contains_key(path) || !self.thumb_requested.insert(path.clone()) {
                continue;
            }
            if let Some(entry) = self.cache.current.as_ref().filter(|e| &e.path == path) {
                let (tw, th, rgba) = crate::decoder::downscale_rgba8(
                    entry.gpu_image.width,
                    entry.gpu_image.height,
                    &entry.rgba8,
                    128,
                    96,
                );
                if let Some(renderer) = &self.renderer {
                    let color_img = egui::ColorImage::from_rgba_unmultiplied(
                        [tw as usize, th as usize],
                        &rgba,
                    );
                    let handle = renderer.egui_ctx.load_texture(
                        path.to_string_lossy(),
                        color_img,
                        egui::TextureOptions::LINEAR,
                    );
                    self.thumbnails.insert(path.clone(), handle);
                    continue;
                }
            }
            self.decoder
                .request_thumbnail(path.clone(), custom_ff.clone());
        }
    }

    fn rotate_current(&mut self, cw: bool) {
        if self.current_path().is_some_and(is_video_file) {
            return;
        }
        let Some(entry) = self.cache.current.take() else {
            return;
        };
        let Some(renderer) = &self.renderer else {
            self.cache.current = Some(entry);
            return;
        };

        let (new_w, new_h, new_rgba) = rotate_rgba8(
            entry.gpu_image.width,
            entry.gpu_image.height,
            &entry.rgba8,
            cw,
        );
        let new_rgba = Arc::new(new_rgba);
        let new_gpu = renderer.upload_rgba8(new_w, new_h, &new_rgba);
        self.viewport.set_image_size(new_w, new_h);

        self.thumbnails.remove(&entry.path);
        self.thumb_requested.remove(&entry.path);

        let save_path = entry.path.clone();
        let save_pixels = Arc::clone(&new_rgba);

        self.cache.current = Some(CacheEntry {
            path: entry.path,
            rgba8: new_rgba,
            gpu_image: new_gpu,
        });

        let _ = self.save_tx.send((save_path, new_w, new_h, save_pixels));

        if self.config.carousel_open {
            self.request_carousel_thumbnails();
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn copy_current_to_clipboard(&mut self) {
        let Some(entry) = &self.cache.current else {
            return;
        };
        let w = entry.gpu_image.width as usize;
        let h = entry.gpu_image.height as usize;
        let rgba = Arc::clone(&entry.rgba8);
        let proxy = self.proxy.clone();

        rayon::spawn(move || {
            let result = arboard::Clipboard::new().and_then(|mut cb| {
                cb.set_image(arboard::ImageData {
                    width: w,
                    height: h,
                    bytes: Cow::Borrowed(&rgba),
                })
            });
            let msg = match result {
                Ok(()) => "Copied to clipboard".to_string(),
                Err(e) => format!("Clipboard error: {e}"),
            };
            let _ = proxy.send_event(AppEvent::Toast(msg));
        });
    }

    fn delete_current_to_recycle_bin(&mut self) {
        let Some(path) = self.current_path().map(Path::to_path_buf) else {
            return;
        };
        self.context_menu_pos = None;
        self.stop_video();

        if let Err(e) = trash::delete(&path) {
            self.show_toast(format!("Delete failed: {e}"));
            return;
        }

        self.files.remove(self.current_index);
        self.thumbnails.remove(&path);
        self.thumb_requested.remove(&path);
        self.cache.current = None;

        if self.files.is_empty() {
            self.cache.clear();
            self.current_index = 0;
            if let Some(window) = &self.window {
                window.set_title("Peek");
                window.request_redraw();
            }
            self.show_toast("Moved to Recycle Bin");
            return;
        }

        if self.current_index >= self.files.len() {
            self.current_index = self.files.len() - 1;
        }

        let generation = self.decoder.next_generation();
        self.active_generation = generation;

        if let Some(curr) = self.current_path().map(Path::to_path_buf) {
            if !is_video_file(&curr) {
                if self.cache.next.as_ref().is_some_and(|e| e.path == curr) {
                    self.cache.current = self.cache.next.take();
                } else if self.cache.prev.as_ref().is_some_and(|e| e.path == curr) {
                    self.cache.current = self.cache.prev.take();
                }
            }

            if let Some(entry) = &self.cache.current {
                self.viewport
                    .set_image_size(entry.gpu_image.width, entry.gpu_image.height);
            } else {
                self.start_current_media(curr.clone(), generation, 0.0, false);
            }

            if let Some(window) = &self.window {
                let name = curr.file_name().and_then(|n| n.to_str()).unwrap_or("Peek");
                window.set_title(&format!("{name} — Peek"));
            }
        }

        self.prefetch_neighbors(generation);
        if self.config.carousel_open {
            self.request_carousel_thumbnails();
        }
        self.show_toast("Moved to Recycle Bin");
    }

    fn toggle_carousel(&mut self) {
        self.config.carousel_open = !self.config.carousel_open;
        self.config.save();
        self.update_viewport_inset();
        if self.config.carousel_open {
            self.request_carousel_thumbnails();
        }
    }

    fn toggle_video_pause(&mut self) {
        if let Some(session) = &self.video_session {
            let paused = session.toggle_pause();
            self.show_toast(if paused { "Paused" } else { "Playing" });
        }
    }

    fn scrub_video(&mut self, secs: f64) {
        if self.scrub_was_paused.is_none() {
            let was_paused = self
                .video_session
                .as_ref()
                .is_some_and(VideoSession::is_paused);
            self.scrub_was_paused = Some(was_paused);
            if let Some(session) = &self.video_session {
                session.set_paused(true);
            }
        }
        self.video_pts = secs;

        if self.last_scrub_spawn.elapsed() < Duration::from_millis(65) {
            return;
        }
        self.last_scrub_spawn = Instant::now();

        let Some(curr) = self.current_path().map(Path::to_path_buf) else {
            return;
        };
        if !is_video_file(&curr) {
            return;
        }
        let (w, h) = self
            .cache
            .current
            .as_ref()
            .map(|e| (e.gpu_image.width, e.gpu_image.height))
            .unwrap_or((1280, 720));
        let generation = self.active_generation;
        let custom_ff = self.config.custom_ffmpeg_path.clone();
        let proxy = self.proxy.clone();

        rayon::spawn(move || {
            if let Ok((fw, fh, rgba)) =
                extract_video_frame_at_size(&curr, secs, w, h, custom_ff.as_deref())
            {
                let _ = proxy.send_event(AppEvent::VideoFrame(DecodedImage {
                    path: curr,
                    width: fw,
                    height: fh,
                    rgba8: std::sync::Arc::new(rgba),
                    generation,
                    pts_secs: secs,
                }));
            }
        });
    }

    fn seek_video(&mut self, secs: f64) {
        let was_paused = self.scrub_was_paused.take().unwrap_or_else(|| {
            self.video_session
                .as_ref()
                .is_some_and(VideoSession::is_paused)
        });
        if let Some(curr) = self.current_path().map(Path::to_path_buf) {
            if is_video_file(&curr) {
                let generation = self.decoder.next_generation();
                self.active_generation = generation;
                self.start_current_media(curr, generation, secs, was_paused);
                self.video_pts = secs;
                self.video_initialized_size = true;
            }
        }
    }

    fn step_video_frame(&mut self, forward: bool) {
        let Some((fps, dur)) = self.video_session.as_ref().map(|s| (s.fps, s.duration_secs)) else {
            return;
        };
        if let Some(session) = &self.video_session {
            session.set_paused(true);
        }
        self.scrub_was_paused = Some(true);
        let step = 1.0 / fps.max(1.0);
        let target = if forward {
            (self.video_pts + step).min(dur.max(0.0))
        } else {
            (self.video_pts - step).max(0.0)
        };
        self.seek_video(target);
    }

    fn toggle_video_mute(&mut self) {
        self.config.video_muted = !self.config.video_muted;
        if let Some(session) = &self.video_session {
            session.set_volume(self.config.video_volume, self.config.video_muted);
        }
        self.config.save();
    }

    fn set_video_volume(&mut self, vol: f32) {
        self.config.video_volume = vol.clamp(0.0, 1.0);
        if self.config.video_volume > 0.001 {
            self.config.video_muted = false;
        }
        if let Some(session) = &self.video_session {
            session.set_volume(self.config.video_volume, self.config.video_muted);
        }
        self.config.save();
    }

    fn browse_custom_ffmpeg(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("FFmpeg Executable", &["exe"])
            .set_title("Select ffmpeg.exe")
            .pick_file();

        if let Some(path) = picked {
            if verify_ffmpeg(&path) {
                self.config.custom_ffmpeg_path = Some(path.to_string_lossy().to_string());
                self.config.save();
                delete_internal_ffmpeg();
                self.settings_status =
                    Some("Custom FFmpeg verified & internal FFmpeg removed.".to_string());
            } else {
                self.settings_status = Some("Selected file is not a valid FFmpeg binary.".to_string());
            }
        }
    }

    fn handle_hud_actions(&mut self, actions: Vec<HudAction>) {
        if actions.is_empty() {
            return;
        }
        for action in actions {
            match action {
                HudAction::Prev => self.step(false),
                HudAction::Next => self.step(true),
                HudAction::SelectIndex(idx) => self.jump_to(idx),
                HudAction::RequestThumbnailRange(start, end) => {
                    self.request_thumbnail_range(start, end);
                }
                HudAction::ToggleCarousel => self.toggle_carousel(),
                HudAction::ToggleVideoPause => {
                    self.context_menu_pos = None;
                    self.toggle_video_pause();
                }
                HudAction::ScrubVideo(secs) => self.scrub_video(secs),
                HudAction::SeekVideo(secs) => self.seek_video(secs),
                HudAction::ToggleMute => self.toggle_video_mute(),
                HudAction::VolumeChanged(vol) => self.set_video_volume(vol),
                HudAction::RotateLeft => {
                    self.context_menu_pos = None;
                    self.rotate_current(false);
                }
                HudAction::RotateRight => {
                    self.context_menu_pos = None;
                    self.rotate_current(true);
                }
                HudAction::ToggleFit => {
                    self.context_menu_pos = None;
                    self.viewport.toggle_fit_or_actual();
                }
                HudAction::Copy => {
                    self.context_menu_pos = None;
                    self.copy_current_to_clipboard();
                }
                HudAction::Delete => self.delete_current_to_recycle_bin(),
                HudAction::OpenWith => {
                    self.context_menu_pos = None;
                    if let Some(path) = self.current_path() {
                        open_with_dialog(path);
                    }
                }
                HudAction::LocateInExplorer => {
                    self.context_menu_pos = None;
                    if let Some(path) = self.current_path() {
                        locate_in_explorer(path);
                    }
                }
                HudAction::OpenSettings => {
                    self.context_menu_pos = None;
                    self.pending_ui_scale = self.config.ui_scale;
                    self.settings_open = true;
                }
                HudAction::CloseSettings => {
                    self.settings_open = false;
                }
                HudAction::ConfigChanged => {
                    self.config.save();
                    self.update_viewport_inset();
                    if self.config.images_only != self.last_images_only {
                        self.last_images_only = self.config.images_only;
                        self.rescan_directory();
                    }
                }
                HudAction::BrowseFfmpeg => self.browse_custom_ffmpeg(),
                HudAction::ClearCustomFfmpeg => {
                    self.config.custom_ffmpeg_path = None;
                    self.config.save();
                    self.settings_status = Some("Reset to built-in/AppData FFmpeg.".to_string());
                }
                HudAction::DownloadFfmpeg => {
                    download_ffmpeg_async(self.proxy.clone());
                }
                HudAction::CheckUpdates => {
                    check_github_updates_async(self.proxy.clone(), false);
                }
            }
        }
        if let Some(renderer) = &self.renderer {
            renderer.egui_ctx.request_repaint();
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn touch_hud(&mut self) {
        self.last_activity = Instant::now();
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = WindowAttributes::default()
            .with_title("Peek")
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 800.0));

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("Failed to create window"),
        );
        apply_win11_style(&window);

        let renderer = Renderer::new(Arc::clone(&window), self.config.ui_scale);
        let size = window.inner_size();
        self.viewport.set_viewport_size(size.width, size.height);

        self.window = Some(window);
        self.update_viewport_inset();
        self.renderer = Some(renderer);

        if let Some(path) = self.initial_path.take() {
            self.open_path(path);
        }
        if self.config.auto_check_updates {
            check_github_updates_async(self.proxy.clone(), true);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let delay = Duration::from_secs_f32(self.config.hud_hide_delay_secs);
        let elapsed = self.last_activity.elapsed();

        if elapsed < delay && !self.config.carousel_open && !self.settings_open {
            let wake_at = Instant::now() + (delay - elapsed) + Duration::from_millis(50);
            event_loop.set_control_flow(ControlFlow::WaitUntil(wake_at));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
            if elapsed >= delay && elapsed < delay + Duration::from_millis(200) {
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::ImageDecoded(decoded) => {
                let curr = self.current_path().map(Path::to_path_buf);
                let prev = self.prev_path().map(Path::to_path_buf);
                let next = self.next_path().map(Path::to_path_buf);

                let is_relevant = curr.as_deref() == Some(decoded.path.as_path())
                    || prev.as_deref() == Some(decoded.path.as_path())
                    || next.as_deref() == Some(decoded.path.as_path());

                if !is_relevant || decoded.generation + 2 < self.decoder.current_generation() {
                    return;
                }

                if let Some(renderer) = &self.renderer {
                    let gpu_img = renderer.upload_rgba8(decoded.width, decoded.height, &decoded.rgba8);
                    let is_current = curr.as_deref() == Some(decoded.path.as_path());
                    if is_current {
                        self.viewport.set_image_size(decoded.width, decoded.height);
                        self.error_message = None;
                    }
                    self.cache.insert(
                        decoded,
                        gpu_img,
                        prev.as_deref(),
                        curr.as_deref(),
                        next.as_deref(),
                    );
                    if is_current {
                        if let Some(w) = &self.window {
                            w.request_redraw();
                        }
                    }
                }
            }
            AppEvent::VideoFrame(frame) => {
                if frame.generation != self.active_generation {
                    return;
                }
                self.video_pts = frame.pts_secs;
                if let Some(renderer) = &self.renderer {
                    let gpu_img = renderer.upload_rgba8(frame.width, frame.height, &frame.rgba8);
                    if !self.video_initialized_size {
                        self.viewport.set_image_size(frame.width, frame.height);
                        self.video_initialized_size = true;
                        self.error_message = None;
                    }
                    self.cache.current = Some(CacheEntry {
                        path: frame.path,
                        rgba8: frame.rgba8,
                        gpu_image: gpu_img,
                    });
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }
            AppEvent::ThumbnailDecoded(thumb) => {
                if let Some(renderer) = &self.renderer {
                    let color_img = egui::ColorImage::from_rgba_unmultiplied(
                        [thumb.width as usize, thumb.height as usize],
                        &thumb.rgba8,
                    );
                    let handle = renderer.egui_ctx.load_texture(
                        thumb.path.to_string_lossy(),
                        color_img,
                        egui::TextureOptions::LINEAR,
                    );
                    self.thumbnails.insert(thumb.path, handle);
                    if self.config.carousel_open {
                        if let Some(w) = &self.window {
                            w.request_redraw();
                        }
                    }
                }
            }
            AppEvent::DecodeFailed(err) => {
                if self.current_path() == Some(err.path.as_path()) {
                    self.error_message = Some(format!("Cannot open media: {}", err.message));
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }
            AppEvent::DirectoryScanned(listing) => {
                self.files = listing.files;
                self.current_index = listing.current_index;
                self.prefetch_neighbors(self.active_generation);
                if self.config.carousel_open {
                    self.request_carousel_thumbnails();
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            AppEvent::Toast(msg) => {
                self.show_toast(msg);
            }
            AppEvent::SettingsStatus(msg) => {
                self.settings_status = Some(msg);
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            AppEvent::ApplyUpdateAndRestart => {
                self.stop_video();
                std::process::exit(0);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let mut consumed_by_egui = false;
        if let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) {
            consumed_by_egui = renderer.handle_window_event(window, &event);
            if consumed_by_egui {
                window.request_redraw();
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                self.stop_video();
                event_loop.exit();
            }

            WindowEvent::ModifiersChanged(new_mods) => {
                self.modifiers = new_mods.state();
            }

            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
                self.update_viewport_inset();
                self.viewport.set_viewport_size(size.width, size.height);
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }

            WindowEvent::DroppedFile(path) => {
                self.touch_hud();
                self.open_path(path);
            }

            WindowEvent::CursorMoved { position, .. } => {
                let new_pos = [position.x as f32, position.y as f32];
                if self.dragging && !consumed_by_egui {
                    let delta = [
                        new_pos[0] - self.last_drag_pos[0],
                        new_pos[1] - self.last_drag_pos[1],
                    ];
                    self.viewport.pan_by(delta);
                    self.last_drag_pos = new_pos;
                }
                self.cursor_pos = new_pos;
                self.touch_hud();
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }

            WindowEvent::MouseInput { state, button, .. } => {
                self.touch_hud();
                if consumed_by_egui && button != MouseButton::Right {
                    return;
                }

                match (button, state) {
                    (MouseButton::Right, ElementState::Pressed) => {
                        if let Some(w) = &self.window {
                            let scale = w.scale_factor() as f32 * self.config.ui_scale;
                            self.context_menu_pos =
                                Some([self.cursor_pos[0] / scale, self.cursor_pos[1] / scale]);
                            self.dragging = false;
                        }
                    }
                    (MouseButton::Left, ElementState::Pressed) => {
                        if self.context_menu_pos.is_some() {
                            self.context_menu_pos = None;
                        } else {
                            let now = Instant::now();
                            if now.duration_since(self.last_click_time)
                                <= Duration::from_millis(320)
                            {
                                self.viewport.toggle_fit_or_actual();
                                self.dragging = false;
                            } else {
                                self.dragging = true;
                                self.last_drag_pos = self.cursor_pos;
                            }
                            self.last_click_time = now;
                        }
                    }
                    (MouseButton::Left, ElementState::Released) => {
                        self.dragging = false;
                    }
                    (MouseButton::Middle, ElementState::Pressed) => {
                        self.viewport.toggle_fit_or_actual();
                    }
                    _ => {}
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }

            WindowEvent::MouseWheel { delta, .. } => {
                self.touch_hud();
                if consumed_by_egui
                    || self
                        .renderer
                        .as_ref()
                        .is_some_and(|r| r.egui_ctx.is_pointer_over_area())
                {
                    return;
                }
                let scroll_y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => (pos.y as f32) / 40.0,
                };
                if scroll_y.abs() > 0.001 {
                    let base = 1.0 + 0.15 * self.config.scroll_zoom_speed;
                    let factor = base.powf(scroll_y);
                    self.viewport.zoom_at_cursor(factor, self.cursor_pos);
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }

            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.touch_hud();
                if let PhysicalKey::Code(code) = event.physical_key {
                    let ctrl = self.modifiers.control_key();
                    match code {
                        KeyCode::Escape => {
                            if self.context_menu_pos.is_some() {
                                self.context_menu_pos = None;
                            } else if self.settings_open {
                                self.settings_open = false;
                            } else if self.config.carousel_open {
                                self.config.carousel_open = false;
                                self.config.save();
                            } else {
                                self.stop_video();
                                event_loop.exit();
                            }
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        KeyCode::Space => self.toggle_video_pause(),
                        KeyCode::Period => self.step_video_frame(true),
                        KeyCode::Comma => self.step_video_frame(false),
                        KeyCode::KeyM => self.toggle_video_mute(),
                        KeyCode::Tab => {
                            self.toggle_carousel();
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        KeyCode::ArrowRight => self.step(true),
                        KeyCode::ArrowLeft => self.step(false),
                        KeyCode::Delete => self.delete_current_to_recycle_bin(),
                        KeyCode::KeyC if ctrl => self.copy_current_to_clipboard(),
                        KeyCode::KeyR if ctrl => self.rotate_current(true),
                        KeyCode::KeyL if ctrl => self.rotate_current(false),
                        KeyCode::Digit0 | KeyCode::Numpad0 => {
                            self.viewport.fit_to_window();
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        KeyCode::Digit1 | KeyCode::Numpad1 => {
                            self.viewport.toggle_fit_or_actual();
                            if let Some(w) = &self.window {
                                w.request_redraw();
                            }
                        }
                        _ => {}
                    }
                }
            }

            WindowEvent::RedrawRequested => {
                let current_is_video = self.current_path().is_some_and(is_video_file);
                let is_video_paused = self
                    .video_session
                    .as_ref()
                    .is_some_and(VideoSession::is_paused);
                let video_duration = self
                    .video_session
                    .as_ref()
                    .map(|s| s.duration_secs)
                    .unwrap_or(0.0);

                let filename = self
                    .files
                    .get(self.current_index)
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();

                let status = if let Some(err) = &self.error_message {
                    Some(err.clone())
                } else if self.files.is_empty() {
                    Some("Drop an image or video here, or open a file with Peek".to_string())
                } else {
                    None
                };

                let toast_message = self.toast.as_ref().and_then(|(msg, ts)| {
                    if ts.elapsed() < Duration::from_secs(TOAST_DURATION_SECS) {
                        Some(msg.clone())
                    } else {
                        None
                    }
                });

                let delay = Duration::from_secs_f32(self.config.hud_hide_delay_secs);
                let hud_visible = self.last_activity.elapsed() < delay;
                let gpu_img = self.cache.current.as_ref().map(|e| &e.gpu_image);

                let mut hud_info = HudInfo {
                    filename: &filename,
                    resolution: gpu_img.map(|g| (g.width, g.height)),
                    zoom_percent: self.viewport.zoom * 100.0,
                    is_actual_pixels: self.viewport.mode == ZoomMode::ActualPixels,
                    is_video: current_is_video,
                    is_video_paused,
                    video_pts: self.video_pts,
                    video_duration,
                    index: self.current_index,
                    files: &self.files,
                    thumbnails: &self.thumbnails,
                    config: &mut self.config,
                    pending_ui_scale: &mut self.pending_ui_scale,
                    settings_open: self.settings_open,
                    settings_status: self.settings_status.as_deref(),
                    status_message: status.as_deref(),
                    toast_message: toast_message.as_deref(),
                    visible: hud_visible,
                    context_menu_pos: self.context_menu_pos,
                };

                let actions = if let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) {
                    renderer.render(window, &self.viewport, gpu_img, &mut hud_info)
                } else {
                    Vec::new()
                };

                self.handle_hud_actions(actions);
            }

            _ => {}
        }
    }
}
