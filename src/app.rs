use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::cache::ThreeSlotCache;
use crate::decoder::{DecodeError, DecodedImage, DecoderPool};
use crate::directory::{scan_directory, DirectoryListing};
use crate::platform::apply_dark_titlebar;
use crate::renderer::{HudInfo, Renderer};
use crate::viewport::Viewport;

const HUD_AUTO_HIDE_SECS: u64 = 2;

#[derive(Debug)]
pub enum AppEvent {
    ImageDecoded(DecodedImage),
    DecodeFailed(DecodeError),
    DirectoryScanned(DirectoryListing),
}

pub struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    proxy: EventLoopProxy<AppEvent>,
    decoder: DecoderPool,
    cache: ThreeSlotCache,
    viewport: Viewport,

    initial_path: Option<PathBuf>,
    files: Vec<PathBuf>,
    current_index: usize,
    active_generation: u64,
    error_message: Option<String>,

    cursor_pos: [f32; 2],
    dragging: bool,
    last_drag_pos: [f32; 2],
    last_click_time: Instant,
    last_activity: Instant,
}

impl App {
    pub fn new(initial_path: Option<PathBuf>, proxy: EventLoopProxy<AppEvent>) -> Self {
        let decoder = DecoderPool::new(proxy.clone());
        Self {
            window: None,
            renderer: None,
            proxy,
            decoder,
            cache: ThreeSlotCache::new(),
            viewport: Viewport::new(),
            initial_path,
            files: Vec::new(),
            current_index: 0,
            active_generation: 0,
            error_message: None,
            cursor_pos: [0.0, 0.0],
            dragging: false,
            last_drag_pos: [0.0, 0.0],
            last_click_time: Instant::now() - Duration::from_secs(5),
            last_activity: Instant::now(),
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        self.cache.clear();
        self.files = vec![path.clone()];
        self.current_index = 0;
        self.error_message = None;

        let generation = self.decoder.next_generation();
        self.active_generation = generation;
        self.decoder.request_decode(path.clone(), generation, false);

        if let Some(window) = &self.window {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Peek");
            window.set_title(&format!("{name} — Peek"));
            window.request_redraw();
        }

        // Scan parent folder asynchronously so cold start never stalls
        let proxy = self.proxy.clone();
        rayon::spawn(move || {
            if let Some(listing) = scan_directory(&path) {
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

    fn step(&mut self, forward: bool) {
        if self.files.len() <= 1 {
            return;
        }
        self.error_message = None;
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

        if let Some(entry) = &self.cache.current {
            self.viewport
                .set_image_size(entry.gpu_image.width, entry.gpu_image.height);
        } else if let Some(curr) = self.current_path().map(Path::to_path_buf) {
            self.decoder.request_decode(curr, generation, false);
        }

        self.prefetch_neighbors(generation);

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
        if let Some(next) = self.next_path() {
            if !self.cache.contains(next) {
                self.decoder
                    .request_decode(next.to_path_buf(), generation, true);
            }
        }
        if let Some(prev) = self.prev_path() {
            if !self.cache.contains(prev) {
                self.decoder
                    .request_decode(prev.to_path_buf(), generation, true);
            }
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
        apply_dark_titlebar(&window);

        let renderer = Renderer::new(Arc::clone(&window));
        let size = window.inner_size();
        self.viewport.set_viewport_size(size.width, size.height);

        self.window = Some(window);
        self.renderer = Some(renderer);

        if let Some(path) = self.initial_path.take() {
            self.open_path(path);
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
            AppEvent::DecodeFailed(err) => {
                if self.current_path() == Some(err.path.as_path()) {
                    self.error_message = Some(format!("Cannot open image: {}", err.message));
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }
            AppEvent::DirectoryScanned(listing) => {
                self.files = listing.files;
                self.current_index = listing.current_index;
                self.prefetch_neighbors(self.active_generation);
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) {
            if renderer.handle_window_event(window, &event) {
                window.request_redraw();
            }
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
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
                if self.dragging {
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
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        let now = Instant::now();
                        if now.duration_since(self.last_click_time) <= Duration::from_millis(320) {
                            self.viewport.toggle_fit_or_actual();
                            self.dragging = false;
                        } else {
                            self.dragging = true;
                            self.last_drag_pos = self.cursor_pos;
                        }
                        self.last_click_time = now;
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
                let scroll_y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => (pos.y as f32) / 40.0,
                };
                if scroll_y.abs() > 0.001 {
                    let factor = 1.15_f32.powf(scroll_y);
                    self.viewport.zoom_at_cursor(factor, self.cursor_pos);
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }

            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.touch_hud();
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::Escape => event_loop.exit(),
                        KeyCode::ArrowRight => self.step(true),
                        KeyCode::ArrowLeft => self.step(false),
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
                if let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) {
                    let gpu_img = self.cache.current.as_ref().map(|e| &e.gpu_image);
                    let filename = self
                        .current_path()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        .unwrap_or("");

                    let status = if let Some(err) = &self.error_message {
                        Some(err.as_str())
                    } else if self.files.is_empty() {
                        Some("Drop an image here or open a file with Peek")
                    } else {
                        None
                    };

                    let hud_visible =
                        self.last_activity.elapsed() < Duration::from_secs(HUD_AUTO_HIDE_SECS);

                    let hud_info = HudInfo {
                        filename,
                        resolution: gpu_img.map(|g| (g.width, g.height)),
                        zoom_percent: self.viewport.zoom * 100.0,
                        index: self.current_index,
                        total: self.files.len(),
                        status_message: status,
                        visible: hud_visible,
                    };

                    renderer.render(window, &self.viewport, gpu_img, &hud_info);
                }
            }

            _ => {}
        }
    }
}
