use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub carousel_open: bool,
    pub ui_scale: f32,
    pub hud_hide_delay_secs: f32,
    pub scroll_zoom_speed: f32,
    pub strip_scroll_speed: f32,
    pub video_volume: f32,
    pub video_muted: bool,
    pub images_only: bool,
    pub crop_thumbnails: bool,
    pub fit_above_ui: bool,
    pub custom_ffmpeg_path: Option<String>,
    pub auto_check_updates: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            carousel_open: false,
            ui_scale: 1.0,
            hud_hide_delay_secs: 3.0,
            scroll_zoom_speed: 1.0,
            strip_scroll_speed: 1.5,
            video_volume: 1.0,
            video_muted: false,
            images_only: false,
            crop_thumbnails: true,
            fit_above_ui: false,
            custom_ffmpeg_path: None,
            auto_check_updates: true,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(|dir| PathBuf::from(dir).join("Peek").join("config.ini"))
}

impl AppConfig {
    pub fn load() -> Self {
        let mut cfg = Self::default();
        let Some(path) = config_path() else {
            return cfg;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return cfg;
        };

        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "carousel_open" => cfg.carousel_open = v == "true",
                "ui_scale" => {
                    if let Ok(val) = v.parse::<f32>() {
                        cfg.ui_scale = val.clamp(0.85, 1.6);
                    }
                }
                "hud_hide_delay_secs" => {
                    if let Ok(val) = v.parse::<f32>() {
                        cfg.hud_hide_delay_secs = val.clamp(0.5, 15.0);
                    }
                }
                "scroll_zoom_speed" => {
                    if let Ok(val) = v.parse::<f32>() {
                        cfg.scroll_zoom_speed = val.clamp(0.25, 3.0);
                    }
                }
                "strip_scroll_speed" => {
                    if let Ok(val) = v.parse::<f32>() {
                        cfg.strip_scroll_speed = val.clamp(0.5, 5.0);
                    }
                }
                "video_volume" => {
                    if let Ok(val) = v.parse::<f32>() {
                        cfg.video_volume = val.clamp(0.0, 1.0);
                    }
                }
                "video_muted" => cfg.video_muted = v == "true",
                "images_only" => cfg.images_only = v == "true",
                "crop_thumbnails" => cfg.crop_thumbnails = v == "true",
                "fit_above_ui" => cfg.fit_above_ui = v == "true",
                "custom_ffmpeg_path" => {
                    if !v.is_empty() {
                        cfg.custom_ffmpeg_path = Some(v.to_string());
                    }
                }
                "auto_check_updates" => cfg.auto_check_updates = v == "true",
                _ => {}
            }
        }
        cfg
    }

    pub fn save(&self) {
        let Some(path) = config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let custom = self.custom_ffmpeg_path.as_deref().unwrap_or("");
        let body = format!(
            "carousel_open={}
ui_scale={:.2}
hud_hide_delay_secs={:.1}
scroll_zoom_speed={:.2}
strip_scroll_speed={:.2}
video_volume={:.2}
video_muted={}
images_only={}
crop_thumbnails={}
fit_above_ui={}
custom_ffmpeg_path={}
auto_check_updates={}
",
            self.carousel_open,
            self.ui_scale,
            self.hud_hide_delay_secs,
            self.scroll_zoom_speed,
            self.strip_scroll_speed,
            self.video_volume,
            self.video_muted,
            self.images_only,
            self.crop_thumbnails,
            self.fit_above_ui,
            custom,
            self.auto_check_updates,
        );
        let _ = std::fs::write(path, body);
    }
}
