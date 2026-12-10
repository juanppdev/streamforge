use egui::{Align, Layout, RichText, Ui};

use crate::{
    layout::{LayoutState, StudioPanelKind},
    state::StudioState,
    theme::ThemeColors,
};

pub struct LayoutToolbar;

impl LayoutToolbar {
    pub fn show(
        ui: &mut Ui,
        layout: &mut LayoutState,
        studio: &mut StudioState,
        colors: &ThemeColors,
    ) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Workspace").strong().color(colors.text));

            ui.separator();

            ui.menu_button("Panels", |ui| {
                ui.label("Visible panels");

                ui.separator();

                for panel in StudioPanelKind::ALL {
                    let mut visible = layout.is_visible(panel);

                    if ui.checkbox(&mut visible, panel.label()).changed() {
                        layout.set_visible(panel, visible);
                    }
                }

                ui.separator();

                ui.checkbox(&mut studio.show_chat, "Multichat");

                ui.separator();

                if ui.button("Show all panels").clicked() {
                    for panel in StudioPanelKind::ALL {
                        layout.set_visible(panel, true);
                    }

                    studio.show_chat = true;
                }
            });

            ui.toggle_value(&mut layout.locked, "Lock Layout")
                .on_hover_text("Prevent accidental panel resizing");

            if ui.button("Reset Layout").clicked() {
                layout.reset();

                studio.show_chat = true;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if layout.locked {
                    "Layout locked"
                } else {
                    "Drag separators to resize"
                };

                ui.label(RichText::new(label).small().color(colors.text_muted));
            });
        });
    }
}
