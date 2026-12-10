use egui::{Color32, RichText, Ui, Vec2};

use streamforge_renderer::Canvas;

use crate::components::CanvasPreview;

pub struct PreviewPanel;

impl PreviewPanel {
    pub fn show(ui: &mut Ui, horizontal: &Canvas, vertical: &Canvas) {
        let available = ui.available_size();

        let spacing = 16.0;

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
                    Self::label(ui, "Horizontal");

                    ui.add_space(6.0);

                    CanvasPreview::show(ui, horizontal, Vec2::new(horizontal_width, height));
                });

                ui.vertical(|ui| {
                    Self::label(ui, "Vertical");

                    ui.add_space(6.0);

                    CanvasPreview::show(ui, vertical, Vec2::new(vertical_width, height));
                });
            });
        } else {
            ui.vertical(|ui| {
                Self::label(ui, "Horizontal");

                ui.add_space(6.0);

                CanvasPreview::show(ui, horizontal, Vec2::new(available.x, preview_height));
            });
        }
    }

    fn label(ui: &mut Ui, title: &str) {
        ui.label(
            RichText::new(title)
                .size(13.0)
                .strong()
                .color(Color32::from_rgb(175, 177, 194)),
        );
    }
}
