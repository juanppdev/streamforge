use egui::{ComboBox, RichText, ScrollArea, Ui, vec2};

use crate::{
    state::{StudioState, destination::OutputOrientation},
    theme::{ThemeColors, colors::platform_color},
};

pub struct DestinationsPanel;

impl DestinationsPanel {
    pub fn show(ui: &mut Ui, state: &mut StudioState, colors: &ThemeColors) {
        ui.label(
            RichText::new(format!(
                "{} destinations enabled",
                state.enabled_destinations(),
            ))
            .small()
            .color(colors.text_muted),
        );

        ui.separator();

        ScrollArea::vertical()
            .id_salt("destinations_scroll")
            .show(ui, |ui| {
                for (index, destination) in state.destinations.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());

                            ui.painter().circle_filled(
                                rect.center(),
                                4.0,
                                platform_color(destination.platform),
                            );

                            let name = destination.name();

                            ui.checkbox(&mut destination.enabled, name);
                        });

                        ui.add_enabled_ui(destination.enabled, |ui| {
                            ComboBox::from_id_salt("orientation")
                                .selected_text(destination.orientation.label())
                                .show_ui(ui, |ui| {
                                    for orientation in
                                        [OutputOrientation::Horizontal, OutputOrientation::Vertical]
                                    {
                                        ui.selectable_value(
                                            &mut destination.orientation,
                                            orientation,
                                            orientation.label(),
                                        );
                                    }
                                });

                            ui.horizontal(|ui| {
                                ui.label("Bitrate");

                                ui.add(
                                    egui::DragValue::new(&mut destination.bitrate_kbps)
                                        .range(500..=50000)
                                        .speed(100.0)
                                        .suffix(" kbps"),
                                );
                            });
                        });

                        ui.separator();
                    });
                }
            });
    }
}
