use egui::{
    CornerRadius, Frame, InnerResponse, Layout, Margin, Rect, RichText, Stroke, Ui, UiBuilder, Vec2,
};

use crate::theme::{Spacing, ThemeColors, Typography};

pub struct PanelCard;

impl PanelCard {
    pub fn show<R>(
        ui: &mut Ui,
        title: &str,
        size: Vec2,
        colors: &ThemeColors,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        let padding = 8.0;

        Frame::new()
            .fill(colors.surface)
            .stroke(Stroke::new(1.0, colors.border))
            .corner_radius(CornerRadius::same(Spacing::RADIUS_MEDIUM))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                let inner_size = Vec2::new(
                    (size.x - padding * 2.0 - 2.0).max(0.0),
                    (size.y - padding * 2.0 - 2.0).max(0.0),
                );

                ui.set_min_size(inner_size);
                ui.set_max_size(inner_size);

                ui.label(
                    RichText::new(title)
                        .size(Typography::SECTION)
                        .strong()
                        .color(colors.text),
                );

                ui.separator();

                content(ui)
            })
    }

    pub fn show_at(
        ui: &mut Ui,
        title: &str,
        rect: Rect,
        colors: &ThemeColors,
        content: impl FnOnce(&mut Ui),
    ) {
        let clip_rect = ui.clip_rect().intersect(rect);

        if !clip_rect.is_positive() {
            return;
        }

        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(title)
                .max_rect(rect)
                .layout(Layout::top_down(egui::Align::Min)),
        );

        child.set_clip_rect(clip_rect);

        Self::show(&mut child, title, rect.size(), colors, content);
    }
}
