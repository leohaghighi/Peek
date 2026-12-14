use std::collections::HashMap;
use std::path::PathBuf;

use egui::scroll_area::ScrollBarVisibility;
use egui::{
    Align2, Button, Color32, CornerRadius, Image, Margin, Pos2, Rect, RichText, ScrollArea, Sense,
    Slider, Stroke, Vec2,
};

use crate::config::AppConfig;

#[derive(Debug, Clone)]
pub enum HudAction {
    Prev,
    Next,
    SelectIndex(usize),
    RequestThumbnailRange(usize, usize),
    ToggleCarousel,
    ToggleVideoPause,
    SeekVideo(f64),
    RotateLeft,
    RotateRight,
    ToggleFit,
    Copy,
    Delete,
    OpenWith,
    LocateInExplorer,
    OpenSettings,
    CloseSettings,
    ConfigChanged,
    BrowseFfmpeg,
    ClearCustomFfmpeg,
    DownloadFfmpeg,
    CheckUpdates,
}

#[derive(Clone, Copy)]
enum VectorIcon {
    Prev,
    Next,
    Strip,
    RotateLeft,
    RotateRight,
    Copy,
    Trash,
    Settings,
    Play,
    Pause,
}

pub struct HudInfo<'a> {
    pub filename: &'a str,
    pub resolution: Option<(u32, u32)>,
    pub zoom_percent: f32,
    pub is_actual_pixels: bool,
    pub is_video: bool,
    pub is_video_paused: bool,
    pub video_pts: f64,
    pub video_duration: f64,
    pub index: usize,
    pub files: &'a [PathBuf],
    pub thumbnails: &'a HashMap<PathBuf, egui::TextureHandle>,
    pub config: &'a mut AppConfig,
    pub pending_ui_scale: &'a mut f32,
    pub settings_open: bool,
    pub settings_status: Option<&'a str>,
    pub status_message: Option<&'a str>,
    pub toast_message: Option<&'a str>,
    pub visible: bool,
    pub context_menu_pos: Option<[f32; 2]>,
}

