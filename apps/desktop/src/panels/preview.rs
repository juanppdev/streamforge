use egui::{RichText, Ui, Vec2};

use streamforge_renderer::Canvas;

use crate::{
    components::CanvasPreview,
    theme::{Spacing, ThemeColors, Typography},
};

pub struct PreviewPanel;

impl PreviewPanel {
    pub fn show(ui: &mut Ui, horizontal: &Canvas, vertical: &Canvas, colors: &ThemeColors) {
        let available = ui.available_size();

        let spacing = Spacing::LG;

        let preview_height = (available.y - 36.0).max(0.0);

        if vertical.enabled {
            let horizontal_ratio = horizontal.aspect_ratio();

            let vertical_ratio = vertical.aspect_ratio();

            let total_ratio = horizontal_ratio + vertical_ratio;

            let total_width = (available.x - spacing).max(0.0);

            let height = preview_height.min(total_width / total_ratio);

            let horizontal_width = height * horizontal_ratio;

            let vertical_width = height * vertical_ratio;

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;

                ui.vertical(|ui| {
                    Self::label(ui, "Horizontal", colors);

                    ui.add_space(Spacing::XS);

                    CanvasPreview::show(
                        ui,
                        horizontal,
                        Vec2::new(horizontal_width, height),
                        colors,
                    );
                });

                ui.vertical(|ui| {
                    Self::label(ui, "Vertical", colors);

                    ui.add_space(Spacing::XS);

                    CanvasPreview::show(ui, vertical, Vec2::new(vertical_width, height), colors);
                });
            });
        } else {
            ui.vertical(|ui| {
                Self::label(ui, "Horizontal", colors);

                ui.add_space(Spacing::XS);

                CanvasPreview::show(
                    ui,
                    horizontal,
                    Vec2::new(available.x, preview_height),
                    colors,
                );
            });
        }
    }

    fn label(ui: &mut Ui, title: &str, colors: &ThemeColors) {
        ui.label(
            RichText::new(title)
                .size(Typography::BODY)
                .strong()
                .color(colors.text_secondary),
        );
    }
}
