use egui::{Align2, Button, Color32, CornerRadius, Margin, Pos2, RichText, Stroke};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudAction {
    Prev,
    Next,
    RotateLeft,
    RotateRight,
    ToggleFit,
    Copy,
    Delete,
    OpenWith,
    CloseContextMenu,
}

pub struct HudInfo<'a> {
    pub filename: &'a str,
    pub resolution: Option<(u32, u32)>,
    pub zoom_percent: f32,
    pub is_actual_pixels: bool,
    pub index: usize,
    pub total: usize,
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
        let menu_resp = egui::Area::new(egui::Id::new("context_menu"))
            .fixed_pos(Pos2::new(pos[0], pos[1]))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(28, 28, 30, 248))
                    .stroke(Stroke::new(1.0, Color32::from_gray(65)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_width(210.0);
                        ui.vertical(|ui| {
                            if menu_button(ui, "Open with...").clicked() {
                                action = Some(HudAction::OpenWith);
                            }
                            ui.separator();
                            if menu_button(ui, "Copy Image          Ctrl+C").clicked() {
                                action = Some(HudAction::Copy);
                            }
                            if menu_button(ui, "Rotate Left          Ctrl+L").clicked() {
                                action = Some(HudAction::RotateLeft);
                            }
                            if menu_button(ui, "Rotate Right        Ctrl+R").clicked() {
                                action = Some(HudAction::RotateRight);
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

        if action.is_none() && ctx.input(|i| i.pointer.any_pressed()) {
            let hovered = menu_resp.response.hovered();
            if !hovered {
                action = Some(HudAction::CloseContextMenu);
            }
        }
    }

    if !info.visible || info.filename.is_empty() {
        return action;
    }

    let res_text = match info.resolution {
        Some((w, h)) => format!("{w} × {h}"),
        None => "Loading…".to_string(),
    };
    let index_text = if info.total > 0 {
        format!("{} / {}", info.index + 1, info.total)
    } else {
        "1 / 1".to_string()
    };

    egui::Area::new(egui::Id::new("bottom_hud"))
        .anchor(Align2::CENTER_BOTTOM, [0.0, -14.0])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(20, 20, 22, 230))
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

                        ui.separator();

                        if hud_btn(ui, "↺", "Rotate Left & Save (Ctrl+L)").clicked() {
                            action = Some(HudAction::RotateLeft);
                        }
                        if hud_btn(ui, "↻", "Rotate Right & Save (Ctrl+R)").clicked() {
                            action = Some(HudAction::RotateRight);
                        }

                        let zoom_btn_text = if info.is_actual_pixels { "Fit" } else { "1:1" };
                        if hud_btn(ui, zoom_btn_text, "Toggle Fit / 100% (0 / 1)").clicked() {
                            action = Some(HudAction::ToggleFit);
                        }

                        if hud_btn(ui, "Copy", "Copy Image (Ctrl+C)").clicked() {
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
        .min_size(egui::vec2(205.0, 26.0))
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
    .min_size(egui::vec2(205.0, 26.0))
    .corner_radius(CornerRadius::same(5));
    ui.add(btn)
}
