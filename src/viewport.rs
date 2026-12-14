#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomMode {
    Fit,
    ActualPixels,
    Custom,
}

#[derive(Debug, Clone)]
pub struct Viewport {
    pub zoom: f32,
    pub pan: [f32; 2],
    pub mode: ZoomMode,
    pub viewport_size: [f32; 2],
    pub image_size: [f32; 2],
    pub bottom_inset_px: f32,
}

impl Viewport {
    pub fn new() -> Self {
        Self {
            zoom: 1.0,
            pan: [0.0, 0.0],
            mode: ZoomMode::Fit,
            viewport_size: [1280.0, 800.0],
            image_size: [1.0, 1.0],
            bottom_inset_px: 0.0,
        }
    }

    #[inline]
    fn visible_height(&self) -> f32 {
        (self.viewport_size[1] - self.bottom_inset_px).max(1.0)
    }

    pub fn set_bottom_inset(&mut self, inset_px: f32) {
        let inset = inset_px.max(0.0);
        if (self.bottom_inset_px - inset).abs() < 0.5 {
            return;
        }
        self.bottom_inset_px = inset;
        if self.mode == ZoomMode::Fit {
            self.fit_to_window();
        } else {
            self.clamp_pan();
        }
    }

    pub fn set_viewport_size(&mut self, width: u32, height: u32) {
        self.viewport_size = [width.max(1) as f32, height.max(1) as f32];
        if self.mode == ZoomMode::Fit {
            self.fit_to_window();
        } else {
            self.clamp_pan();
        }
    }

    pub fn set_image_size(&mut self, width: u32, height: u32) {
        self.image_size = [width.max(1) as f32, height.max(1) as f32];
        self.fit_to_window();
    }

    pub fn fit_zoom(&self) -> f32 {
        let zx = self.viewport_size[0] / self.image_size[0];
        let zy = self.visible_height() / self.image_size[1];
        zx.min(zy).max(0.01)
    }

    pub fn fit_to_window(&mut self) {
        self.mode = ZoomMode::Fit;
        self.zoom = self.fit_zoom();
        self.pan = [0.0, -self.bottom_inset_px * 0.5];
    }

    pub fn toggle_fit_or_actual(&mut self) {
        if self.mode == ZoomMode::ActualPixels || (self.zoom - 1.0).abs() < 0.005 {
            self.fit_to_window();
        } else {
            self.mode = ZoomMode::ActualPixels;
            self.zoom = 1.0;
            self.pan = [0.0, -self.bottom_inset_px * 0.5];
            self.clamp_pan();
        }
    }

    pub fn zoom_at_cursor(&mut self, factor: f32, cursor_pos: [f32; 2]) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(0.02, 32.0);
        if (new_zoom - old_zoom).abs() < f32::EPSILON {
            return;
        }

        let center = [self.viewport_size[0] * 0.5, self.viewport_size[1] * 0.5];
        let rel = [cursor_pos[0] - center[0], cursor_pos[1] - center[1]];

        let scale_ratio = new_zoom / old_zoom;
        self.pan[0] = rel[0] - (rel[0] - self.pan[0]) * scale_ratio;
        self.pan[1] = rel[1] - (rel[1] - self.pan[1]) * scale_ratio;

        self.zoom = new_zoom;
        self.mode = ZoomMode::Custom;
        self.clamp_pan();
    }

    pub fn pan_by(&mut self, delta: [f32; 2]) {
        let scaled_w = self.image_size[0] * self.zoom;
        let scaled_h = self.image_size[1] * self.zoom;

        if scaled_w <= self.viewport_size[0] && scaled_h <= self.visible_height() {
            return;
        }

        self.pan[0] += delta[0];
        self.pan[1] += delta[1];
        self.clamp_pan();
    }

    fn clamp_pan(&mut self) {
        let scaled_w = self.image_size[0] * self.zoom;
        let scaled_h = self.image_size[1] * self.zoom;

        let max_x = ((scaled_w - self.viewport_size[0]) * 0.5).max(0.0);
        self.pan[0] = self.pan[0].clamp(-max_x, max_x);

        let vis_h = self.visible_height();
        if scaled_h <= vis_h {
            self.pan[1] = -self.bottom_inset_px * 0.5;
        } else {
            let max_y = (scaled_h - self.viewport_size[1]) * 0.5;
            let min_y = (self.viewport_size[1] - scaled_h) * 0.5 - self.bottom_inset_px;
            self.pan[1] = self.pan[1].clamp(min_y.min(max_y), min_y.max(max_y));
        }
    }
}
