use std::collections::HashMap;
use std::path::PathBuf;

use egui::{
    Align2, Button, Color32, CornerRadius, Image, Margin, Pos2, RichText, ScrollArea, Sense,
    Stroke, Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudAction {
    Prev,
    Next,
    SelectIndex(usize),
    ToggleCarousel,
    ToggleVideoPause,
    RotateLeft,
    RotateRight,
    ToggleFit,
    Copy,
    Delete,
    OpenWith,
}

pub struct HudInfo<'a> {
    pub filename: &'a str,
    pub resolution: Option<(u32, u32)>,
    pub zoom_percent: f32,
    pub is_actual_pixels: bool,
    pub is_video: bool,
    pub is_video_paused: bool,
    pub index: usize,
    pub files: &'a [PathBuf],
    pub thumbnails: &'a HashMap<PathBuf, egui::TextureHandle>,
    pub carousel_open: bool,
    pub status_message: Option<&'a str>,
    pub toast_message: Option<&'a str>,
    pub visible: bool,
    pub context_menu_pos: Option<[f32; 2]>,
}

pub fn draw_hud(ctx: &egui::Context, info: &HudInfo<'_>) -> Option<HudAction> {
    let mut action = None;

    if let Some(msg) = info.status_message {
        egui::Area::new(egui::Id::new("center_status"))
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(24, 24, 24, 235))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(18, 12))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).size(15.0).color(Color32::from_gray(225)));
                    });
            });
    }

    if let Some(toast) = info.toast_message {
        egui::Area::new(egui::Id::new("top_toast"))
            .anchor(Align2::CENTER_TOP, [0.0, 16.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(30, 30, 30, 235))
                    .stroke(Stroke::new(1.0, Color32::from_gray(65)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.label(RichText::new(toast).size(13.0).color(Color32::from_gray(240)));
                    });
            });
    }

    // Right-click context menu
    if let Some(pos) = info.context_menu_pos {
        egui::Area::new(egui::Id::new("context_menu"))
            .fixed_pos(Pos2::new(pos[0], pos[1]))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(28, 28, 30, 248))
                    .stroke(Stroke::new(1.0, Color32::from_gray(70)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_width(215.0);
                        ui.vertical(|ui| {
                            if menu_button(ui, "Open with...").clicked() {
                                action = Some(HudAction::OpenWith);
                            }
                            ui.separator();
                            if info.is_video {
                                let label = if info.is_video_paused {
                                    "Play Video              Space"
                                } else {
                                    "Pause Video            Space"
                                };
                                if menu_button(ui, label).clicked() {
                                    action = Some(HudAction::ToggleVideoPause);
                                }
                            }
                            if menu_button(ui, "Copy Image          Ctrl+C").clicked() {
                                action = Some(HudAction::Copy);
                            }
                            if !info.is_video {
                                if menu_button(ui, "Rotate Left          Ctrl+L").clicked() {
                                    action = Some(HudAction::RotateLeft);
                                }
                                if menu_button(ui, "Rotate Right        Ctrl+R").clicked() {
                                    action = Some(HudAction::RotateRight);
                                }
                            }
                            let zoom_label = if info.is_actual_pixels {
                                "Fit to Window             0"
                            } else {
                                "Actual Size (100%)      1"
                            };
                            if menu_button(ui, zoom_label).clicked() {
                                action = Some(HudAction::ToggleFit);
                            }
                            ui.separator();
                            if menu_button_danger(ui, "Delete to Recycle Bin   Del").clicked() {
                                action = Some(HudAction::Delete);
                            }
                        });
                    });
            });
    }

    // Expandable thumbnail carousel
    if info.carousel_open && !info.files.is_empty() {
        let max_strip_w = (ctx.screen_rect().width() - 32.0).max(240.0);
        egui::Area::new(egui::Id::new("thumbnail_carousel"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -64.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(20, 20, 22, 238))
                    .stroke(Stroke::new(1.0, Color32::from_gray(60)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(max_strip_w);
                        ScrollArea::horizontal()
                            .id_salt("carousel_scroll")
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    for (idx, path) in info.files.iter().enumerate() {
                                        let is_selected = idx == info.index;
                                        let thumb_size = Vec2::new(88.0, 62.0);
                                        let (rect, resp) =
                                            ui.allocate_exact_size(thumb_size, Sense::click());

                                        let border_color = if is_selected {
                                            Color32::from_rgb(96, 165, 250)
                                        } else if resp.hovered() {
                                            Color32::from_gray(140)
                                        } else {
                                            Color32::from_gray(48)
                                        };
                                        let stroke_w = if is_selected { 2.0 } else { 1.0 };

                                        ui.painter().rect(
                                            rect,
                                            CornerRadius::same(6),
                                            Color32::from_gray(28),
                                            Stroke::new(stroke_w, border_color),
                                            egui::StrokeKind::Inside,
                                        );

                                        if let Some(tex) = info.thumbnails.get(path) {
                                            let inner = rect.shrink(3.0);
                                            let tex_size = tex.size_vec2();
                                            let scale = (inner.width() / tex_size.x.max(1.0))
                                                .min(inner.height() / tex_size.y.max(1.0));
                                            let draw_size = tex_size * scale;
                                            let draw_rect = egui::Rect::from_center_size(
                                                inner.center(),
                                                draw_size,
                                            );
                                            Image::new((tex.id(), draw_size)).paint_at(ui, draw_rect);
                                        }

                                        if !is_selected && resp.clicked() {
                                            action = Some(HudAction::SelectIndex(idx));
                                        }

                                        if let Some(name) =
                                            path.file_name().and_then(|n| n.to_str())
                                        {
                                            resp.on_hover_text(name);
                                        }
                                    }
                                });
                            });
                    });
            });
    }

    if (!info.visible && !info.carousel_open) || info.filename.is_empty() {
        return action;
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

    egui::Area::new(egui::Id::new("bottom_hud"))
        .anchor(Align2::CENTER_BOTTOM, [0.0, -14.0])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(20, 20, 22, 232))
                .stroke(Stroke::new(1.0, Color32::from_gray(55)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 7))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        if hud_btn(ui, "◀", "Previous (Left Arrow)").clicked() {
                            action = Some(HudAction::Prev);
                        }
                        if hud_btn(ui, "▶", "Next (Right Arrow)").clicked() {
                            action = Some(HudAction::Next);
                        }

                        let strip_label = if info.carousel_open { "▼ Strip" } else { "▲ Strip" };
                        if hud_btn(ui, strip_label, "Toggle Folder Previews (Tab)").clicked() {
                            action = Some(HudAction::ToggleCarousel);
                        }

                        ui.separator();

                        if info.is_video {
                            let play_label = if info.is_video_paused { "Play" } else { "Pause" };
                            if hud_btn(ui, play_label, "Play / Pause (Space)").clicked() {
                                action = Some(HudAction::ToggleVideoPause);
                            }
                        } else {
                            if hud_btn(ui, "↺", "Rotate Left & Save (Ctrl+L)").clicked() {
                                action = Some(HudAction::RotateLeft);
                            }
                            if hud_btn(ui, "↻", "Rotate Right & Save (Ctrl+R)").clicked() {
                                action = Some(HudAction::RotateRight);
                            }
                        }

                        let zoom_btn_text = if info.is_actual_pixels { "Fit" } else { "1:1" };
                        if hud_btn(ui, zoom_btn_text, "Toggle Fit / 100% (0 / 1)").clicked() {
                            action = Some(HudAction::ToggleFit);
                        }

                        if hud_btn(ui, "Copy", "Copy Frame (Ctrl+C)").clicked() {
                            action = Some(HudAction::Copy);
                        }
                        if hud_btn(ui, "Trash", "Move to Recycle Bin (Del)").clicked() {
                            action = Some(HudAction::Delete);
                        }

                        ui.separator();

                        let meta = format!(
                            "{}   •   {}   •   {:.0}%   •   {}",
                            info.filename, res_text, info.zoom_percent, index_text
                        );
                        ui.label(
                            RichText::new(meta)
                                .size(12.5)
                                .color(Color32::from_gray(225)),
                        );
                    });
                });
        });

    action
}

fn hud_btn(ui: &mut egui::Ui, label: &str, tooltip: &str) -> egui::Response {
    let btn = Button::new(RichText::new(label).size(12.5).color(Color32::from_gray(235)))
        .fill(Color32::from_gray(38))
        .corner_radius(CornerRadius::same(6));
    ui.add(btn).on_hover_text(tooltip)
}

fn menu_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = Button::new(RichText::new(label).size(13.0).color(Color32::from_gray(235)))
        .fill(Color32::TRANSPARENT)
        .min_size(egui::vec2(210.0, 26.0))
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
    .min_size(egui::vec2(210.0, 26.0))
    .corner_radius(CornerRadius::same(5));
    ui.add(btn)
}