pub fn draw_hud(ctx: &egui::Context, info: &mut HudInfo<'_>) -> Vec<HudAction> {
    let mut actions = Vec::new();
    let win11_surface = Color32::from_rgba_unmultiplied(32, 32, 34, 240);
    let win11_border = Color32::from_rgb(61, 61, 65);
    let win11_accent = Color32::from_rgb(96, 205, 255);

    if let Some(msg) = info.status_message {
        egui::Area::new(egui::Id::new("center_status"))
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(win11_surface)
                    .stroke(Stroke::new(1.0_f32, win11_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(18, 12))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).size(15.0).color(Color32::from_gray(230)));
                    });
            });
    }

    if let Some(toast) = info.toast_message {
        egui::Area::new(egui::Id::new("top_toast"))
            .anchor(Align2::CENTER_TOP, [0.0, 16.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(win11_surface)
                    .stroke(Stroke::new(1.0_f32, win11_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.label(RichText::new(toast).size(13.0).color(Color32::from_gray(242)));
                    });
            });
    }

    // Settings Modal
    if info.settings_open {
        let mut open = true;
        let mut changed = false;
        egui::Window::new("Peek Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(32, 32, 34))
                    .stroke(Stroke::new(1.0_f32, win11_border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.spacing_mut().item_spacing.y = 8.0;

                ui.horizontal(|ui| {
                    ui.label("UI Size:");
                    let scale_resp = ui.add(
                        Slider::new(info.pending_ui_scale, 0.85..=1.60).step_by(0.05),
                    );
                    if scale_resp.drag_stopped() || (scale_resp.changed() && !scale_resp.dragged())
                    {
                        info.config.ui_scale = *info.pending_ui_scale;
                        changed = true;
                    }
                });

                ui.horizontal(|ui| {
                    ui.label("Hide UI after (sec):");
                    let delay_resp = ui.add(
                        Slider::new(&mut info.config.hud_hide_delay_secs, 0.5..=15.0)
                            .step_by(0.5),
                    );
                    if delay_resp.drag_stopped() || (delay_resp.changed() && !delay_resp.dragged())
                    {
                        changed = true;
                    }
                });

                if ui
                    .checkbox(
                        &mut info.config.fit_above_ui,
                        "Fit image to visible area (above UI)",
                    )
                    .changed()
                {
                    changed = true;
                }

                if ui
                    .checkbox(&mut info.config.images_only, "Only show images (skip videos)")
                    .changed()
                {
                    changed = true;
                }

                if ui
                    .checkbox(
                        &mut info.config.crop_thumbnails,
                        "Crop thumbnails to fill strip",
                    )
                    .changed()
                {
                    changed = true;
                }

                if ui
                    .checkbox(
                        &mut info.config.auto_check_updates,
                        "Auto-check GitHub updates on startup",
                    )
                    .changed()
                {
                    changed = true;
                }

                ui.separator();
                ui.label(RichText::new("FFmpeg (Video Support)").strong());
                let current_ff = info
                    .config
                    .custom_ffmpeg_path
                    .as_deref()
                    .unwrap_or("Built-in / AppData");
                ui.label(
                    RichText::new(format!("Path: {current_ff}"))
                        .size(11.5)
                        .color(Color32::from_gray(170)),
                );

                ui.horizontal(|ui| {
                    if ui.button("Browse FFmpeg…").clicked() {
                        actions.push(HudAction::BrowseFfmpeg);
                    }
                    if info.config.custom_ffmpeg_path.is_some() && ui.button("Reset").clicked() {
                        actions.push(HudAction::ClearCustomFfmpeg);
                    }
                    if ui.button("Download / Update FFmpeg").clicked() {
                        actions.push(HudAction::DownloadFfmpeg);
                    }
                });

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(format!("Version v{}", env!("CARGO_PKG_VERSION")));
                    if ui.button("Check GitHub Updates").clicked() {
                        actions.push(HudAction::CheckUpdates);
                    }
                });

                if let Some(st) = info.settings_status {
                    ui.label(RichText::new(st).size(12.0).color(win11_accent));
                }
            });

        if changed {
            actions.push(HudAction::ConfigChanged);
        }
        if !open {
            actions.push(HudAction::CloseSettings);
        }
    }

    // Right-click context menu
    if let Some(pos) = info.context_menu_pos {
        egui::Area::new(egui::Id::new("context_menu"))
            .fixed_pos(Pos2::new(pos[0], pos[1]))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(36, 36, 39, 250))
                    .stroke(Stroke::new(1.0_f32, win11_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_width(225.0);
                        ui.vertical(|ui| {
                            if menu_button(ui, "Open with…").clicked() {
                                actions.push(HudAction::OpenWith);
                            }
                            if menu_button(ui, "Locate in Explorer").clicked() {
                                actions.push(HudAction::LocateInExplorer);
                            }
                            ui.separator();
                            if info.is_video {
                                let label = if info.is_video_paused {
                                    "Play Video              Space"
                                } else {
                                    "Pause Video            Space"
                                };
                                if menu_button(ui, label).clicked() {
                                    actions.push(HudAction::ToggleVideoPause);
                                }
                            }
                            if menu_button(ui, "Copy Image          Ctrl+C").clicked() {
                                actions.push(HudAction::Copy);
                            }
                            if !info.is_video {
                                if menu_button(ui, "Rotate Left          Ctrl+L").clicked() {
                                    actions.push(HudAction::RotateLeft);
                                }
                                if menu_button(ui, "Rotate Right        Ctrl+R").clicked() {
                                    actions.push(HudAction::RotateRight);
                                }
                            }
                            let zoom_label = if info.is_actual_pixels {
                                "Fit to Window             0"
                            } else {
                                "Actual Size (100%)      1"
                            };
                            if menu_button(ui, zoom_label).clicked() {
                                actions.push(HudAction::ToggleFit);
                            }
                            ui.separator();
                            if menu_button(ui, "Settings…").clicked() {
                                actions.push(HudAction::OpenSettings);
                            }
                            ui.separator();
                            if menu_button_danger(ui, "Delete to Recycle Bin   Del").clicked() {
                                actions.push(HudAction::Delete);
                            }
                        });
                    });
            });
    }

    // Compact, scrollbar-free, mouse-wheel-scrollable thumbnail strip
    let strip_offset_y = if info.is_video { -116.0 } else { -88.0 };
    if info.config.carousel_open && !info.files.is_empty() {
        let max_strip_w = (ctx.screen_rect().width() - 32.0).max(240.0);
        egui::Area::new(egui::Id::new("thumbnail_carousel"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, strip_offset_y])
            .show(ctx, |ui| {
                let frame_resp = egui::Frame::new()
                    .fill(win11_surface)
                    .stroke(Stroke::new(1.0_f32, win11_border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_max_width(max_strip_w);
                        ScrollArea::horizontal()
                            .id_salt("carousel_scroll")
                            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                            .show(ui, |ui| {
                                // Translate vertical mouse wheel to horizontal scroll when hovering strip
                                if ui.rect_contains_pointer(ui.max_rect()) {
                                    let dy = ui.input(|i| i.raw_scroll_delta.y);
                                    if dy.abs() > 0.1 {
                                        ui.scroll_with_delta(Vec2::new(dy * 1.5, 0.0));
                                    }
                                }

                                let mut req_min: Option<usize> = None;
                                let mut req_max: Option<usize> = None;

                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    for (idx, path) in info.files.iter().enumerate() {
                                        let is_selected = idx == info.index;
                                        let thumb_size = Vec2::new(64.0, 48.0);
                                        let (rect, resp) =
                                            ui.allocate_exact_size(thumb_size, Sense::click());

                                        let preload_rect = rect.expand2(Vec2::new(300.0, 0.0));
                                        if ui.is_rect_visible(preload_rect)
                                            && !info.thumbnails.contains_key(path)
                                        {
                                            req_min = Some(req_min.map_or(idx, |m| m.min(idx)));
                                            req_max = Some(req_max.map_or(idx, |m| m.max(idx)));
                                        }

                                        if !ui.is_rect_visible(rect) {
                                            continue;
                                        }

                                        let border_color = if is_selected {
                                            win11_accent
                                        } else if resp.hovered() {
                                            Color32::from_gray(145)
                                        } else {
                                            Color32::from_gray(52)
                                        };
                                        let stroke_w = if is_selected { 2.0_f32 } else { 1.0_f32 };

                                        ui.painter().rect(
                                            rect,
                                            CornerRadius::same(5),
                                            Color32::from_gray(26),
                                            Stroke::new(stroke_w, border_color),
                                            egui::StrokeKind::Inside,
                                        );

                                        if let Some(tex) = info.thumbnails.get(path) {
                                            let inner = rect.shrink(2.0);
                                            let tex_size = tex.size_vec2();
                                            if info.config.crop_thumbnails {
                                                // Center-crop UV to fill tile cleanly
                                                let inner_aspect = inner.width() / inner.height();
                                                let tex_aspect =
                                                    tex_size.x / tex_size.y.max(1.0);
                                                let (uv_min, uv_max) = if tex_aspect > inner_aspect {
                                                    let w = inner_aspect / tex_aspect;
                                                    let x0 = (1.0 - w) * 0.5;
                                                    (Pos2::new(x0, 0.0), Pos2::new(x0 + w, 1.0))
                                                } else {
                                                    let h = tex_aspect / inner_aspect;
                                                    let y0 = (1.0 - h) * 0.5;
                                                    (Pos2::new(0.0, y0), Pos2::new(1.0, y0 + h))
                                                };
                                                Image::new((tex.id(), inner.size()))
                                                    .uv(Rect::from_min_max(uv_min, uv_max))
                                                    .corner_radius(CornerRadius::same(3))
                                                    .paint_at(ui, inner);
                                            } else {
                                                let scale = (inner.width() / tex_size.x.max(1.0))
                                                    .min(inner.height() / tex_size.y.max(1.0));
                                                let draw_size = tex_size * scale;
                                                let draw_rect = Rect::from_center_size(
                                                    inner.center(),
                                                    draw_size,
                                                );
                                                Image::new((tex.id(), draw_size))
                                                    .paint_at(ui, draw_rect);
                                            }
                                        }

                                        if !is_selected && resp.clicked() {
                                            actions.push(HudAction::SelectIndex(idx));
                                        }

                                        if let Some(name) =
                                            path.file_name().and_then(|n| n.to_str())
                                        {
                                            resp.on_hover_text(name);
                                        }
                                    }
                                });

                                if let (Some(s), Some(e)) = (req_min, req_max) {
                                    actions.push(HudAction::RequestThumbnailRange(s, e));
                                }
                            });
                    });
                let _ = frame_resp;
            });
    }

    if (!info.visible && !info.config.carousel_open && !info.settings_open)
        || info.filename.is_empty()
    {
        return actions;
    }

    let res_text = match info.resolution {
        Some((w, h)) => format!("{w} × {h}"),
        None => "Loading…".to_string(),
    };
    let total = info.files.len();
    let index_text = if total > 0 {
        format!("{} / {}", info.index + 1, total)
    } else {
        "1 / 1".to_string()
    };

    let hud_width = 380.0_f32;

    egui::Area::new(egui::Id::new("bottom_hud"))
        .anchor(Align2::CENTER_BOTTOM, [0.0, -12.0])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(win11_surface)
                .stroke(Stroke::new(1.0_f32, win11_border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.set_width(hud_width);
                    ui.spacing_mut().item_spacing.y = 5.0;

                    // Video seek bar + Play/Pause button
                    if info.is_video {
                        let dur = info.video_duration.max(0.0);
                        let drag_id = egui::Id::new("video_seek_drag");
                        let drag_pts: Option<f64> = ctx.data(|d| d.get_temp(drag_id));
                        let mut pts = drag_pts.unwrap_or(info.video_pts).clamp(0.0, dur.max(0.001));

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let play_icon = if info.is_video_paused {
                                VectorIcon::Play
                            } else {
                                VectorIcon::Pause
                            };
                            if icon_btn(ui, play_icon, "Play / Pause (Space)", true).clicked() {
                                actions.push(HudAction::ToggleVideoPause);
                            }

                            ui.label(
                                RichText::new(format_time(pts))
                                    .size(11.5)
                                    .color(Color32::from_gray(200)),
                            );

                            let slider_w = (hud_width - 130.0).max(160.0);
                            ui.spacing_mut().slider_width = slider_w;
                            let slider = ui.add_enabled(
                                dur > 0.0,
                                Slider::new(&mut pts, 0.0..=dur.max(0.001))
                                    .show_value(false)
                                    .trailing_fill(true),
                            );

                            if slider.dragged() {
                                ctx.data_mut(|d| d.insert_temp(drag_id, pts));
                            } else if slider.drag_stopped()
                                || (slider.clicked() && !slider.dragged())
                            {
                                ctx.data_mut(|d| d.remove::<f64>(drag_id));
                                actions.push(HudAction::SeekVideo(pts));
                            } else if drag_pts.is_some() && !slider.is_pointer_button_down_on() {
                                ctx.data_mut(|d| d.remove::<f64>(drag_id));
                            }

                            ui.label(
                                RichText::new(format_time(dur))
                                    .size(11.5)
                                    .color(Color32::from_gray(160)),
                            );
                        });
                    }

                    // Row 1: Action Buttons (fixed width & centered so positions never shift)
                    // Total width: 8 * 28 + 32 + 9 (divider) + 9 * 6 (gaps) = 319.0
                    let btn_row_w = 319.0_f32;
                    let left_pad = ((hud_width - btn_row_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if left_pad > 0.0 {
                            ui.allocate_exact_size(Vec2::new(left_pad - 6.0, 26.0), Sense::hover());
                        }

                        if icon_btn(ui, VectorIcon::Prev, "Previous (Left Arrow)", true).clicked() {
                            actions.push(HudAction::Prev);
                        }
                        if icon_btn(ui, VectorIcon::Next, "Next (Right Arrow)", true).clicked() {
                            actions.push(HudAction::Next);
                        }
                        if icon_btn(
                            ui,
                            VectorIcon::Strip,
                            "Toggle Thumbnail Strip (Tab)",
                            true,
                        )
                        .clicked()
                        {
                            actions.push(HudAction::ToggleCarousel);
                        }

                        let (div_rect, _) =
                            ui.allocate_exact_size(Vec2::new(9.0, 20.0), Sense::hover());
                        let div_x = div_rect.center().x;
                        ui.painter().line_segment(
                            [
                                Pos2::new(div_x, div_rect.top() + 2.0),
                                Pos2::new(div_x, div_rect.bottom() - 2.0),
                            ],
                            Stroke::new(1.0, win11_border),
                        );

                        if icon_btn(
                            ui,
                            VectorIcon::RotateLeft,
                            "Rotate Left & Save (Ctrl+L)",
                            !info.is_video,
                        )
                        .clicked()
                        {
                            actions.push(HudAction::RotateLeft);
                        }
                        if icon_btn(
                            ui,
                            VectorIcon::RotateRight,
                            "Rotate Right & Save (Ctrl+R)",
                            !info.is_video,
                        )
                        .clicked()
                        {
                            actions.push(HudAction::RotateRight);
                        }

                        let zoom_btn_text = if info.is_actual_pixels { "Fit" } else { "1:1" };
                        let zoom_btn = Button::new(
                            RichText::new(zoom_btn_text)
                                .size(12.0)
                                .color(Color32::from_gray(235)),
                        )
                        .fill(Color32::from_gray(44))
                        .min_size(Vec2::new(32.0, 26.0))
                        .corner_radius(CornerRadius::same(6));
                        if ui
                            .add(zoom_btn)
                            .on_hover_text("Toggle Fit / 100% (0 / 1)")
                            .clicked()
                        {
                            actions.push(HudAction::ToggleFit);
                        }

                        if icon_btn(ui, VectorIcon::Copy, "Copy Image (Ctrl+C)", true).clicked() {
                            actions.push(HudAction::Copy);
                        }
                        if icon_btn(ui, VectorIcon::Trash, "Delete to Recycle Bin (Del)", true)
                            .clicked()
                        {
                            actions.push(HudAction::Delete);
                        }
                        if icon_btn(ui, VectorIcon::Settings, "Settings", true).clicked() {
                            actions.push(HudAction::OpenSettings);
                        }
                    });

                    // Row 2: Media Info (centered, without filename)
                    let meta = format!(
                        "{}   •   {:.0}%   •   {}",
                        res_text, info.zoom_percent, index_text
                    );
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(meta)
                                .size(12.0)
                                .color(Color32::from_gray(195)),
                        );
                    });
                });
        });

    actions
}

