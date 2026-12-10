use egui::{RichText, TextureId, Ui, Vec2};

use streamforge_renderer::Canvas;

use crate::{
    components::CanvasPreview,
    theme::{Spacing, ThemeColors, Typography},
};

pub struct PreviewPanel;

impl PreviewPanel {
    pub fn show(
        ui: &mut Ui,
        state: &mut crate::state::StudioState,
        horizontal: &Canvas,
        vertical: &Canvas,
        horizontal_texture: Option<TextureId>,
        vertical_texture: Option<TextureId>,
        colors: &ThemeColors,
    ) {
        crate::scene_editor::toolbar(ui, state);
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
                    Self::canvas_label(ui, horizontal, horizontal_texture.is_some(), colors);

                    ui.add_space(Spacing::XS);

                    let rect = CanvasPreview::show_with_texture(
                        ui,
                        horizontal,
                        Vec2::new(horizontal_width, height),
                        colors,
                        horizontal_texture,
                    );
                    crate::scene_editor::show(ui, rect, state, horizontal.orientation);
                });

                ui.vertical(|ui| {
                    Self::canvas_label(ui, vertical, vertical_texture.is_some(), colors);

                    ui.add_space(Spacing::XS);

                    let rect = CanvasPreview::show_with_texture(
                        ui,
                        vertical,
                        Vec2::new(vertical_width, height),
                        colors,
                        vertical_texture,
                    );
                    crate::scene_editor::show(ui, rect, state, vertical.orientation);
                });
            });
        } else {
            ui.vertical(|ui| {
                Self::canvas_label(ui, horizontal, horizontal_texture.is_some(), colors);

                ui.add_space(Spacing::XS);

                let rect = CanvasPreview::show_with_texture(
                    ui,
                    horizontal,
                    Vec2::new(available.x, preview_height),
                    colors,
                    horizontal_texture,
                );
                crate::scene_editor::show(ui, rect, state, horizontal.orientation);
            });
        }
    }

    fn canvas_label(ui: &mut Ui, canvas: &Canvas, gpu_ready: bool, colors: &ThemeColors) {
        ui.horizontal(|ui| {
            Self::label(ui, &canvas.name, colors);

            ui.label(
                RichText::new(canvas.resolution_label())
                    .small()
                    .color(colors.text_muted),
            );

            if gpu_ready {
                ui.label(RichText::new("GPU").small().strong().color(colors.success));
            }
        });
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
