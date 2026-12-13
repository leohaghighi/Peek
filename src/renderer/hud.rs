use egui::{Align2, Color32, CornerRadius, Margin, RichText};

pub struct HudInfo<'a> {
    pub filename: &'a str,
    pub resolution: Option<(u32, u32)>,
    pub zoom_percent: f32,
    pub index: usize,
    pub total: usize,
    pub status_message: Option<&'a str>,
    pub visible: bool,
}

pub fn draw_hud(ctx: &egui::Context, info: &HudInfo<'_>) {
    if let Some(msg) = info.status_message {
        egui::Area::new(egui::Id::new("center_status"))
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(24, 24, 24, 230))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(18, 12))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).size(15.0).color(Color32::from_gray(225)));
                    });
            });
    }

    if !info.visible || info.filename.is_empty() {
        return;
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

    let bar_text = format!(
        "{}   •   {}   •   {:.0}%   •   {}",
        info.filename, res_text, info.zoom_percent, index_text
    );

    egui::Area::new(egui::Id::new("bottom_hud"))
        .anchor(Align2::CENTER_BOTTOM, [0.0, -16.0])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(18, 18, 18, 215))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(14, 7))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(bar_text)
                            .size(13.0)
                            .color(Color32::from_gray(230)),
                    );
                });
        });
}