fn format_time(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

fn icon_btn(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    tooltip: &str,
    enabled: bool,
) -> egui::Response {
    let size = Vec2::new(28.0, 26.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let bg = if !enabled {
        Color32::from_gray(36)
    } else if resp.is_pointer_button_down_on() {
        Color32::from_gray(64)
    } else if resp.hovered() {
        Color32::from_gray(54)
    } else {
        Color32::from_gray(42)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), bg);

    let fg = if enabled {
        Color32::from_gray(235)
    } else {
        Color32::from_gray(100)
    };
    let stroke = Stroke::new(1.5_f32, fg);
    let c = rect.center();
    let p = ui.painter();

    match icon {
        VectorIcon::Prev => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 4.0, c.y),
                    Pos2::new(c.x + 3.0, c.y - 5.0),
                    Pos2::new(c.x + 3.0, c.y + 5.0),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        VectorIcon::Next => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + 4.0, c.y),
                    Pos2::new(c.x - 3.0, c.y - 5.0),
                    Pos2::new(c.x - 3.0, c.y + 5.0),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        VectorIcon::Strip => {
            for dx in [-6.5_f32, 0.0, 6.5] {
                let r = Rect::from_center_size(Pos2::new(c.x + dx, c.y), Vec2::new(4.5, 6.5));
                p.rect_stroke(r, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
            }
        }
        VectorIcon::RotateLeft => {
            p.circle_stroke(c, 5.5, stroke);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 6.0, c.y - 2.0),
                    Pos2::new(c.x - 2.0, c.y - 6.0),
                    Pos2::new(c.x - 1.5, c.y - 1.5),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        VectorIcon::RotateRight => {
            p.circle_stroke(c, 5.5, stroke);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + 6.0, c.y - 2.0),
                    Pos2::new(c.x + 2.0, c.y - 6.0),
                    Pos2::new(c.x + 1.5, c.y - 1.5),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        VectorIcon::Copy => {
            let r1 = Rect::from_min_size(Pos2::new(c.x - 5.5, c.y - 5.5), Vec2::new(7.5, 8.5));
            let r2 = Rect::from_min_size(Pos2::new(c.x - 2.0, c.y - 2.5), Vec2::new(7.5, 8.5));
            p.rect_stroke(r1, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
            p.rect_filled(r2, CornerRadius::same(1), bg);
            p.rect_stroke(r2, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
        }
        VectorIcon::Trash => {
            let lid = Rect::from_center_size(Pos2::new(c.x, c.y - 4.5), Vec2::new(11.0, 2.0));
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + 1.5), Vec2::new(8.5, 9.5));
            p.rect_filled(lid, CornerRadius::same(1), fg);
            p.rect_stroke(body, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
        }
        VectorIcon::Settings => {
            p.circle_stroke(c, 4.5, stroke);
            p.circle_filled(c, 1.5, fg);
        }
        VectorIcon::Play => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 3.5, c.y - 5.0),
                    Pos2::new(c.x + 5.0, c.y),
                    Pos2::new(c.x - 3.5, c.y + 5.0),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        VectorIcon::Pause => {
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - 3.0, c.y), Vec2::new(2.5, 10.0)),
                CornerRadius::same(1),
                fg,
            );
            p.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + 3.0, c.y), Vec2::new(2.5, 10.0)),
                CornerRadius::same(1),
                fg,
            );
        }
    }

    resp.on_hover_text(tooltip)
}

fn menu_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = Button::new(RichText::new(label).size(13.0).color(Color32::from_gray(235)))
        .fill(Color32::TRANSPARENT)
        .min_size(egui::vec2(220.0, 26.0))
        .corner_radius(CornerRadius::same(5));
    ui.add(btn)
}

fn menu_button_danger(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = Button::new(
        RichText::new(label)
            .size(13.0)
            .color(Color32::from_rgb(255, 120, 120)),
    )
    .fill(Color32::TRANSPARENT)
    .min_size(egui::vec2(220.0, 26.0))
    .corner_radius(CornerRadius::same(5));
    ui.add(btn)
}
