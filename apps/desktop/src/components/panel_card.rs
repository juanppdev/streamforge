use egui::{CornerRadius, Frame, InnerResponse, Margin, RichText, Stroke, Ui, Vec2};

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
            .inner_margin(Margin::same(padding as i8))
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
}
